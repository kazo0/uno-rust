//! `Windows.UI.ViewManagement.UISettings` (APP-05, D-07): reads the Phase 4 system-settings
//! provider (`uno_styling::framework_theming`).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.WinRT/UI/ViewManagement/UISettings.cs
//! Implements: Windows.UI.ViewManagement.UISettings
//!
//! `GetColorValue` follows Uno: Background/Foreground from the base theme (the high-contrast
//! window colours when high contrast is on), Accent and its six shades from the accent palette,
//! anything else transparent. `TextScaleFactor` is the core's text scale; `AnimationsEnabled`
//! is `true`, as in Uno's Skia build.

use uno_props::{StructValue, Value};
use uno_props::Theme;
use uno_styling::framework_theming;
use uno_types::Color;

/// `Windows.UI.ViewManagement.UIColorType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UIColorType {
    /// `Background` (0).
    Background,
    /// `Foreground` (1).
    Foreground,
    /// `AccentDark3` (2).
    AccentDark3,
    /// `AccentDark2` (3).
    AccentDark2,
    /// `AccentDark1` (4).
    AccentDark1,
    /// `Accent` (5).
    Accent,
    /// `AccentLight1` (6).
    AccentLight1,
    /// `AccentLight2` (7).
    AccentLight2,
    /// `AccentLight3` (8).
    AccentLight3,
    /// `Complement` (9): not supported by Windows either; transparent.
    Complement,
}

const WHITE: Color = Color { a: 255, r: 255, g: 255, b: 255 };
const BLACK: Color = Color { a: 255, r: 0, g: 0, b: 0 };
const TRANSPARENT: Color = Color { a: 0, r: 0, g: 0, b: 0 };

/// `Windows.UI.ViewManagement.UISettings`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UISettings;

impl UISettings {
    /// `new UISettings()`.
    pub fn new() -> UISettings {
        UISettings
    }

    /// `UISettings.GetColorValue(desiredColor)`.
    pub fn get_color_value(&self, desired: UIColorType) -> Color {
        if framework_theming::high_contrast() {
            let key = match desired {
                UIColorType::Background => Some("SystemColorWindowColor"),
                UIColorType::Foreground => Some("SystemColorWindowTextColor"),
                _ => None,
            };
            if let Some(color) = key.and_then(system_color) {
                return color;
            }
        }
        let light = framework_theming::provider_base_theme() != Theme::Dark;
        match desired {
            UIColorType::Background => if light { WHITE } else { BLACK },
            UIColorType::Foreground => if light { BLACK } else { WHITE },
            UIColorType::Accent => framework_theming::accent_color(),
            UIColorType::AccentDark1 => system_color("SystemAccentColorDark1").unwrap_or(TRANSPARENT),
            UIColorType::AccentDark2 => system_color("SystemAccentColorDark2").unwrap_or(TRANSPARENT),
            UIColorType::AccentDark3 => system_color("SystemAccentColorDark3").unwrap_or(TRANSPARENT),
            UIColorType::AccentLight1 => system_color("SystemAccentColorLight1").unwrap_or(TRANSPARENT),
            UIColorType::AccentLight2 => system_color("SystemAccentColorLight2").unwrap_or(TRANSPARENT),
            UIColorType::AccentLight3 => system_color("SystemAccentColorLight3").unwrap_or(TRANSPARENT),
            UIColorType::Complement => TRANSPARENT,
        }
    }

    /// `UISettings.TextScaleFactor`.
    pub fn text_scale_factor(&self) -> f64 {
        f64::from(uno_text::text_scale_factor())
    }

    /// `UISettings.AnimationsEnabled`.
    pub fn animations_enabled(&self) -> bool {
        true
    }
}

fn system_color(key: &str) -> Option<Color> {
    match framework_theming::system_resource(key)? {
        Value::Struct(StructValue::Color(color)) => Some(color),
        _ => None,
    }
}
