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

// ---- Ported rows of uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs ----

/// Uno's `ManipulationRecorder` validators: one expected event with optional field checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExpectKind {
    Starting,
    Started,
    Delta,
    Inertia,
    End,
}

struct Expect {
    kind: ExpectKind,
    position: Option<Point>,
    delta: Option<ManipulationDelta>,
    cumulative: Option<ManipulationDelta>,
    velocities: Option<ManipulationVelocities>,
    is_inertial: Option<bool>,
    pointer: Option<DeviceType>,
    contacts: Option<u32>,
}

fn expected_delta(tx: f64, ty: f64, angle: f32, scale: f32, exp: f32) -> ManipulationDelta {
    ManipulationDelta {
        translation: Point { x: tx, y: ty },
        rotation: angle,
        scale,
        expansion: exp,
    }
}

impl Expect {
    fn base(kind: ExpectKind) -> Expect {
        Expect {
            kind,
            position: None,
            delta: None,
            cumulative: None,
            velocities: None,
            is_inertial: None,
            pointer: None,
            contacts: None,
        }
    }

    fn starting() -> Expect {
        Expect::base(ExpectKind::Starting)
    }

    fn started() -> Expect {
        Expect::base(ExpectKind::Started)
    }

    fn delta() -> Expect {
        Expect::base(ExpectKind::Delta)
    }

    fn inertia() -> Expect {
        Expect::base(ExpectKind::Inertia)
    }

    fn end() -> Expect {
        Expect::base(ExpectKind::End)
    }

    fn at(mut self, x: f64, y: f64) -> Expect {
        self.position = Some(Point { x, y });
        self
    }

    fn with_empty_cumulative(self) -> Expect {
        self.with_cumulative(0.0, 0.0, 0.0, 1.0, 0.0)
    }

    fn with_cumulative(mut self, tx: f64, ty: f64, angle: f32, scale: f32, exp: f32) -> Expect {
        self.cumulative = Some(expected_delta(tx, ty, angle, scale, exp));
        self
    }

    fn with_cumulative_angle(self, angle: f32) -> Expect {
        self.with_cumulative(0.0, 0.0, angle, 1.0, 0.0)
    }

    fn with_cumulative_scale(self, scale: f32, exp: f32) -> Expect {
        self.with_cumulative(0.0, 0.0, 0.0, scale, exp)
    }

    fn with_delta(mut self, tx: f64, ty: f64, angle: f32, scale: f32, exp: f32) -> Expect {
        self.delta = Some(expected_delta(tx, ty, angle, scale, exp));
        self
    }

    fn with_delta_angle(self, angle: f32) -> Expect {
        self.with_delta(0.0, 0.0, angle, 1.0, 0.0)
    }

    fn with_delta_scale(self, scale: f32, exp: f32) -> Expect {
        self.with_delta(0.0, 0.0, 0.0, scale, exp)
    }

    fn inertial(mut self, is_inertial: bool) -> Expect {
        self.is_inertial = Some(is_inertial);
        self
    }

    fn with_speed(mut self, tx: f64, ty: f64, angle: f32, exp: f32) -> Expect {
        self.velocities = Some(ManipulationVelocities {
            linear: Point { x: tx, y: ty },
            angular: angle,
            expansion: exp,
        });
        self
    }

    fn with_pointer(mut self, pointer: DeviceType) -> Expect {
        self.pointer = Some(pointer);
        self
    }

    fn with_contacts(mut self, contacts: u32) -> Expect {
        self.contacts = Some(contacts);
        self
    }

    fn assert_event(&self, event: &GestureEvent, label: &str) {
        match (self.kind, event) {
            (ExpectKind::Starting, GestureEvent::ManipulationStarting { .. }) => {}
            (
                ExpectKind::Started,
                GestureEvent::ManipulationStarted { position, cumulative, device, .. },
            ) => {
                self.check_position(*position, label);
                if let Some(expected) = self.cumulative {
                    assert_delta_eq(*cumulative, expected, &format!("{label} cumulative"));
                }
                if let Some(pointer) = self.pointer {
                    assert_eq!(*device, pointer, "{label} device");
                }
            }
            (
                ExpectKind::Delta,
                GestureEvent::ManipulationUpdated {
                    position,
                    delta,
                    cumulative,
                    velocities,
                    is_inertial,
                    ..
                },
            ) => {
                self.check_position(*position, label);
                if let Some(expected) = self.delta {
                    assert_delta_eq(*delta, expected, &format!("{label} delta"));
                }
                if let Some(expected) = self.cumulative {
                    assert_delta_eq(*cumulative, expected, &format!("{label} cumulative"));
                }
                if let Some(expected) = self.velocities {
                    assert_velocities_eq(*velocities, expected, &format!("{label} velocities"));
                }
                if let Some(expected) = self.is_inertial {
                    assert_eq!(*is_inertial, expected, "{label} is_inertial");
                }
            }
            (
                ExpectKind::Inertia,
                GestureEvent::ManipulationInertiaStarting {
                    position,
                    delta,
                    cumulative,
                    velocities,
                    device,
                    contact_count,
                    ..
                },
            ) => {
                self.check_position(*position, label);
                if let Some(expected) = self.delta {
                    assert_delta_eq(*delta, expected, &format!("{label} delta"));
                }
                if let Some(expected) = self.cumulative {
                    assert_delta_eq(*cumulative, expected, &format!("{label} cumulative"));
                }
                if let Some(expected) = self.velocities {
                    assert_velocities_eq(*velocities, expected, &format!("{label} velocities"));
                }
                if let Some(pointer) = self.pointer {
                    assert_eq!(*device, pointer, "{label} device");
                }
                if let Some(expected) = self.contacts {
                    assert_eq!(*contact_count, expected, "{label} contact_count");
                }
            }
            (
                ExpectKind::End,
                GestureEvent::ManipulationCompleted {
                    position,
                    cumulative,
                    is_inertial,
                    ..
                },
            ) => {
                self.check_position(*position, label);
                if let Some(expected) = self.cumulative {
                    assert_delta_eq(*cumulative, expected, &format!("{label} cumulative"));
                }
                if let Some(expected) = self.is_inertial {
                    assert_eq!(*is_inertial, expected, "{label} is_inertial");
                }
            }
            _ => panic!("{label}: expected {:?}, got {event:?}", self.kind),
        }
    }

    fn check_position(&self, actual: Point, label: &str) {
        if let Some(expected) = self.position {
            assert!(
                (actual.x - expected.x).abs() <= 1e-5 && (actual.y - expected.y).abs() <= 1e-5,
                "{label}: expected position ({}, {}), got ({}, {})",
                expected.x,
                expected.y,
                actual.x,
                actual.y
            );
        }
    }
}

/// Uno's delta validator tolerance: 0.00001 on every component.
fn assert_delta_eq(actual: ManipulationDelta, expected: ManipulationDelta, label: &str) {
    let close = |a: f64, e: f64| (a - e).abs() <= 0.00001;
    assert!(
        close(actual.translation.x, expected.translation.x)
            && close(actual.translation.y, expected.translation.y)
            && close(actual.rotation as f64, expected.rotation as f64)
            && close(actual.scale as f64, expected.scale as f64)
            && close(actual.expansion as f64, expected.expansion as f64),
        "{label}: expected {expected:?}, got {actual:?}"
    );
}

