//! One compile job with theme selection and code-behind both on, as the CLI runs it. Each page
//! is loaded through the runtime loader and the compiled build, and the results are compared.
#[path = "fixtures/parity/CallPage.xaml.rs"]
mod code;
pub use code::CallPageCode;
#[path = "fixtures/parity/EventOrder.xaml.rs"]
mod event_order;
#[path = "generated/parity/mod.rs"]
mod generated;

use std::{rc::Rc, sync::Arc};
use uno_base::Strong;
use uno_binding::{ValueConverter, ValueConverterObject};
use uno_element::{
    BitmapIcon, BitmapIconSource, DataTemplate, FrameworkElement, Panel, UIElementCollection,
    activate_type, buttons::HyperlinkButton,
};
use uno_imaging::BitmapImage;
use uno_meta::{
    metadata_api::{PropertyIndex, TypeIndex, property_by_name, type_info},
    tables::*,
};
use uno_props::{
    DependencyObject, SolidColorBrush, Theme, Value,
    diagnostics::{self, DiagnosticKind},
};
use uno_styling::{
    Application, ResourceDictionary, Setter, SetterBaseCollection, Style,
    framework_theming::{FixedSystemSettings, install_system_settings},
    resource_resolver::set_custom_resource_loader,
};
use uno_types::Color;
use uno_xaml::{ParseOptions, XamlReader};

type Element = Strong<DependencyObject>;

const STRINGS: &str = r#"<root>
  <data name="Greeting"><value>Hi</value></data>
  <data name="Width"><value>120</value></data>
  <data name="Logo"><value>Assets/logo.png</value></data>
</root>"#;

struct Upper;

impl ValueConverter for Upper {
    fn convert(
        &self,
        value: &Value,
        _: TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        Ok(match value {
            Value::Str(text) => Some(Value::Str(text.to_uppercase().into())),
            _ => None,
        })
    }

    fn convert_back(
        &self,
        value: &Value,
        _: TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        Ok(Some(value.clone()))
    }
}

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
            uno_imaging::install_package_provider(std::ptr::null_mut(), |_, path| {
                (path.as_str() == "Strings/Resources.resw").then_some(STRINGS)
            });
            diagnostics::set_strict(true);
            set_custom_resource_loader(Some(|key, _, _| {
                Some(match key {
                    "Upper" => Value::Object(ValueConverterObject::wrap(Rc::new(Upper))),
                    "Width" => Value::Str("50".into()),
                    _ => panic!("unexpected key {key}"),
                })
            }));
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

/// A property value in a form that two threads can compare.
fn show(obj: &Element, property: &str) -> String {
    match obj.get_value(property_by_name(obj.type_index(), property).unwrap()) {
        Value::Object(value) => match SolidColorBrush::color(&value) {
            Some(color) => format!("{color:?}"),
            None => type_info(value.type_index()).unwrap().name().to_owned(),
        },
        value => format!("{value:?}"),
    }
}

fn resource(page: &Element, key: &str) -> Element {
    let Value::Object(resources) = page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES))
    else {
        panic!("no resources")
    };
    match ResourceDictionary::lookup(&resources, &key.into(), Theme::Light, false) {
        Some(Value::Object(value)) => value,
        other => panic!("{key}: {other:?}"),
    }
}

fn child(panel: &Element, index: u32) -> Element {
    match UIElementCollection::get_at(&Panel::children(panel).unwrap(), index) {
        Ok(Value::Object(child)) => child,
        other => panic!("child {index}: {other:?}"),
    }
}

/// Bindings start when their target enters the tree.
fn enter(obj: &Element) {
    uno_props::expression::on_enter_all(obj);
}

