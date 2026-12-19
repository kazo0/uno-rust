//! `Microsoft.UI.Xaml.Controls.Primitives.AppBarButtonTemplateSettings` and
//! `AppBarToggleButtonTemplateSettings`: the overflow accelerator-text column width the
//! CommandBar computes for its overflow buttons (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/AppBarButtonTemplateSettings.g.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/AppBarToggleButtonTemplateSettings.g.cpp
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.AppBarButtonTemplateSettings, Microsoft.UI.Xaml.Controls.Primitives.AppBarToggleButtonTemplateSettings
//!
//! `KeyboardAcceleratorTextMinWidth` is read-only to app code; the button writes it through the
//! internal setter (`AppBarButtonHelpers::UpdateTemplateSettings`) so the template's
//! `{Binding TemplateSettings.KeyboardAcceleratorTextMinWidth, RelativeSource={RelativeSource
//! TemplatedParent}}` follows (the `tool_tip_template_settings.rs` shape).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_APPBARBUTTONTEMPLATESETTINGS_KEYBOARDACCELERATORTEXTMINWIDTH,
    PROP_APPBARTOGGLEBUTTONTEMPLATESETTINGS_KEYBOARDACCELERATORTEXTMINWIDTH, TYPE_APPBARBUTTONTEMPLATESETTINGS,
    TYPE_APPBARTOGGLEBUTTONTEMPLATESETTINGS,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

static APP_BAR_BUTTON_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPBARBUTTONTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

static APP_BAR_TOGGLE_BUTTON_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPBARTOGGLEBUTTONTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

fn f64_value(settings: &DependencyObject, property: u32) -> f64 {
    match settings.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn set_internal(settings: &DependencyObject, property: u32, value: f64) {
    // The owner's internal write of a read-only double; it cannot fail validation.
    let _ = settings.set_value_internal(PropertyIndex(property), Value::F64(value));
}

/// Entry points for `AppBarButtonTemplateSettings`.
pub struct AppBarButtonTemplateSettings;

impl AppBarButtonTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &APP_BAR_BUTTON_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object (created by the owning button).
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&APP_BAR_BUTTON_TEMPLATE_SETTINGS_VTABLE)
    }

    /// `KeyboardAcceleratorTextMinWidth`.
    pub fn keyboard_accelerator_text_min_width(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_APPBARBUTTONTEMPLATESETTINGS_KEYBOARDACCELERATORTEXTMINWIDTH)
    }

    pub(crate) fn set_keyboard_accelerator_text_min_width(settings: &DependencyObject, value: f64) {
        set_internal(settings, PROP_APPBARBUTTONTEMPLATESETTINGS_KEYBOARDACCELERATORTEXTMINWIDTH, value);
    }
}

/// Entry points for `AppBarToggleButtonTemplateSettings`.
pub struct AppBarToggleButtonTemplateSettings;

impl AppBarToggleButtonTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &APP_BAR_TOGGLE_BUTTON_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object (created by the owning button).
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&APP_BAR_TOGGLE_BUTTON_TEMPLATE_SETTINGS_VTABLE)
    }

    /// `KeyboardAcceleratorTextMinWidth`.
    pub fn keyboard_accelerator_text_min_width(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_APPBARTOGGLEBUTTONTEMPLATESETTINGS_KEYBOARDACCELERATORTEXTMINWIDTH)
    }

    pub(crate) fn set_keyboard_accelerator_text_min_width(settings: &DependencyObject, value: f64) {
        set_internal(settings, PROP_APPBARTOGGLEBUTTONTEMPLATESETTINGS_KEYBOARDACCELERATORTEXTMINWIDTH, value);
    }
}
