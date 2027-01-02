//! Behaviour tests for `uno-dispatch` (OBJM-08). No upstream unit tests exist for
//! DispatcherQueue/DispatcherTimer in Uno.UI.UnitTests, so these are written from the
//! upstream behaviour on a fake host clock (`pump(now_ns)`).

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, ThreadId};

use uno_dispatch::{
    CoreDispatcherPriority, DispatchError, DispatcherQueue, DispatcherQueueHandle,
    DispatcherQueuePriority, DispatcherQueueTimer, DispatcherTimer, run_async,
};
use uno_host::HostCallbacks;

extern "C" fn count_wake(ctx: *mut c_void) {
    unsafe { &*(ctx as *const AtomicUsize) }.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn noop(_: *mut c_void) {}

fn callbacks(wakes: &AtomicUsize) -> HostCallbacks {
    HostCallbacks { ctx: wakes as *const _ as *mut c_void, wake: count_wake, request_frame: noop }
}

extern "C" fn bump(ctx: *mut c_void) {
    unsafe { &*(ctx as *const AtomicUsize) }.fetch_add(1, Ordering::SeqCst);
}

struct Recorder {
    events: Mutex<Vec<u32>>,
    threads: Mutex<Vec<ThreadId>>,
}

impl Recorder {
    fn new() -> Recorder {
        Recorder { events: Mutex::new(Vec::new()), threads: Mutex::new(Vec::new()) }
    }

    fn events(&self) -> Vec<u32> {
        self.events.lock().unwrap().clone()
    }
}

struct Tag {
    rec: *const Recorder,
    tag: u32,
}

extern "C" fn record(ctx: *mut c_void) {
    let tag = unsafe { &*(ctx as *const Tag) };
    let rec = unsafe { &*tag.rec };
    rec.events.lock().unwrap().push(tag.tag);
    rec.threads.lock().unwrap().push(thread::current().id());
}

/// Leaks the tag on purpose: the pointer is handed to an `extern "C"` handler and the
/// test process is short-lived, so the tag must outlive the test's stack frame.
fn tag(rec: &Recorder, t: u32, keep: &mut Vec<*mut Tag>) -> *mut c_void {
    let p = Box::into_raw(Box::new(Tag { rec: rec as *const _, tag: t }));
    keep.push(p);
    p as *mut c_void
}

// ---- Task 1: tracer ----

#[test]
fn cross_thread_try_enqueue_runs_only_in_pump_on_ui_thread() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let rec = Recorder::new();
    let mut keep = Vec::new();
    let ctx_addr = tag(&rec, 7, &mut keep) as usize;
    let q = queue.clone();
    thread::spawn(move || {
        assert!(q.try_enqueue(DispatcherQueuePriority::Normal, record, ctx_addr as *mut c_void));
    })
    .join()
    .unwrap();
    assert!(rec.events().is_empty(), "work runs only inside pump, never on the posting thread");
    assert_eq!(wakes.load(Ordering::SeqCst), 1, "one wake for empty->non-empty");
    queue.pump(0).unwrap();
    assert_eq!(rec.events(), vec![7]);
    assert_eq!(
        rec.threads.lock().unwrap().first().copied(),
        Some(thread::current().id()),
        "work ran on the pumping thread"
    );
    assert_eq!(wakes.load(Ordering::SeqCst), 1, "no extra wake once drained");
}

// ---- Task 2: priorities, RunAsync, re-entrancy, timers ----

#[test]
fn priorities_run_high_normal_low_fifo_within_priority() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let rec = Recorder::new();
    let mut keep = Vec::new();
    let mut enqueue = |p: DispatcherQueuePriority, t: u32| {
        let ctx = tag(&rec, t, &mut keep);
        assert!(queue.try_enqueue(p, record, ctx));
    };
    enqueue(DispatcherQueuePriority::Low, 1);
    enqueue(DispatcherQueuePriority::Normal, 2);
    enqueue(DispatcherQueuePriority::High, 3);
    enqueue(DispatcherQueuePriority::Normal, 4);
    enqueue(DispatcherQueuePriority::Low, 5);
    enqueue(DispatcherQueuePriority::High, 6);
    queue.pump(0).unwrap();
    assert_eq!(rec.events(), vec![3, 6, 2, 4, 1, 5]);
}

