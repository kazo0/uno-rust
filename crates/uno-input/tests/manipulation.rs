//! Manipulation engine tests (TREE-05) on the fake pump clock.
//!
//! The tracer slice lives here; the ported rows of Uno's `Given_GestureRecognizer.cs` are added
//! by the later tasks of plan 05-05.

use std::ffi::c_void;

use uno_dispatch::{DispatcherQueue, HostCallbacks};
use uno_input::gesture_recognizer::{GestureEvent, GestureRecognizer};
use uno_input::gesture_settings::GestureSettings;
use uno_input::manipulation_types::{ManipulationDelta, ManipulationVelocities};
use uno_input::pointer_sample::{DeviceType, PointerSample};
use uno_types::Point;

extern "C" fn noop(_: *mut c_void) {}

fn test_dispatcher() -> DispatcherQueue {
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    })
}

fn touch(pointer_id: u32, x: f64, y: f64, ts_us: u64) -> PointerSample {
    PointerSample {
        pointer_id,
        device: DeviceType::Touch,
        timestamp_us: ts_us,
        position: Point { x, y },
        raw_position: Point { x, y },
        pressure: 1.0,
        is_in_contact: true,
        is_left_button: true,
        ..PointerSample::default()
    }
}

fn drain(sut: &mut GestureRecognizer) -> Vec<GestureEvent> {
    let mut events = Vec::new();
    sut.drain_events(&mut events);
    events
}

fn translation(x: f64, y: f64) -> ManipulationDelta {
    ManipulationDelta {
        translation: Point { x, y },
        rotation: 0.0,
        scale: 1.0,
        expansion: 0.0,
    }
}

#[test]
fn manipulation_tracer_one_finger_drag_raises_started_delta_and_completed() {
    let _queue = test_dispatcher();
    let settings =
        GestureSettings::MANIPULATION_TRANSLATE_X | GestureSettings::MANIPULATION_TRANSLATE_Y;
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(settings);

    sut.process_down_event(touch(1, 0.0, 0.0, 0));
    assert_eq!(
        drain(&mut sut),
        vec![GestureEvent::ManipulationStarting {
            pointer_id: 1,
            device: DeviceType::Touch,
            position: Point { x: 0.0, y: 0.0 },
            settings,
        }]
    );

    // 5 px is below the 10 px touch start threshold: no Started yet.
    sut.process_move_events(&[touch(1, 5.0, 0.0, 8_000)]);
    assert!(drain(&mut sut).is_empty(), "no Started below the touch start threshold");

    // Crossing the threshold raises Started with the whole travel as cumulative and no Delta.
    sut.process_move_events(&[touch(1, 20.0, 0.0, 16_000)]);
    assert_eq!(
        drain(&mut sut),
        vec![GestureEvent::ManipulationStarted {
            pointer_id: 1,
            device: DeviceType::Touch,
            position: Point { x: 0.0, y: 0.0 },
            cumulative: translation(20.0, 0.0),
        }]
    );

    // Further movement raises a Delta: 20 px since the last commit, 40 px cumulative.
    sut.process_move_events(&[touch(1, 40.0, 0.0, 24_000)]);
    assert_eq!(
        drain(&mut sut),
        vec![GestureEvent::ManipulationUpdated {
            pointer_id: 1,
            device: DeviceType::Touch,
            position: Point { x: 40.0, y: 0.0 },
            delta: translation(20.0, 0.0),
            cumulative: translation(40.0, 0.0),
            // Uno computes the velocity over the oldest sample within the 100 ms window: the
            // down at (0, 0) -> 40 px over 24 ms.
            velocities: ManipulationVelocities {
                linear: Point { x: (40.0_f32 / 24.0_f32) as f64, y: 0.0 },
                angular: 0.0,
                expansion: 0.0,
            },
            is_inertial: false,
        }]
    );

    // Releasing completes the manipulation, not inertial.
    sut.process_up_event(touch(1, 40.0, 0.0, 32_000));
    let events = drain(&mut sut);
    assert_eq!(
        events,
        vec![GestureEvent::ManipulationCompleted {
            pointer_id: 1,
            device: DeviceType::Touch,
            position: Point { x: 40.0, y: 0.0 },
            cumulative: translation(40.0, 0.0),
            // Down (0, 0) -> up (40, 0) over 32 ms.
            velocities: ManipulationVelocities {
                linear: Point { x: (40.0_f32 / 32.0_f32) as f64, y: 0.0 },
                angular: 0.0,
                expansion: 0.0,
            },
            is_inertial: false,
        }]
    );
}

