//! Gesture recogniser tests (TREE-05). The ported rows of Uno's
//! `Given_GestureRecognizer.cs` are added by Task 3; these first tests are the tracer slice.

use std::ffi::c_void;

use uno_dispatch::{DispatcherQueue, HostCallbacks};
use uno_input::gesture_recognizer::{GestureEvent, GestureRecognizer};
use uno_input::gesture_settings::GestureSettings;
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

fn touch(x: f64, y: f64, ts_us: u64) -> PointerSample {
    PointerSample {
        pointer_id: 1,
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

#[test]
fn gesture_tracer_tap_inside_slop_raises_one_tapped() {
    let _queue = test_dispatcher();
    let mut sut = GestureRecognizer::new();
    sut.set_gesture_settings(GestureSettings::TAP);

    sut.process_down_event(touch(10.0, 10.0, 0));
    sut.process_up_event(touch(12.0, 11.0, 50_000));

    assert_eq!(
        drain(&mut sut),
        vec![GestureEvent::Tapped {
            pointer_id: 1,
            device: DeviceType::Touch,
            position: Point { x: 10.0, y: 10.0 },
            tap_count: 1,
        }]
    );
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
