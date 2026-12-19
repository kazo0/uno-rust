//! Per-run and per-paragraph text layout inputs.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/RichTextServices/TextRunProperties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/RichTextServices/TextParagraphProperties.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextWrapping.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextTrimming.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/LineStackingStrategy.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/TextAlignment.cs
//!
//! `UnicodeText` consumes these resolved values: in Uno they come from the `Inline` tree
//! (`TextRunProperties`) and the `TextBlock` properties (`TextParagraphProperties`). The
//! `FlowDirection` and `TextLineBounds` types live with the ICU/bidi and font-metrics ports.

use std::cell::Cell;

use uno_gfx::{Color, FontStretch, FontStyle, FontWeight};

use crate::font_details::TextLineBounds;
use crate::unicode_text_icu::FlowDirection;
use crate::unicode_text_shaped_text::ShapingFeature;

/// `TextRunProperties.CharacterSpacingScale`: character spacing is in 1000ths of the em size.
pub const CHARACTER_SPACING_SCALE: f32 = 1000.0;

thread_local! {
    /// The UI thread's OS text scale (`CoreServices.Instance.FontScale`, `UpdateFontScale`).
    static TEXT_SCALE_FACTOR: Cell<f32> = const { Cell::new(1.0) };
    /// The element layer's text-scale invalidation walk (installed from above: `uno-element`
    /// depends on this crate, so it is a plain function pointer, not a direct call).
    static TEXT_SCALE_CHANGED: Cell<Option<fn()>> = const { Cell::new(None) };
}

/// The current text scale factor (default `1.0`, no scaling).
pub fn text_scale_factor() -> f32 {
    TEXT_SCALE_FACTOR.with(Cell::get)
}

/// Sets the OS text scale factor (`CoreServices.Instance.UpdateFontScale`). Non-finite or
/// non-positive values are ignored; values below `1.0` do not shrink text (`scale_font_size`).
/// A change runs [`notify_text_scale_changed`] so live text re-lays out at the new factor.
pub fn set_text_scale_factor(scale: f32) {
    if !(scale.is_finite() && scale > 0.0) {
        return;
    }
    let previous = TEXT_SCALE_FACTOR.with(|cell| cell.replace(scale));
    if previous != scale {
        notify_text_scale_changed();
    }
}

/// Installs the handler [`notify_text_scale_changed`] calls (the element layer's walk over the
/// live roots that invalidates text measure).
pub fn install_text_scale_changed_handler(handler: fn()) {
    TEXT_SCALE_CHANGED.with(|slot| slot.set(Some(handler)));
}

/// Announces a text scale change (WinUI `CCoreServices::UpdateFontScale` dirtying text): runs
/// the installed handler, if any. No borrow is held while it runs.
pub fn notify_text_scale_changed() {
    if let Some(handler) = TEXT_SCALE_CHANGED.with(Cell::get) {
        handler();
    }
}

/// `Microsoft.UI.Xaml.TextWrapping`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TextWrapping {
    /// One line; never wraps (`TextWrapping.NoWrap`).
    #[default]
    NoWrap,
    /// Wraps at any line break opportunity, and mid-word only when a word alone exceeds the line.
    Wrap,
    /// Wraps only at line break opportunities; a word wider than the line overflows whole.
    WrapWholeWords,
}

/// `Microsoft.UI.Xaml.TextTrimming`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TextTrimming {
    /// No trimming.
    #[default]
    None,
    /// Trims at a cluster boundary and appends U+2026.
    CharacterEllipsis,
    /// Trims at a word boundary (line break opportunity) and appends U+2026.
    WordEllipsis,
    /// Leaves glyphs past the available width undrawn.
    Clip,
}

/// `Microsoft.UI.Xaml.LineStackingStrategy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LineStackingStrategy {
    /// `MaxHeight`: the line is as tall as the larger of `LineHeight` and the font height.
    #[default]
    MaxHeight,
    /// `BlockLineHeight`: every line is exactly `LineHeight` tall.
    BlockLineHeight,
    /// `BaselineToBaseline`: WinUI marks it unsupported; Uno implements it in
    /// `UnicodeText.GetLineHeightAndBaselineOffset`.
    BaselineToBaseline,
}

/// `Microsoft.UI.Xaml.TextAlignment`. `Left`/`Right` are physical sides of the unmirrored text
/// box (`TextAlignment.Start`/`End` share the `Left`/`Right` values in WinUI).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TextAlignment {
    /// Centered within the available width.
    Center,
    /// Aligned to the left (start) edge.
    #[default]
    Left,
    /// Aligned to the right (end) edge.
    Right,
    /// Non-last lines are stretched to the available width.
    Justify,
    /// `DetectFromContent`: `UnicodeText` treats it as "no explicit alignment".
    DetectFromContent,
}

