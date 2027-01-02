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
//!   explicit stack (T-07-02). An open popup has its own peer (`PopupAutomationPeer`); its one
//!   child is its `Child` (`Popup::GetChildrenCount`), although that element's visual lives under
//!   the popup root.
//! - [`window_root_children`] is the window-root entry point (SC5): the same peer-or-descend rule
//!   over the content root's public root visual, then the open popups that are not in the live
//!   tree and the light-dismiss `PopupRootAutomationPeer` (`CUIElement::GetAPPopupChildren`).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::mem::ManuallyDrop;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_UIELEMENT_RIGHTTAPPED, PROP_AUTOMATIONANNOTATION_ELEMENT, PROP_AUTOMATIONANNOTATION_TYPE,
    PROP_AUTOMATIONPEERANNOTATION_PEER, PROP_AUTOMATIONPEERANNOTATION_TYPE,
    PROP_AUTOMATIONPROPERTIES_ACCESSKEY, PROP_AUTOMATIONPROPERTIES_ANNOTATIONS,
    PROP_AUTOMATIONPROPERTIES_CONTROLLEDPEERS, PROP_AUTOMATIONPROPERTIES_DESCRIBEDBY,
    PROP_AUTOMATIONPROPERTIES_FLOWSFROM, PROP_AUTOMATIONPROPERTIES_FLOWSTO,
    PROP_CONTENTCONTROL_CONTENT, PROP_FRAMEWORKELEMENT_NAME, PROP_SLIDER_HEADER, PROP_TEXTBLOCK_TEXT,
    PROP_UIELEMENT_VISIBILITY, TYPE_AUTOMATIONPEERANNOTATION, TYPE_CONTENTCONTROL, TYPE_SLIDER,
    TYPE_FRAMEWORKELEMENTAUTOMATIONPEER, TYPE_TEXTBLOCK,
};
use uno_props::{ClassVTable, DependencyObject, LocalValue, Value};
use uno_types::{Point, Rect};

use super::access_key_string_builder::access_key_message;
use super::automation_peer::{
    AUTOMATION_PEER_VTABLE, AutomationError, AutomationPeer, AutomationPeerData,
    AutomationPeerOverrides, AutomationResult, PeerList, localized_control_type_name,
};
use super::automation_properties::{
    self as ap, ACCESSIBILITY_VIEW_CONTENT, ACCESSIBILITY_VIEW_CONTROL, collection_items,
};
use crate::content_root::{ContentRoot, rasterization_scale_for};
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::event_manager::raise_routed_event;
use crate::focus_events::FocusState;
use crate::focus_properties::{allow_focus_when_disabled, is_enabled, is_focusable};
use crate::focus_rect::global_bounds_with_clipping as global_bounds;
use crate::gesture_events::RightTappedRoutedEventArgs;
use crate::live_tree::is_live;
use crate::pointer::PointerDeviceType;
use crate::popup;
use crate::routed_event::EventIndex;
use crate::routed_event_args::RoutedEventArgs;
use crate::ui_element::{UIElement, is_ui_element};

/// `AutomationPeerAnnotation` objects carry only their two properties.
static AUTOMATION_PEER_ANNOTATION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_AUTOMATIONPEERANNOTATION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

/// `Visibility.Collapsed`.
const VISIBILITY_COLLAPSED: i64 = 1;

type Fe = FrameworkElementAutomationPeer;

