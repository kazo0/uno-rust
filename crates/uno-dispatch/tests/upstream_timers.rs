//! The upstream tests of the timers and of the dispatcher queue, on the clock of the test: where
//! upstream sleeps, the test moves the clock of the queue on. Every span below is exact here; the
//! bounds in the assertions are those of upstream.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DispatcherTimer.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueueTimer.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueue.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DispatcherTimer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueueTimer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueue.cs

use std::ffi::c_void;

use uno_dispatch::{DispatcherQueue, HostCallbacks, TickFn};

/// Nanoseconds in a millisecond (the clock).
const MS: u64 = 1_000_000;
/// `TimeSpan` ticks in a millisecond (an interval).
const TICKS_PER_MS: i64 = 10_000;

extern "C" fn noop(_: *mut c_void) {}

fn new_queue() -> DispatcherQueue {
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    })
}

extern "C" fn call<F: Fn()>(ctx: *mut c_void) {
    unsafe { (*(ctx as *const F))() }
}

/// `f` as a handler. The caller keeps `f` alive for as long as the queue is pumped.
fn handler<F: Fn()>(f: &F) -> (TickFn, *mut c_void) {
    (call::<F>, f as *const F as *mut c_void)
}

fn now(queue: &DispatcherQueue) -> u64 {
    queue.now_ns().expect("the queue of this thread")
}

/// `WindowHelper.WaitFor`: pumps at each wake of the queue until `done`, for at most 30 s.
fn wait_for(queue: &DispatcherQueue, done: impl Fn() -> bool) {
    let limit = now(queue) + 30_000 * MS;
    while !done() {
        let due = queue.next_wake().expect("something still waits").max(now(queue));
        assert!(due <= limit, "waited too long");
        queue.pump(due).expect("pump");
    }
}

/// `Task.Delay`: pumps at each wake of the queue on the way.
fn delay(queue: &DispatcherQueue, ms: u64) {
    let end = now(queue) + ms * MS;
    while let Some(due) = queue.next_wake().filter(|due| *due <= end) {
        queue.pump(due.max(now(queue))).expect("pump");
    }
    queue.pump(end).expect("pump");
}

mod given_dispatcher_timer {
    use std::cell::Cell;

    use uno_dispatch::DispatcherTimer;

    use super::*;

    #[test]
    fn when_no_interval_set() {
        let queue = new_queue();
        let timer = DispatcherTimer::new();
        let ticks = Cell::new(0);
        let on_tick = || ticks.set(ticks.get() + 1);
        let (f, ctx) = handler(&on_tick);
        timer.add_tick(f, ctx);
        timer.start().unwrap();
        wait_for(&queue, || ticks.get() > 0);
        wait_for(&queue, || ticks.get() > 5);
        assert!(timer.is_enabled());
        timer.stop().unwrap();
    }

    #[test]
    fn when_sleep_in_tick() {
        let queue = new_queue();
        let timer = DispatcherTimer::new();
        timer.set_interval(200 * TICKS_PER_MS).unwrap();
        let (first_end, second) = (Cell::new(None), Cell::new(0));
        let on_tick = || {
            if first_end.get().is_some() {
                second.set(now(&queue));
                timer.stop().unwrap();
            }
            queue.advance(now(&queue) + 100 * MS).unwrap(); // Thread.Sleep(100)
            if first_end.get().is_none() {
                first_end.set(Some(now(&queue)));
            }
        };
        let (f, ctx) = handler(&on_tick);
        timer.add_tick(f, ctx);
        timer.start().unwrap();
        wait_for(&queue, || !timer.is_enabled());

        // The second tick is scheduled only after the first one ended.
        let elapsed = second.get() - first_end.get().expect("the first tick");
        assert!(elapsed >= 180 * MS, "{elapsed} ns after the end of the first tick");
    }

