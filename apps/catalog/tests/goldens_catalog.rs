//! Catalog golden candidates (A11Y-02, RESEARCH Pattern 5): renders the same embedded XAML pages
//! the catalog shows through the headless host, at the tiered matrix of themes, text scales and
//! states, into `target/golden-candidates/catalog-<page>-<theme>-ts<pct>[-<state>]-<dpi>.png`.
//! `cargo xtask image-diff --all` compares each candidate with its Uno reference render in
//! `tests/golden/` (written by `tools/oracles/uno-capture --scene catalog`).
//!
//! The page is the single XAML source (D-01); transient states are driven through the headless
//! input helper (`window_input`), never a catalog-only state-override mode (D-03).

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

use uno_element::activation::activate_type;
use uno_host_headless::HeadlessHost;
use settings::CatalogSettings;

/// The repository root (where `target/` and `tests/golden/` live).
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The candidate stem `catalog-<page>-<theme>-ts<pct>[-<state>]-<dpi>`.
fn stem(page: &str, theme: &str, text_scale: f32, state: &str, scale: f32) -> String {
    let ts = (text_scale * 100.0).round() as u32;
    let dpi = (scale * 100.0).round() as u32;
    let state = if state == "normal" { String::new() } else { format!("-{state}") };
    format!("catalog-{}-{theme}-ts{ts}{state}-{dpi}", page.to_lowercase())
}

/// Renders catalog page `page` alone (the same tree `CatalogScene.cs` loads) at the requested
/// settings and writes the candidate PNG, returning its path.
fn render(page: &str, theme: &str, text_scale: f32, state: &str, scale: f32) -> PathBuf {
    let (width, height) = shell::WINDOW;
    let mut host = HeadlessHost::new(width, height, scale).expect("headless host");
    shell::install_fluent().expect("Fluent theme");
    pages::install().expect("page registry");
    let chosen = CatalogSettings::DEFAULT
        .with_theme(theme)
        .unwrap_or_else(|| panic!("theme {theme}"))
        .with_text_scale(&format!("{text_scale}"))
        .unwrap_or_else(|| panic!("text scale {text_scale}"));
    // Apply the settings before the page is loaded, so templates are born in the target theme
    // (no theme walk: checked states are lost on a walk, see deferred-items.md).
    settings::apply(&chosen);
    let page_type = pages::page_type(page).unwrap_or_else(|| panic!("unknown page {page}"));
    let root = activate_type(page_type).unwrap_or_else(|e| panic!("activate {page}: {e}"));
    pages::load_into(&root, page).unwrap_or_else(|e| panic!("load {page}: {e}"));
    host.set_content(root).expect("set content");
    host.run_until_idle().unwrap_or_else(|e| panic!("{page} settles: {e}"));
    if state != "normal" {
        drive_state(&mut host, page, state);
    }

    let path = repo_root()
        .join("target/golden-candidates")
        .join(format!("{}.png", stem(page, theme, text_scale, state, scale)));
    host.write_png(&path).expect("write candidate PNG");
    path
}

/// Drives transient state `state` through synthetic input (`window_input`); Task 2 adds the
/// per-family input table.
fn drive_state(_host: &mut HeadlessHost, _page: &str, _state: &str) {}

/// Asserts `path` is a PNG with the expected pixel dimensions (the window times the scale).
fn assert_png(path: &Path, width: f32, height: f32, scale: f32) {
    assert!(path.is_file(), "candidate {} exists", path.display());
    let bytes = std::fs::read(path).expect("read candidate");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG header");
    // The PNG IHDR carries the dimensions at bytes 16..24 (big-endian).
    let w = u32::from_be_bytes(bytes[16..20].try_into().expect("width bytes"));
    let h = u32::from_be_bytes(bytes[20..24].try_into().expect("height bytes"));
    assert_eq!(
        (w, h),
        ((width * scale).round() as u32, (height * scale).round() as u32),
        "{} dimensions",
        path.display()
    );
}

/// Tracer: the Buttons page renders through the headless host at Light@100% and writes
/// `target/golden-candidates/catalog-buttons-light-ts100-100.png`, the candidate the Uno
/// reference `tests/golden/catalog-buttons-light-ts100-100.png` is diffed against.
#[test]
fn buttons_page_light_ts100_candidate() {
    let path = render("Buttons", "light", 1.0, "normal", 1.0);
    let (width, height) = shell::WINDOW;
    assert_png(&path, width, height, 1.0);
}

