//! Uno's in-process direct-manipulation layer: handlers that claim a touch contact before routed
//! pointer events and receive its deltas, inertia and completion on pump time.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/IDirectManipulationHandler.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/DirectManipulation.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/DirectManipulationCollection.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/InputManager.Pointers.ManagedDirectManip.cs
//!
//! WinUI hands touch contacts to the system `DirectManipulation` component, which has no
//! portable source; Uno's managed layer is ported instead (Phase 5 D-12, CONTEXT D-03). It runs
//! inside the one input path: `window_input` offers a pressed contact to handlers registered on
//! the hit element's ancestors (innermost first) before routed dispatch, and once a handler
//! claims it the contact is driven by a `GestureRecognizer` configured with the modes the
//! handler returned. When the manipulation starts (the finger crosses the start threshold), the
//! pointer is stolen from the visual tree exactly as Uno's `CancelPointer` does: `PointerCanceled`
//! is raised on the element under the pointer (or its capture owner), captures are released
//! (`PointerCaptureLost`), and later moves and the release are not dispatched to the tree.
//!
//! **Inertia** is the Phase 5 `InertiaProcessor`'s pump-time `DispatcherTimer` (never a clock, no
//! thread): `on_inertia_starting` lets a handler claim the coast, inertial deltas go to the
//! claimer, and `on_completed` fires when the recognizer completes. A new press force-completes
//! any inertial manipulation sharing a handler (`CompleteInertialForHandler`).
//!
//! **Handoff.** Every handler registered on the hit element and its ancestors that returns a
//! non-empty `ManipulationModes` from `on_starting` is on the manipulation. Each non-inertial
//! `on_delta` receives the remainder the previous (inner) handler did not consume, and
//! `on_inertia_starting` sees whether an inner handler already claimed the inertia — the seam
//! scroll chaining (07-25) uses.
//!
//! **Safety (T-07-18, ADR 0003).** Handlers live in a thread-local registry keyed by never-reused
//! ids and hold their element only through a `Weak` reference; the handler snapshot is copied out
//! before any callback runs, no registry borrow is held across a callback, and no borrow of the
//! root's input state is held while a handler runs. Events arrive through `window_input`, which
//! validates them first (`InputEvent::validate`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_void;
use std::rc::{Rc, Weak as RcWeak};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_host::input_event::{
    InputEvent, InputKind, UNO_INPUT_FLAG_BARREL, UNO_INPUT_FLAG_ERASER,
    UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_input::gesture_recognizer::{GestureEvent, GestureRecognizer};
use uno_input::gesture_settings::GestureSettings;
use uno_input::manipulation_types::{ManipulationDelta, ManipulationVelocities};
use uno_input::pointer_sample::{DeviceType, PointerSample};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{EVENT_UIELEMENT_POINTERCANCELED, PROP_UIELEMENT_MANIPULATIONMODE};
use uno_props::events::{EventIndex, RoutedEventArgs};
use uno_props::{DependencyObject, Value};
use uno_types::Point;

use crate::content_root::{ContentRoot, ContentRootState, root_state_for_element};
use crate::event_manager::raise_routed_event;
use crate::gesture_input::FeedKind;
use crate::hit_test::top_most_element_at;
use crate::input_manager::InputResult;
use crate::pointer::{
    Pointer, PointerDeviceType, PointerPoint, PointerPointProperties, PointerRoutedEventArgs,
};
use crate::pointer_input::can_receive;

pub(crate) mod direct_manipulation_collection;

pub(crate) use direct_manipulation_collection::DirectManipulationCollection;

/// `Microsoft.UI.Xaml.Input.ManipulationModes`: the flags a handler returns from `on_starting`
/// (and the element's `UIElement.ManipulationMode`).
pub type ManipulationModes = u64;

pub const MANIPULATION_MODE_NONE: ManipulationModes = 0;
pub const MANIPULATION_MODE_TRANSLATE_X: ManipulationModes = 1;
pub const MANIPULATION_MODE_TRANSLATE_Y: ManipulationModes = 2;
pub const MANIPULATION_MODE_TRANSLATE_RAILS_X: ManipulationModes = 4;
pub const MANIPULATION_MODE_TRANSLATE_RAILS_Y: ManipulationModes = 8;
pub const MANIPULATION_MODE_ROTATE: ManipulationModes = 16;
pub const MANIPULATION_MODE_SCALE: ManipulationModes = 32;
pub const MANIPULATION_MODE_TRANSLATE_INERTIA: ManipulationModes = 64;
pub const MANIPULATION_MODE_ROTATE_INERTIA: ManipulationModes = 128;
pub const MANIPULATION_MODE_SCALE_INERTIA: ManipulationModes = 256;
pub const MANIPULATION_MODE_SYSTEM: ManipulationModes = 65536;
pub const MANIPULATION_MODE_ALL: ManipulationModes = 65535;

/// Identifies a registered direct-manipulation handler; ids are never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DmHandlerId(u64);

impl DmHandlerId {
    /// The raw never-reused id.
    pub fn id(self) -> u64 {
        self.0
    }
}

/// The contact offered to a handler's `on_starting` before routed pointer dispatch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DmContact {
    /// The host pointer id.
    pub pointer_id: u32,
    /// The pointer device kind.
    pub device: PointerDeviceType,
    /// The contact position in window coordinates.
    pub position: Point,
}

