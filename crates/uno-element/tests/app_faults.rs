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
use uno_element::commands::{AppBar, CommandBar};
use uno_element::range::Slider;
use uno_element::scrolling::{ScrollBar, ScrollViewer, ScrollViewerViewChangingEventArgs};
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, EventIndex, Flyout, FlyoutBase, FrameworkElement, Grid,
    HandlerToken, Popup, RoutedEventArgs, RoutedEventHandlerFn, ScrollContentPresenter, TemplateContext,
    TemplateFactory, TextBlock, ToolTip, UIElement, VisualState, VisualStateGroup, VisualStateManager,
    VisualTreeHelper, prepare_frame, window_input,
};
use uno_host::input_event::{InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_RANGE};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_APPBAR_CLOSED, EVENT_APPBAR_OPENED, EVENT_FLYOUTBASE_CLOSED, EVENT_FLYOUTBASE_CLOSING,
    EVENT_FLYOUTBASE_OPENED, EVENT_FLYOUTBASE_OPENING, EVENT_RANGEBASE_VALUECHANGED, EVENT_SCROLLVIEWER_VIEWCHANGED,
    EVENT_SCROLLVIEWER_VIEWCHANGING, EVENT_SPLITVIEW_PANECLOSED, EVENT_SPLITVIEW_PANEOPENED, EVENT_UIELEMENT_TAPPED,
    PROP_APPBAR_ISOPEN, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_FRAMEWORKELEMENT_TAG,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_RANGEBASE_MAXIMUM, PROP_RANGEBASE_VALUE, PROP_SCROLLVIEWER_VERTICALOFFSET,
    PROP_SPLITVIEW_ISPANEOPEN, PROP_TEXTBLOCK_TEXT, PROP_TOOLTIP_ISOPEN, TYPE_SPLITVIEW,
};
use uno_props::diagnostics::{DiagnosticKind, take_records};
use uno_props::events::raise_direct_event;
use uno_props::{
    DependencyObject, PropertyChange, SolidColorBrush, UnhandledExceptionEventArgs, Value, handler_nesting,
};
use uno_styling::application::Application;
use uno_types::SizeF;

/// The stack of a main thread on Windows. A test thread has 2 MiB.
const MAIN_STACK: usize = 1024 * 1024;

const TAPPED: EventIndex = EventIndex(EVENT_UIELEMENT_TAPPED);

