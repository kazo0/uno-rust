//! Per-object event handler lists and direct-event raising (F-7, TREE-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RoutedEvent_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RoutedEventArgs_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/dll/eventmgr.cpp (Raise-with-sender, object-local)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/RoutedEvent.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/RoutedEventArgs.cs
//! Implements: Microsoft.UI.Xaml.RoutedEvent
//! Implements: Microsoft.UI.Xaml.RoutedEventArgs
//!
//! WinUI's `RoutedEvent` wraps a `KnownEventIndex`; here it is [`EventIndex`], the event's ID
//! from the generated API model (`EVENT_*` constants). Handlers are C-ABI function pointers with
//! a context pointer and an optional `release` callback (ABI pattern, Pitfall 7): the core never
//! owns a closure. Each element keeps its own [`EventList`] (WinUI `CUIElement::m_pEventList`)
//! in the `DependencyObject` event-list slot, not in a global map.
//!
//! Direct-event raising (`CEventManager::Raise` with a sender) is object-local in WinUI, so it
//! lives here beside the handler list: lower crates (`uno-styling`, `uno-anim`, `uno-binding`)
//! raise direct XAML events without depending on `uno-element`. Routed events, the Loaded list
//! and the deferred Unloaded queue stay in `uno-element`'s event manager.
//!
//! `release` runs exactly once: when the handler is removed, or when its element is freed (the
//! list drops after the element's store, outside every borrow).

use std::any::Any;
use std::cell::Cell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_types::Size;

use crate::dependency_object::DependencyObject;
use crate::handler_nesting::{self, Listener, Raised};

/// An event, identified by its API-model event ID (`uno_meta::tables::EVENT_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EventIndex(pub u32);

/// Token returned by `add_handler`, used to remove that one registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HandlerToken(pub u64);

/// A routed-event handler: `ctx` is the registration's context, `sender` the element the
/// handler is attached to (changes along the route), `args` the shared route payload.
pub type RoutedEventHandlerFn =
    extern "C" fn(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs);

/// Frees a handler context. Called once when the handler is removed or its element is freed.
pub type ReleaseFn = extern "C" fn(ctx: *mut c_void);

/// `Microsoft.UI.Xaml.SizeChangedEventArgs` (`framework.cpp:1877`,
/// `LayoutManager.cpp:566-605`): the previous and new render size of the element whose size
/// changed. The public sizes are `f64`; the `f32` layout sizes convert at the boundary (D-01).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SizeChangedEventArgs {
    /// `SizeChangedEventArgs.PreviousSize`.
    pub previous_size: Size,
    /// `SizeChangedEventArgs.NewSize`.
    pub new_size: Size,
}

/// Arguments passed to every handler on a route. Shared by reference across the route, so a
/// handler that sets `handled` affects every later handler.
///
/// WinUI's `SizeChangedEventArgs` derives from `RoutedEventArgs`; the layout manager raises
/// SizeChanged through the same per-element handler list as every other event, carrying the
/// size payload in [`RoutedEventArgs::size_changed`].
#[derive(Default)]
pub struct RoutedEventArgs {
    original_source: Option<Strong<DependencyObject>>,
    handled: bool,
    size_changed: Option<SizeChangedEventArgs>,
    /// Type-erased event-args payload. Lets event-args structs defined in `uno-element`
    /// (pointer, key, focus, popup) travel the existing routed-event route without adding a
    /// handler signature. A wrong-type read returns `None` (T-05-05).
    payload: Option<Box<dyn Any>>,
}

impl RoutedEventArgs {
    /// Fresh args with no source and `handled == false`.
    pub fn new() -> RoutedEventArgs {
        RoutedEventArgs::default()
    }

    /// The element the event was first raised on (`RoutedEventArgs.OriginalSource`). Stays the
    /// same on every element of the route while `sender` changes. `None` for Loaded/Unloaded,
    /// which WinUI raises with no source.
    pub fn original_source(&self) -> Option<&Strong<DependencyObject>> {
        self.original_source.as_ref()
    }

