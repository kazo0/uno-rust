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
//! pointer is stolen from the visual tree as WinUI does (PointerInputProcessor.cpp:395-470):
//! `PointerCanceled`, then `PointerCaptureLost`, on the capture owner or else on the element under
//! the pointer. Uno's `CancelPointer` raises only the second. Later moves and the release are not
//! dispatched to the tree.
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
//! **Two fingers (13-04).** Uno's layer has one contact per manipulation; here a second finger of
//! touch joins the manipulation that its innermost handler already has, and both feed one
//! recogniser, which gives one centre, one pan and one scale. Until the manipulation starts the
//! second finger is only watched (`is_held`), because the recogniser starts at a second press and
//! two overlapping taps would click nothing. The recogniser compares with the places of the
//! presses, so each change of the number of fingers takes a new one (`restart`). A third finger is
//! swallowed.
//!
//! A finger that an inner handler claims has a manipulation of its own, which has the outer handlers too. So
//! two manipulations can move one handler, and each of them ends. `is_still_held` tells the handler that the
//! other one goes on.
//!
//! **Safety (T-07-18, ADR 0003).** Handlers live in a thread-local registry keyed by never-reused
//! ids and hold their element only through a `Weak` reference; the handler snapshot is copied out
//! before any callback runs, no registry borrow is held across a callback, and no borrow of the
//! root's input state is held while a handler runs. Events arrive through `window_input`, which
//! validates them first (`InputEvent::validate`).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_void;
use std::rc::{Rc, Weak as RcWeak};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind as HostDevice, UNO_INPUT_FLAG_BARREL, UNO_INPUT_FLAG_ERASER,
    UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_input::gesture_recognizer::{GestureEvent, GestureRecognizer};
use uno_input::gesture_settings::GestureSettings;
use uno_input::manipulation_types::{ManipulationDelta, ManipulationVelocities, START_TOUCH};
use uno_input::pointer_sample::{DeviceType, PointerSample};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERCANCELED, PROP_UIELEMENT_MANIPULATIONMODE, TYPE_SLIDER, TYPE_THUMB,
};
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::events::{EventIndex, RoutedEventArgs};
use uno_props::{DependencyObject, Value};
use uno_types::Point;

