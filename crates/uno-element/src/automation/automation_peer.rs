//! `Microsoft.UI.Xaml.Automation.Peers.AutomationPeer`: the UIA peer base and its `*Core`
//! overridables (A11Y-01, D-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/AutomationPeer.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/AutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.AutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AutomationPeer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AutomationPeer_InvalidatePeer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_StructureChangedEvent.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml_Automation/Given_AutomationPeerProviderTargets.cs
//!
//! A peer is a `DependencyObject` whose class supplies an [`AutomationPeerOverrides`] table on
//! its `ClassVTable::overrides` slot. Each public method (`GetName`, `GetChildren`, ...) calls
//! the first filled `*Core` slot on the peer class's base chain, so a subclass overrides one
//! method without copying the others; the `AutomationPeer` class's own table holds WinUI's
//! defaults (AutomationPeer_Partial.cpp:148-715). Peer state (the owner, the UIA parent) lives
//! in [`AutomationPeerData`]; a `*Core` override is called with no borrow of it held (ADR 0003).
//!
//! Every method returns `Result`: [`AutomationError::ElementNotAvailable`] is WinUI's
//! `UIA_E_ELEMENTNOTAVAILABLE`, returned when a peer's owner element is gone.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{
    PROP_AUTOMATIONPROPERTIES_AUTOMATIONCONTROLTYPE,
    PROP_AUTOMATIONPROPERTIES_LOCALIZEDCONTROLTYPE, TYPE_AUTOMATIONPEER,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{Point, Rect};

use super::automation_event_sink::{self, AutomationPropertyId, automation_property};
use super::automation_properties;
use super::uia_pattern_provider::{self, PatternProviders};
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

/// `AutomationControlType.Custom` (the base `GetAutomationControlTypeCore` result).
pub const CONTROL_TYPE_CUSTOM: i64 = 25;

/// A failed peer call (WinUI's UIA HRESULTs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutomationError {
    /// `UIA_E_ELEMENTNOTAVAILABLE`: the peer's owner element no longer exists.
    ElementNotAvailable,
    /// `E_NOT_SUPPORTED`: an argument outside the method's enum (`NavigateCore`).
    NotSupported,
    /// `E_FAIL`: a value the method cannot map (`GetLocalizedControlTypeCore` for a control
    /// type outside the enum).
    Failed,
    /// `UIA_E_ELEMENTNOTENABLED`: a pattern action on a disabled element.
    ElementNotEnabled,
    /// `E_INVALIDARG` / `E_POINTER`: an argument the method rejects (a non-finite number, a value
    /// outside its enum, a required peer that is null).
    InvalidArgument,
    /// `UIA_E_INVALIDOPERATION`: the requested action cannot be performed in the current state
    /// (for example a Scroll pattern action on a non-scrollable axis).
    InvalidOperation,
}

/// The result of a peer call.
pub type AutomationResult<T> = Result<T, AutomationError>;

/// A list of peers (`AutomationPeerCollection`). WinUI's null collection maps to an empty one.
pub type PeerList = Vec<Strong<DependencyObject>>;

/// Per-peer state (WinUI keeps it on `CAutomationPeer`).
pub(crate) struct AutomationPeerData {
    /// The owner element, held weakly (`FrameworkElementAutomationPeer::m_wpOwner`).
    pub(crate) owner: Option<Weak<DependencyObject>>,
    /// The UIA parent (`CAutomationPeer::m_pAPParent`), set by `GetChildren`/`SetParent`.
    pub(crate) parent: Option<Weak<DependencyObject>>,
    /// The last values `RaiseAutomaticPropertyChanges` saw (AutomationPeer.h:252-255:
    /// `nCurrentIsEnabled = TRUE`, `nCurrentIsOffscreen = TRUE`, null name and item status).
    pub(crate) current_is_enabled: bool,
    pub(crate) current_is_offscreen: bool,
    pub(crate) current_name: Option<String>,
    pub(crate) current_item_status: Option<String>,
}

impl Default for AutomationPeerData {
    fn default() -> Self {
        AutomationPeerData {
            owner: None,
            parent: None,
            current_is_enabled: true,
            current_is_offscreen: true,
            current_name: None,
            current_item_status: None,
        }
    }
}

