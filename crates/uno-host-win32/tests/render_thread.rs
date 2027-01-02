//! Render-thread contract tests: the snapshot is `Send`, replay happens off the UI thread,
//! resize is applied there, a replay panic is reported and one frame is in flight (D-06, APP-03).
//! The thread outlives its target: a target that fails, panics or is lost costs its frame only, and
//! each job gives one event (CO-68).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32WindowWrapper.RenderThread.cs

#![cfg(windows)]

use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::ThreadId;
use std::time::Duration;

use uno_composition::frame_snapshot::replay as replay_snapshot;
use uno_composition::{Compositor, FrameSnapshot};
use uno_gfx::{DrawingFactory, DrawingSession, RectF, RenderRecord, SoftwareRenderTarget};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host_win32::{
    FramePixels, RenderEvent, RenderJob, RenderTarget, RenderThread, SubmitOutcome,
};

fn factory() -> SkiaDrawingFactory {
    SkiaDrawingFactory::load_default().expect("libSkiaSharp must be fetchable for the test")
}

fn assert_send<T: Send>() {}

#[test]
fn snapshot_is_send() {
    assert_send::<FrameSnapshot>();
    assert_send::<RenderJob>();
    assert_send::<RenderEvent>();
}

#[derive(Default)]
struct Observed {
    thread: Mutex<Option<ThreadId>>,
    sizes: Mutex<Vec<(u32, u32)>>,
    pixels: Mutex<Option<FramePixels>>,
}

struct Gate {
    state: Mutex<GateState>,
    condvar: Condvar,
}

#[derive(Default)]
struct GateState {
    hold: bool,
    entered: bool,
}

impl Gate {
    fn new() -> Self {
        Self {
            state: Mutex::new(GateState {
                hold: true,
                entered: false,
            }),
            condvar: Condvar::new(),
        }
    }

    fn enter_and_wait(&self) {
        let mut state = self.state.lock().unwrap();
        state.entered = true;
        self.condvar.notify_all();
        while state.hold {
            state = self.condvar.wait(state).unwrap();
        }
    }

    fn wait_until_entered(&self) {
        let mut state = self.state.lock().unwrap();
        while !state.entered {
            state = self.condvar.wait(state).unwrap();
        }
    }

    fn release(&self) {
        let mut state = self.state.lock().unwrap();
        state.hold = false;
        self.condvar.notify_all();
    }
}

struct TestTarget {
    factory: SkiaDrawingFactory,
    target: Option<Box<dyn SoftwareRenderTarget>>,
    width: u32,
    height: u32,
    observed: Arc<Observed>,
    gate: Option<Arc<Gate>>,
}

impl TestTarget {
    fn new(observed: Arc<Observed>, gate: Option<Arc<Gate>>) -> Result<Self, String> {
        Ok(Self {
            factory: factory(),
            target: None,
            width: 0,
            height: 0,
            observed,
            gate,
        })
    }
}

impl RenderTarget for TestTarget {
    fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        if self.target.is_some() && (self.width, self.height) == (width, height) {
            return Ok(());
        }
        let target = self
            .factory
            .create_software_target(width, height)
            .map_err(|e| e.to_string())?;
        self.target = Some(target);
        self.width = width;
        self.height = height;
        self.observed
            .sizes
            .lock()
            .unwrap()
            .push((width, height));
        Ok(())
    }

    fn replay(&mut self, snapshot: &FrameSnapshot, background: u32) -> Result<(), String> {
        if let Some(gate) = &self.gate {
            gate.enter_and_wait();
        }
        let target = self.target.as_mut().ok_or("target not resized")?;
        target.session().clear(background);
        replay_snapshot(snapshot, target.session());
        let rgba = target.read_pixels();
        *self.observed.thread.lock().unwrap() = Some(std::thread::current().id());
        *self.observed.pixels.lock().unwrap() = Some(FramePixels {
            width: self.width,
            height: self.height,
            rgba,
        });
        Ok(())
    }

    fn present(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn encode_png(&self) -> Result<Vec<u8>, String> {
        Err("capture is not used in these tests".to_string())
    }

    fn take_pixels(&mut self) -> Option<FramePixels> {
        None
    }
}