// ---- Task 2 behaviour tests (TDD: written before the engine extensions) ----

use uno_input::inertia_processor::{InertiaError, InertiaProcessor};

fn mouse(pointer_id: u32, x: f64, y: f64, ts_us: u64) -> PointerSample {
    PointerSample {
        pointer_id,
        device: DeviceType::Mouse,
        timestamp_us: ts_us,
        position: Point { x, y },
        raw_position: Point { x, y },
        pressure: 1.0,
        is_in_contact: true,
        is_left_button: true,
        ..PointerSample::default()
    }
}

fn delta(
    translation: (f64, f64),
    rotation: f32,
    scale: f32,
    expansion: f32,
) -> ManipulationDelta {
    ManipulationDelta {
        translation: Point { x: translation.0, y: translation.1 },
        rotation,
        scale,
        expansion,
    }
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    let tolerance = 1e-5 * expected.abs().max(1.0);
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: expected {expected}, got {actual}"
    );
}

fn assert_delta_close(actual: ManipulationDelta, expected: ManipulationDelta, what: &str) {
    assert_close(actual.translation.x, expected.translation.x, &format!("{what}.translation.x"));
    assert_close(actual.translation.y, expected.translation.y, &format!("{what}.translation.y"));
    assert_close(actual.rotation as f64, expected.rotation as f64, &format!("{what}.rotation"));
    assert_close(actual.scale as f64, expected.scale as f64, &format!("{what}.scale"));
    assert_close(actual.expansion as f64, expected.expansion as f64, &format!("{what}.expansion"));
}

struct Recorder {
    events: Vec<GestureEvent>,
}

impl Recorder {
    fn new() -> Recorder {
        Recorder { events: Vec::new() }
    }

    fn drain(&mut self, sut: &mut GestureRecognizer) {
        sut.drain_events(&mut self.events);
    }

    fn pump(&mut self, queue: &DispatcherQueue, sut: &mut GestureRecognizer, now_ns: u64) {
        queue.pump(now_ns).unwrap();
        self.drain(sut);
    }

    /// Pump in `step_ns` steps from `start_ns` until a ManipulationCompleted is seen, bounded at
    /// 600 steps (T-05-11), and return the number of pump steps taken.
    fn pump_until_completed(
        &mut self,
        queue: &DispatcherQueue,
        sut: &mut GestureRecognizer,
        start_ns: u64,
        step_ns: u64,
    ) -> u32 {
        for step in 1..=600u32 {
            let now_ns = start_ns + step as u64 * step_ns;
            self.pump(queue, sut, now_ns);
            if self.events.iter().any(|e| matches!(e, GestureEvent::ManipulationCompleted { .. })) {
                return step;
            }
        }
        panic!("inertia did not raise ManipulationCompleted within 600 pump steps");
    }

    fn inertial_deltas(&self) -> Vec<&GestureEvent> {
        self.events
            .iter()
            .filter(|e| matches!(e, GestureEvent::ManipulationUpdated { is_inertial: true, .. }))
            .collect()
    }

    fn completed(&self) -> Vec<&GestureEvent> {
        self.events
            .iter()
            .filter(|e| matches!(e, GestureEvent::ManipulationCompleted { .. }))
            .collect()
    }

    fn inertia_starting_count(&self) -> usize {
        self.events
            .iter()
            .filter(|e| matches!(e, GestureEvent::ManipulationInertiaStarting { .. }))
            .count()
    }

    fn last_completed(&self) -> &GestureEvent {
        self.completed().last().copied().expect("a ManipulationCompleted was raised")
    }
}

fn cumulative_of(event: &GestureEvent) -> ManipulationDelta {
    match event {
        GestureEvent::ManipulationStarted { cumulative, .. } => *cumulative,
        GestureEvent::ManipulationUpdated { cumulative, .. } => *cumulative,
        GestureEvent::ManipulationCompleted { cumulative, .. } => *cumulative,
        _ => panic!("event has no cumulative: {event:?}"),
    }
}