thread_local! {
    static CALLS: Cell<u32> = const { Cell::new(0) };
    static OPENED: Cell<u32> = const { Cell::new(0) };
    static CLOSED: Cell<u32> = const { Cell::new(0) };
    /// What the last event said that [`note_opened`] or [`note_closed`] heard.
    static SAID_OPEN: Cell<Option<bool>> = const { Cell::new(None) };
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

extern "C" fn note_opened(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    SAID_OPEN.set(Some(true));
}

extern "C" fn note_closed(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    SAID_OPEN.set(Some(false));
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

/// Bindings are listeners of the port, which only the hard limit stops. The chain stays below it, and
/// the main thread has room for the hard limit and 128 KiB more above the chain.
#[test]
fn a_chain_of_a_hundred_bindings_fits_in_the_main_stack() {
    on_main_stack(|| {
        a_chain_of_a_hundred_bindings_is_no_fault();
        let (_, bytes) = handler_nesting::deepest();
        assert!(bytes < handler_nesting::MAX_HANDLER_STACK_BYTES + handler_nesting::HARD_BYTES, "{bytes}");
        assert!(bytes + handler_nesting::HARD_BYTES + 128 * 1024 <= MAIN_STACK, "{bytes}");
    });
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

// ---- controls that listen to their own state group ----

fn template_root(cx: &mut TemplateContext, states: &[&str]) -> Strong<DependencyObject> {
    let (root, group) = (Grid::create(), VisualStateGroup::create_named("DisplayModeStates"));
    for state in states {
        VisualStateGroup::add_state(&group, &VisualState::create_named(state)).expect("state");
    }
    // The control finds the group by its name, as with a template from XAML.
    cx.register_name("DisplayModeStates", &group).expect("name");
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

fn app_bar_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    template_root(cx, &["CompactClosed", "CompactOpenUp", "CompactOpenDown"])
}

fn split_view_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    template_root(cx, &["Closed", "OpenOverlayLeft"])
}

/// Calls `then` under `calls` calls that hold 1 KiB each.
#[inline(never)]
fn a_little_deeper(calls: usize, then: fn()) {
    let buffer = [0_u8; 1024];
    black_box(&buffer);
    match calls {
        0 => then(),
        _ => a_little_deeper(calls - 1, then),
    }
    black_box(&buffer);
}

/// Runs `test` on main stacks that are in use by 0 to 15 KiB more, which is more than one round of a
/// chain. So the limit is reached once in each handler of the round, also in the one of the control.
fn wherever_the_limit_is_reached(test: fn()) {
    for calls in 0..16 {
        println!("{calls} KiB deeper");
        std::thread::Builder::new()
            .stack_size(MAIN_STACK)
            .spawn(move || {
                handler_nesting::note_stack_top();
                a_little_deeper(calls, test);
            })
            .expect("thread")
            .join()
            .expect("the test on the small stack");
    }
}

/// A control whose events come from its own listener on the group `DisplayModeStates`. Two handlers
/// undo each other; without them the control opens and closes again, with one event each.
fn chain_through_the_state_group(
    control: &Strong<DependencyObject>,
    recipe: fn(&mut TemplateContext) -> Strong<DependencyObject>,
    is_open: u32,
    [opened, closed]: [u32; 2],
    name: &str,
) {
    let template = ControlTemplate::create_for_target(control.type_index(), TemplateFactory::new(recipe));
    Control::set_template(control, Some(&template)).expect("Template");
    let root = window();
    root.set_content(control);
    root.layout().expect("layout");
    Application::add_unhandled_exception(keep_report, null_mut());

    let add = |event, handler, ctx| UIElement::add_handler(control, EventIndex(event), handler, ctx, None, false);
    let set_open = |open| control.set_value(PropertyIndex(is_open), Value::Bool(open)).expect("IsOpen");
    // Not part of the chain, and before it, so it hears the events in the order of the changes.
    let others = [add(opened, note_opened, null_mut()), add(closed, note_closed, null_mut())];
    let ctx = is_open_of(is_open);
    let tokens = [add(opened, close, ctx), add(closed, open, ctx)];
    set_open(true);

    println!("{name} with its states: {} calls, deepest {:?}", CALLS.get(), handler_nesting::deepest());
    assert!(CALLS.get() > 10 && CALLS.get() <= 300, "{} calls", CALLS.get());
    assert_eq!(handler_nesting::stops(), 1);
    // The chain runs through the group too, so the handler that is left out may be one of its event.
    assert_one_report("The handlers of");

    assert_eq!(
        SAID_OPEN.get().map(Value::Bool),
        Some(control.get_value(PropertyIndex(is_open))),
        "{name}: the last event says what IsOpen says"
    );

    for token in tokens.into_iter().chain(others) {
        assert!(UIElement::remove_handler(control, token));
    }
    set_open(false);
    add(opened, count_opened, null_mut());
    add(closed, count_closed, null_mut());
    set_open(true);
    assert_eq!((OPENED.get(), CLOSED.get()), (1, 0), "{name} opens again");
    set_open(false);
    assert_eq!((OPENED.get(), CLOSED.get()), (1, 1), "{name} closes again");
    assert!(take_reports().is_empty());
}

#[test]
fn runaway_app_bar_with_its_states() {
    wherever_the_limit_is_reached(|| {
        let events = [EVENT_APPBAR_OPENED, EVENT_APPBAR_CLOSED];
        chain_through_the_state_group(&AppBar::create(), app_bar_template, PROP_APPBAR_ISOPEN, events, "AppBar");
    });
}

#[test]
fn runaway_split_view_with_its_states() {
    wherever_the_limit_is_reached(|| {
        let split_view = uno_element::activate_type(TypeIndex(TYPE_SPLITVIEW)).expect("SplitView");
        let events = [EVENT_SPLITVIEW_PANEOPENED, EVENT_SPLITVIEW_PANECLOSED];
        chain_through_the_state_group(
            &split_view, split_view_template, PROP_SPLITVIEW_ISPANEOPEN, events, "SplitView",
        );
    });
}

#[test]
fn a_handler_of_the_app_is_refused_and_one_of_the_port_is_not() {
    let element = Border::create();
    UIElement::add_handler(&element, TAPPED, count_opened, null_mut(), None, false);
    UIElement::add_framework_handler(&element, TAPPED, count_closed, null_mut(), None, false);
    let raise = || {
        raise_direct_event(&element, TAPPED, &mut RoutedEventArgs::new());
        (OPENED.get(), CLOSED.get())
    };
    assert_eq!(raise(), (1, 1));
    let quiet = handler_nesting::without_app_listeners();
    assert_eq!(raise(), (1, 2));
    drop(quiet);
    assert_eq!(raise(), (2, 3));
}

// ---- the theme ----

const LIGHT: i64 = 1;
const DARK: i64 = 2;

fn other_theme(element: &DependencyObject) -> i64 {
    LIGHT + DARK - FrameworkElement::actual_theme(element)
}

fn set_requested_theme(element: &DependencyObject, theme: i64) {
    support::set_enum(element, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, theme);
}

extern "C" fn request_other_theme(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    CALLS.set(CALLS.get() + 1);
    set_requested_theme(sender, other_theme(sender));
}

/// `ApplicationTheme` is one less than `ElementTheme`.
extern "C" fn request_other_theme_for_the_app(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    CALLS.set(CALLS.get() + 1);
    Application::set_requested_theme(other_theme(sender) - 1).expect("RequestedTheme");
}

/// A live element with a child; `handler` hears of the theme of the element.
fn themed(handler: RoutedEventHandlerFn) -> (TestRoot, [Strong<DependencyObject>; 2], HandlerToken) {
    let root = window();
    let (element, child) = (Border::create(), Border::create());
    Border::set_child(&element, Some(&child)).expect("Child");
    root.set_content(&element);
    root.layout().expect("layout");
    Application::add_unhandled_exception(keep_report, null_mut());
    let changed = FrameworkElement::ACTUAL_THEME_CHANGED;
    let token = UIElement::add_handler(&element, changed, handler, null_mut(), None, false);
    (root, [element, child], token)
}

fn themes(elements: &[Strong<DependencyObject>]) -> Vec<i64> {
    elements.iter().map(|element| FrameworkElement::actual_theme(element)).collect()
}

/// After the stop: `themes` are those of `requested`, and one more change comes once.
fn assert_theme_works_again(
    elements: &[Strong<DependencyObject>; 2],
    token: HandlerToken,
    requested: fn(&DependencyObject) -> i64,
    request: fn(&DependencyObject, i64),
) {
    let element = &elements[0];
    println!("theme: {} calls, deepest {:?}", CALLS.get(), handler_nesting::deepest());
    assert_eq!(themes(elements), [requested(element); 2], "the theme that is asked for");
    assert!(CALLS.get() > 10 && CALLS.get() <= 300, "{} calls", CALLS.get());
    assert_eq!(handler_nesting::stops(), 1);
    assert_one_report("The handlers of");

    assert!(UIElement::remove_handler(element, token));
    for element in elements {
        let changed = FrameworkElement::ACTUAL_THEME_CHANGED;
        UIElement::add_handler(element, changed, count_opened, null_mut(), None, false);
    }
    let theme = other_theme(element);
    request(element, theme);
    assert_eq!(themes(elements), [theme; 2]);
    assert_eq!(OPENED.get(), 2, "one event for each element");
    assert!(take_reports().is_empty());
}

#[test]
fn runaway_actual_theme_changed() {
    on_main_stack(|| {
        let (_root, elements, token) = themed(request_other_theme);
        set_requested_theme(&elements[0], other_theme(&elements[0]));
        let requested = |element: &DependencyObject| {
            match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME)) {
                Value::Enum(theme) => theme,
                other => panic!("{other:?}"),
            }
        };
        assert_theme_works_again(&elements, token, requested, set_requested_theme);
    });
}

