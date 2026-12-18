//! Application launch through the window-factory seam (APP-01, D-05/D-06).
//!
//! `uno-styling` cannot see `uno-element`'s `Window`, so these tests install a synthetic window
//! class through the same seam `uno_element::window::install_window_factory` uses.

use std::cell::{Cell, RefCell};

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_APPLICATION, TYPE_DEPENDENCYOBJECT};
use uno_props::{ClassVTable, DependencyObject, LaunchActivatedEventArgs};
use uno_styling::application::{
    ApplicationError, WindowFactory, install_window_factory,
};
use uno_styling::Application;

static TEST_WINDOW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

static TEST_APP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPLICATION),
    base: Some(Application::class_vtable()),
    on_launched: Some(test_app_on_launched),
    ..ClassVTable::EMPTY
};

thread_local! {
    static CREATED: RefCell<Vec<Strong<DependencyObject>>> = const { RefCell::new(Vec::new()) };
    static CLOSED: Cell<u32> = const { Cell::new(0) };
    static LAUNCH_LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn create_test_window() -> Strong<DependencyObject> {
    let window = DependencyObject::with_type(TypeIndex(TYPE_DEPENDENCYOBJECT), &TEST_WINDOW_VTABLE);
    CREATED.with(|created| created.borrow_mut().push(window.clone()));
    window
}

fn close_test_window(_window: &Strong<DependencyObject>) {
    CLOSED.with(|closed| closed.set(closed.get() + 1));
}

fn test_app_on_launched(app: &DependencyObject, args: &mut LaunchActivatedEventArgs) {
    let current = Application::existing().expect("Current is set before OnLaunched");
    let is_current = std::ptr::eq(&*current, app);
    // The window exists before OnLaunched runs, so the app can fill it.
    let has_window = Application::window().is_some();
    LAUNCH_LOG.with(|log| {
        log.borrow_mut()
            .push(format!("launched current={is_current} window={has_window} kind={} args={:?}", args.kind, args.arguments));
    });
}

fn create_test_app() -> Strong<DependencyObject> {
    Application::create_subclass(&TEST_APP_VTABLE)
}

fn install_test_factory() {
    install_window_factory(WindowFactory {
        create: create_test_window,
        close: close_test_window,
    });
}

#[test]
fn tracer_start_creates_the_window_and_runs_on_launched_with_current_set() {
    install_test_factory();

    Application::start(create_test_app).expect("start");

    let log = LAUNCH_LOG.with(|log| log.borrow().clone());
    assert_eq!(log, vec!["launched current=true window=true kind=0 args=\"\"".to_string()]);
    let window = Application::window().expect("the app owns its window");
    let created = CREATED.with(|created| created.borrow().clone());
    assert_eq!(created.len(), 1, "the factory runs once");
    assert!(window.ptr_eq(&created[0]), "Application::window is the factory's window");
    assert!(std::ptr::eq(
        Application::current().class(),
        &TEST_APP_VTABLE
    ));
}

#[test]
fn start_without_a_window_factory_is_a_typed_error_and_changes_nothing() {
    // A fresh test thread has no factory installed.
    let result = Application::start(create_test_app);
    assert_eq!(result, Err(ApplicationError::NoWindowFactory));
    assert!(Application::existing().is_none());
    assert!(Application::window().is_none());
    assert!(LAUNCH_LOG.with(|log| log.borrow().is_empty()));
}

#[test]
fn start_with_a_non_application_object_is_rejected() {
    install_test_factory();
    let not_app = DependencyObject::with_type(TypeIndex(TYPE_DEPENDENCYOBJECT), &TEST_WINDOW_VTABLE);
    assert_eq!(
        Application::start_with_object(not_app),
        Err(ApplicationError::NotApplication)
    );
    assert!(Application::window().is_none());
}

#[test]
fn exit_closes_the_owned_window_through_the_factory() {
    install_test_factory();
    Application::start(create_test_app).expect("start");
    Application::exit();
    assert_eq!(CLOSED.with(Cell::get), 1);
    assert!(Application::window().is_none());
    // A second exit has no window to close.
    Application::exit();
    assert_eq!(CLOSED.with(Cell::get), 1);
}
