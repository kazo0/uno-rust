//! The browser host on the shared driver (HOST-01 to HOST-03), without a browser: the question for
//! the next wake, idle and hidden pages, a new size and scale, and ten starts on one page.
//!
//! The cases `unit`, `restart` and `idle` of `tools/wasm/scenarios/pump.mjs` test the same with the
//! scripts of the page.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority, DispatcherQueueTimer};
use uno_element::{
    Border, Canvas, FrameworkElement, Image, LayoutError, RelativePanel, RoutedEventArgs, Storyboard, UIElement, UIElementCollection,
    XamlRoot, XamlRootChangedEventArgs,
};
use uno_host_wasm::{BrowserHost, HostError, SIGNAL_FRAME, SIGNAL_WAKE, assets, page, take_signals};
use uno_imaging::BitmapImage;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_IMAGE_SOURCE, PROP_PANEL_CHILDREN, PROP_RELATIVEPANEL_LEFTOF};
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
    let moved = (0..50).any(|step| {
        let now = 5300.0 + f64::from(step) * 20.0;
        host.drain(now).expect("drain");
        host.frame(now).expect("frame");
        Image::frame_index(&image) != shown
    });
    assert!(moved, "the image plays again");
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

#[test]
fn runaway_layout_updated_draws_without_error_backoff() {
    extern "C" fn lay_out_again(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        UIElement::invalidate_measure(sender);
    }
    let (mut host, canvas, _) = host_at_rest();
    let fault = UIElement::add_handler(
        &canvas, FrameworkElement::LAYOUT_UPDATED, lay_out_again, std::ptr::null_mut(), None, false,
    );
    let stops = uno_props::handler_nesting::stops();
    let frames = host.frames();
    UIElement::invalidate_measure(&canvas);
    assert_eq!(host.frame(100.0).expect("draw the last layout"), frames + 1);
    assert_eq!(uno_props::handler_nesting::stops(), stops + 1);
    assert_eq!(host.next(100.0).expect("next").delay_ms, -1.0, "no retry timer");

    assert!(UIElement::remove_handler(&canvas, fault));
    UIElement::invalidate_measure(&canvas);
    assert!(host.drain(101.0).expect("drain").dirty, "new work draws immediately");
    assert_eq!(host.frame(101.0).expect("next frame"), frames + 2);
    assert_eq!(uno_props::handler_nesting::stops(), stops + 1);
}

#[test]
fn a_frame_that_fails_is_tried_again_after_a_pause() {
    let (mut host, canvas, _) = host_at_rest();
    let panel = RelativePanel::create();
    let child = Border::create();
    append(&panel, &child);
    append(&canvas, &panel);
    let left_of = PropertyIndex(PROP_RELATIVEPANEL_LEFTOF);
    child.set_value(left_of, Value::Str("missing".into())).expect("constraint");
    for (now, pause) in [(100.0, 16.0), (116.0, 32.0)] {
        UIElement::invalidate_measure(&panel);
        assert!(host.drain(now).expect("drain").dirty);
        take_signals();
        assert!(matches!(host.frame(now), Err(HostError::Layout(LayoutError::RelativePanelNameNotFound))));
        assert_eq!(take_signals(), 0, "no frame at once");
        assert_eq!(host.next(now).expect("next").delay_ms, pause);
    }
    child.clear_value(left_of).expect("repair");
    UIElement::invalidate_measure(&panel);
    assert!(!host.next(147.0).expect("still paused").dirty);
    assert!(host.next(148.0).expect("retry due").dirty);
    host.frame(148.0).expect("repaired frame");
    assert_eq!(host.next(148.0).expect("next").delay_ms, -1.0);
}

/// An image that was still loading when its app went does not stop the loads of the next one.
#[test]
fn an_unfinished_load_does_not_stop_the_next_host() {
    let png: &'static [u8] = Box::leak(
        std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/assets/package/Assets/square100.png"))
            .expect("square100.png")
            .into_boxed_slice(),
    );
    let load = |host: &mut BrowserHost, name: &str| {
        let source = BitmapImage::create();
        BitmapImage::set_uri_source_from_string(&source, Some(name));
        let image = Image::create();
        image.set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(source.clone())).expect("source");
        host.set_content(image).expect("content");
        source
    };
    let mut first = BrowserHost::new(64.0, 32.0, 1.0).expect("host");
    assets::install_package(vec![("a.png", png), ("b.png", png)]);
    load(&mut first, "ms-appx:///a.png");
    first.frame(16.0).expect("the load is posted");
    drop(first);

    let mut host = BrowserHost::new(64.0, 32.0, 1.0).expect("host");
    let source = load(&mut host, "ms-appx:///b.png");
    for frame in 1..=64 {
        host.frame(f64::from(frame) * 16.0).expect("frame");
    }
    assert_eq!(BitmapImage::pixel_width(&source), 100);
}

