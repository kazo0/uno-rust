//! Automation peer tests (A11Y-01): peer creation through the `on_create_automation_peer` slot,
//! the peer cache, the peer tree walk from the window root, `*Core` dispatch and
//! `AutomationProperties` (D-04..D-06).
//!
//! Written from WinUI `FrameworkElementAutomationPeer_partial.cpp` (`GetChildrenCore` :241,
//! `ChildIsAcceptable` :810, `CreatePeerForElement` :792), `UIElement_Partial.cpp`
//! (`GetOrCreateAutomationPeer` :1477) and `AutomationPeer_Partial.cpp` first; the Uno
//! `Given_AutomationPropertiesDefaults` and `Given_AutomationProperties` cases are ported at the
//! end under their mapped names.

mod support;

use uno_base::Strong;
use uno_element::automation::automation_properties as ap;
use uno_element::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult,
    FrameworkElementAutomationPeer, window_root_children,
};
use uno_element::{Border, Button, ContentControl, DependencyObjectCollection, Panel, Popup};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_NAME, TYPE_FRAMEWORKELEMENTAUTOMATIONPEER, TYPE_PANEL,
};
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
    assert_eq!(
        top.len(),
        1,
        "the outer content peer; a popup in the live tree is not a window-root child \
         (ShouldSkipForAPPopupChildren)"
    );
    assert!(owner_of(&top[0]).ptr_eq(&outer));

    let children = AutomationPeer::get_children(&top[0]).expect("children");
    assert_eq!(children.len(), 2, "the inner element, then the open popup's peer");
    assert!(owner_of(&children[0]).ptr_eq(&inner));
    assert!(owner_of(&children[1]).ptr_eq(&popup));
    assert!(
        AutomationPeer::get_parent(&children[0]).is_some_and(|parent| parent.ptr_eq(&top[0])),
        "GetChildren records the UIA parent"
    );
    let popup_children = AutomationPeer::get_children(&children[1]).expect("popup children");
    assert_eq!(popup_children.len(), 1, "the popup's Child (Popup::GetChildrenCount)");
    assert!(owner_of(&popup_children[0]).ptr_eq(&popup_child));

    // The peers are the cached ones (PeerFromElement).
    let again = FrameworkElementAutomationPeer::from_element(&outer).expect("peer");
    assert!(again.ptr_eq(&top[0]));

    Popup::set_is_open(&popup, false).expect("IsOpen");
    let top = window_root_children(&root.content_root());
    let children = AutomationPeer::get_children(&top[0]).expect("children");
    assert_eq!(children.len(), 1, "a closed popup leaves the walk");
}

#[test]
fn create_peer_for_element_caches_the_peer() {
    let element = peer_panel();
    let first = FrameworkElementAutomationPeer::create_peer_for_element(&element).expect("peer");
    let second = FrameworkElementAutomationPeer::create_peer_for_element(&element).expect("peer");
    assert!(
        first.ptr_eq(&second),
        "a second create returns the cached peer"
    );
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
    assert_eq!(
        AutomationPeer::get_name(&peer),
        Ok("from override".to_owned())
    );
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(0));
    assert_eq!(
        AutomationPeer::get_localized_control_type(&peer),
        Ok("button".to_owned())
    );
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
    assert_eq!(
        AutomationPeer::get_name(&peer),
        Ok("content text".to_owned()),
        "plain text last"
    );

    let label = peer_panel();
    let label_peer = FrameworkElementAutomationPeer::from_element(&label).expect("label peer");
    ap::set_name(&label, "label name").expect("label Name");
    ap::set_labeled_by(&control, Some(&label)).expect("LabeledBy");
    assert!(
        AutomationPeer::get_labeled_by(&peer)
            .expect("labeled by")
            .is_some_and(|p| p.ptr_eq(&label_peer))
    );
    assert_eq!(
        AutomationPeer::get_name(&peer),
        Ok("label name".to_owned()),
        "LabeledBy before content"
    );

    ap::set_name(&control, "explicit").expect("Name");
    assert_eq!(
        AutomationPeer::get_name(&peer),
        Ok("explicit".to_owned()),
        "AutomationProperties.Name wins"
    );
}

#[test]
fn framework_element_peer_defaults() {
    let control = ContentControl::create();
    let peer = FrameworkElementAutomationPeer::create(&control);
    assert_eq!(
        AutomationPeer::get_automation_control_type(&peer),
        Ok(25),
        "Custom"
    );
    assert_eq!(
        AutomationPeer::get_localized_control_type(&peer),
        Ok("custom".to_owned())
    );
    assert_eq!(AutomationPeer::get_class_name(&peer), Ok(String::new()));
    assert_eq!(AutomationPeer::get_live_setting(&peer), Ok(0), "Off");
    assert_eq!(AutomationPeer::get_level(&peer), Ok(-1));
    assert_eq!(AutomationPeer::get_position_in_set(&peer), Ok(-1));
    assert_eq!(AutomationPeer::get_size_of_set(&peer), Ok(-1));
    assert_eq!(AutomationPeer::is_data_valid_for_form(&peer), Ok(true));
    assert_eq!(AutomationPeer::is_content_element(&peer), Ok(true));
    assert_eq!(AutomationPeer::is_control_element(&peer), Ok(true));
    assert_eq!(AutomationPeer::is_enabled(&peer), Ok(true));
    assert_eq!(
        AutomationPeer::is_offscreen(&peer),
        Ok(true),
        "not in a tree: empty bounds"
    );
    assert_eq!(AutomationPeer::has_keyboard_focus(&peer), Ok(false));

    // AutomationId falls back to the element's Name.
    control
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_NAME),
            Value::Str("NamedControl".into()),
        )
        .expect("Name");
    assert_eq!(
        AutomationPeer::get_automation_id(&peer),
        Ok("NamedControl".to_owned())
    );
    ap::set_automation_id(&control, "Explicit").expect("AutomationId");
    assert_eq!(
        AutomationPeer::get_automation_id(&peer),
        Ok("Explicit".to_owned())
    );

    // AccessibilityView drives IsContentElement/IsControlElement.
    ap::set_accessibility_view(&control, ap::ACCESSIBILITY_VIEW_CONTROL).expect("view");
    assert_eq!(AutomationPeer::is_content_element(&peer), Ok(false));
    assert_eq!(AutomationPeer::is_control_element(&peer), Ok(true));
    ap::set_accessibility_view(&control, ap::ACCESSIBILITY_VIEW_RAW).expect("view");
    assert_eq!(AutomationPeer::is_control_element(&peer), Ok(false));

    // AutomationProperties.AutomationControlType and LocalizedControlType override the Core.
    ap::set_automation_control_type(&control, 20).expect("control type");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(20));
    assert_eq!(
        AutomationPeer::get_localized_control_type(&peer),
        Ok("text".to_owned())
    );
    ap::set_localized_control_type(&control, "fancy").expect("localized");
    assert_eq!(
        AutomationPeer::get_localized_control_type(&peer),
        Ok("fancy".to_owned())
    );
}

