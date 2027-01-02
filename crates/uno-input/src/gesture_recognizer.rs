//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Input/WinRT/GestureRecognizer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs
//!
//! The internal gesture recogniser (TREE-05, D-12, D-14): it turns raw pointer samples into
//! tap, double-tap, right-tap, holding and drag-start events. It reads no clock, spawns no
//! thread and has no `uno-element` dependency; time arrives in sample timestamps and through
//! `uno-dispatch` timers driven by the host pump.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use uno_types::Point;

use crate::gesture::{Gesture, HOLD_MIN_DELAY_MICROSECONDS, is_multi_tap_gesture};
use crate::gesture_settings::GestureSettings;
use crate::inertia_processor::InertiaError;
use crate::manipulation::{self, Manipulation};
use crate::manipulation_types::{ManipulationDelta, ManipulationVelocities};
use crate::pointer_sample::{DeviceType, PointerSample};

/// `Microsoft.UI.Input.HoldingState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldingState {
    Started,
    Completed,
    Canceled,
}

/// `Microsoft.UI.Input.DraggingState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraggingState {
    Started,
    Continuing,
    Completed,
}

/// Events queued by the recogniser for its owner (`uno-element` raises the routed XAML
/// events). A double tap is `Tapped` with `tap_count: 2`, as in Uno's `TappedEventArgs`.
#[derive(Clone, Debug, PartialEq)]
pub enum GestureEvent {
    Tapped {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
        tap_count: u32,
    },
    RightTapped {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
    },
    Holding {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
        state: HoldingState,
    },
    Dragging {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
        state: DraggingState,
    },
    ManipulationStarting {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
        settings: GestureSettings,
    },
    ManipulationStarted {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
        cumulative: ManipulationDelta,
    },
    ManipulationUpdated {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
        delta: ManipulationDelta,
        cumulative: ManipulationDelta,
        velocities: ManipulationVelocities,
        is_inertial: bool,
    },
    ManipulationInertiaStarting {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
        delta: ManipulationDelta,
        cumulative: ManipulationDelta,
        velocities: ManipulationVelocities,
        contact_count: u32,
    },
    ManipulationCompleted {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
        cumulative: ManipulationDelta,
        velocities: ManipulationVelocities,
        is_inertial: bool,
    },
}

/// The type-erased notify hook (`extern "C"` fn pointer plus context, never a closure).
pub type NotifyFn = extern "C" fn(*mut c_void);

static NEXT_RECOGNIZER_KEY: AtomicUsize = AtomicUsize::new(1);

thread_local! {
    // Thread end: gestures and their timers go, which ask for their tables with `try_with`.
    static RECOGNIZERS: RefCell<HashMap<usize, Rc<RefCell<RecognizerState>>>> =
        RefCell::new(HashMap::new());
    // The press for which a recogniser last raised Holding (Uno's static `_lastHeldPress`).
    static LAST_HELD_PRESS: Cell<Option<(u64, u64)>> = const { Cell::new(None) };
}

/// Uno's `_lastSingleTap`: the pointer identifier (with buttons), timestamp and position of
/// the last recognised tap. `ts == 0` means there is no previous tap to compare with.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LastTap {
    pub id: u64,
    pub ts: u64,
    pub position: Point,
}

pub(crate) struct RecognizerState {
    pub(crate) key: usize,
    pub(crate) gesture_settings: GestureSettings,
    pub(crate) suppresses_tap_on_hold: bool,
    pub(crate) is_manipulation_or_drag_enabled: bool,
    pub(crate) gestures: HashMap<u64, Gesture>,
    pub(crate) manipulation: Option<Manipulation>,
    pub(crate) last_down_stopped_inertia: bool,
    pub(crate) reports_unquantized_deltas: bool,
    pub(crate) starts_at_once: bool,
    pub(crate) last_single_tap: LastTap,
    pub(crate) events: Vec<GestureEvent>,
    pub(crate) notify: Option<(NotifyFn, usize)>,
    pub(crate) notify_pending: bool,
}

