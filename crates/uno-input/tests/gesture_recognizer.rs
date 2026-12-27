//! Gesture recogniser tests (TREE-05). The ported rows of Uno's
//! `Given_GestureRecognizer.cs` are added by Task 3; these are the tracer slice and the
//! Task 2 behaviour tests on the fake pump clock.

use std::cell::Cell;
use std::ffi::c_void;

use uno_dispatch::{DispatcherQueue, HostCallbacks};
use uno_input::gesture::{
    DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS, HOLD_MIN_DELAY_MICROSECONDS,
    MULTI_TAP_MAX_DELAY_MICROSECONDS, TAP_MAX_X_DELTA, TAP_MAX_Y_DELTA,
};
use uno_input::gesture_recognizer::{
    DraggingState, GestureEvent, GestureRecognizer, HoldingState,
};
use uno_input::gesture_settings::GestureSettings;
use uno_input::pointer_sample::DeviceType::{self, Mouse, Pen, Touch};
use uno_input::pointer_sample::PointerSample;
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

fn tap_event(x: f64, y: f64, tap_count: u32, device: DeviceType) -> GestureEvent {
    GestureEvent::Tapped {
        pointer_id: 1,
        device,
        position: Point { x, y },
        tap_count,
    }
}

fn right_tap_event(x: f64, y: f64, device: DeviceType) -> GestureEvent {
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

/// Drain events, dropping the internal `ManipulationStarting` notification: the drag tests
/// assert the Dragging stream; drag is carried by Uno's Manipulation, which also raises
/// ManipulationStarting for the drag manipulation as upstream does.
fn drain_dragging(sut: &mut GestureRecognizer) -> Vec<GestureEvent> {
    drain(sut)
        .into_iter()
        .filter(|e| !matches!(e, GestureEvent::ManipulationStarting { .. }))
        .collect()
}

#[test]
fn gesture_tracer_tap_inside_slop_raises_one_tapped() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);

    sut.process_down_event(touch(10.0, 10.0, 0));
    sut.process_up_event(touch(12.0, 11.0, 50_000));

    assert_eq!(drain(&mut sut), vec![tap_event(10.0, 10.0, 1, DeviceType::Touch)]);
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
    assert_eq!(drain(&mut sut), vec![tap_event(25.0, 25.0, 1, DeviceType::Touch)]);

    // 300 ms after the first up, within 10 px: double tap on down.
    sut.process_down_event(touch(28.0, 28.0, 320_000));
    assert_eq!(drain(&mut sut), vec![tap_event(28.0, 28.0, 2, DeviceType::Touch)]);
}

#[test]
fn gesture_slow_second_tap_raises_two_tapped() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::DOUBLE_TAP);

    sut.process_down_event(touch(25.0, 25.0, 0));
    sut.process_up_event(touch(25.0, 25.0, 1_000));
    assert_eq!(drain(&mut sut), vec![tap_event(25.0, 25.0, 1, DeviceType::Touch)]);

    // 600 ms after the first up: too slow for a double tap.
    sut.process_down_event(touch(25.0, 25.0, 601_000));
    sut.process_up_event(touch(25.0, 25.0, 602_000));
    assert_eq!(drain(&mut sut), vec![tap_event(25.0, 25.0, 1, DeviceType::Touch)]);
}

#[test]
fn gesture_double_tap_second_tap_outside_slop_raises_two_tapped() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::DOUBLE_TAP);

    sut.process_down_event(touch(25.0, 25.0, 0));
    sut.process_up_event(touch(25.0, 25.0, 1_000));
    assert_eq!(drain(&mut sut), vec![tap_event(25.0, 25.0, 1, DeviceType::Touch)]);

    // Second tap 15 px away: a second single tap, not a double tap.
    sut.process_down_event(touch(40.0, 25.0, 100_000));
    sut.process_up_event(touch(40.0, 25.0, 101_000));
    assert_eq!(drain(&mut sut), vec![tap_event(40.0, 25.0, 1, DeviceType::Touch)]);
}

#[test]
fn gesture_right_tap_mouse_raises_right_tapped_only() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::RIGHT_TAP);

    sut.process_down_event(mouse_right(25.0, 25.0, 0));
    sut.process_up_event(mouse_right(27.0, 27.0, 1_000));

    assert_eq!(drain(&mut sut), vec![right_tap_event(25.0, 25.0, DeviceType::Mouse)]);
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

    assert_eq!(drain(&mut sut), vec![right_tap_event(25.0, 25.0, DeviceType::Pen)]);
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
            right_tap_event(25.0, 25.0, DeviceType::Touch),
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

