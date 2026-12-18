//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Input/WinRT/GestureRecognizer.Gesture.cs
//!
//! Per-pointer gesture state machine: tap, double tap, right tap, holding and drag start.
//! The recognition constants are Uno's, carried verbatim (D-12).

use uno_types::Point;

use crate::gesture_recognizer::{GestureEvent, LastTap, RecognizerState};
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

/// The per-pointer state machine for single-pointer gestures.
pub(crate) struct Gesture {
    pointer_type: DeviceType,
    down: PointerSample,
    up: Option<PointerSample>,
    is_completed: bool,
    has_moved_out_of_tap_range: bool,
    has_changed_pointer_identifier: bool,
    settings: GestureSettings,
}

impl Gesture {
    pub(crate) fn new(state: &mut RecognizerState, down: PointerSample) -> Gesture {
        let settings = state.gesture_settings & GestureSettings::SUPPORTED_GESTURES;
        let pointer_type = down.device;
        Gesture {
            pointer_type,
            down,
            up: None,
            is_completed: false,
            has_moved_out_of_tap_range: false,
            has_changed_pointer_identifier: false,
            settings,
        }
    }

    pub(crate) fn is_completed(&self) -> bool {
        self.is_completed
    }

    pub(crate) fn process_move(&mut self, _state: &mut RecognizerState, point: &PointerSample) {
        if self.is_completed {
            return;
        }
        self.has_moved_out_of_tap_range |= is_out_of_tap_range(self.down.position, point.position);
        self.has_changed_pointer_identifier |=
            identifier_with_buttons(&self.down) != identifier_with_buttons(point);
    }

    pub(crate) fn process_up(&mut self, state: &mut RecognizerState, up: PointerSample) {
        if self.is_completed {
            return;
        }
        self.is_completed = true;
        self.up = Some(up);
        self.try_recognize(state);
    }

    pub(crate) fn process_complete(&mut self, state: &mut RecognizerState) {
        if self.is_completed {
            return;
        }
        self.is_completed = true;
        self.try_recognize(state);
    }

    fn try_recognize(&mut self, state: &mut RecognizerState) {
        let _ = self.try_recognize_tap(state);
    }

    fn try_recognize_tap(&mut self, state: &mut RecognizerState) -> bool {
        if is_tap_gesture(
            &self.down,
            self.up.as_ref(),
            self.has_moved_out_of_tap_range,
            self.has_changed_pointer_identifier,
            left_button,
        ) {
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
}

fn left_button(point: &PointerSample) -> bool {
    point.is_left_button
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