/// One delta offered to a handler's `on_delta` (`ManipulationUpdatedEventArgs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DmDeltaArgs {
    /// Position in window coordinates.
    pub position: Point,
    /// The delta to consume (the previous handler's unconsumed remainder).
    pub delta: ManipulationDelta,
    /// Cumulative translation since the manipulation started.
    pub cumulative: ManipulationDelta,
    /// Current velocities.
    pub velocities: ManipulationVelocities,
    /// Whether this delta is an inertial coast tick.
    pub is_inertial: bool,
    /// The input time of the sample that produced the delta, in microseconds
    /// (`Manipulation.CurrentTimestampInMicroseconds`); the last input sample's for inertial ticks.
    pub timestamp_us: u64,
}

/// The inertia offered to a handler's `on_inertia_starting`
/// (`ManipulationInertiaStartingEventArgs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DmInertiaStartingArgs {
    /// Position in window coordinates.
    pub position: Point,
    /// The last delta before the release.
    pub delta: ManipulationDelta,
    /// Cumulative translation since the manipulation started.
    pub cumulative: ManipulationDelta,
    /// The release velocities.
    pub velocities: ManipulationVelocities,
    /// The release's input time, in microseconds (`Manipulation.CurrentTimestampInMicroseconds`).
    pub timestamp_us: u64,
}

/// The completion passed to a handler's `on_completed` (`ManipulationCompletedEventArgs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DmCompletedArgs {
    /// Position in window coordinates.
    pub position: Point,
    /// Cumulative translation since the manipulation started.
    pub cumulative: ManipulationDelta,
    /// The final velocities.
    pub velocities: ManipulationVelocities,
    /// Whether the manipulation completed on inertia.
    pub is_inertial: bool,
}

/// `IDirectManipulationHandler` as a static table of function pointers plus a context.
///
/// `on_starting` is offered a pressed contact and returns the `ManipulationModes` it claims
/// (`MANIPULATION_MODE_NONE` declines). `on_delta` consumes part of the delta and returns the
/// unconsumed remainder, which passes to the next registered ancestor handler.
/// `on_inertia_starting` is offered the coast (`is_handled` says whether an inner handler already
/// claimed it) and returns whether it claims it; the first claimer owns the inertial deltas.
/// `on_completed` is called when the manipulation completes or is cancelled.
/// `on_inertia_interrupted`, when set, is offered a press before `on_starting` and returns whether
/// it stopped this handler's coast (Uno's `CanAddPointerAt`/`OnInertiaInterrupted` resume path,
/// 07-25): that press only stops the content and is not routed to the tree.
#[derive(Clone, Copy)]
pub struct DirectManipulationHandlerFns {
    pub on_starting:
        fn(ctx: usize, element: &DependencyObject, contact: &DmContact) -> ManipulationModes,
    pub on_delta: fn(ctx: usize, args: &DmDeltaArgs) -> ManipulationDelta,
    pub on_inertia_starting:
        fn(ctx: usize, args: &DmInertiaStartingArgs, is_handled: bool) -> bool,
    pub on_completed: fn(ctx: usize, args: Option<&DmCompletedArgs>),
    pub on_inertia_interrupted: Option<fn(ctx: usize, contact: &DmContact) -> bool>,
}

struct HandlerEntry {
    id: u64,
    element: Weak<DependencyObject>,
    fns: DirectManipulationHandlerFns,
    ctx: usize,
}

static NEXT_HANDLER_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_DM_KEY: AtomicUsize = AtomicUsize::new(1);

thread_local! {
    /// Registered handlers, in registration order.
    static HANDLERS: RefCell<Vec<HandlerEntry>> = const { RefCell::new(Vec::new()) };
    /// Active direct-manipulation key -> the content root that owns it (for the timer notify).
    static DM_ROOTS: RefCell<HashMap<usize, RcWeak<ContentRootState>>> =
        RefCell::new(HashMap::new());
    /// Keys whose dispatcher work item is already queued.
    static NOTIFY_QUEUED: RefCell<HashSet<usize>> = RefCell::new(HashSet::new());
}

