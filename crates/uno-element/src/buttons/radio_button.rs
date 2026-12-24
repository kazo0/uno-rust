//! `Microsoft.UI.Xaml.Controls.RadioButton`: a ToggleButton that only checks, unchecking the
//! other buttons of its group, with arrow-key navigation inside the group (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RadioButton_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Button/RadioButton.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.RadioButton
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_RadioButton.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_RadioButton.Pointer.cs
//!
//! Ported: `Initialize` (ignore Enter, register in the unnamed group, :26-36),
//! `DisconnectFrameworkPeerCore` (unregister, :39-56, here the class-data drain),
//! `OnPropertyChanged2` (GroupName re-registers; IsChecked raises the peer's `IsSelected`
//! property change and `ElementSelected`/`ElementRemovedFromSelection` for listeners, :61-141),
//! `OnGroupNamePropertyChanged` (:144-167), `EnterImpl` (a live enter re-runs the group update,
//! :170-182), `OnChecked` (update the group, then raise `Checked`, :184-191), `OnToggle` (only
//! checks, :194-206), the group registry (`Register`/`Unregister`/`UnregisterFromGroup`, :209-375:
//! weak lists keyed by group name), `UpdateRadioButtonGroup` (:377-485: a checked button
//! unchecks every other checked or indeterminate button of its group under the same parent),
//! `GetGroupName` and `GetParentForGroup` (:488-527: a named group is scoped to the visual root,
//! the unnamed group to the visual parent; an empty `GroupName` is the unnamed group, as WinRT's
//! empty HSTRING is null), `AutomationRadioButtonOnToggle` (:529-538), `OnCreateAutomationPeer`
//! (:541-561), `OnKeyDown` (arrow keys move focus within the group, :563-600),
//! `FocusNextElementInGroup` (:602-692) and `ChangeVisualState` (CommonStates, CheckStates, focus,
//! :695-775).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_UIELEMENT_KEYDOWN, PROP_BUTTONBASE_ISPOINTEROVER, PROP_BUTTONBASE_ISPRESSED, PROP_RADIOBUTTON_GROUPNAME,
    PROP_TOGGLEBUTTON_ISCHECKED, TYPE_RADIOBUTTON,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, RoutedEventArgs, Value};

use super::radio_button_automation_peer;
use super::toggle_button::{TOGGLE_BUTTON_VTABLE, ToggleButton, is_checked, toggle_button_property_changed};
use crate::button::{
    ButtonBaseOverrides, button_base_drain_class_data, create_with_handlers, go_to_focus_state, is_enabled,
    set_accepts_return,
};
use crate::content_control::{content_control_for_each_child, content_control_validate_set};
use crate::control::control_enter_tree;
use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::keyboard::KeyRoutedEventArgs;
use crate::live_tree::is_live;
use crate::routed_event::EventIndex;
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;
use crate::visual_tree_helper::VisualTreeHelper;

/// `Windows.System.VirtualKey` arrows.
const VIRTUAL_KEY_LEFT: u32 = 37;
const VIRTUAL_KEY_UP: u32 = 38;
const VIRTUAL_KEY_RIGHT: u32 = 39;
const VIRTUAL_KEY_DOWN: u32 = 40;

static RADIO_BUTTON_OVERRIDES: ButtonBaseOverrides = ButtonBaseOverrides {
    change_visual_state: Some(change_visual_state),
    on_toggle: Some(radio_button_on_toggle),
    on_checked: Some(radio_button_on_checked),
    ..ButtonBaseOverrides::NONE
};

