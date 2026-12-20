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
    assert!(pixels.chunks_exact(4).any(|p| p != &pixels[..4]));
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
    job.out_dir = std::env::temp_dir().join(format!("xamlc-coverage-{}", std::process::id()));
    uno_xamlc::generate(&job).expect("generate");
    assert!(uno_xamlc::check(&job).expect("clean").is_empty());
    std::fs::write(job.out_dir.join("xamlc-coverage.json"), "[]").expect("alter");
    let drift = uno_xamlc::check(&job).expect("check");
    assert_eq!(drift.len(), 1);
    assert!(drift[0].ends_with("xamlc-coverage.json: drifted"));
    std::fs::remove_dir_all(job.out_dir).expect("cleanup");
}