impl RecognizerState {
    /// Queue an event. `timer_driven` marks events raised from a dispatcher timer tick, which
    /// also request a host wake through the notify hook.
    pub(crate) fn push_event(&mut self, event: GestureEvent, timer_driven: bool) {
        self.events.push(event);
        if timer_driven && self.notify.is_some() {
            self.notify_pending = true;
        }
    }

    pub(crate) fn take_notify(&mut self) -> Option<(NotifyFn, usize)> {
        if std::mem::take(&mut self.notify_pending) {
            self.notify
        } else {
            None
        }
    }

    pub(crate) fn try_recognize_multi_tap(&mut self, down: &PointerSample) -> bool {
        if self.gesture_settings.has(GestureSettings::DOUBLE_TAP)
            && is_multi_tap_gesture(self.last_single_tap, down)
        {
            // The recogniser supports only double tap, even on UWP.
            self.last_single_tap = LastTap::default();
            self.push_event(
                GestureEvent::Tapped {
                    pointer_id: down.pointer_id,
                    device: down.device,
                    position: down.position,
                    tap_count: 2,
                },
                false,
            );
            true
        } else {
            false
        }
    }

}

/// The recogniser state behind `key`, for a holding timer tick.
pub(crate) fn recognizer_state(key: usize) -> Option<Rc<RefCell<RecognizerState>>> {
    RECOGNIZERS.with(|r| r.borrow().get(&key).cloned())
}

/// Record that this recogniser raised Holding for a press (Uno's `_lastHeldPress`).
pub(crate) fn record_held_press(pointer_identifier: u64, timestamp_us: u64) {
    LAST_HELD_PRESS.with(|c| c.set(Some((pointer_identifier, timestamp_us))));
}

/// The internal gesture recogniser.
pub struct GestureRecognizer {
    inner: Rc<RefCell<RecognizerState>>,
}

impl GestureRecognizer {
    /// Create a recogniser with Uno's default settings (`Tap`).
    pub fn new() -> GestureRecognizer {
        let key = NEXT_RECOGNIZER_KEY.fetch_add(1, Ordering::Relaxed);
        let inner = Rc::new(RefCell::new(RecognizerState {
            key,
            gesture_settings: GestureSettings::TAP,
            suppresses_tap_on_hold: false,
            is_manipulation_or_drag_enabled: false,
            gestures: HashMap::new(),
            manipulation: None,
            last_down_stopped_inertia: false,
            reports_unquantized_deltas: false,
            starts_at_once: false,
            last_single_tap: LastTap::default(),
            events: Vec::new(),
            notify: None,
            notify_pending: false,
        }));
        RECOGNIZERS.with(|r| r.borrow_mut().insert(key, inner.clone()));
        GestureRecognizer { inner }
    }

    pub fn gesture_settings(&self) -> GestureSettings {
        self.inner.borrow().gesture_settings
    }

    pub fn set_gesture_settings(&mut self, settings: GestureSettings) {
        let mut state = self.inner.borrow_mut();
        state.gesture_settings = settings;
        state.is_manipulation_or_drag_enabled =
            settings.intersects(GestureSettings::MANIPULATIONS | GestureSettings::DRAG_AND_DROP);
    }

    pub fn suppresses_tap_on_hold(&self) -> bool {
        self.inner.borrow().suppresses_tap_on_hold
    }

    pub fn set_suppresses_tap_on_hold(&mut self, suppresses: bool) {
        self.inner.borrow_mut().suppresses_tap_on_hold = suppresses;
    }

    /// True while any pointer gesture or manipulation is active (`IsActive`).
    pub fn is_active(&self) -> bool {
        let state = self.inner.borrow();
        !state.gestures.is_empty() || state.manipulation.is_some()
    }

    /// True while the active manipulation is coasting on inertia (`PendingManipulation.IsCoasting`).
    pub fn is_coasting(&self) -> bool {
        self.inner.borrow().manipulation.as_ref().is_some_and(Manipulation::is_coasting)
    }

    /// Whether the last down event aborted a coasting manipulation (`LastDownStoppedInertia`).
    pub fn last_down_stopped_inertia(&self) -> bool {
        self.inner.borrow().last_down_stopped_inertia
    }

    /// Report every pointer move as a manipulation delta (`ReportsUnquantizedDeltas`).
    pub fn reports_unquantized_deltas(&self) -> bool {
        self.inner.borrow().reports_unquantized_deltas
    }

