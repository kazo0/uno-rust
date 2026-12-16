//! HarfBuzz-compatible shaping at Uno's fixed 512-unit scale, producing UTF-16 clusters.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.ShapedText.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaFontFace.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaFont.cs
//!
//! Uno shapes a run by feeding UTF-16 code units to HarfBuzz at `ShapeScale = 512`
//! (`SkiaFontFace.cs:25`), letting it guess the segment properties and then overriding the
//! direction, and scales the advances/offsets to the font size (`SkiaFont.cs` `ReadGlyphRun`).
//! The port keeps that sequence exactly: `harfrust` gets UTF-16 units so clusters are UTF-16
//! code-unit offsets (SPIKE-05 finding A5), and outputs are scaled by `font_size / SHAPE_SCALE`.

use std::ops::Range;

use harfrust::{Buffer, Direction, Feature, Font, ShapeOptions, ShaperFont, Tag};
use uno_gfx::FontFace;

/// `SkiaFontFace.ShapeScale` — the fixed scale HarfBuzz shapes at in Uno (`SkiaFontFace.cs:25`).
pub const SHAPE_SCALE: i32 = 512;

/// `Microsoft.UI.Xaml.Documents.TextDirection` / HarfBuzz direction for a shaped run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TextDirection {
    /// Left-to-right.
    #[default]
    LeftToRight,
    /// Right-to-left.
    RightToLeft,
}

impl TextDirection {
    fn to_harfrust(self) -> Direction {
        match self {
            TextDirection::LeftToRight => Direction::LeftToRight,
            TextDirection::RightToLeft => Direction::RightToLeft,
        }
    }
}

/// One OpenType feature applied to a shaped run (Uno's `ShapingOptions` feature list, e.g. `liga=0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShapingFeature {
    /// Four-byte OpenType feature tag.
    pub tag: [u8; 4],
    /// Feature value (`0` disables, `1` enables).
    pub value: u32,
}

impl ShapingFeature {
    /// Builds a feature from a four-byte tag and value.
    pub const fn new(tag: [u8; 4], value: u32) -> Self {
        Self { tag, value }
    }

    /// Parses HarfBuzz feature syntax (`liga=0`, `smcp=1`, or a bare tag meaning `1`).
    pub fn parse(spec: &str) -> Option<Self> {
        let (tag, value) = match spec.split_once('=') {
            Some((tag, value)) => (tag, value.parse().ok()?),
            None => (spec, 1),
        };
        let bytes: [u8; 4] = tag.as_bytes().try_into().ok()?;
        Some(Self {
            tag: bytes,
            value,
        })
    }

    fn to_harfrust(self) -> Feature {
        Feature::new(Tag::new(&self.tag), self.value, ..)
    }
}

/// The shaped glyphs of one run, with advances and offsets already scaled to `font_size`.
///
/// Mirrors Uno's `GlyphRun` (`GlyphRun.cs`) as consumed by `UnicodeText.ShapedText.cs`:
/// glyph ids, per-glyph advances, x/y offsets, and clusters as UTF-16 code-unit offsets
/// relative to the start of the shaped range.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShapedRun {
    /// Glyph ids.
    pub glyphs: Vec<u16>,
    /// Horizontal advances in pixels at `font_size`.
    pub advances: Vec<f32>,
    /// Per-glyph `[x, y]` offsets in pixels at `font_size`.
    pub offsets: Vec<[f32; 2]>,
    /// Cluster per glyph, as a UTF-16 code-unit offset relative to `range.start`.
    pub clusters: Vec<u32>,
    /// Font size the advances and offsets are scaled to.
    pub font_size: f32,
    /// Direction the run was shaped in.
    pub direction: TextDirection,
    /// Script the shaper resolved for the run (explicit or guessed).
    pub script: Option<harfrust::Script>,
}

impl ShapedRun {
    fn empty(font_size: f32, direction: TextDirection, script: Option<harfrust::Script>) -> Self {
        Self {
            font_size,
            direction,
            script,
            ..Self::default()
        }
    }
}

/// `Arc<[u8]>` adaptor for `read-fonts`' `Blob` (which takes `Arc<dyn AsRef<[u8]>>`), so the
/// shaper borrows the face's bytes without copying them on every shape call.
struct SharedBytes(std::sync::Arc<[u8]>);