/// Uno starts the hold without a look at the pressure (GestureRecognizer.Gesture.cs:225-228): a
/// browser reports 0.5 for a finger, and many digitizers report nothing.
#[test]
fn gesture_holding_starts_at_any_pressure() {
    for pressure in [0.0, 0.5, 1.0] {
        let queue = test_dispatcher();
        queue.pump(0).unwrap();
        let mut sut = GestureRecognizer::new();
        sut.set_gesture_settings(GestureSettings::HOLD);

        let down = PointerSample { pressure, ..touch(25.0, 25.0, 0) };
        sut.process_down_event(down);
        queue.pump(799_999_999).unwrap();
        assert!(drain(&mut sut).is_empty(), "pressure {pressure}: not before 800 ms");
        queue.pump(800_000_000).unwrap();
        assert_eq!(drain(&mut sut), vec![holding(25.0, 25.0, HoldingState::Started)], "pressure {pressure}");
        queue.pump(900_000_000).unwrap();
        assert!(drain(&mut sut).is_empty(), "pressure {pressure}: once");

        sut.process_up_event(PointerSample { timestamp_us: 900_000, ..down });
        assert_eq!(drain(&mut sut), vec![holding(25.0, 25.0, HoldingState::Completed)], "pressure {pressure}");
    }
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
    assert!(drain_dragging(&mut sut).is_empty());

    sut.process_move_events(&[touch(50.0, 50.0, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 2)]);
    assert_eq!(
        drain_dragging(&mut sut),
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

    assert!(drain_dragging(&mut sut).is_empty());
}

#[test]
fn gesture_drag_mouse_starts_immediately() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG);

    sut.process_down_event(mouse_left(25.0, 25.0, 0));
    sut.process_move_events(&[mouse_left(50.0, 50.0, 1)]);

    assert_eq!(
        drain_dragging(&mut sut),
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

// ---- Ported rows of uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs ----

#[derive(Clone, Copy)]
struct Props {
    left: bool,
    right: bool,
    barrel: bool,
    pressure: f32,
}

// Uno's GestureRecognizerTestExtensions pointer property sets.
const LEFT: Props = Props { left: true, right: false, barrel: false, pressure: 1.0 };
const RIGHT: Props = Props { left: false, right: true, barrel: false, pressure: 1.0 };

fn point(x: f64, y: f64, device: DeviceType, props: Props, ts: u64) -> PointerSample {
    PointerSample {
        pointer_id: 1,
        device,
        timestamp_us: ts,
        position: Point { x, y },
        raw_position: Point { x, y },
        pressure: props.pressure,
        is_in_contact: true,
        is_left_button: props.left,
        is_right_button: props.right,
        is_barrel_button: props.barrel,
        is_eraser: false,
    }
}

fn down(sut: &mut GestureRecognizer, x: f64, y: f64, device: DeviceType, props: Props, ts: u64) {
    sut.process_down_event(point(x, y, device, props, ts));
}

fn mv(sut: &mut GestureRecognizer, x: f64, y: f64, device: DeviceType, props: Props, ts: u64) {
    sut.process_move_events(&[point(x, y, device, props, ts)]);
}

fn up(sut: &mut GestureRecognizer, x: f64, y: f64, device: DeviceType, props: Props, ts: u64) {
    sut.process_up_event(point(x, y, device, props, ts));
}

#[test]
fn tapped() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 1);
    assert!(drain(&mut sut).is_empty());

    assert!(!sut.can_be_double_tap(&point(28.0, 28.0, Touch, LEFT, 2)));
    up(&mut sut, 27.0, 27.0, Touch, LEFT, 3);
    assert_eq!(drain(&mut sut), vec![tap_event(25.0, 25.0, 1, Touch)]);
}

#[test]
fn tapped_duration() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 1);
    assert!(drain(&mut sut).is_empty());

    assert!(!sut.can_be_double_tap(&point(28.0, 28.0, Touch, LEFT, 2)));
    up(&mut sut, 27.0, 27.0, Touch, LEFT, i64::MAX as u64);
    assert_eq!(drain(&mut sut), vec![tap_event(25.0, 25.0, 1, Touch)]);
}

