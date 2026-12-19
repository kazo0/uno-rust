//! `Microsoft.UI.Xaml.Media.Imaging.BitmapImage`: loads an `ms-appx:///` asset through the
//! host [`AssetLoader`](crate::asset_loader::AssetLoader), decodes it with `uno-gfx`'s
//! `ImageEncoderDecoder`, and raises `ImageOpened`/`ImageFailed` (LAYT-09).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Imaging/BitmapImage.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ImageSource.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Imaging/BitmapSource.cs
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/imagesource.cpp
//! Implements: Microsoft.UI.Xaml.Media.Imaging.BitmapImage
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BitmapImageTests/Given_BitmapImage.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Imaging/Given_BitmapImage.cs
//!
//! `UriSource` is stored in the class data (a `Windows.Foundation.Uri` has no `Value` variant)
//! and drives `InitFromUri`: the URI is normalized, resolved to a package path, and the host
//! loader is asked for the candidate path. A `NotFound` completion advances the DPI
//! scale-candidate walk; a successful completion decodes through the installed decoder and
//! raises `ImageOpened` with the decoded pixel size. Any resolve, IO or decode failure raises
//! `ImageFailed` with a diagnostic message. No clock is read and no file is opened here: an
//! `ms-appdata:///` source is read through the host's `read_file` slot (`ms_appdata`, 06-08).

use std::any::Any;
use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::Arc;

use uno_base::Strong;
use uno_gfx::{GfxError, Image, ImageEncoderDecoder, ImageFrames};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BITMAPIMAGE_IMAGEFAILED, EVENT_BITMAPIMAGE_IMAGEOPENED,
    PROP_BITMAPIMAGE_DECODEPIXELHEIGHT, PROP_BITMAPIMAGE_DECODEPIXELTYPE,
    PROP_BITMAPIMAGE_DECODEPIXELWIDTH, PROP_BITMAPIMAGE_URISOURCE,
    PROP_BITMAPSOURCE_PIXELHEIGHT, PROP_BITMAPSOURCE_PIXELWIDTH, TYPE_BITMAPIMAGE,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::Uri;

use crate::animated_frames::AnimatedFrames;
use crate::asset_loader::{self, LoadError, PendingRequest};
use crate::exif_orientation;
use crate::image_source::{BITMAP_SOURCE_VTABLE, ImageSource, normalize_ms_resource_files_uri};
use crate::ms_appx;

/// `DecodePixelType.Physical` (API-model enum value 0, the default).
const DECODE_PIXEL_TYPE_PHYSICAL: i64 = 0;
/// `DecodePixelType.Logical` (API-model enum value 1).
const DECODE_PIXEL_TYPE_LOGICAL: i64 = 1;

/// `BitmapImage.ImageOpened` handler: `(ctx, sender)`.
pub type ImageOpenedHandlerFn = extern "C" fn(ctx: *mut c_void, sender: &DependencyObject);
/// `BitmapImage.ImageFailed` handler: `(ctx, sender, args)`.
pub type ImageFailedHandlerFn =
    extern "C" fn(ctx: *mut c_void, sender: &DependencyObject, args: &ImageFailedEventArgs);

/// `Microsoft.UI.Xaml.ExceptionRoutedEventArgs` payload for `ImageFailed`.
pub struct ImageFailedEventArgs {
    error_message: String,
}

impl ImageFailedEventArgs {
    /// `ExceptionRoutedEventArgs.ErrorMessage`.
    pub fn error_message(&self) -> &str {
        &self.error_message
    }
}
/// Frees a handler context; called once when the handler is removed or the image is freed.
pub type ImageHandlerReleaseFn = extern "C" fn(ctx: *mut c_void);

/// Token returned by [`BitmapImage::add_image_opened_handler`] and
/// [`BitmapImage::add_image_failed_handler`], used to remove that registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImageHandlerToken(pub u64);

thread_local! {
    static NEXT_HANDLER_TOKEN: Cell<u64> = const { Cell::new(1) };
}

