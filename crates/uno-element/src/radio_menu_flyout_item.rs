//! `Microsoft.UI.Xaml.Controls.RadioMenuFlyoutItem`: a menu item that is always checked on
//! invoke and unchecks the other checked item of its `GroupName` (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/RadioMenuFlyoutItem/RadioMenuFlyoutItem.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/RadioMenuFlyoutItem/RadioMenuFlyoutItem.cs
//! Implements: Microsoft.UI.Xaml.Controls.RadioMenuFlyoutItem
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs
//!
//! WinUI's `RadioMenuFlyoutItem` derives publicly from `MenuFlyoutItem` and secretly from
//! `ToggleMenuFlyoutItem`; this port matches Uno: it derives from `MenuFlyoutItem`, duplicates
//! the toggle item's check rendering (`HasToggle` true, same CheckStates walk), always checks
//! itself on `Invoke`, keeps a thread-local `GroupName -> item` selection map (`s_selectionMap`),
//! and exposes `ToggleMenuFlyoutItemAutomationPeer` (the Toggle pattern) as its peer.
//! `RadioMenuFlyoutItem.AreCheckStatesEnabled` is an attached property on `MenuFlyoutSubItem`
//! that makes the sub-menu show its `Checked`/`Unchecked` state when any radio item is checked.

use std::cell::RefCell;
use std::collections::HashMap;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_RADIOMENUFLYOUTITEM_ARECHECKSTATESENABLED, PROP_RADIOMENUFLYOUTITEM_GROUPNAME,
    PROP_RADIOMENUFLYOUTITEM_ISCHECKED, TYPE_RADIOMENUFLYOUTITEM,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::focus_events::FocusState;
use crate::menu_flyout_item::{
    self, MENU_FLYOUT_ITEM_BASE_VTABLE, MENU_FLYOUT_ITEM_VTABLE, MenuFlyoutItemOverrides,
    attach_item_template_settings, create_item_object, item_is_enabled, item_property_changed,
    parent_presenter, register_item_handlers, should_be_narrow, update_visual_state,
    with_item_sub_data,
};
use crate::menu_flyout_presenter::MenuFlyoutPresenter;
use crate::radio_menu_flyout_item_automation_peer;
use crate::toggle_menu_flyout_item_automation_peer;
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

/// Per-radio-item state (`m_lastRegisteredGroupName`, Uno-specific).
struct RadioData {
    last_registered_group: Option<String>,
}

thread_local! {
    /// `s_selectionMap`: the checked item per `GroupName` (weak, like WinUI).
    static SELECTION_MAP: RefCell<HashMap<String, Weak<DependencyObject>>> = RefCell::new(HashMap::new());
}

static RADIO_OVERRIDES: MenuFlyoutItemOverrides = MenuFlyoutItemOverrides {
    invoke: Some(radio_invoke),
    change_visual_state: Some(radio_change_visual_state),
    has_toggle: Some(has_toggle),
};

pub(crate) static RADIO_MENU_FLYOUT_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RADIOMENUFLYOUTITEM),
    base: Some(&MENU_FLYOUT_ITEM_VTABLE),
    create: Some(create_radio_menu_flyout_item),
    on_property_changed: Some(radio_property_changed),
    drain_class_data: MENU_FLYOUT_ITEM_BASE_VTABLE.drain_class_data,
    for_each_child: MENU_FLYOUT_ITEM_BASE_VTABLE.for_each_child,
    overrides: Some(&RADIO_OVERRIDES),
    on_create_automation_peer: Some(radio_menu_flyout_item_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_radio_menu_flyout_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    let item = create_item_object(type_index, &RADIO_MENU_FLYOUT_ITEM_VTABLE);
    menu_flyout_item::init_item_sub_data(&item, RadioData { last_registered_group: None });
    register_item_handlers(&item);
    attach_item_template_settings(&item);
    item
}

fn has_toggle(_item: &DependencyObject) -> bool {
    true
}