fn delta_of(event: &GestureEvent) -> ManipulationDelta {
    match event {
        GestureEvent::ManipulationUpdated { delta, .. } => *delta,
        _ => panic!("event has no delta: {event:?}"),
    }
}

/// A standard 2 px/ms touch flick: down (10,10), move (100,100) after 100 ms, up (104,104)
/// 2 ms later. Raises Starting, Started (cumulative 90) and InertiaStarting (velocity 2 px/ms).
fn flick_2px_per_ms(sut: &mut GestureRecognizer, queue: &DispatcherQueue, rec: &mut Recorder) {
    queue.pump(0).unwrap();
    sut.process_down_event(touch(1, 10.0, 10.0, 0));
    sut.process_move_events(&[touch(1, 100.0, 100.0, 100_000)]);
    sut.process_up_event(touch(1, 104.0, 104.0, 102_000));
    rec.drain(sut);
}

const FRAME_40_MS_NS: u64 = 40_000_000;
const FRAME_1_30_S_NS: u64 = 1_000_000_000 / 30;

#[test]
fn manipulation_mouse_starts_after_four_pixels() {
    let _queue = test_dispatcher();
    let settings =
        GestureSettings::MANIPULATION_TRANSLATE_X | GestureSettings::MANIPULATION_TRANSLATE_Y;
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(settings);

    sut.process_down_event(mouse(1, 0.0, 0.0, 0));
    drain(&mut sut);
    sut.process_move_events(&[mouse(1, 3.0, 0.0, 8_000)]);
    assert!(drain(&mut sut).iter().all(|e| !matches!(e, GestureEvent::ManipulationStarted { .. })),
        "3 px is below the 4 px mouse start threshold");

    sut.process_move_events(&[mouse(1, 4.0, 0.0, 16_000)]);
    let events = drain(&mut sut);
    assert!(
        events.iter().any(|e| matches!(e, GestureEvent::ManipulationStarted { cumulative, .. }
            if cumulative.translation == Point { x: 4.0, y: 0.0 })),
        "mouse starts after 4 px: {events:?}"
    );

    // Touch needs 10 px, not 4.
    let mut touch_sut = GestureRecognizer::new();
    touch_sut.set_gesture_settings(settings);
    touch_sut.process_down_event(touch(1, 0.0, 0.0, 0));
    drain(&mut touch_sut);
    touch_sut.process_move_events(&[touch(1, 9.0, 0.0, 8_000)]);
    assert!(drain(&mut touch_sut).is_empty(), "touch does not start after 9 px");
    touch_sut.process_move_events(&[touch(1, 10.0, 0.0, 16_000)]);
    assert!(drain(&mut touch_sut).iter().any(|e| matches!(e, GestureEvent::ManipulationStarted { .. })),
        "touch starts at 10 px");
}

#[test]
fn manipulation_two_touches_scale_and_expansion() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(
        GestureSettings::MANIPULATION_TRANSLATE_X
            | GestureSettings::MANIPULATION_TRANSLATE_Y
            | GestureSettings::MANIPULATION_SCALE,
    );

    sut.process_down_event(touch(1, 0.0, 0.0, 0));
    sut.process_down_event(touch(2, 100.0, 0.0, 1_000));
    let events = drain(&mut sut);
    assert!(
        events.iter().any(|e| matches!(e, GestureEvent::ManipulationStarted { cumulative, .. }
            if cumulative.scale == 1.0 && cumulative.translation == Point { x: 0.0, y: 0.0 })),
        "two pointers start the manipulation with an empty cumulative: {events:?}"
    );

    // Move both touches apart symmetrically about the centre (50, 0): 100 px -> 200 px.
    sut.process_move_events(&[touch(1, -50.0, 0.0, 10_000)]);
    sut.process_move_events(&[touch(2, 150.0, 0.0, 20_000)]);
    let events = drain(&mut sut);
    let last = events.last().expect("a delta was raised");
    let cumulative = cumulative_of(last);
    assert_delta_close(cumulative, delta((0.0, 0.0), 0.0, 2.0, 100.0), "cumulative");
    let d = delta_of(last);
    assert_close(d.scale as f64, 4.0 / 3.0, "delta.scale");
    assert_close(d.expansion as f64, 50.0, "delta.expansion");
}