#[test]
fn runaway_theme_of_the_application() {
    wherever_the_limit_is_reached(|| {
        // The first use of `Application::requested_theme` makes the application.
        assert_eq!(Application::requested_theme(), 0);
        let (_root, elements, token) = themed(request_other_theme_for_the_app);
        Application::set_requested_theme(other_theme(&elements[0]) - 1).expect("RequestedTheme");
        assert_theme_works_again(
            &elements,
            token,
            |_| Application::requested_theme() + 1,
            |_, theme| Application::set_requested_theme(theme - 1).expect("RequestedTheme"),
        );
    });
}

/// Without a chain: a handler may set the theme of its own element once more.
#[test]
fn a_handler_sets_the_theme_back() {
    extern "C" fn set_back(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        CALLS.set(CALLS.get() + 1);
        set_requested_theme(sender, LIGHT);
    }
    let (_root, elements, _) = themed(set_back);
    set_requested_theme(&elements[0], DARK);
    assert_eq!(themes(&elements), [LIGHT; 2]);
    assert_eq!(CALLS.get(), 2);
    assert_eq!(handler_nesting::stops(), 0);
}

/// The open popups hear of the theme of the application before the page does.
#[test]
fn a_handler_in_a_popup_sets_the_theme_of_the_application_back() {
    extern "C" fn set_back(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        CALLS.set(CALLS.get() + 1);
        Application::set_requested_theme(LIGHT - 1).expect("RequestedTheme");
    }
    assert_eq!(Application::requested_theme(), LIGHT - 1);
    let (_root, [element, child], token) = themed(set_back);
    assert!(UIElement::remove_handler(&element, token));
    let (popup, content) = (Popup::create(), Border::create());
    Popup::set_child(&popup, Some(&content)).expect("Child");
    Popup::set_is_open(&popup, true).expect("IsOpen");
    UIElement::add_handler(&content, FrameworkElement::ACTUAL_THEME_CHANGED, set_back, null_mut(), None, false);

    Application::set_requested_theme(DARK - 1).expect("RequestedTheme");
    assert_eq!(Application::requested_theme(), LIGHT - 1);
    assert_eq!(themes(&[popup, content, element, child]), [LIGHT; 4]);
    assert_eq!(CALLS.get(), 2);
}