/// `RadioMenuFlyoutItem.IsChecked` (default false).
pub(crate) fn is_checked(item: &DependencyObject) -> bool {
    matches!(
        item.get_value(PropertyIndex(PROP_RADIOMENUFLYOUTITEM_ISCHECKED)),
        Value::Bool(true)
    )
}

/// `RadioMenuFlyoutItem.GroupName` (empty when unset).
pub(crate) fn group_name(item: &DependencyObject) -> String {
    match item.get_value(PropertyIndex(PROP_RADIOMENUFLYOUTITEM_GROUPNAME)) {
        Value::Str(name) => name.to_string(),
        _ => String::new(),
    }
}

/// `RadioMenuFlyoutItem::Invoke` (RadioMenuFlyoutItem.cpp:101-108): always checks, then the
/// base item's invoke.
fn radio_invoke(item: &Strong<DependencyObject>) {
    if !is_checked(item) {
        let _ = item.set_value(PropertyIndex(PROP_RADIOMENUFLYOUTITEM_ISCHECKED), Value::Bool(true));
    } else {
        update_checked_item_in_group(item);
    }
    menu_flyout_item::item_invoke(item);
}

/// `RadioMenuFlyoutItem::OnPropertyChanged` (RadioMenuFlyoutItem.cpp:47-62).
fn radio_property_changed(object: &DependencyObject, change: &PropertyChange) {
    item_property_changed(object, change);
    let Some(item) = Weak::from_ref(object).upgrade() else { return };
    match change.property.0 {
        PROP_RADIOMENUFLYOUTITEM_ISCHECKED => {
            update_visual_state(&item, true);
            if is_checked(&item) {
                update_checked_item_in_group(&item);
            }
            toggle_menu_flyout_item_automation_peer::raise_toggle_state_changed(
                &item,
                &change.old_value,
                &change.new_value,
            );
        }
        PROP_RADIOMENUFLYOUTITEM_GROUPNAME => {
            if is_checked(&item) {
                update_checked_item_in_group(&item);
            }
        }
        _ => {}
    }
}

/// `RadioMenuFlyoutItem::UpdateCheckedItemInGroup` (RadioMenuFlyoutItem.cpp:81-101): unchecks
/// the previous item of the group and registers this one. No map borrow is held across the
/// previous item's property change.
fn update_checked_item_in_group(item: &Strong<DependencyObject>) {
    if !is_checked(item) {
        return;
    }
    let group = group_name(item);
    let previous = SELECTION_MAP.with(|map| map.borrow().get(&group).and_then(Weak::upgrade));
    if let Some(previous) = previous
        && !previous.ptr_eq(item)
    {
        let _ = previous.set_value(
            PropertyIndex(PROP_RADIOMENUFLYOUTITEM_ISCHECKED),
            Value::Bool(false),
        );
    }
    let last = with_item_sub_data(item, |data: &mut RadioData| data.last_registered_group.clone())
        .flatten();
    if let Some(last) = &last
        && *last != group
    {
        SELECTION_MAP.with(|map| {
            let mut map = map.borrow_mut();
            if map
                .get(last)
                .is_some_and(|weak| weak.upgrade().is_some_and(|object| object.ptr_eq(item)))
            {
                map.remove(last);
            }
        });
    }
    SELECTION_MAP.with(|map| {
        map.borrow_mut().insert(group.clone(), item.downgrade());
    });
    with_item_sub_data(item, |data: &mut RadioData| {
        data.last_registered_group = Some(group);
    });
}

