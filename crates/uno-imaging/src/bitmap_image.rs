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
//! `UriSource` is stored in the class data (a `Windows.Foundation.Uri` has no `Value` variant).
//! The source opens only while something subscribes to it (`image_source::subscribe`): the URI is
//! normalized, resolved to a package path, and the host loader is asked for the candidate path. A
//! `NotFound` completion advances the DPI scale-candidate walk; a successful completion decodes
//! through the installed decoder. Any resolve, IO or decode failure is an error result. An open's
//! result is published (`PixelWidth`/`PixelHeight`, then `ImageOpened` or `ImageFailed`, once per
//! source version as WinUI raises it once per source) and then delivered to the subscribers. No
//! clock is read and no file is opened here: an `ms-appdata:///` source is read through the host's
//! `read_file` slot (`ms_appdata`, 06-08).
//!
//! URI loads go through Uno's bitmap cache unless it is disabled or `CreateOptions` has
//! `IgnoreImageCache`: one load per key (URI, decode size, display scale) is shared by every
//! source opening it, its result is the cache's (never released by a source) and a failed load is
//! evicted, as is a file with a later frame that cannot be decoded (`fail_playback`). A stream
//! (`set_source`) is decoded on the UI thread from a posted work item when the
//! source opens; Uno decodes it on a worker thread and applies it from a dispatched continuation.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::Arc;

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_gfx::{GfxError, Image, ImageEncoderDecoder, ImageFrames};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BITMAPIMAGE_IMAGEFAILED, EVENT_BITMAPIMAGE_IMAGEOPENED, PROP_BITMAPIMAGE_CREATEOPTIONS,
    PROP_BITMAPIMAGE_DECODEPIXELHEIGHT, PROP_BITMAPIMAGE_DECODEPIXELTYPE,
    PROP_BITMAPIMAGE_DECODEPIXELWIDTH, PROP_BITMAPIMAGE_URISOURCE,
    PROP_BITMAPSOURCE_PIXELHEIGHT, PROP_BITMAPSOURCE_PIXELWIDTH, TYPE_BITMAPIMAGE,
};
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::Uri;

use crate::asset_loader::{self, LoadError, LoadOwner, PendingRequest};
use crate::exif_orientation;
use crate::image_data::{ImageData, ImageSurface};
use crate::image_source::{
    self, BITMAP_SOURCE_VTABLE, ImageSource, SourceCore, normalize_ms_resource_files_uri,
};
use crate::ms_appx;

/// `DecodePixelType.Physical` (API-model enum value 0, the default).
const DECODE_PIXEL_TYPE_PHYSICAL: i64 = 0;
/// `DecodePixelType.Logical` (API-model enum value 1).
const DECODE_PIXEL_TYPE_LOGICAL: i64 = 1;
/// `BitmapCreateOptions.IgnoreImageCache` (API-model enum value 8).
const CREATE_OPTIONS_IGNORE_IMAGE_CACHE: i64 = 8;
/// Uno `FeatureConfiguration.Image.MaxBitmapImageCacheCount`.
const MAX_BITMAP_IMAGE_CACHE_COUNT: usize = 100;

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
    /// Uno `FeatureConfiguration.Image.EnableBitmapImageCache` (default on).
    static ENABLE_BITMAP_IMAGE_CACHE: Cell<bool> = const { Cell::new(true) };
    /// Uno `_bitmapImageCache`: least recently used first.
    /// Thread end: only pictures go. The sources that wait are weak references.
    static CACHE: RefCell<Vec<(CacheKey, Rc<RefCell<CacheLoad>>)>> = const { RefCell::new(Vec::new()) };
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
    /// The bytes given to `set_source` (Uno clones the stream, so the app's may be disposed).
    stream: Option<Arc<[u8]>>,
    /// Subscriptions and the decoded data (Uno `ImageSource` state).
    core: SourceCore,
    /// The source version `ImageOpened` was raised for (Uno `_imageOpenedVersion`).
    image_opened_version: Option<u64>,
}

/// Runs `f` on the subscription state of a `BitmapImage`; `None` for any other object.
pub(crate) fn with_core<R>(source: &DependencyObject, f: impl FnOnce(&mut SourceCore) -> R) -> Option<R> {
    source.class_data_mut::<BitmapImageData, _>(|data| f(&mut data.core))
}

