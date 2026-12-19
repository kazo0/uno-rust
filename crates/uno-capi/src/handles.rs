//! Generational handle table for the C ABI (ABI-01, SPIKE-07 protocol).
//!
//! Handles are `u64` values from `slotmap`'s `KeyData::as_ffi()` (generation in the upper
//! bits, slot in the lower). Every handle comes from one process-wide slotmap that records
//! the owning UI thread, so no two live handles share a value and a removed key never
//! validates again. Each live handle owns one strong reference to a [`HandleObject`] — a
//! `DependencyObject` or a lean composition object (D-22); releasing the handle drops that
//! reference. Handles still live when their UI thread exits are leaked, not dropped (see
//! `HANDLES`). A call of the wrong kind on a handle returns `UNO_ERR_TYPE_MISMATCH`.
//!
//! The strong references live in that thread's table: the core is single-threaded per UI
//! thread (ADR 0003), so a handle used on any other thread resolves to
//! `UNO_ERR_STALE_HANDLE`, never another thread's object. `uno_post_release` is the one
//! cross-thread entry; it routes the handle to the owning UI thread's `uno_pump`.

use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::sync::Mutex;
use std::thread::ThreadId;

use slotmap::{DefaultKey, Key, KeyData, SlotMap, SparseSecondaryMap};
use uno_base::Strong;
use uno_composition::CompositionObject;
use uno_element::ContentRoot;
use uno_props::DependencyObject;

use crate::status::{UNO_ERR_STALE_HANDLE, UNO_ERR_TYPE_MISMATCH, fail};

/// What a handle owns: a `DependencyObject` from the object model, a lean composition
/// object (D-22), or a window's `ContentRoot` (ABI-05). One handle table serves all; a call
/// of the wrong kind is a type error.
#[derive(Clone)]
pub enum HandleObject {
    DependencyObject(Strong<DependencyObject>),
    Composition(Strong<CompositionObject>),
    Window(Rc<ContentRoot>),
}

/// One live handle: the strong reference owned by the handle table and the subscription
/// tokens registered through it.
pub struct HandleEntry {
    pub object: HandleObject,
    pub tokens: Vec<u64>,
}

/// Result of checking whether the caller is the thread that called `uno_init`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadState {
    /// The caller is the UI thread.
    Ok,
    /// `uno_init` has not been called on this thread.
    NotInitialized,
    /// The caller is not the thread that called `uno_init`.
    WrongThread,
}

thread_local! {
    /// Wrapped in `ManuallyDrop` so std registers no destructor: thread-local teardown drops
    /// no handle object (a window's `ContentRoot` drop would otherwise run after the
    /// thread-locals it touches were already destroyed, and a panic there aborts the process).
    ///
    /// ponytail: handles still held when their UI thread exits are leaked (their objects are
    /// never dropped); release them in a thread-exit hook if hosts churn UI threads.
    static HANDLES: ManuallyDrop<RefCell<SparseSecondaryMap<DefaultKey, HandleEntry>>> =
        ManuallyDrop::new(RefCell::new(SparseSecondaryMap::new()));
    static UI_THREAD: Cell<Option<ThreadId>> = const { Cell::new(None) };
}

/// Process-wide handle issuer: every key comes from this slotmap, which records the UI thread
/// that owns it. Filled on first insert; `None` means no handle has been issued.
///
/// `Mutex::new(None)` because slotmap 1.1.1 has no `const fn` `SlotMap` constructor.
///
/// ponytail: keys of objects still held when their thread exits stay in OWNERS (one ThreadId
/// each) for the process lifetime; reclaim them in a thread-exit hook if hosts churn UI threads.
static OWNERS: Mutex<Option<SlotMap<DefaultKey, ThreadId>>> = Mutex::new(None);
/// Posted releases tagged with the UI thread that owns the handle.
///
/// ponytail: entries for a thread that exits without pumping stay queued, bounded by what was
/// posted to it; drop them in a thread-exit hook if hosts churn UI threads.
static POST_RELEASE: Mutex<Vec<(ThreadId, u64)>> = Mutex::new(Vec::new());
/// Threads that have called `uno_init`, process-wide, so a thread that never did can tell
/// "not initialized" from "wrong thread" (its own thread-local id is empty in both cases).
static UI_THREADS: Mutex<Vec<ThreadId>> = Mutex::new(Vec::new());

/// Records the current thread as a UI thread.
pub fn bind_ui_thread() {
    let current = std::thread::current().id();
    UI_THREAD.with(|cell| cell.set(Some(current)));
    let mut threads = UI_THREADS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if !threads.contains(&current) {
        threads.push(current);
    }
}

/// Whether the caller is a UI thread recorded by `uno_init`.
pub fn check_ui_thread() -> ThreadState {
    let current = std::thread::current().id();
    if UI_THREAD.with(|cell| cell.get() == Some(current)) {
        return ThreadState::Ok;
    }
    let any_initialized = !UI_THREADS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .is_empty();
    if any_initialized {
        ThreadState::WrongThread
    } else {
        ThreadState::NotInitialized
    }
}