/// Formatting properties for one run of text (`RichTextServices.TextRunProperties`).
#[derive(Clone, Debug)]
pub struct TextRunProperties {
    /// Font family name (`FontFamily.Source`), or `None` for the default family.
    pub font_family: Option<String>,
    /// Font size in pixels before text scaling (`Inline.FontSize`).
    pub font_size: f32,
    /// Font weight.
    pub font_weight: FontWeight,
    /// Font stretch.
    pub font_stretch: FontStretch,
    /// Font style.
    pub font_style: FontStyle,
    /// Foreground `#AARRGGBB` color.
    pub foreground: Color,
    /// Character spacing in 1000ths of the em size (`TextElement.CharacterSpacing`).
    pub character_spacing: f32,
    /// OpenType features applied to shaping (Uno's `HarfBuzzShapingOptions` feature list).
    pub features: Vec<ShapingFeature>,
    /// BCP 47 language tag, or `None` to let the shaper guess.
    pub language: Option<String>,
    /// Whether the text scale factor applies to this run (`IsTextScaleFactorEnabled`).
    pub is_text_scale_factor_enabled: bool,
    /// `TextElement.TextDecorations` flags (`Windows.UI.Text.TextDecorations`): `1` underline,
    /// `2` strikethrough.
    pub text_decorations: u32,
}

impl Default for TextRunProperties {
    fn default() -> Self {
        Self {
            font_family: None,
            font_size: 14.0,
            font_weight: FontWeight::NORMAL,
            font_stretch: FontStretch::Normal,
            font_style: FontStyle::Normal,
            foreground: 0xFF00_0000,
            character_spacing: 0.0,
            features: Vec::new(),
            language: None,
            is_text_scale_factor_enabled: true,
            text_decorations: 0,
        }
    }
}

impl TextRunProperties {
    /// `TextRunProperties.EqualsForShaping`: same font, size, spacing and culture (language).
    /// Foreground and decorations do not split shaping.
    pub fn equals_for_shaping(&self, other: &Self) -> bool {
        self.font_family == other.font_family
            && self.font_size == other.font_size
            && self.font_weight == other.font_weight
            && self.font_stretch == other.font_stretch
            && self.font_style == other.font_style
            && self.character_spacing == other.character_spacing
            && self.language == other.language
    }
}

/// Paragraph-level layout properties (`TextParagraphProperties` plus the TextBlock inputs
/// `UnicodeText` reads: wrapping, trimming, MaxLines, LineHeight, alignment and text scale).
#[derive(Clone, Debug)]
pub struct TextParagraphProperties {
    /// `TextBlock.MaxLines`; `0` means unlimited.
    pub max_lines: i32,
    /// `TextBlock.LineHeight` in pixels; `0` means the font's natural line height.
    pub line_height: f32,
    /// `TextBlock.LineStackingStrategy`.
    pub line_stacking_strategy: LineStackingStrategy,
    /// `TextBlock.TextLineBounds`.
    pub text_line_bounds: TextLineBounds,
    /// `FlowDirection` the element was laid out with (not mirrored).
    pub flow_direction: FlowDirection,
    /// `TextBlock.TextAlignment`; `DetectFromContent` is Uno's `null` alignment.
    pub text_alignment: TextAlignment,
    /// `TextBlock.TextWrapping`.
    pub text_wrapping: TextWrapping,
    /// `TextBlock.TextTrimming`.
    pub text_trimming: TextTrimming,
    /// OS text scale factor (`CoreServices.FontScale`); values <= 1.0 do not scale.
    pub text_scale_factor: f32,
    /// `includeTrailingWhitespaceInMeasurement` (true for TextBox-owned blocks).
    pub include_trailing_whitespace_in_measurement: bool,
    /// `TextBlock.DefaultTabStop`; `0` falls back to Uno's 48 px default tab stop.
    pub default_tab_stop: f32,
    /// `TextBlock.AlignmentIncludesTrailingWhitespace`.
    pub alignment_includes_trailing_whitespace: bool,
    /// `UnicodeText`'s `defaultForeground`: the element's Foreground brush, used for glyphs
    /// that belong to no run (the trimming ellipsis).
    pub default_foreground: Color,
}

impl Default for TextParagraphProperties {
    fn default() -> Self {
        Self {
            max_lines: 0,
            line_height: 0.0,
            line_stacking_strategy: LineStackingStrategy::MaxHeight,
            text_line_bounds: TextLineBounds::Full,
            flow_direction: FlowDirection::LeftToRight,
            text_alignment: TextAlignment::Left,
            text_wrapping: TextWrapping::NoWrap,
            text_trimming: TextTrimming::None,
            text_scale_factor: 1.0,
            include_trailing_whitespace_in_measurement: false,
            default_tab_stop: 0.0,
            alignment_includes_trailing_whitespace: false,
            default_foreground: 0xFF00_0000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    thread_local! {
        static CALLS: Cell<u32> = const { Cell::new(0) };
    }

    fn count() {
        CALLS.with(|calls| calls.set(calls.get() + 1));
    }

    #[test]
    fn scale_changes_notify_once_and_invalid_values_are_ignored() {
        install_text_scale_changed_handler(count);
        set_text_scale_factor(1.0);
        CALLS.with(|calls| calls.set(0));

        set_text_scale_factor(1.5);
        assert_eq!(CALLS.with(Cell::get), 1, "a change notifies");
        set_text_scale_factor(1.5);
        assert_eq!(CALLS.with(Cell::get), 1, "the same value does not");
        for invalid in [f32::NAN, f32::INFINITY, 0.0, -2.0] {
            set_text_scale_factor(invalid);
        }
        assert_eq!(CALLS.with(Cell::get), 1, "invalid values are ignored");
        assert_eq!(text_scale_factor(), 1.5);
    }
}
