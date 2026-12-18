//! Resource-loading suite (RES-07): `x:Uid` expansion from `.resw`, `ms-resource:` values and
//! `ms-appx:///` assets, all read through the package provider.

use std::ffi::c_void;

use uno_element::TextBlock;
use uno_imaging::{PackagePath, install_package_provider};
use uno_props::Value;
use uno_xaml::XamlReader;

const PRESENTATION: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
const XAML: &str = "http://schemas.microsoft.com/winfx/2006/xaml";

const NEUTRAL: &str = r#"<root>
  <data name="Title.Text"><value>Hello</value></data>
  <data name="Title.Content"><value>not a TextBlock member</value></data>
  <data name="Title.Width"><value>120</value></data>
  <data name="Label.AutomationProperties.Name"><value>Accessible</value></data>
  <data name="Label.[using:Microsoft.UI.Xaml.Controls]ToolTipService.ToolTip"><value>Tip</value></data>
  <data name="Greeting"><value>Hi</value></data>
</root>"#;

fn package(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
    match path.as_str() {
        "Strings/Resources.resw" => Some(NEUTRAL),
        _ => None,
    }
}

fn text_of(block: &uno_props::DependencyObject) -> String {
    match TextBlock::text(block) {
        Value::Str(text) => text.to_string(),
        other => panic!("Text is not a string: {other:?}"),
    }
}

#[test]
fn tracer_xuid_sets_text_block_text_from_resw() {
    install_package_provider(std::ptr::null_mut(), package);
    let xaml = format!(r#"<TextBlock xmlns="{PRESENTATION}" xmlns:x="{XAML}" x:Uid="Title"/>"#);
    let block = XamlReader::load(&xaml, None).expect("loads");
    assert_eq!(text_of(&block), "Hello");
}

#[test]
fn tracer_xuid_overrides_the_markup_value() {
    install_package_provider(std::ptr::null_mut(), package);
    let xaml = format!(r#"<TextBlock xmlns="{PRESENTATION}" xmlns:x="{XAML}" x:Uid="Title" Text="markup"/>"#);
    let block = XamlReader::load(&xaml, None).expect("loads");
    assert_eq!(text_of(&block), "Hello");
}

// ---- ms-resource values, x:Uid member rules, fonts (Task 2) ----

use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_WIDTH, PROP_IMAGE_SOURCE};
use uno_props::diagnostics::{self, DiagnosticKind};

const ASSET: &[u8] = b"png";

fn assets(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static [u8]> {
    match path.as_str() {
        "Assets/logo.png" | "Fonts/OpenSans.ttf" => Some(ASSET),
        _ => None,
    }
}

fn load(body: &str) -> uno_base::Strong<uno_props::DependencyObject> {
    install_package_provider(std::ptr::null_mut(), package);
    uno_imaging::install_package_bytes_provider(std::ptr::null_mut(), assets);
    let xaml = body.replace("XMLNS", &format!(r#"xmlns="{PRESENTATION}" xmlns:x="{XAML}""#));
    XamlReader::load(&xaml, None).expect("loads")
}

#[test]
fn xuid_key_for_a_member_the_target_lacks_is_ignored_and_others_convert() {
    // `Title.Content` names no TextBlock member: ignored, as Uno. `Title.Width` converts.
    let block = load(r#"<TextBlock XMLNS x:Uid="Title"/>"#);
    assert_eq!(text_of(&block), "Hello");
    assert_eq!(block.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)), Value::F64(120.0));
}

#[test]
fn xuid_sets_attached_and_using_qualified_members() {
    let block = load(r#"<TextBlock XMLNS x:Uid="Label"/>"#);
    let name = uno_meta::metadata_api::type_by_name("Microsoft.UI.Xaml.Automation.AutomationProperties")
        .and_then(|ty| uno_meta::metadata_api::property_by_name(ty, "Name"))
        .expect("AutomationProperties.Name");
    assert_eq!(block.get_value(name), Value::Str("Accessible".into()));
}

#[test]
fn ms_resource_attribute_resolves_through_the_resource_loader() {
    let block = load(r#"<TextBlock XMLNS Text="ms-resource:Greeting"/>"#);
    assert_eq!(text_of(&block), "Hi");
    let block = load(r#"<TextBlock XMLNS Text="ms-resource:///Resources/Greeting"/>"#);
    assert_eq!(text_of(&block), "Hi");
}

#[test]
fn ms_resource_file_uri_resolves_to_a_package_asset() {
    let image = load(r#"<Image XMLNS Source="ms-resource:///Files/Assets/logo.png"/>"#);
    let Value::Object(source) = image.get_value(PropertyIndex(PROP_IMAGE_SOURCE)) else {
        panic!("Image.Source is not set");
    };
    let uri = uno_imaging::BitmapImage::uri_source(&source).expect("UriSource");
    assert_eq!(uri.to_string(), "ms-appx:///Assets/logo.png");
}

#[test]
fn ms_resource_with_a_traversal_file_path_is_a_load_error() {
    install_package_provider(std::ptr::null_mut(), package);
    let xaml = format!(r#"<Image xmlns="{PRESENTATION}" Source="ms-resource:///Files/../x.png"/>"#);
    let error = XamlReader::load(&xaml, None).err().expect("refused");
    assert!(error.to_string().contains("ms-resource"), "{error}");
}

#[test]
fn missing_ms_resource_and_xuid_record_diagnostics_in_strict_mode() {
    diagnostics::set_strict(true);
    let _ = diagnostics::take_records();
    let block = load(r#"<TextBlock XMLNS Text="ms-resource:Nope"/>"#);
    assert_eq!(text_of(&block), "", "a missing key is the empty string, as GetString");
    let _ = load(r#"<TextBlock XMLNS x:Uid="Nobody"/>"#);
    let records = diagnostics::take_records();
    diagnostics::set_strict(false);
    let unresolved: Vec<_> = records.iter().filter(|r| r.kind == DiagnosticKind::ResourceUnresolved).collect();
    assert_eq!(unresolved.len(), 2, "{records:?}");
    assert_eq!(unresolved[0].key_or_path, "ms-resource:Nope");
    assert!(unresolved[0].position.is_some(), "positioned at the attribute");
}

#[test]
fn font_family_ms_appx_uri_is_checked_against_the_package() {
    diagnostics::set_strict(true);
    let _ = diagnostics::take_records();
    let _ok = load(r#"<TextBlock XMLNS FontFamily="ms-appx:///Fonts/OpenSans.ttf#Open Sans"/>"#);
    assert!(diagnostics::take_records().is_empty(), "a packaged font records nothing");
    let _missing = load(r#"<TextBlock XMLNS FontFamily="ms-appx:///Fonts/Missing.ttf#X"/>"#);
    let records = diagnostics::take_records();
    diagnostics::set_strict(false);
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].kind, DiagnosticKind::ResourceUnresolved);
    assert!(records[0].key_or_path.contains("Fonts/Missing.ttf"));

    let xaml = format!(r#"<TextBlock xmlns="{PRESENTATION}" FontFamily="ms-appx:///../Fonts/x.ttf#X"/>"#);
    let error = XamlReader::load(&xaml, None).err().expect("a traversal font URI is refused");
    assert!(error.to_string().contains("FontFamily"), "{error}");
}
