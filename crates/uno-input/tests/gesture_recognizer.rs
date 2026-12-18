//! Gesture recogniser tests (TREE-05). The ported rows of Uno's
//! `Given_GestureRecognizer.cs` are added by Task 3; these are the tracer slice and the
//! Task 2 behaviour tests on the fake pump clock.

use std::cell::Cell;
use std::ffi::c_void;

use uno_dispatch::{DispatcherQueue, HostCallbacks};
use uno_input::gesture::DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS;
use uno_input::gesture_recognizer::{
    DraggingState, GestureEvent, GestureRecognizer, HoldingState,
};
use uno_input::gesture_settings::GestureSettings;
use uno_input::pointer_sample::{DeviceType, PointerSample};
use uno_types::Point;

extern "C" fn noop(_: *mut c_void) {}

thread_local! {
    static NOTIFY_CALLS: Cell<usize> = const { Cell::new(0) };
}

extern "C" fn count_notify(_: *mut c_void) {
    NOTIFY_CALLS.with(|c| c.set(c.get() + 1));
}

fn test_dispatcher() -> DispatcherQueue {
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    })
}

fn sample(device: DeviceType, x: f64, y: f64, ts_us: u64) -> PointerSample {
    PointerSample {
        pointer_id: 1,
        device,
        timestamp_us: ts_us,
        position: Point { x, y },
        raw_position: Point { x, y },
        pressure: 1.0,
        is_in_contact: true,
        is_left_button: true,
        ..PointerSample::default()
    }
}

fn touch(x: f64, y: f64, ts_us: u64) -> PointerSample {
    sample(DeviceType::Touch, x, y, ts_us)
}

fn pen(x: f64, y: f64, ts_us: u64) -> PointerSample {
    sample(DeviceType::Pen, x, y, ts_us)
}

fn mouse_left(x: f64, y: f64, ts_us: u64) -> PointerSample {
    sample(DeviceType::Mouse, x, y, ts_us)
}

fn mouse_right(x: f64, y: f64, ts_us: u64) -> PointerSample {
    PointerSample {
        is_left_button: false,
        is_right_button: true,
        ..sample(DeviceType::Mouse, x, y, ts_us)
    }
}

fn tapped(x: f64, y: f64, tap_count: u32, device: DeviceType) -> GestureEvent {
    GestureEvent::Tapped {
        pointer_id: 1,
        device,
        position: Point { x, y },
        tap_count,
    }
}

fn right_tapped(x: f64, y: f64, device: DeviceType) -> GestureEvent {
    GestureEvent::RightTapped {
        pointer_id: 1,
        device,
        position: Point { x, y },
    }
}

fn holding(x: f64, y: f64, state: HoldingState) -> GestureEvent {
    GestureEvent::Holding {
        pointer_id: 1,
        device: DeviceType::Touch,
        position: Point { x, y },
        state,
    }
}

fn dragging(device: DeviceType, x: f64, y: f64, state: DraggingState) -> GestureEvent {
    GestureEvent::Dragging {
        pointer_id: 1,
        device,
        position: Point { x, y },
        state,
    }
}

fn drain(sut: &mut GestureRecognizer) -> Vec<GestureEvent> {
    let mut events = Vec::new();
    sut.drain_events(&mut events);
    events
}

#[test]
fn gesture_tracer_tap_inside_slop_raises_one_tapped() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);

    sut.process_down_event(touch(10.0, 10.0, 0));
    sut.process_up_event(touch(12.0, 11.0, 50_000));

    assert_eq!(drain(&mut sut), vec![tapped(10.0, 10.0, 1, DeviceType::Touch)]);
}

#[test]
fn gesture_tracer_move_past_slop_raises_no_tapped() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);

    sut.process_down_event(touch(10.0, 10.0, 0));
    sut.process_move_events(&[touch(25.0, 10.0, 20_000)]);
    sut.process_up_event(touch(25.0, 10.0, 50_000));

    assert!(drain(&mut sut).is_empty());
}

// ---- Task 2 behaviours ----

#[test]
fn gesture_double_tap_within_window_raises_tapped_then_double_tap() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::DOUBLE_TAP);

    sut.process_down_event(touch(25.0, 25.0, 0));
    sut.process_move_events(&[touch(26.0, 26.0, 10_000)]);
    sut.process_up_event(touch(27.0, 27.0, 20_000));
    assert_eq!(drain(&mut sut), vec![tapped(25.0, 25.0, 1, DeviceType::Touch)]);

    // 300 ms after the first up, within 10 px: double tap on down.
    sut.process_down_event(touch(28.0, 28.0, 320_000));
    assert_eq!(drain(&mut sut), vec![tapped(28.0, 28.0, 2, DeviceType::Touch)]);
}