#[test]
fn manipulation_two_touches_rotation() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::MANIPULATION_ROTATE);

    sut.process_down_event(touch(1, 50.0, 0.0, 0));
    sut.process_down_event(touch(2, -50.0, 0.0, 1_000));
    assert!(drain(&mut sut).iter().any(|e| matches!(e, GestureEvent::ManipulationStarted { cumulative, .. }
        if cumulative.rotation == 0.0)));

    // Rotate the segment 90 degrees about the centre (0, 0) in two 45-degree moves.
    sut.process_move_events(&[touch(1, 0.0, 50.0, 10_000)]);
    sut.process_move_events(&[touch(2, 0.0, -50.0, 20_000)]);
    let events = drain(&mut sut);
    let last = events.last().expect("a delta was raised");
    let cumulative = cumulative_of(last);
    assert_close(cumulative.rotation as f64, 90.0, "cumulative.rotation");
    assert_close(cumulative.scale as f64, 1.0, "cumulative.scale");
    assert_close(delta_of(last).rotation as f64, 45.0, "delta.rotation");
}

#[test]
fn manipulation_translate_x_only_ignores_vertical() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::MANIPULATION_TRANSLATE_X);

    sut.process_down_event(touch(1, 0.0, 0.0, 0));
    drain(&mut sut);
    sut.process_move_events(&[touch(1, 0.0, 30.0, 16_000)]);
    assert!(drain(&mut sut).is_empty(), "vertical motion alone must not start TranslateX");

    sut.process_move_events(&[touch(1, 20.0, 30.0, 32_000)]);
    let events = drain(&mut sut);
    assert!(events.iter().any(|e| matches!(e, GestureEvent::ManipulationStarted { cumulative, .. }
        if cumulative.translation == Point { x: 20.0, y: 0.0 })));

    sut.process_move_events(&[touch(1, 40.0, 50.0, 48_000)]);
    let events = drain(&mut sut);
    let last = events.last().expect("a delta was raised");
    assert_eq!(cumulative_of(last).translation, Point { x: 40.0, y: 0.0 });
    assert_eq!(delta_of(last).translation, Point { x: 20.0, y: 0.0 });
}

#[test]
fn manipulation_rails_lock_dominant_axis() {
    let _queue = test_dispatcher();
    let base =
        GestureSettings::MANIPULATION_TRANSLATE_X | GestureSettings::MANIPULATION_TRANSLATE_Y;

    // Without rails, a mostly-horizontal move keeps both axes.
    let mut free = GestureRecognizer::new();
    free.set_gesture_settings(base);
    free.process_down_event(touch(1, 0.0, 0.0, 0));
    free.process_move_events(&[touch(1, 30.0, 5.0, 16_000)]);
    let free_events = drain(&mut free);
    assert!(free_events.iter().any(|e| matches!(e, GestureEvent::ManipulationStarted { cumulative, .. }
        if cumulative.translation == Point { x: 30.0, y: 5.0 })));

    // With both rails flags, a move within 22.5 degrees of the X axis locks translation to X.
    let mut railed = GestureRecognizer::new();
    railed.set_gesture_settings(
        base | GestureSettings::MANIPULATION_TRANSLATE_RAILS_X
            | GestureSettings::MANIPULATION_TRANSLATE_RAILS_Y,
    );
    railed.process_down_event(touch(1, 0.0, 0.0, 0));
    railed.process_move_events(&[touch(1, 30.0, 5.0, 16_000)]);
    let events = drain(&mut railed);
    assert!(
        events.iter().any(|e| matches!(e, GestureEvent::ManipulationStarted { cumulative, .. }
            if cumulative.translation == Point { x: 30.0, y: 0.0 })),
        "rails zero the Y translation on the starting move: {events:?}"
    );

    // Once locked, later vertical movement stays zero.
    railed.process_move_events(&[touch(1, 60.0, 40.0, 32_000)]);
    let events = drain(&mut railed);
    let last = events.last().expect("a delta was raised");
    assert_eq!(cumulative_of(last).translation, Point { x: 60.0, y: 0.0 });
    assert_eq!(delta_of(last).translation, Point { x: 30.0, y: 0.0 });
}

