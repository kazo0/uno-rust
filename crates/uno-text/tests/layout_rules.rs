//! Layout rules that the oracle scene does not isolate (REND-03, plan 03-14 Task 2): wrapping
//! modes, trimming (character/word/clip), MaxLines, line stacking, bidi line reordering, empty and
//! single-character edge cases, and the glyph-run drawing contract.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.ICU.cs
//!
//! Oracle-backed metric equality lives in corpus_metrics.rs; these tests assert the individual
//! rules with explicit expectations.

mod support;

use std::any::Any;

use support::{committed_source, provider};
use uno_gfx::{
    ClipOp, Color, ColorFilter, DrawingSession, EdgeExtend, EffectFilter, Font, FontStretch,
    FontStyle, FontWeight, Geometry, IDENTITY_4X4, Image, ImageSampling, PathInstance, PointF,
    RectF, RoundRect, Shader, StrokeJoin, SizeF,
};
use uno_text::{
    FlowDirection, LineStackingStrategy, SHAPING_CACHE_MAX_ENTRIES, SHAPING_CACHE_MAX_GLYPHS,
    ShapeRequest, ShapingCache, TextAlignment, TextParagraphProperties, TextRunProperties,
    TextTrimming, TextWrapping, UnicodeText, bidi_paragraph, get_face, get_font, grapheme_breaks,
    install_font_provider, line_breaks, reset_font_cache, scale_font_size, shape, visual_order,
};

const FONT_SIZE: f32 = 16.0;

fn setup() -> uno_text::FontSource {
    reset_font_cache();
    install_font_provider(provider());
    committed_source()
}

fn run_properties(family: &str) -> TextRunProperties {
    TextRunProperties {
        font_family: Some(family.to_owned()),
        font_size: FONT_SIZE,
        ..TextRunProperties::default()
    }
}

fn paragraph(wrapping: TextWrapping) -> TextParagraphProperties {
    TextParagraphProperties {
        text_wrapping: wrapping,
        ..TextParagraphProperties::default()
    }
}

fn layout_text(
    source: &mut uno_text::FontSource,
    text: &str,
    family: &str,
    properties: TextParagraphProperties,
    available: SizeF,
) -> (UnicodeText, SizeF) {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut layout = UnicodeText::new(&units, run_properties(family), properties);
    let size = layout.measure(source, available, None);
    (layout, size)
}