fn notify(ctx: usize, event: RenderEvent) {
    // SAFETY: ctx is the leaked Sender created by spawn_render_thread; it lives for the test.
    let sender = unsafe { &*(ctx as *const mpsc::Sender<RenderEvent>) };
    let _ = sender.send(event);
}

/// A render thread without a target.
fn spawn_bare() -> (RenderThread, mpsc::Receiver<RenderEvent>) {
    let (sender, receiver) = mpsc::channel();
    let sender = Box::leak(Box::new(sender));
    let ctx = sender as *const mpsc::Sender<RenderEvent> as usize;
    (RenderThread::spawn(notify, ctx, None), receiver)
}

fn spawn_render_thread(
    observed: Arc<Observed>,
    gate: Option<Arc<Gate>>,
) -> (RenderThread, mpsc::Receiver<RenderEvent>) {
    let (thread, receiver) = spawn_bare();
    thread.attach(Box::new(move || {
        TestTarget::new(observed, gate).map(|target| Box::new(target) as Box<dyn RenderTarget>)
    }));
    (thread, receiver)
}

fn snapshot_with_sprite(factory: &SkiaDrawingFactory, size_px: (u32, u32)) -> FrameSnapshot {
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(size_px.0 as f32, size_px.1 as f32);
    let sprite = compositor.create_sprite_visual();
    sprite.set_offset(4.0, 4.0, 0.0);
    sprite.set_size(8.0, 8.0);
    let brush = compositor.create_color_brush_with_color(0xFF00_00FF);
    sprite.set_brush(Some(&brush.as_brush()));
    root.children().insert_at_top(&sprite).expect("insert");
    compositor.commit(&root, factory, size_px, 1.0)
}

fn pixel(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * width + x) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

#[test]
fn replay_clears_to_the_job_background() {
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(8.0, 8.0);
    let snapshot = compositor.commit(&root, &factory(), (8, 8), 1.0);
    let observed = Arc::new(Observed::default());
    let (thread, events) = spawn_render_thread(Arc::clone(&observed), None);
    thread.submit(RenderJob {
        frame_id: 1,
        background: uno_types::Color::from_argb(255, 0, 0, 0),
        snapshot: snapshot.into(),
    });
    assert_eq!(
        events.recv_timeout(Duration::from_secs(10)).unwrap(),
        RenderEvent::Presented { frame_id: 1 }
    );
    let pixels = observed.pixels.lock().unwrap();
    assert_eq!(pixels.as_ref().unwrap().rgba, [0, 0, 0, 255].repeat(8 * 8));
}

#[test]
fn render_thread_replays_off_thread() {
    let factory = factory();
    let snapshot = snapshot_with_sprite(&factory, (32, 32));
    let observed = Arc::new(Observed::default());
    let (thread, events) = spawn_render_thread(Arc::clone(&observed), None);

    assert_eq!(
        thread.submit(RenderJob {
            frame_id: 1,
            background: uno_types::Color::default(),
            snapshot: snapshot.into(),
        }),
        SubmitOutcome::Submitted
    );
    let event = events
        .recv_timeout(Duration::from_secs(10))
        .expect("Presented event");
    assert_eq!(event, RenderEvent::Presented { frame_id: 1 });

    let pixels = observed.pixels.lock().unwrap().clone().expect("pixels");
    assert_eq!(
        pixel(&pixels.rgba, 32, 6, 6),
        [0, 0, 255, 255],
        "the sprite at (4,4) size (8,8) is blue at (6,6)"
    );
    assert_eq!(
        pixel(&pixels.rgba, 32, 2, 2),
        [0, 0, 0, 0],
        "outside the sprite is transparent"
    );
    let render_thread = observed.thread.lock().unwrap().expect("render thread id");
    assert_ne!(
        render_thread,
        std::thread::current().id(),
        "replay ran on the render thread, not the test thread"
    );
    drop(thread);
}

struct PanickingRecord;

impl RenderRecord for PanickingRecord {
    fn replay(&self, _into: &mut dyn DrawingSession) {
        panic!("test replay panic");
    }