struct EnqueueOnRun {
    queue: *const DispatcherQueue,
    inner_ctx: usize,
    rec: *const Recorder,
    tag: u32,
}

extern "C" fn enqueue_on_run(ctx: *mut c_void) {
    let e = unsafe { &*(ctx as *const EnqueueOnRun) };
    let queue = unsafe { &*e.queue };
    let rec = unsafe { &*e.rec };
    rec.events.lock().unwrap().push(e.tag);
    assert!(queue.try_enqueue(
        DispatcherQueuePriority::Normal,
        record,
        e.inner_ctx as *mut c_void
    ));
}

#[test]
fn work_enqueued_during_pump_runs_in_next_pump() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let rec = Recorder::new();
    let mut keep = Vec::new();
    let inner_ctx = tag(&rec, 2, &mut keep) as usize;
    let outer = Box::leak(Box::new(EnqueueOnRun {
        queue: &queue,
        inner_ctx,
        rec: &rec,
        tag: 1,
    }));
    assert!(queue.try_enqueue(
        DispatcherQueuePriority::Normal,
        enqueue_on_run,
        outer as *const EnqueueOnRun as *mut c_void
    ));
    queue.pump(0).unwrap();
    assert_eq!(rec.events(), vec![1], "only the item present at pump start runs");
    queue.pump(0).unwrap();
    assert_eq!(rec.events(), vec![1, 2], "the item enqueued during pump runs next pump");
}

#[test]
fn run_async_runs_in_next_pump_and_idle_after_low() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let rec = Recorder::new();
    let mut keep = Vec::new();
    assert!(run_async(CoreDispatcherPriority::Idle, record, tag(&rec, 4, &mut keep)));
    assert!(run_async(CoreDispatcherPriority::Low, record, tag(&rec, 3, &mut keep)));
    assert!(run_async(CoreDispatcherPriority::Normal, record, tag(&rec, 2, &mut keep)));
    assert!(run_async(CoreDispatcherPriority::High, record, tag(&rec, 1, &mut keep)));
    assert!(rec.events().is_empty(), "run_async never runs synchronously");
    queue.pump(0).unwrap();
    assert_eq!(rec.events(), vec![1, 2, 3, 4]);
}

#[test]
fn timer_ticks_at_interval_not_before_and_late_pump_fires_once() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let timer = DispatcherTimer::new();
    let ticks = AtomicUsize::new(0);
    timer.set_interval(1_000_000).unwrap(); // 100 ms in 100-ns TimeSpan ticks
    timer.add_tick(bump, &ticks as *const _ as *mut c_void);
    timer.start().unwrap();
    assert!(timer.is_enabled());

    queue.pump(99_999_999).unwrap();
    assert_eq!(ticks.load(Ordering::SeqCst), 0, "not before the interval");
    queue.pump(100_000_000).unwrap();
    assert_eq!(ticks.load(Ordering::SeqCst), 1);
    queue.pump(200_000_000).unwrap();
    assert_eq!(ticks.load(Ordering::SeqCst), 2);
    queue.pump(350_000_000).unwrap();
    assert_eq!(ticks.load(Ordering::SeqCst), 3, "late pump fires once, no burst");
}

struct StopCtx {
    timer: *const DispatcherTimer,
    ticks: AtomicUsize,
}

extern "C" fn stop_self(ctx: *mut c_void) {
    let c = unsafe { &*(ctx as *const StopCtx) };
    c.ticks.fetch_add(1, Ordering::SeqCst);
    unsafe { &*c.timer }.stop().unwrap();
}