fn line_height_of(source: &mut uno_text::FontSource, family: &str) -> f32 {
    get_font(
        source,
        Some(family),
        FONT_SIZE,
        FontWeight::NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("committed font resolves")
    .line_height()
}

#[derive(Clone, Debug)]
struct RecordedRun {
    family: String,
    glyphs: Vec<u16>,
    positions: Vec<PointF>,
    baseline_y: f32,
    color: Color,
}

#[derive(Default)]
struct RecordingSession {
    glyph_runs: Vec<RecordedRun>,
}

impl DrawingSession for RecordingSession {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn total_matrix(&self) -> [f32; 16] {
        IDENTITY_4X4
    }
    fn set_matrix(&mut self, _matrix: &[f32; 16]) {}
    fn concat(&mut self, _matrix: &[f32; 16]) {}
    fn translate(&mut self, _dx: f32, _dy: f32) {}
    fn scale(&mut self, _sx: f32, _sy: f32) {}
    fn save(&mut self) -> i32 {
        0
    }
    fn save_count(&self) -> i32 {
        0
    }
    fn restore(&mut self) {}
    fn restore_to_count(&mut self, _count: i32) {}
    fn save_layer(&mut self) {}
    fn save_layer_alpha(&mut self, _alpha: f32) {}
    fn save_layer_color_filter(&mut self, _filter: &dyn ColorFilter) {}
    fn save_layer_effect(&mut self, _filter: &dyn EffectFilter) {}
    fn save_layer_mask(&mut self) {}
    fn draw_effect_backdrop(&mut self, _filter: &dyn EffectFilter, _opacity: f32) {}
    fn clip_rect(&mut self, _rect: &RectF, _operation: ClipOp) {}
    fn clip_round_rect(&mut self, _round_rect: &RoundRect, _operation: ClipOp) {}
    fn clip_path(&mut self, _geometry: &dyn Geometry, _operation: ClipOp) {}
    fn clear(&mut self, _color: Color) {}
    fn draw_rect_color(&mut self, _rect: &RectF, _color: Color) {}
    fn draw_rect_shader(&mut self, _rect: &RectF, _shader: &dyn Shader) {}
    fn draw_rounded_rect(&mut self, _round_rect: &RoundRect, _color: Color) {}
    fn draw_rounded_rect_border(&mut self, _outer: &RoundRect, _inner: &RoundRect, _color: Color) {}
    fn draw_path(&mut self, _geometry: &dyn Geometry, _color: Color) {}
    fn draw_paths(&mut self, _instances: &[PathInstance], _color: Color) {}
    fn stroke_path(
        &mut self,
        _geometry: &dyn Geometry,
        _color: Color,
        _stroke_width: f32,
        _join: StrokeJoin,
    ) {
    }
    fn draw_line(&mut self, _p0: PointF, _p1: PointF, _color: Color, _stroke_width: f32) {}
    fn draw_shadow(
        &mut self,
        _silhouette: &dyn Geometry,
        _color: Color,
        _sigma_x: f32,
        _sigma_y: f32,
        _additive: bool,
    ) {
    }
    fn draw_glyph_run(
        &mut self,
        font: &dyn Font,
        glyphs: &[u16],
        positions: &[PointF],
        baseline_y: f32,
        color: Color,
    ) {
        self.glyph_runs.push(RecordedRun {
            family: font.face().family_name(),
            glyphs: glyphs.to_vec(),
            positions: positions.to_vec(),
            baseline_y,
            color,
        });
    }
    fn stroke_glyph_run(
        &mut self,
        _font: &dyn Font,
        _glyphs: &[u16],
        _positions: &[PointF],
        _baseline_y: f32,
        _color: Color,
        _stroke_width: f32,
    ) {
    }
    fn draw_image(
        &mut self,
        _image: &dyn Image,
        _src: RectF,
        _dst: RectF,
        _sampling: ImageSampling,
        _opacity: f32,
    ) {
    }
    fn draw_image_tiled(
        &mut self,
        _image: &dyn Image,
        _dst: RectF,
        _extend_x: EdgeExtend,
        _extend_y: EdgeExtend,
        _opacity: f32,
    ) {
    }
    fn draw_image_nine_slice(
        &mut self,
        _image: &dyn Image,
        _center: RectF,
        _dst: RectF,
        _center_hollow: bool,
    ) {
    }
}

#[test]
fn no_wrap_keeps_one_line() {
    let mut source = setup();
    let text = "The quick brown fox jumps over the lazy dog";
    let (layout, size) = layout_text(
        &mut source,
        text,
        "Noto Sans",
        paragraph(TextWrapping::NoWrap),
        SizeF {
            width: 60.0,
            height: f32::INFINITY,
        },
    );
    let lines = layout.lines();
    assert_eq!(lines.len(), 1, "NoWrap keeps one line");
    assert_eq!(lines[0].start, 0);
    assert_eq!(lines[0].end, text.encode_utf16().count());
    assert!(
        size.width > 60.0,
        "an unbreakable line overflows the available width ({} > 60)",
        size.width
    );
}

#[test]
fn wrap_breaks_only_at_opportunities() {
    let mut source = setup();
    let text = "The quick brown fox jumps over the lazy dog";
    let units: Vec<u16> = text.encode_utf16().collect();
    let opportunities = line_breaks(&units);
    let (layout, _) = layout_text(
        &mut source,
        text,
        "Noto Sans",
        paragraph(TextWrapping::Wrap),
        SizeF {
            width: 80.0,
            height: f32::INFINITY,
        },
    );
    let lines = layout.lines();
    assert!(lines.len() >= 3, "the text wraps onto several lines");
    for line in &lines[..lines.len() - 1] {
        assert!(
            opportunities.contains(&line.end),
            "Wrap breaks line at {} which is not an ICU opportunity {opportunities:?}",
            line.end
        );
    }
}

#[test]
fn wrap_whole_words_never_breaks_inside_a_word() {
    let mut source = setup();
    let long_word = "Supercalifragilisticexpialidocious";
    let (whole_words, whole_size) = layout_text(
        &mut source,
        long_word,
        "Noto Sans",
        paragraph(TextWrapping::WrapWholeWords),
        SizeF {
            width: 60.0,
            height: f32::INFINITY,
        },
    );
    assert_eq!(
        whole_words.lines().len(),
        1,
        "WrapWholeWords keeps an overlong word whole"
    );
    assert!(whole_size.width > 60.0);

    let (wrap, wrap_size) = layout_text(
        &mut source,
        long_word,
        "Noto Sans",
        paragraph(TextWrapping::Wrap),
        SizeF {
            width: 60.0,
            height: f32::INFINITY,
        },
    );
    assert!(
        wrap.lines().len() > 1,
        "Wrap breaks a word wider than the line"
    );
    assert!(wrap_size.width <= 60.0);

    // A long word between normal words: no line ends inside it.
    let text = "Hello Supercalifragilisticexpialidocious world";
    let units: Vec<u16> = text.encode_utf16().collect();
    let opportunities = line_breaks(&units);
    let (layout, _) = layout_text(
        &mut source,
        text,
        "Noto Sans",
        paragraph(TextWrapping::WrapWholeWords),
        SizeF {
            width: 120.0,
            height: f32::INFINITY,
        },
    );
    let lines = layout.lines();
    assert!(lines.len() >= 3);
    for line in &lines[..lines.len() - 1] {
        assert!(
            opportunities.contains(&line.end),
            "WrapWholeWords ends line at a word boundary ({})",
            line.end
        );
    }
    assert!(
        lines.iter().any(|line| line.width > 120.0),
        "the overlong word overflows its line"
    );
}

#[test]
fn character_ellipsis_cuts_on_a_grapheme_and_shapes_u2026() {
    let mut source = setup();
    let text = "The quick brown fox jumps over the lazy dog";
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut properties = paragraph(TextWrapping::NoWrap);
    properties.text_trimming = TextTrimming::CharacterEllipsis;
    let (layout, size) = layout_text(
        &mut source,
        text,
        "Noto Sans",
        properties,
        SizeF {
            width: 100.0,
            height: f32::INFINITY,
        },
    );
    let lines = layout.lines();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].has_ellipsis, "the overflowing line is trimmed");
    let cut = lines[0].ellipsis_start.expect("ellipsis cluster has a start");
    assert!(
        grapheme_breaks(&units).contains(&cut),
        "CharacterEllipsis cuts at a grapheme boundary ({cut})"
    );
    assert!(
        size.width <= 100.0,
        "the trimmed line fits the available width ({} <= 100)",
        size.width
    );

    let face = get_face(
        &mut source,
        Some("Noto Sans"),
        FontWeight::NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("Noto Sans face");
    let ellipsis_glyph = face.glyph_id(0x2026);
    let mut session = RecordingSession::default();
    layout.draw(&mut session, PointF { x: 0.0, y: 0.0 });
    let last = session.glyph_runs.last().expect("draw emits glyph runs");
    assert_eq!(
        last.glyphs, vec![ellipsis_glyph],
        "the trimmed line ends with U+2026 shaped in the run's font"
    );
    assert_eq!(last.family, "Noto Sans");
}

