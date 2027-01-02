//! Host-owned render thread: owns the surface and replays committed snapshots off the UI
//! thread (D-06, APP-03).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Rendering/Win32WindowWrapper.RenderThread.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/CompositionTarget.RenderScheduling.cs

use std::any::Any;
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use uno_composition::FrameSnapshot;

#[cfg(test)]
mod tests;

/// Platform callbacks installed before the first target is created.
#[derive(Clone, Copy)]
pub struct RenderHooks {
    /// Returns true if the display has already paced this frame.
    pub vsync: fn() -> bool,
}

impl Default for RenderHooks {
    fn default() -> Self {
        Self { vsync: || false }
    }
}

thread_local! {
    static PACE: Cell<fn() -> bool> = const { Cell::new(|| false) };
}

fn set_pace(vsync: fn() -> bool) {
    PACE.set(vsync);
}

/// Called by each target's pacer on its render thread.
pub(crate) fn wait_for_vsync() -> bool {
    PACE.get()()
}

/// A replayed frame's pixels (RGBA8, unpremultiplied), handed to a host that presents on the UI
/// thread (softbuffer's surface is `!Send`, so the UI thread copies these into its buffer).
#[derive(Clone)]
pub struct FramePixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// One frame handed from the UI thread to the render thread.
pub struct RenderJob {
    pub frame_id: u64,
    /// The root visual background resolved by the UI thread.
    pub background: uno_types::Color,
    /// Shared, because the host keeps it for the next surface.
    pub snapshot: Arc<FrameSnapshot>,
}

/// Completion reported back to the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenderEvent {
    Presented { frame_id: u64 },
    /// The frame is presented, but its capture file is not written. The target is good.
    PresentedWithoutCapture { frame_id: u64, message: String },
    Failed { message: String },
}

/// Result of [`RenderThread::submit`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubmitOutcome {
    /// The job is the render thread's next frame.
    Submitted,
    /// A frame was already in flight; the job replaced any older waiting job (newest wins).
    Held,
}

/// The surface/context the render thread owns from [`RenderThread::attach`] to
/// [`RenderThread::detach`].
pub trait RenderTarget {
    /// Resizes the target for the snapshot's `size_px` before replay.
    fn resize(&mut self, width: u32, height: u32) -> Result<(), String>;
    /// Clears the target to the packed ARGB background and replays `snapshot`.
    fn replay(&mut self, snapshot: &FrameSnapshot, background: u32) -> Result<(), String>;
    /// Presents the replayed frame.
    fn present(&mut self) -> Result<(), String>;
    /// Runs after the frame's pixels are handed off, before the next job is taken (pacing).
    fn after_present(&mut self) {}
    /// What the graphics driver says about the context: 0 is good, also for a target that has no
    /// answer. Every other value is a loss of the surface.
    fn reset_status(&mut self) -> u32 {
        0
    }
    /// Encodes the last replayed frame as PNG (used by `--capture`).
    fn encode_png(&self) -> Result<Vec<u8>, String>;
    /// Pixels for a host that presents on the UI thread; `None` when the target presents itself.
    fn take_pixels(&mut self) -> Option<FramePixels> {
        None
    }
}

/// Host notifier called from the render thread; `fn`-pointer + ctx (no boxed closures).
pub type NotifyFn = fn(usize, RenderEvent);

/// Makes a target; it runs on the render thread, so GPU state is created and lives there only
/// (T-03-25).
pub type CreateTarget = Box<dyn FnOnce() -> Result<Box<dyn RenderTarget>, String> + Send>;

/// The host-owned render thread. It outlives its target: the host attaches a target, and after a
/// fault detaches it and attaches the next one. The UI thread commits snapshots and submits them; the render
/// thread waits on a condvar, replays and presents, and notifies the host of the outcome.
pub struct RenderThread {
    slot: Arc<(Mutex<Slot>, Condvar)>,
    pixels: Arc<Mutex<Option<FramePixels>>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

struct Slot {
    /// The next target, handed over by `attach`.
    attach: Option<CreateTarget>,
    /// Set by `detach`; the render thread clears it once the target is dropped.
    detaching: bool,
    pending: Option<RenderJob>,
    /// One-shot PNG capture of the next job taken (`--capture-before`).
    capture_next: Option<PathBuf>,
    in_flight: bool,
    stop: bool,
}

impl RenderThread {
    /// Starts the render thread without a target (see [`RenderThread::attach`]).
    pub fn spawn(notify: NotifyFn, notify_ctx: usize, capture_path: Option<PathBuf>) -> RenderThread {
        Self::spawn_with(notify, notify_ctx, capture_path, RenderHooks::default())
    }