#[test]
fn bounding_rectangle_and_offscreen_follow_the_live_tree() {
    let root = window();
    let border = Border::create();
    let element = peer_panel();
    support::set_f64(
        &element,
        uno_meta::tables::PROP_FRAMEWORKELEMENT_WIDTH,
        40.0,
    );
    support::set_f64(
        &element,
        uno_meta::tables::PROP_FRAMEWORKELEMENT_HEIGHT,
        20.0,
    );
    Border::set_child(&border, Some(&element)).expect("child");
    root.set_content(&border);
    root.layout().expect("layout");
    let peer = FrameworkElementAutomationPeer::from_element(&element).expect("peer");
    assert_eq!(AutomationPeer::is_offscreen(&peer), Ok(false));
    let bounds = AutomationPeer::get_bounding_rectangle(&peer).expect("bounds");
    assert_eq!((bounds.width, bounds.height), (40.0, 20.0));
    assert_eq!(
        (bounds.x, bounds.y),
        (130.0, 140.0),
        "centred in the 300x300 window"
    );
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
    let first_peer = AutomationPeer::navigate(&outer_peer, 3)
        .expect("first child")
        .expect("some");
    assert!(owner_of(&first_peer).ptr_eq(&first));
    let last_peer = AutomationPeer::navigate(&outer_peer, 4)
        .expect("last child")
        .expect("some");
    assert!(owner_of(&last_peer).ptr_eq(&second));
    let next = AutomationPeer::navigate(&first_peer, 1)
        .expect("next")
        .expect("some");
    assert!(next.ptr_eq(&last_peer));
    assert!(matches!(AutomationPeer::navigate(&last_peer, 1), Ok(None)));
    let previous = AutomationPeer::navigate(&last_peer, 2)
        .expect("previous")
        .expect("some");
    assert!(previous.ptr_eq(&first_peer));
    let parent = AutomationPeer::navigate(&first_peer, 0)
        .expect("parent")
        .expect("some");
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
    assert_eq!(
        AutomationPeer::get_name(&peer),
        Err(AutomationError::ElementNotAvailable)
    );
    assert!(matches!(
        AutomationPeer::get_children(&peer),
        Err(AutomationError::ElementNotAvailable)
    ));
    assert_eq!(
        AutomationPeer::get_automation_control_type(&peer),
        Err(AutomationError::ElementNotAvailable)
    );
    assert_eq!(
        AutomationPeer::is_offscreen(&peer),
        Err(AutomationError::ElementNotAvailable)
    );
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
fn creating_a_peer_can_request_it_again_and_the_first_cached_peer_wins() {
    thread_local! {
        static NESTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    static PANEL: ClassVTable = ClassVTable {
        on_create_automation_peer: Some(|element| {
            let peer = FrameworkElementAutomationPeer::create(element);
            if !NESTED.replace(true) {
                FrameworkElementAutomationPeer::from_element(element).expect("nested peer");
            } else {
                peer.with_render_state::<bool, _>(|nested| *nested = true);
            }
            Some(peer)
        }),
        ..PEER_PANEL_VTABLE
    };
    let element = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PANEL);
    let peer = FrameworkElementAutomationPeer::from_element(&element).expect("peer");
    assert_eq!(peer.render_state::<bool, _>(|nested| *nested), Some(true));
}

#[test]
fn releasing_a_collapsed_peer_can_request_another_peer() {
    struct AskOnDrop(Strong<DependencyObject>);
    impl Drop for AskOnDrop {
        fn drop(&mut self) {
            FrameworkElementAutomationPeer::from_element(&self.0).expect("other peer");
        }
    }

    let element = peer_panel();
    let other = peer_panel();
    let peer = FrameworkElementAutomationPeer::from_element(&element).expect("peer");
    peer.with_render_state::<Option<AskOnDrop>, _>(|slot| *slot = Some(AskOnDrop(other.clone())));
    let weak = peer.downgrade();
    drop(peer);
    support::set_enum(&element, uno_meta::tables::PROP_UIELEMENT_VISIBILITY, 1);
    assert!(FrameworkElementAutomationPeer::from_element(&element).is_none());
    assert!(weak.upgrade().is_none());
}

#[test]
fn collapsed_element_has_no_peer() {
    let element = peer_panel();
    let peer = FrameworkElementAutomationPeer::from_element(&element).expect("peer");
    element
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY),
            Value::Enum(1),
        )
        .expect("Collapsed");
    assert!(FrameworkElementAutomationPeer::from_element(&element).is_none());
    element
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY),
            Value::Enum(0),
        )
        .expect("Visible");
    let again = FrameworkElementAutomationPeer::from_element(&element).expect("peer");
    assert!(
        !again.ptr_eq(&peer),
        "collapsing dropped the cached peer (UIElement_Partial.cpp:1515)"
    );
}

// ---------------------------------------------------------------------------------------------
// Task 3: AutomationProperties accessors and the ported Uno tests.
// ---------------------------------------------------------------------------------------------

#[test]
fn automation_properties_round_trip() {
    let element = Border::create();
    ap::set_name(&element, "n").expect("Name");
    ap::set_help_text(&element, "h").expect("HelpText");
    ap::set_live_setting(&element, 2).expect("LiveSetting");
    ap::set_heading_level(&element, 3).expect("HeadingLevel");
    ap::set_landmark_type(&element, 3).expect("LandmarkType");
    ap::set_is_dialog(&element, true).expect("IsDialog");
    ap::set_is_data_valid_for_form(&element, false).expect("IsDataValidForForm");
    ap::set_level(&element, 4).expect("Level");
    ap::set_culture(&element, 1033).expect("Culture");
    assert_eq!(ap::get_name(&element), "n");
    assert_eq!(ap::get_help_text(&element), "h");
    assert_eq!(ap::get_live_setting(&element), 2);
    assert_eq!(ap::get_heading_level(&element), 3);
    assert_eq!(ap::get_landmark_type(&element), 3);
    assert!(ap::get_is_dialog(&element));
    assert!(!ap::get_is_data_valid_for_form(&element));
    assert_eq!(ap::get_level(&element), 4);
    assert_eq!(ap::get_culture(&element), 1033);
    assert_eq!(
        ap::get_accessibility_view(&element),
        ap::ACCESSIBILITY_VIEW_CONTENT,
        "default Content"
    );

    // The relation collections are created once and reach the peer as peers.
    let described = ap::get_described_by(&element);
    assert!(
        ap::get_described_by(&element).ptr_eq(&described),
        "created on first use, then kept"
    );
    let target = peer_panel();
    DependencyObjectCollection::append(&described, Value::Object(target.clone())).expect("append");
    let controlled = ap::get_controlled_peers(&element);
    DependencyObjectCollection::append(&controlled, Value::Object(target.clone())).expect("append");
    assert!(
        target.parent().is_none(),
        "relation collections never reparent their items"
    );
    let peer = FrameworkElementAutomationPeer::create(&element);
    let target_peer = FrameworkElementAutomationPeer::from_element(&target).expect("target peer");
    let described_peers = AutomationPeer::get_described_by_core(&peer).expect("described by");
    assert_eq!(described_peers.len(), 1);
    assert!(described_peers[0].ptr_eq(&target_peer));
    let controlled_peers = AutomationPeer::get_controlled_peers(&peer).expect("controlled");
    assert_eq!(controlled_peers.len(), 1);
    assert!(controlled_peers[0].ptr_eq(&target_peer));
    assert!(
        AutomationPeer::get_flows_to_core(&peer)
            .expect("flows to")
            .is_empty()
    );
    assert!(
        ap::get_controlled_peers(&element).ptr_eq(&controlled),
        "ControlledPeers is kept"
    );
    assert!(ap::get_annotations(&element).is_none());
    assert!(
        AutomationPeer::get_annotations(&peer)
            .expect("annotations")
            .is_empty()
    );
}

