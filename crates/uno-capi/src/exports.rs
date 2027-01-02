//! The `extern "C"` surface of `uno-capi` (ABI-01, ABI-03).
//!
//! Every export validates its arguments (null pointers, lengths, UTF-8, handles, thread),
//! calls the existing Rust API in `uno-element` / `uno-props` / `uno-meta` / `uno-dispatch`,
//! and runs inside [`guard`], which turns a panic into `UNO_ERR_PANIC` instead of unwinding
//! into C. The crate contains no behaviour of its own (ARCHITECTURE §7.1).
//!
//! Handles are generational `u64` keys; only scalars, pointers and `f64` cross the boundary
//! (no structs by value).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Mutex;

use uno_base::{ForeignRef, Strong};
use uno_dispatch::{
    DispatcherQueue, DispatcherQueueHandle, DispatcherQueuePriority, HostCallbacks,
};
use uno_host::WorkFn;
use uno_element::{activate, activate_type};
use uno_meta::metadata_api::{
    PropertyIndex, TypeIndex, declaring_type, is_assignable_from, property_info, type_info,
};
use uno_meta::tables::{
    API_FINGERPRINT, PROP_FLAG_ATTACHED, TYPE_COLOR, TYPE_CORNERRADIUS, TYPE_DURATION,
    TYPE_FONTWEIGHT, TYPE_GRIDLENGTH, TYPE_KEYTIME, TYPE_MATRIX, TYPE_POINT, TYPE_RECT,
    TYPE_REPEATBEHAVIOR, TYPE_SIZE, TYPE_THICKNESS, TYPE_TIMESPAN, TYPES,
};
use uno_props::{
    DependencyObject, DependencyProperty, EventIndex, HandlerToken, PropertyChange,
    PropertyMetadata, RoutedEventArgs, StructValue, Value,
};
use uno_types::{
    Color, CornerRadius, Duration, FontWeight, GridLength, GridUnitType, KeyTime, Matrix, Point,
    Rect, RepeatBehavior, Size, Thickness,
};

use crate::foreign_bindable::ForeignBindable;
use crate::foreign_class;
use crate::handles::{self, HandleEntry, HandleObject, ThreadState};
use crate::status::{
    UNO_ERR_BUFFER_TOO_SMALL, UNO_ERR_INVALID_ARGUMENT, UNO_ERR_NOT_INITIALIZED,
    UNO_ERR_NULL_POINTER, UNO_ERR_PANIC, UNO_ERR_TYPE_MISMATCH, UNO_ERR_UNKNOWN_PROPERTY,
    UNO_ERR_UNKNOWN_TYPE, UNO_ERR_WRONG_THREAD, UNO_OK, fail, map_activation_error,
    UNO_ERR_XAML_PARSE, map_meta_error, map_property_error,
};

thread_local! {
    /// The dispatcher queue created by `uno_init` on this thread. Keeping the handle alive
    /// keeps the thread-local dispatcher installed.
    // Thread end: the queue goes, which closes it for other threads. Work that waits is a function and its
    // context and is not run.
    static QUEUE: RefCell<Option<DispatcherQueue>> = const { RefCell::new(None) };
    /// Live `uno_subscribe_property_changed` registrations. The observer context carries a
    /// subscription id (never a pointer), so a re-entrant unsubscribe cannot dangle it.
    static SUBSCRIPTIONS: RefCell<Vec<Subscription>> = const { RefCell::new(Vec::new()) };
    static NEXT_SUBSCRIPTION_ID: Cell<u64> = const { Cell::new(1) };
}

struct Subscription {
    id: u64,
    token: u64,
    handle: u64,
    property: PropertyIndex,
    cb: extern "C" fn(*mut c_void, u64, u32),
    ctx: *mut c_void,
    release: Option<extern "C" fn(*mut c_void)>,
}

/// Send handle to the most recently created UI-thread dispatcher queue, so `uno_post` can
/// enqueue work from any thread (ABI-05).
static POST_QUEUE: Mutex<Option<DispatcherQueueHandle>> = Mutex::new(None);

/// Enqueues `work(ctx)` on the UI-thread dispatcher created by `uno_init`. May be called from
/// any thread; the work runs once during a later `uno_pump` on the UI thread.
pub(crate) fn post_to_ui_thread(work: WorkFn, ctx: *mut c_void) -> Result<(), i32> {
    let queue = POST_QUEUE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let Some(queue) = queue else {
        return Err(fail(UNO_ERR_NOT_INITIALIZED, "uno_init has not been called"));
    };
    if queue.try_enqueue(DispatcherQueuePriority::Normal, work, ctx) {
        Ok(())
    } else {
        Err(fail(
            UNO_ERR_NOT_INITIALIZED,
            "the dispatcher queue has shut down",
        ))
    }
}

extern "C" fn property_changed_trampoline(
    ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    let id = ctx as usize as u64;
    let data = SUBSCRIPTIONS.with(|subs| {
        subs.borrow()
            .iter()
            .find(|sub| sub.id == id)
            .map(|sub| (sub.cb, sub.ctx, sub.handle, sub.property.0))
    });
    if let Some((cb, user_ctx, handle, prop_id)) = data {
        cb(user_ctx, handle, prop_id);
    }
}

fn take_subscription(token: u64) -> Option<Subscription> {
    SUBSCRIPTIONS.with(|subs| {
        let mut subs = subs.borrow_mut();
        let position = subs.iter().position(|sub| sub.token == token)?;
        Some(subs.remove(position))
    })
}

fn remove_subscription(token: u64) {
    if let Some(Subscription { release, ctx, .. }) = take_subscription(token)
        && let Some(release) = release
    {
        release(ctx);
    }
}

/// Runs an export body, catching any panic and reporting it as `UNO_ERR_PANIC`.
pub(crate) fn guard(f: impl FnOnce() -> i32) -> i32 {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(code) => code,
        Err(_) => fail(UNO_ERR_PANIC, "panic in uno-capi export"),
    }
}

pub(crate) fn finish(result: Result<(), i32>) -> i32 {
    match result {
        Ok(()) => UNO_OK,
        Err(code) => code,
    }
}

pub(crate) fn require_ui_thread() -> Result<(), i32> {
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

/// Whether `name` is one of the core's own properties that are no API: their names hold the character
/// U+0001 (`uno_element::theme_layer`).
fn is_hidden(name: &str) -> bool {
    name.contains('\u{1}')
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

pub(crate) fn current_queue() -> Option<DispatcherQueue> {
    QUEUE.with(|slot| slot.borrow().clone())
}

/// Runs `f` on the UI thread with the object named by `handle`, inside the panic guard.
fn with_object(handle: u64, f: impl FnOnce(&Strong<DependencyObject>) -> Result<(), i32>) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let object = handles::get_dependency_object(handle)?;
            f(&object)
        };
        finish(run())
    })
}

