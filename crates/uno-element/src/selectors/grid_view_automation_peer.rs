//! `Microsoft.UI.Xaml.Automation.Peers.GridViewAutomationPeer` and
//! `GridViewItemAutomationPeer` (A11Y-01, SC4).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/GridViewAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/GridViewItemAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/GridViewAutomationPeer.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/GridView/GridViewItem.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.GridViewAutomationPeer, Microsoft.UI.Xaml.Automation.Peers.GridViewItemAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleListView.cs
//!
//! `GridViewAutomationPeer` derives from `ListViewBaseAutomationPeer`: class name `"GridView"`
//! and control type `List`; the Selection and ItemContainer patterns are the base's.
//! `GridViewItemAutomationPeer` is the container peer with the SelectionItem pattern.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_GRIDVIEWAUTOMATIONPEER, TYPE_GRIDVIEWITEMAUTOMATIONPEER};
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::selectors::list_view_base_automation_peer::LIST_VIEW_BASE_AUTOMATION_PEER_VTABLE;
use crate::selectors::selector_automation_peer::{
    CONTROL_TYPE_LIST_ITEM, SELECTION_ITEM_PATTERNS, item_get_pattern_core, item_level, item_position_in_set, item_size_of_set,
};

static GRID_VIEW_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    ..AutomationPeerOverrides::NONE
};

static GRID_VIEW_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GRIDVIEWAUTOMATIONPEER),
    base: Some(&LIST_VIEW_BASE_AUTOMATION_PEER_VTABLE),
    overrides: Some(&GRID_VIEW_OVERRIDES),
    ..ClassVTable::EMPTY
};

static GRID_VIEW_ITEM_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(item_get_pattern_core),
    get_position_in_set_core: Some(item_position_in_set),
    get_size_of_set_core: Some(item_size_of_set),
    get_level_core: Some(item_level),
    get_class_name_core: Some(item_get_class_name_core),
    get_automation_control_type_core: Some(item_control_type_core),
    patterns: Some(&SELECTION_ITEM_PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static GRID_VIEW_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GRIDVIEWITEMAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&GRID_VIEW_ITEM_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("GridView".to_owned())
}

fn item_get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("GridViewItem".to_owned())
}

fn item_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_LIST_ITEM)
}

/// `GridView::OnCreateAutomationPeer` (GridView_Partial.cpp).
pub(super) fn on_create_automation_peer(
    grid_view: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        grid_view,
        &GRID_VIEW_AUTOMATION_PEER_VTABLE,
    ))
}

/// `GridViewItem::OnCreateAutomationPeer` (GridViewItem_Partial.cpp:16-38).
pub(super) fn on_create_item_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        item,
        &GRID_VIEW_ITEM_AUTOMATION_PEER_VTABLE,
    ))
}
