//! TextBlock automation tests (CTRL-04, A11Y-01): `TextBlockAutomationPeer` and the Text pattern
//! (`TextAdapter`, `TextRangeAdapter`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextBlockAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/common/textadapter.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/common/textrangeadapter.cpp

mod support;

use std::rc::Rc;

use uno_base::Strong;
use uno_element::automation::uia_pattern_provider::{self as uia, text};
use uno_element::automation::{AutomationError, AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::text_block::text_adapter::{
    SUPPORTED_TEXT_SELECTION_NONE, SUPPORTED_TEXT_SELECTION_SINGLE,
};
use uno_element::text_block::text_range_adapter::{
    CULTURE_ATTRIBUTE, ENDPOINT_END, ENDPOINT_START, FONT_NAME_ATTRIBUTE, FONT_SIZE_ATTRIBUTE,
    FONT_WEIGHT_ATTRIBUTE, FOREGROUND_COLOR_ATTRIBUTE, IS_ITALIC_ATTRIBUTE, IS_READ_ONLY_ATTRIBUTE,
    MARGIN_LEADING_ATTRIBUTE, TEXT_UNIT_CHARACTER, TEXT_UNIT_DOCUMENT, TEXT_UNIT_FORMAT,
    TEXT_UNIT_LINE, TEXT_UNIT_PAGE, TEXT_UNIT_PARAGRAPH, TEXT_UNIT_WORD, TextAttributeValue,
    TextRangeAdapter, UNDERLINE_STYLE_ATTRIBUTE,
};
use uno_element::{FontFamily, InlineCollection, Run, TextBlock};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_TEXTBLOCK_FONTFAMILY, PROP_TEXTBLOCK_FONTSIZE,
    PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED, PROP_TEXTBLOCK_PADDING, PROP_TEXTBLOCK_SELECTEDTEXT,
    PROP_TEXTELEMENT_FONTSIZE, PROP_TEXTELEMENT_FONTSTYLE,
};
use uno_props::{DependencyObject, Value};
use uno_types::{Point, SizeF, Thickness};

type Peer = Strong<DependencyObject>;
type Tra = TextRangeAdapter;

fn text_block(text: &str) -> Peer {
    let block = TextBlock::create();
    TextBlock::set_text(&block, Value::Str(Rc::from(text))).expect("Text");
    block
}

/// A TextBlock in Noto Sans 16 laid out as the root visual of a 400x300 window, so it has a
/// text view (lines) for the Line unit and geometry.
fn laid_out(text: &str) -> (support::TestRoot, Peer) {
    laid_out_with(text, |_| {})
}

/// [`laid_out`] with `setup` applied to the TextBlock before the layout pass.
fn laid_out_with(text: &str, setup: impl FnOnce(&Peer)) -> (support::TestRoot, Peer) {
    support::install_committed_fonts();
    let block = text_block(text);
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_FONTFAMILY),
            Value::Object(FontFamily::create("Noto Sans")),
        )
        .expect("FontFamily");
    block
        .set_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE), Value::F64(16.0))
        .expect("FontSize");
    setup(&block);
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    );
    root.set_content(&block);
    root.layout().expect("layout");
    (root, block)
}

fn text_of(range: &Peer) -> String {
    Tra::get_text(range, -1).expect("GetText")
}

/// A degenerate range at `offset` (the document range collapsed by endpoint moves).
fn caret(block: &Peer, offset: usize) -> Peer {
    let range = document(block);
    Tra::move_endpoint_by_unit(&range, ENDPOINT_END, TEXT_UNIT_DOCUMENT, -1).expect("collapse");
    Tra::move_endpoint_by_unit(&range, ENDPOINT_END, TEXT_UNIT_CHARACTER, offset as i32)
        .expect("end");
    Tra::move_endpoint_by_unit(&range, ENDPOINT_START, TEXT_UNIT_CHARACTER, offset as i32)
        .expect("start");
    range
}

fn text_provider(block: &Peer) -> Peer {
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(block).expect("peer");
    AutomationPeer::get_pattern(&peer, uia::PATTERN_TEXT)
        .expect("GetPattern")
        .expect("TextBlock implements the Text pattern")
}

fn document(block: &Peer) -> Peer {
    text::document_range(&text_provider(block))
        .expect("DocumentRange")
        .expect("a document range")
}

