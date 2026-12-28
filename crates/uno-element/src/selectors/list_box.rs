//! `Microsoft.UI.Xaml.Controls.ListBox`: the single- and multi-select list over `Selector`
//! (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListBox_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListBox/ListBox.cs
//! Implements: Microsoft.UI.Xaml.Controls.ListBox
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListBox.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs
//!
//! Ported (ListBox_Partial.cpp):
//! - `SelectionMode` (Single/Multiple/Extended), `SelectedItems`, `SingleSelectionFollowsFocus`
//!   and `SelectAll` (:46-66, :118-140, :430-540): switching to `Single` keeps only the current
//!   selection; `SelectedItems` is the live `ItemCollection` of the selection.
//! - Containers: `GetContainerForItemOverride` returns a `ListBoxItem`, an item that is already a
//!   `ListBoxItem` is its own container, `PrepareContainerForItemOverride` runs the `Selector`
//!   preparation (`Selector.cs:505-517`) and `ClearContainerForItemOverride` resets the container.
//! - Pointer selection (`OnSelectorItemClicked` :415-445 and `HandleItemSelection` :447-510):
//!   Ctrl toggles, Shift extends the range in Extended mode, and the mode decides single vs
//!   toggle vs range; a click focuses the item first.
//! - Keyboard (`OnKeyDown` :248-410): Enter/Space select (Ctrl toggles in Single), Up/Down/
//!   Left/Right/Home/End/PageUp/PageDown move focus and select per mode (Shift+arrow extends the
//!   range in Extended, Ctrl+arrow and Multiple only move focus, Single follows focus when
//!   `SingleSelectionFollowsFocus`), and Ctrl+A toggles select-all in a multi-select mode.
//! - `ChangeVisualState` (:84-112): `Disabled`/`Normal` and `Focused`/`Unfocused`.
//! - `OnCreateAutomationPeer` returns a `ListBoxAutomationPeer`
//!   (`list_box_automation_peer.rs`).
//!
//! Not ported: `ScrollIntoView` (the virtualising panel's `BringIntoView` is Phase 7's; the
//! method exists on the model and is a no-op without a scroll host), the element sound service
//! and gamepad keys (`GamepadLeftTrigger` etc. share the navigation branch).

use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_UIELEMENT_GETTINGFOCUS, EVENT_UIELEMENT_KEYDOWN, PROP_CONTROL_ISENABLED,
    PROP_LISTBOX_SELECTEDITEMS, PROP_LISTBOX_SELECTIONMODE,
    PROP_LISTBOX_SINGLESELECTIONFOLLOWSFOCUS, TYPE_LISTBOX, TYPE_LISTBOXITEM,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::event_manager::add_handler_record;
use crate::item_collection::ItemCollection;
use crate::items_control::{ItemsControl, ItemsControlOverrides};
use crate::keyboard::KeyRoutedEventArgs;
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::selectors::list_box_automation_peer;
use crate::selectors::list_box_item::ListBoxItem;
use crate::selectors::selector::{self, SELECTOR_VTABLE};
use crate::selectors::selector_item::is_selector_item;
use crate::visual_state_manager::VisualStateManager;

/// `SelectionMode.Single`.
pub const SELECTION_MODE_SINGLE: i64 = 0;
/// `SelectionMode.Multiple`.
pub const SELECTION_MODE_MULTIPLE: i64 = 1;
/// `SelectionMode.Extended`.
pub const SELECTION_MODE_EXTENDED: i64 = 2;

static LIST_BOX_OVERRIDES: ItemsControlOverrides = ItemsControlOverrides {
    get_container_for_item_override: Some(get_container_for_item),
    is_item_its_own_container_override: Some(is_item_its_own_container),
    prepare_container_for_item_override: Some(prepare_container),
    clear_container_for_item_override: Some(clear_container),
    ..ItemsControlOverrides::NONE
};

pub(crate) static LIST_BOX_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTBOX),
    base: Some(&SELECTOR_VTABLE),
    create: Some(create_list_box),
    validate_set: SELECTOR_VTABLE.validate_set,
    on_property_changed: Some(list_box_property_changed),
    for_each_child: SELECTOR_VTABLE.for_each_child,
    drain_class_data: SELECTOR_VTABLE.drain_class_data,
    overrides: Some(&LIST_BOX_OVERRIDES),
    on_apply_template: SELECTOR_VTABLE.on_apply_template,
    on_create_automation_peer: Some(list_box_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_list_box(type_index: TypeIndex) -> Strong<DependencyObject> {
    let control = selector::create_selector_derived(type_index, &LIST_BOX_VTABLE);
    let selected_items = ItemCollection::create();
    let _ = control.set_value_internal(
        PropertyIndex(PROP_LISTBOX_SELECTEDITEMS),
        Value::Object(selected_items),
    );
    add_handler_record(
        &control,
        EventIndex(EVENT_UIELEMENT_KEYDOWN),
        on_key_down as RoutedEventHandlerFn,
        std::ptr::null_mut(),
        None,
        false,
    );
    add_handler_record(
        &control,
        EventIndex(EVENT_UIELEMENT_GETTINGFOCUS),
        selector::on_getting_focus as RoutedEventHandlerFn,
        std::ptr::null_mut(),
        None,
        false,
    );
    control
}

fn get_container_for_item(_control: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    ListBoxItem::create()
}

fn is_item_its_own_container(_control: &Strong<DependencyObject>, item: &Value) -> bool {
    matches!(item, Value::Object(object) if object.type_index() == TypeIndex(TYPE_LISTBOXITEM))
}

fn prepare_container(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    ItemsControl::prepare_container_for_item_override_default(control, container, item);
    selector::prepare_selector_container(control, container, item);
}

fn clear_container(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    ItemsControl::clear_container_for_item_override_default(control, container, item);
    if is_selector_item(container) {
        let _ = container.set_value(
            PropertyIndex(uno_meta::tables::PROP_SELECTORITEM_ISSELECTED),
            Value::Bool(false),
        );
    }
}

fn is_enabled(control: &DependencyObject) -> bool {
    matches!(control.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true))
}

