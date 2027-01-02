//! Application launch through the window-factory seam (APP-01, D-05/D-06).
//!
//! `uno-styling` cannot see `uno-element`'s `Window`, so these tests install a synthetic window
//! class through the same seam `uno_element::window::install_window_factory` uses.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::Arc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_PANEL_BACKGROUND, PROP_SOLIDCOLORBRUSH_COLOR, TYPE_APPLICATION, TYPE_DEPENDENCYOBJECT, TYPE_PANEL,
};
use uno_props::{
    BaseSource, ClassVTable, DependencyObject, LaunchActivatedEventArgs, SolidColorBrush,
    StructValue, Theme, UnhandledExceptionEventArgs, Value,
};
use uno_styling::application::{
    APPLICATION_THEME_DARK, APPLICATION_THEME_LIGHT, ApplicationError, WindowFactory,
    install_window_factory,
};
use uno_styling::framework_theming::{self, FixedSystemSettings, register_theme_root};
use uno_styling::{Application, ResourceDictionary, set_theme_resource};
use uno_types::Color;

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

// --- UnhandledException (Uno RaiseRecoverableUnhandledException) --------------------------

static HANDLING_APP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPLICATION),
    base: Some(Application::class_vtable()),
    on_launched: Some(panicking_on_launched),
    unhandled_exception: Some(app_handles_exception),
    ..ClassVTable::EMPTY
};

static NON_HANDLING_APP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPLICATION),
    base: Some(Application::class_vtable()),
    on_launched: Some(panicking_on_launched),
    ..ClassVTable::EMPTY
};

thread_local! {
    static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static SUBSCRIBER_HANDLES: Cell<bool> = const { Cell::new(false) };
}

fn panicking_on_launched(_app: &DependencyObject, _args: &mut LaunchActivatedEventArgs) {
    panic!("launch failed");
}

fn app_handles_exception(_app: &DependencyObject, args: &mut UnhandledExceptionEventArgs) {
    SEEN.with(|seen| seen.borrow_mut().push(format!("app:{}", args.message)));
    args.handled = true;
}

extern "C" fn subscriber(_ctx: *mut c_void, args: &mut UnhandledExceptionEventArgs) {
    SEEN.with(|seen| seen.borrow_mut().push(format!("subscriber:{}:{}", args.message, args.handled)));
    if SUBSCRIBER_HANDLES.with(Cell::get) {
        args.handled = true;
    }
}

#[test]
fn raise_recoverable_unhandled_exception_returns_handled() {
    let token = Application::add_unhandled_exception(subscriber, std::ptr::null_mut());
    assert!(!Application::raise_recoverable_unhandled_exception("e1"), "nobody handled it");
    SUBSCRIBER_HANDLES.with(|h| h.set(true));
    assert!(Application::raise_recoverable_unhandled_exception("e2"));
    assert!(Application::remove_unhandled_exception(token));
    assert!(!Application::raise_recoverable_unhandled_exception("e3"), "removed subscriber");
    assert_eq!(
        SEEN.with(|seen| seen.borrow().clone()),
        vec!["subscriber:e1:false".to_string(), "subscriber:e2:false".to_string()]
    );
}

// Keep a cutoff even when the guard is absent. The diagnostic itself must not
// start a second reporting cycle if the app raises another exception from it.
fn raise_again(args: &mut UnhandledExceptionEventArgs) {
    let calls = SEEN.with_borrow_mut(|seen| {
        seen.push(args.message.clone());
        seen.len()
    });
    args.handled = true;
    let recurse = matches!(args.message.as_str(), "first" | "nested") || args.message.starts_with("initial report");
    if recurse && calls < 320 {
        Application::raise_recoverable_unhandled_exception("nested");
    }
}

fn check_recursive_exception() {
    use uno_props::handler_nesting::{self, Raised};

    for from_report in [false, true] {
        let stops = handler_nesting::stops();
        if from_report {
            handler_nesting::loop_stopped(None, Raised::Text("initial report"));
        } else {
            assert!(Application::raise_recoverable_unhandled_exception("first"));
        }
        let seen = SEEN.take();
        assert!((2..320).contains(&seen.len()), "{} calls", seen.len());
        assert_eq!(seen.iter().filter(|s| s.contains("Do not undo")).count(), 1);
        assert!(handler_nesting::stops() > stops);
        assert!(Application::raise_recoverable_unhandled_exception("after"));
        assert_eq!(SEEN.take(), ["after"]);
    }
}

