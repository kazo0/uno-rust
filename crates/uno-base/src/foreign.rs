//! Foreign-holder slot for the ADR 0003 object header (SPIKE-07 protocol).
//!
//! A foreign value is an opaque user-data pointer plus a release callback. It is held in a
//! [`ForeignSlot`] backed by a `Cell<Option<..>>`, so the value is taken exactly once and the
//! release callback runs after the take, outside any borrow of the owning object. The callback
//! may re-enter the core and create or drop objects.

use std::cell::Cell;
use std::ffi::c_void;

/// Callback invoked once when a foreign value is released. Runs on the UI thread.
pub type ReleaseFn = extern "C" fn(*mut c_void);

/// Opaque foreign value: a user-data pointer and its release callback.
///
/// Releasing happens in [`Drop`], so a `ForeignRef` is released exactly once. It is `!Send`
/// (raw pointer) and cannot be cloned or copied.
pub struct ForeignRef {
    ud: *mut c_void,
    release: ReleaseFn,
}

impl ForeignRef {
    /// Wrap a foreign user-data pointer and its release callback.
    pub fn new(ud: *mut c_void, release: ReleaseFn) -> Self {
        Self { ud, release }
    }

    /// The user-data pointer.
    pub fn ud(&self) -> *mut c_void {
        self.ud
    }
}

impl Drop for ForeignRef {
    fn drop(&mut self) {
        (self.release)(self.ud);
    }
}

/// Single-occupant foreign slot stored in the object header.
pub struct ForeignSlot {
    inner: Cell<Option<ForeignRef>>,
}

impl Default for ForeignSlot {
    fn default() -> Self {
        Self::new()
    }
}

impl ForeignSlot {
    /// An empty slot.
    pub const fn new() -> Self {
        Self {
            inner: Cell::new(None),
        }
    }

    /// Put a foreign value in the slot, releasing any previous occupant outside the cell update.
    pub fn set(&self, foreign: ForeignRef) {
        let previous = self.inner.replace(Some(foreign));
        drop(previous);
    }

    /// Take the foreign value out, leaving the slot empty.
    pub fn take(&self) -> Option<ForeignRef> {
        self.inner.take()
    }

    /// Release and remove the foreign value, if any.
    pub fn clear(&self) {
        let previous = self.inner.take();
        drop(previous);
    }

    /// The user-data pointer of the current occupant, without removing it.
    pub fn ud(&self) -> Option<*mut c_void> {
        let current = self.inner.take()?;
        let ud = current.ud();
        self.inner.set(Some(current));
        Some(ud)
    }
}

impl Drop for ForeignSlot {
    fn drop(&mut self) {
        self.clear();
    }
}
