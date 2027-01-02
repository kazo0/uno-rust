//! Application-model services outside the XAML object model (RES-07, APP-05): `.resw` string
//! resources, `ResourceLoader`, `ApplicationLanguages`, and the APP-05 `Windows.*` subset
//! (`Clipboard`, `DataPackage`, `ApplicationData`, `StorageFile`, `Launcher`, `UISettings`,
//! `DisplayInformation`).
//!
//! Every resource file is read through the synchronous package provider
//! (`uno_imaging::package_provider`) by [`uno_imaging::PackagePath`], so nothing here can reach
//! outside the app package (T-06-10).
//!
//! D-07: the core owns the data and logic; OS side effects (clipboard, launching, the
//! application data root, file reads under it, display metrics) go through the append-only
//! `uno_host::services` slots, which the headless host fills with fakes. D-08: the members in
//! the approved unsupported list return [`ApiError::NotSupported`] naming `Type.Member`; the
//! C ABI maps it to `UNO_ERR_NOT_SUPPORTED`. The WinRT `*Async` members are synchronous here:
//! the core never blocks and every host call returns at once.

#![forbid(unsafe_code)]

pub mod application_data;
pub mod application_languages;
pub mod clipboard;
pub mod data_package;
pub mod display_information;
pub mod launcher;
pub mod resource_loader;
pub mod resw;
pub mod storage_file;
pub mod ui_settings;

use std::cell::RefCell;
use std::ffi::c_void;
use std::fmt;
use std::thread::LocalKey;

use uno_props::handler_nesting::{self, Listener, Raised};

pub use application_data::{
    ApplicationData, ApplicationDataContainer, ApplicationDataLocality, SettingValue,
    StorageFolder, resolve_app_data_uri,
};
pub use application_languages::ApplicationLanguages;
pub use clipboard::Clipboard;
pub use data_package::{DataPackage, DataPackageView, standard_data_formats};
pub use display_information::DisplayInformation;
pub use launcher::Launcher;
pub use resource_loader::{ResourceLoader, ResourceUri, ResourceUriError, resolve_resource_uri};
pub use resw::{ReswError, ReswTable};
pub use storage_file::{FileAccessMode, StorageFile};
pub use ui_settings::{UIColorType, UISettings};

/// Why an APP-05 member failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiError {
    /// The member is in the approved unsupported list (D-08); the value names `Type.Member`.
    NotSupported(&'static str),
    /// An argument is malformed (for example a URI without a scheme).
    InvalidArgument(String),
    /// The item does not exist (a missing file, format or application data root).
    NotFound(String),
    /// The path leaves the application data folders (T-06-13).
    AccessDenied(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::NotSupported(member) => write!(f, "{member} is not supported"),
            ApiError::InvalidArgument(message) => write!(f, "invalid argument: {message}"),
            ApiError::NotFound(message) => write!(f, "not found: {message}"),
            ApiError::AccessDenied(message) => write!(f, "access denied: {message}"),
        }
    }
}

impl std::error::Error for ApiError {}

/// A change handler: `ctx` is the subscriber's context (function pointer plus context, never a
/// stored closure).
pub type ChangedFn = extern "C" fn(ctx: *mut c_void);

/// Token returned by an `add_*` subscription, used to remove that one handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EventToken(pub u64);

/// One thread-local list of change handlers (the single type-erased observer shape).
#[derive(Default)]
pub(crate) struct ChangedHandlers {
    next: u64,
    handlers: Vec<(EventToken, ChangedFn, *mut c_void)>,
}

impl ChangedHandlers {
    pub(crate) fn add(list: &'static LocalKey<RefCell<ChangedHandlers>>, f: ChangedFn, ctx: *mut c_void) -> EventToken {
        list.with(|list| {
            let mut list = list.borrow_mut();
            list.next += 1;
            let token = EventToken(list.next);
            list.handlers.push((token, f, ctx));
            token
        })
    }

    pub(crate) fn remove(list: &'static LocalKey<RefCell<ChangedHandlers>>, token: EventToken) -> bool {
        list.with(|list| {
            let mut list = list.borrow_mut();
            let before = list.handlers.len();
            list.handlers.retain(|(t, _, _)| *t != token);
            list.handlers.len() != before
        })
    }

    /// Runs every handler registered when the raise started, with no borrow held.
    pub(crate) fn raise(list: &'static LocalKey<RefCell<ChangedHandlers>>, cause: &'static str) {
        let snapshot: Vec<_> = list.with(|list| list.borrow().handlers.clone());
        for (_, f, ctx) in snapshot {
            if let Some(_nested) = handler_nesting::enter(
                Raised::Text(cause),
                f as usize,
                ctx.addr(),
                None,
                Listener::App,
            ) {
                f(ctx);
            }
        }
    }
}
