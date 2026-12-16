//! Backend-neutral font handle: layout metrics, glyph coverage and advances, and the raw sfnt
//! bytes the shaper reads (REND-02, REND-03).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IFont.cs
//!
//! Metrics come from the backend font (`sk_font_get_metrics` in the Skia backend), never from a
//! separate font parser: Uno reads `SKFont.Metrics` and a second source changes TextBlock heights
//! (RESEARCH Pattern 6, Pitfall 4).

use std::any::Any;
use std::sync::Arc;

/// `Windows.UI.Text.FontWeight`: 1..=999, 400 is Normal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FontWeight(pub u16);

impl FontWeight {
    pub const NORMAL: Self = Self(400);
    pub const BOLD: Self = Self(700);
}

impl Default for FontWeight {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// `Windows.UI.Text.FontStyle`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FontStyle {
    #[default]
    Normal,
    Oblique,
    Italic,
}

/// `Windows.UI.Text.FontStretch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FontStretch {
    UltraCondensed,
    ExtraCondensed,
    Condensed,
    SemiCondensed,
    #[default]
    Normal,
    SemiExpanded,
    Expanded,
    ExtraExpanded,
    UltraExpanded,
}

/// The size-independent part of a font: one per typeface, shared by every `Font` of that face.
///
/// Port of `SkiaFontFace`'s typeface surface: units-per-em, family identity, glyph lookup, and the
/// font bytes for the shaper (the Rust side of Uno's `SkiaFontFace.ReadTable`/HarfBuzz face).
pub trait FontFace: Any {
    fn as_any(&self) -> &dyn Any;

    /// Design units per em (`sk_typeface_get_units_per_em`).
    fn units_per_em(&self) -> u16;
    /// The typeface's family name, or an empty string when unknown.
    fn family_name(&self) -> String;
    fn weight(&self) -> FontWeight;
    fn style(&self) -> FontStyle;
    fn stretch(&self) -> FontStretch;
    /// The raw sfnt bytes the face was created from, for the text shaper.
    fn bytes(&self) -> Arc<[u8]>;
    /// Design-space variation coordinates of this face's variable-font instance, as
    /// `(big-endian four-byte axis tag, value)`. Empty for static fonts and default instances.
    /// Mirrors `SKTypeface.VariationDesignPosition`, which Uno hands to HarfBuzz (`SetVariations`).
    fn variation_design_position(&self) -> Vec<(u32, f32)> {
        Vec::new()
    }
    /// Maps a Unicode codepoint to a glyph index (0 = `.notdef` / not covered).
    fn glyph_id(&self, codepoint: u32) -> u16;
    /// Whether the face covers `codepoint`.
    fn contains_glyph(&self, codepoint: u32) -> bool {
        self.glyph_id(codepoint) != 0
    }
}

/// Backend font handle: the text layer talks only to this (port of `IFont`).
pub trait Font: Any {
    fn as_any(&self) -> &dyn Any;

    /// Font size in pixels (`SKFont.Size`).
    fn size(&self) -> f32;

    // Metrics in pixels at this font's size, baseline-relative: ascent <= 0 (above the baseline),
    // descent >= 0 (below), so line height = descent - ascent.
    fn ascent(&self) -> f32;
    fn descent(&self) -> f32;
    fn leading(&self) -> f32;
    fn cap_height(&self) -> f32;
    fn x_height(&self) -> f32;
    /// Underline stroke offset from the baseline (positive below).
    fn underline_position(&self) -> Option<f32>;
    /// Underline stroke thickness in pixels; `None` when the font declares zero (unspecified).
    fn underline_thickness(&self) -> Option<f32>;
    /// Strikeout stroke offset from the baseline (negative above).
    fn strikeout_position(&self) -> Option<f32>;
    /// Strikeout stroke thickness in pixels; `None` when the font declares zero (unspecified).
    fn strikeout_thickness(&self) -> Option<f32>;

    /// Horizontal advances in pixels for each glyph at this font's size.
    fn glyph_advances(&self, glyphs: &[u16]) -> Vec<f32>;
    /// Maps a Unicode codepoint to a glyph index (0 = `.notdef`).
    fn glyph_id(&self, codepoint: u32) -> u16;
    /// Whether this font covers `codepoint`.
    fn contains_glyph(&self, codepoint: u32) -> bool;
    /// The size-independent face this font was built from.
    fn face(&self) -> &dyn FontFace;
}
