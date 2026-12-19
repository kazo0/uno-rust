//! `ms-appdata:///` URIs (APP-05, RES-07): the application data folder rules and the image
//! source path for files the app wrote under `ApplicationData`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.WinRT/Storage/ApplicationData.skia.cs (folder names)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Imaging/ImageSourceHelpers.cs (ms-appdata image sources)
//!
//! The four folders are Uno Skia's: `<root>/LocalState` (`local`), `RoamingState` (`roaming`),
//! `TempState` (`temp`) and `LocalCache` (`localcache`). The root comes from the host's
//! `application_data_root` slot; the core never touches the file system (D-18), so a file is
//! read through the host's `read_file` slot. This module lives in `uno-imaging` because the
//! `BitmapImage` loader needs it and `uno-appmodel` (which re-exports it as
//! `resolve_app_data_uri`) already depends on this crate.

use std::cell::RefCell;
use std::fmt;
use std::sync::Arc;

use crate::asset_loader::LoadError;

/// `ApplicationData.LocalFolder` directory name.
pub const LOCAL_FOLDER: &str = "LocalState";
/// `ApplicationData.RoamingFolder` directory name.
pub const ROAMING_FOLDER: &str = "RoamingState";
/// `ApplicationData.LocalCacheFolder` directory name.
pub const LOCAL_CACHE_FOLDER: &str = "LocalCache";
/// `ApplicationData.TemporaryFolder` directory name.
pub const TEMPORARY_FOLDER: &str = "TempState";

/// Why an `ms-appdata:///` URI or an application data path was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppDataError {
    /// Not an `ms-appdata:///folder/path` URI, or an unknown folder.
    InvalidUri(String),
    /// The host supplies no application data root.
    NoRoot,
    /// The path leaves the application data folders (`..`, `.`, an empty segment, or another
    /// directory, T-06-13).
    Escapes(String),
}

impl fmt::Display for AppDataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppDataError::InvalidUri(message) => f.write_str(message),
            AppDataError::NoRoot => f.write_str("the host supplies no application data root"),
            AppDataError::Escapes(path) => write!(f, "{path} leaves the application data folders"),
        }
    }
}

impl std::error::Error for AppDataError {}

/// The host's application data root, `/`-separated with no trailing separator.
pub fn root() -> Result<String, AppDataError> {
    let root = uno_host::services::application_data_root().ok_or(AppDataError::NoRoot)?;
    Ok(root.replace('\\', "/").trim_end_matches('/').to_string())
}

/// The four application data folders' absolute paths (local, roaming, local cache, temp).
pub fn folder_paths() -> Result<[String; 4], AppDataError> {
    let root = root()?;
    Ok([LOCAL_FOLDER, ROAMING_FOLDER, LOCAL_CACHE_FOLDER, TEMPORARY_FOLDER].map(|name| format!("{root}/{name}")))
}

/// Joins `relative` (`/`-separated) under `folder`, refusing empty, `.` and `..` segments, a
/// `\` (Windows path APIs read it as a separator, so `..\x` would escape), a `:` (drive letters,
/// alternate streams) and control characters (06-REVIEW CR-02, same rules as `ms_appx::resolve`).
fn join_checked(folder: &str, relative: &str) -> Result<String, AppDataError> {
    if relative.is_empty()
        || relative.contains(['\\', ':'])
        || relative.chars().any(char::is_control)
        || relative.split('/').any(|segment| matches!(segment, "" | "." | ".."))
    {
        return Err(AppDataError::Escapes(relative.to_string()));
    }
    Ok(format!("{folder}/{relative}"))
}

/// Whether `uri` uses the `ms-appdata` scheme (case-insensitive).
pub fn is_ms_appdata(uri: &str) -> bool {
    uri.split_once(':')
        .is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case("ms-appdata"))
}

