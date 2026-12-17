//! `Microsoft.UI.Xaml.DebugSettings` (BIND-04, D-04a): the dependency object with
//! `IsBindingTracingEnabled` (default true) and the `BindingFailed` /
//! `XamlResourceReferenceFailed` events.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DebugSettings_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DebugOutput.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DebugSettings.cs
//! Implements: Microsoft.UI.Xaml.DebugSettings
//!
//! `BindingFailed` lives on `DebugSettings` (reached through `Application.DebugSettings`), as
//! in WinUI (D-04a). The events are raised through the per-object event-list slot
//! (`uno_props::events`); plan 04-07 raises `BindingFailed` when a binding fails.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_DEBUGSETTINGS_BINDINGFAILED, EVENT_DEBUGSETTINGS_XAMLRESOURCEREFERENCEFAILED,
    PROP_DEBUGSETTINGS_ISBINDINGTRACINGENABLED, PROP_DEBUGSETTINGS_ISXAMLRESOURCEREFERENCETRACINGENABLED,
    TYPE_DEBUGSETTINGS, TYPE_DEPENDENCYOBJECT,
};
use uno_props::{ClassVTable, DependencyObject, EventIndex, Value};

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

pub(crate) static DEBUG_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEBUGSETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_debug_settings),
    default_value: Some(debug_settings_default_value),
    ..ClassVTable::EMPTY
};

fn create_debug_settings(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &DEBUG_SETTINGS_VTABLE)
}

/// `DebugSettings::DebugSettings` (`DebugSettings_Partial.cpp:11-13`): binding tracing is on by
/// default (`m_fIsBindingTracingEnabled(1)`). XAML resource-reference tracing defaults to true
/// when there is no application (`DebugOutput.cpp:57-63`).
fn debug_settings_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    let _ = object;
    match property.0 {
        PROP_DEBUGSETTINGS_ISBINDINGTRACINGENABLED
        | PROP_DEBUGSETTINGS_ISXAMLRESOURCEREFERENCETRACINGENABLED => Some(Value::Bool(true)),
        _ => None,
    }
}

/// Entry points for `Microsoft.UI.Xaml.DebugSettings`; instances are
/// `Strong<DependencyObject>`.
pub struct DebugSettings;

impl DebugSettings {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &DEBUG_SETTINGS_VTABLE
    }

    /// `DebugSettings.BindingFailed`, identified by its API-model event ID (not routed).
    pub const BINDING_FAILED: EventIndex = EventIndex(EVENT_DEBUGSETTINGS_BINDINGFAILED);

    /// `DebugSettings.XamlResourceReferenceFailed`, identified by its API-model event ID (not
    /// routed).
    pub const XAML_RESOURCE_REFERENCE_FAILED: EventIndex =
        EventIndex(EVENT_DEBUGSETTINGS_XAMLRESOURCEREFERENCEFAILED);

    /// Creates a `DebugSettings` object.
    pub fn create() -> Strong<DependencyObject> {
        create_debug_settings(TypeIndex(TYPE_DEBUGSETTINGS))
    }

    /// Whether `object` is a `DebugSettings`.
    pub fn is_debug_settings(object: &DependencyObject) -> bool {
        uno_meta::metadata_api::is_assignable_from(TypeIndex(TYPE_DEBUGSETTINGS), object.type_index())
    }

    /// `DebugSettings.IsBindingTracingEnabled` (default true).
    pub fn is_binding_tracing_enabled(settings: &DependencyObject) -> bool {
        match settings.get_value(PropertyIndex(PROP_DEBUGSETTINGS_ISBINDINGTRACINGENABLED)) {
            Value::Bool(value) => value,
            _ => false,
        }
    }

    /// Sets `DebugSettings.IsBindingTracingEnabled`.
    pub fn set_is_binding_tracing_enabled(
        settings: &DependencyObject,
        enabled: bool,
    ) -> Result<(), uno_props::PropertyError> {
        settings.set_value(
            PropertyIndex(PROP_DEBUGSETTINGS_ISBINDINGTRACINGENABLED),
            Value::Bool(enabled),
        )
    }
}
