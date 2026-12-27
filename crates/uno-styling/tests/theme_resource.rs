//! Live `ThemeResource` re-resolution, one-shot `StaticResource`, the system-settings provider
//! and the application runtime (RES-02, RES-05, D-02, D-13). All trees are built from code
//! (D-08, D-12); Uno XAML-built rows are translated with citations.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/theming/ThemeResource.cpp
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/Theming.cpp
//!   winui@14364e6c src/dxaml/xcp/components/theming/FrameworkTheming.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceDictionary.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResource.cs

use std::cell::Cell;
use std::sync::Arc;

use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_RESOURCES, PROP_FRAMEWORKELEMENT_TAG, PROP_PANEL_BACKGROUND,
    PROP_SOLIDCOLORBRUSH_COLOR, TYPE_PANEL,
};
use uno_props::diagnostics::{self, DiagnosticKind};
use uno_props::{
    BaseSource, ClassVTable, DependencyObject, SolidColorBrush, StructValue, Theme, Value,
};
use uno_props::events::{add_handler_record, has_handler, remove_handler_record};
use uno_styling::application::{APPLICATION_THEME_DARK, APPLICATION_THEME_LIGHT};
use uno_styling::framework_theming::{
    self, FixedSystemSettings, SystemSettingsProvider, register_theme_root,
};
use uno_styling::{
    Application, DebugSettings, ResourceDictionary, application_resources, set_theme_resource,
    static_resource,
};
use uno_types::Color;

thread_local! {
    static COUNTER: Cell<u32> = const { Cell::new(0) };
}

static PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    ..ClassVTable::EMPTY
};

fn unique_name(prefix: &str) -> String {
    let n = COUNTER.with(|c| {
        let value = c.get();
        c.set(value + 1);
        value
    });
    format!("Uno.Styling.ThemeResourceTests.{prefix}.{n}")
}

/// A code-built Panel-shaped element (Uno's `ThemeResource_Themed_Color_Page` root).
fn new_panel(prefix: &str) -> Strong<DependencyObject> {
    let type_index = register_type(&unique_name(prefix), TypeIndex(TYPE_PANEL)).expect("type");
    DependencyObject::with_type(type_index, &PANEL_VTABLE)
}

fn color_value(color: Color) -> Value {
    Value::Struct(StructValue::Color(color))
}

const LIGHT_BLUE: Color = Color {
    a: 0xFF,
    r: 0xAD,
    g: 0xD8,
    b: 0xE6,
};
const DARK_BLUE: Color = Color {
    a: 0xFF,
    r: 0x00,
    g: 0x00,
    b: 0x8B,
};
const PINK: Color = Color {
    a: 0xFF,
    r: 0xFF,
    g: 0xC0,
    b: 0xCB,
};
const PEACH_PUFF: Color = Color {
    a: 0xFF,
    r: 0xFF,
    g: 0xDA,
    b: 0xB9,
};

fn provider(theme: Theme, high_contrast: bool, palette: Vec<(&'static str, Color)>) -> Arc<dyn SystemSettingsProvider> {
    Arc::new(FixedSystemSettings {
        base_theme: theme,
        high_contrast,
        accent_color: Color {
            a: 0xFF,
            r: 0x00,
            g: 0x78,
            b: 0xD4,
        },
        palette,
    })
}

/// A dictionary whose Light/Dark theme dictionaries map `ThemedBrushColor` and a static key
/// (Uno `ThemeResource_Themed_Color_Page.xaml` resources).
fn themed_dictionary(light: Color, dark: Color) -> Strong<DependencyObject> {
    let dictionary = ResourceDictionary::create();
    let light_dictionary = ResourceDictionary::create();
    let dark_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&light_dictionary, "ThemedBrushColor".into(), color_value(light));
    ResourceDictionary::insert(&dark_dictionary, "ThemedBrushColor".into(), color_value(dark));
    ResourceDictionary::insert(&dictionary, "StaticValue".into(), Value::Str("static".into()));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light_dictionary)
        .expect("Light theme dictionary");
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark_dictionary)
        .expect("Dark theme dictionary");
    dictionary
}

fn attach_resources(element: &Strong<DependencyObject>, dictionary: &Strong<DependencyObject>) {
    element
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES),
            Value::Object(dictionary.clone()),
        )
        .expect("FrameworkElement.Resources accepts a ResourceDictionary");
}

fn attach_brush(element: &Strong<DependencyObject>, brush: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(PROP_PANEL_BACKGROUND), Value::Object(brush.clone()))
        .expect("Background accepts a Brush");
}

