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
    FlowDirection, LineStackingStrategy, TextAlignment, TextParagraphProperties, TextRunProperties,
    TextTrimming, TextWrapping, UnicodeText, install_font_provider, reset_font_cache,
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

const WRAP_TRIM_STRINGS: [(&str, &str, &str); 3] = [
    ("latin", "The quick brown fox jumps over the lazy dog", "Noto Sans"),
    (
        "arabic",
        "مرحبا بالعالم، هذا نص عربي طويل بما يكفي ليلتف",
        "Noto Sans Arabic",
    ),
    ("mixed", "Hello مرحبا world مرحبا 123", "Noto Sans"),
];

/// Mirrors `TextWrapTrimScene.Build` in the oracle: the same names, strings and properties.
fn wrap_trim_cases() -> Vec<(String, String, &'static str, TextParagraphProperties)> {
    let mut cases = Vec::new();
    let wrappings = [
        TextWrapping::NoWrap,
        TextWrapping::Wrap,
        TextWrapping::WrapWholeWords,
    ];
    let trimmings = [
        TextTrimming::None,
        TextTrimming::CharacterEllipsis,
        TextTrimming::WordEllipsis,
        TextTrimming::Clip,
    ];
    for (name, text, family) in WRAP_TRIM_STRINGS {
        for wrapping in wrappings {
            for trimming in trimmings {
                cases.push((
                    format!("wrap-{wrapping:?}-{trimming:?}-{name}"),
                    text.to_owned(),
                    family,
                    TextParagraphProperties {
                        text_wrapping: wrapping,
                        text_trimming: trimming,
                        ..TextParagraphProperties::default()
                    },
                ));
            }
        }
        cases.push((
            format!("maxlines2-{name}"),
            text.to_owned(),
            family,
            TextParagraphProperties {
                text_wrapping: TextWrapping::Wrap,
                text_trimming: TextTrimming::CharacterEllipsis,
                max_lines: 2,
                ..TextParagraphProperties::default()
            },
        ));
        for strategy in [
            LineStackingStrategy::MaxHeight,
            LineStackingStrategy::BlockLineHeight,
        ] {
            cases.push((
                format!("lineheight24-{strategy:?}-{name}"),
                text.to_owned(),
                family,
                TextParagraphProperties {
                    text_wrapping: TextWrapping::Wrap,
                    line_height: 24.0,
                    line_stacking_strategy: strategy,
                    ..TextParagraphProperties::default()
                },
            ));
        }
        for alignment in [
            TextAlignment::Center,
            TextAlignment::Right,
            TextAlignment::Justify,
        ] {
            cases.push((
                format!("align-{alignment:?}-{name}"),
                text.to_owned(),
                family,
                TextParagraphProperties {
                    text_wrapping: TextWrapping::Wrap,
                    text_alignment: alignment,
                    ..TextParagraphProperties::default()
                },
            ));
        }
        cases.push((
            format!("flow-rtl-{name}"),
            text.to_owned(),
            family,
            TextParagraphProperties {
                text_wrapping: TextWrapping::Wrap,
                flow_direction: FlowDirection::RightToLeft,
                ..TextParagraphProperties::default()
            },
        ));
    }
    cases
}

#[test]
fn corpus_wrap_trim_matches_uno() {
    reset_font_cache();
    install_font_provider(provider());
    let mut source = committed_source();
    let cases = wrap_trim_cases();
    assert_eq!(cases.len(), 57, "wrap/trim scene node count");

    let available = SizeF {
        width: 120.0,
        height: f32::INFINITY,
    };
    let mut compared = 0usize;
    let mut mismatches: Vec<String> = Vec::new();
    for scale_text in SCALES {
        let oracle = load_oracle("text-wrap-trim", scale_text);
        let scale: f32 = scale_text.parse().expect("scale parses");
        for (name, text, family, paragraph) in &cases {
            let node = oracle.node(name);
            let units: Vec<u16> = text.encode_utf16().collect();
            let run = TextRunProperties {
                font_family: Some((*family).to_owned()),
                font_size: FONT_SIZE,
                ..TextRunProperties::default()
            };
            let mut layout = UnicodeText::new(&units, run, paragraph.clone());
            let calculated = layout.measure(&mut source, available, None);
            let desired = textblock_desired(calculated, available, scale);
            compared += 1;
            let expected = [node.desired[0] as f32, node.desired[1] as f32];
            if desired != expected {
                let lines: Vec<_> = layout.lines().iter().map(|l| (l.start, l.end, l.width, l.height)).collect();
                mismatches.push(format!(
                    "{name} @{scale_text}: rust {desired:?} (raw {:?}, lines {lines:?}) != oracle {expected:?}",
                    [calculated.width, calculated.height]
                ));
            }
        }
    }

    assert_eq!(compared, cases.len() * SCALES.len());
    assert!(
        mismatches.is_empty(),
        "{} of {compared} wrap/trim measurements differ from Uno:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}
