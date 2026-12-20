//! TextBlock layout and rendering tests (REND-03): the SPIKE-05 corpus, wrap/trim and inlines
//! oracle comparisons through the public TextBlock element (D-02, D-03), plus the tests
//! translated from Uno's TextBlock suites (D-12).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs

mod support;

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use serde::Deserialize;
use uno_base::Strong;
use uno_element::{
    Border, Bold, Canvas, CollectionError, FontFamily, Inline, InlineCollection, InlineUIContainer,
    Italic, LineBreak, Run, Span, StackPanel, TextBlock, TextHighlighter, TextHighlighterCollection,
    UIElement, UserControl, composition_target,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_CONTROL_ISTEXTSCALEFACTORENABLED,
    PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_TEXTBLOCK_BASELINEOFFSET, PROP_TEXTBLOCK_CHARACTERSPACING, PROP_TEXTBLOCK_FONTFAMILY,
    PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FOREGROUND, PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED,
    PROP_TEXTBLOCK_LINEHEIGHT, PROP_TEXTBLOCK_LINESTACKINGSTRATEGY, PROP_TEXTBLOCK_MAXLINES,
    PROP_TEXTBLOCK_PADDING, PROP_TEXTBLOCK_TEXT, PROP_TEXTBLOCK_TEXTALIGNMENT,
    PROP_TEXTBLOCK_TEXTLINEBOUNDS, PROP_TEXTBLOCK_TEXTTRIMMING, PROP_TEXTBLOCK_TEXTWRAPPING,
    PROP_TEXTELEMENT_CHARACTERSPACING, PROP_TEXTELEMENT_FONTSIZE, PROP_TEXTELEMENT_FOREGROUND,
    PROP_TEXTELEMENT_ISTEXTSCALEFACTORENABLED, PROP_UIELEMENT_VISIBILITY,
};
use uno_props::{DependencyObject, PropertyChange, SolidColorBrush, StructValue, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey};
use uno_text::{set_text_scale_factor, text_scale_factor};
use uno_types::{Color, SizeF, Thickness};

const SCALES: [f32; 2] = [1.0, 1.5];
const FONT_SIZE: f32 = 16.0;
/// The oracle's `TextMeasurePanel.MeasureWidth` for the corpus scene.
const CORPUS_AVAILABLE_WIDTH: f32 = 800.0;

#[derive(Debug, Deserialize)]
struct Scenes {
    cases: Vec<SceneCase>,
}

#[derive(Debug, Deserialize)]
struct SceneCase {
    id: String,
    font: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    utf16: Option<Vec<u16>>,
}

impl SceneCase {
    fn text(&self) -> String {
        match (&self.text, &self.utf16) {
            (Some(text), _) => text.clone(),
            (None, Some(units)) => String::from_utf16_lossy(units),
            (None, None) => panic!("case {} has neither text nor utf16", self.id),
        }
    }
}

fn load_corpus() -> Scenes {
    let path = support::repo_root().join("spikes/s05-text/corpus/scenes.json");
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&raw).expect("scenes.json parses")
}

fn family_of(file: &str) -> &'static str {
    match file {
        "NotoSans-Regular.ttf" => "Noto Sans",
        "NotoSansArabic-Regular.ttf" => "Noto Sans Arabic",
        "NotoSansDevanagari-Regular.ttf" => "Noto Sans Devanagari",
        "NotoSansSC-VF.ttf" => "Noto Sans SC",
        "NotoSansThai-Regular.ttf" => "Noto Sans Thai",
        "NotoColorEmoji-Regular.ttf" => "Noto Color Emoji",
        other => panic!("unknown corpus font {other}"),
    }
}

fn set_family(block: &DependencyObject, family: &str) {
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_FONTFAMILY),
            Value::Object(FontFamily::create(family)),
        )
        .expect("FontFamily");
}

fn set_font_size(block: &DependencyObject, size: f64) {
    block
        .set_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE), Value::F64(size))
        .expect("FontSize");
}

fn set_wrapping(block: &DependencyObject, wrapping: i64) {
    block
        .set_value(PropertyIndex(PROP_TEXTBLOCK_TEXTWRAPPING), Value::Enum(wrapping))
        .expect("TextWrapping");
}

fn set_trimming(block: &DependencyObject, trimming: i64) {
    block
        .set_value(PropertyIndex(PROP_TEXTBLOCK_TEXTTRIMMING), Value::Enum(trimming))
        .expect("TextTrimming");
}

fn set_alignment(block: &DependencyObject, alignment: i64) {
    block
        .set_value(PropertyIndex(PROP_TEXTBLOCK_TEXTALIGNMENT), Value::Enum(alignment))
        .expect("TextAlignment");
}

fn set_flow_direction(block: &DependencyObject, direction: i64) {
    block
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION),
            Value::Enum(direction),
        )
        .expect("FlowDirection");
}

fn set_text(block: &DependencyObject, text: &str) {
    TextBlock::set_text(block, Value::Str(Rc::from(text))).expect("TextBlock.Text");
}

fn set_f64(element: &DependencyObject, property: u32, value: f64) {
    element
        .set_value(PropertyIndex(property), Value::F64(value))
        .expect("f64 property");
}

fn set_i32(element: &DependencyObject, property: u32, value: i32) {
    element
        .set_value(PropertyIndex(property), Value::I32(value))
        .expect("i32 property");
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    element
        .set_value(PropertyIndex(property), Value::Enum(value))
        .expect("enum property");
}

fn set_thickness(element: &DependencyObject, property: u32, thickness: Thickness) {
    element
        .set_value(
            PropertyIndex(property),
            Value::Struct(StructValue::Thickness(thickness)),
        )
        .expect("thickness property");
}

fn uniform_thickness(all: f64) -> Thickness {
    Thickness {
        left: all,
        top: all,
        right: all,
        bottom: all,
    }
}

fn solid(argb: u32) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    let color = Color {
        a: (argb >> 24) as u8,
        r: (argb >> 16) as u8,
        g: (argb >> 8) as u8,
        b: argb as u8,
    };
    brush
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color)),
        )
        .expect("SolidColorBrush.Color");
    brush
}

fn size(width: f32, height: f32) -> SizeF {
    SizeF { width, height }
}

fn block_with_text(text: &str) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    set_family(&block, "Noto Sans");
    set_font_size(&block, f64::from(FONT_SIZE));
    set_text(&block, text);
    block
}

/// Lays `blocks` out in a `measure_panel` of `width` at `scale` and returns the test root.
fn layout_blocks(blocks: &[Strong<DependencyObject>], width: f32, scale: f32) -> support::TestRoot {
    let root = support::TestRoot::new(size(width.max(1.0), 600.0), scale);
    let panel = support::measure_panel::create(width);
    for block in blocks {
        support::measure_panel::add(&panel, block.clone());
    }
    root.set_content(&panel);
    root.layout().expect("layout");
    root
}

fn layout_one(block: &Strong<DependencyObject>, width: f32, scale: f32) -> support::TestRoot {
    layout_blocks(std::slice::from_ref(block), width, scale)
}

fn text_of(block: &DependencyObject) -> String {
    match TextBlock::text(block) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    }
}

fn run(text: &str) -> Strong<DependencyObject> {
    let run = Run::create();
    Run::set_text(&run, text).expect("Run.Text");
    run
}

fn append_inline(collection: &Strong<DependencyObject>, inline: &Strong<DependencyObject>) {
    InlineCollection::append(collection, Value::Object(inline.clone())).expect("append inline");
}

fn inlines_of(block: &DependencyObject) -> Strong<DependencyObject> {
    TextBlock::inlines(block)
}

fn leaf_count(block: &DependencyObject) -> usize {
    let inlines = inlines_of(block);
    let mut count = 0usize;
    let mut stack: Vec<Strong<DependencyObject>> = Vec::new();
    for index in (0..InlineCollection::size(&inlines)).rev() {
        if let Ok(Value::Object(item)) = InlineCollection::get_at(&inlines, index) {
            stack.push(item);
        }
    }
    while let Some(item) = stack.pop() {
        if Span::is_span(&item) {
            let span_inlines = Span::inlines(&item);
            for index in (0..InlineCollection::size(&span_inlines)).rev() {
                if let Ok(Value::Object(child)) = InlineCollection::get_at(&span_inlines, index) {
                    stack.push(child);
                }
            }
        } else {
            count += 1;
        }
    }
    count
}

// --- Oracle comparisons through the element -----------------------------------------------

fn build_corpus_panel(
    cases: &[SceneCase],
    scale: f32,
) -> (support::TestRoot, Vec<Strong<DependencyObject>>) {
    support::measure_panel::clear();
    let root = support::TestRoot::new(size(CORPUS_AVAILABLE_WIDTH, 600.0), scale);
    let panel = support::measure_panel::create(CORPUS_AVAILABLE_WIDTH);
    let mut blocks = Vec::with_capacity(cases.len());
    for case in cases {
        let block = TextBlock::create();
        set_family(&block, family_of(&case.font));
        set_font_size(&block, f64::from(FONT_SIZE));
        set_wrapping(&block, 1);
        set_text(&block, &case.text());
        support::measure_panel::add(&panel, block.clone());
        blocks.push(block);
    }
    root.set_content(&panel);
    root.layout().expect("layout");
    (root, blocks)
}

