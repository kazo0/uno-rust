//! The `extern "C"` surface of `uno-capi` (ABI-01, ABI-03).
//!
//! Every export validates its arguments (null pointers, lengths, UTF-8, handles, thread),
//! calls the existing Rust API in `uno-element` / `uno-props` / `uno-meta` / `uno-dispatch`,
//! and runs inside [`guard`], which turns a panic into `UNO_ERR_PANIC` instead of unwinding
//! into C. The crate contains no behaviour of its own (ARCHITECTURE §7.1).
//!
//! Handles are generational `u64` keys; only scalars, pointers and `f64` cross the boundary
//! (no structs by value).

use std::cell::RefCell;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};

use uno_base::Strong;
use uno_dispatch::{DispatcherQueue, HostCallbacks};
use uno_element::{activate, activate_type};
use uno_meta::metadata_api::{
    PropertyIndex, TypeIndex, declaring_type, property_info, type_info,
};
use uno_meta::tables::{API_FINGERPRINT, TYPES};
use uno_props::{DependencyObject, Value};

use crate::handles::{self, HandleEntry, ThreadState};
use crate::status::{
    UNO_ERR_BUFFER_TOO_SMALL, UNO_ERR_INVALID_ARGUMENT, UNO_ERR_NOT_INITIALIZED,
    UNO_ERR_NULL_POINTER, UNO_ERR_PANIC, UNO_ERR_TYPE_MISMATCH, UNO_ERR_UNKNOWN_PROPERTY,
    UNO_ERR_UNKNOWN_TYPE, UNO_ERR_WRONG_THREAD, UNO_OK, fail, map_activation_error,
    map_property_error,
};

thread_local! {
    /// The dispatcher queue created by `uno_init` on this thread. Keeping the handle alive
    /// keeps the thread-local dispatcher installed.
    static QUEUE: RefCell<Option<DispatcherQueue>> = const { RefCell::new(None) };
}

/// Runs an export body, catching any panic and reporting it as `UNO_ERR_PANIC`.
pub(crate) fn guard(f: impl FnOnce() -> i32) -> i32 {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(code) => code,
        Err(_) => fail(UNO_ERR_PANIC, "panic in uno-capi export"),
    }
}

fn finish(result: Result<(), i32>) -> i32 {
    match result {
        Ok(()) => UNO_OK,
        Err(code) => code,
    }
}

fn require_ui_thread() -> Result<(), i32> {
    match handles::check_ui_thread() {
        ThreadState::Ok => Ok(()),
        ThreadState::NotInitialized => Err(fail(
            UNO_ERR_NOT_INITIALIZED,
            "uno_init has not been called on this thread",
        )),
        ThreadState::WrongThread => Err(fail(
            UNO_ERR_WRONG_THREAD,
            "call must be made on the UI thread",
        )),
    }
}

/// Reads a UTF-8 string from a pointer + length pair. A null pointer with length 0 is the
/// empty string; a null pointer with a non-zero length is `UNO_ERR_NULL_POINTER`.
fn read_utf8(ptr: *const u8, len: usize) -> Result<String, i32> {
    if len == 0 {
        return Ok(String::new());
    }
    if ptr.is_null() {
        return Err(fail(UNO_ERR_NULL_POINTER, "null string pointer"));
    }
    // SAFETY: the caller guarantees `ptr` is valid for reads of `len` bytes for the duration
    // of the call; the copy below happens before the slice ends.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| fail(UNO_ERR_INVALID_ARGUMENT, "string is not valid UTF-8"))
}

/// Copies `text` into `buf` as a NUL-terminated UTF-8 string and returns its byte length
/// (without the NUL). With a null `buf` and `len == 0` it returns the required length so a
/// caller can size its buffer first.
fn write_string(text: &str, buf: *mut u8, len: usize) -> i32 {
    let needed = text.len() + 1;
    if buf.is_null() {
        if len == 0 {
            return text.len() as i32;
        }
        return fail(UNO_ERR_NULL_POINTER, "null output buffer");
    }
    if len < needed {
        return fail(UNO_ERR_BUFFER_TOO_SMALL, "output buffer is too small");
    }
    // SAFETY: `buf` is non-null and the caller guarantees it is valid for writes of `len`
    // bytes; `needed <= len`, so both the copy and the trailing NUL fit.
    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr(), buf, text.len());
        *buf.add(text.len()) = 0;
    }
    text.len() as i32
}

