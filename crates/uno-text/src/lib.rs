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

pub mod unicode_text_icu;
pub mod unicode_text_shaped_text;

pub use unicode_text_icu::{
    BidiParagraph, BidiRun, FlowDirection, bidi_paragraph, bidi_paragraph_with_base,
    grapheme_breaks, is_right_to_left_paragraph, line_breaks, visual_order, word_breaks,
};
pub use unicode_text_shaped_text::{
    SHAPE_SCALE, ShapeRequest, ShapedRun, ShapingFeature, TextDirection, shape,
};
