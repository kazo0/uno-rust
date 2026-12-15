//! SPIKE-05 text harness.
//!
//! Shaping is done with `harfrust` using the same inputs Uno feeds HarfBuzz
//! (`SkiaFont.cs` / `SkiaFontFace.cs`): the same committed font bytes, scale
//! 512 units/em, UTF-16 text, `GuessSegmentProperties` then an explicit
//! direction override, and Uno's feature list. Output is raw 512-scale
//! integers so the diff never compares at font size.

use harfrust::{Buffer, Direction, Feature, Font, ShapeOptions, ShaperFont, Tag};
use serde::{Deserialize, Serialize};

/// `SkiaFontFace.ShapeScale` — the fixed scale HarfBuzz shapes at in Uno.
pub const SCALE: i32 = 512;

/// One shaped glyph, in the same units HarfBuzz returns at scale 512.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glyph {
    pub gid: u32,
    pub cluster: u32,
    pub x_advance: i32,
    pub y_advance: i32,
    pub x_offset: i32,
    pub y_offset: i32,
}

/// A HarfBuzz feature as written in `scenes.json`, e.g. `liga=0`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FeatureSpec {
    pub tag: String,
    pub value: u32,
}

impl FeatureSpec {
    pub fn to_harfrust(&self) -> Feature {
        let bytes: [u8; 4] = self
            .tag
            .as_bytes()
            .try_into()
            .unwrap_or_else(|_| panic!("feature tag must be 4 bytes: {:?}", self.tag));
        Feature::new(Tag::new(&bytes), self.value, ..)
    }
}

/// One corpus case: a string, a font, a direction and a feature set.
#[derive(Debug, Clone, Deserialize)]
pub struct SceneCase {
    pub id: String,
    pub font: String,
    #[serde(default)]
    pub direction: Option<String>,
    #[serde(default)]
    pub features: Vec<FeatureSpec>,
    /// UTF-8 text. Mutually exclusive with `utf16`.
    #[serde(default)]
    pub text: Option<String>,
    /// UTF-16 code units, for text that cannot be represented as a Rust
    /// `&str` (unpaired surrogates). Mutually exclusive with `text`.
    #[serde(default)]
    pub utf16: Option<Vec<u16>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Scenes {
    pub cases: Vec<SceneCase>,
}

impl SceneCase {
    pub fn direction(&self) -> Direction {
        match self.direction.as_deref() {
            Some("rtl") => Direction::RightToLeft,
            _ => Direction::LeftToRight,
        }
    }

    pub fn harfrust_features(&self) -> Vec<Feature> {
        self.features.iter().map(FeatureSpec::to_harfrust).collect()
    }
}

fn make_font(font_bytes: &[u8]) -> (Font, Vec<Feature>) {
    let font = Font::new(font_bytes.to_vec(), 0).expect("font bytes parse");
    (font, Vec::new())
}

fn shape_buffer(font_bytes: &[u8], feats: &[Feature], build: impl FnOnce(&mut Buffer)) -> Vec<Glyph> {
    let (font, _) = make_font(font_bytes);
    let shaper_font = ShaperFont::new(&font).with_scale(SCALE);
    let mut buffer = Buffer::new();
    build(&mut buffer);
    harfrust::shape(&shaper_font, &mut buffer, ShapeOptions::new().features(feats))
        .expect("shape succeeds");
    buffer
        .glyph_infos()
        .iter()
        .zip(buffer.glyph_positions())
        .map(|(info, pos)| Glyph {
            gid: info.glyph_id,
            cluster: info.cluster,
            x_advance: pos.x_advance,
            y_advance: pos.y_advance,
            x_offset: pos.x_offset,
            y_offset: pos.y_offset,
        })
        .collect()
}

/// Shape `text` at scale 512. Clusters are converted from `harfrust`'s UTF-8
/// byte offsets to Unicode scalar indices so they line up with the oracle's
/// UTF-16 clusters after the same normalisation on the test side.
pub fn shape(font_bytes: &[u8], text: &str, direction: Direction, feats: &[Feature]) -> Vec<Glyph> {
    let mut glyphs = shape_buffer(font_bytes, feats, |buffer| {
        buffer.push_str(text);
        buffer.guess_segment_properties();
        buffer.set_direction(direction);
    });
    for glyph in &mut glyphs {
        glyph.cluster = utf8_offset_to_scalar(text, glyph.cluster as usize) as u32;
    }
    glyphs
}

/// Shape from UTF-16 code units (Uno's `Buffer.AddUtf16`). Used for text with
/// unpaired surrogates, which cannot be a Rust `&str`. Clusters stay UTF-16
/// offsets, matching the oracle exactly.
pub fn shape_utf16(font_bytes: &[u8], units: &[u16], direction: Direction, feats: &[Feature]) -> Vec<Glyph> {
    shape_buffer(font_bytes, feats, |buffer| {
        buffer.push_utf16(units, 0);
        buffer.guess_segment_properties();
        buffer.set_direction(direction);
    })
}

/// UTF-8 byte offset -> Unicode scalar index.
pub fn utf8_offset_to_scalar(text: &str, offset: usize) -> usize {
    text.char_indices()
        .take_while(|(i, _)| *i < offset)
        .count()
}

/// UTF-16 code-unit offset -> Unicode scalar index. A valid surrogate pair
/// counts once; an unpaired surrogate counts as one code point.
pub fn utf16_offset_to_scalar(text: &str, offset: usize) -> usize {
    let mut units = 0;
    let mut scalars = 0;
    for ch in text.chars() {
        if units >= offset {
            break;
        }
        units += ch.len_utf16();
        scalars += 1;
    }
    scalars
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_str_clusters_are_utf8_byte_offsets() {
        // Assumption A5: harfrust fed `push_str` reports UTF-8 byte offsets,
        // not scalar indices. "é" is 2 UTF-8 bytes / 1 UTF-16 unit.
        let bytes =
            std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/NotoSans-Regular.ttf"))
                .unwrap();
        let glyphs = shape_buffer(&bytes, &[], |buffer| {
            buffer.push_str("éé");
            buffer.guess_segment_properties();
            buffer.set_direction(Direction::LeftToRight);
        });
        assert_eq!(glyphs[0].cluster, 0);
        assert_eq!(glyphs[1].cluster, 2, "cluster is a UTF-8 byte offset");
    }
}

