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
//! resolved from the provider before dictionary lookup (see [`system_resource`]). The
//! framework's theme-dependent `SystemAlt*`/`SystemBase*`/`SystemChrome*`/`SystemList*` colors
//! resolve after every dictionary misses (see [`built_in_system_resource`]), and a provider change
//! updates existing HighContrast theme-dictionary entries in place (A11Y-02,
//! [`notify_system_settings_changed`]).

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

/// The registered theme roots that are still alive (the content roots a settings change walks).
pub fn live_theme_roots() -> Vec<Strong<DependencyObject>> {
    THEME_ROOTS.with(|roots| {
        let mut roots = roots.borrow_mut();
        roots.retain(|candidate| candidate.upgrade().is_some());
        roots.iter().filter_map(Weak::upgrade).collect()
    })
}

/// Notifies the core that the system settings changed (D-02 change notification): rebuilds the
/// system color list and updates `Application.Resources`' HighContrast theme dictionaries in
/// place (restoring their defaults when high contrast is off, Uno
/// `ResourceResolver.UpdateSystemColorAndBrushResources`), then walks every registered theme root
/// with the new effective base theme, which re-resolves every live `ThemeResource` reference and
/// raises `ActualThemeChanged` on elements whose theme changed.
pub fn notify_system_settings_changed() {
    if let Some(application) = crate::resource_resolver::application_resources() {
        let restore_defaults = !high_contrast();
        let resources = if restore_defaults {
            // A restore writes back recorded baselines, so every key is listed whatever the
            // provider reports now.
            system_color_keys()
                .map(|(color_key, brush_key)| ColorAndBrushResourceInfo {
                    color_key,
                    brush_key,
                    rgb_value: 0,
                    override_alpha: true,
                })
                .collect()
        } else {
            rebuild_color_and_brush_resources()
        };
        crate::resource_resolver::update_system_color_and_brush_resources(
            &application,
            &resources,
            restore_defaults,
        );
    }
    // `CCoreServices::NotifyThemeChange` walks with fForceRefresh (xcpcore.cpp:7745-7786): a
    // high-contrast flip keeps the base theme, and must still re-resolve every reference.
    let theme = effective_base_theme();
    for root in live_theme_roots() {
        uno_props::theming::notify_theme_changed_force_refresh(&root, theme);
    }
}

/// One system color/brush pair (`ColorAndBrushResourceInfo`): the value a high-contrast pass
/// writes into an existing theme-dictionary entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorAndBrushResourceInfo {
    /// The color resource key.
    pub color_key: &'static str,
    /// The brush resource key, if the color has one.
    pub brush_key: Option<&'static str>,
    /// `0xAARRGGBB`.
    pub rgb_value: u32,
    /// Whether the alpha byte is forced to `0xFF` (Win32 system colors carry no alpha).
    pub override_alpha: bool,
}

fn system_color_keys() -> impl Iterator<Item = (&'static str, Option<&'static str>)> {
    SYSTEM_COLOR_KEYS
        .into_iter()
        .chain(std::iter::once((SYSTEM_LIST_ACCENT_HIGH_COLOR, None)))
}

fn to_argb(color: Color) -> u32 {
    u32::from_be_bytes([color.a, color.r, color.g, color.b])
}

/// `FrameworkTheming::RebuildColorAndBrushResources` (`FrameworkTheming.cpp:138-260`): the
/// system color/brush list for the current provider. Keys the provider and the accent
/// derivation have no value for are left out.
pub fn rebuild_color_and_brush_resources() -> Vec<ColorAndBrushResourceInfo> {
    system_color_keys()
        .filter_map(|(color_key, brush_key)| {
            let color = with_provider(|provider| provider.system_color(color_key))
                .flatten()
                .or_else(|| derive_system_color(color_key))?;
            Some(ColorAndBrushResourceInfo {
                color_key,
                brush_key,
                rgb_value: to_argb(color),
                // Only the accent entries keep their own alpha (Uno
                // `UpdateSystemAccentColorAndBrushResources`).
                override_alpha: color_key.starts_with("SystemColor"),
            })
        })
        .collect()
}

