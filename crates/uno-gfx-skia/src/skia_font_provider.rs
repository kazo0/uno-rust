//! `SkiaFontProvider`: turns raw sfnt bytes into Skia typefaces and fonts (REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaFontProvider.cs
//!
//! Typefaces are created through the same C-API path SkiaSharp's `SKTypeface.FromData` uses
//! (`sk_fontmgr_create_default` + `sk_fontmgr_create_from_data`), so glyph rasterization matches
//! Uno's DirectWrite/FreeType typefaces (RESEARCH Pitfall 4).

use std::ffi::OsStr;
use std::sync::Arc;

use uno_gfx::{Font, FontFace, FontProvider, FontStretch, FontStyle, FontWeight, GfxError};

use crate::skia_font::SkiaFont;
use crate::skia_font_face::SkiaFontFace;
use crate::skia_handles::{take_sk_string, SkData, SkFontMgr, SkTypeface, SkiaLibrary};

/// Upper bound on the faces probed in a font collection, guarding against a malformed file
/// (Uno SkiaFontProvider.cs:552).
const MAX_FONT_COLLECTION_FACES: i32 = 256;

/// The libSkiaSharp-backed `FontProvider`.
pub struct SkiaFontProvider {
    lib: Arc<SkiaLibrary>,
}

impl SkiaFontProvider {
    /// Loads libSkiaSharp from `path` and builds a provider over it.
    pub fn load(path: impl AsRef<OsStr>) -> Result<Self, GfxError> {
        Ok(Self {
            lib: SkiaLibrary::load(path)?,
        })
    }

    fn create_skia_face(
        &self,
        data: Arc<[u8]>,
        family_name_hint: Option<&str>,
        weight: FontWeight,
        stretch: FontStretch,
        style: FontStyle,
    ) -> Option<Arc<SkiaFontFace>> {
        if data.is_empty() {
            return None;
        }
        let sk_data = SkData::new_with_copy(&self.lib, &data).ok()?;
        let manager = SkFontMgr::default_manager(&self.lib).ok()?;
        let typeface = select_face(&self.lib, &manager, sk_data.raw(), family_name_hint)?;
        // The face stores the requested style; a static font keeps its own values, which is what
        // SkiaFontFace reports (variable-axis positioning arrives with family matching, 03-13).
        let _ = (weight, stretch, style);
        Some(Arc::new(SkiaFontFace::new(
            Arc::clone(&self.lib),
            typeface,
            data,
        )))
    }
}

impl FontProvider for SkiaFontProvider {
    fn create_face(
        &self,
        data: Arc<[u8]>,
        family_name_hint: Option<&str>,
        weight: FontWeight,
        stretch: FontStretch,
        style: FontStyle,
    ) -> Option<Arc<dyn FontFace>> {
        self.create_skia_face(data, family_name_hint, weight, stretch, style)
            .map(|face| face as Arc<dyn FontFace>)
    }

    fn create_font(
        &self,
        data: Arc<[u8]>,
        family_name_hint: Option<&str>,
        weight: FontWeight,
        stretch: FontStretch,
        style: FontStyle,
        font_size: f32,
    ) -> Option<Arc<dyn Font>> {
        let face = self.create_skia_face(data, family_name_hint, weight, stretch, style)?;
        let font = SkiaFont::new(Arc::clone(&self.lib), face, font_size).ok()?;
        Some(Arc::new(font))
    }
}

/// Loads face 0 of `data`; when `family_name_hint` is set and the file is a collection, returns the
/// face whose family or PostScript name matches, falling back to face 0 (Uno SelectFaceByFamily).
fn select_face(
    lib: &Arc<SkiaLibrary>,
    manager: &SkFontMgr,
    data: *mut uno_skia_sys::sk_data_t,
    family_name_hint: Option<&str>,
) -> Option<SkTypeface> {
    let first = manager.create_from_data(data, 0)?;
    let Some(hint) = family_name_hint.filter(|hint| !hint.is_empty()) else {
        return Some(first);
    };
    if face_matches(lib, &first, hint) {
        return Some(first);
    }
    for index in 1..MAX_FONT_COLLECTION_FACES {
        let Some(candidate) = manager.create_from_data(data, index) else {
            break; // No more faces in the collection.
        };
        if face_matches(lib, &candidate, hint) {
            return Some(candidate);
        }
    }
    Some(first) // The hint matched no face; use the default face.
}

fn face_matches(lib: &Arc<SkiaLibrary>, typeface: &SkTypeface, hint: &str) -> bool {
    // SAFETY: typeface is live; both name accessors return owned strings destroyed by take_sk_string.
    let (family, postscript) = unsafe {
        let sk = &lib.sk;
        (
            take_sk_string(lib, sk.sk_typeface_get_family_name(typeface.raw())),
            take_sk_string(lib, sk.sk_typeface_get_post_script_name(typeface.raw())),
        )
    };
    family.eq_ignore_ascii_case(hint) || postscript.eq_ignore_ascii_case(hint)
}
