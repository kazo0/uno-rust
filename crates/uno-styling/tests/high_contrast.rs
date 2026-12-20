//! High contrast and system colors (A11Y-02): the built-in system-color table, the provider
//! override, and the in-place HighContrast theme-dictionary update with lazy restore. Ported Uno
//! `Given_ResourceDictionary` a11y-system-resources rows plus the runtime provider flip.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/theming/FrameworkTheming.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceResolver.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs

use std::cell::Cell;
use std::sync::Arc;

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR;
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Theme, Value};
use uno_styling::framework_theming::{ColorAndBrushResourceInfo, built_in_system_resource};
use uno_styling::resource_resolver::update_system_color_and_brush_resources;
use uno_styling::{
    Application, FixedSystemSettings, LazyContext, ResourceDictionary, ResourceKey,
    clear_system_settings, install_system_settings, notify_system_settings_changed,
};
use uno_types::Color;

const RED: Color = Color { a: 0xFF, r: 0xFF, g: 0, b: 0 };
const WHITE: Color = Color { a: 0xFF, r: 0xFF, g: 0xFF, b: 0xFF };
const BLACK: Color = Color { a: 0xFF, r: 0, g: 0, b: 0 };
const SYSTEM: Color = Color { a: 0xFF, r: 1, g: 2, b: 3 };

fn color_value(color: Color) -> Value {
    Value::Struct(StructValue::Color(color))
}

fn as_color(value: Option<Value>) -> Option<Color> {
    match value? {
        Value::Struct(StructValue::Color(color)) => Some(color),
        _ => None,
    }
}

fn solid(color: Color) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), color_value(color))
        .expect("SolidColorBrush.Color");
    brush
}

fn own(dictionary: &Strong<DependencyObject>, key: &str) -> Option<Value> {
    ResourceDictionary::lookup_own(dictionary, &ResourceKey::string(key))
}

fn info(color_key: &'static str, brush_key: Option<&'static str>, rgb_value: u32) -> ColorAndBrushResourceInfo {
    ColorAndBrushResourceInfo {
        color_key,
        brush_key,
        rgb_value,
        override_alpha: true,
    }
}

fn with_high_contrast(high_contrast: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let root = ResourceDictionary::create();
    ResourceDictionary::add_theme_dictionary(&root, "HighContrast", high_contrast.clone())
        .expect("HighContrast");
    root
}

thread_local! {
    static MATERIALIZATIONS: Cell<u32> = const { Cell::new(0) };
}

fn lazy_high_contrast(_: &LazyContext) -> Value {
    MATERIALIZATIONS.with(|count| count.set(count.get() + 1));
    let dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&dictionary, "SystemColorWindowColor".into(), color_value(RED));
    Value::Object(dictionary)
}

/// Uno `Given_ResourceDictionary.When_Accessing_System_Resource`: a bare dictionary resolves
/// `SystemAltHighColor` from the system resources (White under the default Light theme).
#[test]
fn when_accessing_system_resource() {
    let rd = ResourceDictionary::create();
    let key = ResourceKey::string("SystemAltHighColor");
    assert!(ResourceDictionary::lookup_with_system(&rd, &key, Theme::Light, false).is_some());
    assert_eq!(
        as_color(ResourceDictionary::lookup_with_system(&rd, &key, Theme::Light, false)),
        Some(WHITE)
    );
    // Not an own entry: the plain dictionary lookup still misses.
    assert!(!ResourceDictionary::contains_key(&rd, &key, Theme::Light, false));
}

/// Uno `Given_ResourceDictionary.When_HighContrast_System_Resources_Are_Updated_In_Place`.
#[test]
fn when_high_contrast_system_resources_are_updated_in_place() {
    const COLOR_KEY: &str = "SystemColorWindowColor";
    const BRUSH_KEY: &str = "SystemColorWindowColorBrush";
    let brush = solid(RED);
    let high_contrast = ResourceDictionary::create();
    ResourceDictionary::insert(&high_contrast, COLOR_KEY.into(), color_value(RED));
    ResourceDictionary::insert(&high_contrast, BRUSH_KEY.into(), Value::Object(brush.clone()));
    let root = with_high_contrast(&high_contrast);
    let resources = [info(COLOR_KEY, Some(BRUSH_KEY), 0x0001_0203)];

    update_system_color_and_brush_resources(&root, &resources, false);

    assert_eq!(as_color(own(&high_contrast, COLOR_KEY)), Some(SYSTEM));
    let Some(Value::Object(current)) = own(&high_contrast, BRUSH_KEY) else {
        panic!("brush entry");
    };
    assert!(current.ptr_eq(&brush), "the brush is updated in place, not replaced");
    assert_eq!(SolidColorBrush::color(&brush), Some(SYSTEM));

    update_system_color_and_brush_resources(&root, &resources, true);

    assert_eq!(as_color(own(&high_contrast, COLOR_KEY)), Some(RED));
    let Some(Value::Object(current)) = own(&high_contrast, BRUSH_KEY) else {
        panic!("brush entry");
    };
    assert!(current.ptr_eq(&brush));
    assert_eq!(SolidColorBrush::color(&brush), Some(RED));
}

