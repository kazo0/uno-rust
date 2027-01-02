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
//! and takes each entry out before raising it; each request fires once per live session
//! (`m_bFired`, `bRefire == FALSE`). WinUI has one list and one tick for all roots. Here each
//! root has its own frame, so a pass raises the entries of the roots it is given and the others
//! keep their place.
//!
//! **Loaded handlers that add elements without an end.** In WinUI `RaiseLoadedEvent` never comes
//! back then. Here a pass has a limit of rounds ([`raise_loaded_events`]). The rest waits, and each
//! later pass raises one round of it, so the window draws and hears its input in between.
//!
//! **Loading.** `CFrameworkElement::MeasureCore` raises it synchronously (framework.cpp:1493,
//! 1702-1724) through `Raise` with a sender, so only the element's own handlers run. One flag
//! per element (`EventList::loading_fired`) limits it to once per live session.
//!
//! **Unloaded.** `CFrameworkElement::LeaveImpl` raises it through `Raise` with `fRaiseSync`
//! false (`eventmgr.h:83-91`): the element's Unloaded handlers are captured at Leave and run
//! later. A handler removed before the run is skipped (its context may be released).
//! `Control.IsEnabledChanged` goes through the same queue ([`queue_event`]), with its arguments.
//!
//! **Next tick.** WinUI's `Tick` runs the async event queue, which holds Unloaded, and then
//! `NWDrawTree`: `UpdateLayout`, `RaiseLoadedEvent`, `UpdateLayout` (xcpcore.cpp:6121,
//! 6166-6177). `composition_target::prepare_frame` does the same for its root. One dispatcher
//! work item, enqueued when either list needs raising, wakes the host, drains the Unloaded queue
//! and raises Loaded for the roots whose layout is clean by then: elements that entered after the
//! frame's own raise, or a root that was laid out outside a frame. A root with dirty layout is
//! left to its frame. Nothing is raised while a layout pass runs, because `measure` clears the
//! dirty flags before the override and the root would look clean.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::rc::{Rc, Weak};

use uno_base::Strong;
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_props::DependencyObject;
use uno_props::handler_nesting::{self, MAX_HANDLER_ROUNDS, Raised};
use uno_props::events::{
    EventIndex, EventList, HandlerSnapshot, HandlerToken, ReleaseFn, RoutedEventArgs,
    RoutedEventHandlerFn, invoke_handlers, invoke_snapshot,
};
pub use uno_props::events::{has_handler, raise_direct_event};

use crate::content_root::{ContentRootState, root_state_for_element};
use crate::framework_element::FrameworkElement;
use crate::live_tree::{LiveTreeError, is_live, is_live_object};

const LOADED: EventIndex = FrameworkElement::LOADED;
const LOADING: EventIndex = FrameworkElement::LOADING;
const UNLOADED: EventIndex = FrameworkElement::UNLOADED;

/// Loaded events in one pass that were answered with a new entry, before the loop is stopped. With
/// two new elements for each event the rounds grow so fast that their number alone is no limit.
const MAX_ANSWERED_LOADED: u32 = 10_000;

/// An element that waits for its Loaded event.
struct LoadedEntry {
    id: u64,
    element: Strong<DependencyObject>,
    /// Loaded handlers that go on without an end brought it. While there is such an entry, the list
    /// is in the slow state.
    endless: bool,
}

/// Pending Loaded/Unloaded state for this thread's UI.
struct Pending {
    /// `m_pLoadedEventList`, in request order. The ids increase along the list and are not
    /// reused, so a pass keeps its place while handlers and nested passes remove entries.
    loaded_list: VecDeque<LoadedEntry>,
    next_loaded_id: u64,
    /// `m_fRaiseLoadedEventNeeded`.
    raise_loaded_needed: bool,
    /// The async event queue: Unloaded raises captured at Leave, parent first, and the events of
    /// [`queue_event`].
    queued: VecDeque<(Strong<DependencyObject>, Vec<HandlerSnapshot>, RoutedEventArgs)>,
    /// The id of the dispatcher queue that holds the drain work item, 0 for none. The item is lost
    /// with its queue, so it counts only while that is the queue of today.
    work_queue: u64,
}

thread_local! {
    /// Wrapped in `ManuallyDrop` so std registers no destructor. At the end of the thread it would
    /// drop elements and release the handlers of the app, which may use a thread-local that is
    /// gone, and a panic there aborts the process. What still waits is leaked with the thread.
    static PENDING: ManuallyDrop<RefCell<Pending>> = const {
        ManuallyDrop::new(RefCell::new(Pending {
            loaded_list: VecDeque::new(),
            next_loaded_id: 0,
            raise_loaded_needed: false,
            queued: VecDeque::new(),
            work_queue: 0,
        }))
    };
}

fn append_to_loaded_list(element: &Strong<DependencyObject>) {
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        let id = p.next_loaded_id;
        p.next_loaded_id += 1;
        p.loaded_list.push_back(LoadedEntry { id, element: element.clone(), endless: false });
    });
}