#[test]
fn textblock_corpus_matches_uno() {
    support::install_committed_fonts();
    let scenes = load_corpus();
    assert_eq!(scenes.cases.len(), 40, "SPIKE-05 corpus case count");

    let mut compared = 0usize;
    let mut mismatches = Vec::new();
    for scale in SCALES {
        let oracle = support::oracle("text-corpus", scale);
        let (_root, blocks) = build_corpus_panel(&scenes.cases, scale);
        for (case, block) in scenes.cases.iter().zip(&blocks) {
            let expected = oracle.node(&case.id);
            let desired = UIElement::desired_size(block);
            compared += 1;
            let expected_desired = [expected.desired[0] as f32, expected.desired[1] as f32];
            if [desired.width, desired.height] != expected_desired {
                mismatches.push(format!(
                    "{} @{scale:.2}: rust [{}, {}] != oracle {expected_desired:?}",
                    case.id, desired.width, desired.height
                ));
            }
        }
    }

    assert_eq!(compared, scenes.cases.len() * SCALES.len());
    assert!(
        mismatches.is_empty(),
        "{} of {compared} TextBlock measurements differ from Uno:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

/// Builds the `textblock-inlines` scene: the same five TextBlocks as
/// `TextBlockScenes.cs` (`TextBlockInlinesScene`).
fn build_inlines_scene() -> Vec<(&'static str, Strong<DependencyObject>)> {
    let mut blocks = Vec::new();

    let runs = TextBlock::create();
    set_family(&runs, "Noto Sans");
    set_font_size(&runs, 16.0);
    let runs_inlines = inlines_of(&runs);
    append_inline(&runs_inlines, &run("Plain "));
    let bold = Bold::create();
    append_inline(&Bold::inlines(&bold), &run("bold"));
    append_inline(&runs_inlines, &bold);
    append_inline(&runs_inlines, &run(" "));
    let italic = Italic::create();
    append_inline(&Italic::inlines(&italic), &run("italic"));
    append_inline(&runs_inlines, &italic);
    append_inline(&runs_inlines, &LineBreak::create());
    append_inline(&runs_inlines, &run("second line"));
    blocks.push(("runs", runs));

    let span_block = TextBlock::create();
    set_family(&span_block, "Noto Sans");
    set_font_size(&span_block, 16.0);
    let span_inlines = inlines_of(&span_block);
    let big = Span::create();
    set_f64(&big, PROP_TEXTELEMENT_FONTSIZE, 20.0);
    big.set_value(
        PropertyIndex(PROP_TEXTELEMENT_FOREGROUND),
        Value::Object(solid(0xFFD3_2F2F)),
    )
    .expect("Span.Foreground");
    append_inline(&Span::inlines(&big), &run("Big red "));
    append_inline(&span_inlines, &big);
    let small = Span::create();
    set_f64(&small, PROP_TEXTELEMENT_FONTSIZE, 12.0);
    append_inline(&Span::inlines(&small), &run("small"));
    append_inline(&span_inlines, &small);
    blocks.push(("span", span_block));

    let rtl = block_with_text("Hello مرحبا world مرحبا 123");
    set_wrapping(&rtl, 2);
    set_flow_direction(&rtl, 1);
    blocks.push(("rtl", rtl));

    blocks.push(("fallback", block_with_text("नमस्ते 😀 ok")));

    let spacing = block_with_text("Spaced out");
    set_i32(&spacing, PROP_TEXTBLOCK_CHARACTERSPACING, 50);
    blocks.push(("spacing", spacing));

    blocks
}

#[test]
fn textblock_inlines_matches_uno() {
    support::install_committed_fonts();
    let mut compared = 0usize;
    let mut mismatches = Vec::new();
    for scale in SCALES {
        let oracle = support::oracle("textblock-inlines", scale);
        let blocks = build_inlines_scene();
        let owned: Vec<Strong<DependencyObject>> = blocks.iter().map(|(_, b)| b.clone()).collect();
        let _root = layout_blocks(&owned, 300.0, scale);
        for (name, block) in &blocks {
            let expected = oracle.node(name);
            let desired = UIElement::desired_size(block);
            compared += 1;
            let expected_desired = [expected.desired[0] as f32, expected.desired[1] as f32];
            if [desired.width, desired.height] != expected_desired {
                mismatches.push(format!(
                    "{name} @{scale:.2}: rust [{}, {}] != oracle {expected_desired:?}",
                    desired.width, desired.height
                ));
            }
        }
    }
    assert_eq!(compared, 5 * SCALES.len());
    assert!(
        mismatches.is_empty(),
        "{} of {compared} inline measurements differ from Uno:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

/// The oracle's `TextBlockMultiParagraphScene` (C-CR-01): non-ASCII text across a paragraph break.
fn build_multiparagraph_scene() -> Vec<(&'static str, Strong<DependencyObject>)> {
    let mut blocks = vec![("text_newline", block_with_text("café\nbar"))];

    let accented = TextBlock::create();
    set_family(&accented, "Noto Sans");
    set_font_size(&accented, f64::from(FONT_SIZE));
    let accented_inlines = inlines_of(&accented);
    append_inline(&accented_inlines, &run("naïve"));
    append_inline(&accented_inlines, &LineBreak::create());
    append_inline(&accented_inlines, &run("résumé"));
    blocks.push(("inlines_accented", accented));

    let rtl = TextBlock::create();
    set_family(&rtl, "Noto Sans");
    set_font_size(&rtl, f64::from(FONT_SIZE));
    set_flow_direction(&rtl, 1);
    let rtl_inlines = inlines_of(&rtl);
    append_inline(&rtl_inlines, &run("Hello"));
    append_inline(&rtl_inlines, &LineBreak::create());
    append_inline(&rtl_inlines, &run("مرحبا بالعالم"));
    blocks.push(("inlines_rtl", rtl));

    blocks
}

#[test]
fn textblock_multiparagraph_matches_uno() {
    support::install_committed_fonts();
    let mut compared = 0usize;
    let mut mismatches = Vec::new();
    for scale in SCALES {
        let oracle = support::oracle("textblock-multiparagraph", scale);
        let blocks = build_multiparagraph_scene();
        let owned: Vec<Strong<DependencyObject>> = blocks.iter().map(|(_, b)| b.clone()).collect();
        let _root = layout_blocks(&owned, 300.0, scale);
        for (name, block) in &blocks {
            let expected = oracle.node(name);
            let desired = UIElement::desired_size(block);
            compared += 1;
            let expected_desired = [expected.desired[0] as f32, expected.desired[1] as f32];
            if [desired.width, desired.height] != expected_desired {
                mismatches.push(format!(
                    "{name} @{scale:.2}: rust [{}, {}] != oracle {expected_desired:?}",
                    desired.width, desired.height
                ));
            }
        }
    }
    assert_eq!(compared, 3 * SCALES.len());
    assert!(
        mismatches.is_empty(),
        "{} of {compared} multi-paragraph measurements differ from Uno:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

const WRAP_TRIM_STRINGS: [(&str, &str, &str); 3] = [
    ("latin", "The quick brown fox jumps over the lazy dog", "Noto Sans"),
    (
        "arabic",
        "مرحبا بالعالم، هذا نص عربي طويل بما يكفي ليلتف",
        "Noto Sans Arabic",
    ),
    ("mixed", "Hello مرحبا world مرحبا 123", "Noto Sans"),
];

/// The `text-wrap-trim` oracle cases through TextBlock elements: same names, strings and
/// properties as `TextWrapTrimScene.Build`.
fn wrap_trim_blocks() -> Vec<(String, Strong<DependencyObject>)> {
    let mut cases = Vec::new();
    let wrappings = [(1, "NoWrap"), (2, "Wrap"), (3, "WrapWholeWords")];
    let trimmings = [
        (0, "None"),
        (1, "CharacterEllipsis"),
        (2, "WordEllipsis"),
        (3, "Clip"),
    ];
    for (name, text, family) in WRAP_TRIM_STRINGS {
        for (wrapping, wrapping_name) in wrappings {
            for (trimming, trimming_name) in trimmings {
                let block = TextBlock::create();
                set_family(&block, family);
                set_font_size(&block, 16.0);
                set_wrapping(&block, wrapping);
                set_trimming(&block, trimming);
                set_text(&block, text);
                cases.push((
                    format!("wrap-{wrapping_name}-{trimming_name}-{name}"),
                    block,
                ));
            }
        }

        let block = TextBlock::create();
        set_family(&block, family);
        set_font_size(&block, 16.0);
        set_wrapping(&block, 2);
        set_trimming(&block, 1);
        set_i32(&block, PROP_TEXTBLOCK_MAXLINES, 2);
        set_text(&block, text);
        cases.push((format!("maxlines2-{name}"), block));

        for (strategy, strategy_name) in [(0, "MaxHeight"), (1, "BlockLineHeight")] {
            let block = TextBlock::create();
            set_family(&block, family);
            set_font_size(&block, 16.0);
            set_wrapping(&block, 2);
            set_f64(&block, PROP_TEXTBLOCK_LINEHEIGHT, 24.0);
            set_enum(&block, PROP_TEXTBLOCK_LINESTACKINGSTRATEGY, strategy);
            set_text(&block, text);
            cases.push((format!("lineheight24-{strategy_name}-{name}"), block));
        }

        for (alignment, alignment_name) in [(0, "Center"), (2, "Right"), (3, "Justify")] {
            let block = TextBlock::create();
            set_family(&block, family);
            set_font_size(&block, 16.0);
            set_wrapping(&block, 2);
            set_alignment(&block, alignment);
            set_text(&block, text);
            cases.push((format!("align-{alignment_name}-{name}"), block));
        }

        let block = TextBlock::create();
        set_family(&block, family);
        set_font_size(&block, 16.0);
        set_wrapping(&block, 2);
        set_flow_direction(&block, 1);
        set_text(&block, text);
        cases.push((format!("flow-rtl-{name}"), block));
    }
    cases
}

#[test]
fn textblock_wrap_trim_matches_uno() {
    support::install_committed_fonts();
    let mut compared = 0usize;
    let mut mismatches = Vec::new();
    for scale in SCALES {
        let oracle = support::oracle("text-wrap-trim", scale);
        let cases = wrap_trim_blocks();
        assert_eq!(cases.len(), 57, "wrap/trim scene node count");
        let blocks: Vec<Strong<DependencyObject>> =
            cases.iter().map(|(_, block)| block.clone()).collect();
        let _root = layout_blocks(&blocks, 120.0, scale);
        for (name, block) in &cases {
            let expected = oracle.node(name);
            let desired = UIElement::desired_size(block);
            compared += 1;
            let expected_desired = [expected.desired[0] as f32, expected.desired[1] as f32];
            if [desired.width, desired.height] != expected_desired {
                mismatches.push(format!(
                    "{name} @{scale:.2}: rust [{}, {}] != oracle {expected_desired:?}",
                    desired.width, desired.height
                ));
            }
        }
    }
    assert_eq!(compared, 57 * SCALES.len());
    assert!(
        mismatches.is_empty(),
        "{} of {compared} wrap/trim measurements differ from Uno:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

// --- Inline behaviour ---------------------------------------------------------------------

#[test]
fn text_replaces_inlines() {
    support::install_committed_fonts();
    let block = TextBlock::create();
    set_text(&block, "Hello");
    let inlines = inlines_of(&block);
    assert_eq!(InlineCollection::size(&inlines), 1, "Text creates one Run");
    let Value::Object(first) = InlineCollection::get_at(&inlines, 0).expect("first inline") else {
        panic!("first inline is an object");
    };
    assert!(Run::is_run(&first), "the single inline is a Run");
    assert_eq!(Run::text(&first), "Hello");
    assert_eq!(text_of(&block), "Hello");

    let extra = run(" world");
    InlineCollection::append(&inlines, Value::Object(extra)).expect("append run");
    assert_eq!(text_of(&block), "Hello world", "editing Inlines updates Text");
    assert_eq!(InlineCollection::size(&inlines), 2);

    set_text(&block, "Replaced");
    assert_eq!(
        InlineCollection::size(&inlines),
        1,
        "setting Text replaces Inlines with one Run"
    );
    let Value::Object(first) = InlineCollection::get_at(&inlines, 0).expect("first inline") else {
        panic!("first inline is an object");
    };
    assert_eq!(Run::text(&first), "Replaced");
    assert_eq!(text_of(&block), "Replaced");
}

#[test]
fn empty_textblock_measures_zero_width_and_one_line() {
    support::install_committed_fonts();
    let empty = TextBlock::create();
    set_family(&empty, "Noto Sans");
    set_font_size(&empty, 16.0);
    set_text(&empty, "");

    let null_text = TextBlock::create();
    set_family(&null_text, "Noto Sans");
    set_font_size(&null_text, 16.0);
    TextBlock::set_text(&null_text, Value::Null).expect("null Text");

    let letter = block_with_text("A");
    let padded = TextBlock::create();
    set_family(&padded, "Noto Sans");
    set_font_size(&padded, 16.0);
    set_thickness(&padded, PROP_TEXTBLOCK_PADDING, uniform_thickness(4.0));
    set_text(&padded, "");

    layout_blocks(&[empty.clone(), null_text.clone(), letter.clone(), padded.clone()], 200.0, 1.0);

    let empty_size = UIElement::desired_size(&empty);
    let letter_size = UIElement::desired_size(&letter);
    assert_eq!(empty_size.width, 0.0, "empty TextBlock width is 0");
    assert_eq!(
        empty_size.height, letter_size.height,
        "empty TextBlock height is one line"
    );
    assert!(empty_size.height > 0.0);
    assert_eq!(
        UIElement::desired_size(&null_text),
        empty_size,
        "null Text measures like empty"
    );
    let padded_size = UIElement::desired_size(&padded);
    assert_eq!(padded_size.width, 8.0, "width is padding only");
    assert_eq!(
        padded_size.height,
        empty_size.height + 8.0,
        "height is one line plus padding"
    );
}

#[test]
fn run_foreground_change_records_without_remeasuring() {
    support::install_committed_fonts();
    let root = support::TestRoot::new(size(300.0, 100.0), 1.0);
    let block = block_with_text("Hello");
    set_font_size(&block, 16.0);
    root.set_content(&block);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");

    composition_target::frame(&root.content_root(), &factory, 0).expect("first frame");
    assert_eq!(root.content_root().recorded_element_count(), 1);
    composition_target::frame(&root.content_root(), &factory, 16_666_667).expect("second frame");
    assert_eq!(root.content_root().recorded_element_count(), 0);

    let inlines = inlines_of(&block);
    let Value::Object(first_run) = InlineCollection::get_at(&inlines, 0).expect("first inline") else {
        panic!("first inline is an object");
    };
    first_run
        .set_value(
            PropertyIndex(PROP_TEXTELEMENT_FOREGROUND),
            Value::Object(solid(0xFFFF_0000)),
        )
        .expect("Run.Foreground");
    assert!(
        composition_target::layout_is_clean(&root.content_root()),
        "changing a Run's Foreground does not invalidate measure"
    );
    composition_target::frame(&root.content_root(), &factory, 33_333_334).expect("third frame");
    assert_eq!(
        root.content_root().recorded_element_count(),
        1,
        "the TextBlock re-records after a Run foreground change"
    );

    Run::set_text(&first_run, "Hello world").expect("Run.Text");
    assert!(
        !composition_target::layout_is_clean(&root.content_root()),
        "changing a Run's Text invalidates measure"
    );
    composition_target::frame(&root.content_root(), &factory, 50_000_001).expect("fourth frame");
    assert_eq!(root.content_root().recorded_element_count(), 1);
    assert_eq!(text_of(&block), "Hello world");
}

#[test]
fn deep_span_nesting_measures_iteratively() {
    support::install_committed_fonts();
    let block = TextBlock::create();
    set_family(&block, "Noto Sans");
    set_font_size(&block, 16.0);
    let mut current: Strong<DependencyObject> = run("deep");
    for _ in 0..10_000 {
        let span = Span::create();
        append_inline(&Span::inlines(&span), &current);
        current = span;
    }
    append_inline(&inlines_of(&block), &current);
    layout_one(&block, 300.0, 1.0);
    let desired = UIElement::desired_size(&block);
    assert!(desired.width > 0.0, "10,000-deep span nesting measures");
    assert_eq!(text_of(&block), "deep");
}

#[test]
fn implicit_run_inherits_text_decorations_unless_overridden() {
    use uno_meta::tables::{PROP_TEXTBLOCK_TEXTDECORATIONS, PROP_TEXTELEMENT_TEXTDECORATIONS};

    let block = TextBlock::create();
    set_text(&block, "Link");
    let Value::Object(run) = InlineCollection::get_at(&inlines_of(&block), 0).expect("implicit run") else {
        panic!("expected a Run");
    };
    let decorations = PropertyIndex(PROP_TEXTELEMENT_TEXTDECORATIONS);
    let block_decorations = PropertyIndex(PROP_TEXTBLOCK_TEXTDECORATIONS);
    block.set_value(block_decorations, Value::Enum(1)).unwrap();
    assert_eq!(run.get_value(decorations), Value::Enum(1));
    run.set_value(decorations, Value::Enum(0)).unwrap();
    assert_eq!(run.get_value(decorations), Value::Enum(0));
    run.clear_value(decorations).unwrap();
    assert_eq!(run.get_value(decorations), Value::Enum(1));
    block.clear_value(block_decorations).unwrap();
    assert_eq!(run.get_value(decorations), Value::Enum(0));
}

/// `TextFormatting::CreateDefault` (TextFormatting.cpp:124): with no local, style or inherited
/// value, a TextBlock reads the root text formatting's 14px, not the 11px metadata default, and
/// measures one 14px line of the committed font. No theme is installed.
#[test]
fn bare_text_block_font_size_is_14_by_default() {
    support::install_committed_fonts();
    let bare = TextBlock::create();
    set_family(&bare, "Noto Sans");
    set_text(&bare, "Ag");
    let explicit_14 = TextBlock::create();
    set_family(&explicit_14, "Noto Sans");
    set_font_size(&explicit_14, 14.0);
    set_text(&explicit_14, "Ag");
    let explicit_11 = TextBlock::create();
    set_family(&explicit_11, "Noto Sans");
    set_font_size(&explicit_11, 11.0);
    set_text(&explicit_11, "Ag");

    assert_eq!(
        bare.get_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE)),
        Value::F64(14.0),
        "the effective FontSize is the root TextFormatting's 14"
    );
    let run = InlineCollection::get_at(&inlines_of(&bare), 0).expect("implicit run");
    let Value::Object(run) = run else { panic!("run is an object") };
    assert_eq!(
        run.get_value(PropertyIndex(PROP_TEXTELEMENT_FONTSIZE)),
        Value::F64(14.0),
        "the implicit Run inherits 14 through the TextFormatting chain"
    );

    layout_blocks(&[bare.clone(), explicit_14.clone(), explicit_11.clone()], 300.0, 1.0);
    let bare_size = UIElement::desired_size(&bare);
    assert_eq!(bare_size, UIElement::desired_size(&explicit_14), "measures as a 14px line");
    assert!(
        bare_size.height > UIElement::desired_size(&explicit_11).height,
        "taller than an 11px line"
    );
}

// --- Translated Uno tests: Given_TextBlock_ICU.cs ------------------------------------------

#[test]
fn when_latin_text_is_measured() {
    support::install_committed_fonts();
    let block = block_with_text("Hello World");
    layout_one(&block, 300.0, 1.0);
    let desired = UIElement::desired_size(&block);
    assert!(desired.width > 0.0);
    assert!(desired.height > 0.0);
}

#[test]
fn when_arabic_bi_di_text_is_measured() {
    support::install_committed_fonts();
    let block = block_with_text("اللغة العربية");
    layout_one(&block, 300.0, 1.0);
    let desired = UIElement::desired_size(&block);
    assert!(desired.width > 0.0);
    assert!(desired.height > 0.0);
}

#[test]
fn when_hebrew_bi_di_text_is_measured() {
    support::install_committed_fonts();
    let block = block_with_text("שלום עולם");
    layout_one(&block, 300.0, 1.0);
    let desired = UIElement::desired_size(&block);
    assert!(desired.width > 0.0);
    assert!(desired.height > 0.0);
}

#[test]
fn when_mixed_bi_di_text_is_measured() {
    support::install_committed_fonts();
    let block = block_with_text("Hello مرحبا World");
    layout_one(&block, 300.0, 1.0);
    let desired = UIElement::desired_size(&block);
    assert!(desired.width > 0.0);
    assert!(desired.height > 0.0);
}

#[test]
fn when_cjk_text_is_measured() {
    support::install_committed_fonts();
    let block = block_with_text("示例文本");
    layout_one(&block, 300.0, 1.0);
    let desired = UIElement::desired_size(&block);
    assert!(desired.width > 0.0);
    assert!(desired.height > 0.0);
}

#[test]
fn when_thai_text_wraps_using_icu_dictionary_breaker() {
    support::install_committed_fonts();
    const THAI: &str = "นี่คือประโยคภาษาไทยที่ยาวพอสมควรและควรตัดบรรทัดเมื่อถูกจำกัดความกว้าง";
    let single = block_with_text(THAI);
    let wrapped = block_with_text(THAI);
    set_wrapping(&wrapped, 2);
    set_f64(&wrapped, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    layout_blocks(&[single.clone(), wrapped.clone()], 300.0, 1.0);
    let single_height = uielement_height(&single);
    let wrapped_height = uielement_height(&wrapped);
    assert!(
        wrapped_height > single_height,
        "Thai text wraps with ICU line breaking: wrapped={wrapped_height}, single={single_height}"
    );
}

fn uielement_height(block: &DependencyObject) -> f32 {
    UIElement::render_size(block).height
}

#[test]
fn when_non_breaking_space_is_not_a_wrap_opportunity() {
    support::install_committed_fonts();
    let with_space = block_with_text("Hello World");
    set_wrapping(&with_space, 3);
    set_f64(&with_space, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    let with_nbsp = block_with_text("Hello\u{00A0}World");
    set_wrapping(&with_nbsp, 3);
    set_f64(&with_nbsp, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    layout_blocks(&[with_space.clone(), with_nbsp.clone()], 300.0, 1.0);
    assert!(
        UIElement::desired_size(&with_nbsp).height < UIElement::desired_size(&with_space).height,
        "NBSP must not be a wrap opportunity"
    );
}

#[test]
fn when_rtl_flow_direction_text_is_measured() {
    support::install_committed_fonts();
    let block = block_with_text("مرحبا بالعالم");
    set_flow_direction(&block, 1);
    layout_one(&block, 300.0, 1.0);
    let desired = UIElement::desired_size(&block);
    assert!(desired.width > 0.0);
    assert!(desired.height > 0.0);
}

// --- Translated Uno tests: Given_TextBlock_TextScaling.cs ---------------------------------

#[test]
fn when_is_text_scale_factor_enabled_default_is_true() {
    let block = TextBlock::create();
    assert_eq!(
        block.get_value(PropertyIndex(PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED)),
        Value::Bool(true)
    );
}

#[test]
fn when_is_text_scale_factor_enabled_can_be_set_false() {
    let block = TextBlock::create();
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED),
            Value::Bool(false),
        )
        .expect("IsTextScaleFactorEnabled");
    assert_eq!(
        block.get_value(PropertyIndex(PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED)),
        Value::Bool(false)
    );
}

#[test]
fn when_control_is_text_scale_factor_enabled_default_is_true() {
    let control = UserControl::create();
    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_ISTEXTSCALEFACTORENABLED)),
        Value::Bool(true)
    );
}

struct ScaleGuard(f32);
impl Drop for ScaleGuard {
    fn drop(&mut self) {
        set_text_scale_factor(self.0);
    }
}

#[test]
fn when_text_scale_factor_enabled_size_is_larger() {
    support::install_committed_fonts();
    let original = text_scale_factor();
    let _guard = ScaleGuard(original);
    set_text_scale_factor(1.5);

    let scaled = block_with_text("Test text");
    set_font_size(&scaled, 14.0);
    scaled
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED),
            Value::Bool(true),
        )
        .expect("enabled");
    let unscaled = block_with_text("Test text");
    set_font_size(&unscaled, 14.0);
    unscaled
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED),
            Value::Bool(false),
        )
        .expect("disabled");
    layout_blocks(&[scaled.clone(), unscaled.clone()], 300.0, 1.0);

    let scaled_size = UIElement::desired_size(&scaled);
    let unscaled_size = UIElement::desired_size(&unscaled);
    assert!(scaled_size.height > unscaled_size.height);
    assert!(scaled_size.width > unscaled_size.width);
}