    pub fn set_reports_unquantized_deltas(&mut self, reports: bool) {
        self.inner.borrow_mut().reports_unquantized_deltas = reports;
    }

    /// Whether the next press needs no distance to become a manipulation: its first movement starts
    /// it, also one to the same place. Not in Uno; the direct manipulation layer hands a finger over
    /// with it.
    pub fn starts_at_once(&self) -> bool {
        self.inner.borrow().starts_at_once
    }

    pub fn set_starts_at_once(&mut self, starts: bool) {
        self.inner.borrow_mut().starts_at_once = starts;
    }

    fn with_inertia<T>(
        &mut self,
        f: impl FnOnce(&mut crate::inertia_processor::InertiaProcessor) -> Result<T, InertiaError>,
    ) -> Result<T, InertiaError> {
        let mut state = self.inner.borrow_mut();
        let inertia = state
            .manipulation
            .as_mut()
            .and_then(Manipulation::inertia_mut)
            .ok_or(InertiaError::NoActiveInertia)?;
        f(inertia)
    }

    /// Set the desired displacement (px) of the active inertia run (`DesiredDisplacement`).
    pub fn set_desired_displacement(&mut self, value: f64) -> Result<(), InertiaError> {
        self.with_inertia(|inertia| inertia.set_desired_displacement(value))
    }

    /// Set the displacement deceleration (px/ms²) of the active inertia run.
    pub fn set_desired_displacement_deceleration(&mut self, value: f64) -> Result<(), InertiaError> {
        self.with_inertia(|inertia| inertia.set_desired_displacement_deceleration(value))
    }

    /// Set the desired rotation (degrees) of the active inertia run (`DesiredRotation`).
    pub fn set_desired_rotation(&mut self, value: f64) -> Result<(), InertiaError> {
        self.with_inertia(|inertia| inertia.set_desired_rotation(value))
    }

    /// Set the rotation deceleration (degrees/ms²) of the active inertia run.
    pub fn set_desired_rotation_deceleration(&mut self, value: f64) -> Result<(), InertiaError> {
        self.with_inertia(|inertia| inertia.set_desired_rotation_deceleration(value))
    }

    /// Set the desired expansion (px) of the active inertia run (`DesiredExpansion`).
    pub fn set_desired_expansion(&mut self, value: f64) -> Result<(), InertiaError> {
        self.with_inertia(|inertia| inertia.set_desired_expansion(value))
    }

    /// Set the expansion deceleration (px/ms²) of the active inertia run.
    pub fn set_desired_expansion_deceleration(&mut self, value: f64) -> Result<(), InertiaError> {
        self.with_inertia(|inertia| inertia.set_desired_expansion_deceleration(value))
    }

    /// Number of pointers with an active gesture (used to check the per-pointer map stays
    /// bounded when ups never arrive, T-05-06).
    pub fn tracked_pointer_count(&self) -> usize {
        self.inner.borrow().gestures.len()
    }

    /// `CanBeDoubleTap`: whether a down event would be recognised as a double tap.
    pub fn can_be_double_tap(&self, sample: &PointerSample) -> bool {
        let state = self.inner.borrow();
        state.gesture_settings.has(GestureSettings::DOUBLE_TAP)
            && is_multi_tap_gesture(state.last_single_tap, sample)
    }

    /// Uno's `IsLongPress`: the press lasted longer than `HoldMinDelayMicroseconds`.
    pub fn is_long_press(pressed_timestamp_us: u64, current_timestamp_us: u64) -> bool {
        current_timestamp_us.saturating_sub(pressed_timestamp_us) > HOLD_MIN_DELAY_MICROSECONDS
    }

    /// Uno's `IsHold`: the press is a hold when it outlasted the delay or a recogniser
    /// already raised Holding for it.
    pub fn is_hold(
        pointer_identifier: u64,
        pressed_timestamp_us: u64,
        current_timestamp_us: u64,
    ) -> bool {
        Self::is_long_press(pressed_timestamp_us, current_timestamp_us)
            || LAST_HELD_PRESS.with(|c| c.get() == Some((pointer_identifier, pressed_timestamp_us)))
    }