/// Tracer: TextBlock -> TextBlockAutomationPeer -> Text pattern -> DocumentRange -> GetText.
#[test]
fn tracer_document_range_get_text_returns_the_text() {
    let block = text_block("hello world");
    let range = document(&block);
    assert_eq!(
        TextRangeAdapter::get_text(&range, -1).expect("GetText"),
        "hello world"
    );
    assert_eq!(
        TextRangeAdapter::get_text(&range, 5).expect("GetText"),
        "hello"
    );
    assert_eq!(
        TextRangeAdapter::endpoints(&range).expect("endpoints"),
        (0, 11)
    );
}

/// `TextBlockAutomationPeer`: class name `TextBlock`, control type `Text`, the name falls back to
/// the text (`TextBlock::GetPlainText`) and `AutomationProperties.Name` wins over it; the Text
/// provider is created once.
#[test]
fn text_block_peer_reports_text_control_type_and_name() {
    let block = text_block("hello world");
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&block).expect("peer");
    assert_eq!(AutomationPeer::get_class_name(&peer).unwrap(), "TextBlock");
    assert_eq!(
        AutomationPeer::get_automation_control_type(&peer).unwrap(),
        20
    );
    assert_eq!(
        AutomationPeer::get_localized_control_type(&peer).unwrap(),
        "text"
    );
    assert_eq!(AutomationPeer::get_name(&peer).unwrap(), "hello world");
    assert!(AutomationPeer::get_children(&peer).unwrap().is_empty());
    assert!(text_provider(&block).ptr_eq(&text_provider(&block)));
    for other in [uia::PATTERN_INVOKE, uia::PATTERN_VALUE, uia::PATTERN_SCROLL] {
        assert!(AutomationPeer::get_pattern(&peer, other).unwrap().is_none());
    }

    uno_element::automation::automation_properties::set_name(&block, "Greeting").expect("Name");
    assert_eq!(AutomationPeer::get_name(&peer).unwrap(), "Greeting");
}

/// The provider and its ranges hold the TextBlock weakly: once it is gone every call fails with
/// `ElementNotAvailable`.
#[test]
fn text_pattern_calls_fail_once_the_text_block_is_gone() {
    use uno_element::automation::AutomationError;
    let block = text_block("abc");
    let provider = text_provider(&block);
    let range = document(&block);
    drop(block);
    assert_eq!(
        text::document_range(&provider).err(),
        Some(AutomationError::ElementNotAvailable)
    );
    assert_eq!(
        TextRangeAdapter::get_text(&range, -1).err(),
        Some(AutomationError::ElementNotAvailable)
    );
}

/// Character: endpoints move by grapheme clusters, so an emoji surrogate pair, a combining
/// sequence and a ZWJ family are never split; counts clamp at the document edges and return the
/// count actually moved.
#[test]
fn character_unit_never_splits_a_surrogate_pair_or_grapheme() {
    // a 😀 (2 units) e+U+0301 (2 units) 👨‍👩‍👧 (8 units) b
    let block = text_block("a\u{1F600}e\u{301}\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}b");
    let range = caret(&block, 0);
    assert_eq!(Tra::endpoints(&range).unwrap(), (0, 0));

    assert_eq!(
        Tra::move_endpoint_by_unit(&range, ENDPOINT_END, TEXT_UNIT_CHARACTER, 2).unwrap(),
        2
    );
    assert_eq!(Tra::endpoints(&range).unwrap(), (0, 3));
    assert_eq!(text_of(&range), "a\u{1F600}");

    Tra::expand_to_enclosing_unit(&range, TEXT_UNIT_CHARACTER).unwrap();
    assert_eq!(Tra::endpoints(&range).unwrap(), (0, 1));

    assert_eq!(Tra::r#move(&range, TEXT_UNIT_CHARACTER, 1).unwrap(), 1);
    assert_eq!(text_of(&range), "\u{1F600}");
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_CHARACTER, 1).unwrap(), 1);
    assert_eq!(text_of(&range), "e\u{301}");
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_CHARACTER, 1).unwrap(), 1);
    assert_eq!(Tra::endpoints(&range).unwrap(), (5, 13));

    // Backward past the start: clamped, the actual count returned.
    assert_eq!(
        Tra::move_endpoint_by_unit(&range, ENDPOINT_START, TEXT_UNIT_CHARACTER, -100).unwrap(),
        -3
    );
    assert_eq!(Tra::endpoints(&range).unwrap(), (0, 13));
    // Forward past the end with the largest count terminates.
    assert_eq!(
        Tra::move_endpoint_by_unit(&range, ENDPOINT_END, TEXT_UNIT_CHARACTER, i32::MAX).unwrap(),
        1
    );
    assert_eq!(Tra::endpoints(&range).unwrap(), (0, 14));
    // The start crossing the end collapses the range at the end.
    assert_eq!(
        Tra::move_endpoint_by_unit(&range, ENDPOINT_START, TEXT_UNIT_CHARACTER, 10).unwrap(),
        5
    );
    assert_eq!(Tra::endpoints(&range).unwrap(), (14, 14));
}