macro_rules! automation_overrides {
    ($( $(#[$doc:meta])* $slot:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty = $default:path; )*) => {
        /// The `*Core` overridables of `AutomationPeer`. A `None` slot inherits the base class's;
        /// a subclass that wants the base behaviour calls the base class's matching function.
        pub struct AutomationPeerOverrides {
            $( $(#[$doc])* pub $slot: Option<fn(&Strong<DependencyObject> $(, $ty)*) -> AutomationResult<$ret>>, )*
            /// The UIA pattern interfaces this class implements (`I*Provider`), for objects
            /// returned from `GetPatternCore`; `None` inherits the base class's.
            pub patterns: Option<&'static PatternProviders>,
        }

        impl AutomationPeerOverrides {
            /// A table that overrides nothing (subclasses name their slots and finish with
            /// `..AutomationPeerOverrides::NONE`).
            pub const NONE: AutomationPeerOverrides =
                AutomationPeerOverrides { $( $slot: None, )* patterns: None };
        }

        /// WinUI's `AutomationPeer::*CoreImpl` defaults.
        static DEFAULT_OVERRIDES: AutomationPeerOverrides =
            AutomationPeerOverrides { $( $slot: Some($default), )* patterns: None };

        impl AutomationPeer {
            $(
                $(#[$doc])*
                /// Calls the most derived override on the peer's class chain.
                pub fn $slot(peer: &Strong<DependencyObject> $(, $arg: $ty)*) -> AutomationResult<$ret> {
                    let hook = peer
                        .class()
                        .overrides_chain::<AutomationPeerOverrides>()
                        .find_map(|table| table.$slot)
                        .unwrap_or($default);
                    hook(peer $(, $arg)*)
                }
            )*
        }
    };
}

automation_overrides! {
    /// `GetAcceleratorKeyCore` (default empty, AutomationPeer_Partial.cpp:214).
    get_accelerator_key_core() -> String = defaults::empty_string;
    /// `GetAccessKeyCore` (default empty, :219).
    get_access_key_core() -> String = defaults::empty_string;
    /// `GetAnnotationsCore` (default none, :579): `AutomationPeerAnnotation` objects.
    get_annotations_core() -> PeerList = defaults::no_peers;
    /// `GetAutomationControlTypeCore` (default `Custom`, :224).
    get_automation_control_type_core() -> i64 = defaults::control_type_custom;
    /// `GetAutomationIdCore` (default empty, :230).
    get_automation_id_core() -> String = defaults::empty_string;
    /// `GetBoundingRectangleCore` (default empty rect, :235).
    get_bounding_rectangle_core() -> Rect = defaults::empty_rect;
    /// `GetChildrenCore` (default no children, :245).
    get_children_core() -> PeerList = defaults::no_peers;
    /// `GetClassNameCore` (default empty, :353).
    get_class_name_core() -> String = defaults::empty_string;
    /// `GetClickablePointCore` (default (0, 0), :358).
    get_clickable_point_core() -> Point = defaults::origin;
    /// `GetControlledPeersCore` (default none, :574).
    get_controlled_peers_core() -> PeerList = defaults::no_peers;
    /// `GetCultureCore` (`CAutomationPeer::GetCultureHelper`, AutomationPeer.cpp:1440): the
    /// owner's `AutomationProperties.Culture`.
    get_culture_core() -> i32 = defaults::culture;
    /// `GetDescribedByCore` (default none, :682).
    get_described_by_core() -> PeerList = defaults::no_peers;
    /// `GetElementFromPointCore` (:981-1000): `GetPeerFromPoint`.
    get_element_from_point_core(point: Point) -> Option<Strong<DependencyObject>> = defaults::element_from_point;
    /// `GetFlowsFromCore` (default none, :694).
    get_flows_from_core() -> PeerList = defaults::no_peers;
    /// `GetFlowsToCore` (default none, :688).
    get_flows_to_core() -> PeerList = defaults::no_peers;
    /// `GetFocusedElementCore` (:1002-1015): the peer itself.
    get_focused_element_core() -> Option<Strong<DependencyObject>> = defaults::this_peer;
    /// `GetFullDescriptionCore` (default empty, :677).
    get_full_description_core() -> String = defaults::empty_string;
    /// `GetHeadingLevelCore` (default `None`, :705).
    get_heading_level_core() -> i64 = defaults::zero_enum;
    /// `GetHelpTextCore` (default empty, :366).
    get_help_text_core() -> String = defaults::empty_string;
    /// `GetItemStatusCore` (default empty, :371).
    get_item_status_core() -> String = defaults::empty_string;
    /// `GetItemTypeCore` (default empty, :376).
    get_item_type_core() -> String = defaults::empty_string;
    /// `GetLabeledByCore` (default none, :381).
    get_labeled_by_core() -> Option<Strong<DependencyObject>> = defaults::none;
    /// `GetLandmarkTypeCore` (default `None`, :584).
    get_landmark_type_core() -> i64 = defaults::zero_enum;
    /// `GetLevelCore` (default -1, :568).
    get_level_core() -> i32 = defaults::minus_one;
    /// `GetLiveSettingCore` (default `Off`, :550).
    get_live_setting_core() -> i64 = defaults::zero_enum;
    /// `GetLocalizedControlTypeCore` (:389-536): the en-US name of `GetAutomationControlType`.
    get_localized_control_type_core() -> String = defaults::localized_control_type;
    /// `GetLocalizedLandmarkTypeCore` (default empty, :590).
    get_localized_landmark_type_core() -> String = defaults::empty_string;
    /// `GetNameCore` (default empty, :538).
    get_name_core() -> String = defaults::empty_string;
    /// `GetOrientationCore` (default `None`, :543).
    get_orientation_core() -> i64 = defaults::zero_enum;
    /// `GetPatternCore` (default null, :148): `PatternInterface` value in, provider out.
    get_pattern_core(pattern: i64) -> Option<Strong<DependencyObject>> = defaults::no_pattern;
    /// `GetPeerFromPointCore` (:966-974): the peer itself.
    get_peer_from_point_core(point: Point) -> Option<Strong<DependencyObject>> = defaults::peer_from_point;
    /// `GetPositionInSetCore` (default -1, :556).
    get_position_in_set_core() -> i32 = defaults::minus_one;
    /// `GetSizeOfSetCore` (default -1, :562).
    get_size_of_set_core() -> i32 = defaults::minus_one;
    /// `HasKeyboardFocusCore` (`CAutomationPeer::HasKeyboardFocusHelper`, AutomationPeer.cpp:1394).
    has_keyboard_focus_core() -> bool = defaults::has_keyboard_focus;
    /// `IsContentElementCore` (default false, :600).
    is_content_element_core() -> bool = defaults::no;
    /// `IsControlElementCore` (default false, :606).
    is_control_element_core() -> bool = defaults::no;
    /// `IsDataValidForFormCore` (default true, :669).
    is_data_valid_for_form_core() -> bool = defaults::yes;
    /// `IsDialogCore` (default false, :711).
    is_dialog_core() -> bool = defaults::no;
    /// `IsEnabledCore` (default true, :612).
    is_enabled_core() -> bool = defaults::yes;
    /// `IsKeyboardFocusableCore` (default false, :618).
    is_keyboard_focusable_core() -> bool = defaults::no;
    /// `IsOffscreenCore` (default false, :624).
    is_offscreen_core() -> bool = defaults::no;
    /// `IsPasswordCore` (default false, :630).
    is_password_core() -> bool = defaults::no;
    /// `IsPeripheralCore` (default false, :663).
    is_peripheral_core() -> bool = defaults::no;
    /// `IsRequiredForFormCore` (default false, :636).
    is_required_for_form_core() -> bool = defaults::no;
    /// `NavigateCore` (:254-351): an `AutomationNavigationDirection` through `GetChildren` and
    /// `GetParent`.
    navigate_core(direction: i64) -> Option<Strong<DependencyObject>> = defaults::navigate;
    /// `SetFocusCore` (`CAutomationPeer::SetFocusHelper`, AutomationPeer.cpp:1461).
    set_focus_core() -> () = defaults::set_focus;
    /// `ShowContextMenuCore` (default nothing, :658).
    show_context_menu_core() -> () = defaults::nothing;
}

/// WinUI's base `*CoreImpl` bodies.
mod defaults {
    use super::*;

    type Peer = Strong<DependencyObject>;

    pub(super) fn empty_string(_: &Peer) -> AutomationResult<String> {
        Ok(String::new())
    }

    pub(super) fn no_peers(_: &Peer) -> AutomationResult<PeerList> {
        Ok(Vec::new())
    }

    pub(super) fn none(_: &Peer) -> AutomationResult<Option<Peer>> {
        Ok(None)
    }

    pub(super) fn no_pattern(_: &Peer, _: i64) -> AutomationResult<Option<Peer>> {
        Ok(None)
    }

    pub(super) fn this_peer(peer: &Peer) -> AutomationResult<Option<Peer>> {
        Ok(Some(peer.clone()))
    }

    pub(super) fn peer_from_point(peer: &Peer, _: Point) -> AutomationResult<Option<Peer>> {
        Ok(Some(peer.clone()))
    }

    pub(super) fn element_from_point(peer: &Peer, point: Point) -> AutomationResult<Option<Peer>> {
        AutomationPeer::get_peer_from_point(peer, point)
    }

    pub(super) fn control_type_custom(_: &Peer) -> AutomationResult<i64> {
        Ok(CONTROL_TYPE_CUSTOM)
    }

    pub(super) fn zero_enum(_: &Peer) -> AutomationResult<i64> {
        Ok(0)
    }

    pub(super) fn minus_one(_: &Peer) -> AutomationResult<i32> {
        Ok(-1)
    }

    pub(super) fn yes(_: &Peer) -> AutomationResult<bool> {
        Ok(true)
    }

    pub(super) fn no(_: &Peer) -> AutomationResult<bool> {
        Ok(false)
    }

    pub(super) fn nothing(_: &Peer) -> AutomationResult<()> {
        Ok(())
    }

    pub(super) fn empty_rect(_: &Peer) -> AutomationResult<Rect> {
        Ok(Rect::default())
    }

    pub(super) fn origin(_: &Peer) -> AutomationResult<Point> {
        Ok(Point::default())
    }

    pub(super) fn culture(peer: &Peer) -> AutomationResult<i32> {
        let owner = AutomationPeer::owner(peer)?;
        Ok(automation_properties::get_culture(&owner))
    }

    /// The focus manager's focused automation peer is only set by `SetFocusHelper` while UIA
    /// clients listen for focus changes, which needs the Phase 8 host bridge; until then no
    /// element-less peer reports keyboard focus.
    pub(super) fn has_keyboard_focus(peer: &Peer) -> AutomationResult<bool> {
        AutomationPeer::is_keyboard_focusable(peer)?;
        Ok(false)
    }

    /// `SetFocusHelper` moves automation focus only while UIA clients listen
    /// (`UIAClientsAreListening(AEAutomationFocusChanged)`), which needs the Phase 8 host bridge.
    pub(super) fn set_focus(peer: &Peer) -> AutomationResult<()> {
        AutomationPeer::is_keyboard_focusable(peer)?;
        Ok(())
    }

    pub(super) fn localized_control_type(peer: &Peer) -> AutomationResult<String> {
        let control_type = AutomationPeer::get_automation_control_type(peer)?;
        localized_control_type_name(control_type)
            .map(str::to_owned)
            .ok_or(AutomationError::Failed)
    }

    pub(super) fn navigate(peer: &Peer, direction: i64) -> AutomationResult<Option<Peer>> {
        match direction {
            NAVIGATE_FIRST_CHILD => Ok(AutomationPeer::get_children(peer)?.into_iter().next()),
            NAVIGATE_LAST_CHILD => Ok(AutomationPeer::get_children(peer)?.pop()),
            NAVIGATE_PREVIOUS_SIBLING | NAVIGATE_NEXT_SIBLING => {
                let Some(parent) = AutomationPeer::get_parent(peer) else {
                    return Ok(None);
                };
                let siblings = AutomationPeer::get_children(&parent)?;
                let Some(index) = siblings.iter().position(|sibling| sibling.ptr_eq(peer)) else {
                    return Ok(None);
                };
                Ok(if direction == NAVIGATE_PREVIOUS_SIBLING {
                    index.checked_sub(1).map(|index| siblings[index].clone())
                } else {
                    siblings.get(index + 1).cloned()
                })
            }
            NAVIGATE_PARENT => Ok(AutomationPeer::get_parent(peer)),
            _ => Err(AutomationError::NotSupported),
        }
    }
}

/// `AutomationNavigationDirection` values.
const NAVIGATE_PARENT: i64 = 0;
const NAVIGATE_NEXT_SIBLING: i64 = 1;
const NAVIGATE_PREVIOUS_SIBLING: i64 = 2;
const NAVIGATE_FIRST_CHILD: i64 = 3;
const NAVIGATE_LAST_CHILD: i64 = 4;

/// The en-US `UIA_AP_*` resource string for an `AutomationControlType` (WinUI's
/// `GetLocalizedResourceString`; uno@2644c82a6f WinUIResources/en-us/Resources.resw). `None` for
/// a value outside the enum (WinUI's `E_FAIL`).
pub fn localized_control_type_name(control_type: i64) -> Option<&'static str> {
    const NAMES: [&str; 42] = [
        "button",
        "calendar",
        "check box",
        "combo box",
        "edit",
        "link",
        "image",
        "list item",
        "list",
        "menu",
        "menu bar",
        "menu item",
        "progress bar",
        "radio button",
        "scroll bar",
        "slider",
        "spinner",
        "status bar",
        "tab",
        "tab item",
        "text",
        "tool bar",
        "tool tip",
        "tree",
        "tree item",
        "custom",
        "group",
        "thumb",
        "data grid",
        "data item",
        "document",
        "split button",
        "window",
        "pane",
        "header",
        "header item",
        "table",
        "title bar",
        "separator",
        "semantic zoom",
        "app bar",
        "flip view",
    ];
    usize::try_from(control_type)
        .ok()
        .and_then(|index| NAMES.get(index))
        .copied()
}

pub(crate) static AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_AUTOMATIONPEER),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_automation_peer),
    overrides: Some(&DEFAULT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_automation_peer(type_index: TypeIndex) -> Strong<DependencyObject> {
    let peer = DependencyObject::with_type(type_index, &AUTOMATION_PEER_VTABLE);
    peer.set_class_data(AutomationPeerData::default());
    peer
}

/// Entry points for `AutomationPeer`; peers are `Strong<DependencyObject>`.
pub struct AutomationPeer;

impl AutomationPeer {
    /// The class vtable, for activation by name and as the base of peer subclasses.
    pub const fn class_vtable() -> &'static ClassVTable {
        &AUTOMATION_PEER_VTABLE
    }

    /// A peer of a subclass described by `vtable` (whose chain reaches `AutomationPeer`), with
    /// no owner (a custom peer that is not bound to an element).
    pub fn create_with_vtable(vtable: &'static ClassVTable) -> Strong<DependencyObject> {
        let peer = DependencyObject::with_type(vtable.type_index, vtable);
        peer.set_class_data(AutomationPeerData::default());
        peer
    }

    /// `GetAutomationControlType`. An element peer whose owner sets
    /// `AutomationProperties.AutomationControlType` reports that value
    /// (FrameworkElementAutomationPeer_partial.cpp:158-175); otherwise `GetAutomationControlTypeCore`.
    pub fn get_automation_control_type(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
        if let Some(owner) = Self::element_owner(peer)?
            && !automation_properties::is_default(
                &owner,
                PROP_AUTOMATIONPROPERTIES_AUTOMATIONCONTROLTYPE,
            )
        {
            return Ok(automation_properties::get_automation_control_type(&owner));
        }
        Self::get_automation_control_type_core(peer)
    }

    /// `GetLocalizedControlType`. An element peer whose owner sets
    /// `AutomationProperties.LocalizedControlType` reports that value
    /// (FrameworkElementAutomationPeer_partial.cpp:384-401); otherwise
    /// `GetLocalizedControlTypeCore`.
    pub fn get_localized_control_type(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
        if let Some(owner) = Self::element_owner(peer)?
            && !automation_properties::is_default(
                &owner,
                PROP_AUTOMATIONPROPERTIES_LOCALIZEDCONTROLTYPE,
            )
        {
            return Ok(automation_properties::get_localized_control_type(&owner));
        }
        Self::get_localized_control_type_core(peer)
    }

    /// `GetChildren` (AutomationPeer_Partial.cpp:153-187): the `GetChildrenCore` list, with
    /// each child's UIA parent set to `peer`.
    pub fn get_children(peer: &Strong<DependencyObject>) -> AutomationResult<PeerList> {
        let children = Self::get_children_core(peer)?;
        for child in &children {
            Self::set_parent(child, Some(peer));
        }
        Ok(children)
    }

    /// `GetParent` (AutomationPeer_Partial.cpp:744-763): the peer `GetChildren` or `SetParent`
    /// last recorded, or `None`.
    pub fn get_parent(peer: &DependencyObject) -> Option<Strong<DependencyObject>> {
        peer.class_data::<AutomationPeerData, _>(|data| data.parent.clone())
            .flatten()
            .and_then(|parent| parent.upgrade())
    }

    /// `SetParent` (AutomationPeer_Partial.cpp:139-146). The parent is held weakly.
    pub fn set_parent(peer: &DependencyObject, parent: Option<&Strong<DependencyObject>>) {
        peer.class_data_mut::<AutomationPeerData, _>(|data| {
            data.parent = parent.map(Strong::downgrade);
        });
    }

    /// The owner element recorded on the peer, if it is still alive.
    pub(crate) fn owner(peer: &DependencyObject) -> AutomationResult<Strong<DependencyObject>> {
        Self::element_owner(peer)?.ok_or(AutomationError::ElementNotAvailable)
    }

    /// `GetPattern` (AutomationPeer_Partial.cpp:148): the `GetPatternCore` provider. For the ten
    /// patterns with a provider table (`uia_pattern_provider`), an object whose class does not
    /// implement that pattern is no provider and yields `None`, as UIA's interface query does.
    pub fn get_pattern(
        peer: &Strong<DependencyObject>,
        pattern: i64,
    ) -> AutomationResult<Option<Strong<DependencyObject>>> {
        Ok(Self::get_pattern_core(peer, pattern)?
            .filter(|provider| uia_pattern_provider::provides(provider, pattern)))
    }

    /// `AutomationPeer.ListenerExists` (AutomationPeer_Partial.cpp:3918): whether a registered
    /// event sink listens for the `AutomationEvents` value.
    pub fn listener_exists(event: i64) -> bool {
        automation_event_sink::listener_exists(event)
    }

    /// `RaiseAutomationEvent` (AutomationPeer_Partial.cpp:772; `CAutomationPeer::
    /// RaiseAutomationEvent`, AutomationPeer.cpp:1528): delivered only to sinks listening for
    /// the event. `EventsSource` redirection is not ported (no peer sets it in Phase 7).
    pub fn raise_automation_event(peer: &Strong<DependencyObject>, event: i64) {
        automation_event_sink::raise_event(peer, event);
    }

    /// `CAutomationPeer::RaiseNotificationEvent` (AutomationPeer.cpp:1548-1561).
    pub fn raise_notification_event(
        peer: &Strong<DependencyObject>,
        kind: i64,
        processing: i64,
        text: &str,
        activity_id: &str,
    ) {
        if Self::listener_exists(automation_event_sink::EVENT_NOTIFICATION) {
            let notification = automation_event_sink::Notification { kind, processing, text, activity_id };
            automation_event_sink::raise_notification(peer, &notification);
        }
    }

    /// `RaisePropertyChangedEvent` (AutomationPeer_Partial.cpp:859-905): delivered to sinks
    /// listening for `PropertyChanged`.
    pub fn raise_property_changed_event(
        peer: &Strong<DependencyObject>,
        property: AutomationPropertyId,
        old: &Value,
        new: &Value,
    ) {
        automation_event_sink::raise_property_changed(peer, property, old, new);
    }

    /// `RaiseStructureChangedEvent` (AutomationPeer_Partial.cpp:791-857): `ChildRemoved` needs
    /// the removed child (`IFCPTR`, checked before any listener), an unknown change type is
    /// `E_UNEXPECTED`; delivered to sinks listening for `StructureChanged`.
    pub fn raise_structure_changed_event(
        peer: &Strong<DependencyObject>,
        change: i64,
        child: Option<&Strong<DependencyObject>>,
    ) -> AutomationResult<()> {
        if !(automation_event_sink::STRUCTURE_CHILD_ADDED
            ..=automation_event_sink::STRUCTURE_CHILDREN_REORDERED)
            .contains(&change)
        {
            return Err(AutomationError::Failed);
        }
        if change == automation_event_sink::STRUCTURE_CHILD_REMOVED && child.is_none() {
            return Err(AutomationError::InvalidArgument);
        }
        automation_event_sink::raise_structure_changed(peer, change, child);
        Ok(())
    }

    /// `CAutomationPeer::RaiseAutomaticPropertyChanges` (AutomationPeer.cpp:1777-1847): reads
    /// `IsEnabled`, `IsOffscreen`, `Name` and `ItemStatus` and, with `fire`, raises a property
    /// change for each that differs from the last value seen, then records it; without `fire`
    /// it only records (the first pass, `m_fireUIAPropertyChanges`). A failing read raises
    /// nothing (`WARNING_IGNORES_FAILURES`). WinUI runs it from the layout pass's automation
    /// walk; like Uno (`Control.OnIsEnabledChanged`, `UIElement.GetOrCreateAutomationPeer`) the
    /// port runs it when the peer is created and when its owner's `IsEnabled` changes.
    pub fn raise_automatic_property_changes(peer: &Strong<DependencyObject>, fire: bool) {
        let (Ok(is_enabled), Ok(is_offscreen), Ok(name), Ok(item_status)) = (
            Self::is_enabled(peer),
            Self::is_offscreen(peer),
            Self::get_name(peer),
            Self::get_item_status(peer),
        ) else {
            return;
        };
        let mut changes: Vec<(AutomationPropertyId, Value, Value)> = Vec::new();
        peer.class_data_mut::<AutomationPeerData, _>(|data| {
            if !fire {
                data.current_is_enabled = is_enabled;
                data.current_is_offscreen = is_offscreen;
                data.current_name = Some(name);
                data.current_item_status = Some(item_status);
                return;
            }
            if data.current_is_enabled != is_enabled {
                changes.push((automation_property::IS_ENABLED, Value::Bool(data.current_is_enabled), Value::Bool(is_enabled)));
                data.current_is_enabled = is_enabled;
            }
            if data.current_is_offscreen != is_offscreen {
                changes.push((automation_property::IS_OFFSCREEN, Value::Bool(data.current_is_offscreen), Value::Bool(is_offscreen)));
                data.current_is_offscreen = is_offscreen;
            }
            if data.current_name.as_deref() != Some(name.as_str()) {
                let old = data.current_name.replace(name.clone()).unwrap_or_default();
                changes.push((automation_property::NAME, Value::Str(old.into()), Value::Str(name.into())));
            }
            if data.current_item_status.as_deref() != Some(item_status.as_str()) {
                let old = data.current_item_status.replace(item_status.clone()).unwrap_or_default();
                changes.push((automation_property::ITEM_STATUS, Value::Str(old.into()), Value::Str(item_status.into())));
            }
        });
        for (property, old, new) in changes {
            Self::raise_property_changed_event(peer, property, &old, &new);
        }
    }

    /// `InvalidatePeer` (AutomationPeer_Partial.cpp:765; AutomationPeer.cpp:1229): tells the
    /// sinks the peer's cached UIA state is stale. It raises no `StructureChanged`.
    pub fn invalidate_peer(peer: &Strong<DependencyObject>) {
        automation_event_sink::invalidate_peer(peer);
    }

    /// `None` for a peer that was created without an owner; the owner for an element peer, or
    /// `ElementNotAvailable` once that owner is gone.
    pub(crate) fn element_owner(
        peer: &DependencyObject,
    ) -> AutomationResult<Option<Strong<DependencyObject>>> {
        match peer
            .class_data::<AutomationPeerData, _>(|data| data.owner.clone())
            .flatten()
        {
            None => Ok(None),
            Some(owner) => owner
                .upgrade()
                .map(Some)
                .ok_or(AutomationError::ElementNotAvailable),
        }
    }
}

macro_rules! forward_to_core {
    ($( $(#[$doc:meta])* $name:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty => $core:ident; )*) => {
        impl AutomationPeer {
            $(
                $(#[$doc])*
                pub fn $name(peer: &Strong<DependencyObject> $(, $arg: $ty)*) -> AutomationResult<$ret> {
                    Self::$core(peer $(, $arg)*)
                }
            )*
        }
    };
}

forward_to_core! {
    /// `GetAcceleratorKey`.
    get_accelerator_key() -> String => get_accelerator_key_core;
    /// `GetAccessKey`.
    get_access_key() -> String => get_access_key_core;
    /// `GetAnnotations`.
    get_annotations() -> PeerList => get_annotations_core;
    /// `GetAutomationId`.
    get_automation_id() -> String => get_automation_id_core;
    /// `GetBoundingRectangle`.
    get_bounding_rectangle() -> Rect => get_bounding_rectangle_core;
    /// `GetClassName`.
    get_class_name() -> String => get_class_name_core;
    /// `GetClickablePoint`.
    get_clickable_point() -> Point => get_clickable_point_core;
    /// `GetControlledPeers` (AutomationPeer_Partial.cpp:189-197).
    get_controlled_peers() -> PeerList => get_controlled_peers_core;
    /// `GetCulture`.
    get_culture() -> i32 => get_culture_core;
    /// `GetElementFromPoint`.
    get_element_from_point(point: Point) -> Option<Strong<DependencyObject>> => get_element_from_point_core;
    /// `GetFocusedElement`.
    get_focused_element() -> Option<Strong<DependencyObject>> => get_focused_element_core;
    /// `GetFullDescription`.
    get_full_description() -> String => get_full_description_core;
    /// `GetHeadingLevel`.
    get_heading_level() -> i64 => get_heading_level_core;
    /// `GetHelpText`.
    get_help_text() -> String => get_help_text_core;
    /// `GetItemStatus`.
    get_item_status() -> String => get_item_status_core;
    /// `GetItemType`.
    get_item_type() -> String => get_item_type_core;
    /// `GetLabeledBy`.
    get_labeled_by() -> Option<Strong<DependencyObject>> => get_labeled_by_core;
    /// `GetLandmarkType`.
    get_landmark_type() -> i64 => get_landmark_type_core;
    /// `GetLevel`.
    get_level() -> i32 => get_level_core;
    /// `GetLiveSetting`.
    get_live_setting() -> i64 => get_live_setting_core;
    /// `GetLocalizedLandmarkType`.
    get_localized_landmark_type() -> String => get_localized_landmark_type_core;
    /// `GetName`.
    get_name() -> String => get_name_core;
    /// `GetOrientation`.
    get_orientation() -> i64 => get_orientation_core;
    /// `GetPeerFromPoint` (AutomationPeer_Partial.cpp:204-212).
    get_peer_from_point(point: Point) -> Option<Strong<DependencyObject>> => get_peer_from_point_core;
    /// `GetPositionInSet`.
    get_position_in_set() -> i32 => get_position_in_set_core;
    /// `GetSizeOfSet`.
    get_size_of_set() -> i32 => get_size_of_set_core;
    /// `HasKeyboardFocus`.
    has_keyboard_focus() -> bool => has_keyboard_focus_core;
    /// `IsContentElement`.
    is_content_element() -> bool => is_content_element_core;
    /// `IsControlElement`.
    is_control_element() -> bool => is_control_element_core;
    /// `IsDataValidForForm`.
    is_data_valid_for_form() -> bool => is_data_valid_for_form_core;
    /// `IsDialog`.
    is_dialog() -> bool => is_dialog_core;
    /// `IsEnabled`.
    is_enabled() -> bool => is_enabled_core;
    /// `IsKeyboardFocusable`.
    is_keyboard_focusable() -> bool => is_keyboard_focusable_core;
    /// `IsOffscreen`.
    is_offscreen() -> bool => is_offscreen_core;
    /// `IsPassword`.
    is_password() -> bool => is_password_core;
    /// `IsPeripheral`.
    is_peripheral() -> bool => is_peripheral_core;
    /// `IsRequiredForForm`.
    is_required_for_form() -> bool => is_required_for_form_core;
    /// `Navigate`: an `AutomationNavigationDirection` value in, the peer reached out.
    navigate(direction: i64) -> Option<Strong<DependencyObject>> => navigate_core;
    /// `SetFocus`.
    set_focus() -> () => set_focus_core;
    /// `ShowContextMenu` (AutomationPeer_Partial.cpp:199-202).
    show_context_menu() -> () => show_context_menu_core;
}
