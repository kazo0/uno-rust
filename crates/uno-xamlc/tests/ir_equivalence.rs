//! IR equivalence between the two XAML backends (XAML-06, SC4 first half): the runtime
//! loader's IR entry (`XamlReader::parse_for_load`) and the compiler's (`front_end::load_ir`)
//! must produce equal `XamlDocument`s and equal folded `ObjectNode` trees for the same input,
//! each side with its own production `ParseOptions`.

use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_SETTER_VALUE,
};
use uno_props::{SolidColorBrush, Value};
use uno_xaml::front_end::{self as xaml_front_end, SchemaContext};
use uno_xaml::namespace::PlatformProfile;
use uno_xaml::object_writer::{ObjectNode, ValueNode};
use uno_xaml::{FoldedDocument, ParseOptions, XamlError, XamlReader};
use uno_xamlc::front_end::{compiler_options, load_ir, theme_options};

const PROFILES: [PlatformProfile; 4] =
    [PlatformProfile::SkiaDesktop, PlatformProfile::WebAssembly, PlatformProfile::Android, PlatformProfile::Ios];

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

const CONDITIONAL: &str = include_str!("fixtures/ir/Conditional.xaml");
const PRESENTATION: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";

/// Asserts both page-path results are equal (IR, or the same positioned error).
fn assert_page_paths_equal(text: &str, uri: &str, profile: PlatformProfile) -> Result<FoldedDocument, XamlError> {
    let (loader, compiler) = page_irs(text, uri, profile);
    assert_eq!(loader, compiler, "{uri} under {profile:?}: loader and compiler IR differ");
    loader
}

/// Every element name in a folded tree, depth first.
fn element_names(roots: &[ObjectNode]) -> Vec<String> {
    fn walk(node: &ObjectNode, out: &mut Vec<String>) {
        out.push(node.name.clone());
        for member in &node.members {
            for value in &member.values {
                if let ValueNode::Object(child) = value {
                    walk(child, out);
                }
            }
        }
    }
    let mut out = Vec::new();
    for root in roots {
        walk(root, &mut out);
    }
    out
}

/// The first element named `name` in a folded tree.
fn find<'a>(roots: &'a [ObjectNode], name: &str) -> Option<&'a ObjectNode> {
    fn walk<'a>(node: &'a ObjectNode, name: &str) -> Option<&'a ObjectNode> {
        if node.name == name {
            return Some(node);
        }
        node.members.iter().flat_map(|m| &m.values).find_map(|v| match v {
            ValueNode::Object(child) => walk(child, name),
            _ => None,
        })
    }
    roots.iter().find_map(|root| walk(root, name))
}

/// The content (first object child) of a template element.
fn template_content(template: &ObjectNode) -> &ObjectNode {
    template
        .members
        .iter()
        .filter(|m| m.implicit)
        .flat_map(|m| &m.values)
        .find_map(|v| match v {
            ValueNode::Object(child) => Some(child),
            _ => None,
        })
        .expect("the template has content")
}

#[test]
fn catalog_pages_ir_is_identical() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/catalog/pages");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).expect("catalog pages") {
        let path = entry.expect("catalog page entry").path();
        if !path.extension().is_some_and(|ext| ext == "xaml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("catalog XAML");
        let uri = format!("ms-appx:///catalog/pages/{}", path.file_name().unwrap().to_str().unwrap());
        for profile in PROFILES {
            let ir = assert_page_paths_equal(&text, &uri, profile)
                .unwrap_or_else(|e| panic!("{uri} under {profile:?}: {e}"));
            assert_eq!(ir.roots.len(), 1, "{uri} under {profile:?}");
        }
        count += 1;
    }
    assert_eq!(count, 11, "catalog page coverage");
}

#[test]
fn fluent_corpus_resources_ir_is_identical_on_both_profiles() {
    let corpus: Vec<_> = uno_theme_fluent::corpus_table().iter().filter(|(path, _)| path.contains("/Resources/")).collect();
    assert!(corpus.len() > 50, "the embedded corpus has its Resources/** files ({})", corpus.len());
    let mut unequal = Vec::new();
    for profile in PROFILES {
        let loader_options = ParseOptions { profile, ..uno_theme_fluent::parse_options() };
        let compiler_options = theme_options(profile);
        for (path, text) in &corpus {
            let uri = format!("ms-appx:///{path}");
            let loader = XamlReader::parse_for_load(text, Some(&uri), &loader_options);
            let compiler = load_ir(text, &uri, &compiler_options);
            assert!(loader.is_ok(), "{path} parses under {profile:?}: {loader:?}");
            if loader != compiler {
                unequal.push(format!("{profile:?} {path}"));
            }
        }
    }
    assert!(unequal.is_empty(), "IR differs for:\n{}", unequal.join("\n"));
}