#[test]
fn word_ellipsis_trims_at_a_word_boundary() {
    let mut source = setup();
    let text = "The quick brown fox jumps over the lazy dog";
    let units: Vec<u16> = text.encode_utf16().collect();
    let opportunities = line_breaks(&units);
    let mut properties = paragraph(TextWrapping::NoWrap);
    properties.text_trimming = TextTrimming::WordEllipsis;
    let (layout, size) = layout_text(
        &mut source,
        text,
        "Noto Sans",
        properties,
        SizeF {
            width: 100.0,
            height: f32::INFINITY,
        },
    );
    let lines = layout.lines();
    assert!(lines[0].has_ellipsis);
    let cut = lines[0].ellipsis_start.expect("ellipsis cluster has a start");
    // Uno places the ellipsis right after the last kept word, folding the trailing whitespace
    // into the trimmed-out part: the cut is either an opportunity or the start of the whitespace
    // that ends at one.
    let at_word_boundary = opportunities.contains(&cut)
        || opportunities
            .iter()
            .copied()
            .find(|&opportunity| opportunity > cut)
            .is_some_and(|opportunity| {
                cut > 0
                    && !(units[cut - 1] as u8 as char).is_whitespace()
                    && (cut..opportunity).all(|index| (units[index] as u8 as char).is_whitespace())
            });
    assert!(
        at_word_boundary,
        "WordEllipsis cuts at a word boundary ({cut}, opportunities {opportunities:?})"
    );
    assert!(size.width <= 100.0);
}

#[test]
fn clip_leaves_glyphs_past_the_edge_undrawn() {
    let mut source = setup();
    let text = "The quick brown fox jumps over the lazy dog";
    let mut clip_props = paragraph(TextWrapping::NoWrap);
    clip_props.text_trimming = TextTrimming::Clip;
    let (clip_layout, _) = layout_text(
        &mut source,
        text,
        "Noto Sans",
        clip_props,
        SizeF {
            width: 80.0,
            height: f32::INFINITY,
        },
    );
    let mut clip_session = RecordingSession::default();
    clip_layout.draw(&mut clip_session, PointF { x: 0.0, y: 0.0 });
    let clip_positions: Vec<f32> = clip_session
        .glyph_runs
        .iter()
        .flat_map(|run| run.positions.iter().map(|position| position.x))
        .collect();
    assert!(!clip_positions.is_empty());
    assert!(
        clip_positions.iter().all(|&x| x < 80.0),
        "Clip leaves every glyph starting past the edge undrawn"
    );

    let (full_layout, _) = layout_text(
        &mut source,
        text,
        "Noto Sans",
        paragraph(TextWrapping::NoWrap),
        SizeF {
            width: 80.0,
            height: f32::INFINITY,
        },
    );
    let mut full_session = RecordingSession::default();
    full_layout.draw(&mut full_session, PointF { x: 0.0, y: 0.0 });
    let full_count: usize = full_session.glyph_runs.iter().map(|run| run.glyphs.len()).sum();
    let clip_count: usize = clip_session.glyph_runs.iter().map(|run| run.glyphs.len()).sum();
    assert!(
        clip_count < full_count,
        "Clip draws fewer glyphs than untrimmed text ({clip_count} < {full_count})"
    );
}

