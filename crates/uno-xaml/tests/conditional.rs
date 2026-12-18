//! Conditional XAML suite (XAML-03): `mc:Ignorable` and conditional namespaces are decided
//! before schema resolution.

use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_BORDER, TYPE_GRID, TYPE_TEXTBLOCK};
use uno_xaml::{XamlDocument, XamlNode, parse};

const PRESENTATION: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

fn contract(name: &str, n: u16) -> String {
    format!("{PRESENTATION}?{name}(Windows.Foundation.UniversalApiContract,{n})")
}

/// Every object element's written name, in document order.
fn objects(doc: &XamlDocument) -> Vec<&str> {
    doc.nodes
        .iter()
        .filter_map(|n| match n {
            XamlNode::StartObject { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

/// Every member's written name, in document order.
fn members(doc: &XamlDocument) -> Vec<&str> {
    doc.nodes
        .iter()
        .filter_map(|n| match n {
            XamlNode::StartProperty { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn tracer_contract_element_kept_or_skipped_and_ignorable_attribute_dropped() {
    let xaml = format!(
        r#"<Grid xmlns="{PRESENTATION}"
      xmlns:mc="{MC}"
      xmlns:win="http://uno.ui/win"
      xmlns:contract7Present="{c7}"
      xmlns:contract15Present="{c15}"
      mc:Ignorable="win"
      win:SomeProperty="1">
  <contract7Present:Border/>
  <contract15Present:TextBlock>
    <Bogus/>
  </contract15Present:TextBlock>
</Grid>"#,
        c7 = contract("IsApiContractPresent", 7),
        c15 = contract("IsApiContractPresent", 15),
    );
    let doc = parse(&xaml, "t.xaml").unwrap();
    assert_eq!(objects(&doc), ["Grid", "contract7Present:Border"]);
    assert!(doc.nodes.iter().any(|n| matches!(
        n,
        XamlNode::StartObject { ty: Some(TypeIndex(t)), .. } if *t == TYPE_BORDER
    )));
    assert!(!doc.nodes.iter().any(|n| matches!(
        n,
        XamlNode::StartObject { ty: Some(TypeIndex(t)), .. } if *t == TYPE_TEXTBLOCK
    )));
    assert!(matches!(
        doc.nodes[0],
        XamlNode::StartObject { ty: Some(TypeIndex(t)), .. } if t == TYPE_GRID
    ));
    // Neither `mc:Ignorable` nor `win:SomeProperty` becomes a member, and nothing in the
    // skipped subtree (`Bogus`) reaches the unknown report.
    assert!(!members(&doc).iter().any(|m| m.contains(':')));
    assert!(doc.unknowns.is_empty(), "{:?}", doc.unknowns);
}

#[test]
fn tracer_contract_not_present_inverts() {
    let xaml = format!(
        r#"<Grid xmlns="{PRESENTATION}" xmlns:c7np="{c7}" xmlns:c15np="{c15}">
  <c7np:Border/>
  <c15np:Border/>
</Grid>"#,
        c7 = contract("IsApiContractNotPresent", 7),
        c15 = contract("IsApiContractNotPresent", 15),
    );
    let doc = parse(&xaml, "t.xaml").unwrap();
    assert_eq!(objects(&doc), ["Grid", "c15np:Border"]);
    assert!(doc.unknowns.is_empty());
}