#[test]
fn runaway_exception_subscriber_recovers() {
    extern "C" fn recursive(_: *mut c_void, args: &mut UnhandledExceptionEventArgs) {
        raise_again(args);
    }
    let token = Application::add_unhandled_exception(recursive, std::ptr::null_mut());
    check_recursive_exception();
    Application::remove_unhandled_exception(token);
}

#[test]
fn runaway_exception_slot_recovers() {
    static RECURSIVE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_APPLICATION),
        base: Some(Application::class_vtable()),
        unhandled_exception: Some(|_, args| raise_again(args)),
        ..ClassVTable::EMPTY
    };
    install_test_factory();
    Application::start(|| Application::create_subclass(&RECURSIVE)).expect("start");
    check_recursive_exception();
    Application::exit();
}

#[test]
fn a_handled_on_launched_exception_does_not_propagate() {
    install_test_factory();
    let token = Application::add_unhandled_exception(subscriber, std::ptr::null_mut());
    let result = Application::start(|| Application::create_subclass(&HANDLING_APP_VTABLE));
    assert_eq!(result, Ok(()));
    // The app's own slot runs first and handles it; subscribers still see the args.
    assert_eq!(
        SEEN.with(|seen| seen.borrow().clone()),
        vec!["app:launch failed".to_string(), "subscriber:launch failed:true".to_string()]
    );
    Application::remove_unhandled_exception(token);
}

#[test]
fn an_unhandled_on_launched_exception_propagates() {
    install_test_factory();
    let outcome = std::panic::catch_unwind(|| {
        let _ = Application::start(|| Application::create_subclass(&NON_HANDLING_APP_VTABLE));
    });
    let payload = outcome.expect_err("the exception propagates out of start");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"launch failed"));
}

// --- RequestedTheme / Resources on the launched app ---------------------------------------

static THEMED_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    ..ClassVTable::EMPTY
};

const LIGHT_COLOR: Color = Color { a: 255, r: 0xAD, g: 0xD8, b: 0xE6 };
const DARK_COLOR: Color = Color { a: 255, r: 0x00, g: 0x00, b: 0x8B };

fn brush_color(brush: &DependencyObject) -> Color {
    match brush.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)) {
        Value::Struct(StructValue::Color(color)) => color,
        other => panic!("not a color: {other:?}"),
    }
}

#[test]
fn requested_theme_on_the_launched_app_re_resolves_application_theme_resources() {
    framework_theming::install_system_settings(Arc::new(FixedSystemSettings::light()));
    install_test_factory();
    Application::start(create_test_app).expect("start");
    assert!(std::ptr::eq(Application::current().class(), &TEST_APP_VTABLE));

    // Application.Resources with Light/Dark theme dictionaries.
    let resources = Application::resources();
    let light = ResourceDictionary::create();
    let dark = ResourceDictionary::create();
    ResourceDictionary::insert(&light, "AppBrushColor".into(), Value::Struct(StructValue::Color(LIGHT_COLOR)));
    ResourceDictionary::insert(&dark, "AppBrushColor".into(), Value::Struct(StructValue::Color(DARK_COLOR)));
    ResourceDictionary::add_theme_dictionary(&resources, "Light", light).unwrap();
    ResourceDictionary::add_theme_dictionary(&resources, "Dark", dark).unwrap();

    let root = DependencyObject::with_type(TypeIndex(TYPE_PANEL), &THEMED_PANEL_VTABLE);
    let brush = SolidColorBrush::create();
    // The theme walk reaches the brush through the root's Background value.
    root.set_value(PropertyIndex(PROP_PANEL_BACKGROUND), Value::Object(brush.clone())).unwrap();
    assert!(set_theme_resource(&brush, PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), "AppBrushColor", BaseSource::Local));
    register_theme_root(&root);
    assert_eq!(brush_color(&brush), LIGHT_COLOR);

    Application::set_requested_theme(APPLICATION_THEME_DARK).expect("RequestedTheme");
    assert_eq!(uno_props::theming::base_theme(), Theme::Dark);
    assert_eq!(brush_color(&brush), DARK_COLOR, "the {{ThemeResource}} re-resolved");
    Application::set_requested_theme(APPLICATION_THEME_LIGHT).unwrap();
    assert_eq!(brush_color(&brush), LIGHT_COLOR);
}
