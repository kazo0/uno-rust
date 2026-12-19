//! `Microsoft.UI.Xaml.Controls.AppBarToggleButton`: the toggle command of `CommandBar` and
//! `AppBar`, with an icon, a label and compact/overflow presentations (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AppBarToggleButton_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AppBar/AppBarToggleButton/AppBarToggleButton.partial.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.AppBarToggleButton
//!
//! Derives from `ToggleButton`. Ported: `SetOverflowStyleParams` (:60-78), `SetDefaultLabelPosition`
//! (:80-90), `GetHasBottomLabel`/`GetHasRightLabel` (:92-106), `OnPropertyChanged2` (:108-113),
//! `OnApplyTemplate` (:117-123), `ChangeVisualState` (:131-199: ToggleButton's states, then
//! `Overflow`/`OverflowWithMenuIcons` and the `Overflow*`/`OverflowChecked*` common state, then
//! `AppBarButtonHelpers::ChangeCommonVisualStates`), `OnCreateAutomationPeer` (:201-218),
//! `OnClick` (:220-228: closes the parent `CommandBar`, then `ToggleButton::OnClick`),
//! `OnVisibilityChanged` (:230-234) and `get_IsInOverflow`. `OnPointerEntered`'s
//! `CloseSubMenusOnPointerEntered` needs the cascading sub-menu helper, which is not ported
//! (`tracking/deviations/08-13-command-bar.md`).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_APPBARTOGGLEBUTTON_ICON, PROP_APPBARTOGGLEBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE,
    PROP_APPBARTOGGLEBUTTON_LABEL, PROP_APPBARTOGGLEBUTTON_LABELPOSITION, PROP_APPBARTOGGLEBUTTON_TEMPLATESETTINGS,
    PROP_BUTTONBASE_ISPOINTEROVER, PROP_BUTTONBASE_ISPRESSED, TYPE_APPBARTOGGLEBUTTON,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use super::app_bar_button_helpers::{self as helpers, AppBarButtonData};
use super::app_bar_toggle_button_automation_peer;
use crate::button::{
    ButtonBaseOverrides, button_base_drain_class_data, button_base_on_apply_template, create_with_handlers,
    init_button_data, is_enabled, update_visual_state,
};
use crate::buttons::toggle_button::{
    TOGGLE_BUTTON_VTABLE, change_visual_state as toggle_change_visual_state, is_checked, toggle_button_on_click,
};
use crate::content_control::{content_control_for_each_child, content_control_validate_set};
use crate::visual_state_manager::VisualStateManager;

static APP_BAR_TOGGLE_BUTTON_OVERRIDES: ButtonBaseOverrides = ButtonBaseOverrides {
    on_click: Some(app_bar_toggle_button_on_click),
    change_visual_state: Some(change_visual_state),
    ..ButtonBaseOverrides::NONE
};