fn same(a: &DependencyObject, b: &DependencyObject) -> bool {
    std::ptr::eq(a, b)
}

/// Appends a handler record of the port to `element`'s list and returns its token
/// (`CEventManager::AddEventListener`). The guard against endless handlers leaves it out only at
/// its hard limit, so a control always hears of its own events. The record itself lives in
/// `uno_props::events`; the Loaded/LayoutUpdated bookkeeping stays here.
pub(crate) fn add_handler_record(
    element: &Strong<DependencyObject>,
    event: EventIndex,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
    handled_events_too: bool,
) -> HandlerToken {
    let token = uno_props::events::add_framework_handler_record(
        element, event, handler, ctx, release, handled_events_too,
    );
    on_handler_added(element, event);
    token
}

/// [`add_handler_record`] for a handler of the app.
pub(crate) fn add_app_handler_record(
    element: &Strong<DependencyObject>,
    event: EventIndex,
    handler: RoutedEventHandlerFn,
    ctx: *mut c_void,
    release: Option<ReleaseFn>,
    handled_events_too: bool,
) -> HandlerToken {
    let token =
        uno_props::events::add_handler_record(element, event, handler, ctx, release, handled_events_too);
    on_handler_added(element, event);
    token
}

/// A Loaded handler added to a live element is a new request, so the element joins the Loaded list
/// (`IsFiringEvents` -> `AddRequest`).
fn on_handler_added(element: &Strong<DependencyObject>, event: EventIndex) {
    if event == LOADED && is_live(element) {
        append_to_loaded_list(element);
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
        let list = &mut p.borrow_mut().loaded_list;
        while let Some(index) = list.iter().position(|entry| same(&entry.element, element)) {
            removed.extend(list.remove(index));
        }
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
        append_to_loaded_list(element);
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

/// Captures `element`'s Unloaded handlers to be raised on the next pump or frame.
pub(crate) fn queue_unloaded(element: &Strong<DependencyObject>) {
    queue_event(element, UNLOADED, RoutedEventArgs::new());
}

/// `CEventManager::Raise` with a sender and `fRaiseSync` false (eventmgr.cpp:836-1120): captures
/// `element`'s handlers for `event`, to be raised with `args` on the next pump or frame.
/// Scheduling failure is ignored here: callers check `has_dispatcher` before changing a live tree.
pub(crate) fn queue_event(element: &Strong<DependencyObject>, event: EventIndex, args: RoutedEventArgs) {
    let Some(snapshot) = element.event_list::<EventList, _>(|list| list.snapshot(event)) else {
        return;
    };
    if snapshot.is_empty() {
        return;
    }
    PENDING.with(|p| p.borrow_mut().queued.push_back((element.clone(), snapshot, args)));
    let _ = schedule();
}

/// `RequestRaiseLoadedEventOnNextTick`: each entry is raised once its root is laid out.
pub(crate) fn request_raise_loaded_on_next_tick() -> Result<(), LiveTreeError> {
    PENDING.with(|p| p.borrow_mut().raise_loaded_needed = true);
    schedule()
}

/// Enqueues the work item for entries that wait after an `update_layout` outside a frame. The
/// item of their request may have run already, when their root was still dirty.
pub(crate) fn schedule_waiting_loaded() {
    if PENDING.with(|p| {
        let p = p.borrow();
        p.raise_loaded_needed && !p.loaded_list.is_empty()
    }) {
        let _ = schedule();
    }
}

/// Whether this thread has a `DispatcherQueue` to raise Loaded/Unloaded from.
pub(crate) fn has_dispatcher() -> bool {
    DispatcherQueue::get_for_current_thread().is_some()
}

fn schedule() -> Result<(), LiveTreeError> {
    let queue = DispatcherQueue::get_for_current_thread().ok_or(LiveTreeError::NoDispatcherQueue)?;
    if PENDING.with(|p| p.borrow().work_queue) == queue.id() {
        return Ok(());
    }
    if !queue.try_enqueue(
        DispatcherQueuePriority::Normal,
        raise_pending_events,
        std::ptr::null_mut(),
    ) {
        return Err(LiveTreeError::NoDispatcherQueue);
    }
    PENDING.with(|p| p.borrow_mut().work_queue = queue.id());
    Ok(())
}

/// The work item run by the pump: the queued events, then Loaded for the roots that are laid
/// out. A root with dirty layout already needs a frame, and that frame raises its entries. The item
/// enqueues itself again in the slow state only, after a round that left entries behind: once for
/// each pass, with input and drawing in between.
extern "C" fn raise_pending_events(_ctx: *mut c_void) {
    PENDING.with(|p| p.borrow_mut().work_queue = 0);
    raise_queued_events();
    // Each root is checked once, at its first entry, so a handler that dirties layout does not
    // cut the pass short.
    let mut checked: Vec<(Weak<ContentRootState>, bool)> = Vec::new();
    raise_loaded_events(&mut |root| {
        if let Some((_, clean)) = checked.iter().find(|(seen, _)| seen.as_ptr() == Rc::as_ptr(root)) {
            return *clean;
        }
        let clean = crate::composition_target::state_layout_is_clean(root);
        checked.push((Rc::downgrade(root), clean));
        clean
    });
}

/// Runs the captured handlers in queue order. Events that these handlers queue wait for the next
/// pass, whose work item they scheduled, so handlers that always cause one more do not hold the
/// thread.
pub(crate) fn raise_queued_events() {
    for _ in 0..PENDING.with(|p| p.borrow().queued.len()) {
        // A handler that draws a frame may have run the rest.
        let Some((element, snapshot, mut args)) = PENDING.with(|p| p.borrow_mut().queued.pop_front()) else {
            return;
        };
        invoke_snapshot(&element, snapshot, &mut args);
    }
}

/// `CEventManager::RaiseLoadedEvent` (eventmgr.cpp:774-830) for the entries whose content root
/// `is_due` accepts, and for those with no content root. The others stay in the list, in order,
/// and keep the raise requested. Returns whether an entry was due, so whether handlers may have
/// changed layout. No borrow is held while a handler runs or a reference drops (ADR 0003): a
/// handler may change the tree or pump.
///
/// A round is the entries that are in the list when it begins, so a thousand elements from one
/// handler are one round. After [`MAX_HANDLER_ROUNDS`] the app gets one error, and what is left
/// waits for the next passes, which raise one round each (the slow state).
pub(crate) fn raise_loaded_events(is_due: &mut dyn FnMut(&Rc<ContentRootState>) -> bool) -> bool {
    if !PENDING.with(|p| p.borrow().raise_loaded_needed) || crate::layout_manager::is_in_layout() {
        return false;
    }
    let new_id = || PENDING.with(|p| p.borrow().next_loaded_id);
    let mut raised = false;
    let mut next_id = 0;
    let first_new_id = new_id();
    let (mut rounds, mut round_end, mut answered) = (0, 0, 0);
    let mut slow = false;
    let mut stopped_at = None;
    while let Some((id, element)) = PENDING.with(|p| {
        let list = &p.borrow().loaded_list;
        list.get(list.partition_point(|entry| entry.id < next_id)).map(|entry| (entry.id, entry.element.clone()))
    }) {
        next_id = id + 1;
        if !root_state_for_element(&element).is_none_or(|root| is_due(&root)) {
            continue;
        }
        if id >= round_end {
            // A handler that draws a frame may have come to the limit there.
            slow |= PENDING.with(|p| p.borrow().loaded_list.iter().any(|entry| entry.endless));
            if slow && rounds > 0 {
                break;
            }
            if rounds == MAX_HANDLER_ROUNDS {
                stopped_at = Some(element);
                break;
            }
            rounds += 1;
            round_end = new_id();
        }
        if slow && answered > MAX_HANDLER_ROUNDS {
            break;
        }
        if answered > MAX_ANSWERED_LOADED {
            stopped_at = Some(element);
            break;
        }
        // Take the entry out before raising, guarding re-entrant removal.
        let entry = PENDING.with(|p| {
            let list = &mut p.borrow_mut().loaded_list;
            list.binary_search_by_key(&id, |entry| entry.id).ok().and_then(|index| list.remove(index))
        });
        drop(entry);
        if slow && loaded_is_too_deep(&element) {
            continue;
        }
        raised = true;
        let last_id = new_id();
        let snapshot = element
            .event_list::<EventList, _>(|list| list.take_unfired(LOADED))
            .unwrap_or_default();
        invoke_snapshot(&element, snapshot, &mut RoutedEventArgs::new());
        if new_id() > last_id {
            answered += 1;
        }
    }
    let slow = slow || stopped_at.is_some();
    let entries_left = PENDING.with(|p| {
        let mut p = p.borrow_mut();
        if slow {
            p.loaded_list.iter_mut().rev().take_while(|entry| entry.id >= first_new_id).for_each(|entry| entry.endless = true);
        }
        p.raise_loaded_needed = !p.loaded_list.is_empty();
        p.raise_loaded_needed
    });
    // An entry whose root waits for a layout does not count as slow, so it does not keep the
    // dispatcher awake. Its frame asks.
    if slow && entries_left {
        let _ = schedule();
    }
    // Last, because the app hears of the stop now and may add elements.
    if let Some(element) = stopped_at {
        handler_nesting::loop_stopped(
            Some(&element),
            Raised::Text(
                "The handlers of Loaded add elements with a handler for Loaded without an end, so each pass \
                 raises only one round of them from now on.",
            ),
        );
    }
    raised
}

/// Whether the slow state leaves `element` out: handlers that put each new element into the last one
/// would make the tree one level deeper with each pass, until a walk over it fills the stack. WinUI
/// raises no Loaded there either, because its layout fails at 250 levels. The element keeps nothing
/// from this. When it enters the tree again, it waits for Loaded as usual.
fn loaded_is_too_deep(element: &DependencyObject) -> bool {
    std::iter::successors(element.parent(), |element| element.parent()).nth(MAX_HANDLER_ROUNDS as usize).is_some()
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