fn brush_color(brush: &DependencyObject) -> Color {
    match brush.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)) {
        Value::Struct(StructValue::Color(color)) => color,
        other => panic!("brush Color is not a Color: {other:?}"),
    }
}

/// Builds the sample tree: a page (Panel) whose Background is a SolidColorBrush whose Color is
/// a live ThemeResource, and whose Tag is a StaticResource value. The brush is parented to the
/// page so the lookup walks the page's Resources (a brush has no visual parent in the tree).
fn sample_tree(light: Color, dark: Color) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let page = new_panel("Page");
    let dictionary = themed_dictionary(light, dark);
    attach_resources(&page, &dictionary);
    let brush = SolidColorBrush::create();
    brush.set_parent(Some(&page));
    attach_brush(&page, &brush);
    assert!(set_theme_resource(
        &brush,
        PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
        "ThemedBrushColor",
        BaseSource::Local,
    ));
    let static_value = static_resource(&page, "StaticValue").expect("static resource resolves");
    page.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), static_value)
        .expect("Tag accepts the static value");
    register_theme_root(&page);
    (page, brush)
}

// --- tracer ------------------------------------------------------------------------------

#[test]
fn brush_recolors_when_provider_theme_flips() {
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    let (_page, brush) = sample_tree(LIGHT_BLUE, DARK_BLUE);

    // The first walk establishes the light theme on the tree.
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&brush), LIGHT_BLUE);

    framework_theming::install_system_settings(provider(Theme::Dark, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(
        brush_color(&brush),
        DARK_BLUE,
        "the F-4 theme walk reaches the property-held brush and re-resolves its ThemeResource"
    );

    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&brush), LIGHT_BLUE, "flipping back restores the light value");
}

#[test]
fn static_resource_unchanged_when_provider_theme_flips() {
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    let (page, _brush) = sample_tree(LIGHT_BLUE, DARK_BLUE);
    framework_theming::notify_system_settings_changed();
    assert_eq!(
        page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        Value::Str("static".into())
    );

    framework_theming::install_system_settings(provider(Theme::Dark, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(
        page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        Value::Str("static".into()),
        "a StaticResource value carries no live reference and is never re-resolved"
    );
}

// --- ported Given_ThemeResource rows -----------------------------------------------------

/// Uno `Given_ThemeResource.When_Themed_Color_Theme_Changed` (translated: page resources
/// replaced by the code-built page dictionary, D-12).
#[test]
fn when_themed_color_theme_changed() {
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    let (_page, brush) = sample_tree(LIGHT_BLUE, DARK_BLUE);
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&brush), LIGHT_BLUE);
    framework_theming::install_system_settings(provider(Theme::Dark, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&brush), DARK_BLUE);
}

/// Uno `Given_ThemeResource.When_Theme_Changed_LocalValue`: a local value set after the theme
/// resource detaches the reference and survives a theme flip (F-1).
#[test]
fn when_theme_changed_local_value() {
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    let (page, brush) = sample_tree(LIGHT_BLUE, DARK_BLUE);
    framework_theming::notify_system_settings_changed();

    // Local assignment stops the theme reference.
    let pink = SolidColorBrush::create();
    pink.set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), color_value(PINK))
        .unwrap();
    attach_brush(&page, &pink);
    assert_eq!(brush_color(&pink), PINK);

    framework_theming::install_system_settings(provider(Theme::Dark, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&pink), PINK, "a local value is not a live ThemeResource");
    let _ = brush;
}

/// Uno `Given_ThemeResource.When_Element_Theme_Changed`: an element-level `RequestedTheme`
/// flip walks the subtree through Light, Dark and back to Default.
#[test]
fn when_element_theme_changed() {
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    let (page, brush) = sample_tree(LIGHT_BLUE, DARK_BLUE);
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&brush), LIGHT_BLUE);

    let requested = PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_REQUESTEDTHEME);
    page.set_value(requested, Value::Enum(2)).unwrap(); // ElementTheme.Dark
    assert_eq!(brush_color(&brush), DARK_BLUE);
    page.set_value(requested, Value::Enum(1)).unwrap(); // ElementTheme.Light
    assert_eq!(brush_color(&brush), LIGHT_BLUE);
    page.set_value(requested, Value::Enum(2)).unwrap();
    assert_eq!(brush_color(&brush), DARK_BLUE);
    page.set_value(requested, Value::Enum(0)).unwrap(); // ElementTheme.Default
    assert_eq!(brush_color(&brush), LIGHT_BLUE);
}

