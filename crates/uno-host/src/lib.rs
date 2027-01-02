//! Pump contract between the core and whatever owns the event loop (SPIKE-04).
//!
//! The core never owns a loop, never creates a thread and never reads a
//! clock: the host calls [`Dispatcher::pump`] with the current time, schedules
//! its next wake from [`Dispatcher::next_wake`], and gets woken through
//! [`HostCallbacks::wake`] when another thread posts work. Callbacks are
//! `extern "C"` fn pointers plus a context pointer, never boxed closures
//! (binary-size rules), so the same shape crosses the C ABI unchanged.
//!
//! Phase 5 adds the platform-neutral input vocabulary ([`input_event`]) and the append-only
//! host services table ([`services`], ABI-05). Phase 6 appends the APP-05 OS side-effect slots
//! to that same table (D-07): `clipboard_get`, `clipboard_set`, `launcher_launch_uri`,
//! `application_data_root`, `read_file` and `display_information`.

pub mod input_event;
pub mod services;

use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Callbacks the host registers once at [`Dispatcher::init`].
///
/// `wake` may be called from any thread; `request_frame` only from the
/// pumping thread. `ctx` must stay valid for the dispatcher's lifetime.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HostCallbacks {
    pub ctx: *mut c_void,
    pub wake: extern "C" fn(*mut c_void),
    pub request_frame: extern "C" fn(*mut c_void),
}

/// Posted work item. `ctx` is owned by the poster and must be safe to use on
/// the pumping thread; the dispatcher only carries it.
pub type WorkFn = extern "C" fn(*mut c_void);
/// Timer callback. `TimerCtx` exposes the pump time and a frame request.
pub type TimerFn = extern "C" fn(*mut c_void, &mut TimerCtx);

/// Ordering for posted work. Within one pump the lanes drain High, Normal,
/// Low, then Idle; work within a lane runs FIFO.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Priority {
    Idle = 0,
    Low = 1,
    Normal = 2,
    High = 3,
}

impl Priority {
    const DRAIN_ORDER: [Priority; 4] =
        [Priority::High, Priority::Normal, Priority::Low, Priority::Idle];

