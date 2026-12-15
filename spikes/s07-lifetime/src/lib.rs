//! SPIKE-07: refcounted object header that breaks a cycle spanning the Rust
//! refcount and the .NET GC.
//!
//! Objects live in a UI-thread-local `SlotMap`; foreign code addresses them by
//! the 64-bit generational handle from `KeyData::as_ffi()`. The header carries
//! strong/weak counts, root flags and a foreign slot `(ud, release_fn)`. A
//! process-wide tracker hook tells the foreign side which of its objects are
//! not rooted natively, so it can downgrade its own strong reference.
//!
//! Threading: everything except `uno_post_release` must run on the UI thread
//! (the thread that created the objects). `uno_post_release` only pushes to a
//! `Mutex` queue, so the .NET finalizer thread may call it; the free happens
//! later in `uno_pump` on the UI thread.
//!
//! Rule: no `RefCell` borrow is held across a callout (`release_fn`, tracker
//! hook), so callouts may re-enter the API.

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use slotmap::{DefaultKey, Key, KeyData, SlotMap};

pub const OK: i32 = 0;
pub const STALE_HANDLE: i32 = 1;
pub const PANIC: i32 = 2;

pub const EXTERNALLY_ROOTED: u8 = 1;
pub const PEGGED: u8 = 2;
pub const IN_LIVE_TREE: u8 = 4;
const ROOTED_MASK: u8 = EXTERNALLY_ROOTED | PEGGED | IN_LIVE_TREE;

pub type ReleaseFn = extern "C" fn(ud: usize);
pub type TrackerHook = extern "C" fn(ud: usize, rooted: i32);

pub struct ObjHeader {
    pub strong: Cell<u32>,
    pub weak: Cell<u32>,
    pub flags: Cell<u8>,
    pub foreign: Cell<Option<(usize, ReleaseFn)>>,
}

thread_local! {
    static OBJECTS: RefCell<SlotMap<DefaultKey, ObjHeader>> = RefCell::new(SlotMap::new());
}

/// Fn pointer as usize, 0 = no hook.
static TRACKER_HOOK: AtomicUsize = AtomicUsize::new(0);
static RELEASE_QUEUE: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// Runs an export body; a panic becomes `PANIC` instead of unwinding into C.
pub fn guard(f: impl FnOnce() -> i32) -> i32 {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(PANIC)
}

fn key(h: u64) -> DefaultKey {
    KeyData::from_ffi(h).into()
}

/// Runs `f` on a live object (strong > 0); stale or dead handles give `STALE_HANDLE`.
fn with_live(h: u64, f: impl FnOnce(&ObjHeader) -> i32) -> i32 {
    OBJECTS.with_borrow(|m| match m.get(key(h)) {
        Some(o) if o.strong.get() > 0 => f(o),
        _ => STALE_HANDLE,
    })
}

fn remove_if_unused(h: u64) {
    OBJECTS.with_borrow_mut(|m| {
        if m.get(key(h)).is_some_and(|o| o.strong.get() == 0 && o.weak.get() == 0) {
            m.remove(key(h));
        }
    });
}

fn release(h: u64) -> i32 {
    let mut foreign = None;
    let st = with_live(h, |o| {
        o.strong.set(o.strong.get() - 1);
        if o.strong.get() == 0 {
            foreign = o.foreign.take();
            o.flags.set(0);
        }
        OK
    });
    if st == OK {
        // Object is dead: drop the slot unless a weak ref keeps the header.
        remove_if_unused(h);
        if let Some((ud, release_fn)) = foreign {
            release_fn(ud); // outside every borrow
        }
    }
    st
}

fn sweep() {
    let hook = TRACKER_HOOK.load(Ordering::Acquire);
    if hook == 0 {
        return;
    }
    // SAFETY: only `uno_set_tracker_hook` stores non-zero values, and it stores a TrackerHook.
    let hook: TrackerHook = unsafe { std::mem::transmute::<usize, TrackerHook>(hook) };
    let calls: Vec<(usize, i32)> = OBJECTS.with_borrow(|m| {
        m.values()
            .filter(|o| o.strong.get() > 0)
            .filter_map(|o| {
                let (ud, _) = o.foreign.get()?;
                Some((ud, (o.flags.get() & ROOTED_MASK != 0) as i32))
            })
            .collect()
    });
    for (ud, rooted) in calls {
        hook(ud, rooted);
    }
}

