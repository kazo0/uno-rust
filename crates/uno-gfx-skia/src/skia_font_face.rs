//! `SkiaFontFace`: the size-independent Skia typeface behind `FontFace`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaFontFace.cs

use std::any::Any;
use std::sync::Arc;

use uno_gfx::{FontFace, FontStretch, FontStyle, FontWeight};
use uno_skia_sys as sys;

use crate::skia_handles::{take_sk_string, SkTypeface, SkiaLibrary};

pub(crate) struct SkiaFontFace {
    lib: Arc<SkiaLibrary>,
    typeface: SkTypeface,
    bytes: Arc<[u8]>,
    units_per_em: u16,
    family_name: String,
    weight: FontWeight,
    style: FontStyle,
    stretch: FontStretch,
    variations: Vec<(u32, f32)>,
}

impl SkiaFontFace {
    pub(crate) fn new(lib: Arc<SkiaLibrary>, typeface: SkTypeface, bytes: Arc<[u8]>) -> Self {
        let raw = typeface.raw();
        // SAFETY: typeface is live for every query; the returned family-name string is owned and
        // destroyed by take_sk_string.
        let (units_per_em, family_name, weight, style, stretch, variations) = unsafe {
            let sk = &lib.sk;
            let upem = sk
                .sk_typeface_get_units_per_em(raw)
                .clamp(0, u16::MAX as i32) as u16;
            let family = take_sk_string(&lib, sk.sk_typeface_get_family_name(raw));
            let weight = FontWeight(sk.sk_typeface_get_font_weight(raw).clamp(1, 999) as u16);
            let style = match sk.sk_typeface_get_font_slant(raw) {
                sys::sk_font_style_slant_t_ITALIC_SK_FONT_STYLE_SLANT => FontStyle::Italic,
                sys::sk_font_style_slant_t_OBLIQUE_SK_FONT_STYLE_SLANT => FontStyle::Oblique,
                _ => FontStyle::Normal,
            };
            let stretch = match sk.sk_typeface_get_font_width(raw) {
                1 => FontStretch::UltraCondensed,
                2 => FontStretch::ExtraCondensed,
                3 => FontStretch::Condensed,
                4 => FontStretch::SemiCondensed,
                5 => FontStretch::Normal,
                6 => FontStretch::SemiExpanded,
                7 => FontStretch::Expanded,
                8 => FontStretch::ExtraExpanded,
                9 => FontStretch::UltraExpanded,
                _ => FontStretch::Normal,
            };
            // SKTypeface.VariationDesignPosition: the design-space coordinates of this instance.
            let count = sk.sk_typeface_get_variation_design_position(raw, std::ptr::null_mut(), 0);
            let mut variations = Vec::new();
            if count > 0 {
                let mut coordinates: Vec<sys::sk_fontarguments_variation_position_coordinate_t> =
                    vec![std::mem::zeroed(); count as usize];
                let read = sk.sk_typeface_get_variation_design_position(
                    raw,
                    coordinates.as_mut_ptr(),
                    count,
                );
                if read > 0 {
                    coordinates.truncate(read as usize);
                    variations = coordinates
                        .into_iter()
                        .map(|coordinate| (coordinate.axis, coordinate.value))
                        .collect();
                }
            }
            (upem, family, weight, style, stretch, variations)
        };
        Self {
            lib,
            typeface,
            bytes,
            units_per_em,
            family_name,
            weight,
            style,
            stretch,
            variations,
        }
    }

    pub(crate) fn raw_typeface(&self) -> *mut sys::sk_typeface_t {
        self.typeface.raw()
    }
}

impl FontFace for SkiaFontFace {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn units_per_em(&self) -> u16 {
        self.units_per_em
    }

    fn family_name(&self) -> String {
        self.family_name.clone()
    }

    fn weight(&self) -> FontWeight {
        self.weight
    }

    fn style(&self) -> FontStyle {
        self.style
    }

    fn stretch(&self) -> FontStretch {
        self.stretch
    }

    fn bytes(&self) -> Arc<[u8]> {
        Arc::clone(&self.bytes)
    }

    fn variation_design_position(&self) -> Vec<(u32, f32)> {
        self.variations.clone()
    }

    fn glyph_id(&self, codepoint: u32) -> u16 {
        // SAFETY: typeface is live; unichar_to_glyph is a pure lookup.
        unsafe {
            self.lib
                .sk
                .sk_typeface_unichar_to_glyph(self.typeface.raw(), codepoint as i32)
        }
    }
}
