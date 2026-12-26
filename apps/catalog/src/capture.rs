//! The deterministic catalog cases (10-05-2): the frozen golden matrix, its stems and the state
//! driver, shared by the Desktop golden test (`tests/goldens_catalog.rs`, headless host) and the
//! browser capture build (`main.rs` `web`, diagnostic packages only). Each host supplies the
//! same fake-clock steps through [`CaseHost`]; the case itself never reads a clock (D-18).
//!
//! The page is the single XAML source (D-01); transient states are driven through the host's
//! `window_input`, never a catalog-only state-override mode (D-03).

use uno_base::Strong;
use uno_element::activation::activate_type;
use uno_element::{FrameworkElement, UIElement};
use uno_props::DependencyObject;

use crate::settings::CatalogSettings;
use crate::{pages, shell};

/// The catalog family pages, plus the Settings page.
pub const PAGES: [&str; 11] = [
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
pub const THEMES: [&str; 3] = ["light", "dark", "highcontrast"];

/// Representative pages at 200% text scale (the full cross-product is deliberately not built).
pub const DARK_200_PAGES: [&str; 3] = ["Buttons", "TextInput", "Lists"];

/// One state sheet per interactive family: `(page, state)`, captured in all three themes.
pub const STATE_SHEETS: [(&str, &str); 6] = [
    ("Buttons", "pointerover"),
    ("Toggles", "checked"),
    ("RangeProgress", "pointerover"),
    ("TextInput", "focused"),
    ("Dropdowns", "pointerover"),
    ("FlyoutsDialogs", "pointerover"),
];

/// One entry of the tiered matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Case {
    pub page: &'static str,
    pub theme: &'static str,
    pub text_scale: u32,
    pub state: &'static str,
    pub scale: u32,
}

impl Case {
    pub const fn new(page: &'static str, theme: &'static str, text_scale: u32, state: &'static str, scale: u32) -> Case {
        Case { page, theme, text_scale, state, scale }
    }

    /// The candidate stem `catalog-<page>-<theme>-ts<pct>[-<state>]-<dpi>`.
    pub fn stem(&self) -> String {
        stem(self.page, self.theme, self.text_scale, self.state, self.scale)
    }

    /// The settings the case applies before its page is loaded.
    pub fn settings(&self) -> Result<CatalogSettings, String> {
        let text_scale = self.text_scale as f32 / 100.0;
        CatalogSettings::DEFAULT
            .with_theme(self.theme)
            .ok_or_else(|| format!("theme {}", self.theme))?
            .with_text_scale(&format!("{text_scale}"))
            .ok_or_else(|| format!("text scale {text_scale}"))
    }
}

/// The tiered matrix (RESEARCH Pattern 5, flagged assumption A7):
/// - every page in Light, Dark and HighContrast at 100% text scale;
/// - Light@150% on every page, plus representative pages at Dark@200%;
/// - one state sheet per interactive family in three themes.
pub fn matrix() -> Vec<Case> {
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

/// The matrix case whose stem is `key` (exact match only).
pub fn find(key: &str) -> Option<Case> {
    matrix().into_iter().find(|case| case.stem() == key)
}

/// The candidate stem `catalog-<page>-<theme>-ts<pct>[-<state>]-<dpi>`.
pub fn stem(page: &str, theme: &str, text_scale: u32, state: &str, scale: u32) -> String {
    let state = if state == "normal" { String::new() } else { format!("-{state}") };
    format!("catalog-{}-{theme}-ts{text_scale}{state}-{scale}", page.to_lowercase())
}

/// How the case drives a transient state (D-03: synthetic input only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateInput {
    /// A mouse move over the control centre (PointerOver).
    Hover,
    /// A mouse tap on the control centre (focus or toggle).
    Click,
}

/// The control and input that drives `(page, state)`, mirroring the oracle's `StateTargets`.
pub fn state_input(page: &str, state: &str) -> Option<(&'static str, StateInput)> {
    Some(match (page, state) {
        ("Buttons", "pointerover") => ("DefaultButton", StateInput::Hover),
        ("Toggles", "checked") => ("CheckUnchecked", StateInput::Click),
        ("RangeProgress", "pointerover") => ("SliderDefault", StateInput::Hover),
        ("TextInput", "focused") => ("TextFilled", StateInput::Click),
        ("Dropdowns", "pointerover") => ("ComboSelected", StateInput::Hover),
        ("FlyoutsDialogs", "pointerover") => ("FlyoutButton", StateInput::Hover),
        _ => return None,
    })
}

/// The element's centre in window coordinates (its layout offset plus half its render size).
pub fn centre(element: &Strong<DependencyObject>) -> (f64, f64) {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    (
        matrix.offset_x + f64::from(size.width) / 2.0,
        matrix.offset_y + f64::from(size.height) / 2.0,
    )
}