#[test]
fn when_text_scale_factor_disabled_no_scaling() {
    support::install_committed_fonts();
    let original = text_scale_factor();
    let _guard = ScaleGuard(original);
    set_text_scale_factor(1.5);

    let block = block_with_text("Test text");
    set_font_size(&block, 14.0);
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED),
            Value::Bool(false),
        )
        .expect("disabled");
    let root = layout_one(&block, 300.0, 1.0);
    let size_with_scale_disabled = UIElement::desired_size(&block);

    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED),
            Value::Bool(true),
        )
        .expect("enabled");
    root.layout().expect("relayout");
    let size_with_scale_enabled = UIElement::desired_size(&block);
    assert!(size_with_scale_enabled.height > size_with_scale_disabled.height);
}

#[test]
fn when_is_text_scale_factor_enabled_propagates_to_inlines() {
    support::install_committed_fonts();
    let original = text_scale_factor();
    let _guard = ScaleGuard(original);
    set_text_scale_factor(1.5);

    let scaled = block_with_text("Test text");
    set_font_size(&scaled, 14.0);
    let unscaled = block_with_text("Test text");
    set_font_size(&unscaled, 14.0);
    unscaled
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED),
            Value::Bool(false),
        )
        .expect("disabled");
    layout_blocks(&[scaled.clone(), unscaled.clone()], 300.0, 1.0);

    let scaled_inlines = inlines_of(&scaled);
    let unscaled_inlines = inlines_of(&unscaled);
    assert!(InlineCollection::size(&scaled_inlines) > 0);
    assert!(InlineCollection::size(&unscaled_inlines) > 0);
    let Value::Object(unscaled_run) =
        InlineCollection::get_at(&unscaled_inlines, 0).expect("inline")
    else {
        panic!("inline is an object");
    };
    assert_eq!(
        unscaled_run.get_value(PropertyIndex(PROP_TEXTELEMENT_ISTEXTSCALEFACTORENABLED)),
        Value::Bool(false),
        "the Run inherits IsTextScaleFactorEnabled=false"
    );
    assert!(
        UIElement::desired_size(&scaled).height > UIElement::desired_size(&unscaled).height
    );
}