// Ported from uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AutomationPropertiesDefaults.cs

#[test]
fn when_properties_are_unset_then_win_ui_defaults_are_returned() {
    let button = Button::create();
    assert_eq!(ap::get_name(&button), "");
    assert_eq!(ap::get_level(&button), -1);
    assert_eq!(ap::get_position_in_set(&button), -1);
    assert_eq!(ap::get_size_of_set(&button), -1);
}

#[test]
fn when_string_properties_are_unset_then_empty_string_is_returned() {
    let button = Button::create();
    assert_eq!(ap::get_accelerator_key(&button), "", "AcceleratorKey");
    assert_eq!(ap::get_access_key(&button), "", "AccessKey");
    assert_eq!(ap::get_automation_id(&button), "", "AutomationId");
    assert_eq!(ap::get_full_description(&button), "", "FullDescription");
    assert_eq!(ap::get_help_text(&button), "", "HelpText");
    assert_eq!(ap::get_item_status(&button), "", "ItemStatus");
    assert_eq!(ap::get_item_type(&button), "", "ItemType");
    assert_eq!(
        ap::get_localized_control_type(&button),
        "",
        "LocalizedControlType"
    );
    assert_eq!(
        ap::get_localized_landmark_type(&button),
        "",
        "LocalizedLandmarkType"
    );
}

#[test]
fn when_string_properties_are_cleared_then_empty_string_is_returned() {
    use uno_meta::tables::{
        PROP_AUTOMATIONPROPERTIES_ACCELERATORKEY, PROP_AUTOMATIONPROPERTIES_ACCESSKEY,
        PROP_AUTOMATIONPROPERTIES_FULLDESCRIPTION, PROP_AUTOMATIONPROPERTIES_HELPTEXT,
        PROP_AUTOMATIONPROPERTIES_ITEMSTATUS, PROP_AUTOMATIONPROPERTIES_ITEMTYPE,
        PROP_AUTOMATIONPROPERTIES_LOCALIZEDCONTROLTYPE,
        PROP_AUTOMATIONPROPERTIES_LOCALIZEDLANDMARKTYPE,
    };
    let button = Button::create();
    for property in [
        PROP_AUTOMATIONPROPERTIES_ACCELERATORKEY,
        PROP_AUTOMATIONPROPERTIES_ACCESSKEY,
        PROP_AUTOMATIONPROPERTIES_FULLDESCRIPTION,
        PROP_AUTOMATIONPROPERTIES_HELPTEXT,
        PROP_AUTOMATIONPROPERTIES_ITEMSTATUS,
        PROP_AUTOMATIONPROPERTIES_ITEMTYPE,
        PROP_AUTOMATIONPROPERTIES_LOCALIZEDCONTROLTYPE,
        PROP_AUTOMATIONPROPERTIES_LOCALIZEDLANDMARKTYPE,
    ] {
        button
            .set_value(PropertyIndex(property), Value::Str("value".into()))
            .expect("set");
        button.clear_value(PropertyIndex(property)).expect("clear");
    }
    assert_eq!(ap::get_accelerator_key(&button), "", "AcceleratorKey");
    assert_eq!(ap::get_access_key(&button), "", "AccessKey");
    assert_eq!(ap::get_full_description(&button), "", "FullDescription");
    assert_eq!(ap::get_help_text(&button), "", "HelpText");
    assert_eq!(ap::get_item_status(&button), "", "ItemStatus");
    assert_eq!(ap::get_item_type(&button), "", "ItemType");
    assert_eq!(
        ap::get_localized_control_type(&button),
        "",
        "LocalizedControlType"
    );
    assert_eq!(
        ap::get_localized_landmark_type(&button),
        "",
        "LocalizedLandmarkType"
    );
}

// Ported from uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_AutomationProperties.cs

#[test]
fn when_relation_collection_outlives_owner_owner_is_collectible() {
    let described_by = DependencyObjectCollection::create();
    let owner = Border::create();
    owner
        .set_value_internal(
            PropertyIndex(uno_meta::tables::PROP_AUTOMATIONPROPERTIES_DESCRIBEDBY),
            Value::Object(described_by.clone()),
        )
        .expect("DescribedBy");
    let weak = owner.downgrade();
    drop(owner);
    assert!(
        weak.upgrade().is_none(),
        "the relation collection must not retain its owner"
    );
    assert_eq!(DependencyObjectCollection::size(&described_by), 0);
}

// ---------------------------------------------------------------------------------------------
// 07-15 Task 1: pattern dispatch (UIAPatternProvider.cpp). A test peer implements Invoke and
// Scroll; its GetPatternCore returns itself for every pattern, so GetPattern's interface check
// is what keeps the unimplemented ones null.
// ---------------------------------------------------------------------------------------------

mod pattern_peer {
    use std::cell::Cell;

    use uno_base::Strong;
    use uno_element::automation::uia_pattern_provider::{
        InvokeProviderFns, PatternProviders, ScrollProviderFns,
    };
    use uno_element::automation::{AutomationPeerOverrides, AutomationResult};
    use uno_props::DependencyObject;

    thread_local! {
        pub static INVOKED: Cell<u32> = const { Cell::new(0) };
        pub static SCROLLED: Cell<(f64, f64)> = const { Cell::new((0.0, 0.0)) };
    }

    type Peer = Strong<DependencyObject>;

    fn invoke(_: &Peer) -> AutomationResult<()> {
        INVOKED.with(|n| n.set(n.get() + 1));
        Ok(())
    }

    fn yes(_: &Peer) -> AutomationResult<bool> {
        Ok(true)
    }

    fn zero(_: &Peer) -> AutomationResult<f64> {
        Ok(0.0)
    }

    fn scroll(_: &Peer, _: i64, _: i64) -> AutomationResult<()> {
        Ok(())
    }

    fn set_scroll_percent(_: &Peer, h: f64, v: f64) -> AutomationResult<()> {
        SCROLLED.with(|s| s.set((h, v)));
        Ok(())
    }

