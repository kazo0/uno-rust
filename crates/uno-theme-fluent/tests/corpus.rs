//! The embedded Fluent corpus: table shape, package-provider resolution and the registered
//! generic dictionary (RES-06).

use std::ffi::c_void;
use std::rc::Rc;

use uno_dispatch::DispatcherQueue;
use uno_element::{
    AnimatedIcon, ContentRoot, Control, Grid, IconElement, Panel, UIElementCollection, update_layout,
};
use uno_host::HostCallbacks;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_STYLE, TYPE_ANIMATEDICON, TYPE_FONTICON, TYPE_SYMBOLICON,
};
use uno_props::{Theme, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey};
use uno_types::SizeF;

/// Vendored Uno files at `2644c82a6f` (`git ls-tree` count of `src/Uno.UI.FluentTheme/**/*.xaml`).
const UNO_FILES: usize = 114;

fn uno_entries() -> Vec<&'static (&'static str, &'static str)> {
    uno_theme_fluent::corpus_table()
        .iter()
        .filter(|(path, _)| path.starts_with("Uno.UI.FluentTheme/"))
        .collect()
}

#[test]
fn tracer_themeresources_resolves_through_the_package_provider_and_registers() {
    let dictionary = uno_theme_fluent::install().expect("themeresources.xaml loads");

    // 114 vendored Uno files + the generated merged dictionary + Material's AppBarButton.xaml.
    assert_eq!(uno_entries().len(), UNO_FILES);
    assert_eq!(uno_theme_fluent::corpus_table().len(), UNO_FILES + 2);
    assert!(uno_theme_fluent::corpus_table().iter().any(|(p, _)| *p == "Microsoft.UI.Xaml/Themes/themeresources.xaml"));

    let path = uno_imaging::ms_appx::resolve(uno_theme_fluent::THEME_RESOURCES_URI).expect("valid URI");
    let text = uno_imaging::package_provider::lookup(&path).expect("served by the package provider");
    assert!(text.len() > 1024 * 1024, "the merged dictionary is the whole corpus ({} bytes)", text.len());
    assert!(text.starts_with("<ResourceDictionary"));

    for key in ["DefaultButtonStyle", "DefaultTextForegroundThemeBrush", "ButtonBackground"] {
        assert!(
            ResourceDictionary::lookup(&dictionary, &ResourceKey::string(key), Theme::Light, false).is_some(),
            "{key} is in the merged dictionary"
        );
    }
    let button = uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_BUTTON);
    assert!(
        uno_styling::get_built_in_style_for_key(&ResourceKey::type_key(button), Theme::Light, false).is_some(),
        "the Fluent Button style is the registered built-in style"
    );
    // Installing twice returns the cached dictionary.
    assert!(uno_theme_fluent::install().expect("cached").ptr_eq(&dictionary));
}

#[test]
fn per_control_files_resolve_through_the_package_provider() {
    uno_theme_fluent::install().expect("installs");
    let path = uno_imaging::ms_appx::resolve(
        "ms-appx:///Uno.UI.FluentTheme/Resources/PriorityDefault/Button_themeresources.xaml",
    )
    .expect("valid URI");
    let text = uno_imaging::package_provider::lookup(&path).expect("served");
    assert!(text.contains("DefaultButtonStyle"));
}

#[test]
fn the_merge_folds_theme_dictionaries_and_drops_shadowed_top_level_entries() {
    let merged = uno_theme_fluent::lookup("Microsoft.UI.Xaml/Themes/themeresources.xaml").expect("embedded");
    // Deprecated_themeresources.xaml defines a top-level ExpanderHeaderBackground, which
    // Expander_themeresources.xaml redefines per theme: the merge keeps only the theme entries.
    let (themes, top_level) = merged.split_once("\n  </ResourceDictionary.ThemeDictionaries>").expect("merged root");
    assert_eq!(themes.matches("x:Key=\"ExpanderHeaderBackground\"").count(), 3, "Default, Light, HighContrast");
    assert!(!top_level.contains("x:Key=\"ExpanderHeaderBackground\""));
}

