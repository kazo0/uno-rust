//! `Microsoft.UI.Xaml.Controls.AppBarButton`: the command button of `CommandBar` and `AppBar`,
//! with an icon, a label and compact/overflow presentations (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AppBarButton_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AppBar/AppBarButton/AppBarButton.partial.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.AppBarButton
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AppBarButton.cs
//!
//! Derives from `Button`. Ported: `SetOverflowStyleParams` (:76-101), `SetDefaultLabelPosition`
//! (:103-113), `GetHasBottomLabel`/`GetHasRightLabel` (:115-129), the `Button.Flyout`
//! opened/closed handlers that refresh the visual state (`OnPropertyChanged2`, :195-260),
//! `OnApplyTemplate` (:264-273), `ChangeVisualState` (:277-353: Button's states, then the
//! `Overflow*` application-view state and, with menu icons, the `Overflow*` common state, then
//! `HasFlyout`/`NoFlyout`, then `AppBarButtonHelpers::ChangeCommonVisualStates`),
//! `OnCreateAutomationPeer` (:356-376), `OnClick` (:378-397: a button without a flyout closes its
//! parent `CommandBar` first), `OnVisibilityChanged` (:399-404), `get_IsInOverflow` (:505-509),
//! `get_KeyboardAcceleratorTextOverride` (:569-584) and `get_IsSubMenuOpen` (:586-600). The
//! shared behaviour is `app_bar_button_helpers.rs`.
//!
//! Not ported: the cascading sub-menu owner (`ISubMenuOwner`, `CascadingMenuHelper`: the
//! overflow `OnPointerEntered`/`Exited`/`KeyDown`/`KeyUp` forwarding and `OpenSubMenu`/
//! `PositionSubMenu`/`CloseSubMenu*`, :138-193 and :602-836). An overflow button's flyout opens
//! through the normal `Button.Flyout` path (`OpenAssociatedFlyout`'s non-overflow branch) — see
//! `tracking/deviations/08-13-command-bar.md`.

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_FLYOUTBASE_CLOSED, EVENT_FLYOUTBASE_OPENED, PROP_APPBARBUTTON_ICON,
    PROP_APPBARBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE, PROP_APPBARBUTTON_LABEL, PROP_APPBARBUTTON_LABELPOSITION,
    PROP_APPBARBUTTON_TEMPLATESETTINGS, PROP_BUTTON_FLYOUT, PROP_BUTTONBASE_ISPOINTEROVER, PROP_BUTTONBASE_ISPRESSED,
    TYPE_APPBARBUTTON,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Value};

use super::app_bar_button_automation_peer;
use super::app_bar_button_helpers::{self as helpers, AppBarButtonData};
use crate::button::{
    BUTTON_VTABLE, ButtonBaseOverrides, button_base_drain_class_data, button_base_on_apply_template,
    button_change_visual_state, button_on_click, create_with_handlers, init_button_data, is_enabled,
    update_visual_state,
};
use crate::content_control::{content_control_for_each_child, content_control_validate_set};
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::routed_event::EventIndex;
use crate::visual_state_manager::VisualStateManager;

static APP_BAR_BUTTON_OVERRIDES: ButtonBaseOverrides = ButtonBaseOverrides {
    on_click: Some(app_bar_button_on_click),
    change_visual_state: Some(change_visual_state),
    ..ButtonBaseOverrides::NONE
};

pub(crate) static APP_BAR_BUTTON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPBARBUTTON),
    base: Some(&BUTTON_VTABLE),
    create: Some(create_app_bar_button),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(app_bar_button_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(app_bar_button_drain_class_data),
    on_apply_template: Some(app_bar_button_on_apply_template),
    overrides: Some(&APP_BAR_BUTTON_OVERRIDES),
    on_create_automation_peer: Some(app_bar_button_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_app_bar_button(type_index: TypeIndex) -> Strong<DependencyObject> {
    let button = create_with_handlers(type_index, &APP_BAR_BUTTON_VTABLE);
    init_button_data(&button, true, Some(Box::new(AppBarButtonData::default())));
    button
}

fn app_bar_button_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    detach_flyout_handlers(object);
    button_base_drain_class_data(object, out);
}

/// `OnPropertyChanged2` (AppBarButton_Partial.cpp:195-262).
fn app_bar_button_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = BUTTON_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(button) = Weak::from_ref(object).upgrade() else { return };
    if change.property.0 == PROP_BUTTON_FLYOUT {
        detach_flyout_handlers(&button);
        if let Value::Object(flyout) = &change.new_value {
            let opened = add_handler_record(
                flyout,
                EventIndex(EVENT_FLYOUTBASE_OPENED),
                on_flyout_open_state_changed,
                std::ptr::null_mut(),
                None,
                false,
            );
            let closed = add_handler_record(
                flyout,
                EventIndex(EVENT_FLYOUTBASE_CLOSED),
                on_flyout_open_state_changed,
                std::ptr::null_mut(),
                None,
                false,
            );
            helpers::with_data(&button, |data| data.flyout_handlers = Some((flyout.downgrade(), opened, closed)));
        }
        update_visual_state(&button, true);
    }
    helpers::on_property_changed(&button, change);
}

