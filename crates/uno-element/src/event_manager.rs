//! The event manager: routed-event raising (TREE-03), the Loaded list and the deferred
//! Unloaded queue (TREE-01 ordering).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/dll/eventmgr.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/eventmgr.h
//!   winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.RoutedEvents.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/EventManager.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/RoutedEventTests/Given_TappedRoutedEvent.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Given_FrameworkElement_Event.cs
//!
//! **Routed events.** `RaiseRoutedEventBubbling` (eventmgr.cpp:1309-1395): starting at the
//! source, raise on the element, then move to its parent, until there is no parent. The parent
//! is read after the element's handlers ran, as WinUI does. On each element the handlers
//! registered for the event are copied out first (re-entrant add/remove is safe, no borrow is
//! held while app code runs); a handler removed by an earlier handler in the same raise is
//! skipped, because its `release` may already have freed its context. A handler runs when
//! `handled` is false or it was added with `handled_events_too` (`REQUEST::m_bHandledEventsToo`).
//! Phase 2 raises routed events on any element tree, live or not (Uno's `RaiseEvent` does the
//! same; WinUI only finds requests for live elements). Class handlers (the `On*` input
//! overrides) arrive with input in Phase 5 and slot into the same per-element step.
//!
//! **Loaded.** `AddRequest` (:425-460) appends the element to the Loaded list when a Loaded
//! request is added: on Enter (after the element's children, see `live_tree`) or when a Loaded
//! handler is added to a live element. Removing the element's last Loaded request (on Leave, or
//! `remove_handler`) drops it from the list (`RemoveFromLoadedEventList`, :1883). The list is
//! raised only after `RequestRaiseLoadedEventOnNextTick` (`eventmgr.h:134`), which setting the
//! root visual (`VisualTree.cpp:499`, `xcpcore.cpp:8119-8123`) and adding a live child
//! (`UIElementCollection.cpp:92`) request. `RaiseLoadedEvent` (:774-830) walks the list in
//! order, re-reading its length (entries appended by a handler are raised in the same pass),
//! nulling each entry before raising, and clears it at the end; each request fires once per
//! live session (`m_bFired`, `bRefire == FALSE`).
//!
//! **Loading.** `CFrameworkElement::MeasureCore` raises it synchronously (framework.cpp:1493,
//! 1702-1724) through `Raise` with a sender, so only the element's own handlers run. One flag
//! per element (`EventList::loading_fired`) limits it to once per live session.
//!
//! **Unloaded.** `CFrameworkElement::LeaveImpl` raises it through `Raise` with `fRaiseSync`
//! false (`eventmgr.h:83-91`): the element's Unloaded handlers are captured at Leave and run
//! later. A handler removed before the run is skipped (its context may be released).
//!
//! **Next tick.** Phase 2 has no layout, so the "next tick" is the next `DispatcherQueue::pump`:
//! one work item, enqueued when the lists need raising, drains the Unloaded queue and then the
//! Loaded list (WinUI's `Tick` processes the async event queue before the draw pass that raises
//! Loaded). Phase 3 inserts layout before the Loaded step.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;

use uno_base::Strong;
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_props::DependencyObject;
use uno_props::events::{
    EventIndex, EventList, HandlerSnapshot, HandlerToken, ReleaseFn, RoutedEventArgs,
    RoutedEventHandlerFn, invoke_handlers, invoke_snapshot,
};
pub use uno_props::events::{has_handler, raise_direct_event};

use crate::framework_element::FrameworkElement;
use crate::live_tree::{LiveTreeError, is_live, is_live_object};

const LOADED: EventIndex = FrameworkElement::LOADED;
const LOADING: EventIndex = FrameworkElement::LOADING;
const UNLOADED: EventIndex = FrameworkElement::UNLOADED;

/// Pending Loaded/Unloaded state for this thread's UI.
struct Pending {
    /// `m_pLoadedEventList`; `None` entries were raised (nulled) during the current pass.
    loaded_list: Vec<Option<Strong<DependencyObject>>>,
    /// `m_fRaiseLoadedEventNeeded`.
    raise_loaded_needed: bool,
    /// Unloaded raises captured at Leave, parent first.
    unloaded: VecDeque<(Strong<DependencyObject>, Vec<HandlerSnapshot>)>,
    /// A drain work item is already on the dispatcher queue.
    // ponytail: goes stale if the thread's queue is dropped or replaced before it pumps (the
    // item is lost with it); track the queue's identity if hosts ever swap queues mid-session.
    work_queued: bool,
}

thread_local! {
    static PENDING: RefCell<Pending> = const {
        RefCell::new(Pending {
            loaded_list: Vec::new(),
            raise_loaded_needed: false,
            unloaded: VecDeque::new(),
            work_queued: false,
        })
    };
}

fn same(a: &DependencyObject, b: &DependencyObject) -> bool {
    std::ptr::eq(a, b)
}