/// Uno `BitmapImageCacheKey` (URI, decode width, decode height) plus the display scale the
/// scale-qualified asset was resolved for (Uno keys by the resolved path).
type CacheKey = (String, Option<i32>, Option<i32>, u64);

/// A cached load (Uno's `Task<ImageData>` in `_bitmapImageCache`).
pub(crate) struct CacheLoad {
    target: (Option<i32>, Option<i32>),
    result: Option<ImageData>,
    waiters: Vec<Waiter>,
}

/// A source waiting for a cached load: its open token and source version.
struct Waiter {
    source: Weak<DependencyObject>,
    token: u64,
    version: u64,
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

/// The read-only `BitmapSource.PixelWidth`/`PixelHeight` are 0 until an open publishes its size.
fn bitmap_image_default_value(_image: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_BITMAPSOURCE_PIXELWIDTH | PROP_BITMAPSOURCE_PIXELHEIGHT => Some(Value::I32(0)),
        _ => None,
    }
}

/// Uno `FeatureConfiguration.Image.EnableBitmapImageCache`.
pub fn enable_bitmap_image_cache() -> bool {
    ENABLE_BITMAP_IMAGE_CACHE.with(Cell::get)
}

/// Sets [`enable_bitmap_image_cache`].
pub fn set_enable_bitmap_image_cache(enabled: bool) {
    ENABLE_BITMAP_IMAGE_CACHE.with(|value| value.set(enabled));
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

    /// Sets `UriSource` from an already-parsed URI (Uno `OnUriSourceChanged`): normalizes the
    /// URI, drops the previous image data and opens the new source for the subscribers.
    pub fn set_uri_source(image: &Strong<DependencyObject>, uri: Option<Uri>) {
        let normalized = uri.map(normalize_source_uri);
        let changed = image
            .class_data::<BitmapImageData, _>(|data| data.uri_source != normalized)
            .unwrap_or(true);
        if !changed {
            return;
        }
        with_core(image, SourceCore::release_image_data);
        image.class_data_mut::<BitmapImageData, _>(|data| data.uri_source = normalized);
        image_source::invalidate_source(image);
        image_source::raise_invalidated(image);
    }

    /// Sets `UriSource` from a source string through `ImageSource.TryCreateUriFromString`; an
    /// empty or invalid string clears the source, as Uno's `InitFromUri(null)` does.
    pub fn set_uri_source_from_string(image: &Strong<DependencyObject>, url: Option<&str>) {
        let uri = url.and_then(ImageSource::try_create_uri_from_string);
        Self::set_uri_source(image, uri);
    }

    /// `BitmapSource.SetSource`/`SetSourceAsync` (Uno `SetSourceCore` + `ForceLoad`): the
    /// stream's bytes replace the image data and are opened with a subscription of the call's
    /// own, so they open even when nothing displays the source. The decode runs on the next pump,
    /// which raises `ImageOpened` or `ImageFailed` (the completion `SetSourceAsync` awaits). The
    /// core has no stream type: the host passes the bytes, which the source keeps to decode them
    /// again after a release. `UriSource` is left as it is, as in `SetSourceCore`.
    pub fn set_source(image: &Strong<DependencyObject>, bytes: &[u8]) {
        image.class_data_mut::<BitmapImageData, _>(|data| data.stream = Some(Arc::from(bytes)));
        image_source::force_load(image);
    }

    /// Uno `ImageSource.Dispose`: drops what the source decoded; what still displays it keeps
    /// its pixels until the source is opened again for it.
    pub fn dispose(image: &Strong<DependencyObject>) {
        image_source::dispose(image);
    }

    /// WinUI `CBitmapImage::OnDownloadImageAvailableImpl` for a frame that failed: a later frame of the
    /// animated `surface` cannot be decoded, so the source has an error in place of it, with
    /// `ImageFailed` and a pixel size of 0. The bitmap cache loads the file again for the next source.
    ///
    /// An `Image` that plays the surface calls this. Nothing happens when the source has another surface
    /// by now, or none: another `Image` was first, or the source was changed. The event runs code of the
    /// app, so the caller borrows no data of an object.
    pub fn fail_playback(source: &Strong<DependencyObject>, surface: &Rc<ImageSurface>) {
        let open = with_core(source, |core| Some((core.begin_failed_open(surface)?, core.source_version)));
        let Some((token, version)) = open.flatten() else {
            return;
        };
        CACHE.with(|cache| {
            cache.borrow_mut().retain(|(_, entry)| {
                !entry.borrow().result.as_ref().is_some_and(|data| data.same_surface(Some(surface)))
            });
        });
        finish(source, token, version, error_data("image could not be decoded"));
    }

    /// Uno `IsOpened`: whether the source holds decoded data.
    pub fn is_opened(image: &DependencyObject) -> bool {
        with_core(image, |core| core.image_data.has_data()).unwrap_or(false)
    }

    /// What the source delivers to its subscribers now (the surface Uno tests read through a
    /// probe subscription).
    pub fn image_data(image: &DependencyObject) -> ImageData {
        with_core(image, |core| core.image_data.clone()).unwrap_or_default()
    }

    /// Uno `ReleasedPixelSize`: the pixel size of what the source released because nothing
    /// displayed it, until it opens again or changes.
    pub fn released_pixel_size(image: &DependencyObject) -> Option<(u32, u32)> {
        with_core(image, |core| core.released_pixel_size).flatten()
    }

    /// Uno `SourceVersion`: changes when what the source shows changes.
    pub fn source_version(image: &DependencyObject) -> u64 {
        with_core(image, |core| core.source_version).unwrap_or(0)
    }

    /// Uno `GetCachedImageDataTaskForTesting`: the identity of the cache entry for a URI and
    /// decode size, if one is stored.
    pub fn cached_entry_for_testing(
        uri: &str,
        decode_width: Option<i32>,
        decode_height: Option<i32>,
    ) -> Option<usize> {
        let uri = ImageSource::try_create_uri_from_string(uri).map(normalize_source_uri)?;
        let key = (
            uri.to_string(),
            decode_width,
            decode_height,
            asset_loader::display_scale().to_bits(),
        );
        CACHE.with(|cache| {
            cache
                .borrow()
                .iter()
                .find(|(stored, _)| *stored == key)
                .map(|(_, entry)| Rc::as_ptr(entry) as usize)
        })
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

    /// The still picture or the opened animated file, or `None` before a successful load, after a
    /// failure or once released. The frames of an animated file have its own size, also with
    /// `DecodePixelWidth` ([`ImageSurface::first_picture`] has the drawn one).
    pub fn image_frames(image: &DependencyObject) -> Option<Rc<ImageFrames>> {
        with_core(image, |core| core.image_data.surface().and_then(|surface| surface.frames()))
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

/// Uno `BitmapImage.TryOpenSourceAsync` for the open `token`: the URI (through the cache unless
/// it is off or ignored), else the stream, else nothing.
pub(crate) fn try_open(source: &Strong<DependencyObject>, token: u64) {
    let Some((uri, stream, version)) = source.class_data::<BitmapImageData, _>(|data| {
        (data.uri_source.clone(), data.stream.clone(), data.core.source_version)
    }) else {
        return;
    };
    if let Some(uri) = uri {
        open_uri(source, token, version, &uri.to_string());
    } else if let Some(bytes) = stream {
        // Uno decodes the stream on a worker thread and applies it from a dispatched
        // continuation: here the decode itself is posted, so `SetSourceAsync` returns first.
        STREAM_OPENS.with(|opens| {
            opens.borrow_mut().push_back(StreamOpen {
                source: source.downgrade(),
                token,
                version,
                bytes,
            });
        });
        let posted = DispatcherQueue::get_for_current_thread().is_some_and(|queue| {
            queue.try_enqueue(DispatcherQueuePriority::Normal, run_stream_open, std::ptr::null_mut())
        });
        if !posted {
            run_stream_open(std::ptr::null_mut());
        }
    } else {
        image_source::complete(source, token, ImageData::Empty);
    }
}

/// A stream open waiting for its decode.
struct StreamOpen {
    source: Weak<DependencyObject>,
    token: u64,
    version: u64,
    bytes: Arc<[u8]>,
}

thread_local! {
    static STREAM_OPENS: RefCell<std::collections::VecDeque<StreamOpen>> =
        const { RefCell::new(std::collections::VecDeque::new()) };
}

/// Decodes the oldest posted stream open; one superseded meanwhile decodes nothing.
extern "C" fn run_stream_open(_ctx: *mut c_void) {
    let Some(open) = STREAM_OPENS.with(|opens| opens.borrow_mut().pop_front()) else {
        return;
    };
    let Some(source) = open.source.upgrade() else {
        return;
    };
    if !with_core(&source, |core| core.is_current_open(open.token)).unwrap_or(false) {
        return;
    }
    let (width, height) = decode_target(&source);
    let data = decode(&open.bytes, width, height, false);
    finish(&source, open.token, open.version, data);
}

fn decode_target(image: &DependencyObject) -> (Option<i32>, Option<i32>) {
    let decode_type = match image.get_value(PropertyIndex(PROP_BITMAPIMAGE_DECODEPIXELTYPE)) {
        Value::Enum(value) => value,
        _ => DECODE_PIXEL_TYPE_PHYSICAL,
    };
    decode_pixel_size(
        i32_property(image, PROP_BITMAPIMAGE_DECODEPIXELWIDTH),
        i32_property(image, PROP_BITMAPIMAGE_DECODEPIXELHEIGHT),
        decode_type,
        asset_loader::display_scale(),
    )
}

fn uses_cache(image: &DependencyObject) -> bool {
    let options = match image.get_value(PropertyIndex(PROP_BITMAPIMAGE_CREATEOPTIONS)) {
        Value::Enum(value) => value,
        _ => 0,
    };
    enable_bitmap_image_cache() && options & CREATE_OPTIONS_IGNORE_IMAGE_CACHE == 0
}

fn open_uri(source: &Strong<DependencyObject>, token: u64, version: u64, uri: &str) {
    if !uses_cache(source) {
        start_request(
            uri,
            LoadOwner::Source {
                image: source.clone(),
                token,
                version,
            },
        );
        return;
    }
    let target = decode_target(source);
    let key = (
        uri.to_string(),
        target.0,
        target.1,
        asset_loader::display_scale().to_bits(),
    );
    let entry = match cache_lookup(&key) {
        Some(entry) => entry,
        None => {
            // A cached load is shared by every source opening the key, so a requester's cancel
            // never stops it (WinUI ImageCache::OnRequestReleasing).
            let entry = Rc::new(RefCell::new(CacheLoad {
                target,
                result: None,
                waiters: Vec::new(),
            }));
            CACHE.with(|cache| {
                let mut cache = cache.borrow_mut();
                cache.push((key, Rc::clone(&entry)));
                if cache.len() > MAX_BITMAP_IMAGE_CACHE_COUNT {
                    cache.remove(0);
                }
            });
            start_request(uri, LoadOwner::Cache(Rc::clone(&entry)));
            entry
        }
    };
    let result = entry.borrow().result.clone();
    match result {
        // A completed entry publishes before the open returns (Uno's synchronous await).
        Some(data) => finish(source, token, version, data),
        None => entry.borrow_mut().waiters.push(Waiter {
            source: source.downgrade(),
            token,
            version,
        }),
    }
}

/// Takes the loads without a result out of the cache. They hold no source, so this runs no code of
/// the app.
pub(crate) fn drop_unfinished_loads() {
    CACHE.with(|cache| cache.borrow_mut().retain(|(_, load)| load.borrow().result.is_some()));
}

/// The stored entry for `key`, most recently used now; a failed load is a miss (and dropped), so
/// a retry loads again.
fn cache_lookup(key: &CacheKey) -> Option<Rc<RefCell<CacheLoad>>> {
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let index = cache.iter().position(|(stored, _)| stored == key)?;
        let (stored, entry) = cache.remove(index);
        if entry
            .borrow()
            .result
            .as_ref()
            .is_some_and(ImageData::is_error)
        {
            return None;
        }
        cache.push((stored, Rc::clone(&entry)));
        Some(entry)
    })
}

/// Issues the host request for `uri`, or completes `owner` with the error that prevents it.
fn start_request(uri: &str, owner: LoadOwner) {
    if crate::ms_appdata::is_ms_appdata(uri) {
        // A file the app wrote under ApplicationData: read through the host, completed on the
        // next pump (no scale-candidate walk; WinUI applies qualifiers to package files only).
        let request_id = asset_loader::next_request_id();
        asset_loader::insert_pending(
            request_id,
            PendingRequest {
                owner,
                candidates: Vec::new(),
                current: 0,
            },
        );
        crate::ms_appdata::load(uri, request_id);
        return;
    }
    let path = match ms_appx::resolve(uri) {
        Ok(path) => path,
        Err(error) => {
            deliver(owner, error_data(&format!("unsupported or invalid image URI: {error}")));
            return;
        }
    };
    let Some(loader) = asset_loader::request_loader() else {
        deliver(owner, error_data("no asset loader installed"));
        return;
    };
    let request_id = asset_loader::next_request_id();
    let candidates = ms_appx::scale_candidates(&path, asset_loader::display_scale());
    let first = candidates[0].clone();
    asset_loader::insert_pending(
        request_id,
        PendingRequest {
            owner,
            candidates,
            current: 0,
        },
    );
    asset_loader::issue_load(loader, request_id, &first);
}

fn error_data(message: &str) -> ImageData {
    ImageData::Error(Rc::from(message))
}

/// Called by `complete_load` with the pending request removed from the registry.
pub(crate) fn handle_load_result(pending: PendingRequest, result: Result<Arc<[u8]>, LoadError>) {
    let PendingRequest {
        owner,
        candidates,
        current,
    } = pending;
    if let LoadOwner::Source { image, token, .. } = &owner
        && !with_core(image, |core| core.is_current_open(*token)).unwrap_or(false)
    {
        // The source changed while the request was in flight: nothing decodes for it.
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
                        owner,
                        candidates,
                        current: next,
                    },
                );
                asset_loader::issue_load(loader, request_id, &path);
            } else {
                deliver(owner, error_data("image was not found in the app package"));
            }
        }
        Err(LoadError::Io(message)) => {
            deliver(owner, error_data(&format!("image could not be loaded: {message}")));
        }
        Ok(bytes) => {
            let data = match &owner {
                LoadOwner::Source { image, .. } => {
                    let (width, height) = decode_target(image);
                    decode(&bytes, width, height, false)
                }
                LoadOwner::Cache(entry) => {
                    let (width, height) = entry.borrow().target;
                    decode(&bytes, width, height, true)
                }
            };
            deliver(owner, data);
        }
    }
}

