//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DispatcherTimer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/timer.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/DispatcherTimer.g.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DispatcherTimer.cs
//!   uno@2644c82a6f src/Uno.UI.Dispatching/Dispatching/DispatcherQueueTimer.cs
//!   uno@2644c82a6f src/Uno.UI.Dispatching/Dispatching/DispatcherQueueTimer.others.cs
//! Implements: Microsoft.UI.Xaml.DispatcherTimer, Microsoft.UI.Dispatching.DispatcherQueueTimer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DispatcherTimer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueueTimer.cs
//!
//! `Interval` is a `TimeSpan` in 100-ns ticks. Ticks are driven by the host pump
//! clock (`pump(now_ns)`); nothing here reads a clock or creates a thread.
//!
//! WinUI's `DispatcherTimer_Partial.cpp` only has `get_IsEnabled`/`Start`/`Stop`;
//! `put_Interval` is generated (`DispatcherTimer.g.cpp`) and `ComputeStateImpl`
//! (`timer.cpp`) compares the interval against the last tick time, so changing the
//! interval while running takes effect against the running countdown, as in Uno's
//! `simulateDispatcherTimer` mode and here: the time since the last tick counts. A
//! `DispatcherQueueTimer` keeps the tick that is scheduled, as in Uno; the new interval begins
//! after it.
//!
//! The next interval counts from the end of the Tick handlers when the clock of the queue moved
//! in them (WinUI `CDispatcherTimer::WorkComplete`, Uno `RaiseTick`), else from the time the tick
//! was due (tracking/deviations/15-02-timer-keeps-its-beat.md).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use uno_host::{TimerCtx, TimerId};

use crate::dispatcher_queue::{DispatchError, DispatcherQueue};

/// Tick handler: `extern "C" fn(ctx)` (binary-size rule; no boxed closures).
pub type TickFn = extern "C" fn(*mut c_void);

/// Identifies a Tick handler registered with [`DispatcherTimer::add_tick`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventToken(u64);

/// 1 `TimeSpan` tick is 100 ns.
const NS_PER_TICK: u64 = 100;

static NEXT_TIMER_KEY: AtomicUsize = AtomicUsize::new(1);

thread_local! {
    static TIMERS: RefCell<HashMap<usize, Rc<RefCell<TimerState>>>> = RefCell::new(HashMap::new());
}

struct Handler {
    token: EventToken,
    f: TickFn,
    ctx: usize,
}

struct TimerState {
    interval_ticks: i64,
    running: bool,
    /// Uno `IsRepeating` is false: the timer stops before its tick.
    one_shot: bool,
    /// The interval changed after the tick was scheduled: schedule the next one with the new value.
    interval_changed: bool,
    /// WinUI `m_rLastTickTime`: the time of the start or of the last tick.
    last_tick_ns: u64,
    /// No tick is scheduled before this time: [`MIN_TICK_NS`] after the last one.
    earliest_ns: u64,
    host_timer: Option<TimerId>,
    handlers: Vec<Handler>,
    next_token: u64,
}

impl TimerState {
    fn interval_ns(&self) -> u64 {
        (self.interval_ticks as u64).saturating_mul(NS_PER_TICK)
    }
}

/// Host-timer trampoline. The key is carried as the `ctx` pointer value (a plain
/// integer cast, no dereference), so the timer state stays in safe thread-local storage.
extern "C" fn on_host_timer(ctx: *mut c_void, t: &mut TimerCtx) {
    let key = ctx as usize;
    let Some(state) = TIMERS.with(|r| r.borrow().get(&key).cloned()) else {
        return;
    };
    let (one_shot, handlers): (bool, Vec<(TickFn, usize)>) = {
        let mut s = state.borrow_mut();
        if !s.running {
            return;
        }
        s.last_tick_ns = t.now_ns;
        s.earliest_ns = t.now_ns.saturating_add(MIN_TICK_NS);
        (s.one_shot, s.handlers.iter().map(|h| (h.f, h.ctx)).collect())
    };
    if one_shot {
        let _ = stop(&state);
    }
    // Borrow released before calling out: a handler may stop/start the timer.
    for (f, ctx) in handlers {
        f(ctx as *mut c_void);
    }
    let (repeats, reschedule) = {
        let s = state.borrow();
        (s.running && !s.one_shot, s.interval_changed || s.interval_ns() < MIN_TICK_NS)
    };
    if repeats
        && let Some(queue) = DispatcherQueue::get_for_current_thread()
        && (reschedule || queue.now_ns() > Some(t.now_ns))
    {
        let _ = schedule(key, &state);
    }
}

