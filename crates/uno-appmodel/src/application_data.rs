//! `Windows.Storage.ApplicationData`, `StorageFolder` and `ApplicationDataContainer` (APP-05,
//! D-07): the folder path rules live in the core; the root directory comes from the host's
//! `application_data_root` slot (the headless host supplies a scratch directory).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.WinRT/Storage/ApplicationData.cs
//!   uno@2644c82a6f src/Uno.WinRT/Storage/ApplicationData.skia.cs
//!   uno@2644c82a6f src/Uno.WinRT/Storage/ApplicationDataContainer.cs
//!   uno@2644c82a6f src/Uno.WinRT/Storage/StorageFolder.cs
//! Implements: Windows.Storage.ApplicationData
//! Implements: Windows.Storage.ApplicationDataContainer
//! Implements: Windows.Storage.StorageFolder
//!
//! The folders are Uno Skia's: `<root>/LocalState`, `RoamingState`, `LocalCache` and
//! `TempState`. Paths are joined with `/`; the core never touches the file system (D-18), so
//! folders are not created here. `LocalSettings`/`RoamingSettings` are in-memory containers
//! (Uno persists them under `Settings`; persistence is a host concern not wired yet).
//! `Version` is 0, as in Uno. `SignalDataChanged` and `GetPublisherCacheFolder` are
//! unsupported (D-08): roaming change notification and publisher cache folders need OS
//! services this port does not model.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::thread::LocalKey;

use crate::ApiError;

const LOCAL_FOLDER: &str = "LocalState";
const ROAMING_FOLDER: &str = "RoamingState";
const LOCAL_CACHE_FOLDER: &str = "LocalCache";
const TEMPORARY_FOLDER: &str = "TempState";

/// A value stored in an [`ApplicationDataContainer`] (the WinRT property-set value kinds the
/// port carries).
#[derive(Clone, Debug, PartialEq)]
pub enum SettingValue {
    /// A string.
    Str(String),
    /// An integer.
    I64(i64),
    /// A floating-point number.
    F64(f64),
    /// A boolean.
    Bool(bool),
}

/// `Windows.Storage.ApplicationDataLocality` (the two the port has).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationDataLocality {
    /// `ApplicationDataLocality.Local` (0).
    Local,
    /// `ApplicationDataLocality.Roaming` (1).
    Roaming,
}

thread_local! {
    static LOCAL_SETTINGS: RefCell<BTreeMap<String, SettingValue>> = const { RefCell::new(BTreeMap::new()) };
    static ROAMING_SETTINGS: RefCell<BTreeMap<String, SettingValue>> = const { RefCell::new(BTreeMap::new()) };
}

/// `Windows.Storage.ApplicationDataContainer`: a handle to one locality's values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplicationDataContainer {
    locality: ApplicationDataLocality,
}

impl ApplicationDataContainer {
    fn values(&self) -> &'static LocalKey<RefCell<BTreeMap<String, SettingValue>>> {
        match self.locality {
            ApplicationDataLocality::Local => &LOCAL_SETTINGS,
            ApplicationDataLocality::Roaming => &ROAMING_SETTINGS,
        }
    }

    /// `ApplicationDataContainer.Locality`.
    pub fn locality(&self) -> ApplicationDataLocality {
        self.locality
    }

    /// `ApplicationDataContainer.Name` (`Local` or `Roaming`, as Uno names them).
    pub fn name(&self) -> &'static str {
        match self.locality {
            ApplicationDataLocality::Local => "Local",
            ApplicationDataLocality::Roaming => "Roaming",
        }
    }

    /// `Values[key] = value`.
    pub fn insert(&self, key: &str, value: SettingValue) {
        self.values().with(|values| values.borrow_mut().insert(key.to_string(), value));
    }

    /// `Values[key]`.
    pub fn get(&self, key: &str) -> Option<SettingValue> {
        self.values().with(|values| values.borrow().get(key).cloned())
    }

    /// `Values.Remove(key)`.
    pub fn remove(&self, key: &str) -> Option<SettingValue> {
        self.values().with(|values| values.borrow_mut().remove(key))
    }

    /// `Values.Count`.
    pub fn len(&self) -> usize {
        self.values().with(|values| values.borrow().len())
    }

    /// Whether `Values` is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `Values.Clear()`.
    pub fn clear(&self) {
        self.values().with(|values| values.borrow_mut().clear());
    }
}

/// `Windows.Storage.StorageFolder`: a folder path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageFolder {
    path: String,
}

impl StorageFolder {
    /// `StorageFolder.Path`.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// `StorageFolder.Name`: the last path segment.
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
}

/// `Windows.Storage.ApplicationData` (`ApplicationData.Current`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ApplicationData;

impl ApplicationData {
    /// `ApplicationData.Current`.
    pub fn current() -> ApplicationData {
        ApplicationData
    }

    fn folder(name: &str) -> Result<StorageFolder, ApiError> {
        Ok(StorageFolder { path: format!("{}/{name}", root()?) })
    }

