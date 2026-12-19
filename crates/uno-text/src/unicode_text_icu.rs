//! ICU4X segmentation (line/word/grapheme) and `unicode-bidi` bidi levels behind Uno's
//! `UnicodeText.ICU` surface.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.ICU.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs
//!
//! Uno reaches ICU through `ubrk_open`/`ubrk_next` (`AppendBoundaries`) and `ubidi_*`
//! (`ParagraphBiDi`, `IsRightToLeftParagraph`, `ubidi_getVisualRun`, `ubidi_getLogicalMap`).
//! The port keeps that consumption shape — break iterators become UTF-16 offset lists, a bidi
//! paragraph carries per-unit levels and visual runs — on `icu_segmenter` (UTF-16 mode),
//! `icu_properties` BidiClass data and `unicode-bidi` (ADR 0004). Every exposed index is a
//! UTF-16 code-unit offset (C# `char` / HarfBuzz cluster units).

use icu_locale::LanguageIdentifier;
use icu_properties::CodePointMapData;
use icu_properties::props::BidiClass;
use icu_segmenter::options::{LineBreakOptions, WordBreakInvariantOptions};
use icu_segmenter::{GraphemeClusterSegmenter, LineSegmenter, WordSegmenter};
use unicode_bidi::{BidiInfo, Level};

/// `Microsoft.UI.Xaml.FlowDirection`: the paragraph's base direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum FlowDirection {
    /// Left-to-right (`FlowDirection.LeftToRight`).
    #[default]
    LeftToRight,
    /// Right-to-left (`FlowDirection.RightToLeft`).
    RightToLeft,
}

/// Line break opportunities as UTF-16 code-unit offsets, including 0 and the end.
///
/// Port of `UnicodeText.AppendBoundaries(/* Line */ 2, ...)`: ICU's dictionary model handles
/// Thai the way Uno's line break iterator does, and the `en` content locale matches the
/// SPIKE-05 oracle (37/37 hand scenes). Empty input returns no breaks.
pub fn line_breaks(text: &[u16]) -> Vec<usize> {
    if text.is_empty() {
        return Vec::new();
    }
    let locale: LanguageIdentifier = "en".parse().expect("en is a valid locale");
    let mut options = LineBreakOptions::default();
    options.content_locale = Some(&locale);
    let segmenter = LineSegmenter::new_dictionary(options);
    segmenter.segment_utf16(text).collect()
}

/// Word boundaries as UTF-16 code-unit offsets, including 0 and the end.
///
/// Port of `UnicodeText.GetWords`'s boundary pass (`AppendBoundaries(/* Word */ 1, ...)`);
/// the punctuation/space merging of `GetWords` belongs to the layout port (03-14).
pub fn word_breaks(text: &[u16]) -> Vec<usize> {
    if text.is_empty() {
        return Vec::new();
    }
    let segmenter = WordSegmenter::new_dictionary(WordBreakInvariantOptions::default());
    segmenter.segment_utf16(text).collect()
}

/// Grapheme cluster boundaries as UTF-16 code-unit offsets, including 0 and the end.
///
/// Uno's trimmed ICU data has no character break iterator (`SPIKE-05`), so this is the ICU4X
/// grapheme segmenter directly; it never splits a ZWJ sequence, flag pair or surrogate pair.
pub fn grapheme_breaks(text: &[u16]) -> Vec<usize> {
    if text.is_empty() {
        return Vec::new();
    }
    let segmenter = GraphemeClusterSegmenter::new();
    segmenter.segment_utf16(text).collect()
}

/// Unicode rules P2-P3: the first strong character sets the paragraph level, otherwise the
/// flow direction does (Uno `UnicodeText.IsRightToLeftParagraph`).
pub fn is_right_to_left_paragraph(text: &[u16], flow_direction: FlowDirection) -> bool {
    if text.is_empty() {
        return flow_direction == FlowDirection::RightToLeft;
    }
    let text = String::from_utf16_lossy(text);
    paragraph_level(&text, flow_direction) == Level::rtl()
}

fn paragraph_level(text: &str, flow_direction: FlowDirection) -> Level {
    let map = CodePointMapData::<BidiClass>::new();
    for ch in text.chars() {
        match map.get(ch) {
            BidiClass::L => return Level::ltr(),
            BidiClass::R | BidiClass::AL => return Level::rtl(),
            _ => {}
        }
    }
    match flow_direction {
        FlowDirection::LeftToRight => Level::ltr(),
        FlowDirection::RightToLeft => Level::rtl(),
    }
}