/// The shortest time between two ticks of a timer, and the first wait of one with the interval 0;
/// without it such a timer wakes the host without end. Uno waits at least 1 ms and WinUI ticks once
/// for each frame. A short first wait stays: an animated image that is seen again has one.
const MIN_TICK_NS: u64 = 1_000_000;

/// (Re)starts the countdown at the time of the queue of this thread.
fn schedule(key: usize, state: &RefCell<TimerState>) -> Result<(), DispatchError> {
    let queue = DispatcherQueue::get_for_current_thread().ok_or(DispatchError::WrongThread)?;
    let delay_ns = {
        let s = state.borrow();
        let interval_ns = if s.interval_ticks == 0 { MIN_TICK_NS } else { s.interval_ns() };
        let rest = s.earliest_ns.saturating_sub(queue.now_ns().unwrap_or(0));
        // The last tick can be one of an earlier queue with another clock.
        interval_ns.max(rest.min(MIN_TICK_NS))
    };
    arm(&queue, key, state, delay_ns)?;
    let mut s = state.borrow_mut();
    s.last_tick_ns = queue.now_ns().unwrap_or(0);
    s.interval_changed = false;
    Ok(())
}

/// Puts the next tick of the timer `delay_ns` after the time of the queue.
fn arm(queue: &DispatcherQueue, key: usize, state: &RefCell<TimerState>, delay_ns: u64) -> Result<(), DispatchError> {
    let old = state.borrow_mut().host_timer.take();
    if let Some(id) = old {
        queue.remove_host_timer(id)?;
    }
    let id = queue.add_host_timer(delay_ns, on_host_timer, key as *mut c_void)?;
    let mut s = state.borrow_mut();
    s.running = true;
    s.host_timer = Some(id);
    Ok(())
}

fn stop(state: &RefCell<TimerState>) -> Result<(), DispatchError> {
    let queue = DispatcherQueue::get_for_current_thread().ok_or(DispatchError::WrongThread)?;
    let old = state.borrow_mut().host_timer.take();
    if let Some(id) = old {
        queue.remove_host_timer(id)?;
    }
    state.borrow_mut().running = false;
    Ok(())
}

/// `Microsoft.UI.Xaml.DispatcherTimer`: a timer integrated into the dispatcher queue.
pub struct DispatcherTimer {
    key: usize,
    state: Rc<RefCell<TimerState>>,
}

impl DispatcherTimer {
    pub fn new() -> DispatcherTimer {
        let key = NEXT_TIMER_KEY.fetch_add(1, Ordering::Relaxed);
        let state = Rc::new(RefCell::new(TimerState {
            interval_ticks: 0,
            running: false,
            one_shot: false,
            interval_changed: false,
            last_tick_ns: 0,
            earliest_ns: 0,
            host_timer: None,
            handlers: Vec::new(),
            next_token: 0,
        }));
        // What goes while the thread ends can ask for a timer after the table. No tick comes then.
        let _ = TIMERS.try_with(|r| r.borrow_mut().insert(key, state.clone()));
        DispatcherTimer { key, state }
    }

    /// Interval in 100-ns ticks (`TimeSpan`).
    pub fn interval(&self) -> i64 {
        self.state.borrow().interval_ticks
    }

    /// Set the interval in 100-ns ticks. Negative values are rejected (Uno throws
    /// `ArgumentException`). While running, the new interval counts from the last tick; when it is
    /// over already, the timer ticks at the next pump.
    pub fn set_interval(&self, ticks: i64) -> Result<(), DispatchError> {
        self.store_interval(ticks)?;
        if !self.is_enabled() {
            return Ok(());
        }
        let queue = DispatcherQueue::get_for_current_thread().ok_or(DispatchError::WrongThread)?;
        let rest = {
            let s = self.state.borrow();
            let elapsed = queue.now_ns().unwrap_or(0).saturating_sub(s.last_tick_ns);
            s.interval_ns().saturating_sub(elapsed)
        };
        // `interval_changed` stays set, so the tick after this rest schedules a whole interval.
        arm(&queue, self.key, &self.state, rest)
    }

