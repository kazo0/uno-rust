//! Intrusive single-thread refcount with the ADR 0003 object header.
//!
//! Every object is one allocation, `RcBox<T> { header, value }`, whose first field is the
//! SPIKE-07 header (`strong`/`weak` counts, root flags and later the foreign slot). `Strong<T>`
//! and `Weak<T>` are thin pointers into that allocation; the value is dropped in place when the
//! last strong reference goes away, and the allocation itself is freed when the last weak
//! reference goes too (the same lifetime split as `std::rc`).
//!
//! Behaviour reference (not a line-by-line port): WinUI's lifetime components under
//! `src/dxaml/xcp/components/lifetime/` and `core/` — intrusive reference counting with an
//! explicit external-root/pin/live-tree flag set. No `//! Port of:` header: this module is a
//! design from ADR 0003 and SPIKE-07, not a port of a single upstream file.
//!
//! This is the only module in the crate that uses raw pointers and `unsafe`. Every block carries
//! a `// SAFETY:` comment, and the whole module is checked under Miri in CI.
//!
//! Release is iterative: when the last `Strong` drops, the object's owned children are drained
//! through [`Owner::drain_owned`] into a local worklist instead of recursing through `Drop`, so a
//! 10,000-deep tree frees without overflowing a small thread stack (Pitfall 6).

use std::cell::Cell;
use std::ffi::c_void;
use std::marker::PhantomData;
use std::mem::ManuallyDrop;
use std::ops::Deref;
use std::ptr::{self, NonNull};

use crate::foreign::{ForeignRef, ForeignSlot};

bitflags::bitflags! {
    /// Root state bits carried on every object header (SPIKE-07 protocol).
    ///
    /// While any of [`ObjFlags::EXTERNALLY_ROOTED`], [`ObjFlags::PEGGED`] (the roadmap's pin
    /// bit) or [`ObjFlags::IN_LIVE_TREE`] is set, the object is reported as rooted (`rooted = 1`)
    /// to the tracker hook.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ObjFlags: u8 {
        const EXTERNALLY_ROOTED = 1;
        const PEGGED = 2;
        const IN_LIVE_TREE = 4;
    }
}

const ROOTED_MASK: ObjFlags = ObjFlags::EXTERNALLY_ROOTED
    .union(ObjFlags::PEGGED)
    .union(ObjFlags::IN_LIVE_TREE);

/// Tracker hook called when an object with a foreign slot changes rooted state.
/// `rooted = 1` while any root flag is set, `0` once the last one clears (SPIKE-07 protocol).
pub type TrackerHookFn = extern "C" fn(ud: *mut c_void, rooted: i32);

thread_local! {
    static LIVE_OBJECTS: Cell<usize> = const { Cell::new(0) };
    static TRACKER_HOOK: Cell<Option<TrackerHookFn>> = const { Cell::new(None) };
}

/// Install (or clear) this thread's tracker hook. The core is single-threaded, so the hook is
/// thread-local rather than a process-wide static.
pub fn set_tracker_hook(hook: Option<TrackerHookFn>) {
    TRACKER_HOOK.with(|cell| cell.set(hook));
}

/// Number of live objects on this thread (strong count > 0).
///
/// Incremented on allocation and decremented when the value is dropped, so a dead object kept
/// alive only by a `Weak` header does not count.
pub fn live_objects() -> usize {
    LIVE_OBJECTS.with(Cell::get)
}

/// The object header stored at the start of every `RcBox<T>` allocation.
pub struct ObjHeader {
    strong: Cell<u32>,
    weak: Cell<u32>,
    flags: Cell<ObjFlags>,
    foreign: ForeignSlot,
    /// Set once the value has been dropped in place; lets `Weak::drop` free the allocation
    /// without racing a value drop that is still unwinding its fields (a self-weak handler).
    value_dropped: Cell<bool>,
}

impl ObjHeader {
    fn new() -> Self {
        Self {
            strong: Cell::new(1),
            weak: Cell::new(0),
            flags: Cell::new(ObjFlags::empty()),
            foreign: ForeignSlot::new(),
            value_dropped: Cell::new(false),
        }
    }

    /// Current root flags.
    pub fn flags(&self) -> ObjFlags {
        self.flags.get()
    }

    fn is_rooted(&self) -> bool {
        !(self.flags.get() & ROOTED_MASK).is_empty()
    }

    /// Set a root flag. Calls the tracker hook after the mutation when the rooted state changes
    /// and the object has a foreign slot.
    pub fn set_flag(&self, flag: ObjFlags) {
        let was_rooted = self.is_rooted();
        self.flags.set(self.flags.get() | flag);
        let is_rooted = self.is_rooted();
        if was_rooted != is_rooted {
            self.notify_tracker(is_rooted);
        }
    }