/// The element peer's `*Core` overrides (FrameworkElementAutomationPeer_partial.cpp:100-768).
/// `GetAutomationControlTypeCore` and `GetClassNameCore` keep the base results (`m_ControlType`
/// is `Custom` and `m_ClassName` empty until a subclass sets them, :54-58).
static FRAMEWORK_ELEMENT_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_accelerator_key_core: Some(Fe::get_accelerator_key_core),
    get_access_key_core: Some(Fe::get_access_key_core),
    get_annotations_core: Some(Fe::get_annotations_core),
    get_automation_id_core: Some(Fe::get_automation_id_core),
    get_bounding_rectangle_core: Some(Fe::get_bounding_rectangle_core),
    get_children_core: Some(Fe::get_children_core),
    get_clickable_point_core: Some(Fe::get_clickable_point_core),
    get_controlled_peers_core: Some(Fe::get_controlled_peers_core),
    get_culture_core: Some(Fe::get_culture_core),
    get_described_by_core: Some(Fe::get_described_by_core),
    get_flows_from_core: Some(Fe::get_flows_from_core),
    get_flows_to_core: Some(Fe::get_flows_to_core),
    get_full_description_core: Some(Fe::get_full_description_core),
    get_heading_level_core: Some(Fe::get_heading_level_core),
    get_help_text_core: Some(Fe::get_help_text_core),
    get_item_status_core: Some(Fe::get_item_status_core),
    get_item_type_core: Some(Fe::get_item_type_core),
    get_labeled_by_core: Some(Fe::get_labeled_by_core),
    get_landmark_type_core: Some(Fe::get_landmark_type_core),
    get_level_core: Some(Fe::get_level_core),
    get_live_setting_core: Some(Fe::get_live_setting_core),
    get_localized_control_type_core: Some(Fe::get_localized_control_type_core),
    get_localized_landmark_type_core: Some(Fe::get_localized_landmark_type_core),
    get_name_core: Some(Fe::get_name_core),
    get_position_in_set_core: Some(Fe::get_position_in_set_core),
    get_size_of_set_core: Some(Fe::get_size_of_set_core),
    has_keyboard_focus_core: Some(Fe::has_keyboard_focus_core),
    is_content_element_core: Some(Fe::is_content_element_core),
    is_control_element_core: Some(Fe::is_control_element_core),
    is_data_valid_for_form_core: Some(Fe::is_data_valid_for_form_core),
    is_dialog_core: Some(Fe::is_dialog_core),
    is_enabled_core: Some(Fe::is_enabled_core),
    is_keyboard_focusable_core: Some(Fe::is_keyboard_focusable_core),
    is_offscreen_core: Some(Fe::is_offscreen_core),
    is_peripheral_core: Some(Fe::is_peripheral_core),
    is_required_for_form_core: Some(Fe::is_required_for_form_core),
    set_focus_core: Some(Fe::set_focus_core),
    show_context_menu_core: Some(Fe::show_context_menu_core),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static FRAMEWORK_ELEMENT_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENTAUTOMATIONPEER),
    base: Some(&AUTOMATION_PEER_VTABLE),
    overrides: Some(&FRAMEWORK_ELEMENT_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// An element, held weakly, and its peer.
type PeerEntry = (Weak<DependencyObject>, Strong<DependencyObject>);

thread_local! {
    /// The Weak keeps the allocation, so its address cannot be reused while cached.
    /// Leaked at thread exit, as `PENDING` in `event_manager.rs`.
    static PEERS: ManuallyDrop<RefCell<HashMap<usize, PeerEntry>>> =
        ManuallyDrop::new(RefCell::new(HashMap::new()));
    static LAST_INSERTED: Cell<Option<usize>> = const { Cell::new(None) };
    static CLEAN_AT: Cell<usize> = const { Cell::new(64) };
    static CLEANING: Cell<bool> = const { Cell::new(false) };
}

/// Drops the peers of elements that are gone, and says whether there was one.
pub(crate) fn drop_dead_peers() -> bool {
    // As in host_driver::drop_dead, a release may itself create and discard peers.
    if CLEANING.replace(true) {
        return false;
    }
    let mut entries = PEERS.with(|peers| peers.take());
    let dead: Vec<_> = entries.extract_if(|_, (owner, _)| {
        #[cfg(test)]
        LOOKUP_STEPS.set(LOOKUP_STEPS.get() + 1);
        owner.upgrade().is_none()
    }).collect();
    CLEAN_AT.set((entries.len() * 2).max(64));
    PEERS.with(|peers| *peers.borrow_mut() = entries);
    let removed = !dead.is_empty();
    drop(dead);
    CLEANING.set(false);
    removed
}

#[cfg(test)]
thread_local! {
    static LOOKUP_STEPS: Cell<usize> = const { Cell::new(0) };
}

fn cached_peer(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    let (owner, peer) = PEERS.with(|peers| {
        let peers = peers.borrow();
        let (owner, peer) = peers.get(&std::ptr::from_ref(&**element).addr())?;
        #[cfg(test)]
        LOOKUP_STEPS.set(LOOKUP_STEPS.get() + 1);
        Some((owner.upgrade()?, peer.clone()))
    })?;
    owner.ptr_eq(element).then_some(peer)
}

fn drop_cached_peer(element: &Strong<DependencyObject>) {
    let removed = PEERS.with(|peers| peers.borrow_mut().remove(&std::ptr::from_ref(&**element).addr()));
    drop(removed);
}

/// A small tree may repeatedly replace a single control (for example an Expander
/// header) without reaching the sweep threshold. Check just the preceding insertion.
fn clean_after_insert(key: usize, count: usize) {
    let last = LAST_INSERTED.replace(Some(key));
    if count >= CLEAN_AT.get() {
        drop_dead_peers();
    } else if !CLEANING.get() && let Some(last) = last {
        let owner = PEERS.with(|peers| peers.borrow().get(&last).map(|(owner, _)| owner.upgrade()));
        if let Some(None) = owner {
            CLEANING.set(true);
            let dead = PEERS.with(|peers| peers.borrow_mut().remove(&last));
            drop(dead);
            CLEANING.set(false);
        }
    }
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
    let key = std::ptr::from_ref(&**element).addr();
    let (previous, count) = PEERS.with(|peers| {
        let mut peers = peers.borrow_mut();
        let previous = peers.insert(key, (element.downgrade(), peer.clone()));
        (previous, peers.len())
    });
    drop(previous);
    clean_after_insert(key, count);
    // The first automatic-property pass records the current values without raising
    // (`m_fireUIAPropertyChanges`, uielement.cpp:5313), so a peer created while its owner is
    // disabled reports the owner being enabled later (Uno `GetOrCreateAutomationPeer`).
    AutomationPeer::raise_automatic_property_changes(&peer, false);
    Some(peer)
}

/// `UIElement::GetAutomationPeer` (`m_tpAP`): the element's cached peer, never created.
pub(crate) fn cached_automation_peer(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    cached_peer(element)
}

/// `ChildIsAcceptable` (FrameworkElementAutomationPeer_partial.cpp:810-831): a UIElement that is
/// visible and, when it is a popup, open.
fn child_is_acceptable(child: &DependencyObject) -> bool {
    is_ui_element(child)
        && !is_collapsed(child)
        && (!popup::is_popup(child) || popup::is_open(child))
}

/// The element's visual children as `UIElement::GetChildrenCount`/`GetChild` see them. A popup
/// reports its `Child` (`Popup::GetChildrenCount`/`GetChild`, Popup_Partial.cpp:376-406), open
/// or not; the popup's own peer gates the walk on `IsOpen` (`ChildIsAcceptable`).
fn visual_children(element: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    if popup::is_popup(element) {
        return popup::popup_child(element).into_iter().collect();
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

/// `FrameworkElementAutomationPeer::GetAutomationPeerChildren` (:259-300) over one element:
/// the peer-or-descend walk from it. WinUI's `ListViewBaseAutomationPeer::GetChildrenCore`
/// walks the header and footer containers through this helper.
pub(crate) fn automation_peer_children(element: &Strong<DependencyObject>) -> PeerList {
    peers_for(vec![element.clone()])
}

/// The SC5 window-root entry point: the peers reached from `root`'s public root visual by the
/// `GetChildrenCore` peer-or-descend rule (RootVisual.cpp:218 orders the public root first),
/// then `CUIElement::GetAPPopupChildren` (uielement.cpp:5169-5245): the peer of each open popup
/// whose logical parent is absent, or neither live nor a popup (`ShouldSkipForAPPopupChildren`,
/// :5100-5131; a popup in the live tree is reached through the content walk instead), in
/// opening order, and, when there is one and the topmost popup is in the light-dismiss chain,
/// the popup root's `PopupRootAutomationPeer` last. [`AutomationPeer::get_children`] continues
/// the walk below each returned peer.
pub fn window_root_children(root: &ContentRoot) -> PeerList {
    let mut peers = root
        .root_visual()
        .map(|visual| peers_for(vec![visual]))
        .unwrap_or_default();
    let Some(popup_root) = root.state().popup_root() else {
        return peers;
    };
    let popup_count = peers.len();
    for open in crate::popup_root::open_popups(root.state()) {
        let skip = open
            .parent()
            .is_some_and(|parent| is_live(&parent) || popup::is_popup(&parent));
        if !skip
            && popup::popup_child(&open).is_some()
            && let Some(peer) = get_or_create_peer(&open)
        {
            peers.push(peer);
        }
    }
    if peers.len() > popup_count
        && crate::popup_root::topmost_in_light_dismiss_chain(&popup_root).is_some()
        && let Some(peer) = get_or_create_peer(&popup_root)
    {
        peers.push(peer);
    }
    peers
}

/// Entry points for `FrameworkElementAutomationPeer`; peers are `Strong<DependencyObject>`.
pub struct FrameworkElementAutomationPeer;

impl FrameworkElementAutomationPeer {
    /// Counts living cached peers, to check that no peer is made while nobody asks for one.
    pub fn peer_count() -> usize {
        PEERS.with(|peers| {
            let owners: Vec<_> = peers.borrow().values().filter_map(|(owner, _)| owner.upgrade()).collect();
            owners.len()
        })
    }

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

    /// `GetAcceleratorKeyCore` (:100-106): `AutomationProperties.AcceleratorKey`.
    pub fn get_accelerator_key_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
        Ok(ap::get_accelerator_key(&*Self::owner(peer)?))
    }

    /// `GetAccessKeyCore` (:108-135): `AutomationProperties.AccessKey` when set locally, else the
    /// message built from `UIElement.AccessKey`.
    pub fn get_access_key_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
        let owner = Self::owner(peer)?;
        if matches!(
            owner.read_local_value(PropertyIndex(PROP_AUTOMATIONPROPERTIES_ACCESSKEY)),
            LocalValue::Unset
        ) {
            access_key_message(&owner)
        } else {
            Ok(ap::get_access_key(&owner))
        }
    }

    /// `GetAnnotationsCore` (:719-768): one `AutomationPeerAnnotation` per
    /// `AutomationProperties.Annotations` entry, carrying the entry's `Type` and its element's
    /// peer.
    pub fn get_annotations_core(peer: &Strong<DependencyObject>) -> AutomationResult<PeerList> {
        let owner = Self::owner(peer)?;
        Ok(
            collection_items(&owner, PROP_AUTOMATIONPROPERTIES_ANNOTATIONS)
                .into_iter()
                .map(|annotation| {
                    let result = DependencyObject::with_type(
                        TypeIndex(TYPE_AUTOMATIONPEERANNOTATION),
                        &AUTOMATION_PEER_ANNOTATION_VTABLE,
                    );
                    let kind = annotation.get_value(PropertyIndex(PROP_AUTOMATIONANNOTATION_TYPE));
                    let _ =
                        result.set_value(PropertyIndex(PROP_AUTOMATIONPEERANNOTATION_TYPE), kind);
                    if let Value::Object(element) =
                        annotation.get_value(PropertyIndex(PROP_AUTOMATIONANNOTATION_ELEMENT))
                        && let Some(element_peer) = get_or_create_peer(&element)
                    {
                        let _ = result.set_value(
                            PropertyIndex(PROP_AUTOMATIONPEERANNOTATION_PEER),
                            Value::Object(element_peer),
                        );
                    }
                    result
                })
                .collect(),
        )
    }

    /// `GetAutomationIdCore` (:137-156): `AutomationProperties.AutomationId`, else the element's
    /// `Name` (`CAutomationPeer::GetAutomationIdHelper`, AutomationPeer.cpp:1373-1382).
    pub fn get_automation_id_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
        let owner = Self::owner(peer)?;
        let id = ap::get_automation_id(&owner);
        if !id.is_empty() {
            return Ok(id);
        }
        Ok(
            match owner.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) {
                Value::Str(name) => name.to_string(),
                _ => String::new(),
            },
        )
    }

    /// `GetBoundingRectangleCore` (:183-239): the owner's bounds in window coordinates, or an
    /// empty rect when it is offscreen.
    pub fn get_bounding_rectangle_core(peer: &Strong<DependencyObject>) -> AutomationResult<Rect> {
        let owner = Self::owner(peer)?;
        if is_offscreen(&owner) {
            return Ok(Rect::default());
        }
        let bounds = global_bounds(&owner);
        Ok(Rect {
            x: f64::from(bounds.x),
            y: f64::from(bounds.y),
            width: f64::from(bounds.width),
            height: f64::from(bounds.height),
        })
    }

    /// `GetClickablePointCore` (:323-336): the centre of the owner's window bounds in physical
    /// (rasterized client) pixels (`CUIElement::GetClickablePointRasterizedClient`).
    pub fn get_clickable_point_core(peer: &Strong<DependencyObject>) -> AutomationResult<Point> {
        let owner = Self::owner(peer)?;
        let bounds = global_bounds(&owner);
        let scale = f64::from(rasterization_scale_for(&owner));
        Ok(Point {
            x: (f64::from(bounds.x) + f64::from(bounds.width) / 2.0) * scale,
            y: (f64::from(bounds.y) + f64::from(bounds.height) / 2.0) * scale,
        })
    }

    /// `GetControlledPeersCore` (:680-717): the peers of `AutomationProperties.ControlledPeers`.
    pub fn get_controlled_peers_core(
        peer: &Strong<DependencyObject>,
    ) -> AutomationResult<PeerList> {
        Self::peers_of_collection(peer, PROP_AUTOMATIONPROPERTIES_CONTROLLEDPEERS)
    }

    /// `GetCultureCore` (`CFrameworkElementAutomationPeer::GetCultureHelper`,
    /// FrameworkElementAutomationPeer.cpp:306-325): `AutomationProperties.Culture` when set.
    /// The `FrameworkElement.Language` -> LCID fallback is the Phase 8 host bridge's
    /// (`tracking/deviations/07-01-automation-culture-lcid.md`).
    pub fn get_culture_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
        Ok(ap::get_culture(&*Self::owner(peer)?))
    }

    /// `GetDescribedByCore` (:642-646): the peers of `AutomationProperties.DescribedBy`.
    pub fn get_described_by_core(peer: &Strong<DependencyObject>) -> AutomationResult<PeerList> {
        Self::peers_of_collection(peer, PROP_AUTOMATIONPROPERTIES_DESCRIBEDBY)
    }

    /// `GetFlowsFromCore` (:654-658).
    pub fn get_flows_from_core(peer: &Strong<DependencyObject>) -> AutomationResult<PeerList> {
        Self::peers_of_collection(peer, PROP_AUTOMATIONPROPERTIES_FLOWSFROM)
    }

    /// `GetFlowsToCore` (:648-652).
    pub fn get_flows_to_core(peer: &Strong<DependencyObject>) -> AutomationResult<PeerList> {
        Self::peers_of_collection(peer, PROP_AUTOMATIONPROPERTIES_FLOWSTO)
    }

    /// `GetFullDescriptionCore` (:632-640).
    pub fn get_full_description_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
        Ok(ap::get_full_description(&*Self::owner(peer)?))
    }

    /// `GetHeadingLevelCore` (:660-668).
    pub fn get_heading_level_core(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
        Ok(ap::get_heading_level(&*Self::owner(peer)?))
    }

    /// `GetHelpTextCore` (:338-346).
    pub fn get_help_text_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
        Ok(ap::get_help_text(&*Self::owner(peer)?))
    }

    /// `GetItemStatusCore` (:348-356).
    pub fn get_item_status_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
        Ok(ap::get_item_status(&*Self::owner(peer)?))
    }

    /// `GetItemTypeCore` (:358-366).
    pub fn get_item_type_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
        Ok(ap::get_item_type(&*Self::owner(peer)?))
    }

    /// `GetLabeledByCore` (:368-382): the peer of `AutomationProperties.LabeledBy`.
    pub fn get_labeled_by_core(
        peer: &Strong<DependencyObject>,
    ) -> AutomationResult<Option<Strong<DependencyObject>>> {
        Ok(ap::get_labeled_by(&*Self::owner(peer)?).and_then(|label| get_or_create_peer(&label)))
    }

    /// `GetLandmarkTypeCore` (:538-546).
    pub fn get_landmark_type_core(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
        Ok(ap::get_landmark_type(&*Self::owner(peer)?))
    }

    /// `GetLevelCore` (:528-536).
    pub fn get_level_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
        Ok(ap::get_level(&*Self::owner(peer)?))
    }

    /// `GetLiveSettingCore` (:498-506).
    pub fn get_live_setting_core(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
        Ok(ap::get_live_setting(&*Self::owner(peer)?))
    }

    /// `GetLocalizedControlTypeCore` (:403-429): `AutomationProperties.LocalizedControlType`,
    /// else the base name of the control type.
    pub fn get_localized_control_type_core(
        peer: &Strong<DependencyObject>,
    ) -> AutomationResult<String> {
        let localized = ap::get_localized_control_type(&*Self::owner(peer)?);
        if !localized.is_empty() {
            return Ok(localized);
        }
        let control_type = AutomationPeer::get_automation_control_type(peer)?;
        localized_control_type_name(control_type)
            .map(str::to_owned)
            .ok_or(AutomationError::Failed)
    }

    /// `GetLocalizedLandmarkTypeCore` (:548-556).
    pub fn get_localized_landmark_type_core(
        peer: &Strong<DependencyObject>,
    ) -> AutomationResult<String> {
        Ok(ap::get_localized_landmark_type(&*Self::owner(peer)?))
    }

    /// `GetNameCore` (:440-475): `AutomationProperties.Name`, else the `LabeledBy` peer's name,
    /// else the owner's plain text (`FrameworkElement::GetPlainText`).
    pub fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
        let owner = Self::owner(peer)?;
        let name = ap::get_name(&owner);
        if !name.is_empty() {
            return Ok(name);
        }
        if let Some(label) = AutomationPeer::get_labeled_by(peer)? {
            let name = AutomationPeer::get_name(&label)?;
            if !name.is_empty() {
                return Ok(name);
            }
        }
        Ok(plain_text(&owner))
    }

    /// `GetPositionInSetCoreImpl` (:508-516).
    pub fn get_position_in_set_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
        Ok(ap::get_position_in_set(&*Self::owner(peer)?))
    }

    /// `GetSizeOfSetCoreImpl` (:518-526).
    pub fn get_size_of_set_core(peer: &Strong<DependencyObject>) -> AutomationResult<i32> {
        Ok(ap::get_size_of_set(&*Self::owner(peer)?))
    }

    /// `HasKeyboardFocusCore` (`CFrameworkElementAutomationPeer::HasKeyboardFocusHelper`,
    /// FrameworkElementAutomationPeer.cpp:84-104): enabled for focus and focused.
    pub fn has_keyboard_focus_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
        let owner = Self::owner(peer)?;
        Ok(Self::is_enabled_for_focus(peer, &owner)?
            && UIElement::focus_state(&owner) != FocusState::Unfocused)
    }

    /// `IsContentElementCore` (:558-569): `AccessibilityView` is `Content`.
    pub fn is_content_element_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
        Ok(ap::get_accessibility_view(&*Self::owner(peer)?) == ACCESSIBILITY_VIEW_CONTENT)
    }

    /// `IsControlElementCore` (:571-583): `AccessibilityView` is `Control` or `Content`.
    pub fn is_control_element_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
        let view = ap::get_accessibility_view(&*Self::owner(peer)?);
        Ok(view == ACCESSIBILITY_VIEW_CONTROL || view == ACCESSIBILITY_VIEW_CONTENT)
    }

    /// `IsDataValidForFormCoreImpl` (:622-630).
    pub fn is_data_valid_for_form_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
        Ok(ap::get_is_data_valid_for_form(&*Self::owner(peer)?))
    }

    /// `IsDialogCoreImpl` (:670-678).
    pub fn is_dialog_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
        Ok(ap::get_is_dialog(&*Self::owner(peer)?))
    }

    /// `IsEnabledCore` (`CFrameworkElementAutomationPeer::IsEnabledHelper`,
    /// FrameworkElementAutomationPeer.cpp:115-133): a control element owned by a `Control`
    /// reports `Control.IsEnabled`; everything else is enabled.
    pub fn is_enabled_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
        let owner = Self::owner(peer)?;
        Ok(!AutomationPeer::is_control_element(peer)? || is_enabled(&owner))
    }

    /// `IsKeyboardFocusableCore` (`IsKeyboardFocusableHelper`,
    /// FrameworkElementAutomationPeer.cpp:144-164): enabled for focus and `IsFocusable`.
    pub fn is_keyboard_focusable_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
        let owner = Self::owner(peer)?;
        Ok(Self::is_enabled_for_focus(peer, &owner)? && is_focusable(&owner))
    }

    /// `IsOffscreenCore` (`IsOffscreenHelper`, FrameworkElementAutomationPeer.cpp:175-262).
    pub fn is_offscreen_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
        Ok(is_offscreen(&Self::owner(peer)?))
    }

    /// `IsPeripheralCoreImpl` (:612-620).
    pub fn is_peripheral_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
        Ok(ap::get_is_peripheral(&*Self::owner(peer)?))
    }

    /// `IsRequiredForFormCore` (:431-438).
    pub fn is_required_for_form_core(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
        Ok(ap::get_is_required_for_form(&*Self::owner(peer)?))
    }

    /// `SetFocusCore` (`CFrameworkElementAutomationPeer::SetFocusHelper`,
    /// FrameworkElementAutomationPeer.cpp:268-283): programmatic focus on the owner.
    pub fn set_focus_core(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
        let owner = Self::owner(peer)?;
        UIElement::focus(&owner, FocusState::Programmatic);
        Ok(())
    }

    /// `ShowContextMenuCore` (`ShowContextMenuHelper`, FrameworkElementAutomationPeer.cpp:285-304):
    /// raises a mouse `RightTapped` on the owner, then `ContextRequested` without a position.
    pub fn show_context_menu_core(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
        let owner = Self::owner(peer)?;
        let mut args = RoutedEventArgs::new();
        args.set_payload(RightTappedRoutedEventArgs::new(
            PointerDeviceType::Mouse,
            0,
            Point::default(),
        ));
        raise_routed_event(&owner, EventIndex(EVENT_UIELEMENT_RIGHTTAPPED), &mut args);
        crate::context_menu_processor::raise_context_requested(&owner, None, None);
        Ok(())
    }

    /// `IsEnabledForFocus` (FrameworkElementAutomationPeer.cpp:327-345).
    fn is_enabled_for_focus(
        peer: &Strong<DependencyObject>,
        owner: &DependencyObject,
    ) -> AutomationResult<bool> {
        Ok(allow_focus_when_disabled(owner) || AutomationPeer::is_enabled(peer)?)
    }

    /// `GetAutomationPeerCollection` (:833-883): the peers of a collection property's items.
    fn peers_of_collection(
        peer: &Strong<DependencyObject>,
        property: u32,
    ) -> AutomationResult<PeerList> {
        let owner = Self::owner(peer)?;
        Ok(collection_items(&owner, property)
            .iter()
            .filter_map(get_or_create_peer)
            .collect())
    }
}

