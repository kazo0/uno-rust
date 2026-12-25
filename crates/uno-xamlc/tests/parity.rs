//! One compile job with theme selection and code-behind both on, as the CLI runs it. Each page
//! is loaded through the runtime loader and the compiled build, and the results are compared.
#[path = "fixtures/parity/CallPage.xaml.rs"]
mod code;
pub use code::CallPageCode;
#[path = "generated/parity/mod.rs"]
mod generated;

use std::sync::Arc;
use uno_base::Strong;
use uno_element::{FrameworkElement, activate_type};
use uno_meta::{metadata_api::PropertyIndex, tables::*};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::{
    Application, ResourceDictionary,
    framework_theming::{FixedSystemSettings, install_system_settings},
};
use uno_types::Color;
use uno_xaml::{ParseOptions, XamlReader};

type Element = Strong<DependencyObject>;

/// Reads the page of fixture `file` in both builds and returns the loader's result, after
/// checking that the compiled one is equal. The registries and resources are thread-local.
fn both<T: PartialEq + std::fmt::Debug + Send + 'static>(
    file: &'static str,
    page: fn() -> Element,
    read: fn(&Element) -> T,
) -> T {
    let run = move |compiled: bool| {
        std::thread::spawn(move || {
            install_system_settings(Arc::new(FixedSystemSettings::light()));
            let theme = if compiled {
                generated::theme::install()
            } else {
                uno_theme_fluent::install().unwrap()
            };
            ResourceDictionary::merge(&Application::resources(), &theme).unwrap();
            read(&if compiled {
                generated::register_all();
                page()
            } else {
                let path = format!(
                    "{}/tests/fixtures/parity/{file}",
                    env!("CARGO_MANIFEST_DIR")
                );
                let text = std::fs::read_to_string(path).unwrap();
                XamlReader::load_with_options(&text, None, &ParseOptions::untrusted()).unwrap()
            })
        })
        .join()
        .unwrap()
    };
    let loader = run(false);
    assert_eq!(
        run(true),
        loader,
        "{file}: compiled differs from the loader"
    );
    loader
}

fn named(page: &Element, name: &str) -> Element {
    FrameworkElement::find_name(page, name).unwrap_or_else(|| panic!("no {name}"))
}

#[test]
fn system_keys_and_a_self_named_alias_match_the_loader() {
    let (colors, width) = both(
        "SystemKeys.xaml",
        || activate_type(generated::system_keys::register()).unwrap(),
        |page| {
            let color =
                |name| match named(page, name).get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) {
                    Value::Object(brush) => SolidColorBrush::color(&brush).unwrap(),
                    other => panic!("{name}: {other:?}"),
                };
            let Value::F64(width) =
                named(page, "Aliased").get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH))
            else {
                panic!("no width")
            };
            (["Accent", "BaseHigh", "Foreground"].map(color), width)
        },
    );
    let argb = |a, r, g, b| Color { a, r, g, b };
    assert_eq!(
        colors,
        [
            argb(0xFF, 0x00, 0x78, 0xD7),
            argb(0xFF, 0, 0, 0),
            argb(0xDE, 0, 0, 0)
        ]
    );
    assert_eq!(width, 32.0);
    // Nothing else on the page needs this unit.
    assert!(generated::theme::BY_USE_UNITS.contains(&"PriorityDefault/Slider_themeresources.xaml"));
}

/// The loader has no x:Bind, so this page has no loader result.
#[test]
fn x_bind_calls_compile_with_theme_selection_on() {
    generated::register_all();
    let page = activate_type(generated::call_page::register()).unwrap();
    for (name, expected) in [("LastLiteral", "Titlex"), ("Brace", "Title}{")] {
        let Value::Str(text) = uno_element::TextBlock::text(&named(&page, name)) else {
            panic!("{name} has no text")
        };
        assert_eq!(&*text, expected, "{name}");
    }
}
