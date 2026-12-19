//! Automation peer tests (A11Y-01): peer creation through the `on_create_automation_peer` slot,
//! the peer cache, the peer tree walk from the window root, `*Core` dispatch and
//! `AutomationProperties` (D-04..D-06).
//!
//! Written from WinUI `FrameworkElementAutomationPeer_partial.cpp` (`GetChildrenCore` :241,
//! `ChildIsAcceptable` :810, `CreatePeerForElement` :792), `UIElement_Partial.cpp`
//! (`GetOrCreateAutomationPeer` :1477) and `AutomationPeer_Partial.cpp` first.

mod support;

use uno_base::Strong;
use uno_element::automation::automation_properties as ap;
use uno_element::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult,
    FrameworkElementAutomationPeer, window_root_children,
};
use uno_element::{Border, ContentControl, Panel, Popup};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_NAME, TYPE_FRAMEWORKELEMENTAUTOMATIONPEER, TYPE_PANEL};
use uno_props::{ClassVTable, DependencyObject, Value};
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

// ---------------------------------------------------------------------------------------------
// Task 2: `*Core` dispatch, FrameworkElementAutomationPeer defaults and owner lifetime.
// ---------------------------------------------------------------------------------------------

/// A FrameworkElementAutomationPeer subclass overriding `GetNameCore` and
/// `GetAutomationControlTypeCore`.
static NAMED_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_name_core: Some(named_peer_name),
    get_automation_control_type_core: Some(named_peer_control_type),
    ..AutomationPeerOverrides::NONE
};

static NAMED_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENTAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&NAMED_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn named_peer_name(_: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("from override".to_owned())
}

fn named_peer_control_type(_: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(0) // Button
}

#[test]
fn subclass_core_override_wins_and_inherits_the_rest() {
    let element = ContentControl::create();
    ap::set_help_text(&element, "help").expect("HelpText");
    let peer = FrameworkElementAutomationPeer::create_with_vtable(&element, &NAMED_PEER_VTABLE);
    assert_eq!(AutomationPeer::get_name(&peer), Ok("from override".to_owned()));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(0));
    assert_eq!(AutomationPeer::get_localized_control_type(&peer), Ok("button".to_owned()));
    // Not overridden: the FrameworkElementAutomationPeer default.
    assert_eq!(AutomationPeer::get_help_text(&peer), Ok("help".to_owned()));
    // Not overridden anywhere below AutomationPeer: the base default.
    assert_eq!(AutomationPeer::get_orientation(&peer), Ok(0));
    assert!(matches!(AutomationPeer::get_pattern(&peer, 0), Ok(None)));
}

#[test]
fn framework_element_peer_name_precedence() {
    let control = ContentControl::create();
    ContentControl::set_content(&control, Value::Str("content text".into())).expect("content");
    let peer = FrameworkElementAutomationPeer::create(&control);
    assert_eq!(AutomationPeer::get_name(&peer), Ok("content text".to_owned()), "plain text last");

    let label = peer_panel();
    let label_peer = FrameworkElementAutomationPeer::from_element(&label).expect("label peer");
    ap::set_name(&label, "label name").expect("label Name");
    ap::set_labeled_by(&control, Some(&label)).expect("LabeledBy");
    assert!(AutomationPeer::get_labeled_by(&peer).expect("labeled by").is_some_and(|p| p.ptr_eq(&label_peer)));
    assert_eq!(AutomationPeer::get_name(&peer), Ok("label name".to_owned()), "LabeledBy before content");

    ap::set_name(&control, "explicit").expect("Name");
    assert_eq!(AutomationPeer::get_name(&peer), Ok("explicit".to_owned()), "AutomationProperties.Name wins");
}

#[test]
fn framework_element_peer_defaults() {
    let control = ContentControl::create();
    let peer = FrameworkElementAutomationPeer::create(&control);
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(25), "Custom");
    assert_eq!(AutomationPeer::get_localized_control_type(&peer), Ok("custom".to_owned()));
    assert_eq!(AutomationPeer::get_class_name(&peer), Ok(String::new()));
    assert_eq!(AutomationPeer::get_live_setting(&peer), Ok(0), "Off");
    assert_eq!(AutomationPeer::get_level(&peer), Ok(-1));
    assert_eq!(AutomationPeer::get_position_in_set(&peer), Ok(-1));
    assert_eq!(AutomationPeer::get_size_of_set(&peer), Ok(-1));
    assert_eq!(AutomationPeer::is_data_valid_for_form(&peer), Ok(true));
    assert_eq!(AutomationPeer::is_content_element(&peer), Ok(true));
    assert_eq!(AutomationPeer::is_control_element(&peer), Ok(true));
    assert_eq!(AutomationPeer::is_enabled(&peer), Ok(true));
    assert_eq!(AutomationPeer::is_offscreen(&peer), Ok(true), "not in a tree: empty bounds");
    assert_eq!(AutomationPeer::has_keyboard_focus(&peer), Ok(false));

    // AutomationId falls back to the element's Name.
    control
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME), Value::Str("NamedControl".into()))
        .expect("Name");
    assert_eq!(AutomationPeer::get_automation_id(&peer), Ok("NamedControl".to_owned()));
    ap::set_automation_id(&control, "Explicit").expect("AutomationId");
    assert_eq!(AutomationPeer::get_automation_id(&peer), Ok("Explicit".to_owned()));

    // AccessibilityView drives IsContentElement/IsControlElement.
    ap::set_accessibility_view(&control, ap::ACCESSIBILITY_VIEW_CONTROL).expect("view");
    assert_eq!(AutomationPeer::is_content_element(&peer), Ok(false));
    assert_eq!(AutomationPeer::is_control_element(&peer), Ok(true));
    ap::set_accessibility_view(&control, ap::ACCESSIBILITY_VIEW_RAW).expect("view");
    assert_eq!(AutomationPeer::is_control_element(&peer), Ok(false));

    // AutomationProperties.AutomationControlType and LocalizedControlType override the Core.
    ap::set_automation_control_type(&control, 20).expect("control type");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(20));
    assert_eq!(AutomationPeer::get_localized_control_type(&peer), Ok("text".to_owned()));
    ap::set_localized_control_type(&control, "fancy").expect("localized");
    assert_eq!(AutomationPeer::get_localized_control_type(&peer), Ok("fancy".to_owned()));
}

