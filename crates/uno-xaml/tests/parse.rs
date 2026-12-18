//! Front-end parser suite (XAML-01).

use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_TEXTBLOCK_TEXT, TYPE_BORDER, TYPE_TEXTBLOCK};
use uno_xaml::{SourcePos, XamlNode, parse};

const PRESENTATION: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";

fn at(line: u32, column: u32) -> SourcePos {
    SourcePos {
        file: 0,
        line,
        column,
    }
}

#[test]
fn tracer_border_with_default_namespace_is_typed_and_positioned() {
    let doc = parse(&format!("<Border xmlns=\"{PRESENTATION}\"/>"), "t.xaml").unwrap();
    assert_eq!(
        doc.nodes,
        vec![
            XamlNode::StartObject {
                ty: Some(TypeIndex(TYPE_BORDER)),
                name: "Border".to_owned(),
                pos: at(1, 1),
            },
            XamlNode::EndObject,
        ]
    );
    assert_eq!(doc.namespaces.len(), 1);
    assert_eq!(doc.namespaces[0].prefix, None);
    assert_eq!(doc.namespaces[0].uri, PRESENTATION);
    assert!(doc.unknowns.is_empty());
}

#[test]
fn tracer_textblock_text_attribute_resolves_property_and_value() {
    let doc = parse("<TextBlock Text=\"hi\"/>", "t.xaml").unwrap();
    assert_eq!(
        doc.nodes,
        vec![
            XamlNode::StartObject {
                ty: Some(TypeIndex(TYPE_TEXTBLOCK)),
                name: "TextBlock".to_owned(),
                pos: at(1, 1),
            },
            XamlNode::StartProperty {
                prop: Some(PropertyIndex(PROP_TEXTBLOCK_TEXT)),
                name: "Text".to_owned(),
                pos: at(1, 12),
                implicit: false,
                collection: false,
            },
            XamlNode::Value {
                text: "hi".to_owned(),
                pos: at(1, 12),
            },
            XamlNode::EndProperty,
            XamlNode::EndObject,
        ]
    );
}

#[test]
fn tracer_positions_follow_lines_and_columns() {
    let doc = parse(
        "<Border>\n  <TextBlock\n     Text=\"x\"/>\n</Border>",
        "t.xaml",
    )
    .unwrap();
    let positions: Vec<SourcePos> = doc
        .nodes
        .iter()
        .filter_map(|n| match n {
            XamlNode::StartObject { pos, .. } | XamlNode::StartProperty { pos, .. } => Some(*pos),
            _ => None,
        })
        .collect();
    assert_eq!(positions, vec![at(1, 1), at(2, 3), at(3, 6)]);
}

#[test]
fn tracer_unclosed_tag_is_a_positioned_error() {
    let err = parse("<Border", "bad.xaml").unwrap_err();
    assert_eq!(err.file, "bad.xaml");
    assert_eq!(err.line, 1);
    assert!(err.to_string().starts_with("bad.xaml:1:"), "{err}");
}
