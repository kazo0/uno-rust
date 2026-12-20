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
