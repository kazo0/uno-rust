//! Settings, committed fonts and package assets shared by the headless and desktop hosts.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Headless

#![deny(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_gfx::GfxError;
use uno_gfx_skia::SkiaFontProvider;
use uno_imaging::{
    AssetLoader, LoadError, PackagePath, complete_load, install_asset_loader,
    install_package_bytes_provider,
};
use uno_text::{FontSource, install_font_provider, install_font_source, reset_font_cache};

/// Failure while installing fonts or the package loader.
#[derive(Debug)]
pub enum SetupError {
    /// The Skia font provider failed to load.
    Skia(GfxError),
    /// A font file or the package root could not be read.
    Io(std::io::Error),
}

impl fmt::Display for SetupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Skia(error) => write!(f, "skia: {error}"),
            Self::Io(error) => write!(f, "i/o: {error}"),
        }
    }
}

impl std::error::Error for SetupError {}

impl From<GfxError> for SetupError {
    fn from(error: GfxError) -> Self {
        Self::Skia(error)
    }
}

impl From<std::io::Error> for SetupError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// The committed font files (D-08), in the oracle's registration order: Open Sans, then the
/// SPIKE-05 Noto set. The headless host reads them from the repository (a host crate may read
/// files; the core never does, D-18) and never consults system fonts (T-03-37).
const COMMITTED_FONTS: [&str; 7] = [
    "spikes/s01-skia-capi/assets/OpenSans-Regular.ttf",
    "spikes/s05-text/fonts/NotoSans-Regular.ttf",
    "spikes/s05-text/fonts/NotoSansArabic-Regular.ttf",
    "spikes/s05-text/fonts/NotoSansDevanagari-Regular.ttf",
    "spikes/s05-text/fonts/NotoSansSC-VF.ttf",
    "spikes/s05-text/fonts/NotoSansThai-Regular.ttf",
    "spikes/s05-text/fonts/NotoColorEmoji-Regular.ttf",
];

/// Installs the committed font collection and the Skia font provider on the current UI thread
/// (D-08): the headless host's default font environment, shared with the Win32 host's
/// `--committed-fonts` captures.
pub fn install_committed_fonts() -> Result<(), SetupError> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut fonts = Vec::with_capacity(COMMITTED_FONTS.len());
    for relative in COMMITTED_FONTS {
        fonts.push(std::fs::read(root.join(relative))?);
    }
    let provider = SkiaFontProvider::load_default()?;
    reset_font_cache();
    install_font_provider(Arc::new(provider));
    install_font_source(FontSource::committed(fonts));
    Ok(())
}

thread_local! {
    /// The canonical package root the asset loader reads under (T-03-48).
    static PACKAGE_ROOT: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    /// Package font files read inline (see [`package_font_bytes`]), by canonical path.
    static PACKAGE_FONTS: RefCell<HashMap<PathBuf, &'static [u8]>> = RefCell::new(HashMap::new());
    /// Whether [`package_font_bytes`] is registered on this thread (registration is append-only).
    static PACKAGE_FONTS_INSTALLED: Cell<bool> = const { Cell::new(false) };
    /// Loads read by the asset loader, completed on the next pump of this thread.
    static COMPLETIONS: RefCell<Vec<(u64, AssetResult)>> = const { RefCell::new(Vec::new()) };
}

type AssetResult = Result<Arc<[u8]>, LoadError>;

/// The default package root for goldens: the repository's test package (`tests/assets/package`).
/// In-repo hosts, including the Win32 catalog, share this package and its symbol font.
pub fn default_package_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/assets/package")
}