#[test]
fn gesture_slow_second_tap_raises_two_tapped() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::DOUBLE_TAP);

    sut.process_down_event(touch(25.0, 25.0, 0));
    sut.process_up_event(touch(25.0, 25.0, 1_000));
    assert_eq!(drain(&mut sut), vec![tapped(25.0, 25.0, 1, DeviceType::Touch)]);

    // 600 ms after the first up: too slow for a double tap.
    sut.process_down_event(touch(25.0, 25.0, 601_000));
    sut.process_up_event(touch(25.0, 25.0, 602_000));
    assert_eq!(drain(&mut sut), vec![tapped(25.0, 25.0, 1, DeviceType::Touch)]);
}

#[test]
fn gesture_double_tap_second_tap_outside_slop_raises_two_tapped() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::DOUBLE_TAP);

    sut.process_down_event(touch(25.0, 25.0, 0));
    sut.process_up_event(touch(25.0, 25.0, 1_000));
    assert_eq!(drain(&mut sut), vec![tapped(25.0, 25.0, 1, DeviceType::Touch)]);

    // Second tap 15 px away: a second single tap, not a double tap.
    sut.process_down_event(touch(40.0, 25.0, 100_000));
    sut.process_up_event(touch(40.0, 25.0, 101_000));
    assert_eq!(drain(&mut sut), vec![tapped(40.0, 25.0, 1, DeviceType::Touch)]);
}

#[test]
fn gesture_right_tap_mouse_raises_right_tapped_only() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::RIGHT_TAP);

    sut.process_down_event(mouse_right(25.0, 25.0, 0));
    sut.process_up_event(mouse_right(27.0, 27.0, 1_000));

    assert_eq!(drain(&mut sut), vec![right_tapped(25.0, 25.0, DeviceType::Mouse)]);
}

#[test]
fn gesture_right_tap_pen_barrel_raises_right_tapped() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::RIGHT_TAP);

    let barrel = |x: f64, y: f64, ts: u64| PointerSample {
        is_left_button: false,
        is_barrel_button: true,
        ..pen(x, y, ts)
    };
    sut.process_down_event(barrel(25.0, 25.0, 0));
    sut.process_up_event(barrel(27.0, 27.0, 1_000));

    assert_eq!(drain(&mut sut), vec![right_tapped(25.0, 25.0, DeviceType::Pen)]);
}

#[test]
fn gesture_holding_touch_release_raises_holding_and_right_tap() {
    let queue = test_dispatcher();
    queue.pump(0).unwrap();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(
        GestureSettings::TAP | GestureSettings::HOLD | GestureSettings::RIGHT_TAP,
    );

    sut.process_down_event(touch(25.0, 25.0, 0));
    assert!(drain(&mut sut).is_empty());

    queue.pump(799_999_999).unwrap();
    assert!(drain(&mut sut).is_empty(), "holding fires only at the 800 ms pump");

    queue.pump(800_000_000).unwrap();
    assert_eq!(drain(&mut sut), vec![holding(25.0, 25.0, HoldingState::Started)]);

    sut.process_up_event(touch(25.0, 25.0, 900_000));
    assert_eq!(
        drain(&mut sut),
        vec![
            holding(25.0, 25.0, HoldingState::Completed),
            right_tapped(25.0, 25.0, DeviceType::Touch),
        ]
    );
}

#[test]
fn gesture_holding_touch_move_cancels_holding() {
    let queue = test_dispatcher();
    queue.pump(0).unwrap();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::HOLD);

    sut.process_down_event(touch(25.0, 25.0, 0));
    queue.pump(800_000_000).unwrap();
    assert_eq!(drain(&mut sut), vec![holding(25.0, 25.0, HoldingState::Started)]);

    sut.process_move_events(&[touch(45.0, 25.0, 900_000)]);
    assert_eq!(drain(&mut sut), vec![holding(25.0, 25.0, HoldingState::Canceled)]);
}