/// Word: a word includes its trailing whitespace (`ForwardIncludeTrailingWhitespace`); `Move`
/// past the last word stops on it and returns the units actually moved.
#[test]
fn word_unit_expands_and_moves_by_words() {
    let block = text_block("hello world, \u{645}\u{631}\u{62D}\u{628}\u{627} foo");
    let range = caret(&block, 7);
    Tra::expand_to_enclosing_unit(&range, TEXT_UNIT_WORD).unwrap();
    assert_eq!(text_of(&range), "world");

    assert_eq!(Tra::r#move(&range, TEXT_UNIT_WORD, 1).unwrap(), 1);
    assert_eq!(text_of(&range), ", ");
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_WORD, 1).unwrap(), 1);
    assert_eq!(text_of(&range), "\u{645}\u{631}\u{62D}\u{628}\u{627} ");
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_WORD, 10).unwrap(), 1);
    assert_eq!(text_of(&range), "foo");
    assert_eq!(
        Tra::r#move(&range, TEXT_UNIT_WORD, 1).unwrap(),
        0,
        "already on the last word"
    );
    assert_eq!(text_of(&range), "foo");

    assert_eq!(Tra::r#move(&range, TEXT_UNIT_WORD, -2).unwrap(), -2);
    assert_eq!(text_of(&range), ", ");
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_WORD, -10).unwrap(), -2);
    assert_eq!(text_of(&range), "hello ");

    // MoveEndpointByUnit counts in both directions.
    assert_eq!(
        Tra::move_endpoint_by_unit(&range, ENDPOINT_END, TEXT_UNIT_WORD, 2).unwrap(),
        2
    );
    assert_eq!(text_of(&range), "hello world, ");
    assert_eq!(
        Tra::move_endpoint_by_unit(&range, ENDPOINT_END, TEXT_UNIT_WORD, -1).unwrap(),
        -1
    );
    assert_eq!(text_of(&range), "hello world");
}

/// Format: runs with different formatting are separate format units; adjacent runs with the
/// same formatting are one.
#[test]
fn format_unit_follows_run_formatting_boundaries() {
    let block = TextBlock::create();
    let inlines = TextBlock::inlines(&block);
    for (text, size) in [
        ("small ", 12.0),
        ("same ", 12.0),
        ("BIG", 24.0),
        (" tail", 12.0),
    ] {
        let run = Run::create();
        Run::set_text(&run, text).expect("Run.Text");
        run.set_value(PropertyIndex(PROP_TEXTELEMENT_FONTSIZE), Value::F64(size))
            .expect("FontSize");
        InlineCollection::append(&inlines, Value::Object(run)).expect("append");
    }
    let range = caret(&block, 2);
    Tra::expand_to_enclosing_unit(&range, TEXT_UNIT_FORMAT).unwrap();
    assert_eq!(text_of(&range), "small same ");
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_FORMAT, 1).unwrap(), 1);
    assert_eq!(text_of(&range), "BIG");
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_FORMAT, 1).unwrap(), 1);
    assert_eq!(text_of(&range), " tail");
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_FORMAT, -5).unwrap(), -2);
    assert_eq!(text_of(&range), "small same ");
    assert_eq!(
        Tra::move_endpoint_by_unit(&range, ENDPOINT_END, TEXT_UNIT_FORMAT, 1).unwrap(),
        1
    );
    assert_eq!(text_of(&range), "small same BIG");
}

