//! The Fluent acrylic theme resources load as `AcrylicBrush` (CTRL-03, plan 08-25).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.FluentTheme/Resources/Priority02/AcrylicBrush_themeresources.xaml
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_AcrylicBrush.cs
//!
//! Uno's corpus writes `TintLuminosityOpacity` on the in-app and background acrylic brushes
//! (WinUI's `XamlControlsResources` sets the same values in code), and NavigationView's
//! `NavigationViewDefaultPaneBackground` aliases `AcrylicInAppFillColorDefaultBrush` in the Light
//! and Dark dictionaries. Before plan 08-25 those entries were dropped as unknown types.

use uno_base::Strong;
use uno_element::AcrylicBrush;
use uno_props::{DependencyObject, Theme, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey};
use uno_types::Color;

/// Merges the Fluent dictionary into the application resources (once per thread).
fn install_fluent() {
    let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources)
        .iter()
        .any(|merged| merged.ptr_eq(&dictionary))
    {
        ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
    }
}

/// `Application.Current.Resources[key]` under `theme`, which must be an `AcrylicBrush`.
fn acrylic_resource(key: &str, theme: Theme) -> Strong<DependencyObject> {
    match ResourceDictionary::lookup(
        &Application::resources(),
        &ResourceKey::string(key),
        theme,
        false,
    ) {
        Some(Value::Object(object))
            if uno_meta::metadata_api::type_info(object.type_index())
                .is_some_and(|info| info.name() == "Microsoft.UI.Xaml.Media.AcrylicBrush") =>
        {
            object
        }
        other => panic!("{key} ({theme:?}) should be an AcrylicBrush, got {other:?}"),
    }
}

/// Uno `When_TintLuminosityOpacity_Is_Set_By_ThemeResources`: the Light
/// `AcrylicInAppFillColorDefaultBrush` has TintLuminosityOpacity 0.85, the Dark one 0.96.
#[test]
fn when_tint_luminosity_opacity_is_set_by_theme_resources() {
    install_fluent();
    let light = acrylic_resource("AcrylicInAppFillColorDefaultBrush", Theme::Light);
    let opacity = AcrylicBrush::tint_luminosity_opacity(&light).expect(
        "TintLuminosityOpacity must not be null in Light theme. XamlControlsResources should set it.",
    );
    assert!((opacity - 0.85).abs() <= 0.01, "Light: {opacity}");

    let dark = acrylic_resource("AcrylicInAppFillColorDefaultBrush", Theme::Dark);
    let opacity = AcrylicBrush::tint_luminosity_opacity(&dark).expect(
        "TintLuminosityOpacity must not be null in Dark theme. XamlControlsResources should set it.",
    );
    assert!((opacity - 0.96).abs() <= 0.01, "Dark: {opacity}");
}

/// The acrylic-valued theme keys resolve (plan 08-25 truth 3): NavigationView's pane background
/// in Light and Dark is the in-app acrylic with the corpus's tint values.
#[test]
fn navigation_view_pane_background_is_acrylic() {
    install_fluent();
    let light = acrylic_resource("NavigationViewDefaultPaneBackground", Theme::Light);
    assert_eq!(
        AcrylicBrush::tint_color(&light),
        Color {
            a: 255,
            r: 0xFC,
            g: 0xFC,
            b: 0xFC
        }
    );
    assert_eq!(AcrylicBrush::tint_opacity(&light), 0.0);

    let dark = acrylic_resource("NavigationViewDefaultPaneBackground", Theme::Dark);
    assert_eq!(
        AcrylicBrush::tint_color(&dark),
        Color {
            a: 255,
            r: 0x2C,
            g: 0x2C,
            b: 0x2C
        }
    );
    assert!((AcrylicBrush::tint_opacity(&dark) - 0.15).abs() < 1e-9);
}
