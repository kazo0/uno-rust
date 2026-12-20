//! Front-end parser suite (XAML-01).

use uno_meta::dynamic_metadata;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_CONTENTCONTROL_CONTENT, PROP_GRID_ROW, PROP_GRID_ROWDEFINITIONS, PROP_PANEL_CHILDREN,
    PROP_SETTER_PROPERTY, PROP_SETTER_TARGET, PROP_SETTER_VALUE, PROP_TEXTBLOCK_TEXT, TYPE_BORDER,
    TYPE_BUTTON, TYPE_GRID, TYPE_SETTER, TYPE_TEXTBLOCK, TYPE_UIELEMENT,
};
use uno_xaml::{DirectiveKind, SourcePos, Unknown, UnknownKind, XamlNode, parse};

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
            XamlNode::StartObject { pos, .. }
            | XamlNode::StartProperty {
                pos,
                implicit: false,
                ..
            } => Some(*pos),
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

const X: &str = "http://schemas.microsoft.com/winfx/2006/xaml";

fn obj(ty: u32, name: &str, line: u32, column: u32) -> XamlNode {
    XamlNode::StartObject {
        ty: Some(TypeIndex(ty)),
        name: name.to_owned(),
        pos: at(line, column),
    }
}

fn prop(id: u32, name: &str, pos: SourcePos, implicit: bool, collection: bool) -> XamlNode {
    XamlNode::StartProperty {
        prop: Some(PropertyIndex(id)),
        name: name.to_owned(),
        pos,
        implicit,
        collection,
    }
}

#[test]
fn property_element_is_a_collection_property_with_an_implicit_add() {
    let doc = parse(
        "<Grid><Grid.RowDefinitions><RowDefinition/></Grid.RowDefinitions></Grid>",
        "t.xaml",
    )
    .unwrap();
    let row_definition =
        uno_meta::metadata_api::type_by_name("Microsoft.UI.Xaml.Controls.RowDefinition").unwrap();
    assert_eq!(
        doc.nodes,
        vec![
            obj(TYPE_GRID, "Grid", 1, 1),
            prop(
                PROP_GRID_ROWDEFINITIONS,
                "Grid.RowDefinitions",
                at(1, 7),
                false,
                true
            ),
            obj(row_definition.0, "RowDefinition", 1, 28),
            XamlNode::EndObject,
            XamlNode::EndProperty,
            XamlNode::EndObject,
        ]
    );
    assert!(doc.unknowns.is_empty(), "{:?}", doc.unknowns);
}

#[test]
fn property_element_setter_target_resolves_qualified_property() {
    let doc = parse(
        "<Setter><Setter.Target>Foo.Bar</Setter.Target></Setter>",
        "t.xaml",
    )
    .unwrap();
    assert_eq!(
        doc.nodes,
        vec![
            obj(TYPE_SETTER, "Setter", 1, 1),
            prop(PROP_SETTER_TARGET, "Setter.Target", at(1, 9), false, false),
            XamlNode::Text {
                text: "Foo.Bar".to_owned(),
                pos: at(1, 24),
            },
            XamlNode::EndProperty,
            XamlNode::EndObject,
        ]
    );
}

#[test]
fn content_property_receives_element_text() {
    let doc = parse("<Button>Click me</Button>", "t.xaml").unwrap();
    assert_eq!(
        doc.nodes,
        vec![
            obj(TYPE_BUTTON, "Button", 1, 1),
            prop(
                PROP_CONTENTCONTROL_CONTENT,
                "Content",
                at(1, 9),
                true,
                false
            ),
            XamlNode::Text {
                text: "Click me".to_owned(),
                pos: at(1, 9),
            },
            XamlNode::EndProperty,
            XamlNode::EndObject,
        ]
    );
}

#[test]
fn implicit_collection_adds_children_to_panel_children() {
    let doc = parse("<Grid>\n <TextBlock/>\n <TextBlock/>\n</Grid>", "t.xaml").unwrap();
    assert_eq!(
        doc.nodes,
        vec![
            obj(TYPE_GRID, "Grid", 1, 1),
            prop(PROP_PANEL_CHILDREN, "Children", at(2, 2), true, true),
            obj(TYPE_TEXTBLOCK, "TextBlock", 2, 2),
            XamlNode::EndObject,
            obj(TYPE_TEXTBLOCK, "TextBlock", 3, 2),
            XamlNode::EndObject,
            XamlNode::EndProperty,
            XamlNode::EndObject,
        ]
    );
}

#[test]
fn setter_value_attribute_stays_a_raw_value() {
    let doc = parse("<Setter Property=\"Background\" Value=\"Red\"/>", "t.xaml").unwrap();
    assert_eq!(
        doc.nodes,
        vec![
            obj(TYPE_SETTER, "Setter", 1, 1),
            prop(PROP_SETTER_PROPERTY, "Property", at(1, 9), false, false),
            XamlNode::Value {
                text: "Background".to_owned(),
                pos: at(1, 9),
            },
            XamlNode::EndProperty,
            prop(PROP_SETTER_VALUE, "Value", at(1, 31), false, false),
            XamlNode::Value {
                text: "Red".to_owned(),
                pos: at(1, 31),
            },
            XamlNode::EndProperty,
            XamlNode::EndObject,
        ]
    );
}