#[test]
fn stop_inside_tick_prevents_further_ticks_and_start_resumes_from_pump_time() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let timer = DispatcherTimer::new();
    timer.set_interval(1_000_000).unwrap(); // 100 ms
    let ctx = StopCtx { timer: &timer, ticks: AtomicUsize::new(0) };
    timer.add_tick(stop_self, &ctx as *const StopCtx as *mut c_void);
    timer.start().unwrap();

    queue.pump(100_000_000).unwrap();
    assert_eq!(ctx.ticks.load(Ordering::SeqCst), 1);
    assert!(!timer.is_enabled());
    queue.pump(200_000_000).unwrap();
    assert_eq!(ctx.ticks.load(Ordering::SeqCst), 1, "stopped timer does not tick again");

    timer.start().unwrap();
    assert!(timer.is_enabled());
    queue.pump(299_999_999).unwrap();
    assert_eq!(ctx.ticks.load(Ordering::SeqCst), 1, "counts from the pump time it restarted at");
    queue.pump(300_000_000).unwrap();
    assert_eq!(ctx.ticks.load(Ordering::SeqCst), 2);
}

#[test]
fn an_interval_set_while_running_counts_from_the_last_tick() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let timer = DispatcherTimer::new();
    let ticks = AtomicUsize::new(0);
    timer.set_interval(1_000_000).unwrap(); // 100 ms
    timer.add_tick(bump, &ticks as *const _ as *mut c_void);
    timer.start().unwrap();

    queue.pump(50_000_000).unwrap();
    assert_eq!(ticks.load(Ordering::SeqCst), 0);
    timer.set_interval(2_000_000).unwrap(); // 200 ms while running
    assert_eq!(timer.interval(), 2_000_000);
    queue.pump(199_999_999).unwrap();
    assert_eq!(ticks.load(Ordering::SeqCst), 0, "200 ms from the start, not from the change");
    // The tick after it comes a whole interval later, not the rest of one.
    assert_eq!(queue.pump(200_000_000).unwrap().next_wake_ns, Some(400_000_000));
    assert_eq!(ticks.load(Ordering::SeqCst), 1);

    // The new interval is over already: the next pump ticks, the setter does not.
    queue.pump(300_000_000).unwrap();
    timer.set_interval(500_000).unwrap(); // 50 ms
    assert_eq!(ticks.load(Ordering::SeqCst), 1);
    queue.pump(310_000_000).unwrap();
    assert_eq!(ticks.load(Ordering::SeqCst), 2);
    timer.set_interval(2_000_000).unwrap();

    assert_eq!(timer.set_interval(-1), Err(DispatchError::NegativeInterval));
    assert_eq!(timer.interval(), 2_000_000, "rejected interval leaves the value unchanged");
}

struct ReenterCtx {
    queue: *const DispatcherQueue,
    second: *const DispatcherTimer,
    work_ran: *const AtomicUsize,
}

extern "C" fn reenter(ctx: *mut c_void) {
    let c = unsafe { &*(ctx as *const ReenterCtx) };
    unsafe { &*c.second }.start().unwrap();
    let queue = unsafe { &*c.queue };
    assert!(queue.try_enqueue(
        DispatcherQueuePriority::Normal,
        bump,
        c.work_ran as *mut c_void
    ));
}

