//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Input/WinRT/GestureRecognizer.Gesture.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Input/WinRT/GestureRecognizer.Manipulation.cs
//!
//! Per-pointer gesture state machine: tap, double tap, right tap, holding and drag start.
//! The recognition constants are Uno's, carried verbatim (D-12).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

use uno_dispatch::{DispatcherTimer, EventToken};
use uno_types::Point;

use crate::gesture_recognizer::{
    DraggingState, GestureEvent, GestureRecognizer, HoldingState, LastTap, RecognizerState,
    recognizer_state, record_held_press,
};
use crate::gesture_settings::GestureSettings;
use crate::pointer_sample::{DeviceType, PointerSample, identifier_with_buttons};

/// Maximum X travel, in pixels, for a press/release pair to count as a tap.
pub const TAP_MAX_X_DELTA: f64 = 10.0;
/// Maximum Y travel, in pixels, for a press/release pair to count as a tap.
pub const TAP_MAX_Y_DELTA: f64 = 10.0;
/// Window, in microseconds, in which a second tap is a double tap.
pub const MULTI_TAP_MAX_DELAY_MICROSECONDS: u64 = 500_000;
/// Delay, in microseconds, before a press becomes a hold.
pub const HOLD_MIN_DELAY_MICROSECONDS: u64 = 800_000;
/// Minimum contact pressure for a hold to start.
pub const HOLD_MIN_PRESSURE: f32 = 0.75;
/// Hold delay, in microseconds, before a touch press can start a drag.
pub const DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS: u64 = 300_000;

/// Uno's `GestureRecognizer.IsOutOfTapRange`: moved past the tap slop on either axis.
pub fn is_out_of_tap_range(p1: Point, p2: Point) -> bool {
    (p1.x - p2.x).abs() > TAP_MAX_X_DELTA || (p1.y - p2.y).abs() > TAP_MAX_Y_DELTA
}

/// Uno's `Gesture.IsMultiTapGesture`: same pointer and buttons, within the multi-tap
/// delay and tap range of the previous tap.
pub(crate) fn is_multi_tap_gesture(previous: LastTap, down: &PointerSample) -> bool {
    if previous.ts == 0 {
        return false;
    }
    let current_id = identifier_with_buttons(down);
    previous.id == current_id
        && down.timestamp_us >= previous.ts
        && down.timestamp_us - previous.ts <= MULTI_TAP_MAX_DELAY_MICROSECONDS
        && !is_out_of_tap_range(previous.position, down.position)
}

// ---- Holding timer (one pump-driven DispatcherTimer per active gesture) ----

thread_local! {
    static HOLD_TIMERS: RefCell<HashMap<usize, HoldTimerEntry>> = RefCell::new(HashMap::new());
}

static NEXT_HOLD_ID: AtomicUsize = AtomicUsize::new(1);

struct HoldTimerEntry {
    recognizer_key: usize,
    pointer_key: u64,
}

struct HoldingTimer {
    timer: DispatcherTimer,
    token: EventToken,
    hold_id: usize,
}

impl HoldingTimer {
    fn start(recognizer_key: usize, pointer_key: u64) -> Option<HoldingTimer> {
        let timer = DispatcherTimer::new();
        // TimeSpan is 100 ns ticks; the hold delay is in microseconds.
        let interval_ticks = (HOLD_MIN_DELAY_MICROSECONDS * 10) as i64;
        if timer.set_interval(interval_ticks).is_err() {
            return None;
        }
        let hold_id = NEXT_HOLD_ID.fetch_add(1, Ordering::Relaxed);
        let token = timer.add_tick(on_holding_tick, hold_id as *mut c_void);
        HOLD_TIMERS.with(|m| {
            m.borrow_mut().insert(hold_id, HoldTimerEntry { recognizer_key, pointer_key });
        });
        if timer.start().is_err() {
            timer.remove_tick(token);
            HOLD_TIMERS.with(|m| m.borrow_mut().remove(&hold_id));
            return None;
        }
        Some(HoldingTimer { timer, token, hold_id })
    }