/// Uno `Given_ThemeResource.When_Theme_Changed_Static`: a StaticResource value does not change
/// when the theme flips.
#[test]
fn when_theme_changed_static() {
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    let (page, _brush) = sample_tree(LIGHT_BLUE, DARK_BLUE);
    framework_theming::notify_system_settings_changed();
    let light = page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG));
    framework_theming::install_system_settings(provider(Theme::Dark, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)), light);
}

/// Uno `Given_ThemeResource.When_Theme_Bound_Overwritten_By_Local`: the reference tracks the
/// theme until a local value overwrites it, then stays local.
#[test]
fn when_theme_bound_overwritten_by_local() {
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    let (page, brush) = sample_tree(LIGHT_BLUE, DARK_BLUE);
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&brush), LIGHT_BLUE);

    framework_theming::install_system_settings(provider(Theme::Dark, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&brush), DARK_BLUE);

    brush
        .set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), color_value(PEACH_PUFF))
        .expect("local overwrite");
    assert!(!brush.has_expression(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)));

    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&brush), PEACH_PUFF);
    framework_theming::install_system_settings(provider(Theme::Dark, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&brush), PEACH_PUFF);
    let _ = page;
}

/// Uno `Given_ThemeResource.When_Theme_Changed_ApplicationPageBackground` (translated: the
/// page is a code-built Panel, the app flip is a provider change).
#[test]
fn when_theme_changed_application_page_background() {
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    let (_page, brush) = sample_tree(LIGHT_BLUE, DARK_BLUE);
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&brush), LIGHT_BLUE);
    framework_theming::install_system_settings(provider(Theme::Dark, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&brush), DARK_BLUE);
}

// --- provider lookup side (D-02) ---------------------------------------------------------

#[test]
fn high_contrast_selects_high_contrast_theme_dictionary() {
    framework_theming::install_system_settings(provider(Theme::Light, true, Vec::new()));
    let page = new_panel("HcPage");
    let dictionary = themed_dictionary(LIGHT_BLUE, DARK_BLUE);
    let hc = ResourceDictionary::create();
    ResourceDictionary::insert(&hc, "ThemedBrushColor".into(), color_value(PEACH_PUFF));
    ResourceDictionary::add_theme_dictionary(&dictionary, "HighContrast", hc).unwrap();
    attach_resources(&page, &dictionary);

    let brush = SolidColorBrush::create();
    brush.set_parent(Some(&page));
    assert!(set_theme_resource(
        &brush,
        PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
        "ThemedBrushColor",
        BaseSource::Local,
    ));
    assert_eq!(brush_color(&brush), PEACH_PUFF);
}

#[test]
fn system_accent_and_highlight_keys_resolve_from_provider() {
    let accent = Color {
        a: 0xFF,
        r: 0x12,
        g: 0x34,
        b: 0x56,
    };
    let highlight = Color {
        a: 0xFF,
        r: 0xAA,
        g: 0xBB,
        b: 0xCC,
    };
    framework_theming::install_system_settings(Arc::new(FixedSystemSettings {
        base_theme: Theme::Light,
        high_contrast: false,
        accent_color: accent,
        palette: vec![("SystemColorHighlightColor", highlight)],
    }));
    let page = new_panel("SystemKeys");
    assert_eq!(static_resource(&page, "SystemAccentColor"), Some(color_value(accent)));
    assert_eq!(
        static_resource(&page, "SystemColorControlAccentColor"),
        Some(color_value(accent))
    );
    assert_eq!(
        static_resource(&page, "SystemColorHighlightColor"),
        Some(color_value(highlight))
    );
    // The brush form is built from the same color.
    let brush = static_resource(&page, "SystemColorHighlightBrush").expect("brush key");
    match brush {
        Value::Object(brush) => assert_eq!(brush_color(&brush), highlight),
        other => panic!("expected a brush, got {other:?}"),
    }
    // Variant accent keys are derived from the provider accent.
    assert!(static_resource(&page, "SystemAccentColorDark1").is_some());
    assert!(static_resource(&page, "SystemListAccentHighColor").is_some());
}

// --- strict diagnostics (D-06) -----------------------------------------------------------

#[test]
fn strict_mode_records_theme_resource_unresolved() {
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    diagnostics::set_strict(true);
    let _ = diagnostics::take_records();
    let page = new_panel("StrictPage");
    let brush = SolidColorBrush::create();
    brush.set_parent(Some(&page));

    assert!(!set_theme_resource(
        &brush,
        PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
        "MissingKey",
        BaseSource::Local,
    ));
    assert!(static_resource(&page, "MissingKey").is_none());

    let records = diagnostics::take_records();
    diagnostics::set_strict(false);
    assert_eq!(records.len(), 2);
    assert!(
        records
            .iter()
            .all(|record| record.kind == DiagnosticKind::ThemeResourceUnresolved)
    );
    assert_eq!(records[0].key_or_path, "MissingKey");
}