/// One visual run of a bidi paragraph (Uno `ubidi_getVisualRun`: logical start, length, level).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BidiRun {
    /// Logical start of the run, as a UTF-16 code-unit offset.
    pub logical_start: usize,
    /// Length of the run in UTF-16 code units.
    pub length: usize,
    /// Embedding level of the run (`0` LTR, `1` RTL at the base level).
    pub level: u8,
}

/// The bidi resolution of one paragraph: base level, per-unit levels, visual runs and text.
///
/// Port of `UnicodeText.ParagraphBiDi.Create` + `ubidi_countRuns`/`ubidi_getVisualRun`:
/// levels are per UTF-16 code unit (a surrogate pair shares its scalar's level), runs are in
/// visual order, and `visual` is the reordered paragraph text (`reorder_line`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BidiParagraph {
    /// Paragraph embedding level (`ubidi_getParaLevel`).
    pub para_level: u8,
    /// Resolved level per UTF-16 code unit (`ubidi_getLevels`).
    pub levels: Vec<u8>,
    /// Maximal level runs in visual order (`ubidi_getVisualRun`).
    pub runs: Vec<BidiRun>,
    /// Visual (left-to-right) reordering of the paragraph text.
    pub visual: String,
}

/// Resolves `text_utf16` as one bidi paragraph (`ubidi_setPara` with `UBIDI_DEFAULT_LTR`/
/// `UBIDI_DEFAULT_RTL`: the level comes from P2-P3, with `flow_direction` as the default).
pub fn bidi_paragraph(text_utf16: &[u16], flow_direction: FlowDirection) -> BidiParagraph {
    bidi_paragraph_with_base(text_utf16, None, flow_direction)
}

/// Resolves `text_utf16` as one bidi paragraph with an optional explicit base level.
///
/// `base_level` is `Some(0)`/`Some(1)` to force LTR/RTL (`UBIDI_LTR`/`UBIDI_RTL`); `None`
/// applies P2-P3 with `flow_direction` as the default (`UBIDI_DEFAULT_LTR`/`_RTL`).
pub fn bidi_paragraph_with_base(
    text_utf16: &[u16],
    base_level: Option<u8>,
    flow_direction: FlowDirection,
) -> BidiParagraph {
    if text_utf16.is_empty() {
        return BidiParagraph {
            para_level: base_level.unwrap_or(match flow_direction {
                FlowDirection::LeftToRight => 0,
                FlowDirection::RightToLeft => 1,
            }),
            ..BidiParagraph::default()
        };
    }
    let text = String::from_utf16_lossy(text_utf16);
    let map = CodePointMapData::<BidiClass>::new();
    let level = match base_level {
        Some(0) => Level::ltr(),
        Some(_) => Level::rtl(),
        None => paragraph_level(&text, flow_direction),
    };
    let info = BidiInfo::new_with_data_source(&map, &text, Some(level));

    // Per-UTF-16-unit levels: unicode-bidi stores one level per UTF-8 char.
    let mut levels = Vec::with_capacity(text_utf16.len());
    for (byte_index, ch) in text.char_indices() {
        let level = info.levels[byte_index].number();
        for _ in 0..ch.len_utf16() {
            levels.push(level);
        }
    }

    // Byte -> UTF-16 offset table for the run ranges (unicode-bidi reports byte ranges).
    let mut boundaries: Vec<(usize, usize)> = Vec::new();
    let mut utf16_offset = 0usize;
    for (byte_index, ch) in text.char_indices() {
        boundaries.push((byte_index, utf16_offset));
        utf16_offset += ch.len_utf16();
    }
    boundaries.push((text.len(), utf16_offset));
    let to_utf16 = |byte: usize| {
        boundaries
            .iter()
            .find(|(b, _)| *b == byte)
            .map_or(utf16_offset, |(_, u)| *u)
    };

    // ubidi_countRuns/ubidi_getVisualRun cover every paragraph of the text (C-CR-01): paragraphs
    // stay in logical order, runs are visual within each paragraph.
    let mut visual = String::with_capacity(text.len());
    let mut runs = Vec::new();
    for paragraph in &info.paragraphs {
        visual.push_str(&info.reorder_line(paragraph, paragraph.range.clone()));
        let (_, paragraph_runs) = info.visual_runs(paragraph, paragraph.range.clone());
        runs.extend(paragraph_runs.into_iter().map(|range| {
            let start = to_utf16(range.start);
            let end = to_utf16(range.end);
            BidiRun {
                logical_start: start,
                length: end - start,
                level: info.levels[range.start].number(),
            }
        }));
    }

    BidiParagraph {
        // With an explicit base level every paragraph shares the first one's level.
        para_level: info.paragraphs.first().map_or(level, |p| p.level).number(),
        levels,
        runs,
        visual,
    }
}

