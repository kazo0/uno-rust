//! `Microsoft.UI.Xaml.Controls.ComboBoxItem`: a selectable item of a `ComboBox` (CTRL-02,
//! CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ComboBoxItem_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ComboBox/ComboBoxItem.cs
//! Implements: Microsoft.UI.Xaml.Controls.ComboBoxItem
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ComboBox.cs
//!
//! `ComboBoxItem` is a `SelectorItem`: the pointer/focus handlers, `IsSelected` and the parent
//! selection notification are `SelectorItem`'s (`selector_item.rs`). Its `ChangeVisualState`
//! (`ComboBoxItem.cs`) is the ComboBoxItem state walk:
//!
//! - `Disabled` when the item is disabled and its content is not a `Control` (a `Control`
//!   content shows its own disabled state and the item goes to `Normal`).
//! - While the parent ComboBox's dropdown is open: a selected item goes to `SelectedPressed`,
//!   `SelectedPointerOver`, `Selected` (the ComboBox holds selection) or `SelectedUnfocused`;
//!   otherwise `Pressed`, `PointerOver` or `Normal`.
//! - `InputModeStates`: `InputModeDefault` (the port tracks no input device type used to open).
//!
//! `ComboBoxItem.m_appearSelected` (`OverrideSelectedVisualState`/`ClearSelectedVisualState`)
//! lets the ComboBox show a keyboard-navigated or search-result item as selected without
//! changing the selection. `OnCreateAutomationPeer` returns `ComboBoxItemAutomationPeer`
//! (`combo_box_automation_peer.rs`).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_CONTROL_ISENABLED, PROP_SELECTORITEM_ISSELECTED, TYPE_COMBOBOXITEM, TYPE_CONTENTCONTROL,
    TYPE_CONTROL,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::content_control::ContentControl;
use crate::dropdowns::combo_box;
use crate::dropdowns::combo_box_automation_peer;
use crate::selectors::selector;
use crate::selectors::selector_item::{
    SELECTOR_ITEM_VTABLE, create_selector_item_derived, pointer_state,
};
use crate::visual_state_manager::VisualStateManager;

pub(crate) static COMBO_BOX_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COMBOBOXITEM),
    base: Some(&SELECTOR_ITEM_VTABLE),
    create: Some(create_combo_box_item),
    validate_set: SELECTOR_ITEM_VTABLE.validate_set,
    on_property_changed: SELECTOR_ITEM_VTABLE.on_property_changed,
    for_each_child: SELECTOR_ITEM_VTABLE.for_each_child,
    drain_class_data: SELECTOR_ITEM_VTABLE.drain_class_data,
    overrides: SELECTOR_ITEM_VTABLE.overrides,
    on_apply_template: Some(on_apply_template),
    on_create_automation_peer: Some(combo_box_automation_peer::on_create_item_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_combo_box_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_selector_item_derived(type_index, &COMBO_BOX_ITEM_VTABLE)
}

fn on_apply_template(item: &Strong<DependencyObject>) {
    change_visual_state(item, false);
}

fn is_enabled(item: &DependencyObject) -> bool {
    matches!(item.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true))
}

fn is_selected(item: &DependencyObject) -> bool {
    matches!(item.get_value(PropertyIndex(PROP_SELECTORITEM_ISSELECTED)), Value::Bool(true))
}

/// Whether the item's content is a `Control` (it then shows its own disabled state).
fn content_is_control(item: &DependencyObject) -> bool {
    if !is_assignable_from(TypeIndex(TYPE_CONTENTCONTROL), item.type_index()) {
        return false;
    }
    matches!(ContentControl::content(item), Value::Object(content)
        if is_assignable_from(TypeIndex(TYPE_CONTROL), content.type_index()))
}

/// `ComboBoxItem::ChangeVisualState` (ComboBoxItem.cs): the ComboBoxItem state walk. Called by
/// `selector_item::change_visual_state` for a `ComboBoxItem`.
pub(crate) fn change_visual_state(item: &Strong<DependencyObject>, use_transitions: bool) {
    let parent = selector::parent_selector(item);
    let enabled = is_enabled(item);
    let mut selected = is_selected(item);
    let (pointer_over, pressed) = pointer_state(item);
    let is_combo = parent.as_ref().is_some_and(|parent| combo_box::is_combo_box(parent));
    let drop_down_open =
        is_combo && parent.as_ref().is_some_and(|parent| combo_box::is_drop_down_open(parent));
    if let Some(appear) = crate::selectors::selector_item::appear_selected(item) {
        selected = appear;
    }
    // Editable ComboBox: the search-result item appears selected (`IsSearchResultIndexSet`).
    if is_combo
        && let Some(parent) = &parent
        && combo_box::is_editable(parent)
        && let Some(result) = combo_box::search_result_index(parent)
    {
        let index = crate::items_control::ItemsControl::index_from_container(parent, item);
        selected = index >= 0 && index == result;
    }

    if !enabled {
        // A `Control` content shows its own disabled state; other content uses the item's.
        VisualStateManager::go_to_state(
            item,
            if content_is_control(item) { "Normal" } else { "Disabled" },
            use_transitions,
        );
    } else if selected && drop_down_open {
        if pressed {
            VisualStateManager::go_to_state(item, "SelectedPressed", use_transitions);
        } else if pointer_over {
            VisualStateManager::go_to_state(item, "SelectedPointerOver", use_transitions);
        } else if parent.as_ref().is_some_and(|parent| selector::get_is_selection_active(parent)) {
            VisualStateManager::go_to_state(item, "Selected", use_transitions);
        } else {
            VisualStateManager::go_to_state(item, "SelectedUnfocused", use_transitions);
        }
    } else if pressed {
        VisualStateManager::go_to_state(item, "Pressed", use_transitions);
    } else if pointer_over {
        VisualStateManager::go_to_state(item, "PointerOver", use_transitions);
    } else {
        VisualStateManager::go_to_state(item, "Normal", use_transitions);
    }

    // `InputModeStates`: the port does not track the input device used to open the ComboBox.
    VisualStateManager::go_to_state(item, "InputModeDefault", use_transitions);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ComboBoxItem`; instances are
/// `Strong<DependencyObject>`.
pub struct ComboBoxItem;

impl ComboBoxItem {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &COMBO_BOX_ITEM_VTABLE
    }

    /// Creates an empty `ComboBoxItem`.
    pub fn create() -> Strong<DependencyObject> {
        create_combo_box_item(TypeIndex(TYPE_COMBOBOXITEM))
    }
}
