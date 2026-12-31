#[path = "generated/build_modes/mod.rs"]
mod generated;
#[path = "generated/platforms/mod.rs"]
mod platforms;
// All variants, also those that `platforms` does not pick on this machine.
#[allow(clippy::duplicate_mod)]
mod variants {
    #[path = "../generated/platforms/android/mod.rs"]
    pub mod android;
    #[path = "../generated/platforms/desktop/mod.rs"]
    pub mod desktop;
    #[path = "../generated/platforms/ios/mod.rs"]
    pub mod ios;
    #[path = "../generated/platforms/wasm/mod.rs"]
    pub mod wasm;
}

use std::path::Path;
use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{ContentRoot, Frame, FrameworkElement, composition_target};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;
use uno_xaml::{XamlReader, namespace::PlatformProfile};
use uno_xamlc::{Job, compile};

fn job(profile: impl Into<Option<PlatformProfile>>) -> Job {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    Job {
        xaml_dir: tests.join("fixtures/build_modes"),
        out_dir: tests.join("generated/build_modes"),
        profile: profile.into(),
        code_behind_dir: None,
        types_file: None,
        theme: None,
        class_less_name: None,
        rust_types_file: None,
    }
}

extern "C" fn noop(_: *mut std::ffi::c_void) {}

fn render(page: Strong<DependencyObject>) -> Vec<u8> {
    let factory = SkiaDrawingFactory::load_default().expect("Skia");
    let root = std::rc::Rc::new(ContentRoot::new());
    root.set_size(SizeF {
        width: 160.0,
        height: 96.0,
    });
    root.set_root_visual(Some(page)).expect("attach");
    uno_element::update_layout(&root).expect("layout");
    let snapshot = composition_target::frame(&root, &factory, 0).expect("frame");
    let mut target = factory.create_software_target(160, 96).expect("surface");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    target.read_pixels()
}

const OPT: &str = include_str!("fixtures/build_modes/OptOut.xaml");
const REPORT: &str = include_str!("generated/build_modes/xamlc-coverage.json");

#[test]
fn tracer_opt_out_recorded_and_required() {
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    generated::register_all();
    let frame = Frame::create();
    let ty = generated::opt_out::register();
    assert!(Frame::navigate(&frame, ty, None).expect("navigate"));
    queue.pump(0).expect("UI thread");
    let Value::Object(page) = Frame::content(&frame) else {
        panic!("expected page")
    };
    assert_eq!(page.type_index(), ty);
    assert!(FrameworkElement::find_name(&page, "Card").is_some());
    let pixels = render(frame);
    assert!(pixels.as_chunks::<4>().0.iter().any(|p| p != &pixels[..4]));
    assert!(pixels == render(XamlReader::load(OPT, None).expect("loader")));

    let rows: Vec<serde_json::Value> = serde_json::from_str(REPORT).expect("coverage");
    let row = rows
        .iter()
        .find(|r| r["file"] == "OptOut.xaml")
        .expect("page");
    assert_eq!(row["mode"], "loader-opt-out");
    assert_eq!(row["profile"], "skia-desktop");
    assert_eq!(row["class"], "fixtures.OptOutPage");
    for replacement in ["", "xamlc:Compile=\"True\""] {
        let text = OPT.replace("xamlc:Compile=\"False\"", replacement);
        let error = compile(
            &job(PlatformProfile::SkiaDesktop),
            &[("OptOut.xaml".into(), text)].into(),
        )
        .expect_err("no fallback");
        assert!(
            error
                .to_string()
                .starts_with("OptOut.xaml:7:31: expected public or private x:FieldModifier"),
            "{error}"
        );
    }
}

#[test]
fn literal_loads_realize_in_place_like_the_loader() {
    use uno_element::{DataTemplate, Panel, UIElementCollection, element_stub::ElementStub};
    use uno_meta::{metadata_api::PropertyIndex, tables::*};
    let compiled = uno_element::activate_type(generated::deferred::register()).expect("page");
    let loaded = XamlReader::load(DEFERRED, None).expect("loader");
    let object = |value| match value {
        Value::Object(obj) => obj,
        _ => panic!("object"),
    };
    for page in [compiled, loaded] {
        let host = FrameworkElement::find_name(&page, "Host").expect("panel");
        let children = Panel::children(&host).expect("children");
        let child = |i| object(UIElementCollection::get_at(&children, i).expect("child"));
        let later = child(0);
        let lazy = child(1);
        for stub in [&later, &lazy] {
            assert!(ElementStub::is_element_stub(stub));
            assert!(!ElementStub::is_materialized(stub));
        }
        assert!(!ElementStub::is_element_stub(&child(2)));
        assert!(
            FrameworkElement::find_name(&page, "Now")
                .expect("eager")
                .ptr_eq(&child(2))
        );
        assert!(FrameworkElement::find_name(&page, "Inner").is_none());
        let real = FrameworkElement::find_name(&page, "Later").expect("realized");
        assert!(ElementStub::is_materialized(&later));
        assert!(real.ptr_eq(&child(0)));
        assert!(real.ptr_eq(&FrameworkElement::find_name(&page, "Later").expect("again")));
        let brush = object(real.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)));
        assert_eq!(
            uno_props::SolidColorBrush::color(&brush).expect("brush").r,
            255
        );
        let inner = FrameworkElement::find_name(&page, "Inner").expect("nested");
        assert!(inner.parent().expect("parent").ptr_eq(&real));
        assert!(!ElementStub::is_materialized(&lazy));
        ElementStub::set_load(&lazy, true);
        assert!(ElementStub::is_materialized(&lazy));
        assert_eq!(child(1).type_index().0, TYPE_BORDER);

        let template =
            object(child(3).get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATE)));
        let instance = DataTemplate::load_content(&template).expect("template");
        let items = Panel::children(&instance).expect("template children");
        let stub = object(UIElementCollection::get_at(&items, 0).expect("stub"));
        assert!(ElementStub::is_element_stub(&stub));
        assert_eq!(
            ElementStub::materialize(&stub)
                .expect("materialize")
                .type_index()
                .0,
            TYPE_BORDER
        );
        assert!(FrameworkElement::find_name(&page, "Nested").is_none());
    }
    assert!(uno_xaml::take_deferred_errors().is_empty());
}

