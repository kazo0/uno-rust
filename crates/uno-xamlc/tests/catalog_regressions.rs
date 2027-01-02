//! Page-owned controls and data templates must survive generated activation.
#[path = "generated/catalog_regressions/mod.rs"]
mod generated;

use uno_element::{FrameworkElement, VisualTreeHelper};
use uno_meta::{metadata_api::PropertyIndex, tables::*};
use uno_props::Value;
use uno_styling::{ResourceDictionary, ResourceKey};

#[test]
fn dialog_header_is_owned_by_each_activated_page() {
    generated::register_all();
    let header = || {
        let page = uno_element::activate_type(generated::welcome::register()).unwrap();
        assert!(FrameworkElement::find_name(&page, "Launcher").is_some());
        let Value::Object(resources) =
            page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES))
        else {
            panic!("missing page resources")
        };
        let Some(Value::Object(panel)) =
            ResourceDictionary::lookup_own(&resources, &ResourceKey::string("DialogHeader"))
        else {
            panic!("missing header")
        };
        let child = VisualTreeHelper::get_child(&panel, 1).unwrap();
        assert_eq!(child.type_index().0, TYPE_BUTTON);
        assert_eq!(
            child.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)),
            Value::Str("ShowDialogButton".into())
        );
        panel
    };
    assert!(!header().ptr_eq(&header()));
}

#[test]
fn application_bindings_use_the_xaml_runtime() {
    let lists = include_str!("../../../apps/catalog/src/generated/lists.rs");
    assert!(lists.contains("use uno_xaml::uno_binding;"));
    assert!(lists.contains("uno_binding::BindingOperations::set_binding"));
}

fn inline_page() -> uno_base::Strong<uno_props::DependencyObject> {
    generated::register_all();
    uno_element::activate_type(generated::inline_controls::register()).unwrap()
}

#[test]
fn the_states_of_an_inline_user_control_work() {
    let page = inline_page();
    let control = FrameworkElement::find_name(&page, "Inline").unwrap();
    let label = FrameworkElement::find_name(&page, "Label").unwrap();
    assert_eq!(uno_element::TextBlock::text(&label), Value::Str("off".into()));
    assert!(uno_element::VisualStateManager::go_to_state(&control, "On", false));
    assert_eq!(uno_element::TextBlock::text(&label), Value::Str("on".into()));
    assert!(FrameworkElement::find_name(&control, "Label").unwrap().ptr_eq(&label));
    assert!(FrameworkElement::find_name(&label, "Outer").unwrap().ptr_eq(&control.parent().unwrap()));
}

#[test]
fn an_inline_page_finds_its_names() {
    let page = inline_page();
    let nested = FrameworkElement::find_name(&page, "Nested").unwrap();
    let status = FrameworkElement::find_name(&page, "Status").unwrap();
    assert!(uno_element::VisualStateManager::go_to_state(&nested, "Ready", false));
    assert_eq!(uno_element::TextBlock::text(&status), Value::Str("ready".into()));
    assert!(FrameworkElement::find_name(&nested, "Status").unwrap().ptr_eq(&status));
    assert!(FrameworkElement::find_name(&status, "Outer").is_none());
    assert!(FrameworkElement::find_name(&nested, "First").is_none());
}

#[test]
fn two_components_with_the_same_names_do_not_meet() {
    let page = inline_page();
    let child = |name| {
        let component = FrameworkElement::find_name(&page, name).unwrap();
        let part = FrameworkElement::find_name(&component, "Part").unwrap();
        assert!(part.parent().unwrap().ptr_eq(&component));
        assert!(FrameworkElement::find_name(&part, "Outer").is_none());
        part
    };
    assert!(!child("First").ptr_eq(&child("Second")));
    assert!(FrameworkElement::find_name(&page, "Part").is_none());
    let empty = FrameworkElement::find_name(&page, "Empty").unwrap();
    assert!(FrameworkElement::find_name(&empty, "Outer").is_none());
}

#[test]
fn the_same_name_in_a_page_and_in_an_inline_user_control_is_an_error() {
    let job = uno_xamlc::Job {
        xaml_dir: "fixtures".into(),
        out_dir: "generated".into(),
        profile: Some(uno_xaml::namespace::PlatformProfile::SkiaDesktop),
        code_behind_dir: None,
        types_file: None,
        theme: None,
        rust_types_file: None,
        class_less_name: Some("fixtures.{Stem}Page".into()),
    };
    let text = r#"<Page xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
      xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" x:Name="Repeated">
    <UserControl>
        <Border x:Name="Repeated"/>
    </UserControl>
</Page>"#;
    let error = uno_xamlc::compile(&job, &[("Duplicate.xaml".into(), text.into())].into()).unwrap_err();
    assert_eq!((error.position().line, error.position().column), (4, 9));
    assert_eq!(error.message(), "duplicate name 'Repeated'");
}

#[test]
fn the_compiler_creates_a_scope_before_any_component_name() {
    let ensure = "uno_element::ensure_name_scope(&page)";
    let child = include_str!("generated/catalog_regressions/scope_child.rs");
    assert!(child.find(ensure).unwrap() < child.find("helpers::register_name(").unwrap());
    assert!(include_str!("generated/catalog_regressions/scope_empty.rs").contains(ensure));
    assert!(!include_str!("generated/catalog_regressions/inline_controls.rs").contains(ensure));
}
