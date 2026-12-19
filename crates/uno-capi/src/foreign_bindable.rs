//! A foreign view-model as a `{Binding}` source (ABI-02, D-13).
//!
//! `ForeignBindable` implements `uno_binding::BindableObject` over four C function pointers and
//! a context; `uno_create_foreign_bindable` wraps it in an `ExternalObjectReference` so it
//! travels in `Value::Object` (a `DataContext` or a binding `Source`) like a Rust view-model.
//!
//! The wire shape follows the ABI rule (scalars, pointers and `f64` only): a value crosses as a
//! kind (`UNO_VALUE_KIND_*`, `0` for null) plus an `f64` or a UTF-8 pointer and length. Supported
//! kinds are null, `F64`, `I32`, `BOOL` (non-zero `f64`) and `STRING`; any other kind reads as
//! an invalid value.
//!
//! The function pointers are plain `Copy` fields, so nothing is borrowed while C runs and a
//! callback may call back into the core (ADR 0003). `release` runs once, when the last core
//! reference to the view-model goes away.

use std::ffi::c_void;
use std::rc::Rc;

use uno_binding::{BindableObject, PropertyChangeFn, SourceError};
use uno_meta::tables::{VALUE_KIND_BOOL, VALUE_KIND_F64, VALUE_KIND_I32, VALUE_KIND_STRING};
use uno_props::Value;

/// `get_value(ctx, name_ptr, name_len, out_kind, out_f64, out_ptr, out_len) -> int32_t`: write
/// property `name`'s value and return 0, or return non-zero when there is no such property. A
/// string is written as `out_ptr`/`out_len`; it must stay valid until the next call on `ctx`.
pub type GetValueFn = extern "C" fn(
    *mut c_void,
    *const u8,
    usize,
    *mut i32,
    *mut f64,
    *mut *const u8,
    *mut usize,
) -> i32;
/// `set_value(ctx, name_ptr, name_len, kind, f64_value, ptr, len) -> int32_t`: 0 on success.
pub type SetValueFn =
    extern "C" fn(*mut c_void, *const u8, usize, i32, f64, *const u8, usize) -> i32;
/// `subscribe(ctx, name_ptr, name_len, cb, cb_ctx) -> uint64_t`: call `cb(cb_ctx)` whenever
/// `name` changes; return a token, or 0 when the property cannot be observed.
pub type SubscribeFn =
    extern "C" fn(*mut c_void, *const u8, usize, extern "C" fn(*mut c_void), *mut c_void) -> u64;
/// `unsubscribe(ctx, name_ptr, name_len, token)`.
pub type UnsubscribeFn = extern "C" fn(*mut c_void, *const u8, usize, u64);

/// The `BindableObject` adapter over a foreign view-model.
pub(crate) struct ForeignBindable {
    pub get_value: GetValueFn,
    pub set_value: SetValueFn,
    pub subscribe: SubscribeFn,
    pub unsubscribe: UnsubscribeFn,
    pub ctx: *mut c_void,
    pub release: Option<extern "C" fn(*mut c_void)>,
}

impl ForeignBindable {
    pub(crate) fn into_source(self) -> Rc<dyn BindableObject> {
        Rc::new(self)
    }
}

impl Drop for ForeignBindable {
    fn drop(&mut self) {
        if let Some(release) = self.release {
            release(self.ctx);
        }
    }
}

impl BindableObject for ForeignBindable {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        let mut kind = 0i32;
        let mut number = 0.0f64;
        let mut ptr: *const u8 = std::ptr::null();
        let mut len = 0usize;
        let status = (self.get_value)(
            self.ctx,
            name.as_ptr(),
            name.len(),
            &mut kind,
            &mut number,
            &mut ptr,
            &mut len,
        );
        if status != 0 {
            return Ok(None);
        }
        let value = match kind {
            0 => Value::Null,
            VALUE_KIND_F64 => Value::F64(number),
            VALUE_KIND_I32 => Value::I32(number as i32),
            VALUE_KIND_BOOL => Value::Bool(number != 0.0),
            VALUE_KIND_STRING => {
                let bytes = if len == 0 {
                    &[][..]
                } else if ptr.is_null() {
                    return Err(SourceError::InvalidValue);
                } else {
                    // SAFETY: the host wrote a pointer valid for `len` bytes that stays valid
                    // until its next call; the bytes are copied before returning.
                    unsafe { std::slice::from_raw_parts(ptr, len) }
                };
                let text = std::str::from_utf8(bytes).map_err(|_| SourceError::InvalidValue)?;
                Value::Str(Rc::from(text))
            }
            _ => return Err(SourceError::InvalidValue),
        };
        Ok(Some(value))
    }

    fn set(&self, name: &str, value: Value) -> Result<(), SourceError> {
        let (kind, number, text): (i32, f64, &str) = match &value {
            Value::Null => (0, 0.0, ""),
            Value::F64(number) => (VALUE_KIND_F64, *number, ""),
            Value::I32(number) => (VALUE_KIND_I32, f64::from(*number), ""),
            Value::Bool(flag) => (VALUE_KIND_BOOL, f64::from(u8::from(*flag)), ""),
            Value::Str(text) => (VALUE_KIND_STRING, 0.0, text),
            _ => return Err(SourceError::Unsupported),
        };
        let status = (self.set_value)(
            self.ctx,
            name.as_ptr(),
            name.len(),
            kind,
            number,
            text.as_ptr(),
            text.len(),
        );
        if status == 0 {
            Ok(())
        } else {
            Err(SourceError::InvalidValue)
        }
    }

    fn subscribe(&self, name: &str, callback: PropertyChangeFn, ctx: *mut c_void) -> u64 {
        (self.subscribe)(self.ctx, name.as_ptr(), name.len(), callback, ctx)
    }

    fn unsubscribe(&self, name: &str, token: u64) {
        (self.unsubscribe)(self.ctx, name.as_ptr(), name.len(), token);
    }
}