/// Appends a handler record to `element`'s list and returns its token
/// (`CEventManager::AddEventListener`). A Loaded handler added to a live element is a new
/// request, so the element joins the Loaded list (`IsFiringEvents` -> `AddRequest`). The record
/// itself lives in `uno_props::events`; the Loaded/LayoutUpdated bookkeeping stays here.
pub(crate) fn add_handler_record(
    element: &Strong<DependencyObject>,
    event: EventIndex,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
    handled_events_too: bool,
) -> HandlerToken {
    let token =
        uno_props::events::add_handler_record(element, event, handler, ctx, release, handled_events_too);
    if event == LOADED && is_live(element) {
        PENDING.with(|p| p.borrow_mut().loaded_list.push(Some(element.clone())));
    }
    if event == FrameworkElement::LAYOUT_UPDATED {
        // Uno tracks LayoutUpdated subscribers so the layout loop only raises when someone
        // listens (`EventManager.AddLayoutUpdatedEventHandler`, EventManager.uno.cs:56).
        crate::layout_manager::add_layout_updated_subscriber(element);
    }
    if event == FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED {
        // `CUIElement::AddEventListener` (uielement.cpp:1889-1893): the element now wants the
        // effective-viewport pass.
        crate::layout_manager::add_effective_viewport_listener(element);
    }
    token
}

/// Removes the handler registered under `token`, running its `release` once after the list
/// borrow ends. Returns the removed record's event, or `None` when the token is unknown.
pub(crate) fn remove_handler_record(
    element: &DependencyObject,
    token: HandlerToken,
) -> Option<EventIndex> {
    let event = uno_props::events::remove_handler_record(element, token)?;
    if event == LOADED && !has_handler(element, LOADED) {
        remove_from_loaded_list(element);
    }
    if event == FrameworkElement::LAYOUT_UPDATED
        && !has_handler(element, FrameworkElement::LAYOUT_UPDATED)
    {
        crate::layout_manager::remove_layout_updated_subscriber(element);
    }
    if event == FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED
        && !has_handler(element, FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED)
    {
        // `CUIElement::RemoveEventListener` (uielement.cpp:1913-1921): the last registration
        // went, so the element no longer wants the pass.
        crate::layout_manager::remove_effective_viewport_listener(element);
    }
    Some(event)
}

/// `RemoveFromLoadedEventList`: erases every entry for `element`. Removed references drop
/// after the borrow ends (dropping one may free the element and re-enter).
fn remove_from_loaded_list(element: &DependencyObject) {
    let mut removed = Vec::new();
    // At thread exit the table may already be destroyed: nothing is left to remove then.
    let _ = PENDING.try_with(|p| {
        p.borrow_mut().loaded_list.retain_mut(|entry| {
            if entry.as_ref().is_some_and(|e| same(e, element)) {
                removed.push(entry.take());
                false
            } else {
                true
            }
        });
    });
    drop(removed);
}

/// Enter step after the element's children (`AddRequestsInOrder`): a new live session starts,
/// and an element with Loaded handlers joins the Loaded list.
pub(crate) fn add_requests_in_order(element: &Strong<DependencyObject>) {
    let has_loaded = element
        .event_list::<EventList, _>(|list| {
            list.reset_fired();
            list.has(LOADED)
        })
        .unwrap_or(false);
    if has_loaded {
        PENDING.with(|p| p.borrow_mut().loaded_list.push(Some(element.clone())));
    }
}

/// `CFrameworkElement::RaiseLoadingEventIfNeeded` (framework.cpp:1702-1724): raises Loading
/// synchronously on `element`'s own handlers, with no args. No borrow is held while they run
/// (ADR 0003): a handler may change the tree, the handler list or measure the element.
pub(crate) fn raise_loading_if_needed(element: &DependencyObject) {
    // `ShouldRaiseEvent` (uielement.cpp:1207-1211) is false without an event list and true for a
    // handler of any event, so the flag is set even when no Loading handler exists.
    if element.event_list::<EventList, _>(|list| list.loading_fired).unwrap_or(true)
        || !is_live_object(element)
    {
        return;
    }
    // Set before the handlers run, as `REQUEST::m_bFired` is (eventmgr.cpp:1027-1044): a handler
    // that measures this element does not raise again.
    let snapshot = element
        .event_list::<EventList, _>(|list| {
            list.loading_fired = true;
            list.snapshot(LOADING)
        })
        .unwrap_or_default();
    if snapshot.is_empty() {
        return;
    }
    invoke_snapshot(element, snapshot, &mut RoutedEventArgs::new());
    // Set again after the raise (framework.cpp:1722), over an Enter from one of the handlers.
    element.event_list::<EventList, _>(|list| list.loading_fired = true);
}

/// Leave step (`RemoveAllEventListeners`): the element's requests go, so it leaves the Loaded
/// list.
pub(crate) fn remove_requests(element: &DependencyObject) {
    remove_from_loaded_list(element);
}