#[test]
fn tracer_binding_elements_match_the_loader() {
    let shown = both(
        "BindingElement.xaml",
        || activate_type(generated::binding_element::register()).unwrap(),
        |page| {
            let mut shown = Vec::new();
            let mut add = |name: &str, value: String| shown.push(format!("{name}={value}"));
            let targets = [
                ("Typed", "Text"),
                ("Converted", "Text"),
                ("Fallback", "Text"),
                ("TwoWay", "Text"),
                ("Tagged", "Tag"),
                ("Content", "Content"),
                ("Implicit", "Content"),
            ];
            for (name, _) in targets {
                enter(&named(page, name));
            }
            let text = PropertyIndex(PROP_TEXTBLOCK_TEXT);
            // The last step writes through the TwoWay target.
            for (changed, value) in [("Source", "one"), ("TwoWay", "two")] {
                named(page, changed)
                    .set_value(text, Value::Str(value.into()))
                    .unwrap();
                for (name, property) in targets {
                    add(name, show(&named(page, name), property));
                }
            }
            add("Source", show(&named(page, "Source"), "Text"));

            let setters = Style::setters(&resource(page, "TagStyle"));
            let Value::Object(value) =
                Setter::value(&SetterBaseCollection::get_at(&setters, 0).unwrap())
            else {
                panic!("Setter.Value is not an object")
            };
            add("Setter", show(&value, "Path"));

            let entry = resource(page, "Entry");
            enter(&entry);
            add("Entry", show(&entry, "Tag"));

            let root = DataTemplate::load_content(&resource(page, "Template")).unwrap();
            root.set_value(
                PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
                Value::Str("item".into()),
            )
            .unwrap();
            for index in 0..2 {
                enter(&child(&root, index));
                add("Template", show(&child(&root, index), "Text"));
            }
            shown
        },
    );
    assert_eq!(
        shown,
        [
            "Typed=Str(\"one\")",
            "Converted=Str(\"ONE\")",
            "Fallback=Str(\"fallback\")",
            "TwoWay=Str(\"one\")",
            "Tagged=Str(\"one\")",
            "Content=Str(\"one\")",
            "Implicit=Str(\"one\")",
            "Typed=Str(\"two\")",
            "Converted=Str(\"TWO\")",
            "Fallback=Str(\"fallback\")",
            "TwoWay=Str(\"two\")",
            "Tagged=Str(\"two\")",
            "Content=Str(\"two\")",
            "Implicit=Str(\"two\")",
            "Source=Str(\"two\")",
            "Setter=Str(\"Text\")",
            "Entry=Str(\"entry fallback\")",
            "Template=Str(\"ITEM\")",
            "Template=Str(\"template fallback\")",
        ]
    );
}

#[test]
fn string_resources_convert_to_the_property_type_as_in_the_loader() {
    let shown = both(
        "StringResources.xaml",
        || activate_type(generated::string_resources::register()).unwrap(),
        |page| {
            let mut shown: Vec<_> = [
                ("Typed", "Width"),
                ("Typed", "Margin"),
                ("Typed", "Background"),
                ("Typed", "HorizontalAlignment"),
                ("Typed", "Tag"),
                ("Text", "Text"),
                ("Element", "Width"),
                ("Custom", "Width"),
            ]
            .map(|(name, property)| show(&named(page, name), property))
            .into();
            let root = DataTemplate::load_content(&resource(page, "Template")).unwrap();
            shown.push(show(&root, "Width"));
            shown
        },
    );
    assert_eq!(
        shown,
        [
            "F64(100)",
            "Struct(Thickness(Thickness { left: 1.0, top: 2.0, right: 3.0, bottom: 4.0 }))",
            "Color { a: 255, r: 255, g: 0, b: 0 }",
            "Enum(2)",
            "Str(\"100\")",
            "Str(\"100\")",
            "F64(100)",
            "F64(50)",
            "F64(100)",
        ]
    );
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
    uno_element::Page::component(&page)
        .unwrap()
        .downcast::<generated::call_page::CallPage>()
        .unwrap()
        .update_bindings();
    for (name, expected) in [("LastLiteral", "Titlex"), ("Brace", "Title}{")] {
        let Value::Str(text) = uno_element::TextBlock::text(&named(&page, name)) else {
            panic!("{name} has no text")
        };
        assert_eq!(&*text, expected, "{name}");
    }
}

/// Only attribute values resolve, plus the text of the three bitmap URI properties.
#[test]
fn ms_resource_attributes_show_the_localized_value_as_in_the_loader() {
    let shown = both(
        "MsResource.xaml",
        || activate_type(generated::ms_resource::register()).unwrap(),
        |page| {
            let mut shown: Vec<_> = ["Text", "Spaced", "Missing", "Node", "InlineNode"]
                .map(|name| show(&named(page, name), "Text"))
                .into();
            for name in ["Typed", "Styled"] {
                shown.push(show(&named(page, name), "Width"));
            }
            let setters = Style::setters(&resource(page, "Localized"));
            let setter = SetterBaseCollection::get_at(&setters, 0).unwrap();
            shown.push(format!("{:?}", Setter::value(&setter)));
            let Value::Object(image) =
                named(page, "Image").get_value(PropertyIndex(PROP_IMAGE_SOURCE))
            else {
                panic!("no Image.Source")
            };
            for uri in [
                HyperlinkButton::navigate_uri(&named(page, "Link")),
                BitmapImage::uri_source(&image),
                BitmapImage::uri_source(&resource(page, "Bitmap")),
                BitmapImage::uri_source(&resource(page, "BitmapFile")),
                BitmapImage::uri_source(&resource(page, "BitmapNode")),
                BitmapIcon::uri_source(&named(page, "Icon")),
                BitmapIcon::uri_source(&named(page, "IconFile")),
                BitmapIconSource::uri_source(&resource(page, "IconSource")),
            ] {
                shown.push(uri.unwrap().to_string());
            }
            let root = DataTemplate::load_content(&resource(page, "Template")).unwrap();
            shown.push(show(&root, "Text"));
            for record in diagnostics::take_records() {
                if record.kind == DiagnosticKind::ResourceUnresolved {
                    shown.push(format!("unresolved {}", record.key_or_path));
                }
            }
            shown
        },
    );
    let logo = "ms-appx:///Assets/logo.png";
    assert_eq!(
        shown,
        [
            "Str(\"Hi\")",
            "Str(\"Hi\")",
            "Str(\"\")",
            "Str(\"ms-resource:Greeting\")",
            "Str(\"ms-resource:Greeting\")",
            "F64(120)",
            "F64(120)",
            "F64(120)",
            "ms-resource:Greeting",
            logo,
            logo,
            logo,
            logo,
            logo,
            logo,
            logo,
            "Str(\"Hi\")",
            "unresolved ms-resource:Nope",
        ]
    );
}

