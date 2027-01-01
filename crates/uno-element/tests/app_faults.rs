//! Faults of an app that must not end or hang it (OBJM-10): handlers that undo each other are
//! stopped, the app gets one clear error, and its controls work again.
//!
//! WinUI has no limit here. Its AppBar overflows the stack; its ToolTip queues the events, so one
//! step runs in each dispatcher pass. The guard is `uno_props::handler_nesting`.
//!
//! Every test that forces a stop begins with `runaway_`, so that the rest of the suite can run
//! without one.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::null_mut;

use support::TestRoot;
use uno_base::Strong;
use uno_element::{Border, Grid, RoutedEventArgs, ToolTip, VisualTreeHelper};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_TOOLTIP_ISOPEN;
use uno_props::diagnostics::{DiagnosticKind, take_records};
use uno_props::{DependencyObject, UnhandledExceptionEventArgs, Value, handler_nesting};
use uno_styling::application::Application;
use uno_types::SizeF;

/// The stack of a main thread on Windows. A test thread has 2 MiB.
const MAIN_STACK: usize = 1024 * 1024;

thread_local! {
    static CALLS: Cell<u32> = const { Cell::new(0) };
    static OPENED: Cell<u32> = const { Cell::new(0) };
    static CLOSED: Cell<u32> = const { Cell::new(0) };
    static REPORTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Runs `test` on a fresh thread: no handler ran on it, and its stack is that of a main thread.
fn on_main_stack(test: fn()) {
    std::thread::Builder::new()
        .stack_size(MAIN_STACK)
        .spawn(test)
        .expect("thread")
        .join()
        .expect("the test on the small stack");
}

fn window() -> TestRoot {
    TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0)
}

/// The context of [`open`] and [`close`]: the `IsOpen` property of the control.
fn is_open_of(property: u32) -> *mut c_void {
    std::ptr::without_provenance_mut(property as usize)
}

fn write_is_open(ctx: *mut c_void, sender: &DependencyObject, open: bool) {
    CALLS.set(CALLS.get() + 1);
    let property = PropertyIndex(u32::try_from(ctx.addr()).expect("property id"));
    sender.set_value(property, Value::Bool(open)).expect("IsOpen");
}

extern "C" fn open(ctx: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    write_is_open(ctx, sender, true);
}

extern "C" fn close(ctx: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    write_is_open(ctx, sender, false);
}

extern "C" fn count_opened(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    OPENED.set(OPENED.get() + 1);
}

extern "C" fn count_closed(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    CLOSED.set(CLOSED.get() + 1);
}

extern "C" fn keep_report(_: *mut c_void, args: &mut UnhandledExceptionEventArgs) {
    REPORTS.with_borrow_mut(|reports| reports.push(args.message.clone()));
}

fn take_reports() -> Vec<String> {
    REPORTS.take()
}

/// One report, which names `what`.
#[track_caller]
fn assert_one_report(what: &str) {
    let reports = take_reports();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].contains(what), "{reports:?}");
}

fn open_popups(root: &TestRoot) -> usize {
    VisualTreeHelper::get_open_popups(&root.content_root()).len()
}

/// A tooltip that closes itself when it opened and opens itself when it closed.
fn endless_tool_tip() -> Strong<DependencyObject> {
    let tooltip = ToolTip::create();
    let ctx = is_open_of(PROP_TOOLTIP_ISOPEN);
    ToolTip::add_opened_handler(&tooltip, close, ctx, None);
    ToolTip::add_closed_handler(&tooltip, open, ctx, None);
    tooltip
}

#[test]
fn runaway_tool_tip_is_stopped_and_works_again() {
    on_main_stack(|| {
        let root = window();
        root.set_content(&Grid::create());
        root.layout().expect("layout");
        Application::add_unhandled_exception(keep_report, null_mut());

        // Without a template there is no `Closed` state to wait for, so both events come in the call.
        let tooltip = ToolTip::create();
        let ctx = is_open_of(PROP_TOOLTIP_ISOPEN);
        let tokens = [
            ToolTip::add_opened_handler(&tooltip, close, ctx, None),
            ToolTip::add_closed_handler(&tooltip, open, ctx, None),
        ];
        ToolTip::set_is_open(&tooltip, true).expect("the write itself is not refused");

        println!("ToolTip: {} calls, deepest {:?}", CALLS.get(), handler_nesting::deepest());
        assert!(CALLS.get() <= 300, "{} calls", CALLS.get());
        assert_eq!(handler_nesting::stops(), 1);
        assert_one_report("ToolTip.");

        for token in tokens {
            assert!(ToolTip::remove_handler(&tooltip, token));
        }
        ToolTip::set_is_open(&tooltip, false).expect("close");
        ToolTip::add_opened_handler(&tooltip, count_opened, null_mut(), None);
        ToolTip::add_closed_handler(&tooltip, count_closed, null_mut(), None);
        ToolTip::set_is_open(&tooltip, true).expect("open");
        assert_eq!((OPENED.get(), CLOSED.get(), open_popups(&root)), (1, 0, 1));
        ToolTip::set_is_open(&tooltip, false).expect("close");
        assert_eq!((OPENED.get(), CLOSED.get(), open_popups(&root)), (1, 1, 0));
        assert!(take_reports().is_empty());
    });
}

#[test]
fn runaway_without_an_application_ends_too() {
    on_main_stack(|| {
        let root = window();
        root.set_content(&Border::create());
        root.layout().expect("layout");
        let tooltip = endless_tool_tip();
        ToolTip::set_is_open(&tooltip, true).expect("the write itself is not refused");

        assert!(Application::existing().is_none());
        let records = take_records();
        assert_eq!(records.len(), 1, "{records:?}");
        assert_eq!(records[0].kind, DiagnosticKind::HandlersStopped);
        assert!(records[0].key_or_path.starts_with("ToolTip."), "{records:?}");
        assert!(records[0].upgrade_target().is_some_and(|target| target.ptr_eq(&tooltip)));
    });
}
