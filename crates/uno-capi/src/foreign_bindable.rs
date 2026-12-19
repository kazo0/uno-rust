//! A foreign view-model as a binding source (ABI-02, D-13).

use std::ffi::c_void;

/// `get_value(ctx, name_ptr, name_len, out_kind, out_f64, out_ptr, out_len) -> int32_t`.
pub type GetValueFn = extern "C" fn(
    *mut c_void,
    *const u8,
    usize,
    *mut i32,
    *mut f64,
    *mut *const u8,
    *mut usize,
) -> i32;
/// `set_value(ctx, name_ptr, name_len, kind, f64_value, ptr, len) -> int32_t`.
pub type SetValueFn =
    extern "C" fn(*mut c_void, *const u8, usize, i32, f64, *const u8, usize) -> i32;
/// `subscribe(ctx, name_ptr, name_len, cb, cb_ctx) -> uint64_t`.
pub type SubscribeFn =
    extern "C" fn(*mut c_void, *const u8, usize, extern "C" fn(*mut c_void), *mut c_void) -> u64;
/// `unsubscribe(ctx, name_ptr, name_len, token)`.
pub type UnsubscribeFn = extern "C" fn(*mut c_void, *const u8, usize, u64);
