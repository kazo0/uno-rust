//! `Microsoft.UI.Xaml.Controls.Primitives.ToggleButton`: a button that cycles `IsChecked`
//! through checked, unchecked and (with `IsThreeState`) indeterminate (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToggleButton_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/ToggleButton.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.ToggleButton
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Button.cs
//!
//! Ported: `Initialize` (accepts Enter, :25-33), `OnPropertyChanged2` (`IsChecked` runs
//! `OnIsCheckedChanged` and raises the peer's `ToggleState` property change for listeners, except
//! on a RadioButton peer, :35-69), `ChangeVisualState` (the twelve CommonStates by checked state,
//! then the focus group, :72-175), `OnClick` (toggle, then `ButtonBase::OnClick`, :178-186),
//! `OnChecked`/`OnUnchecked`/`OnIndeterminate` (update the visual state, then raise the event
//! with the button as `OriginalSource`, :189-246), `OnToggle` (:249-301: indeterminate ->
//! unchecked, checked -> indeterminate under `IsThreeState` else unchecked, unchecked -> checked),
//! `OnIsCheckedChanged` (:304-334), `AutomationToggleButtonOnToggle` (:336-345) and
//! `OnCreateAutomationPeer` (:348-372, `toggle_button_automation_peer.rs`). `IsChecked` is an
//! `IReference<bool>`: `None` (a null value) is indeterminate.
//!
//! `OnToggle` and `OnChecked` are virtual: [`ButtonBaseOverrides::on_toggle`] /
//! [`ButtonBaseOverrides::on_checked`] on a subclass's table replace them (RadioButton).
//! `_skipCreateAutomationPeer` (`SetSkipAutomationPeerCreation`, used by internal WinUI parts
//! such as the CommandBar overflow button) has no caller in this port and is not carried.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_TOGGLEBUTTON_CHECKED, EVENT_TOGGLEBUTTON_INDETERMINATE, EVENT_TOGGLEBUTTON_UNCHECKED,
    PROP_BUTTONBASE_ISPOINTEROVER, PROP_BUTTONBASE_ISPRESSED, PROP_TOGGLEBUTTON_ISCHECKED,
    PROP_TOGGLEBUTTON_ISTHREESTATE, TYPE_TOGGLEBUTTON,
};
use uno_props::events::raise_direct_event;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Value};

use super::toggle_button_automation_peer;
use crate::button::{
    BUTTON_BASE_VTABLE, ButtonBase, ButtonBaseOverrides, button_base_property_changed, create_with_handlers,
    go_to_focus_state, is_enabled, update_visual_state,
};
use crate::content_control::{content_control_for_each_child, content_control_validate_set};
use crate::button::button_base_drain_class_data;
use crate::routed_event::EventIndex;
use crate::visual_state_manager::VisualStateManager;

static TOGGLE_BUTTON_OVERRIDES: ButtonBaseOverrides = ButtonBaseOverrides {
    on_click: Some(toggle_button_on_click),
    change_visual_state: Some(change_visual_state),
    ..ButtonBaseOverrides::NONE
};