/// Registers `fns` on `element`: a pressed contact over the element (or its descendants) offers
/// `fns.on_starting` the contact before routed pointer events.
pub(crate) fn register_handler(
    element: &Strong<DependencyObject>,
    fns: DirectManipulationHandlerFns,
    ctx: usize,
) -> DmHandlerId {
    let id = NEXT_HANDLER_ID.fetch_add(1, Ordering::Relaxed);
    HANDLERS.with(|handlers| {
        handlers.borrow_mut().push(HandlerEntry {
            id,
            element: element.downgrade(),
            fns,
            ctx,
        });
    });
    DmHandlerId(id)
}

/// Removes the handler `id` names; an unknown or already removed id is ignored.
pub(crate) fn unregister_handler(id: DmHandlerId) {
    // A ScrollViewer dropped during thread teardown (a pending Loaded event) must not abort the
    // process: the registry is already gone.
    let _ = HANDLERS.try_with(|handlers| {
        handlers.borrow_mut().retain(|entry| entry.id != id.0);
    });
}

/// The ids of handlers registered on `element` that are still alive.
fn handlers_for_element(element: &DependencyObject) -> Vec<DmHandlerId> {
    HANDLERS.with(|handlers| {
        handlers
            .borrow()
            .iter()
            .filter_map(|entry| {
                let owner = entry.element.upgrade()?;
                std::ptr::eq(&*owner, element).then_some(DmHandlerId(entry.id))
            })
            .collect()
    })
}

/// The element address a handler is registered on, if the handler still exists.
fn handler_owner_address(id: DmHandlerId) -> Option<usize> {
    HANDLERS.with(|handlers| {
        let handlers = handlers.borrow();
        let entry = handlers.iter().find(|entry| entry.id == id.0)?;
        let owner = entry.element.upgrade()?;
        Some(&*owner as *const DependencyObject as usize)
    })
}

/// The `(fns, ctx)` for one handler id, copied out of the registry (no borrow held).
fn snapshot_handler(id: DmHandlerId) -> Option<(DirectManipulationHandlerFns, usize)> {
    HANDLERS.with(|handlers| {
        handlers
            .borrow()
            .iter()
            .find(|entry| entry.id == id.0)
            .map(|entry| (entry.fns, entry.ctx))
    })
}

/// The `(id, fns, ctx)` for a list of handler ids, copied into a local list before any callback
/// runs (ADR 0003).
fn snapshot_handlers(
    ids: &[DmHandlerId],
) -> Vec<(DmHandlerId, DirectManipulationHandlerFns, usize)> {
    HANDLERS.with(|handlers| {
        let handlers = handlers.borrow();
        ids.iter()
            .filter_map(|id| {
                handlers
                    .iter()
                    .find(|entry| entry.id == id.0)
                    .map(|entry| (*id, entry.fns, entry.ctx))
            })
            .collect()
    })
}

/// `ManipulationModesExtensions.ToGestureSettings`: the recogniser settings the modes select.
fn manipulation_modes_to_settings(mode: ManipulationModes) -> GestureSettings {
    let mut settings = GestureSettings::NONE;
    if mode & MANIPULATION_MODE_TRANSLATE_X != 0 {
        settings |= GestureSettings::MANIPULATION_TRANSLATE_X;
    }
    if mode & MANIPULATION_MODE_TRANSLATE_Y != 0 {
        settings |= GestureSettings::MANIPULATION_TRANSLATE_Y;
    }
    if mode & MANIPULATION_MODE_TRANSLATE_RAILS_X != 0 {
        settings |= GestureSettings::MANIPULATION_TRANSLATE_RAILS_X;
    }
    if mode & MANIPULATION_MODE_TRANSLATE_RAILS_Y != 0 {
        settings |= GestureSettings::MANIPULATION_TRANSLATE_RAILS_Y;
    }
    if mode & MANIPULATION_MODE_ROTATE != 0 {
        settings |= GestureSettings::MANIPULATION_ROTATE;
    }
    if mode & MANIPULATION_MODE_SCALE != 0 {
        settings |= GestureSettings::MANIPULATION_SCALE;
    }
    if mode & MANIPULATION_MODE_TRANSLATE_INERTIA != 0 {
        settings |= GestureSettings::MANIPULATION_TRANSLATE_INERTIA;
    }
    if mode & MANIPULATION_MODE_ROTATE_INERTIA != 0 {
        settings |= GestureSettings::MANIPULATION_ROTATE_INERTIA;
    }
    if mode & MANIPULATION_MODE_SCALE_INERTIA != 0 {
        settings |= GestureSettings::MANIPULATION_SCALE_INERTIA;
    }
    settings
}