#[test]
fn manipulation_inertia_flick_decays_to_completed() {
    let queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::MANIPULATIONS);
    let mut rec = Recorder::new();

    flick_2px_per_ms(&mut sut, &queue, &mut rec);
    assert_eq!(rec.inertia_starting_count(), 1, "exactly one InertiaStarting: {:?}", rec.events);
    assert!(sut.is_coasting());

    let steps = rec.pump_until_completed(&queue, &mut sut, 0, FRAME_1_30_S_NS);
    assert!(steps <= 600);
    assert!(rec.inertia_starting_count() == 1, "no second InertiaStarting");

    let deltas = rec.inertial_deltas();
    assert!(deltas.len() >= 25, "inertia ticks at 1/30 s: got {} deltas", deltas.len());

    // Each tick's linear delta is smaller than the previous one (deceleration).
    let mut previous = f64::INFINITY;
    for event in &deltas {
        let linear = delta_of(event).translation.x.abs();
        assert!(linear.is_finite(), "inertial delta stays finite");
        assert!(linear <= previous, "each inertial delta is no larger than the last");
        previous = linear;
    }

    assert_eq!(rec.completed().len(), 1, "inertia ends with one Completed");
    match rec.last_completed() {
        GestureEvent::ManipulationCompleted { is_inertial, cumulative, .. } => {
            assert!(is_inertial, "Completed is inertial");
            // v0 = 2 px/ms, d = 0.001, cumulative0 = 94; ticks at 1/30 s stop just before 1000 ms.
            let t_last = 30.0 * (1_000_000_000.0 / 30.0) / 1_000_000.0;
            let expected = 94.0 + 2.0 * t_last - 0.001 * t_last * t_last;
            assert_close(cumulative.translation.x, expected, "cumulative.translation.x");
            assert_close(cumulative.translation.y, expected, "cumulative.translation.y");
        }
        other => panic!("expected Completed, got {other:?}"),
    }
}

#[test]
fn manipulation_slow_release_has_no_inertia() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::MANIPULATIONS);
    let mut rec = Recorder::new();

    // 10 moves of 1 px every 100 ms: 0.01 px/ms, below the 0.015 px/ms inertia threshold.
    sut.process_down_event(touch(1, 10.0, 10.0, 0));
    for step in 1..=10u64 {
        sut.process_move_events(&[touch(1, 10.0 + step as f64, 10.0, step * 100_000)]);
    }
    sut.process_up_event(touch(1, 20.0, 10.0, 1_100_000));
    rec.drain(&mut sut);

    assert_eq!(rec.inertia_starting_count(), 0, "no InertiaStarting below the threshold");
    assert_eq!(rec.completed().len(), 1);
    match rec.last_completed() {
        GestureEvent::ManipulationCompleted { is_inertial, cumulative, .. } => {
            assert!(!is_inertial);
            assert_eq!(cumulative.translation, Point { x: 10.0, y: 0.0 });
        }
        other => panic!("expected Completed, got {other:?}"),
    }
}

#[test]
fn manipulation_inertia_desired_displacement_ends_at_displacement() {
    let queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::MANIPULATIONS);
    let mut rec = Recorder::new();

    // Diagonal flick at 4 px/ms on both axes: the older moves sit outside the 100 ms velocity
    // window, so the up velocity is (204-196, 204-196) / 2 ms = (4, 4) px/ms.
    queue.pump(0).unwrap();
    sut.process_down_event(touch(1, 10.0, 10.0, 0));
    sut.process_move_events(&[touch(1, 100.0, 100.0, 100_000)]);
    sut.process_move_events(&[touch(1, 196.0, 196.0, 250_000)]);
    sut.process_up_event(touch(1, 204.0, 204.0, 252_000));
    rec.drain(&mut sut);
    assert_eq_inertia_started(&rec);

    // v_avg = (4 + 4) / 2 = 4 px/ms; desired displacement 2000 = v_avg * 500 maps to
    // d = (4*1000 - 2000) / 1e6 = 0.002, which stops at 1000 ms after 2000 px.
    sut.set_desired_displacement(2000.0).expect("valid desired displacement");
    rec.pump_until_completed(&queue, &mut sut, 0, FRAME_40_MS_NS);

    let cumulative = cumulative_of(rec.last_completed());
    let inertial_translation = cumulative.translation.x - 194.0;
    // Ends at the desired displacement, less at most one 40 ms tick's residual (3.2 px); the
    // default deceleration would have travelled ~4000 px instead.
    assert!(
        (inertial_translation - 2000.0).abs() < 5.0,
        "inertial translation should end at the desired displacement: {inertial_translation}"
    );
    assert!((cumulative.translation.y - 2194.0).abs() < 5.0, "both axes coast: {}", cumulative.translation.y);
}

