//! Execute the checked-in output through the same activation path as an app.
#[path = "generated/pages/mod.rs"]
mod generated;

use uno_dispatch::DispatcherQueue;
use uno_element::{Frame, FrameworkElement, Page, TextBlock};
use uno_host::HostCallbacks;
use uno_props::Value;

extern "C" fn noop(_: *mut std::ffi::c_void) {}

#[test]
fn tracer_hello_page_navigates_initialized() {
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    generated::register_all();
    let frame = Frame::create();
    let ty = generated::hello::register();
    assert!(Frame::navigate(&frame, ty, None).expect("navigate"));
    queue.pump(0).expect("UI thread");
    assert_ne!(queue.next_wake(), Some(0));
    let Value::Object(page) = Frame::content(&frame) else {
        panic!("expected page")
    };
    let component = Page::component(&page).expect("component");
    let hello = component
        .downcast_ref::<generated::hello::HelloPage>()
        .expect("HelloPage");
    assert!(matches!(TextBlock::text(&hello.greeting), Value::Str(s) if &*s == "Hello, world!"));
    assert!(
        FrameworkElement::find_name(&page, "Greeting")
            .expect("Greeting")
            .ptr_eq(&hello.greeting)
    );
}

use std::fs;
use uno_xaml::{XamlReader, namespace::PlatformProfile};
use uno_xamlc::{Job, check, generate};

const NS: &str = r#"xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" xmlns:f="using:fixtures""#;

fn with_job(text: &str, test: impl FnOnce(&Job)) {
    let dir = std::env::temp_dir().join(format!(
        "xamlc-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let job = Job {
        xaml_dir: dir.join("in"),
        out_dir: dir.join("out"),
        profile: PlatformProfile::WebAssembly,
        types_file: None,
    };
    fs::create_dir_all(&job.xaml_dir).expect("input directory");
    fs::write(job.xaml_dir.join("Example.xaml"), text.replace("NS", NS)).expect("input page");
    test(&job);
    fs::remove_dir_all(dir).expect("remove test directory");
}

fn rejects(text: &str) -> String {
    let mut message = String::new();
    with_job(text, |job| {
        let error = generate(job).expect_err("invalid markup must be rejected");
        let pos = error.position();
        assert!(
            pos.line > 0 && pos.column > 0 && pos.file == "Example.xaml",
            "{error}"
        );
        message = error.message().to_owned();
    });
    message
}

#[test]
fn invalid_and_duplicate_names_fail_before_writing_rust() {
    for name in ["match", "9lives", "a-b", "self", "_", "page", "ñ"] {
        rejects(&format!(r#"<Page NS><Border x:Name="{name}"/></Page>"#));
    }
    for name in ["MyBorder", "my_border"] {
        rejects(&format!(
            r#"<Page NS><Grid><Border x:Name="MyBorder"/><Border x:Name="{name}"/></Grid></Page>"#
        ));
    }
    rejects(r#"<Page NS x:Class="fixtures.Not-Rust"/>"#);
}

#[test]
fn positioned_errors_match_the_loader() {
    for text in [
        "<Page NS><Bogus/></Page>",
        r#"<Page NS><Border Bogus="1"/></Page>"#,
        r#"<Page NS><Border Width="bad"/></Page>"#,
    ] {
        let error = XamlReader::load(&text.replace("NS", NS), None)
            .err()
            .expect("loader error");
        assert_eq!(rejects(text), error.message());
    }
}

#[test]
fn empty_document_is_positioned() {
    rejects("");
}

#[test]
fn deferred_directives_are_explicit_errors() {
    for directive in [
        "Load",
        "DeferLoadStrategy",
        "Phase",
        "Shared",
        "Type",
        "Null",
    ] {
        let message = rejects(&format!(
            r#"<Page NS><Border x:{directive}="true"/></Page>"#
        ));
        assert!(
            message.contains("not supported by the compiler yet"),
            "{message}"
        );
    }
}

#[test]
fn recursive_component_is_rejected() {
    assert!(
        rejects(r#"<Page NS x:Class="fixtures.Example"><f:Example/></Page>"#).contains("cycle")
    );
}

#[test]
fn drift_is_byte_exact_and_reports_extra_and_missing_files() {
    with_job("<Page NS/>", |job| {
        generate(job).expect("generate");
        assert!(check(job).expect("no drift").is_empty());
        fs::write(job.out_dir.join("extra.rs"), "").expect("extra");
        fs::write(job.out_dir.join("mod.rs"), "changed").expect("changed");
        fs::remove_file(job.out_dir.join("helpers.rs")).expect("missing");
        let drift = check(job).expect("drift");
        assert_eq!(drift.len(), 3);
        for suffix in ["mod.rs: drifted", "helpers.rs: missing", "extra.rs: extra"] {
            assert!(drift.iter().any(|line| line.ends_with(suffix)));
        }
    });
}