pub(crate) fn release_entry(entry: HandleEntry) {
    let HandleEntry { object, tokens } = entry;
    for token in tokens {
        if token & EVENT_TOKEN_BIT != 0 {
            if let HandleObject::DependencyObject(element) = &object {
                remove_event_subscription(element, token);
            }
        } else {
            remove_subscription(token);
        }
    }
    drop(object);
}

fn read_value(object: &DependencyObject, prop_id: u32) -> Result<Value, i32> {
    object
        .try_get_value(PropertyIndex(prop_id))
        .map_err(map_property_error)
}

/// Checks that `prop_id` exists and is declared on the object's type chain (or is attached).
fn check_property_on_type(object: &DependencyObject, prop_id: u32) -> Result<PropertyIndex, i32> {
    let property = PropertyIndex(prop_id);
    let info = property_info(property)
        .ok_or_else(|| fail(UNO_ERR_UNKNOWN_PROPERTY, "unknown property id"))?;
    if info.flags() & PROP_FLAG_ATTACHED == 0 {
        let owner = declaring_type(property)
            .ok_or_else(|| fail(UNO_ERR_UNKNOWN_PROPERTY, "unknown property id"))?;
        if !is_assignable_from(owner, object.type_index()) {
            return Err(fail(
                UNO_ERR_UNKNOWN_PROPERTY,
                "property is not declared on this type",
            ));
        }
    }
    Ok(property)
}

/// Builds a struct value from components in the API model's field order (alphabetical).
fn struct_from_components(type_id: u32, comps: &[f64]) -> Option<StructValue> {
    let c = |i: usize| comps.get(i).copied();
    match type_id {
        TYPE_POINT if comps.len() == 2 => Some(StructValue::Point(Point {
            x: c(0)?,
            y: c(1)?,
        })),
        // Fields: Height, Width.
        TYPE_SIZE if comps.len() == 2 => Some(StructValue::Size(Size {
            height: c(0)?,
            width: c(1)?,
        })),
        // Fields: Height, Width, X, Y.
        TYPE_RECT if comps.len() == 4 => Some(StructValue::Rect(Rect {
            height: c(0)?,
            width: c(1)?,
            x: c(2)?,
            y: c(3)?,
        })),
        // Fields: Bottom, Left, Right, Top.
        TYPE_THICKNESS if comps.len() == 4 => Some(StructValue::Thickness(Thickness {
            bottom: c(0)?,
            left: c(1)?,
            right: c(2)?,
            top: c(3)?,
        })),
        // Fields: BottomLeft, BottomRight, TopLeft, TopRight.
        TYPE_CORNERRADIUS if comps.len() == 4 => Some(StructValue::CornerRadius(CornerRadius {
            bottom_left: c(0)?,
            bottom_right: c(1)?,
            top_left: c(2)?,
            top_right: c(3)?,
        })),
        // Fields: A, B, G, R (bytes).
        TYPE_COLOR if comps.len() == 4 => Some(StructValue::Color(Color {
            a: c(0)? as u8,
            b: c(1)? as u8,
            g: c(2)? as u8,
            r: c(3)? as u8,
        })),
        // Fields: GridUnitType (0 Auto, 1 Pixel, 2 Star), Value.
        TYPE_GRIDLENGTH if comps.len() == 2 => {
            let unit = match c(0)? as i32 {
                0 => GridUnitType::Auto,
                1 => GridUnitType::Pixel,
                2 => GridUnitType::Star,
                _ => return None,
            };
            Some(StructValue::GridLength(GridLength {
                value: c(1)?,
                unit,
            }))
        }
        // Fields: TimeSpan (ticks), Type (0 Automatic, 1 TimeSpan, 2 Forever).
        TYPE_DURATION if comps.len() == 2 => {
            let ticks = c(0)? as i64;
            let duration = match c(1)? as i32 {
                0 => Duration::Automatic,
                1 => Duration::TimeSpan(ticks),
                2 => Duration::Forever,
                _ => return None,
            };
            Some(StructValue::Duration(duration))
        }
        // Field: TimeSpan (ticks).
        TYPE_KEYTIME if comps.len() == 1 => Some(StructValue::KeyTime(KeyTime {
            time_span_ticks: c(0)? as i64,
        })),
        // Fields: M11, M12, M21, M22, OffsetX, OffsetY.
        TYPE_MATRIX if comps.len() == 6 => Some(StructValue::Matrix(Matrix {
            m11: c(0)?,
            m12: c(1)?,
            m21: c(2)?,
            m22: c(3)?,
            offset_x: c(4)?,
            offset_y: c(5)?,
        })),
        // Field: Weight.
        TYPE_FONTWEIGHT if comps.len() == 1 => Some(StructValue::FontWeight(FontWeight {
            weight: c(0)? as u16,
        })),
        // Field: TimeSpan (ticks).
        TYPE_TIMESPAN if comps.len() == 1 => Some(StructValue::TimeSpan(c(0)? as i64)),
        // Fields: Count, Duration (ticks), Type (0 Count, 1 Duration, 2 Forever).
        TYPE_REPEATBEHAVIOR if comps.len() == 3 => {
            let behavior = match c(2)? as i32 {
                0 => RepeatBehavior::Count(c(0)?),
                1 => RepeatBehavior::Duration(c(1)? as i64),
                2 => RepeatBehavior::Forever,
                _ => return None,
            };
            Some(StructValue::RepeatBehavior(behavior))
        }
        _ => None,
    }
}