    /// `ApplicationData.LocalFolder`.
    pub fn local_folder(&self) -> Result<StorageFolder, ApiError> {
        Self::folder(LOCAL_FOLDER)
    }

    /// `ApplicationData.RoamingFolder`.
    pub fn roaming_folder(&self) -> Result<StorageFolder, ApiError> {
        Self::folder(ROAMING_FOLDER)
    }

    /// `ApplicationData.LocalCacheFolder`.
    pub fn local_cache_folder(&self) -> Result<StorageFolder, ApiError> {
        Self::folder(LOCAL_CACHE_FOLDER)
    }

    /// `ApplicationData.TemporaryFolder`.
    pub fn temporary_folder(&self) -> Result<StorageFolder, ApiError> {
        Self::folder(TEMPORARY_FOLDER)
    }

    /// `ApplicationData.LocalSettings`.
    pub fn local_settings(&self) -> ApplicationDataContainer {
        ApplicationDataContainer { locality: ApplicationDataLocality::Local }
    }

    /// `ApplicationData.RoamingSettings`.
    pub fn roaming_settings(&self) -> ApplicationDataContainer {
        ApplicationDataContainer { locality: ApplicationDataLocality::Roaming }
    }

    /// `ApplicationData.Version` (0, as in Uno).
    pub fn version(&self) -> u32 {
        0
    }

    /// `ApplicationData.SignalDataChanged()`: unsupported (D-08).
    pub fn signal_data_changed(&self) -> Result<(), ApiError> {
        Err(ApiError::NotSupported("ApplicationData.SignalDataChanged"))
    }

    /// `ApplicationData.GetPublisherCacheFolder(folderName)`: unsupported (D-08).
    pub fn get_publisher_cache_folder(&self, _folder_name: &str) -> Result<StorageFolder, ApiError> {
        Err(ApiError::NotSupported("ApplicationData.GetPublisherCacheFolder"))
    }
}

/// The host's application data root, `/`-separated with no trailing separator.
fn root() -> Result<String, ApiError> {
    let root = uno_host::services::application_data_root()
        .ok_or_else(|| ApiError::NotFound("the host supplies no application data root".to_string()))?;
    Ok(root.replace('\\', "/").trim_end_matches('/').to_string())
}

/// The four application data folders' paths.
pub(crate) fn folder_paths() -> Result<[String; 4], ApiError> {
    let root = root()?;
    Ok([LOCAL_FOLDER, ROAMING_FOLDER, LOCAL_CACHE_FOLDER, TEMPORARY_FOLDER].map(|name| format!("{root}/{name}")))
}

/// Joins `relative` (`/`-separated) under `folder`, refusing empty, `.` and `..` segments.
fn join_checked(folder: &str, relative: &str) -> Result<String, ApiError> {
    if relative.is_empty() || relative.split('/').any(|segment| matches!(segment, "" | "." | "..")) {
        return Err(ApiError::AccessDenied(format!("{relative} leaves the application data folder")));
    }
    Ok(format!("{folder}/{relative}"))
}

/// Resolves an `ms-appdata:///{local|roaming|temp|localcache}/path` URI to its absolute file
/// path under the host's application data root. Traversal (`..`), empty segments and unknown
/// folders are refused.
pub fn resolve_app_data_uri(uri: &str) -> Result<String, ApiError> {
    let (scheme, rest) = uri
        .split_once(':')
        .ok_or_else(|| ApiError::InvalidArgument(format!("{uri} is not a URI")))?;
    if !scheme.eq_ignore_ascii_case("ms-appdata") {
        return Err(ApiError::InvalidArgument(format!("{uri} is not an ms-appdata URI")));
    }
    let path = rest
        .strip_prefix("///")
        .ok_or_else(|| ApiError::InvalidArgument(format!("{uri} must be ms-appdata:///folder/path")))?;
    let (folder, relative) = path
        .split_once('/')
        .ok_or_else(|| ApiError::InvalidArgument(format!("{uri} names no file")))?;
    let name = match folder.to_ascii_lowercase().as_str() {
        "local" => LOCAL_FOLDER,
        "roaming" => ROAMING_FOLDER,
        "temp" => TEMPORARY_FOLDER,
        "localcache" => LOCAL_CACHE_FOLDER,
        _ => return Err(ApiError::InvalidArgument(format!("{uri} names an unknown folder {folder}"))),
    };
    join_checked(&format!("{}/{name}", root()?), relative)
}

/// Checks that `path` (absolute, `/` or `\` separated) lies under one of the application data
/// folders and has no `.`/`..` segment; returns it `/`-separated.
pub(crate) fn check_app_data_path(path: &str) -> Result<String, ApiError> {
    let normalized = path.replace('\\', "/");
    for folder in folder_paths()? {
        if let Some(relative) = normalized.strip_prefix(&format!("{folder}/")) {
            return join_checked(&folder, relative);
        }
    }
    Err(ApiError::AccessDenied(format!("{path} is outside the application data folders")))
}