/// Validates a raw handle and converts it to a key.
///
/// `KeyData::from_ffi` normalizes the version bits with `| 1`, so handle `0` decodes to the
/// first key ever issued `(idx 0, version 1)` and an even-version handle aliases the next
/// live key. Canonical handles round-trip through `as_ffi` exactly; anything else (including
/// the ABI's null handle `0`) is rejected as stale.
fn key_of(handle: u64) -> Result<DefaultKey, i32> {
    let key: DefaultKey = KeyData::from_ffi(handle).into();
    if handle == 0 || key.data().as_ffi() != handle {
        return Err(fail(UNO_ERR_STALE_HANDLE, "stale or unknown handle"));
    }
    Ok(key)
}

/// Inserts a strong reference and returns its `u64` generational handle.
pub fn insert(object: HandleObject) -> u64 {
    let current = std::thread::current().id();
    let key = {
        let mut owners = OWNERS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        owners
            .get_or_insert_with(SlotMap::new)
            .insert(current)
    };
    HANDLES.with(|table| {
        table.borrow_mut().insert(
            key,
            HandleEntry {
                object,
                tokens: Vec::new(),
            },
        );
    });
    key.data().as_ffi()
}

/// Number of live handles owned by the calling thread.
pub fn live_count() -> usize {
    HANDLES.with(|table| table.borrow().len())
}

/// Looks up a live handle, cloning its strong reference, or returns `UNO_ERR_STALE_HANDLE`.
pub fn get(handle: u64) -> Result<HandleObject, i32> {
    let key = key_of(handle)?;
    HANDLES.with(|table| {
        table
            .borrow()
            .get(key)
            .map(|entry| entry.object.clone())
            .ok_or_else(|| fail(UNO_ERR_STALE_HANDLE, "stale or unknown handle"))
    })
}

/// Looks up a live handle that must own a `DependencyObject`; a composition handle is
/// `UNO_ERR_TYPE_MISMATCH` (T-03-17).
pub fn get_dependency_object(handle: u64) -> Result<Strong<DependencyObject>, i32> {
    match get(handle)? {
        HandleObject::DependencyObject(object) => Ok(object),
        HandleObject::Composition(_) | HandleObject::Window(_) => Err(fail(
            UNO_ERR_TYPE_MISMATCH,
            "handle is not a DependencyObject",
        )),
    }
}

/// Looks up a live handle that must own a composition object; a `DependencyObject` or window
/// handle is `UNO_ERR_TYPE_MISMATCH` (T-03-17).
pub fn get_composition(handle: u64) -> Result<Strong<CompositionObject>, i32> {
    match get(handle)? {
        HandleObject::Composition(object) => Ok(object),
        HandleObject::DependencyObject(_) | HandleObject::Window(_) => Err(fail(
            UNO_ERR_TYPE_MISMATCH,
            "handle is not a composition object",
        )),
    }
}

/// Looks up a live handle that must own a window's `ContentRoot`; any other handle kind is
/// `UNO_ERR_TYPE_MISMATCH` (ABI-05, T-05-18).
pub fn get_window(handle: u64) -> Result<Rc<ContentRoot>, i32> {
    match get(handle)? {
        HandleObject::Window(root) => Ok(root),
        HandleObject::DependencyObject(_) | HandleObject::Composition(_) => Err(fail(
            UNO_ERR_TYPE_MISMATCH,
            "handle is not a window",
        )),
    }
}

/// Removes a live handle, returning its entry so the caller can clean up outside the borrow.
pub fn remove(handle: u64) -> Result<HandleEntry, i32> {
    let key = key_of(handle)?;
    let entry = HANDLES
        .with(|table| table.borrow_mut().remove(key))
        .ok_or_else(|| fail(UNO_ERR_STALE_HANDLE, "stale or unknown handle"))?;
    let mut owners = OWNERS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(owners) = owners.as_mut() {
        owners.remove(key);
    }
    Ok(entry)
}

/// Records `token` as a subscription on `handle`.
pub fn push_token(handle: u64, token: u64) {
    let Ok(key) = key_of(handle) else {
        return;
    };
    HANDLES.with(|table| {
        if let Some(entry) = table.borrow_mut().get_mut(key) {
            entry.tokens.push(token);
        }
    });
}

/// Forgets `token` on `handle`.
pub fn remove_token(handle: u64, token: u64) {
    let Ok(key) = key_of(handle) else {
        return;
    };
    HANDLES.with(|table| {
        if let Some(entry) = table.borrow_mut().get_mut(key) {
            entry.tokens.retain(|candidate| *candidate != token);
        }
    });
}

/// Queues a handle for release on the UI thread that owns it. May be called from any thread.
///
/// An unknown or already-released handle is dropped: there is no owner to route it to.
pub fn post_release(handle: u64) {
    let Ok(key) = key_of(handle) else {
        return;
    };
    let owner = {
        let owners = OWNERS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        owners
            .as_ref()
            .and_then(|owners| owners.get(key))
            .copied()
    };
    if let Some(owner) = owner {
        POST_RELEASE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push((owner, handle));
    }
}

/// Takes every queued post-release handle owned by the calling thread, in posting order.
///
/// Entries owned by other UI threads stay queued for their own `uno_pump`.
pub fn drain_post_release() -> Vec<u64> {
    let current = std::thread::current().id();
    let mut queue = POST_RELEASE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut mine = Vec::new();
    queue.retain(|(owner, handle)| {
        if *owner == current {
            mine.push(*handle);
            false
        } else {
            true
        }
    });
    mine
}