#[test]
fn every_vendored_file_parses_under_the_default_profile() {
    let entries = uno_entries();
    assert_eq!(entries.len(), UNO_FILES);
    for (path, text) in entries {
        assert!(text.len() < 1024 * 1024, "{path} fits the untrusted cap");
        if let Err(error) = uno_xaml::parse_with_options(text, path, &uno_xaml::ParseOptions::untrusted()) {
            panic!("{path}: {error}");
        }
    }
}

/// Element names in the parsed node stream (conditional elements keep their prefix).
fn element_names(path: &str) -> Vec<String> {
    let text = uno_theme_fluent::lookup(path).expect("embedded");
    let doc = uno_xaml::parse_with_options(text, path, &uno_xaml::ParseOptions::untrusted()).expect("parses");
    doc.nodes
        .iter()
        .filter_map(|node| match node {
            uno_xaml::XamlNode::StartObject { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn conditional_namespace_files_keep_the_expected_branch() {
    // UniversalApiContract 7 is present on the Skia desktop profile (06-03: level 14), so the
    // `contract7Present:` branch is kept and `contract7NotPresent:` is skipped.
    for path in [
        "Uno.UI.FluentTheme/Resources/PriorityDefault/CommandBar_themeresources.xaml",
        "Uno.UI.FluentTheme/Resources/PriorityDefault/CalendarView_themeresources.xaml",
    ] {
        let names = element_names(path);
        assert!(names.iter().any(|n| n.starts_with("contract7Present:")), "{path} keeps contract7Present");
        assert!(!names.iter().any(|n| n.starts_with("contract7NotPresent:")), "{path} skips contract7NotPresent");
    }
    // `IsTypePresent(Microsoft.UI.Xaml.Media.RevealBrush)` follows the API model, which has no
    // RevealBrush (REND-04 is v2): the `revealBrushPresent:` setters are skipped.
    assert!(uno_meta::metadata_api::type_by_name("Microsoft.UI.Xaml.Media.RevealBrush").is_none());
    for path in [
        "Uno.UI.FluentTheme/Resources/Priority02/MenuFlyout_themeresources.xaml",
        "Uno.UI.FluentTheme/Resources/Priority02/RevealBrush_themeresources.xaml",
    ] {
        let names = element_names(path);
        assert!(!names.is_empty(), "{path} parses");
        assert!(!names.iter().any(|n| n.starts_with("revealBrushPresent:")), "{path} skips revealBrushPresent");
    }
}

#[test]
fn dropped_entries_only_name_types_the_registry_does_not_have() {
    uno_theme_fluent::install().expect("installs");
    let dropped = uno_theme_fluent::dropped_entries();
    assert!(!dropped.is_empty(), "the corpus styles controls that are not ported yet");
    for error in &dropped {
        let name = error
            .message()
            .strip_prefix("unknown type '")
            .and_then(|rest| rest.strip_suffix('\''))
            .unwrap_or_else(|| panic!("a dropped entry is only ever an unknown type: {error}"));
        let local = name.rsplit(':').next().unwrap_or(name);
        for namespace in ["Microsoft.UI.Xaml.Controls", "Microsoft.UI.Xaml.Controls.Primitives", "Microsoft.UI.Xaml.Media"] {
            assert!(
                uno_meta::metadata_api::type_by_name(&format!("{namespace}.{local}")).is_none(),
                "{name} exists, so its entry must not be dropped"
            );
        }
    }
    // Nothing the Button path needs is dropped.
    assert!(!dropped.iter().any(|e| e.message().ends_with("'Button'")), "{dropped:?}");
}

const MATERIAL_APP_BAR_BUTTON: &str = "ms-appx:///Uno.Material/AppBarButton.xaml";

/// `x:Name` values and VisualState names in a parsed document.
fn names_in(text: &str, file: &str) -> Vec<String> {
    let doc = uno_xaml::parse_with_options(text, file, &uno_xaml::ParseOptions::untrusted()).expect("parses");
    doc.nodes
        .iter()
        .filter_map(|node| match node {
            uno_xaml::XamlNode::Directive { kind: uno_xaml::DirectiveKind::Name, value, .. } => Some(value.clone()),
            _ => None,
        })
        .collect()
}

fn assert_parts_and_states(names: &[String], parts: &[&str], what: &str) {
    for name in parts.iter().chain(&["Normal", "PointerOver", "Pressed", "Disabled"]) {
        assert!(names.iter().any(|n| n == name), "{what}: {name} is missing");
    }
}

#[test]
fn material_app_bar_button_loads_through_xaml_reader_and_load_component() {
    uno_theme_fluent::install().expect("installs");
    let text = uno_theme_fluent::lookup("Uno.Material/AppBarButton.xaml").expect("Material AppBarButton is embedded");
    let parts = ["Root", "AppBarButtonInnerBorder", "ContentRoot", "ContentViewbox", "IconPresenter", "ContentPresenter"];
    assert_parts_and_states(&names_in(text, MATERIAL_APP_BAR_BUTTON), &parts, "AppBarButton.xaml");

    // Uno.Material's `Ripple` (a ContentControl) is a Material library control, not a WinUI one:
    // register it the way a host library registers its types (ABI-04), so the template's
    // `<um:Ripple>` resolves. Porting Ripple itself is out of scope.
    if uno_meta::metadata_api::type_by_name("Uno.Material.Ripple").is_none() {
        uno_meta::dynamic_metadata::register_type(
            "Uno.Material.Ripple",
            uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_CONTENTCONTROL),
        )
        .expect("registers Ripple");
    }

    // XamlReader.Load.
    let loaded = uno_xaml::XamlReader::load(text, Some(MATERIAL_APP_BAR_BUTTON)).expect("XamlReader.Load");
    assert!(ResourceDictionary::is_resource_dictionary(&loaded));
    assert!(ResourceDictionary::contains_key(&loaded, &ResourceKey::string("MaterialAppBarButtonStyle"), Theme::Light, false));
    let height = ResourceDictionary::lookup(&loaded, &ResourceKey::string("AppBarButtonHeight"), Theme::Light, false);
    assert_eq!(height, Some(uno_props::Value::F64(64.0)), "the Light theme dictionary");

    // Application.LoadComponent through the package provider.
    uno_xaml::install_styling_loader();
    let component = uno_styling::Application::load_component(MATERIAL_APP_BAR_BUTTON).expect("LoadComponent");
    assert!(ResourceDictionary::contains_key(&component, &ResourceKey::string("MaterialAppBarButtonStyle"), Theme::Light, false));
    let into = ResourceDictionary::create();
    uno_styling::Application::load_component_into(&into, MATERIAL_APP_BAR_BUTTON).expect("LoadComponent(component, uri)");
    assert!(ResourceDictionary::contains_key(&into, &ResourceKey::string("MaterialAppBarButtonStyle"), Theme::Light, false));
}

#[test]
fn fluent_button_section_loads_from_uri_and_from_the_registered_dictionary() {
    let registered = uno_theme_fluent::install().expect("installs");
    let uri = "ms-appx:///Uno.UI.FluentTheme/Resources/PriorityDefault/Button_themeresources.xaml";
    let text = uno_theme_fluent::lookup(&uri["ms-appx:///".len()..]).expect("embedded");
    assert_parts_and_states(&names_in(text, uri), &["ContentPresenter"], "Button_themeresources.xaml");

    // Dictionary from URI: the per-control file alone (its other keys live in other files,
    // which lazy entries do not need until looked up).
    let section = uno_xaml::load_dictionary_from_uri(uri).expect("load_dictionary_from_uri");
    assert!(ResourceDictionary::contains_key(&section, &ResourceKey::string("DefaultButtonStyle"), Theme::Light, false));
    // The merged dictionary through its URI and the registered generic dictionary.
    let merged = uno_xaml::XamlReader::load_with_options(
        uno_theme_fluent::lookup("Microsoft.UI.Xaml/Themes/themeresources.xaml").expect("embedded"),
        Some(uno_theme_fluent::THEME_RESOURCES_URI),
        &uno_xaml::ParseOptions { drop_unresolved_entries: true, ..uno_xaml::ParseOptions::trusted_embedded() },
    )
    .expect("merged dictionary");
    let _ = uno_xaml::take_dropped_entries();
    for dictionary in [&merged, &registered] {
        assert!(ResourceDictionary::contains_key(dictionary, &ResourceKey::string("DefaultButtonStyle"), Theme::Light, false));
    }
}

extern "C" fn noop(_: *mut c_void) {}

/// The Fluent styles that use `AnimatedIcon` as a glyph (CheckBox, NavigationView's
/// PaneToggleButtonStyle, ComboBox) load with a real `AnimatedIcon` part instead of dropping
/// the style or substituting a placeholder `ContentControl` (quick task 261219-oaa).
#[test]
fn animated_icon_styles_load_with_a_real_animated_icon_part() {
    let _ = uno_xaml::take_deferred_errors();
    let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
    let dropped = uno_theme_fluent::dropped_entries();
    assert!(
        !dropped.iter().any(|error| error.message().contains("AnimatedIcon")),
        "AnimatedIcon is modelled, so no dropped entry may name it: {dropped:?}"
    );
    let deferred = uno_xaml::take_deferred_errors();
    assert!(
        !deferred.iter().any(|error| error.message().contains("AnimatedIcon")),
        "no deferred error may name AnimatedIcon: {deferred:?}"
    );

    for key in ["DefaultCheckBoxStyle", "PaneToggleButtonStyle", "DefaultComboBoxStyle"] {
        assert!(
            ResourceDictionary::lookup(&dictionary, &ResourceKey::string(key), Theme::Light, false).is_some(),
            "{key} resolves"
        );
    }

    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources).iter().any(|merged| merged.ptr_eq(&dictionary)) {
        ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
    }
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    let root = Rc::new(ContentRoot::new());
    root.set_size(SizeF { width: 300.0, height: 200.0 });
    root.set_rasterization_scale(1.0);

    let checkbox = uno_element::activate("Microsoft.UI.Xaml.Controls.CheckBox").expect("CheckBox activates");
    let style = ResourceDictionary::lookup(&dictionary, &ResourceKey::string("DefaultCheckBoxStyle"), Theme::Light, false)
        .expect("DefaultCheckBoxStyle");
    checkbox.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), style).expect("Style");
    let host = Grid::create();
    UIElementCollection::append(&Panel::children(&host).expect("Grid children"), Value::Object(checkbox.clone()))
        .expect("append CheckBox");
    root.set_root_visual(Some(host)).expect("root visual");
    for _ in 0..3 {
        update_layout(&root).expect("layout");
        queue.pump(0).expect("pump");
    }

    let glyph = Control::get_template_child(&checkbox, "CheckGlyph").expect("CheckGlyph part");
    assert_eq!(glyph.type_index(), TypeIndex(TYPE_ANIMATEDICON));
    assert_eq!(AnimatedIcon::get_state(&glyph), "NormalOff", "the template sets AnimatedIcon.State");
    let fallback = IconElement::child(&glyph).expect("fallback icon child");
    assert!(
        matches!(fallback.type_index(), TypeIndex(TYPE_FONTICON) | TypeIndex(TYPE_SYMBOLICON)),
        "CheckGlyph shows its fallback icon, got type {}",
        fallback.type_index().0
    );
}

/// `ResourceResolver.SetSymbolsFontFamily`: `SymbolThemeFontFamily` is Uno's symbols font in the
/// Default, Light and HighContrast theme dictionaries, one shared `FontFamily` (08-31).
#[test]
fn symbol_theme_font_family_is_the_uno_symbols_font() {
    let dictionary = uno_theme_fluent::install().expect("themeresources.xaml loads");
    let key = ResourceKey::string("SymbolThemeFontFamily");
    let mut families = Vec::new();
    for theme in [Theme::Light, Theme::Dark] {
        let Some(Value::Object(family)) = ResourceDictionary::lookup(&dictionary, &key, theme, false) else {
            panic!("SymbolThemeFontFamily resolves under {theme:?}");
        };
        assert_eq!(
            uno_element::font_family::FontFamily::source(&family).as_deref(),
            Some("ms-appx:///Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf")
        );
        families.push(family);
    }
    assert!(families[0].ptr_eq(&families[1]), "one FontFamily shared by the theme dictionaries");
}
