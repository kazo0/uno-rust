//! Port of:
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Views/MyResourceLoader.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Views/MustNeverBeCreated.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Views/MustNeverBeCreatedResourceDictionary.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/App/Xaml/Subclassed_Dictionary.xaml.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionarySourceLocation.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs

#[path = "generated/markup/mod.rs"]
mod generated;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use uno_base::Strong;
use uno_binding::{ValueConverter, ValueConverterObject};
use uno_element::{DependencyObjectCollection, Page, activate_type};
use uno_meta::{
    metadata_api::{PropertyIndex, TypeIndex, property_by_name, type_by_name},
    tables::*,
};
use uno_props::{ClassVTable, DependencyObject, SolidColorBrush, Theme, Value};
use uno_styling::{Application, ResourceDictionary as Dictionary, resource_resolver};

type Object = Strong<DependencyObject>;
const FILE: &str = "ResourceDictionarySourceLocation.xaml";

fn object(value: Value) -> Object {
    let Value::Object(obj) = value else {
        panic!("expected object, got {value:?}")
    };
    obj
}
fn resources(obj: &DependencyObject) -> Object {
    object(obj.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES)))
}
fn location(obj: &DependencyObject) -> String {
    resource_resolver::source_location(obj)
        .unwrap_or_default()
        .to_string()
}

fn page() -> Object {
    generated::register_all();
    Application::load_component("ms-appx:///App/Xaml/ResourceDictionarySourceLocation.xaml")
        .expect("compiled page")
}

fn app_resources() -> Object {
    generated::register_all();
    resource_resolver::set_custom_resource_loader(Some(|key, _, _| match key {
        "ThisKeyJustReturnsNull" => None,
        "OverlyConvolutedDictionaryLookup" => {
            Some(Value::Str("Test_Dictionary_Isolated.xaml".into()))
        }
        "TapestryHereOnMySkin" => Some(Value::Str("Map of the victories I win".into())),
        _ => panic!("unexpected key {key}"),
    }));
    let app = activate_type(generated::app::register()).expect("compiled application");
    let dict = object(app.get_value(PropertyIndex(PROP_APPLICATION_RESOURCES)));
    Application::set_resources(&dict).expect("install app resources");
    Application::resources()
}

#[test]
fn when_element_resources_then_location_is_the_dictionary_declaration() {
    let page = page();
    let component = Page::component(&page).expect("component");
    let sut=component.downcast_ref::<generated::resource_dictionary_source_location::ResourceDictionarySourceLocation>().expect("page");
    assert!(location(&page).ends_with(&format!("{FILE}#L1:2")));
    assert!(location(&resources(&page)).ends_with(&format!("{FILE}#L6:4")));
    assert!(location(&resources(&sut.element)).ends_with(&format!("{FILE}#L18:5")));
}

fn merged(index: usize) -> Object {
    Dictionary::merged_at(&resources(&page()), index).expect("merged dictionary")
}

#[test]
fn when_merged_code_defined_dictionary_then_location_is_the_declaring_markup() {
    assert!(location(&merged(0)).ends_with(&format!("{FILE}#L8:6")));
}

#[test]
fn when_merged_xaml_dictionary_then_location_is_its_own_declaration() {
    let dict = merged(1);
    let stamp = location(&dict);
    assert!(stamp.contains("Subclassed_Dictionary.xaml#L"), "{stamp}");
    assert!(!stamp.contains(FILE), "{stamp}");
    assert_eq!(
        dict.type_index(),
        generated::subclassed_dictionary::register()
    );
    assert_eq!(
        Dictionary::lookup_own(&dict, &"ProblemFreePhilosophy".into()),
        Some(Value::Str("Hakuna Matata".into()))
    );
}

#[test]
fn when_merged_dictionary_from_source_then_location_is_not_the_declaring_markup() {
    let stamp = location(&merged(2));
    assert!(!stamp.contains(FILE), "{stamp}");
    assert!(stamp.contains("Test_Dictionary.xaml#L"), "{stamp}");
}