/// The fake-clock host a case runs on. Frames advance the host clock by 16,666,667 ns and each
/// synthetic pointer event by 1 ms; window activation carries timestamp 0.
pub trait CaseHost {
    fn set_content(&mut self, root: Strong<DependencyObject>) -> Result<(), String>;
    /// Pumps and renders until idle (no work, no timers, clean layout, no brush transitions).
    fn run_until_idle(&mut self) -> Result<(), String>;
    /// The host window `Activated` event at timestamp 0.
    fn activate(&mut self) -> Result<(), String>;
    /// Pumps and renders `frames` frames without requiring idle.
    fn pump_frames(&mut self, frames: u32) -> Result<(), String>;
    /// One mouse move to `(x, y)` (pointer 1, not in contact).
    fn hover(&mut self, x: f64, y: f64) -> Result<(), String>;
    /// A mouse press and release at `(x, y)` (pointer 1, left button).
    fn tap(&mut self, x: f64, y: f64) -> Result<(), String>;
}

/// The browser host on its case fake clock (10-05-2): the same steps, routed without pumping.
impl CaseHost for uno_host_wasm::BrowserHost {
    fn set_content(&mut self, root: Strong<DependencyObject>) -> Result<(), String> {
        uno_host_wasm::BrowserHost::set_content(self, root).map_err(|e| e.to_string())
    }

    fn run_until_idle(&mut self) -> Result<(), String> {
        self.case_settle().map_err(|e| e.to_string())
    }

    fn activate(&mut self) -> Result<(), String> {
        self.case_activate().map_err(|e| format!("window Activated: {e}"))
    }

    fn pump_frames(&mut self, frames: u32) -> Result<(), String> {
        self.case_frames(frames).map_err(|e| e.to_string())
    }

    fn hover(&mut self, x: f64, y: f64) -> Result<(), String> {
        self.case_pointer(uno_host_wasm::CasePointer::Move, x, y).map_err(|e| format!("pointer move: {e}"))
    }

    fn tap(&mut self, x: f64, y: f64) -> Result<(), String> {
        self.case_pointer(uno_host_wasm::CasePointer::Down, x, y).map_err(|e| format!("pointer press: {e}"))?;
        self.case_pointer(uno_host_wasm::CasePointer::Up, x, y).map_err(|e| format!("pointer release: {e}"))
    }
}

/// Drives transient state `state` on page `page` through the host's input.
pub fn drive_state<H: CaseHost>(host: &mut H, root: &Strong<DependencyObject>, page: &str, state: &str) -> Result<(), String> {
    let (name, input) = state_input(page, state).ok_or_else(|| format!("no state sheet input for {page}/{state}"))?;
    let element = FrameworkElement::find_name(root, name).ok_or_else(|| format!("{page}: no element {name}"))?;
    let (x, y) = centre(&element);
    match input {
        StateInput::Hover => host.hover(x, y)?,
        StateInput::Click => host.tap(x, y)?,
    }
    // State transition storyboards keep the dispatcher busy past the idle budget; pump enough
    // frames (0.5 s on the fake clock) for the transition to finish and the state to settle.
    host.pump_frames(30)
}

/// Renders `case` on `host` (a fresh host at `shell::WINDOW` and the case scale): installs Fluent
/// and the pages, applies the settings before the page is loaded (templates are born in the
/// target theme, no theme walk), loads the page alone, settles, activates the window, pumps 29
/// frames and drives the state. Returns the page root.
pub fn run_case<H: CaseHost>(host: &mut H, case: Case) -> Result<Strong<DependencyObject>, String> {
    shell::install_fluent()?;
    pages::install()?;
    crate::settings::apply(&case.settings()?);
    let page_type = pages::page_type(case.page).ok_or_else(|| format!("unknown page {}", case.page))?;
    let root = activate_type(page_type).map_err(|e| format!("activate {}: {e}", case.page))?;
    pages::load_into(&root, case.page).map_err(|e| format!("load {}: {e}", case.page))?;
    host.set_content(root.clone())?;
    host.run_until_idle().map_err(|e| format!("{} settles: {e}", case.page))?;
    // The oracle sets the window content and then activates the window (`new Window { Content =
    // root }; window.Activate()`, ElementSceneBase.cs:57-58), which gives the page's first
    // focusable element Programmatic focus (WinUI `CFocusManager::SetWindowFocus`). The case sends
    // the same host activation (D-03: host input, not a page state override). A focused TextBox's
    // caret blink keeps the scene from idling, so the focus transition is pumped for 0.5 s (inside
    // the caret's first 530 ms visible phase) like `drive_state`. It takes 29 frames, not 30: a
    // storyboard that begins in the first frame starts its clock in that frame, so one frame less
    // gives the animation time that the references were captured at.
    host.activate()?;
    host.pump_frames(29)?;
    if case.state != "normal" {
        drive_state(host, &root, case.page, case.state)?;
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frozen inventory: 65 unique stems, each found by its key, and nothing else.
    #[test]
    fn matrix_is_the_frozen_inventory() {
        let stems: std::collections::BTreeSet<_> = matrix().iter().map(Case::stem).collect();
        assert_eq!(stems.len(), 65);
        assert_eq!(matrix().len(), 65);
        for key in &stems {
            assert_eq!(find(key).map(|c| c.stem()).as_deref(), Some(key.as_str()));
        }
        assert!(find("catalog-buttons-light-ts100").is_none());
        assert!(find("../catalog-buttons-light-ts100-100").is_none());
        for (page, state) in STATE_SHEETS {
            assert!(state_input(page, state).is_some(), "{page}/{state}");
        }
        assert!(state_input("Buttons", "checked").is_none());
    }
}