/// Captures `element`'s Unloaded handlers to be raised on the next pump. Scheduling failure is
/// ignored here: callers check `has_dispatcher` before changing a live tree.
pub(crate) fn queue_unloaded(element: &Strong<DependencyObject>) {
    let Some(snapshot) = element.event_list::<EventList, _>(|list| list.snapshot(UNLOADED)) else {
        return;
    };
    if snapshot.is_empty() {
        return;
    }
    PENDING.with(|p| p.borrow_mut().unloaded.push_back((element.clone(), snapshot)));
    let _ = schedule();
}

/// `RequestRaiseLoadedEventOnNextTick`: the Loaded list is raised on the next pump.
pub(crate) fn request_raise_loaded_on_next_tick() -> Result<(), LiveTreeError> {
    PENDING.with(|p| p.borrow_mut().raise_loaded_needed = true);
    schedule()
}

/// Whether this thread has a `DispatcherQueue` to raise Loaded/Unloaded from.
pub(crate) fn has_dispatcher() -> bool {
    DispatcherQueue::get_for_current_thread().is_some()
}

fn schedule() -> Result<(), LiveTreeError> {
    if PENDING.with(|p| p.borrow().work_queued) {
        return Ok(());
    }
    let queue = DispatcherQueue::get_for_current_thread().ok_or(LiveTreeError::NoDispatcherQueue)?;
    if !queue.try_enqueue(
        DispatcherQueuePriority::Normal,
        raise_pending_events,
        std::ptr::null_mut(),
    ) {
        return Err(LiveTreeError::NoDispatcherQueue);
    }
    PENDING.with(|p| p.borrow_mut().work_queued = true);
    Ok(())
}

/// The work item run by the pump: Unloaded queue first, then the Loaded list.
extern "C" fn raise_pending_events(_ctx: *mut c_void) {
    PENDING.with(|p| p.borrow_mut().work_queued = false);

    while let Some((element, snapshot)) = PENDING.with(|p| p.borrow_mut().unloaded.pop_front()) {
        invoke_snapshot(&element, snapshot, &mut RoutedEventArgs::new());
    }

    if !PENDING.with(|p| p.borrow().raise_loaded_needed) {
        return;
    }
    let mut index = 0;
    loop {
        let entry = PENDING.with(|p| {
            let mut p = p.borrow_mut();
            if index < p.loaded_list.len() {
                // Null the entry before raising, guarding re-entrant removal.
                Some(p.loaded_list[index].take())
            } else {
                None
            }
        });
        let Some(entry) = entry else {
            break;
        };
        index += 1;
        if let Some(element) = entry {
            let snapshot = element
                .event_list::<EventList, _>(|list| list.take_unfired(LOADED))
                .unwrap_or_default();
            invoke_snapshot(&element, snapshot, &mut RoutedEventArgs::new());
        }
    }
    let cleared = PENDING.with(|p| {
        let mut p = p.borrow_mut();
        p.raise_loaded_needed = false;
        std::mem::take(&mut p.loaded_list)
    });
    drop(cleared);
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

/// Raises a bubbling routed event with a per-element class-handler step
/// (`CEventManager::RaiseRoutedEventBubbling` -> `Raise`, which invokes the class's
/// `Control::OnKeyDown` / `CUIElement::OnKeyDown` before the element's instance handlers,
/// `eventmgr.cpp:1330-1400`, `Control_Partial.cpp:370-386`).
///
/// `class_handler` runs for each element on the route before that element's handlers while the
/// event is not handled. A class handler that marks the args handled skips ordinary handlers on
/// the rest of the route; `handled_events_too` handlers still run. Returns `args.handled()`.
pub(crate) fn raise_routed_event_with_class_handler(
    source: &Strong<DependencyObject>,
    event: EventIndex,
    args: &mut RoutedEventArgs,
    class_handler: &mut dyn FnMut(&Strong<DependencyObject>, &mut RoutedEventArgs),
) -> bool {
    if args.original_source().is_none() {
        args.set_original_source(Some(source.clone()));
    }
    let mut current = Some(source.clone());
    while let Some(element) = current {
        if !args.handled() {
            class_handler(&element, args);
        }
        invoke_handlers(&element, event, args);
        current = element.parent();
    }
    args.handled()
}

/// Raises a tunnelling routed event from the root down to `target`
/// (`CEventManager::RaiseRoutedEventTunnelling`, eventmgr.cpp:1424-1479): the ancestor chain
/// is collected first (root to target inclusive), then each element's handlers run in that
/// order with the same snapshot and `Handled` rules as [`raise_routed_event`] — an ordinary
/// handler is skipped once the event is handled, a `handled_events_too` handler still runs.
///
/// `args.original_source` is set to `target` when absent and stays unchanged along the route.
/// Returns `args.handled()` after the route completes.
pub fn raise_tunneling_event(
    target: &Strong<DependencyObject>,
    event: EventIndex,
    args: &mut RoutedEventArgs,
) -> bool {
    if args.original_source().is_none() {
        args.set_original_source(Some(target.clone()));
    }
    let mut path = Vec::new();
    let mut current = Some(target.clone());
    while let Some(element) = current {
        current = element.parent();
        path.push(element);
    }
    for element in path.into_iter().rev() {
        invoke_handlers(&element, event, args);
    }
    args.handled()
}
