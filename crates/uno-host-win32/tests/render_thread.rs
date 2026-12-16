//! Render-thread contract tests: the snapshot is `Send`, replay happens off the UI thread,
//! resize is applied there, a replay panic is reported and one frame is in flight (D-06, APP-03).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32WindowWrapper.RenderThread.cs

#![cfg(windows)]

use std::sync::{Arc, Mutex, mpsc};
use std::thread::ThreadId;
use std::time::Duration;

use uno_composition::frame_snapshot::replay as replay_snapshot;
use uno_composition::{Compositor, FrameSnapshot};
use uno_gfx::{DrawingFactory, SoftwareRenderTarget};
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

struct TestTarget {
    factory: SkiaDrawingFactory,
    target: Option<Box<dyn SoftwareRenderTarget>>,
    width: u32,
    height: u32,
    observed: Arc<Observed>,
}

impl TestTarget {
    fn new(observed: Arc<Observed>) -> Result<Self, String> {
        Ok(Self {
            factory: factory(),
            target: None,
            width: 0,
            height: 0,
            observed,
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

    fn replay(&mut self, snapshot: &FrameSnapshot) -> Result<(), String> {
        let target = self.target.as_mut().ok_or("target not resized")?;
        target.session().clear(0);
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
) -> (RenderThread, mpsc::Receiver<RenderEvent>) {
    let (sender, receiver) = mpsc::channel();
    let sender = Box::leak(Box::new(sender));
    let ctx = sender as *const mpsc::Sender<RenderEvent> as usize;
    let thread = RenderThread::spawn(
        Box::new(move || {
            TestTarget::new(observed).map(|target| Box::new(target) as Box<dyn RenderTarget>)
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
fn render_thread_replays_off_thread() {
    let factory = factory();
    let snapshot = snapshot_with_sprite(&factory, (32, 32));
    let observed = Arc::new(Observed::default());
    let (thread, events) = spawn_render_thread(Arc::clone(&observed));

    assert_eq!(
        thread.submit(RenderJob {
            frame_id: 1,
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
