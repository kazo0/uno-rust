//! The Fluent theme as embedded XAML data (RES-06): Uno's `src/Uno.UI.FluentTheme` corpus and
//! the `XamlControlsResources` equivalent.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.FluentTheme/XamlControlsResources.cs
//!   uno@2644c82a6f src/Uno.UI.FluentTheme/FluentMerge.targets
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceResolver.cs (SetSymbolsFontFamily)
//!
//! `build.rs` embeds every vendored corpus file and the merged `themeresources.xaml` it
//! generates as a path -> `&'static str` table (D-01, D-03). [`install`] registers that table as
//! a package provider, so `ms-appx:///Microsoft.UI.Xaml/Themes/themeresources.xaml` and
//! `ms-appx:///Uno.UI.FluentTheme/Resources/...` resolve like any packaged file, then loads the
//! merged dictionary and registers it as the Fluent library's generic dictionary. The merged
//! dictionary is about 2.55 MB, over the 1 MiB untrusted parse cap, so it parses with
//! `ParseOptions::trusted_embedded()`: it is repo-controlled data compiled into the binary.
//!
//! The corpus also styles controls that are not ported yet (Phases 7-8, and the deferred-v2
//! Tier 3 set). Those entries name types the registry does not have, so the load sets
//! `ParseOptions::drop_unresolved_entries`: such an entry is left out and listed by
//! [`dropped_entries`] rather than failing the whole theme. `cargo xtask corpus-unknowns`
//! gates the names involved against `tracking/xaml-unknowns-baseline.txt`.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::ffi::c_void;
use std::mem::ManuallyDrop;

use uno_base::Strong;
use uno_imaging::ms_appx::PackagePath;
use uno_props::DependencyObject;
use uno_styling::ResourceDictionary;
use uno_xaml::{ParseOptions, XamlError, XamlReader};

include!(concat!(env!("OUT_DIR"), "/corpus_table.rs"));

/// `XamlFilePathHelper.WinUIThemeResourceURL`: the merged dictionary's URI.
pub const THEME_RESOURCES_URI: &str = "ms-appx:///Microsoft.UI.Xaml/Themes/themeresources.xaml";

/// The key the Fluent dictionary is registered under with `register_library_generic`.
pub const LIBRARY_KEY: &str = "Uno.UI.FluentTheme";

/// Independent per-file builders, in the same order as the loader's merge.
#[cfg(feature = "compiled")]
pub mod compiled;

#[cfg(feature = "compiled")]
type Builder = fn(&Strong<DependencyObject>);

/// Installs a whole or trimmed Fluent theme without loading the embedded XAML.
/// Cache only the current ordered selection so a different selection never
/// inherits resources from a previously installed unit.
#[cfg(feature = "compiled")]
pub fn install_compiled(units: &[fn(&Strong<DependencyObject>)]) -> Strong<DependencyObject> {
    type Installed = (Vec<Builder>, Strong<DependencyObject>);
    thread_local! {
        /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
        static COMPILED: ManuallyDrop<RefCell<Option<Installed>>> = const { ManuallyDrop::new(RefCell::new(None)) };
    }
    let cached = COMPILED.with(|slot| {
        let slot = slot.borrow();
        let (previous, dictionary) = slot.as_ref()?;
        (previous.len() == units.len()
            && previous.iter().zip(units).all(|(&left, &right)| std::ptr::fn_addr_eq(left, right)))
            .then(|| dictionary.clone())
    });
    // `{ThemeResource}` converts strings as the helpers of the units do for `{StaticResource}`.
    uno_styling::install_string_converter(uno_xaml::type_registry::convert_string);
    let dictionary = cached.unwrap_or_else(|| {
        let dictionary = ResourceDictionary::create();
        for build in units {
            build(&dictionary);
        }
        set_font_families(&dictionary);
        drop(COMPILED.with(|slot| slot.replace(Some((units.to_vec(), dictionary.clone())))));
        dictionary
    });
    assert!(uno_styling::register_library_generic(LIBRARY_KEY, &dictionary));
    dictionary
}

/// Every embedded file as `(package path, text)`, sorted by path: the 114 vendored Uno files
/// under `Uno.UI.FluentTheme/`, Material's files under `Uno.Material/`, and the generated
/// `Microsoft.UI.Xaml/Themes/themeresources.xaml`.
pub fn corpus_table() -> &'static [(&'static str, &'static str)] {
    CORPUS
}

