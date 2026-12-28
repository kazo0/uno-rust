//! Deferred instantiation suite (TMPL-06): `x:Load` and `x:DeferLoadStrategy` put an
//! `ElementStub` in the tree, and `FindName` realizes the real element in its place.

use uno_element::element_stub::ElementStub;
use uno_element::{FrameworkElement, Panel, UIElementCollection};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_BORDER_BACKGROUND, TYPE_BORDER};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_base::Strong;
use uno_types::Color;
use uno_xaml::{ParseOptions, XamlReader};

const NS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml""#;

fn load(xaml: &str) -> Strong<DependencyObject> {
    XamlReader::load(&xaml.replace("NS", NS), None).expect("loads")
}

fn child(panel: &DependencyObject, index: u32) -> Strong<DependencyObject> {
    let children = Panel::children(panel).expect("a panel");
    match UIElementCollection::get_at(&children, index) {
        Ok(Value::Object(child)) => child,
        other => panic!("no child {index}: {other:?}"),
    }
}

#[test]
fn tracer_x_load_false_builds_a_stub_and_find_name_realizes_the_element() {
    let panel = load(r#"<StackPanel NS><Border x:Name="deferred" x:Load="False" Background="Red"/></StackPanel>"#);
    let stub = child(&panel, 0);
    assert!(ElementStub::is_element_stub(&stub), "the panel's child is a stub");
    assert!(!ElementStub::is_materialized(&stub));

    let border = FrameworkElement::find_name(&panel, "deferred").expect("FindName realizes");
    assert_eq!(border.type_index(), TypeIndex(TYPE_BORDER));
    let Value::Object(brush) = border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) else {
        panic!("Background is a brush");
    };
    assert_eq!(SolidColorBrush::color(&brush), Some(Color { a: 0xFF, r: 0xFF, g: 0, b: 0 }));

    assert!(child(&panel, 0).ptr_eq(&border), "the stub is replaced in the parent's children");
    assert!(ElementStub::is_materialized(&stub));
    assert!(stub.parent().is_none(), "the stub left the tree");
}