// --- Translated Uno tests: UnitTests Given_TextBlock.cs -----------------------------------

thread_local! {
    static OBSERVED_TEXTS: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_text_change(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    // SAFETY: the dispatcher passes a live PropertyChange for the duration of the call.
    let change = unsafe { &*change };
    OBSERVED_TEXTS.with(|texts| texts.borrow_mut().push(change.new_value.clone()));
}

#[test]
fn when_nested_inline_change_publishes_final_tree() {
    support::install_committed_fonts();
    OBSERVED_TEXTS.with(|texts| texts.borrow_mut().clear());
    let block = TextBlock::create();
    let span = Span::create();
    append_inline(&inlines_of(&block), &span);
    assert_eq!(leaf_count(&block), 0);
    block.register_property_changed_callback(
        PropertyIndex(PROP_TEXTBLOCK_TEXT),
        record_text_change,
        std::ptr::null_mut(),
    );

    append_inline(&Span::inlines(&span), &run("final tree"));

    assert_eq!(text_of(&block), "final tree");
    assert_eq!(leaf_count(&block), 1);
    OBSERVED_TEXTS.with(|texts| {
        let texts = texts.borrow();
        assert!(
            texts
                .last()
                .is_some_and(|value| matches!(value, Value::Str(text) if text.as_ref() == "final tree")),
            "the Text change callback observed the final tree: {texts:?}"
        );
    });
}

#[test]
fn when_changing_foreground_property() {
    let block = TextBlock::create();
    let red = solid(0xFFFF_0000);
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_FOREGROUND),
            Value::Object(red.clone()),
        )
        .expect("Foreground");
    let Value::Object(current) = block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)) else {
        panic!("Foreground is an object");
    };
    assert!(current.ptr_eq(&red));

    block
        .set_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND), Value::Null)
        .expect("null Foreground");
    assert_eq!(
        block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        Value::Null
    );

    let alice_blue = solid(0xFFF0_F8FF);
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_FOREGROUND),
            Value::Object(alice_blue.clone()),
        )
        .expect("Foreground");
    let Value::Object(current) = block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)) else {
        panic!("Foreground is an object");
    };
    assert!(current.ptr_eq(&alice_blue));
}

// --- Translated Uno tests: RuntimeTests Given_TextBlock.cs --------------------------------

#[test]
fn when_multiline_wrapping_long_word_then_space_then_word() {
    support::install_committed_fonts();
    let block = block_with_text("abcdefghijklmnopqrstuvwxyzabcdefg");
    set_wrapping(&block, 2);
    set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 150.0);
    let root = layout_one(&block, 300.0, 1.0);
    let height = UIElement::render_size(&block).height;
    set_text(&block, "abcdefghijklmnopqrstuvwxyzabcdefg a");
    root.layout().expect("relayout");
    assert_eq!(UIElement::render_size(&block).height, height);
}

#[test]
fn when_multiline_wrapping_word_then_space_then_long_word() {
    support::install_committed_fonts();
    let without_prefix = block_with_text("loooooooooooooooooooooooooooooooooooong");
    set_wrapping(&without_prefix, 2);
    set_f64(&without_prefix, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    let with_prefix = block_with_text("a loooooooooooooooooooooooooooooooooooong");
    set_wrapping(&with_prefix, 2);
    set_f64(&with_prefix, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    layout_blocks(&[without_prefix.clone(), with_prefix.clone()], 300.0, 1.0);
    assert!(
        UIElement::render_size(&with_prefix).height
            > UIElement::render_size(&without_prefix).height
    );
}

#[test]
fn when_multiline_wrapping_leading_spaces() {
    support::install_committed_fonts();
    let block = block_with_text("initial");
    set_wrapping(&block, 2);
    set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 150.0);
    let root = layout_one(&block, 300.0, 1.0);
    let height = UIElement::render_size(&block).height;
    set_text(&block, &" ".repeat(120));
    root.layout().expect("relayout");
    assert_eq!(UIElement::render_size(&block).height, height);
}

#[test]
fn when_multiline_wrapping_text_ends_in_too_many_spaces() {
    support::install_committed_fonts();
    let block = block_with_text("hello world");
    set_wrapping(&block, 2);
    set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 150.0);
    let root = layout_one(&block, 300.0, 1.0);
    let height = UIElement::render_size(&block).height;
    set_text(&block, "mmmmmmmmm               ");
    root.layout().expect("relayout");
    assert_eq!(UIElement::render_size(&block).height, height);
}

#[test]
fn when_text_ends_in_carriage_return() {
    support::install_committed_fonts();
    let plain = block_with_text("text");
    let carriage_return = block_with_text("text\r");
    layout_blocks(&[plain.clone(), carriage_return.clone()], 300.0, 1.0);
    assert!(
        UIElement::render_size(&carriage_return).height
            > UIElement::render_size(&plain).height
    );
}

#[test]
fn when_text_ends_in_carriage_return2() {
    support::install_committed_fonts();
    let empty = TextBlock::create();
    set_family(&empty, "Noto Sans");
    set_font_size(&empty, 16.0);
    let one = block_with_text("\r");
    let two = block_with_text("\r\r");
    let three = block_with_text("\r\r\r");
    layout_blocks(
        &[empty.clone(), one.clone(), two.clone(), three.clone()],
        300.0,
        1.0,
    );
    let h = |block: &DependencyObject| UIElement::render_size(block).height;
    assert!(h(&one) > h(&empty));
    assert!(h(&two) > h(&one));
    assert!(h(&three) > h(&two));
}

#[test]
fn when_text_ends_in_return() {
    support::install_committed_fonts();
    let block = block_with_text("hello world");
    let root = layout_one(&block, 300.0, 1.0);
    let height = UIElement::render_size(&block).height;
    set_text(&block, "hello world\r");
    root.layout().expect("relayout");
    assert!(UIElement::render_size(&block).height > height * 1.5);
}

#[test]
fn when_text_ends_in_line_break() {
    support::install_committed_fonts();
    let plain = block_with_text("text");
    let with_break = TextBlock::create();
    set_family(&with_break, "Noto Sans");
    set_font_size(&with_break, 16.0);
    append_inline(&inlines_of(&with_break), &run("text"));
    append_inline(&inlines_of(&with_break), &LineBreak::create());
    layout_blocks(&[plain.clone(), with_break.clone()], 300.0, 1.0);
    assert!(
        UIElement::render_size(&with_break).height > UIElement::render_size(&plain).height
    );
}

#[test]
fn when_text_ends_in_line_break2() {
    support::install_committed_fonts();
    let empty = TextBlock::create();
    set_family(&empty, "Noto Sans");
    set_font_size(&empty, 16.0);
    let one = TextBlock::create();
    set_family(&one, "Noto Sans");
    set_font_size(&one, 16.0);
    append_inline(&inlines_of(&one), &LineBreak::create());
    let two = TextBlock::create();
    set_family(&two, "Noto Sans");
    set_font_size(&two, 16.0);
    append_inline(&inlines_of(&two), &LineBreak::create());
    append_inline(&inlines_of(&two), &LineBreak::create());
    let three = TextBlock::create();
    set_family(&three, "Noto Sans");
    set_font_size(&three, 16.0);
    append_inline(&inlines_of(&three), &LineBreak::create());
    append_inline(&inlines_of(&three), &LineBreak::create());
    append_inline(&inlines_of(&three), &LineBreak::create());
    layout_blocks(
        &[empty.clone(), one.clone(), two.clone(), three.clone()],
        300.0,
        1.0,
    );
    let h = |block: &DependencyObject| UIElement::render_size(block).height;
    assert!(h(&one) > h(&empty));
    assert!(h(&two) > h(&one));
    assert!(h(&three) > h(&two));
}

#[test]
fn check_actual_width_after_measure() {
    support::install_committed_fonts();
    let block = block_with_text("Some text");
    layout_one(&block, 1000.0, 1.0);
    let desired = UIElement::desired_size(&block);
    assert!(desired.width > 0.0);
    assert!(desired.height > 0.0);
    let render = UIElement::render_size(&block);
    assert!(render.width > 0.0);
    assert!(render.height > 0.0);
}

#[test]
fn check_actual_width_after_measure_collapsed() {
    support::install_committed_fonts();
    let block = block_with_text("Some text");
    set_enum(&block, PROP_UIELEMENT_VISIBILITY, 1);
    layout_one(&block, 1000.0, 1.0);
    assert_eq!(UIElement::desired_size(&block), SizeF::default());
    assert_eq!(UIElement::render_size(&block), SizeF::default());
}

#[test]
fn when_null_font_family() {
    support::install_committed_fonts();
    let block = block_with_text("Some text");
    block
        .set_value(PropertyIndex(PROP_TEXTBLOCK_FONTFAMILY), Value::Null)
        .expect("null FontFamily");
    layout_one(&block, 1000.0, 1.0);
    assert!(UIElement::desired_size(&block).width > 0.0);
}

#[test]
fn check_single_character_run_with_wrapping_constrained() {
    support::install_committed_fonts();
    let block = TextBlock::create();
    set_wrapping(&block, 2);
    set_font_size(&block, 16.0);
    set_i32(&block, PROP_TEXTBLOCK_CHARACTERSPACING, 18);
    let single = run("\u{E72B}");
    set_f64(&single, PROP_TEXTELEMENT_FONTSIZE, 16.0);
    set_i32(&single, PROP_TEXTELEMENT_CHARACTERSPACING, 18);
    append_inline(&inlines_of(&block), &single);

    let border = Border::create();
    set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
    set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    Border::set_child(&border, Some(&block)).expect("Child");
    let root = support::TestRoot::new(size(200.0, 200.0), 1.0);
    root.set_content(&border);
    root.layout().expect("layout");

    let desired = UIElement::desired_size(&block);
    assert_ne!(desired.width, 0.0);
    assert_ne!(desired.height, 0.0);
    let render = UIElement::render_size(&block);
    assert_ne!(render.width, 0.0);
    assert_ne!(render.height, 0.0);
}

