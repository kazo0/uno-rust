//! `ListViewBase.ContainerContentChanging` over the `ModernCollectionBasePanel`'s container
//! order (Phase 7 D-23 carry-over, CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_ContainerContentChangingIterator.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBase_Partial_ContainerPhase.cpp (the raise and phase callbacks)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ContainerContentChangingEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Controls.ContainerContentChangingEventArgs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBase.cs
//!
//! Ported:
//! - `ContainerContentChangingIterator` (:24-152): the order phased work visits the panel's
//!   realised range — from the first visible container toward the end of the cache in the
//!   panning direction, then back from the first visible container to the start of the cache
//!   (reversed when panning backward) — [`container_content_changing_order`].
//! - `ContainerContentChanging` (`ListViewBase_Partial_ContainerPhase.cpp`): raised with phase
//!   0 when a container is prepared for an item and with `InRecycleQueue = true` when its item
//!   is cleared (`RaiseContainerContentChangingOnRecycle`). `RegisterUpdateCallback` queues the
//!   next phase (or the requested one); queued phases run on the next dispatcher tick in the
//!   iterator's order (`BuildTree`), lowest phase first, and a recycled container's pending
//!   phases are dropped.
//!
//! The event args are copied out before any handler or callback runs; no borrow of the
//! pending queue is held across a callback (ADR 0003, T-08-11).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::ManuallyDrop;

use uno_base::{Strong, Weak};
use uno_dispatch::{CoreDispatcherPriority, run_async};
use uno_meta::tables::EVENT_LISTVIEWBASE_CONTAINERCONTENTCHANGING;
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::events::{RoutedEventArgs, raise_direct_event};
use uno_props::{DependencyObject, Value};

use crate::items_control::ItemsControl;
use crate::routed_event::EventIndex;
use crate::virtualization::modern_collection_base_panel::{ModernCollectionBasePanel, with_state};

/// A phase callback registered through `RegisterUpdateCallback`:
/// `(ctx, list_view_base, args)`.
pub type ContainerPhaseCallbackFn =
    extern "C" fn(ctx: *mut c_void, sender: &DependencyObject, args: &mut ContainerContentChangingEventArgs);

/// `Microsoft.UI.Xaml.Controls.ContainerContentChangingEventArgs`, carried in the
/// `RoutedEventArgs` payload of `ContainerContentChanging` and passed to phase callbacks.
pub struct ContainerContentChangingEventArgs {
    item: Value,
    item_index: i32,
    container: Strong<DependencyObject>,
    phase: u32,
    in_recycle_queue: bool,
    handled: bool,
    callback: Option<(u32, ContainerPhaseCallbackFn, usize)>,
}

impl ContainerContentChangingEventArgs {
    /// `Item`.
    pub fn item(&self) -> Value {
        self.item.clone()
    }

    /// `ItemIndex`.
    pub fn item_index(&self) -> i32 {
        self.item_index
    }

    /// `ItemContainer`.
    pub fn item_container(&self) -> Strong<DependencyObject> {
        self.container.clone()
    }

    /// `Phase`.
    pub fn phase(&self) -> u32 {
        self.phase
    }

    /// `InRecycleQueue`.
    pub fn in_recycle_queue(&self) -> bool {
        self.in_recycle_queue
    }

    /// `Handled`.
    pub fn handled(&self) -> bool {
        self.handled
    }

    /// Sets `Handled`.
    pub fn set_handled(&mut self, handled: bool) {
        self.handled = handled;
    }

    /// `RegisterUpdateCallback(callback)`: run `callback` for the next phase.
    pub fn register_update_callback(&mut self, callback: ContainerPhaseCallbackFn, ctx: *mut c_void) {
        self.callback = Some((self.phase + 1, callback, ctx.addr()));
    }

    /// `RegisterUpdateCallback(callbackPhase, callback)`.
    pub fn register_update_callback_with_phase(
        &mut self,
        phase: u32,
        callback: ContainerPhaseCallbackFn,
        ctx: *mut c_void,
    ) {
        self.callback = Some((phase, callback, ctx.addr()));
    }
}

/// Queued phase work: one per container.
struct PhaseWork {
    control: Weak<DependencyObject>,
    container: Weak<DependencyObject>,
    item: Value,
    phase: u32,
    callback: ContainerPhaseCallbackFn,
    ctx: usize,
}

thread_local! {
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static PENDING: ManuallyDrop<RefCell<Vec<PhaseWork>>> = const { ManuallyDrop::new(RefCell::new(Vec::new())) };
    static SCHEDULED: Cell<bool> = const { Cell::new(false) };
}

/// `ContainerContentChangingIterator` order over `index_bases` (`[firstCache, firstVisible,
/// lastVisible, lastCache]`): the item indices phased work visits, nearest the viewport first.
pub fn container_content_changing_order(index_bases: [i32; 4], forward: bool) -> Vec<i32> {
    let [first_cache, first_visible, last_visible, last_cache] = index_bases;
    if last_cache < 0 || first_cache < 0 {
        return Vec::new();
    }
    let visible_start = if first_visible > -1 { first_visible - first_cache } else { 0 };
    let visible_end = if last_visible > -1 { last_visible - first_cache } else { visible_start };
    let cache_end = last_cache - first_cache;
    let size = cache_end + 1;
    (0..size)
        .map(|current| {
            let position = if forward {
                let position = current + visible_start;
                if position > cache_end { cache_end - current } else { position }
            } else {
                let position = visible_end - current;
                if position < 0 { current } else { position }
            };
            first_cache + position
        })
        .collect()
}