fn ended() {
    log("ended");
}

/// Starts an app in the slot of the page, as `uno_start` does.
fn start(scale: f64) -> Weak<DependencyObject> {
    page::retain(
        || -> Result<BrowserHost, uno_host_wasm::HostError> {
            log("make");
            let mut host = BrowserHost::new(64.0, 32.0, scale)?;
            host.set_content(content())?;
            Ok(host)
        },
        ended,
    )
    .expect("start");
    page::with_host(|host| host.content_root().root_visual().expect("content").downgrade()).expect("host")
}

fn content() -> Element {
    extern "C" fn on_unloaded(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        log("unloaded");
    }
    let text = r##"<Canvas xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Background="#FF204060">
        <Border Width="20" Height="10" Background="#FFE0A020"/>
    </Canvas>"##;
    let page = XamlReader::load(text, None).expect("page");
    UIElement::add_handler(&page, FrameworkElement::UNLOADED, on_unloaded, std::ptr::null_mut(), None, false);
    page
}

#[test]
fn ten_hosts_in_one_process() {
    let mut first_picture = None;
    for cycle in 0..10 {
        let now = f64::from(cycle) * SECOND_MS;
        let page = start(1.0);
        let frame = |at: f64| {
            page::with_host(|host| {
                host.frame(now + at).expect("frame");
                host.pixels().to_vec()
            })
            .expect("host")
        };
        let picture = frame(16.0);
        assert_eq!((&picture[..4], &picture[64 * 32 * 4 - 4..]), (&[0xE0, 0xA0, 0x20, 0xFF][..], &[0x20, 0x40, 0x60, 0xFF][..]));
        assert!(picture == *first_picture.get_or_insert_with(|| picture.clone()), "the first picture of start {cycle}");
        page::with_host(|host| host.set_visible(false));
        take_signals();
        page::with_host(|host| host.set_visible(true));
        assert_eq!(take_signals(), SIGNAL_WAKE | SIGNAL_FRAME);
        assert!(frame(32.0) == picture, "start {cycle} looks as before it was hidden");

        animate_for_ever(&page.upgrade().expect("page"));
        page::end();
        assert_eq!(LOG.take(), ["make", "unloaded", "ended"], "start {cycle}");
        assert!(page.upgrade().is_none(), "start {cycle}: the page is gone");
        assert!(page::with_host(|_| ()).is_none());
        assert_eq!(take_signals(), 0);
        page::end();
        assert!(LOG.take().is_empty(), "a second end does nothing");
    }
}

#[test]
fn a_new_host_ends_the_old_one_first() {
    let old = start(1.0);
    page::with_host(|host| host.frame(1000.0)).expect("host").expect("frame");
    let new = start(2.0);
    assert_eq!(LOG.take(), ["make", "unloaded", "ended", "make"]);
    assert!(old.upgrade().is_none() && new.upgrade().is_some());
    page::with_host(|host| {
        // The clock of a host begins anew.
        assert_eq!(host.frame(16.0).expect("frame"), 1);
        assert_eq!(host.frame_size(), (128, 64));
        post_work();
        host.drain(32.0).expect("drain");
        host.resize(32.0, 32.0, 1.0).expect("resize");
        host.frame(48.0).expect("frame");
        assert_eq!(host.frame_size(), (32, 32));
    })
    .expect("host");
    assert_eq!(LOG.take(), ["work"]);
    page::end();
}

/// A start that fails leaves no host, and the next one works.
#[test]
fn a_start_that_fails_leaves_no_host() {
    start(1.0);
    LOG.take();
    let refused = page::retain(|| BrowserHost::new(64.0, 32.0, f64::NAN), ended);
    assert!(refused.is_err());
    assert!(page::with_host(|_| ()).is_none());
    assert_eq!(LOG.take(), ["unloaded", "ended"], "the end of the old app");
    start(1.0);
    assert!(page::with_host(|host| host.frame(16.0).is_ok()).expect("host"));
    page::end();
}
