//! The browser host on the shared driver (HOST-01 to HOST-03), without a browser: the question for
//! the next wake, idle and hidden pages, and a new size and scale.
//!
//! The case `unit` of `tools/wasm/scenarios/pump.mjs` tests the same with the scripts of the page.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority, DispatcherQueueTimer};
use uno_element::{
    Border, Canvas, FrameworkElement, Image, RoutedEventArgs, Storyboard, UIElement, UIElementCollection,
    XamlRoot, XamlRootChangedEventArgs,
};
use uno_host_wasm::{BrowserHost, SIGNAL_FRAME, SIGNAL_WAKE, assets, take_signals};
use uno_imaging::BitmapImage;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_IMAGE_SOURCE, PROP_PANEL_CHILDREN};
use uno_props::{DependencyObject, Value};
use uno_xaml::XamlReader;

type Element = Strong<DependencyObject>;
/// What the display service says: scale, DPI, width, height, orientation.
type Display = (f64, f64, u32, u32, u32);

const SECOND_MS: f64 = 1000.0;

thread_local! {
    static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static DISPLAYS: RefCell<Vec<Display>> = const { RefCell::new(Vec::new()) };
    static TIMER: RefCell<Option<DispatcherQueueTimer>> = const { RefCell::new(None) };
}

fn log(entry: &'static str) {
    LOG.with_borrow_mut(|log| log.push(entry));
}

extern "C" fn log_work(_: *mut c_void) {
    log("work");
}

fn post_work() {
    let queue = DispatcherQueue::get_for_current_thread().expect("queue");
    assert!(queue.try_enqueue(DispatcherQueuePriority::Normal, log_work, std::ptr::null_mut()));
}

/// Starts a timer that repeats and logs "tick". It lives as long as the result.
fn start_timer(interval_ms: i64) -> DispatcherQueueTimer {
    extern "C" fn tick(_: *mut c_void) {
        log("tick");
    }
    let timer = DispatcherQueueTimer::new();
    timer.set_interval(interval_ms * 10_000).expect("interval");
    timer.add_tick(tick, std::ptr::null_mut());
    timer.start().expect("start");
    timer
}

fn append(parent: &DependencyObject, child: &Element) {
    let Value::Object(children) = parent.get_value(PropertyIndex(PROP_PANEL_CHILDREN)) else { panic!("no children") };
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append");
}

/// A host that shows an empty canvas with one border and is at rest at 80 ms.
fn host_at_rest() -> (BrowserHost, Element, Element) {
    let mut host = BrowserHost::new(64.0, 32.0, 1.0).expect("host");
    let (canvas, border) = (Canvas::create(), Border::create());
    append(&canvas, &border);
    host.set_content(canvas.clone()).expect("content");
    for frame in 1..=5 {
        host.frame(f64::from(frame) * 16.0).expect("frame");
    }
    take_signals();
    (host, canvas, border)
}

/// Changes the opacity of `element` for ever.
fn animate_for_ever(element: &Element) {
    let text = r#"<Storyboard xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
        <DoubleAnimation From="0" To="1" Duration="0:0:1" RepeatBehavior="Forever" Storyboard.TargetProperty="Opacity" />
    </Storyboard>"#;
    let storyboard = XamlReader::load(text, None).expect("storyboard");
    Storyboard::set_target(&Storyboard::children(&storyboard)[0], element).expect("target");
    Storyboard::begin(&storyboard).expect("begin");
}