/// Returns the args with what the handlers wrote, or `None` when a handler took them away. No callback is
/// known then.
fn raise(
    control: &Strong<DependencyObject>,
    args: ContainerContentChangingEventArgs,
) -> Option<Box<ContainerContentChangingEventArgs>> {
    let mut routed = RoutedEventArgs::new();
    routed.set_payload(args);
    raise_direct_event(control, EventIndex(EVENT_LISTVIEWBASE_CONTAINERCONTENTCHANGING), &mut routed);
    routed.take_payload()?.downcast().ok()
}

fn drop_pending(container: &DependencyObject) {
    // The last reference to an item may run code of the app, so the work is dropped after the borrow.
    let dropped: Vec<PhaseWork> = PENDING.with(|pending| {
        pending
            .borrow_mut()
            .extract_if(.., |work| work.container.upgrade().is_none_or(|other| std::ptr::eq(&*other, container)))
            .collect()
    });
    drop(dropped);
}

fn queue(control: &Strong<DependencyObject>, args: &ContainerContentChangingEventArgs) {
    let Some((phase, callback, ctx)) = args.callback else {
        return;
    };
    drop_pending(&args.container);
    PENDING.with(|pending| {
        pending.borrow_mut().push(PhaseWork {
            control: control.downgrade(),
            container: args.container.downgrade(),
            item: args.item.clone(),
            phase,
            callback,
            ctx,
        });
    });
    if !SCHEDULED.with(|scheduled| scheduled.replace(true)) && !run_async(CoreDispatcherPriority::Low, build_tree, std::ptr::null_mut()) {
        SCHEDULED.with(|scheduled| scheduled.set(false));
    }
}

/// `ListViewBase` container preparation: `ContainerContentChanging` phase 0.
pub(crate) fn on_container_prepared(control: &Strong<DependencyObject>, container: &Strong<DependencyObject>, item: &Value) {
    let index = item_index(control, container, item);
    let args = raise(
        control,
        ContainerContentChangingEventArgs {
            item: item.clone(),
            item_index: index,
            container: container.clone(),
            phase: 0,
            in_recycle_queue: false,
            handled: false,
            callback: None,
        },
    );
    if let Some(args) = args {
        queue(control, &args);
    }
}

/// The container's item index: its mapping, or (while the panel is still preparing a container
/// it has not mapped yet) the item's position in `Items`.
fn item_index(control: &DependencyObject, container: &DependencyObject, item: &Value) -> i32 {
    let index = ItemsControl::index_from_container(control, container);
    if index >= 0 {
        return index;
    }
    crate::selectors::selector::item_values(control)
        .iter()
        .position(|candidate| candidate == item)
        .map_or(-1, |position| position as i32)
}

/// `RaiseContainerContentChangingOnRecycle`: the container's item was cleared.
pub(crate) fn on_container_cleared(control: &Strong<DependencyObject>, container: &Strong<DependencyObject>, item: &Value) {
    drop_pending(container);
    let _ = raise(
        control,
        ContainerContentChangingEventArgs {
            item: item.clone(),
            item_index: -1,
            container: container.clone(),
            phase: 0,
            in_recycle_queue: true,
            handled: false,
            callback: None,
        },
    );
}

/// The item index of `container` in its control, and its position in the host panel's
/// iterator order (containers outside the realised range sort last).
fn order_key(control: &DependencyObject, container: &DependencyObject) -> usize {
    let index = ItemsControl::index_from_container(control, container);
    let Some(panel) = ItemsControl::items_panel_root(control)
        .filter(|panel| ModernCollectionBasePanel::is_modern_collection_base_panel(panel))
    else {
        return index.max(0) as usize;
    };
    let bases = with_state(&panel, |state| state.index_bases).unwrap_or([-1; 4]);
    container_content_changing_order(bases, true)
        .iter()
        .position(|candidate| *candidate == index)
        .unwrap_or(usize::MAX)
}

/// `BuildTree`: runs the queued phases, lowest phase first, in the iterator's order.
extern "C" fn build_tree(_ctx: *mut c_void) {
    SCHEDULED.with(|scheduled| scheduled.set(false));
    process_pending_phases();
}

/// Runs every queued phase callback once (also what the dispatcher tick does). Callbacks that
/// register again are queued for the following tick.
pub fn process_pending_phases() {
    let mut work: Vec<PhaseWork> = PENDING.with(|pending| std::mem::take(&mut *pending.borrow_mut()));
    let mut keyed: Vec<(u32, usize, PhaseWork)> = work
        .drain(..)
        .filter_map(|work| {
            let control = work.control.upgrade()?;
            let container = work.container.upgrade()?;
            Some((work.phase, order_key(&control, &container), work))
        })
        .collect();
    keyed.sort_by_key(|(phase, order, _)| (*phase, *order));
    for (_, _, work) in keyed {
        let (Some(control), Some(container)) = (work.control.upgrade(), work.container.upgrade()) else {
            continue;
        };
        let mut args = ContainerContentChangingEventArgs {
            item_index: item_index(&control, &container, &work.item),
            item: work.item,
            container,
            phase: work.phase,
            in_recycle_queue: false,
            handled: false,
            callback: None,
        };
        if let Some(_nested) = handler_nesting::enter(
            Raised::Text("The handlers of ContainerContentChanging keep calling each other."),
            work.callback as usize,
            work.ctx,
            Some(&control),
            Listener::App,
        ) {
            (work.callback)(std::ptr::without_provenance_mut(work.ctx), &control, &mut args);
        }
        queue(&control, &args);
    }
}
