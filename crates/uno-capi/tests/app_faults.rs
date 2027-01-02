//! Faults of an app behind the C interface (OBJM-10, plan 28-08): endless handlers are stopped as in
//! a Rust app. Each call returns its status, the slot `unhandled_exception` gets one text, nothing
//! unwinds into C, and the same objects work afterwards.
//!
//! Every test that forces a stop begins with `runaway_`, so that the rest of the suite can run
//! without one.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::null_mut;

use uno_capi::*;
use uno_meta::tables::{
    EVENT_APPBAR_CLOSED, EVENT_APPBAR_OPENED, EVENT_CONTROL_ISENABLEDCHANGED, EVENT_FRAMEWORKELEMENT_SIZECHANGED,
    PROP_APPBAR_ISOPEN, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_NAME,
    PROP_FRAMEWORKELEMENT_WIDTH, TYPE_APPBAR, TYPE_APPLICATION, TYPE_BORDER, TYPE_CONTROL,
};

/// The stack of a main thread on Windows.
const MAIN_STACK: usize = 1024 * 1024;

/// A callback that is called more often answers no more, so that a fault of the port is a red test.
/// The limit of the port comes first.
const MOST_CALLS: u32 = 600;

thread_local! {
    /// Calls of the callbacks that answer with a change.
    static CALLS: Cell<u32> = const { Cell::new(0) };
    /// Calls of [`count`].
    static COUNTED: Cell<u32> = const { Cell::new(0) };
    /// What was not `UNO_OK` inside a callback. An assertion there would end the process.
    static BAD: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
    /// The bytes that the slot got.
    static REPORTS: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
}

/// Counts a call; `false` means: change nothing more.
fn may_answer() -> bool {
    CALLS.set(CALLS.get() + 1);
    CALLS.get() <= MOST_CALLS
}

fn note(status: i32) {
    if status != UNO_OK {
        BAD.with_borrow_mut(|bad| bad.push(status));
    }
}

fn last_error() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: `buf` is valid for writes of its length.
    let len = unsafe { uno_last_error(buf.as_mut_ptr(), buf.len()) };
    String::from_utf8(buf[..usize::try_from(len).expect("the last error")].to_vec()).expect("UTF-8")
}

#[track_caller]
fn ok(status: i32) {
    assert_eq!(status, UNO_OK, "{}", last_error());
}

fn create(type_id: u32) -> u64 {
    let mut handle = 0;
    // SAFETY: `handle` is a valid out pointer.
    ok(unsafe { uno_create(type_id, &mut handle) });
    handle
}

fn get_f64(handle: u64, property: u32) -> f64 {
    let mut value = 0.0;
    // SAFETY: `value` is a valid out pointer.
    note(unsafe { uno_get_f64(handle, property, &mut value) });
    value
}

fn get_bool(handle: u64, property: u32) -> bool {
    let mut value = false;
    // SAFETY: `value` is a valid out pointer.
    note(unsafe { uno_get_bool(handle, property, &mut value) });
    value
}

type Callback = extern "C" fn(*mut c_void, u64, u32);

fn on_event(handle: u64, event: u32, callback: Callback) -> u64 {
    let mut token = 0;
    // SAFETY: the callbacks of this file do not read the context; `token` is a valid out pointer.
    ok(unsafe { uno_subscribe_event(handle, event, Some(callback), null_mut(), None, &mut token) });
    token
}

/// The context of the callback is `other`, a handle.
fn on_change(handle: u64, property: u32, callback: Callback, other: u64) -> u64 {
    let mut token = 0;
    let ctx = std::ptr::without_provenance_mut(usize::try_from(other).expect("a 64-bit address"));
    // SAFETY: the callback reads the context as a number only; `token` is a valid out pointer.
    ok(unsafe { uno_subscribe_property_changed(handle, property, Some(callback), ctx, None, &mut token) });
    token
}

