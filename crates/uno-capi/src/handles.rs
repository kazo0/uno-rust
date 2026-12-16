//! Generational handle table for the C ABI (ABI-01, SPIKE-07 protocol).
//!
//! Handles are `u64` values from `slotmap`'s `KeyData::as_ffi()` (generation in the upper
//! bits, slot in the lower). Each live handle owns one strong reference to a
//! [`DependencyObject`]; releasing the handle drops that reference. A handle that was never
//! issued or whose entry has been removed resolves to `UNO_ERR_STALE_HANDLE`, never a
//! dangling pointer.
//!
//! The table, the UI-thread id and the subscription tokens are thread-local: the core is
//! single-threaded (ADR 0003). `uno_post_release` is the one cross-thread entry and only
//! pushes into a process-wide `Mutex` queue drained by `uno_pump` on the UI thread.

use std::cell::{Cell, RefCell};
use std::sync::Mutex;
use std::thread::ThreadId;

use slotmap::{DefaultKey, Key, KeyData, SlotMap};
use uno_base::Strong;
use uno_props::DependencyObject;

use crate::status::{UNO_ERR_STALE_HANDLE, fail};

/// One live handle: the strong reference owned by the handle table and the subscription
/// tokens registered through it.
pub struct HandleEntry {
    pub object: Strong<DependencyObject>,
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
    static HANDLES: RefCell<SlotMap<DefaultKey, HandleEntry>> = RefCell::new(SlotMap::new());
    static UI_THREAD: Cell<Option<ThreadId>> = const { Cell::new(None) };
}

static POST_RELEASE: Mutex<Vec<u64>> = Mutex::new(Vec::new());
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

fn key_of(handle: u64) -> DefaultKey {
    KeyData::from_ffi(handle).into()
}

/// Inserts a strong reference and returns its `u64` generational handle.
pub fn insert(object: Strong<DependencyObject>) -> u64 {
    HANDLES.with(|table| {
        let mut table = table.borrow_mut();
        let key = table.insert(HandleEntry {
            object,
            tokens: Vec::new(),
        });
        key.data().as_ffi()
    })
}

/// Looks up a live handle, cloning its strong reference, or returns `UNO_ERR_STALE_HANDLE`.
pub fn get(handle: u64) -> Result<Strong<DependencyObject>, i32> {
    let key = key_of(handle);
    HANDLES.with(|table| {
        table
            .borrow()
            .get(key)
            .map(|entry| entry.object.clone())
            .ok_or_else(|| fail(UNO_ERR_STALE_HANDLE, "stale or unknown handle"))
    })
}

/// Removes a live handle, returning its entry so the caller can clean up outside the borrow.
pub fn remove(handle: u64) -> Result<HandleEntry, i32> {
    let key = key_of(handle);
    HANDLES
        .with(|table| table.borrow_mut().remove(key))
        .ok_or_else(|| fail(UNO_ERR_STALE_HANDLE, "stale or unknown handle"))
}

/// Records `token` as a subscription on `handle`.
pub fn push_token(handle: u64, token: u64) {
    let key = key_of(handle);
    HANDLES.with(|table| {
        if let Some(entry) = table.borrow_mut().get_mut(key) {
            entry.tokens.push(token);
        }
    });
}

/// Forgets `token` on `handle`.
pub fn remove_token(handle: u64, token: u64) {
    let key = key_of(handle);
    HANDLES.with(|table| {
        if let Some(entry) = table.borrow_mut().get_mut(key) {
            entry.tokens.retain(|candidate| *candidate != token);
        }
    });
}

/// Queues a handle for release on the UI thread. May be called from any thread.
pub fn post_release(handle: u64) {
    POST_RELEASE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(handle);
}

/// Takes every queued post-release handle, in posting order.
pub fn drain_post_release() -> Vec<u64> {
    POST_RELEASE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .drain(..)
        .collect()
}