fn assert_velocities_eq(
    actual: ManipulationVelocities,
    expected: ManipulationVelocities,
    label: &str,
) {
    let close = |a: f64, e: f64| (a - e).abs() <= 0.00001;
    assert!(
        close(actual.linear.x, expected.linear.x)
            && close(actual.linear.y, expected.linear.y)
            && close(actual.angular as f64, expected.angular as f64)
            && close(actual.expansion as f64, expected.expansion as f64),
        "{label}: expected {expected:?}, got {actual:?}"
    );
}

/// The harness for the ported rows: Uno's `GestureRecognizerTestExtensions` pointer helpers, a
/// per-test incrementing timestamp for points that do not pass one, and the event recorder.
struct UpstreamSut {
    sut: GestureRecognizer,
    queue: DispatcherQueue,
    frame: u64,
    events: Vec<GestureEvent>,
}

impl UpstreamSut {
    fn new(settings: GestureSettings) -> UpstreamSut {
        let queue = test_dispatcher();
        queue.pump(0).unwrap();
        let mut sut = GestureRecognizer::new();
        sut.set_gesture_settings(settings);
        UpstreamSut { sut, queue, frame: 0, events: Vec::new() }
    }

    fn drain(&mut self) {
        self.sut.drain_events(&mut self.events);
    }

    fn point(
        &mut self,
        x: f64,
        y: f64,
        id: u32,
        ts: Option<u64>,
        device: DeviceType,
    ) -> PointerSample {
        self.frame += 1;
        let timestamp_us = ts.unwrap_or(self.frame);
        PointerSample {
            pointer_id: id,
            device,
            timestamp_us,
            position: Point { x, y },
            raw_position: Point { x, y },
            pressure: 1.0,
            is_in_contact: true,
            is_left_button: true,
            ..PointerSample::default()
        }
    }

    fn down(&mut self, x: f64, y: f64) {
        self.down_at(x, y, 1, None, DeviceType::Touch);
    }

    fn down_at(&mut self, x: f64, y: f64, id: u32, ts: Option<u64>, device: DeviceType) {
        let point = self.point(x, y, id, ts, device);
        self.sut.process_down_event(point);
        self.drain();
    }

    fn mv(&mut self, x: f64, y: f64) {
        self.mv_at(x, y, 1, None, DeviceType::Touch);
    }

    fn mv_at(&mut self, x: f64, y: f64, id: u32, ts: Option<u64>, device: DeviceType) {
        let point = self.point(x, y, id, ts, device);
        self.sut.process_move_events(&[point]);
        self.drain();
    }

    fn up(&mut self, x: f64, y: f64) {
        self.up_at(x, y, 1, None, DeviceType::Touch);
    }

    fn up_at(&mut self, x: f64, y: f64, id: u32, ts: Option<u64>, device: DeviceType) {
        let point = self.point(x, y, id, ts, device);
        self.sut.process_up_event(point);
        self.drain();
    }

    /// Uno's `RunInertiaSync()`: the upstream tests pump at 25 fps (40 ms per frame). The
    /// pump-driven 30 Hz timer fires once per pump, so elapsed times match upstream exactly.
    fn run_inertia(&mut self) {
        let mut now_ns = 0u64;
        for _ in 0..600u32 {
            now_ns += FRAME_40_MS_NS;
            self.queue.pump(now_ns).unwrap();
            self.drain();
            if self
                .events
                .iter()
                .any(|e| matches!(e, GestureEvent::ManipulationCompleted { .. }))
            {
                return;
            }
        }
        panic!("inertia did not raise ManipulationCompleted within 600 pump steps");
    }

    fn assert_events(&self, expected: &[Expect]) {
        if self.events.len() != expected.len() {
            panic!(
                "not the same number of events. Expected: {} actual: {}\nActual: {:#?}",
                expected.len(),
                self.events.len(),
                self.events
            );
        }
        for (i, (event, expect)) in self.events.iter().zip(expected).enumerate() {
            expect.assert_event(event, &format!("event {} of {}", i + 1, expected.len()));
        }
    }
}

const MANIPULATIONS_WITHOUT_INERTIA: GestureSettings = GestureSettings::MANIPULATION_TRANSLATE_X
    .union(GestureSettings::MANIPULATION_TRANSLATE_Y)
    .union(GestureSettings::MANIPULATION_TRANSLATE_RAILS_X)
    .union(GestureSettings::MANIPULATION_TRANSLATE_RAILS_Y)
    .union(GestureSettings::MANIPULATION_ROTATE)
    .union(GestureSettings::MANIPULATION_SCALE)
    .union(GestureSettings::MANIPULATION_MULTIPLE_FINGER_PANNING);

#[test]
fn manipulation_begin() {
    let mut sut = UpstreamSut::new(MANIPULATIONS_WITHOUT_INERTIA);
    let step = 10.0; // StartTouch.TranslateX

    sut.down(25.0, 25.0);
    sut.mv(25.0 + 1.0, 25.0); // ignored
    sut.mv(25.0 + step, 25.0);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().at(25.0, 25.0).with_cumulative(step, 0.0, 0.0, 1.0, 0.0),
    ]);
}

#[test]
fn manipulation_begin_does_not_recover_threshold_as_delta() {
    let mut sut = UpstreamSut::new(MANIPULATIONS_WITHOUT_INERTIA);
    let threshold = 10.0; // StartTouch.TranslateX
    let extra = 7.0; // deliberately != threshold

    sut.down(25.0, 25.0);
    sut.mv(25.0 + threshold, 25.0);
    sut.mv(25.0 + threshold + extra, 25.0);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().at(25.0, 25.0).with_cumulative(threshold, 0.0, 0.0, 1.0, 0.0),
        Expect::delta()
            .at(25.0 + threshold + extra, 25.0)
            .with_delta(extra, 0.0, 0.0, 1.0, 0.0)
            .with_cumulative(threshold + extra, 0.0, 0.0, 1.0, 0.0),
    ]);
}

#[test]
fn manipulation_begin_absorbs_whole_crossing_move() {
    let mut sut = UpstreamSut::new(MANIPULATIONS_WITHOUT_INERTIA);
    let threshold = 10.0;
    let overshoot = 15.0;

    sut.down(25.0, 25.0);
    sut.mv(25.0 + threshold + overshoot, 25.0);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started()
            .at(25.0, 25.0)
            .with_cumulative(threshold + overshoot, 0.0, 0.0, 1.0, 0.0),
    ]);
}

#[test]
fn manipulation_begin_multi_pointer() {
    let mut sut = UpstreamSut::new(MANIPULATIONS_WITHOUT_INERTIA);

    sut.down_at(25.0, 25.0, 1, None, DeviceType::Touch);
    sut.down_at(25.0, 25.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[Expect::starting(), Expect::started()]);
}

#[test]
fn manipulation_begin_with_another_device() {
    let mut sut = UpstreamSut::new(MANIPULATIONS_WITHOUT_INERTIA);

    sut.down_at(25.0, 25.0, 1, None, DeviceType::Touch);
    sut.down_at(25.0, 25.0, 2, None, DeviceType::Pen);

    sut.assert_events(&[Expect::starting()]);
}

#[test]
fn manipulation_delta() {
    let mut sut = UpstreamSut::new(MANIPULATIONS_WITHOUT_INERTIA);
    let step = 11.0; // StartTouch.TranslateX + 1

    sut.down(25.0, 25.0);
    sut.mv(25.0 + 1.0, 25.0);
    sut.mv(25.0 + step, 25.0);
    sut.mv(25.0 + step * 2.0, 25.0);
    sut.mv(25.0 + step * 2.0 + 1.0, 25.0);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().at(25.0, 25.0).with_cumulative(step, 0.0, 0.0, 1.0, 0.0),
        Expect::delta()
            .at(25.0 + step * 2.0, 25.0)
            .with_delta(step, 0.0, 0.0, 1.0, 0.0)
            .with_cumulative(step * 2.0, 0.0, 0.0, 1.0, 0.0),
    ]);
}

