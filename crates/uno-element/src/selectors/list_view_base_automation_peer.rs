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
//! (v2 TREE-10) and is not implemented. `GetChildrenCore` (:57-103) walks the header and
//! footer containers through `GetAutomationPeerChildren` and then
//! `ItemsControlAutomationPeer::GetItemsControlChildrenChildren`: the realised item
//! containers' peers in panel order.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_LISTVIEWBASEAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
    framework_element_automation_peer::automation_peer_children,
};
use crate::items_control::ItemsControl;
use crate::items_presenter::ItemsPresenter;
use crate::panel::Panel;
use crate::selectors::selector_item::is_selector_item;
use crate::selectors::selector_automation_peer::SELECTOR_AUTOMATION_PEER_VTABLE;
use crate::ui_element_collection::UIElementCollection;

static LIST_VIEW_BASE_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_class_name_core: Some(get_class_name_core),
    get_children_core: Some(get_children_core),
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

/// `ListViewBaseAutomationPeer::GetChildrenCore` (ListViewBaseAutomationPeer_Partial.cpp
/// :57-103): the header container peers, then the realised item containers' peers, then the
/// footer container peers.
fn get_children_core(peer: &Strong<DependencyObject>) -> AutomationResult<Vec<Strong<DependencyObject>>> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let mut peers = Vec::new();
    let presenter = ItemsControl::items_presenter(&owner);
    if let Some(header) = presenter.as_ref().and_then(|p| ItemsPresenter::header_host(p)) {
        peers.extend(automation_peer_children(&header));
    }
    // `GetItemsControlChildrenChildren`: a peer per realised container, in panel order.
    if let Some(panel) = ItemsControl::items_panel_root(&owner)
        && let Some(children) = Panel::children(&panel)
    {
        for index in 0..UIElementCollection::size(&children) {
            let Ok(Value::Object(container)) = UIElementCollection::get_at(&children, index) else {
                continue;
            };
            if is_selector_item(&container) {
                peers.extend(automation_peer_children(&container));
            }
        }
    }
    if let Some(footer) = presenter.as_ref().and_then(|p| ItemsPresenter::footer_host(p)) {
        peers.extend(automation_peer_children(&footer));
    }
    Ok(peers)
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
