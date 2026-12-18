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
            velocities: ManipulationVelocities {
                linear: Point { x: 2.5, y: 0.0 },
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
            velocities: ManipulationVelocities {
                linear: Point { x: 2.5, y: 0.0 },
                angular: 0.0,
                expansion: 0.0,
            },
            is_inertial: false,
        }]
    );
}