/// `RadioMenuFlyoutItem::ChangeVisualState` (RadioMenuFlyoutItem.cs:170-267).
fn radio_change_visual_state(item: &Strong<DependencyObject>, use_transitions: bool) {
    let (has_icon, has_accel) = parent_presenter(item)
        .map(|presenter| {
            (
                MenuFlyoutPresenter::contains_icon_items(&presenter),
                MenuFlyoutPresenter::contains_items_with_keyboard_accelerator_text(&presenter),
            )
        })
        .unwrap_or((false, false));
    let enabled = item_is_enabled(item);
    let checked = is_checked(item);
    let (pressed, pointer_over) = menu_flyout_item::with_item_data(item, |data| {
        (data.is_pressed, data.is_pointer_over)
    })
    .unwrap_or((false, false));

    // CommonStates
    let common = if !enabled {
        "Disabled"
    } else if pressed {
        "Pressed"
    } else if pointer_over {
        "PointerOver"
    } else {
        "Normal"
    };
    VisualStateManager::go_to_state(item, common, use_transitions);

    // FocusStates
    if crate::button::template_has_state(item, "Unfocused") {
        let focus = UIElement::focus_state(item);
        let focus_state = if focus != FocusState::Unfocused && enabled {
            if focus == FocusState::Pointer { "PointerFocused" } else { "Focused" }
        } else {
            "Unfocused"
        };
        VisualStateManager::go_to_state(item, focus_state, use_transitions);
    }

    // CheckStates
    let check = match (checked, has_icon) {
        (true, true) => "CheckedWithIcon",
        (false, true) => "UncheckedWithIcon",
        (true, false) => "Checked",
        (false, false) => "Unchecked",
    };
    VisualStateManager::go_to_state(item, check, use_transitions);

    // PaddingSizeStates
    let padding = if should_be_narrow(item) { "NarrowPadding" } else { "DefaultPadding" };
    VisualStateManager::go_to_state(item, padding, use_transitions);

    // KeyboardAcceleratorTextVisibility
    let accel = if has_accel { "KeyboardAcceleratorTextVisible" } else { "KeyboardAcceleratorTextCollapsed" };
    VisualStateManager::go_to_state(item, accel, use_transitions);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.RadioMenuFlyoutItem`.
pub struct RadioMenuFlyoutItem;

impl RadioMenuFlyoutItem {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RADIO_MENU_FLYOUT_ITEM_VTABLE
    }

    /// Creates an unchecked radio menu item.
    pub fn create() -> Strong<DependencyObject> {
        create_radio_menu_flyout_item(TypeIndex(TYPE_RADIOMENUFLYOUTITEM))
    }

    /// Whether `object` is a `RadioMenuFlyoutItem`.
    pub fn is_radio_menu_flyout_item(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_RADIOMENUFLYOUTITEM), object.type_index())
    }

    /// `RadioMenuFlyoutItem.IsChecked`.
    pub fn is_checked(item: &DependencyObject) -> bool {
        is_checked(item)
    }

    /// Sets `RadioMenuFlyoutItem.IsChecked`.
    pub fn set_is_checked(item: &DependencyObject, checked: bool) -> Result<(), PropertyError> {
        item.set_value(
            PropertyIndex(PROP_RADIOMENUFLYOUTITEM_ISCHECKED),
            Value::Bool(checked),
        )
    }

    /// `RadioMenuFlyoutItem.GroupName`.
    pub fn group_name(item: &DependencyObject) -> String {
        group_name(item)
    }

    /// Sets `RadioMenuFlyoutItem.GroupName`.
    pub fn set_group_name(item: &DependencyObject, name: &str) -> Result<(), PropertyError> {
        item.set_value(
            PropertyIndex(PROP_RADIOMENUFLYOUTITEM_GROUPNAME),
            Value::Str(name.into()),
        )
    }

    /// `RadioMenuFlyoutItem.GetAreCheckStatesEnabled(subMenu)`.
    pub fn are_check_states_enabled(sub_menu: &DependencyObject) -> bool {
        matches!(
            sub_menu.get_value(PropertyIndex(PROP_RADIOMENUFLYOUTITEM_ARECHECKSTATESENABLED)),
            Value::Bool(true)
        )
    }

    /// `RadioMenuFlyoutItem.SetAreCheckStatesEnabled(subMenu, value)`.
    pub fn set_are_check_states_enabled(
        sub_menu: &DependencyObject,
        enabled: bool,
    ) -> Result<(), PropertyError> {
        sub_menu.set_value(
            PropertyIndex(PROP_RADIOMENUFLYOUTITEM_ARECHECKSTATESENABLED),
            Value::Bool(enabled),
        )
    }
}
