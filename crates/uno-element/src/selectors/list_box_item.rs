//! `Microsoft.UI.Xaml.Controls.ListBoxItem`: a selectable `SelectorItem` of `ListBox` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListBoxItem_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListBox/ListBoxItem.cs
//! Implements: Microsoft.UI.Xaml.Controls.ListBoxItem
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListBox.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs
//!
//! The pointer/focus handlers, `IsSelected` and the CommonStates/Selection/Focus visual-state
//! walk are `SelectorItem`'s (`selector_item.rs`, ported from `ListBoxItem_Partial.cpp`); this
//! file adds the class itself, its Fluent default style lookup (`DefaultListBoxItemStyle` in the
//! embedded corpus) and its automation peer (`ListBoxItemAutomationPeer`, ListBoxItem_Partial.cpp
//! `OnCreateAutomationPeer`).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_LISTBOXITEM;
use uno_props::{ClassVTable, DependencyObject};

use crate::selectors::list_box_automation_peer;
use crate::selectors::selector_item::{
    SELECTOR_ITEM_VTABLE, create_selector_item_derived,
};

pub(crate) static LIST_BOX_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTBOXITEM),
    base: Some(&SELECTOR_ITEM_VTABLE),
    create: Some(create_list_box_item),
    validate_set: SELECTOR_ITEM_VTABLE.validate_set,
    on_property_changed: SELECTOR_ITEM_VTABLE.on_property_changed,
    for_each_child: SELECTOR_ITEM_VTABLE.for_each_child,
    drain_class_data: SELECTOR_ITEM_VTABLE.drain_class_data,
    overrides: SELECTOR_ITEM_VTABLE.overrides,
    on_apply_template: SELECTOR_ITEM_VTABLE.on_apply_template,
    on_create_automation_peer: Some(list_box_automation_peer::on_create_item_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_list_box_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_selector_item_derived(type_index, &LIST_BOX_ITEM_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ListBoxItem`; instances are
/// `Strong<DependencyObject>`.
pub struct ListBoxItem;

impl ListBoxItem {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LIST_BOX_ITEM_VTABLE
    }

    /// Creates an empty `ListBoxItem`.
    pub fn create() -> Strong<DependencyObject> {
        create_list_box_item(TypeIndex(TYPE_LISTBOXITEM))
    }
}
