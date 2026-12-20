//! The RangeProgress ProgressRing exclusions cover the Rust rings too (08-38, orchestrator
//! ruling in tracking/deviations/08-03-progress-ring-lottie.md and 08-31-catalog-oracle.md).
//!
//! Uno draws both ProgressRings through `AnimatedVisualPlayer` and LottieGen code (REND-05, v2),
//! so every `catalog-rangeprogress-*` sidecar excludes exactly the two ring rects, which the Uno
//! oracle computed and recorded as `diagnostics.RingDeterminateBounds` /
//! `RingIndeterminateBounds` (`golden_sidecars.rs` checks the excludes equal those bounds). This
//! suite lays out the same page in Rust at each sheet's theme, text scale and DPI and checks the
//! Rust rings sit within 1 px (scaled by DPI) of the recorded bounds, so the excluded regions
//! hide the Rust rings and nothing else of the page.

#[path = "../src/pages.rs"]
#[allow(dead_code)]
mod pages;
#[path = "../src/settings.rs"]
#[allow(dead_code)]
mod settings;
#[path = "../src/shell.rs"]
#[allow(dead_code)]
mod shell;

use std::path::{Path, PathBuf};

use serde_json::Value as Json;
use settings::CatalogSettings;
use uno_base::Strong;
use uno_element::activation::activate_type;
use uno_element::{FrameworkElement, UIElement};
use uno_host_headless::HeadlessHost;
use uno_props::DependencyObject;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every `tests/golden/catalog-rangeprogress-*.json` sidecar, parsed, by file name.
fn sidecars() -> Vec<(String, Json)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(repo_root().join("tests/golden")).expect("tests/golden") {
        let path = entry.expect("entry").path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(str::to_owned) else { continue };
        if name.starts_with("catalog-rangeprogress-") && name.ends_with(".json") {
            let text = std::fs::read_to_string(&path).expect("read sidecar");
            found.push((name, serde_json::from_str(&text).expect("sidecar JSON")));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

/// The sidecar's theme as the catalog settings name it (`light`, `dark`, `highcontrast`).
fn theme_of(name: &str, sidecar: &Json) -> &'static str {
    match (sidecar["theme"].as_str(), sidecar["high_contrast"].as_bool()) {
        (_, Some(true)) | (Some("HighContrast"), _) => "highcontrast",
        (Some("Light"), _) => "light",
        (Some("Dark"), _) => "dark",
        other => panic!("{name}: unexpected theme {other:?}"),
    }
}

/// Lays out the RangeProgress page alone (the tree `CatalogScene.cs` loads) at `theme`,
/// `text_scale` and `scale`, as `goldens_catalog.rs` renders its candidates.
fn lay_out(theme: &str, text_scale: f64, scale: f32) -> (HeadlessHost, Strong<DependencyObject>) {
    let (width, height) = shell::WINDOW;
    let mut host = HeadlessHost::new(width, height, scale).expect("headless host");
    shell::install_fluent().expect("Fluent theme");
    pages::install().expect("page registry");
    let chosen = CatalogSettings::DEFAULT
        .with_theme(theme)
        .unwrap_or_else(|| panic!("theme {theme}"))
        .with_text_scale(&format!("{}", text_scale as f32))
        .unwrap_or_else(|| panic!("text scale {text_scale}"));
    settings::apply(&chosen);
    let page_type = pages::page_type("RangeProgress").expect("RangeProgress page");
    let root = activate_type(page_type).expect("activate RangeProgress");
    pages::load_into(&root, "RangeProgress").expect("load RangeProgress");
    host.set_content(root.clone()).expect("set content");
    host.run_until_idle().expect("RangeProgress settles");
    (host, root)
}

/// The element's bounds in physical pixels: `[left, top, right, bottom]`.
fn physical_bounds(root: &Strong<DependencyObject>, name: &str, scale: f64) -> [f64; 4] {
    let element = FrameworkElement::find_name(root, name).unwrap_or_else(|| panic!("no element {name}"));
    let matrix = UIElement::transform_to_visual(&element, None);
    let size = UIElement::render_size(&element);
    let (x, y) = (matrix.offset_x, matrix.offset_y);
    [x, y, x + f64::from(size.width), y + f64::from(size.height)].map(|v| v * scale)
}

/// For every RangeProgress sheet, the Rust RingDeterminate and RingIndeterminate sit within
/// 1 px (times dpi/96) of the oracle-recorded bounds the sheet excludes.
#[test]
fn catalog_progress_ring_bounds_match_rust_layout() {
    let sheets = sidecars();
    assert!(sheets.len() >= 7, "found {} RangeProgress sidecars", sheets.len());
    for (name, sidecar) in &sheets {
        let theme = theme_of(name, sidecar);
        let text_scale = sidecar["text_scale"].as_f64().unwrap_or_else(|| panic!("{name}: text_scale"));
        let scale = sidecar["scale"].as_f64().unwrap_or_else(|| panic!("{name}: scale"));
        let dpi = sidecar["dpi"].as_f64().unwrap_or_else(|| panic!("{name}: dpi"));
        let tolerance = dpi / 96.0;
        let (_host, root) = lay_out(theme, text_scale, scale as f32);
        for (element, key) in [("RingDeterminate", "RingDeterminateBounds"), ("RingIndeterminate", "RingIndeterminateBounds")] {
            let recorded = &sidecar["diagnostics"][key];
            let expected = ["left", "top", "right", "bottom"]
                .map(|side| recorded[side].as_f64().unwrap_or_else(|| panic!("{name}: diagnostics.{key}.{side}")));
            let actual = physical_bounds(&root, element, scale);
            for (side, (a, e)) in ["left", "top", "right", "bottom"].iter().zip(actual.iter().zip(expected)) {
                assert!(
                    (a - e).abs() <= tolerance,
                    "{name}: {element} {side} is {a} in Rust, the oracle recorded {e} (tolerance {tolerance}); \
                     Rust {actual:?} vs oracle {expected:?}"
                );
            }
        }
    }
}
