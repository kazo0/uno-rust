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
use std::hint::black_box;
use std::ptr::null_mut;

use support::TestRoot;
use uno_base::Strong;
use uno_binding::{Binding, BindingMode, set_binding};
use uno_element::commands::AppBar;
use uno_element::{
    Border, ContentControl, EventIndex, FrameworkElement, Grid, RoutedEventArgs, TextBlock, ToolTip,
    UIElement, VisualTreeHelper,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_APPBAR_CLOSED, EVENT_APPBAR_OPENED, PROP_APPBAR_ISOPEN, PROP_FRAMEWORKELEMENT_DATACONTEXT,
    PROP_FRAMEWORKELEMENT_TAG, PROP_FRAMEWORKELEMENT_WIDTH, PROP_TEXTBLOCK_TEXT, PROP_TOOLTIP_ISOPEN,
};
use uno_props::diagnostics::{DiagnosticKind, take_records};
use uno_props::{DependencyObject, PropertyChange, UnhandledExceptionEventArgs, Value, handler_nesting};
use uno_styling::application::Application;
use uno_types::SizeF;

/// The stack of a main thread on Windows. A test thread has 2 MiB.
const MAIN_STACK: usize = 1024 * 1024;

thread_local! {
    static CALLS: Cell<u32> = const { Cell::new(0) };
    static OPENED: Cell<u32> = const { Cell::new(0) };
    static CLOSED: Cell<u32> = const { Cell::new(0) };
    static REPORTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The tooltip for a handler that opens it.
    static KEPT_TOOL_TIP: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    /// The lowest address of the stack that a handler of this file saw.
    static LOWEST: Cell<usize> = const { Cell::new(usize::MAX) };
}

/// The address of a local of a call from here.
#[inline(never)]
fn stack_address() -> usize {
    let local = 0_u8;
    std::ptr::from_ref(black_box(&local)).addr()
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
    LOWEST.set(LOWEST.get().min(stack_address()));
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

// ---- property changes and bindings ----

const WIDTH: PropertyIndex = PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH);

fn width(element: &DependencyObject) -> f64 {
    match element.get_value(WIDTH) {
        Value::F64(width) => width,
        other => panic!("{other:?}"),
    }
}

fn set_width(element: &DependencyObject, width: f64) {
    element.set_value(WIDTH, Value::F64(width)).expect("Width");
}

/// A binding of `mode` to `path` of `source`.
fn bind(
    target: &Strong<DependencyObject>,
    property: PropertyIndex,
    source: &Strong<DependencyObject>,
    path: &str,
    mode: BindingMode,
) {
    let binding = Binding::with_path(path);
    Binding::set_source(&binding, Value::Object(source.clone())).expect("Source");
    Binding::set_mode(&binding, mode).expect("Mode");
    set_binding(target, property, &binding);
}

/// Makes the element that is the context one wider than the sender.
extern "C" fn make_other_wider(
    ctx: *mut c_void,
    sender: *const DependencyObject,
    _: *const PropertyChange,
) {
    CALLS.set(CALLS.get() + 1);
    // SAFETY: the sender lives during the call, and the test keeps the other element in a local.
    let (sender, other) = unsafe { (&*sender, &*ctx.cast::<DependencyObject>().cast_const()) };
    set_width(other, width(sender) + 1.0);
}

fn other_is(element: &Strong<DependencyObject>) -> *mut c_void {
    std::ptr::from_ref(&**element).cast_mut().cast()
}

/// Two elements whose observers make each other wider, and one bound to the width of the first.
/// The binding is before or behind the observer.
fn chain_beside_a_binding(binding_first: bool) {
    Application::add_unhandled_exception(keep_report, null_mut());
    let (a, b, bound) = (Border::create(), Border::create(), Border::create());
    set_width(&a, 1.0);
    if binding_first {
        bind(&bound, WIDTH, &a, "Width", BindingMode::OneWay);
    }
    a.register_property_changed_callback(WIDTH, make_other_wider, other_is(&b));
    b.register_property_changed_callback(WIDTH, make_other_wider, other_is(&a));
    if !binding_first {
        bind(&bound, WIDTH, &a, "Width", BindingMode::OneWay);
    }
    set_width(&a, 2.0);
    assert_eq!(handler_nesting::stops(), 1);
    assert_one_report("Border.Width");
    assert!(width(&a) > 50.0, "{}", width(&a));
    assert_eq!(width(&bound), width(&a), "the binding heard of the last change");
}