// ---- the other pairs: a flyout, two sliders, a ScrollViewer ----

/// A handler that is called more often changes nothing more, so that a fault of the port is a red test.
/// The limit of the port comes first.
const MOST_CALLS: u32 = 300;

thread_local! {
    /// The events that [`log_event`] heard.
    static EVENTS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

/// Counts a call; `false` means: change nothing more.
fn may_answer() -> bool {
    CALLS.set(CALLS.get() + 1);
    CALLS.get() <= MOST_CALLS
}

extern "C" fn log_event(event: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    EVENTS.with_borrow_mut(|events| events.push(u32::try_from(event.addr()).expect("event id")));
}

fn add(object: &Strong<DependencyObject>, event: u32, handler: RoutedEventHandlerFn, ctx: *mut c_void) -> HandlerToken {
    UIElement::add_handler(object, EventIndex(event), handler, ctx, None, false)
}

/// `handlers` start each other without an end once `start` ran: one stop and one report that names
/// `what`. Without them `round` gives the events `events`, each one once and in this order.
#[track_caller]
fn stopped_and_works_again(
    what: &str,
    handlers: &[(&Strong<DependencyObject>, u32, RoutedEventHandlerFn, *mut c_void)],
    start: impl Fn(),
    after: impl Fn(),
    (sender, events): (&Strong<DependencyObject>, &[u32]),
    round: impl Fn(),
) {
    Application::add_unhandled_exception(keep_report, null_mut());
    let tokens: Vec<_> =
        handlers.iter().map(|(object, event, handler, ctx)| (object, add(object, *event, *handler, *ctx))).collect();
    start();
    println!("{what}: {} calls, deepest {:?}", CALLS.get(), handler_nesting::deepest());
    assert!(CALLS.get() > 10 && CALLS.get() < MOST_CALLS, "{what}: {} calls", CALLS.get());
    assert_eq!(handler_nesting::stops(), 1, "{what}");
    assert_one_report(what);

    for (object, token) in tokens {
        assert!(UIElement::remove_handler(object, token));
    }
    after();
    for event in events {
        add(sender, *event, log_event, std::ptr::without_provenance_mut(*event as usize));
    }
    round();
    assert_eq!(EVENTS.take(), events, "{what}: a normal round");
    assert!(take_reports().is_empty());
}

fn strong(sender: &DependencyObject) -> Strong<DependencyObject> {
    uno_base::Weak::from_ref(sender).upgrade().expect("a live sender")
}

/// Without the Fluent template there is no transition to wait for. Both events run in the
/// property write. The animated case is in uno-theme-fluent/tests/app_faults.rs.
#[test]
fn runaway_command_bar_without_a_template() {
    extern "C" fn toggle(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        if may_answer() {
            AppBar::set_is_open(sender, !AppBar::is_open(sender)).expect("IsOpen");
        }
    }
    on_main_stack(|| {
        let root = window();
        let bar = CommandBar::create();
        root.set_content(&bar);
        root.layout().expect("layout");
        let set = |open| AppBar::set_is_open(&bar, open).expect("IsOpen");
        stopped_and_works_again(
            "CommandBar.",
            &[(&bar, EVENT_APPBAR_OPENED, toggle, null_mut()), (&bar, EVENT_APPBAR_CLOSED, toggle, null_mut())],
            || set(true),
            || set(false),
            (&bar, &[EVENT_APPBAR_OPENED, EVENT_APPBAR_CLOSED]),
            || {
                set(true);
                set(false);
                assert!(!AppBar::is_open(&bar));
                assert_eq!(open_popups(&root), 0);
            },
        );
    });
}

/// `Opening` comes in the call, before the flyout counts as open, so a second `ShowAt` opens it from
/// the beginning.
#[test]
fn runaway_flyout_opening() {
    extern "C" fn show_again(target: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        if may_answer() {
            // SAFETY: the test keeps the target in a local.
            let target = strong(unsafe { &*target.cast::<DependencyObject>().cast_const() });
            FlyoutBase::show_at(&strong(sender), &target).expect("ShowAt");
        }
    }
    on_main_stack(|| {
        let root = window();
        let (page, target, flyout) = (Grid::create(), Border::create(), Flyout::create());
        support::append_child(&page, &target);
        root.set_content(&page);
        root.layout().expect("layout");
        let settle = || {
            root.layout().expect("layout");
            root.pump();
        };
        let hide = || {
            FlyoutBase::hide(&flyout);
            settle();
            assert_eq!((FlyoutBase::is_open(&flyout), open_popups(&root)), (false, 0), "no popup is left over");
        };
        stopped_and_works_again(
            "Flyout.Opening",
            &[(&flyout, EVENT_FLYOUTBASE_OPENING, show_again, other_is(&target))],
            || FlyoutBase::show_at(&flyout, &target).expect("ShowAt"),
            || {
                assert_eq!((FlyoutBase::is_open(&flyout), open_popups(&root)), (true, 1));
                hide();
            },
            (
                &flyout,
                &[EVENT_FLYOUTBASE_OPENING, EVENT_FLYOUTBASE_OPENED, EVENT_FLYOUTBASE_CLOSING, EVENT_FLYOUTBASE_CLOSED],
            ),
            || {
                FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
                settle();
                assert_eq!((FlyoutBase::is_open(&flyout), open_popups(&root)), (true, 1));
                hide();
            },
        );
    });
}

/// Two sliders, each one a step further than the other.
#[test]
fn runaway_value_changed() {
    const VALUE: PropertyIndex = PropertyIndex(PROP_RANGEBASE_VALUE);
    fn value(slider: &DependencyObject) -> f64 {
        match slider.get_value(VALUE) {
            Value::F64(value) => value,
            other => panic!("{other:?}"),
        }
    }
    fn set_value(slider: &DependencyObject, value: f64) {
        slider.set_value(VALUE, Value::F64(value)).expect("Value");
    }
    extern "C" fn one_step_further(other: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        if may_answer() {
            // SAFETY: the test keeps both sliders in locals.
            set_value(unsafe { &*other.cast::<DependencyObject>().cast_const() }, value(sender) + 1.0);
        }
    }
    on_main_stack(|| {
        let root = window();
        let (page, a, b) = (Grid::create(), Slider::create(), Slider::create());
        for slider in [&a, &b] {
            support::set_f64(slider, PROP_RANGEBASE_MAXIMUM, 1_000.0);
            support::append_child(&page, slider);
        }
        root.set_content(&page);
        root.layout().expect("layout");
        let changed = EVENT_RANGEBASE_VALUECHANGED;
        stopped_and_works_again(
            "Slider.ValueChanged",
            &[(&a, changed, one_step_further, other_is(&b)), (&b, changed, one_step_further, other_is(&a))],
            || set_value(&a, 1.0),
            || assert_eq!((value(&a) - value(&b)).abs(), 1.0, "every write was done"),
            (&a, &[changed]),
            || {
                set_value(&a, 7.0);
                assert_eq!(value(&a), 7.0);
            },
        );
    });
}

// ---- a ScrollViewer ----

const FRAME_NS: u64 = 16_666_667;

fn scroll_viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let (root, presenter, bar) = (Grid::create(), ScrollContentPresenter::create(), ScrollBar::create());
    cx.register_name("ScrollContentPresenter", &presenter).expect("name");
    cx.register_name("VerticalScrollBar", &bar).expect("name");
    support::set_enum(&bar, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 2);
    support::set_f64(&bar, PROP_RANGEBASE_MAXIMUM, 1_000.0);
    cx.template_bind(&bar, PropertyIndex(PROP_RANGEBASE_VALUE), PropertyIndex(PROP_SCROLLVIEWER_VERTICALOFFSET));
    support::append_child(&root, &presenter);
    support::append_child(&root, &bar);
    root
}

