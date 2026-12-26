//! The catalog settings (D-04): Light / Dark / HighContrast and text scale 100% / 150% / 200%,
//! applied through the one settings path that the Win32 host uses on `WM_SETTINGCHANGE`, the golden
//! runner uses programmatically and the browser shell shares (10-05): install the provider, call
//! `uno_styling::notify_system_settings_changed` (HighContrast dictionaries update in place, live
//! `ThemeResource` references re-resolve), then `uno_text::set_text_scale_factor` (live TextBlocks
//! re-measure, 08-18). Same order as `uno_host_headless::apply_system_settings`, without depending
//! on the headless host.
//!
//! The radio buttons of the Settings page (`pages/Settings.xaml`) name the handler
//! `OnChoiceChecked`. The compiled build connects it to the code-behind
//! (`pages/Settings.xaml.rs`), the loader build through [`connect_event`]; both call
//! [`choice_checked`].

use std::cell::Cell;
#[cfg(any(test, not(feature = "compiled")))]
use std::ffi::c_void;
use std::sync::Arc;

use uno_base::Strong;
use uno_element::buttons::ToggleButton;
use uno_element::FrameworkElement;
#[cfg(any(test, not(feature = "compiled")))]
use uno_element::{EventIndex, RoutedEventArgs, UIElement};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_FRAMEWORKELEMENT_NAME;
use uno_props::{DependencyObject, Theme, Value};
use uno_styling::framework_theming::FixedSystemSettings;
use uno_types::Color;

/// One catalog settings state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CatalogSettings {
    /// The base theme (HighContrast runs on Dark).
    pub base_theme: Theme,
    /// Whether high contrast is on.
    pub high_contrast: bool,
    /// The text scale factor: 1.0, 1.5 or 2.0.
    pub text_scale: f32,
}

impl CatalogSettings {
    /// Light, no high contrast, 100%: what the headless host starts with.
    pub const DEFAULT: CatalogSettings = CatalogSettings {
        base_theme: Theme::Light,
        high_contrast: false,
        text_scale: 1.0,
    };

    /// The `--theme` values: `light`, `dark`, `highcontrast`.
    pub fn with_theme(self, theme: &str) -> Option<CatalogSettings> {
        let (base_theme, high_contrast) = match theme {
            "light" => (Theme::Light, false),
            "dark" => (Theme::Dark, false),
            "highcontrast" => (Theme::Dark, true),
            _ => return None,
        };
        Some(CatalogSettings { base_theme, high_contrast, ..self })
    }

    /// The `--text-scale` values: `1.0`/`1.5`/`2.0` or `100`/`150`/`200`.
    #[cfg_attr(target_os = "emscripten", allow(dead_code))]
    pub fn with_text_scale(self, text: &str) -> Option<CatalogSettings> {
        let value: f32 = text.trim_end_matches('%').parse().ok()?;
        let text_scale = if value >= 10.0 { value / 100.0 } else { value };
        TEXT_SCALES.contains(&text_scale).then_some(CatalogSettings { text_scale, ..self })
    }
}

/// The text scales the settings page offers.
pub const TEXT_SCALES: [f32; 3] = [1.0, 1.5, 2.0];

/// Windows' "High Contrast Black" palette, as the Win32 host reads it from
/// `HKCU\Control Panel\Colors` when high contrast is on.
const HIGH_CONTRAST_PALETTE: [(&str, u32); 12] = [
    ("SystemColorActiveCaptionColor", 0x000000),
    ("SystemColorCaptionTextColor", 0xFFFFFF),
    ("SystemColorWindowColor", 0x000000),
    ("SystemColorWindowTextColor", 0xFFFFFF),
    ("SystemColorButtonFaceColor", 0x000000),
    ("SystemColorButtonTextColor", 0xFFFFFF),
    ("SystemColorGrayTextColor", 0x3FF23F),
    ("SystemColorHighlightColor", 0x1AEBFF),
    ("SystemColorHighlightTextColor", 0x000000),
    ("SystemColorInactiveCaptionColor", 0x000000),
    ("SystemColorInactiveCaptionTextColor", 0xFFFFFF),
    ("SystemColorHotlightColor", 0xFFFF00),
];

thread_local! {
    static CURRENT: Cell<CatalogSettings> = const { Cell::new(CatalogSettings::DEFAULT) };
}