#[test]
fn tick_handler_can_start_a_second_timer_and_enqueue_work() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let first = DispatcherTimer::new();
    let second = DispatcherTimer::new();
    first.set_interval(1_000_000).unwrap(); // 100 ms
    second.set_interval(1_000_000).unwrap(); // 100 ms
    let second_ticks = AtomicUsize::new(0);
    second.add_tick(bump, &second_ticks as *const _ as *mut c_void);
    let work_ran = AtomicUsize::new(0);
    let ctx = ReenterCtx { queue: &queue, second: &second, work_ran: &work_ran };
    first.add_tick(reenter, &ctx as *const ReenterCtx as *mut c_void);
    first.start().unwrap();

    queue.pump(100_000_000).unwrap();
    assert_eq!(work_ran.load(Ordering::SeqCst), 0, "work enqueued during pump waits for next pump");
    assert_eq!(second_ticks.load(Ordering::SeqCst), 0, "second timer due 100 ms after it started");

    queue.pump(200_000_000).unwrap();
    assert_eq!(work_ran.load(Ordering::SeqCst), 1);
    assert_eq!(second_ticks.load(Ordering::SeqCst), 1);
}

#[test]
fn timer_start_without_queue_returns_error() {
    thread::spawn(|| {
        let timer = DispatcherTimer::new();
        assert_eq!(timer.start(), Err(DispatchError::WrongThread));
        assert_eq!(timer.stop(), Err(DispatchError::WrongThread));
        assert!(!timer.is_enabled());
    })
    .join()
    .unwrap();
}

// ---- Task 3: wrong-thread and teardown edges ----

#[test]
fn get_for_current_thread_and_has_thread_access() {
    assert!(DispatcherQueue::get_for_current_thread().is_none(), "fresh thread has no queue");
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    assert!(queue.has_thread_access());
    let same = DispatcherQueue::get_for_current_thread().expect("queue created on this thread");
    assert!(same.has_thread_access());
    drop(same);
    drop(queue);
    assert!(
        DispatcherQueue::get_for_current_thread().is_none(),
        "dropping the last queue clears the thread's queue"
    );
}

#[test]
fn wrong_thread_pump_returns_error_and_enqueue_still_works() {
    fn assert_send<T: Send>() {}
    assert_send::<DispatcherQueueHandle>();
    assert_send::<DispatcherQueue>();

    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let rec = Recorder::new();
    let mut keep = Vec::new();
    let ctx_addr = tag(&rec, 9, &mut keep) as usize;
    let q = queue.clone();
    let handle = queue.handle();
    thread::spawn(move || {
        assert!(!q.has_thread_access());
        assert_eq!(q.pump(0), Err(DispatchError::WrongThread));
        assert!(q.next_wake().is_none());
        assert!(!run_async(
            CoreDispatcherPriority::Normal,
            record,
            ctx_addr as *mut c_void
        ));
        assert!(handle.try_enqueue(
            DispatcherQueuePriority::Normal,
            record,
            ctx_addr as *mut c_void
        ));
    })
    .join()
    .unwrap();
    assert!(rec.events().is_empty(), "nothing ran on the wrong thread");
    queue.pump(0).unwrap();
    assert_eq!(rec.events(), vec![9]);
}

#[test]
fn shutdown_drops_pending_work_and_rejects_later_enqueue() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let rec = Recorder::new();
    let mut keep = Vec::new();
    let ctx_addr = tag(&rec, 1, &mut keep) as usize;
    let handle = queue.handle();
    let q = queue.clone();
    thread::spawn(move || {
        assert!(q.try_enqueue(
            DispatcherQueuePriority::Normal,
            record,
            ctx_addr as *mut c_void
        ));
    })
    .join()
    .unwrap();
    assert_eq!(wakes.load(Ordering::SeqCst), 1);

    drop(queue);
    assert!(rec.events().is_empty(), "pending work dropped without running");
    assert!(DispatcherQueue::get_for_current_thread().is_none());
    thread::spawn(move || {
        assert!(!handle.try_enqueue(
            DispatcherQueuePriority::Normal,
            record,
            ctx_addr as *mut c_void
        ));
    })
    .join()
    .unwrap();
    assert!(rec.events().is_empty());
    assert_eq!(wakes.load(Ordering::SeqCst), 1, "rejected enqueue does not wake the host");
}