fn assert_eq_inertia_started(rec: &Recorder) {
    assert_eq!(rec.inertia_starting_count(), 1, "InertiaStarting raised: {:?}", rec.events);
}

#[test]
fn manipulation_inertia_caller_deceleration_stop_time() {
    let queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::MANIPULATIONS);
    let mut rec = Recorder::new();

    flick_2px_per_ms(&mut sut, &queue, &mut rec);
    assert_eq_inertia_started(&rec);

    // v0 = 2 px/ms; d = 0.002 -> stop time = |v0| / (2d) = 500 ms.
    assert_close(InertiaProcessor::get_completion_time(2.0, 0.002), 500.0, "completion time");
    sut.set_desired_displacement_deceleration(0.002).expect("valid deceleration");

    let steps = rec.pump_until_completed(&queue, &mut sut, 0, FRAME_40_MS_NS);
    // Ticks at 40..480 ms update; the tick at 520 ms completes (first 40 ms tick past 500 ms).
    assert_eq!(steps, 13, "13 ticks of 40 ms reach 520 ms");
    let deltas = rec.inertial_deltas();
    assert_eq!(deltas.len(), 13);

    let cumulative = cumulative_of(rec.last_completed());
    // cumulative0 = 94; value at 480 ms = 2*480 - 0.002*480^2 = 499.2.
    assert_close(cumulative.translation.x, 94.0 + 499.2, "cumulative.translation.x");
}

#[test]
fn manipulation_inertia_rejects_invalid_deceleration() {
    let queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::MANIPULATIONS);
    let mut rec = Recorder::new();

    flick_2px_per_ms(&mut sut, &queue, &mut rec);
    assert_eq_inertia_started(&rec);

    for invalid in [f64::NAN, 0.0, -0.001, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            sut.set_desired_displacement_deceleration(invalid),
            Err(InertiaError::InvalidDeceleration),
            "displacement deceleration {invalid} is rejected"
        );
        assert_eq!(
            sut.set_desired_rotation_deceleration(invalid),
            Err(InertiaError::InvalidDeceleration),
            "rotation deceleration {invalid} is rejected"
        );
        assert_eq!(
            sut.set_desired_expansion_deceleration(invalid),
            Err(InertiaError::InvalidDeceleration),
            "expansion deceleration {invalid} is rejected"
        );
    }
    assert_eq!(
        sut.set_desired_displacement(f64::NAN),
        Err(InertiaError::InvalidParameter),
        "NaN desired displacement is rejected"
    );
    // A desired displacement that would derive a negative deceleration is rejected.
    assert_eq!(
        sut.set_desired_displacement(5000.0),
        Err(InertiaError::InvalidDeceleration),
        "unreachable desired displacement is rejected"
    );

    // The default deceleration is kept: the run completes at Uno's default end value.
    let steps = rec.pump_until_completed(&queue, &mut sut, 0, FRAME_40_MS_NS);
    assert_eq!(steps, 25, "default deceleration ticks 40..1000 ms");
    assert_eq!(rec.inertial_deltas().len(), 25);
    let cumulative = cumulative_of(rec.last_completed());
    assert_close(cumulative.translation.x, 1092.40002441406, "cumulative.translation.x");
}