/// Walks every registered theme root with the current effective base theme. Called on a
/// provider change and when `Application.RequestedTheme` is set at runtime (D-13).
pub fn notify_theme_changed_roots() {
    let theme = effective_base_theme();
    for root in live_theme_roots() {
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

/// The framework's built-in system colors (winui@14364e6c `src/dxaml/xcp/dxaml/themes/generic.xaml`
/// :202-226 `Default`, :1978-2002 `HighContrast`, :4127-4151 `Light`): `(key, Default (dark),
/// HighContrast, Light)` as `0xAARRGGBB`. Uno resolves the same keys from its master system
/// dictionary when no app dictionary defines them (`Given_ResourceDictionary.When_Accessing_System_Resource`).
const BUILT_IN_SYSTEM_COLORS: [(&str, u32, u32, u32); 25] = [
    ("SystemAltHighColor", 0xFF000000, 0xFF000000, 0xFFFFFFFF),
    ("SystemAltLowColor", 0x33000000, 0x33000000, 0x33FFFFFF),
    ("SystemAltMediumColor", 0x99000000, 0x99000000, 0x99FFFFFF),
    ("SystemAltMediumHighColor", 0xCC000000, 0xCC000000, 0xCCFFFFFF),
    ("SystemAltMediumLowColor", 0x66000000, 0x66000000, 0x66FFFFFF),
    ("SystemBaseHighColor", 0xFFFFFFFF, 0xFFFFFFFF, 0xFF000000),
    ("SystemBaseLowColor", 0x33FFFFFF, 0x33FFFFFF, 0x33000000),
    ("SystemBaseMediumColor", 0x99FFFFFF, 0x99FFFFFF, 0x99000000),
    ("SystemBaseMediumHighColor", 0xCCFFFFFF, 0xCCFFFFFF, 0xCC000000),
    ("SystemBaseMediumLowColor", 0x66FFFFFF, 0x66FFFFFF, 0x66000000),
    ("SystemChromeAltLowColor", 0xFFF2F2F2, 0xFFF9F9F9, 0xFF171717),
    ("SystemChromeBlackHighColor", 0xFF000000, 0xFF000000, 0xFF000000),
    ("SystemChromeBlackLowColor", 0x33000000, 0x33000000, 0x33000000),
    ("SystemChromeBlackMediumLowColor", 0x66000000, 0x66000000, 0x66000000),
    ("SystemChromeBlackMediumColor", 0xCC000000, 0xCC000000, 0xCC000000),
    ("SystemChromeDisabledHighColor", 0xFF333333, 0xFF333333, 0xFFCCCCCC),
    ("SystemChromeDisabledLowColor", 0xFF858585, 0xFF7A7A7A, 0xFF7A7A7A),
    ("SystemChromeHighColor", 0xFF767676, 0xFF767676, 0xFFCCCCCC),
    ("SystemChromeLowColor", 0xFF171717, 0xFF1F1F1F, 0xFFF2F2F2),
    ("SystemChromeMediumColor", 0xFF1F1F1F, 0xFF393939, 0xFFE6E6E6),
    ("SystemChromeMediumLowColor", 0xFF2B2B2B, 0xFF2B2B2B, 0xFFF2F2F2),
    ("SystemChromeWhiteColor", 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF),
    ("SystemChromeGrayColor", 0xFF767676, 0xFF767676, 0xFF767676),
    ("SystemListLowColor", 0x19FFFFFF, 0x19FFFFFF, 0x19000000),
    ("SystemListMediumColor", 0x33FFFFFF, 0x33FFFFFF, 0x33000000),
];

fn from_argb(argb: u32) -> Color {
    let [a, r, g, b] = argb.to_be_bytes();
    Color { a, r, g, b }
}

/// The last step of resource lookup (Uno's system-dictionary fallback): a built-in system color
/// for `key` under `theme`/`high_contrast`, after every app dictionary missed. An installed
/// provider's [`SystemSettingsProvider::system_color`] wins over the built-in table; a provider
/// without a value for the key (an empty palette) leaves the built-in default in place.
/// `Theme::None` resolves as `Light` (Uno's default theme).
pub fn built_in_system_resource(key: &str, theme: Theme, high_contrast: bool) -> Option<Value> {
    let (name, dark, contrast, light) = BUILT_IN_SYSTEM_COLORS
        .iter()
        .find(|(name, ..)| *name == key)?;
    let color = with_provider(|provider| provider.system_color(name))
        .flatten()
        .unwrap_or_else(|| {
            from_argb(match (high_contrast, theme) {
                (true, _) => *contrast,
                (false, Theme::Dark) => *dark,
                (false, _) => *light,
            })
        });
    Some(Value::Struct(StructValue::Color(color)))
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