fn register_class(base: u32, name: &str) -> u32 {
    let mut type_id = 0;
    // SAFETY: `name` is valid for reads of its length; `type_id` is a valid out pointer.
    ok(unsafe { uno_register_class(base, name.as_ptr(), name.len(), &mut type_id) });
    type_id
}

fn set_slot(type_id: u32, slot: u32, callback: unsafe extern "C" fn()) {
    ok(uno_class_set_callback(type_id, slot, Some(callback), null_mut()));
}

/// A window of 400 by 300 with `content`, after its first frame.
fn open_window(content: u64) -> u64 {
    let mut window = 0;
    // SAFETY: `window` is a valid out pointer.
    ok(unsafe { uno_window_create(400.0, 300.0, 1.0, &mut window) });
    ok(uno_window_set_content(window, content));
    ok(frame(window, 0));
    window
}

fn frame(window: u64, now_ms: u64) -> i32 {
    let mut needs_frame = 0;
    // SAFETY: `needs_frame` is a valid out pointer.
    unsafe { uno_window_frame(window, now_ms * 1_000_000, &mut needs_frame) }
}

// ---- the app ----

type UnhandledSlot = extern "C" fn(*mut c_void, u64, *const u8, usize) -> bool;

/// Keeps the text, and uses the interface as an app does that shows it.
fn keep_report(app: u64, message: *const u8, len: usize) {
    // SAFETY: the interface gives `len` bytes for the time of the call.
    let text = unsafe { std::slice::from_raw_parts(message, len) };
    REPORTS.with_borrow_mut(|reports| reports.push(text.to_vec()));
    let mut ty = 0;
    // SAFETY: `ty` is a valid out pointer.
    note(unsafe { uno_object_type(app, &mut ty) });
    let mut border = 0;
    // SAFETY: `border` is a valid out pointer.
    note(unsafe { uno_create(TYPE_BORDER, &mut border) });
    note(uno_set_f64(border, PROP_FRAMEWORKELEMENT_WIDTH, 30.0));
    if get_f64(border, PROP_FRAMEWORKELEMENT_WIDTH) != 30.0 {
        note(1);
    }
    // SAFETY: the literal is valid for reads of its length.
    note(unsafe { uno_set_string(border, PROP_FRAMEWORKELEMENT_NAME, b"report".as_ptr(), 6) });
    note(uno_release(border));
}

extern "C" fn handled(_: *mut c_void, app: u64, message: *const u8, len: usize) -> bool {
    keep_report(app, message, len);
    true
}

extern "C" fn not_handled(_: *mut c_void, app: u64, message: *const u8, len: usize) -> bool {
    keep_report(app, message, len);
    false
}

/// What the app behind the interface has.
#[derive(Clone, Copy, Debug)]
enum App {
    /// An application class whose slot returns this.
    Slot(bool),
    /// An application class without the slot.
    NoSlot,
    /// No application at all.
    None,
}

/// Starts the app on a thread with the stack of a main thread and runs `test`. Afterwards no handle is
/// left.
fn with_app(app: App, test: fn(App)) {
    let thread = move || {
        ok(uno_init(None, None, null_mut()));
        let application = if let App::None = app {
            None
        } else {
            let ty = register_class(TYPE_APPLICATION, &format!("Host.Faults.{app:?}").replace(['(', ')'], ""));
            if let App::Slot(returns) = app {
                let slot: UnhandledSlot = if returns { handled } else { not_handled };
                // SAFETY: the interface casts it back to the signature of the slot before the call.
                let slot = unsafe { std::mem::transmute::<UnhandledSlot, unsafe extern "C" fn()>(slot) };
                set_slot(ty, UNO_SLOT_UNHANDLED_EXCEPTION, slot);
            }
            let application = create(ty);
            ok(uno_application_start(application));
            Some(application)
        };
        test(app);
        if let Some(application) = application {
            ok(uno_release(application));
        }
        assert_eq!(uno_live_handle_count(), 0, "{app:?}");
    };
    std::thread::Builder::new()
        .stack_size(MAIN_STACK)
        .spawn(thread)
        .expect("thread")
        .join()
        .expect("the test on the small stack");
}