    /// Sets `OriginalSource` (framework-internal: `raise_routed_event` sets it when absent).
    pub fn set_original_source(&mut self, source: Option<Strong<DependencyObject>>) {
        self.original_source = source;
    }

    /// Whether a handler marked the event handled.
    pub fn handled(&self) -> bool {
        self.handled
    }

    /// Marks the event handled (or not). Ordinary handlers later on the route are skipped
    /// while it is set.
    pub fn set_handled(&mut self, handled: bool) {
        self.handled = handled;
    }

    /// The `SizeChangedEventArgs` payload when this raise is a `SizeChanged` event
    /// (`FrameworkElement::SIZE_CHANGED`); `None` for every other event.
    pub fn size_changed(&self) -> Option<&SizeChangedEventArgs> {
        self.size_changed.as_ref()
    }

    /// Attaches (or clears) the `SizeChangedEventArgs` payload (framework-internal).
    pub fn set_size_changed(&mut self, args: Option<SizeChangedEventArgs>) {
        self.size_changed = args;
    }

    /// Stores one type-erased event-args payload, replacing any previous payload. Handlers
    /// mutate the payload's interior fields through [`RoutedEventArgs::payload_mut`], since
    /// the route shares one `RoutedEventArgs` by reference.
    pub fn set_payload<T: Any>(&mut self, value: T) {
        self.payload = Some(Box::new(value));
    }

    /// The payload as `T`, or `None` when absent or stored as another type.
    pub fn payload<T: Any>(&self) -> Option<&T> {
        self.payload.as_deref()?.downcast_ref::<T>()
    }

    /// Mutable access to the payload as `T`, or `None` when absent or stored as another type.
    pub fn payload_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.payload.as_deref_mut()?.downcast_mut::<T>()
    }

    /// Removes and returns the payload (framework-internal, e.g. to keep a handler-set value
    /// after the route ends).
    pub fn take_payload(&mut self) -> Option<Box<dyn Any>> {
        self.payload.take()
    }
}

/// One registered handler (WinUI `REQUEST`).
pub struct HandlerRecord {
    pub token: HandlerToken,
    pub event: EventIndex,
    pub handler: RoutedEventHandlerFn,
    pub ctx: *mut c_void,
    pub release: Option<ReleaseFn>,
    pub handled_events_too: bool,
    /// Set once the Loaded raise has invoked this handler for the current live session
    /// (WinUI `REQUEST::m_bFired`, raised with `bRefire == FALSE`); cleared on Enter.
    pub fired: bool,
    /// Whether the handler is code of the app or belongs to the port.
    pub listener: Listener,
}

impl HandlerRecord {
    fn snapshot(&self) -> HandlerSnapshot {
        HandlerSnapshot {
            token: self.token,
            event: self.event,
            handler: self.handler,
            ctx: self.ctx,
            handled_events_too: self.handled_events_too,
            listener: self.listener,
        }
    }

    /// Runs the `release` callback, consuming the record so it can run only once.
    pub fn release(self) {
        if let Some(release) = self.release {
            release(self.ctx);
        }
    }
}

/// What a raise needs from a record, copied out so no borrow is held while handlers run.
#[derive(Clone, Copy)]
pub struct HandlerSnapshot {
    pub token: HandlerToken,
    pub event: EventIndex,
    pub handler: RoutedEventHandlerFn,
    pub ctx: *mut c_void,
    pub handled_events_too: bool,
    pub listener: Listener,
}

/// An element's handlers in registration order.
#[derive(Default)]
pub struct EventList {
    pub records: Vec<HandlerRecord>,
    /// `CFrameworkElement::m_firedLoadingEvent`: this live session's Loading was raised. One
    /// flag per element, not per handler. It lives here because WinUI sets it only once the
    /// element has an event list; cleared on Enter.
    pub loading_fired: bool,
}

impl EventList {
    /// Copies out the handlers for `event` so they can run with no borrow held.
    pub fn snapshot(&self, event: EventIndex) -> Vec<HandlerSnapshot> {
        self.records
            .iter()
            .filter(|r| r.event == event)
            .map(HandlerRecord::snapshot)
            .collect()
    }

