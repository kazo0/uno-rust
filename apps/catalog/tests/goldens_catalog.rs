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

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use uno_base::Strong;
use uno_element::activation::activate_type;
use uno_element::{FrameworkElement, UIElement};
use uno_host_headless::HeadlessHost;
use uno_props::DependencyObject;
use settings::CatalogSettings;

/// The catalog family pages, plus the Settings page.
const PAGES: [&str; 11] = [
    "Buttons",
    "Toggles",
    "RangeProgress",
    "TextInput",
    "Lists",
    "Dropdowns",
    "FlyoutsDialogs",
    "CommandsLayout",
    "NavigationView",
    "TabView",
    "Settings",
];

/// The three themes every page is captured in (HighContrast runs on the Dark base theme).
const THEMES: [&str; 3] = ["light", "dark", "highcontrast"];

/// Representative pages at 200% text scale (the full cross-product is deliberately not built).
const DARK_200_PAGES: [&str; 3] = ["Buttons", "TextInput", "Lists"];

/// One state sheet per interactive family: `(page, state)`, captured in all three themes.
const STATE_SHEETS: [(&str, &str); 6] = [
    ("Buttons", "pointerover"),
    ("Toggles", "checked"),
    ("RangeProgress", "pointerover"),
    ("TextInput", "focused"),
    ("Dropdowns", "pointerover"),
    ("FlyoutsDialogs", "pointerover"),
];

/// One entry of the tiered matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Case {
    page: &'static str,
    theme: &'static str,
    text_scale: u32,
    state: &'static str,
    scale: u32,
}

impl Case {
    const fn new(page: &'static str, theme: &'static str, text_scale: u32, state: &'static str, scale: u32) -> Case {
        Case { page, theme, text_scale, state, scale }
    }
}

/// The tiered matrix (RESEARCH Pattern 5, flagged assumption A7):
/// - every page in Light, Dark and HighContrast at 100% text scale;
/// - Light@150% on every page, plus representative pages at Dark@200%;
/// - one state sheet per interactive family in three themes.
fn matrix() -> Vec<Case> {
    let mut cases = Vec::new();
    for page in PAGES {
        for theme in THEMES {
            cases.push(Case::new(page, theme, 100, "normal", 100));
        }
        cases.push(Case::new(page, "light", 150, "normal", 100));
    }
    for page in DARK_200_PAGES {
        cases.push(Case::new(page, "dark", 200, "normal", 100));
    }
    for (page, state) in STATE_SHEETS {
        for theme in THEMES {
            cases.push(Case::new(page, theme, 100, state, 100));
        }
    }
    cases
}

/// The repository root (where `target/` and `tests/golden/` live).
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The candidate stem `catalog-<page>-<theme>-ts<pct>[-<state>]-<dpi>`.
fn stem(page: &str, theme: &str, text_scale: u32, state: &str, scale: u32) -> String {
    let state = if state == "normal" { String::new() } else { format!("-{state}") };
    format!("catalog-{}-{theme}-ts{text_scale}{state}-{scale}", page.to_lowercase())
}

/// How the Rust candidate drives a transient state (D-03: synthetic input only).
#[derive(Clone, Copy)]
enum StateInput {
    /// `Mouse::move_to` over the control centre (PointerOver).
    Hover,
    /// A mouse tap on the control centre (focus or toggle).
    Click,
}

/// The control and input that drives `(page, state)`, mirroring the oracle's `StateTargets`.
fn state_input(page: &str, state: &str) -> (&'static str, StateInput) {
    match (page, state) {
        ("Buttons", "pointerover") => ("DefaultButton", StateInput::Hover),
        ("Toggles", "checked") => ("CheckUnchecked", StateInput::Click),
        ("RangeProgress", "pointerover") => ("SliderDefault", StateInput::Hover),
        ("TextInput", "focused") => ("TextFilled", StateInput::Click),
        ("Dropdowns", "pointerover") => ("ComboSelected", StateInput::Hover),
        ("FlyoutsDialogs", "pointerover") => ("FlyoutButton", StateInput::Hover),
        _ => panic!("no state sheet input for {page}/{state}"),
    }
}