#[test]
fn tapped_duration_when_suppresses_tap_on_hold() {
    let _q = test_dispatcher();
    for (device, is_tap) in [(Touch, false), (Pen, false), (Mouse, true)] {
        let mut sut = GestureRecognizer::new();
        sut.set_gesture_settings(GestureSettings::TAP);
        sut.set_suppresses_tap_on_hold(true);

        down(&mut sut, 25.0, 25.0, device, LEFT, 1);
        up(&mut sut, 25.0, 25.0, device, LEFT, HOLD_MIN_DELAY_MICROSECONDS + 2);

        assert_eq!(drain(&mut sut).len(), usize::from(is_tap), "device {device:?}");
    }
}

#[test]
fn double_tapped_after_hold_when_suppresses_tap_on_hold() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::DOUBLE_TAP);
    sut.set_suppresses_tap_on_hold(true);

    const HOLD_END: u64 = HOLD_MIN_DELAY_MICROSECONDS + 2;
    down(&mut sut, 25.0, 25.0, Touch, LEFT, 1);
    up(&mut sut, 25.0, 25.0, Touch, LEFT, HOLD_END);
    down(&mut sut, 25.0, 25.0, Touch, LEFT, HOLD_END + 1);
    up(&mut sut, 25.0, 25.0, Touch, LEFT, HOLD_END + 2);

    let taps = drain(&mut sut);
    assert_eq!(taps.len(), 1);
    assert!(matches!(taps[0], GestureEvent::Tapped { tap_count: 1, .. }));
}

#[test]
fn is_hold_when_holding_raised_for_the_press() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::HOLD);
    sut.set_suppresses_tap_on_hold(true);

    const PRESSED: u64 = 7_000_001;
    let down_point = point(25.0, 25.0, Touch, LEFT, PRESSED);
    sut.process_down_event(down_point);

    assert!(!GestureRecognizer::is_hold(down_point.pointer_identifier(), PRESSED, PRESSED + 1));
    mv(&mut sut, 25.0, 25.0, Touch, LEFT, PRESSED + HOLD_MIN_DELAY_MICROSECONDS + 1);

    assert!(GestureRecognizer::is_hold(down_point.pointer_identifier(), PRESSED, PRESSED + 1));
    assert!(!GestureRecognizer::is_hold(
        down_point.pointer_identifier(),
        PRESSED + 2,
        PRESSED + 3
    ));
}

#[test]
fn tapped_when_holding_raised_for_the_press_by_another_recognizer() {
    let _q = test_dispatcher();
    let mut holder = GestureRecognizer::new();
    holder.set_gesture_settings(GestureSettings::HOLD);
    holder.set_suppresses_tap_on_hold(true);
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);
    sut.set_suppresses_tap_on_hold(true);

    const PRESSED: u64 = 7_100_001;
    down(&mut holder, 25.0, 25.0, Touch, LEFT, PRESSED);
    down(&mut sut, 25.0, 25.0, Touch, LEFT, PRESSED);
    mv(&mut holder, 25.0, 25.0, Touch, LEFT, PRESSED + HOLD_MIN_DELAY_MICROSECONDS + 1);
    up(&mut sut, 25.0, 25.0, Touch, LEFT, PRESSED + 1);

    assert!(drain(&mut sut).is_empty());
}

#[test]
fn tapped_delta_x() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 1);
    up(&mut sut, 25.0 + TAP_MAX_X_DELTA + 1.0, 25.0, Touch, LEFT, 2);
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn tapped_delta_x_back_over() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 1);
    mv(&mut sut, 25.0 + TAP_MAX_X_DELTA + 1.0, 25.0, Touch, LEFT, 2);
    up(&mut sut, 25.0, 25.0, Touch, LEFT, 3);
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn tapped_delta_y() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 1);
    up(&mut sut, 25.0, 25.0 + TAP_MAX_Y_DELTA + 1.0, Touch, LEFT, 2);
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn tapped_delta_y_back_over() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 1);
    mv(&mut sut, 25.0, 25.0 + TAP_MAX_Y_DELTA + 1.0, Touch, LEFT, 2);
    up(&mut sut, 25.0, 25.0, Touch, LEFT, 3);
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn double_tapped() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::DOUBLE_TAP);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 1);
    mv(&mut sut, 26.0, 26.0, Touch, LEFT, 2);
    assert!(drain(&mut sut).is_empty());

    up(&mut sut, 27.0, 27.0, Touch, LEFT, 3);
    let mut taps = drain(&mut sut);
    assert_eq!(taps, vec![tap_event(25.0, 25.0, 1, Touch)]);

    down(&mut sut, 28.0, 28.0, Touch, LEFT, 4);
    taps.extend(drain(&mut sut));
    assert_eq!(taps, vec![tap_event(25.0, 25.0, 1, Touch), tap_event(28.0, 28.0, 2, Touch)]);
}

