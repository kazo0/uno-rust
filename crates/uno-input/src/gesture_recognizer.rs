//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Input/WinRT/GestureRecognizer.cs
//!
//! The internal gesture recogniser (TREE-05, D-12, D-14): it turns raw pointer samples into
//! tap, double-tap, right-tap, holding and drag-start events. It reads no clock, spawns no
//! thread and has no `uno-element` dependency; time arrives in sample timestamps and through
//! `uno-dispatch` timers driven by the host pump.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use uno_types::Point;

use crate::gesture::{Gesture, is_multi_tap_gesture};
use crate::gesture_settings::GestureSettings;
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
    // Names reserved for plan 05-05's manipulation engine.
    ManipulationStarting {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
    },
    ManipulationStarted {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
    },
    ManipulationDelta {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
    },
    ManipulationInertiaStarting {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
    },
    ManipulationCompleted {
        pointer_id: u32,
        device: DeviceType,
        position: Point,
    },
}

/// The type-erased notify hook (`extern "C"` fn pointer plus context, never a closure).
pub type NotifyFn = extern "C" fn(*mut c_void);

static NEXT_RECOGNIZER_KEY: AtomicUsize = AtomicUsize::new(1);

thread_local! {
    static RECOGNIZERS: RefCell<HashMap<usize, Rc<RefCell<RecognizerState>>>> =
        RefCell::new(HashMap::new());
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
    pub(crate) gestures: HashMap<u64, Gesture>,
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
            gestures: HashMap::new(),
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
        self.inner.borrow_mut().gesture_settings = settings;
    }

    /// True while any pointer gesture is active (`IsActive`).
    pub fn is_active(&self) -> bool {
        !self.inner.borrow().gestures.is_empty()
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

    /// Feed a pointer-down sample.
    pub fn process_down_event(&mut self, sample: PointerSample) {
        self.with_state(|state| {
            let pointer_key = sample.pointer_identifier();
            if let Some(mut previous) = state.gestures.remove(&pointer_key) {
                previous.process_complete(state);
            }

            let gesture = Gesture::new(state, sample);
            if gesture.is_completed() {
                return;
            }
            state.gestures.insert(pointer_key, gesture);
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
        });
    }

    /// Feed a pointer-up sample.
    pub fn process_up_event(&mut self, sample: PointerSample) {
        self.with_state(|state| {
            let pointer_key = sample.pointer_identifier();
            if let Some(mut gesture) = state.gestures.remove(&pointer_key) {
                gesture.process_up(state, sample);
            }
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
        });
    }

    /// Complete every active gesture (`CompleteGesture`).
    pub fn complete_gesture(&mut self) {
        self.with_state(|state| {
            let gestures = std::mem::take(&mut state.gestures);
            for (_, mut gesture) in gestures {
                gesture.process_complete(state);
            }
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
        RECOGNIZERS.with(|r| r.borrow_mut().remove(&key));
    }
}
