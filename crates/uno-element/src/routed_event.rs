//! `Microsoft.UI.Xaml.RoutedEvent`: event identity by ID and the per-element handler records
//! (TREE-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RoutedEvent_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/RoutedEvent.cs
//! Implements: Microsoft.UI.Xaml.RoutedEvent
//!
//! WinUI's `RoutedEvent` wraps a `KnownEventIndex`; here it is [`EventIndex`], the event's ID
//! from the generated API model (`EVENT_*` constants). Handlers are C-ABI function pointers
//! with a context pointer and an optional `release` callback (ABI pattern, Pitfall 7): the
//! core never owns a closure. Each element keeps its own [`EventList`] (WinUI
//! `CUIElement::m_pEventList`) in the `DependencyObject` event-list slot, not in a global map.
//!
//! `release` runs exactly once: when the handler is removed, or when its element is freed
//! (the list drops after the element's store, outside every borrow).

use std::ffi::c_void;

use uno_props::DependencyObject;

use crate::routed_event_args::RoutedEventArgs;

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

/// One registered handler (WinUI `REQUEST`).
pub(crate) struct HandlerRecord {
    pub(crate) token: HandlerToken,
    pub(crate) event: EventIndex,
    pub(crate) handler: RoutedEventHandlerFn,
    pub(crate) ctx: *mut c_void,
    pub(crate) release: Option<ReleaseFn>,
    pub(crate) handled_events_too: bool,
    /// Set once the Loaded raise has invoked this handler for the current live session
    /// (WinUI `REQUEST::m_bFired`, raised with `bRefire == FALSE`); cleared on Enter.
    pub(crate) fired: bool,
}

impl HandlerRecord {
    /// Runs the `release` callback, consuming the record so it can run only once.
    pub(crate) fn release(self) {
        if let Some(release) = self.release {
            release(self.ctx);
        }
    }
}

/// What a raise needs from a record, copied out so no borrow is held while handlers run.
#[derive(Clone, Copy)]
pub(crate) struct HandlerSnapshot {
    pub(crate) token: HandlerToken,
    pub(crate) handler: RoutedEventHandlerFn,
    pub(crate) ctx: *mut c_void,
    pub(crate) handled_events_too: bool,
}

/// An element's handlers in registration order.
#[derive(Default)]
pub(crate) struct EventList {
    pub(crate) records: Vec<HandlerRecord>,
}

impl EventList {
    pub(crate) fn snapshot(&self, event: EventIndex) -> Vec<HandlerSnapshot> {
        self.records
            .iter()
            .filter(|r| r.event == event)
            .map(|r| HandlerSnapshot {
                token: r.token,
                handler: r.handler,
                ctx: r.ctx,
                handled_events_too: r.handled_events_too,
            })
            .collect()
    }

    pub(crate) fn has(&self, event: EventIndex) -> bool {
        self.records.iter().any(|r| r.event == event)
    }

    /// Copies out the handlers for `event` that have not fired this live session and marks
    /// them fired (the Loaded raise).
    pub(crate) fn take_unfired(&mut self, event: EventIndex) -> Vec<HandlerSnapshot> {
        let mut out = Vec::new();
        for r in self.records.iter_mut().filter(|r| r.event == event && !r.fired) {
            r.fired = true;
            out.push(HandlerSnapshot {
                token: r.token,
                handler: r.handler,
                ctx: r.ctx,
                handled_events_too: r.handled_events_too,
            });
        }
        out
    }

    /// A new live session starts: every handler may fire once again.
    pub(crate) fn reset_fired(&mut self) {
        for r in &mut self.records {
            r.fired = false;
        }
    }

    pub(crate) fn contains(&self, token: HandlerToken) -> bool {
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