/// Encodes a struct value into components in the API model's field order.
fn struct_components(value: &StructValue) -> Vec<f64> {
    match value {
        StructValue::Point(point) => vec![point.x, point.y],
        StructValue::Size(size) => vec![size.height, size.width],
        StructValue::Rect(rect) => vec![rect.height, rect.width, rect.x, rect.y],
        StructValue::Thickness(t) => vec![t.bottom, t.left, t.right, t.top],
        StructValue::CornerRadius(c) => {
            vec![c.bottom_left, c.bottom_right, c.top_left, c.top_right]
        }
        StructValue::Color(c) => vec![c.a as f64, c.b as f64, c.g as f64, c.r as f64],
        StructValue::GridLength(g) => vec![
            match g.unit {
                GridUnitType::Auto => 0.0,
                GridUnitType::Pixel => 1.0,
                GridUnitType::Star => 2.0,
            },
            g.value,
        ],
        StructValue::Duration(d) => match d {
            Duration::Automatic => vec![0.0, 0.0],
            Duration::TimeSpan(ticks) => vec![*ticks as f64, 1.0],
            Duration::Forever => vec![0.0, 2.0],
        },
        StructValue::KeyTime(k) => vec![k.time_span_ticks as f64],
        StructValue::Matrix(m) => {
            vec![m.m11, m.m12, m.m21, m.m22, m.offset_x, m.offset_y]
        }
        StructValue::FontWeight(w) => vec![w.weight as f64],
        StructValue::TimeSpan(ticks) => vec![*ticks as f64],
        StructValue::RepeatBehavior(behavior) => match behavior {
            RepeatBehavior::Count(count) => vec![*count, 0.0, 0.0],
            RepeatBehavior::Duration(ticks) => vec![0.0, *ticks as f64, 1.0],
            RepeatBehavior::Forever => vec![0.0, 0.0, 2.0],
        },
    }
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
        *POST_QUEUE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(queue.handle());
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

/// Whether the model member `member_id` (a property or method ID from `uno.h`) is supported:
/// `UNO_OK`; `UNO_ERR_NOT_SUPPORTED` for a member in the D-08 unsupported list, with
/// `uno_last_error` naming `Type.Member`; or `UNO_ERR_UNKNOWN_PROPERTY` for an unknown ID.
/// Callable from any thread.
#[unsafe(no_mangle)]
pub extern "C" fn uno_member_supported(member_id: u32) -> i32 {
    guard(|| crate::status::member_status(member_id))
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
            let handle = handles::insert(HandleObject::DependencyObject(object));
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
            let handle = handles::insert(HandleObject::DependencyObject(object));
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

/// Sets an `i32` property value by stable property ID.
#[unsafe(no_mangle)]
pub extern "C" fn uno_set_i32(handle: u64, prop_id: u32, value: i32) -> i32 {
    with_object(handle, |object| {
        object
            .set_value(PropertyIndex(prop_id), Value::I32(value))
            .map_err(map_property_error)
    })
}

/// Gets an `i32` property value by stable property ID.
///
/// # Safety
/// `out_value` must be valid for one `i32` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_get_i32(handle: u64, prop_id: u32, out_value: *mut i32) -> i32 {
    with_object(handle, |object| {
        if out_value.is_null() {
            return Err(fail(UNO_ERR_NULL_POINTER, "null out_value"));
        }
        match read_value(object, prop_id)? {
            Value::I32(value) => {
                // SAFETY: non-null checked above; the caller guarantees the pointer is valid
                // for one i32 write.
                unsafe { *out_value = value };
                Ok(())
            }
            _ => Err(fail(UNO_ERR_TYPE_MISMATCH, "property value is not an i32")),
        }
    })
}

/// Sets a `bool` property value by stable property ID.
#[unsafe(no_mangle)]
pub extern "C" fn uno_set_bool(handle: u64, prop_id: u32, value: bool) -> i32 {
    with_object(handle, |object| {
        object
            .set_value(PropertyIndex(prop_id), Value::Bool(value))
            .map_err(map_property_error)
    })
}

/// Gets a `bool` property value by stable property ID.
///
/// # Safety
/// `out_value` must be valid for one `bool` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_get_bool(handle: u64, prop_id: u32, out_value: *mut bool) -> i32 {
    with_object(handle, |object| {
        if out_value.is_null() {
            return Err(fail(UNO_ERR_NULL_POINTER, "null out_value"));
        }
        match read_value(object, prop_id)? {
            Value::Bool(value) => {
                // SAFETY: non-null checked above; the caller guarantees the pointer is valid
                // for one bool write.
                unsafe { *out_value = value };
                Ok(())
            }
            _ => Err(fail(UNO_ERR_TYPE_MISMATCH, "property value is not a bool")),
        }
    })
}

/// Sets a string property value by stable property ID. `ptr`/`len` is UTF-8.
///
/// # Safety
/// `ptr` must be valid for reads of `len` bytes (null is allowed only when `len == 0`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_set_string(
    handle: u64,
    prop_id: u32,
    ptr: *const u8,
    len: usize,
) -> i32 {
    with_object(handle, |object| {
        let text = read_utf8(ptr, len)?;
        object
            .set_value(PropertyIndex(prop_id), Value::Str(Rc::from(text)))
            .map_err(map_property_error)
    })
}

/// Copies a string property value into `buf` as a NUL-terminated UTF-8 string. Returns the
/// length in bytes (without the NUL), or a negative status. A null string value copies the
/// empty string. With a null `buf` and `len == 0` it returns the required length.
///
/// # Safety
/// `buf` must be null (with `len == 0`) or valid for writes of `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_get_string(
    handle: u64,
    prop_id: u32,
    buf: *mut u8,
    len: usize,
) -> i32 {
    guard(|| {
        if let Err(code) = require_ui_thread() {
            return code;
        }
        let object = match handles::get_dependency_object(handle) {
            Ok(object) => object,
            Err(code) => return code,
        };
        let value = match read_value(&object, prop_id) {
            Ok(value) => value,
            Err(code) => return code,
        };
        let text = match value {
            Value::Str(text) => text.to_string(),
            Value::Null => String::new(),
            _ => return fail(UNO_ERR_TYPE_MISMATCH, "property value is not a string"),
        };
        write_string(&text, buf, len)
    })
}

/// Sets an object-typed property value to the object named by `value_handle`; handle 0
/// stores a null object reference.
#[unsafe(no_mangle)]
pub extern "C" fn uno_set_object(handle: u64, prop_id: u32, value_handle: u64) -> i32 {
    with_object(handle, |object| {
        let value = if value_handle == 0 {
            Value::Null
        } else {
            Value::Object(handles::get_dependency_object(value_handle)?)
        };
        object
            .set_value(PropertyIndex(prop_id), value)
            .map_err(map_property_error)
    })
}