/// `CFrameworkElementAutomationPeer::IsOffscreenHelper` (FrameworkElementAutomationPeer.cpp:
/// 175-262): empty window bounds, or a collapsed or non-live element on the ancestor chain; a
/// popup ends the walk (offscreen unless it is visible and open). Bounds are clip-aware
/// (`GetGlobalBoundsWithOptions(ignoreClipping: false)`), so an element scrolled out of a
/// ScrollViewer or clipped by the window or its own `Clip` is offscreen.
fn is_offscreen(owner: &Strong<DependencyObject>) -> bool {
    let bounds = global_bounds(owner);
    if bounds.width == 0.0 && bounds.height == 0.0 {
        return true;
    }
    let mut current = Some(owner.clone());
    while let Some(element) = current {
        let visible = !is_collapsed(&element);
        if popup::is_popup(&element) {
            return !visible || !popup::is_open(&element);
        }
        if !visible || !is_live(&element) {
            return true;
        }
        current = element.parent();
    }
    false
}

/// `FrameworkElement::GetPlainText` (FrameworkElement_partial.cpp:371-379, empty) with the
/// `TextBlock` override (TextBlock_Partial.cpp:46-54: its `Text`) and the `ContentControl`
/// override (ContentControl_Partial.cpp:309-322): the content as a string
/// (`GetStringFromObject`: an element's own plain text, or the value's string form), and the
/// `Slider` override (Slider_Partial.cpp:733-746): its `Header` the same way.
fn plain_text(owner: &DependencyObject) -> String {
    if is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), owner.type_index()) {
        return match owner.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        };
    }
    let property = if is_assignable_from(TypeIndex(TYPE_CONTENTCONTROL), owner.type_index()) {
        PROP_CONTENTCONTROL_CONTENT
    } else if is_assignable_from(TypeIndex(TYPE_SLIDER), owner.type_index()) {
        PROP_SLIDER_HEADER
    } else {
        return String::new();
    };
    match owner.get_value(PropertyIndex(property)) {
        Value::Str(text) => text.to_string(),
        Value::Object(content) if is_ui_element(&content) => plain_text(&content),
        Value::Bool(value) => value.to_string(),
        Value::I32(value) => value.to_string(),
        Value::I64(value) => value.to_string(),
        Value::F64(value) => value.to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Button;

    #[test]
    fn cleanup_restores_the_live_cache_before_releasing_a_peer() {
        struct OnDrop(Strong<DependencyObject>, Weak<DependencyObject>);
        impl Drop for OnDrop {
            fn drop(&mut self) {
                assert!(Fe::from_element(&self.0).unwrap().ptr_eq(&self.1.upgrade().unwrap()));
                assert!(!drop_dead_peers());
            }
        }

        let live = Button::create();
        let expected = Fe::from_element(&live).unwrap().downgrade();
        let peer = Fe::from_element(&Button::create()).unwrap();
        peer.with_render_state::<Option<OnDrop>, _>(|slot| *slot = Some(OnDrop(live.clone(), expected)));
        drop(peer);
        assert!(drop_dead_peers());
        assert_eq!(Fe::peer_count(), 1);
    }

    #[test]
    fn replacing_one_control_releases_the_previous_peer_before_the_first_sweep() {
        let old = Fe::from_element(&Button::create()).unwrap().downgrade();
        let replacement = Button::create();
        Fe::from_element(&replacement).unwrap();
        assert!(old.upgrade().is_none());
        assert_eq!(Fe::peer_count(), 1);
    }

    #[test]
    fn cleanup_releases_dead_peers_and_preserves_live_ones() {
        let mut elements: Vec<_> = (0..3000).map(|_| Button::create()).collect();
        let peers: Vec<_> = elements.iter().map(|e| Fe::from_element(e).unwrap().downgrade()).collect();
        elements.truncate(100);
        assert_eq!(Fe::peer_count(), 100);
        assert!(drop_dead_peers());
        assert!(!drop_dead_peers());
        assert!(peers[100..].iter().all(|peer| peer.upgrade().is_none()));
        for (element, peer) in elements.iter().zip(&peers) {
            assert!(Fe::from_element(element).unwrap().ptr_eq(&peer.upgrade().unwrap()));
        }

        // At twice the live count the insertion itself collects the dead entries.
        let replacements: Vec<_> = (0..100).map(|_| Button::create()).collect();
        Fe::from_element(&replacements[0]).unwrap();
        elements.clear();
        for replacement in &replacements[1..] {
            Fe::from_element(replacement).unwrap();
        }
        assert_eq!(Fe::peer_count(), 100);
        drop(replacements);
        assert!(peers[..100].iter().all(|peer| peer.upgrade().is_none()));
        assert_eq!(Fe::peer_count(), 0);
        assert!(drop_dead_peers());
    }

    #[test]
    fn lookup_work_is_bounded_per_element() {
        for count in [3000, 30] {
            let elements: Vec<_> = (0..count).map(|_| Button::create()).collect();
            let peers: Vec<_> = elements.iter().map(|e| Fe::from_element(e).unwrap()).collect();
            LOOKUP_STEPS.set(0);
            for (element, peer) in elements.iter().zip(&peers) {
                assert!(Fe::from_element(element).unwrap().ptr_eq(peer));
            }
            let steps = LOOKUP_STEPS.get();
            eprintln!("{count} lookups examined {steps} entries");
            assert!(steps <= 2 * count, "{steps} entries for {count} lookups");
        }
    }
}