/// The element's `ManipulationMode` bits (`System` by default).
fn element_manipulation_mode(element: &DependencyObject) -> ManipulationModes {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_MANIPULATIONMODE)) {
        Value::Enum(value) => value as ManipulationModes,
        Value::I32(value) => value as ManipulationModes,
        _ => MANIPULATION_MODE_SYSTEM,
    }
}

/// Converts a host pointer event into the engine's sample record (the same mapping
/// `gesture_input` uses: a touch/pen contact in contact reports the primary button).
fn sample_from_event(event: &InputEvent<'_>) -> PointerSample {
    let in_contact = event.flags & UNO_INPUT_FLAG_IN_CONTACT != 0;
    let in_contact_primary = in_contact && event.device != uno_host::input_event::PointerDeviceKind::Mouse;
    PointerSample {
        pointer_id: event.pointer_id,
        device: match event.device {
            uno_host::input_event::PointerDeviceKind::Touch => DeviceType::Touch,
            uno_host::input_event::PointerDeviceKind::Pen => DeviceType::Pen,
            uno_host::input_event::PointerDeviceKind::Mouse => DeviceType::Mouse,
        },
        timestamp_us: event.timestamp_ns / 1000,
        position: Point {
            x: event.x,
            y: event.y,
        },
        raw_position: Point {
            x: event.x,
            y: event.y,
        },
        pressure: event.pressure,
        is_in_contact: in_contact,
        is_left_button: event.flags & UNO_INPUT_FLAG_LEFT_BUTTON != 0 || in_contact_primary,
        is_right_button: event.flags & UNO_INPUT_FLAG_RIGHT_BUTTON != 0,
        is_barrel_button: event.flags & UNO_INPUT_FLAG_BARREL != 0,
        is_eraser: event.flags & UNO_INPUT_FLAG_ERASER != 0,
    }
}

/// The pointer fed into the recogniser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DmFeed {
    Down,
    Move,
}

/// `DirectManipulation.States`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DmState {
    Preparing,
    Interacting,
    Inertial,
    Cancelled,
    Completed,
}

/// Uno's `DirectManipulation`: one claimed contact driven by a private `GestureRecognizer`.
pub(crate) struct DirectManipulation {
    key: usize,
    pointer_id: u32,
    state: DmState,
    handlers: Vec<DmHandlerId>,
    recognizer: GestureRecognizer,
    inertia_handler: Option<DmHandlerId>,
    has_started: bool,
    /// The modes the handlers claimed (`_settings`).
    settings: ManipulationModes,
    /// The input time of the last sample fed to the recogniser, in microseconds.
    current_timestamp_us: u64,
    /// The press stopped a coast: the contact never reaches the tree.
    swallowed: bool,
}

impl DirectManipulation {
    fn new(
        key: usize,
        pointer_id: u32,
        handlers: Vec<DmHandlerId>,
        modes: ManipulationModes,
        root_state: &Rc<ContentRootState>,
    ) -> DirectManipulation {
        let mut recognizer = GestureRecognizer::new();
        recognizer.set_gesture_settings(manipulation_modes_to_settings(modes));
        recognizer.set_reports_unquantized_deltas(true);
        recognizer.set_notify(on_dm_notify, key as *mut c_void);
        DM_ROOTS.with(|roots| {
            roots
                .borrow_mut()
                .insert(key, Rc::downgrade(root_state));
        });
        DirectManipulation {
            key,
            pointer_id,
            state: DmState::Preparing,
            handlers,
            recognizer,
            inertia_handler: None,
            has_started: false,
            settings: modes,
            current_timestamp_us: 0,
            swallowed: false,
        }
    }

    fn key(&self) -> usize {
        self.key
    }

    fn is_completed(&self) -> bool {
        self.state == DmState::Completed
    }

    fn is_inertial(&self) -> bool {
        self.state == DmState::Inertial
    }

    fn has_handler(&self, handler: DmHandlerId) -> bool {
        self.handlers.contains(&handler)
    }

    /// `IsTracking`: the manipulation is interested in updates of `pointer_id` (not inertial).
    fn is_tracking(&self, pointer_id: u32) -> bool {
        self.pointer_id == pointer_id
            && matches!(
                self.state,
                DmState::Preparing | DmState::Interacting | DmState::Cancelled
            )
    }

    /// `Cancel`: stops processing the pointer; returns whether the manipulation was active.
    fn cancel(&mut self) -> bool {
        let was_active = matches!(self.state, DmState::Interacting | DmState::Inertial);
        self.state = DmState::Cancelled;
        was_active
    }

    /// `ForceComplete`: completes the recognizer and notifies the handlers (`CompleteInertialForHandler`).
    fn force_complete(&mut self) {
        self.recognizer.complete_gesture();
        let mut events = Vec::new();
        self.recognizer.drain_events(&mut events);
        self.process_events(events);
    }

