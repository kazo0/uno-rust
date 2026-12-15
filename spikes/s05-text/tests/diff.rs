//! Diff the `harfrust` harness against the HarfBuzz oracle (`evidence/oracle.json`).
//!
//! Both sides get the same committed font bytes, the same text and the same
//! feature set. Shaping is compared as raw 512-scale integers; clusters are
//! normalised to Unicode scalar indices on both sides.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Deserialize;
use s05_text::{shape, shape_utf16, utf16_offset_to_scalar, Glyph, SceneCase, Scenes};

#[derive(Debug, Deserialize)]
struct Oracle {
    #[serde(default)]
    #[allow(dead_code)]
    unicode_version: Option<String>,
    cases: Vec<OracleCase>,
}

#[derive(Debug, Deserialize)]
struct OracleCase {
    id: String,
    #[serde(default)]
    direction: Option<String>,
    #[serde(default)]
    features: Vec<s05_text::FeatureSpec>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    utf16: Option<Vec<u16>>,
    glyphs: Vec<OracleGlyph>,
}

#[derive(Debug, Deserialize)]
struct OracleGlyph {
    gid: u32,
    cluster_utf16: u32,
    x_advance: i32,
    y_advance: i32,
    x_offset: i32,
    y_offset: i32,
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn load_scenes() -> Scenes {
    let raw = std::fs::read_to_string(root().join("corpus/scenes.json")).expect("scenes.json");
    serde_json::from_str(&raw).expect("scenes.json parses")
}

fn load_oracle() -> Oracle {
    let raw = std::fs::read_to_string(root().join("evidence/oracle.json"))
        .expect("evidence/oracle.json (run run.ps1 to generate)");
    serde_json::from_str(&raw).expect("oracle.json parses")
}

fn font_bytes(name: &str) -> Vec<u8> {
    std::fs::read(root().join("fonts").join(name)).unwrap_or_else(|e| panic!("font {name}: {e}"))
}

/// A case's expected and actual glyph runs, side by side.
struct Comparison {
    id: String,
    expected: Vec<Glyph>,
    actual: Vec<Glyph>,
}

impl Comparison {
    fn matches(&self) -> bool {
        self.expected == self.actual
    }

    fn table(&self) -> String {
        let mut out = format!(
            "case {}: expected {} glyph(s), got {}\n  {:>5} {:>4} {:>7} | {:>5} {:>4} {:>7} | {}\n",
            self.id,
            self.expected.len(),
            self.actual.len(),
            "gid",
            "clu",
            "x_adv",
            "gid",
            "clu",
            "x_adv",
            "fields",
        );
        let n = self.expected.len().max(self.actual.len());
        for i in 0..n {
            let e = self.expected.get(i);
            let a = self.actual.get(i);
            let mut fields = Vec::new();
            match (e, a) {
                (Some(e), Some(a)) => {
                    if e.gid != a.gid {
                        fields.push("gid");
                    }
                    if e.cluster != a.cluster {
                        fields.push("cluster");
                    }
                    if e.x_advance != a.x_advance {
                        fields.push("x_advance");
                    }
                    if e.y_advance != a.y_advance {
                        fields.push("y_advance");
                    }
                    if e.x_offset != a.x_offset {
                        fields.push("x_offset");
                    }
                    if e.y_offset != a.y_offset {
                        fields.push("y_offset");
                    }
                }
                (Some(_), None) => fields.push("missing"),
                (None, Some(_)) => fields.push("extra"),
                (None, None) => {}
            }
            out.push_str(&format!(
                "  {:>5} {:>4} {:>7} | {:>5} {:>4} {:>7} | {}\n",
                fmt(e.map(|g| g.gid)),
                fmt(e.map(|g| g.cluster)),
                fmt(e.map(|g| g.x_advance)),
                fmt(a.map(|g| g.gid)),
                fmt(a.map(|g| g.cluster)),
                fmt(a.map(|g| g.x_advance)),
                fields.join(","),
            ));
        }
        out
    }
}

fn fmt<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map(|v| v.to_string()).unwrap_or_else(|| "-".to_string())
}

fn compare(case: &OracleCase, font: &[u8]) -> Comparison {
    let direction = match case.direction.as_deref() {
        Some("rtl") => harfrust::Direction::RightToLeft,
        _ => harfrust::Direction::LeftToRight,
    };
    let feats: Vec<harfrust::Feature> = case.features.iter().map(|f| f.to_harfrust()).collect();

    // `text` cases: Rust clusters are scalar indices; the oracle's UTF-16
    // offsets are mapped to scalar indices too. `utf16` cases (unpaired
    // surrogates) keep raw UTF-16 offsets on both sides.
    let actual = match (&case.text, &case.utf16) {
        (Some(text), _) => shape(font, text, direction, &feats),
        (None, Some(units)) => shape_utf16(font, units, direction, &feats),
        (None, None) => panic!("case {} has neither text nor utf16", case.id),
    };

    let expected: Vec<Glyph> = case
        .glyphs
        .iter()
        .map(|g| Glyph {
            gid: g.gid,
            cluster: match &case.text {
                Some(text) => utf16_scalar(text, g.cluster_utf16),
                None => g.cluster_utf16,
            },
            x_advance: g.x_advance,
            y_advance: g.y_advance,
            x_offset: g.x_offset,
            y_offset: g.y_offset,
        })
        .collect();

    Comparison {
        id: case.id.clone(),
        expected,
        actual,
    }
}

fn utf16_scalar(text: &str, offset: u32) -> u32 {
    utf16_offset_to_scalar(text, offset as usize) as u32
}

fn scene_index(scenes: Scenes) -> HashMap<String, SceneCase> {
    scenes.cases.into_iter().map(|c| (c.id.clone(), c)).collect()
}

#[test]
fn latin_hello_matches_oracle() {
    let oracle = load_oracle();
    let scenes = scene_index(load_scenes());

    let mut failures = Vec::new();
    let mut checked = 0;
    for case in &oracle.cases {
        let scene = scenes
            .get(&case.id)
            .unwrap_or_else(|| panic!("case {} missing from scenes.json", case.id));
        let bytes = font_bytes(&scene.font);
        let comparison = compare(case, &bytes);
        checked += 1;
        if !comparison.matches() {
            failures.push(comparison.table());
        }
    }

    assert!(checked > 0, "oracle.json has no cases");
    assert!(
        failures.is_empty(),
        "{} of {} case(s) differ:\n{}",
        failures.len(),
        checked,
        failures.join("\n")
    );
}
