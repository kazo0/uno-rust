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
use std::sync::Once;

use uno_base::Strong;
use uno_element::activation::activate_type;
use uno_element::{Control, FrameworkElement, UIElement, VisualState, VisualStateGroup, VisualStateManager};
use uno_host::input_event::{InputEvent, InputKind};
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

const BUTTONS_TRACER: Case = Case::new("Buttons", "light", 100, "normal", 100);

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

/// Renders the same tree as CatalogScene.cs at the requested settings.
fn capture(case: Case) -> HeadlessHost {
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
    // The oracle sets the window content and then activates the window (`new Window { Content =
    // root }; window.Activate()`, ElementSceneBase.cs:57-58), which gives the page's first
    // focusable element Programmatic focus (WinUI `CFocusManager::SetWindowFocus`). The candidate
    // sends the same host activation (D-03: host input, not a page state override). A focused
    // TextBox's caret blink keeps the scene from idling, so the focus transition is pumped for
    // 0.5 s (inside the caret's first 530 ms visible phase) like `drive_state`.
    host.input(&InputEvent::new(InputKind::Activated, 0)).expect("window Activated");
    host.pump_frames(30).expect("renders after activation");
    if case.state != "normal" {
        drive_state(&mut host, &root_clone, case.page, case.state);
    }

    host
}

/// Write the candidate PNG and return its path.
fn render(case: Case) -> PathBuf {
    let host = capture(case);
    let path = repo_root()
        .join("target/golden-candidates")
        .join(format!("{}.png", stem(case.page, case.theme, case.text_scale, case.state, case.scale)));
    let write = || host.write_png(&path).expect("write candidate PNG");
    if case == BUTTONS_TRACER {
        // The tracer and matrix share this path. Finish one write before either test reads it.
        static WRITE_BUTTONS: Once = Once::new();
        WRITE_BUTTONS.call_once(write);
    } else {
        write();
    }
    path
}

#[test]
fn progress_states_do_not_change_subsequent_captures() {
    let pixels = |page| capture(Case::new(page, "light", 100, "normal", 100)).pixels();
    let sample = |pixels: &[u8], x: usize, y: usize| {
        let offset = (y * shell::WINDOW.0 as usize + x) * 4;
        <[u8; 4]>::try_from(&pixels[offset..offset + 4]).unwrap()
    };
    // Selection indicator and checked command both use AccentFillColorDefaultBrush.
    let accents = || [sample(&pixels("NavigationView"), 73, 340), sample(&pixels("CommandsLayout"), 447, 70)];
    let before = accents();
    let range = pixels("RangeProgress");
    assert_eq!(accents(), before);
    assert_eq!(sample(&range, 50, 72), before[0], "slider");
    assert_eq!(sample(&range, 50, 269), before[0], "determinate");
    assert_eq!(sample(&range, 50, 299), [196, 43, 28, 255], "error");
    assert_eq!(sample(&range, 50, 314), [157, 93, 0, 255], "paused");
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
    let path = render(BUTTONS_TRACER);
    let (width, height) = shell::WINDOW;
    assert_png(&path, width, height, 1.0);
}

/// The CommonStates state of `control`'s template (`VisualStateManager` on the template root).
fn common_state(control: &DependencyObject) -> Option<String> {
    let root = Control::template_root(control)?;
    VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some("CommonStates"))
        .and_then(|group| VisualStateGroup::current_state(&group))
        .and_then(|state| VisualState::name(&state))
}