    static INVOKE: InvokeProviderFns = InvokeProviderFns { invoke };
    static SCROLL: ScrollProviderFns = ScrollProviderFns {
        horizontally_scrollable: yes,
        horizontal_scroll_percent: zero,
        horizontal_view_size: zero,
        scroll,
        set_scroll_percent,
        vertically_scrollable: yes,
        vertical_scroll_percent: zero,
        vertical_view_size: zero,
    };
    static PATTERNS: PatternProviders = PatternProviders {
        invoke: Some(&INVOKE),
        scroll: Some(&SCROLL),
        ..PatternProviders::NONE
    };

    fn get_pattern_core(peer: &Peer, _: i64) -> AutomationResult<Option<Peer>> {
        Ok(Some(peer.clone()))
    }

    pub static OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
        get_pattern_core: Some(get_pattern_core),
        patterns: Some(&PATTERNS),
        ..AutomationPeerOverrides::NONE
    };
}

static PATTERN_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(uno_meta::tables::TYPE_AUTOMATIONPEER),
    base: Some(AutomationPeer::class_vtable()),
    overrides: Some(&pattern_peer::OVERRIDES),
    ..ClassVTable::EMPTY
};

static PATTERN_FE_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENTAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&pattern_peer::OVERRIDES),
    ..ClassVTable::EMPTY
};

#[test]
fn tracer_get_pattern_finds_invoke_and_dispatch_calls_it() {
    use uno_element::automation::uia_pattern_provider::{self as uia, invoke};
    let peer = AutomationPeer::create_with_vtable(&PATTERN_PEER_VTABLE);
    let provider = AutomationPeer::get_pattern(&peer, uia::PATTERN_INVOKE)
        .expect("GetPattern")
        .expect("the peer implements Invoke");
    assert!(
        provider.ptr_eq(&peer),
        "GetPatternCore returned the peer itself"
    );
    invoke::invoke(&provider).expect("Invoke");
    assert_eq!(pattern_peer::INVOKED.with(std::cell::Cell::get), 1);

    for unimplemented in [
        uia::PATTERN_GRID,
        uia::PATTERN_TOGGLE,
        uia::PATTERN_SELECTION,
        uia::PATTERN_VALUE,
        uia::PATTERN_EXPAND_COLLAPSE,
        uia::PATTERN_RANGE_VALUE,
        uia::PATTERN_WINDOW,
        uia::PATTERN_TEXT,
    ] {
        assert!(
            matches!(AutomationPeer::get_pattern(&peer, unimplemented), Ok(None)),
            "pattern {unimplemented}: no provider table, no provider"
        );
    }
    assert!(matches!(
        uia::toggle::toggle(&peer),
        Err(AutomationError::NotSupported)
    ));
}

#[test]
fn pattern_dispatch_checks_owner_enabled_and_arguments() {
    use uno_element::automation::uia_pattern_provider::{invoke, scroll};
    let element = ContentControl::create();
    let peer =
        FrameworkElementAutomationPeer::create_with_vtable(&element, &PATTERN_FE_PEER_VTABLE);

    scroll::set_scroll_percent(&peer, 25.0, 50.0).expect("SetScrollPercent");
    assert_eq!(
        pattern_peer::SCROLLED.with(std::cell::Cell::get),
        (25.0, 50.0)
    );
    assert_eq!(
        scroll::set_scroll_percent(&peer, f64::NAN, 0.0),
        Err(AutomationError::InvalidArgument)
    );
    assert_eq!(
        scroll::scroll(&peer, 5, 0),
        Err(AutomationError::InvalidArgument)
    );
    assert_eq!(scroll::scroll(&peer, 4, 2), Ok(()));

    element
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_CONTROL_ISENABLED),
            Value::Bool(false),
        )
        .expect("IsEnabled");
    assert_eq!(
        invoke::invoke(&peer),
        Err(AutomationError::ElementNotEnabled)
    );
    assert_eq!(
        scroll::horizontally_scrollable(&peer),
        Ok(true),
        "getters still answer"
    );

    drop(element);
    assert_eq!(
        invoke::invoke(&peer),
        Err(AutomationError::ElementNotAvailable)
    );
    assert_eq!(
        scroll::vertical_view_size(&peer),
        Err(AutomationError::ElementNotAvailable)
    );
}

// ---------------------------------------------------------------------------------------------
// 07-15 Task 2: the event sink, ListenerExists and the raising hooks (AutomationPeer_Partial.cpp
// :765-905). `ctx` selects the sink's mode: `LISTEN_ALL` answers every ListenerExists with true,
// `LISTEN_NONE` with false.
// ---------------------------------------------------------------------------------------------

mod recording_sink {
    use std::cell::RefCell;

    use uno_base::Strong;
    use uno_element::automation::AutomationPeer;
    use uno_element::automation::automation_event_sink::{
        AutomationEventSinkFns, AutomationPropertyId,
    };
    use uno_props::{DependencyObject, Value};

    pub const LISTEN_ALL: usize = 0;
    pub const LISTEN_NONE: usize = 1;
    /// An event that, when delivered, makes the sink raise `REENTRANT_FOLLOW_UP` on the same peer.
    pub const REENTRANT_TRIGGER: i64 = 0;
    pub const REENTRANT_FOLLOW_UP: i64 = 1;

    /// A peer compared by identity.
    #[derive(Clone)]
    pub struct P(pub Strong<DependencyObject>);

    impl PartialEq for P {
        fn eq(&self, other: &Self) -> bool {
            self.0.ptr_eq(&other.0)
        }
    }

    impl std::fmt::Debug for P {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "peer {:p}", &*self.0)
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    pub enum Record {
        Event(P, i64),
        Property(P, AutomationPropertyId, Value, Value),
        Structure(P, i64, Option<P>),
        Invalidated(P),
    }

    thread_local! {
        pub static RECORDS: RefCell<Vec<Record>> = const { RefCell::new(Vec::new()) };
    }

    pub fn take() -> Vec<Record> {
        RECORDS.with(|r| std::mem::take(&mut *r.borrow_mut()))
    }

    fn push(record: Record) {
        RECORDS.with(|r| r.borrow_mut().push(record));
    }

    fn listener_exists(ctx: usize, _: i64) -> bool {
        ctx == LISTEN_ALL
    }

    fn on_event(_: usize, peer: &Strong<DependencyObject>, event: i64) {
        push(Record::Event(P(peer.clone()), event));
        if event == REENTRANT_TRIGGER {
            AutomationPeer::raise_automation_event(peer, REENTRANT_FOLLOW_UP);
        }
    }

    fn on_property_changed(
        _: usize,
        peer: &Strong<DependencyObject>,
        property: AutomationPropertyId,
        old: &Value,
        new: &Value,
    ) {
        push(Record::Property(
            P(peer.clone()),
            property,
            old.clone(),
            new.clone(),
        ));
    }

    fn on_structure_changed(
        _: usize,
        peer: &Strong<DependencyObject>,
        change: i64,
        child: Option<&Strong<DependencyObject>>,
    ) {
        push(Record::Structure(
            P(peer.clone()),
            change,
            child.cloned().map(P),
        ));
    }

    fn on_invalidate_peer(_: usize, peer: &Strong<DependencyObject>) {
        push(Record::Invalidated(P(peer.clone())));
    }