#[test]
fn when_inlines_transitively_change() {
    support::install_committed_fonts();
    let root = support::TestRoot::new(size(300.0, 100.0), 1.0);
    let block = TextBlock::create();
    set_family(&block, "Noto Sans");
    set_font_size(&block, 16.0);
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_FOREGROUND),
            Value::Object(solid(0xFFFF_0000)),
        )
        .expect("Foreground");
    root.set_content(&block);
    root.layout().expect("initial layout");

    let span = Span::create();
    append_inline(&inlines_of(&block), &span);
    append_inline(&Span::inlines(&span), &run("ABCDEFGHIJK"));
    root.layout().expect("relayout");

    assert_eq!(text_of(&block), "ABCDEFGHIJK");
    assert_eq!(leaf_count(&block), 1);
    assert!(UIElement::desired_size(&block).width > 0.0);
}

#[test]
fn when_moved_then_recording_is_kept_and_text_change_re_records() {
    support::install_committed_fonts();
    let root = support::TestRoot::new(size(300.0, 100.0), 1.0);
    let canvas = Canvas::create();
    let block = block_with_text("ABC");
    set_font_size(&block, 30.0);
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_FOREGROUND),
            Value::Object(solid(0xFF00_0000)),
        )
        .expect("Foreground");
    support::append_child(&canvas, &block);
    root.set_content(&canvas);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");

    composition_target::frame(&root.content_root(), &factory, 0).expect("first frame");
    // The text and the canvas (a panel records its Background, plan 03-20).
    assert_eq!(root.content_root().recorded_element_count(), 2);

    set_f64(&block, uno_meta::tables::PROP_CANVAS_LEFT, 150.0);
    composition_target::frame(&root.content_root(), &factory, 16_666_667).expect("move frame");
    assert_eq!(
        root.content_root().recorded_element_count(),
        0,
        "a move replays the recording instead of re-recording it"
    );

    set_text(&block, "ABCD");
    composition_target::frame(&root.content_root(), &factory, 33_333_334).expect("text frame");
    assert_eq!(
        root.content_root().recorded_element_count(),
        1,
        "new text is re-recorded"
    );
}

#[test]
fn when_text_set_while_collapsed_then_laid_out_and_drawn_once_visible() {
    support::install_committed_fonts();
    let root = support::TestRoot::new(size(300.0, 100.0), 1.0);
    let block = block_with_text("ABC");
    root.set_content(&block);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    composition_target::frame(&root.content_root(), &factory, 0).expect("first frame");
    assert_eq!(root.content_root().recorded_element_count(), 1);

    set_enum(&block, PROP_UIELEMENT_VISIBILITY, 1);
    composition_target::frame(&root.content_root(), &factory, 16_666_667).expect("collapsed");
    set_text(&block, "ABCDEFGHIJKL");
    composition_target::frame(&root.content_root(), &factory, 33_333_334).expect("collapsed text");
    assert_eq!(
        UIElement::desired_size(&block),
        SizeF::default(),
        "a collapsed block is not laid out"
    );

    set_enum(&block, PROP_UIELEMENT_VISIBILITY, 0);
    composition_target::frame(&root.content_root(), &factory, 50_000_001).expect("visible");
    assert_eq!(root.content_root().recorded_element_count(), 1);
    assert!(
        UIElement::render_size(&block).width > 12.0 * 3.0,
        "laid out with the new text (width {})",
        UIElement::render_size(&block).width
    );
}

#[test]
fn when_text_wrapping_changed() {
    support::install_committed_fonts();
    let block = block_with_text(
        "This is Long Text! This is Long Text! This is Long Text! This is Long Text! This is Long Text! This is Long Text! ",
    );
    set_wrapping(&block, 2);
    let stack = uno_element::StackPanel::create();
    set_f64(&stack, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::append_child(&stack, &block);
    let root = support::TestRoot::new(size(200.0, 400.0), 1.0);
    root.set_content(&stack);
    root.layout().expect("layout");
    let height1 = UIElement::render_size(&block).height;
    set_wrapping(&block, 1);
    root.layout().expect("relayout");
    let height2 = UIElement::render_size(&block).height;
    assert_ne!(height1, height2);
}

#[test]
fn when_text_wrapped_at_line_break() {
    support::install_committed_fonts();
    let with_break = block_with_text("Line1 Line2\r\nLine3");
    set_wrapping(&with_break, 2);
    set_f64(&with_break, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    let without_break = block_with_text("Line1 Line2 Line3");
    set_wrapping(&without_break, 2);
    set_f64(&without_break, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    layout_blocks(&[with_break.clone(), without_break.clone()], 300.0, 1.0);
    assert_eq!(
        UIElement::desired_size(&with_break).height,
        UIElement::desired_size(&without_break).height
    );
}

#[test]
fn when_empty_text_block_measure() {
    support::install_committed_fonts();
    let block = block_with_text("");
    layout_one(&block, 200.0, 1.0);
    let desired = UIElement::desired_size(&block);
    assert_eq!(desired.width, 0.0);
    assert!(desired.height > 0.0);
}

#[test]
fn when_empty_text_block_line_height_override() {
    support::install_committed_fonts();
    let block = block_with_text("");
    set_f64(&block, PROP_TEXTBLOCK_LINEHEIGHT, 100.0);
    layout_one(&block, 200.0, 1.0);
    let desired = UIElement::desired_size(&block);
    assert_eq!(desired.width, 0.0);
    assert_eq!(desired.height, 100.0);
}

#[test]
fn when_empty_text_blocks_stacked() {
    support::install_committed_fonts();
    let stack = uno_element::StackPanel::create();
    let mut children = Vec::new();
    for _ in 0..3 {
        let block = block_with_text("");
        support::append_child(&stack, &block);
        children.push(block);
    }
    let middle = block_with_text("Some text");
    support::append_child(&stack, &middle);
    children.push(middle);
    for _ in 0..3 {
        let block = block_with_text("");
        support::append_child(&stack, &block);
        children.push(block);
    }
    let root = support::TestRoot::new(size(300.0, 400.0), 1.0);
    root.set_content(&stack);
    root.layout().expect("layout");

    let mut previous_y = -1.0f32;
    for child in &children {
        assert!(UIElement::desired_size(child).height > 0.0);
        let y = UIElement::layout_offset(child).y;
        assert!(y > previous_y, "children stack downward: {y} > {previous_y}");
        previous_y = y;
    }
}

#[test]
fn when_text_contains_tabs_does_not_throw() {
    support::install_committed_fonts();
    let block = block_with_text(
        "public class Program {\n\tpublic static void Main(string[] args) {\n\t\tConsole.WriteLine(\"Hello, World!\");\n\t}\n}",
    );
    layout_one(&block, 300.0, 1.0);
    assert!(UIElement::desired_size(&block).height > 0.0);
}

#[test]
fn when_text_line_bounds_trims_line_height() {
    support::install_committed_fonts();
    let full = block_with_text("Bounds");
    set_font_size(&full, 24.0);
    set_enum(&full, PROP_TEXTBLOCK_TEXTLINEBOUNDS, 0);
    let trim_to_baseline = block_with_text("Bounds");
    set_font_size(&trim_to_baseline, 24.0);
    set_enum(&trim_to_baseline, PROP_TEXTBLOCK_TEXTLINEBOUNDS, 2);
    let tight = block_with_text("Bounds");
    set_font_size(&tight, 24.0);
    set_enum(&tight, PROP_TEXTBLOCK_TEXTLINEBOUNDS, 3);
    layout_blocks(
        &[full.clone(), trim_to_baseline.clone(), tight.clone()],
        300.0,
        1.0,
    );
    let h = |block: &DependencyObject| UIElement::render_size(block).height;
    assert!(h(&tight) > 0.0);
    assert!(h(&trim_to_baseline) < h(&full));
    assert!(h(&tight) < h(&trim_to_baseline));
}

// --- Translated Uno tests: Given_TextBlock_ShapingCache.skia.cs ---------------------------

const SENTENCE: &str =
    "The quick brown fox jumps over the lazy dog. Pack my box with five dozen liquor jugs.";

#[test]
fn when_width_changes_layout_matches_a_fresh_layout() {
    support::install_committed_fonts();
    let block = block_with_text(SENTENCE);
    set_wrapping(&block, 2);
    set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    let root = layout_one(&block, 400.0, 1.0);
    let initial_height = UIElement::desired_size(&block).height;

    for width in [300.0_f64, 120.0, 60.0, 250.0, 400.0] {
        set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, width);
        root.layout().expect("relayout");
        let fresh = block_with_text(SENTENCE);
        set_wrapping(&fresh, 2);
        set_f64(&fresh, PROP_FRAMEWORKELEMENT_WIDTH, width);
        layout_one(&fresh, 400.0, 1.0);
        assert_eq!(
            UIElement::desired_size(&block),
            UIElement::desired_size(&fresh),
            "resized layout matches a fresh layout at width {width}"
        );
    }

    set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    root.layout().expect("relayout");
    assert!(UIElement::desired_size(&block).height > initial_height);
}

#[test]
fn when_a_run_is_added_text_is_shaped_again() {
    support::install_committed_fonts();
    let block = block_with_text("Hello");
    let root = layout_one(&block, 300.0, 1.0);
    let width = UIElement::desired_size(&block).width;
    append_inline(&inlines_of(&block), &run(", world"));
    root.layout().expect("relayout");
    assert!(UIElement::desired_size(&block).width > width);
}

#[test]
fn when_width_changes_text_is_not_shaped_again() {
    support::install_committed_fonts();
    let block = block_with_text(SENTENCE);
    set_wrapping(&block, 2);
    set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    let root = layout_one(&block, 400.0, 1.0);
    let initial_height = UIElement::desired_size(&block).height;
    set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    root.layout().expect("relayout");
    assert!(UIElement::desired_size(&block).height > initial_height);
}

// --- TextHighlighters (Given_TextBlock.cs) ------------------------------------------------

/// A rendered frame cropped to one element: RGBA8 rows of `width` pixels.
struct Shot {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Shot {
    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let index = ((y * self.width + x) * 4) as usize;
        [
            self.rgba[index],
            self.rgba[index + 1],
            self.rgba[index + 2],
            self.rgba[index + 3],
        ]
    }

    /// Whether any pixel in `[x0, x1) x [y0, y1)` is within `tolerance` of `argb`.
    fn has_color(&self, (x0, y0, x1, y1): (u32, u32, u32, u32), argb: u32, tolerance: i32) -> bool {
        let expected = [
            (argb >> 16) as u8,
            (argb >> 8) as u8,
            argb as u8,
            (argb >> 24) as u8,
        ];
        (y0..y1.min(self.height)).any(|y| {
            (x0..x1.min(self.width)).any(|x| {
                self.pixel(x, y)
                    .iter()
                    .zip(expected)
                    .all(|(a, e)| (i32::from(*a) - i32::from(e)).abs() <= tolerance)
            })
        })
    }

    /// Uno `GetRedInk`: the leftmost and rightmost red-ish columns in rows `[top, bottom)`.
    fn red_ink(&self, top: u32, bottom: u32) -> (i64, i64) {
        let (mut left, mut right) = (i64::MAX, -1);
        for y in top..bottom.min(self.height) {
            for x in 0..self.width {
                let [r, g, b, _] = self.pixel(x, y);
                if r > 180 && g < 120 && b < 120 {
                    left = left.min(i64::from(x));
                    right = right.max(i64::from(x));
                }
            }
        }
        (left, right)
    }
}

/// Lays out and renders `content` at the window origin, cropping to `crop`'s rendered size.
fn render_shot_cropped(
    content: &Strong<DependencyObject>,
    crop: &Strong<DependencyObject>,
    width: f32,
    height: f32,
) -> Shot {
    support::install_committed_fonts();
    let root = support::TestRoot::new(size(width, height), 1.0);
    root.set_content(content);
    root.pump();
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    let (full_width, full_height) = snapshot.size_px;
    let mut target = factory
        .create_software_target(full_width, full_height)
        .expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let full = target.read_pixels();
    let render = UIElement::render_size(crop);
    let crop_width = (render.width.round() as u32).min(full_width);
    let crop_height = (render.height.round() as u32).min(full_height);
    let mut rgba = Vec::with_capacity((crop_width * crop_height * 4) as usize);
    for y in 0..crop_height {
        let start = ((y * full_width) * 4) as usize;
        rgba.extend_from_slice(&full[start..start + (crop_width * 4) as usize]);
    }
    Shot {
        width: crop_width,
        height: crop_height,
        rgba,
    }
}

/// Lays out and renders `element` at the window origin, cropping to its rendered size.
fn render_shot(element: &Strong<DependencyObject>, width: f32, height: f32) -> Shot {
    render_shot_cropped(element, element, width, height)
}

/// Uno `LoadOnWhite`: a white, top-left aligned Border around `element`.
fn load_on_white(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let border = Border::create();
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(solid(0xFFFF_FFFF)),
        )
        .expect("Border.Background");
    set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    Border::set_child(&border, Some(element)).expect("Border.Child");
    border
}

/// Uno `CreateRedTextBlock`: Width 300, FontSize 24, red foreground, optional TextAlignment.
fn red_text_block(flow_direction: i64, alignment: Option<i64>) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    set_family(&block, "Noto Sans");
    set_font_size(&block, 24.0);
    set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    set_flow_direction(&block, flow_direction);
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_FOREGROUND),
            Value::Object(solid(0xFFFF_0000)),
        )
        .expect("Foreground");
    if let Some(alignment) = alignment {
        set_alignment(&block, alignment);
    }
    block
}

