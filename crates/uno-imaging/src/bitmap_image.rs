//! `Microsoft.UI.Xaml.Media.Imaging.BitmapImage`: loads an `ms-appx:///` asset through the
//! host [`AssetLoader`](crate::asset_loader::AssetLoader), decodes it with `uno-gfx`'s
//! `ImageEncoderDecoder`, and raises `ImageOpened`/`ImageFailed` (LAYT-09).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Imaging/BitmapImage.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ImageSource.cs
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
//! `ImageFailed` with a diagnostic message. No clock is read and no file is opened here.

use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::Arc;

use uno_base::Strong;
use uno_gfx::{GfxError, ImageFrames};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BITMAPIMAGE_IMAGEFAILED, EVENT_BITMAPIMAGE_IMAGEOPENED,
    PROP_BITMAPIMAGE_URISOURCE, PROP_BITMAPSOURCE_PIXELHEIGHT, PROP_BITMAPSOURCE_PIXELWIDTH,
    TYPE_BITMAPIMAGE,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::Uri;

use crate::asset_loader::{self, LoadError, PendingRequest};
use crate::image_source::{BITMAP_SOURCE_VTABLE, ImageSource, normalize_ms_resource_files_uri};
use crate::ms_appx;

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
    let decoded = asset_loader::with_decoder(|decoder| decoder.decode(bytes));
    let Some(result) = decoded else {
        fail(image, generation, "no image decoder installed");
        return;
    };
    match result {
        Ok(frames) => {
            let frames = Rc::new(frames);
            let width = frames.frames()[0].width() as i32;
            let height = frames.frames()[0].height() as i32;
            let mut stale = false;
            image.class_data_mut::<BitmapImageData, _>(|data| {
                if data.generation != generation {
                    stale = true;
                    return;
                }
                data.frames = Some(frames);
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

/// Clears the image's decoded state and raises `ImageFailed` when the generation still matches.
fn fail(image: &DependencyObject, generation: u64, message: &str) {
    let mut stale = false;
    image.class_data_mut::<BitmapImageData, _>(|data| {
        if data.generation != generation {
            stale = true;
            return;
        }
        data.frames = None;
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