#[test]
fn manipulation_inertia_complete_gesture_stops_timer() {
    let queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::MANIPULATIONS);
    let mut rec = Recorder::new();

    flick_2px_per_ms(&mut sut, &queue, &mut rec);
    assert_eq_inertia_started(&rec);

    rec.pump(&queue, &mut sut, FRAME_40_MS_NS);
    rec.pump(&queue, &mut sut, 2 * FRAME_40_MS_NS);
    assert_eq!(rec.inertial_deltas().len(), 2, "two inertial deltas before completion");

    sut.complete_gesture();
    rec.drain(&mut sut);
    assert_eq!(rec.completed().len(), 1, "complete_gesture raises Completed immediately");
    assert!(!sut.is_coasting());
    assert_eq!(queue.next_wake(), None, "the inertia timer is stopped");

    let before = rec.events.len();
    for step in 3..=10u64 {
        rec.pump(&queue, &mut sut, step * FRAME_40_MS_NS);
    }
    assert_eq!(rec.events.len(), before, "no later delta after completion");
}

#[test]
fn manipulation_velocity_repeated_and_backwards_timestamps_stay_finite() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(
        GestureSettings::MANIPULATION_TRANSLATE_X | GestureSettings::MANIPULATION_TRANSLATE_Y,
    );

    // Identical timestamps: elapsed span is zero.
    sut.process_down_event(touch(1, 0.0, 0.0, 1_000));
    sut.process_move_events(&[touch(1, 20.0, 0.0, 1_000)]);
    sut.process_move_events(&[touch(1, 40.0, 0.0, 1_000)]);
    sut.process_up_event(touch(1, 40.0, 0.0, 1_000));
    for event in drain(&mut sut) {
        if let GestureEvent::ManipulationUpdated { velocities, .. } = event {
            assert!(velocities.linear.x.is_finite() && velocities.linear.y.is_finite());
            assert_eq!(velocities.linear, Point { x: 0.0, y: 0.0 });
        }
    }

    // A timestamp earlier than the previous one: the span is clamped to zero.
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::MANIPULATION_TRANSLATE_X);
    sut.process_down_event(touch(1, 0.0, 0.0, 5_000));
    sut.process_move_events(&[touch(1, 20.0, 0.0, 5_000)]);
    sut.process_move_events(&[touch(1, 40.0, 0.0, 4_000)]);
    sut.process_up_event(touch(1, 40.0, 0.0, 3_000));
    let events = drain(&mut sut);
    assert!(events.iter().any(|e| matches!(e, GestureEvent::ManipulationUpdated { velocities, cumulative, .. }
        if velocities.linear.x.is_finite()
            && velocities.linear.x == 0.0
            && cumulative.translation.x == 40.0)));
    assert!(events.iter().any(|e| matches!(e, GestureEvent::ManipulationCompleted { velocities, .. }
        if velocities.linear.x.is_finite())));
}

#[test]
fn manipulation_inertia_aborted_by_new_pointer_down() {
    let queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(
        GestureSettings::MANIPULATION_TRANSLATE_X
            | GestureSettings::MANIPULATION_TRANSLATE_Y
            | GestureSettings::MANIPULATION_TRANSLATE_INERTIA,
    );
    let mut rec = Recorder::new();

    flick_2px_per_ms(&mut sut, &queue, &mut rec);
    assert_eq_inertia_started(&rec);
    assert!(sut.is_coasting());

    rec.pump(&queue, &mut sut, FRAME_40_MS_NS);
    assert_eq!(rec.inertial_deltas().len(), 1);

    // A new press aborts the coasting manipulation; the press starts a new manipulation.
    sut.process_down_event(touch(1, 50.0, 50.0, 150_000));
    rec.drain(&mut sut);
    assert!(sut.last_down_stopped_inertia(), "the press stopped inertia");
    assert!(!sut.is_coasting(), "the old manipulation is completed");
    assert!(
        rec.events.iter().any(|e| matches!(e, GestureEvent::ManipulationCompleted { is_inertial: true, .. })),
        "the coasting manipulation completes as inertial: {:?}",
        rec.events
    );
    assert!(rec.events.iter().any(|e| matches!(e, GestureEvent::ManipulationStarting { .. })));

    let before = rec.events.len();
    for step in 2..=6u64 {
        rec.pump(&queue, &mut sut, step * FRAME_40_MS_NS);
    }
    assert_eq!(rec.events.len(), before, "no inertial deltas after the press aborted inertia");
}