pub(crate) static RADIO_BUTTON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RADIOBUTTON),
    base: Some(&TOGGLE_BUTTON_VTABLE),
    create: Some(create_radio_button),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(radio_button_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(radio_button_drain_class_data),
    on_enter_tree: Some(radio_button_enter_tree),
    overrides: Some(&RADIO_BUTTON_OVERRIDES),
    on_create_automation_peer: Some(radio_button_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

thread_local! {
    /// `DXamlCore::GetRadioButtonGroupsByName`: group name (`None` = unnamed) -> members.
    static GROUPS: RefCell<HashMap<Option<String>, Vec<Weak<DependencyObject>>>> = RefCell::new(HashMap::new());
}

fn create_radio_button(type_index: TypeIndex) -> Strong<DependencyObject> {
    let radio = create_with_handlers(type_index, &RADIO_BUTTON_VTABLE);
    set_accepts_return(&radio, false);
    register(None, &radio);
    // `OnKeyDown` runs the ButtonBase keys first, then the arrows: a second class handler.
    add_handler_record(&radio, EventIndex(EVENT_UIELEMENT_KEYDOWN), on_key_down, std::ptr::null_mut(), None, false);
    radio
}

/// `GetGroupName` (RadioButton_Partial.cpp:488-505): an empty name is no name.
fn group_name(radio: &DependencyObject) -> Option<String> {
    match radio.get_value(PropertyIndex(PROP_RADIOBUTTON_GROUPNAME)) {
        Value::Str(name) if !name.is_empty() => Some(name.to_string()),
        _ => None,
    }
}

fn group_key(value: &Value) -> Option<String> {
    match value {
        Value::Str(name) if !name.is_empty() => Some(name.to_string()),
        _ => None,
    }
}

/// `Register` (RadioButton_Partial.cpp:209-247).
fn register(group: Option<String>, radio: &Strong<DependencyObject>) {
    GROUPS.with(|groups| groups.borrow_mut().entry(group).or_default().insert(0, radio.downgrade()));
}

/// `Unregister`/`UnregisterFromGroup` (RadioButton_Partial.cpp:293-375): drops the button and
/// every dead entry; an emptied group is removed.
fn unregister(group: &Option<String>, radio: &DependencyObject) {
    GROUPS.with(|groups| {
        let mut groups = groups.borrow_mut();
        if let Some(members) = groups.get_mut(group) {
            members.retain(|member| member.upgrade().is_some_and(|member| !std::ptr::eq(&*member, radio)));
            if members.is_empty() {
                groups.remove(group);
            }
        }
    });
}

/// `UnregisterSafe` (RadioButton_Partial.cpp:250-290): the button leaves whichever group holds it.
fn radio_button_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    // At thread exit the table may already be destroyed: no group is left then.
    let keys: Vec<Option<String>> =
        GROUPS.try_with(|groups| groups.borrow().keys().cloned().collect()).unwrap_or_default();
    for key in &keys {
        unregister(key, object);
    }
    button_base_drain_class_data(object, out);
}

/// `OnPropertyChanged2` (RadioButton_Partial.cpp:61-141).
fn radio_button_property_changed(object: &DependencyObject, change: &PropertyChange) {
    toggle_button_property_changed(object, change);
    let Some(radio) = Weak::from_ref(object).upgrade() else { return };
    match change.property.0 {
        PROP_RADIOBUTTON_GROUPNAME => {
            // `OnGroupNamePropertyChanged` (:144-167).
            unregister(&group_key(&change.old_value), &radio);
            register(group_key(&change.new_value), &radio);
            update_radio_button_group(&radio);
        }
        PROP_TOGGLEBUTTON_ISCHECKED => {
            radio_button_automation_peer::raise_selection_events(&radio, &change.old_value, &change.new_value);
        }
        _ => {}
    }
}

/// `EnterImpl` (RadioButton_Partial.cpp:170-182).
fn radio_button_enter_tree(radio: &Strong<DependencyObject>) {
    control_enter_tree(radio);
    if is_live(radio) {
        update_radio_button_group(radio);
    }
}

/// `OnChecked` (RadioButton_Partial.cpp:184-191).
fn radio_button_on_checked(radio: &Strong<DependencyObject>) {
    update_radio_button_group(radio);
    ToggleButton::on_checked_base(radio);
}

/// `OnToggle` (RadioButton_Partial.cpp:194-206): a RadioButton only checks.
fn radio_button_on_toggle(radio: &Strong<DependencyObject>) {
    // IsChecked accepts every bool; the set cannot fail validation.
    let _ = ToggleButton::set_is_checked(radio, Some(true));
}

/// `GetParentForGroup` (RadioButton_Partial.cpp:507-527): the visual root for a named group,
/// else the visual parent.
fn parent_for_group(named: bool, radio: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut parent = VisualTreeHelper::get_parent(radio)?;
    if named {
        while let Some(next) = VisualTreeHelper::get_parent(&parent) {
            parent = next;
        }
    }
    Some(parent)
}

/// `UpdateRadioButtonGroup` (RadioButton_Partial.cpp:377-485). The members are snapshotted and
/// no registry borrow is held while their `IsChecked` changes run (ADR 0003).
fn update_radio_button_group(radio: &Strong<DependencyObject>) {
    if is_checked(radio) == Some(false) {
        return;
    }
    let group = group_name(radio);
    let named = group.is_some();
    let Some(parent) = parent_for_group(named, radio) else { return };
    let members: Vec<Strong<DependencyObject>> =
        GROUPS.with(|groups| groups.borrow().get(&group).map(|m| m.iter().filter_map(Weak::upgrade).collect()))
            .unwrap_or_default();
    for member in members {
        if member.ptr_eq(radio) || is_checked(&member) == Some(false) {
            continue;
        }
        if parent_for_group(named, &member).is_some_and(|other| other.ptr_eq(&parent)) {
            let _ = ToggleButton::set_is_checked(&member, Some(false));
        }
    }
}

/// `OnKeyDown` (RadioButton_Partial.cpp:563-600): after the ButtonBase keys, the arrows move focus
/// within the group.
extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(radio) = Weak::from_ref(sender).upgrade() else { return };
    let Some(key) = args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::original_key) else { return };
    let forward = match key {
        VIRTUAL_KEY_DOWN | VIRTUAL_KEY_RIGHT => true,
        VIRTUAL_KEY_UP | VIRTUAL_KEY_LEFT => false,
        _ => return,
    };
    focus_next_element_in_group(&radio, forward);
    args.set_handled(true);
}

