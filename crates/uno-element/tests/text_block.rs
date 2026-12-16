//! TextBlock layout and rendering tests (REND-03): the SPIKE-05 corpus, wrap/trim and inlines
//! oracle comparisons through the public TextBlock element (D-02, D-03), plus the tests
//! translated from Uno's TextBlock suites (D-12).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs

mod support;

use std::rc::Rc;

use serde::Deserialize;
use uno_base::Strong;
use uno_element::{FontFamily, TextBlock, UIElement};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_TEXTBLOCK_FONTFAMILY, PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_TEXTWRAPPING,
};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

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

fn size(width: f32, height: f32) -> SizeF {
    SizeF { width, height }
}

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
        TextBlock::set_text(&block, Value::Str(Rc::from(case.text())))
            .expect("TextBlock.Text");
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