    fn bounds(&self) -> RectF {
        RectF {
            x: 0.0,
            y: 0.0,
            width: 16.0,
            height: 16.0,
        }
    }
}

#[test]
fn resize_applies_on_render_thread() {
    let factory = factory();
    let first = snapshot_with_sprite(&factory, (16, 16));
    let second = snapshot_with_sprite(&factory, (32, 24));
    let observed = Arc::new(Observed::default());
    let (thread, events) = spawn_render_thread(Arc::clone(&observed), None);

    thread.submit(RenderJob {
        frame_id: 1,
        background: uno_types::Color::default(),
        snapshot: first.into(),
    });
    assert_eq!(
        events
            .recv_timeout(Duration::from_secs(10))
            .expect("first Presented"),
        RenderEvent::Presented { frame_id: 1 }
    );
    thread.submit(RenderJob {
        frame_id: 2,
        background: uno_types::Color::default(),
        snapshot: second.into(),
    });
    assert_eq!(
        events
            .recv_timeout(Duration::from_secs(10))
            .expect("second Presented"),
        RenderEvent::Presented { frame_id: 2 }
    );

    assert_eq!(
        *observed.sizes.lock().unwrap(),
        vec![(16, 16), (32, 24)],
        "the render thread resized the target for each snapshot"
    );
    let pixels = observed.pixels.lock().unwrap().clone().expect("pixels");
    assert_eq!((pixels.width, pixels.height), (32, 24));
    assert_eq!(pixels.rgba.len(), 32 * 24 * 4);
    assert_eq!(pixel(&pixels.rgba, 32, 6, 6), [0, 0, 255, 255]);
    drop(thread);
}

#[test]
fn replay_panic_is_reported() {
    let factory = factory();
    let panicking = FrameSnapshot {
        items: vec![uno_composition::SnapshotItem::Record(Arc::new(PanickingRecord))],
        damage: Vec::new(),
        size_px: (16, 16),
        scale: 1.0,
    };
    let good = snapshot_with_sprite(&factory, (16, 16));
    let observed = Arc::new(Observed::default());
    let (thread, events) = spawn_render_thread(Arc::clone(&observed), None);

    thread.submit(RenderJob {
        frame_id: 1,
        background: uno_types::Color::default(),
        snapshot: panicking.into(),
    });
    match events
        .recv_timeout(Duration::from_secs(10))
        .expect("Failed event")
    {
        RenderEvent::Failed { message } => {
            assert!(
                message.contains("test replay panic"),
                "message names the panic: {message}"
            );
        }
        other => panic!("expected Failed, got {other:?}"),
    }

    thread.submit(RenderJob {
        frame_id: 2,
        background: uno_types::Color::default(),
        snapshot: good.into(),
    });
    assert_eq!(
        events
            .recv_timeout(Duration::from_secs(10))
            .expect("Presented after panic"),
        RenderEvent::Presented { frame_id: 2 },
        "the render thread survived the panic and presented the next job"
    );
    let pixels = observed.pixels.lock().unwrap().clone().expect("pixels");
    assert_eq!(pixel(&pixels.rgba, 16, 6, 6), [0, 0, 255, 255]);
    drop(thread);
}

#[test]
fn one_frame_in_flight() {
    let factory = factory();
    let first = snapshot_with_sprite(&factory, (16, 16));
    let second = snapshot_with_sprite(&factory, (16, 16));
    let observed = Arc::new(Observed::default());
    let gate = Arc::new(Gate::new());
    let (thread, events) = spawn_render_thread(Arc::clone(&observed), Some(Arc::clone(&gate)));

    thread.submit(RenderJob {
        frame_id: 1,
        background: uno_types::Color::default(),
        snapshot: first.into(),
    });
    gate.wait_until_entered();
    assert_eq!(
        thread.submit(RenderJob {
            frame_id: 2,
            background: uno_types::Color::default(),
            snapshot: second.into(),
        }),
        SubmitOutcome::Held,
        "a submit before Presented is held, not dropped"
    );
    gate.release();
    assert_eq!(
        events
            .recv_timeout(Duration::from_secs(10))
            .expect("first Presented"),
        RenderEvent::Presented { frame_id: 1 }
    );
    assert_eq!(
        events
            .recv_timeout(Duration::from_secs(10))
            .expect("held job presented"),
        RenderEvent::Presented { frame_id: 2 },
        "the held snapshot is submitted after Presented"
    );
    drop(thread);
}

