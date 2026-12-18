//! Application launch with the core `Window` (APP-01, D-05/D-06): an `Application` subclass
//! fills the framework-created `Window` from `on_launched`; the window binds to a content root.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_APPLICATION;
use uno_props::{ClassVTable, DependencyObject, LaunchActivatedEventArgs, RoutedEventArgs};
use uno_types::SizeF;

use uno_element::window::{
    WindowSizeChangedEventArgs, WindowVisibilityChangedEventArgs, install_window_factory,
};
use uno_element::{Border, Window};
use uno_styling::Application;

use support::TestRoot;

static APP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPLICATION),
    base: Some(Application::class_vtable()),
    on_launched: Some(on_launched),
    ..ClassVTable::EMPTY
};

thread_local! {
    static LAUNCHED_CONTENT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static EVENTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CANCEL_CLOSE: Cell<bool> = const { Cell::new(false) };
}

fn on_launched(_app: &DependencyObject, _args: &mut LaunchActivatedEventArgs) {
    let window = Application::window().expect("the framework created the window");
    Window::set_title(&window, "Readiness");
    let border = Border::create();
    Window::set_content(&window, Some(border.clone())).expect("content");
    LAUNCHED_CONTENT.with(|slot| *slot.borrow_mut() = Some(border));
}

fn create_app() -> Strong<DependencyObject> {
    Application::create_subclass(&APP_VTABLE)
}

fn log(event: String) {
    EVENTS.with(|events| events.borrow_mut().push(event));
}

extern "C" fn on_closed(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    log("closed".to_string());
    if CANCEL_CLOSE.with(Cell::get) {
        args.set_handled(true);
    }
}

extern "C" fn on_activated(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    log("activated".to_string());
}

extern "C" fn on_visibility(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let visible = args
        .payload::<WindowVisibilityChangedEventArgs>()
        .expect("visibility payload")
        .visible;
    log(format!("visible={visible}"));
}

extern "C" fn on_size(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let size = args.payload::<WindowSizeChangedEventArgs>().expect("size payload").size;
    log(format!("size={}x{}", size.width, size.height));
}

fn take_events() -> Vec<String> {
    EVENTS.with(|events| std::mem::take(&mut *events.borrow_mut()))
}

#[test]
fn on_launched_fills_the_core_window_and_the_bound_root_holds_its_content() {
    let test_root = TestRoot::new(SizeF { width: 320.0, height: 200.0 }, 1.0);
    install_window_factory();

    Application::start(create_app).expect("start");

    let window = Application::window().expect("window");
    assert!(Window::is_window(&window));
    assert_eq!(Window::title(&window), "Readiness");
    let border = LAUNCHED_CONTENT.with(|slot| slot.borrow().clone()).expect("content set");
    assert!(Window::content(&window).expect("content").ptr_eq(&border));

    // A host binds the window to its content root: the root takes the window's content.
    let root = test_root.content_root();
    Window::bind_content_root(&window, root.clone()).expect("bind");
    assert!(root.root_visual().expect("root visual").ptr_eq(&border));
    assert_eq!(Window::bounds(&window).width, 320.0);

    // Content set after binding goes straight to the root.
    let replacement = Border::create();
    Window::set_content(&window, Some(replacement.clone())).expect("replace");
    assert!(root.root_visual().expect("root visual").ptr_eq(&replacement));
}

#[test]
fn activate_close_and_size_raise_window_events() {
    let test_root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    install_window_factory();
    Application::start(create_app).expect("start");
    let window = Application::window().expect("window");
    Window::bind_content_root(&window, test_root.content_root()).expect("bind");
    take_events();

    Window::add_closed_handler(&window, on_closed, std::ptr::null_mut(), None);
    Window::add_activated_handler(&window, on_activated, std::ptr::null_mut(), None);
    Window::add_visibility_changed_handler(&window, on_visibility, std::ptr::null_mut(), None);
    Window::add_size_changed_handler(&window, on_size, std::ptr::null_mut(), None);

    Window::activate(&window);
    assert!(Window::visible(&window));
    assert_eq!(take_events(), vec!["visible=true", "activated"]);

    Window::on_host_size_changed(&window, SizeF { width: 640.0, height: 480.0 });
    assert_eq!(take_events(), vec!["size=640x480"]);
    assert_eq!(test_root.content_root().size(), SizeF { width: 640.0, height: 480.0 });
    assert_eq!(Window::bounds(&window).height, 480.0);

    // A Closed handler that sets Handled cancels the close (WinUI 3).
    CANCEL_CLOSE.with(|cancel| cancel.set(true));
    assert!(!Window::close(&window));
    assert!(Window::visible(&window));
    assert_eq!(take_events(), vec!["closed"]);

    CANCEL_CLOSE.with(|cancel| cancel.set(false));
    assert!(Window::close(&window));
    assert!(!Window::visible(&window));
    assert!(Window::is_closed(&window));
    assert_eq!(take_events(), vec!["closed", "visible=false"]);
    assert!(test_root.content_root().root_visual().is_none(), "close detaches the content");

    // Activate after close does nothing.
    Window::activate(&window);
    assert!(take_events().is_empty());
}

#[test]
fn application_exit_closes_the_window_and_raises_closed() {
    let _test_root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    install_window_factory();
    Application::start(create_app).expect("start");
    let window = Application::window().expect("window");
    Window::add_closed_handler(&window, on_closed, std::ptr::null_mut(), None);
    take_events();

    Application::exit();

    assert_eq!(take_events(), vec!["closed"]);
    assert!(Window::is_closed(&window));
    assert!(Application::window().is_none());
}

#[test]
fn window_activates_by_name() {
    let window = uno_element::activate("Microsoft.UI.Xaml.Window").expect("activatable");
    assert!(Window::is_window(&window));
}