/// Uno `AssertInkSide`: "L" or "R" for the half the red ink sits in, "C" when it straddles
/// the middle.
fn ink_side(shot: &Shot, context: &str) -> &'static str {
    let (left, right) = shot.red_ink(0, u32::MAX);
    assert!(right >= 0, "no red ink: {context}");
    let middle = f64::from(shot.width) / 2.0;
    if (right as f64) < middle {
        "L"
    } else if (left as f64) > middle {
        "R"
    } else {
        "C"
    }
}

/// Uno `RenderHighlighter`: "MMMMMMMMMM MMMMMMMMMM" in red at 24px with the first word
/// highlighted, laid out top-left and rendered on its own.
fn render_highlighter(highlighter: &Strong<DependencyObject>) -> Shot {
    let block = TextBlock::create();
    set_family(&block, "Noto Sans");
    set_font_size(&block, 24.0);
    set_enum(&block, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_enum(&block, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_FOREGROUND),
            Value::Object(solid(0xFFFF_0000)),
        )
        .expect("Foreground");
    set_text(&block, "MMMMMMMMMM MMMMMMMMMM");
    TextHighlighter::add_range(highlighter, 0, 10).expect("range");
    TextHighlighterCollection::append(&TextBlock::text_highlighters(&block), highlighter)
        .expect("append highlighter");
    render_shot(&block, 800.0, 200.0)
}

/// Uno `When_TextHighlighter_Default_Brushes_Are_Overridden`: WinUI looks the default brushes
/// up through the application's resources, so an app can restyle them.
#[test]
fn when_text_highlighter_default_brushes_are_overridden() {
    let resources = Application::resources();
    ResourceDictionary::insert(
        &resources,
        ResourceKey::string("TextControlHighlighterBackground"),
        Value::Object(solid(0xFF00_FF00)),
    );
    ResourceDictionary::insert(
        &resources,
        ResourceKey::string("TextControlHighlighterForeground"),
        Value::Object(solid(0xFF00_00FF)),
    );
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let highlighter = TextHighlighter::create();
        let shot = render_highlighter(&highlighter);
        let highlighted = (0, 0, shot.width / 4, shot.height);
        let unhighlighted = (shot.width * 3 / 4, 0, shot.width, shot.height);
        assert!(
            shot.has_color(highlighted, 0xFF00_FF00, 5),
            "the highlighted range has the overridden Lime background"
        );
        assert!(
            shot.has_color(highlighted, 0xFF00_00FF, 5),
            "the highlighted range has the overridden Blue foreground"
        );
        assert!(
            !shot.has_color(highlighted, 0xFFFF_FF00, 5),
            "the default Yellow background is not used"
        );
        assert!(
            !shot.has_color(highlighted, 0xFFFF_0000, 5),
            "the run's Red foreground is not used in the highlighted range"
        );
        assert!(
            !shot.has_color(unhighlighted, 0xFF00_FF00, 5),
            "the unhighlighted range has no Lime background"
        );
    }));
    ResourceDictionary::remove(
        &resources,
        &ResourceKey::string("TextControlHighlighterBackground"),
    );
    ResourceDictionary::remove(
        &resources,
        &ResourceKey::string("TextControlHighlighterForeground"),
    );
    if let Err(payload) = outcome {
        std::panic::resume_unwind(payload);
    }
}

/// Uno `When_TextHighlighter_Has_No_Brushes`: an unset highlighter brush takes the theme's
/// TextControlHighlighterBackground (yellow) and TextControlHighlighterForeground (black).
#[test]
fn when_text_highlighter_has_no_brushes() {
    let shot = render_highlighter(&TextHighlighter::create());
    let highlighted = (0, 0, shot.width / 4, shot.height);
    let unhighlighted = (shot.width * 3 / 4, 0, shot.width, shot.height);
    assert!(shot.has_color(highlighted, 0xFFFF_FF00, 5), "highlighted Yellow background");
    assert!(shot.has_color(highlighted, 0xFF00_0000, 5), "highlighted Black foreground");
    assert!(!shot.has_color(highlighted, 0xFFFF_0000, 5), "no Red in the highlighted range");
    assert!(!shot.has_color(unhighlighted, 0xFFFF_FF00, 5), "no Yellow in the unhighlighted range");
    assert!(shot.has_color(unhighlighted, 0xFFFF_0000, 5), "Red in the unhighlighted range");
}

/// Uno `When_TextHighlighter_Has_No_Brushes_Dark_Theme`: the same default brushes apply in
/// the dark theme.
#[test]
fn when_text_highlighter_has_no_brushes_dark_theme() {
    Application::set_requested_theme(1).expect("dark theme");
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let shot = render_highlighter(&TextHighlighter::create());
        let highlighted = (0, 0, shot.width / 4, shot.height);
        let unhighlighted = (shot.width * 3 / 4, 0, shot.width, shot.height);
        assert!(shot.has_color(highlighted, 0xFFFF_FF00, 5), "highlighted Yellow background");
        assert!(shot.has_color(highlighted, 0xFF00_0000, 5), "highlighted Black foreground");
        assert!(!shot.has_color(highlighted, 0xFFFF_0000, 5), "no Red in the highlighted range");
        assert!(!shot.has_color(unhighlighted, 0xFFFF_FF00, 5), "no Yellow unhighlighted");
    }));
    let _ = Application::set_requested_theme(0);
    if let Err(payload) = outcome {
        std::panic::resume_unwind(payload);
    }
}

/// Uno `When_TextHighlighter_Has_Only_Foreground`: a foreground-only highlighter keeps the
/// default yellow background.
#[test]
fn when_text_highlighter_has_only_foreground() {
    let highlighter = TextHighlighter::create();
    TextHighlighter::set_foreground(&highlighter, Some(&solid(0xFF00_00FF))).expect("Foreground");
    let shot = render_highlighter(&highlighter);
    let highlighted = (0, 0, shot.width / 4, shot.height);
    let unhighlighted = (shot.width * 3 / 4, 0, shot.width, shot.height);
    assert!(shot.has_color(highlighted, 0xFFFF_FF00, 5), "highlighted Yellow background");
    assert!(shot.has_color(highlighted, 0xFF00_00FF, 5), "highlighted Blue foreground");
    assert!(!shot.has_color(highlighted, 0xFFFF_0000, 5), "no Red in the highlighted range");
    assert!(!shot.has_color(unhighlighted, 0xFFFF_FF00, 5), "no Yellow unhighlighted");
}

/// Uno `When_TextHighlighter_Has_Only_Background`: the default foreground comes from the theme
/// resource, not a fixed black.
#[test]
fn when_text_highlighter_has_only_background() {
    let resources = Application::resources();
    ResourceDictionary::insert(
        &resources,
        ResourceKey::string("TextControlHighlighterForeground"),
        Value::Object(solid(0xFF00_00FF)),
    );
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let highlighter = TextHighlighter::create();
        TextHighlighter::set_background(&highlighter, Some(&solid(0xFF00_FF00))).expect("Background");
        let shot = render_highlighter(&highlighter);
        let highlighted = (0, 0, shot.width / 4, shot.height);
        let unhighlighted = (shot.width * 3 / 4, 0, shot.width, shot.height);
        assert!(shot.has_color(highlighted, 0xFF00_FF00, 5), "highlighted Lime background");
        assert!(shot.has_color(highlighted, 0xFF00_00FF, 5), "highlighted Blue foreground");
        assert!(!shot.has_color(highlighted, 0xFFFF_0000, 5), "no Red in the highlighted range");
        assert!(!shot.has_color(unhighlighted, 0xFF00_FF00, 5), "no Lime unhighlighted");
    }));
    ResourceDictionary::remove(
        &resources,
        &ResourceKey::string("TextControlHighlighterForeground"),
    );
    if let Err(payload) = outcome {
        std::panic::resume_unwind(payload);
    }
}

/// Uno `When_TextHighlighter_Has_Transparent_Background`: a transparent background opts out
/// of the default yellow.
#[test]
fn when_text_highlighter_has_transparent_background() {
    let highlighter = TextHighlighter::create();
    TextHighlighter::set_background(&highlighter, Some(&solid(0x0000_0000))).expect("Background");
    TextHighlighter::set_foreground(&highlighter, Some(&solid(0xFF00_00FF))).expect("Foreground");
    let shot = render_highlighter(&highlighter);
    let highlighted = (0, 0, shot.width / 4, shot.height);
    let unhighlighted = (shot.width * 3 / 4, 0, shot.width, shot.height);
    assert!(shot.has_color(highlighted, 0xFF00_00FF, 5), "highlighted Blue foreground");
    assert!(!shot.has_color(highlighted, 0xFFFF_FF00, 5), "no Yellow background");
    assert!(!shot.has_color(highlighted, 0xFFFF_0000, 5), "no Red in the highlighted range");
    assert_eq!(
        shot.pixel(unhighlighted.2 - 1, unhighlighted.3 - 1),
        shot.pixel(highlighted.0, highlighted.3 - 1),
        "the highlighted range keeps the plain background"
    );
}

// --- Paragraph direction (Given_TextBlock.cs, issue 24904) --------------------------------