    #[test]
    fn when_change_interval_higher() {
        let queue = new_queue();
        let timer = DispatcherTimer::new();
        timer.set_interval(300 * TICKS_PER_MS).unwrap();
        let tick_at = Cell::new(0);
        let on_tick = || {
            tick_at.set(now(&queue));
            timer.stop().unwrap();
        };
        let (f, ctx) = handler(&on_tick);
        timer.add_tick(f, ctx);
        timer.start().unwrap();
        delay(&queue, 100);
        timer.set_interval(600 * TICKS_PER_MS).unwrap();
        let changed = now(&queue);

        wait_for(&queue, || !timer.is_enabled());
        // Upstream comes about 500 ms after the change. This port counts the new interval from the
        // change, so 600 ms (tracking/deviations/15-02-dispatcher-timer-interval.md).
        let elapsed = tick_at.get() - changed;
        assert!(elapsed >= 400 * MS, "{elapsed} ns after the change");
    }
}

mod given_dispatcher_queue_timer {
    use std::cell::{Cell, RefCell};

    use uno_dispatch::{DispatchError, DispatcherQueuePriority, DispatcherQueueTimer};

    use super::*;

    #[test]
    fn when_schedule_work_item() {
        let queue = new_queue();
        let timer = DispatcherQueueTimer::new();
        let ticked = Cell::new(false);
        let on_tick = || ticked.set(true);
        let (f, ctx) = handler(&on_tick);
        timer.set_interval(10 * TICKS_PER_MS).unwrap();
        timer.add_tick(f, ctx);
        timer.start().unwrap();
        assert!(timer.is_running());
        wait_for(&queue, || ticked.get());
        timer.stop().unwrap();
    }

    #[test]
    fn when_schedule_repeating_work_item() {
        let queue = new_queue();
        let timer = DispatcherQueueTimer::new();
        let count = Cell::new(0);
        let on_tick = || count.set(count.get() + 1);
        let (f, ctx) = handler(&on_tick);
        timer.set_interval(10 * TICKS_PER_MS).unwrap();
        timer.add_tick(f, ctx);
        timer.start().unwrap();
        assert!(timer.is_running());
        assert!(timer.is_repeating());
        wait_for(&queue, || count.get() >= 3);
        assert_eq!(count.get(), 3);
        timer.stop().unwrap();
    }

    #[test]
    fn when_schedule_non_repeating_work_item() {
        let queue = new_queue();
        let timer = DispatcherQueueTimer::new();
        let ran = RefCell::new(Vec::new());
        let on_tick = || ran.borrow_mut().push(timer.is_running());
        let (f, ctx) = handler(&on_tick);
        timer.set_is_repeating(false);
        timer.set_interval(10 * TICKS_PER_MS).unwrap();
        timer.add_tick(f, ctx);
        timer.start().unwrap();
        assert!(timer.is_running());
        assert!(!timer.is_repeating());
        wait_for(&queue, || !ran.borrow().is_empty());
        assert!(!timer.is_running());
        delay(&queue, 100);
        assert_eq!(*ran.borrow(), vec![false], "one tick, and the timer has stopped before it");
        assert_eq!(queue.next_wake(), None);
    }

    #[test]
    fn when_tick_then_running_on_dispatcher() {
        let queue = new_queue();
        let timer = DispatcherQueueTimer::new();
        let has_thread_access = Cell::new(false);
        let on_tick = || {
            has_thread_access
                .set(DispatcherQueue::get_for_current_thread().is_some_and(|q| q.has_thread_access()));
        };
        let (f, ctx) = handler(&on_tick);
        timer.set_interval(100 * TICKS_PER_MS).unwrap();
        timer.add_tick(f, ctx);
        timer.start().unwrap();
        delay(&queue, 1000);
        assert!(has_thread_access.get());
        timer.stop().unwrap();
    }

    /// Upstream calls the timer from the other thread. Here a timer stays on its thread (it is not
    /// `Send`), so the other thread posts the call, and the timer runs from the next pump on
    /// (tracking/deviations/15-02-timer-stays-on-its-thread.md).
    #[test]
    fn when_start_and_stop_from_background_thread() {
        let queue = new_queue();
        let timer = DispatcherQueueTimer::new();
        timer.set_interval(100 * TICKS_PER_MS).unwrap();
        let from_background = |(f, ctx): (TickFn, *mut c_void)| {
            let (handle, ctx) = (queue.handle(), ctx as usize);
            std::thread::spawn(move || {
                assert!(handle.try_enqueue(DispatcherQueuePriority::Normal, f, ctx as *mut c_void));
            })
            .join()
            .unwrap();
            queue.pump(now(&queue)).unwrap();
        };
        let (start, stop) = (|| timer.start().unwrap(), || timer.stop().unwrap());

        assert!(!timer.is_running());
        from_background(handler(&start));
        assert!(timer.is_running());
        from_background(handler(&stop));
        assert!(!timer.is_running());
    }

