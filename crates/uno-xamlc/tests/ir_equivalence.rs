//! IR equivalence between the two XAML backends (XAML-06, SC4 first half): the runtime
//! loader's IR entry (`XamlReader::parse_for_load`) and the compiler's (`front_end::load_ir`)
//! must produce equal `XamlDocument`s and equal folded `ObjectNode` trees for the same input,
//! each side with its own production `ParseOptions`.

use uno_xaml::namespace::PlatformProfile;
use uno_xaml::{FoldedDocument, ParseOptions, XamlError, XamlReader};
use uno_xamlc::front_end::{compiler_options, load_ir};

const PROFILES: [PlatformProfile; 2] = [PlatformProfile::SkiaDesktop, PlatformProfile::WebAssembly];

const BASIC: &str = include_str!("fixtures/ir/Basic.xaml");
const BASIC_URI: &str = "ms-appx:///Basic.xaml";

/// The loader's page options in production (`XamlReader::load`), profile pinned.
fn loader_page_options(profile: PlatformProfile) -> ParseOptions {
    ParseOptions { profile, ..ParseOptions::default() }
}

/// Both sides of the page path for one input.
fn page_irs(text: &str, uri: &str, profile: PlatformProfile) -> (Result<FoldedDocument, XamlError>, Result<FoldedDocument, XamlError>) {
    let loader = XamlReader::parse_for_load(text, Some(uri), &loader_page_options(profile));
    let compiler = load_ir(text, uri, &compiler_options(profile));
    (loader, compiler)
}

#[test]
fn tracer_basic_fixture_ir_is_identical() {
    for profile in PROFILES {
        let (loader, compiler) = page_irs(BASIC, BASIC_URI, profile);
        let loader = loader.expect("the loader parses Basic.xaml");
        let compiler = compiler.expect("the compiler parses Basic.xaml");
        assert_eq!(loader.doc, compiler.doc, "{profile:?}: XamlDocument differs");
        assert_eq!(loader.roots, compiler.roots, "{profile:?}: folded roots differ");
        assert_eq!(loader.roots.len(), 1);
        assert!(!loader.doc.nodes.is_empty());

        // Non-vacuous: a different input gives different IR on the same entry.
        let changed = BASIC.replace("Text=\"Hello\"", "Text=\"Goodbye\"");
        let other = load_ir(&changed, BASIC_URI, &compiler_options(profile)).expect("parses");
        assert_ne!(loader.doc, other.doc);
        assert_ne!(loader.roots, other.roots);
    }
}
