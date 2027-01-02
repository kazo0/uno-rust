//! Host asset loader contract (D-18, T-03-23): `ms-appx:///` paths reach the core as bytes
//! through a host-installed callback; the core never reads files, opens sockets or blocks.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Imaging/ImageSourceHelpers.cs
//!
//! The host installs one [`AssetLoader`] per UI thread. When the core needs an asset it calls
//! the loader's `load` with a fresh request id and the normalized package-relative path; the
//! host later calls [`complete_load`] on the UI thread with the bytes or a [`LoadError`]. A
//! synchronous host (the headless host and tests) may call [`complete_load`] from inside `load`.
//!
//! Two request kinds share the one loader: image requests (the DPI scale-candidate walk) and
//! generic raw-byte requests issued with [`request_asset`] and collected with
//! [`take_asset_result`] (the `ms-appx:///` font files of D-10). Both complete through
//! [`complete_load`].
//!
//! `AssetLoader` holds an opaque `ctx` pointer that is only stored and passed back to the host
//! callback, never dereferenced here (`uno-imaging` is `forbid(unsafe_code)`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::fmt;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::sync::Arc;

use uno_base::Strong;
use uno_gfx::ImageEncoderDecoder;
use uno_props::DependencyObject;

use crate::ms_appx::PackagePath;

/// Host callback invoked for each asset request: `(ctx, request_id, path_ptr, path_len)`.
///
/// `path_ptr`/`path_len` describe a UTF-8 package-relative path valid for the duration of the
/// call only. The host answers with [`complete_load`].
pub type AssetLoadFn =
    extern "C" fn(ctx: *mut c_void, request_id: u64, path_ptr: *const u8, path_len: usize);

/// A host-installed asset loader: an opaque context pointer and the load callback.
#[derive(Clone, Copy)]
pub struct AssetLoader {
    ctx: *mut c_void,
    load: AssetLoadFn,
}

impl AssetLoader {
    /// Builds a loader from a host context pointer and its callback.
    pub fn new(ctx: *mut c_void, load: AssetLoadFn) -> Self {
        Self { ctx, load }
    }
}

