//! Generated OneTime bindings and compiler diagnostics.
#[path = "fixtures/xbind/BindPage.xaml.rs"]
mod code;
pub use code::BindPageCode;
#[path = "generated/xbind/mod.rs"]
mod generated;

use generated::bind_page::BindPage;
use uno_dispatch::DispatcherQueue;
use uno_element::{Frame, Page, TextBlock};
use uno_host::HostCallbacks;
use uno_props::Value;
use uno_xaml::namespace::PlatformProfile;
use uno_xamlc::{Job, compile};

fn job() -> Job {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xbind");
    Job {
        xaml_dir: dir.clone(),
        code_behind_dir: Some(dir),
        out_dir: Default::default(),
        types_file: None,
        profile: PlatformProfile::SkiaDesktop,
    }
}

#[test]
fn tracer_xbind_onetime_and_bad_path() {
    extern "C" fn noop(_: *mut std::ffi::c_void) {}
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    generated::register_all();
    let frame = Frame::create();
    assert!(Frame::navigate(&frame, generated::bind_page::register(), None).unwrap());
    queue.pump(0).unwrap();
    let Value::Object(page) = Frame::content(&frame) else {
        panic!("page")
    };
    let component = Page::component(&page)
        .unwrap()
        .downcast::<BindPage>()
        .unwrap();
    assert!(matches!(TextBlock::text(&component.headline), Value::Str(s) if &*s == "Welcome"));
    component.set_title("Changed".into());
    queue.pump(0).unwrap();
    assert_eq!(component.get_title(), "Changed");
    assert!(matches!(TextBlock::text(&component.headline), Value::Str(s) if &*s == "Welcome"));
    Page::set_frame(&page, None).unwrap();

    let bad = include_str!("fixtures/xbind/bad/BadPath.xaml");
    let message = compile(&job(), &[("bad/BadPath.xaml".into(), bad.into())].into())
        .unwrap_err()
        .to_string();
    assert!(message.starts_with("bad/BadPath.xaml:4:30:"), "{message}");
    assert!(message.contains("Missing"), "{message}");
}