pub(crate) static TOGGLE_BUTTON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TOGGLEBUTTON),
    base: Some(&BUTTON_BASE_VTABLE),
    create: Some(create_toggle_button),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(toggle_button_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(button_base_drain_class_data),
    overrides: Some(&TOGGLE_BUTTON_OVERRIDES),
    on_create_automation_peer: Some(toggle_button_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

pub(crate) fn create_toggle_button(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_with_handlers(type_index, &TOGGLE_BUTTON_VTABLE)
}

/// `IsChecked` as WinUI's `IReference<bool>`: `None` is indeterminate.
pub(crate) fn is_checked(button: &DependencyObject) -> Option<bool> {
    match button.get_value(PropertyIndex(PROP_TOGGLEBUTTON_ISCHECKED)) {
        Value::Bool(checked) => Some(checked),
        _ => None,
    }
}

pub(crate) fn checked_value(checked: Option<bool>) -> Value {
    checked.map_or(Value::Null, Value::Bool)
}

fn put_is_checked(button: &DependencyObject, checked: Option<bool>) {
    // IsChecked accepts every bool and null; the set cannot fail validation.
    let _ = button.set_value(PropertyIndex(PROP_TOGGLEBUTTON_ISCHECKED), checked_value(checked));
}

fn flag(button: &DependencyObject, property: u32) -> bool {
    matches!(button.get_value(PropertyIndex(property)), Value::Bool(true))
}

/// `OnPropertyChanged2` (ToggleButton_Partial.cpp:35-69). Subclasses chain here.
pub(crate) fn toggle_button_property_changed(object: &DependencyObject, change: &PropertyChange) {
    button_base_property_changed(object, change);
    if change.property.0 != PROP_TOGGLEBUTTON_ISCHECKED {
        return;
    }
    let Some(button) = Weak::from_ref(object).upgrade() else { return };
    on_is_checked_changed(&button);
    toggle_button_automation_peer::raise_toggle_state_changed(&button, &change.old_value, &change.new_value);
}

/// `ChangeVisualState` (ToggleButton_Partial.cpp:72-175).
pub(crate) fn change_visual_state(button: &Strong<DependencyObject>, use_transitions: bool) {
    let enabled = is_enabled(button);
    let pressed = flag(button, PROP_BUTTONBASE_ISPRESSED);
    let pointer_over = flag(button, PROP_BUTTONBASE_ISPOINTEROVER);
    let state = match is_checked(button) {
        None if !enabled => "IndeterminateDisabled",
        None if pressed => "IndeterminatePressed",
        None if pointer_over => "IndeterminatePointerOver",
        None => "Indeterminate",
        Some(true) if !enabled => "CheckedDisabled",
        Some(true) if pressed => "CheckedPressed",
        Some(true) if pointer_over => "CheckedPointerOver",
        Some(true) => "Checked",
        Some(false) if !enabled => "Disabled",
        Some(false) if pressed => "Pressed",
        Some(false) if pointer_over => "PointerOver",
        Some(false) => "Normal",
    };
    VisualStateManager::go_to_state(button, state, use_transitions);
    go_to_focus_state(button, use_transitions);
}

/// `OnClick` (ToggleButton_Partial.cpp:178-186): toggle, then `ButtonBase::OnClick`.
pub(crate) fn toggle_button_on_click(button: &Strong<DependencyObject>) {
    ToggleButton::on_toggle(button);
    ButtonBase::on_click_base(button);
}

/// `OnToggleImpl` (ToggleButton_Partial.cpp:249-301).
fn toggle_button_on_toggle(button: &Strong<DependencyObject>) {
    let next = match is_checked(button) {
        None => Some(false),
        Some(true) if ToggleButton::is_three_state(button) => None,
        Some(true) => Some(false),
        Some(false) => Some(true),
    };
    put_is_checked(button, next);
}

/// `OnIsCheckedChanged` (ToggleButton_Partial.cpp:304-334).
fn on_is_checked_changed(button: &Strong<DependencyObject>) {
    match is_checked(button) {
        None => raise(button, EVENT_TOGGLEBUTTON_INDETERMINATE),
        Some(true) => {
            let on_checked = button
                .class()
                .overrides_chain::<ButtonBaseOverrides>()
                .find_map(|table| table.on_checked)
                .unwrap_or(ToggleButton::on_checked_base);
            on_checked(button);
        }
        Some(false) => raise(button, EVENT_TOGGLEBUTTON_UNCHECKED),
    }
}

/// `OnChecked`/`OnUnchecked`/`OnIndeterminate` (ToggleButton_Partial.cpp:189-246): update the
/// visual state, then raise the event. No borrow is held across the handlers (ADR 0003).
fn raise(button: &Strong<DependencyObject>, event: u32) {
    update_visual_state(button, true);
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(button.clone()));
    raise_direct_event(button, EventIndex(event), &mut args);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.ToggleButton`.
pub struct ToggleButton;

impl ToggleButton {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TOGGLE_BUTTON_VTABLE
    }

    /// Creates a ToggleButton (`new ToggleButton()`).
    pub fn create() -> Strong<DependencyObject> {
        create_toggle_button(TypeIndex(TYPE_TOGGLEBUTTON))
    }

    /// `IsChecked`; `None` is the indeterminate state.
    pub fn is_checked(button: &DependencyObject) -> Option<bool> {
        is_checked(button)
    }

    /// Sets `IsChecked` (`None` = indeterminate).
    pub fn set_is_checked(button: &DependencyObject, checked: Option<bool>) -> Result<(), PropertyError> {
        button.set_value(PropertyIndex(PROP_TOGGLEBUTTON_ISCHECKED), checked_value(checked))
    }

    /// `IsThreeState`.
    pub fn is_three_state(button: &DependencyObject) -> bool {
        flag(button, PROP_TOGGLEBUTTON_ISTHREESTATE)
    }

    /// `OnToggle`: the class's override ([`ButtonBaseOverrides::on_toggle`]), else the
    /// ToggleButton cycle.
    pub fn on_toggle(button: &Strong<DependencyObject>) {
        let on_toggle = button
            .class()
            .overrides_chain::<ButtonBaseOverrides>()
            .find_map(|table| table.on_toggle)
            .unwrap_or(toggle_button_on_toggle);
        on_toggle(button);
    }

    /// `ToggleButton::OnChecked` (ToggleButton_Partial.cpp:189-206), for overrides that chain.
    pub fn on_checked_base(button: &Strong<DependencyObject>) {
        raise(button, EVENT_TOGGLEBUTTON_CHECKED);
    }

    /// `AutomationToggleButtonOnToggle` (ToggleButton_Partial.cpp:336-345): the virtual
    /// `OnClick`.
    pub fn automation_on_toggle(button: &Strong<DependencyObject>) {
        ButtonBase::on_click(button);
    }
}