/// Decodes UTF-16 to `(char, utf16_start, utf16_len)` (a lone surrogate becomes U+FFFD).
fn decode_utf16(text_utf16: &[u16]) -> Vec<(char, usize, usize)> {
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < text_utf16.len() {
        let unit = text_utf16[index];
        if (0xD800..=0xDBFF).contains(&unit)
            && index + 1 < text_utf16.len()
            && (0xDC00..=0xDFFF).contains(&text_utf16[index + 1])
        {
            let high = u32::from(unit) - 0xD800;
            let low = u32::from(text_utf16[index + 1]) - 0xDC00;
            let codepoint = 0x10000 + ((high << 10) | low);
            out.push((char::from_u32(codepoint).unwrap_or('\u{FFFD}'), index, 2));
            index += 2;
        } else {
            let ch = if (0xD800..=0xDFFF).contains(&unit) {
                '\u{FFFD}'
            } else {
                char::from_u32(u32::from(unit)).unwrap_or('\u{FFFD}')
            };
            out.push((ch, index, 1));
            index += 1;
        }
    }
    out
}

/// `ubidi_setPara` with preset `embeddingLevels` (`UnicodeText.ShapedText.cs:598-621`):
/// each run's direction gives its characters an initial embedding level
/// (`LTR flow: LTR 0, RTL 1`; `RTL flow: RTL 1, LTR 2`), the paragraph level comes from P2-P3
/// with `flow_direction` as the default, and the implicit rules resolve neutrals and
/// directional overrides on top. This mirrors ICU's result for a paragraph opened with
/// `UBIDI_DEFAULT_LTR`/`_RTL` and a level array (ICU `checkExplicitLevels` + `resolveImplicitLevels`).
pub fn bidi_paragraph_with_initial_levels(
    text_utf16: &[u16],
    initial_levels: &[u8],
    flow_direction: FlowDirection,
) -> BidiParagraph {
    if text_utf16.is_empty() {
        return bidi_paragraph_with_base(text_utf16, None, flow_direction);
    }
    let chars = decode_utf16(text_utf16);
    let map = CodePointMapData::<BidiClass>::new();
    let classes: Vec<BidiClass> = chars.iter().map(|(ch, _, _)| map.get(*ch)).collect();

    // Paragraph ranges include their trailing paragraph separator (UAX #9 B).
    let mut paragraph_ranges: Vec<(usize, usize)> = Vec::new();
    let mut paragraph_start = 0usize;
    let mut index = 0usize;
    while index < chars.len() {
        if classes[index] == BidiClass::B {
            if chars[index].0 == '\r'
                && index + 1 < chars.len()
                && chars[index + 1].0 == '\n'
            {
                index += 1;
            }
            paragraph_ranges.push((paragraph_start, index + 1));
            paragraph_start = index + 1;
        }
        index += 1;
    }
    if paragraph_start < chars.len() {
        paragraph_ranges.push((paragraph_start, chars.len()));
    }

    let mut result = BidiParagraph::default();
    for (paragraph_index, (start, end)) in paragraph_ranges.into_iter().enumerate() {
        let paragraph_text: String = chars[start..end].iter().map(|(ch, _, _)| *ch).collect();
        let para_level = paragraph_level(&paragraph_text, flow_direction).number();
        result.para_level = if paragraph_index == 0 {
            para_level
        } else {
            result.para_level
        };

        // ICU `checkExplicitLevels`: a level below the paragraph level is only legal when it is
        // 0, which is treated as a wildcard lifted to the paragraph level.
        let mut targets: Vec<u8> = Vec::with_capacity(end - start);
        for (_, utf16_start, _) in &chars[start..end] {
            let mut level = initial_levels.get(*utf16_start).copied().unwrap_or(0);
            if level < para_level && level == 0 {
                level = para_level;
            }
            targets.push(level);
        }

        // Express the preset levels as UAX #9 explicit embedding controls (the same levels
        // ICU's `embeddingLevels` parameter presets): RLE/LRE open, PDF closes.
        let mut mapped = String::new();
        let mut byte_indices: Vec<usize> = Vec::with_capacity(end - start);
        let mut current_level = para_level;
        for (offset, char_index) in (start..end).enumerate() {
            let target = targets[offset];
            if target != current_level {
                while current_level > para_level {
                    mapped.push('\u{202C}');
                    current_level -= 1;
                }
                let sequence: &[char] = match (para_level, target) {
                    (0, 1) => &['\u{202B}'],
                    (0, 2) => &['\u{202B}', '\u{202A}'],
                    (1, 2) => &['\u{202A}'],
                    _ => &[],
                };
                for control in sequence {
                    mapped.push(*control);
                }
                current_level = target;
            }
            byte_indices.push(mapped.len());
            mapped.push(chars[char_index].0);
        }
        while current_level > para_level {
            mapped.push('\u{202C}');
            current_level -= 1;
        }

        let level = Level::new(para_level).unwrap_or(Level::ltr());
        let info = BidiInfo::new_with_data_source(&map, &mapped, Some(level));

        let mut resolved: Vec<u8> = Vec::with_capacity(end - start);
        for &byte_index in &byte_indices {
            let level = info
                .levels
                .get(byte_index)
                .map_or(para_level, |level| level.number());
            resolved.push(level);
        }

        // Per-UTF-16-unit levels for the line reordering pass.
        for (offset, char_index) in (start..end).enumerate() {
            for _ in 0..chars[char_index].2 {
                result.levels.push(resolved[offset]);
            }
        }

        // Maximal same-level logical runs, then UAX #9 L2 visual order of the runs
        // (`ubidi_getVisualRun`).
        let mut logical_runs: Vec<(usize, usize, u8)> = Vec::new();
        for (offset, char_index) in (start..end).enumerate() {
            let utf16_start = chars[char_index].1;
            let utf16_end = utf16_start + chars[char_index].2;
            let level = resolved[offset];
            match logical_runs.last_mut() {
                Some((_, run_end, run_level)) if *run_level == level => *run_end = utf16_end,
                _ => logical_runs.push((utf16_start, utf16_end, level)),
            }
        }
        let run_levels: Vec<u8> = logical_runs.iter().map(|(_, _, level)| *level).collect();
        for run_index in visual_order(&run_levels) {
            let (run_start, run_end, level) = logical_runs[run_index];
            result.runs.push(BidiRun {
                logical_start: run_start,
                length: run_end - run_start,
                level,
            });
        }

        let order = visual_order(&resolved);
        for char_index in order {
            result.visual.push(chars[start + char_index].0);
        }
    }
    result
}

