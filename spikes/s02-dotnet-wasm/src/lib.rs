//! SPIKE-02: a Rust staticlib (`libuno_spike.a`) inside .NET 11's browser-wasm module.
//! C# reaches these through `[DllImport("libuno_spike")]`; the SDK's emcc relink resolves them,
//! and `sk_*` from libSkiaSharp.a in the same link.
//!
//! ABI rules (ARCHITECTURE §7): scalars and pointers only; callbacks are `extern "C" fn(ctx, ..)`;
//! nothing unwinds across the boundary. The crate is built `panic=abort`, so a panic prints its
//! message (hook installed by `uno_spike_init`) and then aborts the module, which traps.
#![allow(static_mut_refs)]

use std::alloc::{Layout, alloc, dealloc};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use uno_skia_sys as sys;

/// Host callbacks, registered once by `uno_spike_init`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HostVTable {
    pub ctx: *mut c_void,
    pub callback: extern "C" fn(*mut c_void, i32) -> i32,
}

// SAFETY: the .NET browser-wasm runtime used here is single-threaded; every call is on that thread.
static mut HOST: Option<HostVTable> = None;

/// Live allocations handed out by `uno_spike_alloc`, as (address, len). `uno_spike_free` frees only
/// what is in this table (T-01-08): an unknown or mismatched pointer is rejected, never freed.
static LIVE: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

/// Tracer: one C#-to-Rust call.
#[unsafe(no_mangle)]
pub extern "C" fn uno_spike_add(a: i32, b: i32) -> i32 {
    a + b
}

/// Registers the host vtable and the panic hook. Returns 0, or -1 for a null vtable.
///
/// # Safety
/// `vtable` must be null or point to a valid `HostVTable`; it is copied, not retained.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_spike_init(vtable: *const HostVTable) -> i32 {
    if vtable.is_null() {
        return -1;
    }
    std::panic::set_hook(Box::new(|info| eprintln!("UNO_PANIC: {info}")));
    // SAFETY: non-null and valid per the contract; single-threaded (see HOST).
    unsafe { HOST = Some(*vtable) };
    0
}

/// Rust-to-C#: invokes the host callback with `x`. Returns its result, or -1 before init.
#[unsafe(no_mangle)]
pub extern "C" fn uno_spike_call_host(x: i32) -> i32 {
    // SAFETY: single-threaded (see HOST).
    match unsafe { HOST } {
        Some(h) => (h.callback)(h.ctx, x),
        None => -1,
    }
}

/// Allocates `len` zeroed-or-not bytes owned by Rust; the caller must hand them back to
/// `uno_spike_free`. Returns null for `len == 0` or on allocation failure.
#[unsafe(no_mangle)]
pub extern "C" fn uno_spike_alloc(len: usize) -> *mut u8 {
    let Ok(layout) = Layout::from_size_align(len, 8) else { return null_mut() };
    if len == 0 {
        return null_mut();
    }
    // SAFETY: non-zero size.
    let p = unsafe { alloc(layout) };
    if !p.is_null() {
        LIVE.lock().unwrap().push((p as usize, len));
    }
    p
}

/// Frees a pointer from `uno_spike_alloc`. Returns 0, or -1 if (`ptr`, `len`) is not a live allocation.
#[unsafe(no_mangle)]
pub extern "C" fn uno_spike_free(ptr: *mut u8, len: usize) -> i32 {
    let mut live = LIVE.lock().unwrap();
    let Some(i) = live.iter().position(|&e| e == (ptr as usize, len)) else { return -1 };
    live.swap_remove(i);
    // SAFETY: (ptr, len) came from uno_spike_alloc with this layout and is removed from the table.
    unsafe { dealloc(ptr, Layout::from_size_align_unchecked(len, 8)) };
    0
}

/// Number of allocations not yet freed.
#[unsafe(no_mangle)]
pub extern "C" fn uno_spike_live_allocs() -> i32 {
    LIVE.lock().unwrap().len() as i32
}

/// Rust-to-Skia in the same module: create, draw into and release a raster surface. Returns 1 on success.
#[unsafe(no_mangle)]
pub extern "C" fn uno_spike_skia_probe() -> i32 {
    let info = sys::sk_imageinfo_t {
        colorspace: null_mut(),
        width: 16,
        height: 16,
        colorType: sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
        alphaType: sys::sk_alphatype_t_PREMUL_SK_ALPHATYPE,
    };
    // SAFETY: valid imageinfo; the surface is checked and released before returning.
    unsafe {
        let surface = sys::sk_surface_new_raster(&info, 0, null());
        if surface.is_null() {
            return 0;
        }
        let canvas = sys::sk_surface_get_canvas(surface);
        let ok = !canvas.is_null();
        if ok {
            sys::sk_canvas_clear(canvas, 0xFF20_4080);
        }
        sys::sk_surface_unref(surface);
        ok as i32
    }
}

/// Panics on purpose: with panic=abort the hook prints the message and the module traps.
#[unsafe(no_mangle)]
pub extern "C" fn uno_spike_panic() {
    panic!("uno_spike_panic called on purpose");
}