/// What a [`FaultyTarget`] does in one frame.
#[derive(Clone, Copy, PartialEq)]
enum Frame {
    Good,
    Fails,
    Panics,
}

/// A target that draws nothing and fails on demand. A frame after the end of `frames` is good.
#[derive(Default)]
struct FaultyTarget {
    frames: std::collections::VecDeque<Frame>,
    /// The answers to the question about a reset. After the end of `resets` there is none (0).
    resets: std::collections::VecDeque<u32>,
    /// `replay` and `present`, in the order of the calls.
    calls: Arc<Mutex<Vec<&'static str>>>,
    /// Hands these pixels to the host in each good frame.
    pixels: Option<FramePixels>,
    /// Sees the drop of the target.
    _probe: Option<DropProbe>,
}

/// Notes the thread on which it was dropped, some time after the drop began.
#[derive(Default)]
struct DropProbe {
    panics: bool,
    dropped_on: Arc<Mutex<Option<ThreadId>>>,
}

impl Drop for DropProbe {
    fn drop(&mut self) {
        std::thread::sleep(Duration::from_millis(100));
        *self.dropped_on.lock().unwrap() = Some(std::thread::current().id());
        if self.panics {
            panic!("drop panic (injected)");
        }
    }
}

impl FaultyTarget {
    fn with_a_drop_that_panics() -> Self {
        let probe = DropProbe { panics: true, dropped_on: Arc::default() };
        Self { _probe: Some(probe), ..Default::default() }
    }

    fn attach_to(self, thread: &RenderThread) {
        thread.attach(Box::new(move || Ok(Box::new(self) as Box<dyn RenderTarget>)));
    }
}

impl RenderTarget for FaultyTarget {
    fn resize(&mut self, _width: u32, _height: u32) -> Result<(), String> {
        Ok(())
    }

    fn replay(&mut self, _snapshot: &FrameSnapshot, _background: u32) -> Result<(), String> {
        self.calls.lock().unwrap().push("replay");
        Ok(())
    }

    fn reset_status(&mut self) -> u32 {
        self.resets.pop_front().unwrap_or(0)
    }

    fn present(&mut self) -> Result<(), String> {
        self.calls.lock().unwrap().push("present");
        match self.frames.pop_front() {
            None | Some(Frame::Good) => Ok(()),
            Some(Frame::Fails) => Err("surface lost (injected)".to_string()),
            Some(Frame::Panics) => panic!("present panic (injected)"),
        }
    }

    fn encode_png(&self) -> Result<Vec<u8>, String> {
        Ok(b"png".to_vec())
    }

    fn take_pixels(&mut self) -> Option<FramePixels> {
        self.pixels.clone()
    }
}

fn submit_empty(thread: &RenderThread, frame_id: u64) {
    let outcome = thread.submit(RenderJob {
        frame_id,
        background: uno_types::Color::default(),
        snapshot: FrameSnapshot { items: Vec::new(), damage: Vec::new(), size_px: (8, 8), scale: 1.0 }.into(),
    });
    assert_eq!(outcome, SubmitOutcome::Submitted, "frame {frame_id}");
}

/// Submits one job and waits for its event.
fn run_frame(thread: &RenderThread, events: &mpsc::Receiver<RenderEvent>, frame_id: u64) -> RenderEvent {
    submit_empty(thread, frame_id);
    events
        .recv_timeout(Duration::from_secs(10))
        .unwrap_or_else(|error| panic!("no event for frame {frame_id}: {error}"))
}

#[track_caller]
fn assert_failed(event: RenderEvent, text: &str) {
    match event {
        RenderEvent::Failed { message } => assert!(message.contains(text), "{message:?} names {text:?}"),
        other => panic!("expected Failed with {text:?}, got {other:?}"),
    }
}