#[test]
fn production_options_differ_only_as_documented() {
    for profile in PROFILES {
        // Pages: `XamlReader::load` (untrusted defaults) vs the compiler's page options.
        let ParseOptions {
            file_id: l_file_id,
            strict: l_strict,
            namespaces: l_namespaces,
            max_document_bytes: l_max_bytes,
            max_depth: l_max_depth,
            profile: l_profile,
            drop_unresolved_entries: l_drop,
        } = ParseOptions::default();
        let ParseOptions {
            file_id: c_file_id,
            strict: c_strict,
            namespaces: c_namespaces,
            max_document_bytes: c_max_bytes,
            max_depth: c_max_depth,
            profile: c_profile,
            drop_unresolved_entries: c_drop,
        } = compiler_options(profile);
        assert_eq!(l_file_id, c_file_id);
        assert_eq!(l_strict, c_strict);
        assert_eq!(l_namespaces, c_namespaces);
        assert_eq!(l_max_depth, c_max_depth);
        assert_eq!(l_drop, c_drop);
        assert!(!l_drop && !c_drop, "pages never drop unresolved entries (T-9-02)");
        // Documented: the size limit (1 MiB loader, 8 MiB compiler) and the profile (current
        // platform at run time, explicit at compile time).
        assert_eq!((l_max_bytes, c_max_bytes), (1024 * 1024, 8 * 1024 * 1024));
        assert_eq!((l_profile, c_profile), (PlatformProfile::current(), profile));

        // Corpus: `uno_theme_fluent::install` vs the compiler's theme options.
        let ParseOptions {
            file_id: l_file_id,
            strict: l_strict,
            namespaces: l_namespaces,
            max_document_bytes: l_max_bytes,
            max_depth: l_max_depth,
            profile: l_profile,
            drop_unresolved_entries: l_drop,
        } = uno_theme_fluent::parse_options();
        let ParseOptions {
            file_id: c_file_id,
            strict: c_strict,
            namespaces: c_namespaces,
            max_document_bytes: c_max_bytes,
            max_depth: c_max_depth,
            profile: c_profile,
            drop_unresolved_entries: c_drop,
        } = theme_options(profile);
        assert_eq!(l_file_id, c_file_id);
        assert_eq!(l_strict, c_strict);
        assert_eq!(l_namespaces, c_namespaces);
        assert_eq!(l_max_bytes, c_max_bytes);
        assert_eq!(l_max_depth, c_max_depth);
        assert_eq!(l_drop, c_drop);
        assert!(l_drop && c_drop, "the corpus drops unresolved entries on both paths");
        // Documented: the profile only.
        assert_eq!((l_profile, c_profile), (PlatformProfile::current(), profile));
    }
}

#[test]
fn conditional_fixture_keeps_the_profile_branch_on_both_paths() {
    let desktop = assert_page_paths_equal(CONDITIONAL, "ms-appx:///Conditional.xaml", PlatformProfile::SkiaDesktop).unwrap();
    let names = element_names(&desktop.roots);
    assert!(names.iter().any(|n| n == "desktop:TextBlock"), "{names:?}");
    assert!(!names.iter().any(|n| n == "wasm:TextBlock"), "{names:?}");
    let border = find(&desktop.roots, "Border").expect("Border");
    assert!(border.attribute("desktop:Tag").is_some() && border.attribute("wasm:Tag").is_none());

    let wasm = assert_page_paths_equal(CONDITIONAL, "ms-appx:///Conditional.xaml", PlatformProfile::WebAssembly).unwrap();
    let names = element_names(&wasm.roots);
    assert!(names.iter().any(|n| n == "wasm:TextBlock"), "{names:?}");
    assert!(!names.iter().any(|n| n == "desktop:TextBlock"), "{names:?}");
    let border = find(&wasm.roots, "Border").expect("Border");
    assert!(border.attribute("wasm:Tag").is_some() && border.attribute("desktop:Tag").is_none());
    assert_ne!(desktop, wasm);
}

#[test]
fn unknowns_are_equal_on_both_paths() {
    let text = format!(
        r#"<StackPanel xmlns="{PRESENTATION}" xmlns:local="using:Not.A.Namespace">
    <local:Gadget Size="3" />
    <Border NotAMember="1" />
</StackPanel>"#
    );
    for profile in PROFILES {
        let ir = assert_page_paths_equal(&text, "ms-appx:///Unknowns.xaml", profile).expect("parses");
        let names: Vec<&str> = ir.doc.unknowns.iter().map(|u| u.raw_name.as_str()).collect();
        assert!(names.contains(&"local:Gadget"), "{names:?}");
        assert!(names.contains(&"NotAMember"), "{names:?}");
        let basic = assert_page_paths_equal(BASIC, BASIC_URI, profile).unwrap();
        assert!(basic.doc.unknowns.is_empty(), "{:?}", basic.doc.unknowns);
    }
}

