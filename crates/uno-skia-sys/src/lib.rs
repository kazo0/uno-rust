//! Raw FFI to libSkiaSharp's C API. Generated; regenerate with `tools/skia-bindgen` (see HEADERS.md).
//!
//! `dynamic` (default): [`load`] returns a [`SkiaSharp`] function table resolved with libloading.
//! `static-link`: the same functions as plain `extern "C"` items.
#![allow(
    non_camel_case_types,
    non_upper_case_globals,
    non_snake_case,
    dead_code,
    unsafe_op_in_unsafe_fn,
    clippy::all
)]

#[cfg(all(feature = "dynamic", feature = "static-link"))]
compile_error!("features `dynamic` and `static-link` are exclusive");

#[cfg(feature = "dynamic")]
mod ffi {
    include!("bindings_dynamic.rs");
}

#[cfg(feature = "static-link")]
mod ffi {
    include!("bindings_static.rs");
}

#[cfg(any(feature = "dynamic", feature = "static-link"))]
pub use ffi::*;

/// Loads libSkiaSharp from `path` and resolves every `sk_*`/`gr_*` symbol the headers declare.
/// Symbols the binary does not export stay `Err` in the table; calling one panics.
#[cfg(feature = "dynamic")]
pub fn load(path: impl AsRef<std::ffi::OsStr>) -> Result<SkiaSharp, libloading::Error> {
    // SAFETY: loading runs the library's initialisers; libSkiaSharp has no unsound ones.
    unsafe { SkiaSharp::new(path) }
}
