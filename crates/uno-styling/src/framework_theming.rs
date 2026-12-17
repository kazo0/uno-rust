//! Framework theming: the host-provided system-settings provider and the system color/brush
//! resource keys (RES-02, RES-05, D-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/theming/FrameworkTheming.cpp
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/Theming.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Application.cs
//!
//! WinUI's `FrameworkTheming` owns the base theme, the high-contrast theme and the accent
//! color, read through an `IThemingInterop` seam, and rebuilds the system color/brush resource
//! table (`RebuildColorAndBrushResources`) whenever they change. Here the seam is
//! [`SystemSettingsProvider`]: a host installs one with [`install_system_settings`] (the
//! `install_font_provider` pattern); the core never reads OS state itself (D-02). A provider
//! change is announced with [`notify_system_settings_changed`], which walks every registered
//! theme root so live `ThemeResource` references re-resolve.
//!
//! `SystemColor*Color`, `SystemAccentColor` and the rest of WinUI's system-color key set are
//! resolved from the provider before dictionary lookup (see [`system_resource`]).
//! High-contrast palette fidelity beyond key selection stays with A11Y-02 (Phase 8, D-02).

use std::cell::RefCell;
use std::sync::Arc;

use uno_base::{Strong, Weak};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Theme, Value};
use uno_types::Color;

/// The host-provided system settings seam (D-02): base theme, high contrast, accent color and
/// the high-contrast/system color palette. Installed per UI thread.
pub trait SystemSettingsProvider {
    /// The OS base theme (`Light` or `Dark`; `None` is treated as `Light`).
    fn base_theme(&self) -> Theme;
    /// Whether high contrast is active.
    fn high_contrast(&self) -> bool;
    /// The system accent color (`SystemAccentColor`).
    fn accent_color(&self) -> Color;
    /// A system or high-contrast palette color for a WinUI system-color key (for example
    /// `SystemColorHighlightColor`), or `None` to fall through to the built-in derivation and
    /// then dictionary lookup.
    fn system_color(&self, _key: &str) -> Option<Color> {
        None
    }
}

/// A simple [`SystemSettingsProvider`] with fixed values, for hosts and tests.
#[derive(Clone, Debug)]
pub struct FixedSystemSettings {
    /// The base theme.
    pub base_theme: Theme,
    /// Whether high contrast is active.
    pub high_contrast: bool,
    /// The accent color.
    pub accent_color: Color,
    /// Palette overrides for system-color keys.
    pub palette: Vec<(&'static str, Color)>,
}

impl FixedSystemSettings {
    /// A light theme with the default accent and no high contrast.
    pub fn light() -> Self {
        FixedSystemSettings {
            base_theme: Theme::Light,
            high_contrast: false,
            accent_color: DEFAULT_ACCENT,
            palette: Vec::new(),
        }
    }

    /// A dark theme with the default accent and no high contrast.
    pub fn dark() -> Self {
        FixedSystemSettings {
            base_theme: Theme::Dark,
            high_contrast: false,
            accent_color: DEFAULT_ACCENT,
            palette: Vec::new(),
        }
    }
}

impl SystemSettingsProvider for FixedSystemSettings {
    fn base_theme(&self) -> Theme {
        self.base_theme
    }

    fn high_contrast(&self) -> bool {
        self.high_contrast
    }

    fn accent_color(&self) -> Color {
        self.accent_color
    }

    fn system_color(&self, key: &str) -> Option<Color> {
        self.palette
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, color)| *color)
    }
}

/// The accent used when a provider supplies none (Windows' default blue accent).
const DEFAULT_ACCENT: Color = Color {
    a: 0xFF,
    r: 0x00,
    g: 0x78,
    b: 0xD4,
};

thread_local! {
    static PROVIDER: RefCell<Option<Arc<dyn SystemSettingsProvider>>> = const { RefCell::new(None) };
    static THEME_ROOTS: RefCell<Vec<Weak<DependencyObject>>> = const { RefCell::new(Vec::new()) };
}

/// Installs the thread's system-settings provider (replacing any previous one). The core reads
/// OS state only through this seam (D-02).
pub fn install_system_settings(provider: Arc<dyn SystemSettingsProvider>) {
    PROVIDER.with(|slot| *slot.borrow_mut() = Some(provider));
    uno_props::theming::set_base_theme(effective_base_theme());
}