/// Gets an object-typed property value and mints a new handle owning one strong reference
/// to it (release it with `uno_release`). A null object reference writes 0.
///
/// # Safety
/// `out_handle` must be valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_get_object(
    handle: u64,
    prop_id: u32,
    out_handle: *mut u64,
) -> i32 {
    with_object(handle, |object| {
        if out_handle.is_null() {
            return Err(fail(UNO_ERR_NULL_POINTER, "null out_handle"));
        }
        match read_value(object, prop_id)? {
            Value::Null => {
                // SAFETY: non-null checked above; the caller guarantees the pointer is valid
                // for one u64 write.
                unsafe { *out_handle = 0 };
                Ok(())
            }
            Value::Object(target) => {
                let minted = handles::insert(HandleObject::DependencyObject(target));
                // SAFETY: non-null checked above; the caller guarantees the pointer is valid
                // for one u64 write.
                unsafe { *out_handle = minted };
                Ok(())
            }
            _ => Err(fail(UNO_ERR_TYPE_MISMATCH, "property value is not an object")),
        }
    })
}

/// Sets a foreign (host-object) property value: an opaque user-data pointer and the release
/// callback invoked once when the core drops the value on the UI thread.
#[unsafe(no_mangle)]
pub extern "C" fn uno_set_foreign(
    handle: u64,
    prop_id: u32,
    ud: *mut c_void,
    release: Option<extern "C" fn(*mut c_void)>,
) -> i32 {
    with_object(handle, |object| {
        let Some(release) = release else {
            return Err(fail(
                UNO_ERR_NULL_POINTER,
                "null foreign release callback",
            ));
        };
        let value = Value::Foreign(Rc::new(ForeignRef::new(ud, release)));
        object
            .set_value(PropertyIndex(prop_id), value)
            .map_err(map_property_error)
    })
}

/// Gets the user-data pointer of a foreign property value.
///
/// # Safety
/// `out_ud` must be valid for one pointer write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_get_foreign(
    handle: u64,
    prop_id: u32,
    out_ud: *mut *mut c_void,
) -> i32 {
    with_object(handle, |object| {
        if out_ud.is_null() {
            return Err(fail(UNO_ERR_NULL_POINTER, "null out_ud"));
        }
        match read_value(object, prop_id)? {
            Value::Foreign(foreign) => {
                let ud = foreign.ud();
                // SAFETY: non-null checked above; the caller guarantees the pointer is valid
                // for one pointer write.
                unsafe { *out_ud = ud };
                Ok(())
            }
            _ => Err(fail(UNO_ERR_TYPE_MISMATCH, "property value is not foreign")),
        }
    })
}

/// Sets a struct property value from components in the API model's field order.
///
/// # Safety
/// `comps` must be valid for reads of `n` `f64` values (null is allowed only when `n == 0`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_set_struct(
    handle: u64,
    prop_id: u32,
    struct_type_id: u32,
    comps: *const f64,
    n: usize,
) -> i32 {
    with_object(handle, |object| {
        if n > 0 && comps.is_null() {
            return Err(fail(UNO_ERR_NULL_POINTER, "null struct components"));
        }
        let slice = if n == 0 {
            &[][..]
        } else {
            // SAFETY: non-null checked above; the caller guarantees `comps` is valid for
            // reads of `n` f64 values.
            unsafe { std::slice::from_raw_parts(comps, n) }
        };
        let value = struct_from_components(struct_type_id, slice).ok_or_else(|| {
            fail(
                UNO_ERR_INVALID_ARGUMENT,
                "unknown struct type id or wrong component count",
            )
        })?;
        object
            .set_value(PropertyIndex(prop_id), Value::Struct(value))
            .map_err(map_property_error)
    })
}

/// Writes a struct property value's components in the API model's field order.
///
/// # Safety
/// `comps` must be valid for writes of `n` `f64` values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_get_struct(
    handle: u64,
    prop_id: u32,
    struct_type_id: u32,
    comps: *mut f64,
    n: usize,
) -> i32 {
    with_object(handle, |object| {
        if comps.is_null() {
            return Err(fail(UNO_ERR_NULL_POINTER, "null struct component buffer"));
        }
        match read_value(object, prop_id)? {
            Value::Struct(value) if value.type_id() == struct_type_id => {
                let components = struct_components(&value);
                if n < components.len() {
                    return Err(fail(
                        UNO_ERR_BUFFER_TOO_SMALL,
                        "struct component buffer is too small",
                    ));
                }
                // SAFETY: non-null checked above, `n >= components.len()`, and the caller
                // guarantees `comps` is valid for writes of `n` f64 values.
                unsafe {
                    std::ptr::copy_nonoverlapping(components.as_ptr(), comps, components.len());
                }
                Ok(())
            }
            _ => Err(fail(
                UNO_ERR_TYPE_MISMATCH,
                "property value is not the requested struct",
            )),
        }
    })
}

/// Sets an enum property value by stable property ID.
#[unsafe(no_mangle)]
pub extern "C" fn uno_set_enum(handle: u64, prop_id: u32, value: i64) -> i32 {
    with_object(handle, |object| {
        object
            .set_value(PropertyIndex(prop_id), Value::Enum(value))
            .map_err(map_property_error)
    })
}

/// Gets an enum property value by stable property ID.
///
/// # Safety
/// `out_value` must be valid for one `i64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_get_enum(handle: u64, prop_id: u32, out_value: *mut i64) -> i32 {
    with_object(handle, |object| {
        if out_value.is_null() {
            return Err(fail(UNO_ERR_NULL_POINTER, "null out_value"));
        }
        match read_value(object, prop_id)? {
            Value::Enum(value) => {
                // SAFETY: non-null checked above; the caller guarantees the pointer is valid
                // for one i64 write.
                unsafe { *out_value = value };
                Ok(())
            }
            _ => Err(fail(UNO_ERR_TYPE_MISMATCH, "property value is not an enum")),
        }
    })
}

/// Clears the local value of a property so it falls back to its style or default.
#[unsafe(no_mangle)]
pub extern "C" fn uno_clear_value(handle: u64, prop_id: u32) -> i32 {
    with_object(handle, |object| {
        object
            .clear_value(PropertyIndex(prop_id))
            .map_err(map_property_error)
    })
}

/// Registers a host-defined dependency property on `owner_type_id` and returns its ID (at
/// or above `UNO_DYNAMIC_BASE`).
///
/// # Safety
/// `name_ptr` must be valid for reads of `name_len` bytes (null is allowed only when
/// `name_len == 0`), and `out_prop_id` must be valid for one `u32` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_register_property(
    owner_type_id: u32,
    name_ptr: *const u8,
    name_len: usize,
    value_kind: i32,
    flags: u32,
    out_prop_id: *mut u32,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_prop_id.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_prop_id"));
            }
            let name = read_utf8(name_ptr, name_len)?;
            if is_hidden(&name) {
                return Err(fail(UNO_ERR_INVALID_ARGUMENT, "a property name holds no control character U+0001"));
            }
            let index = DependencyProperty::register(
                TypeIndex(owner_type_id),
                &name,
                value_kind,
                PropertyMetadata::default(),
                flags,
            )
            .map_err(map_property_error)?;
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u32 write.
            unsafe { *out_prop_id = index.0 };
            Ok(())
        };
        finish(run())
    })
}

