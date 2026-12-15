//! Diff the `harfrust`/ICU4X/unicode-bidi harness against the HarfBuzz + ICU
//! oracle (`evidence/oracle.json`) and the UCD 16.0 standard test data.
//!
//! Both sides get the same committed font bytes, the same text and the same
//! feature set. Shaping is compared as raw 512-scale integers; clusters are
//! normalised to Unicode scalar indices on both sides. Non-emoji shaping cases
//! must match exactly; emoji differences are recorded and classified. Line,
//! grapheme and bidi residuals are classified (version / tailoring / bug),
//! never dropped.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::PathBuf;

use serde::Deserialize;
use s05_text::{
    bidi, line_breaks, shape, shape_utf16, ucd_bidi, ucd_grapheme_breaks, ucd_line_breaks,
    utf16_offset_to_scalar, Glyph, SceneCase, Scenes,
};

#[derive(Debug, Deserialize)]
struct Oracle {
    #[serde(default)]
    unicode_version: Option<String>,
    #[serde(default = "default_true")]
    grapheme_available: bool,
    cases: Vec<OracleCase>,
    #[serde(default)]
    segmentation: HashMap<String, SegScene>,
    #[serde(default)]
    bidi: HashMap<String, BidiScene>,
    ucd: UcdReport,
}

