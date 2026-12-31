//! What a thread keeps when its dispatcher queue goes, and what happens when the thread itself
//! ends (HOST-02): the next app of the thread gets its events, and the process ends well.
//!
//! The end of a thread is tried in a child process, because a panic in the destructor of a
//! thread-local ends the process.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::Duration;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    Canvas, ContentRoot, EventIndex, FrameworkElement, RoutedEventArgs, StackPanel, UIElement,
    update_layout,
};
use uno_host::HostCallbacks;
use uno_props::DependencyObject;
use uno_types::SizeF;

type Element = Strong<DependencyObject>;

extern "C" fn noop(_: *mut c_void) {}

fn queue() -> DispatcherQueue {
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    })
}

fn pump(queue: &DispatcherQueue) {
    queue.pump(0).expect("a dispatcher pass");
}

fn root_with(content: &Element) -> ContentRoot {
    let root = ContentRoot::new();
    root.set_size(SizeF { width: 400.0, height: 400.0 });
    root.set_root_visual(Some(content.clone())).expect("root visual");
    root
}

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn log(entry: &str) {
    LOG.with_borrow_mut(|log| log.push(entry.to_string()));
}

fn take_log() -> Vec<String> {
    LOG.take()
}

/// Writes the name that the handler was added with.
extern "C" fn on_event(ctx: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    // SAFETY: `log_event` gives a leaked `String`.
    log(unsafe { &*ctx.cast::<String>() });
}

fn log_event(element: &Element, event: EventIndex, name: &str) {
    let name = Box::into_raw(Box::new(name.to_string()));
    UIElement::add_handler(element, event, on_event, name.cast(), None, false);
}

/// An element that writes its Loaded and Unloaded down.
fn logged(element: Element, name: &str) -> Element {
    log_event(&element, FrameworkElement::LOADED, &format!("{name} loaded"));
    log_event(&element, FrameworkElement::UNLOADED, &format!("{name} unloaded"));
    element
}

// ---- The next queue -----------------------------------------------------------------------------

/// Makes the next queue of the thread, before or after the old one goes.
fn replace(old: DispatcherQueue, new_first: bool) -> DispatcherQueue {
    if new_first {
        let new = queue();
        drop(old);
        new
    } else {
        drop(old);
        queue()
    }
}

#[test]
fn loaded_goes_on_after_the_queue_was_replaced() {
    for new_first in [false, true] {
        let old = queue();
        // The work item waits on the old queue, which never pumps.
        drop(root_with(&Canvas::create()));
        let new = replace(old, new_first);

        let root = root_with(&logged(Canvas::create(), "next"));
        update_layout(&root).expect("layout");
        pump(&new);
        assert_eq!(take_log(), ["next loaded"], "the new queue came first: {new_first}");
        drop(root);
        pump(&new);
        take_log();
    }
}

#[test]
fn unloaded_of_the_old_app_comes_with_the_next_queue() {
    let old = queue();
    let parent = logged(StackPanel::create(), "parent");
    support::append_child(&parent, &logged(Canvas::create(), "child"));
    let root = root_with(&parent);
    update_layout(&root).expect("layout");
    pump(&old);
    assert_eq!(take_log(), ["child loaded", "parent loaded"]);
    drop(root);
    let new = replace(old, false);
    pump(&new);
    assert!(take_log().is_empty(), "nothing asked the new queue yet");

    let root = root_with(&logged(Canvas::create(), "next"));
    update_layout(&root).expect("layout");
    pump(&new);
    assert_eq!(take_log(), ["parent unloaded", "child unloaded", "next loaded"]);
    pump(&new);
    assert!(take_log().is_empty(), "once");
}

/// A second work item would raise the events of these handlers in the same dispatcher pass.
#[test]
fn a_work_item_on_the_queue_of_today_is_the_only_one() {
    thread_local! {
        static NEXT: RefCell<Option<ContentRoot>> = const { RefCell::new(None) };
    }
    extern "C" fn drop_next(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        NEXT.take();
    }
    let queue = queue();
    let (first, second) = (Canvas::create(), logged(Canvas::create(), "second"));
    UIElement::add_handler(&first, FrameworkElement::UNLOADED, drop_next, std::ptr::null_mut(), None, false);
    let root = root_with(&first);
    NEXT.set(Some(root_with(&second)));
    drop(root);
    pump(&queue);
    assert!(take_log().is_empty(), "the event of the handler waits for the next pass");
    pump(&queue);
    assert_eq!(take_log(), ["second unloaded"]);
}

