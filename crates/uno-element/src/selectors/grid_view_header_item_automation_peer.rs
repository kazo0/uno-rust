//! `Microsoft.UI.Xaml.Automation.Peers.GridViewHeaderItemAutomationPeer` (A11Y-01, CTRL-02
//! gap G10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/GridViewHeaderItemAutomationPeer_Partial.cpp
//! Implements: Microsoft.UI.Xaml.Automation.Peers.GridViewHeaderItemAutomationPeer
//!
//! Derives from `ListViewBaseHeaderItemAutomationPeer`; overrides only `GetClassNameCore`
//! (`"GridViewHeaderItem"`).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_GRIDVIEWHEADERITEMAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer};
use crate::selectors::list_view_base_header_item_automation_peer::LIST_VIEW_BASE_HEADER_ITEM_AUTOMATION_PEER_VTABLE;

static GRID_VIEW_HEADER_ITEM_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    ..AutomationPeerOverrides::NONE
};

static GRID_VIEW_HEADER_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GRIDVIEWHEADERITEMAUTOMATIONPEER),
    base: Some(&LIST_VIEW_BASE_HEADER_ITEM_AUTOMATION_PEER_VTABLE),
    overrides: Some(&GRID_VIEW_HEADER_ITEM_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("GridViewHeaderItem".to_owned())
}

/// `GridViewHeaderItem::OnCreateAutomationPeer` (GridViewHeaderItem_Partial.cpp:12-35).
pub(super) fn on_create_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        item,
        &GRID_VIEW_HEADER_ITEM_AUTOMATION_PEER_VTABLE,
    ))
}