    fn stop(self) {
        self.timer.remove_tick(self.token);
        let _ = self.timer.stop();
        HOLD_TIMERS.with(|m| m.borrow_mut().remove(&self.hold_id));
    }
}

impl Drop for HoldingTimer {
    fn drop(&mut self) {
        let _ = self.timer.stop();
        HOLD_TIMERS.with(|m| m.borrow_mut().remove(&self.hold_id));
    }
}

extern "C" fn on_holding_tick(ctx: *mut c_void) {
    let hold_id = ctx as usize;
    let Some(entry) = HOLD_TIMERS.with(|m| m.borrow_mut().remove(&hold_id)) else {
        return;
    };
    let Some(inner) = recognizer_state(entry.recognizer_key) else {
        return;
    };

    let notify = {
        let mut state = inner.borrow_mut();
        let mut gesture = state.gestures.remove(&entry.pointer_key);
        if let Some(gesture) = gesture.as_mut() {
            gesture.stop_holding_timer();
            gesture.try_update_holding(&mut state, None, true);
        }
        let completed = gesture.as_ref().is_some_and(|g| g.is_completed());
        if let Some(gesture) = gesture
            && !completed
        {
            state.gestures.insert(entry.pointer_key, gesture);
        }
        state.take_notify()
    };

    if let Some((notify_fn, ctx)) = notify {
        notify_fn(ctx as *mut c_void);
    }
}

// ---- Per-pointer gesture state machine ----

/// The per-pointer state machine for single-pointer gestures.
pub(crate) struct Gesture {
    pointer_type: DeviceType,
    recognizer_key: usize,
    down: PointerSample,
    up: Option<PointerSample>,
    is_completed: bool,
    has_moved_out_of_tap_range: bool,
    has_changed_pointer_identifier: bool,
    has_exceed_min_hold_pressure: bool,
    settings: GestureSettings,
    holding_state: Option<HoldingState>,
    holding: Option<HoldingTimer>,
}

impl Gesture {
    pub(crate) fn new(state: &mut RecognizerState, down: PointerSample) -> Gesture {
        let settings = state.gesture_settings & GestureSettings::SUPPORTED_GESTURES;
        let pointer_type = down.device;
        let has_exceed_min_hold_pressure = down.pressure >= HOLD_MIN_PRESSURE;
        let mut gesture = Gesture {
            pointer_type,
            recognizer_key: state.key,
            down,
            up: None,
            is_completed: false,
            has_moved_out_of_tap_range: false,
            has_changed_pointer_identifier: false,
            has_exceed_min_hold_pressure,
            settings,
            holding_state: None,
            holding: None,
        };

        // WinUI raises a double tap on down rather than on up.
        if state.try_recognize_multi_tap(&down) {
            gesture.is_completed = true;
        } else if gesture.supports_holding() {
            gesture.start_holding_timer();
        }

        gesture
    }

    pub(crate) fn is_completed(&self) -> bool {
        self.is_completed
    }

    pub(crate) fn process_move(&mut self, state: &mut RecognizerState, point: &PointerSample) {
        if self.is_completed {
            return;
        }
        self.has_moved_out_of_tap_range |= is_out_of_tap_range(self.down.position, point.position);
        self.has_changed_pointer_identifier |=
            identifier_with_buttons(&self.down) != identifier_with_buttons(point);
        self.has_exceed_min_hold_pressure |= point.pressure >= HOLD_MIN_PRESSURE;
        self.try_update_holding(state, Some(point), false);
    }

    pub(crate) fn process_up(&mut self, state: &mut RecognizerState, up: PointerSample) {
        if self.is_completed {
            return;
        }
        self.is_completed = true;
        self.up = Some(up);
        self.try_end_holding(state, HoldingState::Completed);
        self.try_recognize(state);
    }