/// Subscribes a C callback to property changes on `handle` for `prop_id`. The callback
/// receives the subscription's handle and property ID. `release`, when non-null, is called
/// with `ctx` when the subscription is removed or the handle is released.
///
/// # Safety
/// `ctx` must stay valid until the subscription is unsubscribed or the handle is released;
/// `out_token` must be valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_subscribe_property_changed(
    handle: u64,
    prop_id: u32,
    cb: Option<extern "C" fn(*mut c_void, u64, u32)>,
    ctx: *mut c_void,
    release: Option<extern "C" fn(*mut c_void)>,
    out_token: *mut u64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_token.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_token"));
            }
            let Some(cb) = cb else {
                return Err(fail(UNO_ERR_NULL_POINTER, "null change callback"));
            };
            let object = handles::get_dependency_object(handle)?;
            let property = check_property_on_type(&object, prop_id)?;
            let id = NEXT_SUBSCRIPTION_ID.with(|cell| {
                let id = cell.get();
                cell.set(id.wrapping_add(1));
                id
            });
            // The observer context carries the subscription id, not a pointer.
            let context = id as usize as *mut c_void;
            let token = object.register_property_changed_callback(
                property,
                property_changed_trampoline,
                context,
            );
            SUBSCRIPTIONS.with(|subs| {
                subs.borrow_mut().push(Subscription {
                    id,
                    token,
                    handle,
                    property,
                    cb,
                    ctx,
                    release,
                })
            });
            handles::push_token(handle, token);
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u64 write.
            unsafe { *out_token = token };
            Ok(())
        };
        finish(run())
    })
}

/// Removes a property-change subscription registered with `uno_subscribe_property_changed`.
#[unsafe(no_mangle)]
pub extern "C" fn uno_unsubscribe(handle: u64, token: u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let object = handles::get_dependency_object(handle)?;
            let removed = SUBSCRIPTIONS.with(|subs| {
                let mut subs = subs.borrow_mut();
                let position = subs.iter().position(|sub| sub.token == token)?;
                if subs[position].handle != handle {
                    return None;
                }
                Some(subs.remove(position))
            });
            let Some(Subscription {
                property,
                release,
                ctx,
                ..
            }) = removed
            else {
                return Err(fail(
                    UNO_ERR_INVALID_ARGUMENT,
                    "unknown subscription token",
                ));
            };
            object.unregister_property_changed_callback(property, token);
            handles::remove_token(handle, token);
            if let Some(release) = release {
                release(ctx);
            }
            Ok(())
        };
        finish(run())
    })
}

/// Registers a foreign class `name` derived from `base_type_id` (ABI-02) and writes its type ID
/// (at or above `UNO_DYNAMIC_BASE`). The base must have a class vtable (any of the ABI-02 bases
/// `Control`, `ContentControl`, `Panel`, `FrameworkElement`, `UserControl`, `Page`,
/// `ItemsControl`, `Selector`, `DependencyObject`, or `Application`; an abstract base such as
/// `Selector` is allowed). A name already used by a static or registered type is refused
/// (`UNO_ERR_INVALID_ARGUMENT`). Fill its slots with `uno_class_set_callback`, then create
/// instances with `uno_create`. Foreign classes live for the rest of the process.
///
/// # Safety
/// `name_ptr` must be valid for reads of `name_len` bytes, and `out_type_id` must be valid for
/// one `u32` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_register_class(
    base_type_id: u32,
    name_ptr: *const u8,
    name_len: usize,
    out_type_id: *mut u32,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_type_id.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_type_id"));
            }
            let name = read_utf8(name_ptr, name_len)?;
            if name.is_empty() {
                return Err(fail(UNO_ERR_INVALID_ARGUMENT, "empty class name"));
            }
            let base_type = TypeIndex(base_type_id);
            if type_info(base_type).is_none() {
                return Err(fail(UNO_ERR_UNKNOWN_TYPE, "unknown base type id"));
            }
            let base = uno_element::find_vtable(base_type).ok_or_else(|| {
                fail(UNO_ERR_INVALID_ARGUMENT, "base type has no class implementation")
            })?;
            let type_index = uno_meta::dynamic_metadata::register_type(&name, base_type)
                .map_err(map_meta_error)?;
            foreign_class::register(type_index, base);
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u32 write.
            unsafe { *out_type_id = type_index.0 };
            Ok(())
        };
        finish(run())
    })
}

/// Fills slot `slot_id` (`UNO_SLOT_*`) of the foreign class `type_id` with `callback`, called
/// with `ctx` as its first argument. `callback` must have the signature the slot's constant
/// documents, cast to `void (*)(void)`. Set callbacks before creating instances: an instance
/// keeps the slots its class had when it was created. `ctx` must stay valid for the rest of the
/// process.
#[unsafe(no_mangle)]
pub extern "C" fn uno_class_set_callback(
    type_id: u32,
    slot_id: u32,
    callback: Option<unsafe extern "C" fn()>,
    ctx: *mut c_void,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let Some(callback) = callback else {
                return Err(fail(UNO_ERR_NULL_POINTER, "null callback"));
            };
            foreign_class::set_callback(TypeIndex(type_id), slot_id, callback, ctx)
        };
        finish(run())
    })
}


/// Writes the type ID of the object named by `handle` (a dynamic ID for a host class).
///
/// # Safety
/// `out_type_id` must be valid for one `u32` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_object_type(handle: u64, out_type_id: *mut u32) -> i32 {
    with_object(handle, |object| {
        if out_type_id.is_null() {
            return Err(fail(UNO_ERR_NULL_POINTER, "null out_type_id"));
        }
        // SAFETY: non-null checked above; the caller guarantees one u32 write.
        unsafe { *out_type_id = object.type_index().0 };
        Ok(())
    })
}