/// Hands a load's result to who waits for it: the source's open, or every waiter of a cached
/// load (a failed one is evicted while it is still the stored entry).
fn deliver(owner: LoadOwner, data: ImageData) {
    match owner {
        LoadOwner::Source {
            image,
            token,
            version,
        } => finish(&image, token, version, data),
        LoadOwner::Cache(entry) => {
            if data.is_error() {
                CACHE.with(|cache| {
                    cache
                        .borrow_mut()
                        .retain(|(_, stored)| !Rc::ptr_eq(stored, &entry));
                });
            }
            let waiters = {
                let mut load = entry.borrow_mut();
                load.result = Some(data.clone());
                std::mem::take(&mut load.waiters)
            };
            for waiter in waiters {
                if let Some(source) = waiter.source.upgrade() {
                    finish(&source, waiter.token, waiter.version, data.clone());
                }
            }
        }
    }
}

/// Publishes an open's result and, unless superseded meanwhile, delivers it.
fn finish(source: &Strong<DependencyObject>, token: u64, version: u64, data: ImageData) {
    if let Some(data) = publish(source, token, version, data) {
        image_source::complete(source, token, data);
    }
}

/// Uno `BitmapImage.Publish`: takes the pixel size of an open's result and raises its event.
/// Setting the size runs property-changed handlers, which may change the source: that supersedes
/// the open, which then raises nothing and releases what it owns. Returns `None` when superseded.
fn publish(source: &Strong<DependencyObject>, token: u64, version: u64, data: ImageData) -> Option<ImageData> {
    let superseded = |data: &ImageData| {
        let current = with_core(source, |core| core.is_current_open(token)).unwrap_or(false);
        if !current {
            data.release_surface();
        }
        !current
    };
    if superseded(&data) {
        return None;
    }
    let size = match &data {
        ImageData::Error(_) => Some((0, 0)),
        ImageData::Surface { surface, .. } => {
            let (width, height) = surface.size();
            Some((width as i32, height as i32))
        }
        ImageData::Empty => None,
    };
    if let Some((width, height)) = size {
        let _ = source.set_value_internal(PropertyIndex(PROP_BITMAPSOURCE_PIXELWIDTH), Value::I32(width));
        if superseded(&data) {
            return None;
        }
        let _ = source.set_value_internal(PropertyIndex(PROP_BITMAPSOURCE_PIXELHEIGHT), Value::I32(height));
    }
    if superseded(&data) {
        return None;
    }
    match &data {
        ImageData::Error(message) => raise_image_failed(source, message),
        ImageData::Surface { .. } => {
            // WinUI raises ImageOpened once per source (CImageSource::FireImageOpened).
            let first = source
                .class_data_mut::<BitmapImageData, _>(|state| {
                    let first = state.image_opened_version != Some(version);
                    state.image_opened_version = Some(version);
                    first
                })
                .unwrap_or(false);
            if first {
                raise_image_opened(source);
            }
        }
        ImageData::Empty => {}
    }
    Some(data)
}