#[test]
fn next_wake_reports_pending_work_timers_and_idle() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    assert_eq!(queue.next_wake(), None, "idle");
    let timer = DispatcherTimer::new();
    timer.set_interval(1_000_000).unwrap(); // 100 ms
    timer.start().unwrap();
    assert_eq!(queue.next_wake(), Some(100_000_000), "earliest timer due");
    let rec = Recorder::new();
    let mut keep = Vec::new();
    let ctx = tag(&rec, 1, &mut keep);
    assert!(queue.try_enqueue(DispatcherQueuePriority::Low, record, ctx));
    assert_eq!(queue.next_wake(), Some(0), "pending work");
    queue.pump(0).unwrap();
    assert_eq!(queue.next_wake(), Some(100_000_000));
    timer.stop().unwrap();
    assert_eq!(queue.next_wake(), None, "idle again");
}

// ---- Long intervals (CO-63) and two queues on one thread (CO-65) ----

const MS_NS: u64 = 1_000_000;
const SECOND_NS: u64 = 1_000 * MS_NS;
const HOUR_NS: u64 = 3_600 * SECOND_NS;

#[test]
fn the_longest_interval_never_fires() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    queue.pump(1).unwrap(); // the sum with the clock overflows only above 0
    let timer = DispatcherTimer::new();
    let ticks = AtomicUsize::new(0);
    timer.set_interval(i64::MAX).unwrap();
    timer.add_tick(bump, &ticks as *const _ as *mut c_void);
    timer.start().unwrap();
    assert_eq!(queue.next_wake(), Some(u64::MAX));
    let result = queue.pump(HOUR_NS).unwrap();
    assert_eq!(ticks.load(Ordering::SeqCst), 0);
    assert_eq!(result.next_wake_ns, Some(u64::MAX));
}

#[test]
fn an_old_queue_that_goes_last_takes_nothing_away() {
    let (old_wakes, wakes) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let old = DispatcherQueue::create_on_current_thread(callbacks(&old_wakes));
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    drop(old);

    let current = DispatcherQueue::get_for_current_thread().expect("the new queue stays");
    let ran = AtomicUsize::new(0);
    assert!(current.try_enqueue(
        DispatcherQueuePriority::Normal,
        bump,
        &ran as *const _ as *mut c_void
    ));
    assert_eq!(wakes.load(Ordering::SeqCst), 1, "the post wakes the host of the new queue");
    assert_eq!(old_wakes.load(Ordering::SeqCst), 0);
    queue.pump(0).expect("the new queue belongs to this thread");
    assert_eq!(ran.load(Ordering::SeqCst), 1);

    drop(current);
    drop(queue);
    assert!(DispatcherQueue::get_for_current_thread().is_none());
}

#[test]
fn an_old_timer_stops_no_new_one() {
    let wakes = AtomicUsize::new(0);
    let old_queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let old = DispatcherTimer::new();
    old.set_interval(1_000_000).unwrap(); // 100 ms
    old.start().unwrap();
    drop(old_queue);

    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let new = DispatcherTimer::new();
    let ticks = AtomicUsize::new(0);
    new.set_interval(1_000_000).unwrap(); // 100 ms
    new.add_tick(bump, &ticks as *const _ as *mut c_void);
    new.start().unwrap();
    old.stop().unwrap();
    queue.pump(100_000_000).unwrap();
    assert_eq!(ticks.load(Ordering::SeqCst), 1, "the timer of the new queue still runs");
}

#[test]
fn id_differs_between_queues() {
    let wakes = AtomicUsize::new(0);
    let old = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    assert_ne!(old.id(), queue.id());
    assert_eq!(queue.clone().id(), queue.id());
    let current = DispatcherQueue::get_for_current_thread().expect("queue of this thread");
    assert_eq!(current.id(), queue.id());
}

// ---- The clock before input ----