    pub(crate) fn process_complete(&mut self, state: &mut RecognizerState) {
        if self.is_completed {
            return;
        }
        self.is_completed = true;
        self.try_end_holding(state, HoldingState::Canceled);
        self.try_recognize(state);
    }

    fn try_recognize(&mut self, state: &mut RecognizerState) {
        // Right tap first: for touch a right tap is a press and hold of the finger.
        let _ = self.try_recognize_right_tap(state) || self.try_recognize_tap(state);
    }

    fn try_recognize_tap(&mut self, state: &mut RecognizerState) -> bool {
        if is_tap_gesture(
            &self.down,
            self.up.as_ref(),
            self.has_moved_out_of_tap_range,
            self.has_changed_pointer_identifier,
            left_button,
        ) {
            // Returning before the single tap is recorded also prevents a hold from
            // starting a double tap.
            if state.suppresses_tap_on_hold
                && matches!(self.pointer_type, DeviceType::Touch | DeviceType::Pen)
                && self.is_held(state)
            {
                return false;
            }

            let up = self.up.expect("is_tap_gesture requires an up sample");
            state.last_single_tap = LastTap {
                id: identifier_with_buttons(&self.down),
                ts: up.timestamp_us,
                position: up.position,
            };

            if self.settings.has(GestureSettings::TAP) {
                state.push_event(
                    GestureEvent::Tapped {
                        pointer_id: self.down.pointer_id,
                        device: self.pointer_type,
                        position: self.down.position,
                        tap_count: 1,
                    },
                    false,
                );
                return true;
            }
        }

        false
    }

    fn try_recognize_right_tap(&mut self, state: &mut RecognizerState) -> bool {
        if self.settings.has(GestureSettings::RIGHT_TAP) && self.is_right_tap_gesture(state) {
            state.push_event(
                GestureEvent::RightTapped {
                    pointer_id: self.down.pointer_id,
                    device: self.pointer_type,
                    position: self.down.position,
                },
                false,
            );
            return true;
        }

        false
    }

    fn is_right_tap_gesture(&self, state: &RecognizerState) -> bool {
        match self.pointer_type {
            DeviceType::Touch => {
                is_tap_gesture(
                    &self.down,
                    self.up.as_ref(),
                    self.has_moved_out_of_tap_range,
                    self.has_changed_pointer_identifier,
                    left_button,
                ) && self.is_held(state)
            }
            DeviceType::Pen => {
                if is_tap_gesture(
                    &self.down,
                    self.up.as_ref(),
                    self.has_moved_out_of_tap_range,
                    self.has_changed_pointer_identifier,
                    barrel_button,
                ) {
                    return true;
                }
                // Some pens have no barrel button, so a long press is also a right tap.
                is_tap_gesture(
                    &self.down,
                    self.up.as_ref(),
                    self.has_moved_out_of_tap_range,
                    self.has_changed_pointer_identifier,
                    left_button,
                ) && self.is_held(state)
            }
            DeviceType::Mouse => is_tap_gesture(
                &self.down,
                self.up.as_ref(),
                self.has_moved_out_of_tap_range,
                self.has_changed_pointer_identifier,
                right_button,
            ),
        }
    }

    // Holding and Tapped are mutually exclusive: once Holding was raised for the press, by
    // this or another recogniser, it is a hold.
    fn is_held(&self, state: &RecognizerState) -> bool {
        let Some(up) = self.up else {
            return false;
        };
        if state.suppresses_tap_on_hold {
            self.holding_state.is_some()
                || GestureRecognizer::is_hold(
                    self.down.pointer_identifier(),
                    self.down.timestamp_us,
                    up.timestamp_us,
                )
        } else {
            GestureRecognizer::is_long_press(self.down.timestamp_us, up.timestamp_us)
        }
    }