/// Uno `Given_ResourceDictionary.When_HighContrast_System_Resources_Are_Missing_They_Are_Not_Added`.
#[test]
fn when_high_contrast_system_resources_are_missing_they_are_not_added() {
    const COLOR_KEY: &str = "SystemColorWindowColor";
    const BRUSH_KEY: &str = "SystemColorWindowBrush";
    let high_contrast = ResourceDictionary::create();
    let root = with_high_contrast(&high_contrast);

    update_system_color_and_brush_resources(&root, &[info(COLOR_KEY, Some(BRUSH_KEY), 0xFF01_0203)], false);

    for key in [COLOR_KEY, BRUSH_KEY] {
        assert!(
            !ResourceDictionary::contains_key(&high_contrast, &key.into(), Theme::Light, true),
            "{key} must not be added"
        );
    }
}

/// Uno `Given_ResourceDictionary.When_HighContrast_System_Resources_Are_In_Merged_Dictionary_They_Are_Updated`.
#[test]
fn when_high_contrast_system_resources_are_in_merged_dictionary_they_are_updated() {
    const COLOR_KEY: &str = "SystemColorWindowColor";
    let nested = ResourceDictionary::create();
    ResourceDictionary::insert(&nested, COLOR_KEY.into(), color_value(RED));
    let high_contrast = ResourceDictionary::create();
    ResourceDictionary::merge(&high_contrast, &nested).expect("merge");
    let root = with_high_contrast(&high_contrast);

    update_system_color_and_brush_resources(&root, &[info(COLOR_KEY, None, 0xFF01_0203)], false);

    assert_eq!(as_color(own(&nested, COLOR_KEY)), Some(SYSTEM));
}

/// Uno `Given_ResourceDictionary.When_HighContrast_Restore_Without_Override_Theme_Dictionaries_Stay_Lazy`.
#[test]
fn when_high_contrast_restore_without_override_theme_dictionaries_stay_lazy() {
    const COLOR_KEY: &str = "SystemColorWindowColor";
    let resources = [info(COLOR_KEY, None, 0xFF01_0203)];
    MATERIALIZATIONS.with(|count| count.set(0));
    let root = ResourceDictionary::create();
    assert!(ResourceDictionary::add_theme_dictionary_lazy(&root, "HighContrast", lazy_high_contrast));

    update_system_color_and_brush_resources(&root, &resources, true);

    assert_eq!(MATERIALIZATIONS.with(Cell::get), 0);

    let overridden = ResourceDictionary::create();
    ResourceDictionary::insert(&overridden, COLOR_KEY.into(), color_value(RED));
    let overridden_root = with_high_contrast(&overridden);
    update_system_color_and_brush_resources(&overridden_root, &resources, false);

    update_system_color_and_brush_resources(&root, &resources, true);

    assert_eq!(MATERIALIZATIONS.with(Cell::get), 1);
}

/// Uno `Given_ResourceDictionary.When_HighContrast_Overrides_Restored_Theme_Dictionaries_Stay_Lazy`.
#[test]
fn when_high_contrast_overrides_restored_theme_dictionaries_stay_lazy() {
    const COLOR_KEY: &str = "SystemColorWindowColor";
    let resources = [info(COLOR_KEY, None, 0xFF01_0203)];
    let overridden = ResourceDictionary::create();
    ResourceDictionary::insert(&overridden, COLOR_KEY.into(), color_value(RED));
    let overridden_root = with_high_contrast(&overridden);
    update_system_color_and_brush_resources(&overridden_root, &resources, false);
    update_system_color_and_brush_resources(&overridden_root, &resources, true);

    MATERIALIZATIONS.with(|count| count.set(0));
    let root = ResourceDictionary::create();
    assert!(ResourceDictionary::add_theme_dictionary_lazy(&root, "HighContrast", lazy_high_contrast));

    update_system_color_and_brush_resources(&root, &resources, true);

    assert_eq!(MATERIALIZATIONS.with(Cell::get), 0);
}

/// The built-in table answers per theme (generic.xaml Default/HighContrast/Light), a
/// provider's palette entry wins, and an empty palette leaves the built-in defaults.
#[test]
fn built_in_system_colors_follow_theme_and_yield_to_the_provider() {
    clear_system_settings();
    let base_high = |theme, high_contrast| {
        as_color(built_in_system_resource("SystemBaseHighColor", theme, high_contrast))
    };
    assert_eq!(base_high(Theme::Light, false), Some(BLACK));
    assert_eq!(base_high(Theme::None, false), Some(BLACK), "None resolves as Light");
    assert_eq!(base_high(Theme::Dark, false), Some(WHITE));
    assert_eq!(base_high(Theme::Light, true), Some(WHITE), "HighContrast column");
    assert_eq!(
        as_color(built_in_system_resource("SystemChromeMediumColor", Theme::Dark, true)),
        Some(Color { a: 0xFF, r: 0x39, g: 0x39, b: 0x39 })
    );
    assert!(built_in_system_resource("NotASystemColor", Theme::Light, false).is_none());

    // Empty provider palette: built-in defaults stay.
    install_system_settings(Arc::new(FixedSystemSettings::light()));
    assert_eq!(base_high(Theme::Light, false), Some(BLACK));

    let mut settings = FixedSystemSettings::light();
    settings.palette.push(("SystemBaseHighColor", RED));
    install_system_settings(Arc::new(settings));
    assert_eq!(base_high(Theme::Light, false), Some(RED), "the provider overrides the table");
    clear_system_settings();
}

