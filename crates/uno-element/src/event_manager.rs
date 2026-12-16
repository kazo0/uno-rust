//! The event manager: routed-event raising (TREE-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/dll/eventmgr.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/eventmgr.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.RoutedEvents.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/EventManager.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/RoutedEventTests/Given_TappedRoutedEvent.cs
//!
//! `RaiseRoutedEventBubbling` (eventmgr.cpp:1309-1395): starting at the source, raise on the
//! element, then move to its parent, until there is no parent. The parent is read after the
//! element's handlers ran, as WinUI does. On each element the handlers registered for the
//! event are copied out first (re-entrant add/remove is safe, no borrow is held while app code
//! runs); a handler removed by an earlier handler in the same raise is skipped, because its
//! `release` may already have freed its context. A handler runs when `handled` is false or it
//! was added with `handled_events_too` (WinUI `REQUEST::m_bHandledEventsToo`).
//!
//! Phase 2 raises routed events on any element tree, live or not (Uno's `RaiseEvent` does the
//! same; WinUI only finds requests for live elements). Class handlers (the `On*` input
//! overrides) arrive with input in Phase 5 and slot into the same per-element step.

use std::cell::Cell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_props::DependencyObject;

use crate::routed_event::{
    EventIndex, EventList, HandlerRecord, HandlerToken, ReleaseFn, RoutedEventHandlerFn,
};
use crate::routed_event_args::RoutedEventArgs;

thread_local! {
    static NEXT_HANDLER_TOKEN: Cell<u64> = const { Cell::new(1) };
}

/// Appends a handler record to `element`'s list and returns its token
/// (`CEventManager::AddEventListener`).
pub(crate) fn add_handler_record(
    element: &DependencyObject,
    event: EventIndex,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
    handled_events_too: bool,
) -> HandlerToken {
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
        });
    });
    token
}

/// Removes the handler registered under `token`, running its `release` once after the list
/// borrow ends. Returns the removed record's event, or `None` when the token is unknown.
pub(crate) fn remove_handler_record(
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

/// Invokes `element`'s handlers for `event` in registration order, honouring `handled`.
fn invoke_handlers(element: &DependencyObject, event: EventIndex, args: &mut RoutedEventArgs) {
    let Some(snapshot) = element.event_list::<EventList, _>(|list| list.snapshot(event)) else {
        return;
    };
    for entry in snapshot {
        let still_registered = element
            .event_list::<EventList, _>(|list| list.contains(entry.token))
            .unwrap_or(false);
        if !still_registered {
            continue;
        }
        if !args.handled() || entry.handled_events_too {
            (entry.handler)(entry.ctx, element, args);
        }
    }
}

/// Raises a bubbling routed event from `source` up through its parents
/// (`CEventManager::RaiseRoutedEvent` with `RoutingStrategy::Bubbling`).
///
/// `args.original_source` is set to `source` when absent and stays unchanged along the route.
/// Returns `args.handled()` after the route completes (Uno's `RaiseEvent` result).
pub fn raise_routed_event(
    source: &Strong<DependencyObject>,
    event: EventIndex,
    args: &mut RoutedEventArgs,
) -> bool {
    if args.original_source().is_none() {
        args.set_original_source(Some(source.clone()));
    }
    let mut current = Some(source.clone());
    while let Some(element) = current {
        invoke_handlers(&element, event, args);
        current = element.parent();
    }
    args.handled()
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