#[test]
fn bounding_rectangle_and_offscreen_follow_the_live_tree() {
    let root = window();
    let border = Border::create();
    let element = peer_panel();
    support::set_f64(&element, uno_meta::tables::PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&element, uno_meta::tables::PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    Border::set_child(&border, Some(&element)).expect("child");
    root.set_content(&border);
    root.layout().expect("layout");
    let peer = FrameworkElementAutomationPeer::from_element(&element).expect("peer");
    assert_eq!(AutomationPeer::is_offscreen(&peer), Ok(false));
    let bounds = AutomationPeer::get_bounding_rectangle(&peer).expect("bounds");
    assert_eq!((bounds.width, bounds.height), (40.0, 20.0));
    assert_eq!((bounds.x, bounds.y), (130.0, 140.0), "centred in the 300x300 window");
    let point = AutomationPeer::get_clickable_point(&peer).expect("point");
    assert_eq!((point.x, point.y), (150.0, 150.0));
}

#[test]
fn navigate_walks_children_and_siblings() {
    let root = window();
    let outer = peer_panel();
    let first = peer_panel();
    let second = peer_panel();
    support::append_child(&outer, &first);
    support::append_child(&outer, &second);
    root.set_content(&outer);
    let outer_peer = FrameworkElementAutomationPeer::from_element(&outer).expect("peer");
    let first_peer = AutomationPeer::navigate(&outer_peer, 3).expect("first child").expect("some");
    assert!(owner_of(&first_peer).ptr_eq(&first));
    let last_peer = AutomationPeer::navigate(&outer_peer, 4).expect("last child").expect("some");
    assert!(owner_of(&last_peer).ptr_eq(&second));
    let next = AutomationPeer::navigate(&first_peer, 1).expect("next").expect("some");
    assert!(next.ptr_eq(&last_peer));
    assert!(matches!(AutomationPeer::navigate(&last_peer, 1), Ok(None)));
    let previous = AutomationPeer::navigate(&last_peer, 2).expect("previous").expect("some");
    assert!(previous.ptr_eq(&first_peer));
    let parent = AutomationPeer::navigate(&first_peer, 0).expect("parent").expect("some");
    assert!(parent.ptr_eq(&outer_peer));
    assert!(matches!(
        AutomationPeer::navigate(&outer_peer, 9),
        Err(AutomationError::NotSupported)
    ));
}

#[test]
fn dropped_owner_reports_element_not_available() {
    let element = ContentControl::create();
    let peer = FrameworkElementAutomationPeer::create(&element);
    drop(element);
    assert_eq!(
        FrameworkElementAutomationPeer::owner(&peer).err(),
        Some(AutomationError::ElementNotAvailable),
        "the peer does not keep its owner alive"
    );
    assert_eq!(AutomationPeer::get_name(&peer), Err(AutomationError::ElementNotAvailable));
    assert!(matches!(
        AutomationPeer::get_children(&peer),
        Err(AutomationError::ElementNotAvailable)
    ));
    assert_eq!(
        AutomationPeer::get_automation_control_type(&peer),
        Err(AutomationError::ElementNotAvailable)
    );
    assert_eq!(AutomationPeer::is_offscreen(&peer), Err(AutomationError::ElementNotAvailable));
}

#[test]
fn cached_peer_does_not_keep_its_element_alive() {
    let element = peer_panel();
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&element).expect("peer");
    drop(element);
    assert_eq!(
        FrameworkElementAutomationPeer::owner(&peer).err(),
        Some(AutomationError::ElementNotAvailable)
    );
}

#[test]
fn collapsed_element_has_no_peer() {
    let element = peer_panel();
    let peer = FrameworkElementAutomationPeer::from_element(&element).expect("peer");
    element
        .set_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY), Value::Enum(1))
        .expect("Collapsed");
    assert!(FrameworkElementAutomationPeer::from_element(&element).is_none());
    element
        .set_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY), Value::Enum(0))
        .expect("Visible");
    let again = FrameworkElementAutomationPeer::from_element(&element).expect("peer");
    assert!(!again.ptr_eq(&peer), "collapsing dropped the cached peer (UIElement_Partial.cpp:1515)");
}