/// A window with a ScrollViewer whose content is 2000 high.
struct Scrolling {
    root: TestRoot,
    viewer: Strong<DependencyObject>,
    content: Strong<DependencyObject>,
}

impl Scrolling {
    fn new() -> Scrolling {
        let (root, viewer, content) = (window(), ScrollViewer::create(), Border::create());
        let brush = SolidColorBrush::from_string("#FFFF0000").expect("colour");
        content.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(brush)).expect("Background");
        support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 2_000.0);
        let template =
            ControlTemplate::create_for_target(viewer.type_index(), TemplateFactory::new(scroll_viewer_template));
        Control::set_template(&viewer, Some(&template)).expect("Template");
        ContentControl::set_content(&viewer, Value::Object(content.clone())).expect("Content");
        root.set_content(&viewer);
        root.layout().expect("layout");
        root.pump();
        Scrolling { root, viewer, content }
    }

    /// The offset, and the places of the presenter, the scroll bar and the content agree with it.
    #[track_caller]
    fn offset(&self) -> f64 {
        self.root.layout().expect("layout");
        let offset = ScrollViewer::vertical_offset(&self.viewer);
        let presenter = ScrollViewer::presenter(&self.viewer).expect("presenter");
        assert_eq!(ScrollContentPresenter::vertical_offset(&presenter), offset, "the presenter");
        let bar = Control::get_template_child(&self.viewer, "VerticalScrollBar").expect("scroll bar");
        assert_eq!(bar.get_value(PropertyIndex(PROP_RANGEBASE_VALUE)), Value::F64(offset), "the scroll bar");
        let place = UIElement::transform_to_visual(&self.content, None).offset_y;
        assert_eq!(place, -offset, "the content");
        offset
    }

    /// One notch of the wheel scrolls down from where the view is.
    #[track_caller]
    fn wheel(&self) {
        let before = self.offset();
        let event = support::pointer_event(InputKind::PointerWheel, 1, PointerDeviceKind::Mouse, 100.0, 100.0, FRAME_NS)
            .with_flags(UNO_INPUT_FLAG_IN_RANGE)
            .with_wheel_delta(-120);
        window_input(&self.root.content_root(), &event).expect("a wheel event");
        for frame in 2..200 {
            prepare_frame(&self.root.content_root(), frame * FRAME_NS).expect("a frame");
            self.root.pump_at(frame * FRAME_NS);
        }
        assert!(!ScrollViewer::is_wheel_motion_running(&self.viewer));
        assert!(self.offset() > before, "{} after {before}", self.offset());
    }
}