#[test]
fn gesture_holding_requires_min_pressure() {
    let queue = test_dispatcher();
    queue.pump(0).unwrap();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::HOLD);

    let mut low_pressure = touch(25.0, 25.0, 0);
    low_pressure.pressure = 0.5;
    sut.process_down_event(low_pressure);

    queue.pump(800_000_000).unwrap();
    queue.pump(900_000_000).unwrap();
    assert!(drain(&mut sut).is_empty(), "pressure below 0.75 must not hold");

    sut.process_up_event(PointerSample { timestamp_us: 900_000, ..low_pressure });
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn gesture_holding_disabled_does_not_start_timer() {
    let queue = test_dispatcher();
    queue.pump(0).unwrap();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);

    sut.process_down_event(touch(25.0, 25.0, 0));
    assert_eq!(queue.next_wake(), None, "holding disabled: no timer started");

    queue.pump(900_000_000).unwrap();
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn gesture_cancel_during_holding_cancels_and_removes_pointer() {
    let queue = test_dispatcher();
    queue.pump(0).unwrap();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::HOLD);

    sut.process_down_event(touch(25.0, 25.0, 0));
    queue.pump(800_000_000).unwrap();
    assert_eq!(drain(&mut sut), vec![holding(25.0, 25.0, HoldingState::Started)]);

    sut.process_cancel(1);
    assert_eq!(drain(&mut sut), vec![holding(25.0, 25.0, HoldingState::Canceled)]);
    assert_eq!(sut.tracked_pointer_count(), 0);
    assert!(!sut.is_active());
}

#[test]
fn gesture_drag_touch_starts_after_delay() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG);

    sut.process_down_event(touch(25.0, 25.0, 0));
    sut.process_move_events(&[touch(26.0, 26.0, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 1)]);
    assert!(drain(&mut sut).is_empty());

    sut.process_move_events(&[touch(50.0, 50.0, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 2)]);
    assert_eq!(
        drain(&mut sut),
        vec![dragging(DeviceType::Touch, 50.0, 50.0, DraggingState::Started)]
    );
}

#[test]
fn gesture_drag_touch_immediate_move_does_not_start() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG);

    sut.process_down_event(touch(25.0, 25.0, 0));
    sut.process_move_events(&[touch(50.0, 50.0, 1)]);
    sut.process_move_events(&[touch(25.0, 25.0, 2)]);
    sut.process_move_events(&[touch(25.0, 25.0, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 1)]);
    sut.process_move_events(&[touch(50.0, 50.0, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 2)]);

    assert!(drain(&mut sut).is_empty());
}

#[test]
fn gesture_drag_mouse_starts_immediately() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG);

    sut.process_down_event(mouse_left(25.0, 25.0, 0));
    sut.process_move_events(&[mouse_left(50.0, 50.0, 1)]);

    assert_eq!(
        drain(&mut sut),
        vec![dragging(DeviceType::Mouse, 50.0, 50.0, DraggingState::Started)]
    );
}

#[test]
fn gesture_repeated_downs_keep_pointer_map_bounded() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);

    for id in 1..=5 {
        sut.process_down_event(PointerSample { pointer_id: id, ..touch(10.0, 10.0, 0) });
    }
    assert_eq!(sut.tracked_pointer_count(), 5);

    // A repeated down replaces the pointer's gesture rather than growing the map.
    for _ in 0..10 {
        sut.process_down_event(PointerSample { pointer_id: 1, ..touch(10.0, 10.0, 0) });
    }
    assert_eq!(sut.tracked_pointer_count(), 5);

    sut.process_up_event(PointerSample { pointer_id: 1, ..touch(10.0, 10.0, 1) });
    assert_eq!(sut.tracked_pointer_count(), 4);
    sut.process_cancel(2);
    assert_eq!(sut.tracked_pointer_count(), 3);
    sut.complete_gesture();
    assert_eq!(sut.tracked_pointer_count(), 0);
}

#[test]
fn gesture_drop_mid_hold_removes_timer() {
    let queue = test_dispatcher();
    queue.pump(0).unwrap();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::HOLD);

    sut.process_down_event(touch(25.0, 25.0, 0));
    assert!(queue.next_wake().is_some(), "holding timer scheduled");

    drop(sut);
    assert_eq!(queue.next_wake(), None, "timer removed when the recogniser is dropped");

    queue.pump(800_000_000).unwrap();
    assert_eq!(queue.next_wake(), None);
}

#[test]
fn gesture_holding_timer_invokes_notify_hook() {
    let queue = test_dispatcher();
    queue.pump(0).unwrap();
    NOTIFY_CALLS.with(|c| c.set(0));
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::HOLD);
    sut.set_notify(count_notify, std::ptr::null_mut());

    sut.process_down_event(touch(25.0, 25.0, 0));
    queue.pump(800_000_000).unwrap();

    assert_eq!(NOTIFY_CALLS.with(|c| c.get()), 1);
}

#[test]
fn gesture_sync_tap_does_not_invoke_notify_hook() {
    let _queue = test_dispatcher();
    NOTIFY_CALLS.with(|c| c.set(0));
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);
    sut.set_notify(count_notify, std::ptr::null_mut());

    sut.process_down_event(touch(25.0, 25.0, 0));
    sut.process_up_event(touch(25.0, 25.0, 1_000));

    assert_eq!(NOTIFY_CALLS.with(|c| c.get()), 0);
}