/// Uninstalls the thread's system-settings provider (tests, thread teardown).
pub fn clear_system_settings() {
    PROVIDER.with(|slot| *slot.borrow_mut() = None);
    uno_props::theming::set_base_theme(effective_base_theme());
}

fn with_provider<R>(f: impl FnOnce(&dyn SystemSettingsProvider) -> R) -> Option<R> {
    PROVIDER.with(|slot| slot.borrow().as_deref().map(f))
}

/// The provider's base theme, or `Light` when none is installed.
pub fn provider_base_theme() -> Theme {
    match with_provider(|p| p.base_theme()) {
        Some(Theme::Dark) => Theme::Dark,
        _ => Theme::Light,
    }
}

/// Whether the provider reports high contrast.
pub fn high_contrast() -> bool {
    with_provider(|p| p.high_contrast()).unwrap_or(false)
}

/// The provider's accent color, or the Windows default accent.
pub fn accent_color() -> Color {
    with_provider(|p| p.accent_color()).unwrap_or(DEFAULT_ACCENT)
}

/// The effective application base theme: `Application.RequestedTheme` when it was explicitly
/// set at runtime (D-13), else the provider's base theme.
pub fn effective_base_theme() -> Theme {
    crate::application::Application::explicit_requested_theme().unwrap_or_else(provider_base_theme)
}

fn address(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object) as usize
}

/// Registers `root` as a theme root walked when the system or application theme changes
/// (WinUI's `CCoreServices::NotifyThemeChange` walks each content root). Roots are held weakly.
pub fn register_theme_root(root: &DependencyObject) {
    let ptr = address(root);
    let weak = Weak::from_ref(root);
    THEME_ROOTS.with(|roots| {
        let mut roots = roots.borrow_mut();
        roots.retain(|candidate| candidate.upgrade().is_some());
        if !roots
            .iter()
            .any(|candidate| candidate.upgrade().is_some_and(|r| address(&r) == ptr))
        {
            roots.push(weak);
        }
    });
}

/// Removes `root` from the registered theme roots.
pub fn unregister_theme_root(root: &DependencyObject) {
    let ptr = address(root);
    THEME_ROOTS.with(|roots| {
        roots.borrow_mut().retain(|candidate| {
            candidate
                .upgrade()
                .is_some_and(|r| address(&r) != ptr)
        });
    });
}

fn live_roots() -> Vec<Strong<DependencyObject>> {
    THEME_ROOTS.with(|roots| {
        let mut roots = roots.borrow_mut();
        roots.retain(|candidate| candidate.upgrade().is_some());
        roots.iter().filter_map(Weak::upgrade).collect()
    })
}

/// Notifies the core that the system settings changed (D-02 change notification): walks every
/// registered theme root with the new effective base theme, which re-resolves every live
/// `ThemeResource` reference and raises `ActualThemeChanged` on elements whose theme changed.
pub fn notify_system_settings_changed() {
    notify_theme_changed_roots();
}

/// Walks every registered theme root with the current effective base theme. Called on a
/// provider change and when `Application.RequestedTheme` is set at runtime (D-13).
pub fn notify_theme_changed_roots() {
    let theme = effective_base_theme();
    for root in live_roots() {
        uno_props::theming::notify_theme_changed(&root, theme);
    }
}

/// The color keys WinUI's `RebuildColorAndBrushResources` publishes
/// (`FrameworkTheming.cpp:139-176`), paired with their brush key.
const SYSTEM_COLOR_KEYS: [(&str, Option<&str>); 24] = [
    ("SystemColorActiveCaptionColor", Some("SystemColorActiveCaptionBrush")),
    ("SystemColorBackgroundColor", Some("SystemColorBackgroundBrush")),
    ("SystemColorButtonFaceColor", Some("SystemColorButtonFaceBrush")),
    ("SystemColorButtonTextColor", Some("SystemColorButtonTextBrush")),
    ("SystemColorCaptionTextColor", Some("SystemColorCaptionTextBrush")),
    ("SystemColorGrayTextColor", Some("SystemColorGrayTextBrush")),
    ("SystemColorHighlightColor", Some("SystemColorHighlightBrush")),
    ("SystemColorHighlightTextColor", Some("SystemColorHighlightTextBrush")),
    ("SystemColorHotlightColor", Some("SystemColorHotlightBrush")),
    ("SystemColorInactiveCaptionColor", Some("SystemColorInactiveCaptionBrush")),
    (
        "SystemColorInactiveCaptionTextColor",
        Some("SystemColorInactiveCaptionTextBrush"),
    ),
    ("SystemColorWindowColor", Some("SystemColorWindowBrush")),
    ("SystemColorWindowTextColor", Some("SystemColorWindowTextBrush")),
    ("SystemColorDisabledTextColor", Some("SystemColorDisabledTextBrush")),
    ("SystemColorControlAccentColor", Some("SystemColorControlAccentBrush")),
    ("SystemAccentColor", None),
    ("SystemAccentColorDark1", None),
    ("SystemAccentColorDark2", None),
    ("SystemAccentColorDark3", None),
    ("SystemAccentColorLight1", None),
    ("SystemAccentColorLight2", None),
    ("SystemAccentColorLight3", None),
    ("SystemListAccentLowColor", None),
    ("SystemListAccentMediumColor", None),
];