/// Without an animation the ScrollViewer raises both events in the call.
fn scroll_to(viewer: &DependencyObject, offset: f64) {
    ScrollViewer::change_view_with_animation(viewer, None, Some(offset), None, true).expect("ChangeView");
}

extern "C" fn back_and_forth(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if may_answer() {
        let here = match args.payload::<ScrollViewerViewChangingEventArgs>() {
            Some(changing) => changing.next_view.vertical_offset,
            None => ScrollViewer::vertical_offset(sender),
        };
        scroll_to(sender, if here == 100.0 { 200.0 } else { 100.0 });
    }
}

thread_local! {
    static CONFIRMATIONS: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn to_100(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    // Each reversal to 100 also raises ViewChanging for 100. That call returns before
    // ViewChanged starts the next reversal. Keep asking for 100 on both paths, but
    // count and bound the confirmations separately from the chain of reversals.
    if args.payload::<ScrollViewerViewChangingEventArgs>().is_some_and(|e| e.next_view.vertical_offset == 100.0) {
        CONFIRMATIONS.set(CONFIRMATIONS.get() + 1);
        if CONFIRMATIONS.get() > MOST_CALLS {
            return;
        }
    } else if !may_answer() {
        return;
    }
    scroll_to(sender, 100.0);
}

extern "C" fn to_200(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    if may_answer() {
        scroll_to(sender, 200.0);
    }
}

fn endless_scrolling(what: &str, handlers: &[(u32, RoutedEventHandlerFn)]) {
    let page = Scrolling::new();
    let viewer = &page.viewer;
    let handlers: Vec<_> = handlers.iter().map(|(event, handler)| (viewer, *event, *handler, null_mut())).collect();
    stopped_and_works_again(
        what,
        &handlers,
        || scroll_to(viewer, 50.0),
        || {
            let offset = page.offset();
            assert!([100.0, 200.0].contains(&offset), "{offset}");
            page.wheel();
        },
        (viewer, &[EVENT_SCROLLVIEWER_VIEWCHANGING, EVENT_SCROLLVIEWER_VIEWCHANGED]),
        || {
            scroll_to(viewer, 400.0);
            assert_eq!(page.offset(), 400.0);
        },
    );
}

#[test]
fn runaway_view_changed_scrolls_again() {
    on_main_stack(|| {
        endless_scrolling("ScrollViewer.ViewChanged", &[(EVENT_SCROLLVIEWER_VIEWCHANGED, back_and_forth)]);
    });
}

#[test]
fn runaway_view_changing_scrolls_again() {
    on_main_stack(|| {
        endless_scrolling("ScrollViewer.ViewChanging", &[(EVENT_SCROLLVIEWER_VIEWCHANGING, back_and_forth)]);
    });
}

#[test]
fn runaway_view_changing_and_view_changed() {
    on_main_stack(|| {
        endless_scrolling(
            "ScrollViewer.ViewChang",
            &[(EVENT_SCROLLVIEWER_VIEWCHANGING, to_100), (EVENT_SCROLLVIEWER_VIEWCHANGED, to_200)],
        );
        let confirmations = CONFIRMATIONS.get();
        println!("{confirmations} confirmations");
        assert!((1..MOST_CALLS).contains(&confirmations));
        // The guard can stop either side of the final pair.
        assert!(CALLS.get().abs_diff(2 * confirmations) <= 1);
        assert!(handler_nesting::deepest().0 < MOST_CALLS as usize);
    });
}

/// A handler that scrolls to where the view is makes no new event, and one that scrolls on once makes
/// one more.
#[test]
fn a_view_changed_handler_that_comes_to_rest_is_no_fault() {
    extern "C" fn to_the_same_place(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        if may_answer() {
            scroll_to(sender, ScrollViewer::vertical_offset(sender));
        }
    }
    for (handler, calls, end) in [(to_the_same_place as RoutedEventHandlerFn, 1, 50.0), (to_200, 2, 200.0)] {
        CALLS.set(0);
        let page = Scrolling::new();
        add(&page.viewer, EVENT_SCROLLVIEWER_VIEWCHANGED, handler, null_mut());
        scroll_to(&page.viewer, 50.0);
        assert_eq!((CALLS.get(), page.offset()), (calls, end));
    }
    assert_eq!(handler_nesting::stops(), 0);
}