    #[test]
    fn when_set_negative_interval() {
        let timer = DispatcherQueueTimer::new();
        assert_eq!(timer.set_interval(-100 * TICKS_PER_MS), Err(DispatchError::NegativeInterval));
    }

    #[test]
    fn when_no_interval_set() {
        let queue = new_queue();
        let timer = DispatcherQueueTimer::new();
        let ticks = Cell::new(0);
        let on_tick = || ticks.set(ticks.get() + 1);
        let (f, ctx) = handler(&on_tick);
        timer.add_tick(f, ctx);
        timer.start().unwrap();
        wait_for(&queue, || ticks.get() > 0);
        wait_for(&queue, || ticks.get() > 5);
        assert!(timer.is_running());
        timer.stop().unwrap();
    }

    #[test]
    fn when_sleep_in_tick() {
        let queue = new_queue();
        let timer = DispatcherQueueTimer::new();
        timer.set_interval(200 * TICKS_PER_MS).unwrap();
        let (first_end, second) = (Cell::new(None), Cell::new(0));
        let on_tick = || {
            if first_end.get().is_some() {
                second.set(now(&queue));
                timer.stop().unwrap();
            }
            queue.advance(now(&queue) + 100 * MS).unwrap(); // Thread.Sleep(100)
            if first_end.get().is_none() {
                first_end.set(Some(now(&queue)));
            }
        };
        let (f, ctx) = handler(&on_tick);
        timer.add_tick(f, ctx);
        timer.start().unwrap();
        wait_for(&queue, || !timer.is_running());

        // The second tick is scheduled only after the first one ended.
        let elapsed = second.get() - first_end.get().expect("the first tick");
        assert!(elapsed >= 180 * MS, "{elapsed} ns after the end of the first tick");
    }

    #[test]
    fn when_change_interval_higher() {
        let queue = new_queue();
        let timer = DispatcherQueueTimer::new();
        timer.set_interval(300 * TICKS_PER_MS).unwrap();
        let ticks = RefCell::new(Vec::new());
        let on_tick = || {
            ticks.borrow_mut().push(now(&queue));
            if ticks.borrow().len() == 2 {
                timer.stop().unwrap();
            }
        };
        let (f, ctx) = handler(&on_tick);
        timer.add_tick(f, ctx);
        timer.start().unwrap();
        delay(&queue, 100);
        timer.set_interval(600 * TICKS_PER_MS).unwrap();
        let changed = now(&queue);
        wait_for(&queue, || !timer.is_running());

        // The change does not move the tick that is already scheduled; the one after it comes 600 ms
        // later.
        let ticks = ticks.borrow();
        let first = ticks[0] - changed;
        assert!(first <= 400 * MS, "{first} ns after the change");
        let second = ticks[1] - ticks[0];
        assert!(second >= 400 * MS, "{second} ns after the first tick");
    }
}

mod given_dispatcher_queue {
    use std::cell::Cell;

    use uno_dispatch::DispatcherQueuePriority;

    use super::*;

    #[test]
    fn when_get_for_current_thread_from_dispatcher() {
        let queue = new_queue();
        let found = Cell::new(false);
        let work = || found.set(DispatcherQueue::get_for_current_thread().is_some());
        let (f, ctx) = handler(&work);
        assert!(queue.try_enqueue(DispatcherQueuePriority::Normal, f, ctx));
        queue.pump(0).unwrap();
        assert!(found.get());
    }

    #[test]
    fn when_get_for_current_thread_from_background_thread() {
        let _queue = new_queue();
        std::thread::spawn(|| assert!(DispatcherQueue::get_for_current_thread().is_none()))
            .join()
            .unwrap();
    }
}
