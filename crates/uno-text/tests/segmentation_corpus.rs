//! ICU4X segmentation and unicode-bidi diff against the SPIKE-05 oracle and UCD 16.0 data
//! (REND-03, ADR 0004).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.ICU.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs
//!
//! All `uno-text` indices are UTF-16 code-unit offsets. The SPIKE-05 oracle stores segmentation
//! and bidi results per Unicode scalar, so the tests convert the oracle values to UTF-16 offsets
//! before comparing. The UCD residual line lists are the SPIKE-05 classification (Unicode 18
//! ICU4X data vs ICU 77's Unicode 16 data; no `bug`-class differences).

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Deserialize;
use uno_text::{
    FlowDirection, bidi_paragraph, bidi_paragraph_with_base, grapheme_breaks,
    is_right_to_left_paragraph, line_breaks, visual_order, word_breaks,
};

fn spike_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spikes/s05-text")
}

#[derive(Debug, Deserialize)]
struct Oracle {
    segmentation: HashMap<String, SegScene>,
    bidi: HashMap<String, BidiScene>,
    ucd: UcdReport,
}

#[derive(Debug, Deserialize)]
struct SegScene {
    line_breaks: Vec<usize>,
}

#[derive(Debug, Deserialize)]
struct BidiScene {
    levels: Vec<u8>,
    visual: String,
}

#[derive(Debug, Deserialize)]
struct UcdReport {
    line_break: CatReport,
    grapheme_break: CatReport,
    bidi: CatReport,
}

