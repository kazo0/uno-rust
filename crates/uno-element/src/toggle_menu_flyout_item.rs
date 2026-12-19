//! `Microsoft.UI.Xaml.Controls.ToggleMenuFlyoutItem`: a menu item that toggles `IsChecked`
//! (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToggleMenuFlyoutItem_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/ToggleMenuFlyoutItem/ToggleMenuFlyoutItem.cs
//! Implements: Microsoft.UI.Xaml.Controls.ToggleMenuFlyoutItem
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs
//!
//! `Invoke` flips `IsChecked` then runs the base `MenuFlyoutItem::Invoke`; `OnPropertyChanged2`
//! updates the visual state and raises the peer's `ToggleState` property change for listeners;
//! `ChangeVisualState` drives CommonStates, CheckStates (Checked/Unchecked with the icon
//! variants), PaddingSizeStates and KeyboardAcceleratorTextVisibility, plus FocusStates when the
//! template defines them. `HasToggle` is true so the presenter reserves the check column.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_MENUFLYOUTITEM_TEMPLATESETTINGS, PROP_TOGGLEMENUFLYOUTITEM_ISCHECKED,
    TYPE_TOGGLEMENUFLYOUTITEM,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::focus_events::FocusState;
use crate::menu_flyout_item::{
    self, MENU_FLYOUT_ITEM_BASE_VTABLE, MENU_FLYOUT_ITEM_VTABLE, MenuFlyoutItemOverrides,
    attach_item_template_settings, create_item_object, item_is_enabled, item_property_changed,
    parent_presenter, register_item_handlers, should_be_narrow, update_visual_state,
};
use crate::menu_flyout_presenter::MenuFlyoutPresenter;
use crate::toggle_menu_flyout_item_automation_peer;
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

static TOGGLE_OVERRIDES: MenuFlyoutItemOverrides = MenuFlyoutItemOverrides {
    invoke: Some(toggle_invoke),
    change_visual_state: Some(toggle_change_visual_state),
    has_toggle: Some(has_toggle),
};

pub(crate) static TOGGLE_MENU_FLYOUT_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TOGGLEMENUFLYOUTITEM),
    base: Some(&MENU_FLYOUT_ITEM_VTABLE),
    create: Some(create_toggle_menu_flyout_item),
    on_property_changed: Some(toggle_property_changed),
    drain_class_data: MENU_FLYOUT_ITEM_BASE_VTABLE.drain_class_data,
    for_each_child: MENU_FLYOUT_ITEM_BASE_VTABLE.for_each_child,
    overrides: Some(&TOGGLE_OVERRIDES),
    on_create_automation_peer: Some(toggle_menu_flyout_item_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_toggle_menu_flyout_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    let item = create_item_object(type_index, &TOGGLE_MENU_FLYOUT_ITEM_VTABLE);
    register_item_handlers(&item);
    attach_item_template_settings(&item);
    item
}

fn has_toggle(_item: &DependencyObject) -> bool {
    true
}

/// `ToggleMenuFlyoutItem.IsChecked` (default false).
pub(crate) fn is_checked(item: &DependencyObject) -> bool {
    matches!(
        item.get_value(PropertyIndex(PROP_TOGGLEMENUFLYOUTITEM_ISCHECKED)),
        Value::Bool(true)
    )
}

/// `ToggleMenuFlyoutItem::Invoke` (ToggleMenuFlyoutItem_Partial.cpp:133-147): flip, then the
/// base item's invoke.
fn toggle_invoke(item: &Strong<DependencyObject>) {
    let _ = item.set_value(
        PropertyIndex(PROP_TOGGLEMENUFLYOUTITEM_ISCHECKED),
        Value::Bool(!is_checked(item)),
    );
    menu_flyout_item::item_invoke(item);
}

/// `ToggleMenuFlyoutItem::OnPropertyChanged2` (ToggleMenuFlyoutItem_Partial.cpp:149-186).
fn toggle_property_changed(object: &DependencyObject, change: &PropertyChange) {
    item_property_changed(object, change);
    if change.property.0 != PROP_TOGGLEMENUFLYOUTITEM_ISCHECKED {
        return;
    }
    let Some(item) = Weak::from_ref(object).upgrade() else { return };
    update_visual_state(&item, true);
    toggle_menu_flyout_item_automation_peer::raise_toggle_state_changed(
        &item,
        &change.old_value,
        &change.new_value,
    );
}

/// `ToggleMenuFlyoutItem::ChangeVisualState` (ToggleMenuFlyoutItem_Partial.cpp:14-131).
fn toggle_change_visual_state(item: &Strong<DependencyObject>, use_transitions: bool) {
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

/// Entry points for `Microsoft.UI.Xaml.Controls.ToggleMenuFlyoutItem`.
pub struct ToggleMenuFlyoutItem;

impl ToggleMenuFlyoutItem {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TOGGLE_MENU_FLYOUT_ITEM_VTABLE
    }

    /// Creates an unchecked toggle menu item.
    pub fn create() -> Strong<DependencyObject> {
        create_toggle_menu_flyout_item(TypeIndex(TYPE_TOGGLEMENUFLYOUTITEM))
    }

    /// Whether `object` is a `ToggleMenuFlyoutItem`.
    pub fn is_toggle_menu_flyout_item(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_TOGGLEMENUFLYOUTITEM), object.type_index())
    }

    /// `ToggleMenuFlyoutItem.IsChecked`.
    pub fn is_checked(item: &DependencyObject) -> bool {
        is_checked(item)
    }

    /// Sets `ToggleMenuFlyoutItem.IsChecked`.
    pub fn set_is_checked(item: &DependencyObject, checked: bool) -> Result<(), PropertyError> {
        item.set_value(
            PropertyIndex(PROP_TOGGLEMENUFLYOUTITEM_ISCHECKED),
            Value::Bool(checked),
        )
    }

    /// `MenuFlyoutItem.TemplateSettings`.
    pub fn template_settings(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match item.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_TEMPLATESETTINGS)) {
            Value::Object(settings) => Some(settings),
            _ => None,
        }
    }
}
