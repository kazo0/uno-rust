//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Dispatching/Dispatching/DispatcherQueue.cs
//!   uno@2644c82a6f src/Uno.UI.Dispatching/Dispatching/DispatcherQueuePriority.cs
//!   uno@2644c82a6f src/Uno.UI.Dispatching/Native/NativeDispatcher.cs
//! Implements: Microsoft.UI.Dispatching.DispatcherQueue
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueue.cs
//!
//! WinUI has no DispatcherQueue source (RESEARCH OBJM-08), so Uno is the reference.
//! The queue is driven only by [`DispatcherQueue::pump`]; nothing here creates a
//! thread or reads a clock. Work posted from any thread lands in one of four priority
//! lanes and runs on the owning thread inside `pump`, High before Normal before Low
//! before Idle, FIFO within a lane.

use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::thread::{self, ThreadId};

use uno_host::{Dispatcher, HostCallbacks, Poster, Priority, PumpResult, TimerId, TimerFn, WorkFn};

thread_local! {
    // Thread end: as for the queue, work that waits is a function and its context and is not run.
    static CURRENT: RefCell<Option<ThreadState>> = const { RefCell::new(None) };
}

static NEXT_QUEUE_ID: AtomicU64 = AtomicU64::new(1);

struct ThreadState {
    id: u64,
    dispatcher: Dispatcher,
    weak: Weak<Inner>,
}

/// Priority of work posted with [`DispatcherQueue::try_enqueue`]
/// (Uno `DispatcherQueuePriority`: Low = -10, Normal = 0, High = 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i8)]
pub enum DispatcherQueuePriority {
    Low = -10,
    Normal = 0,
    High = 10,
}

impl From<DispatcherQueuePriority> for Priority {
    fn from(p: DispatcherQueuePriority) -> Priority {
        match p {
            DispatcherQueuePriority::Low => Priority::Low,
            DispatcherQueuePriority::Normal => Priority::Normal,
            DispatcherQueuePriority::High => Priority::High,
        }
    }
}

/// Priority of work posted with [`run_async`] (Uno `CoreDispatcherPriority`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreDispatcherPriority {
    Idle,
    Low,
    Normal,
    High,
}

impl From<CoreDispatcherPriority> for Priority {
    fn from(p: CoreDispatcherPriority) -> Priority {
        match p {
            CoreDispatcherPriority::Idle => Priority::Idle,
            CoreDispatcherPriority::Low => Priority::Low,
            CoreDispatcherPriority::Normal => Priority::Normal,
            CoreDispatcherPriority::High => Priority::High,
        }
    }
}

/// Error returned by UI-thread-only APIs called without the thread's queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchError {
    /// The caller is not the thread that owns the dispatcher queue.
    WrongThread,
    /// A negative timer interval was supplied.
    NegativeInterval,
}

struct Inner {
    id: u64,
    thread: ThreadId,
    alive: Arc<AtomicBool>,
    poster: Poster,
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::SeqCst);
        if thread::current().id() == self.thread {
            // The queue may be dropped during thread-local destruction (for example when the
            // C ABI's thread-local handle to it is torn down), after `CURRENT` is gone. A newer
            // queue may have replaced this one: the thread keeps that.
            let _ = CURRENT.try_with(|c| {
                let mut current = c.borrow_mut();
                if current.as_ref().is_some_and(|state| state.id == self.id) {
                    *current = None;
                }
            });
        }
    }
}

/// Cheap clonable handle over the dispatcher queue created on this thread.
#[derive(Clone)]
pub struct DispatcherQueue {
    inner: Arc<Inner>,
}

/// `Send` handle for posting work from another thread.
#[derive(Clone)]
pub struct DispatcherQueueHandle {
    poster: Poster,
    alive: Arc<AtomicBool>,
}

fn post(
    poster: &Poster,
    alive: &AtomicBool,
    priority: Priority,
    f: WorkFn,
    ctx: *mut c_void,
) -> bool {
    if !alive.load(Ordering::SeqCst) {
        return false;
    }
    poster.post_with(priority, f, ctx);
    true
}

impl DispatcherQueue {
    /// Create the dispatcher queue for the current thread. Replaces any queue
    /// previously created on this thread.
    pub fn create_on_current_thread(cb: HostCallbacks) -> DispatcherQueue {
        let id = NEXT_QUEUE_ID.fetch_add(1, Ordering::Relaxed);
        let dispatcher = Dispatcher::init(cb);
        let poster = dispatcher.poster();
        let alive = Arc::new(AtomicBool::new(true));
        let inner = Arc::new(Inner { id, thread: thread::current().id(), alive, poster });
        CURRENT.with(|c| {
            *c.borrow_mut() =
                Some(ThreadState { id, dispatcher, weak: Arc::downgrade(&inner) });
        });
        DispatcherQueue { inner }
    }

