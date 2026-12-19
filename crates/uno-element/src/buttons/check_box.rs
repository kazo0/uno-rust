//! `Microsoft.UI.Xaml.Controls.CheckBox`: a ToggleButton with a check glyph, combined
//! check/interaction visual states and `+`/`-` keys (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/CheckBox_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Button/CheckBox.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.CheckBox
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CheckBox.cs
//!
//! Ported: `Initialize` (CheckBox ignores Enter, :21-32), `OnKeyDownInternal` (after the
//! ButtonBase keys, a two-state CheckBox checks on `Add` and unchecks on `Subtract`, :34-72),
//! `OnApplyTemplate` (a `CheckGlyph` whose `HighContrastAdjustment` is unset gets `None`, :74-101),
//! `OnCreateAutomationPeer` (:103-123, `check_box_automation_peer.rs`) and `ChangeVisualState`
//! (:125-271: the combined `{Unchecked,Checked,Indeterminate}{Normal,PointerOver,Pressed,
//! Disabled}` state; when the template has no combined state, the older interaction group and
//! `Checked`/`Unchecked`/`Indeterminate` group; then the focus group). Toggling, the events and
//! the Toggle peer pattern come from [`super::ToggleButton`].

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_UIELEMENT_KEYDOWN, PROP_BUTTONBASE_ISPOINTEROVER, PROP_BUTTONBASE_ISPRESSED,
    PROP_UIELEMENT_HIGHCONTRASTADJUSTMENT, TYPE_CHECKBOX,
};
use uno_props::{ClassVTable, DependencyObject, LocalValue, RoutedEventArgs, Value};

use super::check_box_automation_peer;
use super::toggle_button::{TOGGLE_BUTTON_VTABLE, ToggleButton, is_checked, toggle_button_property_changed};
use crate::button::{
    ButtonBaseOverrides, button_base_drain_class_data, button_base_on_apply_template, create_with_handlers,
    go_to_focus_state, is_enabled, set_accepts_return,
};
use crate::content_control::{content_control_for_each_child, content_control_validate_set};
use crate::control::Control;
use crate::event_manager::add_handler_record;
use crate::keyboard::KeyRoutedEventArgs;
use crate::routed_event::EventIndex;
use crate::visual_state_manager::VisualStateManager;

/// `Windows.System.VirtualKey.Add` / `Subtract` (the numeric keypad `+` and `-`).
const VIRTUAL_KEY_ADD: u32 = 107;
const VIRTUAL_KEY_SUBTRACT: u32 = 109;

static CHECK_BOX_OVERRIDES: ButtonBaseOverrides =
    ButtonBaseOverrides { change_visual_state: Some(change_visual_state), ..ButtonBaseOverrides::NONE };

pub(crate) static CHECK_BOX_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CHECKBOX),
    base: Some(&TOGGLE_BUTTON_VTABLE),
    create: Some(create_check_box),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(toggle_button_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(button_base_drain_class_data),
    on_apply_template: Some(check_box_on_apply_template),
    overrides: Some(&CHECK_BOX_OVERRIDES),
    on_create_automation_peer: Some(check_box_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_check_box(type_index: TypeIndex) -> Strong<DependencyObject> {
    let check_box = create_with_handlers(type_index, &CHECK_BOX_VTABLE);
    // `Initialize`: ignore the ENTER key.
    set_accepts_return(&check_box, false);
    // `OnKeyDownInternal` runs after the ButtonBase keys: a second class handler.
    add_handler_record(&check_box, EventIndex(EVENT_UIELEMENT_KEYDOWN), on_key_down, std::ptr::null_mut(), None, false);
    check_box
}

/// The CheckBox tail of `OnKeyDownInternal` (CheckBox_Partial.cpp:34-72).
extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(check_box) = Weak::from_ref(sender).upgrade() else { return };
    let Some(key) = args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::key) else { return };
    if ToggleButton::is_three_state(&check_box) || !is_enabled(&check_box) {
        return;
    }
    let checked = match key {
        VIRTUAL_KEY_ADD => true,
        VIRTUAL_KEY_SUBTRACT => false,
        _ => return,
    };
    args.set_handled(true);
    let _ = check_box.set_value(PropertyIndex(uno_meta::tables::PROP_BUTTONBASE_ISPRESSED), Value::Bool(false));
    // IsChecked accepts every bool; the set cannot fail validation.
    let _ = ToggleButton::set_is_checked(&check_box, Some(checked));
}

/// `OnApplyTemplate` (CheckBox_Partial.cpp:74-101).
fn check_box_on_apply_template(check_box: &Strong<DependencyObject>) {
    button_base_on_apply_template(check_box);
    if let Some(glyph) = Control::get_template_child(check_box, "CheckGlyph")
        && matches!(glyph.read_local_value(PropertyIndex(PROP_UIELEMENT_HIGHCONTRASTADJUSTMENT)), LocalValue::Unset)
    {
        // `ElementHighContrastAdjustment.None`, so the back plate does not draw over the box.
        let _ = glyph.set_value(PropertyIndex(PROP_UIELEMENT_HIGHCONTRASTADJUSTMENT), Value::Enum(0));
    }
}

/// `ChangeVisualState` (CheckBox_Partial.cpp:125-271).
fn change_visual_state(check_box: &Strong<DependencyObject>, use_transitions: bool) {
    let enabled = is_enabled(check_box);
    let flag = |property| matches!(check_box.get_value(PropertyIndex(property)), Value::Bool(true));
    let interaction = if !enabled {
        "Disabled"
    } else if flag(PROP_BUTTONBASE_ISPRESSED) {
        "Pressed"
    } else if flag(PROP_BUTTONBASE_ISPOINTEROVER) {
        "PointerOver"
    } else {
        "Normal"
    };
    let check = match is_checked(check_box) {
        None => "Indeterminate",
        Some(true) => "Checked",
        Some(false) => "Unchecked",
    };
    let combined = format!("{check}{interaction}");
    // Probe for the combined state so an older template does not record a missing state.
    let has_combined = crate::button::template_has_state(check_box, &combined);
    if !(has_combined && VisualStateManager::go_to_state(check_box, &combined, use_transitions)) {
        // Older (pre-TH) templates: the interaction group, then the check group.
        VisualStateManager::go_to_state(check_box, interaction, use_transitions);
        VisualStateManager::go_to_state(check_box, check, use_transitions);
    }
    go_to_focus_state(check_box, use_transitions);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.CheckBox`.
pub struct CheckBox;

impl CheckBox {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CHECK_BOX_VTABLE
    }

    /// Creates a CheckBox (`new CheckBox()`).
    pub fn create() -> Strong<DependencyObject> {
        create_check_box(TypeIndex(TYPE_CHECKBOX))
    }
}