    /// Sets the interval and leaves the scheduled tick where it is.
    fn store_interval(&self, ticks: i64) -> Result<(), DispatchError> {
        if ticks < 0 {
            return Err(DispatchError::NegativeInterval);
        }
        let mut s = self.state.borrow_mut();
        s.interval_ticks = ticks;
        s.interval_changed = true;
        Ok(())
    }

    /// Start the timer, or restart it if already running (Uno: "If the timer has
    /// already started, then it is restarted"). Returns an error when the current
    /// thread has no dispatcher queue.
    pub fn start(&self) -> Result<(), DispatchError> {
        schedule(self.key, &self.state)
    }

    /// Stop the timer. Returns an error when the current thread has no dispatcher queue.
    pub fn stop(&self) -> Result<(), DispatchError> {
        stop(&self.state)
    }

    /// True while the timer is running (`IsEnabled`).
    pub fn is_enabled(&self) -> bool {
        self.state.borrow().running
    }

    /// Register a Tick handler. Handlers run in registration order.
    pub fn add_tick(&self, f: TickFn, ctx: *mut c_void) -> EventToken {
        let mut s = self.state.borrow_mut();
        let token = EventToken(s.next_token);
        s.next_token += 1;
        s.handlers.push(Handler { token, f, ctx: ctx as usize });
        token
    }

    /// Remove a Tick handler. Returns true when the token was found.
    pub fn remove_tick(&self, token: EventToken) -> bool {
        let mut s = self.state.borrow_mut();
        let before = s.handlers.len();
        s.handlers.retain(|h| h.token != token);
        s.handlers.len() != before
    }
}

impl Default for DispatcherTimer {
    fn default() -> DispatcherTimer {
        DispatcherTimer::new()
    }
}

impl Drop for DispatcherTimer {
    fn drop(&mut self) {
        // A timer may be dropped from another thread-local's destructor at thread exit; the
        // registries may already be gone then.
        let _ = TIMERS.try_with(|r| r.borrow_mut().remove(&self.key));
        let old = {
            let mut s = self.state.borrow_mut();
            s.running = false; // a tick may be on the stack: it must not schedule the next one
            s.host_timer.take()
        };
        if let Some(id) = old
            && let Some(queue) = DispatcherQueue::get_for_current_thread()
        {
            let _ = queue.remove_host_timer(id);
        }
    }
}

/// `Microsoft.UI.Dispatching.DispatcherQueueTimer`: shares the [`DispatcherTimer`]
/// implementation (Uno's `DispatcherTimer` wraps `DispatcherQueueTimer`). It belongs to its thread;
/// another thread posts the call (tracking/deviations/15-02-timer-stays-on-its-thread.md).
pub struct DispatcherQueueTimer {
    inner: DispatcherTimer,
}

impl DispatcherQueueTimer {
    pub fn new() -> DispatcherQueueTimer {
        DispatcherQueueTimer { inner: DispatcherTimer::new() }
    }

    pub fn interval(&self) -> i64 {
        self.inner.interval()
    }

    /// Set the interval in 100-ns ticks. Negative values are rejected. While running, the tick
    /// that is scheduled stays where it is, and the new interval begins after it.
    pub fn set_interval(&self, ticks: i64) -> Result<(), DispatchError> {
        self.inner.store_interval(ticks)
    }

    /// True when the timer goes on after a tick (the default).
    pub fn is_repeating(&self) -> bool {
        !self.inner.state.borrow().one_shot
    }

    /// With `false` the timer ticks once and stops before its handlers run.
    pub fn set_is_repeating(&self, value: bool) {
        self.inner.state.borrow_mut().one_shot = !value;
    }

    pub fn is_running(&self) -> bool {
        self.inner.is_enabled()
    }

    pub fn start(&self) -> Result<(), DispatchError> {
        self.inner.start()
    }

    pub fn stop(&self) -> Result<(), DispatchError> {
        self.inner.stop()
    }

    pub fn add_tick(&self, f: TickFn, ctx: *mut c_void) -> EventToken {
        self.inner.add_tick(f, ctx)
    }

    pub fn remove_tick(&self, token: EventToken) -> bool {
        self.inner.remove_tick(token)
    }
}

impl Default for DispatcherQueueTimer {
    fn default() -> DispatcherQueueTimer {
        DispatcherQueueTimer::new()
    }
}