/// Resolves `ms-appdata:///{local|roaming|temp|localcache}/path` to its absolute file path
/// under the host's application data root.
pub fn resolve(uri: &str) -> Result<String, AppDataError> {
    if !is_ms_appdata(uri) {
        return Err(AppDataError::InvalidUri(format!("{uri} is not an ms-appdata URI")));
    }
    let rest = &uri["ms-appdata:".len()..];
    let path = rest
        .strip_prefix("///")
        .ok_or_else(|| AppDataError::InvalidUri(format!("{uri} must be ms-appdata:///folder/path")))?;
    let (folder, relative) = path
        .split_once('/')
        .ok_or_else(|| AppDataError::InvalidUri(format!("{uri} names no file")))?;
    let name = match folder.to_ascii_lowercase().as_str() {
        "local" => LOCAL_FOLDER,
        "roaming" => ROAMING_FOLDER,
        "temp" => TEMPORARY_FOLDER,
        "localcache" => LOCAL_CACHE_FOLDER,
        _ => return Err(AppDataError::InvalidUri(format!("{uri} names an unknown folder {folder}"))),
    };
    join_checked(&format!("{}/{name}", root()?), relative)
}

/// Checks that `path` (absolute, `/` or `\` separated) lies under one of the application data
/// folders with no `.`/`..` segment; returns it `/`-separated.
pub fn check_path(path: &str) -> Result<String, AppDataError> {
    let normalized = path.replace('\\', "/");
    for folder in folder_paths()? {
        if let Some(relative) = normalized.strip_prefix(&format!("{folder}/")) {
            return join_checked(&folder, relative);
        }
    }
    Err(AppDataError::Escapes(path.to_string()))
}

/// A finished `ms-appdata` read: the request id and the bytes or the failure.
type Completion = (u64, Result<Arc<[u8]>, LoadError>);

thread_local! {
    /// `ms-appdata` image reads waiting for the next pump.
    static COMPLETIONS: RefCell<Vec<Completion>> = const { RefCell::new(Vec::new()) };
}

/// Reads the image file behind an `ms-appdata` URI through the host and completes `request_id`
/// on the next pump of this thread's dispatcher queue (asynchronously, as package images do,
/// D-07); without a queue it completes at once.
pub(crate) fn load(uri: &str, request_id: u64) {
    let result = match resolve(uri) {
        Ok(path) => uno_host::services::read_file(&path)
            .map(Arc::from)
            .ok_or(LoadError::NotFound),
        Err(error) => Err(LoadError::Io(error.to_string())),
    };
    COMPLETIONS.with(|completions| completions.borrow_mut().push((request_id, result)));
    let queued = uno_dispatch::DispatcherQueue::get_for_current_thread().is_some_and(|queue| {
        queue.try_enqueue(
            uno_dispatch::DispatcherQueuePriority::Normal,
            complete_pending,
            std::ptr::null_mut(),
        )
    });
    if !queued {
        complete_pending(std::ptr::null_mut());
    }
}

extern "C" fn complete_pending(_ctx: *mut std::ffi::c_void) {
    let completed = COMPLETIONS.with(|completions| std::mem::take(&mut *completions.borrow_mut()));
    for (request_id, result) in completed {
        crate::asset_loader::complete_load(request_id, result);
    }
}

#[cfg(test)]
mod tests {
    use super::join_checked;

    #[test]
    fn join_checked_refuses_backslash_drive_and_control_forms() {
        assert_eq!(join_checked("R/LocalState", "a/b.png").as_deref(), Ok("R/LocalState/a/b.png"));
        for bad in [
            "..\\..\\..\\Windows\\win.ini",
            "a\\..\\..\\x",
            "a/..\\x",
            "C:/Windows/win.ini",
            "C:x",
            "a.txt:stream",
            "a\0b",
            "a\nb",
            "../x",
            "a//b",
            "./x",
            "",
        ] {
            assert!(join_checked("R/LocalState", bad).is_err(), "{bad:?}");
        }
    }
}
