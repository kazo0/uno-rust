//! Headless IME composition tests (TREE-09, D-06, D-07): the `SampleEdit` element driven through
//! the `Keyboard` helper over `window_input`, with recorded Japanese, Korean and Chinese
//! composition sequences and a composition-underline golden (D-07).

use std::path::PathBuf;

use uno_element::{
    Border, ContentControl, FocusState, InlineCollection, Run, SampleEdit, Span, TextBlock,
    UIElement,
};
use uno_host::input_event::CompositionClause;
use uno_host_headless::{HeadlessHost, ServiceCall};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_TEXTELEMENT_TEXTDECORATIONS, TYPE_UNDERLINE};
use uno_props::Value;
use uno_text::{TextParagraphProperties, TextRunProperties, UnicodeText};
use uno_types::SizeF;

fn setup() -> (HeadlessHost, SampleEdit) {
    let mut host = HeadlessHost::new(200.0, 100.0, 1.0).expect("headless host");
    let edit = SampleEdit::new();
    host.set_content(edit.element()).expect("set content");
    host.run_until_idle().expect("scene becomes idle");
    assert!(
        UIElement::focus(&edit.element(), FocusState::Programmatic),
        "the sample edit element takes focus"
    );
    host.run_until_idle().expect("scene becomes idle after focus");
    (host, edit)
}

#[test]
fn a_sample_edit_goes_with_its_app() {
    let (mut host, edit) = setup();
    let weak = edit.element().downgrade();
    drop(edit);
    host.end();
    assert!(weak.upgrade().is_none(), "the SampleEdit of the old app");
}

fn ime_calls(host: &HeadlessHost) -> Vec<(bool, f64, f64, f64, f64, u32)> {
    host.services_log()
        .into_iter()
        .filter_map(|call| match call {
            ServiceCall::Ime {
                enabled,
                caret_x,
                caret_y,
                caret_width,
                caret_height,
                input_scope,
                ..
            } => Some((enabled, caret_x, caret_y, caret_width, caret_height, input_scope)),
            _ => None,
        })
        .collect()
}

fn assert_caret_moved_right(host: &HeadlessHost) {
    let enabled: Vec<_> = ime_calls(host)
        .into_iter()
        .filter(|(enabled, ..)| *enabled)
        .collect();
    assert!(
        enabled.len() >= 2,
        "the services log records IME-enabled calls with a caret rectangle"
    );
    let first = enabled.first().expect("first enabled call");
    let last = enabled.last().expect("last enabled call");
    assert!(
        last.1 > first.1,
        "the caret rectangle moved right as text grew: first x {}, last x {}",
        first.1,
        last.1
    );
    assert!(last.3 > 0.0 && last.4 > 0.0, "the caret rectangle has a size");
}

/// The advance of `text` in the font of `SampleEdit`, from the text engine and not from pixels.
fn sample_advance(text: &str) -> f64 {
    let units: Vec<u16> = text.encode_utf16().collect();
    let run = TextRunProperties {
        font_family: Some("Noto Sans".to_owned()),
        font_size: 16.0,
        ..TextRunProperties::default()
    };
    let mut layout = UnicodeText::new(&units, run, TextParagraphProperties::default());
    let available = SizeF { width: 200.0, height: 100.0 };
    uno_text::with_font_source(|source| layout.measure(source, available, None))
        .expect("the headless host installs the committed fonts");
    f64::from(layout.lines()[0].width)
}