/// Decodes `bytes` into a surface, scaled to the target size when set, or an error.
fn decode(bytes: &[u8], width: Option<i32>, height: Option<i32>, shared: bool) -> ImageData {
    let Some(result) = asset_loader::with_decoder(|decoder| decode_frames(decoder, bytes, width, height)) else {
        return error_data("no image decoder installed");
    };
    match result.and_then(|(frames, target)| ImageSurface::new(frames, target, bytes.len())) {
        Ok(surface) => ImageData::Surface { surface, shared },
        Err(GfxError::TooLarge) => error_data("image header exceeds the decode caps"),
        Err(_) => error_data("image could not be decoded"),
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

/// Decodes `bytes`. A still image is scaled to the requested target size; an animated one comes with
/// the size, and who shows a frame scales it.
fn decode_frames(
    decoder: &dyn ImageEncoderDecoder,
    bytes: &[u8],
    target_width: Option<i32>,
    target_height: Option<i32>,
) -> Result<(ImageFrames, Option<(u32, u32)>), GfxError> {
    let frames = orient(decoder.decode(bytes)?, exif_orientation::jpeg_orientation(bytes))?;
    if target_width.is_none() && target_height.is_none() {
        return Ok((frames, None));
    }
    let first = frames.first_picture()?;
    let native_width = i64::from(first.width());
    let native_height = i64::from(first.height());
    // A zero-sized frame would divide by zero in the aspect ratio and underflow in the scaler.
    if native_width == 0 || native_height == 0 {
        return Err(GfxError::Decode);
    }
    let (dst_width, dst_height) =
        compute_target_dimensions(native_width, native_height, target_width, target_height);
    if dst_width == native_width && dst_height == native_height {
        return Ok((frames, None));
    }
    // One target scales the other by the (untrusted) aspect ratio: apply the same cap the
    // decoder applies to the native size before allocating a scaled picture (WR-04).
    let (Ok(dst_width), Ok(dst_height)) = (u32::try_from(dst_width), u32::try_from(dst_height)) else {
        return Err(GfxError::TooLarge);
    };
    uno_gfx::check_image_caps(dst_width, dst_height, frames.len() > 1)?;
    if frames.len() > 1 {
        return Ok((frames, Some((dst_width, dst_height))));
    }
    let scaled = scale_image(first.as_ref(), dst_width, dst_height);
    Ok((ImageFrames::still(Arc::new(scaled)), None))
}

/// Uno `SkiaImageDecoder.GetImage`: the decoded picture remapped for the JPEG's EXIF orientation,
/// so the natural size is the upright one; the target size then applies to the upright image. A JPEG
/// has one frame.
fn orient(frames: ImageFrames, orientation: u16) -> Result<ImageFrames, GfxError> {
    if orientation <= 1 || frames.len() > 1 {
        return Ok(frames);
    }
    let picture = frames.first_picture()?;
    let (width, height, pixels) = exif_orientation::orient_pixels(
        &picture.read_pixels(),
        picture.width() as usize,
        picture.height() as usize,
        orientation,
    );
    Ok(ImageFrames::still(Arc::new(PixelImage {
        width: width as u32,
        height: height as u32,
        pixels,
    })))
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

/// A bitmap produced in-process: an EXIF-oriented picture, or one scaled when
/// `DecodePixelWidth`/`DecodePixelHeight` request a size other than the codec's native one
/// (BGRA8888 premultiplied, as `Image::copy_pixels`).
pub(crate) struct PixelImage {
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
///
/// An animated image is scaled at each frame change, so this has to be fast: each step is the same as
/// for a single pixel, but the columns are computed once and a source row is blended once.
pub(crate) fn scale_image(source: &dyn Image, dst_width: u32, dst_height: u32) -> PixelImage {
    /// A wide picture is scaled in strips, so that the numbers of a row stay small beside its pixels.
    const STRIP: u32 = 2048;
    let src_width = source.width() as usize;
    let src_pixels = source.read_pixels();
    let (src, _) = src_pixels.as_chunks::<4>();
    let mut pixels = vec![0u8; dst_width as usize * dst_height as usize * 4];
    let (dst, _) = pixels.as_chunks_mut::<4>();
    for left in (0..dst_width).step_by(STRIP as usize) {
        let columns: Vec<_> =
            neighbours(src_width, dst_width, left..dst_width.min(left.saturating_add(STRIP))).collect();
        let blend_columns = |row: usize, blended: &mut Vec<[f64; 4]>| {
            let row = &src[row * src_width..][..src_width];
            blended.clear();
            blended.extend(columns.iter().map(|&(x0, x1, fx)| {
                let (p0, p1) = (row[x0].map(f64::from), row[x1].map(f64::from));
                std::array::from_fn(|channel| p0[channel] + (p1[channel] - p0[channel]) * fx)
            }));
        };
        // The two source rows around the target row, each with its number.
        let mut top = (usize::MAX, Vec::with_capacity(columns.len()));
        let mut bottom = (usize::MAX, Vec::with_capacity(columns.len()));
        let rows = neighbours(source.height() as usize, dst_height, 0..dst_height);
        for (row, (y0, y1, fy)) in dst.chunks_exact_mut(dst_width as usize).zip(rows) {
            if bottom.0 == y0 {
                std::mem::swap(&mut top, &mut bottom);
            }
            for (held, wanted) in [(&mut top, y0), (&mut bottom, y1)] {
                if held.0 != wanted {
                    blend_columns(wanted, &mut held.1);
                    held.0 = wanted;
                }
            }
            for ((pixel, top), bottom) in row[left as usize..].iter_mut().zip(&top.1).zip(&bottom.1) {
                *pixel = std::array::from_fn(|channel| to_byte(top[channel] + (bottom[channel] - top[channel]) * fy));
            }
        }
    }
    PixelImage {
        width: dst_width,
        height: dst_height,
        pixels,
    }
}

/// For each of the `places` out of `dst`: the two of `src` that it lies between, and how far it is
/// from the first.
fn neighbours(src: usize, dst: u32, places: std::ops::Range<u32>) -> impl Iterator<Item = (usize, usize, f64)> {
    let ratio = src as f64 / f64::from(dst);
    places.map(move |place| {
        let at = ((f64::from(place) + 0.5) * ratio - 0.5).clamp(0.0, (src - 1) as f64);
        let first = at.floor() as usize;
        (first, (first + 1).min(src - 1), at - first as f64)
    })
}

/// `value.round().clamp(0.0, 255.0) as u8` for a value from 0 to 255, give or take the error of the last
/// digit. `round` is a call into the C library for each byte, which is slow.
fn to_byte(value: f64) -> u8 {
    // From here on a number has no digits after the point, so the sum is rounded to a whole number,
    // which its lowest bits are. In the middle between two it takes the even one, `round` the larger.
    const WHOLE: f64 = (1u64 << 52) as f64;
    let sum = value + WHOLE;
    (sum.to_bits() as u8).wrapping_add(u8::from(value - (sum - WHOLE) == 0.5))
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
        if still_registered
            && let Some(_nested) = handler_nesting::enter(
                Raised::Text("The handlers of BitmapImage.ImageOpened keep calling each other."),
                handler as usize,
                ctx.addr(),
                Some(image),
                Listener::App,
            )
        {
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
        if still_registered
            && let Some(_nested) = handler_nesting::enter(
                Raised::Text("The handlers of BitmapImage.ImageFailed keep calling each other."),
                handler as usize,
                ctx.addr(),
                Some(image),
                Listener::App,
            )
        {
            handler(ctx, image, &args);
        }
    }
}

