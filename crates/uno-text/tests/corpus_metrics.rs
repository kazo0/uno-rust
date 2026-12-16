//! SPIKE-05 corpus layout metrics against the Uno TextBlock oracle (REND-03): every corpus string
//! measures to the same width and height as Uno at scales 1.00 and 1.50.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs:1680-1708
//!
//! The oracle scene (`tools/oracles/layout-oracle/Scenes/TextCorpusScenes.cs`) lays out one
//! TextBlock per case at FontSize 16, NoWrap, in the case's committed font, and records
//! DesiredSize. The Rust side lays out the same string with `UnicodeText` and applies the
//! TextBlock measure/rounding model from `tests/support/mod.rs`.

mod support;

use serde::Deserialize;
use support::{committed_source, family_of, load_oracle, provider, textblock_desired};
use uno_gfx::SizeF;
use uno_text::{
    TextParagraphProperties, TextRunProperties, TextWrapping, UnicodeText, install_font_provider,
    reset_font_cache,
};

const SCALES: [&str; 2] = ["1.00", "1.50"];
const FONT_SIZE: f32 = 16.0;
/// The oracle panel measures each corpus TextBlock at this available width (TextMeasurePanel).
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
    fn utf16(&self) -> Vec<u16> {
        match (&self.text, &self.utf16) {
            (Some(text), _) => text.encode_utf16().collect(),
            (None, Some(units)) => units.clone(),
            (None, None) => panic!("case {} has neither text nor utf16", self.id),
        }
    }
}

fn load_scenes() -> Scenes {
    let path = support::repo_root().join("spikes/s05-text/corpus/scenes.json");
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&raw).expect("scenes.json parses")
}

fn single_line_layout(family: &str) -> (TextParagraphProperties, TextRunProperties) {
    let run = TextRunProperties {
        font_family: Some(family.to_owned()),
        font_size: FONT_SIZE,
        ..TextRunProperties::default()
    };
    let paragraph = TextParagraphProperties {
        text_wrapping: TextWrapping::NoWrap,
        ..TextParagraphProperties::default()
    };
    (paragraph, run)
}

#[test]
fn corpus_single_line_matches_uno() {
    reset_font_cache();
    install_font_provider(provider());
    let mut source = committed_source();
    let scenes = load_scenes();

    // The SPIKE-05 corpus is 40 cases; assert the count so a shrunken oracle can never pass
    // vacuously.
    assert_eq!(scenes.cases.len(), 40, "SPIKE-05 corpus case count");

    let mut compared = 0usize;
    let mut mismatches: Vec<String> = Vec::new();
    for scale_text in SCALES {
        let oracle = load_oracle("text-corpus", scale_text);
        let scale: f32 = scale_text.parse().expect("scale parses");
        for case in &scenes.cases {
            let node = oracle.node(&case.id);
            let units = case.utf16();
            let (paragraph, run) = single_line_layout(family_of(&case.font));
            let mut layout = UnicodeText::new(&units, run, paragraph);
            let calculated = layout.measure(
                &mut source,
                SizeF {
                    width: CORPUS_AVAILABLE_WIDTH,
                    height: f32::INFINITY,
                },
                None,
            );
            let desired = textblock_desired(
                calculated,
                SizeF {
                    width: CORPUS_AVAILABLE_WIDTH,
                    height: f32::INFINITY,
                },
                scale,
            );
            compared += 1;
            let expected = [node.desired[0] as f32, node.desired[1] as f32];
            if desired != expected {
                mismatches.push(format!(
                    "{} @{scale_text}: rust {desired:?} (raw {:?}) != oracle {expected:?}",
                    case.id,
                    [calculated.width, calculated.height]
                ));
            }
        }
    }

    assert_eq!(
        compared,
        scenes.cases.len() * SCALES.len(),
        "every corpus case compared at both scales"
    );
    assert!(
        mismatches.is_empty(),
        "{} of {compared} corpus measurements differ from Uno:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}