    pub static SINK: AutomationEventSinkFns = AutomationEventSinkFns {
        listener_exists,
        on_event,
        on_property_changed,
        on_structure_changed,
        on_invalidate_peer,
    };
}

#[test]
fn no_sink_means_no_listener_and_raising_is_a_no_op() {
    let peer = AutomationPeer::create_with_vtable(AutomationPeer::class_vtable());
    assert!(!AutomationPeer::listener_exists(5));
    AutomationPeer::raise_automation_event(&peer, 5);
    AutomationPeer::raise_property_changed_event(&peer, 12, &Value::Null, &Value::Null);
    assert_eq!(
        AutomationPeer::raise_structure_changed_event(&peer, 0, None),
        Ok(())
    );
    assert!(recording_sink::take().is_empty());
}

#[test]
fn raised_events_reach_a_listening_sink() {
    use recording_sink::{P, Record};
    use uno_element::automation::automation_event_sink::{self as sink, automation_property};
    let peer = AutomationPeer::create_with_vtable(AutomationPeer::class_vtable());
    let child = AutomationPeer::create_with_vtable(AutomationPeer::class_vtable());
    let id =
        sink::register_automation_event_sink(&recording_sink::SINK, recording_sink::LISTEN_ALL);
    assert!(AutomationPeer::listener_exists(
        sink::EVENT_INVOKE_PATTERN_ON_INVOKED
    ));

    AutomationPeer::raise_automation_event(&peer, sink::EVENT_INVOKE_PATTERN_ON_INVOKED);
    AutomationPeer::raise_property_changed_event(
        &peer,
        automation_property::IS_ENABLED,
        &Value::Bool(false),
        &Value::Bool(true),
    );
    AutomationPeer::raise_structure_changed_event(
        &peer,
        sink::STRUCTURE_CHILD_REMOVED,
        Some(&child),
    )
    .expect("ChildRemoved with a child");
    AutomationPeer::invalidate_peer(&peer);
    assert_eq!(
        recording_sink::take(),
        vec![
            Record::Event(P(peer.clone()), sink::EVENT_INVOKE_PATTERN_ON_INVOKED),
            Record::Property(
                P(peer.clone()),
                automation_property::IS_ENABLED,
                Value::Bool(false),
                Value::Bool(true)
            ),
            Record::Structure(
                P(peer.clone()),
                sink::STRUCTURE_CHILD_REMOVED,
                Some(P(child.clone()))
            ),
            Record::Invalidated(P(peer.clone())),
        ]
    );

    assert_eq!(
        AutomationPeer::raise_structure_changed_event(&peer, 9, None),
        Err(AutomationError::Failed),
        "unknown change type"
    );

    sink::unregister_automation_event_sink(id);
    AutomationPeer::raise_automation_event(&peer, sink::EVENT_INVOKE_PATTERN_ON_INVOKED);
    assert!(
        recording_sink::take().is_empty(),
        "an unregistered sink hears nothing"
    );
    assert!(!AutomationPeer::listener_exists(
        sink::EVENT_INVOKE_PATTERN_ON_INVOKED
    ));
}

#[test]
fn a_sink_that_does_not_listen_gets_nothing() {
    use uno_element::automation::automation_event_sink as sink;
    let peer = AutomationPeer::create_with_vtable(AutomationPeer::class_vtable());
    let id =
        sink::register_automation_event_sink(&recording_sink::SINK, recording_sink::LISTEN_NONE);
    assert!(!AutomationPeer::listener_exists(
        sink::EVENT_PROPERTY_CHANGED
    ));
    AutomationPeer::raise_automation_event(&peer, 5);
    AutomationPeer::raise_property_changed_event(&peer, 12, &Value::Null, &Value::Null);
    AutomationPeer::raise_structure_changed_event(&peer, sink::STRUCTURE_CHILD_ADDED, None)
        .expect("ChildAdded");
    assert!(recording_sink::take().is_empty());
    sink::unregister_automation_event_sink(id);
}

