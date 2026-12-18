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