pub(crate) static APP_BAR_TOGGLE_BUTTON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPBARTOGGLEBUTTON),
    base: Some(&TOGGLE_BUTTON_VTABLE),
    create: Some(create_app_bar_toggle_button),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(app_bar_toggle_button_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(button_base_drain_class_data),
    on_apply_template: Some(app_bar_toggle_button_on_apply_template),
    overrides: Some(&APP_BAR_TOGGLE_BUTTON_OVERRIDES),
    on_create_automation_peer: Some(app_bar_toggle_button_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_app_bar_toggle_button(type_index: TypeIndex) -> Strong<DependencyObject> {
    let button = create_with_handlers(type_index, &APP_BAR_TOGGLE_BUTTON_VTABLE);
    init_button_data(&button, true, Some(Box::new(AppBarButtonData::default())));
    button
}

/// `OnPropertyChanged2` (AppBarToggleButton_Partial.cpp:108-113).
fn app_bar_toggle_button_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = TOGGLE_BUTTON_VTABLE.find_property_changed() {
        base(object, change);
    }
    if let Some(button) = Weak::from_ref(object).upgrade() {
        helpers::on_property_changed(&button, change);
    }
}

/// `OnApplyTemplate` (AppBarToggleButton_Partial.cpp:117-123).
fn app_bar_toggle_button_on_apply_template(button: &Strong<DependencyObject>) {
    helpers::on_before_apply_template(button);
    button_base_on_apply_template(button);
    helpers::on_apply_template(button);
}

fn flag(button: &DependencyObject, property: u32) -> bool {
    matches!(button.get_value(PropertyIndex(property)), Value::Bool(true))
}

/// `ChangeVisualState` (AppBarToggleButton_Partial.cpp:131-199).
fn change_visual_state(button: &Strong<DependencyObject>, use_transitions: bool) {
    toggle_change_visual_state(button, use_transitions);
    let Some((overflow, icons)) = helpers::with_data(button, |data| (data.use_overflow_style, data.is_with_icons))
    else {
        return;
    };
    if overflow {
        let state = if icons { "OverflowWithMenuIcons" } else { "Overflow" };
        VisualStateManager::go_to_state(button, state, use_transitions);
        let pressed = flag(button, PROP_BUTTONBASE_ISPRESSED);
        let pointer_over = flag(button, PROP_BUTTONBASE_ISPOINTEROVER);
        let state = match is_checked(button) == Some(true) {
            true if pressed => Some("OverflowCheckedPressed"),
            true if pointer_over => Some("OverflowCheckedPointerOver"),
            true if is_enabled(button) => Some("OverflowChecked"),
            false if pressed => Some("OverflowPressed"),
            false if pointer_over => Some("OverflowPointerOver"),
            false if is_enabled(button) => Some("OverflowNormal"),
            _ => None,
        };
        if let Some(state) = state {
            VisualStateManager::go_to_state(button, state, use_transitions);
        }
    }
    helpers::change_common_visual_states(button, use_transitions);
}

/// `OnClick` (AppBarToggleButton_Partial.cpp:220-228): close the parent CommandBar's overflow,
/// then `ToggleButton::OnClick` (toggle, `Click`, command). No borrow is held across them.
fn app_bar_toggle_button_on_click(button: &Strong<DependencyObject>) {
    super::command_bar::on_command_execution(button);
    toggle_button_on_click(button);
}

/// `SetOverflowStyleParams` (AppBarToggleButton_Partial.cpp:60-78).
pub(crate) fn set_overflow_style_params(
    button: &Strong<DependencyObject>,
    has_icons: bool,
    has_keyboard_accelerator_text: bool,
) {
    let changed = helpers::with_data(button, |data| {
        let changed =
            data.is_with_icons != has_icons || data.is_with_keyboard_accelerator_text != has_keyboard_accelerator_text;
        data.is_with_icons = has_icons;
        data.is_with_keyboard_accelerator_text = has_keyboard_accelerator_text;
        changed
    })
    .unwrap_or(false);
    if changed {
        update_visual_state(button, true);
    }
}

fn string_prop(button: &DependencyObject, property: u32) -> String {
    match button.get_value(PropertyIndex(property)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.AppBarToggleButton`.
pub struct AppBarToggleButton;

impl AppBarToggleButton {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &APP_BAR_TOGGLE_BUTTON_VTABLE
    }

    /// Creates an AppBarToggleButton (`new AppBarToggleButton()`).
    pub fn create() -> Strong<DependencyObject> {
        create_app_bar_toggle_button(TypeIndex(TYPE_APPBARTOGGLEBUTTON))
    }

    /// Whether `object` is an `AppBarToggleButton`.
    pub fn is_app_bar_toggle_button(object: &DependencyObject) -> bool {
        super::element_kind(object) == Some(super::ElementKind::ToggleButton)
    }

    /// `Label` (empty when unset).
    pub fn label(button: &DependencyObject) -> String {
        string_prop(button, PROP_APPBARTOGGLEBUTTON_LABEL)
    }

    /// Sets `Label`.
    pub fn set_label(button: &DependencyObject, label: &str) -> Result<(), PropertyError> {
        button.set_value(PropertyIndex(PROP_APPBARTOGGLEBUTTON_LABEL), Value::Str(label.into()))
    }

    /// `Icon` (an `IconElement`, or null).
    pub fn icon(button: &DependencyObject) -> Value {
        button.get_value(PropertyIndex(PROP_APPBARTOGGLEBUTTON_ICON))
    }

    /// Sets `Icon`.
    pub fn set_icon(button: &DependencyObject, icon: Value) -> Result<(), PropertyError> {
        button.set_value(PropertyIndex(PROP_APPBARTOGGLEBUTTON_ICON), icon)
    }

    /// `LabelPosition` (`CommandBarLabelPosition`: 0 `Default`, 1 `Collapsed`).
    pub fn label_position(button: &DependencyObject) -> i64 {
        match button.get_value(PropertyIndex(PROP_APPBARTOGGLEBUTTON_LABELPOSITION)) {
            Value::Enum(position) => position,
            _ => 0,
        }
    }

    /// Sets `LabelPosition`.
    pub fn set_label_position(button: &DependencyObject, position: i64) -> Result<(), PropertyError> {
        button.set_value(PropertyIndex(PROP_APPBARTOGGLEBUTTON_LABELPOSITION), Value::Enum(position))
    }

    /// `KeyboardAcceleratorTextOverride` (empty when unset).
    pub fn keyboard_accelerator_text_override(button: &DependencyObject) -> String {
        string_prop(button, PROP_APPBARTOGGLEBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE)
    }

    /// Sets `KeyboardAcceleratorTextOverride`.
    pub fn set_keyboard_accelerator_text_override(button: &DependencyObject, text: &str) -> Result<(), PropertyError> {
        button.set_value(
            PropertyIndex(PROP_APPBARTOGGLEBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE),
            Value::Str(text.into()),
        )
    }

    /// `TemplateSettings` (created when the CommandBar first lays out its overflow).
    pub fn template_settings(button: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match button.get_value(PropertyIndex(PROP_APPBARTOGGLEBUTTON_TEMPLATESETTINGS)) {
            Value::Object(settings) => Some(settings),
            _ => None,
        }
    }

    /// `IsCompact`.
    pub fn is_compact(button: &DependencyObject) -> bool {
        super::is_compact(button)
    }

    /// Sets `IsCompact`.
    pub fn set_is_compact(button: &Strong<DependencyObject>, value: bool) {
        super::set_is_compact(button, value);
    }

    /// `IsInOverflow`.
    pub fn is_in_overflow(button: &Strong<DependencyObject>) -> bool {
        super::is_in_overflow(button)
    }

    /// `ICommandBarOverflowElement.UseOverflowStyle`.
    pub fn use_overflow_style(button: &DependencyObject) -> bool {
        super::use_overflow_style(button)
    }

    /// `GetHasBottomLabel`.
    pub fn has_bottom_label(button: &DependencyObject) -> bool {
        helpers::has_label_at_position(button, helpers::DEFAULT_LABEL_POSITION_BOTTOM)
    }

    /// `GetHasRightLabel`.
    pub fn has_right_label(button: &DependencyObject) -> bool {
        helpers::has_label_at_position(button, helpers::DEFAULT_LABEL_POSITION_RIGHT)
    }
}
