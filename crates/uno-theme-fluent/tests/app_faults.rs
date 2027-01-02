//! Handlers of an app that undo each other on a CommandBar and on a NavigationView with the Fluent
//! templates (OBJM-10, plan 28-08). The other controls are in `uno-element/tests/app_faults.rs`.
//!
//! Every test that forces a stop begins with `runaway_`, so that the rest of the suite can run
//! without one.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::null_mut;

use uno_element::{EventIndex, RoutedEventArgs, RoutedEventHandlerFn, UIElement, VisualTreeHelper};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_APPBAR_CLOSED, EVENT_APPBAR_CLOSING, EVENT_APPBAR_OPENED, EVENT_APPBAR_OPENING,
    EVENT_NAVIGATIONVIEW_PANECLOSED, EVENT_NAVIGATIONVIEW_PANECLOSING, EVENT_NAVIGATIONVIEW_PANEOPENED,
    EVENT_NAVIGATIONVIEW_PANEOPENING, PROP_APPBAR_ISOPEN, PROP_NAVIGATIONVIEW_ISPANEOPEN,
};
use uno_props::{DependencyObject, UnhandledExceptionEventArgs, Value, handler_nesting};
use uno_styling::Application;

/// The stack of a main thread on Windows. A test thread has 2 MiB.
const MAIN_STACK: usize = 1024 * 1024;

/// A handler that is called more often changes nothing more, so that a fault of the port is a red test.
/// The limit of the port comes first.
const MOST_CALLS: u32 = 300;

const COMMAND_BAR: &str = r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
    <CommandBar VerticalAlignment="Top">
        <AppBarButton Label="Add" Icon="Add" />
    </CommandBar>
</Grid>"#;

const NAVIGATION_VIEW: &str = r#"<Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
    <NavigationView PaneDisplayMode="LeftCompact" IsPaneOpen="False">
        <NavigationView.MenuItems>
            <NavigationViewItem Content="Home" Icon="Home" />
        </NavigationView.MenuItems>
    </NavigationView>
</Grid>"#;

thread_local! {
    static CALLS: Cell<u32> = const { Cell::new(0) };
    static EVENTS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    static REPORTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn keep_report(_: *mut c_void, args: &mut UnhandledExceptionEventArgs) {
    REPORTS.with_borrow_mut(|reports| reports.push(args.message.clone()));
}

extern "C" fn log_event(event: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    EVENTS.with_borrow_mut(|events| events.push(u32::try_from(event.addr()).expect("event id")));
}

fn write(property: *mut c_void, sender: &DependencyObject, open: bool) {
    CALLS.set(CALLS.get() + 1);
    if CALLS.get() <= MOST_CALLS {
        let property = PropertyIndex(u32::try_from(property.addr()).expect("property id"));
        sender.set_value(property, Value::Bool(open)).expect("the write itself is not refused");
    }
}

extern "C" fn open(property: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    write(property, sender, true);
}

extern "C" fn close(property: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    write(property, sender, false);
}

/// The control of `xaml`, the property that opens it, and its four events: opening, opened, closing
/// and closed.
struct Case {
    xaml: &'static str,
    property: u32,
    events: [u32; 4],
}

const BAR: Case = Case {
    xaml: COMMAND_BAR,
    property: PROP_APPBAR_ISOPEN,
    events: [EVENT_APPBAR_OPENING, EVENT_APPBAR_OPENED, EVENT_APPBAR_CLOSING, EVENT_APPBAR_CLOSED],
};

const PANE: Case = Case {
    xaml: NAVIGATION_VIEW,
    property: PROP_NAVIGATIONVIEW_ISPANEOPEN,
    events: [
        EVENT_NAVIGATIONVIEW_PANEOPENING,
        EVENT_NAVIGATIONVIEW_PANEOPENED,
        EVENT_NAVIGATIONVIEW_PANECLOSING,
        EVENT_NAVIGATIONVIEW_PANECLOSED,
    ],
};

fn settle(host: &mut HeadlessHost) {
    host.pump_frames(60).expect("the animations end");
}

/// One event closes the control and the other opens it: the port stops them with one report that names
/// `what`. Without them one round has each event once.
fn stopped_and_works_again(case: &Case, [closes, opens]: [u32; 2], what: &str) {
    let (mut host, page) = support::load_page(case.xaml, (600.0, 300.0));
    let control = VisualTreeHelper::get_child(&page, 0).expect("the control");
    let ctx = std::ptr::without_provenance_mut(case.property as usize);
    let add = |event: u32, handler: RoutedEventHandlerFn, ctx| {
        UIElement::add_handler(&control, EventIndex(event), handler, ctx, None, false)
    };
    let set = |open: bool| control.set_value(PropertyIndex(case.property), Value::Bool(open)).expect("open");
    settle(&mut host);
    Application::add_unhandled_exception(keep_report, null_mut());

    let tokens = [add(closes, close, ctx), add(opens, open, ctx)];
    set(true);
    println!("{what}: {} calls, deepest {:?}", CALLS.get(), handler_nesting::deepest());
    assert!(CALLS.get() > 10 && CALLS.get() < MOST_CALLS, "{what}: {} calls", CALLS.get());
    assert_eq!(handler_nesting::stops(), 1, "{what}");
    let reports = REPORTS.take();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].contains(what), "{reports:?}");

    for token in tokens {
        assert!(UIElement::remove_handler(&control, token));
    }
    set(false);
    settle(&mut host);
    for event in case.events {
        add(event, log_event, std::ptr::without_provenance_mut(event as usize));
    }
    set(true);
    settle(&mut host);
    set(false);
    settle(&mut host);
    assert_eq!(EVENTS.take(), case.events, "a normal round");
    assert!(REPORTS.take().is_empty());
}

fn on_main_stack(test: fn()) {
    let thread = std::thread::Builder::new().stack_size(MAIN_STACK).spawn(test).expect("thread");
    thread.join().expect("the test on the small stack");
}

#[test]
fn runaway_command_bar() {
    on_main_stack(|| stopped_and_works_again(&BAR, [EVENT_APPBAR_OPENING, EVENT_APPBAR_CLOSING], "CommandBar."));
}

/// With the Fluent template `Opened` and `Closed` come when the transition is over, so a pair on these
/// two does not nest: the bar opens and closes again and again, and the window goes on.
#[test]
fn a_command_bar_that_opens_and_closes_in_turn_does_not_nest() {
    on_main_stack(|| {
        let (mut host, page) = support::load_page(BAR.xaml, (600.0, 300.0));
        let bar = VisualTreeHelper::get_child(&page, 0).expect("the bar");
        let ctx = std::ptr::without_provenance_mut(BAR.property as usize);
        for (event, handler) in [(EVENT_APPBAR_OPENED, close as RoutedEventHandlerFn), (EVENT_APPBAR_CLOSED, open)] {
            UIElement::add_handler(&bar, EventIndex(event), handler, ctx, None, false);
        }
        bar.set_value(PropertyIndex(BAR.property), Value::Bool(true)).expect("open");
        for _ in 0..3 {
            let before = CALLS.get();
            settle(&mut host);
            assert!(CALLS.get() > before && CALLS.get() <= before + 60, "{before}, then {}", CALLS.get());
        }
        assert_eq!(handler_nesting::stops(), 0);
    });
}

#[test]
fn runaway_navigation_view_pane() {
    on_main_stack(|| {
        let events = [EVENT_NAVIGATIONVIEW_PANEOPENED, EVENT_NAVIGATIONVIEW_PANECLOSED];
        stopped_and_works_again(&PANE, events, "NavigationView.Pane");
    });
}
