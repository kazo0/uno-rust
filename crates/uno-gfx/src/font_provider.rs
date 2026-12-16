//! Backend font resolver: turns raw font bytes (or a family hint inside a collection) into a
//! `FontFace`/`Font` handle (REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IFontProvider.cs
//!
//! Family matching and fallback (`FontFallback*.cs`, fontique per D-09) belong to the text engine
//! (plan 03-13); this seam only turns bytes into handles.

use std::sync::Arc;

use crate::font::{Font, FontFace, FontStretch, FontStyle, FontWeight};

pub trait FontProvider {
    /// Builds a face from raw sfnt bytes, selecting `family_name_hint` within a collection and
    /// positioning any variable axes for the requested style. Returns `None` if the bytes are not
    /// a usable font.
    fn create_face(
        &self,
        data: Arc<[u8]>,
        family_name_hint: Option<&str>,
        weight: FontWeight,
        stretch: FontStretch,
        style: FontStyle,
    ) -> Option<Arc<dyn FontFace>>;

    /// Builds a font (face + size) from raw sfnt bytes.
    fn create_font(
        &self,
        data: Arc<[u8]>,
        family_name_hint: Option<&str>,
        weight: FontWeight,
        stretch: FontStretch,
        style: FontStyle,
        font_size: f32,
    ) -> Option<Arc<dyn Font>>;
}