fn detach_flyout_handlers(button: &DependencyObject) {
    let Some(Some((flyout, opened, closed))) = helpers::with_data(button, |data| data.flyout_handlers.take()) else {
        return;
    };
    if let Some(flyout) = flyout.upgrade() {
        remove_handler_record(&flyout, opened);
        remove_handler_record(&flyout, closed);
    }
}

/// The flyout's `Opened`/`Closed` handler (AppBarButton_Partial.cpp:217-243): the sub-menu is no
/// longer closing; refresh the visual state. The owner is the flyout's `Button.Flyout` owner.
extern "C" fn on_flyout_open_state_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(button) = crate::flyout_base::attached_owner(sender) else { return };
    if !AppBarButton::is_app_bar_button(&button) {
        return;
    }
    helpers::with_data(&button, |data| data.is_flyout_closing = false);
    update_visual_state(&button, true);
}

/// `OnApplyTemplate` (AppBarButton_Partial.cpp:264-273).
fn app_bar_button_on_apply_template(button: &Strong<DependencyObject>) {
    helpers::on_before_apply_template(button);
    button_base_on_apply_template(button);
    helpers::on_apply_template(button);
}

fn flyout(button: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match button.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) {
        Value::Object(flyout) => Some(flyout),
        _ => None,
    }
}

/// `get_IsSubMenuOpen` (AppBarButton_Partial.cpp:586-600).
fn is_sub_menu_open(button: &DependencyObject) -> bool {
    flyout(button).is_some_and(|flyout| crate::flyout_base::is_open(&flyout))
}

fn flag(button: &DependencyObject, property: u32) -> bool {
    matches!(button.get_value(PropertyIndex(property)), Value::Bool(true))
}

/// `ChangeVisualState` (AppBarButton_Partial.cpp:277-353).
fn change_visual_state(button: &Strong<DependencyObject>, use_transitions: bool) {
    button_change_visual_state(button, use_transitions);
    let Some((overflow, toggles, icons, closing)) = helpers::with_data(button, |data| {
        (data.use_overflow_style, data.is_with_toggle_buttons, data.is_with_icons, data.is_flyout_closing)
    }) else {
        return;
    };
    if overflow {
        let state = match (toggles, icons) {
            (true, true) => "OverflowWithToggleButtonsAndMenuIcons",
            (true, false) => "OverflowWithToggleButtons",
            (false, true) => "OverflowWithMenuIcons",
            (false, false) => "Overflow",
        };
        VisualStateManager::go_to_state(button, state, use_transitions);
        if icons {
            let state = if is_sub_menu_open(button) && !closing {
                Some("OverflowSubMenuOpened")
            } else if flag(button, PROP_BUTTONBASE_ISPRESSED) {
                Some("OverflowPressed")
            } else if flag(button, PROP_BUTTONBASE_ISPOINTEROVER) {
                Some("OverflowPointerOver")
            } else if is_enabled(button) {
                Some("OverflowNormal")
            } else {
                None
            };
            if let Some(state) = state {
                VisualStateManager::go_to_state(button, state, use_transitions);
            }
        }
    }
    let flyout_state = if flyout(button).is_some() { "HasFlyout" } else { "NoFlyout" };
    VisualStateManager::go_to_state(button, flyout_state, use_transitions);
    helpers::change_common_visual_states(button, use_transitions);
}

/// `OnClick` (AppBarButton_Partial.cpp:378-397): a button with no flyout closes its parent
/// CommandBar's overflow first, then `Button::OnClick` runs. No borrow is held across either
/// (ADR 0003).
fn app_bar_button_on_click(button: &Strong<DependencyObject>) {
    if flyout(button).is_none() {
        super::command_bar::on_command_execution(button);
    }
    button_on_click(button);
}

