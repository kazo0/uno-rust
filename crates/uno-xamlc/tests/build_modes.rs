#[path = "generated/build_modes/mod.rs"]
mod generated;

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

fn job(profile: PlatformProfile) -> Job {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    Job {
        xaml_dir: tests.join("fixtures/build_modes"),
        out_dir: tests.join("generated/build_modes"),
        profile,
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
    job.profile = PlatformProfile::WebAssembly;
    let drift = uno_xamlc::check(&job).expect("wrong profile");
    for suffix in ["opt_out.rs: drifted", "xamlc-coverage.json: drifted"] {
        assert!(drift.iter().any(|line| line.ends_with(suffix)), "{drift:?}");
    }
    job.profile = PlatformProfile::SkiaDesktop;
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