#[test]
fn notification_listener_tracks_both_registries_and_preserves_custom_arguments() {
    use recording_sink::{P, Record};
    use uno_element::automation::automation_event_sink as sink;

    let peer = AutomationPeer::create_with_vtable(AutomationPeer::class_vtable());
    let id = sink::register_automation_event_sink(&recording_sink::SINK, recording_sink::LISTEN_ALL);
    assert!(AutomationPeer::listener_exists(30));
    AutomationPeer::raise_notification_event(&peer, 1, 2, "text", "activity");
    assert_eq!(recording_sink::take(), vec![Record::Event(P(peer.clone()), 30)]);

    thread_local! {
        static RECEIVED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    let receiver = sink::register_notification_receiver(|ctx, sender, message| {
        assert_eq!(ctx, std::ptr::from_ref(&**sender).addr());
        assert_eq!((message.kind, message.processing), (1, 2));
        assert_eq!((message.text, message.activity_id), ("text", "activity"));
        RECEIVED.set(true);
    }, std::ptr::from_ref(&*peer).addr());
    assert_ne!(id, receiver);
    sink::unregister_automation_event_sink(id);
    assert!(AutomationPeer::listener_exists(30));
    assert!(!AutomationPeer::listener_exists(sink::EVENT_PROPERTY_CHANGED));
    AutomationPeer::raise_notification_event(&peer, 1, 2, "text", "activity");
    assert!(RECEIVED.take());
    sink::unregister_automation_event_sink(receiver);
    assert!(!AutomationPeer::listener_exists(30));
    AutomationPeer::raise_notification_event(&peer, 1, 2, "text", "activity");
    assert!(!RECEIVED.get());
    assert!(recording_sink::take().is_empty());
}

#[test]
fn notification_receivers_can_change_registration_and_raise_inside_delivery() {
    use std::cell::{Cell, RefCell};
    use uno_element::automation::automation_event_sink as sink;
    use uno_element::layout_controls::InfoBarAutomationPeer;

    thread_local! {
        static CALLS: RefCell<Vec<(usize, String)>> = const { RefCell::new(Vec::new()) };
        static OTHER: Cell<Option<sink::SinkId>> = const { Cell::new(None) };
    }
    fn receive(ctx: usize, peer: &Strong<DependencyObject>, message: &sink::Notification) {
        CALLS.with_borrow_mut(|calls| calls.push((ctx, message.text.to_owned())));
        if ctx == 1 && message.text == "first" {
            sink::unregister_automation_event_sink(OTHER.take().unwrap());
            OTHER.set(Some(sink::register_notification_receiver(receive, 3)));
            InfoBarAutomationPeer::raise_opened_event(peer, 0, "");
        }
    }
    let peer = InfoBarAutomationPeer::create(&uno_element::layout_controls::InfoBar::create());
    let first = sink::register_notification_receiver(receive, 1);
    OTHER.set(Some(sink::register_notification_receiver(receive, 2)));
    InfoBarAutomationPeer::raise_opened_event(&peer, 0, "first");
    InfoBarAutomationPeer::raise_opened_event(&peer, 0, "second");
    assert_eq!(CALLS.take(), vec![
        (1, "first".into()), (1, "".into()), (3, "".into()), (2, "first".into()),
        (1, "second".into()), (3, "second".into()),
    ]);
    sink::unregister_automation_event_sink(first);
    sink::unregister_automation_event_sink(OTHER.take().unwrap());
    assert!(!AutomationPeer::listener_exists(30));
}

#[test]
fn runaway_notification_receiver_stops_and_can_receive_again() {
    use std::cell::Cell;
    use uno_element::automation::automation_event_sink as sink;
    use uno_element::layout_controls::InfoBarAutomationPeer;
    use uno_props::handler_nesting::{self, HARD_LEVELS, MAX_NESTED_HANDLERS};

    thread_local! {
        static CALLS: Cell<usize> = const { Cell::new(0) };
    }
    let peer = InfoBarAutomationPeer::create(&uno_element::layout_controls::InfoBar::create());
    let id = sink::register_notification_receiver(|_, peer, message| {
        CALLS.set(CALLS.get() + 1);
        // Bound the test independently even if the nesting guard regresses.
        if message.text == "repeat" && CALLS.get() <= MAX_NESTED_HANDLERS + HARD_LEVELS {
            InfoBarAutomationPeer::raise_opened_event(peer, 0, "repeat");
        }
    }, 0);
    let before = handler_nesting::stops();
    InfoBarAutomationPeer::raise_opened_event(&peer, 0, "repeat");
    assert_eq!(handler_nesting::stops(), before + 1);
    let calls = CALLS.get();
    assert!((2..=MAX_NESTED_HANDLERS + HARD_LEVELS).contains(&calls));
    InfoBarAutomationPeer::raise_opened_event(&peer, 0, "after");
    assert_eq!(CALLS.get(), calls + 1);
    sink::unregister_automation_event_sink(id);
}

#[test]
fn a_sink_may_raise_from_inside_a_delivery() {
    use recording_sink::{P, REENTRANT_FOLLOW_UP, REENTRANT_TRIGGER, Record};
    use uno_element::automation::automation_event_sink as sink;
    let peer = AutomationPeer::create_with_vtable(AutomationPeer::class_vtable());
    let id =
        sink::register_automation_event_sink(&recording_sink::SINK, recording_sink::LISTEN_ALL);
    AutomationPeer::raise_automation_event(&peer, REENTRANT_TRIGGER);
    assert_eq!(
        recording_sink::take(),
        vec![
            Record::Event(P(peer.clone()), REENTRANT_TRIGGER),
            Record::Event(P(peer.clone()), REENTRANT_FOLLOW_UP),
        ]
    );
    sink::unregister_automation_event_sink(id);
}

// ---------------------------------------------------------------------------------------------
// 07-15 Task 3: ButtonBaseAutomationPeer and the ported automation rows.
// ---------------------------------------------------------------------------------------------

#[test]
fn button_base_peer_names_itself_from_string_content() {
    use uno_element::automation::ButtonBaseAutomationPeer;
    let button = Button::create();
    ContentControl::set_content(&button, Value::Str("Help Center".into())).expect("content");
    let peer = FrameworkElementAutomationPeer::create_with_vtable(
        &button,
        ButtonBaseAutomationPeer::class_vtable(),
    );
    assert_eq!(
        AutomationPeer::get_name(&peer),
        Ok("Help Center".to_owned())
    );
    assert_eq!(
        AutomationPeer::get_automation_control_type(&peer),
        Ok(25),
        "Custom, as WinUI's base"
    );

    ap::set_name(&button, "Refresh").expect("Name");
    assert_eq!(
        AutomationPeer::get_name(&peer),
        Ok("Refresh".to_owned()),
        "AutomationProperties.Name first"
    );

    ap::set_name(&button, "").expect("Name");
    ContentControl::set_content(&button, Value::Object(Border::create())).expect("content");
    assert_eq!(
        AutomationPeer::get_name(&peer),
        Ok(String::new()),
        "element content has no name"
    );
    assert!(
        uno_element::automation::vtables()
            .iter()
            .any(|v| std::ptr::eq(*v, ButtonBaseAutomationPeer::class_vtable())),
        "registered in the automation family"
    );
}

// Ported from uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AutomationPeer.cs
// `TestAutomationPeer` is a bare `AutomationPeer` subclass; WinUI's null collections are empty.

fn test_automation_peer() -> Strong<DependencyObject> {
    AutomationPeer::create_with_vtable(AutomationPeer::class_vtable())
}

#[test]
fn when_automation_peer_default_get_heading_level() {
    assert_eq!(
        AutomationPeer::get_heading_level(&test_automation_peer()),
        Ok(0),
        "None"
    );
}

#[test]
fn when_automation_peer_default_is_dialog() {
    assert_eq!(
        AutomationPeer::is_dialog(&test_automation_peer()),
        Ok(false)
    );
}

#[test]
fn when_automation_peer_default_get_pattern() {
    use uno_element::automation::uia_pattern_provider::PATTERN_DRAG;
    assert!(matches!(
        AutomationPeer::get_pattern(&test_automation_peer(), PATTERN_DRAG),
        Ok(None)
    ));
}

#[test]
fn when_automation_peer_default_get_accelerator_key() {
    assert_eq!(
        AutomationPeer::get_accelerator_key(&test_automation_peer()),
        Ok(String::new())
    );
}

#[test]
fn when_automation_peer_default_get_access_key() {
    assert_eq!(
        AutomationPeer::get_access_key(&test_automation_peer()),
        Ok(String::new())
    );
}

#[test]
fn when_automation_peer_default_get_automation_control_type() {
    assert_eq!(
        AutomationPeer::get_automation_control_type(&test_automation_peer()),
        Ok(25),
        "Custom"
    );
}

#[test]
fn when_automation_peer_default_get_automation_id() {
    assert_eq!(
        AutomationPeer::get_automation_id(&test_automation_peer()),
        Ok(String::new())
    );
}

#[test]
fn when_automation_peer_default_get_bounding_rectangle() {
    assert_eq!(
        AutomationPeer::get_bounding_rectangle(&test_automation_peer()),
        Ok(uno_types::Rect::default())
    );
}

#[test]
fn when_automation_peer_default_get_children() {
    assert!(
        AutomationPeer::get_children(&test_automation_peer())
            .expect("children")
            .is_empty()
    );
}

#[test]
fn when_automation_peer_default_get_class_name() {
    assert_eq!(
        AutomationPeer::get_class_name(&test_automation_peer()),
        Ok(String::new())
    );
}

#[test]
fn when_automation_peer_default_get_clickable_point() {
    assert_eq!(
        AutomationPeer::get_clickable_point(&test_automation_peer()),
        Ok(uno_types::Point::default())
    );
}

#[test]
fn when_automation_peer_default_get_help_text() {
    assert_eq!(
        AutomationPeer::get_help_text(&test_automation_peer()),
        Ok(String::new())
    );
}

#[test]
fn when_automation_peer_default_get_item_status() {
    assert_eq!(
        AutomationPeer::get_item_status(&test_automation_peer()),
        Ok(String::new())
    );
}

#[test]
fn when_automation_peer_default_get_item_type() {
    assert_eq!(
        AutomationPeer::get_item_type(&test_automation_peer()),
        Ok(String::new())
    );
}

#[test]
fn when_automation_peer_default_get_labeled_by() {
    assert!(matches!(
        AutomationPeer::get_labeled_by(&test_automation_peer()),
        Ok(None)
    ));
}

#[test]
fn when_automation_peer_default_get_localized_control_type() {
    assert_eq!(
        AutomationPeer::get_localized_control_type(&test_automation_peer()),
        Ok("custom".to_owned())
    );
}

#[test]
fn when_automation_peer_default_get_name() {
    assert_eq!(
        AutomationPeer::get_name(&test_automation_peer()),
        Ok(String::new())
    );
}

#[test]
fn when_automation_peer_default_get_orientation() {
    assert_eq!(
        AutomationPeer::get_orientation(&test_automation_peer()),
        Ok(0),
        "None"
    );
}

#[test]
fn when_automation_peer_default_has_keyboard_focus() {
    assert_eq!(
        AutomationPeer::has_keyboard_focus(&test_automation_peer()),
        Ok(false)
    );
}

#[test]
fn when_automation_peer_default_is_content_element() {
    assert_eq!(
        AutomationPeer::is_content_element(&test_automation_peer()),
        Ok(false)
    );
}

#[test]
fn when_automation_peer_default_is_control_element() {
    assert_eq!(
        AutomationPeer::is_control_element(&test_automation_peer()),
        Ok(false)
    );
}

#[test]
fn when_automation_peer_default_is_enabled() {
    assert_eq!(
        AutomationPeer::is_enabled(&test_automation_peer()),
        Ok(true)
    );
}

#[test]
fn when_automation_peer_default_is_keyboard_focusable() {
    assert_eq!(
        AutomationPeer::is_keyboard_focusable(&test_automation_peer()),
        Ok(false)
    );
}

#[test]
fn when_automation_peer_default_is_offscreen() {
    assert_eq!(
        AutomationPeer::is_offscreen(&test_automation_peer()),
        Ok(false)
    );
}

#[test]
fn when_automation_peer_default_is_password() {
    assert_eq!(
        AutomationPeer::is_password(&test_automation_peer()),
        Ok(false)
    );
}

#[test]
fn when_automation_peer_default_is_required_for_form() {
    assert_eq!(
        AutomationPeer::is_required_for_form(&test_automation_peer()),
        Ok(false)
    );
}

#[test]
fn when_automation_peer_default_set_focus() {
    assert_eq!(
        AutomationPeer::set_focus(&test_automation_peer()),
        Ok(()),
        "does not fail"
    );
}

#[test]
fn when_automation_peer_default_get_peer_from_point() {
    let peer = test_automation_peer();
    let result = AutomationPeer::get_peer_from_point(&peer, uno_types::Point::default())
        .expect("GetPeerFromPoint")
        .expect("some");
    assert!(result.ptr_eq(&peer));
}

#[test]
fn when_automation_peer_default_get_live_setting() {
    assert_eq!(
        AutomationPeer::get_live_setting(&test_automation_peer()),
        Ok(0),
        "Off"
    );
}

#[test]
fn when_automation_peer_default_navigate() {
    // `default(AutomationNavigationDirection)` is Parent.
    assert!(matches!(
        AutomationPeer::navigate(&test_automation_peer(), 0),
        Ok(None)
    ));
}

#[test]
fn when_automation_peer_default_get_element_from_point() {
    let peer = test_automation_peer();
    let result = AutomationPeer::get_element_from_point(&peer, uno_types::Point::default())
        .expect("GetElementFromPoint")
        .expect("some");
    assert!(result.ptr_eq(&peer));
}

#[test]
fn when_automation_peer_default_get_focused_element() {
    let peer = test_automation_peer();
    let result = AutomationPeer::get_focused_element(&peer)
        .expect("GetFocusedElement")
        .expect("some");
    assert!(result.ptr_eq(&peer));
}

#[test]
fn when_automation_peer_default_show_context_menu() {
    assert_eq!(
        AutomationPeer::show_context_menu(&test_automation_peer()),
        Ok(()),
        "does not fail"
    );
}

#[test]
fn when_automation_peer_default_get_controlled_peers() {
    assert!(
        AutomationPeer::get_controlled_peers(&test_automation_peer())
            .expect("peers")
            .is_empty()
    );
}

#[test]
fn when_automation_peer_default_get_annotations() {
    assert!(
        AutomationPeer::get_annotations(&test_automation_peer())
            .expect("annotations")
            .is_empty()
    );
}

#[test]
fn when_automation_peer_default_get_position_in_set() {
    assert_eq!(
        AutomationPeer::get_position_in_set(&test_automation_peer()),
        Ok(-1)
    );
}

#[test]
fn when_automation_peer_default_get_size_of_set() {
    assert_eq!(
        AutomationPeer::get_size_of_set(&test_automation_peer()),
        Ok(-1)
    );
}

#[test]
fn when_automation_peer_default_get_level() {
    assert_eq!(AutomationPeer::get_level(&test_automation_peer()), Ok(-1));
}

#[test]
fn when_automation_peer_default_get_landmark_type() {
    assert_eq!(
        AutomationPeer::get_landmark_type(&test_automation_peer()),
        Ok(0),
        "None"
    );
}

#[test]
fn when_automation_peer_default_get_localized_landmark_type() {
    assert_eq!(
        AutomationPeer::get_localized_landmark_type(&test_automation_peer()),
        Ok(String::new())
    );
}

#[test]
fn when_automation_peer_default_is_peripheral() {
    assert_eq!(
        AutomationPeer::is_peripheral(&test_automation_peer()),
        Ok(false)
    );
}

#[test]
fn when_automation_peer_default_is_data_valid_for_form() {
    assert_eq!(
        AutomationPeer::is_data_valid_for_form(&test_automation_peer()),
        Ok(true)
    );
}

#[test]
fn when_automation_peer_default_get_full_description() {
    assert_eq!(
        AutomationPeer::get_full_description(&test_automation_peer()),
        Ok(String::new())
    );
}

/// Places `element` like the upstream Button: `Width`/`Height`, left/top aligned, `Margin`.
fn place_at(element: &DependencyObject, left: f64, top: f64, width: f64, height: f64) {
    use uno_meta::tables::{
        PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
        PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
        PROP_FRAMEWORKELEMENT_WIDTH,
    };
    support::set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_thickness(
        element,
        PROP_FRAMEWORKELEMENT_MARGIN,
        uno_types::Thickness {
            left,
            top,
            right: 0.0,
            bottom: 0.0,
        },
    );
}

#[test]
fn when_framework_element_automation_peer_get_clickable_point() {
    // The upstream Button is a plain element here: the row tests the FrameworkElement peer.
    let root = window();
    let grid = Border::create();
    support::set_f64(&grid, uno_meta::tables::PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&grid, uno_meta::tables::PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let button = peer_panel();
    place_at(&button, 40.0, 30.0, 120.0, 40.0);
    Border::set_child(&grid, Some(&button)).expect("child");
    root.set_content(&grid);
    root.layout().expect("layout");

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&button).expect("peer");
    let bounds = AutomationPeer::get_bounding_rectangle(&peer).expect("bounds");
    let point = AutomationPeer::get_clickable_point(&peer).expect("point");
    assert_eq!((bounds.width, bounds.height), (120.0, 40.0));
    assert!((bounds.x + bounds.width / 2.0 - point.x).abs() <= 0.5);
    assert!((bounds.y + bounds.height / 2.0 - point.y).abs() <= 0.5);
}

#[test]
fn when_popup_content_in_window_is_offscreen() {
    let root = window();
    let host = peer_panel();
    let target = peer_panel();
    place_at(&target, 0.0, 0.0, 120.0, 40.0);
    let popup = Popup::create();
    Popup::set_horizontal_offset(&popup, 50.0).expect("HorizontalOffset");
    Popup::set_vertical_offset(&popup, 50.0).expect("VerticalOffset");
    Popup::set_child(&popup, Some(&target)).expect("popup child");
    support::append_child(&host, &popup);
    root.set_content(&host);
    Popup::set_is_open(&popup, true).expect("IsOpen");
    root.layout().expect("layout");

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&target).expect("peer");
    assert_eq!(
        AutomationPeer::is_offscreen(&peer),
        Ok(false),
        "in-window open popup content is on-screen"
    );
    Popup::set_is_open(&popup, false).expect("IsOpen");
}

