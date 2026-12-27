//! Styling, resources, themes and templating (RES-01..05, TMPL-01..05).
//!
//! Plan 04-01 scaffolds the crate and its vtable registry seam; plan 04-02 lands
//! `ResourceDictionary`, resource resolution and template definition scopes; plan 04-05 lands
//! `ThemeResource`, the system-settings provider, `Application` and `DebugSettings`; plan
//! 04-08 lands `Style`, `Setter`, `SetterBaseCollection` and the default-style registry.

#![forbid(unsafe_code)]

pub mod application;
pub mod debug_settings;
pub mod default_styles;
pub mod framework_theming;
pub mod resource_dictionary;
pub mod resource_resolver;
pub mod scoped_resources;
pub mod setter;
pub mod setter_base_collection;
pub mod style;
pub mod theme_resource;

pub use application::Application;
pub use debug_settings::DebugSettings;
pub use default_styles::{
    default_style_key, framework_generic, get_built_in_style, get_built_in_style_for_key,
    register_library_generic,
};
pub use framework_theming::{
    FixedSystemSettings, SystemSettingsProvider, clear_system_settings, install_system_settings,
    notify_system_settings_changed,
};
pub use resource_dictionary::{
    LazyContext, LazyFactory, ResourceDictionary, ResourceDictionaryError, ResourceKey,
};
pub use resource_resolver::{application_resources, find_by_type, lookup, lookup_with_scope};
pub use scoped_resources::ResourceScope;
pub use setter::Setter;
pub use setter_base_collection::SetterBaseCollection;
pub use style::{Style, StyleApplication, StyleError};
pub use theme_resource::{
    StringConverterFn, ThemeResourceRef, clear_theme_resource, clear_theme_resource_animated, clear_theme_resource_at,
    install_string_converter, set_theme_resource,
    set_theme_resource_animated, set_theme_resource_with_scope, static_resource,
    theme_resource_key, theme_resource_value,
};

use uno_props::ClassVTable;

/// Every class vtable owned by this crate, sorted by `TypeIndex` for binary search (no per-type
/// registration at startup, PROJECT.md binary-size rule). `uno-element` activation falls through
/// to this slice after its own `VTABLES`.
static STYLING_VTABLES: &[&ClassVTable] = &[
    &setter::SETTER_VTABLE,                               // 17
    &style::STYLE_VTABLE,                                 // 21
    &debug_settings::DEBUG_SETTINGS_VTABLE,               // 508
    &resource_dictionary::RESOURCE_DICTIONARY_VTABLE,     // 874
    &setter_base_collection::SETTER_BASE_COLLECTION_VTABLE, // 880
    &application::APPLICATION_VTABLE,                     // 975
    &theme_resource::THEME_RESOURCE_VTABLE,               // 980
];

pub fn vtables() -> &'static [&'static ClassVTable] {
    STYLING_VTABLES
}