/// `SetOverflowStyleParams` (AppBarButton_Partial.cpp:76-101).
pub(crate) fn set_overflow_style_params(
    button: &Strong<DependencyObject>,
    has_icons: bool,
    has_toggle_buttons: bool,
    has_keyboard_accelerator_text: bool,
) {
    let changed = helpers::with_data(button, |data| {
        let changed = data.is_with_icons != has_icons
            || data.is_with_toggle_buttons != has_toggle_buttons
            || data.is_with_keyboard_accelerator_text != has_keyboard_accelerator_text;
        data.is_with_icons = has_icons;
        data.is_with_toggle_buttons = has_toggle_buttons;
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

/// Entry points for `Microsoft.UI.Xaml.Controls.AppBarButton`.
pub struct AppBarButton;

impl AppBarButton {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &APP_BAR_BUTTON_VTABLE
    }

    /// Creates an AppBarButton (`new AppBarButton()`).
    pub fn create() -> Strong<DependencyObject> {
        create_app_bar_button(TypeIndex(TYPE_APPBARBUTTON))
    }

    /// Whether `object` is an `AppBarButton`.
    pub fn is_app_bar_button(object: &DependencyObject) -> bool {
        super::element_kind(object) == Some(super::ElementKind::Button)
    }

    /// `Label` (empty when unset).
    pub fn label(button: &DependencyObject) -> String {
        string_prop(button, PROP_APPBARBUTTON_LABEL)
    }

    /// Sets `Label`.
    pub fn set_label(button: &DependencyObject, label: &str) -> Result<(), PropertyError> {
        button.set_value(PropertyIndex(PROP_APPBARBUTTON_LABEL), Value::Str(label.into()))
    }

    /// `Icon` (an `IconElement`, or null).
    pub fn icon(button: &DependencyObject) -> Value {
        button.get_value(PropertyIndex(PROP_APPBARBUTTON_ICON))
    }

    /// Sets `Icon`.
    pub fn set_icon(button: &DependencyObject, icon: Value) -> Result<(), PropertyError> {
        button.set_value(PropertyIndex(PROP_APPBARBUTTON_ICON), icon)
    }

    /// `LabelPosition` (`CommandBarLabelPosition`: 0 `Default`, 1 `Collapsed`).
    pub fn label_position(button: &DependencyObject) -> i64 {
        match button.get_value(PropertyIndex(PROP_APPBARBUTTON_LABELPOSITION)) {
            Value::Enum(position) => position,
            _ => 0,
        }
    }

    /// Sets `LabelPosition`.
    pub fn set_label_position(button: &DependencyObject, position: i64) -> Result<(), PropertyError> {
        button.set_value(PropertyIndex(PROP_APPBARBUTTON_LABELPOSITION), Value::Enum(position))
    }

    /// `KeyboardAcceleratorTextOverride` (empty when unset).
    pub fn keyboard_accelerator_text_override(button: &DependencyObject) -> String {
        string_prop(button, PROP_APPBARBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE)
    }

    /// Sets `KeyboardAcceleratorTextOverride`.
    pub fn set_keyboard_accelerator_text_override(button: &DependencyObject, text: &str) -> Result<(), PropertyError> {
        button.set_value(PropertyIndex(PROP_APPBARBUTTON_KEYBOARDACCELERATORTEXTOVERRIDE), Value::Str(text.into()))
    }

    /// `TemplateSettings` (created when the CommandBar first lays out its overflow).
    pub fn template_settings(button: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match button.get_value(PropertyIndex(PROP_APPBARBUTTON_TEMPLATESETTINGS)) {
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

    /// `IsInOverflow`: the button is in its parent CommandBar's overflow.
    pub fn is_in_overflow(button: &Strong<DependencyObject>) -> bool {
        super::is_in_overflow(button)
    }

    /// `DynamicOverflowOrder`.
    pub fn dynamic_overflow_order(button: &DependencyObject) -> i32 {
        super::dynamic_overflow_order(button)
    }

    /// Sets `DynamicOverflowOrder`.
    pub fn set_dynamic_overflow_order(button: &DependencyObject, value: i32) {
        super::set_dynamic_overflow_order(button, value);
    }

    /// `ICommandBarOverflowElement.UseOverflowStyle` (internal in WinUI; exposed for tests and
    /// hosts that render an overflow presenter).
    pub fn use_overflow_style(button: &DependencyObject) -> bool {
        super::use_overflow_style(button)
    }

    /// `GetHasBottomLabel` (AppBarButton_Partial.cpp:115-121).
    pub fn has_bottom_label(button: &DependencyObject) -> bool {
        helpers::has_label_at_position(button, helpers::DEFAULT_LABEL_POSITION_BOTTOM)
    }

    /// `GetHasRightLabel` (AppBarButton_Partial.cpp:123-129).
    pub fn has_right_label(button: &DependencyObject) -> bool {
        helpers::has_label_at_position(button, helpers::DEFAULT_LABEL_POSITION_RIGHT)
    }
}