/// With each app in turn.
fn with_each_app(test: fn(App)) {
    for app in [App::Slot(true), App::Slot(false), App::NoSlot, App::None] {
        with_app(app, test);
    }
}

/// The chain was stopped, every call inside it returned `UNO_OK`, and an app with the slot got one
/// text naming the event, property or layout that stopped.
#[track_caller]
fn assert_stopped(app: App, names: &[&str]) {
    println!("{app:?}, {names:?}: {} calls", CALLS.get());
    assert!(CALLS.get() > 10 && CALLS.get() <= 300, "{app:?}: {} calls", CALLS.get());
    assert_eq!(BAD.take(), [], "{app:?}");
    let reports = REPORTS.take();
    let reports: Vec<_> = reports.iter().map(|report| std::str::from_utf8(report).expect("valid UTF-8")).collect();
    assert_eq!(reports.len(), usize::from(matches!(app, App::Slot(_))), "{app:?}: {reports:?}");
    for report in reports {
        assert!(names.iter().any(|name| report.contains(name)), "{app:?}: {report}");
    }
}

/// Nothing was reported since the last look, and every call inside a callback returned `UNO_OK`.
#[track_caller]
fn assert_quiet() {
    assert!(REPORTS.take().is_empty());
    assert_eq!(BAD.take(), []);
}

extern "C" fn count(_: *mut c_void, _: u64, _: u32) {
    COUNTED.set(COUNTED.get() + 1);
}

// ---- events ----

extern "C" fn close(_: *mut c_void, bar: u64, _: u32) {
    if may_answer() {
        note(uno_set_bool(bar, PROP_APPBAR_ISOPEN, false));
    }
}

extern "C" fn open(_: *mut c_void, bar: u64, _: u32) {
    if may_answer() {
        note(uno_set_bool(bar, PROP_APPBAR_ISOPEN, true));
    }
}

#[test]
fn runaway_events_through_c() {
    with_each_app(|app| {
        let bar = create(TYPE_APPBAR);
        let window = open_window(bar);
        let tokens = [on_event(bar, EVENT_APPBAR_OPENED, close), on_event(bar, EVENT_APPBAR_CLOSED, open)];
        ok(uno_set_bool(bar, PROP_APPBAR_ISOPEN, true));
        assert_stopped(app, &["AppBar.Opened", "AppBar.Closed"]);

        for token in tokens {
            ok(uno_unsubscribe_event(bar, token));
        }
        ok(uno_set_bool(bar, PROP_APPBAR_ISOPEN, false));
        on_event(bar, EVENT_APPBAR_OPENED, count);
        on_event(bar, EVENT_APPBAR_CLOSED, count);
        ok(uno_set_bool(bar, PROP_APPBAR_ISOPEN, true));
        assert_eq!((COUNTED.get(), get_bool(bar, PROP_APPBAR_ISOPEN)), (1, true));
        ok(uno_set_bool(bar, PROP_APPBAR_ISOPEN, false));
        assert_eq!((COUNTED.get(), get_bool(bar, PROP_APPBAR_ISOPEN)), (2, false));
        ok(frame(window, 16));
        assert_quiet();
        ok(uno_window_destroy(window));
        ok(uno_release(bar));
    });
}

// ---- properties ----

extern "C" fn make_other_wider(other: *mut c_void, handle: u64, property: u32) {
    if may_answer() {
        note(uno_set_f64(other.addr() as u64, property, get_f64(handle, property) + 1.0));
    }
}

#[test]
fn runaway_property_callbacks_through_c() {
    with_each_app(|app| {
        let width = PROP_FRAMEWORKELEMENT_WIDTH;
        let (a, b) = (create(TYPE_BORDER), create(TYPE_BORDER));
        let (of_a, of_b) = (on_change(a, width, make_other_wider, b), on_change(b, width, make_other_wider, a));
        ok(uno_set_f64(a, width, 1.0));
        assert_stopped(app, &["Border.Width"]);
        assert_eq!((get_f64(a, width) - get_f64(b, width)).abs(), 1.0, "every write was done");

        ok(uno_unsubscribe(a, of_a));
        ok(uno_unsubscribe(b, of_b));
        on_change(a, width, count, 0);
        ok(uno_set_f64(a, width, 2.0));
        assert_eq!((COUNTED.get(), get_f64(a, width)), (1, 2.0));
        assert_quiet();
        ok(uno_release(a));
        ok(uno_release(b));
    });
}

