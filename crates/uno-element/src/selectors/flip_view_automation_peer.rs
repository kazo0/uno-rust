//! `Microsoft.UI.Xaml.Automation.Peers.FlipViewAutomationPeer` and
//! `FlipViewItemAutomationPeer` (A11Y-01, SC4).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlipViewAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlipViewItemAutomationPeer_Partial.cpp
//! Implements: Microsoft.UI.Xaml.Automation.Peers.FlipViewAutomationPeer, Microsoft.UI.Xaml.Automation.Peers.FlipViewItemAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_FlipView.cs
//!
//! `FlipViewAutomationPeer` derives from `SelectorAutomationPeer` (Selection and ItemContainer
//! patterns from the base): class name `"FlipView"` and control type `FlipView`
//! (`GetClassNameCore`/`GetAutomationControlTypeCore`), and `GetChildrenCore` exposes only the
//! previous/next buttons and the selected item, so narrator never lands on an off-screen item.
//! The selected item is represented by its container's peer (the port has no separate
//! `FlipViewItemDataAutomationPeer`; the container peer carries the same SelectionItem
//! pattern). `FlipViewItemAutomationPeer`: class name `"FlipViewItem"`, control type
//! `ListItem`, SelectionItem pattern.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_FLIPVIEWAUTOMATIONPEER, TYPE_FLIPVIEWITEMAUTOMATIONPEER};
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer, PeerList,
};
use crate::items_control::ItemsControl;
use crate::selectors::flip_view::FlipView;
use crate::selectors::selector;
use crate::selectors::selector_automation_peer::{
    CONTROL_TYPE_LIST_ITEM, SELECTION_ITEM_PATTERNS, SELECTOR_AUTOMATION_PEER_VTABLE,
    item_get_pattern_core, item_level, item_position_in_set, item_size_of_set,
};

/// `AutomationControlType.FlipView`.
pub const CONTROL_TYPE_FLIP_VIEW: i64 = 41;

static FLIP_VIEW_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_children_core: Some(get_children_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    ..AutomationPeerOverrides::NONE
};

static FLIP_VIEW_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FLIPVIEWAUTOMATIONPEER),
    base: Some(&SELECTOR_AUTOMATION_PEER_VTABLE),
    overrides: Some(&FLIP_VIEW_OVERRIDES),
    ..ClassVTable::EMPTY
};

static FLIP_VIEW_ITEM_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(item_get_pattern_core),
    get_position_in_set_core: Some(item_position_in_set),
    get_size_of_set_core: Some(item_size_of_set),
    get_level_core: Some(item_level),
    get_class_name_core: Some(item_get_class_name_core),
    get_automation_control_type_core: Some(item_control_type_core),
    patterns: Some(&SELECTION_ITEM_PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static FLIP_VIEW_ITEM_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FLIPVIEWITEMAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&FLIP_VIEW_ITEM_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetChildrenCore` (FlipViewAutomationPeer_Partial.cpp:62-119): previous button, next
/// button, then the selected item.
fn get_children_core(peer: &Strong<DependencyObject>) -> AutomationResult<PeerList> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let mut children = Vec::new();
    let index = selector::selected_index(&owner);
    if index < 0 {
        return Ok(children);
    }
    let Some(container) = ItemsControl::container_from_index(&owner, index as u32) else {
        return Ok(children);
    };
    let Some(item_peer) = FrameworkElementAutomationPeer::create_peer_for_element(&container) else {
        return Ok(children);
    };
    let (previous, next) = FlipView::previous_and_next_buttons(&owner);
    for button in [previous, next].into_iter().flatten() {
        if let Some(button_peer) = FrameworkElementAutomationPeer::create_peer_for_element(&button) {
            children.push(button_peer);
        }
    }
    children.push(item_peer);
    Ok(children)
}

/// `GetClassNameCore` (:121-128).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("FlipView".to_owned())
}

/// `GetAutomationControlTypeCore` (:130-134).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_FLIP_VIEW)
}

/// `FlipViewItemAutomationPeer::GetClassNameCore` (FlipViewItemAutomationPeer_Partial.cpp:59-66).
fn item_get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("FlipViewItem".to_owned())
}

/// `FlipViewItemAutomationPeer::GetAutomationControlTypeCore` (:68-72).
fn item_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_LIST_ITEM)
}

/// `FlipView::OnCreateAutomationPeer` (FlipView_Partial.cpp:1069-1088).
pub(super) fn on_create_automation_peer(
    flip_view: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        flip_view,
        &FLIP_VIEW_AUTOMATION_PEER_VTABLE,
    ))
}

/// `FlipViewItem::OnCreateAutomationPeer` (FlipViewItem_Partial.cpp:28-47).
pub(super) fn on_create_item_automation_peer(
    item: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        item,
        &FLIP_VIEW_ITEM_AUTOMATION_PEER_VTABLE,
    ))
}