// --- application runtime (D-01a, D-13) ---------------------------------------------------

fn app_themed_dictionary(light: Color, dark: Color) -> Strong<DependencyObject> {
    let dictionary = ResourceDictionary::create();
    let light_dictionary = ResourceDictionary::create();
    let dark_dictionary = ResourceDictionary::create();
    ResourceDictionary::insert(&light_dictionary, "ThemedBrushColor".into(), color_value(light));
    ResourceDictionary::insert(&dark_dictionary, "ThemedBrushColor".into(), color_value(dark));
    ResourceDictionary::insert(&dictionary, "AppKey".into(), Value::Str("app-value".into()));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light_dictionary)
        .expect("Light theme dictionary");
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark_dictionary)
        .expect("Dark theme dictionary");
    dictionary
}

/// Uno `Application.RequestedTheme` set/get and `Resources`; D-13 allows a runtime set, which
/// drives the theme walk over registered roots (the app-level flip of success criterion 2).
#[test]
fn application_requested_theme_runtime_set() {
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    assert_eq!(Application::requested_theme(), APPLICATION_THEME_LIGHT);
    assert!(application_resources().is_none(), "no application yet");

    let resources = Application::resources();
    assert!(ResourceDictionary::is_resource_dictionary(&resources));
    assert!(
        application_resources().is_some_and(|seam| seam.ptr_eq(&resources)),
        "Application.Resources is the resolver's application-level seam"
    );

    // The application dictionary resolves as the lookup fallback for a brush with no parent.
    let app_dictionary = app_themed_dictionary(LIGHT_BLUE, DARK_BLUE);
    Application::set_resources(&app_dictionary).expect("set Application.Resources");

    let page = new_panel("AppPage");
    let brush = SolidColorBrush::create();
    attach_brush(&page, &brush);
    assert!(set_theme_resource(
        &brush,
        PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
        "ThemedBrushColor",
        BaseSource::Local,
    ));
    assert_eq!(brush_color(&brush), LIGHT_BLUE);
    assert_eq!(
        static_resource(&page, "AppKey"),
        Some(Value::Str("app-value".into()))
    );
    register_theme_root(&page);

    // D-13: setting RequestedTheme at runtime is allowed and walks the tree.
    Application::set_requested_theme(APPLICATION_THEME_DARK).expect("runtime RequestedTheme set");
    assert_eq!(Application::requested_theme(), APPLICATION_THEME_DARK);
    assert_eq!(brush_color(&brush), DARK_BLUE);

    // While RequestedTheme is set, a provider change does not override it.
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(brush_color(&brush), DARK_BLUE);

    // Clearing falls back to the provider's base theme.
    Application::current()
        .clear_value(PropertyIndex(uno_meta::tables::PROP_APPLICATION_REQUESTEDTHEME))
        .unwrap();
    assert_eq!(brush_color(&brush), LIGHT_BLUE);
    Application::set_requested_theme(APPLICATION_THEME_LIGHT).unwrap();
    assert_eq!(brush_color(&brush), LIGHT_BLUE);
}

extern "C" fn on_binding_failed(
    _ctx: *mut std::ffi::c_void,
    _sender: &DependencyObject,
    _args: &mut uno_props::RoutedEventArgs,
) {
}

/// WinUI `DebugSettings_Partial.cpp`: `IsBindingTracingEnabled` defaults to true; the
/// `BindingFailed` event is usable through the per-object event-list slot (D-04a).
#[test]
fn debug_settings_binding_tracing_default_true() {
    let settings = Application::debug_settings();
    assert!(DebugSettings::is_binding_tracing_enabled(&settings));
    DebugSettings::set_is_binding_tracing_enabled(&settings, false).unwrap();
    assert!(!DebugSettings::is_binding_tracing_enabled(&settings));
    DebugSettings::set_is_binding_tracing_enabled(&settings, true).unwrap();
    assert!(DebugSettings::is_binding_tracing_enabled(&settings));

    let token = add_handler_record(
        &settings,
        DebugSettings::BINDING_FAILED,
        on_binding_failed,
        std::ptr::null_mut(),
        None,
        false,
    );
    assert!(has_handler(&settings, DebugSettings::BINDING_FAILED));
    assert!(!has_handler(&settings, DebugSettings::XAML_RESOURCE_REFERENCE_FAILED));
    remove_handler_record(&settings, token);
    assert!(!has_handler(&settings, DebugSettings::BINDING_FAILED));
}

