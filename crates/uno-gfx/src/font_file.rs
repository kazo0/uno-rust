//! A font file loaded once, from which fonts of any size/style are built without reading the
//! file again (REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IFontFile.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ByteArrayFontFile.cs

use std::sync::Arc;

use crate::font::{Font, FontFace, FontStretch, FontStyle, FontWeight};
use crate::font_provider::FontProvider;

/// An embedded/URI font file, loaded once.
pub trait FontFile {
    /// Same contract as `FontProvider::create_face`, over this file's contents.
    fn create_face(
        &self,
        family_name_hint: Option<&str>,
        weight: FontWeight,
        stretch: FontStretch,
        style: FontStyle,
    ) -> Option<Arc<dyn FontFace>>;

    /// Same contract as `FontProvider::create_font`, over this file's contents.
    fn create_font(
        &self,
        family_name_hint: Option<&str>,
        weight: FontWeight,
        stretch: FontStretch,
        style: FontStyle,
        font_size: f32,
    ) -> Option<Arc<dyn Font>>;

    /// The file's raw bytes.
    fn bytes(&self) -> Arc<[u8]>;
}

/// The default `FontFile`: the file's bytes in one shared buffer, built through its provider.
pub struct ByteArrayFontFile {
    provider: Arc<dyn FontProvider>,
    data: Arc<[u8]>,
}

impl ByteArrayFontFile {
    pub fn new(provider: Arc<dyn FontProvider>, data: Arc<[u8]>) -> Self {
        Self { provider, data }
    }
}

impl FontFile for ByteArrayFontFile {
    fn create_face(
        &self,
        family_name_hint: Option<&str>,
        weight: FontWeight,
        stretch: FontStretch,
        style: FontStyle,
    ) -> Option<Arc<dyn FontFace>> {
        self.provider.create_face(
            Arc::clone(&self.data),
            family_name_hint,
            weight,
            stretch,
            style,
        )
    }

    fn create_font(
        &self,
        family_name_hint: Option<&str>,
        weight: FontWeight,
        stretch: FontStretch,
        style: FontStyle,
        font_size: f32,
    ) -> Option<Arc<dyn Font>> {
        self.provider.create_font(
            Arc::clone(&self.data),
            family_name_hint,
            weight,
            stretch,
            style,
            font_size,
        )
    }

    fn bytes(&self) -> Arc<[u8]> {
        Arc::clone(&self.data)
    }
}
