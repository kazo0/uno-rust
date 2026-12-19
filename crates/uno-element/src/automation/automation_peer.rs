//! `Microsoft.UI.Xaml.Automation.Peers.AutomationPeer`: the UIA peer base and its `*Core`
//! overridables (A11Y-01, D-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/AutomationPeer.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/AutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.AutomationPeer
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
use uno_meta::tables::TYPE_AUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

/// `AutomationControlType.Custom` (the base `GetAutomationControlTypeCore` result).
pub const CONTROL_TYPE_CUSTOM: i64 = 25;

/// A failed peer call (WinUI's UIA HRESULTs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutomationError {
    /// `UIA_E_ELEMENTNOTAVAILABLE`: the peer's owner element no longer exists.
    ElementNotAvailable,
}

/// The result of a peer call.
pub type AutomationResult<T> = Result<T, AutomationError>;

/// A list of peers (`AutomationPeerCollection`). WinUI's null collection maps to an empty one.
pub type PeerList = Vec<Strong<DependencyObject>>;

/// Per-peer state (WinUI keeps it on `CAutomationPeer`).
#[derive(Default)]
pub(crate) struct AutomationPeerData {
    /// The owner element, held weakly (`FrameworkElementAutomationPeer::m_wpOwner`).
    pub(crate) owner: Option<Weak<DependencyObject>>,
    /// The UIA parent (`CAutomationPeer::m_pAPParent`), set by `GetChildren`/`SetParent`.
    pub(crate) parent: Option<Weak<DependencyObject>>,
}

macro_rules! automation_overrides {
    ($( $(#[$doc:meta])* $slot:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty = $default:path; )*) => {
        /// The `*Core` overridables of `AutomationPeer`. A `None` slot inherits the base class's;
        /// a subclass that wants the base behaviour calls the base class's matching function.
        pub struct AutomationPeerOverrides {
            $( $(#[$doc])* pub $slot: Option<fn(&Strong<DependencyObject> $(, $ty)*) -> AutomationResult<$ret>>, )*
        }

        impl AutomationPeerOverrides {
            /// A table that overrides nothing (subclasses name their slots and finish with
            /// `..AutomationPeerOverrides::NONE`).
            pub const NONE: AutomationPeerOverrides = AutomationPeerOverrides { $( $slot: None, )* };
        }

        /// WinUI's `AutomationPeer::*CoreImpl` defaults.
        static DEFAULT_OVERRIDES: AutomationPeerOverrides =
            AutomationPeerOverrides { $( $slot: Some($default), )* };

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
    /// `GetAutomationControlTypeCore` (default `Custom`, AutomationPeer_Partial.cpp:224).
    get_automation_control_type_core() -> i64 = defaults::control_type_custom;
    /// `GetChildrenCore` (default no children, AutomationPeer_Partial.cpp:245).
    get_children_core() -> PeerList = defaults::no_peers;
    /// `GetClassNameCore` (default empty, AutomationPeer_Partial.cpp:353).
    get_class_name_core() -> String = defaults::empty_string;
    /// `GetNameCore` (default empty, AutomationPeer_Partial.cpp:538).
    get_name_core() -> String = defaults::empty_string;
}

/// WinUI's base `*CoreImpl` bodies.
mod defaults {
    use super::*;

    pub(super) fn empty_string(_: &Strong<DependencyObject>) -> AutomationResult<String> {
        Ok(String::new())
    }

    pub(super) fn no_peers(_: &Strong<DependencyObject>) -> AutomationResult<PeerList> {
        Ok(Vec::new())
    }

    pub(super) fn control_type_custom(_: &Strong<DependencyObject>) -> AutomationResult<i64> {
        Ok(CONTROL_TYPE_CUSTOM)
    }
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

    /// `GetName` (AutomationPeer.cpp `CAutomationPeer::GetName` -> `GetNameCore`).
    pub fn get_name(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
        Self::get_name_core(peer)
    }

    /// `GetClassName`.
    pub fn get_class_name(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
        Self::get_class_name_core(peer)
    }

    /// `GetAutomationControlType`.
    pub fn get_automation_control_type(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
        Self::get_automation_control_type_core(peer)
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
        peer.class_data::<AutomationPeerData, _>(|data| data.owner.clone())
            .flatten()
            .and_then(|owner| owner.upgrade())
            .ok_or(AutomationError::ElementNotAvailable)
    }
}
