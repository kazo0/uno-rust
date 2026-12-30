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
/// The caller checks that the library has what it calls (`SkiaLibrary::load` in uno-gfx-skia).
#[cfg(feature = "dynamic")]
pub fn load(path: impl AsRef<std::ffi::OsStr>) -> Result<SkiaSharp, libloading::Error> {
    // SAFETY: loading runs the library's initialisers; libSkiaSharp has no unsound ones.
    unsafe { SkiaSharp::new(path) }
}

/// Locates libSkiaSharp for dev/test convenience: `UNO_SKIA_LIB` if set and the file exists,
/// else the cache path `tools/fetch-skia.ps1` writes under the workspace root.
/// Apps pass an explicit path to [`load`] instead of relying on this.
#[cfg(feature = "dynamic")]
pub fn locate_library() -> Result<std::path::PathBuf, String> {
    if let Some(path) = std::env::var_os("UNO_SKIA_LIB") {
        let path = std::path::PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
    }
    let cache = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(".cache/nuget")
        .join(if cfg!(windows) {
            "skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll"
        } else if cfg!(target_os = "macos") {
            "skiasharp.nativeassets.macos.4.159.0/libSkiaSharp.dylib"
        } else {
            "skiasharp.nativeassets.linux.4.159.0/libSkiaSharp.so"
        });
    if cache.is_file() {
        return Ok(cache);
    }
    Err(format!(
        "libSkiaSharp not found (UNO_SKIA_LIB unset and `{}` missing); run `pwsh -File tools/fetch-skia.ps1`",
        cache.display()
    ))
}
