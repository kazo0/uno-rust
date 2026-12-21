//! The shared typography metrics export (10-04-3, `corpus` feature): one function the Desktop
//! `catalog` test (`apps/catalog/tests/browser_metrics.rs`) and the diagnostic browser build
//! (`uno_diag_metrics`) both run over the same committed bytes and corpus inputs, so the browser
//! comparison is exact JSON equality, with no tolerance.
//!
//! Sections (f32 values written in Rust's shortest round-trip form):
//! - `fonts`: every committed face's package path, byte length and SHA-256;
//! - `shaping`: the 40 SPIKE-05 cases (`spikes/s05-text/corpus/scenes.json`) shaped at
//!   `SHAPE_SCALE` exactly as `uno-text/tests/shaping_corpus.rs` does: glyph ids, UTF-16
//!   clusters, advances and offsets;
//! - `layout`: each case through `UnicodeText` at FontSize 16 in its committed family, NoWrap at
//!   800 DIPs (the `corpus_metrics.rs` width) and Wrap at 120 DIPs: size, first baseline and
//!   every line's start, end, width, height and baseline;
//! - `skia`: Skia font metrics (ascent, descent, leading, cap and x height) per text face at 16,
//!   plus Open Sans 32 "Uno" glyph ids and advances (the 10-01 cross-backend finding);
//! - `symbols`: Fluent symbol glyphs (ids, Skia and shaped advances) from the symbols font;
//! - `fallback`: mixed-script strings in the default family ("Segoe UI" is not in the committed
//!   set), so every run resolves through the committed fallback chain.

use std::fmt::Write as _;
use std::sync::Arc;

use uno_gfx::{FontProvider, FontStretch, FontStyle, FontWeight, SizeF};
use uno_text::{
    FontSource, SHAPE_SCALE, ShapeRequest, ShapingFeature, TextDirection, TextParagraphProperties, TextRunProperties,
    TextWrapping, UnicodeText, shape,
};

use crate::assets::{COMMITTED, SYMBOLS_PATH, sha256};

/// The SPIKE-05 corpus inputs (the same file the uno-text corpus tests read).
pub const SCENES: &str = include_str!("../../../spikes/s05-text/corpus/scenes.json");
/// Layout font size and widths: the corpus_metrics.rs single-line width and a wrapping width.
const FONT_SIZE: f32 = 16.0;
const WIDTHS: [(f32, TextWrapping, &str); 2] = [(800.0, TextWrapping::NoWrap, "nowrap-800"), (120.0, TextWrapping::Wrap, "wrap-120")];
/// SPIKE-05 shaped at each font's fvar default instance (`shaping_corpus.rs`).
const SPIKE_ORACLE_WEIGHT: FontWeight = FontWeight(100);
/// Fluent symbols: GlobalNavButton, Search, Delete, ChromeClose, Accept.
const SYMBOLS: [u32; 5] = [0xE700, 0xE721, 0xE74D, 0xE8BB, 0xE8FB];
const FALLBACK: [&str; 3] = [
    "Hello \u{645}\u{631}\u{62D}\u{628}\u{627} \u{928}\u{92E}\u{938}\u{94D}\u{924}\u{947}",
    "\u{4F60}\u{597D} \u{E2A}\u{E27}\u{E31}\u{E2A}\u{E14}\u{E35} \u{1F600}\u{1F44D}",
    "Uno \u{2014} \u{201C}quoted\u{201D} \u{2026}",
];

/// The family a committed text face registers (`uno-text/tests/support` `family_of`).
fn family_of(file: &str) -> &'static str {
    match file {
        "NotoSans-Regular.ttf" => "Noto Sans",
        "NotoSansArabic-Regular.ttf" => "Noto Sans Arabic",
        "NotoSansDevanagari-Regular.ttf" => "Noto Sans Devanagari",
        "NotoSansSC-VF.ttf" => "Noto Sans SC",
        "NotoSansThai-Regular.ttf" => "Noto Sans Thai",
        "NotoColorEmoji-Regular.ttf" => "Noto Color Emoji",
        _ => "Open Sans",
    }
}

