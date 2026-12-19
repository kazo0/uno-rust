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

// ---- culture fallback, ms-resource, qualifiers and fonts (Task 2) ----

const FR_FR: &str = r#"<root><data name="OnlyFrFr"><value>fr-FR</value></data><data name="Both"><value>exact</value></data></root>"#;
const FR: &str = r#"<root><data name="OnlyFr"><value>fr</value></data><data name="Both"><value>parent</value></data></root>"#;
const NEUTRAL_FALLBACK: &str = r#"<root><data name="OnlyNeutral"><value>neutral</value></data><data name="Both"><value>neutral</value></data></root>"#;
const OTHER_MAP: &str = r#"<root><data name="Title"><value>other map</value></data></root>"#;

fn cultured(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
    match path.as_str() {
        "Strings/fr-FR/Resources.resw" => Some(FR_FR),
        "Strings/fr/Resources.resw" => Some(FR),
        "Strings/Resources.resw" => Some(NEUTRAL_FALLBACK),
        "Strings/Other.resw" => Some(OTHER_MAP),
        _ => None,
    }
}

#[test]
fn culture_fallback_walks_exact_tag_then_parent_then_neutral() {
    install_package_provider(std::ptr::null_mut(), cultured);
    uno_appmodel::ApplicationLanguages::set_primary_language_override(Some("fr-FR"));
    let loader = ResourceLoader::get_for_current_view(None);
    assert_eq!(loader.get_string("Both"), "exact");
    assert_eq!(loader.get_string("OnlyFrFr"), "fr-FR");
    assert_eq!(loader.get_string("OnlyFr"), "fr", "the parent subtag is tried after the exact tag");
    assert_eq!(loader.get_string("OnlyNeutral"), "neutral");
    assert_eq!(loader.get_string("Missing"), "");
}

#[test]
fn culture_fallback_follows_primary_language_override_changes() {
    install_package_provider(std::ptr::null_mut(), cultured);
    let loader = ResourceLoader::get_for_current_view(None);
    uno_appmodel::ApplicationLanguages::set_primary_language_override(Some("fr-CA"));
    assert_eq!(loader.get_string("Both"), "parent", "fr-CA has no table; fr answers");
    uno_appmodel::ApplicationLanguages::set_primary_language_override(None);
    assert_eq!(loader.get_string("Both"), "neutral");
    assert_eq!(
        uno_appmodel::ApplicationLanguages::languages(),
        vec!["en-US".to_owned()],
        "Languages without an override is the manifest list"
    );
}

#[test]
fn ms_resource_get_string_for_uri_handles_short_and_path_forms() {
    install_package_provider(std::ptr::null_mut(), cultured);
    uno_appmodel::ApplicationLanguages::set_primary_language_override(None);
    assert_eq!(ResourceLoader::get_string_for_uri("ms-resource:OnlyNeutral").as_deref(), Ok("neutral"));
    assert_eq!(ResourceLoader::get_string_for_uri("ms-resource:///OnlyNeutral").as_deref(), Ok("neutral"));
    assert_eq!(ResourceLoader::get_string_for_uri("ms-resource:///Resources/OnlyNeutral").as_deref(), Ok("neutral"));
    assert_eq!(ResourceLoader::get_string_for_uri("ms-resource:///Other/Title").as_deref(), Ok("other map"));
    assert_eq!(ResourceLoader::get_string_for_uri("ms-resource://app.pkg/Other/Title").as_deref(), Ok("other map"));
    assert_eq!(ResourceLoader::get_string_for_uri("ms-resource:Missing").as_deref(), Ok(""));
}

#[test]
fn a_deep_slash_ms_resource_key_does_not_recurse() {
    // 06-REVIEW CR-01: each leading `/` used to cost one stack frame, so this key overflowed
    // the stack (an abort, not a panic). Run on a small stack so a regression fails loudly.
    let worker = std::thread::Builder::new().stack_size(256 * 1024).spawn(|| {
        install_package_provider(std::ptr::null_mut(), cultured);
        let uri = format!("ms-resource:///Other/{}Title", "/".repeat(200_000));
        assert_eq!(ResourceLoader::get_string_for_uri(&uri).as_deref(), Ok(""));
        let key = format!("/Other{}", "/".repeat(200_000));
        assert_eq!(ResourceLoader::new(None).lookup(&key), Ok(None));
        // The single-level "/[file]/[name]" form still resolves.
        assert_eq!(ResourceLoader::new(None).get_string("/Other/Title"), "other map");
    });
    worker.expect("spawn").join().expect("lookup finished without overflow");
}

