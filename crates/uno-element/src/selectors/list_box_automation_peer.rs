//! `Microsoft.UI.Xaml.Automation.Peers.ListBoxAutomationPeer` and
//! `ListBoxItemAutomationPeer` (A11Y-01, SC4).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListBoxAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListBoxItemAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ListBoxAutomationPeer.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListBox/ListBoxItem.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ListBoxAutomationPeer, Microsoft.UI.Xaml.Automation.Peers.ListBoxItemAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleListView.cs
//!
//! `ListBoxAutomationPeer` derives from `SelectorAutomationPeer`: class name `"ListBox"`
//! (`GetClassNameCore`, ListBoxAutomationPeer_Partial.cpp:65-73) and control type `List`
//! (:75-79); the Selection and ItemContainer patterns come from the base.
//! `ListBoxItemAutomationPeer` derives from `FrameworkElementAutomationPeer` with the
//! SelectionItem pattern: class name `"ListBoxItem"` and control type `ListItem`.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    TYPE_LISTBOXAUTOMATIONPEER, TYPE_LISTBOXITEMAUTOMATIONPEER,
};
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::selectors::selector_automation_peer::{
    CONTROL_TYPE_LIST_ITEM, SELECTION_ITEM_PATTERNS, SELECTOR_AUTOMATION_PEER_VTABLE,
    item_get_pattern_core, item_level, item_position_in_set, item_size_of_set,
};

static LIST_BOX_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    ..AutomationPeerOverrides::NONE
};

static LIST_BOX_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTBOXAUTOMATIONPEER),
    base: Some(&SELECTOR_AUTOMATION_PEER_VTABLE),
    overrides: Some(&LIST_BOX_OVERRIDES),
    ..ClassVTable::EMPTY
};

static LIST_BOX_ITEM_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(item_get_pattern_core),
    get_position_in_set_core: Some(item_position_in_set),
    get_size_of_set_core: Some(item_size_of_set),
    get_level_core: Some(item_level),
    get_class_name_core: Some(item_get_class_name_core),
    get_automation_control_type_core: Some(item_control_type_core),
    patterns: Some(&SELECTION_ITEM_PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static LIST_BOX_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTBOXITEMAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&LIST_BOX_ITEM_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetClassNameCore` (ListBoxAutomationPeer_Partial.cpp:65-73).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ListBox".to_owned())
}

fn item_get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ListBoxItem".to_owned())
}

fn item_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_LIST_ITEM)
}

/// `ListBox::OnCreateAutomationPeer` (ListBox_Partial.cpp:1810-1840).
pub(super) fn on_create_automation_peer(
    list_box: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        list_box,
        &LIST_BOX_AUTOMATION_PEER_VTABLE,
    ))
}

/// `ListBoxItem::OnCreateAutomationPeer` (ListBoxItem_Partial.cpp:323-353).
pub(super) fn on_create_item_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        item,
        &LIST_BOX_ITEM_AUTOMATION_PEER_VTABLE,
    ))
}
