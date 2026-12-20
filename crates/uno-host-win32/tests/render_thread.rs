//! Render-thread contract tests: the snapshot is `Send`, replay happens off the UI thread,
//! resize is applied there, a replay panic is reported and one frame is in flight (D-06, APP-03).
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

fn spawn_render_thread(
    observed: Arc<Observed>,
    gate: Option<Arc<Gate>>,
) -> (RenderThread, mpsc::Receiver<RenderEvent>) {
    let (sender, receiver) = mpsc::channel();
    let sender = Box::leak(Box::new(sender));
    let ctx = sender as *const mpsc::Sender<RenderEvent> as usize;
    let thread = RenderThread::spawn(
        Box::new(move || {
            TestTarget::new(observed, gate).map(|target| Box::new(target) as Box<dyn RenderTarget>)
        }),
        notify,
        ctx,
        None,
    );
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
    root.children().insert_at_top(&sprite);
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
        snapshot,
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
            snapshot,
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
        snapshot: first,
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
        snapshot: second,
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
        snapshot: panicking,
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
        snapshot: good,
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
        snapshot: first,
    });
    gate.wait_until_entered();
    assert_eq!(
        thread.submit(RenderJob {
            frame_id: 2,
            background: uno_types::Color::default(),
            snapshot: second,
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
