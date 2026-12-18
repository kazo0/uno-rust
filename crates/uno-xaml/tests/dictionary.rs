//! XAML-built `ResourceDictionary` suite (XAML-04): keyed and type-keyed entries, theme and
//! merged dictionaries (inline and `Source`), lazy entries, element-form `StaticResource` /
//! `ThemeResource`, and forward `{StaticResource}` references such as Fluent's `BasedOn`.

use std::ffi::c_void;

use uno_base::Strong;
use uno_imaging::{PackagePath, install_package_provider};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_BORDER_BACKGROUND, TYPE_BORDER, TYPE_SOLIDCOLORBRUSH};
use uno_props::{DependencyObject, SolidColorBrush, Theme, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style};
use uno_types::Color;
use uno_xaml::loader::{install_styling_loader, load_dictionary_from_string, load_dictionary_from_uri};

const ROOT_NS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;

const RED: Color = Color { a: 0xFF, r: 0xFF, g: 0x00, b: 0x00 };
const GREEN: Color = Color { a: 0xFF, r: 0x00, g: 0x80, b: 0x00 };
const BLUE: Color = Color { a: 0xFF, r: 0x00, g: 0x00, b: 0xFF };

fn dictionary(body: &str) -> Strong<DependencyObject> {
    let text = format!("<ResourceDictionary {ROOT_NS}>{body}</ResourceDictionary>");
    load_dictionary_from_string(&text, None).expect("dictionary loads")
}

fn get(dictionary: &Strong<DependencyObject>, key: impl Into<ResourceKey>, theme: Theme) -> Option<Value> {
    ResourceDictionary::lookup(dictionary, &key.into(), theme, false)
}

fn object(value: Option<Value>) -> Strong<DependencyObject> {
    match value {
        Some(Value::Object(object)) => object,
        other => panic!("expected an object entry, got {other:?}"),
    }
}

fn color(value: Option<Value>) -> Option<Color> {
    SolidColorBrush::color(&object(value))
}

#[test]
fn x_key_entries_insert_under_string_keys() {
    let d = dictionary(
        r#"<SolidColorBrush x:Key="Accent" Color="Red"/><x:Double x:Key="Size">14</x:Double><Thickness x:Key="Pad">8,5,8,6</Thickness>"#,
    );
    assert_eq!(color(get(&d, "Accent", Theme::Light)), Some(RED));
    assert_eq!(get(&d, "Size", Theme::Light), Some(Value::F64(14.0)));
    assert!(matches!(get(&d, "Pad", Theme::Light), Some(Value::Struct(_))));
    assert_eq!(get(&d, "Missing", Theme::Light), None);
}

#[test]
fn type_key_for_implicit_styles_and_plain_elements() {
    let d = dictionary(
        r#"<Style TargetType="Border"><Setter Property="Background" Value="Blue"/></Style><SolidColorBrush Color="Green"/>"#,
    );
    let style = object(get(&d, ResourceKey::type_key(TypeIndex(TYPE_BORDER)), Theme::Light));
    assert!(Style::is_style(&style));
    assert_eq!(Style::target_type(&style), Some(TypeIndex(TYPE_BORDER)));
    let setter = SetterBaseCollection::get_at(&Style::setters(&style), 0).expect("setter");
    assert_eq!(Setter::property(&setter), Some(PropertyIndex(PROP_BORDER_BACKGROUND)));
    assert_eq!(color(Some(Setter::value(&setter))), Some(BLUE), "Setter.Value converts against Setter.Property");
    assert_eq!(color(get(&d, ResourceKey::type_key(TypeIndex(TYPE_SOLIDCOLORBRUSH)), Theme::Light)), Some(GREEN));
}

#[test]
fn theme_dictionary_entries_follow_the_requested_theme() {
    let d = dictionary(
        r#"<ResourceDictionary.ThemeDictionaries>
             <ResourceDictionary x:Key="Light"><SolidColorBrush x:Key="Fill" Color="Red"/></ResourceDictionary>
             <ResourceDictionary x:Key="Dark"><SolidColorBrush x:Key="Fill" Color="Blue"/></ResourceDictionary>
           </ResourceDictionary.ThemeDictionaries>"#,
    );
    assert!(ResourceDictionary::theme_dictionary(&d, "Light").is_some());
    assert_eq!(color(get(&d, "Fill", Theme::Light)), Some(RED));
    assert_eq!(color(get(&d, "Fill", Theme::Dark)), Some(BLUE));
}