struct OpenedRecord {
    token: ImageHandlerToken,
    handler: ImageOpenedHandlerFn,
    ctx: *mut c_void,
    release: Option<ImageHandlerReleaseFn>,
}

struct FailedRecord {
    token: ImageHandlerToken,
    handler: ImageFailedHandlerFn,
    ctx: *mut c_void,
    release: Option<ImageHandlerReleaseFn>,
}

/// The image's direct event handlers, stored in the `DependencyObject` event-list slot (WinUI
/// `CUIElement::m_pEventList`). Dropping the list releases every remaining context once, after
/// the slot borrow ends.
#[derive(Default)]
struct BitmapImageEventList {
    opened: Vec<OpenedRecord>,
    failed: Vec<FailedRecord>,
}

impl Drop for BitmapImageEventList {
    fn drop(&mut self) {
        for record in std::mem::take(&mut self.opened) {
            if let Some(release) = record.release {
                release(record.ctx);
            }
        }
        for record in std::mem::take(&mut self.failed) {
            if let Some(release) = record.release {
                release(record.ctx);
            }
        }
    }
}

/// Per-image state (`CDependencyObject` class data).
#[derive(Default)]
struct BitmapImageData {
    /// Normalized absolute source URI (`ImageSource.AbsoluteUri`).
    uri_source: Option<Uri>,
    /// Bumped on every source change so a stale load completion is ignored.
    generation: u64,
    /// Decoded frames, shared with consumers (the `Image` element in 03-22).
    frames: Option<Rc<ImageFrames>>,
    /// Frame timing derived from the decoded frames (zero-duration minimum applied).
    animated: Option<AnimatedFrames>,
    pixel_width: i32,
    pixel_height: i32,
}

static BITMAP_IMAGE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BITMAPIMAGE),
    base: Some(&BITMAP_SOURCE_VTABLE),
    create: Some(create_bitmap_image),
    default_value: Some(bitmap_image_default_value),
    ..ClassVTable::EMPTY
};

fn create_bitmap_image(type_index: TypeIndex) -> Strong<DependencyObject> {
    let image = DependencyObject::with_type(type_index, &BITMAP_IMAGE_VTABLE);
    image.set_class_data(BitmapImageData::default());
    image
}