fn current_queue() -> Option<DispatcherQueue> {
    QUEUE.with(|slot| slot.borrow().clone())
}

/// Runs `f` on the UI thread with the object named by `handle`, inside the panic guard.
fn with_object(handle: u64, f: impl FnOnce(&Strong<DependencyObject>) -> Result<(), i32>) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let object = handles::get(handle)?;
            f(&object)
        };
        finish(run())
    })
}

fn release_entry(entry: HandleEntry) {
    drop(entry);
}

fn release_handle(handle: u64) -> Result<(), i32> {
    let entry = handles::remove(handle)?;
    release_entry(entry);
    Ok(())
}

extern "C" fn noop_callback(_: *mut c_void) {}

/// Registers the host callbacks, records the calling thread as the UI thread and creates
/// that thread's `DispatcherQueue`.
///
/// # Safety
/// `ctx` must stay valid for as long as the dispatcher may call `wake` or `request_frame`.
#[unsafe(no_mangle)]
pub extern "C" fn uno_init(
    wake: Option<extern "C" fn(*mut c_void)>,
    request_frame: Option<extern "C" fn(*mut c_void)>,
    ctx: *mut c_void,
) -> i32 {
    guard(|| {
        handles::bind_ui_thread();
        // Drop any previous queue first: its `Drop` clears the thread-local dispatcher, which
        // would wipe a newly installed one if the replacement happened before the drop.
        QUEUE.with(|slot| *slot.borrow_mut() = None);
        let callbacks = HostCallbacks {
            ctx,
            wake: wake.unwrap_or(noop_callback),
            request_frame: request_frame.unwrap_or(noop_callback),
        };
        let queue = DispatcherQueue::create_on_current_thread(callbacks);
        QUEUE.with(|slot| *slot.borrow_mut() = Some(queue));
        UNO_OK
    })
}

/// Drains work queued by `uno_post_release`, then pumps the UI-thread dispatcher at
/// `now_ns`. Writes the next required pump time to `out_next_wake_ns` when it is non-null
/// (`u64::MAX` when nothing is scheduled).
///
/// # Safety
/// `out_next_wake_ns` must be null or valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_pump(now_ns: u64, out_next_wake_ns: *mut u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            for handle in handles::drain_post_release() {
                if let Ok(entry) = handles::remove(handle) {
                    release_entry(entry);
                }
            }
            let queue = current_queue().ok_or_else(|| {
                fail(
                    UNO_ERR_NOT_INITIALIZED,
                    "dispatcher queue is not available on this thread",
                )
            })?;
            let result = queue.pump(now_ns).map_err(|_| {
                fail(UNO_ERR_WRONG_THREAD, "dispatcher queue belongs to another thread")
            })?;
            if !out_next_wake_ns.is_null() {
                // SAFETY: non-null checked above; the caller guarantees the pointer is valid
                // for one u64 write.
                unsafe { *out_next_wake_ns = result.next_wake_ns.unwrap_or(u64::MAX) };
            }
            Ok(())
        };
        finish(run())
    })
}

/// The model fingerprint; equals `UNO_API_FINGERPRINT` in `uno.h`. Callable from any thread.
#[unsafe(no_mangle)]
pub extern "C" fn uno_api_fingerprint() -> u64 {
    API_FINGERPRINT
}

/// Number of types in the static model. Callable from any thread.
#[unsafe(no_mangle)]
pub extern "C" fn uno_type_count() -> u32 {
    TYPES.len() as u32
}

/// Copies the qualified name of `type_id` into `buf` as a NUL-terminated UTF-8 string.
/// Returns the name length in bytes (without the NUL), or a negative status. Callable from
/// any thread.
///
/// # Safety
/// `buf` must be null (with `len == 0` to query the length) or valid for writes of `len`
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_type_name(type_id: u32, buf: *mut u8, len: usize) -> i32 {
    guard(|| {
        let Some(info) = type_info(TypeIndex(type_id)) else {
            return fail(UNO_ERR_UNKNOWN_TYPE, "unknown type id");
        };
        let name = info.name().to_owned();
        write_string(&name, buf, len)
    })
}