/// Uno `When_FlowDirection_Then_TextAlignment_Is_Relative_To_It`: alignment is relative to
/// the element's FlowDirection, and DetectFromContent follows the text's base direction.
#[test]
fn when_flow_direction_then_text_alignment_is_relative_to_it() {
    let rows: &[(i64, Option<i64>, &str, &str)] = &[
        (0, None, "abc", "L"),
        (0, Some(2), "abc", "R"),
        (0, None, "مرحبا", "L"),
        (1, None, "abc", "R"),
        (1, None, "مرحبا", "R"),
        (1, Some(1), "abc", "R"),
        (1, Some(2), "abc", "L"),
        (1, Some(2), "مرحبا", "L"),
        (1, Some(0), "abc", "C"),
        (1, Some(3), "abc", "L"),
        (0, Some(3), "abc", "L"),
        (0, Some(4), "abc", "L"),
        (0, Some(4), "مرحبا", "R"),
        (1, Some(4), "abc", "L"),
        (1, Some(4), "مرحبا", "R"),
    ];
    for (flow, alignment, text, expected) in rows {
        let block = red_text_block(*flow, *alignment);
        set_text(&block, text);
        let border = load_on_white(&block);
        let shot = render_shot_cropped(&border, &block, 400.0, 200.0);
        let context = format!("FlowDirection {flow} alignment {alignment:?} '{text}'");
        assert_eq!(ink_side(&shot, &context), *expected, "{context}");
    }
}

/// Uno `When_Justify_Then_Last_Line_Follows_Text_Direction`: the first line is justified
/// edge to edge; the unstretched last line starts at the text's own direction edge.
#[test]
fn when_justify_then_last_line_follows_text_direction() {
    let rows: &[(i64, &str, &str)] = &[
        (
            1,
            "aa bb cc dd ee ff gg hh ii jj kk ll mm nn oo pp qq rr ss tt uu vv ww xx yy zz",
            "L",
        ),
        (
            1,
            "مرحبا بكم في هذا المكان الجميل مرحبا بكم في هذا المكان الجميل مرحبا بكم",
            "R",
        ),
        (
            0,
            "مرحبا بكم في هذا المكان الجميل مرحبا بكم في هذا المكان الجميل مرحبا بكم",
            "R",
        ),
    ];
    const LINE_HEIGHT: u32 = 40;
    for (flow, text, expected_last_side) in rows {
        let block = red_text_block(*flow, Some(3));
        set_text(&block, text);
        set_wrapping(&block, 2);
        set_f64(&block, PROP_TEXTBLOCK_LINEHEIGHT, 40.0);
        set_enum(&block, PROP_TEXTBLOCK_LINESTACKINGSTRATEGY, 1);
        let border = load_on_white(&block);
        let shot = render_shot_cropped(&border, &block, 400.0, 300.0);
        assert!(
            shot.height >= 2 * LINE_HEIGHT,
            "expected the text to wrap, height {}",
            shot.height
        );
        let first = shot.red_ink(0, LINE_HEIGHT);
        let last = shot.red_ink(shot.height - LINE_HEIGHT, shot.height);
        let edge = f64::from(shot.width) * 0.1;
        assert!(
            (first.0 as f64) < edge && (first.1 as f64) > f64::from(shot.width) - edge,
            "expected the first line justified: ink [{}, {}] of width {}",
            first.0,
            first.1,
            shot.width
        );
        let last_at_expected_edge = if *expected_last_side == "R" {
            (last.1 as f64) > f64::from(shot.width) - edge
        } else {
            (last.0 as f64) < edge
        };
        assert!(
            last_at_expected_edge,
            "expected the last line at the {expected_last_side} edge: ink [{}, {}] of width {}",
            last.0,
            last.1,
            shot.width
        );
    }
}

/// Uno `When_Individual_Run_Has_FlowDirection_Set`: a Run with its own FlowDirection lays its
/// text out in that direction inside the TextBlock.
#[test]
fn when_individual_run_has_flow_direction_set() {
    for flow_direction in [0_i64, 1] {
        let block = TextBlock::create();
        set_family(&block, "Noto Sans");
        set_font_size(&block, 16.0);
        let inlines = inlines_of(&block);
        append_inline(&inlines, &run("english"));
        let arabic = Run::create();
        Run::set_text(&arabic, "كلام بالعربي!").expect("Run.Text");
        set_enum(&arabic, uno_meta::tables::PROP_RUN_FLOWDIRECTION, flow_direction);
        append_inline(&inlines, &arabic);
        append_inline(&inlines, &run("english"));

        let text = text_of(&block);
        let bang_index = text.encode_utf16().position(|unit| unit == b'!' as u16).expect("'!'") as i32;
        let highlighter = TextHighlighter::create();
        TextHighlighter::set_background(&highlighter, Some(&solid(0xFFFF_0000))).expect("Background");
        TextHighlighter::add_range(&highlighter, bang_index, 1).expect("range");
        TextHighlighterCollection::append(&TextBlock::text_highlighters(&block), &highlighter)
            .expect("append highlighter");

        let border = load_on_white(&block);
        let shot = render_shot_cropped(&border, &block, 400.0, 200.0);
        let left_half = (0, 0, shot.width / 2, shot.height);
        let right_half = (shot.width / 2, 0, shot.width, shot.height);
        if flow_direction == 0 {
            assert!(shot.has_color(right_half, 0xFFFF_0000, 5), "LTR run: red in the right half");
            assert!(!shot.has_color(left_half, 0xFFFF_0000, 5), "LTR run: no red in the left half");
        } else {
            assert!(shot.has_color(left_half, 0xFFFF_0000, 5), "RTL run: red in the left half");
            assert!(!shot.has_color(right_half, 0xFFFF_0000, 5), "RTL run: no red in the right half");
        }
    }
}

/// Uno `When_Layered_FlowDirection`: FlowDirection applied through nested Border layers to
/// the TextBlock does not mirror the TextBlock's Visual matrix.
#[test]
fn when_layered_flow_direction() {
    let setups = [
        "L", "R", "LL", "LR", "RL", "RR", "LLL", "LLR", "LRL", "LRR", "RLL", "RLR", "RRL", "RRR",
    ];
    for setup in setups {
        let textblock = TextBlock::create();
        set_text(&textblock, "Asd");
        let mut root: Strong<DependencyObject> = textblock.clone();
        for (index, character) in setup.chars().enumerate() {
            if index > 0 {
                let border = Border::create();
                Border::set_child(&border, Some(&root)).expect("Border.Child");
                root = border;
            }
            set_flow_direction(&root, if character == 'R' { 1 } else { 0 });
        }
        let test_root = support::TestRoot::new(size(300.0, 200.0), 1.0);
        test_root.set_content(&root);
        test_root.layout().expect("layout");
        let matrix = UIElement::transform_to_visual(&textblock, None);
        assert_eq!(matrix.m11, 1.0, "setup {setup}: TextBlock matrix M11");
    }
}

// --- BaselineOffset (Given_TextBlock.cs) ---------------------------------------------------

/// Uno `When_BaselineOffset_Reflects_First_Line`: BaselineOffset is the first line's font
/// ascent and does not include Padding.
#[test]
fn when_baseline_offset_reflects_first_line() {
    support::install_committed_fonts();
    let unpadded = TextBlock::create();
    set_family(&unpadded, "Noto Sans");
    set_font_size(&unpadded, 24.0);
    set_text(&unpadded, "Baseline");
    let padded = TextBlock::create();
    set_family(&padded, "Noto Sans");
    set_font_size(&padded, 24.0);
    set_text(&padded, "Baseline");
    set_thickness(&padded, PROP_TEXTBLOCK_PADDING, uniform_thickness(20.0));

    let panel = StackPanel::create();
    support::append_child(&panel, &unpadded);
    support::append_child(&panel, &padded);
    let root = support::TestRoot::new(size(300.0, 300.0), 1.0);
    root.set_content(&panel);
    root.layout().expect("layout");

    let baseline = match unpadded.get_value(PropertyIndex(PROP_TEXTBLOCK_BASELINEOFFSET)) {
        Value::F64(value) => value,
        other => panic!("BaselineOffset is f64, got {other:?}"),
    };
    assert!(baseline > 24.0 * 0.5, "BaselineOffset {baseline} should exceed half the font size");
    assert!(baseline < 24.0 * 1.5, "BaselineOffset {baseline} should be within 1.5x the font size");
    let padded_baseline = match padded.get_value(PropertyIndex(PROP_TEXTBLOCK_BASELINEOFFSET)) {
        Value::F64(value) => value,
        other => panic!("BaselineOffset is f64, got {other:?}"),
    };
    assert!(
        (baseline - padded_baseline).abs() <= 0.5,
        "BaselineOffset must be independent of Padding: {baseline} vs {padded_baseline}"
    );
}

// --- IsTextTrimmed (Given_TextBlock.cs) ----------------------------------------------------

const TRIMMED_TEXT: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.";

thread_local! {
    static TRIMMED_STATES: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_trimmed_state(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut uno_props::RoutedEventArgs,
) {
    TRIMMED_STATES.with(|states| states.borrow_mut().push(TextBlock::is_text_trimmed(sender)));
}

fn trimmed_block(trimming: i64) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    set_family(&block, "Noto Sans");
    set_font_size(&block, 14.0);
    set_text(&block, TRIMMED_TEXT);
    set_trimming(&block, trimming);
    block
}

fn narrow_border(child: &Strong<DependencyObject>, width: f64, border_thickness: f64) -> Strong<DependencyObject> {
    let container = Border::create();
    set_f64(&container, PROP_FRAMEWORKELEMENT_WIDTH, width);
    if border_thickness > 0.0 {
        set_thickness(
            &container,
            uno_meta::tables::PROP_BORDER_BORDERTHICKNESS,
            uniform_thickness(border_thickness),
        );
    }
    Border::set_child(&container, Some(child)).expect("Border.Child");
    container
}

/// Uno `When_TextTrimming`: IsTextTrimmed is true for a clipped TextBlock in a narrow Border,
/// and IsTextTrimmedChanged fires once after the layout pass.
#[test]
fn when_text_trimming() {
    support::install_committed_fonts();
    TRIMMED_STATES.with(|states| states.borrow_mut().clear());
    let sut = trimmed_block(3); // TextTrimming.Clip
    let container = narrow_border(&sut, 100.0, 1.0);
    UIElement::add_handler(
        &sut,
        uno_element::EventIndex(uno_meta::tables::EVENT_TEXTBLOCK_ISTEXTTRIMMEDCHANGED),
        record_trimmed_state,
        std::ptr::null_mut(),
        None,
        false,
    );
    let root = support::TestRoot::new(size(300.0, 200.0), 1.0);
    root.set_content(&container);
    root.layout().expect("layout");
    root.pump();
    assert!(TextBlock::is_text_trimmed(&sut), "IsTextTrimmed should be trimmed");
    TRIMMED_STATES.with(|states| {
        let states = states.borrow();
        assert_eq!(*states, vec![true], "IsTextTrimmedChanged fires once with true");
    });
}

