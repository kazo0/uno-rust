//! Shared helpers for the `uno-imaging` integration tests: a thread-local host `AssetLoader`
//! that records requests and optionally serves `tests/assets/package`, a Skia decoder install,
//! and `ImageOpened`/`ImageFailed` counters.
#![allow(dead_code)]

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Arc;

use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_imaging::{
    AssetLoader, LoadError, complete_load, install_asset_loader, install_image_decoder,
    set_display_scale,
};
use uno_props::DependencyObject;

/// The test package root (`tests/assets/package`).
pub fn package_root() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/assets/package"
    ))
}

/// The image fixtures root (`tests/assets/images`, from plan 03-05).
pub fn images_root() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/assets/images"
    ))
}

thread_local! {
    static REQUESTS: RefCell<Vec<(u64, String)>> = const { RefCell::new(Vec::new()) };
    static AUTO_SERVE: RefCell<bool> = const { RefCell::new(false) };
    static SERVED_FROM: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static OPENED: RefCell<u32> = const { RefCell::new(0) };
    static FAILED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn test_loader(_ctx: *mut c_void, request_id: u64, path_ptr: *const u8, path_len: usize) {
    // SAFETY: the core passes a live UTF-8 path slice valid for the duration of the call.
    let path = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(path_ptr, path_len)) }
        .to_string();
    REQUESTS.with(|requests| requests.borrow_mut().push((request_id, path.clone())));
    let auto = AUTO_SERVE.with(|auto| *auto.borrow());
    if !auto {
        return;
    }
    let root = SERVED_FROM
        .with(|root| root.borrow().clone())
        .unwrap_or_else(package_root);
    let result: Result<Arc<[u8]>, LoadError> = match std::fs::read(root.join(&path)) {
        Ok(bytes) => Ok(Arc::from(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(LoadError::NotFound),
        Err(error) => Err(LoadError::Io(error.to_string())),
    };
    complete_load(request_id, result);
}

extern "C" fn count_opened(_ctx: *mut c_void, _sender: &DependencyObject) {
    OPENED.with(|count| *count.borrow_mut() += 1);
}

extern "C" fn record_failed(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &uno_imaging::ImageFailedEventArgs,
) {
    FAILED.with(|failed| failed.borrow_mut().push(args.error_message().to_string()));
}

/// Installs the Skia-backed decoder for this test thread.
pub fn install_skia_decoder() {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable");
    let factory = SkiaDrawingFactory::load(&path).expect("libSkiaSharp loads");
    install_image_decoder(factory.create_image_decoder());
}

/// Resets thread-local logs and installs the recording loader with manual completion.
pub fn reset() {
    REQUESTS.with(|requests| requests.borrow_mut().clear());
    AUTO_SERVE.with(|auto| *auto.borrow_mut() = false);
    SERVED_FROM.with(|root| *root.borrow_mut() = None);
    OPENED.with(|count| *count.borrow_mut() = 0);
    FAILED.with(|failed| failed.borrow_mut().clear());
    set_display_scale(1.0);
    install_asset_loader(AssetLoader::new(std::ptr::null_mut(), test_loader));
}

/// Switches the loader to synchronously serve files under `root` (default: the test package).
pub fn auto_serve(root: Option<PathBuf>) {
    AUTO_SERVE.with(|auto| *auto.borrow_mut() = true);
    SERVED_FROM.with(|slot| *slot.borrow_mut() = root);
}

/// Attaches the opened/failed counters to `image`.
pub fn attach_handlers(image: &DependencyObject) {
    uno_imaging::BitmapImage::add_image_opened_handler(
        image,
        count_opened,
        std::ptr::null_mut(),
        None,
    );
    uno_imaging::BitmapImage::add_image_failed_handler(
        image,
        record_failed,
        std::ptr::null_mut(),
        None,
    );
}

/// Every `(request_id, path)` the loader saw, in order.
pub fn requests() -> Vec<(u64, String)> {
    REQUESTS.with(|requests| requests.borrow().clone())
}

/// How many times `ImageOpened` fired.
pub fn opened() -> u32 {
    OPENED.with(|count| *count.borrow())
}

/// The `ImageFailed` messages, in order.
pub fn failed() -> Vec<String> {
    FAILED.with(|failed| failed.borrow().clone())
}
