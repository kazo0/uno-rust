//! `Microsoft.UI.Xaml.Controls.ItemCollectionTransitionProvider`: the base class an
//! `ItemsRepeater` asks to animate Add, Remove and Move transitions (LAYT-04, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ItemCollectionTransitionProvider.cpp
//!   winui@14364e6c src/controls/dev/Repeater/ItemCollectionTransitionProvider.h
//! Implements: Microsoft.UI.Xaml.Controls.ItemCollectionTransitionProvider
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemCollectionTransitionProvider.cs
//!
//! `QueueTransition(transition)` batches transitions until the next `CompositionTarget.Rendering`
//! (`add_rendering_handler`, 07-11). When that frame fires the provider calls
//! `StartTransitions` with the transitions the app wants animated (`ShouldAnimate` ->
//! `ShouldAnimateCore`), then raises `TransitionCompleted` for every transition that was not
//! started and starts a 5-second keep-alive timer while any started transition has not yet
//! completed, so `ItemCollectionTransitionProgress::Complete()` can still reach the provider.
//! A batch whose transitions are all unstarted is released immediately.
//!
//! `ShouldAnimateCore` and `StartTransitions` are the overridables an app subclass supplies in
//! an [`ItemCollectionTransitionProviderOverrides`] table on its `ClassVTable::overrides` slot
//! (read through `overrides_chain`, most derived first). The WinUI base cores throw
//! `hresult_not_implemented`; the port has no exception channel, so they return false / do
//! nothing. The base provider is subclassed with [`ItemCollectionTransitionProvider::create_derived`].
//!
//! No class-data borrow is held across an override, the `Rendering` callback or a
//! `TransitionCompleted` handler (ADR 0003, T-07-53): every batch map access is a short
//! `class_data` call and transitions are cloned out before callouts. Dropping a provider
//! (including when its repeater is released, T-07-52) unsubscribes its `Rendering` handler,
//! stops its keep-alive timers and releases the transitions it still held.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_dispatch::DispatcherTimer;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_ITEMCOLLECTIONTRANSITIONPROVIDER_TRANSITIONCOMPLETED,
    TYPE_ITEMCOLLECTIONTRANSITIONPROVIDER,
};
use uno_props::events::{
    EventIndex, HandlerToken, ReleaseFn, RoutedEventArgs, RoutedEventHandlerFn, add_handler_record,
    raise_direct_event, remove_handler_record,
};
use uno_props::{ClassVTable, DependencyObject};

use crate::composition_target::{self, RenderingToken};
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::repeater::item_collection_transition::ItemCollectionTransition;
use crate::repeater::item_collection_transition_completed_event_args::ItemCollectionTransitionCompletedEventArgs;

/// `ShouldAnimateCore(transition)`.
pub type ShouldAnimateCoreFn =
    fn(provider: &DependencyObject, transition: &Strong<DependencyObject>) -> bool;
/// `StartTransitions(transitions)`: the transitions to animate, in queue order.
pub type StartTransitionsFn = fn(provider: &DependencyObject, transitions: &[Strong<DependencyObject>]);

/// The overridables of `ItemCollectionTransitionProvider`. A `None` slot inherits the base
/// class's.
pub struct ItemCollectionTransitionProviderOverrides {
    pub should_animate_core: Option<ShouldAnimateCoreFn>,
    pub start_transitions: Option<StartTransitionsFn>,
}

impl ItemCollectionTransitionProviderOverrides {
    /// A table that overrides nothing (subclasses name their slots and finish with
    /// `..ItemCollectionTransitionProviderOverrides::NONE`).
    pub const NONE: ItemCollectionTransitionProviderOverrides =
        ItemCollectionTransitionProviderOverrides {
            should_animate_core: None,
            start_transitions: None,
        };
}

/// The keep-alive timer interval: `5s` in `TimeSpan` ticks (100 ns each).
const KEEP_ALIVE_TIMER_TICKS: i64 = 50_000_000;

/// A keep-alive timer: `(timer id, timer, batch)`.
type KeepAliveTimer = (u64, Rc<DispatcherTimer>, u32);
/// A keep-alive timer callback context: `(timer id, provider link, batch, timer)`.
type TimerContext = (u64, u64, u32, Rc<DispatcherTimer>);

