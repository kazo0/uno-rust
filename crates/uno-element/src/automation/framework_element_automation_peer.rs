//! `Microsoft.UI.Xaml.Automation.Peers.FrameworkElementAutomationPeer`: the element-backed peer,
//! the per-element peer cache and the peer tree walk (A11Y-01, D-05, D-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/FrameworkElementAutomationPeer.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkElementAutomationPeer_partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/FrameworkElementAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.FrameworkElementAutomationPeer
//!
//! - `CreatePeerForElement`/`FromElement` (FrameworkElementAutomationPeer_partial.cpp:785-797)
//!   both call `UIElement::GetOrCreateAutomationPeer` (UIElement_Partial.cpp:1477-1525): a
//!   collapsed element or a closed popup has no peer (and drops a cached one); otherwise the
//!   element's `OnCreateAutomationPeer` (the `ClassVTable::on_create_automation_peer` slot) runs
//!   once and its peer is cached for the element. The cache holds the element weakly and the
//!   peer strongly (WinUI's `m_tpAP`); the peer holds its owner weakly, so a peer never keeps its
//!   element alive. No cache borrow is held across the slot call (ADR 0003).
//! - `GetChildrenCore` (FrameworkElementAutomationPeer_partial.cpp:241-300): for each visual
//!   child accepted by `ChildIsAcceptable` (:810-831, visible and, for a popup, open) the child's
//!   peer, or, when it has none, the same walk over the child's children. The walk uses an
//!   explicit stack (T-07-02). A popup's `Child` is not one of its visual children (it lives under
//!   the popup root), so the walk does not descend into a `Popup`.
//! - [`window_root_children`] is the window-root entry point (SC5): the same peer-or-descend rule
//!   over the content root's public root visual, then its popup root (RootVisual.cpp:218 orders
//!   the public root before the popup root).

use std::cell::RefCell;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_UIELEMENT_VISIBILITY, TYPE_FRAMEWORKELEMENTAUTOMATIONPEER};
use uno_props::{ClassVTable, DependencyObject, Value};

use super::automation_peer::{
    AUTOMATION_PEER_VTABLE, AutomationPeer, AutomationPeerData, AutomationPeerOverrides,
    AutomationResult, PeerList,
};
use crate::content_root::ContentRoot;
use crate::popup;
use crate::ui_element::is_ui_element;

/// `Visibility.Collapsed`.
const VISIBILITY_COLLAPSED: i64 = 1;

static FRAMEWORK_ELEMENT_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_children_core: Some(FrameworkElementAutomationPeer::get_children_core),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static FRAMEWORK_ELEMENT_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENTAUTOMATIONPEER),
    base: Some(&AUTOMATION_PEER_VTABLE),
    overrides: Some(&FRAMEWORK_ELEMENT_OVERRIDES),
    ..ClassVTable::EMPTY
};

thread_local! {
    /// `UIElement::m_tpAP` for every element that has created a peer: (element, peer).
    // ponytail: linear scan with dead-entry pruning; key by element id if peer counts get large.
    static PEERS: RefCell<Vec<(Weak<DependencyObject>, Strong<DependencyObject>)>> =
        const { RefCell::new(Vec::new()) };
}

fn cached_peer(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    PEERS.with(|peers| {
        let mut peers = peers.borrow_mut();
        peers.retain(|(owner, _)| owner.upgrade().is_some());
        peers
            .iter()
            .find(|(owner, _)| owner.upgrade().is_some_and(|owner| owner.ptr_eq(element)))
            .map(|(_, peer)| peer.clone())
    })
}

fn drop_cached_peer(element: &Strong<DependencyObject>) {
    PEERS.with(|peers| {
        peers
            .borrow_mut()
            .retain(|(owner, _)| owner.upgrade().is_some_and(|owner| !owner.ptr_eq(element)));
    });
}

fn is_collapsed(element: &DependencyObject) -> bool {
    matches!(
        element.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
        Value::Enum(VISIBILITY_COLLAPSED)
    )
}

/// `UIElement::GetOrCreateAutomationPeer` (UIElement_Partial.cpp:1477-1525).
fn get_or_create_peer(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    if is_collapsed(element) || (popup::is_popup(element) && !popup::is_open(element)) {
        drop_cached_peer(element);
        return None;
    }
    if let Some(peer) = cached_peer(element) {
        return Some(peer);
    }
    let create = element.class().find_on_create_automation_peer()?;
    let peer = create(element)?;
    // The slot ran with no borrow held; a nested call may have cached a peer meanwhile, and the
    // first cached peer wins.
    if let Some(existing) = cached_peer(element) {
        return Some(existing);
    }
    PEERS.with(|peers| peers.borrow_mut().push((element.downgrade(), peer.clone())));
    Some(peer)
}

