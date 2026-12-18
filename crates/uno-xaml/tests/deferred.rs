//! Deferred instantiation suite (TMPL-06): `x:Load` and `x:DeferLoadStrategy` put an
//! `ElementStub` in the tree, and `FindName` realizes the real element in its place.

use uno_element::element_stub::ElementStub;
use uno_element::{FrameworkElement, Panel, UIElementCollection};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_BORDER_BACKGROUND, TYPE_BORDER};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_base::Strong;
use uno_types::Color;
use uno_xaml::XamlReader;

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