#[test]
fn advance_moves_the_clock_and_runs_nothing() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let rec = Recorder::new();
    let mut keep = Vec::new();
    let due = DispatcherTimer::new();
    due.set_interval(1_000_000).unwrap(); // 100 ms
    due.add_tick(record, tag(&rec, 2, &mut keep));
    due.start().unwrap();
    assert!(queue.try_enqueue(DispatcherQueuePriority::Low, record, tag(&rec, 1, &mut keep)));

    queue.advance(300_000_000).unwrap();
    assert_eq!(rec.events(), Vec::<u32>::new(), "advance runs no work and no timer");
    assert_eq!(queue.now_ns(), Some(300_000_000));
    assert_eq!(queue.next_wake(), Some(0), "the work still waits");
    queue.advance(200_000_000).unwrap();
    assert_eq!(queue.now_ns(), Some(300_000_000), "the clock does not go back");

    let later = DispatcherTimer::new();
    later.set_interval(1_000_000).unwrap(); // 100 ms
    later.add_tick(record, tag(&rec, 3, &mut keep));
    later.start().unwrap();
    queue.pump(300_000_000).unwrap();
    assert_eq!(rec.events(), vec![1, 2], "the next pump runs both, work before timers");
    due.stop().unwrap();
    queue.pump(399_999_999).unwrap();
    assert_eq!(rec.events(), vec![1, 2], "a new timer counts from the time of advance");
    queue.pump(400_000_000).unwrap();
    assert_eq!(rec.events(), vec![1, 2, 3]);
}

#[test]
fn advance_without_timers_changes_only_the_time() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    queue.advance(HOUR_NS).unwrap();
    assert_eq!(queue.now_ns(), Some(HOUR_NS));
    assert_eq!(queue.next_wake(), None);
    assert_eq!(wakes.load(Ordering::SeqCst), 0);
    let q = queue.clone();
    thread::spawn(move || assert_eq!(q.advance(2 * HOUR_NS), Err(DispatchError::WrongThread)))
        .join()
        .unwrap();
    assert_eq!(queue.now_ns(), Some(HOUR_NS));
}

// ---- The end of a tick ----

thread_local! {
    static DROPPED_IN_TICK: std::cell::RefCell<Option<DispatcherQueueTimer>> =
        const { std::cell::RefCell::new(None) };
}

extern "C" fn change_and_drop(_: *mut c_void) {
    let timer = DROPPED_IN_TICK.with(|slot| slot.borrow_mut().take()).expect("one tick");
    timer.set_interval(2_000_000).unwrap();
}

#[test]
fn a_timer_dropped_in_its_tick_leaves_no_wake() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let timer = DispatcherQueueTimer::new();
    timer.set_interval(1_000_000).unwrap(); // 100 ms
    timer.add_tick(change_and_drop, std::ptr::null_mut());
    timer.start().unwrap();
    DROPPED_IN_TICK.with(|slot| *slot.borrow_mut() = Some(timer));
    assert_eq!(queue.pump(100_000_000).unwrap().next_wake_ns, None);
}

struct IntervalCtx {
    timer: DispatcherQueueTimer,
    ticks: AtomicUsize,
}

extern "C" fn set_50_ms(ctx: *mut c_void) {
    let c = unsafe { &*(ctx as *const IntervalCtx) };
    c.ticks.fetch_add(1, Ordering::SeqCst);
    c.timer.set_interval(500_000).unwrap();
}

/// An animated image sets the time of its next picture in each tick, counted from that pump.
#[test]
fn an_interval_set_in_a_tick_counts_from_that_pump() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let ctx = IntervalCtx { timer: DispatcherQueueTimer::new(), ticks: AtomicUsize::new(0) };
    ctx.timer.set_interval(1_000_000).unwrap(); // 100 ms
    ctx.timer.add_tick(set_50_ms, &ctx as *const IntervalCtx as *mut c_void);
    ctx.timer.start().unwrap();
    // 7 ms late. The second time the value is the same as before.
    assert_eq!(queue.pump(107_000_000).unwrap().next_wake_ns, Some(157_000_000));
    assert_eq!(queue.pump(164_000_000).unwrap().next_wake_ns, Some(214_000_000));
    assert_eq!(ctx.ticks.load(Ordering::SeqCst), 2);
}