/// # Safety
/// `out_handle` must be valid for a `u64` write (null panics, returning `PANIC`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_obj_new(out_handle: *mut u64) -> i32 {
    guard(|| {
        assert!(!out_handle.is_null(), "uno_obj_new: null out_handle");
        let h = OBJECTS.with_borrow_mut(|m| {
            m.insert(ObjHeader {
                strong: Cell::new(1),
                weak: Cell::new(0),
                flags: Cell::new(0),
                foreign: Cell::new(None),
            })
        });
        // SAFETY: non-null checked above; validity is the caller's contract.
        unsafe { *out_handle = h.data().as_ffi() };
        OK
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn uno_obj_add_ref(h: u64) -> i32 {
    guard(|| {
        with_live(h, |o| {
            o.strong.set(o.strong.get().checked_add(1).expect("strong overflow"));
            OK
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn uno_obj_release(h: u64) -> i32 {
    guard(|| release(h))
}

/// Takes a weak reference; the same `u64` names it. Live objects only.
#[unsafe(no_mangle)]
pub extern "C" fn uno_obj_add_weak(h: u64) -> i32 {
    guard(|| {
        with_live(h, |o| {
            o.weak.set(o.weak.get().checked_add(1).expect("weak overflow"));
            OK
        })
    })
}

/// Weak to strong: `OK` and strong += 1 while the object lives, else `STALE_HANDLE`.
#[unsafe(no_mangle)]
pub extern "C" fn uno_obj_upgrade(h: u64) -> i32 {
    uno_obj_add_ref(h)
}

/// Drops a weak reference; works on a dead object whose header a weak ref keeps.
#[unsafe(no_mangle)]
pub extern "C" fn uno_obj_release_weak(h: u64) -> i32 {
    guard(|| {
        let st = OBJECTS.with_borrow(|m| match m.get(key(h)) {
            Some(o) if o.weak.get() > 0 => {
                o.weak.set(o.weak.get() - 1);
                OK
            }
            _ => STALE_HANDLE,
        });
        if st == OK {
            remove_if_unused(h);
        }
        st
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn uno_obj_set_foreign(h: u64, ud: usize, release_fn: Option<ReleaseFn>) -> i32 {
    guard(|| {
        with_live(h, |o| {
            o.foreign.set(release_fn.map(|f| (ud, f)));
            OK
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn uno_obj_set_flags(h: u64, flags: u8) -> i32 {
    guard(|| {
        with_live(h, |o| {
            o.flags.set(flags & ROOTED_MASK);
            OK
        })
    })
}

/// Process-wide; `None` unsets the hook.
#[unsafe(no_mangle)]
pub extern "C" fn uno_set_tracker_hook(hook: Option<TrackerHook>) -> i32 {
    guard(|| {
        TRACKER_HOOK.store(hook.map_or(0, |f| f as usize), Ordering::Release);
        OK
    })
}

/// Calls the hook for every live object with a foreign slot: `rooted = 0` when
/// none of EXTERNALLY_ROOTED / PEGGED / IN_LIVE_TREE is set, else `rooted = 1`.
#[unsafe(no_mangle)]
pub extern "C" fn uno_tracker_sweep() -> i32 {
    guard(|| {
        sweep();
        OK
    })
}

/// Thread-safe (finalizer thread). Only queues; `uno_pump` does the release.
/// Always `OK`: staleness is detected (and ignored) when the queue drains.
#[unsafe(no_mangle)]
pub extern "C" fn uno_post_release(h: u64) -> i32 {
    guard(|| {
        RELEASE_QUEUE.lock().unwrap_or_else(|e| e.into_inner()).push(h);
        OK
    })
}

/// UI thread: drains the release queue, then runs a tracker sweep.
#[unsafe(no_mangle)]
pub extern "C" fn uno_pump() -> i32 {
    guard(|| {
        let queued = std::mem::take(&mut *RELEASE_QUEUE.lock().unwrap_or_else(|e| e.into_inner()));
        for h in queued {
            release(h); // a stale entry is a no-op
        }
        sweep();
        OK
    })
}

/// Number of live (strong > 0) objects on this thread; -1 on panic.
#[unsafe(no_mangle)]
pub extern "C" fn uno_live_count() -> i64 {
    catch_unwind(|| OBJECTS.with_borrow(|m| m.values().filter(|o| o.strong.get() > 0).count() as i64))
        .unwrap_or(-1)
}