    /// Uno's `ConflictsWithRequester`: whether cancelling from an element with `requester_modes`
    /// conflicts with this manipulation's in-chain handlers.
    fn conflicts_with(&self, requester_modes: ManipulationModes, chain: &[usize]) -> bool {
        let in_chain = self.handlers.iter().any(|id| {
            handler_owner_address(*id).is_some_and(|address| chain.contains(&address))
        });
        if !in_chain {
            return false;
        }
        let requester_x =
            requester_modes & (MANIPULATION_MODE_TRANSLATE_X | MANIPULATION_MODE_TRANSLATE_RAILS_X)
                != 0;
        let requester_y =
            requester_modes & (MANIPULATION_MODE_TRANSLATE_Y | MANIPULATION_MODE_TRANSLATE_RAILS_Y)
                != 0;
        let requester_multi =
            requester_modes & (MANIPULATION_MODE_SCALE | MANIPULATION_MODE_ROTATE) != 0;
        if !requester_x && !requester_y && !requester_multi {
            return true;
        }
        if requester_multi {
            return true;
        }
        if self.settings & (MANIPULATION_MODE_SCALE | MANIPULATION_MODE_ROTATE) != 0 {
            return true;
        }
        (requester_x && self.settings & MANIPULATION_MODE_TRANSLATE_X != 0)
            || (requester_y && self.settings & MANIPULATION_MODE_TRANSLATE_Y != 0)
    }

    fn feed_and_process(&mut self, kind: DmFeed, sample: PointerSample) {
        self.current_timestamp_us = sample.timestamp_us;
        match kind {
            DmFeed::Down => self.recognizer.process_down_event(sample),
            DmFeed::Move => self.recognizer.process_move_events(&[sample]),
        }
        let mut events = Vec::new();
        self.recognizer.drain_events(&mut events);
        self.process_events(events);
    }

    /// Uno's `TryProcessUp`: a started manipulation completes through the recogniser; any other
    /// live state completes the gesture directly (no pointer is tracked once inertia starts).
    fn feed_up(&mut self, sample: PointerSample) {
        self.current_timestamp_us = sample.timestamp_us;
        if self.state == DmState::Interacting {
            self.recognizer.process_up_event(sample);
        } else if self.state != DmState::Completed {
            self.recognizer.complete_gesture();
        }
        let mut events = Vec::new();
        self.recognizer.drain_events(&mut events);
        self.process_events(events);
        if self.state == DmState::Preparing {
            // The recogniser rejected the press before it started: nothing to notify.
            self.state = DmState::Completed;
        }
    }

    /// Uno's `TryProcessCancel`: completes the gesture unless it already completed.
    fn feed_cancel(&mut self) {
        if self.state != DmState::Completed {
            self.recognizer.complete_gesture();
        }
        let mut events = Vec::new();
        self.recognizer.drain_events(&mut events);
        self.process_events(events);
        if self.state == DmState::Preparing {
            self.state = DmState::Completed;
        }
    }

    fn apply_event_state(&mut self, event: &GestureEvent) {
        match event {
            GestureEvent::ManipulationStarted { .. } if self.state == DmState::Preparing => {
                self.state = DmState::Interacting;
                self.has_started = true;
            }
            GestureEvent::ManipulationInertiaStarting { .. } => self.state = DmState::Inertial,
            GestureEvent::ManipulationCompleted { .. } => self.state = DmState::Completed,
            _ => {}
        }
    }