/// Why the host could not supply an asset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// No file exists at the requested package path; the scale-candidate walk advances to the
    /// next candidate (or the image fails when none remains).
    NotFound,
    /// The host failed to read the asset (message for diagnostics).
    Io(String),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::NotFound => f.write_str("asset not found"),
            LoadError::Io(message) => write!(f, "asset load failed: {message}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// Who waits for an image request.
pub(crate) enum LoadOwner {
    /// A source's own open: the source, its open token and its source version then.
    Source {
        image: Strong<DependencyObject>,
        token: u64,
        version: u64,
    },
    /// A bitmap-cache load, shared by every source opening the same key.
    Cache(Rc<RefCell<crate::bitmap_image::CacheLoad>>),
}

/// An in-flight asset request: who waits for it and the ordered candidate paths still to try.
pub(crate) struct PendingRequest {
    pub(crate) owner: LoadOwner,
    pub(crate) candidates: Vec<PackagePath>,
    /// Index into `candidates` of the path currently requested.
    pub(crate) current: usize,
}

/// An in-flight asset request, dispatched when [`complete_load`] answers it.
pub(crate) enum PendingAsset {
    /// A `BitmapImage` source with a scale-candidate walk.
    Image(PendingRequest),
    /// A raw-byte request from [`request_asset`] for this path, whose outcome lands in
    /// `COMPLETED`.
    Bytes(PackagePath),
}

/// The outcome of a generic asset request.
type AssetResult = Result<Arc<[u8]>, LoadError>;

thread_local! {
    static LOADER: RefCell<Option<AssetLoader>> = const { RefCell::new(None) };
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static DECODER: ManuallyDrop<RefCell<Option<Box<dyn ImageEncoderDecoder>>>> =
        const { ManuallyDrop::new(RefCell::new(None)) };
    static DISPLAY_SCALE: Cell<f64> = const { Cell::new(1.0) };
    static NEXT_REQUEST_ID: Cell<u64> = const { Cell::new(1) };
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static PENDING: ManuallyDrop<RefCell<HashMap<u64, PendingAsset>>> =
        ManuallyDrop::new(RefCell::new(HashMap::new()));
    static COMPLETED: RefCell<HashMap<u64, AssetResult>> = RefCell::new(HashMap::new());
}

/// Installs the UI thread's asset loader, replacing any previous one.
pub fn install_asset_loader(loader: AssetLoader) {
    LOADER.with(|slot| *slot.borrow_mut() = Some(loader));
}

/// Removes the UI thread's asset loader; in-flight requests fail on their next completion.
pub fn uninstall_asset_loader() {
    LOADER.with(|slot| *slot.borrow_mut() = None);
}

/// Installs the image decoder used for every `BitmapImage` load on this thread.
pub fn install_image_decoder(decoder: Box<dyn ImageEncoderDecoder>) {
    DECODER.with(|slot| *slot.borrow_mut() = Some(decoder));
}

/// Removes the installed image decoder.
pub fn uninstall_image_decoder() {
    DECODER.with(|slot| *slot.borrow_mut() = None);
}

/// The display scale factor the DPI qualifier walk resolves against (`ResolutionScale` /
/// `RawPixelsPerViewPixel`, e.g. `1.5` for 150%). Hosts set it from the window; default `1.0`.
pub fn set_display_scale(scale: f64) {
    DISPLAY_SCALE.with(|value| value.set(scale));
}

/// The current display scale factor (see [`set_display_scale`]).
pub fn display_scale() -> f64 {
    DISPLAY_SCALE.with(|value| value.get())
}

/// Ends the image requests of an app that ends, and the loads of the bitmap cache that have no
/// result: the next app would wait for their answer, so it asks again. A late answer finds no
/// request. What [`request_asset`] asked for stays. It holds no image, and the cache of the fonts,
/// which lives on, knows its request by the number.
pub fn drop_image_requests() {
    crate::bitmap_image::drop_unfinished_loads();
    let requests: Vec<(u64, PendingAsset)> = PENDING.with(|pending| {
        pending.borrow_mut().extract_if(|_, asset| matches!(asset, PendingAsset::Image(_))).collect()
    });
    drop(requests); // after the borrow, because an image can release handlers of the app
}

pub(crate) fn next_request_id() -> u64 {
    NEXT_REQUEST_ID.with(|next| {
        let id = next.get();
        next.set(id.wrapping_add(1));
        id
    })
}

pub(crate) fn request_loader() -> Option<AssetLoader> {
    LOADER.with(|slot| *slot.borrow())
}

pub(crate) fn insert_pending(request_id: u64, request: PendingRequest) {
    PENDING.with(|pending| {
        pending
            .borrow_mut()
            .insert(request_id, PendingAsset::Image(request));
    });
}

/// Issues a generic raw-byte asset request for `path` through the installed loader.
///
/// Returns the request id, or `None` when no loader is installed. The host answers it with
/// [`complete_load`]; the outcome is collected with [`take_asset_result`]. The core never
/// probes the file system or blocks (D-18).
pub fn request_asset(path: &PackagePath) -> Option<u64> {
    let loader = request_loader()?;
    let request_id = next_request_id();
    PENDING.with(|pending| {
        pending
            .borrow_mut()
            .insert(request_id, PendingAsset::Bytes(path.clone()));
    });
    issue_load(loader, request_id, path);
    Some(request_id)
}

/// Takes the completed outcome of a [`request_asset`] request.
///
/// Returns `None` while the request is still pending (or when the id is unknown).
pub fn take_asset_result(request_id: u64) -> Option<AssetResult> {
    COMPLETED.with(|completed| completed.borrow_mut().remove(&request_id))
}

/// The package path an in-flight request asks for, or `None` when `request_id` is not pending.
///
/// The same path the loader callback receives as `path_ptr`/`path_len`; a host that forbids
/// `unsafe` (the headless host) reads it here instead of from the raw pointer. Only
/// [`ms_appx::resolve`](crate::ms_appx::resolve) output reaches it (T-03-48).
pub fn request_path(request_id: u64) -> Option<PackagePath> {
    PENDING.with(|pending| {
        pending.borrow().get(&request_id).map(|asset| match asset {
            PendingAsset::Image(request) => request.candidates[request.current].clone(),
            PendingAsset::Bytes(path) => path.clone(),
        })
    })
}

/// Calls the host loader for `path` with no borrow held, so a synchronous host may re-enter
/// [`complete_load`] from inside the callback.
pub(crate) fn issue_load(loader: AssetLoader, request_id: u64, path: &PackagePath) {
    let bytes = path.as_str().as_bytes();
    (loader.load)(loader.ctx, request_id, bytes.as_ptr(), bytes.len());
}

pub(crate) fn with_decoder<R>(f: impl FnOnce(&dyn ImageEncoderDecoder) -> R) -> Option<R> {
    DECODER.with(|slot| slot.borrow().as_deref().map(f))
}

/// Completes an in-flight asset request on the UI thread with the asset bytes or an error.
///
/// Returns `false` when `request_id` is not pending (already completed, or the image's
/// `UriSource` changed and the request was superseded).
pub fn complete_load(request_id: u64, result: Result<Arc<[u8]>, LoadError>) -> bool {
    let pending = PENDING.with(|pending| pending.borrow_mut().remove(&request_id));
    let Some(pending) = pending else {
        return false;
    };
    match pending {
        PendingAsset::Image(pending) => crate::bitmap_image::handle_load_result(pending, result),
        PendingAsset::Bytes(_) => {
            COMPLETED.with(|completed| {
                completed.borrow_mut().insert(request_id, result);
            });
        }
    }
    true
}