#[test]
fn ms_resource_uri_errors_are_typed() {
    use uno_appmodel::{ResourceUri, ResourceUriError, resolve_resource_uri};
    use uno_imaging::ResolveError;
    assert_eq!(resolve_resource_uri("ms-appx:///x"), Err(ResourceUriError::NotMsResource));
    assert_eq!(resolve_resource_uri("ms-resource:"), Err(ResourceUriError::Empty));
    assert_eq!(resolve_resource_uri("ms-resource:///"), Err(ResourceUriError::Empty));
    assert_eq!(
        resolve_resource_uri("ms-resource:///Files/../secret.png"),
        Err(ResourceUriError::File(ResolveError::Traversal))
    );
    let file = resolve_resource_uri("ms-resource:///Files/Assets/logo.png").expect("file uri");
    assert_eq!(file, ResourceUri::File(uno_imaging::resolve("ms-appx:///Assets/logo.png").expect("valid")));
    assert_eq!(
        ResourceLoader::get_string_for_uri("ms-resource:///Files/Assets/logo.png"),
        Err(ResourceUriError::NotAString)
    );
}

const LOGO_200: &[u8] = b"logo at 200%";
const LOGO: &[u8] = b"logo";
const FONT: &[u8] = b"font bytes";

fn assets(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static [u8]> {
    match path.as_str() {
        "Assets/logo.scale-200.png" => Some(LOGO_200),
        "Assets/logo.png" | "Assets/plain.png" => Some(LOGO),
        "Fonts/OpenSans.ttf" => Some(FONT),
        _ => None,
    }
}

#[test]
fn qualifier_scale_candidates_pick_the_first_package_hit() {
    uno_imaging::install_package_bytes_provider(std::ptr::null_mut(), assets);
    let (path, bytes) = uno_imaging::resolve_package_asset("ms-appx:///Assets/logo.png", Some(2.0)).expect("found");
    assert_eq!(path.as_str(), "Assets/logo.scale-200.png");
    assert_eq!(bytes, LOGO_200);
    // At 100% the 200% file is still a (larger-scale) fallback before the plain file, as Uno.
    let (path, _) = uno_imaging::resolve_package_asset("ms-appx:///Assets/plain.png", Some(1.0)).expect("found");
    assert_eq!(path.as_str(), "Assets/plain.png", "no qualified variant: the unqualified file");
}

#[test]
fn font_uri_resolves_through_the_package_provider_and_missing_font_is_typed() {
    use uno_imaging::{AssetError, ResolveError};
    uno_imaging::install_package_bytes_provider(std::ptr::null_mut(), assets);
    let (path, bytes) = uno_imaging::resolve_package_asset("ms-appx:///Fonts/OpenSans.ttf#Open Sans", None).expect("font");
    assert_eq!(path.as_str(), "Fonts/OpenSans.ttf", "the #family fragment is not part of the path");
    assert_eq!(bytes, FONT);
    let missing = uno_imaging::resolve_package_asset("ms-appx:///Fonts/Missing.ttf#X", None);
    assert_eq!(missing.map(|(p, _)| p), Err(AssetError::NotFound(uno_imaging::resolve("ms-appx:///Fonts/Missing.ttf").expect("valid"))));
    assert_eq!(
        uno_imaging::resolve_package_asset("ms-appx:///../Fonts/x.ttf", None).map(|(p, _)| p),
        Err(AssetError::Resolve(ResolveError::Traversal))
    );
    // A text provider's file is readable as bytes too.
    install_package_provider(std::ptr::null_mut(), package);
    let (_, bytes) = uno_imaging::resolve_package_asset("ms-appx:///Strings/Resources.resw", None).expect("text file");
    assert_eq!(bytes, NEUTRAL.as_bytes());
}