    /// Clear a root flag. Calls the tracker hook after the mutation when the last root flag
    /// clears and the object has a foreign slot.
    pub fn clear_flag(&self, flag: ObjFlags) {
        let was_rooted = self.is_rooted();
        self.flags.set(self.flags.get() & !flag);
        let is_rooted = self.is_rooted();
        if was_rooted != is_rooted {
            self.notify_tracker(is_rooted);
        }
    }

    /// Put a foreign value in the header's foreign slot.
    pub fn set_foreign_state(&self, foreign: ForeignRef) {
        self.foreign.set(foreign);
    }

    /// Take the foreign value out of the header's foreign slot.
    pub fn take_foreign_state(&self) -> Option<ForeignRef> {
        self.foreign.take()
    }

    fn notify_tracker(&self, rooted: bool) {
        let Some(ud) = self.foreign.ud() else {
            return;
        };
        let hook = TRACKER_HOOK.with(Cell::get);
        if let Some(hook) = hook {
            hook(ud, i32::from(rooted));
        }
    }
}

/// One heap allocation: header followed by the value, dropped in place at strong == 0.
struct RcBox<T> {
    header: ObjHeader,
    value: ManuallyDrop<T>,
}

/// Trait for values that own other strong references.
///
/// [`Owner::drain_owned`] runs only while the object is being freed (its last strong reference
/// has gone). It moves every strong child reference the object owns into `out` so the release
/// loop can free them iteratively; because it runs at that point it may take from `Cell` or
/// `UnsafeCell` fields.
pub trait Owner: Sized {
    /// Move every owned strong reference into `out`, leaving none behind in `self`.
    fn drain_owned(&self, out: &mut Vec<Strong<Self>>);
}

/// Intrusive strong reference to a heap-allocated `T`. Single-threaded: `!Send` and `!Sync`.
pub struct Strong<T: Owner> {
    ptr: NonNull<RcBox<T>>,
    // Raw-pointer marker pins the auto traits to !Send and !Sync (ADR 0003: UI thread only).
    _not_send_sync: PhantomData<*const ()>,
}

impl<T: Owner> Strong<T> {
    /// Allocate a new object with one strong reference.
    pub fn new(value: T) -> Self {
        let raw = Box::into_raw(Box::new(RcBox {
            header: ObjHeader::new(),
            value: ManuallyDrop::new(value),
        }));
        // SAFETY: `Box::into_raw` never returns null.
        let ptr = unsafe { NonNull::new_unchecked(raw) };
        LIVE_OBJECTS.with(|c| c.set(c.get() + 1));
        Self {
            ptr,
            _not_send_sync: PhantomData,
        }
    }

    /// True when both references point at the same allocation.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        self.ptr == other.ptr
    }

    /// The object's header (counts and root flags).
    pub fn header(&self) -> &ObjHeader {
        // SAFETY: a `Strong` keeps the allocation alive, so `self.ptr` is valid.
        unsafe { &self.ptr.as_ref().header }
    }

    /// Create a weak reference to this object.
    pub fn downgrade(&self) -> Weak<T> {
        let header = self.header();
        let prev = header.weak.get();
        header
            .weak
            .set(prev.checked_add(1).expect("weak count overflow"));
        Weak {
            ptr: self.ptr,
            _not_send_sync: PhantomData,
        }
    }
}

impl<T: Owner> Clone for Strong<T> {
    fn clone(&self) -> Self {
        let header = self.header();
        let prev = header.strong.get();
        header
            .strong
            .set(prev.checked_add(1).expect("strong count overflow"));
        Self {
            ptr: self.ptr,
            _not_send_sync: PhantomData,
        }
    }
}

impl<T: Owner> Deref for Strong<T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: a `Strong` keeps the value alive until its last strong reference drops.
        unsafe { &self.ptr.as_ref().value }
    }
}

impl<T: Owner> Drop for Strong<T> {
    fn drop(&mut self) {
        let header = self.header();
        let prev = header.strong.get();
        debug_assert!(prev > 0, "Strong dropped with strong count 0");
        let new = prev - 1;
        header.strong.set(new);
        if new == 0 {
            release_box(self.ptr);
        }
    }
}

/// Non-owning reference to an object. Upgrades to a `Strong` only while the object is alive.
/// Single-threaded: `!Send` and `!Sync`.
pub struct Weak<T: Owner> {
    ptr: NonNull<RcBox<T>>,
    _not_send_sync: PhantomData<*const ()>,
}