#[test]
fn when_application_resources_then_location_is_the_dictionary_declaration() {
    let stamp = location(&app_resources());
    assert!(stamp.ends_with("App.xaml#L12:4"), "{stamp}");
}

#[test]
fn when_resource_in_merged_source_xaml_check_source() {
    let first = Dictionary::merged_at(&app_resources(), 0).expect("first");
    let uri = Dictionary::source(&first).expect("Source");
    assert_eq!(uri.path(), "/Files/App/Xaml/Test_Dictionary.xaml");
    assert_eq!(
        uri.to_string(),
        "ms-resource:///Files/App/Xaml/Test_Dictionary.xaml"
    );
}

fn source(uri: &str) -> Object {
    let dict = Dictionary::create();
    Dictionary::set_source(&dict, uri).expect("Source");
    let loaded = object(Dictionary::load_source(&dict).expect("compiled dictionary"));
    assert!(loaded.ptr_eq(&dict));
    dict
}

fn assert_brush(value: Value, color: &str) {
    let brush = object(value);
    assert_eq!(brush.type_index(), TypeIndex(TYPE_SOLIDCOLORBRUSH));
    assert_eq!(
        SolidColorBrush::color(&brush),
        Some(uno_types::color_from_string(color).expect("color"))
    );
}

fn lookup(dict: &Object, key: &str) -> Value {
    Dictionary::lookup(dict, &key.into(), Theme::Light, false).expect("resource")
}

#[test]
fn when_created_from_local_source_in_codebehind() {
    generated::register_all();
    let dict = source("ms-resource:///Files/App/Xaml/Test_Dictionary.xaml");
    assert_brush(lookup(&dict, "SuperiorColorBrush"), "MediumSpringGreen");
}

// The code-behind constructor creates the list. The compiled dictionary
// populates its first item from the brush in the same resource scope.
struct MyConverter(Object);

impl ValueConverter for MyConverter {
    fn convert(
        &self,
        _: &Value,
        _: TypeIndex,
        _: &Value,
        _: &str,
    ) -> Result<Option<Value>, String> {
        let item = object(DependencyObjectCollection::get_at(&self.0, 0).expect("Values[0]"));
        Ok(Some(item.get_value(
            property_by_name(item.type_index(), "Value").expect("Value"),
        )))
    }

    fn convert_back(
        &self,
        value: &Value,
        ty: TypeIndex,
        param: &Value,
        language: &str,
    ) -> Result<Option<Value>, String> {
        self.convert(value, ty, param, language)
    }
}

#[test]
fn compiled_subclass_uri_populates_the_existing_target_before_loader_fallback() {
    generated::register_all();
    let ty = type_by_name("Uno.UI.Tests.App.Xaml.MyConverter").expect("MyConverter");
    uno_element::register_foreign_vtable(Box::leak(Box::new(ClassVTable {
        type_index: ty,
        base: uno_element::find_vtable(ty),
        create: Some(|ty| {
            let obj = DependencyObject::with_type(ty, uno_element::find_vtable(ty).expect("class"));
            let list = DependencyObjectCollection::create();
            obj.set_value(
                property_by_name(ty, "Values").expect("list"),
                Value::Object(list.clone()),
            )
            .expect("Values");
            let converter: Rc<dyn ValueConverter> = Rc::new(MyConverter(list));
            obj.set_class_data(converter);
            obj
        }),
        ..ClassVTable::EMPTY
    })));
    uno_styling::resource_dictionary::install_xaml_loader(|uri, into| {
        assert_eq!(uri, "ms-appx:///Fallback.xaml");
        Ok(into.expect("target").clone())
    });
    let dict = source("ms-resource:///Files/App/Xaml/SUBCLASSED_DICTIONARY.xaml");
    let obj = object(lookup(&dict, "InnerResourceConverter"));
    let converter = ValueConverterObject::converter(&obj).expect("converter");
    let brush = converter
        .convert(&Value::Null, TypeIndex(0), &Value::Null, "")
        .expect("convert")
        .expect("value");
    assert_brush(brush, "WhiteSmoke");
    assert_eq!(
        Dictionary::merged_count(&source("ms-appx:///Fallback.xaml")),
        0
    );
}