#[test]
fn runaway_beside_a_binding() {
    std::thread::spawn(|| chain_beside_a_binding(true)).join().expect("the binding first");
    std::thread::spawn(|| chain_beside_a_binding(false)).join().expect("the binding last");
}

extern "C" fn report_that_loops(_: *mut c_void, args: &mut UnhandledExceptionEventArgs) {
    REPORTS.with_borrow_mut(|reports| reports.push(args.message.clone()));
    // The same tooltip: opening another one would close this one first, and that is a chain too.
    let tooltip = KEPT_TOOL_TIP.with_borrow(Clone::clone).expect("tooltip");
    ToolTip::set_is_open(&tooltip, !ToolTip::is_open(&tooltip)).expect("IsOpen");
}

#[test]
fn runaway_report_handler_loops() {
    on_main_stack(|| {
        let root = window();
        root.set_content(&Grid::create());
        root.layout().expect("layout");
        Application::add_unhandled_exception(report_that_loops, null_mut());
        let tooltip = endless_tool_tip();
        KEPT_TOOL_TIP.set(Some(tooltip.clone()));
        ToolTip::set_is_open(&tooltip, true).expect("IsOpen");
        assert_eq!(handler_nesting::stops(), 2, "the stop inside the report is recorded");
        assert_one_report("ToolTip.");
    });
}

// ---- where the chain begins ----

/// The handlers used the stack up to the limit and no more, counted from `top`.
#[track_caller]
fn assert_within_the_limit(top: usize) {
    let used = top - LOWEST.get();
    println!("{} calls, {used} bytes, deepest {:?}", CALLS.get(), handler_nesting::deepest());
    assert!(CALLS.get() > 0);
    // One step further than the limit is the call that was let through last.
    assert!(used < handler_nesting::MAX_HANDLER_STACK_BYTES + 32 * 1024, "{used} bytes");
}

extern "C" fn open_deep_tool_tip(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    println!("Loading: {} bytes of the stack in use", handler_nesting::stack_used());
    let tooltip = KEPT_TOOL_TIP.with_borrow(Clone::clone).expect("tooltip");
    ToolTip::set_is_open(&tooltip, true).expect("IsOpen");
}

/// Calls `then` under `calls` calls that hold 4 KiB each.
#[inline(never)]
fn under_calls(calls: usize, then: &dyn Fn()) {
    let buffer = [0_u8; 4096];
    black_box(&buffer);
    match calls {
        0 => then(),
        _ => under_calls(calls - 1, then),
    }
    black_box(&buffer);
}

#[test]
fn runaway_started_in_a_deep_measure() {
    on_main_stack(|| {
        let top = stack_address();
        let root = window();
        Application::add_unhandled_exception(keep_report, null_mut());
        KEPT_TOOL_TIP.set(Some(endless_tool_tip()));
        let innermost = Border::create();
        UIElement::add_handler(
            &innermost,
            FrameworkElement::LOADING,
            open_deep_tool_tip,
            null_mut(),
            None,
            false,
        );
        let outermost = (1..100).fold(innermost, |child, _| {
            let border = Border::create();
            Border::set_child(&border, Some(&child)).expect("Child");
            border
        });
        root.set_content(&outermost);
        root.layout().expect("the layout comes back");
        assert_within_the_limit(top);
        assert_eq!(handler_nesting::stops(), 1);
        assert_one_report("ToolTip.");
    });
    on_main_stack(|| {
        let top = stack_address();
        let root = window();
        root.set_content(&Grid::create());
        root.layout().expect("layout");
        Application::add_unhandled_exception(keep_report, null_mut());
        let tooltip = endless_tool_tip();
        under_calls(100, &|| ToolTip::set_is_open(&tooltip, true).expect("IsOpen"));
        assert_within_the_limit(top);
        assert_eq!(handler_nesting::stops(), 1);
        assert_one_report("ToolTip.");
    });
}

// ---- AppBar ----