impl AsRef<[u8]> for SharedBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// Inputs to [`shape`]: the text range, direction, script, language, features and font size.
///
/// Mirrors Uno's `ShapingOptions` plus the range and size `SkiaFont.Shape` reads.
#[derive(Clone, Debug)]
pub struct ShapeRequest<'a> {
    /// Range of `text_utf16` to shape; clusters are relative to `range.start`.
    pub range: Range<usize>,
    /// Direction to shape in (Uno overrides the guessed direction with the run's).
    pub direction: TextDirection,
    /// Explicit script, or `None` to let the shaper guess it.
    pub script: Option<harfrust::Script>,
    /// BCP 47 language tag, or `None`.
    pub language: Option<&'a str>,
    /// OpenType features (Uno's `HarfBuzzShapingOptions` list).
    pub features: &'a [ShapingFeature],
    /// Font size the advances and offsets are scaled to (`font_size / SHAPE_SCALE`).
    pub font_size: f32,
}

impl ShapeRequest<'_> {
    /// A left-to-right request for `range` with no script, language or features.
    pub fn new(range: Range<usize>, font_size: f32) -> Self {
        Self {
            range,
            direction: TextDirection::LeftToRight,
            script: None,
            language: None,
            features: &[],
            font_size,
        }
    }
}

/// Shapes `text_utf16[request.range]` with `face`, returning glyphs scaled to
/// `request.font_size`.
///
/// Port of `SkiaFont.Shape(ReadOnlySpan<char>, TextDirection, ShapingOptions)` +
/// `ReadGlyphRun`: UTF-16 units in, `guess_segment_properties`, explicit direction override,
/// then `font_size / SHAPE_SCALE` scaling. A malformed font or out-of-range request yields an
/// empty run rather than a panic (T-03-29).
pub fn shape(face: &dyn FontFace, text_utf16: &[u16], request: &ShapeRequest<'_>) -> ShapedRun {
    let ShapeRequest {
        range,
        direction,
        script,
        language,
        features,
        font_size,
    } = request;
    let (direction, script, font_size) = (*direction, *script, *font_size);
    if range.start > range.end || range.end > text_utf16.len() {
        return ShapedRun::empty(font_size, direction, script);
    }
    let bytes = face.bytes();
    let blob: harfrust::font::Blob =
        (std::sync::Arc::new(SharedBytes(bytes)) as std::sync::Arc<dyn AsRef<[u8]> + Send + Sync>)
            .into();
    let Some(base_font) = Font::new(blob, 0) else {
        return ShapedRun::empty(font_size, direction, script);
    };
    // Uno's SkiaFontFace.SetVariations: a styled variable-font instance hands HarfBuzz the
    // typeface's VariationDesignPosition coordinates, so shaping matches the outlines Skia draws.
    let variations = face.variation_design_position();
    let font = if variations.is_empty() {
        base_font
    } else {
        base_font
            .instance_builder()
            .variations(
                variations
                    .iter()
                    .map(|&(tag, value)| (Tag::new(&tag.to_be_bytes()), value)),
            )
            .build()
    };

    let mut buffer = Buffer::new();
    buffer.push_utf16(&text_utf16[range.clone()], 0);
    if let Some(language) = language.filter(|language| !language.is_empty())
        && let Ok(language) = language.parse()
    {
        buffer.set_language(Some(language));
    }
    if let Some(script) = script {
        buffer.set_script(Some(script));
    }
    buffer.guess_segment_properties();
    buffer.set_direction(direction.to_harfrust());

    let harfrust_features: Vec<Feature> = features.iter().map(|f| f.to_harfrust()).collect();
    let shaper_font = ShaperFont::new(&font).with_scale(SHAPE_SCALE);
    if harfrust::shape(
        &shaper_font,
        &mut buffer,
        ShapeOptions::new().features(&harfrust_features),
    )
    .is_err()
    {
        return ShapedRun::empty(font_size, direction, script);
    }

    let scale = font_size / SHAPE_SCALE as f32;
    let infos = buffer.glyph_infos();
    let positions = buffer.glyph_positions();
    let mut run = ShapedRun {
        glyphs: Vec::with_capacity(infos.len()),
        advances: Vec::with_capacity(infos.len()),
        offsets: Vec::with_capacity(infos.len()),
        clusters: Vec::with_capacity(infos.len()),
        font_size,
        direction,
        script: buffer.script(),
    };
    for (info, pos) in infos.iter().zip(positions) {
        run.glyphs.push(info.glyph_id as u16);
        run.advances.push(pos.x_advance as f32 * scale);
        run.offsets
            .push([pos.x_offset as f32 * scale, pos.y_offset as f32 * scale]);
        run.clusters.push(info.cluster);
    }
    run
}
