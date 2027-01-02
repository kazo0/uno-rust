//! One winit event loop and one clock for all runs of a desktop process.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use winit::error::EventLoopError;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowAttributes};

use crate::DesktopPlatform;
use crate::render_thread::RenderEvent;

#[derive(Clone, Debug)]
pub enum HostEvent {
    Wake,
    Rendered(RenderEvent),
}

/// The event loop of the process, and the way to it from other threads.
pub(crate) type Loop = (&'static mut EventLoop<HostEvent>, &'static EventLoopProxy<HostEvent>);

/// When the clock of all runs began. It goes on from one run to the next, so that no time which
/// something keeps lies in the future.
static CLOCK: OnceLock<Instant> = OnceLock::new();

thread_local! {
    /// The loop between two runs; a run has it for itself.
    static LOOP: Cell<Option<Loop>> = const { Cell::new(None) };
}

// The callbacks are public. Look up the leaked proxy by address so an arbitrary
// callback context is never dereferenced.
static PROXY: OnceLock<&'static EventLoopProxy<HostEvent>> = OnceLock::new();

fn proxy(ctx: usize) -> Option<&'static EventLoopProxy<HostEvent>> {
    PROXY.get().copied().filter(|&proxy| std::ptr::from_ref(proxy) as usize == ctx)
}

pub extern "C" fn on_wake(ctx: *mut c_void) {
    if let Some(proxy) = proxy(ctx as usize) {
        let _ = proxy.send_event(HostEvent::Wake);
    }
}

pub fn notify_render(ctx: usize, event: RenderEvent) {
    if let Some(proxy) = proxy(ctx) {
        let _ = proxy.send_event(HostEvent::Rendered(event));
    }
}

/// The event loop: the one of the run before, or for the first run a new one. Leaked, because winit
/// makes one for a process and the render thread and the dispatcher keep a pointer to the proxy.
pub fn take_loop(platform: &DesktopPlatform) -> Result<Loop, String> {
    if let Some(kept) = LOOP.take() {
        return Ok(kept);
    }
    // winit allows only one build attempt per process. Claim it before invoking platform
    // code so a nested run or another thread cannot configure the builder a second time.
    static CLAIMED: AtomicBool = AtomicBool::new(false);
    const BUSY: &str = "event loop: a window runs only on the thread of the first run, and one at a time";
    if CLAIMED.swap(true, Ordering::Relaxed) {
        return Err(BUSY.to_string());
    }
    let mut builder = EventLoop::<HostEvent>::with_user_event();
    (platform.event_loop)(&mut builder);
    let event_loop = builder.build().map_err(|error| match error {
        EventLoopError::RecreationAttempt => BUSY.to_string(),
        error => format!("event loop: {error}"),
    })?;
    let proxy = *PROXY.get_or_init(|| Box::leak(Box::new(event_loop.create_proxy())));
    Ok((Box::leak(Box::new(event_loop)), proxy))
}

/// Return the loop to this thread after a run, including a failed app launch.
pub fn put_loop_back(kept: Loop) {
    LOOP.set(Some(kept));
}

pub fn open_window(
    platform: &DesktopPlatform,
    el: &ActiveEventLoop,
    attributes: WindowAttributes,
    app_id: &str,
) -> Result<Window, String> {
    let attrs = (platform.window_attributes)(attributes, app_id);
    el.create_window(attrs).map_err(|e| format!("create window: {e}"))
}

/// The first run starts the clock. Every run uses this origin for its deadlines.
pub fn clock_start() -> Instant {
    *CLOCK.get_or_init(Instant::now)
}

/// The host clock in nanoseconds, or zero before the first run.
pub fn now_ns() -> u64 {
    CLOCK.get().map_or(0, |start| since(*start))
}

/// The time on the host clock that began at `start`, in nanoseconds.
pub fn since(start: Instant) -> u64 {
    start.elapsed().as_nanos() as u64
}

pub fn control_flow(start: Instant, now: u64, next_wake_ns: Option<u64>) -> ControlFlow {
    match next_wake_ns {
        Some(due) if due <= now => ControlFlow::Poll,
        // A time that the clock does not have is no wake: only an event ends the wait.
        Some(due) => start.checked_add(Duration::from_nanos(due)).map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
        None => ControlFlow::Wait,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loop_waits_until_the_work_is_due() {
        let start = Instant::now();
        assert_eq!(control_flow(start, 5, None), ControlFlow::Wait);
        assert_eq!(control_flow(start, 5, Some(5)), ControlFlow::Poll);
        assert_eq!(control_flow(start, 5, Some(6)), ControlFlow::WaitUntil(start + Duration::from_nanos(6)));
        // No panic, also where the clock cannot count so far.
        assert_ne!(control_flow(start, 5, Some(u64::MAX)), ControlFlow::Poll);
    }
}