#[derive(Debug, Deserialize)]
struct CatReport {
    #[serde(default = "default_true")]
    available: bool,
    mismatch_lines: Vec<usize>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct Scenes {
    cases: Vec<SceneCase>,
}

#[derive(Debug, Deserialize)]
struct SceneCase {
    id: String,
    #[serde(default)]
    text: Option<String>,
}

fn load_oracle() -> Oracle {
    let raw = std::fs::read_to_string(spike_root().join("evidence/oracle.json"))
        .expect("spikes/s05-text/evidence/oracle.json");
    serde_json::from_str(&raw).expect("oracle.json parses")
}

fn load_scenes() -> Scenes {
    let raw = std::fs::read_to_string(spike_root().join("corpus/scenes.json"))
        .expect("spikes/s05-text/corpus/scenes.json");
    serde_json::from_str(&raw).expect("scenes.json parses")
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Unicode scalar index -> UTF-16 code-unit offset.
fn scalar_to_utf16(text: &str, scalar: usize) -> usize {
    text.chars().take(scalar).map(char::len_utf16).sum()
}

/// Expands per-scalar bidi levels to per-UTF-16-unit levels (a surrogate pair shares its
/// scalar's level).
fn expand_levels(text: &str, levels: &[u8]) -> Vec<u8> {
    let mut expanded = Vec::with_capacity(text.encode_utf16().count());
    for (ch, &level) in text.chars().zip(levels) {
        for _ in 0..ch.len_utf16() {
            expanded.push(level);
        }
    }
    expanded
}

/// Collapses per-UTF-16-unit levels to per-scalar levels (the level at the scalar's first unit).
fn collapse_levels(text: &str, levels: &[u8]) -> Vec<u8> {
    let mut collapsed = Vec::new();
    let mut offset = 0;
    for ch in text.chars() {
        collapsed.push(levels[offset]);
        offset += ch.len_utf16();
    }
    collapsed
}

// ---- hand scenes (direct ICU vs Rust) ----

#[test]
fn line_breaks_match_oracle_scenes() {
    let oracle = load_oracle();
    let scenes: HashMap<String, String> = load_scenes()
        .cases
        .into_iter()
        .filter_map(|case| case.text.map(|text| (case.id, text)))
        .collect();

    let mut compared = 0;
    let mut mismatches = Vec::new();
    for (id, seg) in &oracle.segmentation {
        let Some(text) = scenes.get(id) else {
            continue;
        };
        if text.is_empty() {
            // The empty-input edge is asserted separately (the port returns no breaks).
            continue;
        }
        compared += 1;
        let units = utf16(text);
        let expected: Vec<usize> = seg
            .line_breaks
            .iter()
            .map(|&scalar| scalar_to_utf16(text, scalar))
            .collect();
        let actual = line_breaks(&units);
        if actual != expected {
            mismatches.push(format!("{id}: expected {expected:?}, got {actual:?}"));
        }
    }
    assert_eq!(compared, 31, "non-empty SPIKE-05 line-break hand scenes (37 scenes, 6 empty)");
    assert!(
        mismatches.is_empty(),
        "line breaks differ from ICU:\n{}",
        mismatches.join("\n")
    );
}

#[test]
fn bidi_levels_match_oracle_scenes() {
    let oracle = load_oracle();
    let scenes: HashMap<String, String> = load_scenes()
        .cases
        .into_iter()
        .filter_map(|case| case.text.map(|text| (case.id, text)))
        .collect();

    let mut compared = 0;
    let mut mismatches = Vec::new();
    for (id, expected) in &oracle.bidi {
        let Some(text) = scenes.get(id) else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        compared += 1;
        let units = utf16(text);
        let paragraph = bidi_paragraph(&units, FlowDirection::LeftToRight);
        let expected_levels = expand_levels(text, &expected.levels);
        if paragraph.levels != expected_levels {
            mismatches.push(format!(
                "{id}: levels expected {expected_levels:?}, got {:?}",
                paragraph.levels
            ));
        }
        if paragraph.visual != expected.visual {
            mismatches.push(format!(
                "{id}: visual expected {:?}, got {:?}",
                expected.visual, paragraph.visual
            ));
        }
    }
    assert_eq!(compared, 31, "non-empty SPIKE-05 bidi hand scenes (37 scenes, 6 empty)");
    assert!(
        mismatches.is_empty(),
        "bidi differs from ICU:\n{}",
        mismatches.join("\n")
    );
}

#[test]
fn bidi_paragraph_level_follows_first_strong_character() {
    // Unicode rules P2-P3 (Uno IsRightToLeftParagraph): first strong char wins, else the flow.
    let arabic = utf16("مرحبا");
    assert!(is_right_to_left_paragraph(&arabic, FlowDirection::LeftToRight));
    assert!(is_right_to_left_paragraph(&arabic, FlowDirection::RightToLeft));
    let latin = utf16("Hello");
    assert!(!is_right_to_left_paragraph(&latin, FlowDirection::RightToLeft));
    let digits = utf16("123");
    assert!(!is_right_to_left_paragraph(&digits, FlowDirection::LeftToRight));
    assert!(is_right_to_left_paragraph(&digits, FlowDirection::RightToLeft));
    assert!(!is_right_to_left_paragraph(&[], FlowDirection::LeftToRight));
    assert!(is_right_to_left_paragraph(&[], FlowDirection::RightToLeft));
    assert_eq!(bidi_paragraph(&arabic, FlowDirection::LeftToRight).para_level, 1);
    assert_eq!(bidi_paragraph(&latin, FlowDirection::RightToLeft).para_level, 0);
}

#[test]
fn bidi_visual_runs_cover_text_in_visual_order() {
    let oracle = load_oracle();
    let scenes: HashMap<String, String> = load_scenes()
        .cases
        .into_iter()
        .filter_map(|case| case.text.map(|text| (case.id, text)))
        .collect();
    let mut compared = 0;
    for id in oracle.bidi.keys() {
        let Some(text) = scenes.get(id) else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        compared += 1;
        let units = utf16(text);
        let paragraph = bidi_paragraph(&units, FlowDirection::LeftToRight);

        // Runs partition the logical text exactly once and each carries its start's level.
        let mut covered = vec![false; units.len()];
        for run in &paragraph.runs {
            assert!(
                run.logical_start + run.length <= units.len(),
                "{id}: run out of bounds"
            );
            assert_eq!(
                run.level,
                paragraph.levels[run.logical_start],
                "{id}: run level matches the logical start's level"
            );
            for (offset, slot) in covered[run.logical_start..run.logical_start + run.length]
                .iter_mut()
                .enumerate()
            {
                assert!(
                    !*slot,
                    "{id}: runs overlap at {}",
                    run.logical_start + offset
                );
                *slot = true;
            }
        }
        assert!(covered.iter().all(|&c| c), "{id}: runs cover the paragraph");

        // The visual block order of the runs (from the L2 reordering of the levels) is the
        // order of `runs`, as ubidi_getVisualRun reports them.
        let order = visual_order(&paragraph.levels);
        let run_of = |logical: usize| {
            paragraph
                .runs
                .iter()
                .position(|run| logical >= run.logical_start && logical < run.logical_start + run.length)
                .expect("every index belongs to a run")
        };
        let mut block_order: Vec<usize> = Vec::new();
        for &logical in &order {
            let run = run_of(logical);
            if block_order.last() != Some(&run) {
                block_order.push(run);
            }
        }
        let expected: Vec<usize> = (0..paragraph.runs.len()).collect();
        assert_eq!(block_order, expected, "{id}: runs are in visual order");
    }
    assert_eq!(compared, 31, "non-empty SPIKE-05 bidi hand scenes");
}

#[test]
fn visual_order_matches_uno_reordering() {
    let oracle = load_oracle();
    let scenes: HashMap<String, String> = load_scenes()
        .cases
        .into_iter()
        .filter_map(|case| case.text.map(|text| (case.id, text)))
        .collect();
    let mut compared = 0;
    for (id, expected) in &oracle.bidi {
        let Some(text) = scenes.get(id) else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        compared += 1;
        let units = utf16(text);
        let paragraph = bidi_paragraph(&units, FlowDirection::LeftToRight);
        let order = visual_order(&paragraph.levels);
        let reordered: Vec<u16> = order.iter().map(|&index| units[index]).collect();
        assert_eq!(
            String::from_utf16_lossy(&reordered),
            expected.visual,
            "{id}: L2 reordering of levels"
        );
    }
    assert_eq!(compared, 31, "non-empty SPIKE-05 bidi hand scenes");
}

// ---- graphemes ----

#[test]
fn grapheme_breaks_never_split_clusters() {
    // ZWJ emoji family: one cluster (11 UTF-16 code units).
    let zwj: Vec<u16> = utf16("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}");
    assert_eq!(grapheme_breaks(&zwj), vec![0, zwj.len()]);

    // Regional-indicator flag pair: one cluster.
    let flag = utf16("\u{1F1FA}\u{1F1F8}");
    assert_eq!(grapheme_breaks(&flag), vec![0, flag.len()]);

    // Base + combining mark: one cluster.
    let mark = utf16("e\u{0308}");
    assert_eq!(grapheme_breaks(&mark), vec![0, mark.len()]);

    // A surrogate pair is never split between its high and low unit.
    let emoji = utf16("\u{1F600}");
    assert_eq!(grapheme_breaks(&emoji), vec![0, emoji.len()]);

    // Unpaired surrogate: valid UTF-16 indices, no panic, no split of a following pair.
    let unpaired: Vec<u16> = vec![0xD83D, b'a' as u16, 0xD83D, 0xDE00];
    let breaks = grapheme_breaks(&unpaired);
    assert_eq!(breaks.first(), Some(&0));
    assert_eq!(breaks.last(), Some(&unpaired.len()));
    assert!(
        !breaks.contains(&3),
        "the valid surrogate pair at 2..4 is not split: {breaks:?}"
    );
}

#[test]
fn single_code_unit_returns_one_grapheme() {
    assert_eq!(grapheme_breaks(&[b'A' as u16]), vec![0, 1]);
    assert_eq!(grapheme_breaks(&[0xD83D]), vec![0, 1]);
}

#[test]
fn word_breaks_find_words() {
    let units = utf16("load ICU");
    let breaks = word_breaks(&units);
    assert_eq!(breaks.first(), Some(&0));
    assert_eq!(breaks.last(), Some(&units.len()));
    assert!(breaks.contains(&4), "word boundary after 'load': {breaks:?}");
    assert!(breaks.contains(&5), "word boundary before 'ICU': {breaks:?}");
}

#[test]
fn empty_input_returns_no_breaks_or_runs() {
    assert_eq!(line_breaks(&[]), Vec::<usize>::new());
    assert_eq!(word_breaks(&[]), Vec::<usize>::new());
    assert_eq!(grapheme_breaks(&[]), Vec::<usize>::new());
    let paragraph = bidi_paragraph(&[], FlowDirection::LeftToRight);
    assert!(paragraph.levels.is_empty());
    assert!(paragraph.runs.is_empty());
    assert!(paragraph.visual.is_empty());
    assert_eq!(visual_order(&[]), Vec::<usize>::new());
}

#[test]
fn utf16_offsets_lie_on_grapheme_boundaries() {
    let samples: Vec<Vec<u16>> = vec![
        utf16("Hello, Uno!"),
        utf16("مرحبا بالعالم، هذا نص عربي"),
        utf16("क्\u{0937}त्रिय"),
        utf16("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"),
        utf16("\u{1F1FA}\u{1F1F8}"),
        vec![0xD83D, b'a' as u16, b'b' as u16, 0xDE00],
    ];
    for units in &samples {
        let graphemes = grapheme_breaks(units);
        for offset in line_breaks(units)
            .into_iter()
            .chain(word_breaks(units))
        {
            assert!(offset <= units.len(), "offset {offset} out of range");
            assert!(
                graphemes.contains(&offset),
                "offset {offset} is not a grapheme boundary in {graphemes:?}"
            );
        }
        let paragraph = bidi_paragraph(units, FlowDirection::LeftToRight);
        assert_eq!(paragraph.levels.len(), units.len());
        for run in &paragraph.runs {
            assert!(run.logical_start <= units.len());
            assert!(run.logical_start + run.length <= units.len());
        }
    }
}

// ---- UCD 16.0 standard test data ----

/// Parses "× 0020 × 0308 ÷" into text and scalar break indices (seeded with 0, as SPIKE-05).
fn parse_break_line(line: &str) -> (String, Vec<usize>) {
    let mut cps = Vec::new();
    let mut breaks = vec![0usize];
    for token in line.split_whitespace() {
        match token {
            "÷" => {
                if !cps.is_empty() {
                    breaks.push(cps.len());
                }
            }
            "×" => {}
            _ => cps.push(u32::from_str_radix(token, 16).expect("hex code point")),
        }
    }
    (
        cps.iter().filter_map(|&c| char::from_u32(c)).collect(),
        breaks,
    )
}

/// Parses a BidiCharacterTest line: field 0 code points, 1 paragraph direction, 3 resolved
/// levels ('x' = removed by X9).
fn parse_bidi_line(line: &str) -> (String, Option<bool>, Vec<i32>) {
    let fields: Vec<&str> = line.split(';').collect();
    let cps: Vec<u32> = fields[0]
        .split_whitespace()
        .map(|t| u32::from_str_radix(t, 16).expect("hex code point"))
        .collect();
    let para = match fields[1].trim() {
        "1" => Some(true),
        "2" => None,
        _ => Some(false),
    };
    let levels: Vec<i32> = fields[3]
        .split_whitespace()
        .map(|t| if t == "x" { -1 } else { t.parse().expect("level") })
        .collect();
    (
        cps.iter().filter_map(|&c| char::from_u32(c)).collect(),
        para,
        levels,
    )
}

fn all_assigned(text: &str) -> bool {
    let gc = icu_properties::CodePointMapData::<icu_properties::props::GeneralCategory>::new();
    text.chars().all(|c| gc.get(c) != icu_properties::props::GeneralCategory::Unassigned)
}

fn ucd_break_mismatches(path: &PathBuf, engine: impl Fn(&[u16]) -> Vec<usize>) -> Vec<usize> {
    let raw = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut mismatches = Vec::new();
    for (index, raw_line) in raw.lines().enumerate() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let (text, expected) = parse_break_line(line);
        if text.is_empty() || !all_assigned(&text) {
            continue;
        }
        let units = utf16(&text);
        let expected_utf16: Vec<usize> = expected
            .iter()
            .map(|&scalar| scalar_to_utf16(&text, scalar))
            .collect();
        if engine(&units) != expected_utf16 {
            mismatches.push(index + 1);
        }
    }
    mismatches
}

/// The 90 LineBreakTest.txt lines where ICU4X 2.4 (Unicode 18) applies newer UAX #14 rules
/// than the UCD 16.0 expectation (SPIKE-05 evidence/diff.md, all `version`).
const LINE_BREAK_VERSION_RESIDUALS: [usize; 90] = [
    585, 587, 589, 591, 625, 627, 629, 631, 3141, 3143, 3309, 3311, 3397, 3399, 3509, 3511, 3565,
    3567, 5701, 5703, 5813, 5815, 5869, 5871, 5957, 5959, 6125, 6127, 6425, 6427, 6653, 6655, 6657,
    6659, 6665, 6667, 6669, 6671, 6789, 6791, 7241, 7243, 7245, 7247, 7281, 7283, 7285, 7287, 10057,
    10059, 10101, 10103, 10161, 10163, 10173, 10175, 12469, 12471, 13081, 13083, 13309, 13311,
    13313, 13315, 13321, 13323, 13325, 13327, 13385, 13387, 13389, 13391, 13425, 13427, 13429,
    13431, 16461, 16470, 16475, 16664, 16681, 16682, 16683, 16684, 16685, 16686, 16687, 16688,
    16691, 16694,
];

#[test]
fn line_breaks_ucd_matches_spike05_residuals() {
    let mismatches = ucd_break_mismatches(
        &spike_root().join("corpus/ucd/LineBreakTest.txt"),
        line_breaks,
    );
    assert_eq!(
        mismatches,
        LINE_BREAK_VERSION_RESIDUALS.to_vec(),
        "LineBreakTest.txt residuals must be exactly the SPIKE-05 version-classified lines"
    );
}

#[test]
fn grapheme_breaks_ucd_matches_spike05_residual() {
    let mismatches = ucd_break_mismatches(
        &spike_root().join("corpus/ucd/GraphemeBreakTest.txt"),
        grapheme_breaks,
    );
    assert_eq!(mismatches, vec![1105], "the single SPIKE-05 version residual");
}

#[test]
fn bidi_levels_ucd_matches_spike05_residual() {
    let path = spike_root().join("corpus/ucd/BidiCharacterTest.txt");
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut mismatches = Vec::new();
    for (index, raw_line) in raw.lines().enumerate() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let (text, para, expected) = parse_bidi_line(line);
        if text.is_empty() || !all_assigned(&text) {
            continue;
        }
        let units = utf16(&text);
        // Field 1: 0 = explicit LTR, 1 = explicit RTL, 2 = auto (default LTR).
        let base_level = match para {
            Some(true) => Some(1),
            Some(false) => Some(0),
            None => None,
        };
        let paragraph = bidi_paragraph_with_base(&units, base_level, FlowDirection::LeftToRight);
        let actual = collapse_levels(&text, &paragraph.levels);
        if actual.len() != expected.len()
            || expected
                .iter()
                .zip(&actual)
                .any(|(&e, &a)| e != -1 && e != i32::from(a))
        {
            mismatches.push(index + 1);
        }
    }
    // One Unicode-version residual (line 255). ICU's own 31 tailoring lines are where ICU
    // differs from the UCD and this port matches the UCD (ADR 0004).
    assert_eq!(mismatches, vec![255], "the single SPIKE-05 version residual");
}

#[test]
fn oracle_ucd_reports_recorded_residuals() {
    // The oracle's own mismatch lists are the SPIKE-05 classification baseline.
    let oracle = load_oracle();
    assert_eq!(
        oracle.ucd.line_break.mismatch_lines.len(),
        0,
        "ICU matches UCD 16 line breaks"
    );
    assert_eq!(oracle.ucd.bidi.mismatch_lines.len(), 31, "ICU tailoring lines");
    assert!(
        !oracle.ucd.grapheme_break.available,
        "Uno's trimmed ICU data has no character break iterator"
    );
}
