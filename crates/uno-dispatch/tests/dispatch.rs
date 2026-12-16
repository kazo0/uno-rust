//! Behaviour tests for `uno-dispatch` (OBJM-08). No upstream unit tests exist for
//! DispatcherQueue/DispatcherTimer in Uno.UI.UnitTests, so these are written from the
//! upstream behaviour on a fake host clock (`pump(now_ns)`).

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, ThreadId};

use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_host::HostCallbacks;

extern "C" fn count_wake(ctx: *mut c_void) {
    unsafe { &*(ctx as *const AtomicUsize) }.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn noop(_: *mut c_void) {}

fn callbacks(wakes: &AtomicUsize) -> HostCallbacks {
    HostCallbacks { ctx: wakes as *const _ as *mut c_void, wake: count_wake, request_frame: noop }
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