#[test]
fn double_tapped_without_tapped() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::DOUBLE_TAP);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 1);
    assert!(drain(&mut sut).is_empty());

    mv(&mut sut, 26.0, 26.0, Touch, LEFT, 2);

    assert!(!sut.can_be_double_tap(&point(28.0, 28.0, Touch, LEFT, 3)));
    up(&mut sut, 27.0, 27.0, Touch, LEFT, i64::MAX as u64);
    assert_eq!(drain(&mut sut), vec![tap_event(25.0, 25.0, 1, Touch)]);
}

#[test]
fn double_tapped_duration() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::DOUBLE_TAP);

    // Tapped
    down(&mut sut, 25.0, 25.0, Touch, LEFT, 0);
    up(&mut sut, 26.0, 26.0, Touch, LEFT, 1);
    assert_eq!(drain(&mut sut), vec![tap_event(25.0, 25.0, 1, Touch)]);

    // Double tapped
    let too_slow = point(
        25.0,
        25.0,
        Touch,
        LEFT,
        1 + MULTI_TAP_MAX_DELAY_MICROSECONDS + 1,
    );
    assert!(!sut.can_be_double_tap(&too_slow));
    sut.process_down_event(too_slow);
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn double_tapped_delta_x() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::DOUBLE_TAP);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 1);
    up(&mut sut, 25.0, 25.0, Touch, LEFT, 2);
    assert_eq!(drain(&mut sut), vec![tap_event(25.0, 25.0, 1, Touch)]);

    down(&mut sut, 25.0 + TAP_MAX_X_DELTA + 1.0, 25.0, Touch, LEFT, 3);
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn double_tapped_delta_y() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP | GestureSettings::DOUBLE_TAP);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 1);
    up(&mut sut, 25.0, 25.0, Touch, LEFT, 2);
    assert_eq!(drain(&mut sut), vec![tap_event(25.0, 25.0, 1, Touch)]);

    down(&mut sut, 25.0, 25.0 + TAP_MAX_Y_DELTA + 1.0, Touch, LEFT, 3);
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn right_tapped() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::RIGHT_TAP);

    down(&mut sut, 25.0, 25.0, Mouse, RIGHT, 1);
    assert!(drain(&mut sut).is_empty());

    assert!(!sut.can_be_double_tap(&point(28.0, 28.0, Mouse, RIGHT, 2)));
    up(&mut sut, 27.0, 27.0, Mouse, RIGHT, 3);
    assert_eq!(drain(&mut sut), vec![right_tap_event(25.0, 25.0, Mouse)]);
}

#[test]
fn right_tapped_duration() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::RIGHT_TAP);

    down(&mut sut, 25.0, 25.0, Mouse, RIGHT, 1);
    assert!(drain(&mut sut).is_empty());

    assert!(!sut.can_be_double_tap(&point(28.0, 28.0, Mouse, RIGHT, 2)));
    up(&mut sut, 27.0, 27.0, Mouse, RIGHT, i64::MAX as u64);
    assert_eq!(drain(&mut sut), vec![right_tap_event(25.0, 25.0, Mouse)]);
}

#[test]
fn right_tapped_delta_x() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::RIGHT_TAP);

    down(&mut sut, 25.0, 25.0, Mouse, RIGHT, 1);
    up(&mut sut, 25.0 + TAP_MAX_X_DELTA + 1.0, 25.0, Mouse, RIGHT, 2);
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn right_tapped_delta_x_back_over() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::RIGHT_TAP);

    down(&mut sut, 25.0, 25.0, Mouse, RIGHT, 1);
    mv(&mut sut, 25.0 + TAP_MAX_X_DELTA + 1.0, 25.0, Mouse, RIGHT, 2);
    up(&mut sut, 25.0, 25.0, Mouse, RIGHT, 3);
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn right_tapped_delta_y() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::RIGHT_TAP);

    down(&mut sut, 25.0, 25.0, Mouse, RIGHT, 1);
    up(&mut sut, 25.0, 25.0 + TAP_MAX_Y_DELTA + 1.0, Mouse, RIGHT, 2);
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn right_tapped_delta_y_back_over() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::RIGHT_TAP);

    down(&mut sut, 25.0, 25.0, Mouse, RIGHT, 1);
    mv(&mut sut, 25.0, 25.0 + TAP_MAX_Y_DELTA + 1.0, Mouse, RIGHT, 2);
    up(&mut sut, 25.0, 25.0, Mouse, RIGHT, 3);
    assert!(drain(&mut sut).is_empty());
}