/// Registers a metadata-only host type `name` derived from `base_type_id` (ABI-04) and writes
/// its ID. It has no class callbacks (use `uno_register_class` for those): it activates through
/// its nearest base with an implementation. A name already used by a static or registered type
/// is refused (`UNO_ERR_INVALID_ARGUMENT`).
///
/// # Safety
/// `name_ptr` must be valid for reads of `name_len` bytes; `out_type_id` for one `u32` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_register_type(
    base_type_id: u32,
    name_ptr: *const u8,
    name_len: usize,
    out_type_id: *mut u32,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_type_id.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_type_id"));
            }
            let name = read_utf8(name_ptr, name_len)?;
            if name.is_empty() {
                return Err(fail(UNO_ERR_INVALID_ARGUMENT, "empty type name"));
            }
            let type_index =
                uno_meta::dynamic_metadata::register_type(&name, TypeIndex(base_type_id))
                    .map_err(map_meta_error)?;
            // SAFETY: non-null checked above; the caller guarantees one u32 write.
            unsafe { *out_type_id = type_index.0 };
            Ok(())
        };
        finish(run())
    })
}

/// Resolves a type by its full name (a static type, or a host type registered on this thread)
/// and writes its ID; `UNO_ERR_UNKNOWN_TYPE` when there is none.
///
/// # Safety
/// `name_ptr` must be valid for reads of `name_len` bytes; `out_type_id` for one `u32` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_type_by_name(
    name_ptr: *const u8,
    name_len: usize,
    out_type_id: *mut u32,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            if out_type_id.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_type_id"));
            }
            let name = read_utf8(name_ptr, name_len)?;
            let type_index = uno_meta::metadata_api::type_by_name(&name)
                .ok_or_else(|| fail(UNO_ERR_UNKNOWN_TYPE, format!("unknown type {name}")))?;
            // SAFETY: non-null checked above; the caller guarantees one u32 write.
            unsafe { *out_type_id = type_index.0 };
            Ok(())
        };
        finish(run())
    })
}

/// Resolves property `name` on `type_id` or its bases and writes the declaring property's ID;
/// `UNO_ERR_UNKNOWN_TYPE` for an unknown type, `UNO_ERR_UNKNOWN_PROPERTY` when no such
/// property exists.
///
/// # Safety
/// `name_ptr` must be valid for reads of `name_len` bytes; `out_prop_id` for one `u32` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_property_by_name(
    type_id: u32,
    name_ptr: *const u8,
    name_len: usize,
    out_prop_id: *mut u32,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            if out_prop_id.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_prop_id"));
            }
            let name = read_utf8(name_ptr, name_len)?;
            if type_info(TypeIndex(type_id)).is_none() {
                return Err(fail(UNO_ERR_UNKNOWN_TYPE, "unknown type id"));
            }
            let property = uno_meta::metadata_api::property_by_name(TypeIndex(type_id), &name)
                .filter(|_| !is_hidden(&name))
                .ok_or_else(|| fail(UNO_ERR_UNKNOWN_PROPERTY, format!("unknown property {name}")))?;
            // SAFETY: non-null checked above; the caller guarantees one u32 write.
            unsafe { *out_prop_id = property.0 };
            Ok(())
        };
        finish(run())
    })
}

/// `1` when a value of `derived_type_id` is assignable to `base_type_id` (equal, or `base` is on
/// `derived`'s base chain), `0` when not, or `UNO_ERR_UNKNOWN_TYPE` for an unknown type.
#[unsafe(no_mangle)]
pub extern "C" fn uno_type_is_assignable(base_type_id: u32, derived_type_id: u32) -> i32 {
    guard(|| {
        let (base, derived) = (TypeIndex(base_type_id), TypeIndex(derived_type_id));
        if type_info(base).is_none() || type_info(derived).is_none() {
            return fail(UNO_ERR_UNKNOWN_TYPE, "unknown type id");
        }
        i32::from(is_assignable_from(base, derived))
    })
}

/// Loads XAML text through the core loader (`XamlReader.Load`) and returns a handle to the root
/// object. Host types registered on this thread resolve by element name and `{x:Type}`
/// (`xmlns:p="using:Namespace"`). Malformed XAML returns `UNO_ERR_XAML_PARSE` with
/// `uno_last_error` holding `file:line:column: message` (`file` is the base URI, or `<string>`
/// when `base_uri_len` is 0).
///
/// # Safety
/// `text_ptr`/`base_uri_ptr` must be valid for reads of their lengths (null only with a zero
/// length); `out_handle` must be valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_xaml_load(
    text_ptr: *const u8,
    text_len: usize,
    base_uri_ptr: *const u8,
    base_uri_len: usize,
    out_handle: *mut u64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_handle.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_handle"));
            }
            let text = read_utf8(text_ptr, text_len)?;
            let base_uri = read_utf8(base_uri_ptr, base_uri_len)?;
            let base_uri = (!base_uri.is_empty()).then_some(base_uri.as_str());
            let root = uno_xaml::loader::XamlReader::load(&text, base_uri)
                .map_err(|error| fail(UNO_ERR_XAML_PARSE, error.to_string()))?;
            let handle = handles::insert(HandleObject::DependencyObject(root));
            // SAFETY: non-null checked above; the caller guarantees one u64 write.
            unsafe { *out_handle = handle };
            Ok(())
        };
        finish(run())
    })
}

thread_local! {
    /// The hidden `Foreign` property on `DependencyObject` that carries per-instance host state.
    static FOREIGN_STATE: Cell<Option<PropertyIndex>> = const { Cell::new(None) };
}

fn foreign_state_property() -> Result<PropertyIndex, i32> {
    if let Some(property) = FOREIGN_STATE.with(Cell::get) {
        return Ok(property);
    }
    let property = DependencyProperty::register(
        TypeIndex(uno_meta::tables::TYPE_DEPENDENCYOBJECT),
        "Uno.ForeignState",
        uno_meta::tables::VALUE_KIND_FOREIGN,
        PropertyMetadata::default(),
        0,
    )
    .map_err(map_property_error)?;
    FOREIGN_STATE.with(|cell| cell.set(Some(property)));
    Ok(property)
}

/// Stores per-instance host state on the object named by `handle`: `release(ud)` runs exactly
/// once, when the state is replaced or the object is destroyed (on the UI thread). A host class
/// uses it to map a core object back to its own instance.
#[unsafe(no_mangle)]
pub extern "C" fn uno_set_foreign_state(
    handle: u64,
    ud: *mut c_void,
    release: Option<extern "C" fn(*mut c_void)>,
) -> i32 {
    with_object(handle, |object| {
        let Some(release) = release else {
            return Err(fail(UNO_ERR_NULL_POINTER, "null foreign release callback"));
        };
        let property = foreign_state_property()?;
        let value = Value::Foreign(Rc::new(ForeignRef::new(ud, release)));
        object.set_value(property, value).map_err(map_property_error)
    })
}

