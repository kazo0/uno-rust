//! Automation peer tests (A11Y-01): peer creation through the `on_create_automation_peer` slot,
//! the peer cache, the peer tree walk from the window root, `*Core` dispatch and
//! `AutomationProperties` (D-04..D-06).
//!
//! Written from WinUI `FrameworkElementAutomationPeer_partial.cpp` (`GetChildrenCore` :241,
//! `ChildIsAcceptable` :810, `CreatePeerForElement` :792), `UIElement_Partial.cpp`
//! (`GetOrCreateAutomationPeer` :1477) and `AutomationPeer_Partial.cpp` first.

mod support;

use uno_base::Strong;
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer, window_root_children};
use uno_element::{Border, Panel, Popup};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_PANEL;
use uno_props::{ClassVTable, DependencyObject};
use uno_types::SizeF;

/// A test-only element (a Panel subclass) whose `OnCreateAutomationPeer` returns a
/// `FrameworkElementAutomationPeer`.
static PEER_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    base: Some(Panel::class_vtable()),
    for_each_child: Panel::class_vtable().for_each_child,
    on_create_automation_peer: Some(create_peer_panel_peer),
    ..ClassVTable::EMPTY
};

fn create_peer_panel_peer(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create(element))
}

fn peer_panel() -> Strong<DependencyObject> {
    Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PEER_PANEL_VTABLE)
}

fn window() -> support::TestRoot {
    support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    )
}

fn owner_of(peer: &DependencyObject) -> Strong<DependencyObject> {
    FrameworkElementAutomationPeer::owner(peer).expect("peer owner alive")
}

// ---------------------------------------------------------------------------------------------
// Task 1: the tracer — peers through the slot, cached, walkable from the window root across the
// content and the popup root.
// ---------------------------------------------------------------------------------------------

#[test]
fn tracer_window_root_walk_reaches_content_and_popup_peers() {
    let root = window();
    let border = Border::create();
    let outer = peer_panel();
    let inner = peer_panel();
    support::append_child(&outer, &inner);
    let popup_child = peer_panel();
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&popup_child)).expect("popup child");
    support::append_child(&outer, &popup);
    Border::set_child(&border, Some(&outer)).expect("border child");
    root.set_content(&border);
    Popup::set_is_open(&popup, true).expect("IsOpen");
    root.layout().expect("layout");

    let top = window_root_children(&root.content_root());
    assert_eq!(top.len(), 2, "the outer content peer and the popup child's peer");
    assert!(owner_of(&top[0]).ptr_eq(&outer), "content first (public root before popup root)");
    assert!(owner_of(&top[1]).ptr_eq(&popup_child), "then the open popup's child");

    let children = AutomationPeer::get_children(&top[0]).expect("children");
    assert_eq!(children.len(), 1, "the inner element; the popup's child is not under the popup");
    assert!(owner_of(&children[0]).ptr_eq(&inner));
    assert!(
        AutomationPeer::get_parent(&children[0]).is_some_and(|parent| parent.ptr_eq(&top[0])),
        "GetChildren records the UIA parent"
    );

    // The peers are the cached ones (PeerFromElement).
    let again = FrameworkElementAutomationPeer::from_element(&outer).expect("peer");
    assert!(again.ptr_eq(&top[0]));

    Popup::set_is_open(&popup, false).expect("IsOpen");
    let top = window_root_children(&root.content_root());
    assert_eq!(top.len(), 1, "a closed popup's child leaves the walk");
}

#[test]
fn create_peer_for_element_caches_the_peer() {
    let element = peer_panel();
    let first = FrameworkElementAutomationPeer::create_peer_for_element(&element).expect("peer");
    let second = FrameworkElementAutomationPeer::create_peer_for_element(&element).expect("peer");
    assert!(first.ptr_eq(&second), "a second create returns the cached peer");
    let from = FrameworkElementAutomationPeer::from_element(&element).expect("peer");
    assert!(from.ptr_eq(&first));

    // An element without an OnCreateAutomationPeer override has no peer.
    assert!(FrameworkElementAutomationPeer::from_element(&Border::create()).is_none());
}
