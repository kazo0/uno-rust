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
    FlowDirection, LineStackingStrategy, TextParagraphProperties, TextRunProperties,
    TextTrimming, TextWrapping, UnicodeText, ShapeRequest, bidi_paragraph, get_font,
    get_face, grapheme_breaks, install_font_provider, line_breaks, reset_font_cache, shape,
    visual_order,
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