    /// The queue created on the current thread, or `None` when there is none (or when the
    /// thread-local is already being destroyed at thread exit).
    pub fn get_for_current_thread() -> Option<DispatcherQueue> {
        CURRENT
            .try_with(|c| {
                let b = c.borrow();
                let state = b.as_ref()?;
                Some(DispatcherQueue { inner: state.weak.upgrade()? })
            })
            .ok()
            .flatten()
    }

    /// A number that no other queue of the process has, also after this queue is gone.
    pub fn id(&self) -> u64 {
        self.inner.id
    }

    /// True only on the thread that created the queue.
    pub fn has_thread_access(&self) -> bool {
        self.inner.thread == thread::current().id()
    }

    /// Enqueue `f(ctx)` at `priority`. May be called from any thread; the work runs
    /// only inside [`pump`](Self::pump). Returns false after shutdown.
    pub fn try_enqueue(
        &self,
        priority: DispatcherQueuePriority,
        f: WorkFn,
        ctx: *mut c_void,
    ) -> bool {
        post(&self.inner.poster, &self.inner.alive, priority.into(), f, ctx)
    }

    /// `Send` handle for posting from another thread.
    pub fn handle(&self) -> DispatcherQueueHandle {
        DispatcherQueueHandle {
            poster: self.inner.poster.clone(),
            alive: self.inner.alive.clone(),
        }
    }

    /// Run posted work (High, Normal, Low, Idle) and due timers at `now_ns`.
    /// UI-thread only. The dispatcher borrow is released before any callback runs,
    /// so a callback may post work or start/stop timers re-entrantly.
    pub fn pump(&self, now_ns: u64) -> Result<PumpResult, DispatchError> {
        let due = self.with_dispatcher(|d| d.take_due(now_ns))?;
        let needs_frame = due.run();
        let next_wake_ns = self.with_dispatcher(|d| d.next_wake())?;
        Ok(PumpResult { needs_frame, next_wake_ns })
    }

    /// Absolute time of the next required pump: `Some(0)` when posted work is
    /// pending, the earliest timer due time, or `None` when idle or on another thread.
    pub fn next_wake(&self) -> Option<u64> {
        self.with_dispatcher(|d| d.next_wake()).ok().flatten()
    }

    /// The latest host time passed to [`DispatcherQueue::pump`] or [`DispatcherQueue::advance`]
    /// (0 before the first), or `None` on another thread. Core code reads elapsed host time here,
    /// never a clock (D-18).
    pub fn now_ns(&self) -> Option<u64> {
        self.with_dispatcher(|d| d.now_ns()).ok()
    }

    /// Moves the time of the queue on to `now_ns` without running anything, so that a timer that
    /// starts now does not count from a pump long ago. An earlier time changes nothing. UI-thread
    /// only.
    pub fn advance(&self, now_ns: u64) -> Result<(), DispatchError> {
        self.with_dispatcher(|d| d.advance(now_ns))
    }

    fn with_dispatcher<R>(
        &self,
        f: impl FnOnce(&mut Dispatcher) -> R,
    ) -> Result<R, DispatchError> {
        CURRENT.with(|c| {
            let mut b = c.borrow_mut();
            let state = b.as_mut().ok_or(DispatchError::WrongThread)?;
            if state.id != self.inner.id {
                return Err(DispatchError::WrongThread);
            }
            Ok(f(&mut state.dispatcher))
        })
    }

    pub(crate) fn add_host_timer(
        &self,
        interval_ns: u64,
        f: TimerFn,
        ctx: *mut c_void,
    ) -> Result<TimerId, DispatchError> {
        self.with_dispatcher(|d| d.add_timer(interval_ns, f, ctx))
    }

    pub(crate) fn remove_host_timer(&self, id: TimerId) -> Result<bool, DispatchError> {
        self.with_dispatcher(|d| d.remove_timer(id))
    }
}

impl DispatcherQueueHandle {
    /// Enqueue `f(ctx)` at `priority` from any thread. Returns false after shutdown.
    pub fn try_enqueue(
        &self,
        priority: DispatcherQueuePriority,
        f: WorkFn,
        ctx: *mut c_void,
    ) -> bool {
        post(&self.poster, &self.alive, priority.into(), f, ctx)
    }
}

/// Uno `CoreDispatcher.RunAsync(priority, handler)`: enqueue `f(ctx)` on the current
/// thread's queue to run in the next pump. Returns false when there is no queue on
/// this thread. Idle work drains after Low in the same pump.
pub fn run_async(priority: CoreDispatcherPriority, f: WorkFn, ctx: *mut c_void) -> bool {
    let Some(queue) = DispatcherQueue::get_for_current_thread() else {
        return false;
    };
    // Idle is a lane of its own (Uno's NativeDispatcher queue 3): it drains after
    // Low in the same pump, so it maps straight onto Priority::Idle.
    post(&queue.inner.poster, &queue.inner.alive, priority.into(), f, ctx)
}