/// Calls `detach` on a thread of its own, so that a `detach` that never returns fails the test.
fn detach_in_time(thread: RenderThread) -> RenderThread {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        thread.detach();
        let _ = sender.send(thread);
    });
    receiver.recv_timeout(Duration::from_secs(10)).expect("detach returns")
}

#[test]
fn creation_error_fails_the_next_job_and_a_new_target_recovers() {
    let (thread, events) = spawn_bare();
    thread.attach(Box::new(|| Err("no surface (injected)".to_string())));
    assert_failed(run_frame(&thread, &events, 1), "no surface (injected)");
    FaultyTarget::default().attach_to(&thread);
    assert_eq!(run_frame(&thread, &events, 2), RenderEvent::Presented { frame_id: 2 });
}

#[test]
fn creation_panic_fails_the_next_job_and_a_new_target_recovers() {
    let (thread, events) = spawn_bare();
    thread.attach(Box::new(|| panic!("creation panic (injected)")));
    assert_failed(run_frame(&thread, &events, 1), "creation panic (injected)");
    FaultyTarget::default().attach_to(&thread);
    assert_eq!(run_frame(&thread, &events, 2), RenderEvent::Presented { frame_id: 2 });
}

#[test]
fn present_failure_is_one_event_and_the_next_job_runs() {
    let (thread, events) = spawn_bare();
    FaultyTarget { frames: [Frame::Good, Frame::Fails].into(), ..Default::default() }.attach_to(&thread);
    assert_eq!(run_frame(&thread, &events, 1), RenderEvent::Presented { frame_id: 1 });
    assert_failed(run_frame(&thread, &events, 2), "surface lost (injected)");
    assert_eq!(run_frame(&thread, &events, 3), RenderEvent::Presented { frame_id: 3 });
    drop(thread);
    assert_eq!(events.try_iter().count(), 0, "one event per job");
}

#[test]
fn a_reset_before_the_frame_draws_nothing() {
    let (thread, events) = spawn_bare();
    // Asked twice in each frame; 1 has no name in GL and is a loss all the same.
    let target = FaultyTarget { resets: [0, 0, 1].into(), ..Default::default() };
    let calls = Arc::clone(&target.calls);
    target.attach_to(&thread);
    assert_eq!(run_frame(&thread, &events, 1), RenderEvent::Presented { frame_id: 1 });
    assert_failed(run_frame(&thread, &events, 2), "status 0x1");
    assert_eq!(*calls.lock().unwrap(), ["replay", "present"], "of frame 1 only");
}

#[test]
fn a_reset_after_the_frame_is_a_failure() {
    let (thread, events) = spawn_bare();
    let pixels = FramePixels { width: 1, height: 1, rgba: vec![1, 2, 3, 255] };
    let target = FaultyTarget { resets: [0, 0x8253].into(), pixels: Some(pixels), ..Default::default() };
    let calls = Arc::clone(&target.calls);
    target.attach_to(&thread);
    assert_failed(run_frame(&thread, &events, 1), "status 0x8253");
    assert_eq!(*calls.lock().unwrap(), ["replay", "present"], "the present itself was good");
    assert!(thread.take_pixels().is_none(), "pixels of a lost target do not reach the window");
}

#[test]
fn a_capture_that_fails_does_not_stop_the_present() {
    let (thread, events) = spawn_bare();
    let pixels = FramePixels { width: 1, height: 1, rgba: vec![1, 2, 3, 255] };
    let frames = [Frame::Good, Frame::Fails, Frame::Good].into();
    FaultyTarget { frames, pixels: Some(pixels), ..Default::default() }.attach_to(&thread);
    let missing = std::env::temp_dir().join(format!("no-directory-{}", std::process::id())).join("x.png");

    thread.capture_next(missing.clone());
    match run_frame(&thread, &events, 1) {
        RenderEvent::PresentedWithoutCapture { frame_id: 1, message } => assert!(message.contains("x.png"), "{message}"),
        other => panic!("{other:?}"),
    }
    assert!(thread.take_pixels().is_some(), "the pixels still reach the window");

    thread.capture_next(missing);
    assert_failed(run_frame(&thread, &events, 2), "surface lost (injected)");
    assert_eq!(run_frame(&thread, &events, 3), RenderEvent::Presented { frame_id: 3 });
}