fn num(value: f32) -> String {
    if value.is_finite() { format!("{value:?}") } else { "null".to_owned() }
}

fn list<T>(items: impl IntoIterator<Item = T>, f: impl Fn(T) -> String) -> String {
    let parts: Vec<String> = items.into_iter().map(f).collect();
    format!("[{}]", parts.join(","))
}

fn bytes_of<'a>(faces: &[(&str, &'a [u8])], path: &str) -> &'a [u8] {
    faces.iter().find(|(p, _)| *p == path).map_or(&[], |(_, bytes)| *bytes)
}

fn utf16_of(case: &serde_json::Value) -> Vec<u16> {
    match (case["text"].as_str(), case["utf16"].as_array()) {
        (Some(text), _) => text.encode_utf16().collect(),
        (None, Some(units)) => units.iter().filter_map(|u| u.as_u64()).map(|u| u as u16).collect(),
        (None, None) => Vec::new(),
    }
}

fn layout_entry(id: &str, units: &[u16], family: Option<&str>, source: &mut FontSource, out: &mut Vec<String>) {
    for (width, wrapping, name) in WIDTHS {
        let run = TextRunProperties { font_family: family.map(str::to_owned), font_size: FONT_SIZE, ..TextRunProperties::default() };
        let paragraph = TextParagraphProperties { text_wrapping: wrapping, ..TextParagraphProperties::default() };
        let mut text = UnicodeText::new(units, run, paragraph);
        let size = text.measure(source, SizeF { width, height: f32::INFINITY }, None);
        let lines = list(text.lines(), |l| {
            format!("[{},{},{},{},{}]", l.start, l.end, num(l.width), num(l.height), num(l.baseline))
        });
        out.push(format!(
            "{{\"id\":{},\"layout\":\"{name}\",\"size\":[{},{}],\"baseline\":{},\"lines\":{lines}}}",
            serde_json::Value::from(id),
            num(size.width),
            num(size.height),
            num(text.baseline_offset())
        ));
    }
}