#[test]
fn manipulation_end() {
    let mut sut = UpstreamSut::new(MANIPULATIONS_WITHOUT_INERTIA);
    let step = 11.0;

    sut.down(25.0, 25.0);
    sut.mv(25.0 + step, 25.0);
    sut.up(25.0 + step + 1.0, 25.0);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().at(25.0, 25.0).with_cumulative(step, 0.0, 0.0, 1.0, 0.0),
        Expect::end()
            .at(25.0 + step + 1.0, 25.0)
            .with_cumulative(step + 1.0, 0.0, 0.0, 1.0, 0.0),
    ]);
}

#[test]
fn manipulation_end_2() {
    let mut sut = UpstreamSut::new(MANIPULATIONS_WITHOUT_INERTIA);
    let step = 11.0;

    sut.down(25.0, 25.0);
    sut.mv(25.0 + step, 25.0);
    sut.mv(25.0 + step * 2.0, 25.0);
    sut.mv(25.0 + step * 2.0 + 1.0, 25.0);
    sut.up(25.0 + step * 2.0 + 2.0, 25.0);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().at(25.0, 25.0).with_cumulative(step, 0.0, 0.0, 1.0, 0.0),
        Expect::delta()
            .at(25.0 + step * 2.0, 25.0)
            .with_delta(step, 0.0, 0.0, 1.0, 0.0)
            .with_cumulative(step * 2.0, 0.0, 0.0, 1.0, 0.0),
        Expect::end()
            .at(25.0 + step * 2.0 + 2.0, 25.0)
            .with_cumulative(step * 2.0 + 2.0, 0.0, 0.0, 1.0, 0.0),
    ]);
}

#[test]
fn manipulation_translate_xonly() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_TRANSLATE_X);
    let step_x = 11.0;
    let step_y = 11.0;

    sut.down(25.0, 25.0);
    sut.mv(25.0, 25.0 + step_y);
    sut.mv(25.0 + step_x, 25.0 + step_y);
    sut.mv(25.0 + step_x, 25.0 + step_y * 2.0);
    sut.mv(25.0 + step_x * 2.0, 25.0 + step_y * 2.0);
    sut.up(25.0 + step_x * 2.0 + 1.0, 25.0 + step_y * 2.0 + 1.0);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().at(25.0, 25.0).with_cumulative(step_x, 0.0, 0.0, 1.0, 0.0),
        Expect::delta()
            .at(25.0 + step_x * 2.0, 25.0 + step_y * 2.0)
            .with_delta(step_x, 0.0, 0.0, 1.0, 0.0)
            .with_cumulative(step_x * 2.0, 0.0, 0.0, 1.0, 0.0),
        Expect::end()
            .at(25.0 + step_x * 2.0 + 1.0, 25.0 + step_y * 2.0 + 1.0)
            .with_cumulative(step_x * 2.0 + 1.0, 0.0, 0.0, 1.0, 0.0),
    ]);
}

#[test]
fn manipulation_translate_yonly() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_TRANSLATE_Y);
    let step_x = 11.0;
    let step_y = 11.0;

    sut.down(25.0, 25.0);
    sut.mv(25.0 + step_x, 25.0);
    sut.mv(25.0 + step_x, 25.0 + step_y);
    sut.mv(25.0 + step_x * 2.0, 25.0 + step_y);
    sut.mv(25.0 + step_x * 2.0, 25.0 + step_y * 2.0);
    sut.up(25.0 + step_x * 2.0 + 1.0, 25.0 + step_y * 2.0 + 1.0);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().at(25.0, 25.0).with_cumulative(0.0, step_y, 0.0, 1.0, 0.0),
        Expect::delta()
            .at(25.0 + step_x * 2.0, 25.0 + step_y * 2.0)
            .with_delta(0.0, step_y, 0.0, 1.0, 0.0)
            .with_cumulative(0.0, step_y * 2.0, 0.0, 1.0, 0.0),
        Expect::end()
            .at(25.0 + step_x * 2.0 + 1.0, 25.0 + step_y * 2.0 + 1.0)
            .with_cumulative(0.0, step_x * 2.0 + 1.0, 0.0, 1.0, 0.0),
    ]);
}

#[test]
fn manipulation_translate_xonly_negative() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_TRANSLATE_X);
    let step_x = 11.0;
    let step_y = 11.0;

    sut.down(25.0, 25.0);
    sut.mv(25.0, 25.0 + step_y);
    sut.mv(25.0 - step_x, 25.0 - step_y);
    sut.mv(25.0 - step_x, 25.0 - step_y * 2.0);
    sut.mv(25.0 - step_x * 2.0, 25.0 - step_y * 2.0);
    sut.up(25.0 - step_x * 2.0 - 1.0, 25.0 - step_y * 2.0 - 1.0);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().at(25.0, 25.0).with_cumulative(-step_x, 0.0, 0.0, 1.0, 0.0),
        Expect::delta()
            .at(25.0 - step_x * 2.0, 25.0 - step_y * 2.0)
            .with_delta(-step_x, 0.0, 0.0, 1.0, 0.0)
            .with_cumulative(-step_x * 2.0, 0.0, 0.0, 1.0, 0.0),
        Expect::end()
            .at(25.0 - step_x * 2.0 - 1.0, 25.0 - step_y * 2.0 - 1.0)
            .with_cumulative(-step_x * 2.0 - 1.0, 0.0, 0.0, 1.0, 0.0),
    ]);
}

#[test]
fn manipulation_translate_yonly_negative() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_TRANSLATE_Y);
    let step_x = 11.0;
    let step_y = 11.0;

    sut.down(25.0, 25.0);
    sut.mv(25.0 - step_x, 25.0);
    sut.mv(25.0 - step_x, 25.0 - step_y);
    sut.mv(25.0 - step_x * 2.0, 25.0 - step_y);
    sut.mv(25.0 - step_x * 2.0, 25.0 - step_y * 2.0);
    sut.up(25.0 - step_x * 2.0 - 1.0, 25.0 - step_y * 2.0 - 1.0);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().at(25.0, 25.0).with_cumulative(0.0, -step_y, 0.0, 1.0, 0.0),
        Expect::delta()
            .at(25.0 - step_x * 2.0, 25.0 - step_y * 2.0)
            .with_delta(0.0, -step_y, 0.0, 1.0, 0.0)
            .with_cumulative(0.0, -step_y * 2.0, 0.0, 1.0, 0.0),
        Expect::end()
            .at(25.0 - step_x * 2.0 - 1.0, 25.0 - step_y * 2.0 - 1.0)
            .with_cumulative(0.0, -step_x * 2.0 - 1.0, 0.0, 1.0, 0.0),
    ]);
}

#[test]
fn manipulation_translate_multi_touch() {
    let mut sut = UpstreamSut::new(
        GestureSettings::MANIPULATION_TRANSLATE_X | GestureSettings::MANIPULATION_TRANSLATE_Y,
    );

    sut.down_at(0.0, 0.0, 1, None, DeviceType::Touch);
    sut.down_at(50.0, 50.0, 2, None, DeviceType::Touch);
    sut.mv_at(200.0, 200.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().at(25.0, 25.0).with_empty_cumulative(),
        Expect::delta()
            .at(100.0, 100.0)
            .with_delta(75.0, 75.0, 0.0, 1.0, 0.0)
            .with_cumulative(75.0, 75.0, 0.0, 1.0, 0.0),
    ]);
}