/// 08-39 H2: hovering `ComboSelected` on the Dropdowns page puts ComboSelected in PointerOver.
/// Before the ScrollContentPresenter hit test was limited to its bounds, the AutoSuggestBox's
/// inner TextBox presenter (later in z-order) claimed the point and took the hover.
#[test]
fn dropdowns_hover_puts_combo_selected_in_pointer_over() {
    let (width, height) = shell::WINDOW;
    let mut host = HeadlessHost::new(width, height, 1.0).expect("headless host");
    shell::install_fluent().expect("Fluent theme");
    pages::install().expect("page registry");
    settings::apply(&CatalogSettings::DEFAULT);
    let page_type = pages::page_type("Dropdowns").expect("Dropdowns page");
    let root = activate_type(page_type).expect("activate Dropdowns");
    pages::load_into(&root, "Dropdowns").expect("load Dropdowns");
    host.set_content(root.clone()).expect("set content");
    host.run_until_idle().expect("Dropdowns settles");

    drive_state(&mut host, &root, "Dropdowns", "pointerover");

    let combo = FrameworkElement::find_name(&root, "ComboSelected").expect("ComboSelected");
    assert_eq!(common_state(&combo).as_deref(), Some("PointerOver"), "ComboSelected is hovered");
    let suggest = FrameworkElement::find_name(&root, "SuggestQuery").expect("SuggestQuery");
    let suggest_text = Control::get_template_child(&suggest, "TextBox").expect("AutoSuggestBox TextBox part");
    assert_ne!(common_state(&suggest_text).as_deref(), Some("PointerOver"), "the AutoSuggestBox is not hovered");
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

// ---- sidecar provenance and naming (Task 3, T-08-24) --------------------------------------------

/// The 12 required provenance keys (`tools/xtask/src/image_diff.rs` `PROVENANCE_KEYS`).
const PROVENANCE_KEYS: [&str; 12] = [
    "scene",
    "candidate",
    "host",
    "backend",
    "scale",
    "dpi",
    "theme",
    "fonts",
    "uno_sha",
    "skiasharp",
    "os",
    "cpu",
];

/// The catalog-specific sidecar keys the matrix adds (RESEARCH Pattern 5).
const CATALOG_KEYS: [&str; 4] = ["text_scale", "high_contrast", "state", "exclude"];

/// Optional oracle diagnostics (08-31: Lists container counts, TabView selected content,
/// RangeProgress ring bounds), checked by `golden_sidecars.rs`.
const OPTIONAL_CATALOG_KEYS: [&str; 1] = ["diagnostics"];

/// The fixed dummy password `pages/TextInput.xaml` uses (T-08-24: never a real password).
const DUMMY_PASSWORD: &str = "secret";

/// Every `tests/golden/catalog-*.json` sidecar carries the required provenance keys plus the
/// catalog keys, names a candidate under `target/golden-candidates/` with the matching stem, and
/// carries no password field or value.
#[test]
fn sidecars_carry_provenance_and_flat_naming() {
    let golden = repo_root().join("tests/golden");
    let mut checked = 0;
    for entry in std::fs::read_dir(&golden).expect("tests/golden") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let file = path.file_name().and_then(|n| n.to_str()).expect("UTF-8 name");
        if !file.starts_with("catalog-") {
            continue;
        }
        // Flat naming: the sidecar sits directly under tests/golden/, ASCII stem, PNG beside it.
        assert!(path.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()) == Some("golden"), "{file} is flat");
        let key = file.trim_end_matches(".json");
        assert!(
            key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "{file}: ASCII lowercase stem"
        );
        assert!(path.with_extension("png").is_file(), "{file}: matching PNG exists");

        let text = std::fs::read_to_string(&path).expect("read sidecar");
        let json: serde_json::Value = serde_json::from_str(&text).expect("sidecar JSON");
        let object = json.as_object().expect("sidecar object");
        for required in PROVENANCE_AND_CATALOG_KEYS {
            assert!(
                object.get(required).is_some_and(|v| !v.is_null()),
                "{file}: missing key `{required}`"
            );
        }
        for extra in object.keys() {
            assert!(
                PROVENANCE_KEYS.contains(&extra.as_str())
                    || CATALOG_KEYS.contains(&extra.as_str())
                    || OPTIONAL_CATALOG_KEYS.contains(&extra.as_str()),
                "{file}: unexpected sidecar key `{extra}`"
            );
        }

        let candidate = object["candidate"].as_str().expect("candidate string");
        assert_eq!(
            candidate,
            format!("target/golden-candidates/{key}.png"),
            "{file}: candidate points at the matching stem"
        );
        assert_eq!(object["scene"].as_str(), Some(key), "{file}: scene is the golden stem");
        let fonts = object["fonts"].as_array().expect("fonts array");
        assert!(!fonts.is_empty(), "{file}: fonts are recorded");
        for font in fonts {
            assert!(font["file"].as_str().is_some_and(|s| !s.is_empty()), "{file}: fonts[].file");
            assert!(font["sha256"].as_str().is_some_and(|s| s.len() == 64), "{file}: fonts[].sha256");
        }

        // T-08-24: no real password leaks into a sidecar.
        assert!(object.get("password").is_none(), "{file}: no password key");
        let lower = text.to_lowercase();
        assert!(!lower.contains("password\":"), "{file}: no password value");
        assert!(!lower.contains("secret"), "{file}: no password value");

        checked += 1;
    }
    assert!(checked >= 40, "checked {checked} catalog sidecars (expected >= 40)");
}