/// The embedded text at a package-relative `path`.
pub fn lookup(path: &str) -> Option<&'static str> {
    CORPUS
        .binary_search_by(|(entry, _)| (*entry).cmp(path))
        .ok()
        .map(|index| CORPUS[index].1)
}

fn provide(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
    lookup(path.as_str())
}

thread_local! {
    /// The loaded merged dictionary, once per thread (T-06-16: never re-parsed per lookup).
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static INSTALLED: ManuallyDrop<RefCell<Option<Strong<DependencyObject>>>> =
        const { ManuallyDrop::new(RefCell::new(None)) };
    static DROPPED: RefCell<Vec<XamlError>> = const { RefCell::new(Vec::new()) };
}

/// The entries [`install`] left out of the merged dictionary, each with the load error that
/// names the unresolved type.
pub fn dropped_entries() -> Vec<XamlError> {
    DROPPED.with(|dropped| dropped.borrow().clone())
}

/// The options [`install`] loads the corpus with: the trusted embedded size limit and
/// `drop_unresolved_entries` (entries naming unported types are left out and reported).
pub fn parse_options() -> ParseOptions {
    ParseOptions {
        drop_unresolved_entries: true,
        ..ParseOptions::trusted_embedded()
    }
}

/// Installs the Fluent theme on this (UI) thread and returns the merged dictionary
/// (`new XamlControlsResources()`): registers the corpus package provider, loads
/// `themeresources.xaml` and registers it as the Fluent generic dictionary. Later calls return
/// the same dictionary. Apps that want the theme resources in their own lookup chain merge the
/// returned dictionary into `Application.Resources`, as App.xaml does with
/// `<XamlControlsResources/>`.
pub fn install() -> Result<Strong<DependencyObject>, XamlError> {
    if let Some(dictionary) = INSTALLED.with(|installed| installed.borrow().clone()) {
        return Ok(dictionary);
    }
    uno_imaging::package_provider::install_package_provider(std::ptr::null_mut(), provide);
    let text = lookup(&THEME_RESOURCES_URI["ms-appx:///".len()..]).expect("the merged dictionary is embedded");
    let loaded = XamlReader::load_with_options(text, Some(THEME_RESOURCES_URI), &parse_options());
    let dropped = uno_xaml::take_dropped_entries();
    let dictionary = loaded?;
    DROPPED.with(|cell| *cell.borrow_mut() = dropped);
    assert!(
        uno_styling::register_library_generic(LIBRARY_KEY, &dictionary),
        "themeresources.xaml has a ResourceDictionary root"
    );
    debug_assert!(ResourceDictionary::is_resource_dictionary(&dictionary));
    set_font_families(&dictionary);
    INSTALLED.with(|installed| *installed.borrow_mut() = Some(dictionary.clone()));
    Ok(dictionary)
}

/// `ResourceResolver.SetSymbolsFontFamily` (ResourceResolver.cs:160-185): Uno points
/// `SymbolThemeFontFamily` in the Default, Light and HighContrast theme dictionaries at
/// `FeatureConfiguration.Font.SymbolsFont` (`ms-appx:///Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf`),
/// one `FontFamily` shared by the three. Uno finds the merged dictionary whose theme dictionaries
/// define the key (its generic.xaml system dictionary); the port has no generic.xaml system
/// dictionary, so the Fluent dictionary's theme dictionaries carry it.
/// This also supplies generic.xaml's ContentControlThemeFontFamily (winui@14364e6c)
/// here, where the element layer can construct the FontFamily object.
fn set_font_families(dictionary: &DependencyObject) {
    let family = uno_element::font_family::FontFamily::create(uno_text::SYMBOLS_FONT);
    let content = uno_element::font_family::FontFamily::create("XamlAutoFontFamily");
    for theme in ["Default", "Light", "HighContrast"] {
        if let Some(theme_dictionary) = ResourceDictionary::theme_dictionary(dictionary, theme) {
            ResourceDictionary::insert(
                &theme_dictionary,
                uno_styling::ResourceKey::string("SymbolThemeFontFamily"),
                uno_props::Value::Object(family.clone()),
            );
            ResourceDictionary::insert(
                &theme_dictionary,
                uno_styling::ResourceKey::string("ContentControlThemeFontFamily"),
                uno_props::Value::Object(content.clone()),
            );
        }
    }
}