#[test]
fn manipulation_translate_multi_touch_negative() {
    let mut sut = UpstreamSut::new(
        GestureSettings::MANIPULATION_TRANSLATE_X | GestureSettings::MANIPULATION_TRANSLATE_Y,
    );

    sut.down_at(0.0, 0.0, 1, None, DeviceType::Touch);
    sut.down_at(200.0, 200.0, 2, None, DeviceType::Touch);
    sut.mv_at(50.0, 50.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().at(100.0, 100.0).with_empty_cumulative(),
        Expect::delta()
            .at(25.0, 25.0)
            .with_delta(-75.0, -75.0, 0.0, 1.0, 0.0)
            .with_cumulative(-75.0, -75.0, 0.0, 1.0, 0.0),
    ]);
}

#[test]
fn manipulation_rotate_only_trigonometric_in_first_quadrant() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_ROTATE);

    sut.down_at(25.0, -25.0, 1, None, DeviceType::Touch);
    sut.down_at(50.0, -25.0, 2, None, DeviceType::Touch);
    sut.mv_at(50.0, -50.0, 2, None, DeviceType::Touch);
    sut.mv_at(25.0, -50.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().with_cumulative_angle(0.0),
        Expect::delta().with_delta_angle(-45.0).with_cumulative_angle(-45.0),
        Expect::delta().with_delta_angle(-45.0).with_cumulative_angle(-90.0),
    ]);
}

#[test]
fn manipulation_rotate_only_trigonometric_in_second_quadrant() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_ROTATE);

    sut.down_at(-25.0, -25.0, 1, None, DeviceType::Touch);
    sut.down_at(-25.0, -50.0, 2, None, DeviceType::Touch);
    sut.mv_at(-50.0, -50.0, 2, None, DeviceType::Touch);
    sut.mv_at(-50.0, -25.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().with_cumulative_angle(0.0),
        Expect::delta().with_delta_angle(-45.0).with_cumulative_angle(-45.0),
        Expect::delta().with_delta_angle(-45.0).with_cumulative_angle(-90.0),
    ]);
}

#[test]
fn manipulation_rotate_only_trigonometric_in_third_quadrant() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_ROTATE);

    sut.down_at(-25.0, 25.0, 1, None, DeviceType::Touch);
    sut.down_at(-50.0, 25.0, 2, None, DeviceType::Touch);
    sut.mv_at(-50.0, 50.0, 2, None, DeviceType::Touch);
    sut.mv_at(-25.0, 50.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().with_cumulative_angle(0.0),
        Expect::delta().with_delta_angle(-45.0).with_cumulative_angle(-45.0),
        Expect::delta().with_delta_angle(-45.0).with_cumulative_angle(-90.0),
    ]);
}

#[test]
fn manipulation_rotate_only_trigonometric_in_forth_quadrant() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_ROTATE);

    sut.down_at(25.0, 25.0, 1, None, DeviceType::Touch);
    sut.down_at(25.0, 50.0, 2, None, DeviceType::Touch);
    sut.mv_at(50.0, 50.0, 2, None, DeviceType::Touch);
    sut.mv_at(50.0, 25.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().with_cumulative_angle(0.0),
        Expect::delta().with_delta_angle(-45.0).with_cumulative_angle(-45.0),
        Expect::delta().with_delta_angle(-45.0).with_cumulative_angle(-90.0),
    ]);
}

#[test]
fn manipulation_rotate_only_anti_trigonometric_in_first_quadrant() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_ROTATE);

    sut.down_at(25.0, -25.0, 1, None, DeviceType::Touch);
    sut.down_at(25.0, -50.0, 2, None, DeviceType::Touch);
    sut.mv_at(50.0, -50.0, 2, None, DeviceType::Touch);
    sut.mv_at(50.0, -25.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().with_cumulative_angle(0.0),
        Expect::delta().with_delta_angle(45.0).with_cumulative_angle(45.0),
        Expect::delta().with_delta_angle(45.0).with_cumulative_angle(90.0),
    ]);
}

#[test]
fn manipulation_rotate_only_anti_trigonometric_in_second_quadrant() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_ROTATE);

    sut.down_at(-25.0, -25.0, 1, None, DeviceType::Touch);
    sut.down_at(-50.0, -25.0, 2, None, DeviceType::Touch);
    sut.mv_at(-50.0, -50.0, 2, None, DeviceType::Touch);
    sut.mv_at(-25.0, -50.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().with_cumulative_angle(0.0),
        Expect::delta().with_delta_angle(45.0).with_cumulative_angle(45.0),
        Expect::delta().with_delta_angle(45.0).with_cumulative_angle(90.0),
    ]);
}

#[test]
fn manipulation_rotate_only_anti_trigonometric_in_third_quadrant() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_ROTATE);

    sut.down_at(-25.0, 25.0, 1, None, DeviceType::Touch);
    sut.down_at(-25.0, 50.0, 2, None, DeviceType::Touch);
    sut.mv_at(-50.0, 50.0, 2, None, DeviceType::Touch);
    sut.mv_at(-50.0, 25.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().with_cumulative_angle(0.0),
        Expect::delta().with_delta_angle(45.0).with_cumulative_angle(45.0),
        Expect::delta().with_delta_angle(45.0).with_cumulative_angle(90.0),
    ]);
}

#[test]
fn manipulation_rotate_only_anti_trigonometric_in_forth_quadrant() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_ROTATE);

    sut.down_at(25.0, 25.0, 1, None, DeviceType::Touch);
    sut.down_at(50.0, 25.0, 2, None, DeviceType::Touch);
    sut.mv_at(50.0, 50.0, 2, None, DeviceType::Touch);
    sut.mv_at(25.0, 50.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().with_cumulative_angle(0.0),
        Expect::delta().with_delta_angle(45.0).with_cumulative_angle(45.0),
        Expect::delta().with_delta_angle(45.0).with_cumulative_angle(90.0),
    ]);
}

fn multiple_turns_expected() -> Vec<Expect> {
    let s = 2.0_f32.sqrt();
    let e = ((2.0_f64.sqrt() - 1.0) * 150.0) as f32;

    let mut expected = vec![Expect::starting(), Expect::started().with_empty_cumulative()];
    let rows: [(f64, f64, f32, f32, f32); 8] = [
        (75.0, 0.0, -45.0, s, e),
        (0.0, 75.0, -45.0, 1.0 / s, -e),
        (0.0, -75.0, -45.0, s, e),
        (75.0, 0.0, -45.0, 1.0 / s, -e),
        (-75.0, 0.0, -45.0, s, e),
        (0.0, -75.0, -45.0, 1.0 / s, -e),
        (0.0, 75.0, -45.0, s, e),
        (-75.0, 0.0, -45.0, 1.0 / s, -e),
    ];
    let cumulative_translation = [
        (75.0, 0.0),
        (75.0, 75.0),
        (75.0, 0.0),
        (150.0, 0.0),
        (75.0, 0.0),
        (75.0, -75.0),
        (75.0, 0.0),
        (0.0, 0.0),
    ];
    for turn in 0..3 {
        let base = -360.0 * turn as f32;
        for (index, (tx, ty, angle, scale, exp)) in rows.into_iter().enumerate() {
            let (cx, cy) = cumulative_translation[index];
            let cumulative_angle = base - 45.0 * (index as f32 + 1.0);
            expected.push(
                Expect::delta()
                    .with_delta(tx, ty, angle, scale, exp)
                    .with_cumulative(
                        cx,
                        cy,
                        cumulative_angle,
                        if index % 2 == 1 { 1.0 } else { s },
                        if index % 2 == 1 { 0.0 } else { e },
                    ),
            );
        }
    }
    expected
}

