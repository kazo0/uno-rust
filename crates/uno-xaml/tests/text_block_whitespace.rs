//! XAML mixed-content whitespace in TextBlock inlines (XAML-06): Uno's test pages loaded through
//! the runtime loader, which reaches the shared front end's whitespace rules.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/XamlPullParser.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/TextBlockTests/Given_TextBlock.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs
//!
//! The pages are Uno's own XAML files, verbatim except for the Page's
//! `{ThemeResource ApplicationPageBackgroundThemeBrush}` background (this crate's tests do not
//! install the Fluent theme); `x:Class` and `x:FieldModifier` are ignored by the loader.

use uno_base::Strong;
use uno_element::{FrameworkElement, InlineCollection, LineBreak, Panel, Run, Span, TextBlock, UIElementCollection};
use uno_props::{DependencyObject, Value};
use uno_xaml::XamlReader;

const LINE_BREAK_SURROUNDING_WHITE_SPACE: &str = include_str!("fixtures/text_block/LineBreak_Surrounding_WhiteSpace.xaml");
const WHITE_SPACE_IN_TEXT_BLOCK_INLINES: &str = include_str!("fixtures/text_block/WhiteSpace_In_TextBlock_Inlines.xaml");
const INLINE_TEXT_IN_SPAN: &str = include_str!("fixtures/text_block/InlineTextInSpan.xaml");

/// Loads one of Uno's test pages.
fn load_page(xaml: &str) -> Strong<DependencyObject> {
    let xaml = xaml
        .trim_start_matches('\u{feff}')
        .replace(r#"Background="{ThemeResource ApplicationPageBackgroundThemeBrush}""#, "");
    XamlReader::load(&xaml, None).expect("the test page loads")
}

fn named(page: &DependencyObject, name: &str) -> Strong<DependencyObject> {
    FrameworkElement::find_name(page, name).unwrap_or_else(|| panic!("{name} is in the page"))
}

/// The items of an inline collection.
fn items(collection: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    (0..InlineCollection::size(collection))
        .map(|i| match InlineCollection::get_at(collection, i) {
            Ok(Value::Object(inline)) => inline,
            other => panic!("inline {i} is an object: {other:?}"),
        })
        .collect()
}

fn inlines(block: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    items(&TextBlock::inlines(block))
}

/// Uno's `Inline.GetText()`: a Run's text, a Span's children's text concatenated.
fn text(inline: &DependencyObject) -> String {
    if Run::is_run(inline) {
        Run::text(inline)
    } else if Span::is_span(inline) {
        items(&Span::inlines(inline)).iter().map(|child| text(child)).collect()
    } else {
        String::new()
    }
}

fn run_text(inline: &DependencyObject) -> String {
    assert!(Run::is_run(inline), "a Run");
    Run::text(inline)
}

/// Uno `Given_TextBlock.When_LineBreak_SurroundingWhiteSpace` (UnitTests).
#[test]
fn when_line_break_surrounding_white_space() {
    let page = load_page(LINE_BREAK_SURROUNDING_WHITE_SPACE);
    let url_text = "You can construct URLs and access their parts. For URLs that represent local files, you can also manipulate properties of those files directly.";

    let tb_trim = inlines(&named(&page, "tbTrim"));
    assert_eq!(tb_trim.len(), 5);
    assert_eq!(run_text(&tb_trim[0]), "BeforeLineBreak");
    assert!(LineBreak::is_line_break(&tb_trim[1]));
    assert_eq!(run_text(&tb_trim[2]), url_text);
    assert!(LineBreak::is_line_break(&tb_trim[3]));
    assert_eq!(run_text(&tb_trim[4]), "AfterLineBreak");

    let tb_preserve = inlines(&named(&page, "tbPreserve"));
    assert_eq!(tb_preserve.len(), 5);
    assert_eq!(run_text(&tb_preserve[0]), "\n\t\t\t\t   BeforeLineBreak\n\t\t\t\t");
    assert!(LineBreak::is_line_break(&tb_preserve[1]));
    assert_eq!(run_text(&tb_preserve[2]), format!("\n\t\t\t\t   {url_text}\n\t\t\t\t"));
    assert!(LineBreak::is_line_break(&tb_preserve[3]));
    assert_eq!(run_text(&tb_preserve[4]), "\n\t\t\t\t   AfterLineBreak\n\t\t");
}

/// Uno `Given_TextBlock.When_Space_In_TextBlock_Inlines` (UnitTests).
#[test]
fn when_space_in_text_block_inlines() {
    let page = load_page(WHITE_SPACE_IN_TEXT_BLOCK_INLINES);
    let texts = |name: &str| -> Vec<String> { inlines(&named(&page, name)).iter().map(|i| text(i)).collect() };

    let tb_default = texts("tbDefault");
    assert_eq!(
        tb_default[..14],
        [
            "Word1", " ", "Word2", " ", "Word3", " LeftSpace", "Word4", "RightSpace ", "Word5", " SurroundSpace ", "Word6",
            "Middle Space", "Word7", " DoubleSpace",
        ]
    );

    let tb_preserve = texts("tbPreserve");
    assert_eq!(
        tb_preserve[..14],
        [
            "Word1", " ", "Word2", "  ", "Word3", " LeftSpace", "Word4", "RightSpace ", "Word5", " SurroundSpace ", "Word6",
            "Middle Space", "Word7 ", "  DoubleSpace  ",
        ]
    );

    let tb_front_text = texts("tbFrontText");
    assert_eq!(
        tb_front_text[..14],
        [
            "Word0", "Word1", "Word2", " ", "Word3", " LeftSpace", "Word4", "RightSpace ", "Word5", " SurroundSpace ", "Word6",
            "Middle Space", "Word7", " DoubleSpace",
        ]
    );

    let tb_front_text_preserve = texts("tbFrontTextPreserve");
    assert_eq!(
        tb_front_text_preserve[..14],
        [
            "Word0", "Word1", "Word2", "  ", "Word3", " LeftSpace", "Word4", "RightSpace ", "Word5", " SurroundSpace ", "Word6",
            "Middle Space", "Word7 ", "  DoubleSpace  ",
        ]
    );

    let tb_inner_space = texts("tbInnerSpace");
    assert_eq!(tb_inner_space[..3], ["Word0", "", "Word1"]);

    let tb_inner_space_preserve = texts("tbInnerSpacePreserve");
    assert_eq!(tb_inner_space_preserve[..3], ["Word0", "   ", "Word1"]);
}

/// Uno `Given_TextBlock.Check_Text_When_Having_Inline_Text_In_Span` (RuntimeTests).
#[test]
fn check_text_when_having_inline_text_in_span() {
    let page = load_page(INLINE_TEXT_IN_SPAN);
    let panel = match page.get_value(uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_USERCONTROL_CONTENT)) {
        Value::Object(panel) => panel,
        other => panic!("the page content is the StackPanel: {other:?}"),
    };
    let children = Panel::children(&panel).expect("a panel has children");
    assert_eq!(UIElementCollection::size(&children), 1);
    let block = named(&page, "textBlock1");
    let block_inlines = inlines(&block);
    assert_eq!(block_inlines.len(), 1);
    let span = &block_inlines[0];
    assert!(Span::is_span(span));
    let span_inlines = items(&Span::inlines(span));
    assert_eq!(span_inlines.len(), 3);
    assert_eq!(run_text(&span_inlines[0]), "Where ");
    let italic = items(&Span::inlines(&span_inlines[1]));
    assert_eq!(italic.len(), 1);
    assert_eq!(run_text(&italic[0]), "did");
    assert_eq!(run_text(&span_inlines[2]), " my text go?");
}