/// Line: lines come from the laid-out text view; a line range runs to the next line's start
/// (its line break included), and `Move` stops on the last line.
#[test]
fn line_unit_uses_the_laid_out_lines() {
    let (_root, block) = laid_out("first line\nsecond \u{1F600}\nthird");
    let range = caret(&block, 3);
    Tra::expand_to_enclosing_unit(&range, TEXT_UNIT_LINE).unwrap();
    assert_eq!(text_of(&range), "first line\n");

    assert_eq!(Tra::r#move(&range, TEXT_UNIT_LINE, 1).unwrap(), 1);
    assert_eq!(text_of(&range), "second \u{1F600}\n");
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_LINE, 5).unwrap(), 1);
    assert_eq!(text_of(&range), "third");
    assert_eq!(
        Tra::r#move(&range, TEXT_UNIT_LINE, 1).unwrap(),
        0,
        "already on the last line"
    );
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_LINE, -1).unwrap(), -1);
    assert_eq!(text_of(&range), "second \u{1F600}\n");
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_LINE, -9).unwrap(), -1);
    assert_eq!(text_of(&range), "first line\n");

    assert_eq!(
        Tra::move_endpoint_by_unit(&range, ENDPOINT_END, TEXT_UNIT_LINE, 1).unwrap(),
        1
    );
    assert_eq!(text_of(&range), "first line\nsecond \u{1F600}\n");
}

/// Without a text view (never measured) there are no lines, so Line neither expands nor moves.
#[test]
fn line_unit_without_a_text_view_does_not_move() {
    let block = text_block("one\ntwo");
    let range = caret(&block, 1);
    Tra::expand_to_enclosing_unit(&range, TEXT_UNIT_LINE).unwrap();
    assert_eq!(Tra::endpoints(&range).unwrap(), (1, 1));
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_LINE, 1).unwrap(), 0);
}