fn multiple_turns_anti_expected() -> Vec<Expect> {
    let s = 2.0_f32.sqrt();
    let e = ((2.0_f64.sqrt() - 1.0) * 150.0) as f32;

    let mut expected = vec![Expect::starting(), Expect::started().with_empty_cumulative()];
    let rows: [(f64, f64, f32, f32, f32); 8] = [
        (75.0, 0.0, 45.0, s, e),
        (0.0, -75.0, 45.0, 1.0 / s, -e),
        (0.0, 75.0, 45.0, s, e),
        (75.0, 0.0, 45.0, 1.0 / s, -e),
        (-75.0, 0.0, 45.0, s, e),
        (0.0, 75.0, 45.0, 1.0 / s, -e),
        (0.0, -75.0, 45.0, s, e),
        (-75.0, 0.0, 45.0, 1.0 / s, -e),
    ];
    let cumulative_translation = [
        (75.0, 0.0),
        (75.0, -75.0),
        (75.0, 0.0),
        (150.0, 0.0),
        (75.0, 0.0),
        (75.0, 75.0),
        (75.0, 0.0),
        (0.0, 0.0),
    ];
    for turn in 0..3 {
        let base = 360.0 * turn as f32;
        for (index, (tx, ty, angle, scale, exp)) in rows.into_iter().enumerate() {
            let (cx, cy) = cumulative_translation[index];
            let cumulative_angle = base + 45.0 * (index as f32 + 1.0);
            expected.push(
                Expect::delta()
                    .with_delta(tx, ty, angle, scale, exp)
                    .with_cumulative(
                        cx,
                        cy,
                        cumulative_angle,
                        if index % 2 == 1 { 1.0 } else { s },
                        if index % 2 == 1 { 0.0 } else { e },
                    ),
            );
        }
    }
    expected
}

#[test]
fn manipulation_rotate_only_trigonometric_multiple_turns() {
    let mut sut = UpstreamSut::new(MANIPULATIONS_WITHOUT_INERTIA);

    sut.down_at(50.0, 50.0, 1, None, DeviceType::Touch);
    sut.down_at(50.0, 200.0, 2, None, DeviceType::Touch);
    for _ in 0..3 {
        sut.mv_at(200.0, 200.0, 2, None, DeviceType::Touch);
        sut.mv_at(50.0, 200.0, 1, None, DeviceType::Touch);
        sut.mv_at(200.0, 50.0, 2, None, DeviceType::Touch);
        sut.mv_at(200.0, 200.0, 1, None, DeviceType::Touch);
        sut.mv_at(50.0, 50.0, 2, None, DeviceType::Touch);
        sut.mv_at(200.0, 50.0, 1, None, DeviceType::Touch);
        sut.mv_at(50.0, 200.0, 2, None, DeviceType::Touch);
        sut.mv_at(50.0, 50.0, 1, None, DeviceType::Touch);
    }

    sut.assert_events(&multiple_turns_expected());
}

#[test]
fn manipulation_rotate_only_anti_trigonometric_multiple_turns() {
    let mut sut = UpstreamSut::new(MANIPULATIONS_WITHOUT_INERTIA);

    sut.down_at(50.0, 50.0, 1, None, DeviceType::Touch);
    sut.down_at(50.0, 200.0, 2, None, DeviceType::Touch);
    for _ in 0..3 {
        sut.mv_at(200.0, 50.0, 1, None, DeviceType::Touch);
        sut.mv_at(50.0, 50.0, 2, None, DeviceType::Touch);
        sut.mv_at(200.0, 200.0, 1, None, DeviceType::Touch);
        sut.mv_at(200.0, 50.0, 2, None, DeviceType::Touch);
        sut.mv_at(50.0, 200.0, 1, None, DeviceType::Touch);
        sut.mv_at(200.0, 200.0, 2, None, DeviceType::Touch);
        sut.mv_at(50.0, 50.0, 1, None, DeviceType::Touch);
        sut.mv_at(50.0, 200.0, 2, None, DeviceType::Touch);
    }

    sut.assert_events(&multiple_turns_anti_expected());
}

#[test]
fn manipulation_scale_only() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_SCALE);

    sut.down_at(25.0, 25.0, 1, None, DeviceType::Touch);
    sut.down_at(50.0, 25.0, 2, None, DeviceType::Touch);
    sut.mv_at(100.0, 25.0, 2, None, DeviceType::Touch);
    sut.mv_at(150.0, 25.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().with_cumulative_scale(1.0, 0.0),
        Expect::delta().with_delta_scale(3.0, 50.0).with_cumulative_scale(3.0, 50.0),
        Expect::delta()
            .with_delta_scale(5.0 / 3.0, 50.0)
            .with_cumulative_scale(5.0, 100.0),
    ]);
}

#[test]
fn manipulation_scale_only_negative() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATION_SCALE);

    sut.down_at(25.0, 25.0, 1, None, DeviceType::Touch);
    sut.down_at(150.0, 25.0, 2, None, DeviceType::Touch);
    sut.mv_at(100.0, 25.0, 2, None, DeviceType::Touch);
    sut.mv_at(75.0, 25.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().with_cumulative_scale(1.0, 0.0),
        Expect::delta()
            .with_delta_scale(0.6, -50.0)
            .with_cumulative_scale(0.6, -50.0),
        Expect::delta()
            .with_delta_scale(2.0 / 3.0, -25.0)
            .with_cumulative_scale(0.4, -75.0),
    ]);
}

#[test]
fn manipulation_mixed() {
    let mut sut = UpstreamSut::new(MANIPULATIONS_WITHOUT_INERTIA);
    let s = 2.0_f32.sqrt();
    let e = ((2.0_f64.sqrt() - 1.0) * 150.0) as f32;

    sut.down_at(50.0, 50.0, 1, None, DeviceType::Touch);
    sut.down_at(50.0, 200.0, 2, None, DeviceType::Touch);
    sut.mv_at(200.0, 200.0, 2, None, DeviceType::Touch);
    sut.mv_at(50.0, 200.0, 1, None, DeviceType::Touch);
    sut.mv_at(200.0, 50.0, 2, None, DeviceType::Touch);
    sut.mv_at(200.0, 200.0, 1, None, DeviceType::Touch);
    sut.mv_at(50.0, 50.0, 2, None, DeviceType::Touch);
    sut.mv_at(200.0, 50.0, 1, None, DeviceType::Touch);
    sut.mv_at(50.0, 200.0, 2, None, DeviceType::Touch);
    sut.mv_at(50.0, 50.0, 1, None, DeviceType::Touch);
    sut.mv_at(50.0, 50.0, 2, None, DeviceType::Touch);

    sut.assert_events(&[
        Expect::starting(),
        Expect::started().at(50.0, 125.0).with_empty_cumulative(),
        Expect::delta()
            .at(125.0, 125.0)
            .with_delta(75.0, 0.0, -45.0, s, e)
            .with_cumulative(75.0, 0.0, -45.0, s, e),
        Expect::delta()
            .at(125.0, 200.0)
            .with_delta(0.0, 75.0, -45.0, 1.0 / s, -e)
            .with_cumulative(75.0, 75.0, -90.0, 1.0, 0.0),
        Expect::delta()
            .at(125.0, 125.0)
            .with_delta(0.0, -75.0, -45.0, s, e)
            .with_cumulative(75.0, 0.0, -135.0, s, e),
        Expect::delta()
            .at(200.0, 125.0)
            .with_delta(75.0, 0.0, -45.0, 1.0 / s, -e)
            .with_cumulative(150.0, 0.0, -180.0, 1.0, 0.0),
        Expect::delta()
            .at(125.0, 125.0)
            .with_delta(-75.0, 0.0, -45.0, s, e)
            .with_cumulative(75.0, 0.0, -225.0, s, e),
        Expect::delta()
            .at(125.0, 50.0)
            .with_delta(0.0, -75.0, -45.0, 1.0 / s, -e)
            .with_cumulative(75.0, -75.0, -270.0, 1.0, 0.0),
        Expect::delta()
            .at(125.0, 125.0)
            .with_delta(0.0, 75.0, -45.0, s, e)
            .with_cumulative(75.0, 0.0, -315.0, s, e),
        Expect::delta()
            .at(50.0, 125.0)
            .with_delta(-75.0, 0.0, -45.0, 1.0 / s, -e)
            .with_cumulative(0.0, 0.0, -360.0, 1.0, 0.0),
        Expect::delta()
            .at(50.0, 50.0)
            .with_delta(0.0, -75.0, 90.0, 0.0, -150.0)
            .with_cumulative(0.0, -75.0, -270.0, 0.0, -150.0),
    ]);
}