/// `FocusNextElementInGroup` (RadioButton_Partial.cpp:602-692): walks the tab stops from this
/// button (wrapping at the parent's first/last focusable element) to the next RadioButton under
/// the same group parent with the same group name, and focuses it with the keyboard.
fn focus_next_element_in_group(radio: &Strong<DependencyObject>, forward: bool) -> bool {
    let group = group_name(radio);
    let Some(parent) = parent_for_group(group.is_some(), radio) else { return false };
    let first = crate::focus_properties::first_focusable_element(&parent);
    let last = crate::focus_properties::last_focusable_element(&parent);
    let step = |from: &Strong<DependencyObject>| crate::focus_manager::tab_stop_from(from, !forward);
    let mut candidate = if forward {
        if last.as_ref().is_some_and(|last| last.ptr_eq(radio)) { first } else { step(radio) }
    } else if first.as_ref().is_some_and(|first| first.ptr_eq(radio)) {
        last
    } else {
        step(radio)
    };
    let mut considered = vec![radio.clone()];
    while let Some(next) = candidate {
        if considered.iter().any(|seen| seen.ptr_eq(&next)) {
            break;
        }
        if is_assignable_from(TypeIndex(TYPE_RADIOBUTTON), next.type_index()) {
            let common_ancestor = std::iter::successors(VisualTreeHelper::get_parent(&next), |p| VisualTreeHelper::get_parent(p))
                .any(|ancestor| ancestor.ptr_eq(&parent));
            if common_ancestor && group_name(&next) == group {
                return UIElement::focus(&next, FocusState::Keyboard);
            }
        }
        considered.push(next.clone());
        candidate = step(&next);
    }
    false
}

/// `ChangeVisualState` (RadioButton_Partial.cpp:695-775).
fn change_visual_state(radio: &Strong<DependencyObject>, use_transitions: bool) {
    let flag = |property| matches!(radio.get_value(PropertyIndex(property)), Value::Bool(true));
    let common = if !is_enabled(radio) {
        "Disabled"
    } else if flag(PROP_BUTTONBASE_ISPRESSED) {
        "Pressed"
    } else if flag(PROP_BUTTONBASE_ISPOINTEROVER) {
        "PointerOver"
    } else {
        "Normal"
    };
    VisualStateManager::go_to_state(radio, common, use_transitions);
    let check = match is_checked(radio) {
        None => "Indeterminate",
        Some(true) => "Checked",
        Some(false) => "Unchecked",
    };
    VisualStateManager::go_to_state(radio, check, use_transitions);
    go_to_focus_state(radio, use_transitions);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.RadioButton`.
pub struct RadioButton;

impl RadioButton {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RADIO_BUTTON_VTABLE
    }

    /// Creates a RadioButton (`new RadioButton()`).
    pub fn create() -> Strong<DependencyObject> {
        create_radio_button(TypeIndex(TYPE_RADIOBUTTON))
    }

    /// `GroupName` (`""` when unset, as the WinRT getter returns an empty string for null).
    pub fn group_name(radio: &DependencyObject) -> String {
        group_name(radio).unwrap_or_default()
    }

    /// `AutomationRadioButtonOnToggle` (RadioButton_Partial.cpp:529-538): the virtual `OnClick`.
    pub fn automation_on_toggle(radio: &Strong<DependencyObject>) {
        crate::button::ButtonBase::on_click(radio);
    }
}