#[test]
fn max_lines_keeps_two_lines_and_trims_the_second() {
    let mut source = setup();
    let text = "The quick brown fox jumps over the lazy dog while the band plays on and on";
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut properties = paragraph(TextWrapping::Wrap);
    properties.text_trimming = TextTrimming::CharacterEllipsis;
    properties.max_lines = 2;
    let (layout, _) = layout_text(
        &mut source,
        text,
        "Noto Sans",
        properties.clone(),
        SizeF {
            width: 120.0,
            height: f32::INFINITY,
        },
    );
    let lines = layout.lines();
    assert_eq!(lines.len(), 2, "MaxLines 2 yields two lines");
    assert!(
        lines[1].has_ellipsis,
        "the last kept line is trimmed with the ellipsis"
    );
    let cut = lines[1].ellipsis_start.expect("cut");
    assert!(
        grapheme_breaks(&units).contains(&cut),
        "the trimmed cut {cut} is on a grapheme boundary"
    );

    let mut no_trim = properties;
    no_trim.text_trimming = TextTrimming::None;
    let (untrimmed, _) = layout_text(
        &mut source,
        text,
        "Noto Sans",
        no_trim,
        SizeF {
            width: 120.0,
            height: f32::INFINITY,
        },
    );
    let untrimmed_lines = untrimmed.lines();
    assert_eq!(untrimmed_lines.len(), 2);
    assert!(
        !untrimmed_lines[1].has_ellipsis,
        "TextTrimming None keeps the second line untrimmed"
    );
}

#[test]
fn block_line_height_and_max_height_stacking() {
    let mut source = setup();
    let source = &mut source;
    let latin = "The quick brown fox jumps over the lazy dog";
    let arabic = "مرحبا بالعالم، هذا نص عربي طويل بما يكفي ليلتف";

    // BlockLineHeight: every line is exactly LineHeight, regardless of the font's own metrics.
    for (text, family) in [(latin, "Noto Sans"), (arabic, "Noto Sans Arabic")] {
        let mut properties = paragraph(TextWrapping::Wrap);
        properties.line_height = 24.0;
        properties.line_stacking_strategy = LineStackingStrategy::BlockLineHeight;
        let (layout, size) = layout_text(
            source,
            text,
            family,
            properties,
            SizeF {
                width: 120.0,
                height: f32::INFINITY,
            },
        );
        let lines = layout.lines();
        assert!(lines.len() >= 2);
        for line in &lines {
            assert_eq!(line.height, 24.0, "BlockLineHeight pitch is exactly 24");
        }
        assert_eq!(size.height, 24.0 * lines.len() as f32);
    }

    // MaxHeight: max(LineHeight, font line height). Noto Sans is shorter than 24 (24 wins);
    // Noto Sans Arabic is taller than 24 (the font height wins).
    let latin_height = line_height_of(source, "Noto Sans");
    assert!(latin_height < 24.0, "Noto Sans line height {latin_height} < 24");
    let mut latin_props = paragraph(TextWrapping::Wrap);
    latin_props.line_height = 24.0;
    latin_props.line_stacking_strategy = LineStackingStrategy::MaxHeight;
    let (latin_layout, _) = layout_text(
        source,
        latin,
        "Noto Sans",
        latin_props,
        SizeF {
            width: 120.0,
            height: f32::INFINITY,
        },
    );
    assert!(latin_layout.lines().iter().all(|line| line.height == 24.0));

    let arabic_height = line_height_of(source, "Noto Sans Arabic");
    assert!(
        arabic_height > 24.0,
        "Noto Sans Arabic line height {arabic_height} > 24"
    );
    let mut arabic_props = paragraph(TextWrapping::Wrap);
    arabic_props.line_height = 24.0;
    arabic_props.line_stacking_strategy = LineStackingStrategy::MaxHeight;
    let (arabic_layout, _) = layout_text(
        source,
        arabic,
        "Noto Sans Arabic",
        arabic_props,
        SizeF {
            width: 120.0,
            height: f32::INFINITY,
        },
    );
    for line in arabic_layout.lines() {
        assert_eq!(
            line.height, arabic_height,
            "MaxHeight uses max(font height, 24)"
        );
    }
}

