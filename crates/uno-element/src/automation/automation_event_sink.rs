//! The automation event sink: where peers' raised events go (A11Y-01, D-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/AutomationPeer.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AutomationPeer_Partial.cpp
//!
//! WinUI routes `RaiseAutomationEvent`, `RaisePropertyChangedEvent` and
//! `RaiseStructureChangedEvent` (AutomationPeer_Partial.cpp:772-905) into the core's
//! `UIARaise*` calls, and gates them on `UIAClientsAreListening` (`CAutomationPeer::
//! ListenerExists`, AutomationPeer.cpp:1517-1534). The host bridge (Phase 8) is the UIA client
//! side here: it registers an [`AutomationEventSinkFns`] table with a context, answers
//! `listener_exists` per event and receives the events. A host can also register a receiver
//! for the text and other arguments of a notification.
//!
//! Sinks are called from a snapshot of the registry with no borrow held (ADR 0003), so a sink
//! may raise further events or register and unregister sinks while it runs. Ids are never
//! reused.

use std::cell::{Cell, RefCell};

use uno_base::Strong;
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::{DependencyObject, Value};

type Peer = Strong<DependencyObject>;

/// `AutomationEvents` values (`Microsoft.UI.Xaml.Automation.Peers.AutomationEvents`).
pub const EVENT_INVOKE_PATTERN_ON_INVOKED: i64 = 5;
pub const EVENT_PROPERTY_CHANGED: i64 = 13;
pub const EVENT_STRUCTURE_CHANGED: i64 = 14;
pub const EVENT_LAYOUT_INVALIDATED: i64 = 29;
pub const EVENT_NOTIFICATION: i64 = 30;

/// `AutomationStructureChangeType` values.
pub const STRUCTURE_CHILD_ADDED: i64 = 0;
pub const STRUCTURE_CHILD_REMOVED: i64 = 1;
pub const STRUCTURE_CHILDREN_INVALIDATED: i64 = 2;
pub const STRUCTURE_CHILDREN_BULK_ADDED: i64 = 3;
pub const STRUCTURE_CHILDREN_BULK_REMOVED: i64 = 4;
pub const STRUCTURE_CHILDREN_REORDERED: i64 = 5;

/// An `AutomationProperty` identifier: WinUI's `AutomationPropertiesEnum`
/// (winui@14364e6c src/dxaml/xcp/components/metadata/inc/EnumDefs.g.h:320).
pub type AutomationPropertyId = u8;

/// `AutomationPropertiesEnum` values the Phase 7 peers raise.
pub mod automation_property {
    use super::AutomationPropertyId;
    pub const ITEM_STATUS: AutomationPropertyId = 8;
    pub const NAME: AutomationPropertyId = 12;
    pub const IS_ENABLED: AutomationPropertyId = 17;
    pub const IS_OFFSCREEN: AutomationPropertyId = 19;
    pub const EXPAND_COLLAPSE_STATE: AutomationPropertyId = 28;
    pub const RANGE_VALUE_VALUE: AutomationPropertyId = 43;
    pub const HORIZONTALLY_SCROLLABLE: AutomationPropertyId = 44;
    pub const HORIZONTAL_SCROLL_PERCENT: AutomationPropertyId = 45;
    pub const HORIZONTAL_VIEW_SIZE: AutomationPropertyId = 46;
    pub const VERTICALLY_SCROLLABLE: AutomationPropertyId = 47;
    pub const VERTICAL_SCROLL_PERCENT: AutomationPropertyId = 48;
    pub const VERTICAL_VIEW_SIZE: AutomationPropertyId = 49;
    pub const IS_SELECTED: AutomationPropertyId = 50;
    pub const TOGGLE_STATE: AutomationPropertyId = 60;
    pub const VALUE_VALUE: AutomationPropertyId = 65;
}

/// A sink's callbacks. `ctx` is the value given to [`register_automation_event_sink`].
pub struct AutomationEventSinkFns {
    /// `UIAClientsAreListening(event)`: an `AutomationEvents` value.
    pub listener_exists: fn(ctx: usize, event: i64) -> bool,
    /// `UIARaiseAutomationEvent(peer, event)`.
    pub on_event: fn(ctx: usize, peer: &Peer, event: i64),
    /// `UIARaiseAutomationPropertyChangedEvent(peer, property, old, new)`.
    pub on_property_changed:
        fn(ctx: usize, peer: &Peer, property: AutomationPropertyId, old: &Value, new: &Value),
    /// A structure change on `peer`: an `AutomationStructureChangeType` and, for `ChildRemoved`,
    /// the removed child.
    pub on_structure_changed: fn(ctx: usize, peer: &Peer, change: i64, child: Option<&Peer>),
    /// `InvalidatePeer` (`CAutomationPeer::InvalidatePeer`, AutomationPeer.cpp:1229): the peer's
    /// cached UIA state is stale.
    pub on_invalidate_peer: fn(ctx: usize, peer: &Peer),
}

/// Identifies a registered sink; ids are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SinkId(u64);

/// The arguments of `RaiseNotificationEvent`, borrowed for synchronous delivery.
pub struct Notification<'a> {
    pub kind: i64,
    pub processing: i64,
    pub text: &'a str,
    pub activity_id: &'a str,
}