#[test]
fn the_next_question_runs_nothing() {
    let (mut host, _, border) = host_at_rest();
    assert_eq!(host.next(100.0).expect("next").delay_ms, -1.0, "at rest");

    post_work();
    take_signals();
    let answer = host.next(116.0).expect("next");
    assert_eq!((answer.dirty, answer.delay_ms), (false, 0.0), "the work is due");
    assert!(LOG.take().is_empty(), "and did not run");
    assert_eq!(take_signals(), 0);
    host.drain(116.0).expect("drain");
    assert_eq!(LOG.take(), ["work"]);

    animate_for_ever(&border);
    host.frame(132.0).expect("frame");
    take_signals();
    let answer = host.next(148.0).expect("next");
    assert_ne!(answer.delay_ms, 0.0, "0 would make the page drain in a loop until the frame");
    assert_eq!(take_signals(), SIGNAL_FRAME, "the animation is due");

    for bad in [f64::NAN, f64::INFINITY, -1.0] {
        assert!(host.next(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_timer_after_idle_minutes_keeps_its_time() {
    let (mut host, _, _) = host_at_rest();
    host.drain(80.0).expect("drain");
    let _timer = start_timer(600_000);
    assert_eq!(host.next(80.0 + 540.0 * SECOND_MS).expect("next").delay_ms, 60_000.0);
    host.drain(80.0 + 600.0 * SECOND_MS - 1.0).expect("drain");
    assert!(LOG.take().is_empty(), "a millisecond too early");
    host.drain(80.0 + 600.0 * SECOND_MS).expect("drain");
    assert_eq!(LOG.take(), ["tick"]);
}

/// A change of the size has no time of its own, so the page asks before it.
#[test]
fn a_timer_of_a_size_handler_counts_from_the_last_question() {
    extern "C" fn on_changed(_: *mut c_void, _: &XamlRoot, _: &XamlRootChangedEventArgs) {
        TIMER.set(Some(start_timer(500)));
    }
    let (mut host, _, _) = host_at_rest();
    host.content_root().xaml_root().add_changed_handler(on_changed, std::ptr::null_mut(), None);
    let now = 540.0 * SECOND_MS;
    host.next(now).expect("next");
    host.resize(96.0, 32.0, 1.0).expect("resize");
    assert_eq!(host.next(now).expect("next").delay_ms, 500.0);
    TIMER.set(None);
}

#[test]
fn a_hidden_page_asks_for_nothing_of_its_own() {
    let (mut host, canvas, border) = host_at_rest();
    animate_for_ever(&border);
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/assets/package/Assets/Formats/animated.gif");
    let gif: &'static [u8] = Box::leak(std::fs::read(file).expect("animated.gif").into_boxed_slice());
    assets::install_package(vec![("Assets/Formats/animated.gif", gif)]);
    let source = BitmapImage::create();
    BitmapImage::set_uri_source_from_string(&source, Some("ms-appx:///Assets/Formats/animated.gif"));
    let image = Image::create();
    image.set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(source)).expect("source");
    append(&canvas, &image);
    // The load looks for one scale for each pump.
    for frame in 0..64 {
        host.frame(100.0 + f64::from(frame)).expect("frame");
    }
    assert!(Image::frames(&image).is_some(), "the image is animated");
    take_signals();
    assert!(host.drain(200.0).expect("drain").dirty, "both move");

    host.set_visible(false);
    // An image that plays stops at the time of its next frame (`window_hidden`).
    host.drain(300.0).expect("drain");
    take_signals();
    let shown = Image::frame_index(&image);
    for step in 2..=50 {
        let now = 200.0 + f64::from(step) * 100.0;
        for answer in [host.next(now), host.drain(now)] {
            assert_eq!(answer.expect("answer").delay_ms, -1.0, "at {now}");
        }
        assert_eq!(take_signals(), 0, "at {now}");
    }
    assert_eq!(Image::frame_index(&image), shown);

    host.set_visible(true);
    assert_eq!(take_signals(), SIGNAL_WAKE | SIGNAL_FRAME, "one drain and one frame");
    host.set_visible(true);
    assert_eq!(take_signals(), 0, "nothing changed");
    assert!(host.drain(5300.0).expect("drain").dirty);
}

fn display() -> Display {
    let info = uno_host::services::display_information(0).expect("the host has a display");
    (
        info.raw_pixels_per_view_pixel,
        info.logical_dpi,
        info.screen_width_raw_pixels,
        info.screen_height_raw_pixels,
        info.current_orientation,
    )
}

/// It is asked in the first event of a change, so each later one, `DpiChanged` too, reads the same.
/// That `DpiChanged` comes once and last is tested in uno-element (display_scale.rs).
#[test]
fn the_display_service_has_the_new_scale() {
    extern "C" fn on_changed(_: *mut c_void, _: &XamlRoot, _: &XamlRootChangedEventArgs) {
        DISPLAYS.with_borrow_mut(|scales| scales.push(display()));
    }
    let (mut host, _, _) = host_at_rest();
    assert_eq!(display(), (1.0, 96.0, 64, 32, 1));
    host.content_root().xaml_root().add_changed_handler(on_changed, std::ptr::null_mut(), None);
    host.resize(64.0, 32.0, 1.5).expect("new scale");
    host.resize(64.0, 32.0, 1.5).expect("the same");
    host.resize(32.0, 64.0, 2.0).expect("new size and scale");
    assert_eq!(DISPLAYS.take(), [(1.5, 144.0, 96, 48, 1), (2.0, 192.0, 64, 128, 2)], "one change each");
}

#[test]
fn a_refused_size_changes_nothing() {
    let (mut host, _, _) = host_at_rest();
    host.resize(64.0, 32.0, 2.0).expect("resize");
    host.frame(100.0).expect("frame");
    take_signals();
    let size = host.content_root().size();
    for (width, height, scale) in [(0.0, 32.0, 1.0), (64.0, 32.0, f64::NAN), (8192.0, 8192.0, 1.0)] {
        assert!(host.resize(width, height, scale).is_err(), "{width} x {height} at {scale}");
        assert!(BrowserHost::new(width, height, scale).is_err(), "{width} x {height} at {scale}");
        assert_eq!((host.content_root().size(), host.content_root().rasterization_scale()), (size, 2.0));
        assert_eq!(display(), (2.0, 192.0, 128, 64, 1));
        assert_eq!(take_signals(), 0);
    }
}

/// A layout that never ends is an error. The page then waits for the end of a pause.
#[test]
fn a_frame_that_fails_is_tried_again_after_a_pause() {
    extern "C" fn lay_out_again(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        UIElement::invalidate_measure(sender);
    }
    let (mut host, canvas, _) = host_at_rest();
    UIElement::add_handler(&canvas, FrameworkElement::LAYOUT_UPDATED, lay_out_again, std::ptr::null_mut(), None, false);
    for (now, pause) in [(100.0, 16.0), (116.0, 32.0)] {
        UIElement::invalidate_measure(&canvas);
        assert!(host.drain(now).expect("drain").dirty);
        take_signals();
        assert!(host.frame(now).is_err());
        assert_eq!(take_signals(), 0, "no frame at once");
        assert_eq!(host.next(now).expect("next").delay_ms, pause);
    }
}
