//! Shared support for the layout oracle tests (03-14): the committed font collection (D-08), the
//! Skia font provider, oracle JSON loading, and the TextBlock measure/rounding model the oracle
//! numbers were produced through.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;

use serde::Deserialize;
use uno_gfx::{FontProvider, SizeF};
use uno_gfx_skia::SkiaFontProvider;
use uno_text::FontSource;

pub const OPEN_SANS: &[u8] = include_bytes!("../../../../tests/assets/package/Fonts/OpenSans-Regular.ttf");
pub const NOTO_SANS: &[u8] = include_bytes!("../../../../spikes/s05-text/fonts/NotoSans-Regular.ttf");
pub const NOTO_ARABIC: &[u8] =
    include_bytes!("../../../../spikes/s05-text/fonts/NotoSansArabic-Regular.ttf");
pub const NOTO_DEVANAGARI: &[u8] =
    include_bytes!("../../../../spikes/s05-text/fonts/NotoSansDevanagari-Regular.ttf");
pub const NOTO_SC: &[u8] = include_bytes!("../../../../spikes/s05-text/fonts/NotoSansSC-VF.ttf");
pub const NOTO_THAI: &[u8] =
    include_bytes!("../../../../spikes/s05-text/fonts/NotoSansThai-Regular.ttf");
pub const NOTO_EMOJI: &[u8] =
    include_bytes!("../../../../spikes/s05-text/fonts/NotoColorEmoji-Regular.ttf");

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn provider() -> Arc<dyn FontProvider> {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    Arc::new(SkiaFontProvider::load(&path).expect("libSkiaSharp loads"))
}

/// The committed test collection in the oracle's order (Program.FontFiles): Open Sans, then the
/// SPIKE-05 Noto set (D-08).
pub fn committed_source() -> FontSource {
    FontSource::committed(vec![
        OPEN_SANS.to_vec(),
        NOTO_SANS.to_vec(),
        NOTO_ARABIC.to_vec(),
        NOTO_DEVANAGARI.to_vec(),
        NOTO_SC.to_vec(),
        NOTO_THAI.to_vec(),
        NOTO_EMOJI.to_vec(),
    ])
}

/// `Program.FontFiles` family names for a corpus font file.
pub fn family_of(file: &str) -> &'static str {
    match file {
        "NotoSans-Regular.ttf" => "Noto Sans",
        "NotoSansArabic-Regular.ttf" => "Noto Sans Arabic",
        "NotoSansDevanagari-Regular.ttf" => "Noto Sans Devanagari",
        "NotoSansSC-VF.ttf" => "Noto Sans SC",
        "NotoSansThai-Regular.ttf" => "Noto Sans Thai",
        "NotoColorEmoji-Regular.ttf" => "Noto Color Emoji",
        other => panic!("unknown corpus font {other}"),
    }
}

#[derive(Debug, Deserialize)]
pub struct OracleFile {
    pub scene: String,
    pub scale: f64,
    pub nodes: Vec<OracleNode>,
}

#[derive(Debug, Deserialize)]
pub struct OracleNode {
    pub name: String,
    pub desired: [f64; 2],
}

impl OracleFile {
    pub fn node(&self, name: &str) -> &OracleNode {
        self.nodes
            .iter()
            .find(|node| node.name == name)
            .unwrap_or_else(|| panic!("oracle scene '{}' has no node '{name}'", self.scene))
    }
}

pub fn load_oracle(scene: &str, scale: &str) -> OracleFile {
    let path = repo_root().join(format!("tests/oracle/layout/{scene}@{scale}.json"));
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let oracle: OracleFile = serde_json::from_str(&raw).expect("oracle JSON parses");
    assert_eq!(oracle.scene, scene);
    oracle
}

/// The TextBlock DesiredSize Uno produces from a `UnicodeText` calculated size at `scale`:
/// `TextBlock.MeasureOverride` rounds up to the rasterization pixel grid (`TextBlock.cs:1698-1707`),
/// `FrameworkElement.MeasureCore` clips to the available size and layout-rounds
/// (`FrameworkElement.Layout.cs:316-430`).
pub fn textblock_desired(calculated: SizeF, available: SizeF, scale: f32) -> [f32; 2] {
    let scale = f64::from(scale);
    let ceil_round = |value: f32| (f64::from(value) * scale).ceil() / scale;
    let layout_round = |value: f64| (value * scale).round() / scale;
    let width = ceil_round(calculated.width);
    let height = ceil_round(calculated.height);
    let clipped_width = if available.width.is_finite() {
        width.min(f64::from(available.width))
    } else {
        width
    };
    let clipped_height = if available.height.is_finite() {
        height.min(f64::from(available.height))
    } else {
        height
    };
    [layout_round(clipped_width) as f32, layout_round(clipped_height) as f32]
}