    fn lane(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PumpResult {
    /// A timer or posted item asked for a frame during this pump.
    pub needs_frame: bool,
    /// Same as [`Dispatcher::next_wake`] after the pump.
    pub next_wake_ns: Option<u64>,
}

/// Identifies a timer added with [`Dispatcher::add_timer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TimerId(u64);

/// One counter for the process, so that a timer of a dispatcher that is gone names no timer of the
/// next one.
static NEXT_TIMER_ID: AtomicU64 = AtomicU64::new(0);

/// Passed to timer callbacks.
pub struct TimerCtx {
    pub now_ns: u64,
    needs_frame: bool,
}

impl TimerCtx {
    pub fn request_frame(&mut self) {
        self.needs_frame = true;
    }
}

struct Work {
    f: WorkFn,
    ctx: usize, // *mut c_void stored as usize so the queue is Send
}

struct Lanes {
    lanes: [VecDeque<Work>; 4],
}

impl Default for Lanes {
    fn default() -> Lanes {
        Lanes { lanes: std::array::from_fn(|_| VecDeque::new()) }
    }
}

impl Lanes {
    fn is_empty(&self) -> bool {
        self.lanes.iter().all(VecDeque::is_empty)
    }

    fn drain_into(&mut self, out: &mut Vec<Work>) {
        for p in Priority::DRAIN_ORDER {
            out.extend(self.lanes[p.lane()].drain(..));
        }
    }

    fn clear(&mut self) {
        for lane in &mut self.lanes {
            lane.clear();
        }
    }
}

struct Shared {
    queue: Mutex<Lanes>,
    cb: HostCallbacks,
}

// SAFETY: `cb.ctx` is documented as callable from any thread for `wake`;
// work ctx pointers are only dereferenced by their fn on the pumping thread.
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

/// Thread-safe handle for posting work to the pumping thread.
#[derive(Clone)]
pub struct Poster(Arc<Shared>);

impl Poster {
    /// Enqueue `f(ctx)` at [`Priority::Normal`] to run on the next pump. Calls
    /// the host `wake` callback once per empty-to-non-empty transition.
    pub fn post(&self, f: WorkFn, ctx: *mut c_void) {
        self.post_with(Priority::Normal, f, ctx);
    }

    /// Enqueue `f(ctx)` in the lane for `priority` to run on the next pump.
    /// Calls the host `wake` callback once per empty-to-non-empty transition.
    pub fn post_with(&self, priority: Priority, f: WorkFn, ctx: *mut c_void) {
        let was_empty = {
            let mut q = self.0.queue.lock().unwrap_or_else(|e| e.into_inner());
            let was_empty = q.is_empty();
            q.lanes[priority.lane()].push_back(Work { f, ctx: ctx as usize });
            was_empty
        };
        if was_empty {
            (self.0.cb.wake)(self.0.cb.ctx);
        }
    }
}

struct Timer {
    id: TimerId,
    interval_ns: u64,
    due_ns: u64,
    f: TimerFn,
    ctx: *mut c_void,
}

struct DueTimer {
    f: TimerFn,
    ctx: *mut c_void,
}

/// Work and due timers collected by [`Dispatcher::take_due`].
///
/// [`Due::run`] takes no borrow of the [`Dispatcher`], so callbacks may post
/// work, add or remove timers re-entrantly through a shared handle.
#[derive(Default)]
pub struct Due {
    work: Vec<Work>,
    timers: Vec<DueTimer>,
    now_ns: u64,
}

impl Due {
    pub fn is_empty(&self) -> bool {
        self.work.is_empty() && self.timers.is_empty()
    }

    /// Run collected work, then due timers. Returns true if a timer asked for a frame.
    pub fn run(self) -> bool {
        for w in self.work {
            (w.f)(w.ctx as *mut c_void);
        }
        let mut tctx = TimerCtx { now_ns: self.now_ns, needs_frame: false };
        for t in self.timers {
            (t.f)(t.ctx, &mut tctx);
        }
        tctx.needs_frame
    }
}

/// Single-threaded core dispatcher. Lives on the thread that calls `pump`.
pub struct Dispatcher {
    shared: Arc<Shared>,
    timers: Vec<Timer>,
    now_ns: u64,
}

impl Dispatcher {
    /// Time starts at 0; the host's clock origin is its own business.
    pub fn init(cb: HostCallbacks) -> Dispatcher {
        Dispatcher {
            shared: Arc::new(Shared { queue: Mutex::new(Lanes::default()), cb }),
            timers: Vec::new(),
            now_ns: 0,
        }
    }

    pub fn poster(&self) -> Poster {
        Poster(self.shared.clone())
    }

    /// Repeating timer, first due `interval_ns` after [`Dispatcher::now_ns`]. A time past the end
    /// of the clock is `u64::MAX`: such a timer never fires.
    pub fn add_timer(&mut self, interval_ns: u64, f: TimerFn, ctx: *mut c_void) -> TimerId {
        let interval_ns = interval_ns.max(1);
        let id = TimerId(NEXT_TIMER_ID.fetch_add(1, Ordering::Relaxed));
        let due_ns = self.now_ns.saturating_add(interval_ns);
        self.timers.push(Timer { id, interval_ns, due_ns, f, ctx });
        id
    }

    /// Remove a timer. Returns true when the id was found.
    pub fn remove_timer(&mut self, id: TimerId) -> bool {
        let Some(pos) = self.timers.iter().position(|t| t.id == id) else {
            return false;
        };
        self.timers.remove(pos);
        true
    }

    /// The latest host time that [`Dispatcher::take_due`] or [`Dispatcher::advance`] was given; 0
    /// before the first. Lets core code measure elapsed host time without a clock (D-18).
    pub fn now_ns(&self) -> u64 {
        self.now_ns
    }

    /// Moves the time on to `now_ns` without running or collecting anything. An earlier time
    /// changes nothing.
    pub fn advance(&mut self, now_ns: u64) {
        self.now_ns = self.now_ns.max(now_ns);
    }

    /// Ask the host for a frame outside a pump.
    pub fn request_frame(&self) {
        (self.shared.cb.request_frame)(self.shared.cb.ctx);
    }

    /// Collect posted work (High, Normal, Low, Idle) and timers due at `now_ns`
    /// into an owned [`Due`] without running anything.
    pub fn take_due(&mut self, now_ns: u64) -> Due {
        self.advance(now_ns);
        let now = self.now_ns;
        let mut due = Due { now_ns: now, ..Due::default() };
        {
            let mut q = self.shared.queue.lock().unwrap_or_else(|e| e.into_inner());
            q.drain_into(&mut due.work);
        }
        for t in &mut self.timers {
            if t.due_ns <= now {
                due.timers.push(DueTimer { f: t.f, ctx: t.ctx });
                // One fire per pump; a late pump skips missed ticks rather than bursting.
                t.due_ns = t.due_ns.saturating_add(t.interval_ns);
                if t.due_ns <= now {
                    t.due_ns = now.saturating_add(t.interval_ns);
                }
            }
        }
        due
    }

    /// Run posted work, then due timers. Never blocks.
    pub fn pump(&mut self, now_ns: u64) -> PumpResult {
        let needs_frame = self.take_due(now_ns).run();
        PumpResult { needs_frame, next_wake_ns: self.next_wake() }
    }

    /// Absolute time of the next required pump: `Some(0)` when posted work is
    /// pending, the earliest timer due time, or `None` when idle.
    pub fn next_wake(&self) -> Option<u64> {
        if !self.shared.queue.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
            return Some(0);
        }
        self.timers.iter().map(|t| t.due_ns).min()
    }
}

impl Drop for Dispatcher {
    /// Dropping the dispatcher discards pending posted work without running it.
    fn drop(&mut self) {
        self.shared.queue.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    extern "C" fn count(ctx: *mut c_void) {
        unsafe { &*(ctx as *const AtomicUsize) }.fetch_add(1, Ordering::SeqCst);
    }
    extern "C" fn nop(_: *mut c_void) {}
    extern "C" fn tick(ctx: *mut c_void, t: &mut TimerCtx) {
        count(ctx);
        t.request_frame();
    }

    fn cb(wakes: &AtomicUsize) -> HostCallbacks {
        HostCallbacks { ctx: wakes as *const _ as *mut c_void, wake: count, request_frame: nop }
    }

    #[test]
    fn timer_fires_at_interval_not_before() {
        let wakes = AtomicUsize::new(0);
        let fired = AtomicUsize::new(0);
        let mut d = Dispatcher::init(cb(&wakes));
        d.add_timer(16_000_000, tick, &fired as *const _ as *mut c_void);
        assert!(!d.pump(15_999_999).needs_frame);
        assert_eq!(fired.load(Ordering::SeqCst), 0);
        let r = d.pump(16_000_000);
        assert_eq!(fired.load(Ordering::SeqCst), 1);
        assert!(r.needs_frame, "timer requested a frame");
        assert_eq!(r.next_wake_ns, Some(32_000_000));
    }

    #[test]
    fn next_wake_states() {
        let wakes = AtomicUsize::new(0);
        let fired = AtomicUsize::new(0);
        let mut d = Dispatcher::init(cb(&wakes));
        assert_eq!(d.next_wake(), None, "idle");
        d.add_timer(5, tick, &fired as *const _ as *mut c_void);
        assert_eq!(d.next_wake(), Some(5));
        d.poster().post(nop, std::ptr::null_mut());
        assert_eq!(d.next_wake(), Some(0), "posted work pending");
        d.pump(1);
        assert_eq!(d.next_wake(), Some(5));
    }

    #[test]
    fn post_from_other_thread_wakes_once_per_transition() {
        let wakes = AtomicUsize::new(0);
        let ran = AtomicUsize::new(0);
        let mut d = Dispatcher::init(cb(&wakes));
        let p = d.poster();
        let ran_addr = &ran as *const _ as usize;
        std::thread::spawn(move || {
            for _ in 0..3 {
                p.post(count, ran_addr as *mut c_void);
            }
        })
        .join()
        .unwrap();
        assert_eq!(wakes.load(Ordering::SeqCst), 1, "one wake for empty->non-empty");
        assert_eq!(ran.load(Ordering::SeqCst), 0, "work runs only in pump");
        d.pump(0);
        assert_eq!(ran.load(Ordering::SeqCst), 3);
        d.poster().post(count, &ran as *const _ as *mut c_void);
        assert_eq!(wakes.load(Ordering::SeqCst), 2, "queue drained, so next post wakes again");
    }

    #[test]
    fn pump_never_blocks_and_reports_no_frame_when_idle() {
        let wakes = AtomicUsize::new(0);
        let mut d = Dispatcher::init(cb(&wakes));
        let r = d.pump(1_000_000_000);
        assert_eq!(r, PumpResult { needs_frame: false, next_wake_ns: None });
    }

    #[test]
    fn late_pump_fires_once_and_reschedules_ahead() {
        let wakes = AtomicUsize::new(0);
        let fired = AtomicUsize::new(0);
        let mut d = Dispatcher::init(cb(&wakes));
        d.add_timer(10, tick, &fired as *const _ as *mut c_void);
        let r = d.pump(100);
        assert_eq!(fired.load(Ordering::SeqCst), 1);
        assert_eq!(r.next_wake_ns, Some(110));
    }

    #[test]
    fn the_longest_interval_never_fires() {
        let wakes = AtomicUsize::new(0);
        let fired = AtomicUsize::new(0);
        let mut d = Dispatcher::init(cb(&wakes));
        d.pump(1); // the sum with the clock overflows only above 0
        d.add_timer(u64::MAX, tick, &fired as *const _ as *mut c_void);
        assert_eq!(d.next_wake(), Some(u64::MAX));
        let r = d.pump(3_600_000_000_000);
        assert_eq!(fired.load(Ordering::SeqCst), 0);
        assert_eq!(r, PumpResult { needs_frame: false, next_wake_ns: Some(u64::MAX) });
    }

    #[test]
    fn a_repeating_timer_at_the_end_of_time_does_not_overflow() {
        let wakes = AtomicUsize::new(0);
        let fired = AtomicUsize::new(0);
        let mut d = Dispatcher::init(cb(&wakes));
        d.add_timer(10, tick, &fired as *const _ as *mut c_void);
        // The pump is late: the next time counts from the clock.
        assert_eq!(d.pump(u64::MAX - 1).next_wake_ns, Some(u64::MAX));
        assert_eq!(fired.load(Ordering::SeqCst), 1);
        // The pump is on time: the next time counts from the last one.
        assert_eq!(d.pump(u64::MAX).next_wake_ns, Some(u64::MAX));
        assert_eq!(fired.load(Ordering::SeqCst), 2);
    }
}