#[test]
fn attached_property_attribute_resolves_owner_type() {
    let doc = parse("<Border Grid.Row=\"1\"/>", "t.xaml").unwrap();
    assert_eq!(
        doc.nodes[1],
        prop(PROP_GRID_ROW, "Grid.Row", at(1, 9), false, false)
    );
    assert!(doc.unknowns.is_empty(), "{:?}", doc.unknowns);
}

#[test]
fn using_prefix_resolves_through_the_clr_namespace_not_presentation() {
    let control =
        dynamic_metadata::register_type("MyApp.Controls.MyControl", TypeIndex(TYPE_UIELEMENT))
            .unwrap();
    let doc = parse(
        &format!(
            "<Grid xmlns=\"{PRESENTATION}\" xmlns:local=\"using:MyApp.Controls\"><local:MyControl/><local:Border/></Grid>"
        ),
        "t.xaml",
    )
    .unwrap();
    let objects: Vec<(Option<TypeIndex>, &str)> = doc
        .nodes
        .iter()
        .filter_map(|n| match n {
            XamlNode::StartObject { ty, name, .. } => Some((*ty, name.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        objects,
        vec![
            (Some(TypeIndex(TYPE_GRID)), "Grid"),
            (Some(control), "local:MyControl"),
            (None, "local:Border"),
        ]
    );
    assert_eq!(doc.namespaces.len(), 2);
    assert_eq!(doc.namespaces[1].prefix.as_deref(), Some("local"));
    assert_eq!(doc.namespaces[1].uri, "using:MyApp.Controls");
    assert_eq!(doc.unknowns[0].kind, UnknownKind::Type);
}

#[test]
fn directive_nodes_for_every_x_directive() {
    let doc = parse(
        &format!(
            "<TextBlock xmlns:x=\"{X}\" x:Name=\"foo\" x:Uid=\"bar\" x:Load=\"False\" x:DeferLoadStrategy=\"Lazy\" x:Key=\"k\" x:Shared=\"False\" x:Phase=\"1\" x:Class=\"App.Main\" x:FieldModifier=\"public\" x:Type=\"{{x:Type Button}}\" x:Null=\"True\"/>"
        ),
        "t.xaml",
    )
    .unwrap();
    let directives: Vec<(DirectiveKind, &str)> = doc
        .nodes
        .iter()
        .filter_map(|n| match n {
            XamlNode::Directive { kind, value, .. } => Some((*kind, value.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        directives,
        vec![
            (DirectiveKind::Name, "foo"),
            (DirectiveKind::Uid, "bar"),
            (DirectiveKind::Load, "False"),
            (DirectiveKind::DeferLoadStrategy, "Lazy"),
            (DirectiveKind::Key, "k"),
            (DirectiveKind::Shared, "False"),
            (DirectiveKind::Phase, "1"),
            (DirectiveKind::Class, "App.Main"),
            (DirectiveKind::FieldModifier, "public"),
            (DirectiveKind::Type, "{x:Type Button}"),
            (DirectiveKind::Null, "True"),
        ]
    );
    let first = doc.nodes.iter().find_map(|n| match n {
        XamlNode::Directive { pos, .. } => Some(*pos),
        _ => None,
    });
    assert_eq!(first, Some(at(1, 67)));
    assert!(doc.unknowns.is_empty(), "{:?}", doc.unknowns);
}

#[test]
fn unknown_prefix_and_property_are_retained_not_fatal() {
    let doc = parse("<Foo:Bar Baz=\"1\"/>", "t.xaml").unwrap();
    assert_eq!(
        doc.unknowns,
        vec![
            Unknown {
                kind: UnknownKind::Prefix,
                raw_name: "Foo:Bar".to_owned(),
                pos: at(1, 1),
            },
            Unknown {
                kind: UnknownKind::Property,
                raw_name: "Baz".to_owned(),
                pos: at(1, 10),
            },
        ]
    );
    assert!(doc.namespaces.is_empty());
}

#[test]
fn unknown_type_and_property_on_known_type_are_retained() {
    let doc = parse("<Grid><Bogus/><Border Nope=\"1\"/></Grid>", "t.xaml").unwrap();
    let kinds: Vec<(UnknownKind, &str)> = doc
        .unknowns
        .iter()
        .map(|u| (u.kind, u.raw_name.as_str()))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (UnknownKind::Type, "Bogus"),
            (UnknownKind::Property, "Nope")
        ]
    );
}

#[test]
fn depth_limit_rejects_200_levels_with_a_position() {
    let text = format!("{}{}", "<Grid>\n".repeat(200), "</Grid>".repeat(200));
    let err = parse(&text, "deep.xaml").unwrap_err();
    assert_eq!((err.line, err.column), (129, 1), "{err}");
}

#[test]
fn doctype_with_entity_is_rejected_and_never_expanded() {
    let err = parse(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE x [<!ENTITY e \"boom\">]>\n<Border Tag=\"&e;\"/>",
        "dtd.xaml",
    )
    .unwrap_err();
    assert_eq!((err.line, err.column), (2, 1), "{err}");
    assert!(!err.message.contains("boom"));
}

#[test]
fn oversized_document_is_rejected_before_tokenizing() {
    let text = format!("<Border Tag=\"{}\"/>", "a".repeat(1024 * 1024));
    let err = parse(&text, "big.xaml").unwrap_err();
    assert_eq!((err.line, err.column), (1, 1));
}

#[test]
fn initialization_text_intrinsics_and_template_roots_are_not_unknowns() {
    let doc = parse(
        r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
  <x:Double x:Key="d">4</x:Double>
  <x:String x:Key="s">a</x:String>
  <x:Boolean x:Key="b">True</x:Boolean>
  <x:Int32 x:Key="i">1</x:Int32>
  <Thickness x:Key="t">1,2</Thickness>
  <Visibility x:Key="v">Collapsed</Visibility>
  <FontFamily x:Key="f">Segoe UI</FontFamily>
  <ControlTemplate x:Key="ct"><Border/></ControlTemplate>
  <DataTemplate x:Key="dt"><Border/></DataTemplate>
  <ItemsPanelTemplate x:Key="ip"><StackPanel/></ItemsPanelTemplate>
  <x:Decimal x:Key="unknown">1</x:Decimal>
</ResourceDictionary>"#,
        "t.xaml",
    )
    .expect("parses");
    let names: Vec<&str> = doc.unknowns.iter().map(|u| u.raw_name.as_str()).collect();
    assert_eq!(names, ["x:Decimal"], "{:?}", doc.unknowns);
}

// ---- Mixed-content whitespace (XAML-06; winui XamlPullParser.cpp Logic_TextContent) ----

/// Every text node of a document, in order.
fn texts(xaml: &str) -> Vec<String> {
    parse(xaml, "t.xaml")
        .unwrap()
        .nodes
        .into_iter()
        .filter_map(|n| match n {
            XamlNode::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

#[test]
fn text_before_an_inline_element_keeps_its_trailing_space() {
    let xaml = format!("<TextBlock xmlns=\"{PRESENTATION}\"><Span>Where <Bold>is</Bold></Span></TextBlock>");
    assert_eq!(texts(&xaml), ["Where ", "is"]);
}

#[test]
fn space_only_runs_between_inlines_survive_and_the_ends_are_trimmed() {
    let xaml = format!(
        "<TextBlock xmlns=\"{PRESENTATION}\">\n   <Bold>A</Bold>   \n  <Italic>B</Italic>  tail  \n</TextBlock>"
    );
    assert_eq!(texts(&xaml), ["A", " ", "B", " tail"]);
}

#[test]
fn whitespace_next_to_a_line_break_is_trimmed_on_both_sides() {
    let xaml = format!("<TextBlock xmlns=\"{PRESENTATION}\">  before  <LineBreak/>  after  <LineBreak/> <Run>x</Run></TextBlock>");
    assert_eq!(texts(&xaml), ["before", "after", "x"]);
}

#[test]
fn xml_space_preserve_keeps_text_verbatim_and_is_inherited() {
    let xaml = format!(
        "<StackPanel xmlns=\"{PRESENTATION}\" xml:space=\"preserve\"><TextBlock>  a\n\tb  <Bold>c</Bold>  <LineBreak/>  </TextBlock></StackPanel>"
    );
    // The last run is whitespace alone before the end tag after a child: WinUI discards it even
    // when preserved (`Logic_IsDiscardableWhitespace`, XamlPullParser.cpp:1096).
    assert_eq!(texts(&xaml), ["  a\n\tb  ", "c", "  "]);
    // `xml:space` is not a member and not an unknown.
    let doc = parse(&xaml, "t.xaml").unwrap();
    assert!(doc.unknowns.is_empty(), "{:?}", doc.unknowns);
    assert!(!doc.nodes.iter().any(|n| matches!(n, XamlNode::StartProperty { name, .. } if name.contains("space"))));
    // `xml:space="default"` turns it back off for a subtree.
    let xaml = format!(
        "<StackPanel xmlns=\"{PRESENTATION}\" xml:space=\"preserve\"><TextBlock xml:space=\"default\">  a  <Bold>c</Bold>  </TextBlock></StackPanel>"
    );
    assert_eq!(texts(&xaml), ["a ", "c"]);
}

#[test]
fn whitespace_between_children_of_a_non_text_collection_is_dropped() {
    let xaml = format!("<Grid xmlns=\"{PRESENTATION}\">\n  <Border/>  \n  <Border/>\n</Grid>");
    assert!(texts(&xaml).is_empty());
    let xaml = format!("<TextBlock xmlns=\"{PRESENTATION}\">  Hello   world  </TextBlock>");
    assert_eq!(texts(&xaml), ["Hello world"]);
}
