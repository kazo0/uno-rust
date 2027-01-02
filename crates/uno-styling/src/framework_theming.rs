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
//! change is announced with [`notify_system_settings_changed`], which walks the open popups
//! without a parent and every registered theme root, so live `ThemeResource` references re-resolve.
//!
//! `SystemColor*Color`, `SystemAccentColor` and the rest of WinUI's system-color key set are
//! resolved from the provider before dictionary lookup (see [`system_resource`]). The
//! framework's theme-dependent `SystemAlt*`/`SystemBase*`/`SystemChrome*`/`SystemList*` colors
//! resolve after every dictionary misses (see [`built_in_system_resource`]), and a provider change
//! updates existing HighContrast theme-dictionary entries in place (A11Y-02,
//! [`notify_system_settings_changed`]).

use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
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
            palette: DEFAULT_ACCENT_SHADES.to_vec(),
        }
    }

    /// A dark theme with the default accent and no high contrast.
    pub fn dark() -> Self {
        FixedSystemSettings {
            base_theme: Theme::Dark,
            ..Self::light()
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
        if key == "SystemAccentColor" {
            return Some(self.accent_color);
        }
        self.palette
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, color)| *color)
    }
}

// uno@2644c82a6f src/Uno.UI/UI/Xaml/Style/Generic/SystemResources.xaml:9-15.
const DEFAULT_ACCENT: Color = from_argb(0xFF00_78D7);
const DEFAULT_ACCENT_SHADES: [(&str, Color); 6] = [
    ("SystemAccentColorDark1", from_argb(0xFF00_5A9E)),
    ("SystemAccentColorDark2", from_argb(0xFF00_4275)),
    ("SystemAccentColorDark3", from_argb(0xFF00_2642)),
    ("SystemAccentColorLight1", from_argb(0xFF42_9CE3)),
    ("SystemAccentColorLight2", from_argb(0xFF76_B9ED)),
    ("SystemAccentColorLight3", from_argb(0xFFA6_D8FF)),
];

thread_local! {
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static PROVIDER: ManuallyDrop<RefCell<Option<Arc<dyn SystemSettingsProvider>>>> =
        const { ManuallyDrop::new(RefCell::new(None)) };
    static THEME_ROOTS: RefCell<Vec<Weak<DependencyObject>>> = const { RefCell::new(Vec::new()) };
    /// Lists the open popups without a parent (installed by the element layer, which depends on
    /// this crate).
    static THEME_POPUPS: Cell<Option<ThemePopupsFn>> = const { Cell::new(None) };
    static THEME_EVER_CHANGED: Cell<bool> = const { Cell::new(false) };
}

/// Lists the popups a theme change notifies besides the theme roots.
pub type ThemePopupsFn = fn() -> Vec<Strong<DependencyObject>>;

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