/// The settings last applied on this thread.
pub fn current() -> CatalogSettings {
    CURRENT.with(Cell::get)
}

/// Applies `settings` through the host settings path (D-04): the provider and
/// `notify_system_settings_changed`, then `set_text_scale_factor`.
pub fn apply(settings: &CatalogSettings) {
    let mut provider = FixedSystemSettings {
        base_theme: settings.base_theme,
        high_contrast: settings.high_contrast,
        ..FixedSystemSettings::light()
    };
    if settings.high_contrast {
        provider.palette.extend(HIGH_CONTRAST_PALETTE.iter().map(|&(key, rgb)| {
            (key, Color { a: 0xFF, r: (rgb >> 16) as u8, g: (rgb >> 8) as u8, b: rgb as u8 })
        }));
    }
    CURRENT.with(|current| current.set(*settings));
    uno_styling::install_system_settings(Arc::new(provider));
    uno_styling::notify_system_settings_changed();
    uno_text::set_text_scale_factor(settings.text_scale);
}

/// The Settings page's radio buttons, by `x:Name`, the themes, then [`TEXT_SCALES`].
const CHOICES: [&str; 6] = ["ThemeLight", "ThemeDark", "ThemeHighContrast", "TextScale100", "TextScale150", "TextScale200"];

/// The choice index `settings` selects in the theme group and in the text-scale group.
fn selected(settings: &CatalogSettings) -> [usize; 2] {
    let theme = match (settings.base_theme, settings.high_contrast) {
        (_, true) => 2,
        (Theme::Dark, false) => 1,
        _ => 0,
    };
    let scale = TEXT_SCALES.iter().position(|&scale| scale == settings.text_scale).unwrap_or(0);
    [theme, 3 + scale]
}

/// Applies the setting of the checked radio button `sender`. Opening the page checks the buttons
/// of the current settings, so a choice that changes nothing is skipped.
pub fn choice_checked(sender: &DependencyObject) {
    let Value::Str(name) = sender.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) else { return };
    let Some(index) = CHOICES.iter().position(|choice| *choice == &*name) else { return };
    let current = current();
    let next = match index {
        0 => current.with_theme("light"),
        1 => current.with_theme("dark"),
        2 => current.with_theme("highcontrast"),
        index => Some(CatalogSettings { text_scale: TEXT_SCALES[index - 3], ..current }),
    };
    if let Some(next) = next
        && next != current
    {
        apply(&next);
    }
}

/// The loader build's connector: the pages may name `OnChoiceChecked` and nothing else.
#[cfg(any(test, not(feature = "compiled")))]
pub fn connect_event(
    _component: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
    event: EventIndex,
    handler: &str,
) -> bool {
    extern "C" fn on_choice_checked(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        choice_checked(sender);
    }
    if handler != "OnChoiceChecked" {
        return false;
    }
    UIElement::add_handler(target, event, on_choice_checked, std::ptr::null_mut(), None, false);
    true
}

/// Checks the radio buttons of the opened Settings page that match the current settings.
pub fn wire(page: &Strong<DependencyObject>) -> Result<(), String> {
    let selected = selected(&current());
    for (index, name) in CHOICES.iter().enumerate() {
        let choice = FrameworkElement::find_name(page, name).ok_or_else(|| format!("Settings.xaml has no {name}"))?;
        if selected.contains(&index) {
            ToggleButton::set_is_checked(&choice, Some(true)).map_err(|e| format!("{name}: {e:?}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use uno_xaml::{ParseOptions, XamlReader};

    /// The connector refuses every other name, which is a load error with a position (T-9-56).
    #[test]
    fn a_page_may_name_only_the_settings_handler() {
        let load = |handler: &str| {
            let text = format!(
                r#"<Page xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"><RadioButton Checked="{handler}"/></Page>"#
            );
            let page = uno_element::Page::create();
            let column = text.find("Checked").expect("attribute") as u32 + 1;
            XamlReader::load_into_with_events(&text, None, &ParseOptions::untrusted(), &page, super::connect_event)
                .map_err(|error| (error, column))
        };
        load("OnChoiceChecked").expect("the handler of Settings.xaml");
        for name in ["OnChoice", "onchoicechecked", "OnChoiceChecked2"] {
            let (error, column) = load(name).expect_err(name);
            assert_eq!((error.position().line, error.position().column), (1, column), "{error}");
            assert!(error.message().contains(name), "{error}");
        }
    }
}