    /// Delivers the recogniser's events to the handlers, in Uno's `DirectManipulation` order.
    /// Handler snapshots are copied out before any callback runs and no state borrow is held.
    fn process_events(&mut self, events: Vec<GestureEvent>) {
        let mut queue: VecDeque<GestureEvent> = events.into();
        while let Some(event) = queue.pop_front() {
            self.apply_event_state(&event);
            match event {
                GestureEvent::ManipulationUpdated {
                    position,
                    delta,
                    cumulative,
                    velocities,
                    is_inertial,
                    ..
                } => {
                    if is_inertial {
                        // Once inertia starts only the handler that claimed it receives updates.
                        if let Some(handler) = self.inertia_handler
                            && let Some((fns, ctx)) = snapshot_handler(handler)
                        {
                            let args = DmDeltaArgs {
                                position,
                                delta,
                                cumulative,
                                velocities,
                                is_inertial: true,
                                timestamp_us: self.current_timestamp_us,
                            };
                            let _ = (fns.on_delta)(ctx, &args);
                        }
                    } else {
                        // Each handler consumes part of the delta; the remainder passes up.
                        let mut remainder = delta;
                        for (_id, fns, ctx) in snapshot_handlers(&self.handlers) {
                            let args = DmDeltaArgs {
                                position,
                                delta: remainder,
                                cumulative,
                                velocities,
                                is_inertial: false,
                                timestamp_us: self.current_timestamp_us,
                            };
                            remainder = (fns.on_delta)(ctx, &args);
                        }
                    }
                }
                GestureEvent::ManipulationInertiaStarting {
                    position,
                    delta,
                    cumulative,
                    velocities,
                    ..
                } => {
                    let mut is_handled = false;
                    for (id, fns, ctx) in snapshot_handlers(&self.handlers) {
                        let args = DmInertiaStartingArgs {
                            position,
                            delta,
                            cumulative,
                            velocities,
                            timestamp_us: self.current_timestamp_us,
                        };
                        if (fns.on_inertia_starting)(ctx, &args, is_handled) {
                            self.inertia_handler.get_or_insert(id);
                            is_handled = true;
                        }
                    }
                    if !is_handled {
                        // No handler claimed the inertia: complete now so the recogniser's
                        // inertia processor does not fire unclaimed inertial updates.
                        self.recognizer.complete_gesture();
                        let mut more = Vec::new();
                        self.recognizer.drain_events(&mut more);
                        queue.extend(more);
                    }
                }
                GestureEvent::ManipulationCompleted {
                    position,
                    cumulative,
                    velocities,
                    is_inertial,
                    ..
                } => {
                    let args = DmCompletedArgs {
                        position,
                        cumulative,
                        velocities,
                        is_inertial,
                    };
                    for (_id, fns, ctx) in snapshot_handlers(&self.handlers) {
                        (fns.on_completed)(ctx, Some(&args));
                    }
                }
                _ => {}
            }
        }
    }
}

impl Drop for DirectManipulation {
    fn drop(&mut self) {
        let key = self.key;
        let _ = DM_ROOTS.try_with(|roots| {
            roots.borrow_mut().remove(&key);
        });
    }
}

fn take_dm(root_state: &ContentRootState, key: usize) -> Option<DirectManipulation> {
    root_state
        .input_state()
        .borrow_mut()
        .direct_manipulations
        .take(key)
}

/// Puts a checked-out manipulation back unless it completed (completed ones are scavenged).
fn put_dm(root_state: &ContentRootState, manipulation: DirectManipulation) {
    if !manipulation.is_completed() {
        root_state
            .input_state()
            .borrow_mut()
            .direct_manipulations
            .add(manipulation);
    }
}

fn dm_root(key: usize) -> Option<Rc<ContentRootState>> {
    DM_ROOTS.with(|roots| roots.borrow().get(&key).and_then(RcWeak::upgrade))
}

/// The recogniser notify hook (inertia timer ticks): requests a frame while coasting and queues
/// dispatcher work to drain the manipulation's events.
extern "C" fn on_dm_notify(ctx: *mut c_void) {
    let key = ctx as usize;
    let Some(root_state) = dm_root(key) else {
        return;
    };
    let coasting = root_state
        .input_state()
        .borrow()
        .direct_manipulations
        .get_by_key(key)
        .is_some_and(|manip| manip.recognizer.is_coasting());
    if coasting {
        uno_host::services::request_frame(root_state.host_window());
    }
    let enqueue = NOTIFY_QUEUED.with(|queued| queued.borrow_mut().insert(key));
    if !enqueue {
        return;
    }
    let queued = DispatcherQueue::get_for_current_thread().is_some_and(|queue| {
        queue.try_enqueue(
            DispatcherQueuePriority::Normal,
            raise_dm_work,
            key as *mut c_void,
        )
    });
    if !queued {
        NOTIFY_QUEUED.with(|queued| {
            queued.borrow_mut().remove(&key);
        });
        drain_work(&root_state, key);
    }
}

/// The dispatcher work item enqueued by [`on_dm_notify`].
extern "C" fn raise_dm_work(ctx: *mut c_void) {
    let key = ctx as usize;
    NOTIFY_QUEUED.with(|queued| {
        queued.borrow_mut().remove(&key);
    });
    let Some(root_state) = dm_root(key) else {
        return;
    };
    drain_work(&root_state, key);
}

/// Drains and delivers the events the inertia timer queued for `key`.
fn drain_work(root_state: &Rc<ContentRootState>, key: usize) {
    let Some(mut manipulation) = take_dm(root_state, key) else {
        return;
    };
    let mut events = Vec::new();
    manipulation.recognizer.drain_events(&mut events);
    manipulation.process_events(events);
    let coasting = manipulation.recognizer.is_coasting();
    put_dm(root_state, manipulation);
    if coasting {
        uno_host::services::request_frame(root_state.host_window());
    }
}

/// The element address of `element` (used for tree-membership checks).
fn element_address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