#[test]
fn job_without_a_target_fails() {
    let (thread, events) = spawn_bare();
    assert_failed(run_frame(&thread, &events, 1), "no target");
    FaultyTarget::default().attach_to(&thread);
    assert_eq!(run_frame(&thread, &events, 2), RenderEvent::Presented { frame_id: 2 });
    let thread = detach_in_time(thread);
    assert_failed(run_frame(&thread, &events, 3), "no target");
}

#[test]
fn detach_returns_after_the_drop_on_the_render_thread() {
    let (thread, events) = spawn_bare();
    let probe = DropProbe::default();
    let dropped_on = Arc::clone(&probe.dropped_on);
    FaultyTarget { _probe: Some(probe), ..Default::default() }.attach_to(&thread);
    assert_eq!(run_frame(&thread, &events, 1), RenderEvent::Presented { frame_id: 1 });
    assert_eq!(*dropped_on.lock().unwrap(), None, "the target lives until detach");
    let caller = std::thread::current().id();
    thread.detach();
    let dropped_on = dropped_on.lock().unwrap().expect("dropped before detach returned");
    assert_ne!(dropped_on, caller, "dropped on the render thread");
}

#[test]
fn detach_returns_when_the_drop_panics() {
    let (thread, events) = spawn_bare();
    FaultyTarget::with_a_drop_that_panics().attach_to(&thread);
    assert_eq!(run_frame(&thread, &events, 1), RenderEvent::Presented { frame_id: 1 });
    let thread = detach_in_time(thread);
    assert_failed(run_frame(&thread, &events, 2), "drop panic (injected)");
    FaultyTarget::default().attach_to(&thread);
    assert_eq!(run_frame(&thread, &events, 3), RenderEvent::Presented { frame_id: 3 });
}

#[test]
fn attach_drops_a_target_that_panics_and_makes_the_next_one() {
    let (thread, events) = spawn_bare();
    FaultyTarget::with_a_drop_that_panics().attach_to(&thread);
    assert_eq!(run_frame(&thread, &events, 1), RenderEvent::Presented { frame_id: 1 });
    FaultyTarget::default().attach_to(&thread);
    assert_eq!(run_frame(&thread, &events, 2), RenderEvent::Presented { frame_id: 2 });
}

#[test]
fn pixels_of_an_old_target_do_not_reach_the_next_surface() {
    let (thread, events) = spawn_bare();
    let pixels = FramePixels { width: 1, height: 1, rgba: vec![1, 2, 3, 255] };
    FaultyTarget { pixels: Some(pixels), ..Default::default() }.attach_to(&thread);
    assert_eq!(run_frame(&thread, &events, 1), RenderEvent::Presented { frame_id: 1 });
    FaultyTarget::default().attach_to(&thread);
    assert_eq!(run_frame(&thread, &events, 2), RenderEvent::Presented { frame_id: 2 });
    assert!(thread.take_pixels().is_none(), "the pixels of frame 1 are gone");
}

#[test]
fn ten_jobs_give_ten_events_in_order() {
    let frames = [
        Frame::Good,
        Frame::Fails,
        Frame::Panics,
        Frame::Good,
        Frame::Fails,
        Frame::Fails,
        Frame::Good,
        Frame::Panics,
        Frame::Good,
        Frame::Good,
    ];
    let (thread, events) = spawn_bare();
    FaultyTarget { frames: frames.into(), ..Default::default() }.attach_to(&thread);
    for (frame_id, frame) in (1..).zip(frames) {
        let event = run_frame(&thread, &events, frame_id);
        match frame {
            Frame::Good => assert_eq!(event, RenderEvent::Presented { frame_id }),
            Frame::Fails => assert_failed(event, "surface lost (injected)"),
            Frame::Panics => assert_failed(event, "present panic (injected)"),
        }
    }
    drop(thread);
    assert_eq!(events.try_iter().count(), 0, "one event per job");
}