struct ProviderData {
    /// Id of the provider in the `PROVIDER_LINKS` registry (the `Rendering` callback context).
    link: u64,
    /// The app subclass's state supplied to [`ItemCollectionTransitionProvider::create_derived`].
    ctx: Option<Rc<dyn Any>>,
    /// `m_transitionsBatch`.
    next_batch: u32,
    /// `m_transitionsMap`: every queued transition of each pending batch.
    transitions: Vec<(u32, Vec<Strong<DependencyObject>>)>,
    /// `m_transitionsWithAnimationsMap`: the transitions `ShouldAnimate` accepted, per batch.
    transitions_with_animations: Vec<(u32, Vec<Strong<DependencyObject>>)>,
    /// `m_rendering`: the `CompositionTarget.Rendering` subscription of the open batch.
    rendering_token: Option<RenderingToken>,
    /// `m_keepAliveTimersMap`: the timers of batches awaiting completion.
    keep_alive_timers: Vec<KeepAliveTimer>,
}

thread_local! {
    /// Providers by link id (weak, so the registry never keeps one alive).
    static PROVIDER_LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_PROVIDER_LINK: Cell<u64> = const { Cell::new(1) };
    /// Keep-alive timer callbacks.
    // Thread end: only timers go, which ask for their table with `try_with`.
    static TIMER_CONTEXTS: RefCell<Vec<TimerContext>> = const { RefCell::new(Vec::new()) };
    static NEXT_TIMER_ID: Cell<u64> = const { Cell::new(1) };
}

fn next_link() -> u64 {
    NEXT_PROVIDER_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    })
}

fn provider_for(link: u64) -> Option<Strong<DependencyObject>> {
    PROVIDER_LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(id, _)| *id == link)
            .and_then(|(_, provider)| provider.upgrade())
    })
}

fn default_should_animate_core(
    _provider: &DependencyObject,
    _transition: &Strong<DependencyObject>,
) -> bool {
    // WinUI throws hresult_not_implemented.
    false
}

fn default_start_transitions(
    _provider: &DependencyObject,
    _transitions: &[Strong<DependencyObject>],
) {
    // WinUI throws hresult_not_implemented.
}

static DEFAULT_ITEM_COLLECTION_TRANSITION_PROVIDER_OVERRIDES:
    ItemCollectionTransitionProviderOverrides = ItemCollectionTransitionProviderOverrides {
    should_animate_core: Some(default_should_animate_core),
    start_transitions: Some(default_start_transitions),
};

static ITEM_COLLECTION_TRANSITION_PROVIDER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMCOLLECTIONTRANSITIONPROVIDER),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_provider),
    overrides: Some(&DEFAULT_ITEM_COLLECTION_TRANSITION_PROVIDER_OVERRIDES),
    drain_class_data: Some(drain_provider),
    ..ClassVTable::EMPTY
};

fn create_provider_object(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
    ctx: Option<Rc<dyn Any>>,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    let link = next_link();
    PROVIDER_LINKS.with(|links| links.borrow_mut().push((link, object.downgrade())));
    object.set_class_data(ProviderData {
        link,
        ctx,
        next_batch: 0,
        transitions: Vec::new(),
        transitions_with_animations: Vec::new(),
        rendering_token: None,
        keep_alive_timers: Vec::new(),
    });
    object
}

fn create_provider(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_provider_object(type_index, &ITEM_COLLECTION_TRANSITION_PROVIDER_VTABLE, None)
}

fn drain_provider(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let Some((link, token, timers, transitions)) = object.class_data_mut::<ProviderData, _>(|data| {
        let token = data.rendering_token.take();
        let timers: Vec<Rc<DispatcherTimer>> =
            data.keep_alive_timers.drain(..).map(|(_, timer, _)| timer).collect();
        let transitions: Vec<Strong<DependencyObject>> = data
            .transitions
            .drain(..)
            .flat_map(|(_, list)| list)
            .chain(data.transitions_with_animations.drain(..).flat_map(|(_, list)| list))
            .collect();
        (data.link, token, timers, transitions)
    }) else {
        return;
    };
    if let Some(token) = token {
        composition_target::remove_rendering_handler(token);
    }
    for timer in timers {
        let _ = timer.stop();
    }
    out.extend(transitions);
    TIMER_CONTEXTS.try_with(|contexts| {
        contexts.borrow_mut().retain(|(_, provider_link, ..)| *provider_link != link);
    }).ok();
    PROVIDER_LINKS.try_with(|links| links.borrow_mut().retain(|(id, _)| *id != link)).ok();
}

/// Removes the batch `batch` from `map` and returns its transitions.
fn take_batch(
    map: &mut Vec<(u32, Vec<Strong<DependencyObject>>)>,
    batch: u32,
) -> Vec<Strong<DependencyObject>> {
    match map.iter().position(|(id, _)| *id == batch) {
        Some(position) => map.remove(position).1,
        None => Vec::new(),
    }
}