/// Raises `PointerCanceled` on the element under the pointer (or its capture owner) and
/// releases the capture (`PointerCaptureLost`), Uno's `CancelPointer` when a direct manipulation
/// starts: from here the manipulation owns the contact.
fn steal_pointer(root: &ContentRoot, event: &InputEvent<'_>) {
    let root_state = root.state();
    let pointer_id = event.pointer_id;
    let point = Point {
        x: event.x,
        y: event.y,
    };
    let device_type = PointerDeviceType::from(event.device);
    let pointer = Pointer {
        pointer_id: pointer_id as i32,
        device_type,
        is_in_contact: event.flags & UNO_INPUT_FLAG_IN_CONTACT != 0,
        is_in_range: event.flags & UNO_INPUT_FLAG_IN_RANGE != 0,
    };
    let current_point = PointerPoint {
        pointer_id: pointer_id as i32,
        device_type,
        timestamp: (event.timestamp_ns / 1000) as i64,
        position: point,
        properties: PointerPointProperties {
            is_canceled: true,
            pressure: event.pressure,
            ..PointerPointProperties::default()
        },
    };
    let capture_owner = root_state
        .input_state()
        .borrow()
        .captures
        .captured_by(pointer_id);
    let source = capture_owner.or_else(|| {
        top_most_element_at(root, point).filter(can_receive)
    });
    let contact: Vec<_> = source.iter().cloned().collect();
    if let Some(source) = source
        && can_receive(&source)
    {
        let mut args = RoutedEventArgs::new();
        args.set_payload(PointerRoutedEventArgs::new(
            pointer,
            event.modifiers,
            current_point,
            vec![current_point],
        ));
        args.set_original_source(Some(source.clone()));
        raise_routed_event(&source, EventIndex(EVENT_UIELEMENT_POINTERCANCELED), &mut args);
    }
    // A hold ends here too: its context request must not follow the pan.
    crate::gesture_input::feed_route(root_state, &contact, FeedKind::Cancel, &pointer, &current_point);
    crate::gesture_input::raise_pending(root_state);
    crate::pointer_capture::release_for_pointer(
        root_state.input_state(),
        root_state.host_window(),
        pointer_id,
        Some(current_point),
        true,
    );
    // The manipulation owns the contact: drop the routed pointer state.
    root_state.input_state().borrow_mut().pointers.remove(&pointer_id);
}

/// Offers a pressed contact to the handlers registered on the hit element and its ancestors
/// (innermost first). The handlers that claim a non-empty `ManipulationModes` share a new
/// `DirectManipulation` driven by the recogniser; the press itself still routes normally, unless
/// it stopped a handler's coast (`on_inertia_interrupted`), in which case it and the rest of the
/// contact are swallowed, as Uno's `BeforePressTryRedirectToManipulations` resume does. Returns
/// whether the press is swallowed.
fn handle_down(root: &ContentRoot, event: &InputEvent<'_>) -> bool {
    let root_state = root.state();
    let point = Point {
        x: event.x,
        y: event.y,
    };
    let Some(hit) = top_most_element_at(root, point) else {
        return false;
    };
    if !can_receive(&hit) {
        return false;
    }
    let contact = DmContact {
        pointer_id: event.pointer_id,
        device: PointerDeviceType::from(event.device),
        position: point,
    };
    // Snapshot the handler table along the ancestor chain before any callback runs.
    let mut entries: Vec<(DmHandlerId, DirectManipulationHandlerFns, usize, Strong<DependencyObject>)> =
        Vec::new();
    let mut current = Some(hit);
    while let Some(element) = current {
        for id in handlers_for_element(&element) {
            if let Some((fns, ctx)) = snapshot_handler(id) {
                entries.push((id, fns, ctx, element.clone()));
            }
        }
        current = element.parent();
    }
    if entries.is_empty() {
        return false;
    }
    let mut swallowed = false;
    for (_id, fns, ctx, _element) in &entries {
        if let Some(interrupt) = fns.on_inertia_interrupted {
            swallowed |= interrupt(*ctx, &contact);
        }
    }
    if swallowed {
        // The press does not reach the gestures, where every other press stops the request.
        crate::context_menu_processor::stop_delayed_request();
    }
    let mut claimed = Vec::new();
    let mut modes = MANIPULATION_MODE_NONE;
    for (id, fns, ctx, element) in &entries {
        let handler_modes = (fns.on_starting)(*ctx, element, &contact);
        if handler_modes != MANIPULATION_MODE_NONE {
            modes |= handler_modes;
            claimed.push(*id);
        }
    }
    if claimed.is_empty() {
        return swallowed;
    }
    // `CompleteInertialForHandler`: a new contact stops any inertial manipulation sharing a
    // claimed handler, so old inertial deltas do not fight the new manipulation's direction.
    let removed: Vec<DirectManipulation> = {
        let input = root_state.input_state();
        let mut state = input.borrow_mut();
        let mut removed = Vec::new();
        for id in &claimed {
            removed.extend(state.direct_manipulations.complete_inertial_for_handler(*id));
        }
        removed
    };
    for mut manipulation in removed {
        manipulation.force_complete();
    }
    let key = NEXT_DM_KEY.fetch_add(1, Ordering::Relaxed);
    let mut manipulation = DirectManipulation::new(
        key,
        event.pointer_id,
        claimed,
        modes,
        root_state,
    );
    manipulation.swallowed = swallowed;
    manipulation.feed_and_process(DmFeed::Down, sample_from_event(event));
    if !manipulation.is_completed() {
        root_state
            .input_state()
            .borrow_mut()
            .direct_manipulations
            .add(manipulation);
    }
    swallowed
}