#[test]
fn manipulation_inertia_translate() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATIONS);

    sut.down_at(10.0, 10.0, 1, Some(0), DeviceType::Touch);
    sut.mv_at(100.0, 100.0, 1, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(104.0, 104.0, 1, Some(102 * 1000), DeviceType::Touch);
    sut.run_inertia();

    let mut expected = vec![
        Expect::starting(),
        Expect::started().with_cumulative(90.0, 90.0, 0.0, 1.0, 0.0),
        Expect::inertia().with_pointer(DeviceType::Touch).with_contacts(1),
    ];
    for _ in 0..24 {
        expected.push(Expect::delta().inertial(true));
    }
    expected.push(
        Expect::delta()
            .inertial(true)
            .with_cumulative(1092.40002441406, 1092.40002441406, 0.0, 1.0, 0.0),
    );
    expected.push(
        Expect::end().with_cumulative(1092.40002441406, 1092.40002441406, 0.0, 1.0, 0.0),
    );
    sut.assert_events(&expected);
}

#[test]
fn manipulation_inertia_translate_xonly() {
    let mut sut = UpstreamSut::new(
        GestureSettings::MANIPULATION_TRANSLATE_X | GestureSettings::MANIPULATION_TRANSLATE_INERTIA,
    );

    sut.down_at(10.0, 10.0, 1, Some(0), DeviceType::Touch);
    sut.mv_at(100.0, 100.0, 1, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(104.0, 104.0, 1, Some(102 * 1000), DeviceType::Touch);
    sut.run_inertia();

    let mut expected = vec![
        Expect::starting(),
        Expect::started().with_cumulative(90.0, 0.0, 0.0, 1.0, 0.0),
        Expect::inertia(),
    ];
    for _ in 0..24 {
        expected.push(Expect::delta().inertial(true));
    }
    expected.push(
        Expect::delta()
            .inertial(true)
            .with_cumulative(1092.40002441406, 0.0, 0.0, 1.0, 0.0),
    );
    expected.push(Expect::end().with_cumulative(1092.40002441406, 0.0, 0.0, 1.0, 0.0));
    sut.assert_events(&expected);
}

#[test]
fn manipulation_inertia_translate_yonly() {
    let mut sut = UpstreamSut::new(
        GestureSettings::MANIPULATION_TRANSLATE_Y | GestureSettings::MANIPULATION_TRANSLATE_INERTIA,
    );

    sut.down_at(10.0, 10.0, 1, Some(0), DeviceType::Touch);
    sut.mv_at(100.0, 100.0, 1, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(104.0, 104.0, 1, Some(102 * 1000), DeviceType::Touch);
    sut.run_inertia();

    let mut expected = vec![
        Expect::starting(),
        Expect::started().with_cumulative(0.0, 90.0, 0.0, 1.0, 0.0),
        Expect::inertia(),
    ];
    for _ in 0..24 {
        expected.push(Expect::delta().inertial(true));
    }
    expected.push(
        Expect::delta()
            .inertial(true)
            .with_cumulative(0.0, 1092.40002441406, 0.0, 1.0, 0.0),
    );
    expected.push(Expect::end().with_cumulative(0.0, 1092.40002441406, 0.0, 1.0, 0.0));
    sut.assert_events(&expected);
}

#[test]
fn manipulation_inertia_translate_negative() {
    let mut sut = UpstreamSut::new(GestureSettings::MANIPULATIONS);

    sut.down_at(10.0, 10.0, 1, Some(0), DeviceType::Touch);
    sut.mv_at(100.0, 100.0, 1, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(96.0, 96.0, 1, Some(102 * 1000), DeviceType::Touch);
    sut.run_inertia();

    let mut expected = vec![
        Expect::starting(),
        Expect::started().with_cumulative(90.0, 90.0, 0.0, 1.0, 0.0),
        Expect::inertia(),
    ];
    for _ in 0..24 {
        expected.push(Expect::delta().inertial(true));
    }
    expected.push(
        Expect::delta()
            .inertial(true)
            .with_cumulative(-912.40002441406, -912.40002441406, 0.0, 1.0, 0.0),
    );
    expected.push(
        Expect::end().with_cumulative(-912.40002441406, -912.40002441406, 0.0, 1.0, 0.0),
    );
    sut.assert_events(&expected);
}

fn rotation_inertia_expected(angle_sign: f32, speed_sign: f32) -> Vec<Expect> {
    let mut expected = vec![
        Expect::starting(),
        Expect::started().with_cumulative_angle(0.0),
        Expect::delta()
            .with_delta_angle(-45.0 * angle_sign)
            .with_cumulative_angle(-45.0 * angle_sign),
        Expect::inertia()
            .with_delta_angle(-45.0 * angle_sign)
            .with_cumulative_angle(-90.0 * angle_sign)
            .with_speed(0.0, 0.0, -0.09 * speed_sign, 0.0),
    ];
    for _ in 0..11 {
        expected.push(Expect::delta().inertial(true));
    }
    expected.push(
        Expect::delta()
            .inertial(true)
            .with_cumulative_angle(-110.240005 * angle_sign),
    );
    expected.push(Expect::end().with_cumulative_angle(-110.240005 * angle_sign));
    expected
}

#[test]
fn manipulation_inertia_rotate_only_trigonometric_in_first_quadrant() {
    let mut sut = UpstreamSut::new(
        GestureSettings::MANIPULATION_ROTATE | GestureSettings::MANIPULATION_ROTATE_INERTIA,
    );
    sut.down_at(25.0, -25.0, 1, Some(0), DeviceType::Touch);
    sut.down_at(50.0, -25.0, 2, Some(1), DeviceType::Touch);
    sut.mv_at(50.0, -50.0, 2, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(25.0, -50.0, 2, Some(600 * 1000), DeviceType::Touch);
    sut.run_inertia();
    sut.assert_events(&rotation_inertia_expected(1.0, 1.0));
}

#[test]
fn manipulation_inertia_rotate_only_trigonometric_in_second_quadrant() {
    let mut sut = UpstreamSut::new(
        GestureSettings::MANIPULATION_ROTATE | GestureSettings::MANIPULATION_ROTATE_INERTIA,
    );
    sut.down_at(-25.0, -25.0, 1, Some(0), DeviceType::Touch);
    sut.down_at(-25.0, -50.0, 2, Some(1), DeviceType::Touch);
    sut.mv_at(-50.0, -50.0, 2, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(-50.0, -25.0, 2, Some(600 * 1000), DeviceType::Touch);
    sut.run_inertia();
    sut.assert_events(&rotation_inertia_expected(1.0, 1.0));
}

#[test]
fn manipulation_inertia_rotate_only_trigonometric_in_third_quadrant() {
    let mut sut = UpstreamSut::new(
        GestureSettings::MANIPULATION_ROTATE | GestureSettings::MANIPULATION_ROTATE_INERTIA,
    );
    sut.down_at(-25.0, 25.0, 1, Some(0), DeviceType::Touch);
    sut.down_at(-50.0, 25.0, 2, Some(1), DeviceType::Touch);
    sut.mv_at(-50.0, 50.0, 2, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(-25.0, 50.0, 2, Some(600 * 1000), DeviceType::Touch);
    sut.run_inertia();
    sut.assert_events(&rotation_inertia_expected(1.0, 1.0));
}

#[test]
fn manipulation_inertia_rotate_only_trigonometric_in_forth_quadrant() {
    let mut sut = UpstreamSut::new(
        GestureSettings::MANIPULATION_ROTATE | GestureSettings::MANIPULATION_ROTATE_INERTIA,
    );
    sut.down_at(25.0, 25.0, 1, Some(0), DeviceType::Touch);
    sut.down_at(25.0, 50.0, 2, Some(1), DeviceType::Touch);
    sut.mv_at(50.0, 50.0, 2, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(50.0, 25.0, 2, Some(600 * 1000), DeviceType::Touch);
    sut.run_inertia();
    sut.assert_events(&rotation_inertia_expected(1.0, 1.0));
}

#[test]
fn manipulation_inertia_rotate_only_anti_trigonometric_in_first_quadrant() {
    let mut sut = UpstreamSut::new(
        GestureSettings::MANIPULATION_ROTATE | GestureSettings::MANIPULATION_ROTATE_INERTIA,
    );
    sut.down_at(25.0, -25.0, 1, Some(0), DeviceType::Touch);
    sut.down_at(25.0, -50.0, 2, Some(1), DeviceType::Touch);
    sut.mv_at(50.0, -50.0, 2, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(50.0, -25.0, 2, Some(600 * 1000), DeviceType::Touch);
    sut.run_inertia();
    sut.assert_events(&rotation_inertia_expected(-1.0, -1.0));
}

#[test]
fn manipulation_inertia_rotate_only_anti_trigonometric_in_second_quadrant() {
    let mut sut = UpstreamSut::new(
        GestureSettings::MANIPULATION_ROTATE | GestureSettings::MANIPULATION_ROTATE_INERTIA,
    );
    sut.down_at(-25.0, -25.0, 1, Some(0), DeviceType::Touch);
    sut.down_at(-50.0, -25.0, 2, Some(1), DeviceType::Touch);
    sut.mv_at(-50.0, -50.0, 2, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(-25.0, -50.0, 2, Some(600 * 1000), DeviceType::Touch);
    sut.run_inertia();
    sut.assert_events(&rotation_inertia_expected(-1.0, -1.0));
}

#[test]
fn manipulation_inertia_rotate_only_anti_trigonometric_in_third_quadrant() {
    let mut sut = UpstreamSut::new(
        GestureSettings::MANIPULATION_ROTATE | GestureSettings::MANIPULATION_ROTATE_INERTIA,
    );
    sut.down_at(-25.0, 25.0, 1, Some(0), DeviceType::Touch);
    sut.down_at(-25.0, 50.0, 2, Some(1), DeviceType::Touch);
    sut.mv_at(-50.0, 50.0, 2, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(-50.0, 25.0, 2, Some(600 * 1000), DeviceType::Touch);
    sut.run_inertia();
    sut.assert_events(&rotation_inertia_expected(-1.0, -1.0));
}

#[test]
fn manipulation_inertia_rotate_only_anti_trigonometric_in_forth_quadrant() {
    let mut sut = UpstreamSut::new(
        GestureSettings::MANIPULATION_ROTATE | GestureSettings::MANIPULATION_ROTATE_INERTIA,
    );
    sut.down_at(25.0, 25.0, 1, Some(0), DeviceType::Touch);
    sut.down_at(50.0, 25.0, 2, Some(1), DeviceType::Touch);
    sut.mv_at(50.0, 50.0, 2, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(25.0, 50.0, 2, Some(600 * 1000), DeviceType::Touch);
    sut.run_inertia();
    sut.assert_events(&rotation_inertia_expected(-1.0, -1.0));
}

#[test]
fn manipulation_inertia_aborted_by_press_then_tap_is_still_raised() {
    let mut sut = UpstreamSut::new(
        GestureSettings::TAP
            | GestureSettings::MANIPULATION_TRANSLATE_Y
            | GestureSettings::MANIPULATION_TRANSLATE_INERTIA,
    );

    // Flick at 2 px/ms so the manipulation goes to inertia on the up.
    sut.down_at(10.0, 10.0, 1, Some(0), DeviceType::Touch);
    sut.mv_at(10.0, 100.0, 1, Some(100 * 1000), DeviceType::Touch);
    sut.up_at(10.0, 104.0, 1, Some(102 * 1000), DeviceType::Touch);
    assert!(sut.sut.is_coasting(), "the manipulation coasts on inertia");

    // The press aborts the coasting manipulation, but the gestures of that press are still
    // recognized (WinUI behaviour; muting them is opt-in).
    sut.down_at(50.0, 50.0, 1, Some(110 * 1000), DeviceType::Touch);
    assert!(sut.sut.last_down_stopped_inertia());
    assert!(!sut.sut.is_coasting());

    sut.up_at(51.0, 51.0, 1, Some(112 * 1000), DeviceType::Touch);

    let taps: Vec<&GestureEvent> = sut
        .events
        .iter()
        .filter(|e| matches!(e, GestureEvent::Tapped { .. }))
        .collect();
    assert_eq!(taps.len(), 1, "the tap of the aborting press is still raised");
    match taps[0] {
        GestureEvent::Tapped { position, tap_count, device, .. } => {
            assert_eq!(*position, Point { x: 50.0, y: 50.0 });
            assert_eq!(*tap_count, 1);
            assert_eq!(*device, DeviceType::Touch);
        }
        _ => unreachable!(),
    }
}

#[test]
fn manipulation_press_without_inertia_then_no_inertia_reported_as_stopped() {
    let mut sut = UpstreamSut::new(
        GestureSettings::TAP
            | GestureSettings::MANIPULATION_TRANSLATE_Y
            | GestureSettings::MANIPULATION_TRANSLATE_INERTIA,
    );

    sut.down_at(50.0, 50.0, 1, Some(0), DeviceType::Touch);
    assert!(!sut.sut.last_down_stopped_inertia());
}

// ---- Two fingers close together (13-04) ----

/// Every scale and expansion of the events, delta before cumulative.
fn scales(events: &[GestureEvent]) -> Vec<(f32, f32)> {
    events
        .iter()
        .filter_map(|event| match event {
            GestureEvent::ManipulationUpdated { delta, cumulative, .. }
            | GestureEvent::ManipulationInertiaStarting { delta, cumulative, .. } => {
                Some((delta.scale, cumulative.scale))
            }
            _ => None,
        })
        .collect()
}

fn assert_usable(events: &[GestureEvent], what: &str) {
    for (delta, cumulative) in scales(events) {
        assert!(
            delta.is_finite() && delta > 0.0 && cumulative.is_finite() && cumulative > 0.0,
            "{what}: delta {delta}, cumulative {cumulative}"
        );
    }
}

fn two_fingers(from1: f64, from2: f64) -> GestureRecognizer {
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(
        GestureSettings::MANIPULATION_TRANSLATE_X | GestureSettings::MANIPULATION_SCALE,
    );
    sut.set_reports_unquantized_deltas(true);
    sut.process_down_event(touch(1, from1, 0.0, 0));
    sut.process_down_event(touch(2, from2, 0.0, 0));
    drain(&mut sut);
    sut
}

/// T-13-09: `to.distance / from.distance` is infinite or NaN for two fingers on one point.
#[test]
fn fingers_on_one_point_give_scale_one() {
    let _queue = test_dispatcher();

    let mut sut = two_fingers(50.0, 50.0);
    sut.process_move_events(&[touch(2, 150.0, 0.0, 8_000)]);
    let events = drain(&mut sut);
    assert_eq!(scales(&events), [(1.0, 1.0)], "from one point apart");
    assert_eq!(delta_of(&events[0]).translation.x, 50.0, "the pan still counts");

    let mut sut = two_fingers(50.0, 50.0);
    sut.process_move_events(&[touch(1, 80.0, 0.0, 8_000), touch(2, 80.0, 0.0, 8_000)]);
    let events = drain(&mut sut);
    assert_eq!(scales(&events), [(1.0, 1.0)], "both stay on one point");
    assert_eq!(delta_of(&events[0]).translation.x, 30.0, "the pan still counts");
}

/// Fingers that meet hold the scale they had: a step back to 1 would be a jump by the inverse of it.
#[test]
fn fingers_that_meet_and_part_make_no_jump() {
    let _queue = test_dispatcher();
    let mut sut = two_fingers(0.0, 100.0);
    let mut events = Vec::new();
    for (step, x) in [50.0, 10.0, 0.5, 0.0, 0.5, 10.0, 50.0, 100.0].into_iter().enumerate() {
        sut.process_move_events(&[touch(2, x, 0.0, 8_000 * (step as u64 + 1))]);
        events.extend(drain(&mut sut));
    }
    assert_usable(&events, "100 px, 0 px, 100 px");
    let cumulative: Vec<f32> = scales(&events).into_iter().map(|(_, cumulative)| cumulative).collect();
    for (at, expected) in [0.5, 0.1, 0.1, 0.1, 0.1, 0.1, 0.5, 1.0].into_iter().enumerate() {
        assert_close(cumulative[at] as f64, expected, "the scale of the distance, held below one pixel");
    }
    let product: f32 = scales(&events).into_iter().map(|(delta, _)| delta).product();
    assert_close(product as f64, 1.0, "the deltas come back to where they began");
}

/// Without that switch the step to 0 stays as in Uno (`manipulation_mixed`), and the step out of it
/// no longer divides by it: whoever multiplies the deltas is at 0 by then, and 1 leaves it there.
#[test]
fn fingers_that_part_after_a_scale_of_zero_give_no_infinity() {
    let _queue = test_dispatcher();
    let mut sut = two_fingers(0.0, 100.0);
    sut.complete_gesture();
    drain(&mut sut);
    sut.set_reports_unquantized_deltas(false);
    sut.process_down_event(touch(1, 0.0, 0.0, 0));
    sut.process_down_event(touch(2, 100.0, 0.0, 0));
    drain(&mut sut);
    let mut events = Vec::new();
    for (step, x) in [50.0, 0.0, 50.0, 100.0].into_iter().enumerate() {
        sut.process_move_events(&[touch(2, x, 0.0, 8_000 * (step as u64 + 1))]);
        events.extend(drain(&mut sut));
    }
    assert_eq!(scales(&events), [(0.5, 0.5), (0.0, 0.0), (1.0, 0.5), (1.0, 1.0)]);
}

#[test]
fn scales_of_fingers_a_pixel_apart_are_the_quotient_of_the_distances() {
    let _queue = test_dispatcher();
    for (from, to, expected) in [(100.0, 1.0, 0.01), (1.0, 100.0, 100.0), (1.0, 1.5, 1.5), (40.0, 30.0, 0.75)] {
        let mut sut = two_fingers(0.0, from);
        sut.process_move_events(&[touch(2, to, 0.0, 8_000)]);
        let events = drain(&mut sut);
        assert_close(delta_of(&events[0]).scale as f64, expected, &format!("{from} to {to} px"));
    }
}

/// The coast of a scale divides by the first distance too.
#[test]
fn a_coast_of_fingers_that_began_on_one_point_keeps_scale_one() {
    let queue = test_dispatcher();
    for from in [0.0, 0.5] {
        queue.pump(0).expect("pump");
        let mut sut = GestureRecognizer::new();
        sut.set_gesture_settings(
            GestureSettings::MANIPULATION_SCALE | GestureSettings::MANIPULATION_SCALE_INERTIA,
        );
        sut.process_down_event(touch(1, 0.0, 0.0, 0));
        sut.process_down_event(touch(2, from, 0.0, 0));
        for step in 1..=5_u64 {
            sut.process_move_events(&[touch(2, from + 18.0 * step as f64, 0.0, 10_000 * step)]);
        }
        sut.process_up_event(touch(2, from + 90.0, 0.0, 51_000));
        assert!(sut.is_coasting(), "the fingers parted fast");
        let mut rec = Recorder::new();
        rec.pump_until_completed(&queue, &mut sut, 0, FRAME_40_MS_NS);
        assert!(!rec.inertial_deltas().is_empty());
        assert!(scales(&rec.events).iter().all(|scale| *scale == (1.0, 1.0)), "from {from} px");
    }
}

/// The switch of the direct manipulation layer: a press and a movement to the same place start.
#[test]
fn starts_at_once_starts_without_a_distance() {
    let _queue = test_dispatcher();
    let run = |starts_at_once: bool| {
        let mut sut = GestureRecognizer::new();
        sut.set_gesture_settings(GestureSettings::MANIPULATION_TRANSLATE_X);
        sut.set_reports_unquantized_deltas(true);
        assert!(!sut.starts_at_once(), "off by default");
        sut.set_starts_at_once(starts_at_once);
        sut.process_down_event(touch(1, 20.0, 0.0, 0));
        sut.process_move_events(&[touch(1, 20.0, 0.0, 0)]);
        let first = drain(&mut sut);
        sut.process_move_events(&[touch(1, 23.0, 0.0, 8_000)]);
        (first, drain(&mut sut))
    };

    let (first, second) = run(true);
    assert!(matches!(first.last(), Some(GestureEvent::ManipulationStarted { .. })), "{first:?}");
    assert_eq!(cumulative_of(&first[1]), ManipulationDelta::EMPTY);
    assert_eq!(second.len(), 1);
    assert_eq!(delta_of(&second[0]), translation(3.0, 0.0));

    let (first, second) = run(false);
    assert!(matches!(first[..], [GestureEvent::ManipulationStarting { .. }]), "{first:?}");
    assert!(second.is_empty(), "3 px are below the start distance: {second:?}");
}
