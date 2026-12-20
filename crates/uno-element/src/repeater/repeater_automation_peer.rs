//! `Microsoft.UI.Xaml.Automation.Peers.RepeaterAutomationPeer`: the automation peer
//! `ItemsRepeater.OnCreateAutomationPeer` returns (A11Y-01, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/RepeaterAutomationPeer.cpp
//!   winui@14364e6c src/controls/dev/Repeater/RepeaterAutomationPeer.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/RepeaterAutomationPeer.mux.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.RepeaterAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/AccessibilityTests.mux.cs
//!
//! - `GetChildrenCore` (`RepeaterAutomationPeer.cpp:21-59`): the base element peer's children,
//!   filtered to peers whose owner is a realized element of the repeater (walking up to the
//!   repeater's immediate child), sorted by the element's data index.
//! - `GetAutomationControlTypeCore` (`:61-64`): `AutomationControlType.Group`.
//! - `OnCreateAutomationPeer` (`ItemsRepeater.cpp:44-47`): creates the peer for the repeater.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_REPEATERAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer, PeerList,
};
use crate::repeater::items_repeater::ItemsRepeater;
use crate::visual_tree_helper::VisualTreeHelper;

/// `AutomationControlType.Group`.
const CONTROL_TYPE_GROUP: i64 = 26;

static REPEATER_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_children_core: Some(get_children_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    ..AutomationPeerOverrides::NONE
};

static REPEATER_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_REPEATERAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&REPEATER_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `RepeaterAutomationPeer::GetElement(childPeer, repeater)` (`RepeaterAutomationPeer.cpp:
/// 66-80`): the immediate child of the repeater under which the child peer's owner came from.
fn immediate_child_of_peer(
    child_peer: &Strong<DependencyObject>,
    repeater: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    let mut child_element = FrameworkElementAutomationPeer::owner(child_peer).ok()?;
    let mut parent = VisualTreeHelper::get_parent(&child_element);
    while let Some(current) = parent {
        if current.ptr_eq(repeater) {
            return Some(child_element);
        }
        child_element = current;
        parent = VisualTreeHelper::get_parent(&child_element);
    }
    // WinUI returns the element even when the walk did not reach the repeater; the caller
    // then fails to find virtualization info for it and drops the peer.
    Some(child_element)
}

/// `RepeaterAutomationPeer::GetChildrenCore` (`:21-59`).
fn get_children_core(peer: &Strong<DependencyObject>) -> AutomationResult<PeerList> {
    let repeater = FrameworkElementAutomationPeer::owner(peer)?;
    let children_peers = FrameworkElementAutomationPeer::get_children_core(peer)?;
    let mut realized: Vec<(i32, Strong<DependencyObject>)> = Vec::new();
    for child_peer in children_peers {
        let Some(child_element) = immediate_child_of_peer(&child_peer, &repeater) else {
            continue;
        };
        if let Some(info) = ItemsRepeater::virtualization_info(&repeater, &child_element)
            && info.is_realized()
        {
            realized.push((info.index(), child_peer));
        }
    }
    realized.sort_by_key(|(index, _)| *index);
    Ok(realized.into_iter().map(|(_, child_peer)| child_peer).collect())
}

/// `RepeaterAutomationPeer::GetAutomationControlTypeCore` (`:61-64`).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_GROUP)
}

/// The peer's class vtable, for activation by name.
pub(crate) const fn class_vtable() -> &'static ClassVTable {
    &REPEATER_AUTOMATION_PEER_VTABLE
}

/// `ItemsRepeater::OnCreateAutomationPeer` (`ItemsRepeater.cpp:44-47`).
pub(super) fn on_create_automation_peer(
    repeater: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        repeater,
        &REPEATER_AUTOMATION_PEER_VTABLE,
    ))
}
