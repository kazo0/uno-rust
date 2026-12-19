//! Text segmentation, shaping, bidi and layout, porting Uno's UnicodeText pipeline (REND-03).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.ICU.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.ShapedText.cs
//!
//! Shaping: harfrust; segmentation: ICU4X; bidi: unicode-bidi. Font enumeration: fontique,
//! `system` only behind the `system-fonts` feature (D-09, RESEARCH Pitfall 5).

#![forbid(unsafe_code)]

pub mod font_details;
pub mod font_details_cache;
pub mod font_fallback;
pub mod font_source;
pub mod text_run_properties;
pub mod unicode_text;
pub mod unicode_text_icu;
pub mod unicode_text_shaped_text;

pub use font_details::{FontDetails, TextLineBounds};
pub use font_details_cache::{
    get_face, get_font, get_font_for_codepoint, install_font_provider, reset_font_cache,
};
pub use font_source::{
    DEFAULT_FONT_FAMILY, FontSource, ResolvedFont, has_font_source, install_font_source,
    with_font_source,
};
pub use text_run_properties::{
    CHARACTER_SPACING_SCALE, LineStackingStrategy, TextAlignment, TextParagraphProperties,
    TextRunProperties, TextTrimming, TextWrapping, install_text_scale_changed_handler,
    notify_text_scale_changed, set_text_scale_factor, text_scale_factor,
};
pub use unicode_text::{
    SHAPING_CACHE_MAX_ENTRIES, SHAPING_CACHE_MAX_GLYPHS, SYMBOLS_FONT, ShapingCache, TextHighlight,
    TextLineInfo, UnicodeText, scale_font_size,
};
pub use unicode_text_icu::{
    BidiParagraph, BidiRun, FlowDirection, bidi_paragraph, bidi_paragraph_with_base,
    bidi_paragraph_with_initial_levels, grapheme_breaks, is_right_to_left_paragraph, line_breaks,
    visual_order, word_breaks,
};
pub use unicode_text_shaped_text::{
    SHAPE_SCALE, ShapeRequest, ShapedRun, ShapingFeature, TextDirection, shape,
};