    /// Whether any handler is registered for `event`.
    pub fn has(&self, event: EventIndex) -> bool {
        self.records.iter().any(|r| r.event == event)
    }

    /// Copies out the handlers for `event` that have not fired this live session and marks
    /// them fired (the Loaded raise).
    pub fn take_unfired(&mut self, event: EventIndex) -> Vec<HandlerSnapshot> {
        let mut out = Vec::new();
        for r in self.records.iter_mut().filter(|r| r.event == event && !r.fired) {
            r.fired = true;
            out.push(r.snapshot());
        }
        out
    }

    /// A new live session starts: every handler, and Loading, may fire once again.
    pub fn reset_fired(&mut self) {
        self.loading_fired = false;
        for r in &mut self.records {
            r.fired = false;
        }
    }

    /// Whether the handler registered under `token` is still in the list.
    pub fn contains(&self, token: HandlerToken) -> bool {
        self.records.iter().any(|r| r.token == token)
    }
}

impl Drop for EventList {
    /// The element is being freed: release every remaining handler context once. The
    /// `DependencyObject` drops this list after taking it out of its slot, so no borrow is held.
    fn drop(&mut self) {
        for record in std::mem::take(&mut self.records) {
            record.release();
        }
    }
}

thread_local! {
    static NEXT_HANDLER_TOKEN: Cell<u64> = const { Cell::new(1) };
}

/// Appends a handler record to `element`'s list and returns its token
/// (`CEventManager::AddEventListener`). The `uno-element` event manager wraps this to add the
/// Loaded-list and LayoutUpdated bookkeeping.
pub fn add_handler_record(
    element: &Strong<DependencyObject>,
    event: EventIndex,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
    handled_events_too: bool,
) -> HandlerToken {
    add_record(element, event, handler, ctx, release, handled_events_too, Listener::App)
}

/// [`add_handler_record`] for a listener that belongs to the port: the guard against endless
/// handlers leaves it out only at its hard limit.
pub fn add_framework_handler_record(
    element: &Strong<DependencyObject>,
    event: EventIndex,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
    handled_events_too: bool,
) -> HandlerToken {
    add_record(element, event, handler, ctx, release, handled_events_too, Listener::Framework)
}

fn add_record(
    element: &Strong<DependencyObject>,
    event: EventIndex,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
    handled_events_too: bool,
    listener: Listener,
) -> HandlerToken {
    // Every handler is added before it runs, mostly from a place higher up on the stack.
    handler_nesting::note_stack_top();
    let token = HandlerToken(NEXT_HANDLER_TOKEN.with(|c| {
        let token = c.get();
        c.set(token.wrapping_add(1));
        token
    }));
    element.with_event_list::<EventList, _>(|list| {
        list.records.push(HandlerRecord {
            token,
            event,
            handler,
            ctx,
            release,
            handled_events_too,
            fired: false,
            listener,
        });
    });
    token
}

/// Removes the handler registered under `token`, running its `release` once after the list
/// borrow ends. Returns the removed record's event, or `None` when the token is unknown.
pub fn remove_handler_record(
    element: &DependencyObject,
    token: HandlerToken,
) -> Option<EventIndex> {
    let record = element
        .event_list::<EventList, _>(|list| {
            let index = list.records.iter().position(|r| r.token == token)?;
            Some(list.records.remove(index))
        })
        .flatten()?;
    let event = record.event;
    record.release();
    Some(event)
}

/// Whether `element` has at least one handler registered for `event`.
pub fn has_handler(element: &DependencyObject, event: EventIndex) -> bool {
    element
        .event_list::<EventList, _>(|list| list.has(event))
        .unwrap_or(false)
}