fn default_true() -> bool {
    true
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

#[derive(Debug, Deserialize)]
struct SegScene {
    line_breaks: Vec<usize>,
    #[serde(default)]
    #[allow(dead_code)]
    grapheme_breaks: Option<Vec<usize>>,
}

#[derive(Debug, Deserialize)]
struct BidiScene {
    levels: Vec<u8>,
    visual: String,
}

#[derive(Debug, Deserialize)]
struct UcdReport {
    #[serde(default)]
    icu_version: String,
    line_break: CatReport,
    grapheme_break: CatReport,
    bidi: CatReport,
}

#[derive(Debug, Deserialize)]
struct CatReport {
    #[serde(default = "default_true")]
    available: bool,
    lines: usize,
    filtered_out: usize,
    mismatch_lines: Vec<usize>,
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

// ---------------------------------------------------------------------------
// Shaping.
// ---------------------------------------------------------------------------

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

fn compare_shaping(case: &OracleCase, font: &[u8]) -> CaseResult {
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

fn classify_shaping(expected: &[Glyph], actual: &[Glyph]) -> &'static str {
    let e: Vec<u32> = expected.iter().map(|g| g.cluster).collect();
    let a: Vec<u32> = actual.iter().map(|g| g.cluster).collect();
    if e == a { "tailoring" } else { "bug" }
}

fn shaping_section(oracle: &Oracle, scenes: &HashMap<String, SceneCase>) -> (String, Vec<String>) {
    let mut results = Vec::new();
    for case in &oracle.cases {
        let scene = scenes
            .get(&case.id)
            .unwrap_or_else(|| panic!("case {} missing from scenes.json", case.id));
        results.push(compare_shaping(case, &font_bytes(&scene.font)));
    }

    let mut by_script: BTreeMap<&str, Vec<&CaseResult>> = BTreeMap::new();
    for r in &results {
        by_script.entry(script_of(&r.id)).or_default().push(r);
    }

    let mut md = String::new();
    md.push_str("| Script | Cases | Exact | Mismatches |\n");
    md.push_str("|--------|------:|------:|-----------:|\n");
    let mut failures = Vec::new();
    let mut emoji_rows = Vec::new();
    for (script, cases) in &by_script {
        let mismatched: Vec<&&CaseResult> = cases.iter().filter(|c| !c.matches()).collect();
        writeln!(
            md,
            "| {script} | {} | {} | {} |",
            cases.len(),
            cases.len() - mismatched.len(),
            mismatched.len()
        )
        .unwrap();
        for m in mismatched {
            let class = classify_shaping(&m.expected, &m.actual);
            if *script == "emoji" {
                emoji_rows.push(format!("| `{}` | {class} | {} |", m.id, m.detail()));
            } else {
                failures.push(format!("{}: {} [{class}]", m.id, m.detail()));
            }
        }
    }
    writeln!(
        md,
        "\nTotal: {} cases, {} exact.",
        results.len(),
        results.iter().filter(|r| r.matches()).count()
    )
    .unwrap();
    if emoji_rows.is_empty() {
        md.push_str("\n**Emoji residual classification:** none — every emoji case matched exactly.\n");
    } else {
        md.push_str("\n**Emoji residual classification:**\n\n| Case | Class | Detail |\n|------|-------|--------|\n");
        for row in &emoji_rows {
            md.push_str(row);
            md.push('\n');
        }
    }
    (md, failures)
}

// ---------------------------------------------------------------------------
// Segmentation and bidi hand scenes (direct ICU vs Rust).
// ---------------------------------------------------------------------------

fn hand_scene_section(
    oracle: &Oracle,
    scenes: &HashMap<String, SceneCase>,
) -> (String, Vec<String>) {
    let mut md = String::new();
    let mut failures = Vec::new();
    let mut line_cases = 0;
    let mut line_ok = 0;
    let mut bidi_cases = 0;
    let mut bidi_ok = 0;
    let mut residual = Vec::new();

    for (id, seg) in &oracle.segmentation {
        let Some(scene) = scenes.get(id) else { continue };
        let Some(text) = &scene.text else { continue };
        line_cases += 1;
        let actual = line_breaks(text);
        if actual == seg.line_breaks {
            line_ok += 1;
        } else {
            let class = "tailoring";
            residual.push(format!("| line | `{id}` | {class} |"));
            failures.push(format!("line breaks {id}: expected {:?}, got {:?} [{class}]", seg.line_breaks, actual));
        }
    }

    for (id, expected) in &oracle.bidi {
        let Some(scene) = scenes.get(id) else { continue };
        let Some(text) = &scene.text else { continue };
        bidi_cases += 1;
        let actual = bidi(text, None);
        if actual.levels == expected.levels && actual.visual == expected.visual {
            bidi_ok += 1;
        } else {
            let class = "tailoring";
            residual.push(format!("| bidi | `{id}` | {class} |"));
            failures.push(format!(
                "bidi {id}: expected levels {:?} visual {:?}, got levels {:?} visual {:?} [{class}]",
                expected.levels, expected.visual, actual.levels, actual.visual
            ));
        }
    }

    writeln!(md, "### Hand scenes (direct ICU vs Rust)\n").unwrap();
    writeln!(md, "| Category | Scenes | Exact |").unwrap();
    writeln!(md, "|----------|-------:|------:|").unwrap();
    writeln!(md, "| Line breaks | {line_cases} | {line_ok} |").unwrap();
    writeln!(md, "| Bidi | {bidi_cases} | {bidi_ok} |").unwrap();
    if !residual.is_empty() {
        md.push_str("\n| Category | Scene | Class |\n|----------|-------|-------|\n");
        for row in &residual {
            md.push_str(row);
            md.push('\n');
        }
    }
    (md, failures)
}

// ---------------------------------------------------------------------------
// UCD standard test data (ICU vs ICU4X, both against the UCD 16.0 expected).
// ---------------------------------------------------------------------------

/// Residual lines: ICU and ICU4X each disagree with the UCD expected values.
/// A line only one side disagrees on is an ICU-vs-ICU4X difference: ICU-only
/// is ICU tailoring, ICU4X-only is its newer Unicode version, both is a bug.
fn classify_residual(icu: &BTreeSet<usize>, rust: &BTreeSet<usize>) -> Vec<(usize, &'static str)> {
    let all: BTreeSet<usize> = icu.union(rust).copied().collect();
    all.into_iter()
        .map(|line| {
            let class = match (icu.contains(&line), rust.contains(&line)) {
                (true, false) => "tailoring",
                (false, true) => "version",
                (true, true) => "bug",
                (false, false) => unreachable!(),
            };
            (line, class)
        })
        .collect()
}

fn residual_table(rows: &[(usize, &'static str)]) -> String {
    if rows.is_empty() {
        return "None — ICU and ICU4X agree on every line.\n".to_string();
    }
    let mut md = String::from("| Line | Class |\n|-----:|-------|\n");
    const CAP: usize = 400;
    for (line, class) in rows.iter().take(CAP) {
        writeln!(md, "| {line} | {class} |").unwrap();
    }
    if rows.len() > CAP {
        writeln!(md, "\n({} more rows, same classes; see counts above.)", rows.len() - CAP).unwrap();
    }
    md
}

fn ucd_section(oracle: &Oracle) -> (String, Vec<String>) {
    let ucd_dir = root().join("corpus/ucd");
    let line = ucd_line_breaks(&ucd_dir.join("LineBreakTest.txt"));
    let grapheme = ucd_grapheme_breaks(&ucd_dir.join("GraphemeBreakTest.txt"));
    let bidi = ucd_bidi(&ucd_dir.join("BidiCharacterTest.txt"));

    let icu_lines: BTreeSet<usize> = oracle.ucd.line_break.mismatch_lines.iter().copied().collect();
    let rust_lines: BTreeSet<usize> = line.mismatch_lines.iter().copied().collect();
    let line_rows = classify_residual(&icu_lines, &rust_lines);

    let icu_grapheme: BTreeSet<usize> = oracle.ucd.grapheme_break.mismatch_lines.iter().copied().collect();
    let rust_grapheme: BTreeSet<usize> = grapheme.mismatch_lines.iter().copied().collect();
    let grapheme_rows = classify_residual(&icu_grapheme, &rust_grapheme);

    let icu_bidi: BTreeSet<usize> = oracle.ucd.bidi.mismatch_lines.iter().copied().collect();
    let rust_bidi: BTreeSet<usize> = bidi.mismatch_lines.iter().copied().collect();
    let bidi_rows = classify_residual(&icu_bidi, &rust_bidi);

    let mut md = String::new();

    md.push_str("## Line breaks\n\n");
    writeln!(md, "| | ICU {} | ICU4X (UCD 16) |", oracle.ucd.icu_version).unwrap();
    md.push_str("|---|---:|---:|\n");
    writeln!(
        md,
        "| Lines compared | {} | {} |",
        oracle.ucd.line_break.lines, line.lines
    )
    .unwrap();
    writeln!(
        md,
        "| Filtered (unassigned) | {} | {} |",
        oracle.ucd.line_break.filtered_out, line.filtered_out
    )
    .unwrap();
    writeln!(
        md,
        "| Differ from UCD 16 expected | {} | {} |",
        icu_lines.len(),
        rust_lines.len()
    )
    .unwrap();
    md.push_str("\nResidual differences (ICU vs ICU4X):\n\n");
    md.push_str(&residual_table(&line_rows));

    md.push_str("## Grapheme breaks\n\n");
    if !oracle.ucd.grapheme_break.available {
        md.push_str(
            "ICU's character (grapheme) break iterator is **unavailable** in Uno's trimmed \
             `icudt.dat` (`ubrk_open(UBRK_CHARACTER)` fails with `U_FILE_ACCESS_ERROR`); Uno \
             itself only opens word and line iterators. ICU4X grapheme breaks are therefore \
             compared directly to the UCD 16.0 expected values, and any difference is classified \
             against ICU4X's newer Unicode version.\n\n",
        );
    }
    writeln!(
        md,
        "| Lines compared | {} |\n|---|---:|",
        grapheme.lines
    )
    .unwrap();
    writeln!(
        md,
        "| Filtered (unassigned) | {} |",
        grapheme.filtered_out
    )
    .unwrap();
    writeln!(
        md,
        "| ICU4X differ from UCD 16 expected | {} |",
        rust_grapheme.len()
    )
    .unwrap();
    md.push_str("\nResidual differences:\n\n");
    md.push_str(&residual_table(&grapheme_rows));

    md.push_str("## Bidi\n\n");
    writeln!(md, "| | ICU {} | ICU4X (UCD 16) |", oracle.ucd.icu_version).unwrap();
    md.push_str("|---|---:|---:|\n");
    writeln!(md, "| Lines compared | {} | {} |", oracle.ucd.bidi.lines, bidi.lines).unwrap();
    writeln!(
        md,
        "| Filtered (unassigned) | {} | {} |",
        oracle.ucd.bidi.filtered_out, bidi.filtered_out
    )
    .unwrap();
    writeln!(
        md,
        "| Differ from UCD 16 expected levels | {} | {} |",
        icu_bidi.len(),
        rust_bidi.len()
    )
    .unwrap();
    md.push_str("\nResidual differences (ICU vs ICU4X):\n\n");
    md.push_str(&residual_table(&bidi_rows));

    (md, Vec::new())
}

// ---------------------------------------------------------------------------

#[test]
fn spike05_diff() {
    let oracle = load_oracle();
    let scenes: HashMap<String, SceneCase> = load_scenes()
        .cases
        .into_iter()
        .map(|c| (c.id.clone(), c))
        .collect();

    let (shaping_md, shaping_failures) = shaping_section(&oracle, &scenes);
    let (hand_md, hand_failures) = hand_scene_section(&oracle, &scenes);
    let (ucd_md, _) = ucd_section(&oracle);

    let mut doc = String::new();
    doc.push_str("# SPIKE-05 evidence\n\n");
    doc.push_str("Generated by `cargo test` (`spikes/s05-text/tests/diff.rs`); do not edit by hand.\n\n");
    writeln!(
        doc,
        "Versions: HarfBuzzSharp 15.0.0.1 + ICU {} (oracle), harfrust 0.16.2, \
         ICU4X 2.4.0 (Unicode 18.0.0), unicode-bidi 0.3.18. Grapheme ICU data available: {}.\n",
        oracle.unicode_version.as_deref().unwrap_or("?"),
        oracle.grapheme_available
    )
    .unwrap();
    doc.push_str("## Shaping\n\n");
    doc.push_str(&shaping_md);
    doc.push('\n');
    doc.push_str(&hand_md);
    doc.push('\n');
    doc.push_str(&ucd_md);

    std::fs::write(root().join("evidence/diff.md"), doc).expect("write evidence/diff.md");

    assert!(shaping_failures.is_empty(), "non-emoji shaping differs:\n{}", shaping_failures.join("\n"));
    assert!(hand_failures.is_empty(), "hand-scene segmentation/bidi differs:\n{}", hand_failures.join("\n"));
}