    /// Starts a render thread with the platform's display wait.
    pub fn spawn_with(
        notify: NotifyFn,
        notify_ctx: usize,
        capture_path: Option<PathBuf>,
        hooks: RenderHooks,
    ) -> RenderThread {
        let slot = Arc::new((
            Mutex::new(Slot {
                attach: None,
                detaching: false,
                pending: None,
                capture_next: None,
                in_flight: false,
                stop: false,
            }),
            Condvar::new(),
        ));
        let pixels = Arc::new(Mutex::new(None));
        let thread_slot = Arc::clone(&slot);
        let thread_pixels = Arc::clone(&pixels);
        let handle = std::thread::Builder::new()
            .name("uno-render".to_string())
            .spawn(move || {
                set_pace(hooks.vsync);
                render_loop(
                    thread_slot,
                    thread_pixels,
                    notify,
                    notify_ctx,
                    capture_path,
                );
            })
            .expect("spawn the render thread");
        RenderThread {
            slot,
            pixels,
            handle: Some(handle),
        }
    }

    /// Hands the next target to the render thread, which drops the present one and then runs
    /// `create`. An error or a panic of `create` is not an event of its own: it is the `Failed` event of
    /// each job until the next `attach`.
    pub fn attach(&self, create: CreateTarget) {
        let (lock, condvar) = &*self.slot;
        lock.lock().unwrap_or_else(|e| e.into_inner()).attach = Some(create);
        condvar.notify_all();
    }