fn ink_bounds(pixels: &[u8], width: u32, height: u32) -> (u32, u32) {
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    for y in 0..height {
        for x in 0..width {
            if pixels[((y * width + x) * 4 + 3) as usize] != 0 {
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    (max_x, max_y)
}

#[test]
fn japanese_composition_sequence_commits_text_and_moves_caret() {
    let (mut host, edit) = setup();
    let mut keyboard = host.keyboard();

    keyboard.composition_start(&mut host).expect("start");
    assert_eq!(edit.text(), "");
    assert_eq!(edit.composition_text(), "");

    for (update, caret) in [("k", 1), ("か", 1), ("かn", 2), ("かん", 2)] {
        keyboard
            .composition_update(&mut host, update, caret, 0, &[])
            .expect("update");
        assert_eq!(edit.text(), "", "nothing is committed during composition");
        assert_eq!(edit.composition_text(), update);
        host.run_until_idle().expect("idle");
    }

    let clauses = [CompositionClause {
        start: 0,
        len: 1,
        attribute: 1,
    }];
    keyboard
        .composition_update(&mut host, "漢", 1, 0, &clauses)
        .expect("update 漢");
    assert_eq!(edit.text(), "");
    assert_eq!(edit.composition_text(), "漢");
    host.run_until_idle().expect("idle");

    keyboard.composition_commit(&mut host, "漢").expect("commit");
    assert_eq!(edit.text(), "漢", "the committed text is inserted at the caret");
    assert_eq!(edit.composition_text(), "", "the composition is closed");
    host.run_until_idle().expect("idle");
    assert_caret_moved_right(&host);
}

#[test]
fn korean_composition_sequence_commits_late_result_and_second_syllable() {
    let (mut host, edit) = setup();
    let mut keyboard = host.keyboard();

    keyboard.composition_start(&mut host).expect("start");
    for syllable in ["ㅎ", "하", "한"] {
        keyboard
            .composition_update(&mut host, syllable, 1, 0, &[])
            .expect("update");
        assert_eq!(edit.text(), "");
        assert_eq!(edit.composition_text(), syllable);
        host.run_until_idle().expect("idle");
    }

    // Hangul order: the composition ends, then the result arrives with no composition open.
    keyboard.composition_cancel(&mut host).expect("composition ends");
    assert_eq!(edit.text(), "", "ending the composition commits nothing");
    assert_eq!(edit.composition_text(), "");
    host.run_until_idle().expect("idle");

    keyboard
        .composition_commit(&mut host, "한")
        .expect("late commit");
    assert_eq!(edit.text(), "한", "the late result is inserted once");
    assert_eq!(edit.composition_text(), "");
    host.run_until_idle().expect("idle");

    keyboard.composition_start(&mut host).expect("start second");
    keyboard
        .composition_update(&mut host, "ㅏ", 1, 0, &[])
        .expect("update second");
    assert_eq!(edit.text(), "한");
    assert_eq!(edit.composition_text(), "ㅏ");
    keyboard
        .composition_commit(&mut host, "아")
        .expect("commit second");
    assert_eq!(edit.text(), "한아", "the second syllable appends at the caret");
    assert_eq!(edit.composition_text(), "");
    host.run_until_idle().expect("idle");
    assert_caret_moved_right(&host);
}

#[test]
fn chinese_composition_sequence_commits_text() {
    let (mut host, edit) = setup();
    let mut keyboard = host.keyboard();

    keyboard.composition_start(&mut host).expect("start");
    for (update, caret) in [("n", 1), ("ni", 2)] {
        keyboard
            .composition_update(&mut host, update, caret, 0, &[])
            .expect("update");
        assert_eq!(edit.text(), "");
        assert_eq!(edit.composition_text(), update);
        host.run_until_idle().expect("idle");
    }
    keyboard.composition_commit(&mut host, "你").expect("commit");
    assert_eq!(edit.text(), "你");
    assert_eq!(edit.composition_text(), "");
    host.run_until_idle().expect("idle");
    assert_caret_moved_right(&host);
}

#[test]
fn composition_underline_golden() {
    let (mut host, edit) = setup();
    let mut keyboard = host.keyboard();

    keyboard.type_text(&mut host, "ab").expect("type ab");
    host.run_until_idle().expect("idle");
    assert_eq!(edit.text(), "ab");
    let ab_pixels = host.pixels();
    let (max_x_ab, max_y_ab) = ink_bounds(&ab_pixels, 200, 100);

    keyboard.composition_start(&mut host).expect("start");
    keyboard
        .composition_update(&mut host, "cd", 2, 0, &[])
        .expect("update cd");
    host.run_until_idle().expect("idle");
    assert_eq!(edit.composition_text(), "cd");

    // Inlines: Run("ab"), Underline(Run("cd")) — the underline covers the composition only.
    let element = edit.element();
    let Value::Object(border) = ContentControl::content(&element) else {
        panic!("SampleEdit content is a Border");
    };
    let block = Border::child(&border).expect("the Border holds the TextBlock");
    let collection = TextBlock::inlines(&block);
    assert_eq!(InlineCollection::size(&collection), 2, "two top-level inlines");
    let Value::Object(first) = InlineCollection::get_at(&collection, 0).expect("first inline") else {
        panic!("first inline is an object");
    };
    assert!(Run::is_run(&first), "the committed text is a Run");
    assert_eq!(Run::text(&first), "ab");
    let Value::Object(second) = InlineCollection::get_at(&collection, 1).expect("second inline") else {
        panic!("second inline is an object");
    };
    assert!(
        is_assignable_from(TypeIndex(TYPE_UNDERLINE), second.type_index()),
        "the composition run is wrapped in an Underline"
    );
    assert_eq!(
        second.get_value(PropertyIndex(PROP_TEXTELEMENT_TEXTDECORATIONS)),
        Value::Enum(1),
        "Underline.TextDecorations is Underline"
    );
    let inner = Span::inlines(&second);
    assert_eq!(InlineCollection::size(&inner), 1);
    let Value::Object(inner_run) = InlineCollection::get_at(&inner, 0).expect("inner run") else {
        panic!("inner inline is an object");
    };
    assert!(Run::is_run(&inner_run));
    assert_eq!(Run::text(&inner_run), "cd");

    // The rendered frame: ink grew to the right and the underline sits below the glyph bottoms,
    // only under the composition run ("cd"), not under "ab".
    let pixels = host.pixels();
    let (max_x_b, max_y_b) = ink_bounds(&pixels, 200, 100);
    assert!(max_x_b > max_x_ab, "the rendered text grew to the right");
    assert!(
        max_y_b > max_y_ab,
        "the underline is drawn below the glyph bottoms ({max_y_ab} -> {max_y_b})"
    );
    // The underline covers exactly the advance of "cd": a rectangle inks every pixel column it
    // touches. The ink of "ab" says nothing about it, because font smoothing can widen a letter.
    let block_left = UIElement::transform_to_visual(&block, None).offset_x;
    let start = block_left + sample_advance("ab");
    let end = block_left + sample_advance("abcd");
    let columns: Vec<u32> = (0..200)
        .filter(|x| (max_y_ab + 1..=max_y_b).any(|y| pixels[((y * 200 + x) * 4 + 3) as usize] != 0))
        .collect();
    let (first, last) = (columns[0], columns[columns.len() - 1]);
    let numbers = format!("the run is {start:.3} to {end:.3}, the underline has ink in columns {first} to {last}");
    assert_eq!(first, start.floor() as u32, "the underline starts with the composition run: {numbers}");
    assert_eq!(last, end.ceil() as u32 - 1, "the underline ends with the composition run: {numbers}");

    // Golden candidate following the headless host conventions.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/golden-candidates/text-input-underline-100.png");
    host.write_png(&path).expect("write golden candidate");
    assert!(path.is_file(), "candidate {} exists", path.display());
    let bytes = std::fs::read(&path).expect("read candidate");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG header");
    let width = u32::from_be_bytes(bytes[16..20].try_into().expect("width bytes"));
    let height = u32::from_be_bytes(bytes[20..24].try_into().expect("height bytes"));
    assert_eq!((width, height), (200, 100));
    assert!(uno_text::has_font_source(), "the headless host installs the committed fonts");
}