/// `ListBox::ChangeVisualState` (ListBox_Partial.cpp:84-112).
pub fn change_visual_state(control: &Strong<DependencyObject>, use_transitions: bool) {
    let enabled = is_enabled(control);
    VisualStateManager::go_to_state(
        control,
        if enabled { "Normal" } else { "Disabled" },
        use_transitions,
    );
    let focused = crate::focus_manager::focused_element_for(control).is_some_and(|focused| {
        let mut current = Some(focused);
        while let Some(element) = current {
            if std::ptr::eq(&*element, &**control) {
                return true;
            }
            current = element.parent();
        }
        false
    });
    VisualStateManager::go_to_state(
        control,
        if focused { "Focused" } else { "Unfocused" },
        use_transitions,
    );
}

fn list_box_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(hook) = SELECTOR_VTABLE.on_property_changed {
        hook(object, change);
    }
    let Some(control) = uno_base::Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_LISTBOX_SELECTIONMODE => selector::on_selection_mode_changed(&control),
        PROP_CONTROL_ISENABLED => change_visual_state(&control, true),
        _ => {}
    }
}

extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(control) = uno_base::Weak::from_ref(sender).upgrade() else {
        return;
    };
    let Some(key_args) = args.payload::<KeyRoutedEventArgs>() else {
        return;
    };
    let key = key_args.key();
    let modifiers = key_args.modifiers();
    if selector::handle_key(&control, key, modifiers) {
        args.set_handled(true);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ListBox`; instances are
/// `Strong<DependencyObject>`.
pub struct ListBox;

impl ListBox {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LIST_BOX_VTABLE
    }

    /// Creates an empty `ListBox`.
    pub fn create() -> Strong<DependencyObject> {
        create_list_box(TypeIndex(TYPE_LISTBOX))
    }

    /// `ListBox.SelectionMode` (a `SelectionMode` enum value).
    pub fn selection_mode(control: &DependencyObject) -> i64 {
        match control.get_value(PropertyIndex(PROP_LISTBOX_SELECTIONMODE)) {
            Value::Enum(mode) => mode,
            _ => SELECTION_MODE_SINGLE,
        }
    }

    /// Sets `ListBox.SelectionMode`.
    pub fn set_selection_mode(control: &DependencyObject, mode: i64) -> Result<(), PropertyError> {
        control.set_value(PropertyIndex(PROP_LISTBOX_SELECTIONMODE), Value::Enum(mode))
    }

    /// `ListBox.SelectedItems` (the live selection collection).
    pub fn selected_items(control: &DependencyObject) -> Strong<DependencyObject> {
        match control.get_value(PropertyIndex(PROP_LISTBOX_SELECTEDITEMS)) {
            Value::Object(collection) => collection,
            _ => unreachable!("a ListBox is created with its SelectedItems collection"),
        }
    }

    /// `ListBox.SingleSelectionFollowsFocus`.
    pub fn single_selection_follows_focus(control: &DependencyObject) -> bool {
        matches!(
            control.get_value(PropertyIndex(PROP_LISTBOX_SINGLESELECTIONFOLLOWSFOCUS)),
            Value::Bool(true)
        )
    }

    /// Sets `ListBox.SingleSelectionFollowsFocus`.
    pub fn set_single_selection_follows_focus(
        control: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        control.set_value(
            PropertyIndex(PROP_LISTBOX_SINGLESELECTIONFOLLOWSFOCUS),
            Value::Bool(value),
        )
    }

    /// `ListBox.SelectAll`: selects every item when the selection mode allows multiple.
    pub fn select_all(control: &Strong<DependencyObject>) {
        selector::request_select_all(control);
    }

    /// `ListBox.ScrollIntoView`: brings the item's container into view when it is realised.
    pub fn scroll_into_view(control: &DependencyObject, item: Value) {
        let items = selector::item_values(control);
        if let Some(index) = items.iter().position(|value| *value == item)
            && let Some(container) = ItemsControl::container_from_index(control, index as u32)
        {
            crate::ui_element::UIElement::start_bring_into_view(&container);
        }
    }
}