// Ported from uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AutomationPeer_InvalidatePeer.cs
// The upstream `new Button()` is a test-defined element: the row tests the base peer's
// InvalidatePeer, and Button's own peer is Phase 8.

#[test]
fn when_invalidate_peer_then_notifies_listener_without_structure_changed() {
    use recording_sink::{P, Record};
    use uno_element::automation::automation_event_sink as sink;
    let id =
        sink::register_automation_event_sink(&recording_sink::SINK, recording_sink::LISTEN_ALL);
    let element = peer_panel();
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&element).expect("peer");

    AutomationPeer::invalidate_peer(&peer);

    let records = recording_sink::take();
    assert!(records.contains(&Record::Invalidated(P(peer.clone()))));
    assert!(
        !records.iter().any(|r| matches!(r, Record::Structure(..))
            || matches!(r, Record::Event(_, e) if *e == sink::EVENT_STRUCTURE_CHANGED)),
        "InvalidatePeer raises no StructureChanged"
    );
    sink::unregister_automation_event_sink(id);
}

// Ported from uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_StructureChangedEvent.cs
// The upstream Buttons are test-defined elements (the rows test the base peer's raise).

#[test]
fn when_child_removed_with_null_child_then_throws() {
    use uno_element::automation::automation_event_sink::STRUCTURE_CHILD_REMOVED;
    let peer =
        FrameworkElementAutomationPeer::create_peer_for_element(&peer_panel()).expect("peer");
    assert_eq!(
        AutomationPeer::raise_structure_changed_event(&peer, STRUCTURE_CHILD_REMOVED, None),
        Err(AutomationError::InvalidArgument),
        "ArgumentNullException (WinUI IFCPTR)"
    );
}