/// Invokes the snapshot's handlers that are still registered on `element`, honouring `handled`.
pub fn invoke_snapshot(
    element: &DependencyObject,
    snapshot: Vec<HandlerSnapshot>,
    args: &mut RoutedEventArgs,
) {
    for entry in snapshot {
        let still_registered = element
            .event_list::<EventList, _>(|list| list.contains(entry.token))
            .unwrap_or(false);
        if !still_registered {
            continue;
        }
        if !args.handled() || entry.handled_events_too {
            let nested = handler_nesting::enter(
                Raised::Event { ty: element.type_index(), event: entry.event },
                entry.handler as usize,
                entry.ctx.addr(),
                Some(element),
                entry.listener,
            );
            if nested.is_some() {
                (entry.handler)(entry.ctx, element, args);
            }
        }
    }
}

/// Invokes `element`'s handlers for `event` in registration order, honouring `handled`.
pub fn invoke_handlers(element: &DependencyObject, event: EventIndex, args: &mut RoutedEventArgs) {
    if let Some(snapshot) = element.event_list::<EventList, _>(|list| list.snapshot(event)) {
        invoke_snapshot(element, snapshot, args);
    }
}

/// Raises a direct (non-bubbling) event: only `element`'s own handlers run
/// (`CEventManager::Raise` with a sender). Returns `args.handled()`.
pub fn raise_direct_event(
    element: &DependencyObject,
    event: EventIndex,
    args: &mut RoutedEventArgs,
) -> bool {
    invoke_handlers(element, event, args);
    args.handled()
}

/// [`raise_direct_event`] that leaves out the handlers of the app.
pub fn raise_direct_event_to_framework(
    element: &DependencyObject,
    event: EventIndex,
    args: &mut RoutedEventArgs,
) -> bool {
    if let Some(mut snapshot) = element.event_list::<EventList, _>(|list| list.snapshot(event)) {
        snapshot.retain(|entry| entry.listener == Listener::Framework);
        invoke_snapshot(element, snapshot, args);
    }
    args.handled()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq)]
    struct PointerArgs {
        pointer_id: u32,
        handled_by_payload: bool,
    }

    #[derive(Debug, PartialEq)]
    struct KeyArgs {
        key: u32,
    }

    #[test]
    fn payload_round_trips_as_its_own_type() {
        let mut args = RoutedEventArgs::new();
        assert!(args.payload::<PointerArgs>().is_none());

        args.set_payload(PointerArgs { pointer_id: 4, handled_by_payload: false });
        assert_eq!(
            args.payload::<PointerArgs>(),
            Some(&PointerArgs { pointer_id: 4, handled_by_payload: false })
        );
        assert!(args.payload_mut::<PointerArgs>().is_some());
        args.payload_mut::<PointerArgs>().unwrap().handled_by_payload = true;
        assert!(args.payload::<PointerArgs>().unwrap().handled_by_payload);

        let taken = args.take_payload().expect("payload present");
        assert_eq!(
            taken.downcast::<PointerArgs>().unwrap().as_ref(),
            &PointerArgs { pointer_id: 4, handled_by_payload: true }
        );
        assert!(args.payload::<PointerArgs>().is_none());
        assert!(args.take_payload().is_none());
    }

    #[test]
    fn wrong_type_read_returns_none() {
        let mut args = RoutedEventArgs::new();
        args.set_payload(PointerArgs { pointer_id: 1, handled_by_payload: false });
        assert!(args.payload::<KeyArgs>().is_none());
        assert!(args.payload_mut::<KeyArgs>().is_none());
        // The stored payload is untouched by the failed read.
        assert!(args.payload::<PointerArgs>().is_some());
    }

    #[test]
    fn set_payload_replaces_previous_and_keeps_existing_fields() {
        let mut args = RoutedEventArgs::new();
        args.set_handled(true);
        args.set_size_changed(Some(SizeChangedEventArgs::default()));
        args.set_payload(KeyArgs { key: 13 });
        args.set_payload(PointerArgs { pointer_id: 2, handled_by_payload: false });

        assert!(args.payload::<KeyArgs>().is_none());
        assert!(args.payload::<PointerArgs>().is_some());
        assert!(args.handled());
        assert!(args.size_changed().is_some());
    }
}