#[test]
fn only_the_private_root_directive_can_select_the_loader() {
    for text in [
        OPT.replace("xamlc:Compile", "x:Compile"),
        OPT.replace("urn:uno-rust:xamlc", "urn:other"),
        OPT.replace("False", "Maybe"),
        OPT.replace("<Border ", "<Border xamlc:Compile=\"False\" "),
    ] {
        compile(
            &job(PlatformProfile::SkiaDesktop),
            &[("OptOut.xaml".into(), text)].into(),
        )
        .expect_err("invalid opt out");
    }
}

#[test]
fn coverage_drift_fails_check() {
    let mut job = job(PlatformProfile::SkiaDesktop);
    let dir = std::env::temp_dir().join(format!("xamlc-coverage-{}", std::process::id()));
    job.xaml_dir = dir.join("in");
    job.out_dir = dir.join("out");
    std::fs::create_dir_all(&job.xaml_dir).expect("input");
    std::fs::write(job.xaml_dir.join("OptOut.xaml"), OPT).expect("page");
    uno_xamlc::generate(&job).expect("generate");
    assert!(uno_xamlc::check(&job).expect("clean").is_empty());
    job.profile = Some(PlatformProfile::WebAssembly);
    let drift = uno_xamlc::check(&job).expect("wrong profile");
    for suffix in ["opt_out.rs: drifted", "xamlc-coverage.json: drifted"] {
        assert!(drift.iter().any(|line| line.ends_with(suffix)), "{drift:?}");
    }
    job.profile = Some(PlatformProfile::SkiaDesktop);
    std::fs::write(job.out_dir.join("xamlc-coverage.json"), "[]").expect("alter");
    let drift = uno_xamlc::check(&job).expect("check");
    assert_eq!(drift.len(), 1);
    assert!(drift[0].ends_with("xamlc-coverage.json: drifted"));
    std::fs::remove_dir_all(dir).expect("cleanup");
}

const DEFERRED: &str = include_str!("fixtures/build_modes/Deferred.xaml");

#[test]
fn conditional_branches_and_coverage_are_profile_specific() {
    let sources = [(
        "Conditional.xaml".into(),
        include_str!("fixtures/build_modes/Conditional.xaml").into(),
    )]
    .into();
    let produce = |profile, label: &str, desktop: bool| {
        let files = compile(&job(profile), &sources).expect("conditional");
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(&files["xamlc-coverage.json"]).expect("report");
        assert_eq!(rows[0]["mode"], "compiled");
        assert_eq!(rows[0]["profile"], label);
        assert_eq!(
            rows[0]["conditional"],
            serde_json::json!([
                {"line":5,"column":9,"prefix":"desktop","taken":desktop},
                {"line":6,"column":9,"prefix":"wasm","taken":!desktop},
                {"line":7,"column":9,"prefix":"present","taken":true},
                {"line":7,"column":25,"prefix":"desktop","taken":desktop},
                {"line":7,"column":47,"prefix":"wasm","taken":!desktop},
            ])
        );
        files["conditional.rs"].clone()
    };
    let desktop = produce(PlatformProfile::SkiaDesktop, "skia-desktop", true);
    let wasm = produce(PlatformProfile::WebAssembly, "wasm", false);
    assert_eq!(desktop.matches("\"desktop\"").count(), 2);
    assert_eq!(desktop.replace("\"desktop\"", "\"browser\""), wasm);
    assert_eq!(
        desktop,
        produce(PlatformProfile::SkiaDesktop, "skia-desktop", true)
    );
}

#[test]
fn deferred_recipes_use_functions_and_never_embed_markup() {
    let output = compile(
        &job(PlatformProfile::SkiaDesktop),
        &[("Deferred.xaml".into(), DEFERRED.into())].into(),
    )
    .expect("literal deferral");
    assert_eq!(
        output["deferred.rs"]
            .matches("ElementStub::create_with_builder")
            .count(),
        4
    );
    assert!(!output["deferred.rs"].contains("include_str!"));
}