/// Reads `relative` (a `PackagePath` from the `ms-appx` resolver, which never contains `..`)
/// under `root`, and refuses any path whose canonical form leaves the canonical root (T-03-48).
fn read_package_file(root: &Path, relative: &str) -> AssetResult {
    let joined = root.join(relative);
    let canonical = match joined.canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(LoadError::NotFound),
        Err(error) => return Err(LoadError::Io(error.to_string())),
    };
    if !canonical.starts_with(root) {
        return Err(LoadError::Io("path leaves the package root".to_string()));
    }
    match std::fs::read(&canonical) {
        Ok(bytes) => Ok(Arc::from(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(LoadError::NotFound),
        Err(error) => Err(LoadError::Io(error.to_string())),
    }
}

/// The asset loader callback: reads the requested package file now and completes the request on
/// the next pump of this (the pumping) thread, so an image opens asynchronously, as in Uno, yet
/// deterministically (D-07). The path comes from `uno_imaging::request_path`, never from the raw
/// pointer (this crate is `deny(unsafe_code)`).
extern "C" fn load_package_asset(_ctx: *mut std::ffi::c_void, request_id: u64, _ptr: *const u8, _len: usize) {
    let Some(path) = uno_imaging::request_path(request_id) else {
        return;
    };
    let result = PACKAGE_ROOT.with(|root| match root.borrow().as_deref() {
        Some(root) => read_package_file(root, path.as_str()),
        None => Err(LoadError::NotFound),
    });
    COMPLETIONS.with(|completions| completions.borrow_mut().push((request_id, result)));
    if let Some(queue) = DispatcherQueue::get_for_current_thread() {
        queue.try_enqueue(DispatcherQueuePriority::Normal, complete_package_loads, std::ptr::null_mut());
    }
}

extern "C" fn complete_package_loads(_ctx: *mut std::ffi::c_void) {
    let completed = COMPLETIONS.with(|completions| std::mem::take(&mut *completions.borrow_mut()));
    for (request_id, result) in completed {
        complete_load(request_id, result);
    }
}

/// Applies OS-style system settings and the text scale through the one path every host and the
/// catalog settings page use (D-04, A11Y-02): installs `settings` as the thread's provider,
/// notifies the core (HighContrast dictionaries are updated in place, live `ThemeResource`
/// references re-resolve), then sets the text scale, which re-measures live text when it
/// changes. The Win32 host calls this on `WM_SETTINGCHANGE` with what it read from the OS.
pub fn apply_system_settings(
    settings: Arc<dyn uno_styling::SystemSettingsProvider>,
    text_scale: f32,
) {
    uno_styling::install_system_settings(settings);
    uno_styling::notify_system_settings_changed();
    uno_text::set_text_scale_factor(text_scale);
}

/// Installs the package-root asset loader on this thread, rooted at `root` (canonicalized). Loads
/// complete through the thread's `DispatcherQueue` on its next pump (shared with the Win32 host).
pub fn install_package_loader(root: &Path) -> Result<(), SetupError> {
    let canonical = root.canonicalize()?;
    PACKAGE_ROOT.with(|slot| *slot.borrow_mut() = Some(canonical));
    COMPLETIONS.with(|completions| completions.borrow_mut().clear());
    install_asset_loader(AssetLoader::new(std::ptr::null_mut(), load_package_asset));
    if !PACKAGE_FONTS_INSTALLED.with(|installed| installed.replace(true)) {
        install_package_bytes_provider(std::ptr::null_mut(), package_font_bytes);
    }
    Ok(())
}

/// Serves font files under the package root synchronously, as Uno's
/// `FontDetailsCache.LoadFontFileAsync` reads `ms-appx:///` fonts "inline on purpose" so the
/// first layout already measures with them (Uno's symbols font,
/// `FeatureConfiguration.Font.SymbolsFont`, is one). Images keep the asynchronous loader.
fn package_font_bytes(_ctx: *mut std::ffi::c_void, path: &PackagePath) -> Option<&'static [u8]> {
    let extension = Path::new(path.as_str()).extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(extension.as_str(), "ttf" | "otf" | "ttc" | "otc" | "woff" | "woff2") {
        return None;
    }
    let root = PACKAGE_ROOT.with(|root| root.borrow().clone())?;
    let key = root.join(path.as_str());
    if let Some(bytes) = PACKAGE_FONTS.with(|fonts| fonts.borrow().get(&key).copied()) {
        return Some(bytes);
    }
    let bytes = read_package_file(&root, path.as_str()).ok()?;
    // ponytail: leaked once per font file per thread (the provider seam hands out `'static`
    // slices); a handful of test fonts, never per frame.
    let bytes: &'static [u8] = Box::leak(bytes.to_vec().into_boxed_slice());
    PACKAGE_FONTS.with(|fonts| fonts.borrow_mut().insert(key, bytes));
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn read_from_test_package(case: &str, relative: &str) -> AssetResult {
        let dir = std::env::temp_dir().join(format!("uno-package-{}-{case}", std::process::id()));
        fs::create_dir(&dir).expect("new test directory");
        let root = dir.join("package");
        fs::create_dir(&root).expect("package root");
        fs::write(root.join("asset"), b"inside").expect("package file");
        fs::write(dir.join("asset"), b"outside").expect("sibling file");

        let result = read_package_file(&root.canonicalize().expect("canonical root"), relative);
        fs::remove_dir_all(dir).expect("remove test directory");
        result
    }

    #[test]
    fn reads_file_under_package_root() {
        assert_eq!(&*read_from_test_package("inside", "asset").unwrap(), b"inside");
    }

    #[test]
    fn missing_package_file_is_not_found() {
        assert_eq!(read_from_test_package("missing", "missing"), Err(LoadError::NotFound));
    }

    /// T-16-04: even if the resolver passes a parent component, the host rejects the external file.
    #[test]
    fn refuses_file_outside_package_root() {
        assert_eq!(
            read_from_test_package("outside", "../asset"),
            Err(LoadError::Io("path leaves the package root".to_string())),
        );
    }
}
