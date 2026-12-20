//! `Microsoft.UI.Xaml.Automation.Peers.ListViewHeaderItemAutomationPeer` (A11Y-01, CTRL-02
//! gap G10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewHeaderItemAutomationPeer_Partial.cpp
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ListViewHeaderItemAutomationPeer
//!
//! Derives from `ListViewBaseHeaderItemAutomationPeer`; overrides only `GetClassNameCore`
//! (`"ListViewHeaderItem"`).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_LISTVIEWHEADERITEMAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer};
use crate::selectors::list_view_base_header_item_automation_peer::LIST_VIEW_BASE_HEADER_ITEM_AUTOMATION_PEER_VTABLE;

static LIST_VIEW_HEADER_ITEM_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    ..AutomationPeerOverrides::NONE
};

static LIST_VIEW_HEADER_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LISTVIEWHEADERITEMAUTOMATIONPEER),
    base: Some(&LIST_VIEW_BASE_HEADER_ITEM_AUTOMATION_PEER_VTABLE),
    overrides: Some(&LIST_VIEW_HEADER_ITEM_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ListViewHeaderItem".to_owned())
}

/// `ListViewHeaderItem::OnCreateAutomationPeer` (ListViewHeaderItem_Partial.cpp:12-35).
pub(super) fn on_create_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        item,
        &LIST_VIEW_HEADER_ITEM_AUTOMATION_PEER_VTABLE,
    ))
}