#[test]
fn rtl_reorder_places_runs_in_visual_order() {
    let mut source = setup();
    let text = "abc مرحبا 123";
    let units: Vec<u16> = text.encode_utf16().collect();
    let bidi = bidi_paragraph(&units, FlowDirection::LeftToRight);
    let order = visual_order(&bidi.levels);
    let visual_position = |logical: usize| {
        order
            .iter()
            .position(|&index| index == logical)
            .expect("logical index in visual order")
    };
    let utf16_offset = |needle: char| {
        units
            .iter()
            .position(|&unit| unit == needle as u16)
            .expect("needle in text")
    };
    let latin_start = utf16_offset('a');
    let arabic_start = utf16_offset('م');
    let digits_start = utf16_offset('1');
    assert!(
        visual_position(latin_start) < visual_position(digits_start)
            && visual_position(digits_start) < visual_position(arabic_start),
        "bidi levels from 03-13 put 123 between abc and مرحبا: order {order:?}"
    );

    let (layout, _) = layout_text(
        &mut source,
        text,
        "Noto Sans",
        paragraph(TextWrapping::NoWrap),
        SizeF {
            width: 800.0,
            height: f32::INFINITY,
        },
    );
    let mut session = RecordingSession::default();
    layout.draw(&mut session, PointF { x: 0.0, y: 0.0 });
    let latin_max_x = session
        .glyph_runs
        .iter()
        .filter(|run| run.family == "Noto Sans")
        .flat_map(|run| run.positions.iter().map(|position| position.x))
        .fold(f32::NEG_INFINITY, f32::max);
    let arabic_min_x = session
        .glyph_runs
        .iter()
        .filter(|run| run.family == "Noto Sans Arabic")
        .flat_map(|run| run.positions.iter().map(|position| position.x))
        .fold(f32::INFINITY, f32::min);
    assert!(
        latin_max_x < arabic_min_x,
        "visual order draws the Latin runs (incl. 123) left of the Arabic run ({latin_max_x} < {arabic_min_x})"
    );
}

#[test]
fn bidi_runs_cover_every_paragraph() {
    // C-CR-01: ubidi_countRuns/ubidi_getVisualRun cover every paragraph, not only the first.
    for (text, expected_len) in [("café\nbar", 8usize), ("a\nب", 3usize)] {
        let units: Vec<u16> = text.encode_utf16().collect();
        assert_eq!(units.len(), expected_len);
        let bidi = bidi_paragraph(&units, FlowDirection::LeftToRight);
        let total: usize = bidi.runs.iter().map(|run| run.length).sum();
        assert_eq!(total, expected_len, "runs cover {text:?}: {:?}", bidi.runs);
        let end = bidi
            .runs
            .iter()
            .map(|run| run.logical_start + run.length)
            .max()
            .expect("at least one run");
        assert_eq!(end, expected_len, "last run ends at the text end for {text:?}");
        if text.starts_with("café") {
            assert!(bidi.visual.contains("bar"), "visual {:?} covers paragraph 2", bidi.visual);
        }
    }
}

#[test]
fn multi_paragraph_non_ascii_measures_and_draws() {
    let mut source = setup();
    let available = SizeF {
        width: 800.0,
        height: f32::INFINITY,
    };
    let glyph_count = |layout: &UnicodeText| {
        let mut session = RecordingSession::default();
        layout.draw(&mut session, PointF { x: 0.0, y: 0.0 });
        session
            .glyph_runs
            .iter()
            .map(|run| run.glyphs.len())
            .sum::<usize>()
    };
    let rtl = TextParagraphProperties {
        flow_direction: FlowDirection::RightToLeft,
        ..paragraph(TextWrapping::NoWrap)
    };
    for (text, first, properties) in [
        ("café\nbar", "café", paragraph(TextWrapping::NoWrap)),
        ("naïve\nمرحبا", "naïve", paragraph(TextWrapping::NoWrap)),
        ("naïve\nمرحبا", "naïve", rtl),
    ] {
        let (layout, _) = layout_text(&mut source, text, "Noto Sans", properties.clone(), available);
        assert_eq!(layout.lines().len(), 2, "{text:?} lays out as two lines");
        let (first_layout, _) =
            layout_text(&mut source, first, "Noto Sans", properties, available);
        assert!(
            glyph_count(&layout) > glyph_count(&first_layout),
            "{text:?} draws glyphs for both paragraphs"
        );
    }
}