    /// Feed a pointer-down sample.
    pub fn process_down_event(&mut self, sample: PointerSample) {
        self.with_state(|state| {
            // Must be evaluated before the manipulation is updated below, as a press which lands
            // while the manipulation is coasting aborts it.
            state.last_down_stopped_inertia = state.is_manipulation_or_drag_enabled
                && state.manipulation.as_ref().is_some_and(Manipulation::is_coasting);

            let pointer_key = sample.pointer_identifier();
            if let Some(mut previous) = state.gestures.remove(&pointer_key) {
                previous.process_complete(state);
            }

            let gesture = Gesture::new(state, sample);
            if gesture.is_completed() {
                // This usually means that the gesture already detected a double tap.
                return;
            }
            state.gestures.insert(pointer_key, gesture);

            if state.is_manipulation_or_drag_enabled {
                manipulation::add_pointer(state, sample);
            }
        });
    }

    /// Feed one or more pointer-move samples.
    pub fn process_move_events(&mut self, samples: &[PointerSample]) {
        self.with_state(|state| {
            for sample in samples {
                let pointer_key = sample.pointer_identifier();
                if let Some(mut gesture) = state.gestures.remove(&pointer_key) {
                    gesture.process_move(state, sample);
                    if !gesture.is_completed() {
                        state.gestures.insert(pointer_key, gesture);
                    }
                }
            }
            manipulation::update(state, samples);
        });
    }

    /// Feed a pointer-up sample.
    pub fn process_up_event(&mut self, sample: PointerSample) {
        self.with_state(|state| {
            let pointer_key = sample.pointer_identifier();
            if let Some(mut gesture) = state.gestures.remove(&pointer_key) {
                gesture.process_up(state, sample);
            }
            manipulation::remove(state, &sample);
        });
    }

    /// Cancel the gesture for a pointer id: it completes without an up sample and its state
    /// is removed.
    pub fn process_cancel(&mut self, pointer_id: u32) {
        self.with_state(|state| {
            let keys: Vec<u64> = state
                .gestures
                .keys()
                .copied()
                .filter(|k| (*k & 0xFFFF_FFFF) == pointer_id as u64)
                .collect();
            for key in keys {
                if let Some(mut gesture) = state.gestures.remove(&key) {
                    gesture.process_complete(state);
                }
            }
            if state
                .manipulation
                .as_ref()
                .is_some_and(|m| m.is_active_pointer(pointer_id))
            {
                manipulation::complete(state);
            }
        });
    }

    /// Complete every active gesture (`CompleteGesture`).
    pub fn complete_gesture(&mut self) {
        self.with_state(|state| {
            let gestures = std::mem::take(&mut state.gestures);
            for (_, mut gesture) in gestures {
                gesture.process_complete(state);
            }
            manipulation::complete(state);
        });
    }

    /// Move queued events into `out`.
    pub fn drain_events(&mut self, out: &mut Vec<GestureEvent>) {
        let mut state = self.inner.borrow_mut();
        out.append(&mut state.events);
    }

    /// Register the type-erased notify hook, called after a timer-driven event is queued.
    pub fn set_notify(&mut self, f: NotifyFn, ctx: *mut c_void) {
        self.inner.borrow_mut().notify = Some((f, ctx as usize));
    }

    fn with_state<R>(&mut self, f: impl FnOnce(&mut RecognizerState) -> R) -> R {
        let mut state = self.inner.borrow_mut();
        let result = f(&mut state);
        let notify = state.take_notify();
        drop(state);
        if let Some((notify_fn, ctx)) = notify {
            notify_fn(ctx as *mut c_void);
        }
        result
    }
}

impl Default for GestureRecognizer {
    fn default() -> GestureRecognizer {
        GestureRecognizer::new()
    }
}

impl Drop for GestureRecognizer {
    fn drop(&mut self) {
        let key = self.inner.borrow().key;
        // The recogniser may be dropped from another thread-local's destructor at thread exit;
        // the registry may already be gone then, and there is nothing left to unregister.
        let _ = RECOGNIZERS.try_with(|r| {
            r.borrow_mut().remove(&key);
        });
    }
}