thread_local! {
    /// The handlers that ran, with the IsChecked that each one saw.
    static CHECKED: std::cell::RefCell<Vec<(&'static str, Option<bool>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

pub fn log_checked(name: &'static str, sender: &DependencyObject) {
    let checked = uno_element::buttons::ToggleButton::is_checked(sender);
    CHECKED.with_borrow_mut(|log| log.push((name, checked)));
}

/// The loader's connector for the handlers of EventOrder.xaml.
fn connect_event(
    _: &Element,
    target: &Element,
    event: uno_props::EventIndex,
    handler: &str,
) -> bool {
    const NAMES: [&str; 5] = [
        "OnTemplate",
        "OnEntry",
        "OnPropertyFirst",
        "OnEventFirst",
        "OnLazy",
    ];
    extern "C" fn checked(
        ctx: *mut std::ffi::c_void,
        sender: &DependencyObject,
        _: &mut uno_props::RoutedEventArgs,
    ) {
        log_checked(NAMES[ctx as usize], sender);
    }
    let Some(index) = NAMES.iter().position(|name| *name == handler) else {
        return false;
    };
    let ctx = index as *mut std::ffi::c_void;
    uno_element::UIElement::add_handler(target, event, checked, ctx, None, false);
    true
}

/// What the handlers of EventOrder.xaml see while the page is created, and after that.
fn event_order(compiled: bool) -> Vec<(&'static str, Option<bool>)> {
    use uno_element::buttons::ToggleButton;
    std::thread::spawn(move || {
        let page = if compiled {
            generated::register_all();
            activate_type(generated::event_order::register()).unwrap()
        } else {
            let page = uno_element::Page::create();
            let text = include_str!("fixtures/parity/EventOrder.xaml");
            let options = ParseOptions::untrusted();
            XamlReader::load_into_with_events(text, None, &options, &page, connect_event).unwrap();
            page
        };
        let template = resource(&page, "Template");
        let mut boxes = vec![
            named(&page, "PropertyFirst"),
            named(&page, "EventFirst"),
            DataTemplate::load_content(&template).unwrap(),
            DataTemplate::load_content(&template).unwrap(),
            resource(&page, "Entry"),
            // The lookup builds the deferred element.
            named(&page, "Lazy"),
        ];
        CHECKED.with_borrow_mut(|log| log.push(("created", None)));
        for element in boxes.drain(..) {
            ToggleButton::set_is_checked(&element, Some(false)).unwrap();
            ToggleButton::set_is_checked(&element, Some(true)).unwrap();
        }
        CHECKED.take()
    })
    .join()
    .unwrap()
}

/// WinUI's scanner gives the events of an element before its properties (XamlScanner.cpp:408-416,
/// XamlSortedAttributes.h:19-39), so a value set in markup raises them.
#[test]
fn events_connect_before_properties_as_in_the_loader() {
    let once = [
        "OnPropertyFirst",
        "OnEventFirst",
        "OnTemplate",
        "OnTemplate",
        "OnEntry",
        "OnLazy",
    ];
    // Each handler runs once for the value in the markup and once for the later change.
    let mut expected: Vec<_> = once.iter().map(|name| (*name, Some(true))).collect();
    expected.push(("created", None));
    expected.extend(once.iter().map(|name| (*name, Some(true))));
    assert_eq!(event_order(false), expected, "loader");
    assert_eq!(event_order(true), expected, "compiled");
}
