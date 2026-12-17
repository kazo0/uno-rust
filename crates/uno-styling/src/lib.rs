//! Styling, resources, themes and templating (RES-01..05, TMPL-01..05).
//!
//! Plan 04-01 scaffolds the crate and its vtable registry seam; plan 04-02 lands
//! `ResourceDictionary`, resource resolution and template definition scopes; later plans in the
//! phase fill `ThemeResource`, `Style`, default styles, `Application` and `DebugSettings`.

#![forbid(unsafe_code)]

pub mod application;
pub mod debug_settings;
pub mod framework_theming;
pub mod resource_dictionary;
pub mod resource_resolver;
pub mod scoped_resources;
pub mod theme_resource;

pub use application::Application;
pub use debug_settings::DebugSettings;
pub use framework_theming::{
    FixedSystemSettings, SystemSettingsProvider, clear_system_settings, install_system_settings,
    notify_system_settings_changed,
};
pub use resource_dictionary::{
    LazyContext, LazyFactory, ResourceDictionary, ResourceDictionaryError, ResourceKey,
};
pub use resource_resolver::{application_resources, find_by_type, lookup, lookup_with_scope};
pub use scoped_resources::ResourceScope;
pub use theme_resource::{
    ThemeResourceRef, clear_theme_resource, set_theme_resource, static_resource,
};

use uno_props::ClassVTable;

/// Every class vtable owned by this crate, sorted by `TypeIndex` for binary search (no per-type
/// registration at startup, PROJECT.md binary-size rule). `uno-element` activation falls through
/// to this slice after its own `VTABLES`.
static STYLING_VTABLES: &[&ClassVTable] = &[
    &debug_settings::DEBUG_SETTINGS_VTABLE,
    &resource_dictionary::RESOURCE_DICTIONARY_VTABLE,
    &application::APPLICATION_VTABLE,
];

pub fn vtables() -> &'static [&'static ClassVTable] {
    STYLING_VTABLES
}
