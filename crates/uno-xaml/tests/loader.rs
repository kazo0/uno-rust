//! Loader suite (XAML-04): `XamlReader::load` builds live object graphs from XAML text.

use uno_element::{Border, TextBlock};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_BORDER_BACKGROUND, TYPE_BORDER, TYPE_TEXTBLOCK};
use uno_props::namescope;
use uno_props::{SolidColorBrush, Value};
use uno_types::Color;
use uno_xaml::XamlReader;

const PRESENTATION: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
const XAML: &str = "http://schemas.microsoft.com/winfx/2006/xaml";

#[test]
fn tracer_border_with_named_text_block_loads_into_a_live_tree() {
    let xaml = format!(
        r#"<Border xmlns="{PRESENTATION}" xmlns:x="{XAML}" Background="Red"><TextBlock x:Name="label" Text="hi"/></Border>"#
    );
    let root = XamlReader::load(&xaml, None).expect("loads");
    assert_eq!(root.type_index(), TypeIndex(TYPE_BORDER));

    let Value::Object(brush) = root.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) else {
        panic!("Background is a brush object");
    };
    assert_eq!(
        SolidColorBrush::color(&brush),
        Some(Color { a: 0xFF, r: 0xFF, g: 0x00, b: 0x00 })
    );

    let child = Border::child(&root).expect("one child");
    assert_eq!(child.type_index(), TypeIndex(TYPE_TEXTBLOCK));
    assert_eq!(TextBlock::text(&child), Value::Str("hi".into()));

    let found = namescope::find_name(&root, "label").expect("x:Name registered");
    assert!(found.ptr_eq(&child));
}