#[test]
fn when_raise_structure_changed_event_then_listener_gets_structure_changed() {
    use recording_sink::{P, Record};
    use uno_element::automation::automation_event_sink::{self as sink, STRUCTURE_CHILD_ADDED};
    let root = window();
    let button = peer_panel();
    root.set_content(&button);
    root.layout().expect("layout");
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&button).expect("peer");
    let child_element = peer_panel();
    let child_peer = FrameworkElementAutomationPeer::create_peer_for_element(&child_element)
        .expect("child peer");

    let id =
        sink::register_automation_event_sink(&recording_sink::SINK, recording_sink::LISTEN_ALL);
    AutomationPeer::raise_structure_changed_event(&peer, STRUCTURE_CHILD_ADDED, Some(&child_peer))
        .expect("ChildAdded");
    sink::unregister_automation_event_sink(id);

    assert_eq!(
        recording_sink::take(),
        vec![Record::Structure(
            P(peer.clone()),
            STRUCTURE_CHILD_ADDED,
            Some(P(child_peer.clone()))
        )],
        "exactly one structure change, with the peer, the change type and the child"
    );
}

// Ported from uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AutomationPeer_AutomaticProperties.cs

#[test]
fn when_peer_created_while_owner_disabled_then_reenabling_raises_is_enabled() {
    use recording_sink::{P, Record};
    use uno_element::automation::automation_event_sink::{self as sink, automation_property};
    use uno_meta::tables::{PROP_CONTENTCONTROL_CONTENT, PROP_CONTROL_ISENABLED};

    let root = window();
    let button = Button::create();
    button.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), Value::Str("Export".into())).expect("Content");
    button.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    root.set_content(&button);
    root.layout().expect("layout");

    let id = sink::register_automation_event_sink(&recording_sink::SINK, recording_sink::LISTEN_ALL);
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&button).expect("peer");

    button.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true)).expect("IsEnabled");

    let records = recording_sink::take();
    assert!(
        records.contains(&Record::Property(P(peer.clone()), automation_property::IS_ENABLED, Value::Bool(false), Value::Bool(true))),
        "A peer created while its owner is disabled must report the owner being re-enabled: {records:?}"
    );
    sink::unregister_automation_event_sink(id);
}

/// No `IsEnabled` property change is raised when the owner's coerced value does not change
/// (`RaiseAutomaticPropertyChanges` compares with the last value seen).
#[test]
fn is_enabled_raise_only_on_coerced_change() {
    use recording_sink::Record;
    use uno_element::automation::automation_event_sink::{self as sink, automation_property};
    use uno_meta::tables::{PROP_CONTENTCONTROL_CONTENT, PROP_CONTROL_ISENABLED};

    let root = window();
    let host = ContentControl::create();
    let button = Button::create();
    host.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), Value::Object(button.clone())).expect("Content");
    host.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    root.set_content(&host);
    root.layout().expect("layout");

    let id = sink::register_automation_event_sink(&recording_sink::SINK, recording_sink::LISTEN_ALL);
    let _peer = FrameworkElementAutomationPeer::create_peer_for_element(&button).expect("peer");
    let is_enabled_raises = |records: &[Record]| {
        records
            .iter()
            .filter(|r| matches!(r, Record::Property(_, p, ..) if *p == automation_property::IS_ENABLED))
            .count()
    };

    // The parent holds the button disabled: setting its own value changes nothing.
    button.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    button.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true)).expect("IsEnabled");
    assert_eq!(is_enabled_raises(&recording_sink::take()), 0);

    // The parent re-enabling it is one coerced change.
    host.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true)).expect("IsEnabled");
    assert_eq!(is_enabled_raises(&recording_sink::take()), 1);
    sink::unregister_automation_event_sink(id);
}
