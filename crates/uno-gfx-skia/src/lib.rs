//! Skia implementation of the `uno-gfx` drawing seam through libSkiaSharp's C API (REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/
//!
//! The only non-host crate allowed to depend on `uno-skia-sys`.

#![deny(unsafe_op_in_unsafe_fn)]
// Shared resource handles use `Arc` even though the trait objects are `!Send` in this
// single-threaded core (D-18); `Arc` is the published handle shape and backends may be `Send`.
#![allow(clippy::arc_with_non_send_sync)]

mod skia_color_filter;
mod skia_command_recorder;
mod skia_drawing_factory;
mod skia_drawing_session;
mod skia_effect_filter;
mod skia_font;
mod skia_font_face;
mod skia_font_provider;
mod skia_geometry_factory;
mod skia_gl_target;
mod skia_handles;
mod skia_image;
mod skia_image_decoder;
mod skia_path_builder;
mod skia_render_record;
mod skia_shader;
mod skia_software_target;

pub use skia_drawing_factory::SkiaDrawingFactory;
pub use skia_font_provider::SkiaFontProvider;
pub use skia_gl_target::SkiaGlTarget;
pub use skia_image_decoder::SkiaImageDecoder;
pub use uno_gfx::GfxError;

impl SkiaDrawingFactory {
    /// Loads libSkiaSharp from `UNO_SKIA_LIB` or the workspace cache written by
    /// `tools/fetch-skia.ps1`.
    pub fn load_default() -> Result<Self, GfxError> {
        let path = uno_skia_sys::locate_library().map_err(GfxError::LibraryLoad)?;
        Self::load(path)
    }
}