    /// Returns when the present target is dropped, on the render thread. A target that is not
    /// made yet is not made any more. Call it with no job in flight: it waits for a job that the
    /// thread has taken.
    pub fn detach(&self) {
        let (lock, condvar) = &*self.slot;
        let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
        slot.attach = None;
        slot.detaching = true;
        condvar.notify_all();
        while slot.detaching {
            slot = condvar.wait(slot).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Hands `job` to the render thread. Each job that the thread takes gives one event, also
    /// without a target. When a frame is already in flight the newest job is
    /// held (replacing any older waiting job) and rendered after the in-flight frame, matching
    /// Uno's re-enqueue flag; it is never silently dropped.
    pub fn submit(&self, job: RenderJob) -> SubmitOutcome {
        let (lock, condvar) = &*self.slot;
        let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
        if slot.in_flight || slot.pending.is_some() {
            slot.pending = Some(job);
            SubmitOutcome::Held
        } else {
            slot.pending = Some(job);
            condvar.notify_all();
            SubmitOutcome::Submitted
        }
    }

    /// Writes the frame of the next job taken from the slot as PNG to `path`, in addition to the
    /// spawn-time capture path.
    pub fn capture_next(&self, path: PathBuf) {
        let (lock, _) = &*self.slot;
        lock.lock().unwrap_or_else(|e| e.into_inner()).capture_next = Some(path);
    }

    /// Takes the pixels of the most recently replayed frame, when the target produced any.
    pub fn take_pixels(&self) -> Option<FramePixels> {
        self.pixels.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

impl Drop for RenderThread {
    fn drop(&mut self) {
        {
            let (lock, condvar) = &*self.slot;
            let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
            slot.stop = true;
            condvar.notify_all();
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

enum Work {
    Attach(CreateTarget),
    Detach,
    Job(RenderJob, Option<PathBuf>),
}

/// Waits for the next thing to do; `None` when the thread is to end. A change of the target comes
/// before the waiting job.
fn next_work(slot: &(Mutex<Slot>, Condvar)) -> Option<Work> {
    let (lock, condvar) = slot;
    let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if state.stop {
            return None;
        }
        if state.detaching {
            return Some(Work::Detach);
        }
        if let Some(create) = state.attach.take() {
            return Some(Work::Attach(create));
        }
        if let Some(job) = state.pending.take() {
            state.in_flight = true;
            return Some(Work::Job(job, state.capture_next.take()));
        }
        state = condvar.wait(state).unwrap_or_else(|e| e.into_inner());
    }
}

fn render_loop(
    slot: Arc<(Mutex<Slot>, Condvar)>,
    pixels: Arc<Mutex<Option<FramePixels>>>,
    notify: NotifyFn,
    notify_ctx: usize,
    capture_path: Option<PathBuf>,
) {
    let mut target: Target = no_target();
    while let Some(work) = next_work(&slot) {
        let (job, capture_once) = match work {
            Work::Attach(create) => {
                // The old target goes first: two of them cannot share one window.
                release(&mut target);
                *pixels.lock().unwrap_or_else(|e| e.into_inner()) = None;
                target = guarded(create);
                continue;
            }
            Work::Detach => {
                release(&mut target);
                let (lock, condvar) = &*slot;
                lock.lock().unwrap_or_else(|e| e.into_inner()).detaching = false;
                condvar.notify_all();
                continue;
            }
            Work::Job(job, capture_once) => (job, capture_once),
        };
        let outcome = match &mut target {
            Ok(target) => guarded(|| {
                run_job(
                    target.as_mut(),
                    &job,
                    [capture_once.as_deref(), capture_path.as_deref()],
                    &pixels,
                )
            }),
            Err(message) => Err(message.clone()),
        };
        let event = match outcome {
            Ok(None) => RenderEvent::Presented {
                frame_id: job.frame_id,
            },
            Ok(Some(message)) => RenderEvent::PresentedWithoutCapture {
                frame_id: job.frame_id,
                message,
            },
            Err(message) => RenderEvent::Failed { message },
        };
        {
            let (lock, _) = &*slot;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state.in_flight = false;
        }
        notify(notify_ctx, event);
    }
    release(&mut target);
}

/// The target, or why there is none: the message of each job until the next `attach`.
type Target = Result<Box<dyn RenderTarget>, String>;

fn no_target() -> Target {
    Err("the render thread has no target".to_string())
}

/// Drops the target. A panic in the drop is kept as the reason why there is none.
fn release(target: &mut Target) {
    let old = std::mem::replace(target, no_target());
    let dropped = guarded(|| {
        drop(old);
        Ok(())
    });
    if let Err(message) = dropped {
        *target = Err(message);
    }
}

/// T-03-24, T-12-01: code of a target (creation, frame, drop) runs in here, so a panic becomes a
/// message and nothing unwinds the thread.
fn guarded<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|payload| Err(panic_message(payload)))
}

/// `Err` is a fault of the target. `Ok(Some(_))`: the frame is presented, and why a capture is missing.
fn run_job(
    target: &mut dyn RenderTarget,
    job: &RenderJob,
    captures: [Option<&Path>; 2],
    pixels: &Mutex<Option<FramePixels>>,
) -> Result<Option<String>, String> {
    let (width, height) = job.snapshot.size_px;
    target.resize(width, height)?;
    ask_for_a_reset(target)?;
    let uno_types::Color { a, r, g, b } = job.background;
    target.replay(&job.snapshot, u32::from_be_bytes([a, r, g, b]))?;
    let mut capture_error = None;
    for path in captures.into_iter().flatten() {
        let written = target
            .encode_png()
            .map_err(|e| format!("encode {}: {e}", path.display()))
            .and_then(|png| std::fs::write(path, png).map_err(|e| format!("write {}: {e}", path.display())));
        capture_error = capture_error.or(written.err());
    }
    target.present()?;
    // A reset gives no error by itself: drawing and present can both have been good.
    ask_for_a_reset(target)?;
    if let Some(frame) = target.take_pixels() {
        *pixels.lock().unwrap_or_else(|e| e.into_inner()) = Some(frame);
    }
    target.after_present();
    Ok(capture_error)
}

/// D-05: a reset that the driver reports is a fault of the target like any other.
fn ask_for_a_reset(target: &mut dyn RenderTarget) -> Result<(), String> {
    match target.reset_status() {
        0 => Ok(()),
        status => Err(format!("the graphics driver reports a reset, status {status:#x}")),
    }
}

fn panic_message(payload: Box<dyn Any + Send>) -> String {
    let detail = payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".to_string());
    format!("render thread panicked: {detail}")
}
