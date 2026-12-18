//! Resource-loader suite (RES-07): `.resw` tables read through the package provider, looked up
//! per culture by `ResourceLoader`.

use std::ffi::c_void;

use uno_appmodel::{ReswError, ReswTable, ResourceLoader};
use uno_imaging::{PackagePath, install_package_provider};

const NEUTRAL: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<root>
  <data name="Title.Text" xml:space="preserve"><value>Hello</value></data>
  <data name="Greeting"><value>Hi</value></data>
</root>"#;

fn package(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
    match path.as_str() {
        "Strings/Resources.resw" => Some(NEUTRAL),
        _ => None,
    }
}

#[test]
fn tracer_get_string_reads_the_neutral_resw_through_the_package_provider() {
    install_package_provider(std::ptr::null_mut(), package);
    let loader = ResourceLoader::get_for_current_view(None);
    assert_eq!(loader.get_string("Greeting"), "Hi");
    assert_eq!(loader.get_string("Title.Text"), "Hello");
    // WinUI addresses an x:Uid entry as `Uid/Property`.
    assert_eq!(loader.get_string("Title/Text"), "Hello");
    assert_eq!(ResourceLoader::get_for_view_independent_use(None).get_string("Greeting"), "Hi");
}

#[test]
fn tracer_missing_key_is_the_empty_string() {
    install_package_provider(std::ptr::null_mut(), package);
    let loader = ResourceLoader::get_for_current_view(None);
    assert_eq!(loader.get_string("Nope"), "");
    assert_eq!(loader.lookup("Nope"), Ok(None));
    // A loader whose file does not exist finds nothing either.
    assert_eq!(ResourceLoader::get_for_current_view(Some("Other")).get_string("Greeting"), "");
}

#[test]
fn resw_parse_rejects_doctype_oversize_and_non_resw_documents() {
    let doctype = r#"<!DOCTYPE root [<!ENTITY a "b">]><root><data name="k"><value>&a;</value></data></root>"#;
    assert!(matches!(ReswTable::parse(doctype), Err(ReswError::Xml(_))));
    assert!(matches!(ReswTable::parse("<root><data"), Err(ReswError::Xml(_))));
    assert_eq!(ReswTable::parse("<notroot/>"), Err(ReswError::NotResw));
    let big = format!("<root>{}</root>", " ".repeat(uno_appmodel::resw::MAX_RESW_BYTES));
    assert!(matches!(ReswTable::parse(&big), Err(ReswError::TooLarge(_))));
    let table = ReswTable::parse(NEUTRAL).expect("valid");
    assert_eq!(table.get("Greeting"), Some("Hi"));
}
