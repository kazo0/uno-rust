//! `Microsoft.UI.Xaml.Documents.Run`: a text run inline (REND-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/TextBlock/CRun.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/Run.cs
//! Implements: Microsoft.UI.Xaml.Documents.Run

use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_RUN_TEXT, TYPE_RUN};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::inline::{INLINE_VTABLE, notify_inline_tree_changed};

pub(crate) static RUN_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RUN),
    base: Some(&INLINE_VTABLE),
    create: Some(create_run),
    on_property_changed: Some(run_property_changed),
    default_value: Some(run_default_value),
    ..ClassVTable::EMPTY
};

fn create_run(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &RUN_VTABLE)
}

/// `Run.TextProperty` default is `string.Empty` (`Run.cs`).
fn run_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    if property == PropertyIndex(PROP_RUN_TEXT) {
        return Some(Value::Str(Rc::from("")));
    }
    None
}

fn run_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = RUN_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property == PropertyIndex(PROP_RUN_TEXT) {
        notify_inline_tree_changed(object, true);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Documents.Run`.
pub struct Run;

impl Run {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RUN_VTABLE
    }

    /// Creates an empty `Run`.
    pub fn create() -> Strong<DependencyObject> {
        create_run(TypeIndex(TYPE_RUN))
    }

    /// Whether `object` is a `Run`.
    pub fn is_run(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_RUN), object.type_index())
    }

    /// `Run.Text` (the empty string when unset).
    pub fn text(run: &DependencyObject) -> String {
        match run.get_value(PropertyIndex(PROP_RUN_TEXT)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `Run.Text`.
    pub fn set_text(run: &DependencyObject, text: &str) -> Result<(), PropertyError> {
        run.set_value(PropertyIndex(PROP_RUN_TEXT), Value::Str(Rc::from(text)))
    }
}