use crate::content_root::{ContentRoot, ContentRootState, root_state_for_element};
use crate::event_manager::raise_routed_event;
use crate::gesture_input::FeedKind;
use crate::hit_test::top_most_element_at;
use crate::input_manager::InputResult;
use crate::scrolling::scroll_velocity_tracker::ScrollVelocityTracker;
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
    /// The fingers that made this movement, 1 or 2. When it changes, `position` jumps from the
    /// finger to the centre of both, or back; the deltas do not.
    pub pointer_count: u32,
    /// The distance between the two fingers in window coordinates, 0 with one.
    pub pointer_distance: f64,
    /// `position` before this movement: without the translation that no handler has used yet.
    pub previous_position: Point,
    /// `pointer_count` and `position` of the last movement that this handler got.
    pub(crate) last: (u32, Point),
    /// What all its handlers claimed: on any other axis the recogniser reports no movement.
    pub(crate) claimed_modes: ManipulationModes,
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
    /// The manipulation, for [`is_cancelled`].
    pub(crate) manipulation: usize,
    /// The speed of the last finger, fitted over the movements that this handler got, in pixels per
    /// millisecond of the window. `None` when they were too few to tell.
    pub(crate) fitted_velocity: Option<(f64, f64)>,
    /// The same for the distance of two fingers, until the first one left.
    pub(crate) distance_speed: Option<f64>,
    /// The fingers of another manipulation are still on this handler, so its gesture goes on.
    pub(crate) is_still_held: bool,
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
    /// Whether the system or the app ended it, and not the fingers. Nothing glides out then.
    pub is_cancelled: bool,
    /// The input time of the last sample, in microseconds.
    pub timestamp_us: u64,
    /// As in [`DmInertiaStartingArgs`].
    pub(crate) distance_speed: Option<f64>,
    pub(crate) is_still_held: bool,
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
    /// Every manipulation by its key, also the one whose handlers run.
    static DM_RECORDS: RefCell<HashMap<usize, Rc<DmRecord>>> = RefCell::new(HashMap::new());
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
    let in_contact_primary = in_contact && event.device != HostDevice::Mouse;
    PointerSample {
        pointer_id: event.pointer_id,
        device: match event.device {
            HostDevice::Touch => DeviceType::Touch,
            HostDevice::Pen => DeviceType::Pen,
            HostDevice::Mouse => DeviceType::Mouse,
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

/// What a manipulation is, apart from its fingers. A call from inside an event of the gesture finds it
/// too, while the manipulation is out of its collection.
struct DmRecord {
    root: RcWeak<ContentRootState>,
    handlers: Vec<DmHandlerId>,
    /// The modes the handlers claimed (`_settings`).
    settings: ManipulationModes,
    state: Cell<DmState>,
    is_cancelled: Cell<bool>,
}

impl DmRecord {
    /// `Cancel`: stops processing the pointer; returns whether the manipulation was active.
    fn cancel(&self) -> bool {
        let state = self.state.get();
        if state != DmState::Completed {
            self.state.set(DmState::Cancelled);
            self.is_cancelled.set(true);
        }
        matches!(state, DmState::Interacting | DmState::Inertial)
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
}

/// The movements that one handler got from one manipulation (Uno `_velocityTracker`, which the
/// ScrollContentPresenter has there). Two manipulations that move one handler have one each.
struct HandlerTrack {
    handler: DmHandlerId,
    /// The places of the last finger.
    velocity: ScrollVelocityTracker,
    /// The distance of two fingers, as its first coordinate.
    distance: ScrollVelocityTracker,
    last: (u32, Point),
}

/// One finger of a manipulation.
#[derive(Clone, Copy)]
struct Contact {
    press: InputEvent<'static>,
    last: InputEvent<'static>,
    /// Its press is not fed to the recogniser: the second finger, until the manipulation starts.
    is_held: bool,
    /// The press stopped a coast: the contact never reaches the tree.
    is_swallowed: bool,
    /// Pressed on a `Thumb` or a `Slider` below the handler, which follows it until the
    /// manipulation starts.
    is_on_dragged_control: bool,
    /// The host took the pointer away (`PointerCaptureLost`). It may never hear of this finger
    /// again, so no other joins it, until it moves.
    is_lost: bool,
}

impl Contact {
    fn new(event: &InputEvent<'_>, is_swallowed: bool, is_on_dragged_control: bool) -> Contact {
        let press = InputEvent::new(event.kind, event.timestamp_ns)
            .with_pointer(event.pointer_id, event.device, event.x, event.y)
            .with_flags(event.flags)
            .with_modifiers(event.modifiers)
            .with_pressure(event.pressure);
        Contact {
            press,
            last: press,
            is_held: false,
            is_swallowed,
            is_on_dragged_control,
            is_lost: false,
        }
    }

    fn id(&self) -> u32 {
        self.press.pointer_id
    }

    /// Takes over the place and the time of `event`, which may be the release: the finger still
    /// counts as down.
    fn follow(&mut self, event: &InputEvent<'_>) {
        self.last.x = event.x;
        self.last.y = event.y;
        self.last.timestamp_ns = event.timestamp_ns;
        self.last.modifiers = event.modifiers;
        self.is_lost = false;
    }
}

/// Two fingers are fed; `DirectManipulationCollection::ignored` has the ids of the others.
const MAX_CONTACTS: usize = 2;

/// Uno's `DirectManipulation`: the claimed contacts driven by a private `GestureRecognizer`.
pub(crate) struct DirectManipulation {
    key: usize,
    record: Rc<DmRecord>,
    /// The fingers, in the order of their presses; empty once the last one left.
    contacts: Vec<Contact>,
    /// The distance between the two fingers when the second one was pressed.
    distance_at_join: f64,
    /// The handlers that its fingers have moved, or tried to.
    moved: Vec<HandlerTrack>,
    recognizer: GestureRecognizer,
    inertia_handler: Option<DmHandlerId>,
    has_started: bool,
    /// The input time of the last sample fed to the recogniser, in microseconds.
    current_timestamp_us: u64,
}

/// A recogniser for the manipulation `key` whose handlers claimed `modes`.
fn new_recognizer(key: usize, modes: ManipulationModes) -> GestureRecognizer {
    let mut recognizer = GestureRecognizer::new();
    recognizer.set_gesture_settings(manipulation_modes_to_settings(modes));
    recognizer.set_reports_unquantized_deltas(true);
    recognizer.set_notify(on_dm_notify, key as *mut c_void);
    recognizer
}

impl DirectManipulation {
    fn new(
        key: usize,
        contact: Contact,
        handlers: Vec<DmHandlerId>,
        modes: ManipulationModes,
        root_state: &Rc<ContentRootState>,
    ) -> DirectManipulation {
        let record = Rc::new(DmRecord {
            root: Rc::downgrade(root_state),
            handlers,
            settings: modes,
            state: Cell::new(DmState::Preparing),
            is_cancelled: Cell::new(false),
        });
        DM_RECORDS.with(|records| records.borrow_mut().insert(key, Rc::clone(&record)));
        DirectManipulation {
            key,
            record,
            contacts: vec![contact],
            distance_at_join: 0.0,
            moved: Vec::new(),
            recognizer: new_recognizer(key, modes),
            inertia_handler: None,
            has_started: false,
            current_timestamp_us: 0,
        }
    }

    fn key(&self) -> usize {
        self.key
    }

    fn state(&self) -> DmState {
        self.record.state.get()
    }

    fn is_completed(&self) -> bool {
        self.state() == DmState::Completed
    }

    fn is_inertial(&self) -> bool {
        self.state() == DmState::Inertial
    }

    fn has_handler(&self, handler: DmHandlerId) -> bool {
        self.record.handlers.contains(&handler)
    }

    /// The app stopped it, maybe just now in an event of the gesture.
    fn is_cancelled(&self) -> bool {
        self.state() == DmState::Cancelled
    }

    fn is_live(&self) -> bool {
        matches!(self.state(), DmState::Preparing | DmState::Interacting)
    }

    /// Whether `handler` is the innermost one of a manipulation by touch that still runs: a new
    /// finger over it takes part, or is one too many.
    fn is_held_by(&self, handler: DmHandlerId) -> bool {
        self.is_live()
            && self.record.handlers.first() == Some(&handler)
            && self
                .contacts
                .iter()
                .all(|contact| contact.press.device == HostDevice::Touch && !contact.is_lost)
    }

    fn track(&self, handler: DmHandlerId) -> Option<&HandlerTrack> {
        self.moved.iter().find(|track| track.handler == handler)
    }

    /// Without the release time: two fingers leave one after the other.
    fn distance_speed(&self, handler: DmHandlerId) -> Option<f64> {
        self.track(handler)?.distance.velocity(None).map(|(speed, _)| speed)
    }

    /// Writes down a movement that `handler` gets. Returns what [`DmDeltaArgs::last`] names.
    fn follow_for(&mut self, handler: DmHandlerId, args: &DmDeltaArgs) -> (u32, Point) {
        let index = self.moved.iter().position(|track| track.handler == handler).unwrap_or_else(|| {
            self.moved.push(HandlerTrack {
                handler,
                velocity: ScrollVelocityTracker::default(),
                distance: ScrollVelocityTracker::default(),
                last: (1, args.position),
            });
            self.moved.len() - 1
        });
        let track = &mut self.moved[index];
        // Input time, not dispatch time.
        let time_ms = args.timestamp_us as f64 / 1000.0;
        if track.last.0 != args.pointer_count {
            // The position jumps between the one finger and the centre of two.
            track.velocity.reset();
            if args.pointer_count > 1 {
                track.distance.reset();
            }
        } else if args.pointer_count == 1 {
            track.velocity.add_position(time_ms, args.position.x, args.position.y);
        }
        if args.pointer_count > 1 {
            track.distance.add_position(time_ms, args.pointer_distance, 0.0);
        }
        std::mem::replace(&mut track.last, (args.pointer_count, args.position))
    }

    /// Whether its fingers are on the content of `handler` and can move it further. One that was
    /// cancelled cannot, nor can a finger of which the host may never say again that it lifts.
    fn holds(&self, handler: DmHandlerId) -> bool {
        self.state() == DmState::Interacting
            && self.track(handler).is_some()
            && self.contacts.iter().any(|contact| !contact.is_lost)
    }

    /// Whether another manipulation [`holds`](Self::holds) `handler`. This one is out of the
    /// collection while its handlers run, and input that comes meanwhile waits.
    fn is_still_held(&self, handler: DmHandlerId) -> bool {
        dm_root(self.key).is_some_and(|root_state| {
            let input = root_state.input_state().borrow();
            input.direct_manipulations.instances().any(|other| other.holds(handler))
        })
    }

    fn is_full(&self) -> bool {
        self.contacts.len() == MAX_CONTACTS
    }

    /// Whether a finger drags a control: a second one would start the manipulation, which takes
    /// the pointer away from the control.
    fn is_dragging_control(&self) -> bool {
        self.state() == DmState::Preparing
            && self.contacts.iter().any(|contact| contact.is_on_dragged_control)
    }

    fn contact_mut(&mut self, pointer_id: u32) -> Option<&mut Contact> {
        self.contacts.iter_mut().find(|contact| contact.id() == pointer_id)
    }

    fn pointer_distance(&self) -> f64 {
        match &self.contacts[..] {
            [first, second] => {
                (first.last.x - second.last.x).hypot(first.last.y - second.last.y)
            }
            _ => 0.0,
        }
    }

    /// Whether one of two fingers, or the distance between them, went as far as one finger goes
    /// to start.
    fn has_reached_start(&self) -> bool {
        let claims = |mode| self.record.settings & mode != 0;
        self.contacts.iter().any(|Contact { press, last, .. }| {
            (claims(MANIPULATION_MODE_TRANSLATE_X)
                && (last.x - press.x).abs() >= START_TOUCH.translate_x)
                || (claims(MANIPULATION_MODE_TRANSLATE_Y)
                    && (last.y - press.y).abs() >= START_TOUCH.translate_y)
        }) || (claims(MANIPULATION_MODE_SCALE)
            && (self.pointer_distance() - self.distance_at_join).abs() >= START_TOUCH.expansion)
    }

    /// Goes on with the fingers that are there now, from where they are: a new recogniser gets
    /// their presses and starts by them, without a movement. No handler hears of it.
    ///
    /// Without rails: a start without a movement has no direction, and the recogniser would lock
    /// the pan to the vertical axis.
    fn restart(&mut self, now_ns: u64) {
        let modes = self.record.settings
            & !(MANIPULATION_MODE_TRANSLATE_RAILS_X | MANIPULATION_MODE_TRANSLATE_RAILS_Y);
        self.recognizer = new_recognizer(self.key, modes);
        self.recognizer.set_starts_at_once(true);
        self.current_timestamp_us = now_ns / 1000;
        for contact in &mut self.contacts {
            contact.is_held = false;
            contact.last.timestamp_ns = now_ns;
            self.recognizer.process_down_event(sample_from_event(&contact.last));
        }
        if let [contact] = &self.contacts[..] {
            self.recognizer.process_move_events(&[sample_from_event(&contact.last)]);
        }
        let mut events = Vec::new();
        self.recognizer.drain_events(&mut events);
        for event in &events {
            self.apply_event_state(event);
        }
    }

    /// One of two fingers left with `event`; the other goes on alone.
    fn remove_contact(&mut self, event: &InputEvent<'_>) {
        let Some(index) =
            self.contacts.iter().position(|contact| contact.id() == event.pointer_id)
        else {
            return;
        };
        if event.kind == InputKind::PointerUp && self.state() == DmState::Interacting {
            // The last movement, which comes with the release.
            self.contacts[index].follow(event);
            let last = sample_from_event(&self.contacts[index].last);
            self.feed_and_process(DmFeed::Move, last);
        }
        let gone = self.contacts.remove(index);
        if self.state() == DmState::Interacting {
            self.restart(event.timestamp_ns);
        } else if self.state() == DmState::Preparing && !gone.is_held {
            // The one that was held is an ordinary first finger now, from its own press on.
            self.contacts[0].is_held = false;
            self.recognizer = new_recognizer(self.key, self.record.settings);
            let press = sample_from_event(&self.contacts[0].press);
            self.feed_and_process(DmFeed::Down, press);
        }
    }

    /// The last finger left: nothing is tracked. Only a coast goes on; what never started ends
    /// without a word.
    fn remove_last_contact(&mut self) {
        self.contacts.clear();
        if self.state() != DmState::Inertial {
            self.record.state.set(DmState::Completed);
        }
    }

    /// `IsTracking`: the manipulation is interested in updates of `pointer_id` (not inertial).
    fn is_tracking(&self, pointer_id: u32) -> bool {
        self.contacts.iter().any(|contact| contact.id() == pointer_id)
            && matches!(
                self.state(),
                DmState::Preparing | DmState::Interacting | DmState::Cancelled
            )
    }

    /// `ForceComplete`: completes the recognizer and notifies the handlers (`CompleteInertialForHandler`).
    fn force_complete(&mut self) {
        self.recognizer.complete_gesture();
        let mut events = Vec::new();
        self.recognizer.drain_events(&mut events);
        self.process_events(events);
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
        if self.state() == DmState::Interacting {
            self.recognizer.process_up_event(sample);
        } else if self.state() != DmState::Completed {
            self.recognizer.complete_gesture();
        }
        let mut events = Vec::new();
        self.recognizer.drain_events(&mut events);
        self.process_events(events);
        self.remove_last_contact();
    }

    /// Uno's `TryProcessCancel`: completes the gesture unless it already completed.
    fn feed_cancel(&mut self) {
        self.record.is_cancelled.set(true);
        if self.state() != DmState::Completed {
            self.recognizer.complete_gesture();
        }
        let mut events = Vec::new();
        self.recognizer.drain_events(&mut events);
        self.process_events(events);
        self.remove_last_contact();
    }

    fn apply_event_state(&mut self, event: &GestureEvent) {
        match event {
            GestureEvent::ManipulationStarted { .. } if self.state() == DmState::Preparing => {
                self.record.state.set(DmState::Interacting);
                self.has_started = true;
            }
            GestureEvent::ManipulationInertiaStarting { .. } if !self.is_cancelled() => {
                self.record.state.set(DmState::Inertial);
            }
            GestureEvent::ManipulationCompleted { .. } => self.record.state.set(DmState::Completed),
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
                GestureEvent::ManipulationUpdated { .. } if self.is_cancelled() => {}
                GestureEvent::ManipulationUpdated {
                    position,
                    delta,
                    cumulative,
                    velocities,
                    is_inertial,
                    ..
                } => {
                    let mut args = DmDeltaArgs {
                        position,
                        delta,
                        cumulative,
                        velocities,
                        is_inertial,
                        timestamp_us: self.current_timestamp_us,
                        pointer_count: self.contacts.len().max(1) as u32,
                        pointer_distance: self.pointer_distance(),
                        previous_position: Point {
                            x: position.x - delta.translation.x,
                            y: position.y - delta.translation.y,
                        },
                        last: (1, position),
                        claimed_modes: self.record.settings,
                    };
                    if is_inertial {
                        // Once inertia starts only the handler that claimed it receives updates.
                        if let Some(handler) = self.inertia_handler
                            && let Some((fns, ctx)) = snapshot_handler(handler)
                            && let Some(_nested) = handler_nesting::enter(
                                Raised::Text("The handlers of DirectManipulation.OnDelta keep calling each other."),
                                fns.on_delta as usize,
                                ctx,
                                None,
                                Listener::Framework,
                            )
                        {
                            let _ = (fns.on_delta)(ctx, &args);
                        }
                    } else {
                        // Each handler consumes part of the delta; the remainder passes up.
                        for (id, fns, ctx) in snapshot_handlers(&self.record.handlers) {
                            if !args.delta.is_empty() {
                                args.last = self.follow_for(id, &args);
                            }
                            if let Some(_nested) = handler_nesting::enter(
                                Raised::Text("The handlers of DirectManipulation.OnDelta keep calling each other."),
                                fns.on_delta as usize,
                                ctx,
                                None,
                                Listener::Framework,
                            ) {
                                args.delta = (fns.on_delta)(ctx, &args);
                            }
                            if self.is_cancelled() {
                                break;
                            }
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
                    // Nothing coasts after a cancel, but every handler hears that the fingers left.
                    let mut is_handled = self.is_cancelled();
                    for (id, fns, ctx) in snapshot_handlers(&self.record.handlers) {
                        let args = DmInertiaStartingArgs {
                            position,
                            delta,
                            cumulative,
                            velocities,
                            timestamp_us: self.current_timestamp_us,
                            manipulation: self.key,
                            fitted_velocity: self.track(id).and_then(|track| {
                                track.velocity.velocity(Some(self.current_timestamp_us as f64 / 1000.0))
                            }),
                            distance_speed: self.distance_speed(id),
                            is_still_held: self.is_still_held(id),
                        };
                        if let Some(_nested) = handler_nesting::enter(
                            Raised::Text("The handlers of DirectManipulation.OnInertiaStarting keep calling each other."),
                            fns.on_inertia_starting as usize,
                            ctx,
                            None,
                            Listener::Framework,
                        ) && (fns.on_inertia_starting)(ctx, &args, is_handled) {
                            self.inertia_handler.get_or_insert(id);
                            is_handled = true;
                        }
                        is_handled |= self.is_cancelled();
                    }
                    if self.inertia_handler.is_none() || self.is_cancelled() {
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
                    for (id, fns, ctx) in snapshot_handlers(&self.record.handlers) {
                        let args = DmCompletedArgs {
                            position,
                            cumulative,
                            velocities,
                            is_inertial,
                            is_cancelled: self.record.is_cancelled.get(),
                            timestamp_us: self.current_timestamp_us,
                            distance_speed: self.distance_speed(id),
                            is_still_held: self.is_still_held(id),
                        };
                        if let Some(_nested) = handler_nesting::enter(
                            Raised::Text("The handlers of DirectManipulation.OnCompleted keep calling each other."),
                            fns.on_completed as usize,
                            ctx,
                            None,
                            Listener::Framework,
                        ) {
                            (fns.on_completed)(ctx, Some(&args));
                        }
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
        let _ = DM_RECORDS.try_with(|records| records.borrow_mut().remove(&key));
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
    DM_RECORDS.with(|records| records.borrow().get(&key).and_then(|record| record.root.upgrade()))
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

/// Raises `PointerCanceled` and `PointerCaptureLost` on the capture owner (or the element under
/// the pointer) and drops the routed pointer state, Uno's `CancelPointer` when a direct
/// manipulation starts: from here the manipulation owns the contact.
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
    crate::pointer_capture::end_taken_pointer(
        root_state.input_state(),
        root_state.host_window(),
        pointer,
        current_point,
    );
}

/// A handler above the pressed element, and what stands between the two.
struct Offer {
    id: DmHandlerId,
    fns: DirectManipulationHandlerFns,
    ctx: usize,
    element: Strong<DependencyObject>,
    /// A `Thumb` or a `Slider` does.
    is_past_control: bool,
    /// An element that [`keeps_its_fingers`] does, and the handler can only stop its coast.
    is_kept: bool,
}

/// What the handlers answered to a press.
#[derive(Default)]
struct Claim {
    handlers: Vec<DmHandlerId>,
    modes: ManipulationModes,
    is_on_dragged_control: bool,
    is_swallowed: bool,
}

impl Claim {
    /// Asks `offers` whether the press stops their coast, and then what they claim of it.
    fn ask(&mut self, offers: &[Offer], contact: &DmContact) {
        for offer in offers {
            if let Some(interrupt) = offer.fns.on_inertia_interrupted
                && let Some(_nested) = handler_nesting::enter(
                    Raised::Text("The handlers of DirectManipulation.OnInertiaInterrupted keep calling each other."),
                    interrupt as usize,
                    offer.ctx,
                    Some(&offer.element),
                    Listener::Framework,
                )
            {
                self.is_swallowed |= interrupt(offer.ctx, contact);
            }
        }
        for offer in offers.iter().filter(|offer| !offer.is_kept) {
            let Some(_nested) = handler_nesting::enter(
                Raised::Text("The handlers of DirectManipulation.OnStarting keep calling each other."),
                offer.fns.on_starting as usize,
                offer.ctx,
                Some(&offer.element),
                Listener::Framework,
            ) else {
                continue;
            };
            let modes = (offer.fns.on_starting)(offer.ctx, &offer.element, contact);
            if modes != MANIPULATION_MODE_NONE {
                if self.handlers.is_empty() {
                    self.is_on_dragged_control = offer.is_past_control;
                }
                self.modes |= modes;
                self.handlers.push(offer.id);
            }
        }
    }
}

/// What a manipulation that already runs means for a new finger over its innermost handler.
#[derive(Clone, Copy)]
enum Running {
    /// The finger takes part in the manipulation with this key.
    Join(usize),
    /// It has two fingers already.
    Full,
}

fn running_manipulation(root_state: &ContentRootState, offer: &Offer) -> Option<Running> {
    let input = root_state.input_state();
    let state = input.borrow();
    let running = || state.direct_manipulations.held_by(offer.id);
    if running().any(DirectManipulation::is_full) {
        return Some(Running::Full);
    }
    running()
        .find(|manipulation| !offer.is_past_control && !manipulation.is_dragging_control())
        .map(|manipulation| Running::Join(manipulation.key()))
}

/// Keeps the press and the rest of its contact from the elements and from every manipulation.
fn ignore_contact(root_state: &ContentRootState, pointer_id: u32) {
    root_state.input_state().borrow_mut().direct_manipulations.ignored.push(pointer_id);
    // The press does not reach the gestures, where every other press stops the request.
    crate::context_menu_processor::stop_delayed_request();
}

/// The second finger of the manipulation `key`. Returns whether the press is swallowed.
fn join(root: &ContentRoot, key: usize, event: &InputEvent<'_>, is_swallowed: bool) -> bool {
    let root_state = root.state();
    let Some(mut manipulation) = take_dm(root_state, key) else {
        return is_swallowed;
    };
    if !manipulation.is_live() {
        // A handler that was asked just now cancelled it.
        put_dm(root_state, manipulation);
        return is_swallowed;
    }
    let mut contact = Contact::new(event, is_swallowed, false);
    contact.is_held = manipulation.state() == DmState::Preparing;
    manipulation.contacts.push(contact);
    manipulation.distance_at_join = manipulation.pointer_distance();
    let is_unrouted = !contact.is_held || is_swallowed;
    if is_unrouted {
        // The press does not reach the gestures, where every other press stops the request.
        crate::context_menu_processor::stop_delayed_request();
    }
    if !contact.is_held {
        manipulation.restart(event.timestamp_ns);
        if !is_swallowed {
            steal_pointer(root, &contact.last);
        }
    }
    put_dm(root_state, manipulation);
    is_unrouted
}

/// Whether `element` keeps its fingers for itself, so that no area above it gets them: its
/// `ManipulationMode` has no System bit (WinUI's `SystemManipulationModes`,
/// InputServices.cpp:4920-4977).
pub(crate) fn keeps_its_fingers(element: &DependencyObject) -> bool {
    element_manipulation_mode(element) & MANIPULATION_MODE_SYSTEM == 0
}

/// Offers a pressed contact to the handlers registered on the hit element and its ancestors
/// (innermost first). The handlers that claim a non-empty `ManipulationModes` share a new
/// `DirectManipulation` driven by the recogniser; the press itself still routes normally, unless
/// it stopped a handler's coast (`on_inertia_interrupted`), in which case it and the rest of the
/// contact are swallowed, as Uno's `BeforePressTryRedirectToManipulations` resume does.
///
/// An element without the System bit in its `ManipulationMode` hands the finger to no handler above
/// it, whichever axis it names. That is WinUI's rule; Uno cancels only what conflicts
/// (`conflicts_with`, which the public `cancel_direct_manipulations` keeps).
///
/// A finger that no handler claims before it comes to one that already has a finger joins that
/// manipulation: nothing is asked of its handlers again. Returns whether the press is swallowed.
fn handle_down(root: &ContentRoot, event: &InputEvent<'_>) -> bool {
    let root_state = root.state();
    // A press without a release before it: the finger that had this id is gone.
    let mut lift = *event;
    lift.kind = InputKind::PointerCancel;
    handle_release(root, &lift);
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
    let mut offers = Vec::new();
    let mut current = Some(hit);
    let mut is_past_control = false;
    let mut is_kept = false;
    while let Some(element) = current {
        for id in handlers_for_element(&element) {
            if let Some((fns, ctx)) = snapshot_handler(id) {
                let element = element.clone();
                offers.push(Offer { id, fns, ctx, element, is_past_control, is_kept });
            }
        }
        is_past_control |= [TYPE_THUMB, TYPE_SLIDER]
            .iter()
            .any(|control| is_assignable_from(TypeIndex(*control), element.type_index()));
        is_kept |= keeps_its_fingers(&element);
        current = element.parent();
    }
    if offers.is_empty() {
        return false;
    }
    let running = offers
        .iter()
        .enumerate()
        .filter(|(_, offer)| event.device == HostDevice::Touch && !offer.is_kept)
        .find_map(|(index, offer)| Some((index, running_manipulation(root_state, offer)?)));
    let mut claim = Claim::default();
    let (below, rest) = offers.split_at(running.map_or(offers.len(), |(index, _)| index));
    claim.ask(below, &contact);
    if let Some((_, running)) = running
        && claim.handlers.is_empty()
    {
        return match running {
            Running::Join(key) => join(root, key, event, claim.is_swallowed),
            Running::Full => {
                ignore_contact(root_state, event.pointer_id);
                true
            }
        };
    }
    claim.ask(rest, &contact);
    if claim.handlers.is_empty() {
        if claim.is_swallowed {
            ignore_contact(root_state, event.pointer_id);
        }
        return claim.is_swallowed;
    }
    if claim.is_swallowed {
        // The press does not reach the gestures, where every other press stops the request.
        crate::context_menu_processor::stop_delayed_request();
    }
    // `CompleteInertialForHandler`: a new contact stops any inertial manipulation sharing a
    // claimed handler, so old inertial deltas do not fight the new manipulation's direction.
    let removed: Vec<DirectManipulation> = {
        let input = root_state.input_state();
        let mut state = input.borrow_mut();
        let mut removed = Vec::new();
        for id in &claim.handlers {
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
        Contact::new(event, claim.is_swallowed, claim.is_on_dragged_control),
        claim.handlers,
        claim.modes,
        root_state,
    );
    manipulation.feed_and_process(DmFeed::Down, sample_from_event(event));
    put_dm(root_state, manipulation);
    claim.is_swallowed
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

fn is_ignored(root_state: &ContentRootState, pointer_id: u32) -> bool {
    root_state.input_state().borrow().direct_manipulations.ignored.contains(&pointer_id)
}

fn handle_move(root: &ContentRoot, event: &InputEvent<'_>) -> Option<InputResult> {
    let root_state = root.state();
    if is_ignored(root_state, event.pointer_id) {
        return Some(InputResult::default());
    }
    let key = tracking_key(root_state, event.pointer_id)?;
    let mut manipulation = take_dm(root_state, key)?;
    let was_started = manipulation.has_started;
    let contact = manipulation.contact_mut(event.pointer_id).map(|contact| {
        contact.follow(event);
        *contact
    });
    // A cancelled manipulation no longer processes moves (Uno `TryProcessMove` only forwards
    // while interacting; the post-dispatch path only feeds while preparing).
    if manipulation.is_live() {
        let has_held = manipulation.contacts.iter().any(|contact| contact.is_held);
        if contact.is_some_and(|contact| !contact.is_held) {
            manipulation.feed_and_process(DmFeed::Move, sample_from_event(event));
        }
        if manipulation.is_live() && has_held && (manipulation.has_started || manipulation.has_reached_start()) {
            manipulation.restart(event.timestamp_ns);
        }
    }
    if !was_started && manipulation.has_started {
        for contact in manipulation.contacts.clone() {
            if !contact.is_swallowed {
                steal_pointer(root, &contact.last);
            }
        }
    }
    let redirected =
        manipulation.has_started || contact.is_some_and(|contact| contact.is_swallowed);
    put_dm(root_state, manipulation);
    redirected.then(InputResult::default)
}

/// A release or a cancel.
fn handle_release(root: &ContentRoot, event: &InputEvent<'_>) -> Option<InputResult> {
    let root_state = root.state();
    if is_ignored(root_state, event.pointer_id) {
        let input = root_state.input_state();
        let mut state = input.borrow_mut();
        state.direct_manipulations.ignored.retain(|id| *id != event.pointer_id);
        return Some(InputResult::default());
    }
    let key = tracking_key(root_state, event.pointer_id)?;
    let mut manipulation = take_dm(root_state, key)?;
    let is_swallowed = manipulation
        .contact_mut(event.pointer_id)
        .is_some_and(|contact| contact.is_swallowed);
    if manipulation.is_full() {
        manipulation.remove_contact(event);
    } else if event.kind == InputKind::PointerUp {
        manipulation.feed_up(sample_from_event(event));
    } else {
        manipulation.feed_cancel();
    }
    let redirected = manipulation.has_started || is_swallowed;
    let coasting = manipulation.is_inertial();
    put_dm(root_state, manipulation);
    if coasting {
        uno_host::services::request_frame(root_state.host_window());
    }
    redirected.then(InputResult::default)
}

/// The host took the pointer away. The event still goes to the elements, and a finger that moves
/// again goes on: on Windows our own release of a capture gives the same message.
fn handle_capture_lost(root: &ContentRoot, event: &InputEvent<'_>) {
    let input = root.state().input_state();
    let mut state = input.borrow_mut();
    for manipulation in state.direct_manipulations.instances_mut() {
        if let Some(contact) = manipulation.contact_mut(event.pointer_id) {
            contact.is_lost = true;
        }
    }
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
        InputKind::PointerUp | InputKind::PointerCancel => handle_release(root, event),
        InputKind::PointerCaptureLost => {
            handle_capture_lost(root, event);
            None
        }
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
    let records: Vec<_> = DM_RECORDS.with(|records| records.borrow().values().cloned().collect());
    let mut cancelled = false;
    for record in records {
        if std::ptr::eq(record.root.as_ptr(), Rc::as_ptr(&root_state)) && record.conflicts_with(requester_modes, &chain) {
            cancelled |= record.cancel();
        }
    }
    cancelled
}

/// Whether the app stopped `manipulation`. A handler asks it after an event of its own.
pub(crate) fn is_cancelled(manipulation: usize) -> bool {
    DM_RECORDS.with(|records| {
        records.borrow().get(&manipulation).is_some_and(|record| record.state.get() == DmState::Cancelled)
    })
}