/// The color a host clears its window to before drawing the root visual (WinUI
/// FrameworkTheming.cpp:306-334, `GetRootVisualBackground` / `GetHwndBackground(Theme::None)`): the
/// high-contrast window color, white in Light, black otherwise; always opaque. Hosts resolve it on
/// the UI thread each frame so the clear uses the same theme as the snapshot.
pub fn root_visual_background() -> Color {
    if high_contrast() {
        if let Some(Value::Struct(StructValue::Color(color))) = system_resource("SystemColorWindowColor") {
            return Color { a: 255, ..color };
        }
    } else if effective_base_theme() == Theme::Light {
        return Color::from_argb(255, 255, 255, 255);
    }
    Color::from_argb(255, 0, 0, 0)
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
    // At thread exit the list may already be destroyed: nothing is left to remove then.
    let _ = THEME_ROOTS.try_with(|roots| {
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

/// Installs the function that lists the open popups no theme root reaches
/// (`CPopupRoot::NotifyThemeChanged`, Popup.cpp:5284-5318).
pub fn install_theme_popups(popups: ThemePopupsFn) {
    THEME_POPUPS.set(Some(popups));
}

/// Whether the system or application theme ever changed on this thread
/// (`CPopupRoot::m_hasThemeChanged`): a popup that opens may have missed a change then.
pub fn theme_ever_changed() -> bool {
    THEME_EVER_CHANGED.get()
}

/// Notifies the popups before the theme roots (xcpcore.cpp:7752-7757). The walk is forced, because
/// `Theme` does not carry high contrast. It runs app code, which may open and close popups: the
/// list is collected first, and a popup opened meanwhile takes the theme as it opens. The theme is
/// read for each popup and each root, because a handler may ask for another one.
fn notify_theme_popups() {
    THEME_EVER_CHANGED.set(true);
    for popup in THEME_POPUPS.get().map(|popups| popups()).unwrap_or_default() {
        uno_props::theming::notify_theme_changed_force_refresh(&popup, effective_base_theme());
    }
}

/// Notifies the core that the system settings changed (D-02 change notification): rebuilds the
/// system color list and updates `Application.Resources`' HighContrast theme dictionaries in
/// place (restoring their defaults when high contrast is off, Uno
/// `ResourceResolver.UpdateSystemColorAndBrushResources`), then walks the open popups without a
/// parent and every registered theme root with the new effective base theme, which re-resolves
/// every live `ThemeResource` reference and raises `ActualThemeChanged` on elements whose theme
/// changed.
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
    notify_theme_popups();
    for root in live_theme_roots() {
        let theme = effective_base_theme();
        notify_theme_changed_for_inherited_properties(&root, theme);
        uno_props::theming::notify_theme_changed_force_refresh(&root, theme);
    }
}

/// `CFrameworkElement::NotifyThemeChangedForInheritedProperties(theme, true)`
/// (framework.cpp:3386-3452), the freeze branch: resolves `DefaultTextForegroundThemeBrush` for
/// `theme` (and the current high-contrast state) from `element` and freezes it as the
/// `Foreground` that `element` and its subtree inherit, so every text element without its own
/// Foreground re-inherits the new theme's default text brush. `CCoreServices::NotifyThemeChange`
/// runs it on the visual root before the theme walk (xcpcore.cpp:7763-7774), and
/// `CFrameworkElement::NotifyThemeChangedCore` on every element with a `RequestedTheme`
/// (framework.cpp:3299-3308). An element with its own Foreground keeps it; a missing resource
/// freezes nothing.
pub fn notify_theme_changed_for_inherited_properties(element: &DependencyObject, theme: Theme) {
    let brush = crate::resource_resolver::lookup(
        element,
        &crate::resource_dictionary::ResourceKey::string("DefaultTextForegroundThemeBrush"),
        theme,
        high_contrast(),
    );
    if let Some(brush @ Value::Object(_)) = brush {
        uno_props::text_formatting::freeze_foreground(element, brush);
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

/// Walks every open popup without a parent and every registered theme root with the current
/// effective base theme. Called on a provider change and when `Application.RequestedTheme` is set
/// at runtime (D-13).
pub fn notify_theme_changed_roots() {
    notify_theme_popups();
    for root in live_theme_roots() {
        let theme = effective_base_theme();
        notify_theme_changed_for_inherited_properties(&root, theme);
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
        // FrameworkTheming.cpp:239-244 gets all six variants from the host. Only
        // providers supplying an accent without variants need this approximation.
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

const fn from_argb(argb: u32) -> Color {
    let [a, r, g, b] = argb.to_be_bytes();
    Color { a, r, g, b }
}

/// winui@14364e6c src/dxaml/xcp/dxaml/themes/generic.xaml:7-200,328,989-990. These values
/// are identical in Default, HighContrast and Light.
fn generic_value(key: &str) -> Option<Value> {
    let thickness = |left, top, right, bottom| {
        Value::Struct(StructValue::Thickness(uno_types::Thickness { left, top, right, bottom }))
    };
    Some(match key {
        "AppBarExpandButtonThemeWidth" => Value::F64(48.0),
        "AppBarThemeMinimalHeight" => Value::F64(24.0),
        "AutoSuggestListMaxHeight" => Value::F64(374.0),
        "ControlContentThemeFontSize" => Value::F64(14.0),
        "FlyoutThemeMinWidth" => Value::F64(96.0),
        "GridViewItemMinWidth" | "GridViewItemMinHeight" => Value::F64(44.0),
        "GridViewItemReorderHintThemeOffset" => Value::F64(16.0),
        "ListViewHeaderItemMinHeight" => Value::F64(44.0),
        "ListViewHeaderItemThemeFontSize" => Value::F64(20.0),
        "TextControlThemeMinHeight" => Value::F64(32.0),
        "TextControlThemeMinWidth" => Value::F64(64.0),
        "AutoSuggestListBorderThemeThickness" => thickness(1.0, 1.0, 1.0, 1.0),
        "AutoSuggestListMargin" => thickness(0.0, 2.0, 0.0, 2.0),
        "AutoSuggestListPadding" => thickness(-1.0, 0.0, -1.0, 0.0),
        "HelperButtonThemePadding" => thickness(0.0, 0.0, -2.0, 0.0),
        "GridViewItemCheckMode" => Value::Enum(1), // ListViewItemPresenterCheckMode.Overlay
        "GridViewItemSelectionCheckMarkVisualEnabled" => Value::Bool(true),
        "IsApplicationFocusVisualKindReveal" => Value::Bool(false),
        _ => return None,
    })
}

/// The last step of resource lookup (Uno's system-dictionary fallback): a built-in system color
/// for `key` under `theme`/`high_contrast`, after every app dictionary missed. An installed
/// provider's [`SystemSettingsProvider::system_color`] wins over the built-in table; a provider
/// without a value for the key (an empty palette) leaves the built-in default in place.
/// `Theme::None` resolves as `Light` (Uno's default theme).
pub fn built_in_system_resource(key: &str, theme: Theme, high_contrast: bool) -> Option<Value> {
    if let Some((_, dark, contrast, light)) =
        BUILT_IN_BRUSH_ALIASES.iter().find(|(name, ..)| *name == key)
    {
        let target = match (high_contrast, theme) {
            (true, _) => contrast,
            (false, Theme::Dark) => dark,
            (false, _) => light,
        };
        return built_in_system_brush(target, theme, high_contrast);
    }
    if key.starts_with("SystemControl") || matches!(key, "DefaultTextForegroundThemeBrush" | "ApplicationForegroundThemeBrush") {
        return built_in_system_brush(key, theme, high_contrast);
    }
    if let Some(value) = generic_value(key) {
        return Some(value);
    }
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

/// Whether the framework itself can supply `key`, from the tables that [`system_resource`] and
/// [`built_in_system_resource`] read. It needs no installed provider, so the XAML compiler can
/// ask at build time.
pub fn is_system_key(key: &str) -> bool {
    color_key_for(key).is_some()
        || BUILT_IN_SYSTEM_COLORS.iter().any(|(name, ..)| *name == key)
        || BUILT_IN_SYSTEM_BRUSHES.iter().any(|(name, ..)| *name == key)
        || BUILT_IN_BRUSH_ALIASES.iter().any(|(name, ..)| *name == key)
        || generic_value(key).is_some()
}

type SystemBrushDefinition = (&'static str, (&'static str, f64), (&'static str, f64), (&'static str, f64));

/// The framework's built-in `SystemControl*Brush` resources the Fluent theme dictionaries refer
/// to (winui@14364e6c `src/dxaml/xcp/dxaml/themes/generic.xaml` :7-1969 `Default`,
/// :1970-3931 `HighContrast`, :3932- `Light`): `(key, Default (dark), HighContrast, Light)`, each
/// a `SolidColorBrush` of a system color key and its `Opacity`. In HighContrast every one of them
/// is a `SystemColor*Color` of the provider's palette, which is what keeps control text visible
/// on the high-contrast window colour. Only the keys the embedded Fluent corpus refers to are
/// listed, plus
/// `DefaultTextForegroundThemeBrush` (:1101, :3066, :5027), the default text brush
/// `CCoreServices::GetDefaultTextBrush` resolves when no app dictionary defines it.
const BUILT_IN_SYSTEM_BRUSHES: [SystemBrushDefinition; 66] = [
    // uno@2644c82a6f src/Uno.UI/UI/Xaml/Style/Generic/Generic.xaml:1024,2989,4951.
    ("ApplicationForegroundThemeBrush", ("#DEFFFFFF", 1.0), ("SystemColorWindowTextColor", 1.0), ("#DE000000", 1.0)),
    ("SystemControlBackgroundAltMediumBrush", ("SystemAltMediumColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemAltMediumColor", 1.0)),
    ("SystemControlTransparentBrush", ("Transparent", 1.0), ("Transparent", 1.0), ("Transparent", 1.0)),
    ("DefaultTextForegroundThemeBrush", ("SystemBaseHighColor", 1.0), ("SystemColorWindowTextColor", 1.0), ("SystemBaseHighColor", 1.0)),
    ("SystemControlBackgroundAccentBrush", ("SystemAccentColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemAccentColor", 1.0)),
    ("SystemControlBackgroundAltHighBrush", ("SystemAltHighColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemAltHighColor", 1.0)),
    ("SystemControlBackgroundAltMediumLowBrush", ("SystemAltMediumLowColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemAltMediumLowColor", 1.0)),
    ("SystemControlBackgroundBaseHighBrush", ("SystemBaseHighColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemBaseHighColor", 1.0)),
    ("SystemControlBackgroundBaseLowBrush", ("SystemBaseLowColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemBaseLowColor", 1.0)),
    ("SystemControlBackgroundBaseMediumBrush", ("SystemBaseMediumColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemBaseMediumColor", 1.0)),
    ("SystemControlBackgroundBaseMediumLowBrush", ("SystemBaseMediumLowColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemBaseMediumLowColor", 1.0)),
    ("SystemControlBackgroundChromeBlackHighBrush", ("SystemChromeBlackHighColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemChromeBlackHighColor", 1.0)),
    ("SystemControlBackgroundChromeMediumBrush", ("SystemChromeMediumColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemChromeMediumColor", 1.0)),
    ("SystemControlBackgroundChromeMediumLowBrush", ("SystemChromeMediumLowColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemChromeMediumLowColor", 1.0)),
    ("SystemControlBackgroundChromeWhiteBrush", ("SystemChromeWhiteColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemChromeWhiteColor", 1.0)),
    ("SystemControlBackgroundListLowBrush", ("SystemListLowColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemListLowColor", 1.0)),
    ("SystemControlBackgroundListMediumBrush", ("SystemListMediumColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemListMediumColor", 1.0)),
    ("SystemControlDisabledBaseHighBrush", ("SystemBaseHighColor", 1.0), ("SystemColorGrayTextColor", 1.0), ("SystemBaseHighColor", 1.0)),
    ("SystemControlDisabledBaseLowBrush", ("SystemBaseLowColor", 1.0), ("SystemColorGrayTextColor", 1.0), ("SystemBaseLowColor", 1.0)),
    ("SystemControlDisabledBaseMediumLowBrush", ("SystemBaseMediumLowColor", 1.0), ("SystemColorGrayTextColor", 1.0), ("SystemBaseMediumLowColor", 1.0)),
    ("SystemControlDisabledChromeDisabledHighBrush", ("SystemChromeDisabledHighColor", 1.0), ("SystemColorGrayTextColor", 1.0), ("SystemChromeDisabledHighColor", 1.0)),
    ("SystemControlDisabledChromeDisabledLowBrush", ("SystemChromeDisabledLowColor", 1.0), ("SystemColorGrayTextColor", 1.0), ("SystemChromeDisabledLowColor", 1.0)),
    ("SystemControlDisabledChromeHighBrush", ("SystemChromeHighColor", 1.0), ("SystemColorGrayTextColor", 1.0), ("SystemChromeHighColor", 1.0)),
    ("SystemControlDisabledChromeMediumLowBrush", ("SystemChromeMediumLowColor", 1.0), ("SystemColorButtonFaceColor", 1.0), ("SystemChromeMediumLowColor", 1.0)),
    ("SystemControlDisabledTransparentBrush", ("Transparent", 1.0), ("SystemColorGrayTextColor", 1.0), ("Transparent", 1.0)),
    ("SystemControlForegroundAccentBrush", ("SystemAccentColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemAccentColor", 1.0)),
    ("SystemControlForegroundAltHighBrush", ("SystemAltHighColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemAltHighColor", 1.0)),
    ("SystemControlForegroundAltMediumHighBrush", ("SystemAltMediumHighColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemAltMediumHighColor", 1.0)),
    ("SystemControlForegroundBaseHighBrush", ("SystemBaseHighColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemBaseHighColor", 1.0)),
    ("SystemControlForegroundBaseLowBrush", ("SystemBaseLowColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemBaseLowColor", 1.0)),
    ("SystemControlForegroundBaseMediumBrush", ("SystemBaseMediumColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemBaseMediumColor", 1.0)),
    ("SystemControlForegroundBaseMediumHighBrush", ("SystemBaseMediumHighColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemBaseMediumHighColor", 1.0)),
    ("SystemControlForegroundBaseMediumLowBrush", ("SystemBaseMediumLowColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemBaseMediumLowColor", 1.0)),
    ("SystemControlForegroundChromeDisabledLowBrush", ("SystemChromeDisabledLowColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemChromeDisabledLowColor", 1.0)),
    ("SystemControlForegroundChromeHighBrush", ("SystemChromeHighColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemChromeHighColor", 1.0)),
    ("SystemControlForegroundChromeMediumBrush", ("SystemChromeMediumColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemChromeMediumColor", 1.0)),
    ("SystemControlForegroundChromeWhiteBrush", ("SystemChromeWhiteColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemChromeWhiteColor", 1.0)),
    ("SystemControlForegroundListLowBrush", ("SystemListLowColor", 1.0), ("SystemColorButtonTextColor", 1.0), ("SystemListLowColor", 1.0)),
    ("SystemControlForegroundTransparentBrush", ("Transparent", 1.0), ("SystemColorButtonTextColor", 1.0), ("Transparent", 1.0)),
    ("SystemControlHighlightAccentBrush", ("SystemAccentColor", 1.0), ("SystemColorHighlightColor", 1.0), ("SystemAccentColor", 1.0)),
    ("SystemControlHighlightAltAccentBrush", ("SystemAccentColor", 1.0), ("SystemColorHighlightTextColor", 1.0), ("SystemAccentColor", 1.0)),
    ("SystemControlHighlightAltAltMediumHighBrush", ("SystemAltMediumHighColor", 1.0), ("SystemColorHighlightTextColor", 1.0), ("SystemAltMediumHighColor", 1.0)),
    ("SystemControlHighlightAltBaseHighBrush", ("SystemBaseHighColor", 1.0), ("SystemColorHighlightTextColor", 1.0), ("SystemBaseHighColor", 1.0)),
    ("SystemControlHighlightAltBaseMediumBrush", ("SystemBaseMediumColor", 1.0), ("SystemColorHighlightTextColor", 1.0), ("SystemBaseMediumColor", 1.0)),
    ("SystemControlHighlightAltBaseMediumHighBrush", ("SystemBaseMediumHighColor", 1.0), ("SystemColorHighlightTextColor", 1.0), ("SystemBaseMediumHighColor", 1.0)),
    ("SystemControlHighlightAltChromeWhiteBrush", ("SystemChromeWhiteColor", 1.0), ("SystemColorHighlightTextColor", 1.0), ("SystemChromeWhiteColor", 1.0)),
    ("SystemControlHighlightAltTransparentBrush", ("Transparent", 1.0), ("SystemColorHighlightTextColor", 1.0), ("Transparent", 1.0)),
    ("SystemControlHighlightBaseHighBrush", ("SystemBaseHighColor", 1.0), ("SystemColorHighlightColor", 1.0), ("SystemBaseHighColor", 1.0)),
    ("SystemControlHighlightBaseMediumBrush", ("SystemBaseMediumColor", 1.0), ("SystemColorHighlightColor", 1.0), ("SystemBaseMediumColor", 1.0)),
    ("SystemControlHighlightBaseMediumHighBrush", ("SystemBaseMediumHighColor", 1.0), ("SystemColorHighlightColor", 1.0), ("SystemBaseMediumHighColor", 1.0)),
    ("SystemControlHighlightBaseMediumLowBrush", ("SystemBaseMediumLowColor", 1.0), ("SystemColorHighlightColor", 1.0), ("SystemBaseMediumLowColor", 1.0)),
    ("SystemControlHighlightChromeAltLowBrush", ("SystemChromeAltLowColor", 1.0), ("SystemColorHighlightColor", 1.0), ("SystemChromeAltLowColor", 1.0)),
    ("SystemControlHighlightListAccentHighBrush", ("SystemAccentColor", 0.9), ("SystemColorHighlightColor", 1.0), ("SystemAccentColor", 0.7)),
    ("SystemControlHighlightListAccentLowBrush", ("SystemAccentColor", 0.6), ("SystemColorHighlightColor", 1.0), ("SystemAccentColor", 0.4)),
    ("SystemControlHighlightListAccentMediumBrush", ("SystemAccentColor", 0.8), ("SystemColorHighlightColor", 1.0), ("SystemAccentColor", 0.6)),
    ("SystemControlHighlightListLowBrush", ("SystemListLowColor", 1.0), ("SystemColorHighlightColor", 1.0), ("SystemListLowColor", 1.0)),
    ("SystemControlHighlightListMediumBrush", ("SystemListMediumColor", 1.0), ("SystemColorHighlightColor", 1.0), ("SystemListMediumColor", 1.0)),
    ("SystemControlHighlightTransparentBrush", ("Transparent", 1.0), ("SystemColorHighlightColor", 1.0), ("Transparent", 1.0)),
    ("SystemControlHyperlinkBaseHighBrush", ("SystemBaseHighColor", 1.0), ("SystemColorHotlightColor", 1.0), ("SystemBaseHighColor", 1.0)),
    ("SystemControlHyperlinkBaseMediumHighBrush", ("SystemBaseMediumHighColor", 1.0), ("SystemColorHotlightColor", 1.0), ("SystemBaseMediumHighColor", 1.0)),
    ("SystemControlHyperlinkTextBrush", ("SystemAccentColor", 1.0), ("SystemColorHotlightColor", 1.0), ("SystemAccentColor", 1.0)),
    ("SystemControlPageBackgroundAltMediumBrush", ("SystemAltMediumColor", 1.0), ("SystemColorWindowColor", 1.0), ("SystemAltMediumColor", 1.0)),
    ("SystemControlPageBackgroundChromeLowBrush", ("SystemChromeLowColor", 1.0), ("SystemColorWindowColor", 1.0), ("SystemChromeLowColor", 1.0)),
    ("SystemControlPageBackgroundMediumAltMediumBrush", ("SystemAltMediumColor", 1.0), ("SystemColorWindowColor", 0.6), ("SystemAltMediumColor", 1.0)),
    ("SystemControlPageBackgroundTransparentBrush", ("Transparent", 1.0), ("SystemColorWindowColor", 1.0), ("Transparent", 1.0)),
    ("SystemControlPageTextBaseMediumBrush", ("SystemBaseMediumColor", 1.0), ("SystemColorWindowTextColor", 1.0), ("SystemBaseMediumColor", 1.0)),
];

/// generic.xaml's `<StaticResource x:Key=".." ResourceKey="SystemControl..Brush"/>` control
/// resources that the Fluent templates use and the Fluent HighContrast dictionaries do not
/// define (same line ranges as [`BUILT_IN_SYSTEM_BRUSHES`]): `(key, Default target,
/// HighContrast target, Light target)`. Uno resolves them from its generic.xaml system
/// dictionary after the app dictionaries miss; without them a HighContrast lookup of, e.g.,
/// `TextControlForegroundDisabled` finds nothing.
const BUILT_IN_BRUSH_ALIASES: [(&str, &str, &str, &str); 40] = [
    ("ListViewHeaderItemBackground", "SystemControlTransparentBrush", "SystemControlTransparentBrush", "SystemControlTransparentBrush"),
    ("ListViewHeaderItemDividerStroke", "SystemControlForegroundBaseLowBrush", "SystemControlForegroundBaseLowBrush", "SystemControlForegroundBaseLowBrush"),
    ("SliderContainerBackground", "SystemControlTransparentBrush", "SystemControlTransparentBrush", "SystemControlTransparentBrush"),
    ("SystemControlDescriptionTextForegroundBrush", "SystemControlPageTextBaseMediumBrush", "SystemControlPageTextBaseMediumBrush", "SystemControlPageTextBaseMediumBrush"),
    ("TextControlBackgroundPointerOver", "SystemControlBackgroundAltMediumBrush", "SystemControlBackgroundAltMediumBrush", "SystemControlBackgroundAltMediumBrush"),
    ("TextControlButtonBackground", "SystemControlTransparentBrush", "SystemControlTransparentBrush", "SystemControlTransparentBrush"),
    ("TextControlButtonBackgroundPointerOver", "SystemControlTransparentBrush", "SystemControlTransparentBrush", "SystemControlTransparentBrush"),
    ("TextControlButtonBorderBrush", "SystemControlTransparentBrush", "SystemControlTransparentBrush", "SystemControlTransparentBrush"),
    ("TextControlButtonBorderBrushPointerOver", "SystemControlTransparentBrush", "SystemControlTransparentBrush", "SystemControlTransparentBrush"),
    ("TextControlButtonBorderBrushPressed", "SystemControlTransparentBrush", "SystemControlTransparentBrush", "SystemControlTransparentBrush"),
    ("TextControlSelectionHighlightColor", "SystemControlHighlightAccentBrush", "SystemControlHighlightAccentBrush", "SystemControlHighlightAccentBrush"),
    ("ThumbBackground", "SystemControlBackgroundBaseLowBrush", "SystemControlBackgroundBaseLowBrush", "SystemControlBackgroundBaseLowBrush"),
    ("ThumbBorderBrush", "SystemControlHighlightTransparentBrush", "SystemControlHighlightTransparentBrush", "SystemControlHighlightTransparentBrush"),
    ("AppBarEllipsisButtonForeground", "SystemControlForegroundBaseHighBrush", "SystemControlForegroundBaseHighBrush", "SystemControlForegroundBaseHighBrush"),
    ("AppBarEllipsisButtonForegroundDisabled", "SystemControlDisabledBaseMediumLowBrush", "SystemControlDisabledBaseMediumLowBrush", "SystemControlDisabledBaseMediumLowBrush"),
    ("AppBarEllipsisButtonForegroundPointerOver", "SystemControlHighlightAltBaseHighBrush", "SystemControlHighlightAltBaseHighBrush", "SystemControlHighlightAltBaseHighBrush"),
    ("AppBarEllipsisButtonForegroundPressed", "SystemControlForegroundBaseHighBrush", "SystemControlForegroundBaseHighBrush", "SystemControlForegroundBaseHighBrush"),
    ("TextControlBackground", "SystemControlBackgroundAltMediumLowBrush", "SystemControlBackgroundAltMediumLowBrush", "SystemControlBackgroundAltMediumLowBrush"),
    ("TextControlBackgroundDisabled", "SystemControlBackgroundBaseLowBrush", "SystemControlBackgroundBaseLowBrush", "SystemControlBackgroundBaseLowBrush"),
    ("TextControlBorderBrushDisabled", "SystemControlDisabledBaseLowBrush", "SystemControlDisabledBaseLowBrush", "SystemControlDisabledBaseLowBrush"),
    ("TextControlBorderBrushFocused", "SystemControlHighlightAccentBrush", "SystemControlHighlightAccentBrush", "SystemControlHighlightAccentBrush"),
    ("TextControlButtonBackgroundPressed", "SystemControlHighlightAccentBrush", "SystemControlHighlightAccentBrush", "SystemControlHighlightAccentBrush"),
    ("TextControlButtonForegroundPointerOver", "SystemControlHighlightAccentBrush", "SystemControlHighlightAccentBrush", "SystemControlHighlightAccentBrush"),
    ("TextControlButtonForegroundPressed", "SystemControlHighlightAltChromeWhiteBrush", "SystemControlHighlightAltChromeWhiteBrush", "SystemControlHighlightAltChromeWhiteBrush"),
    ("TextControlForeground", "SystemControlForegroundBaseHighBrush", "SystemControlForegroundBaseHighBrush", "SystemControlForegroundBaseHighBrush"),
    ("TextControlForegroundDisabled", "SystemControlDisabledChromeDisabledLowBrush", "SystemControlDisabledChromeDisabledLowBrush", "SystemControlDisabledChromeDisabledLowBrush"),
    ("TextControlForegroundPointerOver", "SystemControlForegroundBaseHighBrush", "SystemControlForegroundBaseHighBrush", "SystemControlForegroundBaseHighBrush"),
    ("TextControlHeaderForeground", "SystemControlForegroundBaseHighBrush", "SystemControlForegroundBaseHighBrush", "SystemControlForegroundBaseHighBrush"),
    ("TextControlHeaderForegroundDisabled", "SystemControlDisabledBaseMediumLowBrush", "SystemControlDisabledBaseMediumLowBrush", "SystemControlDisabledBaseMediumLowBrush"),
    ("TextControlPlaceholderForeground", "SystemControlPageTextBaseMediumBrush", "SystemControlPageTextBaseMediumBrush", "SystemControlPageTextBaseMediumBrush"),
    ("TextControlPlaceholderForegroundDisabled", "SystemControlDisabledChromeDisabledLowBrush", "SystemControlDisabledChromeDisabledLowBrush", "SystemControlDisabledChromeDisabledLowBrush"),
    ("TextControlPlaceholderForegroundPointerOver", "SystemControlPageTextBaseMediumBrush", "SystemControlPageTextBaseMediumBrush", "SystemControlPageTextBaseMediumBrush"),
    ("ToggleMenuFlyoutItemCheckGlyphForeground", "SystemControlForegroundBaseMediumHighBrush", "SystemControlForegroundBaseMediumHighBrush", "SystemControlForegroundBaseMediumHighBrush"),
    ("ToggleMenuFlyoutItemCheckGlyphForegroundDisabled", "SystemControlDisabledBaseMediumLowBrush", "SystemControlDisabledBaseMediumLowBrush", "SystemControlDisabledBaseMediumLowBrush"),
    ("ToggleMenuFlyoutItemCheckGlyphForegroundPointerOver", "SystemControlHighlightAltBaseHighBrush", "SystemControlHighlightAltBaseHighBrush", "SystemControlHighlightAltBaseHighBrush"),
    ("ToggleMenuFlyoutItemCheckGlyphForegroundPressed", "SystemControlHighlightAltBaseHighBrush", "SystemControlHighlightAltBaseHighBrush", "SystemControlHighlightAltBaseHighBrush"),
    ("ToggleMenuFlyoutItemForeground", "SystemControlForegroundBaseHighBrush", "SystemControlForegroundBaseHighBrush", "SystemControlForegroundBaseHighBrush"),
    ("ToggleMenuFlyoutItemForegroundDisabled", "SystemControlDisabledBaseMediumLowBrush", "SystemControlDisabledBaseMediumLowBrush", "SystemControlDisabledBaseMediumLowBrush"),
    ("ToggleMenuFlyoutItemForegroundPointerOver", "SystemControlHighlightAltBaseHighBrush", "SystemControlHighlightAltBaseHighBrush", "SystemControlHighlightAltBaseHighBrush"),
    ("ToggleMenuFlyoutItemForegroundPressed", "SystemControlHighlightAltBaseHighBrush", "SystemControlHighlightAltBaseHighBrush", "SystemControlHighlightAltBaseHighBrush"),
];

type CachedSystemBrush = (&'static str, Color, u64, Strong<DependencyObject>);

thread_local! {
    /// One shared brush per resolved `(key, color, opacity)`, like the single instance a
    /// generic.xaml entry is (a theme walk that resolves the same value gets the same brush).
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static SYSTEM_BRUSHES: ManuallyDrop<RefCell<Vec<CachedSystemBrush>>> =
        const { ManuallyDrop::new(RefCell::new(Vec::new())) };
}

/// A color a generic.xaml system brush refers to: `Transparent`, a provider system color
/// (`SystemColor*Color`, `SystemAccentColor`), or a built-in theme color.
fn system_brush_color(key: &str, theme: Theme, high_contrast: bool) -> Option<Color> {
    if let Some(argb) = key.strip_prefix('#') {
        return u32::from_str_radix(argb, 16).ok().map(from_argb);
    }
    if key == "Transparent" {
        return Some(Color { a: 0, r: 0xFF, g: 0xFF, b: 0xFF });
    }
    let value = system_resource(key).or_else(|| built_in_system_resource(key, theme, high_contrast))?;
    match value {
        Value::Struct(StructValue::Color(color)) => Some(color),
        _ => None,
    }
}

/// A built-in `SystemControl*Brush` (see [`BUILT_IN_SYSTEM_BRUSHES`]) for `theme` /
/// `high_contrast`, or `None` for another key or a color the provider cannot supply.
fn built_in_system_brush(key: &str, theme: Theme, high_contrast: bool) -> Option<Value> {
    let (name, dark, contrast, light) = BUILT_IN_SYSTEM_BRUSHES
        .iter()
        .find(|(name, ..)| *name == key)?;
    let (color_key, opacity) = match (high_contrast, theme) {
        (true, _) => *contrast,
        (false, Theme::Dark) => *dark,
        (false, _) => *light,
    };
    let color = system_brush_color(color_key, theme, high_contrast)?;
    let brush = SYSTEM_BRUSHES.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((.., brush)) = cache
            .iter()
            .find(|(key, c, o, _)| key == name && *c == color && *o == opacity.to_bits())
        {
            return brush.clone();
        }
        let brush = SolidColorBrush::create();
        let _ = brush.set_value(
            uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color)),
        );
        if opacity != 1.0 {
            let _ = brush.set_value(
                uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_BRUSH_OPACITY),
                Value::F64(opacity),
            );
        }
        cache.push((name, color, opacity.to_bits(), brush.clone()));
        brush
    });
    Some(Value::Object(brush))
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
