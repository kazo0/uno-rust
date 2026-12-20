//! `Microsoft.UI.Xaml.StateTrigger`: a trigger that is active while `IsActive` is true
//! (TMPL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/StateTrigger.cpp
//!   winui@14364e6c src/dxaml/xcp/components/qualifiers/ExtensibleQualifier.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/StateTrigger.cs
//! Implements: Microsoft.UI.Xaml.StateTrigger
//!
//! In the trigger engine a `StateTrigger` is an extensible qualifier: it outranks every
//! adaptive trigger and qualifies while `IsActive` is true.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_STATETRIGGER_ISACTIVE, TYPE_STATETRIGGER};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

use crate::state_trigger_base::{STATE_TRIGGER_BASE_VTABLE, trigger_property_changed};

pub(crate) static STATE_TRIGGER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_STATETRIGGER),
    base: Some(&STATE_TRIGGER_BASE_VTABLE),
    on_property_changed: Some(trigger_property_changed),
    ..ClassVTable::EMPTY
};

/// Entry points for `Microsoft.UI.Xaml.StateTrigger`.
pub struct StateTrigger;

impl StateTrigger {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &STATE_TRIGGER_VTABLE
    }

    /// `new StateTrigger { IsActive = is_active }`.
    pub fn create(is_active: bool) -> Strong<DependencyObject> {
        let trigger = DependencyObject::with_type(TypeIndex(TYPE_STATETRIGGER), &STATE_TRIGGER_VTABLE);
        let _ = Self::set_is_active(&trigger, is_active);
        trigger
    }

    /// Whether `object` is a `StateTrigger`.
    pub fn is_state_trigger(object: &DependencyObject) -> bool {
        object.type_index() == TypeIndex(TYPE_STATETRIGGER)
    }

    /// `StateTrigger.IsActive`.
    pub fn is_active(trigger: &DependencyObject) -> bool {
        matches!(
            trigger.get_value(PropertyIndex(PROP_STATETRIGGER_ISACTIVE)),
            Value::Bool(true)
        )
    }

    /// Sets `StateTrigger.IsActive` (re-evaluates the triggers that own it).
    pub fn set_is_active(trigger: &DependencyObject, is_active: bool) -> Result<(), PropertyError> {
        trigger.set_value(PropertyIndex(PROP_STATETRIGGER_ISACTIVE), Value::Bool(is_active))
    }
}