/// UAX #9 rule L2 reordering: the visual index order of a line's levels.
///
/// Port of Uno's line reordering (`ubidi_getLogicalMap` over a line's `ubidi_getLevels`):
/// contiguous runs at each level, from the highest level down to the lowest odd level, are
/// reversed.
pub fn visual_order(levels: &[u8]) -> Vec<usize> {
    if levels.is_empty() {
        return Vec::new();
    }
    let levels: Vec<Level> = levels
        .iter()
        .map(|&level| Level::new(level).unwrap_or(Level::ltr()))
        .collect();
    BidiInfo::reorder_visual(&levels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    /// Expected levels from ICU 77 `ubidi_setPara` with the same preset `embeddingLevels`.
    #[test]
    fn initial_levels_match_icu() {
        // RTL flow, Latin text: para level from P2-P3 is 0, preset level 1 resolves L to 2.
        let text = utf16("abc");
        let bidi = bidi_paragraph_with_initial_levels(&text, &[1; 3], FlowDirection::RightToLeft);
        assert_eq!(bidi.para_level, 0);
        assert_eq!(bidi.levels, vec![2, 2, 2]);

        // LTR flow, per-run RTL around Arabic: the trailing neutral '!' joins the RTL run only
        // when the run itself is RTL (levels 1), not when it is LTR (levels 0).
        let text = utf16("englishكلام بالعربي!english");
        let n = text.len();
        let ltr_run: Vec<u8> = std::iter::repeat_n(0, n).collect();
        let mut rtl_run: Vec<u8> = std::iter::repeat_n(0, n).collect();
        for level in &mut rtl_run[7..7 + 13] {
            *level = 1;
        }
        let bidi_ltr =
            bidi_paragraph_with_initial_levels(&text, &ltr_run, FlowDirection::LeftToRight);
        let bidi_rtl =
            bidi_paragraph_with_initial_levels(&text, &rtl_run, FlowDirection::LeftToRight);
        assert_eq!(bidi_ltr.levels[19], 0, "'!' stays LTR after an LTR run");
        assert_eq!(bidi_rtl.levels[19], 1, "'!' joins the RTL run");

        // RTL flow, mixed text: para level 0 (first strong 'H'), Latin L at preset 1 -> 2,
        // Arabic at 1, digits at 2.
        let text = utf16("Hello مرحبا world مرحبا 123");
        let bidi = bidi_paragraph_with_initial_levels(&text, &vec![1; text.len()], FlowDirection::RightToLeft);
        assert_eq!(bidi.para_level, 0);
        assert_eq!(bidi.levels[0], 2);
        assert_eq!(bidi.levels[6], 1);
        assert_eq!(bidi.levels[24], 2);
    }
}
