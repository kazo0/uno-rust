//! Diff the `harfrust` harness against the HarfBuzz oracle (`evidence/oracle.json`).
//!
//! Both sides get the same committed font bytes, the same text and the same
//! feature set. Shaping is compared as raw 512-scale integers; clusters are
//! normalised to Unicode scalar indices on both sides. Non-emoji cases must
//! match exactly; emoji differences are recorded and classified, never dropped.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::PathBuf;

use serde::Deserialize;
use s05_text::{shape, shape_utf16, utf16_offset_to_scalar, Glyph, SceneCase, Scenes};

#[derive(Debug, Deserialize)]
struct Oracle {
    #[serde(default)]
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

fn script_of(id: &str) -> &str {
    id.split('-').next().unwrap_or(id)
}

struct CaseResult {
    id: String,
    expected: Vec<Glyph>,
    actual: Vec<Glyph>,
}

impl CaseResult {
    fn matches(&self) -> bool {
        self.expected == self.actual
    }

    fn detail(&self) -> String {
        format!(
            "expected {} glyph(s) [{}], got {} [{}]",
            self.expected.len(),
            gids(&self.expected),
            self.actual.len(),
            gids(&self.actual)
        )
    }
}

fn gids(glyphs: &[Glyph]) -> String {
    glyphs
        .iter()
        .map(|g| g.gid.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn compare(case: &OracleCase, font: &[u8]) -> CaseResult {
    let direction = match case.direction.as_deref() {
        Some("rtl") => harfrust::Direction::RightToLeft,
        _ => harfrust::Direction::LeftToRight,
    };
    let feats: Vec<harfrust::Feature> = case.features.iter().map(|f| f.to_harfrust()).collect();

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
                Some(text) => utf16_offset_to_scalar(text, g.cluster_utf16 as usize) as u32,
                None => g.cluster_utf16,
            },
            x_advance: g.x_advance,
            y_advance: g.y_advance,
            x_offset: g.x_offset,
            y_offset: g.y_offset,
        })
        .collect();

    CaseResult {
        id: case.id.clone(),
        expected,
        actual,
    }
}

/// A shaping residual is classified, never silenced. Different clusters mean
/// the harness mapped input to glyphs differently (`bug`); same clusters with
/// different glyphs is a feature/ligature selection difference (`tailoring`).
fn classify(expected: &[Glyph], actual: &[Glyph]) -> &'static str {
    let e: Vec<u32> = expected.iter().map(|g| g.cluster).collect();
    let a: Vec<u32> = actual.iter().map(|g| g.cluster).collect();
    if e == a { "tailoring" } else { "bug" }
}

fn scene_index(scenes: Scenes) -> HashMap<String, SceneCase> {
    scenes.cases.into_iter().map(|c| (c.id.clone(), c)).collect()
}

struct ShapingOutcome {
    markdown: String,
    failures: Vec<String>,
}

fn shaping_outcome(oracle: &Oracle, scenes: &HashMap<String, SceneCase>) -> ShapingOutcome {
    let mut results: Vec<CaseResult> = Vec::new();
    for case in &oracle.cases {
        let scene = scenes
            .get(&case.id)
            .unwrap_or_else(|| panic!("case {} missing from scenes.json", case.id));
        let bytes = font_bytes(&scene.font);
        results.push(compare(case, &bytes));
    }

    let mut by_script: BTreeMap<&str, Vec<&CaseResult>> = BTreeMap::new();
    for r in &results {
        by_script.entry(script_of(&r.id)).or_default().push(r);
    }

    let mut markdown = String::new();
    markdown.push_str("| Script | Cases | Exact | Mismatches |\n");
    markdown.push_str("|--------|------:|------:|-----------:|\n");
    let mut failures = Vec::new();
    let mut emoji_rows = Vec::new();

    for (script, cases) in &by_script {
        let mismatched: Vec<&&CaseResult> = cases.iter().filter(|c| !c.matches()).collect();
        let exact = cases.len() - mismatched.len();
        writeln!(
            markdown,
            "| {script} | {} | {exact} | {} |",
            cases.len(),
            mismatched.len()
        )
        .unwrap();

        for m in &mismatched {
            let class = classify(&m.expected, &m.actual);
            if *script == "emoji" {
                emoji_rows.push(format!("| `{}` | {class} | {} |", m.id, m.detail()));
            } else {
                failures.push(format!("{}: {} [{class}]", m.id, m.detail()));
            }
        }
    }

    writeln!(
        markdown,
        "\nTotal: {} cases, {} exact, {} mismatch(es).",
        results.len(),
        results.iter().filter(|r| r.matches()).count(),
        results.iter().filter(|r| !r.matches()).count()
    )
    .unwrap();

    if emoji_rows.is_empty() {
        markdown.push_str("\n**Emoji residual classification:** none — every emoji case matched exactly.\n");
    } else {
        markdown.push_str("\n**Emoji residual classification:**\n\n| Case | Class | Detail |\n|------|-------|--------|\n");
        for row in &emoji_rows {
            markdown.push_str(row);
            markdown.push('\n');
        }
    }

    ShapingOutcome { markdown, failures }
}

fn write_evidence(shaping: &str) {
    let mut doc = String::new();
    doc.push_str("# SPIKE-05 evidence\n\n");
    doc.push_str("Generated by `cargo test` (`spikes/s05-text/tests/diff.rs`); do not edit by hand.\n\n");
    doc.push_str("## Shaping\n\n");
    doc.push_str(shaping);
    let path = root().join("evidence/diff.md");
    std::fs::write(&path, doc).expect("write evidence/diff.md");
}

#[test]
fn shaping_matches_oracle() {
    let oracle = load_oracle();
    let scenes = scene_index(load_scenes());

    let outcome = shaping_outcome(&oracle, &scenes);
    write_evidence(&outcome.markdown);

    assert!(
        outcome.failures.is_empty(),
        "{} non-emoji case(s) differ:\n{}",
        outcome.failures.len(),
        outcome.failures.join("\n")
    );
}