/// Value kind (`UNO_VALUE_KIND_*` in `uno.h`) of a property declared on `type_id` itself
/// (not inherited), or a negative status. Callable from any thread.
#[unsafe(no_mangle)]
pub extern "C" fn uno_property_value_kind(type_id: u32, prop_id: u32) -> i32 {
    guard(|| {
        let property = PropertyIndex(prop_id);
        if declaring_type(property) != Some(TypeIndex(type_id)) {
            return fail(UNO_ERR_UNKNOWN_PROPERTY, "unknown property id");
        }
        let Some(info) = property_info(property) else {
            return fail(UNO_ERR_UNKNOWN_PROPERTY, "unknown property id");
        };
        info.value_kind()
    })
}

/// Copies the last failure message recorded on this thread into `buf` as a NUL-terminated
/// UTF-8 string. Returns the message length in bytes (without the NUL), or a negative
/// status. Callable from any thread.
///
/// # Safety
/// `buf` must be null (with `len == 0` to query the length) or valid for writes of `len`
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_last_error(buf: *mut u8, len: usize) -> i32 {
    guard(|| {
        let message = crate::status::last_error();
        write_string(&message, buf, len)
    })
}

/// Creates an object of `type_id` and returns a handle that owns one strong reference.
///
/// # Safety
/// `out_handle` must be valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_create(type_id: u32, out_handle: *mut u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_handle.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_handle"));
            }
            let object = activate_type(TypeIndex(type_id)).map_err(map_activation_error)?;
            let handle = handles::insert(object);
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u64 write.
            unsafe { *out_handle = handle };
            Ok(())
        };
        finish(run())
    })
}

/// Creates an object by its full API-model type name (UTF-8 pointer + length).
///
/// # Safety
/// `name_ptr` must be valid for reads of `name_len` bytes, and `out_handle` must be valid
/// for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_create_by_name(
    name_ptr: *const u8,
    name_len: usize,
    out_handle: *mut u64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_handle.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_handle"));
            }
            let name = read_utf8(name_ptr, name_len)?;
            let object = activate(&name).map_err(map_activation_error)?;
            let handle = handles::insert(object);
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u64 write.
            unsafe { *out_handle = handle };
            Ok(())
        };
        finish(run())
    })
}

/// Releases a handle and its strong reference. Unknown or already released handles return
/// `UNO_ERR_STALE_HANDLE`.
#[unsafe(no_mangle)]
pub extern "C" fn uno_release(handle: u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            release_handle(handle)
        };
        finish(run())
    })
}

/// Queues a handle for release on the UI thread. May be called from any thread; the handle
/// is released during the next `uno_pump` on the UI thread.
#[unsafe(no_mangle)]
pub extern "C" fn uno_post_release(handle: u64) -> i32 {
    guard(|| {
        handles::post_release(handle);
        UNO_OK
    })
}

/// Sets an `f64` property value by stable property ID.
#[unsafe(no_mangle)]
pub extern "C" fn uno_set_f64(handle: u64, prop_id: u32, value: f64) -> i32 {
    with_object(handle, |object| {
        object
            .set_value(PropertyIndex(prop_id), Value::F64(value))
            .map_err(map_property_error)
    })
}

/// Gets an `f64` property value by stable property ID.
///
/// # Safety
/// `out_value` must be valid for one `f64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_get_f64(handle: u64, prop_id: u32, out_value: *mut f64) -> i32 {
    with_object(handle, |object| {
        if out_value.is_null() {
            return Err(fail(UNO_ERR_NULL_POINTER, "null out_value"));
        }
        match object
            .try_get_value(PropertyIndex(prop_id))
            .map_err(map_property_error)?
        {
            Value::F64(value) => {
                // SAFETY: non-null checked above; the caller guarantees the pointer is valid
                // for one f64 write.
                unsafe { *out_value = value };
                Ok(())
            }
            _ => Err(fail(UNO_ERR_TYPE_MISMATCH, "property value is not an f64")),
        }
    })
}