// ---- the hook of a C class ----

/// `UNO_SLOT_ON_PROPERTY_CHANGED`: takes each change of IsEnabled back.
extern "C" fn take_back(_: *mut c_void, control: u64, property: u32) {
    if property == PROP_CONTROL_ISENABLED && may_answer() {
        note(uno_set_bool(control, property, !get_bool(control, property)));
    }
}

/// The built-in base class of the C class queues one IsEnabledChanged for each change in its own hook,
/// so the events count the calls of that hook.
#[test]
fn runaway_property_hook_of_a_c_class() {
    with_each_app(|app| {
        let ty = register_class(TYPE_CONTROL, "Host.Faults.TakesBack");
        // SAFETY: the interface casts it back to the signature of the slot before the call.
        let hook = unsafe { std::mem::transmute::<Callback, unsafe extern "C" fn()>(take_back) };
        set_slot(ty, UNO_SLOT_ON_PROPERTY_CHANGED, hook);
        let control = create(ty);
        let window = open_window(control);
        on_event(control, EVENT_CONTROL_ISENABLEDCHANGED, count);
        ok(uno_set_bool(control, PROP_CONTROL_ISENABLED, false));
        assert_stopped(app, &["TakesBack.IsEnabled"]);
        ok(frame(window, 16));
        // One change for each answer and the one from outside.
        assert_eq!(COUNTED.get(), CALLS.get() + 1, "the hook of Control ran for every change");

        // The hook answers no more.
        CALLS.set(MOST_CALLS);
        COUNTED.set(0);
        let enabled = get_bool(control, PROP_CONTROL_ISENABLED);
        ok(uno_set_bool(control, PROP_CONTROL_ISENABLED, !enabled));
        ok(frame(window, 32));
        assert_eq!((COUNTED.get(), get_bool(control, PROP_CONTROL_ISENABLED)), (1, !enabled));
        assert_quiet();
        ok(uno_window_destroy(window));
        ok(uno_release(control));
    });
}

// ---- the layout ----

/// One wider, then one narrower.
extern "C" fn other_width(_: *mut c_void, border: u64, _: u32) {
    if may_answer() {
        let width = if get_f64(border, PROP_FRAMEWORKELEMENT_WIDTH) == 50.0 { 51.0 } else { 50.0 };
        note(uno_set_f64(border, PROP_FRAMEWORKELEMENT_WIDTH, width));
    }
}

#[test]
fn runaway_size_changed_through_c() {
    with_each_app(|app| {
        let border = create(TYPE_BORDER);
        ok(uno_set_f64(border, PROP_FRAMEWORKELEMENT_WIDTH, 50.0));
        ok(uno_set_f64(border, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0));
        let window = open_window(border);
        let token = on_event(border, EVENT_FRAMEWORKELEMENT_SIZECHANGED, other_width);
        ok(uno_set_f64(border, PROP_FRAMEWORKELEMENT_WIDTH, 60.0));
        ok(frame(window, 16));
        assert_stopped(app, &["layout of a window"]);
        ok(frame(window, 32));
        assert_quiet();

        ok(uno_unsubscribe_event(border, token));
        ok(frame(window, 48));
        on_event(border, EVENT_FRAMEWORKELEMENT_SIZECHANGED, count);
        ok(uno_set_f64(border, PROP_FRAMEWORKELEMENT_WIDTH, 70.0));
        ok(frame(window, 64));
        assert_eq!(COUNTED.get(), 1);
        assert_quiet();
        ok(uno_window_destroy(window));
        ok(uno_release(border));
    });
}