/// Reads the per-instance host state stored with `uno_set_foreign_state` (null when none).
///
/// # Safety
/// `out_ud` must be valid for one pointer write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_get_foreign_state(handle: u64, out_ud: *mut *mut c_void) -> i32 {
    with_object(handle, |object| {
        if out_ud.is_null() {
            return Err(fail(UNO_ERR_NULL_POINTER, "null out_ud"));
        }
        let ud = match object.get_value(foreign_state_property()?) {
            Value::Foreign(foreign) => foreign.ud(),
            _ => std::ptr::null_mut(),
        };
        // SAFETY: non-null checked above; the caller guarantees one pointer write.
        unsafe { *out_ud = ud };
        Ok(())
    })
}

/// Tags event-subscription tokens so `release_entry` can tell them from property tokens.
const EVENT_TOKEN_BIT: u64 = 1 << 63;

struct EventSubscription {
    id: u64,
    core_token: HandlerToken,
    handle: u64,
    event: u32,
    cb: extern "C" fn(*mut c_void, u64, u32),
    ctx: *mut c_void,
    release: Option<extern "C" fn(*mut c_void)>,
}

thread_local! {
    static EVENT_SUBSCRIPTIONS: RefCell<Vec<EventSubscription>> = const { RefCell::new(Vec::new()) };
}

/// The type that declares `event_id` and whether the event bubbles.
fn event_owner(event_id: u32) -> Option<(TypeIndex, bool)> {
    TYPES.iter().find_map(|ty| {
        ty.events
            .iter()
            .find(|event| event.id == event_id)
            .map(|event| (TypeIndex(ty.id), event.routed))
    })
}

fn check_event_on_type(object: &DependencyObject, event_id: u32) -> Result<bool, i32> {
    let (owner, routed) =
        event_owner(event_id).ok_or_else(|| fail(UNO_ERR_INVALID_ARGUMENT, "unknown event id"))?;
    if !is_assignable_from(owner, object.type_index()) {
        return Err(fail(UNO_ERR_INVALID_ARGUMENT, "event is not declared on this type"));
    }
    Ok(routed)
}

extern "C" fn event_trampoline(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let id = ctx as usize as u64;
    let data = EVENT_SUBSCRIPTIONS.with(|subs| {
        subs.borrow()
            .iter()
            .find(|sub| sub.id == id)
            .map(|sub| (sub.cb, sub.ctx, sub.handle, sub.event))
    });
    if let Some((cb, user_ctx, handle, event)) = data {
        cb(user_ctx, handle, event);
    }
}

/// The core's release for a handler registration: runs once when the handler is removed or
/// its element is freed, and forwards to the host's release.
extern "C" fn event_release_trampoline(ctx: *mut c_void) {
    let id = ctx as usize as u64;
    let removed = EVENT_SUBSCRIPTIONS.with(|subs| {
        let mut subs = subs.borrow_mut();
        let position = subs.iter().position(|sub| sub.id == id)?;
        Some(subs.remove(position))
    });
    if let Some(EventSubscription { handle, id, release, ctx, .. }) = removed {
        handles::remove_token(handle, id | EVENT_TOKEN_BIT);
        if let Some(release) = release {
            release(ctx);
        }
    }
}

/// Removes the event subscription `token` from `object` (its release runs once).
fn remove_event_subscription(object: &DependencyObject, token: u64) -> bool {
    let id = token & !EVENT_TOKEN_BIT;
    let core = EVENT_SUBSCRIPTIONS.with(|subs| {
        subs.borrow().iter().find(|sub| sub.id == id).map(|sub| sub.core_token)
    });
    match core {
        Some(core) => uno_element::UIElement::remove_handler(object, core),
        None => false,
    }
}

/// Subscribes `cb(ctx, handle, event_id)` to event `event_id` (`UNO_EVENT_*`) on `handle`; the
/// event must be declared on the object's type chain. `release`, when non-null, is called with
/// `ctx` once when the subscription is removed or the handle is released. Writes a token for
/// `uno_unsubscribe_event`.
///
/// # Safety
/// `ctx` must stay valid until the subscription is removed; `out_token` must be valid for one
/// `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_subscribe_event(
    handle: u64,
    event_id: u32,
    cb: Option<extern "C" fn(*mut c_void, u64, u32)>,
    ctx: *mut c_void,
    release: Option<extern "C" fn(*mut c_void)>,
    out_token: *mut u64,
) -> i32 {
    with_object(handle, |object| {
        if out_token.is_null() {
            return Err(fail(UNO_ERR_NULL_POINTER, "null out_token"));
        }
        let Some(cb) = cb else {
            return Err(fail(UNO_ERR_NULL_POINTER, "null event callback"));
        };
        check_event_on_type(object, event_id)?;
        let id = NEXT_SUBSCRIPTION_ID.with(|cell| {
            let id = cell.get();
            cell.set(id.wrapping_add(1));
            id
        });
        // Registered before the core can call back, so the trampolines always find it.
        EVENT_SUBSCRIPTIONS.with(|subs| {
            subs.borrow_mut().push(EventSubscription {
                id,
                core_token: HandlerToken(0),
                handle,
                event: event_id,
                cb,
                ctx,
                release,
            })
        });
        let core_token = uno_element::UIElement::add_handler(
            object,
            EventIndex(event_id),
            event_trampoline,
            id as usize as *mut c_void,
            Some(event_release_trampoline),
            false,
        );
        EVENT_SUBSCRIPTIONS.with(|subs| {
            if let Some(sub) = subs.borrow_mut().iter_mut().find(|sub| sub.id == id) {
                sub.core_token = core_token;
            }
        });
        let token = id | EVENT_TOKEN_BIT;
        handles::push_token(handle, token);
        // SAFETY: non-null checked above; the caller guarantees one u64 write.
        unsafe { *out_token = token };
        Ok(())
    })
}

/// Removes an event subscription made with `uno_subscribe_event` on `handle`; its release runs
/// once. An unknown token is `UNO_ERR_INVALID_ARGUMENT`.
#[unsafe(no_mangle)]
pub extern "C" fn uno_unsubscribe_event(handle: u64, token: u64) -> i32 {
    with_object(handle, |object| {
        let id = token & !EVENT_TOKEN_BIT;
        let owned = token & EVENT_TOKEN_BIT != 0
            && EVENT_SUBSCRIPTIONS.with(|subs| {
                subs.borrow().iter().any(|sub| sub.id == id && sub.handle == handle)
            });
        if !owned || !remove_event_subscription(object, token) {
            return Err(fail(UNO_ERR_INVALID_ARGUMENT, "unknown event subscription token"));
        }
        Ok(())
    })
}

