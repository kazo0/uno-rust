//! The embedded Fluent corpus: table shape, package-provider resolution and the registered
//! generic dictionary (RES-06).

use uno_props::Theme;
use uno_styling::{ResourceDictionary, ResourceKey};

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

    // 114 vendored Uno files plus the generated merged dictionary.
    assert_eq!(uno_entries().len(), UNO_FILES);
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