#[test]
fn merged_dictionary_children_are_merged_last_first() {
    let d = dictionary(
        r#"<ResourceDictionary.MergedDictionaries>
             <ResourceDictionary><SolidColorBrush x:Key="Fill" Color="Red"/><SolidColorBrush x:Key="Only" Color="Green"/></ResourceDictionary>
             <ResourceDictionary><SolidColorBrush x:Key="Fill" Color="Blue"/></ResourceDictionary>
           </ResourceDictionary.MergedDictionaries>"#,
    );
    assert_eq!(ResourceDictionary::merged_count(&d), 2);
    assert_eq!(color(get(&d, "Fill", Theme::Light)), Some(BLUE));
    assert_eq!(color(get(&d, "Only", Theme::Light)), Some(GREEN));
}

fn package(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
    match path.as_str() {
        "App/Dict.xaml" => Some(
            r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"><SolidColorBrush x:Key="FromSource" Color="Green"/><Style TargetType="Border"/></ResourceDictionary>"#,
        ),
        "App/Relative.xaml" => Some(
            r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"><ResourceDictionary.MergedDictionaries><ResourceDictionary Source="Dict.xaml"/></ResourceDictionary.MergedDictionaries></ResourceDictionary>"#,
        ),
        "App/Cycle.xaml" => Some(
            r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
  <ResourceDictionary.MergedDictionaries><ResourceDictionary Source="ms-appx:///App/Cycle.xaml"/></ResourceDictionary.MergedDictionaries>
</ResourceDictionary>"#,
        ),
        "App/Page.xaml" => Some(
            r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Background="Red"/>"#,
        ),
        _ => None,
    }
}

#[test]
fn merged_dictionary_source_loads_through_the_package_provider() {
    install_package_provider(std::ptr::null_mut(), package);
    let d = dictionary(
        r#"<ResourceDictionary.MergedDictionaries><ResourceDictionary Source="ms-appx:///App/Dict.xaml"/></ResourceDictionary.MergedDictionaries>"#,
    );
    assert_eq!(color(get(&d, "FromSource", Theme::Light)), Some(GREEN));
    assert!(get(&d, ResourceKey::type_key(TypeIndex(TYPE_BORDER)), Theme::Light).is_some(), "type keys load too");

    let relative = load_dictionary_from_uri("ms-appx:///App/Relative.xaml").expect("relative Source resolves");
    assert_eq!(color(get(&relative, "FromSource", Theme::Light)), Some(GREEN));
}

#[test]
fn merged_dictionary_source_cycle_is_a_positioned_error() {
    install_package_provider(std::ptr::null_mut(), package);
    let error = load_dictionary_from_uri("ms-appx:///App/Cycle.xaml").err().expect("a dictionary cannot merge itself");
    assert_eq!(error.position().line, 2, "{error}");
}

