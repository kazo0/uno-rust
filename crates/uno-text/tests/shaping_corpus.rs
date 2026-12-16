//! SPIKE-05 shaping corpus diff (REND-03): every corpus case shapes exactly like the
//! HarfBuzz oracle (`spikes/s05-text/evidence/oracle.json`) — glyph ids, advances, offsets and
//! UTF-16 clusters, 40/40 with no tolerance, emoji and unpaired surrogates included.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.ShapedText.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaFont.cs

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde::Deserialize;
use uno_gfx::{FontFace, FontProvider, FontStretch, FontStyle, FontWeight};
use uno_gfx_skia::SkiaFontProvider;
use uno_text::{SHAPE_SCALE, ShapeRequest, ShapedRun, ShapingFeature, TextDirection, shape};

#[derive(Debug, Deserialize)]
struct Oracle {
    cases: Vec<OracleCase>,
}

#[derive(Debug, Deserialize)]
struct OracleCase {
    id: String,
    #[serde(default)]
    direction: Option<String>,
    #[serde(default)]
    features: Vec<FeatureSpec>,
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

#[derive(Debug, Clone, Deserialize)]
struct FeatureSpec {
    tag: String,
    value: u32,
}

#[derive(Debug, Deserialize)]
struct Scenes {
    cases: Vec<SceneCase>,
}

#[derive(Debug, Deserialize)]
struct SceneCase {
    id: String,
    font: String,
    #[serde(default)]
    features: Vec<FeatureSpec>,
}

fn spike_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../spikes/s05-text")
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

fn provider() -> Arc<SkiaFontProvider> {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    Arc::new(SkiaFontProvider::load(&path).expect("libSkiaSharp loads"))
}

fn direction_of(case: &OracleCase) -> TextDirection {
    match case.direction.as_deref() {
        Some("rtl") => TextDirection::RightToLeft,
        _ => TextDirection::LeftToRight,
    }
}

fn features_of(specs: &[FeatureSpec]) -> Vec<ShapingFeature> {
    specs
        .iter()
        .map(|spec| {
            let tag: [u8; 4] = spec
                .tag
                .as_bytes()
                .try_into()
                .unwrap_or_else(|_| panic!("feature tag must be 4 bytes: {:?}", spec.tag));
            ShapingFeature::new(tag, spec.value)
        })
        .collect()
}

/// Asserts `actual` equals the oracle glyphs at 512 scale.
fn assert_matches(id: &str, expected: &[OracleGlyph], actual: &ShapedRun) {
    assert_eq!(
        actual.glyphs.len(),
        expected.len(),
        "{id}: glyph count differs"
    );
    for (index, glyph) in expected.iter().enumerate() {
        assert_eq!(
            actual.glyphs[index] as u32, glyph.gid,
            "{id}[{index}]: glyph id"
        );
        assert_eq!(
            actual.clusters[index], glyph.cluster_utf16,
            "{id}[{index}]: UTF-16 cluster"
        );
        assert_eq!(
            actual.advances[index], glyph.x_advance as f32,
            "{id}[{index}]: x advance"
        );
        assert_eq!(glyph.y_advance, 0, "{id}[{index}]: horizontal text has zero y advance");
        assert_eq!(
            actual.offsets[index],
            [glyph.x_offset as f32, glyph.y_offset as f32],
            "{id}[{index}]: x/y offset"
        );
    }
}

#[test]
fn shaping_corpus_matches_harfbuzz_oracle() {
    let oracle = load_oracle();
    let scenes: HashMap<String, SceneCase> = load_scenes()
        .cases
        .into_iter()
        .map(|case| (case.id.clone(), case))
        .collect();
    let provider = provider();
    let mut faces: HashMap<String, Arc<dyn FontFace>> = HashMap::new();
    // SPIKE-05 shaped every font at its fvar default instance (Noto Sans SC's default is wght=100).
    // Uno's SkiaFontProvider applies the requested weight to variable fonts (wght=400 for Normal),
    // which corpus_metrics.rs exercises against the Uno TextBlock oracle; weight 100 keeps the
    // face at its default instance so this diff still compares harfrust against the spike oracle.
    const SPIKE_ORACLE_WEIGHT: FontWeight = FontWeight(100);

    // The SPIKE-05 corpus is 40 cases across six scripts; assert the count so a shrunken
    // oracle can never pass vacuously.
    assert_eq!(oracle.cases.len(), 40, "SPIKE-05 corpus case count");

    for case in &oracle.cases {
        let scene = scenes
            .get(&case.id)
            .unwrap_or_else(|| panic!("case {} missing from scenes.json", case.id));
        debug_assert_eq!(scene.id, case.id);
        let face = faces.entry(scene.font.clone()).or_insert_with(|| {
            let bytes = std::fs::read(spike_root().join("fonts").join(&scene.font))
                .unwrap_or_else(|e| panic!("font {}: {e}", scene.font));
            provider
                .create_face(
                    Arc::from(bytes),
                    None,
                    SPIKE_ORACLE_WEIGHT,
                    FontStretch::Normal,
                    FontStyle::Normal,
                )
                .unwrap_or_else(|| panic!("font {} parses", scene.font))
        });

        let units: Vec<u16> = match (&case.text, &case.utf16) {
            (Some(text), _) => text.encode_utf16().collect(),
            (None, Some(units)) => units.clone(),
            (None, None) => panic!("case {} has neither text nor utf16", case.id),
        };
        let features = if case.features.is_empty() {
            features_of(&scene.features)
        } else {
            features_of(&case.features)
        };
        // Shape at SHAPE_SCALE so the font_size / 512 scale factor is 1 and advances/offsets
        // compare directly against the oracle's 512-scale integers.
        let request = ShapeRequest {
            direction: direction_of(case),
            features: &features,
            ..ShapeRequest::new(0..units.len(), SHAPE_SCALE as f32)
        };
        let actual = shape(face.as_ref(), &units, &request);
        assert_eq!(actual.font_size, SHAPE_SCALE as f32);
        assert_eq!(actual.direction, direction_of(case));
        assert_matches(&case.id, &case.glyphs, &actual);
    }
}

#[test]
fn shaping_scales_advances_to_font_size() {
    // Uno's ReadGlyphRun scales 512-scale advances by fontSize / ShapeScale (SkiaFont.cs).
    let oracle = load_oracle();
    let scenes: HashMap<String, SceneCase> = load_scenes()
        .cases
        .into_iter()
        .map(|case| (case.id.clone(), case))
        .collect();
    let case = oracle
        .cases
        .iter()
        .find(|case| case.id == "latin-hello")
        .expect("latin-hello case");
    let scene = scenes.get("latin-hello").expect("latin-hello scene");
    let bytes = std::fs::read(spike_root().join("fonts").join(&scene.font)).expect("font bytes");
    let face = provider()
        .create_face(
            Arc::from(bytes),
            None,
            FontWeight::NORMAL,
            FontStretch::Normal,
            FontStyle::Normal,
        )
        .expect("face");
    let units: Vec<u16> = case.text.as_deref().expect("text").encode_utf16().collect();
    let run = shape(
        face.as_ref(),
        &units,
        &ShapeRequest::new(0..units.len(), 32.0),
    );
    let scale = 32.0 / SHAPE_SCALE as f32;
    for (index, glyph) in case.glyphs.iter().enumerate() {
        assert_eq!(run.advances[index], glyph.x_advance as f32 * scale);
        assert_eq!(run.offsets[index], [glyph.x_offset as f32 * scale, glyph.y_offset as f32 * scale]);
    }
}
