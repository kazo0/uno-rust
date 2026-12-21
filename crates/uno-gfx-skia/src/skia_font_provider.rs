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

    /// Desktop: loads libSkiaSharp from `UNO_SKIA_LIB` or the workspace cache written by
    /// `tools/fetch-skia.ps1`.
    #[cfg(not(target_os = "emscripten"))]
    pub fn load_default() -> Result<Self, GfxError> {
        let path = uno_skia_sys::locate_library().map_err(GfxError::LibraryLoad)?;
        Self::load(path)
    }

    /// Emscripten: builds the provider over the statically linked libSkiaSharp through the
    /// reserved empty selector in `SkiaLibrary::load`.
    #[cfg(target_os = "emscripten")]
    pub fn load_default() -> Result<Self, GfxError> {
        Ok(Self {
            lib: SkiaLibrary::load_linked()?,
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
        let typeface = apply_variable_axes(&self.lib, typeface, weight, stretch, style);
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

/// Port of Uno's `SkiaFontProvider.ApplyVariableFontAxes`: positions a variable typeface on its
/// weight/width/slant/italic axes to match the requested style, as the backend's `MatchFamily`
/// and `CreateFace` do. Static fonts and already-default positions are returned unchanged.
fn apply_variable_axes(
    lib: &Arc<SkiaLibrary>,
    typeface: SkTypeface,
    weight: FontWeight,
    stretch: FontStretch,
    style: FontStyle,
) -> SkTypeface {
    // SAFETY: typeface is live; the C API queries then clones it with the given coordinates.
    let (raw, parameters, coordinates) = unsafe {
        let sk = &lib.sk;
        let raw = typeface.raw();
        let count = sk.sk_typeface_get_variation_design_parameters(raw, std::ptr::null_mut(), 0);
        if count <= 0 {
            return typeface;
        }
        let mut parameters: Vec<uno_skia_sys::sk_fontarguments_variation_axis_t> =
            vec![std::mem::zeroed(); count as usize];
        let read = sk.sk_typeface_get_variation_design_parameters(
            raw,
            parameters.as_mut_ptr(),
            count,
        );
        if read <= 0 {
            return typeface;
        }
        parameters.truncate(read as usize);

        let mut coordinates: Vec<uno_skia_sys::sk_fontarguments_variation_position_coordinate_t> =
            Vec::new();
        for axis in &parameters {
            let target = match &axis.tag.to_be_bytes() {
                b"wght" => f32::from(weight.0),
                b"wdth" => variable_font_width(stretch),
                b"ital" => {
                    if style == FontStyle::Italic {
                        1.0
                    } else {
                        0.0
                    }
                }
                b"slnt" => {
                    if matches!(style, FontStyle::Italic | FontStyle::Oblique) {
                        -10.0
                    } else {
                        0.0
                    }
                }
                _ => continue,
            };
            let target = target.clamp(axis.min.min(axis.max), axis.min.max(axis.max));
            if (target - axis.def).abs() < 0.01 {
                continue;
            }
            coordinates.push(
                uno_skia_sys::sk_fontarguments_variation_position_coordinate_t {
                    axis: axis.tag,
                    value: target,
                },
            );
        }
        (raw, parameters, coordinates)
    };
    let _ = parameters;
    if coordinates.is_empty() {
        return typeface;
    }
    // SAFETY: raw is live; coordinates is a valid slice; single-face files use collection 0 and
    // no palette override.
    let cloned = unsafe {
        lib.sk.sk_typeface_clone_with_arguments(
            raw,
            coordinates.as_ptr(),
            coordinates.len() as i32,
            0,
            -1,
            std::ptr::null(),
            0,
        )
    };
    SkTypeface::from_raw(lib, cloned).unwrap_or(typeface)
}

fn variable_font_width(stretch: FontStretch) -> f32 {
    match stretch {
        FontStretch::UltraCondensed => 50.0,
        FontStretch::ExtraCondensed => 62.5,
        FontStretch::Condensed => 75.0,
        FontStretch::SemiCondensed => 87.5,
        FontStretch::SemiExpanded => 112.5,
        FontStretch::Expanded => 125.0,
        FontStretch::ExtraExpanded => 150.0,
        FontStretch::UltraExpanded => 200.0,
        FontStretch::Normal => 100.0,
    }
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