#[test]
fn defer_load_strategy_lazy_builds_the_same_stub() {
    let panel = load(r#"<StackPanel NS><Border x:DeferLoadStrategy="Lazy" Height="20"/></StackPanel>"#);
    let stub = child(&panel, 0);
    assert!(ElementStub::is_element_stub(&stub), "x:DeferLoadStrategy=Lazy defers");

    ElementStub::set_load(&stub, true);
    let border = child(&panel, 0);
    assert_eq!(border.type_index(), TypeIndex(TYPE_BORDER));
    assert!(ElementStub::is_materialized(&stub));
}

#[test]
fn repeated_find_name_returns_the_same_realized_object() {
    let panel = load(r#"<StackPanel NS><Border x:Name="deferred" x:Load="False"/></StackPanel>"#);
    let first = FrameworkElement::find_name(&panel, "deferred").expect("first");
    let second = FrameworkElement::find_name(&panel, "deferred").expect("second");
    assert!(first.ptr_eq(&second));
    assert!(!ElementStub::is_element_stub(&first));
}

#[test]
fn names_inside_a_deferred_subtree_register_when_it_is_realized() {
    let panel = load(
        r#"<StackPanel NS><Border x:Name="outer" x:Load="False"><TextBlock x:Name="inner"/></Border></StackPanel>"#,
    );
    assert!(FrameworkElement::find_name(&panel, "inner").is_none(), "nothing in the subtree exists yet");
    let outer = FrameworkElement::find_name(&panel, "outer").expect("outer");
    let inner = FrameworkElement::find_name(&panel, "inner").expect("inner is registered");
    assert!(inner.parent().is_some_and(|parent| parent.ptr_eq(&outer)));
}

#[test]
fn x_load_true_loads_the_element_normally() {
    let panel = load(r#"<StackPanel NS><Border x:Name="b" x:Load="True"/></StackPanel>"#);
    assert_eq!(child(&panel, 0).type_index(), TypeIndex(TYPE_BORDER));
}

#[test]
fn x_load_without_x_name_is_a_positioned_error() {
    let error = XamlReader::load(&r#"<StackPanel NS><Border x:Load="False"/></StackPanel>"#.replace("NS", NS), None)
        .err()
        .expect("fails");
    assert!(error.message().contains("x:Name"), "{error}");
    assert_eq!(error.position().line, 1);
}

#[test]
fn x_load_on_the_document_root_is_an_error() {
    let error = XamlReader::load(&r#"<Border NS x:Name="b" x:Load="False"/>"#.replace("NS", NS), None)
        .err()
        .expect("fails");
    assert!(error.message().contains("root"), "{error}");
}

#[test]
fn a_deferred_template_part_realizes_into_the_template_namescope() {
    use uno_element::{ContentControl, Control};

    let template = load(
        r#"<ControlTemplate NS TargetType="ContentControl"><Grid><Border x:Name="Part" x:Load="False" Background="{TemplateBinding Background}"/></Grid></ControlTemplate>"#,
    );
    let control = ContentControl::create();
    control
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_CONTROL_BACKGROUND),
            Value::Object(SolidColorBrush::from_string("Red").expect("brush")),
        )
        .expect("background");
    Control::set_template(&control, Some(&template)).expect("template");
    assert!(Control::apply_template(&control).expect("applies"));
    let grid = Control::template_root(&control).expect("template root");
    assert!(ElementStub::is_element_stub(&child(&grid, 0)), "the part is deferred");

    let part = FrameworkElement::find_name(&grid, "Part").expect("realized through the templated parent");
    assert_eq!(part.type_index(), TypeIndex(TYPE_BORDER));
    assert!(child(&grid, 0).ptr_eq(&part));
    assert!(uno_props::namescope::templated_parent(&part).is_some_and(|owner| owner.ptr_eq(&control)));
    let Value::Object(brush) = part.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) else {
        panic!("the TemplateBinding attached");
    };
    assert_eq!(SolidColorBrush::color(&brush), Some(Color { a: 0xFF, r: 0xFF, g: 0, b: 0 }));
}

/// An element of a type that does not exist, below an element with `x:Load="False"`.
const UNPORTED_BELOW_DEFERRED: &str = r#"<StackPanel NS>
    <Border x:Name="deferred" x:Load="False"><StackPanel>
        <NoSuchElement/>
        <Border/>
    </StackPanel></Border>
    <Border x:Name="beside"/>
</StackPanel>"#;

#[test]
fn an_unported_type_below_a_deferred_element_fails_a_user_document() {
    let Err(error) = XamlReader::load(&UNPORTED_BELOW_DEFERRED.replace("NS", NS), None) else {
        panic!("loads an unknown type")
    };
    assert_eq!((error.position().line, error.message()), (3, "unknown type 'NoSuchElement'"));
}

#[test]
fn embedded_theme_data_keeps_a_deferred_element_without_its_unported_type() {
    let options = ParseOptions { drop_unresolved_entries: true, ..ParseOptions::untrusted() };
    let panel = XamlReader::load_with_options(&UNPORTED_BELOW_DEFERRED.replace("NS", NS), None, &options).expect("loads");
    let children = Panel::children(&panel).expect("children");
    assert_eq!(UIElementCollection::size(&children), 2);
    assert!(ElementStub::is_element_stub(&child(&panel, 0)));

    let deferred = FrameworkElement::find_name(&panel, "deferred").expect("deferred");
    assert_eq!(deferred.type_index(), TypeIndex(TYPE_BORDER));
    let Value::Object(inner) = deferred.get_value(PropertyIndex(uno_meta::tables::PROP_BORDER_CHILD)) else {
        panic!("the child of the deferred element");
    };
    let inner = Panel::children(&inner).expect("a panel");
    for index in 0..UIElementCollection::size(&inner) {
        let Ok(Value::Object(element)) = UIElementCollection::get_at(&inner, index) else { panic!("child {index}") };
        assert_eq!(element.type_index(), TypeIndex(TYPE_BORDER), "the unknown element is left out");
    }
    assert!(FrameworkElement::find_name(&panel, "beside").is_some_and(|beside| beside.ptr_eq(&child(&panel, 1))));
    let errors = uno_xaml::take_deferred_errors();
    assert!(!errors.is_empty() && errors.iter().all(|error| error.message() == "unknown type 'NoSuchElement'"), "{errors:?}");
}