/// Uno `When_TextTrimmingNone`: IsTextTrimmed stays false and IsTextTrimmedChanged never
/// fires when trimming is None.
#[test]
fn when_text_trimming_none() {
    support::install_committed_fonts();
    TRIMMED_STATES.with(|states| states.borrow_mut().clear());
    let sut = trimmed_block(0); // TextTrimming.None
    let container = narrow_border(&sut, 100.0, 1.0);
    UIElement::add_handler(
        &sut,
        uno_element::EventIndex(uno_meta::tables::EVENT_TEXTBLOCK_ISTEXTTRIMMEDCHANGED),
        record_trimmed_state,
        std::ptr::null_mut(),
        None,
        false,
    );
    let root = support::TestRoot::new(size(300.0, 200.0), 1.0);
    root.set_content(&container);
    root.layout().expect("layout");
    root.pump();
    assert!(!TextBlock::is_text_trimmed(&sut), "IsTextTrimmed should not be trimmed");
    TRIMMED_STATES.with(|states| {
        assert!(states.borrow().is_empty(), "IsTextTrimmedChanged never fires");
    });
}

/// Uno `When_IsTextTrimmedChanged_NotRaisedDuringLayout`: the event is queued and delivered
/// after the layout pass that changed IsTextTrimmed, not during it.
#[test]
fn when_is_text_trimmed_changed_not_raised_during_layout() {
    support::install_committed_fonts();
    TRIMMED_STATES.with(|states| states.borrow_mut().clear());
    let sut = trimmed_block(3); // TextTrimming.Clip
    let container = narrow_border(&sut, 100.0, 0.0);
    UIElement::add_handler(
        &sut,
        uno_element::EventIndex(uno_meta::tables::EVENT_TEXTBLOCK_ISTEXTTRIMMEDCHANGED),
        record_trimmed_state,
        std::ptr::null_mut(),
        None,
        false,
    );
    let root = support::TestRoot::new(size(1200.0, 200.0), 1.0);
    root.set_content(&container);
    root.layout().expect("layout");
    root.pump();
    assert!(TextBlock::is_text_trimmed(&sut), "setup: IsTextTrimmed is true at 100px");
    TRIMMED_STATES.with(|states| {
        assert_eq!(states.borrow().len(), 1, "setup: the event fired once");
    });

    set_f64(&container, PROP_FRAMEWORKELEMENT_WIDTH, 1000.0);
    root.layout().expect("UpdateLayout");
    TRIMMED_STATES.with(|states| {
        assert_eq!(
            states.borrow().len(),
            1,
            "IsTextTrimmedChanged was raised synchronously during layout"
        );
    });

    root.pump();
    assert!(!TextBlock::is_text_trimmed(&sut), "IsTextTrimmed is false at 1000px");
    TRIMMED_STATES.with(|states| {
        let states = states.borrow();
        assert_eq!(states.len(), 2, "the event fires once the layout pass completes");
        assert!(!states[1]);
    });
}

// --- Segments (Given_TextBlock.cs) ---------------------------------------------------------

/// Uno `When_NewLine_After_Tab`: a Run with a tab followed by a newline produces a tab segment
/// then a line break.
#[test]
fn when_new_line_after_tab() {
    let run = run("\t\r");
    let segments = Run::segments(&run);
    assert_eq!(segments.len(), 2, "two segments: {segments:?}");
    assert!(segments[0].is_tab(), "the first segment is the tab");
    assert_eq!(segments[1].text(), "\r", "the second segment is the line break");
    assert!(segments[1].line_break_after());
}

// --- InlineUIContainer and Inline.XamlRoot (Given_TextBlock.cs) -----------------------------

/// Uno `When_InlineUIContainer_Added_To_TextBlock_Throws`: WinUI throws for an
/// InlineUIContainer added to a TextBlock (directly, by index, or inside a Span).
#[test]
fn when_inline_uicontainer_added_to_text_block_throws() {
    let sut = TextBlock::create();
    let inlines = TextBlock::inlines(&sut);
    append_inline(&inlines, &run("Before "));

    let container = InlineUIContainer::create();
    InlineUIContainer::set_child(&container, Some(&Border::create())).expect("Child");
    assert_eq!(
        InlineCollection::append(&inlines, Value::Object(container)),
        Err(CollectionError::ArgumentException),
        "appending an InlineUIContainer throws"
    );
    let empty_container = InlineUIContainer::create();
    assert_eq!(
        InlineCollection::insert_at(&inlines, 0, Value::Object(empty_container.clone())),
        Err(CollectionError::ArgumentException),
        "inserting an InlineUIContainer throws"
    );
    assert_eq!(
        InlineCollection::set_at(&inlines, 0, Value::Object(empty_container.clone())),
        Err(CollectionError::ArgumentException),
        "assigning through the indexer throws"
    );

    let span = Span::create();
    InlineCollection::append(&inlines, Value::Object(span.clone())).expect("add span");
    assert_eq!(
        InlineCollection::append(&Span::inlines(&span), Value::Object(empty_container.clone())),
        Err(CollectionError::ArgumentException),
        "adding an InlineUIContainer to a Span in a TextBlock throws"
    );

    let pre_built = Span::create();
    InlineCollection::append(&Span::inlines(&pre_built), Value::Object(empty_container))
        .expect("prebuilt span");
    assert_eq!(
        InlineCollection::append(&inlines, Value::Object(pre_built)),
        Err(CollectionError::ArgumentException),
        "adding a Span holding an InlineUIContainer throws"
    );

    assert_eq!(InlineCollection::size(&inlines), 2, "the valid inlines remain untouched");
    let Value::Object(first) = InlineCollection::get_at(&inlines, 0).expect("first") else {
        panic!("first inline is an object");
    };
    assert!(Run::is_run(&first));
    let Value::Object(second) = InlineCollection::get_at(&inlines, 1).expect("second") else {
        panic!("second inline is an object");
    };
    assert!(Span::is_span(&second));
}

/// Uno `When_Inlines_XamlRoot`: every inline in a loaded TextBlock reports the TextBlock's
/// XamlRoot.
#[test]
fn when_inlines_xaml_root() {
    let root = support::TestRoot::new(size(300.0, 200.0), 1.0);
    let panel = StackPanel::create();
    let block = TextBlock::create();
    let span = Span::create();
    let span_inlines = Span::inlines(&span);
    append_inline(&span_inlines, &run("first "));
    append_inline(&span_inlines, &run("second"));
    append_inline(&TextBlock::inlines(&block), &span);
    support::append_child(&panel, &block);
    root.set_content(&panel);
    root.layout().expect("layout");

    let expected = UIElement::xaml_root(&block).expect("the TextBlock has a XamlRoot");
    for index in 0..InlineCollection::size(&span_inlines) {
        let Value::Object(inline) = InlineCollection::get_at(&span_inlines, index).expect("inline")
        else {
            panic!("inline is an object");
        };
        assert!(
            Inline::xaml_root(&inline) == Some(expected.clone()),
            "inline {index} shares the TextBlock's XamlRoot"
        );
    }
}

/// T-07-30: highlighter ranges are clamped to the text length in UTF-16 units, and
/// negative or empty ranges are ignored.
#[test]
fn text_highlighter_ranges_are_clamped_and_out_of_range_ignored() {
    let block = TextBlock::create();
    set_family(&block, "Noto Sans");
    set_font_size(&block, 24.0);
    set_enum(&block, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_enum(&block, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    set_text(&block, "MMMMMMMMMM MMMMMMMMMM");
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_FOREGROUND),
            Value::Object(solid(0xFFFF_0000)),
        )
        .expect("Foreground");
    let highlighter = TextHighlighter::create();
    TextHighlighter::add_range(&highlighter, -2, 4).expect("negative range");
    TextHighlighter::add_range(&highlighter, 0, 0).expect("empty range");
    TextHighlighter::add_range(&highlighter, 1000, 5).expect("beyond end");
    TextHighlighter::add_range(&highlighter, 15, 1000).expect("clamped range");
    TextHighlighterCollection::append(&TextBlock::text_highlighters(&block), &highlighter)
        .expect("append highlighter");
    let shot = render_shot(&block, 800.0, 200.0);
    let left_quarter = (0, 0, shot.width / 4, shot.height);
    let right_quarter = (shot.width * 3 / 4, 0, shot.width, shot.height);
    assert!(
        !shot.has_color(left_quarter, 0xFFFF_FF00, 5),
        "negative and empty ranges paint nothing"
    );
    assert!(
        shot.has_color(right_quarter, 0xFFFF_FF00, 5),
        "the range clamped to the text end paints its background"
    );
    assert!(
        shot.has_color(right_quarter, 0xFF00_0000, 5),
        "the clamped range uses the default foreground"
    );
}

// --- Default / inherited foreground re-bake (08-53, R1) -------------------------------------

/// Renders the root's current frame and returns its RGBA8 pixels (`width` per row).
fn frame_pixels(root: &support::TestRoot, factory: &SkiaDrawingFactory, now_ns: u64) -> (u32, Vec<u8>) {
    let snapshot = composition_target::frame(&root.content_root(), factory, now_ns).expect("frame");
    let (width, height) = snapshot.size_px;
    let mut target = factory.create_software_target(width, height).expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    (width, target.read_pixels())
}

/// The most opaque pixel of a frame as ARGB (the solid glyph stems carry the run colour).
fn ink_argb((_, rgba): &(u32, Vec<u8>)) -> u32 {
    let pixel = rgba.as_chunks::<4>().0.iter().max_by_key(|pixel| pixel[3]).expect("pixels");
    u32::from_be_bytes([pixel[3], pixel[0], pixel[1], pixel[2]])
}

/// A TextBlock with no Foreground draws with the Foreground it resolves to when drawn: the
/// inherited value of its parent Control, followed across a change of that parent's Foreground,
/// and with no ancestor value the theme's `DefaultTextForegroundThemeBrush` (WinUI
/// `GetDefaultTextBrush` at the root of the `TextFormatting` chain), never opaque black.
#[test]
fn default_foreground_change_rebakes_runs() {
    use uno_meta::tables::PROP_CONTROL_FOREGROUND;
    support::install_committed_fonts();
    let factory = SkiaDrawingFactory::load_default().expect("load skia");

    // Inherited: the parent Control's Foreground, then a change of it.
    let root = support::TestRoot::new(size(300.0, 100.0), 1.0);
    let parent = UserControl::create();
    parent
        .set_value(PropertyIndex(PROP_CONTROL_FOREGROUND), Value::Object(solid(0xFFFF_0000)))
        .expect("Control.Foreground");
    let block = block_with_text("Hello");
    UserControl::set_content(&parent, Value::Object(block.clone())).expect("UserControl.Content");
    root.set_content(&parent);
    root.pump();
    assert_eq!(ink_argb(&frame_pixels(&root, &factory, 0)), 0xFFFF_0000, "inherited red");
    parent
        .set_value(PropertyIndex(PROP_CONTROL_FOREGROUND), Value::Object(solid(0xFF00_00FF)))
        .expect("Control.Foreground");
    assert_eq!(
        ink_argb(&frame_pixels(&root, &factory, 16_666_667)),
        0xFF00_00FF,
        "the runs are re-baked with the parent's new Foreground"
    );

    // Default: no ancestor sets Foreground, so the runs take DefaultTextForegroundThemeBrush.
    let resources = Application::resources();
    let key = ResourceKey::string("DefaultTextForegroundThemeBrush");
    ResourceDictionary::insert(&resources, key.clone(), Value::Object(solid(0x8000_8000)));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let root = support::TestRoot::new(size(300.0, 100.0), 1.0);
        let block = block_with_text("Hello");
        root.set_content(&block);
        root.pump();
        assert_eq!(
            ink_argb(&frame_pixels(&root, &factory, 0)) >> 24,
            0x80,
            "the default foreground's alpha is drawn, not opaque black"
        );
    }));
    ResourceDictionary::remove(&resources, &key);
    if let Err(payload) = outcome {
        std::panic::resume_unwind(payload);
    }
}