// ---- The end of a thread ------------------------------------------------------------------------

const CASE: &str = "UNO_ENDS_CASE";

/// The name of a test and what it does before its thread ends. `first` says that the thread-locals
/// of the app are made before those of the core.
type Scenario = (&'static str, fn(first: bool));

/// The ends of a thread. `ends_main.rs` tries them on the main thread,
/// which the test harness gives to no test.
pub const SCENARIOS: [Scenario; 1] = [
    ("a_thread_that_ends_with_events_that_wait_ends_well", with_events_that_wait),
];

/// Runs this program again as a child process for `scenario`, with the thread-locals of the app made
/// before those of the core and after them. They go in the order of the system, so one of the two
/// is the bad one everywhere.
pub fn assert_ends_well(scenario: &str, args: &[&str]) {
    let mut bad = Vec::new();
    for order in ["first", "last"] {
        let case = format!("{scenario} {order}");
        let mut child = Command::new(std::env::current_exe().expect("the test executable"))
            .args(args)
            .env(CASE, &case)
            .stdout(Stdio::piped())
            .spawn()
            .expect("the child process");
        let status = (0..600).find_map(|_| {
            let status = child.try_wait().expect("its status");
            if status.is_none() {
                std::thread::sleep(Duration::from_millis(100));
            }
            status
        });
        let Some(status) = status else {
            child.kill().expect("the child ends");
            child.wait().expect("the child ended");
            panic!("{case}: the child did not end within a minute");
        };
        let mut output = String::new();
        child.stdout.take().expect("its output").read_to_string(&mut output).expect("text");
        if !status.success() || !output.contains(&format!("ran {case}")) {
            bad.push(format!("{order}: {status}"));
        }
    }
    assert!(bad.is_empty(), "{scenario}: {bad:?}");
}

/// In the child process: runs its scenario on this thread. Answers false in the parent.
pub fn run_case() -> bool {
    let Ok(case) = std::env::var(CASE) else {
        return false;
    };
    no_dialog();
    let (name, order) = case.split_once(' ').expect("a case");
    let (_, scenario) = SCENARIOS.iter().find(|(known, _)| *known == name).expect("a scenario");
    scenario(order == "first");
    println!("ran {case}");
    true
}

/// On a second thread: the harness runs each test on one.
fn assert_ends_well_on_a_second_thread(test: &str) {
    if !run_case() {
        assert_ends_well(test, &["--exact", test, "--nocapture"]);
    }
}

#[test]
fn a_thread_that_ends_with_events_that_wait_ends_well() {
    assert_ends_well_on_a_second_thread("a_thread_that_ends_with_events_that_wait_ends_well");
}

/// A process that aborts ends at once, without a window that waits for a click.
fn no_dialog() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetErrorMode(mode: u32) -> u32;
        }
        // SAFETY: SEM_FAILCRITICALERRORS and SEM_NOGPFAULTERRORBOX, for this process only.
        unsafe { SetErrorMode(0x0001 | 0x0002) };
    }
}

/// What code of the app keeps for its thread. It is gone after its destructor ran.
struct OfTheApp;

impl Drop for OfTheApp {
    fn drop(&mut self) {}
}

thread_local! {
    static OF_THE_APP: OfTheApp = const { OfTheApp };
}

extern "C" fn release(_: *mut c_void) {
    OF_THE_APP.with(|_| ());
}

fn with_events_that_wait(first: bool) {
    if first {
        OF_THE_APP.with(|_| ());
    }
    let _queue = queue();
    let element = Canvas::create();
    UIElement::add_handler(
        &element,
        FrameworkElement::UNLOADED,
        on_event,
        std::ptr::null_mut(),
        Some(release),
        false,
    );
    // Only the event that waits still has the element.
    drop(root_with(&element));
    drop(element);
    OF_THE_APP.with(|_| ());
}