/// The key of the active manipulation tracking `pointer_id`, scavenging completed ones first.
fn tracking_key(root_state: &ContentRootState, pointer_id: u32) -> Option<usize> {
    let input = root_state.input_state();
    let mut state = input.borrow_mut();
    state.direct_manipulations.scavenge();
    state
        .direct_manipulations
        .get(pointer_id)
        .map(DirectManipulation::key)
}

fn handle_move(root: &ContentRoot, event: &InputEvent<'_>) -> Option<InputResult> {
    let root_state = root.state();
    let key = tracking_key(root_state, event.pointer_id)?;
    let mut manipulation = take_dm(root_state, key)?;
    let was_started = manipulation.has_started;
    // A cancelled manipulation no longer processes moves (Uno `TryProcessMove` only forwards
    // while interacting; the post-dispatch path only feeds while preparing).
    if matches!(manipulation.state, DmState::Preparing | DmState::Interacting) {
        manipulation.feed_and_process(DmFeed::Move, sample_from_event(event));
    }
    if !was_started && manipulation.has_started && !manipulation.swallowed {
        steal_pointer(root, event);
    }
    let redirected = manipulation.has_started || manipulation.swallowed;
    put_dm(root_state, manipulation);
    redirected.then(InputResult::default)
}

fn handle_up(root: &ContentRoot, event: &InputEvent<'_>) -> Option<InputResult> {
    let root_state = root.state();
    let key = tracking_key(root_state, event.pointer_id)?;
    let mut manipulation = take_dm(root_state, key)?;
    manipulation.feed_up(sample_from_event(event));
    let redirected = manipulation.has_started || manipulation.swallowed;
    let coasting = manipulation.is_inertial();
    put_dm(root_state, manipulation);
    if coasting {
        uno_host::services::request_frame(root_state.host_window());
    }
    redirected.then(InputResult::default)
}

fn handle_cancel(root: &ContentRoot, event: &InputEvent<'_>) -> Option<InputResult> {
    let root_state = root.state();
    let key = tracking_key(root_state, event.pointer_id)?;
    let mut manipulation = take_dm(root_state, key)?;
    manipulation.feed_cancel();
    let redirected = manipulation.has_started || manipulation.swallowed;
    put_dm(root_state, manipulation);
    redirected.then(InputResult::default)
}

/// Runs the direct-manipulation layer before the routed pointer dispatch of one `window_input`
/// event. Returns `Some` when the manipulation owns the contact and the routed event must not be
/// dispatched to the visual tree.
pub(crate) fn before_pointer_dispatch(
    root: &ContentRoot,
    event: &InputEvent<'_>,
) -> Option<InputResult> {
    match event.kind {
        InputKind::PointerDown => handle_down(root, event).then(InputResult::default),
        InputKind::PointerMove => handle_move(root, event),
        InputKind::PointerUp => handle_up(root, event),
        InputKind::PointerCancel => handle_cancel(root, event),
        _ => None,
    }
}

/// `UIElement.CancelDirectManipulations`: cancels the managed direct manipulations owned by
/// `element` or any of its ancestors when they conflict with the element's `ManipulationMode`
/// (Uno `InputManager.Pointers.ManagedDirectManip.cs:154`). Returns whether any active
/// manipulation was cancelled.
pub(crate) fn cancel_direct_manipulations(element: &Strong<DependencyObject>) -> bool {
    let Some(root_state) = root_state_for_element(element) else {
        return false;
    };
    let requester_modes = element_manipulation_mode(element);
    let mut chain = Vec::new();
    let mut current = Some(element.clone());
    while let Some(node) = current {
        chain.push(element_address(&node));
        current = node.parent();
    }
    let input = root_state.input_state();
    let mut state = input.borrow_mut();
    state.direct_manipulations.scavenge();
    let mut cancelled = false;
    for manipulation in state.direct_manipulations.instances_mut() {
        if manipulation.conflicts_with(requester_modes, &chain) {
            cancelled |= manipulation.cancel();
        }
    }
    cancelled
}
