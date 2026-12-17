//! `Microsoft.UI.Xaml.Controls.Primitives.ToolTipTemplateSettings`: the TemplateSettings
//! mechanism's ported vehicle (TMPL-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/ToolTipTemplateSettings.g.cpp
//!   uno@2644c82a6f src/Uno.UI/Generated/3.0.0.0/Microsoft.UI.Xaml.Controls.Primitives/ToolTipTemplateSettings.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.ToolTipTemplateSettings
//!
//! A `*TemplateSettings` object holds read-only values a control computes for its template
//! (`FromHorizontalOffset`/`FromVerticalOffset` for the ToolTip open animation). App code
//! cannot set them (`PropertyError::ReadOnly`); the owning control writes them through the
//! internal read-only setter (`set_value_internal`, F-6), so change notifications and bindings
//! such as `{Binding TemplateSettings.FromHorizontalOffset, RelativeSource={RelativeSource
//! TemplatedParent}}` follow. The ToolTip control fills the values in Phase 7-8; the other
//! `*TemplateSettings` types arrive with their controls.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_TOOLTIPTEMPLATESETTINGS_FROMHORIZONTALOFFSET,
    PROP_TOOLTIPTEMPLATESETTINGS_FROMVERTICALOFFSET, TYPE_TOOLTIPTEMPLATESETTINGS,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

pub(crate) static TOOL_TIP_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TOOLTIPTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

fn f64_value(settings: &DependencyObject, property: u32) -> f64 {
    match settings.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

/// Entry points for `ToolTipTemplateSettings`; instances are `Strong<DependencyObject>`.
pub struct ToolTipTemplateSettings;

impl ToolTipTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TOOL_TIP_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object with both offsets at 0 (created by the owning control).
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&TOOL_TIP_TEMPLATE_SETTINGS_VTABLE)
    }

    /// `FromHorizontalOffset`.
    pub fn from_horizontal_offset(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_TOOLTIPTEMPLATESETTINGS_FROMHORIZONTALOFFSET)
    }

    /// `FromVerticalOffset`.
    pub fn from_vertical_offset(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_TOOLTIPTEMPLATESETTINGS_FROMVERTICALOFFSET)
    }

    /// The owning control's write of `FromHorizontalOffset` (read-only for app code).
    pub fn set_from_horizontal_offset(
        settings: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_TOOLTIPTEMPLATESETTINGS_FROMHORIZONTALOFFSET),
            Value::F64(value),
        )
    }

    /// The owning control's write of `FromVerticalOffset` (read-only for app code).
    pub fn set_from_vertical_offset(
        settings: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_TOOLTIPTEMPLATESETTINGS_FROMVERTICALOFFSET),
            Value::F64(value),
        )
    }
}
