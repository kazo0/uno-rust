//! `SkiaFont`: a sized `sk_font_t` whose metrics come from `sk_font_get_metrics`, as Uno's
//! `SkiaFont` reads `SKFont.Metrics` (REND-03).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaFont.cs

use std::any::Any;
use std::sync::Arc;

use uno_gfx::{Font, FontFace, GfxError};
use uno_skia_sys as sys;

use crate::skia_font_face::SkiaFontFace;
use crate::skia_handles::{SkFont, SkiaDispatch, SkiaLibrary};

pub(crate) struct SkiaFont {
    lib: Arc<SkiaLibrary>,
    font: SkFont,
    face: Arc<SkiaFontFace>,
    size: f32,
    metrics: sys::sk_fontmetrics_t,
}

impl SkiaFont {
    pub(crate) fn new(
        lib: Arc<SkiaLibrary>,
        face: Arc<SkiaFontFace>,
        size: f32,
    ) -> Result<Self, GfxError> {
        let font = SkFont::new(&lib, face.raw_typeface(), size)?;
        // Uno SkiaFontProvider.CreateSKFont: Edging = TextEdging (Antialias on Windows, Subpixel
        // elsewhere), Subpixel = true; hinting keeps Skia's default for SKFont(typeface, size).
        // SAFETY: font is live; setters configure it.
        unsafe {
            let sk = &lib.sk;
            sk.sk_font_set_edging(
                font.raw(),
                if cfg!(windows) {
                    sys::sk_font_edging_t_ANTIALIAS_SK_FONT_EDGING
                } else {
                    sys::sk_font_edging_t_SUBPIXEL_ANTIALIAS_SK_FONT_EDGING
                },
            );
            sk.sk_font_set_subpixel(font.raw(), true);
            // Deviation (10-04): linear metrics, so Skia's glyph advances are the design advances
            // on every backend. Windows' DirectWrite scaler already reports them; the browser's
            // FreeType scaler under the default kNormal hinting rounds hinted advances to whole
            // pixels (Open Sans 32 "Uno": 23/20/19 instead of 23.328125/19.625/19.25). Layout
            // never reads these (harfrust shapes the runs); rasterization is unchanged.
            sk.sk_font_set_linear_metrics(font.raw(), true);
        }
        // SAFETY: font is live and metrics is a valid output struct.
        let mut metrics: sys::sk_fontmetrics_t = unsafe { std::mem::zeroed() };
        unsafe {
            lib.sk.sk_font_get_metrics(font.raw(), &mut metrics);
        }
        Ok(Self {
            lib,
            font,
            face,
            size,
            metrics,
        })
    }

    pub(crate) fn raw_font(&self) -> *mut sys::sk_font_t {
        self.font.raw()
    }

    fn sk(&self) -> &SkiaDispatch {
        &self.lib.sk
    }
}

impl Font for SkiaFont {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn size(&self) -> f32 {
        self.size
    }

    fn ascent(&self) -> f32 {
        self.metrics.fAscent
    }

    fn descent(&self) -> f32 {
        self.metrics.fDescent
    }

    fn leading(&self) -> f32 {
        self.metrics.fLeading
    }

    fn cap_height(&self) -> f32 {
        self.metrics.fCapHeight
    }

    fn x_height(&self) -> f32 {
        self.metrics.fXHeight
    }

    fn underline_position(&self) -> Option<f32> {
        Some(self.metrics.fUnderlinePosition)
    }

    fn underline_thickness(&self) -> Option<f32> {
        // A font that declares zero has not specified one (Uno SkiaFont.cs:54).
        let t = self.metrics.fUnderlineThickness;
        (t > 0.0).then_some(t)
    }

    fn strikeout_position(&self) -> Option<f32> {
        Some(self.metrics.fStrikeoutPosition)
    }

    fn strikeout_thickness(&self) -> Option<f32> {
        let t = self.metrics.fStrikeoutThickness;
        (t > 0.0).then_some(t)
    }

    fn glyph_advances(&self, glyphs: &[u16]) -> Vec<f32> {
        if glyphs.is_empty() {
            return Vec::new();
        }
        let mut widths = vec![0.0f32; glyphs.len()];
        // SAFETY: font is live; glyphs and widths are valid slices of matching length; a null
        // bounds array and null paint mean "advances only, default paint".
        unsafe {
            self.sk().sk_font_get_widths_bounds(
                self.font.raw(),
                glyphs.as_ptr(),
                glyphs.len() as i32,
                widths.as_mut_ptr(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
        }
        widths
    }

    fn glyph_id(&self, codepoint: u32) -> u16 {
        // SAFETY: font is live; unichar_to_glyph is a pure lookup.
        unsafe {
            self.sk()
                .sk_font_unichar_to_glyph(self.font.raw(), codepoint as i32)
        }
    }

    fn contains_glyph(&self, codepoint: u32) -> bool {
        self.glyph_id(codepoint) != 0
    }

    fn face(&self) -> &dyn FontFace {
        self.face.as_ref()
    }
}
