//! `Microsoft.UI.Xaml.Automation.Peers.ListViewAutomationPeer` and
//! `ListViewItemAutomationPeer` (A11Y-01, SC4).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewItemAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ListViewAutomationPeer.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListView/ListViewItem.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ListViewAutomationPeer, Microsoft.UI.Xaml.Automation.Peers.ListViewItemAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_ListViewBaseAutomationPeer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleListView.cs
//!
//! `ListViewAutomationPeer` derives from `ListViewBaseAutomationPeer`: class name `"ListView"`
//! and control type `List`; the Selection and ItemContainer patterns are the base's.
//! `ListViewItemAutomationPeer` is the container peer with the SelectionItem pattern.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_LISTVIEWAUTOMATIONPEER, TYPE_LISTVIEWITEMAUTOMATIONPEER};
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::selectors::list_view_base_automation_peer::LIST_VIEW_BASE_AUTOMATION_PEER_VTABLE;
use crate::selectors::selector_automation_peer::{
    CONTROL_TYPE_LIST_ITEM, SELECTION_ITEM_PATTERNS, item_get_pattern_core, item_level, item_position_in_set, item_size_of_set,
};

static LIST_VIEW_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static LIST_VIEW_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEWAUTOMATIONPEER),
    base: Some(&LIST_VIEW_BASE_AUTOMATION_PEER_VTABLE),
    overrides: Some(&LIST_VIEW_OVERRIDES),
    ..ClassVTable::EMPTY
};

static LIST_VIEW_ITEM_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(item_get_pattern_core),
    get_position_in_set_core: Some(item_position_in_set),
    get_size_of_set_core: Some(item_size_of_set),
    get_level_core: Some(item_level),
    get_class_name_core: Some(item_get_class_name_core),
    get_automation_control_type_core: Some(item_control_type_core),
    patterns: Some(&SELECTION_ITEM_PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static LIST_VIEW_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEWITEMAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&LIST_VIEW_ITEM_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ListView".to_owned())
}

fn item_get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ListViewItem".to_owned())
}

fn item_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_LIST_ITEM)
}

/// Entry points for `ListViewAutomationPeer` (the base of host subclasses).
pub struct ListViewAutomationPeer;

impl ListViewAutomationPeer {
    /// The class vtable, for base chaining by a subclass peer.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LIST_VIEW_AUTOMATION_PEER_VTABLE
    }
}

/// `ListView::OnCreateAutomationPeer` (ListView_Partial.cpp).
pub(super) fn on_create_automation_peer(
    list_view: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        list_view,
        &LIST_VIEW_AUTOMATION_PEER_VTABLE,
    ))
}

/// `ListViewItem::OnCreateAutomationPeer` (ListViewItem_Partial.cpp:16-38).
pub(super) fn on_create_item_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        item,
        &LIST_VIEW_ITEM_AUTOMATION_PEER_VTABLE,
    ))
}