#[test]
fn empty_text_measures_to_zero_width_and_one_line() {
    let mut source = setup();
    let height = line_height_of(&mut source, "Noto Sans");
    let units: Vec<u16> = Vec::new();
    let mut layout = UnicodeText::new(
        &units,
        run_properties("Noto Sans"),
        paragraph(TextWrapping::NoWrap),
    );
    let size = layout.measure(
        &mut source,
        SizeF {
            width: 100.0,
            height: f32::INFINITY,
        },
        None,
    );
    assert_eq!(size.width, 0.0, "empty text measures to width 0");
    assert_eq!(
        size.height, height,
        "empty text measures to one line of the default font"
    );
    assert!(layout.lines().is_empty());
}

#[test]
fn single_character_measures_to_its_advance_and_one_line() {
    let mut source = setup();
    let height = line_height_of(&mut source, "Noto Sans");
    let units: Vec<u16> = "A".encode_utf16().collect();
    let face = get_face(
        &mut source,
        Some("Noto Sans"),
        FontWeight::NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("Noto Sans face");
    let shaped = shape(
        face.as_ref(),
        &units,
        &ShapeRequest::new(0..units.len(), FONT_SIZE),
    );
    let advance: f32 = shaped.advances.iter().sum();

    let mut layout = UnicodeText::new(
        &units,
        run_properties("Noto Sans"),
        paragraph(TextWrapping::NoWrap),
    );
    let size = layout.measure(
        &mut source,
        SizeF {
            width: 100.0,
            height: f32::INFINITY,
        },
        None,
    );
    assert_eq!(size.width, advance, "single char width is its advance");
    assert_eq!(size.height, height, "single char height is one line");
    let lines = layout.lines();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].end, 1);
}