/// Raises event `event_id` (`UNO_EVENT_*`) on `handle` through the core event manager, with a
/// plain `RoutedEventArgs` whose `OriginalSource` is the object: a bubbling event routes up the
/// parent chain, a direct event runs the object's own handlers. The event must be declared on
/// the object's type chain (`UNO_ERR_INVALID_ARGUMENT` otherwise).
#[unsafe(no_mangle)]
pub extern "C" fn uno_raise_event(handle: u64, event_id: u32) -> i32 {
    with_object(handle, |object| {
        let routed = check_event_on_type(object, event_id)?;
        let mut args = RoutedEventArgs::new();
        args.set_original_source(Some(object.clone()));
        if routed {
            uno_element::event_manager::raise_routed_event(object, EventIndex(event_id), &mut args);
        } else {
            uno_props::events::raise_direct_event(object, EventIndex(event_id), &mut args);
        }
        Ok(())
    })
}

/// Launches the `Application` subclass instance `handle` (D-05): installs the core `Window`
/// factory, then `Application::start_with_object` makes it `Application.Current`, creates the
/// app's `Window` and runs its `UNO_SLOT_ON_LAUNCHED` callback. This is the launch path Rust
/// apps and the Win32 host use. A handle that is not an `Application` is
/// `UNO_ERR_TYPE_MISMATCH`.
#[unsafe(no_mangle)]
pub extern "C" fn uno_application_start(handle: u64) -> i32 {
    with_object(handle, |object| {
        uno_element::window::install_window_factory();
        uno_styling::application::Application::start_with_object(object.clone()).map_err(|error| {
            match error {
                uno_styling::application::ApplicationError::NotApplication => {
                    fail(UNO_ERR_TYPE_MISMATCH, error.to_string())
                }
                uno_styling::application::ApplicationError::NoWindowFactory => {
                    fail(UNO_ERR_NOT_INITIALIZED, error.to_string())
                }
            }
        })
    })
}

/// Wraps a foreign view-model (four callbacks over `ctx`) as a `{Binding}` source and writes a
/// handle to it; attach it with `uno_set_object(element, UNO_PROP_FRAMEWORKELEMENT_DATACONTEXT,
/// handle)` or use it as a binding `Source`. Callback shapes: `get_value(ctx, name_ptr,
/// name_len, out_kind, out_f64, out_ptr, out_len) -> int32_t` (0 when found; a string written to
/// `out_ptr`/`out_len` stays valid until the next call on `ctx`), `set_value(ctx, name_ptr,
/// name_len, kind, f64_value, ptr, len) -> int32_t` (0 on success), `subscribe(ctx, name_ptr,
/// name_len, cb, cb_ctx) -> uint64_t` (call `cb(cb_ctx)` on every change of `name`) and
/// `unsubscribe(ctx, name_ptr, name_len, token)`. Kinds are `UNO_VALUE_KIND_*` (`F64`, `I32`,
/// `BOOL`, `STRING`) or 0 for null. `release(ctx)` runs once, when the last core reference goes;
/// on failure the core takes no ownership and does not call it.
///
/// # Safety
/// `ctx` must stay valid until `release` runs; `out_handle` must be valid for one `u64` write.
#[unsafe(no_mangle)]
#[allow(clippy::type_complexity)]
pub unsafe extern "C" fn uno_create_foreign_bindable(
    get_value: Option<
        extern "C" fn(*mut c_void, *const u8, usize, *mut i32, *mut f64, *mut *const u8, *mut usize) -> i32,
    >,
    set_value: Option<extern "C" fn(*mut c_void, *const u8, usize, i32, f64, *const u8, usize) -> i32>,
    subscribe: Option<
        extern "C" fn(*mut c_void, *const u8, usize, extern "C" fn(*mut c_void), *mut c_void) -> u64,
    >,
    unsubscribe: Option<extern "C" fn(*mut c_void, *const u8, usize, u64)>,
    ctx: *mut c_void,
    release: Option<extern "C" fn(*mut c_void)>,
    out_handle: *mut u64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_handle.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_handle"));
            }
            let (Some(get_value), Some(set_value), Some(subscribe), Some(unsubscribe)) =
                (get_value, set_value, subscribe, unsubscribe)
            else {
                return Err(fail(UNO_ERR_NULL_POINTER, "null view-model callback"));
            };
            let source = ForeignBindable {
                get_value,
                set_value,
                subscribe,
                unsubscribe,
                ctx,
                release,
            }
            .into_source();
            let wrapper = uno_binding::ExternalObjectReference::wrap(source);
            let handle = handles::insert(HandleObject::DependencyObject(wrapper));
            // SAFETY: non-null checked above; the caller guarantees one u64 write.
            unsafe { *out_handle = handle };
            Ok(())
        };
        finish(run())
    })
}

/// Number of live handles on the calling UI thread (handles issued and not yet released). A
/// host checks it reaches zero at teardown.
#[unsafe(no_mangle)]
pub extern "C" fn uno_live_handle_count() -> u64 {
    handles::live_count() as u64
}

/// Number of live core objects on the calling thread (every `DependencyObject` and composition
/// object not yet freed).
#[unsafe(no_mangle)]
pub extern "C" fn uno_live_object_count() -> u64 {
    uno_base::live_objects() as u64
}

fn write_object_handle(object: Option<Strong<DependencyObject>>, out_handle: *mut u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_handle.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_handle"));
            }
            let handle = object
                .map(|object| handles::insert(HandleObject::DependencyObject(object)))
                .unwrap_or(0);
            // SAFETY: non-null checked above; the caller guarantees one u64 write.
            unsafe { *out_handle = handle };
            Ok(())
        };
        finish(run())
    })
}

/// `Application.Current`: writes a new handle to the running application, or 0 when no
/// application has started on this thread. Release it with `uno_release`.
///
/// # Safety
/// `out_handle` must be valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_application_current(out_handle: *mut u64) -> i32 {
    write_object_handle(uno_styling::application::Application::existing(), out_handle)
}

/// Writes a new handle to the `Window` the running application owns (created by
/// `uno_application_start`), or 0 when there is none. Release it with `uno_release`.
///
/// # Safety
/// `out_handle` must be valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_application_window(out_handle: *mut u64) -> i32 {
    write_object_handle(uno_styling::application::Application::window(), out_handle)
}