#[test]
fn runaway_app_bar_is_stopped_and_works_again() {
    on_main_stack(|| {
        let root = window();
        let (panel, bar, text) = (Grid::create(), AppBar::create(), TextBlock::create());
        support::append_child(&panel, &bar);
        support::append_child(&panel, &text);
        root.set_content(&panel);
        root.layout().expect("layout");
        bind(&text, PropertyIndex(PROP_TEXTBLOCK_TEXT), &bar, "Tag", BindingMode::OneWay);
        Application::add_unhandled_exception(keep_report, null_mut());

        // Without a template there is no group `DisplayModeStates`, so both events come in the call.
        let add = |event, handler, ctx| UIElement::add_handler(&bar, EventIndex(event), handler, ctx, None, false);
        let ctx = is_open_of(PROP_APPBAR_ISOPEN);
        let tokens = [add(EVENT_APPBAR_OPENED, close, ctx), add(EVENT_APPBAR_CLOSED, open, ctx)];
        AppBar::set_is_open(&bar, true).expect("the write itself is not refused");

        println!("AppBar: {} calls, deepest {:?}", CALLS.get(), handler_nesting::deepest());
        assert!(CALLS.get() <= 300, "{} calls", CALLS.get());
        assert_eq!(handler_nesting::stops(), 1);
        assert_one_report("AppBar.");

        for token in tokens {
            assert!(UIElement::remove_handler(&bar, token));
        }
        AppBar::set_is_open(&bar, false).expect("close");
        add(EVENT_APPBAR_OPENED, count_opened, null_mut());
        add(EVENT_APPBAR_CLOSED, count_closed, null_mut());
        AppBar::set_is_open(&bar, true).expect("open");
        assert_eq!((OPENED.get(), CLOSED.get(), open_popups(&root)), (1, 0, 0));
        AppBar::set_is_open(&bar, false).expect("close");
        assert_eq!((OPENED.get(), CLOSED.get(), open_popups(&root)), (1, 1, 0));

        bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), Value::Str("after".into())).expect("Tag");
        assert_eq!(TextBlock::text(&text), Value::Str("after".into()));
        assert!(take_reports().is_empty());
    });
}

// ---- an honest app ----

#[test]
fn a_chain_of_a_hundred_bindings_is_no_fault() {
    let elements: Vec<_> = (0..=100).map(|_| Border::create()).collect();
    set_width(&elements[0], 1.0);
    for pair in elements.windows(2) {
        bind(&pair[1], WIDTH, &pair[0], "Width", BindingMode::OneWay);
    }
    set_width(&elements[0], 7.0);
    println!("100 bindings: deepest {:?}", handler_nesting::deepest());
    assert!(elements.iter().all(|element| width(element) == 7.0));
    assert_eq!(handler_nesting::stops(), 0);
}

#[test]
fn forty_nested_controls_with_a_data_context_are_no_fault() {
    let root = window();
    let data_context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    let controls: Vec<_> = (0..40).map(|_| ContentControl::create()).collect();
    for control in &controls {
        set_binding(control, PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), &Binding::with_path(""));
    }
    for pair in controls.windows(2) {
        ContentControl::set_content(&pair[0], Value::Object(pair[1].clone())).expect("Content");
    }
    root.set_content(&controls[0]);
    for text in ["first", "second"] {
        controls[0].set_value(data_context, Value::Str(text.into())).expect("DataContext");
        root.layout().expect("layout");
        root.pump();
        for control in &controls {
            assert_eq!(control.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)), Value::Str(text.into()));
        }
    }
    println!("40 controls: deepest {:?}", handler_nesting::deepest());
    assert_eq!(handler_nesting::stops(), 0);
}

// ---- a binding that is part of the chain ----

/// A binding from `a` to `b`, and an observer of the app on `b` that makes `a` wider.
fn chain_with_a_binding(mode: BindingMode) {
    extern "C" fn observe(ctx: *mut c_void, sender: *const DependencyObject, change: *const PropertyChange) {
        if CALLS.get() == 10_000 {
            // SAFETY: as in `make_other_wider`.
            let (b, a) = unsafe { (&*sender, &*ctx.cast::<DependencyObject>().cast_const()) };
            panic!(
                "10,000 calls: this does not end; source {}, target {}, level {}, stops {}",
                width(a), width(b), handler_nesting::deepest().0, handler_nesting::stops()
            );
        }
        make_other_wider(ctx, sender, change);
    }
    Application::add_unhandled_exception(keep_report, null_mut());
    let (a, b) = (Border::create(), Border::create());
    set_width(&a, 1.0);
    bind(&b, WIDTH, &a, "Width", mode);
    b.register_property_changed_callback(WIDTH, observe, other_is(&a));
    set_width(&a, 2.0);
    assert_eq!(width(&b), width(&a), "target and source");
    assert_one_report("Border.Width");
}

#[test]
fn runaway_with_a_binding_in_the_chain() {
    chain_with_a_binding(BindingMode::OneWay);
}

#[test]
fn runaway_with_a_two_way_binding_in_the_chain() {
    chain_with_a_binding(BindingMode::TwoWay);
}
