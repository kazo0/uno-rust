//! `Microsoft.UI.Xaml.Controls.Primitives.ToggleSwitchTemplateSettings`: the knob and curtain
//! offsets a ToggleSwitch computes for its template's storyboards (CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/ToggleSwitchTemplateSettings.g.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/ToggleSwitchTemplateSettings.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.ToggleSwitchTemplateSettings
//!
//! WinUI exposes getters only; the owning ToggleSwitch writes them through `set_value_internal`
//! (`SizeChangedHandler` and `SetTranslations`, ToggleSwitch_Partial.cpp) so
//! `{TemplateBinding TemplateSettings.KnobOffToOnOffset}`-style bindings follow, as
//! `tool_tip_template_settings.rs` does for ToolTip.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::TYPE_TOGGLESWITCHTEMPLATESETTINGS;
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

pub use uno_meta::tables::{
    PROP_TOGGLESWITCHTEMPLATESETTINGS_CURTAINCURRENTTOOFFOFFSET as CURTAIN_CURRENT_TO_OFF_OFFSET,
    PROP_TOGGLESWITCHTEMPLATESETTINGS_CURTAINCURRENTTOONOFFSET as CURTAIN_CURRENT_TO_ON_OFFSET,
    PROP_TOGGLESWITCHTEMPLATESETTINGS_CURTAINOFFTOONOFFSET as CURTAIN_OFF_TO_ON_OFFSET,
    PROP_TOGGLESWITCHTEMPLATESETTINGS_CURTAINONTOOFFOFFSET as CURTAIN_ON_TO_OFF_OFFSET,
    PROP_TOGGLESWITCHTEMPLATESETTINGS_KNOBCURRENTTOOFFOFFSET as KNOB_CURRENT_TO_OFF_OFFSET,
    PROP_TOGGLESWITCHTEMPLATESETTINGS_KNOBCURRENTTOONOFFSET as KNOB_CURRENT_TO_ON_OFFSET,
    PROP_TOGGLESWITCHTEMPLATESETTINGS_KNOBOFFTOONOFFSET as KNOB_OFF_TO_ON_OFFSET,
    PROP_TOGGLESWITCHTEMPLATESETTINGS_KNOBONTOOFFOFFSET as KNOB_ON_TO_OFF_OFFSET,
};

pub(crate) static TOGGLE_SWITCH_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TOGGLESWITCHTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

/// Entry points for `ToggleSwitchTemplateSettings`; the property ids are the re-exported
/// `*_OFFSET` constants.
pub struct ToggleSwitchTemplateSettings;

impl ToggleSwitchTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TOGGLE_SWITCH_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object with every offset at 0 (`ToggleSwitch::PrepareState`).
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&TOGGLE_SWITCH_TEMPLATE_SETTINGS_VTABLE)
    }

    /// One offset (`property` is one of the `*_OFFSET` constants).
    pub fn offset(settings: &DependencyObject, property: u32) -> f64 {
        match settings.get_value(PropertyIndex(property)) {
            Value::F64(value) => value,
            _ => 0.0,
        }
    }

    /// The owning control's write of one offset. (The API model at the pin does not flag these
    /// properties read-only, so `set_value` is not refused; the control never uses it.)
    pub(crate) fn set_offset(settings: &DependencyObject, property: u32, value: f64) -> Result<(), PropertyError> {
        settings.set_value_internal(PropertyIndex(property), Value::F64(value))
    }
}