/// Exports the metrics JSON. `faces` holds the committed faces by package path; `provider` and
/// `source` are the installed Skia provider and committed font source (`install_font_provider`
/// must already hold `provider`).
pub fn export(provider: &Arc<dyn FontProvider>, faces: &[(&str, &[u8])], source: &mut FontSource) -> String {
    let scenes: serde_json::Value = serde_json::from_str(SCENES).unwrap_or_default();
    let cases = scenes["cases"].as_array().cloned().unwrap_or_default();
    let mut json = String::from("{");

    let fonts = list(COMMITTED.iter(), |face| {
        let bytes = bytes_of(faces, face.path);
        let digest: String = sha256(bytes).iter().map(|b| format!("{b:02x}")).collect();
        format!("{{\"path\":\"{}\",\"bytes\":{},\"sha256\":\"{digest}\"}}", face.path, bytes.len())
    });
    let _ = write!(json, "\"fonts\":{fonts}");

    let mut shaping = Vec::new();
    let mut layout = Vec::new();
    for case in &cases {
        let id = case["id"].as_str().unwrap_or_default();
        let file = case["font"].as_str().unwrap_or_default();
        let units = utf16_of(case);
        let features: Vec<ShapingFeature> = case["features"]
            .as_array()
            .map(|specs| {
                specs
                    .iter()
                    .filter_map(|spec| {
                        let tag: [u8; 4] = spec["tag"].as_str()?.as_bytes().try_into().ok()?;
                        Some(ShapingFeature::new(tag, spec["value"].as_u64()? as u32))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let direction = if case["direction"].as_str() == Some("rtl") { TextDirection::RightToLeft } else { TextDirection::LeftToRight };
        let bytes = bytes_of(faces, &format!("Fonts/{file}"));
        let face = provider.create_face(Arc::from(bytes), None, SPIKE_ORACLE_WEIGHT, FontStretch::Normal, FontStyle::Normal);
        let run = face.map(|face| {
            let request = ShapeRequest { direction, features: &features, ..ShapeRequest::new(0..units.len(), SHAPE_SCALE as f32) };
            shape(face.as_ref(), &units, &request)
        });
        shaping.push(match run {
            Some(run) => format!(
                "{{\"id\":{},\"glyphs\":{},\"clusters\":{},\"advances\":{},\"offsets\":{}}}",
                serde_json::Value::from(id),
                list(&run.glyphs, |g| g.to_string()),
                list(&run.clusters, |c| c.to_string()),
                list(&run.advances, |a| num(*a)),
                list(&run.offsets, |o| format!("[{},{}]", num(o[0]), num(o[1])))
            ),
            None => format!("{{\"id\":{},\"error\":\"no face\"}}", serde_json::Value::from(id)),
        });
        layout_entry(id, &units, Some(family_of(file)), source, &mut layout);
    }
    let _ = write!(json, ",\"shaping\":[{}],\"layout\":[{}]", shaping.join(","), layout.join(","));

    let open_sans = bytes_of(faces, COMMITTED[0].path);
    let skia = list(COMMITTED.iter().filter(|f| f.path != SYMBOLS_PATH), |face| {
        let size = if face.path == COMMITTED[0].path { 32.0 } else { FONT_SIZE };
        let font = provider.create_font(Arc::from(bytes_of(faces, face.path)), None, FontWeight::NORMAL, FontStretch::Normal, FontStyle::Normal, size);
        match font {
            Some(font) => {
                let ids: Vec<u16> = if face.path == COMMITTED[0].path { "Uno".chars().map(|c| font.glyph_id(c as u32)).collect() } else { Vec::new() };
                format!(
                    "{{\"path\":\"{}\",\"size\":{},\"ascent\":{},\"descent\":{},\"leading\":{},\"cap_height\":{},\"x_height\":{},\"glyphs\":{},\"advances\":{}}}",
                    face.path,
                    num(size),
                    num(font.ascent()),
                    num(font.descent()),
                    num(font.leading()),
                    num(font.cap_height()),
                    num(font.x_height()),
                    list(&ids, |g| g.to_string()),
                    list(font.glyph_advances(&ids), num)
                )
            }
            None => format!("{{\"path\":\"{}\",\"error\":\"no font\"}}", face.path),
        }
    });
    let _ = write!(json, ",\"skia\":{skia}");
    debug_assert!(!open_sans.is_empty());

    let symbols_bytes = bytes_of(faces, SYMBOLS_PATH);
    let symbol_font = provider.create_font(Arc::from(symbols_bytes), None, FontWeight::NORMAL, FontStretch::Normal, FontStyle::Normal, FONT_SIZE);
    let symbol_face = provider.create_face(Arc::from(symbols_bytes), None, FontWeight::NORMAL, FontStretch::Normal, FontStyle::Normal);
    let symbols = list(SYMBOLS, |codepoint| {
        let glyph = symbol_font.as_ref().map_or(0, |font| font.glyph_id(codepoint));
        let skia_advance = symbol_font.as_ref().map(|font| font.glyph_advances(&[glyph])).and_then(|a| a.first().copied()).unwrap_or(f32::NAN);
        let units: Vec<u16> = char::from_u32(codepoint).map(|c| c.encode_utf16(&mut [0; 2]).to_vec()).unwrap_or_default();
        let shaped = symbol_face.as_ref().map(|face| shape(face.as_ref(), &units, &ShapeRequest::new(0..units.len(), FONT_SIZE)));
        format!(
            "{{\"codepoint\":{codepoint},\"glyph\":{glyph},\"skia_advance\":{},\"shaped\":{},\"shaped_advances\":{}}}",
            num(skia_advance),
            list(shaped.iter().flat_map(|run| run.glyphs.iter()), |g| g.to_string()),
            list(shaped.iter().flat_map(|run| run.advances.iter()), |a| num(*a))
        )
    });
    let _ = write!(json, ",\"symbols\":{symbols}");

    let mut fallback = Vec::new();
    for (index, text) in FALLBACK.iter().enumerate() {
        let units: Vec<u16> = text.encode_utf16().collect();
        layout_entry(&format!("fallback-{index}"), &units, None, source, &mut fallback);
    }
    let _ = write!(json, ",\"fallback\":[{}]}}", fallback.join(","));
    json
}