#[test]
fn invalid_or_bound_deferral_fails_at_the_directive() {
    for (attr, column, message) in [
        (
            r#"x:Load="{x:Bind Loaded}""#,
            36,
            "x:Bind unknown member near 'Loaded}'",
        ),
        (r#"x:Load="sometimes""#, 20, "valid x:Load"),
        (
            r#"x:DeferLoadStrategy="sometimes""#,
            20,
            "x:DeferLoadStrategy",
        ),
    ] {
        let text = format!(
            "<Page xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\">\n<Border x:Name=\"B\" {attr}/></Page>"
        );
        let err = compile(
            &job(PlatformProfile::SkiaDesktop),
            &[("Invalid.xaml".into(), text)].into(),
        )
        .expect_err("invalid");
        assert!(
            err.to_string()
                .starts_with(&format!("Invalid.xaml:2:{column}: "))
                && err.message().contains(message),
            "{err}"
        );
    }
}

const XMLNS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:xamlc="urn:uno-rust:xamlc" mc:Ignorable="xamlc""#;

/// Whether a compiled page `file` finds `Themes/Known.xaml` through `source` when it runs:
/// `source` of the generated helpers, with the known dictionary registered.
fn found_at_run_time(file: &str, source: &str) -> bool {
    use uno_styling::{ResourceDictionary, resource_resolver::register_compiled_dictionary};
    register_compiled_dictionary("ms-appx:///Themes/Known.xaml", |_| {});
    let package = "ms-resource:///Files/";
    let uri = match source.strip_prefix('/') {
        Some(path) => format!("{package}{}", path.trim_start_matches('/')),
        None => uno_types::Uri::parse(&format!("{package}{file}"))
            .unwrap()
            .combine(source)
            .unwrap()
            .to_string(),
    };
    let dict = ResourceDictionary::create();
    ResourceDictionary::set_source(&dict, &uri).is_ok()
        && ResourceDictionary::load_compiled_source(&dict).is_ok()
}

/// Compiles in-memory files. `Themes/Known.xaml` is always in the compile set.
fn compile_files(
    files: &[(&str, String)],
) -> Result<std::collections::BTreeMap<String, String>, uno_xamlc::CompileError> {
    let known = ("Themes/Known.xaml", dictionary_file(""));
    let sources = files
        .iter()
        .chain([&known])
        .map(|(name, text)| ((*name).to_owned(), text.clone()))
        .collect();
    compile(&job(PlatformProfile::SkiaDesktop), &sources)
}

fn page_file(body: &str) -> String {
    format!("<Page {XMLNS}>\n{body}\n</Page>")
}

fn dictionary_file(body: &str) -> String {
    format!("<ResourceDictionary {XMLNS}>\n{body}\n</ResourceDictionary>")
}

fn merged(attributes: &str) -> String {
    format!(
        "<Page.Resources><ResourceDictionary><ResourceDictionary.MergedDictionaries>\n<ResourceDictionary {attributes}/>\n</ResourceDictionary.MergedDictionaries></ResourceDictionary></Page.Resources>"
    )
}

#[test]
fn a_source_outside_the_compile_set_fails_the_build() {
    let entries = r#"<ResourceDictionary Source="Missing.xaml"/>"#;
    let app = format!(
        "<Application {XMLNS} x:Class=\"fixtures.App\"><Application.Resources>\n{entries}\n</Application.Resources></Application>"
    );
    for (file, text, path) in [
        (
            "Views/Main.xaml",
            page_file(&merged(r#"Source="Missing.xaml""#)),
            "views/missing.xaml",
        ),
        (
            "Views/Main.xaml",
            page_file(&merged(r#"Source="ms-appx:///Skins/Missing.xaml""#)),
            "skins/missing.xaml",
        ),
        // A page is in the compile set, but no dictionary can be loaded from it.
        (
            "Main.xaml",
            page_file(&merged(r#"Source="Main.xaml""#)),
            "main.xaml",
        ),
        // A path cannot leave the package.
        (
            "Main.xaml",
            page_file(&merged(r#"Source="../Themes/Known.xaml""#)),
            "../themes/known.xaml",
        ),
        (
            "Main.xaml",
            page_file(&format!(
                "<Page.Resources><ResourceDictionary><ResourceDictionary.ThemeDictionaries>\n{}\n</ResourceDictionary.ThemeDictionaries></ResourceDictionary></Page.Resources>",
                entries.replace("Source", r#"x:Key="Light" Source"#)
            )),
            "missing.xaml",
        ),
        ("App.xaml", app, "missing.xaml"),
        (
            "Colors.xaml",
            dictionary_file(&format!(
                "<ResourceDictionary.MergedDictionaries>{entries}</ResourceDictionary.MergedDictionaries>"
            )),
            "missing.xaml",
        ),
        // An empty segment stays in the path when the page runs.
        (
            "Main.xaml",
            page_file(&merged(r#"Source="ms-appx:///Themes//Known.xaml""#)),
            "themes//known.xaml",
        ),
        (
            "Main.xaml",
            page_file(&merged(r#"Source="ms-appx:///Views/../Skins/./Missing.xaml""#)),
            "skins/missing.xaml",
        ),
        // The files of the package are one level down in an ms-resource: URI.
        (
            "Main.xaml",
            page_file(&merged(r#"Source="ms-resource:///Files/../Themes/Known.xaml""#)),
            "../themes/known.xaml",
        ),
        (
            "Main.xaml",
            page_file(&merged(r#"Source="/../Themes/Known.xaml""#)),
            "../themes/known.xaml",
        ),
    ] {
        let line = text.lines().position(|line| line.contains(" Source=")).unwrap();
        let column = text.lines().nth(line).unwrap().find("Source=").unwrap();
        let error = compile_files(&[(file, text)]).expect_err("not in the compile set");
        assert!(
            error
                .to_string()
                .starts_with(&format!("{file}:{}:{}: ", line + 1, column + 1))
                && error.message().contains(&format!("'{path}'"))
                && error.message().contains(r#"xamlc:Compile="False""#),
            "{error}"
        );
    }
}

#[test]
fn a_source_in_the_compile_set_matches_in_every_spelling() {
    for source in [
        "../Themes/Known.xaml",
        "../THEMES/./known.XAML",
        "/Themes/Known.xaml",
        "ms-appx:///themes/Known.xaml",
        "MS-APPX:///Themes/Known.xaml",
        "ms-resource:///Files/Themes/Known.xaml",
        "ms-appx:///Views/../Themes/Known.xaml",
        "ms-appx:///Themes/./Known.xaml",
        "ms-resource:///Files/Views/../Themes/Known.xaml",
        "ms-resource:///Files/Themes/./Known.xaml",
    ] {
        let text = page_file(&merged(&format!(r#"Source="{source}""#)));
        compile_files(&[("Views/Main.xaml", text)]).unwrap_or_else(|e| panic!("{source}: {e}"));
        assert!(found_at_run_time("Views/Main.xaml", source), "{source}");
    }
}

/// The build finds a dictionary exactly when the page does, also with segments that leave the
/// package and come back.
#[test]
fn a_source_matches_the_file_that_it_names_at_run_time() {
    for (source, found) in [
        // An ms-appx: path cannot go above its root, so the segment has no effect.
        ("ms-appx:///../Themes/Known.xaml", true),
        ("ms-resource:///../Files/Themes/Known.xaml", true),
        ("ms-resource:///Files/../Themes/Known.xaml", false),
        ("ms-resource:///Themes/Known.xaml", false),
        ("../../Themes/Known.xaml", false),
        ("../../Files/Themes/Known.xaml", true),
        ("/../Themes/Known.xaml", false),
        ("//Themes/Known.xaml", true),
        ("/Themes//Known.xaml", false),
        ("..//Themes/Known.xaml", false),
        ("ms-appx:///Themes/Known.xaml/.", false),
        ("ms-appx://host/Themes/Known.xaml", false),
        ("https://a/../../../Files/Themes/Known.xaml", false),
    ] {
        assert_eq!(found_at_run_time("Views/Main.xaml", source), found, "{source}");
        let text = page_file(&merged(&format!(r#"Source="{source}""#)));
        assert_eq!(compile_files(&[("Views/Main.xaml", text)]).is_ok(), found, "{source}");
    }
}

#[test]
fn the_dictionary_opt_out_is_accepted_in_one_place_only() {
    for body in [
        merged(r#"Source="Missing.xaml" xamlc:Compile="Maybe""#),
        merged(r#"Source="Missing.xaml" xamlc:Compile="True""#),
        merged(r#"xamlc:Compile="False""#),
        r#"<Border xamlc:Compile="False"/>"#.into(),
        r#"<Page.Resources><Style x:Key="S" TargetType="Border" xamlc:Compile="False"/></Page.Resources>"#.into(),
    ] {
        let error = compile_files(&[("Main.xaml", page_file(&body))]).expect_err(&body);
        assert!(error.position().line > 1, "{error}");
    }
    let files = compile_files(&[(
        "Main.xaml",
        page_file(&merged(r#"Source="Missing.xaml" xamlc:Compile="False""#)),
    )])
    .expect("opted out");
    let rows: Vec<serde_json::Value> = serde_json::from_str(&files["xamlc-coverage.json"]).unwrap();
    assert_eq!(rows[0]["mode"], "compiled");
    assert_eq!(
        rows[0]["dictionaries"],
        serde_json::json!([{"line": 3, "column": 21, "source": "Missing.xaml"}])
    );
    assert!(rows[1].get("dictionaries").is_none());
}

/// Supplies files that are not in the compile set, with the runtime loader ready to read them.
fn supply_uncompiled_files() {
    uno_xaml::install_styling_loader();
    uno_imaging::install_package_provider(std::ptr::null_mut(), |_, path| {
        path.as_str().eq_ignore_ascii_case("Skins/Runtime.xaml").then_some(
            r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"><SolidColorBrush x:Key="RuntimeBrush" Color="Lime"/></ResourceDictionary>"#,
        )
    });
}

fn card_color(page: &Strong<DependencyObject>) -> uno_types::Color {
    use uno_meta::{metadata_api::PropertyIndex, tables::PROP_BORDER_BACKGROUND};
    let card = FrameworkElement::find_name(page, "Card").expect("card");
    let Value::Object(brush) = card.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) else {
        panic!("no background")
    };
    uno_props::SolidColorBrush::color(&brush).expect("brush")
}

#[test]
fn an_opted_out_dictionary_loads_at_run_time_and_is_recorded() {
    supply_uncompiled_files();
    generated::register_all();
    let page = uno_element::activate_type(generated::dictionary_opt_out::register()).expect("page");
    assert_eq!(card_color(&page).g, 255);
    assert_eq!(uno_xaml::take_deferred_errors(), []);
    let rows: Vec<serde_json::Value> = serde_json::from_str(REPORT).expect("coverage");
    let recorded: Vec<_> = rows
        .iter()
        .filter(|row| row.get("dictionaries").is_some())
        .map(|row| (&row["file"], &row["dictionaries"]))
        .collect();
    assert_eq!(
        recorded,
        [(
            &serde_json::json!("DictionaryOptOut.xaml"),
            &serde_json::json!([{"line": 9, "column": 37, "source": "Skins/Runtime.xaml"}])
        )]
    );
}

#[test]
fn a_computed_source_never_reaches_the_loader() {
    use uno_meta::{metadata_api::PropertyIndex, tables::PROP_FRAMEWORKELEMENT_RESOURCES};
    use uno_styling::ResourceDictionary;
    supply_uncompiled_files();
    // The file is there and the loader can read it, so only the compiled page's rule stops it.
    let direct = ResourceDictionary::create();
    ResourceDictionary::set_source(&direct, "ms-appx:///Skins/Runtime.xaml").expect("uri");
    ResourceDictionary::load_source(&direct).expect("loader");
    uno_styling::resource_resolver::set_custom_resource_loader(Some(|key, _, _| {
        Some(Value::Str(
            match key {
                "Compiled" => "PALETTE.xaml",
                _ => "Skins/Runtime.xaml",
            }
            .into(),
        ))
    }));
    generated::register_all();
    let page = uno_element::activate_type(generated::computed_source::register()).expect("page");
    assert_eq!(card_color(&page).b, 255);
    let Value::Object(resources) = page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES))
    else {
        panic!("no resources")
    };
    let uncompiled = ResourceDictionary::merged_at(&resources, 1).expect("second");
    assert!(ResourceDictionary::lookup_own(&uncompiled, &"RuntimeBrush".into()).is_none());
    let errors = uno_xaml::take_deferred_errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    let text = errors[0].to_string();
    assert!(
        text.starts_with("ComputedSource.xaml:7:37: ") && text.contains("Skins/Runtime.xaml"),
        "{text}"
    );
}
#[test]
fn an_opted_out_dictionary_without_a_file_records_a_positioned_error() {
    generated::register_all();
    let page = uno_element::activate_type(generated::dictionary_opt_out::register()).expect("page");
    assert!(FrameworkElement::find_name(&page, "Card").is_some());
    let errors = uno_xaml::take_deferred_errors();
    assert!(
        errors[0]
            .to_string()
            .starts_with("DictionaryOptOut.xaml:9:37: "),
        "{errors:?}"
    );
}


const MISSING: &str = include_str!("fixtures/build_modes/MissingKeys.xaml");

/// What identifies each failure of the fixture, in the order in which the compiled page meets
/// them. The last six are met when the resource is first read.
const FAILURES: [&str; 21] = [
    "NoStatic",
    "NoElement",
    "NoTheme",
    "NoConverter",
    "NoFallback",
    "RelativeSource={StaticResource Paint}",
    "RelativeSource=Self",
    "Converter=Foo",
    "Width=\"{StaticResource Paint}",
    "{StaticResource Words}",
    "ms-resource:Words",
    "Delay=\"-1",
    "Width=\"-5",
    "IsOpen=\"True",
    "<x:Double>-7",
    "NoAlias",
    "NoSetterValue",
    "NoTemplateStatic",
    "NoTemplateTheme",
    "{TemplateBinding Unknown}",
    "MinHeight=\"-1",
];

fn supply_strings() {
    uno_imaging::install_package_provider(std::ptr::null_mut(), |_, path| {
        (path.as_str() == "Strings/Resources.resw")
            .then_some(r#"<root><data name="Words"><value>not a number</value></data></root>"#)
    });
}

/// Reads the resources of the page that are only built when they are first read.
fn read_resources(page: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    use uno_meta::{metadata_api::PropertyIndex, tables::PROP_FRAMEWORKELEMENT_RESOURCES};
    let Value::Object(resources) = page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES))
    else {
        panic!("no resources")
    };
    let read = |key: &str| {
        uno_styling::ResourceDictionary::lookup(
            &resources,
            &key.into(),
            uno_props::Theme::Light,
            false,
        )
    };
    read("Alias");
    read("Style");
    let Some(Value::Object(template)) = read("Template") else {
        panic!("no template")
    };
    uno_element::DataTemplate::load_content(&template)
}

/// What the loader says about the one failure that is left when the others are taken out.
fn loader_failure(failure: &str) -> uno_xaml::XamlError {
    let text: Vec<_> = MISSING
        .lines()
        .map(|line| {
            let other = FAILURES.iter().any(|f| line.contains(f)) && !line.contains(failure);
            if other { "" } else { line }
        })
        .collect();
    match XamlReader::load(&text.join("\n"), None) {
        Err(error) => error,
        Ok(page) => {
            read_resources(&page);
            let mut errors = uno_xaml::take_deferred_errors();
            assert_eq!(errors.len(), 1, "{failure}: {errors:?}");
            errors.remove(0)
        }
    }
}

#[test]
fn missing_and_unusable_resources_are_reported_and_the_page_is_built() {
    use uno_meta::{metadata_api::property_by_name, tables::*};
    use uno_props::diagnostics::{self, DiagnosticKind};
    supply_strings();
    diagnostics::set_strict(true);
    generated::register_all();
    let page = uno_element::activate_type(generated::missing_keys::register()).expect("page");
    let root = read_resources(&page).expect("template root");
    let errors = uno_xaml::take_deferred_errors();
    let records = diagnostics::take_records();
    let found: Vec<_> = errors
        .iter()
        .map(|e| {
            assert_eq!(e.position().file, "MissingKeys.xaml");
            format!("{}:{}", e.position().line, e.position().column)
        })
        .collect();
    let expected = FAILURES.map(loader_failure);
    assert_eq!(
        found,
        expected
            .each_ref()
            .map(|e| format!("{}:{}", e.position().line, e.position().column)),
        "{errors:#?}"
    );
    for (failure, (error, loader)) in FAILURES.iter().zip(errors.iter().zip(&expected)) {
        // A refused literal has the loader's text, but the loader names a property element
        // with its owner.
        assert!(
            !failure.contains('-') && !failure.starts_with("IsOpen")
                || loader.message().ends_with(error.message()),
            "{error}, loader: {loader}"
        );
    }
    for (error, failure) in errors.iter().zip(FAILURES) {
        if failure.starts_with("No") {
            assert!(error.message().contains(&format!("'{failure}'")), "{error}");
        }
    }

    // Strict mode has one record for each missing key, at the same place.
    let records: Vec<_> = records
        .into_iter()
        .filter(|r| r.key_or_path.starts_with("No"))
        .map(|r| {
            let theme = r.kind == DiagnosticKind::ThemeResourceUnresolved;
            assert!(theme || r.kind == DiagnosticKind::ResourceUnresolved, "{r}");
            let at = r.position.expect("position");
            (r.key_or_path, theme, at.file, format!("{}:{}", at.line, at.column))
        })
        .collect();
    let expected: Vec<_> = FAILURES
        .iter()
        .zip(&found)
        .filter(|(failure, _)| failure.starts_with("No"))
        .map(|(failure, at)| {
            let theme = ["NoTheme", "NoFallback", "NoTemplateTheme"].contains(failure);
            ((*failure).to_owned(), theme, "MissingKeys.xaml".to_owned(), at.clone())
        })
        .collect();
    assert_eq!(records, expected);

    // Every other property is set, and the failed ones keep their default.
    for (name, property) in [
        ("Static", "Background"),
        ("Element", "Background"),
        ("Theme", "Background"),
        ("Nested", "Text"),
        ("Fallback", "Text"),
        ("WrongSource", "Text"),
        ("TextSource", "Text"),
        ("TextConverter", "Text"),
        ("WrongType", "Width"),
        ("WrongText", "Width"),
        ("WrongString", "Width"),
        ("WrongDelay", "Delay"),
        ("WrongSize", "Width"),
        ("NoRoot", "IsOpen"),
        ("WrongElement", "Height"),
    ] {
        let element = FrameworkElement::find_name(&page, name).expect(name);
        assert!(matches!(
            element.get_value(uno_meta::metadata_api::PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
            Value::Str(text) if &*text == "built"
        ));
        let property = property_by_name(element.type_index(), property).expect("property");
        let unset = uno_element::activate_type(element.type_index()).expect("element");
        assert_eq!(
            format!("{:?}", element.get_value(property)),
            format!("{:?}", unset.get_value(property)),
            "{name}"
        );
        assert!(element.expression(property).is_none(), "{name}");
    }
    let background = uno_meta::metadata_api::PropertyIndex(PROP_BORDER_BACKGROUND);
    let last = FrameworkElement::find_name(&page, "Last").expect("last");
    assert!(matches!(last.get_value(background), Value::Object(_)));
    assert!(matches!(root.get_value(background), Value::Null));
    let size = |id| root.get_value(uno_meta::metadata_api::PropertyIndex(id));
    assert_eq!(size(PROP_FRAMEWORKELEMENT_MINHEIGHT), Value::F64(0.0));
    assert_eq!(size(PROP_FRAMEWORKELEMENT_MAXHEIGHT), Value::F64(9.0));
    // A Binding takes any object as its Converter, in both builds.
    let any = FrameworkElement::find_name(&page, "AnyConverter").expect("any converter");
    let text = property_by_name(any.type_index(), "Text").expect("text");
    assert!(any.expression(text).is_some());
}

#[test]
fn a_style_with_an_unresolved_setter_still_applies_the_others() {
    use uno_meta::{metadata_api::PropertyIndex, tables::*};
    supply_strings();
    generated::register_all();
    let page = uno_element::activate_type(generated::missing_keys::register()).expect("page");
    let Value::Object(resources) = page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES))
    else {
        panic!("no resources")
    };
    let Some(Value::Object(style)) =
        uno_styling::ResourceDictionary::lookup_own(&resources, &"Style".into())
    else {
        panic!("no style")
    };
    let last = FrameworkElement::find_name(&page, "Last").expect("last");
    last.set_value(
        PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
        Value::Object(style),
    )
    .expect("style");
    let size = |id| format!("{:?}", last.get_value(PropertyIndex(id)));
    assert_eq!(size(PROP_FRAMEWORKELEMENT_HEIGHT), "F64(7)");
    assert_eq!(size(PROP_FRAMEWORKELEMENT_WIDTH), "F64(NaN)");
}

/// A failing extension is reported where the loader reports it, and the rest is built.
#[test]
fn failing_extensions_are_reported_like_the_loader() {
    use uno_meta::metadata_api::type_by_name;
    const FAILING: &str = include_str!("fixtures/build_modes/Failing.xaml");
    generated::register_all();
    let ty = type_by_name("fixtures.JoinExtension").expect("extension");
    uno_element::register_foreign_vtable(Box::leak(Box::new(uno_props::ClassVTable {
        type_index: ty,
        provide_value: Some(|_, services| match services.positional_arguments() {
            [Value::Str(text)] if &**text == "nothing" => Ok(None),
            [Value::Str(text)] if &**text == "fail" => Err(
                uno_props::MarkupExtensionError::ProvideValueFailed("no join".into()),
            ),
            values => Ok(values.first().cloned()),
        }),
        ..uno_props::ClassVTable::EMPTY
    })));
    uno_styling::resource_resolver::set_custom_resource_loader(Some(|_, _, _| None));
    let page = uno_element::activate_type(generated::failing::register()).expect("compiled");
    let compiled: Vec<_> = uno_xaml::take_deferred_errors()
        .iter()
        .map(ToString::to_string)
        .collect();
    let lines: Vec<_> = FAILING.lines().collect();
    let loader: Vec<_> = (0..lines.len())
        .filter(|i| lines[*i].contains("<TextBlock"))
        .filter_map(|bad| {
            let text: Vec<_> = lines
                .iter()
                .enumerate()
                .map(|(i, line)| if i == bad || !line.contains("<TextBlock") { *line } else { "" })
                .collect();
            let error = XamlReader::load(&text.join("\n"), None).err()?;
            let at = error.position();
            Some(format!("Failing.xaml:{}:{}: {}", at.line, at.column, at.message))
        })
        .collect();
    assert_eq!(compiled, loader);
    assert_eq!(loader.len(), 6);
    let last = FrameworkElement::find_name(&page, "Last").expect("last");
    assert_eq!(uno_element::TextBlock::text(&last), Value::Str("done".into()));
}

/// The loader refuses anything but a VisualStateGroup in this collection, in a page when it is
/// loaded and in a template when it is built. The compiler stops at the same place.
#[test]
fn an_element_that_is_no_visual_state_group_fails_the_build() {
    let grid = r#"<Grid><VisualStateManager.VisualStateGroups>
<VisualStateGroup/><Border/>
</VisualStateManager.VisualStateGroups></Grid>"#;
    let template = format!(
        "<ContentPresenter Content=\"a\"><ContentPresenter.ContentTemplate><DataTemplate>\n{grid}\n</DataTemplate></ContentPresenter.ContentTemplate></ContentPresenter>"
    );
    for body in [grid.to_owned(), template] {
        let text = page_file(&body);
        let loader = match XamlReader::load(&text, None) {
            Err(error) => error,
            Ok(_) => uno_xaml::take_deferred_errors().remove(0),
        };
        let error = compile_files(&[("Main.xaml", text)]).expect_err("not a group");
        let (error, loader) = (error.position(), loader.position());
        assert_eq!(
            (error.line, error.column, &error.message),
            (loader.line, loader.column, &loader.message)
        );
        assert_eq!(error.file, "Main.xaml");
    }
}

#[test]
fn an_opted_out_page_that_fails_to_load_is_empty_and_reported() {
    generated::register_all();
    let page = uno_element::activate_type(generated::broken_opt_out::register()).expect("page");
    let content = uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_USERCONTROL_CONTENT);
    assert_eq!(page.get_value(content), Value::Null);
    let errors = uno_xaml::take_deferred_errors();
    let text = include_str!("fixtures/build_modes/BrokenOptOut.xaml");
    let loader = XamlReader::load_with_options(
        text,
        Some("ms-appx:///BrokenOptOut.xaml"),
        &uno_xaml::ParseOptions::untrusted(),
    )
    .err()
    .expect("loader");
    assert_eq!((loader.position().line, loader.position().column), (7, 17));
    assert_eq!(errors, [uno_xaml::XamlError::from(loader.to_exception())]);
}

fn platform_job(profile: impl Into<Option<PlatformProfile>>) -> Job {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    Job {
        xaml_dir: tests.join("fixtures/platforms"),
        out_dir: tests.join("generated/platforms"),
        ..job(profile)
    }
}

/// A page with the platform prefixes declared, and its compiled files.
fn platform_page(body: &str) -> String {
    let prefixes: String = [
        "desktop", "wasm", "android", "ios", "win", "not_desktop", "not_wasm", "not_win",
    ]
    .map(|prefix| format!(" xmlns:{prefix}=\"http://uno.ui/{prefix}\""))
    .concat();
    format!("<Page {XMLNS}{prefixes}><StackPanel>\n{body}\n</StackPanel></Page>")
}

type Files = std::collections::BTreeMap<String, String>;

fn compile_parts(
    profile: impl Into<Option<PlatformProfile>>,
    body: &str,
) -> Result<Files, uno_xamlc::CompileError> {
    compile(
        &platform_job(profile),
        &[("Main.xaml".to_owned(), platform_page(body))].into(),
    )
}

/// The folders of the files, and the targets that `mod.rs` names.
fn variants(files: &Files) -> (Vec<&str>, Vec<&str>) {
    let mut folders: Vec<_> = files.keys().filter_map(|name| Some(name.split_once('/')?.0)).collect();
    folders.dedup();
    let targets = files["mod.rs"]
        .lines()
        .filter(|line| line.contains("path = ") && !line.contains("not("))
        .map(|line| line.split('"').nth(1).expect("target"))
        .collect();
    (folders, targets)
}

const PLATFORM_FOLDERS: [(&str, PlatformProfile); 4] = [
    ("desktop", PlatformProfile::SkiaDesktop),
    ("wasm", PlatformProfile::WebAssembly),
    ("android", PlatformProfile::Android),
    ("ios", PlatformProfile::Ios),
];

#[test]
fn only_the_platforms_that_differ_get_files_of_their_own() {
    let wasm = r#"<wasm:TextBlock Text="a"/><not_wasm:TextBlock Text="b"/>"#;
    let desktop = r#"<desktop:TextBlock Text="a"/><wasm:TextBlock Text="b"/><not_wasm:Border/>"#;
    for (body, folders, targets) in [
        (wasm, &["desktop", "wasm"][..], &["emscripten"][..]),
        (desktop, &["android", "desktop", "ios", "wasm"], &["emscripten", "android", "ios"]),
        (r#"<android:Border/>"#, &["android", "desktop"], &["android"]),
    ] {
        let files = compile_parts(None, body).expect("variants");
        assert_eq!(variants(&files), (folders.to_vec(), targets.to_vec()), "{body}");
        // Nothing but the choice is outside the folders.
        assert_eq!(files.keys().filter(|name| !name.contains('/')).count(), 1);
        let row = |folder: &str| files[&format!("{folder}/xamlc-coverage.json")].clone();
        assert!(row("desktop").contains(r#""profile": "skia-desktop""#));
        for (folder, profile) in PLATFORM_FOLDERS {
            if !folders.contains(&folder) {
                continue;
            }
            let alone = compile_parts(profile, body).expect("one platform");
            let variant: Files = files
                .iter()
                .filter_map(|(name, text)| {
                    Some((name.strip_prefix(&format!("{folder}/"))?.to_owned(), text.clone()))
                })
                .collect();
            assert!(variant == alone, "{folder} of {body}");
        }
    }
}

#[test]
fn a_page_without_a_platform_prefix_has_the_files_of_desktop() {
    for body in [
        "<Border/>",
        // On no platform of the port.
        r#"<win:TextBlock Text="a"/><not_win:TextBlock Text="b"/>"#,
    ] {
        let files = compile_parts(None, body).expect("the target decides");
        let desktop = compile_parts(PlatformProfile::SkiaDesktop, body).expect("desktop");
        assert!(files == desktop, "{body}");
    }
    // The folder of a page is not a folder of the output.
    let sources = [("wasm/Main.xaml".to_owned(), platform_page("<wasm:Border/>"))].into();
    let files = compile(&platform_job(None), &sources).expect("page in a folder");
    assert_eq!(variants(&files).0, ["desktop", "wasm"]);
    assert!(files.contains_key("wasm/main.rs") && !files.contains_key("main.rs"));
}

#[test]
fn a_part_with_an_unknown_type_fails_for_the_platform_that_keeps_it() {
    for (prefix, profile) in &PLATFORM_FOLDERS[1..] {
        let body = format!("<Border/>\n<{prefix}:Missing/>");
        compile_parts(PlatformProfile::SkiaDesktop, &body).expect("desktop leaves it out");
        let error = compile_parts(None, &body).expect_err("an app for this platform cannot be built");
        assert!(error.to_string().starts_with("Main.xaml:3:"), "{error}");
        assert!(error.message().contains("unknown type"), "{error}");
        assert_eq!(error, compile_parts(*profile, &body).expect_err("the same alone"));
    }
}

/// A page that the loader reads needs no variant. It asks for the platform when it runs.
#[test]
fn an_opted_out_page_asks_for_the_platform_at_run_time() {
    let xaml = include_str!("fixtures/platforms/PlatformsOptOut.xaml");
    let sources = [("PlatformsOptOut.xaml".to_owned(), xaml.to_owned())].into();
    let files = compile(&platform_job(None), &sources).expect("opted out");
    assert_eq!(variants(&files).0, [""; 0]);
    let code = &files["platforms_opt_out.rs"];
    assert!(code.contains("profile: uno_xaml::namespace::PlatformProfile::current(),"), "{code}");
    assert!(code.contains(r#"include_str!("../../fixtures/platforms/PlatformsOptOut.xaml")"#), "{code}");
    let fixed = compile(&platform_job(PlatformProfile::Ios), &sources).expect("opted out");
    assert!(fixed["platforms_opt_out.rs"].contains("PlatformProfile::Ios,"));

    // Beside a page with variants, its path starts in the folder of the variant.
    let mut sources = sources;
    sources.insert("Main.xaml".into(), platform_page("<wasm:Border/>"));
    let files = compile(&platform_job(None), &sources).expect("variants");
    for folder in ["desktop", "wasm"] {
        let code = &files[&format!("{folder}/platforms_opt_out.rs")];
        assert!(code.contains(r#"include_str!("../../../fixtures/platforms/PlatformsOptOut.xaml")"#), "{code}");
    }
}

#[test]
fn check_and_generate_know_the_folders_of_the_platforms() {
    use uno_xamlc::{check, generate};
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("platform_folders");
    let _ = std::fs::remove_dir_all(&dir);
    let mut job = platform_job(None);
    job.xaml_dir = dir.join("in");
    job.out_dir = dir.join("out");
    let out = |name: &str| dir.join("out").join(name);
    let page = |body: &str| std::fs::write(dir.join("in/Main.xaml"), platform_page(body)).expect("page");
    std::fs::create_dir_all(&job.xaml_dir).expect("input");
    let ends = |drift: &[String], expected: &[&str]| {
        assert_eq!(drift.len(), expected.len(), "{drift:?}");
        for end in expected {
            assert!(
                drift.iter().any(|line| line.replace('\\', "/").ends_with(end)),
                "{end} is not in {drift:?}"
            );
        }
    };

    page("<Border/>");
    generate(&job).expect("one set");
    assert!(out("main.rs").exists() && !out("desktop").exists());

    // The first platform part moves the files into folders.
    page(r#"<wasm:TextBlock Text="a"/><android:TextBlock Text="b"/>"#);
    generate(&job).expect("variants");
    assert!(check(&job).expect("clean").is_empty());
    assert!(!out("main.rs").exists() && !out("helpers.rs").exists());
    assert!(!out("xamlc-coverage.json").exists());
    let generated = std::fs::read_to_string(out("wasm/main.rs")).expect("variant");

    // A changed file, a missing file and one too many.
    std::fs::write(out("wasm/main.rs"), "changed").expect("alter");
    std::fs::remove_file(out("android/helpers.rs")).expect("remove");
    std::fs::write(out("desktop/old_page.rs"), &generated).expect("old");
    std::fs::write(out("wasm/hand.rs"), "// Written by hand.\n").expect("hand");
    ends(
        &check(&job).expect("drift"),
        &["wasm/main.rs: drifted", "android/helpers.rs: missing", "desktop/old_page.rs: extra", "wasm/hand.rs: extra"],
    );
    generate(&job).expect("again");
    assert!(!out("desktop/old_page.rs").exists());
    ends(&check(&job).expect("a file of someone else"), &["wasm/hand.rs: extra"]);

    // Android has the files of desktop now; the file of someone else stays in its folder.
    page(r#"<wasm:TextBlock Text="a"/>"#);
    ends(
        &check(&job).expect("too many"),
        &["mod.rs: drifted", "desktop/xamlc-coverage.json: drifted", "wasm/xamlc-coverage.json: drifted",
          "android/helpers.rs: extra", "android/main.rs: extra", "android/mod.rs: extra",
          "android/xamlc-coverage.json: extra", "wasm/hand.rs: extra"],
    );
    generate(&job).expect("fewer");
    assert!(!out("android").exists());

    // The last platform part is gone, and so are the folders.
    page("<Border/>");
    std::fs::create_dir_all(out("ios")).expect("a folder of someone else");
    std::fs::write(out("ios/hand.rs"), "// Written by hand.\n").expect("hand");
    generate(&job).expect("one set");
    assert!(check(&job).expect("clean").is_empty());
    assert!(out("main.rs").exists() && !out("desktop").exists());
    for hand in ["wasm/hand.rs", "ios/hand.rs"] {
        assert_eq!(std::fs::read_to_string(out(hand)).expect("kept"), "// Written by hand.\n");
    }
    assert_eq!(std::fs::read_dir(out("wasm")).expect("folder").count(), 1);
    std::fs::remove_dir_all(dir).expect("cleanup");
}

/// The panel of the page and its children, each with its name, text and tag.
fn parts(page: &Strong<DependencyObject>) -> Vec<String> {
    use uno_element::{Panel, UIElementCollection};
    use uno_meta::metadata_api::property_by_name;
    let panel = FrameworkElement::find_name(page, "Parts").expect("panel");
    let children = Panel::children(&panel).expect("children");
    let children = (0..UIElementCollection::size(&children)).map(|i| match UIElementCollection::get_at(&children, i) {
        Ok(Value::Object(child)) => child,
        other => panic!("no child: {other:?}"),
    });
    std::iter::once(panel.clone())
        .chain(children)
        .map(|element| {
            ["Name", "Text", "Tag"]
                .map(|name| match property_by_name(element.type_index(), name).map(|p| element.get_value(p)) {
                    Some(Value::Str(text)) => text.to_string(),
                    _ => "-".to_owned(),
                })
                .join(" ")
        })
        .collect()
}

/// The checked-in page of each platform is the tree that the loader builds for this platform.
#[test]
fn the_compiled_variants_show_what_the_loader_shows() {
    use uno_meta::metadata_api::TypeIndex;
    let xaml = include_str!("fixtures/platforms/Platforms.xaml");
    type Page = fn() -> TypeIndex;
    let platforms: [(PlatformProfile, Page, [&str; 3]); 4] = [
        (
            PlatformProfile::SkiaDesktop,
            || {
                variants::desktop::register_all();
                variants::desktop::platforms::register()
            },
            ["Parts - desktop", "Desktop desktop -", "NotWasm not wasm -"],
        ),
        (
            PlatformProfile::WebAssembly,
            || {
                variants::wasm::register_all();
                variants::wasm::platforms::register()
            },
            ["Parts - wasm", "Wasm wasm -", ""],
        ),
        (
            PlatformProfile::Android,
            || {
                variants::android::register_all();
                variants::android::platforms::register()
            },
            ["Parts - android", "NotWasm not wasm -", ""],
        ),
        (
            PlatformProfile::Ios,
            || {
                variants::ios::register_all();
                variants::ios::platforms::register()
            },
            ["Parts - ios", "NotWasm not wasm -", ""],
        ),
    ];
    for (profile, register, expected) in platforms {
        // The registered types belong to the thread.
        std::thread::spawn(move || {
            let compiled = uno_element::activate_type(register()).expect("compiled page");
            let options = uno_xaml::ParseOptions { profile, ..uno_xaml::ParseOptions::untrusted() };
            let loaded = XamlReader::load_with_options(xaml, None, &options).expect("loader");
            let mut expected: Vec<_> = expected.iter().filter(|part| !part.is_empty()).copied().collect();
            expected.push("Everywhere everywhere -");
            assert_eq!(parts(&compiled), expected, "compiled for {profile:?}");
            assert_eq!(parts(&loaded), expected, "loaded for {profile:?}");
        })
        .join()
        .expect("same tree");
    }
}

/// The machines that run this test are desktops.
#[test]
fn the_target_of_the_build_picks_the_checked_in_variant() {
    platforms::register_all();
    let desktop = ["Parts - desktop", "Desktop desktop -", "NotWasm not wasm -", "Everywhere everywhere -"];
    let page = uno_element::activate_type(platforms::platforms::register()).expect("compiled page");
    assert_eq!(parts(&page), desktop);
    let page = uno_element::activate_type(platforms::platforms_opt_out::register()).expect("loader");
    assert_eq!(parts(&page), ["Parts - -", "Desktop desktop -"]);
}