/// The union of provenance and catalog keys (used to require every one).
const PROVENANCE_AND_CATALOG_KEYS: [&str; 16] = [
    "scene",
    "candidate",
    "host",
    "backend",
    "scale",
    "dpi",
    "theme",
    "fonts",
    "uno_sha",
    "skiasharp",
    "os",
    "cpu",
    "text_scale",
    "high_contrast",
    "state",
    "exclude",
];

/// The PasswordBox page keeps a fixed dummy password only (T-08-24).
#[test]
fn password_box_page_uses_fixed_dummy_password_only() {
    let page = std::fs::read_to_string(repo_root().join("apps/catalog/pages/TextInput.xaml")).expect("TextInput.xaml");
    let mut passwords = Vec::new();
    let mut rest = page.as_str();
    while let Some(index) = rest.find("Password=\"") {
        let after = &rest[index + "Password=\"".len()..];
        let end = after.find('"').expect("closing quote");
        passwords.push(&after[..end]);
        rest = &after[end + 1..];
    }
    assert_eq!(passwords, vec![DUMMY_PASSWORD], "only the fixed dummy password is used");
}

/// The theme flip and text scale are captured in the matrix: every page has Light, Dark and
/// HighContrast sidecars at 100%, plus Light@150%.
#[test]
fn matrix_covers_themes_and_text_scales() {
    let golden = repo_root().join("tests/golden");
    for page in PAGES {
        for theme in THEMES {
            let key = stem(page, theme, 100, "normal", 100);
            assert!(golden.join(format!("{key}.json")).is_file(), "missing {key}");
        }
        let light_150 = stem(page, "light", 150, "normal", 100);
        assert!(golden.join(format!("{light_150}.json")).is_file(), "missing {light_150}");
    }
    for page in DARK_200_PAGES {
        let key = stem(page, "dark", 200, "normal", 100);
        assert!(golden.join(format!("{key}.json")).is_file(), "missing {key}");
    }
    for (page, state) in STATE_SHEETS {
        for theme in THEMES {
            let key = stem(page, theme, 100, state, 100);
            assert!(golden.join(format!("{key}.json")).is_file(), "missing {key}");
        }
    }
}

#[test]
fn high_contrast_underlines_generated_hyperlink_text() {
    use uno_meta::{metadata_api::PropertyIndex, tables::PROP_TEXTBLOCK_TEXTDECORATIONS};
    for (theme, expected) in [("light", 0), ("highcontrast", 1)] {
        let host = capture(Case::new("Buttons", theme, 100, "normal", 100));
        let root = host.content_root().root_visual().unwrap();
        for name in ["Hyperlink", "DisabledHyperlink"] {
            let button = FrameworkElement::find_name(&root, name).expect("HyperlinkButton");
            let presenter = Control::get_template_child(&button, "ContentPresenter").expect("presenter");
            let text = uno_element::ContentPresenter::child(&presenter).expect("generated text");
            let decorations = text.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXTDECORATIONS));
            assert_eq!(decorations, uno_props::Value::Enum(expected), "{theme} {name}");
        }
    }
}