/// Paragraph, Page and Document: a TextBlock has no block collection, so each is the whole
/// document; `Move` by Page or Document is a no-op, `MoveEndpointByUnit` jumps to an edge.
#[test]
fn paragraph_page_and_document_units_are_the_document() {
    let block = text_block("one\ntwo\n\nthree");
    for unit in [TEXT_UNIT_PARAGRAPH, TEXT_UNIT_PAGE, TEXT_UNIT_DOCUMENT] {
        let range = caret(&block, 5);
        Tra::expand_to_enclosing_unit(&range, unit).unwrap();
        assert_eq!(Tra::endpoints(&range).unwrap(), (0, 14), "unit {unit}");
        assert_eq!(Tra::r#move(&range, unit, 1).unwrap(), 0, "unit {unit}");
        assert_eq!(Tra::endpoints(&range).unwrap(), (0, 14), "unit {unit}");
    }
    let range = caret(&block, 5);
    assert_eq!(
        Tra::move_endpoint_by_unit(&range, ENDPOINT_END, TEXT_UNIT_DOCUMENT, 3).unwrap(),
        1
    );
    assert_eq!(Tra::endpoints(&range).unwrap(), (5, 14));
    assert_eq!(
        Tra::move_endpoint_by_unit(&range, ENDPOINT_START, TEXT_UNIT_PAGE, -1).unwrap(),
        -1
    );
    assert_eq!(Tra::endpoints(&range).unwrap(), (0, 14));
    assert_eq!(
        Tra::move_endpoint_by_unit(&range, ENDPOINT_START, TEXT_UNIT_PARAGRAPH, 1).unwrap(),
        1
    );
    assert_eq!(Tra::endpoints(&range).unwrap(), (14, 14));
}

/// Clone, Compare, CompareEndpoints and MoveEndpointByRange; a range of another TextBlock or a
/// non-range object is `InvalidArgument`.
#[test]
fn compare_clone_and_move_endpoint_by_range() {
    let block = text_block("hello world");
    let whole = document(&block);
    let word = caret(&block, 6);
    Tra::expand_to_enclosing_unit(&word, TEXT_UNIT_WORD).unwrap();
    let copy = Tra::clone(&word).unwrap();
    assert!(!copy.ptr_eq(&word));
    assert!(Tra::compare(&copy, &word).unwrap());
    assert!(!Tra::compare(&whole, &word).unwrap());
    assert_eq!(
        Tra::compare_endpoints(&word, ENDPOINT_START, &whole, ENDPOINT_START).unwrap(),
        6
    );
    assert_eq!(
        Tra::compare_endpoints(&word, ENDPOINT_END, &whole, ENDPOINT_END).unwrap(),
        0
    );
    assert_eq!(
        Tra::compare_endpoints(&whole, ENDPOINT_START, &word, ENDPOINT_END).unwrap(),
        -11
    );

    // Moving the clone leaves the original alone.
    Tra::r#move(&copy, TEXT_UNIT_WORD, -1).unwrap();
    assert_eq!(text_of(&copy), "hello ");
    assert_eq!(text_of(&word), "world");

    // The end crossing the start collapses the range at the end.
    Tra::move_endpoint_by_range(&word, ENDPOINT_END, &copy, ENDPOINT_START).unwrap();
    assert_eq!(Tra::endpoints(&word).unwrap(), (0, 0));
    Tra::move_endpoint_by_range(&word, ENDPOINT_END, &whole, ENDPOINT_END).unwrap();
    assert_eq!(Tra::endpoints(&word).unwrap(), (0, 11));

    let other_block = text_block("hello world");
    let other = document(&other_block);
    assert_eq!(
        Tra::compare(&whole, &other),
        Err(AutomationError::InvalidArgument)
    );
    assert_eq!(
        Tra::compare_endpoints(&whole, ENDPOINT_START, &other, ENDPOINT_START),
        Err(AutomationError::InvalidArgument)
    );
    assert_eq!(
        Tra::move_endpoint_by_range(&whole, ENDPOINT_START, &other, ENDPOINT_START),
        Err(AutomationError::InvalidArgument)
    );
    assert_eq!(
        Tra::compare(&whole, &block),
        Err(AutomationError::InvalidArgument)
    );
}

/// Arguments from the client are checked: a unit or endpoint outside its enum is
/// `InvalidArgument`; FindText and FindAttribute are not supported, as in WinUI.
#[test]
fn invalid_arguments_and_unsupported_searches() {
    let block = text_block("hello");
    let range = document(&block);
    assert_eq!(
        Tra::expand_to_enclosing_unit(&range, 7),
        Err(AutomationError::InvalidArgument)
    );
    assert_eq!(
        Tra::r#move(&range, -1, 1),
        Err(AutomationError::InvalidArgument)
    );
    assert_eq!(
        Tra::move_endpoint_by_unit(&range, 2, TEXT_UNIT_WORD, 1),
        Err(AutomationError::InvalidArgument)
    );
    assert_eq!(
        Tra::compare_endpoints(&range, 5, &range, ENDPOINT_START),
        Err(AutomationError::InvalidArgument)
    );
    assert_eq!(
        Tra::find_text(&range, "ell", false, false).err(),
        Some(AutomationError::NotSupported)
    );
    assert_eq!(
        Tra::find_attribute(&range, 40005, &Value::Null, false).err(),
        Some(AutomationError::NotSupported)
    );
    assert_eq!(
        Tra::endpoints(&range).unwrap(),
        (0, 5),
        "failed calls leave the range alone"
    );
}

/// The text can change between calls: endpoints are clamped to the current text (T-07-28).
#[test]
fn endpoints_clamp_when_the_text_shrinks() {
    let block = text_block("hello world");
    let range = document(&block);
    TextBlock::set_text(&block, Value::Str(Rc::from("hi"))).expect("Text");
    assert_eq!(Tra::endpoints(&range).unwrap(), (0, 2));
    assert_eq!(text_of(&range), "hi");
    assert_eq!(Tra::r#move(&range, TEXT_UNIT_CHARACTER, 1).unwrap(), 1);
    assert_eq!(text_of(&range), "i");
}

fn uniform(value: f64) -> Thickness {
    Thickness {
        left: value,
        top: value,
        right: value,
        bottom: value,
    }
}

fn rects(range: &Peer) -> Vec<[f64; 4]> {
    Tra::get_bounding_rectangles(range)
        .expect("GetBoundingRectangles")
        .chunks(4)
        .map(|chunk| [chunk[0], chunk[1], chunk[2], chunk[3]])
        .collect()
}

/// GetBoundingRectangles: one window-space rectangle per covered line, offset by the margin and
/// the padding; a degenerate range has none.
#[test]
fn bounding_rectangles_are_per_line_in_window_coordinates() {
    let (_root, block) = laid_out_with("first line\nsecond", |block| {
        support::set_thickness(block, PROP_FRAMEWORKELEMENT_MARGIN, uniform(20.0));
        support::set_thickness(block, PROP_TEXTBLOCK_PADDING, uniform(5.0));
    });
    let lines = rects(&document(&block));
    assert_eq!(lines.len(), 2, "{lines:?}");
    let [x0, y0, w0, h0] = lines[0];
    let [x1, y1, w1, h1] = lines[1];
    assert_eq!((x0, y0), (25.0, 25.0));
    assert_eq!(x1, 25.0);
    assert!(w0 > w1 && w1 > 0.0, "{lines:?}");
    assert!(
        h0 > 0.0 && (y1 - (y0 + h0)).abs() < 0.01 && h1 > 0.0,
        "{lines:?}"
    );

    let word = caret(&block, 7);
    Tra::expand_to_enclosing_unit(&word, TEXT_UNIT_WORD).unwrap();
    assert_eq!(text_of(&word), "line\n");
    let word_rects = rects(&word);
    assert_eq!(word_rects.len(), 1);
    assert!(word_rects[0][0] > x0 && word_rects[0][2] < w0);
    assert_eq!(word_rects[0][1], y0);

    assert!(rects(&caret(&block, 3)).is_empty(), "degenerate range");
    assert!(
        rects(&document(&text_block("not laid out"))).is_empty(),
        "no text view"
    );
}

/// GetVisibleRanges: one range per laid-out line; RangeFromPoint: the degenerate range at the
/// nearest text position, through the Text pattern dispatch.
#[test]
fn visible_ranges_and_range_from_point() {
    let (_root, block) = laid_out_with("first line\nsecond", |block| {
        support::set_thickness(block, PROP_FRAMEWORKELEMENT_MARGIN, uniform(20.0));
    });
    let provider = text_provider(&block);
    let lines = text::get_visible_ranges(&provider).expect("GetVisibleRanges");
    let texts: Vec<String> = lines.iter().map(text_of).collect();
    assert_eq!(texts, ["first line", "second"]);

    let [x1, y1, w1, h1] = rects(&document(&block))[1];
    let at = |x: f64, y: f64| {
        let range = text::range_from_point(&provider, Point { x, y })
            .expect("RangeFromPoint")
            .expect("a text view");
        let (start, end) = Tra::endpoints(&range).unwrap();
        assert_eq!(start, end, "degenerate");
        start
    };
    assert_eq!(at(x1 + 0.5, y1 + h1 / 2.0), 11, "start of the second line");
    assert_eq!(
        at(x1 + w1 - 0.5, y1 + h1 / 2.0),
        17,
        "end of the second line"
    );
    let middle = at(x1 + w1 / 2.0, y1 + h1 / 2.0);
    assert!(middle > 11 && middle < 17, "{middle}");
    assert_eq!(at(0.0, 0.0), 0, "before the text snaps to the start");
    assert_eq!(at(1000.0, 1000.0), 17, "after the text snaps to the end");
    assert_eq!(
        text::range_from_point(
            &provider,
            Point {
                x: f64::NAN,
                y: 0.0
            }
        )
        .err(),
        Some(AutomationError::InvalidArgument)
    );

    let unmeasured = text_block("abc");
    assert!(
        text::range_from_point(&text_provider(&unmeasured), Point { x: 1.0, y: 1.0 })
            .unwrap()
            .is_none()
    );
    assert!(
        text::get_visible_ranges(&text_provider(&unmeasured))
            .unwrap()
            .is_empty()
    );
}

/// SupportedTextSelection, GetSelection and Select follow `IsTextSelectionEnabled`; one
/// selection only (AddToSelection/RemoveFromSelection are not supported).
#[test]
fn selection_follows_is_text_selection_enabled() {
    let block = text_block("hello world");
    let provider = text_provider(&block);
    assert_eq!(
        text::supported_text_selection(&provider).unwrap(),
        SUPPORTED_TEXT_SELECTION_NONE
    );
    assert!(text::get_selection(&provider).unwrap().is_empty());
    let word = caret(&block, 7);
    Tra::expand_to_enclosing_unit(&word, TEXT_UNIT_WORD).unwrap();
    assert_eq!(Tra::select(&word), Err(AutomationError::NotSupported));

    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED),
            Value::Bool(true),
        )
        .expect("IsTextSelectionEnabled");
    assert_eq!(
        text::supported_text_selection(&provider).unwrap(),
        SUPPORTED_TEXT_SELECTION_SINGLE
    );
    let selection = text::get_selection(&provider).unwrap();
    assert_eq!(selection.len(), 1);
    assert_eq!(Tra::endpoints(&selection[0]).unwrap(), (0, 0));

    Tra::select(&word).expect("Select");
    let selection = text::get_selection(&provider).unwrap();
    assert_eq!(text_of(&selection[0]), "world");
    assert!(matches!(
        block.get_value(PropertyIndex(PROP_TEXTBLOCK_SELECTEDTEXT)),
        Value::Str(selected) if selected.as_ref() == "world"
    ));
    assert_eq!(
        Tra::add_to_selection(&word),
        Err(AutomationError::NotSupported)
    );
    assert_eq!(
        Tra::remove_from_selection(&word),
        Err(AutomationError::NotSupported)
    );
}