#[test]
fn lazy_entries_materialise_on_first_lookup() {
    // The entry refers to a key the dictionary does not have yet: a lazy entry only resolves
    // it when first looked up.
    let d = dictionary(r#"<SolidColorBrush x:Key="Late" Color="{StaticResource LateColor}"/>"#);
    ResourceDictionary::insert(&d, ResourceKey::string("LateColor"), Value::Struct(uno_props::StructValue::Color(GREEN)));
    let first = object(get(&d, "Late", Theme::Light));
    assert_eq!(SolidColorBrush::color(&first), Some(GREEN));
    assert!(first.ptr_eq(&object(get(&d, "Late", Theme::Light))), "shared entries materialise once");
}

#[test]
fn lazy_not_shared_entries_build_a_fresh_value_per_lookup() {
    let d = dictionary(r#"<SolidColorBrush x:Key="Fresh" x:Shared="False" Color="Red"/>"#);
    let first = object(get(&d, "Fresh", Theme::Light));
    let second = object(get(&d, "Fresh", Theme::Light));
    assert!(!first.ptr_eq(&second));
}

#[test]
fn static_resource_element_aliases_another_key_in_the_same_dictionary() {
    let d = dictionary(
        r#"<StaticResource x:Key="AccentButtonBackground" ResourceKey="AccentFill"/>
           <SolidColorBrush x:Key="AccentFill" Color="Green"/>"#,
    );
    let alias = object(get(&d, "AccentButtonBackground", Theme::Light));
    assert!(alias.ptr_eq(&object(get(&d, "AccentFill", Theme::Light))));
}

#[test]
fn static_resource_element_inside_a_theme_dictionary_resolves_against_the_outer_dictionary() {
    let d = dictionary(
        r#"<ResourceDictionary.ThemeDictionaries>
             <ResourceDictionary x:Key="Default"><StaticResource x:Key="ButtonFill" ResourceKey="Base"/></ResourceDictionary>
           </ResourceDictionary.ThemeDictionaries>
           <SolidColorBrush x:Key="Base" Color="Red"/>"#,
    );
    assert_eq!(color(get(&d, "ButtonFill", Theme::Light)), Some(RED));
}

#[test]
fn theme_resource_element_follows_the_active_theme() {
    let d = dictionary(
        r#"<ResourceDictionary.ThemeDictionaries>
             <ResourceDictionary x:Key="Light"><SolidColorBrush x:Key="Fill" Color="Red"/></ResourceDictionary>
             <ResourceDictionary x:Key="Dark"><SolidColorBrush x:Key="Fill" Color="Blue"/></ResourceDictionary>
           </ResourceDictionary.ThemeDictionaries>
           <ThemeResource x:Key="Alias" ResourceKey="Fill"/>"#,
    );
    assert_eq!(color(get(&d, "Alias", Theme::Light)), Some(RED));
    assert_eq!(color(get(&d, "Alias", Theme::Dark)), Some(BLUE));
}

#[test]
fn forward_based_on_resolves_a_style_defined_later() {
    let d = dictionary(
        r#"<Style x:Key="AccentButtonStyle" TargetType="Button" BasedOn="{StaticResource DefaultButtonStyle}"/>
           <Style x:Key="DefaultButtonStyle" TargetType="Button"/>
           <Style TargetType="Button" BasedOn="{StaticResource DefaultButtonStyle}"/>"#,
    );
    let accent = object(get(&d, "AccentButtonStyle", Theme::Light));
    let default = object(get(&d, "DefaultButtonStyle", Theme::Light));
    assert!(Style::based_on(&accent).expect("BasedOn").ptr_eq(&default));
}

#[test]
fn duplicate_keys_are_a_positioned_error() {
    let error = load_dictionary_from_string(
        &format!("<ResourceDictionary {ROOT_NS}>\n<x:Double x:Key=\"A\">1</x:Double>\n<x:Double x:Key=\"A\">2</x:Double>\n</ResourceDictionary>"),
        None,
    )
    .err().expect("duplicate key");
    assert_eq!(error.position().line, 3, "{error}");
}

#[test]
fn element_resources_scope_static_resources_of_children() {
    let root = uno_xaml::XamlReader::load(
        &format!(
            r#"<Border {ROOT_NS}><Border.Resources><SolidColorBrush x:Key="Fill" Color="Green"/></Border.Resources><Border Background="{{StaticResource Fill}}"/></Border>"#
        ),
        None,
    )
    .expect("loads");
    let child = uno_element::Border::child(&root).expect("child");
    assert_eq!(SolidColorBrush::color(&object(Some(child.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))))), Some(GREEN));
}

#[test]
fn application_load_component_goes_through_the_loader_seam() {
    install_package_provider(std::ptr::null_mut(), package);
    install_styling_loader();
    let page = Application::load_component("ms-appx:///App/Page.xaml").expect("loads");
    assert_eq!(page.type_index(), TypeIndex(TYPE_BORDER));
    let error = Application::load_component("ms-appx:///App/Missing.xaml").err().expect("missing file");
    assert!(error.to_string().contains("Missing.xaml"), "{error}");
}