    fn try_update_holding(
        &mut self,
        state: &mut RecognizerState,
        current: Option<&PointerSample>,
        time_elapsed: bool,
    ) {
        if self.has_moved_out_of_tap_range {
            self.stop_holding_timer();

            let current_state = self.holding_state;
            self.holding_state = Some(HoldingState::Canceled);

            if current_state == Some(HoldingState::Started) {
                self.raise_holding(state, HoldingState::Canceled, time_elapsed);
            }
        } else if self.supports_holding()
            && self.holding_state.is_none()
            && (time_elapsed
                || current.is_some_and(|point| {
                    GestureRecognizer::is_long_press(self.down.timestamp_us, point.timestamp_us)
                }))
            && self.meets_hold_pressure()
            && is_beginning_of_tap_gesture(
                &self.down,
                self.has_moved_out_of_tap_range,
                self.has_changed_pointer_identifier,
                left_button,
            )
        {
            self.stop_holding_timer();

            self.holding_state = Some(HoldingState::Started);
            if state.suppresses_tap_on_hold {
                record_held_press(self.down.pointer_identifier(), self.down.timestamp_us);
            }

            self.raise_holding(state, HoldingState::Started, time_elapsed);
        }
    }

    fn try_end_holding(&mut self, state: &mut RecognizerState, holding_state: HoldingState) {
        self.stop_holding_timer();

        if self.holding_state == Some(HoldingState::Started) {
            self.holding_state = Some(holding_state);
            self.raise_holding(state, holding_state, false);
        }
    }

    fn raise_holding(
        &self,
        state: &mut RecognizerState,
        holding_state: HoldingState,
        timer_driven: bool,
    ) {
        state.push_event(
            GestureEvent::Holding {
                pointer_id: self.down.pointer_id,
                device: self.pointer_type,
                position: self.down.position,
                state: holding_state,
            },
            timer_driven,
        );
    }

    fn supports_holding(&self) -> bool {
        match self.pointer_type {
            DeviceType::Mouse => self.settings.has(GestureSettings::HOLD_WITH_MOUSE),
            _ => self.settings.has(GestureSettings::HOLD),
        }
    }

    fn meets_hold_pressure(&self) -> bool {
        match self.pointer_type {
            // A mouse reports a fixed pressure; the threshold applies to touch and pen contacts.
            DeviceType::Mouse => true,
            _ => self.has_exceed_min_hold_pressure,
        }
    }

    fn start_holding_timer(&mut self) {
        self.stop_holding_timer();
        if let Some(timer) =
            HoldingTimer::start(self.recognizer_key, self.down.pointer_identifier())
        {
            self.holding = Some(timer);
        }
    }

    fn stop_holding_timer(&mut self) {
        if let Some(timer) = self.holding.take() {
            timer.stop();
        }
    }
}

fn left_button(point: &PointerSample) -> bool {
    point.is_left_button
}

fn right_button(point: &PointerSample) -> bool {
    point.is_right_button
}

fn barrel_button(point: &PointerSample) -> bool {
    point.is_barrel_button
}

// The beginning of a tap gesture is: 1 down -> * moves close to the down with the same
// buttons pressed.
fn is_beginning_of_tap_gesture(
    down: &PointerSample,
    has_moved_out_of_tap_range: bool,
    has_changed_pointer_identifier: bool,
    is_expected_button: fn(&PointerSample) -> bool,
) -> bool {
    if !is_expected_button(down) {
        return false;
    }
    if has_moved_out_of_tap_range || has_changed_pointer_identifier {
        return false;
    }
    true
}

// A tap gesture is: 1 down -> * moves close to the down with the same buttons pressed -> 1 up.
fn is_tap_gesture(
    down: &PointerSample,
    up: Option<&PointerSample>,
    has_moved_out_of_tap_range: bool,
    has_changed_pointer_identifier: bool,
    is_expected_button: fn(&PointerSample) -> bool,
) -> bool {
    let Some(up) = up else {
        return false;
    };
    if !is_beginning_of_tap_gesture(
        down,
        has_moved_out_of_tap_range,
        has_changed_pointer_identifier,
        is_expected_button,
    ) {
        return false;
    }
    !is_out_of_tap_range(down.position, up.position)
}

