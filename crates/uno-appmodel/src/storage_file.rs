//! `Windows.Storage.StorageFile` (APP-05, D-07): files under the application data folders,
//! read through the host's `read_file` slot, and package files, read through the package
//! provider.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.WinRT/Storage/StorageFile.cs
//!   uno@2644c82a6f src/Uno.WinRT/Storage/StorageFile.skia.cs
//! Implements: Windows.Storage.StorageFile
//!
//! `GetFileFromPathAsync` accepts only a path under the application data folders (T-06-13): a
//! `..` segment or any other directory is `AccessDenied`. `GetFileFromApplicationUriAsync`
//! takes `ms-appdata:///` (through `resolve_app_data_uri`) and `ms-appx:///` (through
//! `uno_imaging::ms_appx::resolve`). `OpenAsync(Read)` returns the file's bytes; the
//! read-write stream surface is unsupported (D-08).

use crate::ApiError;
use crate::application_data::{check_app_data_path, resolve_app_data_uri};

/// `Windows.Storage.FileAccessMode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAccessMode {
    /// `FileAccessMode.Read` (0).
    Read,
    /// `FileAccessMode.ReadWrite` (1).
    ReadWrite,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Source {
    /// An absolute path under the application data root, read through the host.
    AppData(String),
    /// A package path, read through the package provider.
    Package(uno_imaging::PackagePath),
}

/// `Windows.Storage.StorageFile`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageFile {
    path: String,
    source: Source,
}

impl StorageFile {
    /// `StorageFile.GetFileFromPathAsync(path)`: the path must lie under the application data
    /// folders and the file must exist.
    pub fn get_file_from_path_async(path: &str) -> Result<StorageFile, ApiError> {
        let path = check_app_data_path(path)?;
        Self::existing(StorageFile { path: path.clone(), source: Source::AppData(path) })
    }

    /// `StorageFile.GetFileFromApplicationUriAsync(uri)` for `ms-appdata:///` and `ms-appx:///`.
    pub fn get_file_from_application_uri_async(uri: &str) -> Result<StorageFile, ApiError> {
        let scheme = uri.split_once(':').map_or("", |(scheme, _)| scheme);
        if scheme.eq_ignore_ascii_case("ms-appdata") {
            let path = resolve_app_data_uri(uri)?;
            return Self::existing(StorageFile { path: path.clone(), source: Source::AppData(path) });
        }
        if scheme.eq_ignore_ascii_case("ms-appx") {
            let package_path = uno_imaging::ms_appx::resolve(uri)
                .map_err(|error| ApiError::InvalidArgument(format!("{uri}: {error:?}")))?;
            return Self::existing(StorageFile {
                path: package_path.as_str().to_string(),
                source: Source::Package(package_path),
            });
        }
        Err(ApiError::InvalidArgument(format!("{uri} is not an ms-appx or ms-appdata URI")))
    }

    fn existing(file: StorageFile) -> Result<StorageFile, ApiError> {
        if file.exists() {
            Ok(file)
        } else {
            Err(ApiError::NotFound(file.path))
        }
    }

    /// `StorageFile.Name`: the last path segment.
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }

    /// `StorageFile.Path` (the package-relative path for a package file).
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Whether the file can be read now.
    pub fn exists(&self) -> bool {
        self.read().is_some()
    }

    fn read(&self) -> Option<Vec<u8>> {
        match &self.source {
            Source::AppData(path) => uno_host::services::read_file(path),
            Source::Package(path) => uno_imaging::package_provider::lookup_bytes(path).map(<[u8]>::to_vec),
        }
    }

    /// `StorageFile.OpenAsync(mode)`: `Read` returns the file's bytes; `ReadWrite` is
    /// unsupported (D-08).
    pub fn open_async(&self, mode: FileAccessMode) -> Result<Vec<u8>, ApiError> {
        if mode == FileAccessMode::ReadWrite {
            return Err(ApiError::NotSupported("StorageFile.OpenAsync"));
        }
        self.read().ok_or_else(|| ApiError::NotFound(self.path.clone()))
    }
}