/// The element's centre in window coordinates (its layout offset plus half its render size).
fn centre(element: &Strong<DependencyObject>) -> (f64, f64) {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    (
        matrix.offset_x + f64::from(size.width) / 2.0,
        matrix.offset_y + f64::from(size.height) / 2.0,
    )
}

/// Drives transient state `state` on page `page` through `window_input`.
fn drive_state(host: &mut HeadlessHost, root: &Strong<DependencyObject>, page: &str, state: &str) {
    let (name, input) = state_input(page, state);
    let element = FrameworkElement::find_name(root, name).unwrap_or_else(|| panic!("{page}: no element {name}"));
    let (x, y) = centre(&element);
    let mut mouse = host.mouse();
    match input {
        StateInput::Hover => {
            mouse.move_to(host, x, y).expect("pointer move");
        }
        StateInput::Click => {
            mouse.tap(host, x, y).expect("pointer tap");
        }
    }
    // State transition storyboards keep the dispatcher busy past the idle budget; pump enough
    // frames (0.5 s on the fake clock) for the transition to finish and the state to settle.
    host.pump_frames(30).expect("renders after state input");
}

/// Renders catalog page `page` alone (the same tree `CatalogScene.cs` loads) at the requested
/// settings and writes the candidate PNG, returning its path.
fn render(case: Case) -> PathBuf {
    let (width, height) = shell::WINDOW;
    let scale = case.scale as f32 / 100.0;
    let text_scale = case.text_scale as f32 / 100.0;
    let mut host = HeadlessHost::new(width, height, scale).expect("headless host");
    shell::install_fluent().expect("Fluent theme");
    pages::install().expect("page registry");
    let chosen = CatalogSettings::DEFAULT
        .with_theme(case.theme)
        .unwrap_or_else(|| panic!("theme {}", case.theme))
        .with_text_scale(&format!("{text_scale}"))
        .unwrap_or_else(|| panic!("text scale {text_scale}"));
    // Apply the settings before the page is loaded, so templates are born in the target theme
    // (no theme walk: checked states are lost on a walk, see deferred-items.md).
    settings::apply(&chosen);
    let page_type = pages::page_type(case.page).unwrap_or_else(|| panic!("unknown page {}", case.page));
    let root = activate_type(page_type).unwrap_or_else(|e| panic!("activate {}: {e}", case.page));
    pages::load_into(&root, case.page).unwrap_or_else(|e| panic!("load {}: {e}", case.page));
    let root_clone = root.clone();
    host.set_content(root).expect("set content");
    host.run_until_idle().unwrap_or_else(|e| panic!("{} settles: {e}", case.page));
    if case.state != "normal" {
        drive_state(&mut host, &root_clone, case.page, case.state);
    }

    let path = repo_root()
        .join("target/golden-candidates")
        .join(format!("{}.png", stem(case.page, case.theme, case.text_scale, case.state, case.scale)));
    host.write_png(&path).expect("write candidate PNG");
    path
}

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
    let path = render(Case::new("Buttons", "light", 100, "normal", 100));
    let (width, height) = shell::WINDOW;
    assert_png(&path, width, height, 1.0);
}

/// Renders every case of the tiered matrix and asserts the candidate PNG and the matching Uno
/// reference sidecar exist for each (the references are committed under `tests/golden/`).
#[test]
fn tiered_matrix_candidates_render() {
    let (width, height) = shell::WINDOW;
    let mut seen = BTreeSet::new();
    for case in matrix() {
        let key = stem(case.page, case.theme, case.text_scale, case.state, case.scale);
        assert!(seen.insert(key.clone()), "duplicate matrix stem {key}");
        let path = render(case);
        assert_png(&path, width, height, case.scale as f32 / 100.0);
        let reference = repo_root().join("tests/golden").join(format!("{key}.json"));
        assert!(reference.is_file(), "reference sidecar {} exists", reference.display());
    }
    assert!(seen.len() >= 40, "tiered matrix has {} goldens (expected >= 40)", seen.len());
}