/// The runtime flip: turning high contrast on through the provider and notifying rewrites the
/// app's HighContrast entries in place; turning it off restores them.
#[test]
fn provider_high_contrast_flip_updates_application_resources_in_place() {
    let app_resources = Application::resources();
    let high_contrast = ResourceDictionary::create();
    ResourceDictionary::insert(&high_contrast, "SystemColorWindowColor".into(), color_value(RED));
    let brush = solid(RED);
    ResourceDictionary::insert(&high_contrast, "SystemColorWindowBrush".into(), Value::Object(brush.clone()));
    ResourceDictionary::add_theme_dictionary(&app_resources, "HighContrast", high_contrast.clone())
        .expect("HighContrast");

    let palette_color = Color { a: 0xFF, r: 0x10, g: 0x20, b: 0x30 };
    let mut settings = FixedSystemSettings::light();
    settings.high_contrast = true;
    settings.palette.push(("SystemColorWindowColor", palette_color));
    install_system_settings(Arc::new(settings));
    notify_system_settings_changed();

    assert_eq!(as_color(own(&high_contrast, "SystemColorWindowColor")), Some(palette_color));
    assert_eq!(SolidColorBrush::color(&brush), Some(palette_color));

    install_system_settings(Arc::new(FixedSystemSettings::light()));
    notify_system_settings_changed();

    assert_eq!(as_color(own(&high_contrast, "SystemColorWindowColor")), Some(RED));
    assert_eq!(SolidColorBrush::color(&brush), Some(RED));
    clear_system_settings();
}

static PANEL_VTABLE: uno_props::ClassVTable = uno_props::ClassVTable {
    type_index: uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_PANEL),
    ..uno_props::ClassVTable::EMPTY
};

/// deferred-items 08-19 (G4): the Fluent `NavigationViewDefaultPaneBackground` is a
/// SolidColorBrush in the HighContrast dictionary and an `AcrylicBrush` in Light/Dark, which this
/// port does not have (REND-04), so the Light/Dark lookup misses. After HighContrast -> Light the
/// pane must not keep the HighContrast brush: the theme walk's miss clears the value the
/// reference wrote (`CThemeResource::RefreshValue` finds nothing, ThemeResource.cpp:96-118) and
/// the pane background falls back to its default; HighContrast again resolves it again.
#[test]
fn navigation_view_pane_background_leaves_high_contrast_value() {
    let pane_background = PropertyIndex(uno_meta::tables::PROP_PANEL_BACKGROUND);
    let app_resources = Application::resources();
    let high_contrast = ResourceDictionary::create();
    let high_contrast_brush = solid(SYSTEM);
    ResourceDictionary::insert(
        &high_contrast,
        "NavigationViewDefaultPaneBackground".into(),
        Value::Object(high_contrast_brush.clone()),
    );
    ResourceDictionary::add_theme_dictionary(&app_resources, "HighContrast", high_contrast)
        .expect("HighContrast");
    for name in ["Light", "Dark"] {
        ResourceDictionary::add_theme_dictionary(&app_resources, name, ResourceDictionary::create())
            .expect(name);
    }
    let type_index = uno_meta::dynamic_metadata::register_type(
        "Uno.Styling.HighContrastTests.PaneRoot",
        uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_PANEL),
    )
    .expect("type");
    let pane_root = DependencyObject::with_type(type_index, &PANEL_VTABLE);

    let mut settings = FixedSystemSettings::dark();
    settings.high_contrast = true;
    install_system_settings(Arc::new(settings.clone()));
    uno_styling::framework_theming::register_theme_root(&pane_root);
    notify_system_settings_changed();
    assert!(uno_styling::set_theme_resource(
        &pane_root,
        pane_background,
        "NavigationViewDefaultPaneBackground",
        uno_props::BaseSource::Style,
    ));
    let is_high_contrast_brush =
        |value: Value| matches!(value, Value::Object(brush) if brush.ptr_eq(&high_contrast_brush));
    assert!(is_high_contrast_brush(pane_root.get_value(pane_background)));

    for base in [FixedSystemSettings::light(), FixedSystemSettings::dark()] {
        install_system_settings(Arc::new(base));
        notify_system_settings_changed();
        assert!(
            !is_high_contrast_brush(pane_root.get_value(pane_background)),
            "the HighContrast pane background does not stick after leaving HighContrast"
        );
        assert_eq!(pane_root.get_value(pane_background), Value::Null, "falls back to the default");
    }

    install_system_settings(Arc::new(settings));
    notify_system_settings_changed();
    assert!(is_high_contrast_brush(pane_root.get_value(pane_background)), "HighContrast resolves again");
    clear_system_settings();
}
