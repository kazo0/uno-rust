//! `Microsoft.UI.Xaml.Documents.TextFormatting.FontDetails`: a sized font handle, its line
//! metrics and the `TextLineBounds`-constrained baseline/spacing.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/TextFormatting/FontDetails.cs

use std::sync::Arc;

use uno_gfx::{Font, FontFace};

/// `Microsoft.UI.Xaml.TextLineBounds` / WinUI `TextLineBounds`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TextLineBounds {
    /// Unconstrained metrics.
    #[default]
    Full,
    /// Trim the line to the cap height.
    TrimToCapHeight,
    /// Trim the line to the baseline.
    TrimToBaseline,
    /// Tight line bounds (cap height for both baseline and spacing).
    Tight,
}

/// Port of Uno's `FontDetails` record: the backend `Font` handle, its size and horizontal scale.
///
/// Metrics come from the backend font (`sk_font_get_metrics` through `uno_gfx::Font`), never
/// from a separate font parser (RESEARCH Pattern 6).
#[derive(Clone)]
pub struct FontDetails {
    font: Arc<dyn Font>,
    font_size: f32,
    font_scale_x: f32,
}

impl FontDetails {
    /// `FontDetails.Create(IFont, float)`: `FontScaleX = 1.0`.
    pub fn create(font: Arc<dyn Font>, font_size: f32) -> Self {
        Self {
            font,
            font_size,
            font_scale_x: 1.0,
        }
    }

    /// The sized backend font (`FontHandle`).
    pub fn font(&self) -> &dyn Font {
        self.font.as_ref()
    }

    /// A shared handle to the sized backend font.
    pub fn font_handle(&self) -> Arc<dyn Font> {
        Arc::clone(&self.font)
    }

    /// The size-independent face behind the font (`FontHandle.Face`).
    pub fn face(&self) -> &dyn FontFace {
        self.font.face()
    }

    /// The font size in pixels.
    pub fn font_size(&self) -> f32 {
        self.font_size
    }

    /// `FontDetails.FontScaleX`.
    pub fn font_scale_x(&self) -> f32 {
        self.font_scale_x
    }

    /// `FontDetails.LineHeight`: `Descent - Ascent` (ascent is negative above the baseline).
    pub fn line_height(&self) -> f32 {
        self.font.descent() - self.font.ascent()
    }

    /// `CCompositeFontFamily::GetTextLineBoundsMetrics`: the baseline and line spacing for this
    /// font constrained by `text_line_bounds`. `Full` yields the unconstrained metrics.
    pub fn get_text_line_bounds_metrics(&self, text_line_bounds: TextLineBounds) -> (f32, f32) {
        let baseline = -self.font.ascent();
        let line_spacing = self.line_height();
        let cap_height = self.font.cap_height();
        match text_line_bounds {
            TextLineBounds::TrimToCapHeight => (cap_height, line_spacing - baseline + cap_height),
            TextLineBounds::TrimToBaseline => (baseline, baseline),
            TextLineBounds::Tight => (cap_height, cap_height),
            TextLineBounds::Full => (baseline, line_spacing),
        }
    }
}