extern "C" fn start_again(ctx: *mut c_void) {
    let c = unsafe { &*(ctx as *const IntervalCtx) };
    c.ticks.fetch_add(1, Ordering::SeqCst);
    c.timer.start().unwrap();
}

/// Uno waits at least 1 ms, so a timer without an interval does not wake the host without end.
#[test]
fn a_timer_without_an_interval_waits_a_millisecond() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    queue.pump(SECOND_NS).unwrap();
    // Without an interval, with one of 100 ns, and one that starts itself again in each tick.
    for (interval, repeats, first) in [(0, true, MS_NS), (1, true, 100), (0, false, MS_NS), (1, false, 100)] {
        let ctx = IntervalCtx { timer: DispatcherQueueTimer::new(), ticks: AtomicUsize::new(0) };
        ctx.timer.set_interval(interval).unwrap();
        ctx.timer.set_is_repeating(repeats);
        let tick = if repeats { bump } else { start_again };
        let handler_ctx: *const c_void = if repeats { (&raw const ctx.ticks).cast() } else { (&raw const ctx).cast() };
        ctx.timer.add_tick(tick, handler_ctx.cast_mut());
        ctx.timer.start().unwrap();
        assert_eq!(ctx.timer.interval(), interval);
        let start = queue.now_ns().unwrap();
        assert_eq!(queue.next_wake(), Some(start + first));
        let mut last = start + first;
        for _ in 0..2_000 {
            let wake = queue.next_wake().unwrap();
            if wake > start + SECOND_NS {
                break;
            }
            assert!(wake == last || wake >= last + MS_NS, "two ticks within a millisecond");
            last = wake;
            queue.pump(wake).unwrap();
        }
        let ticks = ctx.ticks.load(Ordering::SeqCst);
        assert!((999..=1_000).contains(&ticks), "{ticks} ticks in a second");
        queue.pump(start + SECOND_NS).unwrap();
    }
    // Posted work is not held back.
    assert!(queue.try_enqueue(DispatcherQueuePriority::Normal, noop, std::ptr::null_mut()));
    assert_eq!(queue.next_wake(), Some(0));
}

/// The clock of the next queue can begin at 0 again. The time of the last tick says nothing there.
#[test]
fn a_timer_that_lives_on_waits_for_no_time_of_the_old_queue() {
    let wakes = AtomicUsize::new(0);
    let old = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let timer = DispatcherQueueTimer::new();
    timer.set_is_repeating(false);
    timer.set_interval(1_000_000).unwrap(); // 100 ms
    timer.start().unwrap();
    old.pump(HOUR_NS).unwrap();
    drop(old);
    let new = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    timer.start().unwrap();
    assert_eq!(new.next_wake(), Some(100 * MS_NS));
}

#[test]
fn a_running_timer_whose_new_interval_is_over_ticks_at_the_next_pump() {
    let wakes = AtomicUsize::new(0);
    let queue = DispatcherQueue::create_on_current_thread(callbacks(&wakes));
    let ticks = AtomicUsize::new(0);
    let timer = DispatcherTimer::new();
    timer.set_interval(50_000_000).unwrap(); // 5 s
    timer.add_tick(bump, &ticks as *const _ as *mut c_void);
    timer.start().unwrap();
    queue.pump(SECOND_NS).unwrap();
    timer.set_interval(0).unwrap();
    assert_eq!(queue.pump(SECOND_NS + 1).unwrap().next_wake_ns, Some(SECOND_NS + 1 + MS_NS));
    assert_eq!(ticks.load(Ordering::SeqCst), 1);
}