/// GetAttributeValue: the text attributes WinUI reports, `Mixed` across differently formatted
/// runs, `NotSupported` for the others.
#[test]
fn attribute_values_follow_the_runs() {
    let brush = uno_props::SolidColorBrush::create();
    let (_root, block) = laid_out_with("plain text", |block| {
        block
            .set_value(
                PropertyIndex(uno_meta::tables::PROP_TEXTBLOCK_FOREGROUND),
                Value::Object(brush.clone()),
            )
            .expect("Foreground");
    });
    let whole = document(&block);
    let value = |range: &Peer, id: i32| Tra::get_attribute_value(range, id).expect("attribute");
    assert!(matches!(
        value(&whole, FONT_NAME_ATTRIBUTE),
        TextAttributeValue::Value(Value::Str(name)) if name.as_ref() == "Noto Sans"
    ));
    assert!(value(&whole, FONT_SIZE_ATTRIBUTE) == TextAttributeValue::Value(Value::F64(16.0)));
    assert!(matches!(
        value(&whole, FONT_WEIGHT_ATTRIBUTE),
        TextAttributeValue::Value(Value::Struct(_))
    ));
    assert!(matches!(
        value(&whole, FOREGROUND_COLOR_ATTRIBUTE),
        TextAttributeValue::Value(Value::Object(foreground)) if foreground.ptr_eq(&brush)
    ));
    assert!(value(&whole, IS_ITALIC_ATTRIBUTE) == TextAttributeValue::Value(Value::Bool(false)));
    assert!(value(&whole, IS_READ_ONLY_ATTRIBUTE) == TextAttributeValue::Value(Value::Bool(true)));
    assert!(value(&whole, UNDERLINE_STYLE_ATTRIBUTE) == TextAttributeValue::Value(Value::Enum(0)));
    assert!(value(&whole, MARGIN_LEADING_ATTRIBUTE) == TextAttributeValue::Value(Value::F64(0.0)));
    assert!(
        value(&caret(&block, 3), FONT_SIZE_ATTRIBUTE)
            == TextAttributeValue::Value(Value::F64(16.0))
    );
    for unsupported in [40000, 40001, CULTURE_ATTRIBUTE, 40035] {
        assert_eq!(
            Tra::get_attribute_value(&whole, unsupported).err(),
            Some(AutomationError::NotSupported),
            "attribute {unsupported}"
        );
    }

    let italic = Run::create();
    Run::set_text(&italic, " slanted").expect("Run.Text");
    italic
        .set_value(PropertyIndex(PROP_TEXTELEMENT_FONTSTYLE), Value::Enum(2))
        .expect("FontStyle");
    InlineCollection::append(&TextBlock::inlines(&block), Value::Object(italic)).expect("append");
    let whole = document(&block);
    assert!(value(&whole, IS_ITALIC_ATTRIBUTE) == TextAttributeValue::Mixed);
    assert!(value(&whole, FONT_SIZE_ATTRIBUTE) == TextAttributeValue::Value(Value::F64(16.0)));
    let tail = caret(&block, 12);
    Tra::expand_to_enclosing_unit(&tail, TEXT_UNIT_WORD).unwrap();
    assert!(value(&tail, IS_ITALIC_ATTRIBUTE) == TextAttributeValue::Value(Value::Bool(true)));
}

/// GetEnclosingElement is the TextBlock's peer; a TextBlock range has no children;
/// ScrollIntoView asks the TextBlock to bring the range into view.
#[test]
fn enclosing_element_children_and_scroll_into_view() {
    let (_root, block) = laid_out("hello world");
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&block).expect("peer");
    let range = document(&block);
    assert!(
        Tra::get_enclosing_element(&range)
            .unwrap()
            .expect("peer")
            .ptr_eq(&peer)
    );
    assert!(Tra::get_children(&range).unwrap().is_empty());
    Tra::scroll_into_view(&range, true).expect("ScrollIntoView");
    Tra::scroll_into_view(&document(&text_block("unmeasured")), false).expect("no text view");
}
