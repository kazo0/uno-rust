//! `Microsoft.UI.Xaml.Controls.ExpanderTemplateSettings`: the read-only values the Expander
//! computes for its template (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Expander/ExpanderTemplateSettings.h
//!   winui@14364e6c src/controls/dev/Expander/Expander.cpp (OnContentSizeChanged)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Expander/Expander.cs (OnContentSizeChanged)
//! Implements: Microsoft.UI.Xaml.Controls.ExpanderTemplateSettings
//!
//! `ContentHeight` and `NegativeContentHeight` are the expanded content's measured height and
//! its negation, written by the owning `Expander` through `set_value_internal` when
//! `ExpanderContent` changes size (`Expander::OnContentSizeChanged`, Expander.cpp:100-108).
//! App code cannot set them (`PropertyError::ReadOnly`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_EXPANDERTEMPLATESETTINGS_CONTENTHEIGHT,
    PROP_EXPANDERTEMPLATESETTINGS_NEGATIVECONTENTHEIGHT, TYPE_EXPANDERTEMPLATESETTINGS,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

pub(crate) static EXPANDER_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_EXPANDERTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

fn f64_value(settings: &DependencyObject, property: u32) -> f64 {
    match settings.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

/// Entry points for `ExpanderTemplateSettings`; instances are `Strong<DependencyObject>`.
pub struct ExpanderTemplateSettings;

impl ExpanderTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &EXPANDER_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object with both heights at 0 (created by the owning Expander).
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&EXPANDER_TEMPLATE_SETTINGS_VTABLE)
    }

    /// `ContentHeight`.
    pub fn content_height(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_EXPANDERTEMPLATESETTINGS_CONTENTHEIGHT)
    }

    /// `NegativeContentHeight`.
    pub fn negative_content_height(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_EXPANDERTEMPLATESETTINGS_NEGATIVECONTENTHEIGHT)
    }

    /// The owning Expander's write of `ContentHeight` (read-only for app code).
    pub fn set_content_height(
        settings: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_EXPANDERTEMPLATESETTINGS_CONTENTHEIGHT),
            Value::F64(value),
        )
    }

    /// The owning Expander's write of `NegativeContentHeight` (read-only for app code).
    pub fn set_negative_content_height(
        settings: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_EXPANDERTEMPLATESETTINGS_NEGATIVECONTENTHEIGHT),
            Value::F64(value),
        )
    }
}