/// `OnRendering` (`ItemCollectionTransitionProvider.cpp:133-167`): starts the batch's animated
/// transitions, then raises `TransitionCompleted` for every transition that was not started.
fn on_rendering(ctx: usize, _rendering_time_ns: u64) {
    let Some(provider) = provider_for(ctx as u64) else {
        return;
    };
    let Some(batch) = provider.class_data_mut::<ProviderData, _>(|data| {
        if let Some(token) = data.rendering_token.take() {
            composition_target::remove_rendering_handler(token);
        }
        data.next_batch
    }) else {
        return;
    };
    let with_animations = provider
        .class_data_mut::<ProviderData, _>(|data| {
            take_batch(&mut data.transitions_with_animations, batch)
        })
        .unwrap_or_default();
    if !with_animations.is_empty() {
        ItemCollectionTransitionProvider::start_transitions(&provider, &with_animations);
    }
    let transitions = provider
        .class_data::<ProviderData, _>(|data| {
            data.transitions
                .iter()
                .find(|(id, _)| *id == batch)
                .map(|(_, list)| list.clone())
        })
        .flatten()
        .unwrap_or_default();
    let mut keep_alive_required = false;
    for transition in &transitions {
        if ItemCollectionTransition::has_started(transition) {
            keep_alive_required = true;
        } else {
            ItemCollectionTransitionProvider::notify_transition_completed(&provider, transition);
        }
    }
    if keep_alive_required {
        start_new_keep_alive_timer(&provider, batch);
    } else {
        clean_transitions_batch(&provider, batch);
    }
}

/// `StartNewKeepAliveTimer` (`:169-186`): delays releasing the batch's transitions 5 seconds so
/// `ItemCollectionTransitionProgress::Complete()` can still reach the provider.
fn start_new_keep_alive_timer(provider: &DependencyObject, batch: u32) {
    let Some(link) = provider.class_data::<ProviderData, _>(|data| data.link) else {
        return;
    };
    let timer_id = NEXT_TIMER_ID.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    let timer = Rc::new(DispatcherTimer::new());
    let _ = timer.set_interval(KEEP_ALIVE_TIMER_TICKS);
    timer.add_tick(
        on_keep_alive_timer_tick,
        std::ptr::without_provenance_mut::<c_void>(timer_id as usize),
    );
    TIMER_CONTEXTS.with(|contexts| {
        contexts.borrow_mut().push((timer_id, link, batch, Rc::clone(&timer)));
    });
    provider.class_data_mut::<ProviderData, _>(|data| {
        data.keep_alive_timers.push((timer_id, Rc::clone(&timer), batch));
    });
    // An error means no dispatcher on this thread: nothing can tick, as in WinUI without one.
    let _ = timer.start();
}

/// `OnKeepAliveTimerTick` (`:112-131`): the batch's transitions are released.
extern "C" fn on_keep_alive_timer_tick(ctx: *mut c_void) {
    let timer_id = ctx.addr() as u64;
    let entry = TIMER_CONTEXTS.with(|contexts| {
        let mut contexts = contexts.borrow_mut();
        let position = contexts.iter().position(|(id, ..)| *id == timer_id)?;
        Some(contexts.remove(position))
    });
    let Some((_, link, batch, timer)) = entry else {
        return;
    };
    let _ = timer.stop();
    let Some(provider) = provider_for(link) else {
        return;
    };
    clean_transitions_batch(&provider, batch);
    provider.class_data_mut::<ProviderData, _>(|data| {
        data.keep_alive_timers.retain(|(id, ..)| *id != timer_id);
    });
}