// The last list-selection key (`SystemListAccentHighColor`) is handled by name below; keeping
// the table at 24 entries mirrors the color keys WinUI publishes without a brush.
const SYSTEM_LIST_ACCENT_HIGH_COLOR: &str = "SystemListAccentHighColor";

fn color_key_for(key: &str) -> Option<&str> {
    for (color_key, brush_key) in SYSTEM_COLOR_KEYS {
        if color_key == key || brush_key == Some(key) {
            return Some(color_key);
        }
    }
    (key == SYSTEM_LIST_ACCENT_HIGH_COLOR).then_some(SYSTEM_LIST_ACCENT_HIGH_COLOR)
}

fn is_brush_key(key: &str) -> bool {
    SYSTEM_COLOR_KEYS
        .iter()
        .any(|(_, brush_key)| *brush_key == Some(key))
}

fn scale_color(color: Color, factor: f64) -> Color {
    let scale = |channel: u8| (f64::from(channel) * factor).round().clamp(0.0, 255.0) as u8;
    Color {
        a: color.a,
        r: scale(color.r),
        g: scale(color.g),
        b: scale(color.b),
    }
}

fn lighten(color: Color, amount: f64) -> Color {
    let blend = |channel: u8| {
        (f64::from(channel) + (255.0 - f64::from(channel)) * amount).round() as u8
    };
    Color {
        a: color.a,
        r: blend(color.r),
        g: blend(color.g),
        b: blend(color.b),
    }
}

fn with_alpha(color: Color, a: u8) -> Color {
    Color { a, ..color }
}

fn derive_system_color(key: &str) -> Option<Color> {
    let accent = accent_color();
    match key {
        "SystemColorControlAccentColor" | "SystemAccentColor" => Some(accent),
        "SystemAccentColorDark1" => Some(scale_color(accent, 0.8)),
        "SystemAccentColorDark2" => Some(scale_color(accent, 0.6)),
        "SystemAccentColorDark3" => Some(scale_color(accent, 0.4)),
        "SystemAccentColorLight1" => Some(lighten(accent, 0.2)),
        "SystemAccentColorLight2" => Some(lighten(accent, 0.4)),
        "SystemAccentColorLight3" => Some(lighten(accent, 0.6)),
        // WinUI's list selection colors keep the accent RGB with different alpha channels
        // (`0x66FFFFFF & m_accentColor`, `FrameworkTheming.cpp:251-253`).
        "SystemListAccentLowColor" => Some(with_alpha(accent, 0x66)),
        "SystemListAccentMediumColor" => Some(with_alpha(accent, 0x99)),
        SYSTEM_LIST_ACCENT_HIGH_COLOR => Some(with_alpha(accent, 0xB2)),
        _ => None,
    }
}

/// Resolves a WinUI system color/brush resource key from the installed provider before
/// dictionary lookup (D-02 lookup side). Returns `None` when no provider is installed, the key
/// is not a system resource key, or the provider has no value for it.
pub fn system_resource(key: &str) -> Option<Value> {
    let color_key = color_key_for(key)?;
    // Without a provider the core has no system colors (D-02: no OS reads in the core).
    if !PROVIDER.with(|slot| slot.borrow().is_some()) {
        return None;
    }
    let color = with_provider(|provider| provider.system_color(color_key))
        .flatten()
        .or_else(|| derive_system_color(color_key))?;
    if is_brush_key(key) {
        let brush = SolidColorBrush::create();
        let _ = brush.set_value(
            uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color)),
        );
        Some(Value::Object(brush))
    } else {
        Some(Value::Struct(StructValue::Color(color)))
    }
}
