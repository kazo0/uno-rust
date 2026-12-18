//! The headless host binds the core `Window` to its content root on the fake clock (APP-01,
//! D-06): an `Application` subclass fills the window from `on_launched`, `Window::activate`
//! asks the host for a frame, and the next pump renders the window's content.

mod support;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_APPLICATION;
use uno_props::{ClassVTable, DependencyObject, LaunchActivatedEventArgs};

use uno_element::Window;
use uno_host_headless::{HeadlessHost, ServiceCall};
use uno_styling::Application;

static APP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPLICATION),
    base: Some(Application::class_vtable()),
    on_launched: Some(on_launched),
    ..ClassVTable::EMPTY
};

fn on_launched(_app: &DependencyObject, _args: &mut LaunchActivatedEventArgs) {
    let window = Application::window().expect("window");
    Window::set_title(&window, "Headless");
    Window::set_content(&window, Some(support::build_border_basic())).expect("content");
}

fn create_app() -> Strong<DependencyObject> {
    Application::create_subclass(&APP_VTABLE)
}

#[test]
fn tracer_launched_window_binds_to_the_headless_root_and_renders_a_frame() {
    let mut host = HeadlessHost::new(200.0, 120.0, 1.0).expect("headless host");
    uno_element::window::install_window_factory();
    Application::start(create_app).expect("start");
    let window = Application::window().expect("window");

    host.bind_window(&window).expect("bind");
    Window::activate(&window);

    assert!(
        host.services_log()
            .iter()
            .any(|call| matches!(call, ServiceCall::Frame { .. })),
        "Activate asks the host for a frame"
    );
    assert!(host.pixels().is_empty(), "nothing is rendered before the pump");
    host.run_until_idle().expect("idle");

    let root = host.content_root();
    assert!(root.root_visual().is_some_and(|visual| {
        Window::content(&window).is_some_and(|content| content.ptr_eq(&visual))
    }));
    assert!(root.recorded_element_count() > 0, "the window's content was recorded");
    let pixels = host.pixels();
    assert_eq!(pixels.len(), 200 * 120 * 4);
    assert!(pixels.chunks(4).any(|px| px[3] != 0), "the border painted pixels");
}