// ---- Drag start (the single-pointer drag subset of Uno's Manipulation) ----

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragStatus {
    Starting,
    Started,
    Completed,
}

pub(crate) struct DragTracker {
    device_type: DeviceType,
    is_dragging_enable: bool,
    status: DragStatus,
    is_drag_manipulation: bool,
    origins: PointerSample,
    currents: PointerSample,
}

impl DragTracker {
    pub(crate) fn new(settings: GestureSettings, pointer: PointerSample) -> DragTracker {
        DragTracker {
            device_type: pointer.device,
            is_dragging_enable: settings.has(GestureSettings::DRAG),
            status: DragStatus::Starting,
            is_drag_manipulation: false,
            origins: pointer,
            currents: pointer,
        }
    }

    pub(crate) fn is_completed(&self) -> bool {
        self.status == DragStatus::Completed
    }

    pub(crate) fn pointer_id(&self) -> u32 {
        self.currents.pointer_id
    }

    pub(crate) fn update(&mut self, state: &mut RecognizerState, points: &[PointerSample]) {
        if self.is_completed() {
            return;
        }

        let mut has_update = false;
        for point in points {
            if self.device_type == point.device && self.currents.pointer_id == point.pointer_id {
                self.currents = *point;
                has_update = true;
            }
        }

        if has_update {
            self.notify_update(state);
        }
    }

    pub(crate) fn remove(&mut self, state: &mut RecognizerState, removed: &PointerSample) {
        if self.is_completed() {
            return;
        }
        if self.device_type != removed.device || self.currents.pointer_id != removed.pointer_id {
            return;
        }

        self.currents = *removed;
        match self.status {
            DragStatus::Started if self.is_drag_manipulation => {
                self.status = DragStatus::Completed;
                self.raise_dragging(state, DraggingState::Completed);
            }
            DragStatus::Starting => {
                self.status = DragStatus::Completed;
            }
            _ => {}
        }
    }

    pub(crate) fn complete(&mut self, state: &mut RecognizerState) {
        if self.status == DragStatus::Started && self.is_drag_manipulation {
            self.status = DragStatus::Completed;
            self.raise_dragging(state, DraggingState::Completed);
        } else {
            self.status = DragStatus::Completed;
        }
    }

    fn notify_update(&mut self, state: &mut RecognizerState) {
        if self.status == DragStatus::Starting {
            if self.is_beginning_of_drag_manipulation() {
                self.status = DragStatus::Started;
                self.is_drag_manipulation = true;
                self.raise_dragging(state, DraggingState::Started);
            }
        } else if self.status == DragStatus::Started && self.is_drag_manipulation {
            self.raise_dragging(state, DraggingState::Continuing);
        }
    }

    fn raise_dragging(&self, state: &mut RecognizerState, dragging_state: DraggingState) {
        state.push_event(
            GestureEvent::Dragging {
                pointer_id: self.currents.pointer_id,
                device: self.device_type,
                position: self.currents.position,
                state: dragging_state,
            },
            false,
        );
    }

    // For pen and mouse this only means down -> * moves out of tap range;
    // for touch it means down -> * moves close to origin for
    // DragWithTouchMinDelayMicroseconds -> * moves far from the origin.
    fn is_beginning_of_drag_manipulation(&mut self) -> bool {
        if !self.is_dragging_enable {
            return false;
        }

        let is_out_of_range = is_out_of_tap_range(self.origins.position, self.currents.position);

        match self.device_type {
            DeviceType::Mouse | DeviceType::Pen => is_out_of_range,
            DeviceType::Touch => {
                let is_in_hold_phase = self
                    .currents
                    .timestamp_us
                    .saturating_sub(self.origins.timestamp_us)
                    < DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS;
                if is_in_hold_phase && is_out_of_range {
                    // Moved out of range during the hold phase: drag is disabled for this press.
                    self.is_dragging_enable = false;
                    false
                } else {
                    !is_in_hold_phase && is_out_of_range
                }
            }
        }
    }
}