#[test]
fn package_aliases_share_a_cycle_guard_but_not_dictionary_instances() {
    generated::register_all();
    let first = source("ms-appx:///App/Xaml/Test_Dictionary.xaml");
    let other = source("ms-resource:///Files/app/xaml/test_dictionary.xaml");
    assert!(Dictionary::remove(&first, &"SuperiorColorBrush".into()));
    assert_brush(lookup(&other, "SuperiorColorBrush"), "MediumSpringGreen");
    resource_resolver::register_compiled_dictionary("ms-appx:///Cycle.xaml", |_| {
        let nested = Dictionary::create();
        Dictionary::set_source(&nested, "ms-resource:///Files/CYCLE.xaml").expect("alias");
        assert!(Dictionary::load_source(&nested).is_err());
    });
    source("ms-appx:///Cycle.xaml");
    source("ms-appx:///Cycle.xaml");
    for bad in [
        "ms-resource:///Elsewhere/foo.xaml",
        "ms-resource://host/Files/foo.xaml",
        "ms-resource:///Files/",
    ] {
        assert!(Dictionary::set_source(&first, bad).is_err());
    }
}

#[test]
fn when_external_source_miscased() {
    Dictionary::merge(
        &app_resources(),
        &uno_theme_fluent::install().expect("Fluent"),
    )
    .expect("merge Fluent");
    let page = activate_type(generated::test_page_other::register()).expect("Test_Page_Other");
    let component = Page::component(&page).expect("component");
    let sut = component
        .downcast_ref::<generated::test_page_other::TestPageOther>()
        .expect("page");
    assert_brush(
        sut.case_insensitive_source_text_block
            .get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        "SlateGray",
    );
    assert_brush(
        lookup(
            &resources(&sut.custom_resource_resources_grid),
            "NotInAppResources",
        ),
        "Cyan",
    );
}

// Test-app constructors throw InvalidOperationException. Check the payload
// so an unrelated failed lookup or missing key cannot satisfy ThrowsExactly.
#[derive(Debug)]
struct InvalidOperation(TypeIndex);
fn assert_throws(ty: TypeIndex, action: impl FnOnce()) {
    let payload =
        catch_unwind(AssertUnwindSafe(action)).expect_err("expected constructor to throw");
    assert_eq!(
        payload.downcast_ref::<InvalidOperation>().map(|e| e.0),
        Some(ty)
    );
}
fn throwing_type(name: &str) -> TypeIndex {
    let ty = type_by_name(name).expect("test type");
    let base = uno_element::find_vtable(ty).expect("generated class");
    uno_element::register_foreign_vtable(Box::leak(Box::new(ClassVTable {
        type_index: ty,
        base: Some(base),
        create: Some(|ty| std::panic::panic_any(InvalidOperation(ty))),
        ..ClassVTable::EMPTY
    })));
    ty
}
#[test]
fn when_created_from_local_source_in_codebehind_ensure_lazy() {
    generated::register_all();
    let item = throwing_type("Uno.UI.Tests.App.Views.MustNeverBeCreated");
    let theme = throwing_type("Uno.UI.Tests.App.Views.MustNeverBeCreatedResourceDictionary");
    let dict = source("ms-resource:///Files/App/Xaml/Test_Dictionary_Lazy.xaml");
    assert_brush(lookup(&dict, "LiteralColorBrush"), "Fuchsia");
    assert_brush(lookup(&dict, "ThemedLiteralColorBrush"), "DarkOrchid");
    for key in ["LazyResource", "ThemedLazyResource"] {
        assert_throws(item, || {
            lookup(&dict, key);
        });
    }
    assert!(Dictionary::contains_theme_dictionary(&dict, "Nope"));
    assert_throws(theme, || {
        Dictionary::theme_dictionary(&dict, "Nope");
    });
}