/// `ChildIsAcceptable` (FrameworkElementAutomationPeer_partial.cpp:810-831): a UIElement that is
/// visible and, when it is a popup, open.
fn child_is_acceptable(child: &DependencyObject) -> bool {
    is_ui_element(child)
        && !is_collapsed(child)
        && (!popup::is_popup(child) || popup::is_open(child))
}

/// The element's visual children as `UIElement::GetChildrenCount`/`GetChild` see them. A popup's
/// `Child` is parented under the popup root, not the popup.
fn visual_children(element: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    if popup::is_popup(element) {
        return Vec::new();
    }
    crate::live_tree::children_of(element)
}

/// `GetAutomationPeerChildren` (FrameworkElementAutomationPeer_partial.cpp:259-300) over
/// `roots`: each acceptable root's peer, or the same walk over its children when it has none.
fn peers_for(roots: Vec<Strong<DependencyObject>>) -> PeerList {
    let mut peers = Vec::new();
    let mut stack: Vec<Strong<DependencyObject>> = roots.into_iter().rev().collect();
    while let Some(element) = stack.pop() {
        if !child_is_acceptable(&element) {
            continue;
        }
        match get_or_create_peer(&element) {
            Some(peer) => peers.push(peer),
            None => stack.extend(visual_children(&element).into_iter().rev()),
        }
    }
    peers
}

/// The SC5 window-root entry point: the peers reached from `root`'s public root visual, then
/// from its popup root (the two `RootVisual` children, RootVisual.cpp:218), each by the
/// `GetChildrenCore` peer-or-descend rule. [`AutomationPeer::get_children`] continues the walk
/// below each returned peer.
pub fn window_root_children(root: &ContentRoot) -> PeerList {
    let mut peers = root.root_visual().map(|visual| peers_for(vec![visual])).unwrap_or_default();
    if let Some(popup_root) = root.state().popup_root() {
        peers.extend(peers_for(visual_children(&popup_root)));
    }
    peers
}

/// Entry points for `FrameworkElementAutomationPeer`; peers are `Strong<DependencyObject>`.
pub struct FrameworkElementAutomationPeer;

impl FrameworkElementAutomationPeer {
    /// The class vtable, for activation by name and as the base of element peer subclasses.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FRAMEWORK_ELEMENT_AUTOMATION_PEER_VTABLE
    }

    /// `new FrameworkElementAutomationPeer(owner)`: a peer for `owner`, held weakly.
    pub fn create(owner: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        Self::create_with_vtable(owner, &FRAMEWORK_ELEMENT_AUTOMATION_PEER_VTABLE)
    }

    /// A peer of a subclass described by `vtable` (whose chain reaches
    /// `FrameworkElementAutomationPeer`) for `owner`.
    pub fn create_with_vtable(
        owner: &Strong<DependencyObject>,
        vtable: &'static ClassVTable,
    ) -> Strong<DependencyObject> {
        let peer = DependencyObject::with_type(vtable.type_index, vtable);
        peer.set_class_data(AutomationPeerData {
            owner: Some(owner.downgrade()),
            ..AutomationPeerData::default()
        });
        peer
    }

    /// `Owner`: the element, or `ElementNotAvailable` once it is gone
    /// (FrameworkElementAutomationPeer_partial.cpp:74-90).
    pub fn owner(peer: &DependencyObject) -> AutomationResult<Strong<DependencyObject>> {
        AutomationPeer::owner(peer)
    }

    /// `FrameworkElementAutomationPeer.CreatePeerForElement`: the element's cached peer, created
    /// through its `OnCreateAutomationPeer` on first use; `None` when the element has no peer.
    pub fn create_peer_for_element(
        element: &Strong<DependencyObject>,
    ) -> Option<Strong<DependencyObject>> {
        get_or_create_peer(element)
    }

    /// `FrameworkElementAutomationPeer.FromElement` (the same call as `CreatePeerForElement`).
    pub fn from_element(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
        get_or_create_peer(element)
    }

    /// `GetChildrenCore` (FrameworkElementAutomationPeer_partial.cpp:241-257).
    pub fn get_children_core(peer: &Strong<DependencyObject>) -> AutomationResult<PeerList> {
        let owner = Self::owner(peer)?;
        Ok(peers_for(visual_children(&owner)))
    }
}