impl<T: Owner> Weak<T> {
    /// Creates a weak reference from a borrow of a live object.
    ///
    /// `value` must be the value of an object allocated by [`Strong::new`] (every object in the
    /// core is), since the owning `RcBox` pointer is recovered with `offset_of!`. Used by the
    /// diagnostics sink to keep a `Weak` target without holding a `Strong`.
    pub fn from_ref(value: &T) -> Self {
        let value_ptr = std::ptr::from_ref(value).cast::<u8>();
        let offset = std::mem::offset_of!(RcBox<T>, value);
        // SAFETY: `value` is borrowed from a live `RcBox<T>` allocated by `Strong::new`; its
        // address minus the `value` field offset is the `RcBox` allocation start.
        let box_ptr = value_ptr.wrapping_sub(offset).cast::<RcBox<T>>();
        let ptr = NonNull::new(box_ptr.cast_mut()).expect("object pointer is non-null");
        // SAFETY: the `RcBox` is alive for at least the borrow of `value`.
        let header = unsafe { &(*box_ptr).header };
        let prev = header.weak.get();
        header
            .weak
            .set(prev.checked_add(1).expect("weak count overflow"));
        Weak {
            ptr,
            _not_send_sync: PhantomData,
        }
    }

    fn header(&self) -> &ObjHeader {
        // SAFETY: a `Weak` keeps the allocation (header) alive until it drops.
        unsafe { &self.ptr.as_ref().header }
    }

    /// Upgrade to a strong reference, or `None` once the last `Strong` has gone.
    pub fn upgrade(&self) -> Option<Strong<T>> {
        let header = self.header();
        let prev = header.strong.get();
        if prev == 0 {
            return None;
        }
        header
            .strong
            .set(prev.checked_add(1).expect("strong count overflow"));
        Some(Strong {
            ptr: self.ptr,
            _not_send_sync: PhantomData,
        })
    }
}

impl<T: Owner> Clone for Weak<T> {
    fn clone(&self) -> Self {
        let header = self.header();
        let prev = header.weak.get();
        header
            .weak
            .set(prev.checked_add(1).expect("weak count overflow"));
        Self {
            ptr: self.ptr,
            _not_send_sync: PhantomData,
        }
    }
}

impl<T: Owner> Drop for Weak<T> {
    fn drop(&mut self) {
        let header = self.header();
        let prev = header.weak.get();
        debug_assert!(prev > 0, "Weak dropped with weak count 0");
        let new = prev - 1;
        header.weak.set(new);
        if new == 0 && header.strong.get() == 0 && header.value_dropped.get() {
            // SAFETY: strong == 0 with the value dropped and weak == 0 means no references to
            // the allocation remain; the value was already dropped in place.
            unsafe { drop(Box::from_raw(self.ptr.as_ptr())) };
        }
    }
}

/// Free every box in the release worklist without recursing through `Drop`.
///
/// `root`'s strong count has already reached 0; every other box pushed onto the worklist has had
/// its last strong reference moved out of its parent by `drain_owned`.
fn release_box<T: Owner>(root: NonNull<RcBox<T>>) {
    let mut worklist: Vec<NonNull<RcBox<T>>> = vec![root];
    let mut owned: Vec<Strong<T>> = Vec::new();
    while let Some(ptr) = worklist.pop() {
        // SAFETY: every pointer on the worklist is a live allocation whose strong count just
        // reached 0 and whose value has not been dropped yet.
        unsafe {
            let rc = ptr.as_ptr();
            let value_ptr = ptr::addr_of_mut!((*rc).value).cast::<T>();

            // Move owned children out before the value drops so no `Strong::drop` recurses.
            (*value_ptr).drain_owned(&mut owned);
            for child in owned.drain(..) {
                let child_ptr = child.ptr;
                std::mem::forget(child);
                let header = &(*child_ptr.as_ptr()).header;
                let prev = header.strong.get();
                debug_assert!(prev > 0, "owned child already had strong count 0");
                let new = prev - 1;
                header.strong.set(new);
                if new == 0 {
                    worklist.push(child_ptr);
                }
            }

            ptr::drop_in_place(value_ptr);
            (*rc).header.value_dropped.set(true);
            LIVE_OBJECTS.with(|c| c.set(c.get() - 1));

            let foreign = (*rc).header.foreign.take();
            if (*rc).header.weak.get() == 0 {
                drop(Box::from_raw(rc));
            }
            // Release outside every borrow; the callback may re-enter and create or drop
            // other objects. Nothing touches `rc` after this point.
            drop(foreign);
        }
    }
}
