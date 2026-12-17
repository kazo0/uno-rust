//! `Microsoft.UI.Xaml.StateTriggerBase`: the abstract base of every state trigger (TMPL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/inc/StateTriggerBase.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/StateTriggerBase.cs
//! Implements: Microsoft.UI.Xaml.StateTriggerBase
//!
//! A trigger belongs to a `VisualState`'s `StateTriggers`. WinUI keeps the trigger's owning
//! variant maps (`m_owningVariantMaps`) and re-evaluates them when the trigger changes; here a
//! change re-evaluates the registered trigger hosts (`visual_state_manager::on_trigger_changed`).

use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_STATETRIGGERBASE;
use uno_props::{ClassVTable, DependencyObject, PropertyChange};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

pub(crate) static STATE_TRIGGER_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_STATETRIGGERBASE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    on_property_changed: Some(trigger_property_changed),
    ..ClassVTable::EMPTY
};

/// A trigger property change re-evaluates the variant maps that own the trigger.
pub(crate) fn trigger_property_changed(_trigger: &DependencyObject, _change: &PropertyChange) {
    crate::visual_state_manager::on_trigger_changed();
}

/// Entry points for `Microsoft.UI.Xaml.StateTriggerBase`.
pub struct StateTriggerBase;

impl StateTriggerBase {
    /// The class vtable, for subclasses to chain to.
    pub const fn class_vtable() -> &'static ClassVTable {
        &STATE_TRIGGER_BASE_VTABLE
    }
}