#[test]
fn empty_and_malformed_documents_fail_identically() {
    for text in ["", "   \n\t", "<Border xmlns=\"x\">", "<A/><B/>"] {
        for profile in PROFILES {
            let (loader, compiler) = page_irs(text, "ms-appx:///Bad.xaml", profile);
            assert_eq!(loader, compiler, "{text:?}");
            assert!(loader.is_err(), "{text:?} is an error");
        }
    }
}

#[test]
fn validate_rejects_template_content_like_the_loader() {
    let text = format!(
        r#"<ContentControl xmlns="{PRESENTATION}">
    <ContentControl.ContentTemplate>
        <DataTemplate>
            <Panel />
        </DataTemplate>
    </ContentControl.ContentTemplate>
</ContentControl>"#
    );
    let uri = "ms-appx:///Template.xaml";
    let loaded = XamlReader::load(&text, Some(uri)).err().expect("an abstract template root fails the load");
    let ir = load_ir(&text, uri, &compiler_options(PlatformProfile::current())).expect("parses");
    let schema = SchemaContext::new(&ir.doc, Some(uri), false);
    let content = template_content(find(&ir.roots, "DataTemplate").expect("DataTemplate"));
    let validated = xaml_front_end::validate(content, &schema).expect_err("validate rejects it");
    assert_eq!(validated.to_string(), loaded.to_string());
    assert!(validated.to_string().starts_with("ms-appx:///Template.xaml:4:13:"), "{validated}");

    // The root rule: `x:Load` on a template root.
    let text = text.replace("<Panel />", r#"<Border x:Name="b" x:Load="False" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" />"#);
    let loaded = XamlReader::load(&text, Some(uri)).err().expect("x:Load on a template root fails the load");
    let ir = load_ir(&text, uri, &compiler_options(PlatformProfile::current())).expect("parses");
    let schema = SchemaContext::new(&ir.doc, Some(uri), false);
    let content = template_content(find(&ir.roots, "DataTemplate").expect("DataTemplate"));
    let checked = xaml_front_end::check_not_root(content, &schema).expect_err("check_not_root rejects it");
    assert_eq!(checked.to_string(), loaded.to_string());
    assert_eq!(xaml_front_end::validate(content, &schema).expect_err("validate applies it too"), checked);

    // Name resolution and positioned errors through the same context.
    assert!(schema.resolve_type_name("Border").is_some());
    assert!(schema.resolve_type_name("NotAType").is_none());
    let error = schema.error(content.pos, "message");
    assert_eq!(error.to_string(), format!("{uri}:{}:{}: message", content.pos.line, content.pos.column));
}

#[test]
fn convert_attribute_matches_the_loader_conversion() {
    let text = format!(r#"<Border xmlns="{PRESENTATION}" Width="12.5" Background="Red" HorizontalAlignment="Center" />"#);
    let border = XamlReader::load(&text, None).expect("loads");
    let width = PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH);
    let alignment = PropertyIndex(PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT);
    let background = PropertyIndex(PROP_BORDER_BACKGROUND);

    assert_eq!(xaml_front_end::convert_attribute(width, "12.5", None), Ok(border.get_value(width)));
    assert_eq!(xaml_front_end::convert_attribute(alignment, "Center", None), Ok(border.get_value(alignment)));
    let (Ok(Value::Object(converted)), Value::Object(loaded)) =
        (xaml_front_end::convert_attribute(background, "Red", None), border.get_value(background))
    else {
        panic!("Background converts to a brush on both paths");
    };
    assert_eq!(SolidColorBrush::color(&converted), SolidColorBrush::color(&loaded));
    assert!(SolidColorBrush::color(&converted).is_some());
    assert!(xaml_front_end::convert_attribute(width, "wide", None).is_err());

    // `Setter.Value` converts against the supplied target property; with no target it stays text.
    let setter_value = PropertyIndex(PROP_SETTER_VALUE);
    assert_eq!(xaml_front_end::convert_attribute(setter_value, "12.5", Some(width)), Ok(Value::F64(12.5)));
    assert_eq!(xaml_front_end::convert_attribute(setter_value, "12.5", None), Ok(Value::Str("12.5".into())));
}