#[test]
fn drag_started_mouse_immediate() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG);

    down(&mut sut, 25.0, 25.0, Mouse, LEFT, 0);
    mv(&mut sut, 50.0, 50.0, Mouse, LEFT, 1);

    assert_eq!(
        drain_dragging(&mut sut),
        vec![dragging(Mouse, 50.0, 50.0, DraggingState::Started)]
    );
}

#[test]
fn drag_started_mouse_hold() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG);

    down(&mut sut, 25.0, 25.0, Mouse, LEFT, 0);
    mv(&mut sut, 26.0, 26.0, Mouse, LEFT, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 1);
    mv(&mut sut, 50.0, 50.0, Mouse, LEFT, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 2);

    assert_eq!(
        drain_dragging(&mut sut),
        vec![dragging(Mouse, 50.0, 50.0, DraggingState::Started)]
    );
}

#[test]
fn drag_started_pen_immediate() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG);

    down(&mut sut, 25.0, 25.0, Pen, LEFT, 0);
    mv(&mut sut, 50.0, 50.0, Pen, LEFT, 1);

    assert_eq!(
        drain_dragging(&mut sut),
        vec![dragging(Pen, 50.0, 50.0, DraggingState::Started)]
    );
}

#[test]
fn drag_started_pen_hold() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG);

    down(&mut sut, 25.0, 25.0, Pen, LEFT, 0);
    mv(&mut sut, 26.0, 26.0, Pen, LEFT, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 1);
    mv(&mut sut, 50.0, 50.0, Pen, LEFT, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 2);

    assert_eq!(
        drain_dragging(&mut sut),
        vec![dragging(Pen, 50.0, 50.0, DraggingState::Started)]
    );
}

#[test]
fn drag_started_touch_immediate() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 0);
    mv(&mut sut, 50.0, 50.0, Touch, LEFT, 1);

    assert!(drain_dragging(&mut sut).is_empty());
}

#[test]
fn drag_started_touch_hold() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 0);
    mv(&mut sut, 26.0, 26.0, Touch, LEFT, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 1);
    mv(&mut sut, 50.0, 50.0, Touch, LEFT, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 2);

    assert_eq!(
        drain_dragging(&mut sut),
        vec![dragging(Touch, 50.0, 50.0, DraggingState::Started)]
    );
}

#[test]
fn drag_started_touch_moved_too_far() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 0);
    mv(&mut sut, 50.0, 50.0, Touch, LEFT, 1);
    mv(&mut sut, 25.0, 25.0, Touch, LEFT, 2);
    mv(&mut sut, 25.0, 25.0, Touch, LEFT, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 1);
    mv(&mut sut, 50.0, 50.0, Touch, LEFT, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 2);

    assert!(drain_dragging(&mut sut).is_empty());
}

#[test]
fn drag_complete_gesture() {
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 0);
    mv(&mut sut, 26.0, 26.0, Touch, LEFT, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 1);
    mv(&mut sut, 50.0, 50.0, Touch, LEFT, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 2);
    mv(&mut sut, 51.0, 51.0, Touch, LEFT, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 1);
    up(&mut sut, 52.0, 52.0, Touch, LEFT, DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS + 2);

    assert_eq!(
        drain_dragging(&mut sut),
        vec![
            dragging(Touch, 50.0, 50.0, DraggingState::Started),
            dragging(Touch, 51.0, 51.0, DraggingState::Continuing),
            dragging(Touch, 52.0, 52.0, DraggingState::Completed),
        ]
    );
}

#[test]
fn drag_and_holding_touch() {
    let delay = DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS.max(HOLD_MIN_DELAY_MICROSECONDS);
    let _q = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::DRAG | GestureSettings::HOLD);

    down(&mut sut, 25.0, 25.0, Touch, LEFT, 0);
    mv(&mut sut, 26.0, 26.0, Touch, LEFT, delay + 1);
    assert_eq!(drain_dragging(&mut sut), vec![holding(25.0, 25.0, HoldingState::Started)]);

    mv(&mut sut, 50.0, 50.0, Touch, LEFT, delay + 2);
    assert_eq!(
        drain_dragging(&mut sut),
        vec![
            holding(25.0, 25.0, HoldingState::Canceled),
            dragging(Touch, 50.0, 50.0, DraggingState::Started),
        ]
    );
}
