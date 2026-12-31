//! Markup extensions on compiled and dynamically loaded objects.
#[path = "generated/markup/mod.rs"]
mod generated;

use std::rc::Rc;
use uno_base::Strong;
use uno_binding::{ValueConverter, ValueConverterObject};
use uno_element::{FrameworkElement, TextBlock, activate, activate_type};
use uno_meta::{
    metadata_api::{PropertyIndex, TypeIndex, property_by_name, type_by_name},
    tables::*,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_styling::{Application, ResourceDictionary, resource_resolver};
use uno_xaml::{XamlReader, namespace::PlatformProfile};

fn string(text: &str) -> Value {
    Value::Str(text.into())
}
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
            Value::Str(s) => Some(string(&s.to_uppercase())),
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

fn exercise(page: Strong<DependencyObject>) {
    let get = |name: &str| {
        FrameworkElement::find_name(&page, name).unwrap_or_else(|| panic!("missing {name}"))
    };
    let model = activate("fixtures.Model").expect("model");
    let title = property_by_name(model.type_index(), "Title").expect("title");
    let tag = PropertyIndex(PROP_FRAMEWORKELEMENT_TAG);
    page.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
        Value::Object(model.clone()),
    )
    .expect("context");
    let relative = get("Relative");
    uno_props::namescope::set_templated_parent(&relative, &page);
    for name in ["Box", "Mirror", "Converted", "Relative"] {
        uno_props::expression::on_enter_all(&get(name));
    }
    assert_eq!(get("Empty").get_value(tag), Value::Null);
    assert_eq!(
        get("Kind").get_value(tag),
        string("Microsoft.UI.Xaml.Controls.Button")
    );
    assert_eq!(TextBlock::text(&get("Custom")), string("value from app"));
    assert_eq!(TextBlock::text(&get("Provided")), string("a\"btail"));
    for text in ["first", "updated"] {
        model.set_value(title, string(text)).expect("source");
        page.set_value(tag, string(text)).expect("parent");
        assert_eq!(TextBlock::text(&get("Box")), string(text));
        assert_eq!(TextBlock::text(&get("Mirror")), string(text));
        assert_eq!(
            TextBlock::text(&get("Converted")),
            string(&text.to_uppercase())
        );
        assert_eq!(relative.get_value(tag), string(text));
    }
    get("Box")
        .set_value(PropertyIndex(PROP_TEXTBLOCK_TEXT), string("edit"))
        .expect("target");
    assert_eq!(model.get_value(title), string("edit"));
    assert_eq!(TextBlock::text(&get("Mirror")), string("edit"));
    assert_eq!(TextBlock::text(&get("Converted")), string("EDIT"));
}

#[test]
fn tracer_markup_extensions_match_loader() {
    generated::register_all();
    let ty = type_by_name("fixtures.JoinExtension").expect("extension");
    uno_element::register_foreign_vtable(Box::leak(Box::new(ClassVTable {
        type_index: ty,
        provide_value: Some(|obj, services| {
            assert_eq!(
                services.target_property(),
                Some(PropertyIndex(PROP_TEXTBLOCK_TEXT))
            );
            let target = services.target_object().expect("target");
            assert!(
                services
                    .resolve_name("Provided")
                    .expect("name")
                    .ptr_eq(&target)
            );
            assert!(services.root_object().is_some());
            let [Value::Str(start)] = services.positional_arguments() else {
                panic!("argument")
            };
            let Value::Str(end) =
                obj.get_value(property_by_name(obj.type_index(), "Suffix").expect("suffix"))
            else {
                panic!("suffix")
            };
            Ok(Some(string(&format!("{start}{end}"))))
        }),
        ..ClassVTable::EMPTY
    })));
    ResourceDictionary::insert(
        &Application::resources(),
        "C".into(),
        Value::Object(ValueConverterObject::wrap(Rc::new(Upper))),
    );
    resource_resolver::set_custom_resource_loader(Some(|key, _, property| {
        assert_eq!(key, "K");
        assert_eq!(property, Some(PropertyIndex(PROP_TEXTBLOCK_TEXT)));
        Some(string("value from app"))
    }));
    exercise(activate_type(generated::markup::register()).expect("compiled"));
    exercise(XamlReader::load(include_str!("fixtures/markup/Markup.xaml"), None).expect("loader"));
}

fn rejects(extension: &str) {
    let text = format!(
        "<Page xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\">\n  <Border Tag=\"{extension}\"/>\n</Page>"
    );
    let loader = XamlReader::load(&text, None).err().expect("loader error");
    let dir = std::env::temp_dir().join(format!(
        "xamlc-markup-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).expect("fixture");
    std::fs::write(dir.join("Bad.xaml"), text).expect("fixture");
    let error = uno_xamlc::generate(&uno_xamlc::Job {
        xaml_dir: dir.clone(),
        out_dir: dir.join("out"),
        profile: Some(PlatformProfile::WebAssembly),
        code_behind_dir: None,
        types_file: None,
        theme: None,
        class_less_name: None,
        rust_types_file: None,
    })
    .expect_err("compile error");
    assert!(!dir.join("out").exists());
    std::fs::remove_dir_all(dir).expect("remove fixture");
    assert_eq!(error.position().file, "Bad.xaml");
    assert_eq!(error.position().line, 2);
    assert_eq!(error.position().column, loader.position().column);
    assert_eq!(error.message(), loader.message());
}
#[test]
fn unknown_extension_is_positioned() {
    rejects("{Unknown abc}");
    rejects("{Binding Converter={SomethingMissing}}");
}
#[test]
fn malformed_extension_is_positioned() {
    for e in [
        "{Binding Path=Title",
        "{Binding Mode=Foo}",
        "{Binding Bad=arg}",
        "{StaticResource}",
        "{RelativeSource Bad}",
    ] {
        rejects(e)
    }
}