/// 08-36 (A11Y-02): an implicit style's `{ThemeResource}` setter (Style level) over the built-in
/// style's setter for the same property (BuiltInStyle level, the Fluent `RadioButtonForeground`
/// pair) are both live: a theme flip re-resolves the effective Style-level value, not only the
/// reference written last, and unapplying one level keeps the other level's reference.
#[test]
fn style_and_built_in_style_theme_resources_both_reresolve() {
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    let page = new_panel("Page");
    let dictionary = ResourceDictionary::create();
    for (name, implicit, built_in) in [("Light", LIGHT_BLUE, PINK), ("Dark", DARK_BLUE, PEACH_PUFF)] {
        let theme_dictionary = ResourceDictionary::create();
        ResourceDictionary::insert(&theme_dictionary, "ImplicitTag".into(), color_value(implicit));
        ResourceDictionary::insert(&theme_dictionary, "BuiltInTag".into(), color_value(built_in));
        ResourceDictionary::add_theme_dictionary(&dictionary, name, theme_dictionary).unwrap();
    }
    attach_resources(&page, &dictionary);
    register_theme_root(&page);
    framework_theming::notify_system_settings_changed();
    let tag = PropertyIndex(PROP_FRAMEWORKELEMENT_TAG);
    // The implicit style applies first, the built-in style's reference is written last.
    assert!(set_theme_resource(&page, tag, "ImplicitTag", BaseSource::Style));
    assert!(set_theme_resource(&page, tag, "BuiltInTag", BaseSource::BuiltInStyle));
    assert_eq!(page.get_value(tag), color_value(LIGHT_BLUE), "Style wins over BuiltInStyle");

    framework_theming::install_system_settings(provider(Theme::Dark, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(page.get_value(tag), color_value(DARK_BLUE), "the Style-level value re-resolves");

    // Unapplying the implicit style leaves the built-in style's live reference.
    page.clear_value_with_source(tag, BaseSource::Style).unwrap();
    assert!(uno_styling::clear_theme_resource_at(&page, tag, BaseSource::Style));
    assert_eq!(page.get_value(tag), color_value(PEACH_PUFF));
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    framework_theming::notify_system_settings_changed();
    assert_eq!(page.get_value(tag), color_value(PINK), "the BuiltInStyle reference is still live");
}

// --- string resources (plan 11-18) ---------------------------------------------------------

/// The Dark string does not convert: the property shows its next base value and the reference
/// stays, so that a later theme can set it again.
#[test]
fn a_string_that_does_not_convert_leaves_the_next_base_value() {
    uno_styling::install_string_converter(|_, text| match text {
        "pink" => Ok(color_value(PINK)),
        _ => Err(format!("'{text}' is no colour")),
    });
    framework_theming::install_system_settings(provider(Theme::Light, false, Vec::new()));
    let page = new_panel("StringPage");
    let dictionary = ResourceDictionary::create();
    for (theme, text) in [("Light", "pink"), ("Dark", "nothing")] {
        let themed = ResourceDictionary::create();
        ResourceDictionary::insert(&themed, "Colour".into(), Value::Str(text.into()));
        ResourceDictionary::add_theme_dictionary(&dictionary, theme, themed).unwrap();
    }
    attach_resources(&page, &dictionary);
    let brush = SolidColorBrush::create();
    attach_brush(&page, &brush);
    brush.set_parent(Some(&page));
    register_theme_root(&page);
    let color = PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR);
    brush.set_value_with_source(color, color_value(LIGHT_BLUE), BaseSource::Style).unwrap();
    assert!(set_theme_resource(&brush, color, "Colour", BaseSource::Local));
    assert_eq!(brush_color(&brush), PINK);

    let flip = |theme| {
        framework_theming::install_system_settings(provider(theme, false, Vec::new()));
        framework_theming::notify_system_settings_changed();
    };
    diagnostics::set_strict(true);
    diagnostics::take_records();
    flip(Theme::Dark);
    let records = diagnostics::take_records();
    diagnostics::set_strict(false);
    assert_eq!(brush_color(&brush), LIGHT_BLUE, "the Style value");
    assert!(records.iter().any(|record| record.key_or_path == "Colour" && record.reason == "'nothing' is no colour"), "{records:?}");
    flip(Theme::Light);
    assert_eq!(brush_color(&brush), PINK, "the reference is still there");
}
