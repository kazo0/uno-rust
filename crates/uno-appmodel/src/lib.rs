//! Application-model services outside the XAML object model (RES-07, APP-05): `.resw` string
//! resources, `ResourceLoader` and `ApplicationLanguages`.
//!
//! Every resource file is read through the synchronous package provider
//! (`uno_imaging::package_provider`) by [`uno_imaging::PackagePath`], so nothing here can reach
//! outside the app package (T-06-10).

#![forbid(unsafe_code)]

pub mod application_languages;
pub mod resource_loader;
pub mod resw;

pub use application_languages::ApplicationLanguages;
pub use resource_loader::{ResourceLoader, ResourceUri, ResourceUriError, resolve_resource_uri};
pub use resw::{ReswError, ReswTable};
