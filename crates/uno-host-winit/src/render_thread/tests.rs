use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use super::*;

// Until the move, exercise the same pacer as the Windows target.
#[path = "../../../uno-host-win32/src/render_pacer.rs"]
mod render_pacer;
use render_pacer::RenderPacer;

struct Target {
    pacer: RenderPacer,
    frames: mpsc::Sender<(bool, bool)>,
}

impl RenderTarget for Target {
    fn resize(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }

    fn replay(&mut self, _: &FrameSnapshot, _: u32) -> Result<(), String> {
        Ok(())
    }

    fn present(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn after_present(&mut self) {
        let mut timed = false;
        self.pacer.wait_with_timer(|interval| {
            assert_eq!(interval, Duration::from_nanos(16_666_667));
            timed = true;
        });
        self.frames.send((timed, self.pacer.is_degraded())).unwrap();
    }

    fn encode_png(&self) -> Result<Vec<u8>, String> {
        unreachable!("no capture requested")
    }
}

fn check_frames(thread: RenderThread, calls: &AtomicUsize, expected: &[(usize, bool, bool)]) {
    let (frames, received) = mpsc::channel();
    thread.attach(Box::new(move || Ok(Box::new(Target {
        pacer: RenderPacer::new(true),
        frames,
    }))));
    for (frame_id, &(count, timed, degraded)) in expected.iter().enumerate() {
        thread.submit(RenderJob {
            frame_id: frame_id as u64,
            background: uno_types::Color::default(),
            snapshot: FrameSnapshot {
                items: Vec::new(),
                damage: Vec::new(),
                size_px: (1, 1),
                scale: 1.0,
            }.into(),
        });
        let frame = received.recv_timeout(Duration::from_secs(10)).expect("present");
        assert_eq!(frame, (timed, degraded), "frame {frame_id}");
        assert_eq!(calls.load(Ordering::Relaxed), count, "frame {frame_id}");
    }
}

#[test]
fn display_waits_once_per_frame_without_a_timer() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let hooks = RenderHooks {
        vsync: || {
            CALLS.fetch_add(1, Ordering::Relaxed);
            true
        },
    };
    let thread = RenderThread::spawn_with(|_, _| {}, 0, None, hooks);
    check_frames(thread, &CALLS, &[(1, false, false), (2, false, false), (3, false, false)]);
}

#[test]
fn three_failed_waits_leave_the_timer_in_charge() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let hooks = RenderHooks {
        vsync: || {
            CALLS.fetch_add(1, Ordering::Relaxed);
            false
        },
    };
    let thread = RenderThread::spawn_with(|_, _| {}, 0, None, hooks);
    check_frames(thread, &CALLS, &[(1, true, false), (2, true, false), (3, true, true), (3, true, true)]);
}

#[test]
fn spawn_uses_the_timer_even_when_the_caller_has_a_display() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    set_pace(|| {
        CALLS.fetch_add(1, Ordering::Relaxed);
        true
    });
    let thread = RenderThread::spawn(|_, _| {}, 0, None);
    check_frames(thread, &CALLS, &[(0, true, false), (0, true, false), (0, true, true)]);
    RenderPacer::new(true).wait_for_next_frame();
    assert_eq!(CALLS.load(Ordering::Relaxed), 1, "the caller still uses its own display");
    set_pace(RenderHooks::default().vsync);
}
