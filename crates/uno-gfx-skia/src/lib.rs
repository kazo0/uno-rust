//! Skia implementation of the `uno-gfx` drawing seam through libSkiaSharp's C API (REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing
//!
//! The only non-host crate allowed to depend on `uno-skia-sys`.

#![deny(unsafe_op_in_unsafe_fn)]
