//! `Windows.System.Launcher` (APP-05, D-07): URI validation in the core, the launch itself
//! through the host's `launcher_launch_uri` slot.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.WinRT/System/Launcher.cs
//!   uno@2644c82a6f src/Uno.WinRT/System/Launcher.skia.cs
//! Implements: Windows.System.Launcher
//!
//! `LaunchUriAsync` requires an absolute URI (`scheme:` with an RFC 3986 scheme). Without a host
//! slot it reports `false` (not launched), as Uno's Skia launcher does without an extension.
//! `LaunchFileAsync` is unsupported (D-08): the host table has no file-launch slot.

use crate::ApiError;
use crate::storage_file::StorageFile;

/// `Windows.System.Launcher` (a static class).
pub struct Launcher;

impl Launcher {
    /// `Launcher.LaunchUriAsync(uri)`: whether the host launched it.
    pub fn launch_uri_async(uri: &str) -> Result<bool, ApiError> {
        if !is_absolute_uri(uri) {
            return Err(ApiError::InvalidArgument(format!("{uri:?} is not an absolute URI")));
        }
        Ok(uno_host::services::launch_uri(uri).unwrap_or(false))
    }

    /// `Launcher.LaunchFileAsync(file)`: unsupported (D-08).
    pub fn launch_file_async(_file: &StorageFile) -> Result<bool, ApiError> {
        Err(ApiError::NotSupported("Launcher.LaunchFileAsync"))
    }
}

/// RFC 3986 `scheme ":" rest`: a letter, then letters, digits, `+`, `-` or `.`.
fn is_absolute_uri(uri: &str) -> bool {
    let Some((scheme, _)) = uri.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}