#[test]
fn draw_emits_glyph_runs_with_run_color() {
    let mut source = setup();
    let color: Color = 0xFF11_2233;
    let run = TextRunProperties {
        foreground: color,
        ..run_properties("Noto Sans")
    };
    let units: Vec<u16> = "Hi".encode_utf16().collect();
    let mut layout = UnicodeText::new(&units, run, paragraph(TextWrapping::NoWrap));
    layout.measure(
        &mut source,
        SizeF {
            width: 100.0,
            height: f32::INFINITY,
        },
        None,
    );
    let mut session = RecordingSession::default();
    layout.draw(&mut session, PointF { x: 5.0, y: 7.0 });
    assert!(!session.glyph_runs.is_empty(), "draw emits draw_glyph_run");
    let mut glyphs: Vec<u16> = Vec::new();
    for recorded in &session.glyph_runs {
        assert_eq!(recorded.color, color, "each run draws in its foreground color");
        assert_eq!(recorded.family, "Noto Sans");
        assert!(recorded.baseline_y > 7.0, "baseline is offset by the line's baseline");
        assert!(
            recorded.positions.iter().all(|position| position.x >= 5.0),
            "glyph positions start at the origin"
        );
        glyphs.extend_from_slice(&recorded.glyphs);
    }
    let face = get_face(
        &mut source,
        Some("Noto Sans"),
        FontWeight::NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("Noto Sans face");
    let expected = shape(
        face.as_ref(),
        &units,
        &ShapeRequest::new(0..units.len(), FONT_SIZE),
    );
    assert_eq!(glyphs, expected.glyphs, "drawn glyphs match the shaped run");
}

#[test]
fn cache_hit_on_remeasure_at_a_new_width() {
    let mut source = setup();
    let text = "The quick brown fox jumps over the lazy dog";
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut cache = ShapingCache::new();
    let mut layout = UnicodeText::new(
        &units,
        run_properties("Noto Sans"),
        paragraph(TextWrapping::Wrap),
    );

    layout.measure(
        &mut source,
        SizeF {
            width: 240.0,
            height: f32::INFINITY,
        },
        Some(&mut cache),
    );
    let shaped_after_first = cache.shape_operations();
    let hits_after_first = cache.hits();
    assert!(shaped_after_first > 0, "the first measure shapes runs");

    layout.measure(
        &mut source,
        SizeF {
            width: 100.0,
            height: f32::INFINITY,
        },
        Some(&mut cache),
    );
    assert_eq!(
        cache.shape_operations(),
        shaped_after_first,
        "re-measuring at a different width re-shapes zero runs"
    );
    assert!(
        cache.hits() > hits_after_first,
        "the second measure is served from the shaped-run cache"
    );
    assert!(layout.lines().len() >= 3, "the narrower width wraps more lines");
}

#[test]
fn cache_bounded_and_font_size_change_reshapes() {
    let mut source = setup();
    let mut cache = ShapingCache::new();
    assert_eq!(SHAPING_CACHE_MAX_ENTRIES, 512, "Uno ShapingCache.MaxEntries");
    assert_eq!(
        SHAPING_CACHE_MAX_GLYPHS,
        64 * 1024,
        "Uno ShapingCache.MaxGlyphs"
    );

    // Changing the font size changes the cache key, so the run is shaped again.
    let units: Vec<u16> = "cache me".encode_utf16().collect();
    let mut layout = UnicodeText::new(
        &units,
        run_properties("Noto Sans"),
        paragraph(TextWrapping::NoWrap),
    );
    let available = SizeF {
        width: 400.0,
        height: f32::INFINITY,
    };
    layout.measure(&mut source, available, Some(&mut cache));
    let shaped_at_16 = cache.shape_operations();
    let larger = TextRunProperties {
        font_size: 24.0,
        ..run_properties("Noto Sans")
    };
    let mut resized = UnicodeText::new(&units, larger, paragraph(TextWrapping::NoWrap));
    resized.measure(&mut source, available, Some(&mut cache));
    assert!(
        cache.shape_operations() > shaped_at_16,
        "a new font size misses the cache and shapes again"
    );
    let shaped_at_24 = cache.shape_operations();
    resized.measure(&mut source, available, Some(&mut cache));
    assert_eq!(cache.shape_operations(), shaped_at_24);

    // Filling the cache past its capacity refuses new entries rather than growing without bound
    // (T-03-32).
    for index in 0..(SHAPING_CACHE_MAX_ENTRIES + 64) {
        let units: Vec<u16> = format!("w{index}").encode_utf16().collect();
        let mut layout = UnicodeText::new(
            &units,
            run_properties("Noto Sans"),
            paragraph(TextWrapping::NoWrap),
        );
        layout.measure(&mut source, available, Some(&mut cache));
    }
    assert!(
        cache.len() <= SHAPING_CACHE_MAX_ENTRIES,
        "cache entries {} stay within capacity {}",
        cache.len(),
        SHAPING_CACHE_MAX_ENTRIES
    );
    assert!(
        cache.glyph_count() <= SHAPING_CACHE_MAX_GLYPHS,
        "cached glyphs {} stay within capacity {}",
        cache.glyph_count(),
        SHAPING_CACHE_MAX_GLYPHS
    );
    assert!(
        cache.rejected() > 0,
        "entries past the capacity are rejected ({} rejected)",
        cache.rejected()
    );
}

#[test]
fn text_scale_factor_scales_font_size_per_uno_formula() {
    // TextScaleHelper.GetScaledFontSize: s_o = s_i + max(-e * ln(s_i) + 18, 0) * (f - 1),
    // with the input capped at 1 and scale factors <= 1.0 leaving the size unchanged.
    let expected = {
        let input = 14.0f64;
        (input + (-std::f64::consts::E * input.ln() + 18.0).max(0.0) * (1.5 - 1.0)) as f32
    };
    assert_eq!(scale_font_size(14.0, 1.5, true), expected);
    assert_eq!(
        scale_font_size(14.0, 1.5, false),
        14.0,
        "disabled leaves the font size unchanged"
    );
    assert_eq!(
        scale_font_size(14.0, 1.0, true),
        14.0,
        "scale factor 1.0 leaves the size unchanged"
    );
    assert_eq!(
        scale_font_size(14.0, 0.8, true),
        14.0,
        "scale factors below 1.0 do not shrink the size"
    );
    assert!(expected > 14.0);

    // Layout: scaling up makes the block larger; disabling leaves it identical to no scaling.
    let mut source = setup();
    let units: Vec<u16> = "Test text".encode_utf16().collect();
    let measure = |source: &mut uno_text::FontSource,
                   factor: f32,
                   enabled: bool,
                   run_size: f32| {
        let run = TextRunProperties {
            font_size: run_size,
            is_text_scale_factor_enabled: enabled,
            ..run_properties("Noto Sans")
        };
        let properties = TextParagraphProperties {
            text_scale_factor: factor,
            ..paragraph(TextWrapping::NoWrap)
        };
        let mut layout = UnicodeText::new(&units, run, properties);
        layout.measure(
            source,
            SizeF {
                width: 400.0,
                height: f32::INFINITY,
            },
            None,
        )
    };
    let unscaled = measure(&mut source, 1.0, true, 14.0);
    let scaled = measure(&mut source, 1.5, true, 14.0);
    let disabled = measure(&mut source, 1.5, false, 14.0);
    assert!(
        scaled.width > unscaled.width && scaled.height > unscaled.height,
        "scale factor 1.5 with IsTextScaleFactorEnabled grows the text: {scaled:?} vs {unscaled:?}"
    );
    assert_eq!(
        disabled, unscaled,
        "disabled text scaling leaves the measured size unchanged"
    );
    let scaled_line_height = line_height_of_scaled(&mut source, 14.0, 1.5);
    assert_eq!(
        scaled.height, scaled_line_height,
        "the scaled block uses the font at the scaled size"
    );
}

fn line_height_of_scaled(source: &mut uno_text::FontSource, font_size: f32, factor: f32) -> f32 {
    let scaled = scale_font_size(font_size, factor, true);
    get_font(
        source,
        Some("Noto Sans"),
        scaled,
        FontWeight::NORMAL,
        FontStretch::Normal,
        FontStyle::Normal,
    )
    .expect("committed font resolves at the scaled size")
    .line_height()
}

/// `UnicodeText.GetRectForIndex` for the three ends that a text box types at: of an empty text, of a
/// line, and behind a last line break.
#[test]
fn the_caret_stands_where_the_next_character_goes() {
    let mut source = setup();
    let default_line = line_height_of(&mut source, "Noto Sans");
    let available = SizeF { width: 200.0, height: f32::INFINITY };
    for (alignment, empty_x) in [(TextAlignment::Left, 0.0), (TextAlignment::Right, 200.0)] {
        let mut caret = |text: &str, index: usize| {
            let properties = TextParagraphProperties { text_alignment: alignment, ..paragraph(TextWrapping::NoWrap) };
            let (layout, size) = layout_text(&mut source, text, "Noto Sans", properties, available);
            let caret = layout.caret_rect(index).expect("a caret for each index");
            (caret, layout.line_bounds(), size)
        };
        let (empty, _, size) = caret("", 0);
        assert_eq!((empty.x, empty.y, empty.height), (empty_x, 0.0, default_line), "{alignment:?}");
        assert_eq!(empty.height, size.height);

        let (end, lines, _) = caret("ab", 2);
        assert_eq!((end.x, end.y, end.height), (lines[0].x + lines[0].width, 0.0, lines[0].height), "{alignment:?}");
        let (start, lines, _) = caret("ab", 0);
        assert_eq!(start.x, lines[0].x);
        // An index behind the text is its end.
        assert_eq!(caret("ab", 9).0, end);

        let (ending, lines, size) = caret("a\r", 2);
        assert_eq!((ending.x, ending.y, ending.height), (empty_x, lines[0].height, default_line), "{alignment:?}");
        assert_eq!(ending.y + ending.height, size.height);
        let (before_break, lines, _) = caret("a\r", 1);
        assert_eq!(before_break.y, 0.0);
        assert!(before_break.x > lines[0].x);
        // The start of a second line with text belongs to that line.
        let (second, lines, _) = caret("a\rb", 2);
        assert_eq!((second.x, second.y), (lines[1].x, lines[1].y));
    }
}

/// On text from right to left the caret stands at the right edge of its character, and behind the
/// last one at the left edge.
#[test]
fn the_caret_of_right_to_left_text_moves_to_the_left() {
    let mut source = setup();
    let available = SizeF { width: 200.0, height: f32::INFINITY };
    let mut layout = |text: &str| {
        let properties =
            TextParagraphProperties { flow_direction: FlowDirection::RightToLeft, ..paragraph(TextWrapping::NoWrap) };
        layout_text(&mut source, text, "Noto Sans Arabic", properties, available).0
    };
    let word = layout("\u{0628}\u{062A}");
    let line = word.line_bounds()[0];
    let x = |index| word.caret_rect(index).expect("caret").x;
    assert!((x(0) - (line.x + line.width)).abs() < 0.01, "{} {line:?}", x(0));
    assert!(x(1) < x(0) && x(1) > x(2));
    assert!((x(2) - line.x).abs() < 0.01, "{} {line:?}", x(2));
    // An empty line begins where the first character goes: at the right edge.
    let first = word.caret_rect(0).expect("caret").x;
    assert_eq!(layout("").caret_rect(0).expect("caret").x, first);
    let ending = layout("\u{0628}\r").caret_rect(2).expect("caret");
    assert_eq!(ending.x, first);
    assert!(ending.y > 0.0);
}

/// Uno `GetIndexAt` (UnicodeText.cs:2412-2447): the empty line behind a last line break is a line.
#[test]
fn a_point_on_the_empty_last_line_is_the_end_of_the_text() {
    let mut source = setup();
    let available = SizeF { width: 200.0, height: f32::INFINITY };
    let (layout, size) = layout_text(&mut source, "ab\r", "Noto Sans", paragraph(TextWrapping::NoWrap), available);
    let line = layout.line_bounds()[0].height;
    assert_eq!(layout.index_at(PointF { x: 0.0, y: line * 0.5 }), 0);
    assert_eq!(layout.index_at(PointF { x: 100.0, y: line * 0.5 }), 2, "in front of the break");
    for y in [line + 1.0, size.height + 5.0] {
        assert_eq!(layout.index_at(PointF { x: 100.0, y }), 3, "{y}");
    }
    assert_eq!(layout.ending_line(), Some(3));
}