type Receiver = fn(usize, &Peer, &Notification);
type Sink = (&'static AutomationEventSinkFns, usize);

thread_local! {
    static SINKS: RefCell<Vec<(u64, &'static AutomationEventSinkFns, usize)>> =
        const { RefCell::new(Vec::new()) };
    static RECEIVERS: RefCell<Vec<(u64, Receiver, usize)>> = const { RefCell::new(Vec::new()) };
    static NEXT_ID: Cell<u64> = const { Cell::new(1) };
}

fn next_id() -> u64 {
    NEXT_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

/// Registers a host receiver for notification payloads. Remove it with
/// [`unregister_automation_event_sink`].
pub fn register_notification_receiver(receiver: Receiver, ctx: usize) -> SinkId {
    let id = next_id();
    RECEIVERS.with_borrow_mut(|receivers| receivers.push((id, receiver, ctx)));
    SinkId(id)
}

/// Registers a sink; it receives events raised after this call.
pub fn register_automation_event_sink(sink: &'static AutomationEventSinkFns, ctx: usize) -> SinkId {
    let id = next_id();
    SINKS.with(|sinks| sinks.borrow_mut().push((id, sink, ctx)));
    SinkId(id)
}

/// Unregisters the sink or receiver `id` names; an unknown or already removed id is ignored.
pub fn unregister_automation_event_sink(id: SinkId) {
    RECEIVERS.with_borrow_mut(|receivers| receivers.retain(|(receiver, ..)| *receiver != id.0));
    SINKS.with(|sinks| sinks.borrow_mut().retain(|(sink, ..)| *sink != id.0));
}

fn snapshot() -> Vec<Sink> {
    SINKS.with(|sinks| {
        sinks
            .borrow()
            .iter()
            .map(|(_, f, ctx)| (*f, *ctx))
            .collect()
    })
}

/// The sinks listening for `event`.
fn listening(event: i64) -> impl Iterator<Item = Sink> {
    snapshot()
        .into_iter()
        .filter(move |(fns, ctx)| {
            let Some(_nested) = handler_nesting::enter(
                Raised::Text("AutomationPeer.ListenerExists keeps calling itself."),
                fns.listener_exists as usize,
                *ctx,
                None,
                Listener::Framework,
            ) else {
                return false;
            };
            (fns.listener_exists)(*ctx, event)
        })
}

/// `AutomationPeer.ListenerExists(event)`: whether any sink listens for `event`.
pub fn listener_exists(event: i64) -> bool {
    (event == EVENT_NOTIFICATION && RECEIVERS.with_borrow(|receivers| !receivers.is_empty()))
        || listening(event).next().is_some()
}

/// Delivers an automation event to the sinks listening for it.
pub(crate) fn raise_event(peer: &Peer, event: i64) {
    for (fns, ctx) in listening(event) {
        if let Some(_nested) = handler_nesting::enter(
            Raised::Text("The handlers of AutomationPeer.RaiseAutomationEvent keep calling each other."),
            fns.on_event as usize,
            ctx,
            Some(peer),
            Listener::Framework,
        ) {
            (fns.on_event)(ctx, peer, event);
        }
    }
}

/// Snapshot before calling any sink. A nested raise sees changes made during this delivery.
pub(crate) fn raise_notification(peer: &Peer, notification: &Notification) {
    let receivers = RECEIVERS.with_borrow(Clone::clone);
    raise_event(peer, EVENT_NOTIFICATION);
    for (_, receiver, ctx) in receivers {
        if let Some(_nested) = handler_nesting::enter(
            Raised::Text("The handlers of AutomationPeer.RaiseNotificationEvent keep calling each other."),
            receiver as usize,
            ctx,
            Some(peer),
            Listener::Framework,
        ) {
            receiver(ctx, peer, notification);
        }
    }
}

/// Delivers a property change to the sinks listening for `PropertyChanged`.
pub(crate) fn raise_property_changed(
    peer: &Peer,
    property: AutomationPropertyId,
    old: &Value,
    new: &Value,
) {
    for (fns, ctx) in listening(EVENT_PROPERTY_CHANGED) {
        if let Some(_nested) = handler_nesting::enter(
            Raised::Text("The handlers of AutomationPeer.RaisePropertyChangedEvent keep calling each other."),
            fns.on_property_changed as usize,
            ctx,
            Some(peer),
            Listener::Framework,
        ) {
            (fns.on_property_changed)(ctx, peer, property, old, new);
        }
    }
}

/// Delivers a structure change to the sinks listening for `StructureChanged`.
pub(crate) fn raise_structure_changed(peer: &Peer, change: i64, child: Option<&Peer>) {
    for (fns, ctx) in listening(EVENT_STRUCTURE_CHANGED) {
        if let Some(_nested) = handler_nesting::enter(
            Raised::Text("The handlers of AutomationPeer.RaiseStructureChangedEvent keep calling each other."),
            fns.on_structure_changed as usize,
            ctx,
            Some(peer),
            Listener::Framework,
        ) {
            (fns.on_structure_changed)(ctx, peer, change, child);
        }
    }
}

/// Delivers `InvalidatePeer` to every sink. WinUI raises it as an async core event with no
/// listener check (AutomationPeer.cpp:1229-1245); it reaches the sinks synchronously here.
pub(crate) fn invalidate_peer(peer: &Peer) {
    for (fns, ctx) in snapshot() {
        if let Some(_nested) = handler_nesting::enter(
            Raised::Text("The handlers of AutomationPeer.InvalidatePeer keep calling each other."),
            fns.on_invalidate_peer as usize,
            ctx,
            Some(peer),
            Listener::Framework,
        ) {
            (fns.on_invalidate_peer)(ctx, peer);
        }
    }
}