/// `GetDefaultValueInternal` for the read-only `BitmapSource.PixelWidth`/`PixelHeight`: they
/// report the decoded pixel size.
fn bitmap_image_default_value(image: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_BITMAPSOURCE_PIXELWIDTH => Some(Value::I32(
            image
                .class_data::<BitmapImageData, _>(|data| data.pixel_width)
                .unwrap_or(0),
        )),
        PROP_BITMAPSOURCE_PIXELHEIGHT => Some(Value::I32(
            image
                .class_data::<BitmapImageData, _>(|data| data.pixel_height)
                .unwrap_or(0),
        )),
        _ => None,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Media.Imaging.BitmapImage`.
pub struct BitmapImage;

impl BitmapImage {
    /// The `UriSource` dependency property.
    pub const URI_SOURCE: PropertyIndex = PropertyIndex(PROP_BITMAPIMAGE_URISOURCE);
    /// `ImageOpened` event id (`EVENT_BITMAPIMAGE_IMAGEOPENED`).
    pub const IMAGE_OPENED: u32 = EVENT_BITMAPIMAGE_IMAGEOPENED;
    /// `ImageFailed` event id (`EVENT_BITMAPIMAGE_IMAGEFAILED`).
    pub const IMAGE_FAILED: u32 = EVENT_BITMAPIMAGE_IMAGEFAILED;

    /// The class vtable, for base chaining and activation by name (03-22 registers it).
    pub const fn class_vtable() -> &'static ClassVTable {
        &BITMAP_IMAGE_VTABLE
    }

    /// Creates an empty `BitmapImage`.
    pub fn create() -> Strong<DependencyObject> {
        create_bitmap_image(TypeIndex(TYPE_BITMAPIMAGE))
    }

    /// The normalized source URI (`ImageSource.AbsoluteUri`).
    pub fn uri_source(image: &DependencyObject) -> Option<Uri> {
        image
            .class_data::<BitmapImageData, _>(|data| data.uri_source.clone())
            .flatten()
    }

    /// The source URI as its canonical string (`AbsoluteUri.ToString()`).
    pub fn absolute_uri(image: &DependencyObject) -> Option<String> {
        Self::uri_source(image).map(|uri| uri.to_string())
    }

    /// Sets `UriSource` from an already-parsed URI (`InitFromUri`): normalizes the URI, clears
    /// the previous image data and starts loading the new source.
    pub fn set_uri_source(image: &Strong<DependencyObject>, uri: Option<Uri>) {
        let normalized = uri.map(normalize_source_uri);
        let changed = image
            .class_data::<BitmapImageData, _>(|data| data.uri_source != normalized)
            .unwrap_or(true);
        if !changed {
            return;
        }
        image.class_data_mut::<BitmapImageData, _>(|data| {
            data.generation = data.generation.wrapping_add(1);
            data.uri_source = normalized.clone();
            data.frames = None;
            data.animated = None;
            data.pixel_width = 0;
            data.pixel_height = 0;
        });
        if normalized.is_some() {
            start_load(image);
        }
    }

    /// Sets `UriSource` from a source string through `ImageSource.TryCreateUriFromString`; an
    /// empty or invalid string clears the source, as Uno's `InitFromUri(null)` does.
    pub fn set_uri_source_from_string(image: &Strong<DependencyObject>, url: Option<&str>) {
        let uri = url.and_then(ImageSource::try_create_uri_from_string);
        Self::set_uri_source(image, uri);
    }

    /// `BitmapSource.SetSource`/`SetSourceAsync` (Uno `BitmapSource.SetSourceCore` + `ForceLoad`):
    /// the stream's bytes replace the image data. The core has no stream type, so the host reads
    /// the stream and passes its bytes. They are decoded at once, and `ImageOpened` or
    /// `ImageFailed` is raised before the call returns (the completion `SetSourceAsync` awaits).
    /// `UriSource` is left as it is, as in `SetSourceCore`; a load it started is superseded.
    pub fn set_source(image: &Strong<DependencyObject>, bytes: &[u8]) {
        let generation = image
            .class_data_mut::<BitmapImageData, _>(|data| {
                data.generation = data.generation.wrapping_add(1);
                data.frames = None;
                data.animated = None;
                data.pixel_width = 0;
                data.pixel_height = 0;
                data.generation
            })
            .unwrap_or(0);
        decode_and_deliver(image, generation, bytes);
    }

    /// `BitmapSource.PixelWidth`: the decoded width, or 0 before a successful load.
    pub fn pixel_width(image: &DependencyObject) -> i32 {
        match image.get_value(PropertyIndex(PROP_BITMAPSOURCE_PIXELWIDTH)) {
            Value::I32(value) => value,
            _ => 0,
        }
    }

    /// `BitmapSource.PixelHeight`: the decoded height, or 0 before a successful load.
    pub fn pixel_height(image: &DependencyObject) -> i32 {
        match image.get_value(PropertyIndex(PROP_BITMAPSOURCE_PIXELHEIGHT)) {
            Value::I32(value) => value,
            _ => 0,
        }
    }

    /// The decoded frames, or `None` before a successful load or after a failure.
    pub fn image_frames(image: &DependencyObject) -> Option<Rc<ImageFrames>> {
        image
            .class_data::<BitmapImageData, _>(|data| data.frames.clone())
            .flatten()
    }

    /// The frame displayed at `elapsed_ns` since the source opened (0 before a load or for a
    /// still image); timing is the decoded frames' durations and loop count.
    pub fn frame_at(image: &DependencyObject, elapsed_ns: u64) -> usize {
        image
            .class_data::<BitmapImageData, _>(|data| {
                data.animated
                    .as_ref()
                    .map_or(0, |animated| animated.frame_at(elapsed_ns))
            })
            .unwrap_or(0)
    }

    /// Registers an `ImageOpened` handler; returns the token that removes it.
    pub fn add_image_opened_handler(
        image: &DependencyObject,
        handler: ImageOpenedHandlerFn,
        ctx: *mut c_void,
        release: Option<ImageHandlerReleaseFn>,
    ) -> ImageHandlerToken {
        let token = ImageHandlerToken(NEXT_HANDLER_TOKEN.with(|next| {
            let token = next.get();
            next.set(token.wrapping_add(1));
            token
        }));
        image.with_event_list::<BitmapImageEventList, _>(|list| {
            list.opened.push(OpenedRecord {
                token,
                handler,
                ctx,
                release,
            });
        });
        token
    }

    /// Registers an `ImageFailed` handler; returns the token that removes it.
    pub fn add_image_failed_handler(
        image: &DependencyObject,
        handler: ImageFailedHandlerFn,
        ctx: *mut c_void,
        release: Option<ImageHandlerReleaseFn>,
    ) -> ImageHandlerToken {
        let token = ImageHandlerToken(NEXT_HANDLER_TOKEN.with(|next| {
            let token = next.get();
            next.set(token.wrapping_add(1));
            token
        }));
        image.with_event_list::<BitmapImageEventList, _>(|list| {
            list.failed.push(FailedRecord {
                token,
                handler,
                ctx,
                release,
            });
        });
        token
    }

    /// Removes the handler registered under `token`; returns whether it was found. The
    /// handler's `release` runs once, outside the list borrow.
    pub fn remove_image_handler(image: &DependencyObject, token: ImageHandlerToken) -> bool {
        enum Removed {
            Opened(OpenedRecord),
            Failed(FailedRecord),
        }
        let removed = image.event_list::<BitmapImageEventList, _>(|list| {
            if let Some(index) = list.opened.iter().position(|r| r.token == token) {
                return Some(Removed::Opened(list.opened.remove(index)));
            }
            list.failed
                .iter()
                .position(|r| r.token == token)
                .map(|index| Removed::Failed(list.failed.remove(index)))
        });
        let Some(removed) = removed.flatten() else {
            return false;
        };
        match removed {
            Removed::Opened(record) => {
                if let Some(release) = record.release {
                    release(record.ctx);
                }
            }
            Removed::Failed(record) => {
                if let Some(release) = record.release {
                    release(record.ctx);
                }
            }
        }
        true
    }
}

/// Uno `ImageSource.InitFromUri`: rewrites `ms-resource:///Files/…` and makes a scheme-less URI
/// an `ms-appx:///` path.
fn normalize_source_uri(uri: Uri) -> Uri {
    let uri = normalize_ms_resource_files_uri(uri);
    if uri.scheme().is_empty() {
        let relative = uri.to_string();
        let relative = relative.trim_start_matches('/');
        Uri::parse(&format!("ms-appx:///{relative}")).unwrap_or(uri)
    } else {
        uri
    }
}

fn start_load(image: &Strong<DependencyObject>) {
    let Some(uri) = BitmapImage::uri_source(image) else {
        return;
    };
    let generation = image
        .class_data::<BitmapImageData, _>(|data| data.generation)
        .unwrap_or(0);
    let uri_string = uri.to_string();
    if crate::ms_appdata::is_ms_appdata(&uri_string) {
        // A file the app wrote under ApplicationData: read through the host, completed on the
        // next pump (no scale-candidate walk; WinUI applies qualifiers to package files only).
        let request_id = asset_loader::next_request_id();
        asset_loader::insert_pending(
            request_id,
            PendingRequest {
                image: image.clone(),
                generation,
                candidates: Vec::new(),
                current: 0,
            },
        );
        crate::ms_appdata::load(&uri_string, request_id);
        return;
    }
    let path = match ms_appx::resolve(&uri_string) {
        Ok(path) => path,
        Err(error) => {
            fail(
                image,
                generation,
                &format!("unsupported or invalid image URI: {error}"),
            );
            return;
        }
    };
    let Some(loader) = asset_loader::request_loader() else {
        fail(image, generation, "no asset loader installed");
        return;
    };
    let request_id = asset_loader::next_request_id();
    let candidates = ms_appx::scale_candidates(&path, asset_loader::display_scale());
    let first = candidates[0].clone();
    asset_loader::insert_pending(
        request_id,
        PendingRequest {
            image: image.clone(),
            generation,
            candidates,
            current: 0,
        },
    );
    asset_loader::issue_load(loader, request_id, &first);
}

/// Called by `complete_load` with the pending request removed from the registry.
pub(crate) fn handle_load_result(pending: PendingRequest, result: Result<Arc<[u8]>, LoadError>) {
    let PendingRequest {
        image,
        generation,
        candidates,
        current,
    } = pending;
    let current_generation = image
        .class_data::<BitmapImageData, _>(|data| data.generation)
        .unwrap_or(0);
    if current_generation != generation {
        // The source changed while the request was in flight: drop the stale completion.
        return;
    }
    match result {
        Err(LoadError::NotFound) => {
            let next = current + 1;
            if next < candidates.len()
                && let Some(loader) = asset_loader::request_loader()
            {
                let path = candidates[next].clone();
                let request_id = asset_loader::next_request_id();
                asset_loader::insert_pending(
                    request_id,
                    PendingRequest {
                        image,
                        generation,
                        candidates,
                        current: next,
                    },
                );
                asset_loader::issue_load(loader, request_id, &path);
            } else {
                fail(&image, generation, "image was not found in the app package");
            }
        }
        Err(LoadError::Io(message)) => {
            fail(&image, generation, &format!("image could not be loaded: {message}"));
        }
        Ok(bytes) => decode_and_deliver(&image, generation, &bytes),
    }
}

fn decode_and_deliver(image: &Strong<DependencyObject>, generation: u64, bytes: &[u8]) {
    let decode_width = i32_property(image, PROP_BITMAPIMAGE_DECODEPIXELWIDTH);
    let decode_height = i32_property(image, PROP_BITMAPIMAGE_DECODEPIXELHEIGHT);
    let decode_type = match image.get_value(PropertyIndex(PROP_BITMAPIMAGE_DECODEPIXELTYPE)) {
        Value::Enum(value) => value,
        _ => DECODE_PIXEL_TYPE_PHYSICAL,
    };
    let (target_width, target_height) = decode_pixel_size(
        decode_width,
        decode_height,
        decode_type,
        asset_loader::display_scale(),
    );
    let decoded = asset_loader::with_decoder(|decoder| {
        decode_frames(decoder, bytes, target_width, target_height)
    });
    let Some(result) = decoded else {
        fail(image, generation, "no image decoder installed");
        return;
    };
    match result {
        Ok(frames) => {
            let frames = Rc::new(frames);
            let width = frames.frames()[0].width() as i32;
            let height = frames.frames()[0].height() as i32;
            let animated = AnimatedFrames::from_image_frames(&frames);
            let mut stale = false;
            image.class_data_mut::<BitmapImageData, _>(|data| {
                if data.generation != generation {
                    stale = true;
                    return;
                }
                data.frames = Some(frames);
                data.animated = Some(animated);
                data.pixel_width = width;
                data.pixel_height = height;
            });
            if !stale {
                raise_image_opened(image);
            }
        }
        Err(GfxError::TooLarge) => {
            fail(image, generation, "image header exceeds the decode caps");
        }
        Err(_) => fail(image, generation, "image could not be decoded"),
    }
}

fn i32_property(image: &DependencyObject, property: u32) -> i32 {
    match image.get_value(PropertyIndex(property)) {
        Value::I32(value) => value,
        _ => 0,
    }
}

/// Uno `BitmapImage.GetDecodePixelSize`: `DecodePixelWidth`/`DecodePixelHeight`, scaled by the
/// display scale for `DecodePixelType.Logical` (C# `Math.Round`, round-half-to-even).
fn decode_pixel_size(
    width: i32,
    height: i32,
    decode_type: i64,
    display_scale: f64,
) -> (Option<i32>, Option<i32>) {
    if width <= 0 && height <= 0 {
        return (None, None);
    }
    let mut width = width;
    let mut height = height;
    if decode_type == DECODE_PIXEL_TYPE_LOGICAL {
        if width > 0 {
            width = (f64::from(width) * display_scale).round_ties_even() as i32;
        }
        if height > 0 {
            height = (f64::from(height) * display_scale).round_ties_even() as i32;
        }
    }
    (
        (width > 0).then_some(width),
        (height > 0).then_some(height),
    )
}

/// Decodes `bytes`, scaling the frames to the requested target size when set.
fn decode_frames(
    decoder: &dyn ImageEncoderDecoder,
    bytes: &[u8],
    target_width: Option<i32>,
    target_height: Option<i32>,
) -> Result<ImageFrames, GfxError> {
    let frames = orient(decoder.decode(bytes)?, exif_orientation::jpeg_orientation(bytes));
    if target_width.is_none() && target_height.is_none() {
        return Ok(frames);
    }
    let native_width = i64::from(frames.frames()[0].width());
    let native_height = i64::from(frames.frames()[0].height());
    let (dst_width, dst_height) =
        compute_target_dimensions(native_width, native_height, target_width, target_height);
    if dst_width == native_width && dst_height == native_height {
        return Ok(frames);
    }
    let scaled: Vec<Arc<dyn Image>> = frames
        .frames()
        .iter()
        .map(|frame| {
            Arc::new(scale_image(frame.as_ref(), dst_width as u32, dst_height as u32))
                as Arc<dyn Image>
        })
        .collect();
    Ok(ImageFrames::new(
        scaled,
        frames.durations_ms().to_vec(),
        frames.loop_count(),
    ))
}

/// Uno `SkiaImageDecoder.GetImage`: the decoded frames remapped for the JPEG's EXIF orientation,
/// so the natural size is the upright one; the target size then applies to the upright image.
fn orient(frames: ImageFrames, orientation: u16) -> ImageFrames {
    if orientation <= 1 {
        return frames;
    }
    let oriented: Vec<Arc<dyn Image>> = frames
        .frames()
        .iter()
        .map(|frame| {
            let (width, height, pixels) = exif_orientation::orient_pixels(
                &frame.read_pixels(),
                frame.width() as usize,
                frame.height() as usize,
                orientation,
            );
            Arc::new(PixelImage {
                width: width as u32,
                height: height as u32,
                pixels,
            }) as Arc<dyn Image>
        })
        .collect();
    ImageFrames::new(oriented, frames.durations_ms().to_vec(), frames.loop_count())
}

/// Uno `SkiaImageDecoder.ComputeTargetDimensions`: both targets are taken as given; one target
/// scales the other by the aspect ratio with integer truncation and a 1-pixel minimum.
fn compute_target_dimensions(
    native_width: i64,
    native_height: i64,
    target_width: Option<i32>,
    target_height: Option<i32>,
) -> (i64, i64) {
    match (target_width, target_height) {
        (Some(width), Some(height)) => (i64::from(width), i64::from(height)),
        (Some(width), None) => {
            let width = i64::from(width);
            let height = ((native_height * width) / native_width).max(1);
            (width, height)
        }
        (None, Some(height)) => {
            let height = i64::from(height);
            let width = ((native_width * height) / native_height).max(1);
            (width, height)
        }
        (None, None) => (native_width, native_height),
    }
}

/// A bitmap produced in-process: EXIF-oriented frames, or frames scaled when
/// `DecodePixelWidth`/`DecodePixelHeight` request a size other than the codec's native one
/// (BGRA8888 premultiplied, as `Image::copy_pixels`).
struct PixelImage {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Image for PixelImage {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn width(&self) -> u32 {
        self.width
    }

    fn height(&self) -> u32 {
        self.height
    }

    fn copy_pixels(&self, destination: &mut [u8]) {
        destination.copy_from_slice(&self.pixels);
    }
}

/// Bilinear resample of `source` to `dst_width` x `dst_height` (premultiplied BGRA).
///
/// Uno resamples with Skia's Catmull-Rom cubic (`SkiaImageDecoder.ScaleToTargetIfNeeded`); the
/// `uno-gfx` decoder trait has no target-size entry point yet, so the scale happens here in
/// pure Rust. Pixel sizes match Uno exactly; resampling filter quality differs slightly.
fn scale_image(source: &dyn Image, dst_width: u32, dst_height: u32) -> PixelImage {
    let src_width = source.width() as usize;
    let src_height = source.height() as usize;
    let src = source.read_pixels();
    let mut pixels = vec![0u8; dst_width as usize * dst_height as usize * 4];
    let x_ratio = src_width as f64 / dst_width as f64;
    let y_ratio = src_height as f64 / dst_height as f64;
    for y in 0..dst_height as usize {
        let sy = ((y as f64 + 0.5) * y_ratio - 0.5).clamp(0.0, (src_height - 1) as f64);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(src_height - 1);
        let fy = sy - y0 as f64;
        for x in 0..dst_width as usize {
            let sx = ((x as f64 + 0.5) * x_ratio - 0.5).clamp(0.0, (src_width - 1) as f64);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(src_width - 1);
            let fx = sx - x0 as f64;
            let index = (y * dst_width as usize + x) * 4;
            for channel in 0..4 {
                let p00 = f64::from(src[(y0 * src_width + x0) * 4 + channel]);
                let p10 = f64::from(src[(y0 * src_width + x1) * 4 + channel]);
                let p01 = f64::from(src[(y1 * src_width + x0) * 4 + channel]);
                let p11 = f64::from(src[(y1 * src_width + x1) * 4 + channel]);
                let top = p00 + (p10 - p00) * fx;
                let bottom = p01 + (p11 - p01) * fx;
                pixels[index + channel] = (top + (bottom - top) * fy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    PixelImage {
        width: dst_width,
        height: dst_height,
        pixels,
    }
}

/// Clears the image's decoded state and raises `ImageFailed` when the generation still matches.
fn fail(image: &DependencyObject, generation: u64, message: &str) {
    let mut stale = false;
    image.class_data_mut::<BitmapImageData, _>(|data| {
        if data.generation != generation {
            stale = true;
            return;
        }
        data.frames = None;
        data.animated = None;
        data.pixel_width = 0;
        data.pixel_height = 0;
    });
    if !stale {
        raise_image_failed(image, message);
    }
}

fn raise_image_opened(image: &DependencyObject) {
    let snapshot: Vec<(ImageHandlerToken, ImageOpenedHandlerFn, *mut c_void)> = image
        .event_list::<BitmapImageEventList, _>(|list| {
            list.opened
                .iter()
                .map(|record| (record.token, record.handler, record.ctx))
                .collect()
        })
        .unwrap_or_default();
    for (token, handler, ctx) in snapshot {
        let still_registered = image
            .event_list::<BitmapImageEventList, _>(|list| {
                list.opened.iter().any(|record| record.token == token)
            })
            .unwrap_or(false);
        if still_registered {
            handler(ctx, image);
        }
    }
}

fn raise_image_failed(image: &DependencyObject, message: &str) {
    let snapshot: Vec<(ImageHandlerToken, ImageFailedHandlerFn, *mut c_void)> = image
        .event_list::<BitmapImageEventList, _>(|list| {
            list.failed
                .iter()
                .map(|record| (record.token, record.handler, record.ctx))
                .collect()
        })
        .unwrap_or_default();
    let args = ImageFailedEventArgs {
        error_message: message.to_string(),
    };
    for (token, handler, ctx) in snapshot {
        let still_registered = image
            .event_list::<BitmapImageEventList, _>(|list| {
                list.failed.iter().any(|record| record.token == token)
            })
            .unwrap_or(false);
        if still_registered {
            handler(ctx, image, &args);
        }
    }
}

