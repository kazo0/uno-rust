//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DispatcherTimer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/timer.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/winrtgeneratedclasses/DispatcherTimer.g.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DispatcherTimer.cs
//!   uno@2644c82a6f src/Uno.UI.Dispatching/Dispatching/DispatcherQueueTimer.cs
//!   uno@2644c82a6f src/Uno.UI.Dispatching/Dispatching/DispatcherQueueTimer.others.cs
//! Implements: Microsoft.UI.Xaml.DispatcherTimer, Microsoft.UI.Dispatching.DispatcherQueueTimer
//!
//! `Interval` is a `TimeSpan` in 100-ns ticks. Ticks are driven by the host pump
//! clock (`pump(now_ns)`); nothing here reads a clock or creates a thread.
//!
//! WinUI's `DispatcherTimer_Partial.cpp` only has `get_IsEnabled`/`Start`/`Stop`;
//! `put_Interval` is generated (`DispatcherTimer.g.cpp`) and `ComputeStateImpl`
//! (`timer.cpp`) compares the interval against the last tick time, so changing the
//! interval while running takes effect against the running countdown. Uno's
//! `simulateDispatcherTimer` mode restarts the countdown when `Interval` changes while
//! running; this port restarts from the last pump time, matching the plan's contract.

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
    host_timer: Option<TimerId>,
    handlers: Vec<Handler>,
    next_token: u64,
}

/// Host-timer trampoline. The key is carried as the `ctx` pointer value (a plain
/// integer cast, no dereference), so the timer state stays in safe thread-local storage.
extern "C" fn on_host_timer(ctx: *mut c_void, _t: &mut TimerCtx) {
    let key = ctx as usize;
    let Some(state) = TIMERS.with(|r| r.borrow().get(&key).cloned()) else {
        return;
    };
    let handlers: Vec<(TickFn, usize)> = {
        let s = state.borrow();
        if !s.running {
            return;
        }
        s.handlers.iter().map(|h| (h.f, h.ctx)).collect()
    };
    // Borrow released before calling out: a handler may stop/start the timer.
    for (f, ctx) in handlers {
        f(ctx as *mut c_void);
    }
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
            host_timer: None,
            handlers: Vec::new(),
            next_token: 0,
        }));
        TIMERS.with(|r| r.borrow_mut().insert(key, state.clone()));
        DispatcherTimer { key, state }
    }

    /// Interval in 100-ns ticks (`TimeSpan`).
    pub fn interval(&self) -> i64 {
        self.state.borrow().interval_ticks
    }

    /// Set the interval in 100-ns ticks. Negative values are rejected (Uno throws
    /// `ArgumentException`). While running, the countdown restarts from the last pump time.
    pub fn set_interval(&self, ticks: i64) -> Result<(), DispatchError> {
        if ticks < 0 {
            return Err(DispatchError::NegativeInterval);
        }
        let running = {
            let mut s = self.state.borrow_mut();
            s.interval_ticks = ticks;
            s.running
        };
        if running {
            self.reschedule()?;
        }
        Ok(())
    }

    /// Start the timer, or restart it if already running (Uno: "If the timer has
    /// already started, then it is restarted"). Returns an error when the current
    /// thread has no dispatcher queue.
    pub fn start(&self) -> Result<(), DispatchError> {
        self.reschedule()
    }

    /// Stop the timer. Returns an error when the current thread has no dispatcher queue.
    pub fn stop(&self) -> Result<(), DispatchError> {
        let queue =
            DispatcherQueue::get_for_current_thread().ok_or(DispatchError::WrongThread)?;
        let old = self.state.borrow_mut().host_timer.take();
        if let Some(id) = old {
            queue.remove_host_timer(id)?;
        }
        self.state.borrow_mut().running = false;
        Ok(())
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

    fn reschedule(&self) -> Result<(), DispatchError> {
        let queue =
            DispatcherQueue::get_for_current_thread().ok_or(DispatchError::WrongThread)?;
        let ticks = self.state.borrow().interval_ticks;
        let interval_ns = (ticks as u64).saturating_mul(NS_PER_TICK).max(1);
        let old = self.state.borrow_mut().host_timer.take();
        if let Some(id) = old {
            queue.remove_host_timer(id)?;
        }
        let id = queue.add_host_timer(interval_ns, on_host_timer, self.key as *mut c_void)?;
        let mut s = self.state.borrow_mut();
        s.running = true;
        s.host_timer = Some(id);
        Ok(())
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
        let old = self.state.borrow_mut().host_timer.take();
        if let Some(id) = old
            && let Some(queue) = DispatcherQueue::get_for_current_thread()
        {
            let _ = queue.remove_host_timer(id);
        }
    }
}

/// `Microsoft.UI.Dispatching.DispatcherQueueTimer`: shares the [`DispatcherTimer`]
/// implementation (Uno's `DispatcherTimer` wraps `DispatcherQueueTimer`).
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

    pub fn set_interval(&self, ticks: i64) -> Result<(), DispatchError> {
        self.inner.set_interval(ticks)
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
