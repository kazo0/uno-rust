//! `Microsoft.UI.Xaml.Automation.Peers.ListViewBaseAutomationPeer`: the base peer of
//! `ListViewAutomationPeer` and `GridViewAutomationPeer` (A11Y-01, SC4).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBaseAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ListViewBaseAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ListViewBaseAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_ListViewBaseAutomationPeer.cs
//!
//! Derives from `SelectorAutomationPeer` (Selection and ItemContainer patterns; control type
//! `List`) and adds the class name `"ListViewBase"`. The DropTarget pattern
//! (`GetPatternCore`, ListViewBaseAutomationPeer_Partial.cpp:111-124) belongs to drag/drop
//! (v2 TREE-10) and is not implemented; `GetChildrenCore` (:57-103) is the inherited visual
//! walk, which yields the realised item containers' peers in order.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_LISTVIEWBASEAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::selectors::selector_automation_peer::SELECTOR_AUTOMATION_PEER_VTABLE;

static LIST_VIEW_BASE_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static LIST_VIEW_BASE_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEWBASEAUTOMATIONPEER),
    base: Some(&SELECTOR_AUTOMATION_PEER_VTABLE),
    overrides: Some(&LIST_VIEW_BASE_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ListViewBase".to_owned())
}

/// `ListViewBase::OnCreateAutomationPeer` (ListViewBase_Partial.cpp `OnCreateAutomationPeer`).
pub(super) fn on_create_automation_peer(
    list_view_base: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        list_view_base,
        &LIST_VIEW_BASE_AUTOMATION_PEER_VTABLE,
    ))
}
