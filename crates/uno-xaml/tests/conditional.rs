//! Conditional XAML suite (XAML-03): `mc:Ignorable` and conditional namespaces are decided
//! before schema resolution.

use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_TAG, TYPE_BORDER, TYPE_GRID, TYPE_SETTER,
    TYPE_STATICRESOURCE, TYPE_TEXTBLOCK,
};
use uno_xaml::namespace::{PlatformProfile, UNIVERSAL_API_CONTRACT_LEVEL};
use uno_xaml::{ParseOptions, XamlDocument, XamlNode, parse, parse_with_options};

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

/// Every explicit member's written name (attributes and property elements), in document order.
fn members(doc: &XamlDocument) -> Vec<&str> {
    doc.nodes
        .iter()
        .filter_map(|n| match n {
            XamlNode::StartProperty {
                name,
                implicit: false,
                ..
            } => Some(name.as_str()),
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

fn conditional(predicate: &str) -> String {
    format!("{PRESENTATION}?{predicate}")
}

#[test]
fn is_type_present_follows_the_api_model() {
    let xaml = format!(
        r#"<Grid xmlns="{PRESENTATION}" xmlns:btn="{a}" xmlns:nobtn="{b}" xmlns:unk="{c}" xmlns:nounk="{d}">
  <btn:Border/>
  <nobtn:Border/>
  <unk:Border/>
  <nounk:TextBlock/>
</Grid>"#,
        a = conditional("IsTypePresent(Microsoft.UI.Xaml.Controls.Button)"),
        b = conditional("IsTypeNotPresent(Microsoft.UI.Xaml.Controls.Button)"),
        c = conditional("IsTypePresent(Some.Unknown.Type)"),
        d = conditional("IsTypeNotPresent(Some.Unknown.Type)"),
    );
    let doc = parse(&xaml, "t.xaml").unwrap();
    assert_eq!(objects(&doc), ["Grid", "btn:Border", "nounk:TextBlock"]);
    assert!(doc.unknowns.is_empty(), "{:?}", doc.unknowns);
}

#[test]
fn is_property_present_follows_the_api_model() {
    let xaml = format!(
        r#"<Grid xmlns="{PRESENTATION}" xmlns:p="{a}" xmlns:np="{b}">
  <p:Border/>
  <np:TextBlock/>
</Grid>"#,
        a = conditional("IsPropertyPresent(Microsoft.UI.Xaml.Controls.TextBlock,Text)"),
        b = conditional(
            "IsPropertyNotPresent(Microsoft.UI.Xaml.Controls.TextBlock,NoSuchProperty)"
        ),
    );
    let doc = parse(&xaml, "t.xaml").unwrap();
    assert_eq!(objects(&doc), ["Grid", "p:Border", "np:TextBlock"]);
}

#[test]
fn contract_levels_follow_the_universal_api_contract_constant() {
    use uno_xaml::namespace::evaluate_conditional_predicate;
    let ok = |p: &str| evaluate_conditional_predicate(p).unwrap();
    let level = UNIVERSAL_API_CONTRACT_LEVEL;
    assert!(ok(
        "IsApiContractPresent(Windows.Foundation.UniversalApiContract,7)"
    ));
    assert!(ok(&format!(
        "IsApiContractPresent(Windows.Foundation.UniversalApiContract, {level})"
    )));
    assert!(!ok(&format!(
        "IsApiContractPresent(Windows.Foundation.UniversalApiContract,{})",
        level + 1
    )));
    assert!(ok(&format!(
        "IsApiContractNotPresent(Windows.Foundation.UniversalApiContract,{})",
        level + 1
    )));
    assert!(!ok(
        "IsApiContractNotPresent(Windows.Foundation.UniversalApiContract,12)"
    ));
    // Major and minor form; Uno's table compares the major version only.
    assert!(ok(
        "IsApiContractPresent(Windows.Foundation.UniversalApiContract,7,1)"
    ));
    // Uno's ApiInformation table, not just UniversalApiContract.
    assert!(ok(
        "IsApiContractPresent(Windows.Foundation.FoundationContract,4)"
    ));
    assert!(!ok(
        "IsApiContractPresent(Windows.Foundation.FoundationContract,5)"
    ));
    // An unknown contract is absent, not an error.
    assert!(!ok("IsApiContractPresent(Contoso.MadeUpContract,1)"));
}

#[test]
fn ignorable_prefix_with_a_conditional_namespace_is_evaluated_not_ignored() {
    let xaml = format!(
        r#"<Grid xmlns="{PRESENTATION}" xmlns:mc="{MC}" xmlns:c7="{c7}" xmlns:c15="{c15}" mc:Ignorable="c7 c15">
  <c7:Border/>
  <c15:Border/>
</Grid>"#,
        c7 = contract("IsApiContractPresent", 7),
        c15 = contract("IsApiContractPresent", 15),
    );
    let doc = parse(&xaml, "t.xaml").unwrap();
    assert_eq!(objects(&doc), ["Grid", "c7:Border"]);
}

#[test]
fn ignorable_plain_prefixes_are_skipped_without_unknowns() {
    let xaml = format!(
        r#"<Grid xmlns="{PRESENTATION}" xmlns:mc="{MC}"
      xmlns:d="http://schemas.microsoft.com/expression/blend/2008"
      xmlns:todo="what"
      xmlns:win="{PRESENTATION}"
      mc:Ignorable="d todo win"
      d:DesignWidth="400" todo:Note="x" win:Tag="w">
  <d:DesignOnly><NoSuchType/></d:DesignOnly>
  <todo:Thing/>
  <win:Border/>
  <Border/>
</Grid>"#
    );
    let doc = parse(&xaml, "t.xaml").unwrap();
    assert_eq!(objects(&doc), ["Grid", "Border"]);
    assert!(
        members(&doc).iter().all(|m| !m.contains(':')),
        "{:?}",
        members(&doc)
    );
    assert!(doc.unknowns.is_empty(), "{:?}", doc.unknowns);
}

#[test]
fn ignorable_on_root_covers_descendants_and_a_redeclared_prefix_shadows_it() {
    let xaml = format!(
        r#"<Grid xmlns="{PRESENTATION}" xmlns:mc="{MC}" xmlns:d="http://design" mc:Ignorable="d">
  <Border>
    <Border.Child>
      <TextBlock d:Text="design"/>
    </Border.Child>
  </Border>
  <Grid xmlns:d="using:Microsoft.UI.Xaml.Controls">
    <d:Button/>
  </Grid>
</Grid>"#
    );
    let doc = parse(&xaml, "t.xaml").unwrap();
    assert_eq!(
        objects(&doc),
        ["Grid", "Border", "TextBlock", "Grid", "d:Button"]
    );
    assert!(!members(&doc).contains(&"d:Text"));
    assert!(doc.nodes.iter().any(|n| matches!(
        n,
        XamlNode::StartObject { ty: Some(TypeIndex(t)), name, .. }
            if *t == uno_meta::tables::TYPE_BUTTON && name == "d:Button"
    )));
    assert!(doc.unknowns.is_empty(), "{:?}", doc.unknowns);
}

#[test]
fn nested_skip_inside_a_kept_element_removes_only_its_own_subtree() {
    let xaml = format!(
        r#"<Grid xmlns="{PRESENTATION}" xmlns:keep="{k}" xmlns:skip="{s}">
  <keep:Border>
    <Grid>
      <skip:TextBlock><Border/></skip:TextBlock>
      <TextBlock Text="after"/>
    </Grid>
  </keep:Border>
  <Border/>
</Grid>"#,
        k = contract("IsApiContractPresent", 7),
        s = contract("IsApiContractNotPresent", 7),
    );
    let doc = parse(&xaml, "t.xaml").unwrap();
    assert_eq!(
        objects(&doc),
        ["Grid", "keep:Border", "Grid", "TextBlock", "Border"]
    );
    // The node stream stays balanced.
    let opens = doc
        .nodes
        .iter()
        .filter(|n| matches!(n, XamlNode::StartObject { .. }))
        .count();
    let closes = doc
        .nodes
        .iter()
        .filter(|n| matches!(n, XamlNode::EndObject))
        .count();
    assert_eq!(opens, closes);
    assert!(doc.unknowns.is_empty(), "{:?}", doc.unknowns);
}

#[test]
fn nested_skip_never_resolves_a_type_from_a_skipped_namespace() {
    let xaml = format!(
        r#"<Grid xmlns="{PRESENTATION}" xmlns:skip="{s}" xmlns:skipusing="using:Nowhere?IsTypePresent(Nowhere.Type)">
  <skip:TypeThatDoesNotExist Bogus="1"><skip:AlsoMissing/></skip:TypeThatDoesNotExist>
  <skipusing:Missing/>
  <Border skip:NotAProperty="1"/>
</Grid>"#,
        s = conditional("IsTypePresent(Some.Unknown.Type)"),
    );
    let doc = parse(&xaml, "t.xaml").unwrap();
    assert_eq!(objects(&doc), ["Grid", "Border"]);
    assert!(members(&doc).is_empty(), "{:?}", members(&doc));
    assert!(doc.unknowns.is_empty(), "{:?}", doc.unknowns);
}

#[test]
fn unknown_predicate_is_a_positioned_error() {
    let xaml = format!(
        "<Grid xmlns=\"{PRESENTATION}\">\n  <Border xmlns:b=\"{b}\"/>\n</Grid>",
        b = conditional("Bogus(1)")
    );
    let err = parse(&xaml, "bad.xaml").unwrap_err();
    assert_eq!((err.line, err.column), (2, 3));
    assert!(err.message.contains("Bogus"), "{}", err.message);
    assert!(err.to_string().starts_with("bad.xaml:2:3: "), "{err}");
}

#[test]
fn unknown_predicate_malformed_and_missing_argument_forms_are_errors() {
    for predicate in [
        "IsApiContractPresent",
        "IsApiContractPresent(Windows.Foundation.UniversalApiContract,7",
        "IsApiContractPresent(Windows.Foundation.UniversalApiContract)",
        "IsApiContractPresent(Windows.Foundation.UniversalApiContract,seven)",
        "IsApiContractPresent(Windows.Foundation.UniversalApiContract,1,2,3)",
        "IsTypePresent()",
        "IsTypePresent(A,B)",
        "IsPropertyPresent(Microsoft.UI.Xaml.Controls.TextBlock)",
    ] {
        let xaml = format!(
            "<Grid xmlns=\"{PRESENTATION}\" xmlns:c=\"{c}\"/>",
            c = conditional(predicate)
        );
        let err = parse(&xaml, "bad.xaml").expect_err(predicate);
        assert_eq!((err.line, err.column), (1, 1), "{predicate}");
    }
}

/// The conditional prefixes the Uno FluentTheme resources declare (CommandBar, CalendarView,
/// MenuFlyout and RevealBrush theme resources at uno@2644c82a6f).
fn fluent_dictionary() -> String {
    let c = |name: &str, n: u16| contract(name, n);
    format!(
        r#"<ResourceDictionary xmlns="{PRESENTATION}"
  xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
  xmlns:media="using:Microsoft.UI.Xaml.Media"
  xmlns:contract4Present="{c4}"
  xmlns:contract6Present="{c6}"
  xmlns:contract7Present="{c7}"
  xmlns:contract7NotPresent="{c7n}"
  xmlns:contract8Present="{c8}"
  xmlns:contract12Present="{c12}"
  xmlns:contract12NotPresent="{c12n}"
  xmlns:revealBrushPresent="{PRESENTATION}?IsTypePresent(Microsoft.UI.Xaml.Media.RevealBrush)">
  <contract4Present:StaticResource x:Key="K4" ResourceKey="A"/>
  <contract6Present:StaticResource x:Key="K6" ResourceKey="A"/>
  <contract7NotPresent:StaticResource x:Key="CommandBarBackgroundOpen" ResourceKey="SolidBackgroundFillColorBaseBrush"/>
  <contract7Present:StaticResource x:Key="CommandBarBackgroundOpen" ResourceKey="AcrylicInAppFillColorDefaultBrush"/>
  <contract8Present:StaticResource x:Key="K8" ResourceKey="A"/>
  <contract12NotPresent:StaticResource x:Key="K12" ResourceKey="Old"/>
  <contract12Present:StaticResource x:Key="K12" ResourceKey="New"/>
  <Style x:Key="RevealStyle" TargetType="Button">
    <revealBrushPresent:Setter Target="RootGrid.(media:RevealBrush.State)" Value="PointerOver"/>
    <Setter Property="Padding" Value="1"/>
  </Style>
</ResourceDictionary>"#,
        c4 = c("IsApiContractPresent", 4),
        c6 = c("IsApiContractPresent", 6),
        c7 = c("IsApiContractPresent", 7),
        c7n = c("IsApiContractNotPresent", 7),
        c8 = c("IsApiContractPresent", 8),
        c12 = c("IsApiContractPresent", 12),
        c12n = c("IsApiContractNotPresent", 12),
    )
}

/// The `x:Key` value of every kept `StaticResource`, with its `ResourceKey`.
fn kept_static_resources(doc: &XamlDocument) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_static = false;
    let mut key = String::new();
    let mut last_member = String::new();
    for n in &doc.nodes {
        match n {
            XamlNode::StartObject { name, .. } => in_static = name.ends_with(":StaticResource"),
            XamlNode::Directive { value, .. } if in_static => key = value.clone(),
            XamlNode::StartProperty { name, .. } => last_member = name.clone(),
            XamlNode::Value { text, .. } if in_static && last_member == "ResourceKey" => {
                out.push(format!("{key}={text}"));
            }
            _ => {}
        }
    }
    out
}

fn with_profile(xaml: &str, profile: PlatformProfile) -> XamlDocument {
    let opts = ParseOptions {
        profile,
        ..ParseOptions::untrusted()
    };
    parse_with_options(xaml, "t.xaml", &opts).unwrap()
}

#[test]
fn fluent_contract_prefixes_keep_the_present_branch_on_both_profiles() {
    let xaml = fluent_dictionary();
    for profile in [PlatformProfile::SkiaDesktop, PlatformProfile::WebAssembly] {
        let doc = with_profile(&xaml, profile);
        assert_eq!(
            kept_static_resources(&doc),
            [
                "K4=A",
                "K6=A",
                "CommandBarBackgroundOpen=AcrylicInAppFillColorDefaultBrush",
                "K8=A",
                "K12=New",
            ],
            "{profile:?}"
        );
        assert!(
            doc.nodes.iter().any(|n| matches!(
                n,
                XamlNode::StartObject { ty: Some(TypeIndex(t)), .. } if *t == TYPE_STATICRESOURCE
            )),
            "kept conditional elements resolve their type"
        );
        // RevealBrush is not in the API model (nor in WinUI 3), so its setter is skipped.
        assert!(!objects(&doc).contains(&"revealBrushPresent:Setter"));
        assert_eq!(objects(&doc).iter().filter(|o| **o == "Setter").count(), 1);
        assert!(doc.unknowns.is_empty(), "{profile:?}: {:?}", doc.unknowns);
    }
}

#[test]
fn fluent_contract_level_is_the_platform_constant() {
    assert_eq!(PlatformProfile::current(), PlatformProfile::SkiaDesktop);
    assert_eq!(
        ParseOptions::untrusted().profile,
        PlatformProfile::current()
    );
    // The FluentTheme corpus never asks for more than level 12.
    const { assert!(UNIVERSAL_API_CONTRACT_LEVEL >= 12) };
}

/// Uno.Themes style: `win`/`not_win` platform prefixes, Uno.Cupertino `CalendarView.xaml` and
/// `ProgressRing.xaml` shapes at uno.themes@f4012e9c.
fn uno_themes_document() -> String {
    format!(
        r#"<ResourceDictionary xmlns="{PRESENTATION}"
  xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
  xmlns:mc="{MC}"
  xmlns:d="http://schemas.microsoft.com/expression/blend/2008"
  xmlns:win="{PRESENTATION}"
  xmlns:not_win="http://uno.ui/not_win"
  xmlns:wasm="http://uno.ui/wasm"
  xmlns:desktop="http://uno.ui/desktop"
  mc:Ignorable="d not_win wasm desktop lottie_not_win">
  <Style x:Key="CupertinoCalendarViewStyle" TargetType="CalendarView">
    <win:Setter Property="SelectedForeground" Value="Red"/>
    <not_win:Setter Property="SelectedForeground" Value="Blue"/>
  </Style>
  <Border x:Key="Sample" d:DesignWidth="10" win:Height="5" not_win:Margin="1" wasm:Visibility="Collapsed" desktop:Tag="desk"/>
</ResourceDictionary>"#
    )
}

#[test]
fn uno_themes_platform_prefixes_on_skia_desktop() {
    let doc = with_profile(&uno_themes_document(), PlatformProfile::SkiaDesktop);
    assert_eq!(
        objects(&doc),
        ["ResourceDictionary", "Style", "not_win:Setter", "Border"]
    );
    assert!(doc.nodes.iter().any(|n| matches!(
        n,
        XamlNode::StartObject { ty: Some(TypeIndex(t)), name, .. }
            if *t == TYPE_SETTER && name == "not_win:Setter"
    )));
    let margin = doc.nodes.iter().find_map(|n| match n {
        XamlNode::StartProperty { prop, name, .. } if name == "not_win:Margin" => Some(*prop),
        _ => None,
    });
    assert_eq!(
        margin,
        Some(Some(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)))
    );
    let tag = doc.nodes.iter().find_map(|n| match n {
        XamlNode::StartProperty { prop, name, .. } if name == "desktop:Tag" => Some(*prop),
        _ => None,
    });
    assert_eq!(tag, Some(Some(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG))));
    let m = members(&doc);
    assert!(!m.contains(&"win:Height"), "{m:?}");
    assert!(!m.contains(&"wasm:Visibility"), "{m:?}");
    assert!(!m.contains(&"d:DesignWidth"), "{m:?}");
    assert!(doc.unknowns.is_empty(), "{:?}", doc.unknowns);
}

#[test]
fn uno_themes_platform_prefixes_on_webassembly() {
    let doc = with_profile(&uno_themes_document(), PlatformProfile::WebAssembly);
    assert_eq!(
        objects(&doc),
        ["ResourceDictionary", "Style", "not_win:Setter", "Border"]
    );
    let m = members(&doc);
    assert!(m.contains(&"not_win:Margin"), "{m:?}");
    assert!(m.contains(&"wasm:Visibility"), "{m:?}");
    assert!(!m.contains(&"desktop:Tag"), "{m:?}");
    assert!(!m.contains(&"win:Height"), "{m:?}");
    assert!(doc.unknowns.is_empty(), "{:?}", doc.unknowns);
}