/// `CleanTransitionsBatch` (`:96-102`).
fn clean_transitions_batch(provider: &DependencyObject, batch: u32) {
    provider.class_data_mut::<ProviderData, _>(|data| {
        data.transitions_with_animations.retain(|(id, _)| *id != batch);
        data.transitions.retain(|(id, _)| *id != batch);
    });
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemCollectionTransitionProvider`.
pub struct ItemCollectionTransitionProvider;

impl ItemCollectionTransitionProvider {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEM_COLLECTION_TRANSITION_PROVIDER_VTABLE
    }

    /// `ItemCollectionTransitionProvider()`: a base provider whose overrides do nothing.
    pub fn create() -> Strong<DependencyObject> {
        create_provider(TypeIndex(TYPE_ITEMCOLLECTIONTRANSITIONPROVIDER))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and carries an
    /// [`ItemCollectionTransitionProviderOverrides`] table; `ctx` is the subclass's state.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        create_provider_object(type_index, vtable, ctx)
    }

    /// The subclass context passed to [`Self::create_derived`].
    pub fn ctx(provider: &DependencyObject) -> Option<Rc<dyn Any>> {
        provider
            .class_data::<ProviderData, _>(|data| data.ctx.clone())
            .flatten()
    }

    /// Whether `object` is an `ItemCollectionTransitionProvider` (or derived).
    pub fn is_provider(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_ITEMCOLLECTIONTRANSITIONPROVIDER), object.type_index())
    }

    /// `QueueTransition(transition)` (`:28-76`): opens a batch and subscribes to
    /// `CompositionTarget.Rendering` on the first transition, asks `ShouldAnimate` and records
    /// the transition for the batch.
    pub fn queue_transition(
        provider: &DependencyObject,
        transition: &Strong<DependencyObject>,
    ) {
        let (uses_new_batch, batch) = provider
            .class_data_mut::<ProviderData, _>(|data| {
                let uses_new_batch = data.rendering_token.is_none();
                if uses_new_batch {
                    data.next_batch += 1;
                    let token = composition_target::add_rendering_handler(
                        on_rendering,
                        data.link as usize,
                    );
                    data.rendering_token = Some(token);
                }
                (uses_new_batch, data.next_batch)
            })
            .unwrap_or((false, 0));
        let should_animate = crate::scrolling::scroll_bar::animations_enabled()
            && Self::should_animate(provider, transition);
        if should_animate {
            if uses_new_batch {
                provider.class_data_mut::<ProviderData, _>(|data| {
                    data.transitions_with_animations.push((batch, Vec::new()));
                });
            }
            provider.class_data_mut::<ProviderData, _>(|data| {
                if let Some((_, list)) = data
                    .transitions_with_animations
                    .iter_mut()
                    .find(|(id, _)| *id == batch)
                {
                    list.push(transition.clone());
                }
            });
        }
        if uses_new_batch {
            provider.class_data_mut::<ProviderData, _>(|data| {
                data.transitions.push((batch, Vec::new()));
            });
        }
        provider.class_data_mut::<ProviderData, _>(|data| {
            if let Some((_, list)) = data.transitions.iter_mut().find(|(id, _)| *id == batch) {
                list.push(transition.clone());
            }
        });
    }

    /// `ShouldAnimate(transition)` (`:78-81`): dispatches to the subclass's `ShouldAnimateCore`.
    pub fn should_animate(
        provider: &DependencyObject,
        transition: &Strong<DependencyObject>,
    ) -> bool {
        Self::should_animate_core(provider, transition)
    }

    /// `ShouldAnimateCore(transition)` (overridable): false on the base provider.
    pub fn should_animate_core(
        provider: &DependencyObject,
        transition: &Strong<DependencyObject>,
    ) -> bool {
        provider
            .class()
            .overrides_chain::<ItemCollectionTransitionProviderOverrides>()
            .find_map(|table| table.should_animate_core)
            .is_some_and(|hook| hook(provider, transition))
    }

    /// `StartTransitions(transitions)` (overridable): does nothing on the base provider.
    pub fn start_transitions(
        provider: &DependencyObject,
        transitions: &[Strong<DependencyObject>],
    ) {
        if let Some(hook) = provider
            .class()
            .overrides_chain::<ItemCollectionTransitionProviderOverrides>()
            .find_map(|table| table.start_transitions)
        {
            hook(provider, transitions);
        }
    }

    /// `NotifyTransitionCompleted(transition)` (`:88-91`): raises `TransitionCompleted` with a
    /// fresh `ItemCollectionTransitionCompletedEventArgs` as the event's payload.
    pub(crate) fn notify_transition_completed(
        provider: &DependencyObject,
        transition: &Strong<DependencyObject>,
    ) {
        let args = ItemCollectionTransitionCompletedEventArgs::create(transition);
        let mut routed = RoutedEventArgs::new();
        routed.set_payload(args);
        raise_direct_event(
            provider,
            EventIndex(EVENT_ITEMCOLLECTIONTRANSITIONPROVIDER_TRANSITIONCOMPLETED),
            &mut routed,
        );
    }

    /// Subscribes to `TransitionCompleted` (`EVENT_ITEMCOLLECTIONTRANSITIONPROVIDER_TRANSITIONCOMPLETED`):
    /// the handler's `RoutedEventArgs` payload is the `ItemCollectionTransitionCompletedEventArgs`
    /// (`Strong<DependencyObject>`).
    pub fn add_transition_completed(
        provider: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        add_handler_record(
            provider,
            EventIndex(EVENT_ITEMCOLLECTIONTRANSITIONPROVIDER_TRANSITIONCOMPLETED),
            handler,
            ctx,
            release,
            false,
        )
    }

    /// Unsubscribes a `TransitionCompleted` handler; whether one was removed.
    pub fn remove_transition_completed(provider: &DependencyObject, token: HandlerToken) -> bool {
        remove_handler_record(provider, token).is_some()
    }
}
