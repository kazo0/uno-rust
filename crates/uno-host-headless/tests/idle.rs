//! A host asks for nothing when nothing happens, and a hidden one draws nothing (HOST-02, D-03,
//! D-06): the headless host on the shared `HostDriver`, with the clock of the test.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_dispatch::DispatcherTimer;
use uno_element::host_driver::{HostDriver, Next};
use uno_element::{
    Border, Button, ContentControl, FadeOutThemeAnimation, FrameworkElement, Image, LayoutError, Panel, RelativePanel,
    RoutedEventArgs, StackPanel, Storyboard, TextBlock, UIElement, UIElementCollection,
    composition_target,
};
use uno_host_headless::{HeadlessHost, HostError};
use uno_imaging::BitmapImage;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_IMAGE_SOURCE,
    PROP_RELATIVEPANEL_LEFTOF, PROP_TIMELINE_REPEATBEHAVIOR, PROP_UIELEMENT_OPACITY,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::RepeatBehavior;

const MS: u64 = 1_000_000;
const SECOND: u64 = 1_000 * MS;
const AT_REST: Next = Next { draw: false, wake_at_ns: None };

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("set");
}

fn border(width: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set(&border, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    set(&border, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(20.0));
    let brush = SolidColorBrush::from_string("#FF2E7D32").expect("brush");
    set(&border, PROP_BORDER_BACKGROUND, Value::Object(brush));
    border
}

/// A host that shows `content` and has nothing left to do.
fn settled(content: &Strong<DependencyObject>) -> HeadlessHost {
    let mut host = HeadlessHost::new(200.0, 100.0, 1.0).expect("headless host");
    host.set_content(content.clone()).expect("content");
    host.run_until_idle().expect("idle");
    host
}

fn now(host: &HeadlessHost) -> u64 {
    host.driver().queue().now_ns().expect("the queue of this thread")
}

fn next(host: &HeadlessHost) -> Next {
    host.driver().next(now(host))
}

fn page() -> Strong<DependencyObject> {
    let page = StackPanel::create();
    let button = Button::create();
    ContentControl::set_content(&button, Value::Str("Click".into())).expect("content");
    set(&button, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(30.0));
    let text = TextBlock::create();
    TextBlock::set_text(&text, Value::Str("Text".into())).expect("text");
    let children = Panel::children(&page).expect("children");
    for child in [button, text] {
        UIElementCollection::append(&children, Value::Object(child)).expect("append");
    }
    page
}

/// Fades `target` out, again and again.
fn animate_for_ever(target: &Strong<DependencyObject>) {
    let fade = FadeOutThemeAnimation::create();
    Storyboard::set_target(&fade, target).expect("target");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &fade).expect("child");
    let forever = Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Forever));
    set(&storyboard, PROP_TIMELINE_REPEATBEHAVIOR, forever);
    Storyboard::begin(&storyboard).expect("begin");
}

#[test]
fn an_idle_page_asks_for_nothing_for_five_seconds() {
    let host = settled(&page());
    let driver = host.driver();
    let before = (driver.frames(), driver.drains());
    let start = now(&host);
    for ms in [0, 1, 16, 1_000, 5_000] {
        assert_eq!(driver.next(start + ms * MS), AT_REST, "after {ms} ms");
    }
    assert_eq!((driver.frames(), driver.drains()), before, "nothing was drawn and nothing ran");
}

#[test]
fn a_hidden_page_draws_nothing() {
    let content = border(100.0);
    let mut host = settled(&content);
    animate_for_ever(&content);
    let start = now(&host);
    for ms in 1..=100 {
        assert!(host.run_due(start + ms * 16 * MS).expect("frame").draw, "the animation draws each frame");
    }
    host.set_visible(false);
    let start = now(&host);
    for seconds in [0, 1, 5] {
        assert_eq!(host.driver().next(start + seconds * SECOND), AT_REST, "hidden for {seconds} s");
    }
    host.set_visible(true);
    assert!(next(&host).draw, "it is seen again");
}

thread_local! {
    static TICKS: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn tick(_ctx: *mut c_void) {
    TICKS.set(TICKS.get() + 1);
}

#[test]
fn a_timer_of_the_app_goes_on_while_hidden() {
    let content = border(100.0);
    let mut host = settled(&content);
    animate_for_ever(&content);
    let timer = DispatcherTimer::new();
    timer.set_interval(1_000_000).expect("100 ms");
    timer.add_tick(tick, std::ptr::null_mut());
    timer.start().expect("start");
    host.set_visible(false);
    let (start, frames) = (now(&host), host.driver().frames());
    for ticks in 1..=5 {
        let due = start + u64::from(ticks) * 100 * MS;
        assert_eq!(next(&host), Next { draw: false, wake_at_ns: Some(due) });
        host.run_due(due).expect("drain");
        assert_eq!(TICKS.get(), ticks);
    }
    assert_eq!(host.driver().frames(), frames, "nothing was drawn");
}

/// A host that shows an animated image, and the image. It plays, and nothing else is left to do.
fn playing() -> (HeadlessHost, Strong<DependencyObject>) {
    let source = BitmapImage::create();
    BitmapImage::set_uri_source_from_string(&source, Some("ms-appx:///Assets/Formats/animated.gif"));
    let image = Image::create();
    set(&image, PROP_IMAGE_SOURCE, Value::Object(source));
    let mut host = HeadlessHost::new(200.0, 100.0, 1.0).expect("headless host");
    host.set_content(image.clone()).expect("content");
    // The loader looks for the file under the name of each scale, one name for each pump.
    host.pump_frames(60).expect("frames");
    let shown = Image::frame_index(&image);
    let wake = next(&host).wake_at_ns.expect("the image plays");
    host.run_due(wake).expect("frame");
    assert_ne!(Image::frame_index(&image), shown, "the image plays");
    (host, image)
}

/// Runs what is due as long as something is. Returns the number of wakes, at most `limit`.
fn wakes(host: &mut HeadlessHost, limit: u32) -> u32 {
    for wakes in 0..limit {
        let Some(wake) = next(host).wake_at_ns else { return wakes };
        host.run_due(wake).expect("drain");
    }
    limit
}

#[test]
fn a_hidden_animated_image_stops_by_itself() {
    let (mut host, _image) = playing();
    host.set_visible(false);
    let frames = host.driver().frames();
    assert!(wakes(&mut host, 10) <= 1, "the image goes on while it is hidden");
    assert_eq!((next(&host), host.driver().frames()), (AT_REST, frames));

    host.set_visible(true);
    host.run_due(now(&host)).expect("frame");
    assert!(next(&host).wake_at_ns.is_some(), "it plays on");
}

thread_local! {
    static DRIVER: RefCell<Option<Rc<HostDriver>>> = const { RefCell::new(None) };
}

fn hide(_ctx: usize, _now_ns: u64) {
    DRIVER.with_borrow(|driver| driver.as_ref().expect("driver").set_visible(false));
}

/// The end of a frame counts the window as drawn, so a handler that hides it inside a frame must win.
#[test]
fn an_animated_image_stops_when_a_handler_hides_the_page() {
    let (mut host, _image) = playing();
    DRIVER.set(Some(Rc::clone(host.driver())));
    let token = composition_target::add_rendering_handler(hide, 0);
    host.run_due(now(&host)).expect("frame");
    composition_target::remove_rendering_handler(token);
    DRIVER.take();
    assert!(!host.driver().is_visible());
    assert!(wakes(&mut host, 10) <= 1, "the image goes on while it is hidden");
}

#[test]
fn a_click_draws_one_frame() {
    let mut host = settled(&page());
    let mut mouse = host.mouse();
    mouse.press(&mut host, 20.0, 15.0).expect("press");
    assert!(next(&host).draw);
    let frames = host.driver().frames();
    host.run_until_idle().expect("idle");
    assert_eq!(next(&host), AT_REST);
    assert!(host.driver().frames() > frames);
}

/// Changes the width each time the viewport changes, so that layout never settles.
extern "C" fn grow(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let width = f64::from(UIElement::render_size(sender).width);
    set(sender, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width + 2.0));
}

#[test]
fn runaway_viewport_changes_draw_without_error_backoff() {
    let good = {
        let content = border(100.0);
        set(&content, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(1));
        settled(&content).pixels()
    };

    let content = border(100.0);
    // Centred: a wider element moves, and its viewport changes again.
    set(&content, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(1));
    let fault = UIElement::add_handler(
        &content,
        FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED,
        grow,
        std::ptr::null_mut(),
        None,
        false,
    );
    let mut host = HeadlessHost::new(200.0, 100.0, 1.0).expect("headless host");
    host.set_content(content.clone()).expect("content");
    let stops = uno_props::handler_nesting::stops();
    host.run_until_idle().expect("draw the last layout");
    assert_eq!(uno_props::handler_nesting::stops(), stops + 1);
    assert_eq!(host.driver().failures(), 0);
    assert!(host.driver().frames() > 0);

    assert!(UIElement::remove_handler(&content, fault));
    set(&content, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(100.0));
    assert!(next(&host).draw, "a normal change draws immediately");
    host.run_until_idle().expect("the next layout");
    assert!(host.pixels() == good, "the picture of a host without the loop");
    assert_eq!(uno_props::handler_nesting::stops(), stops + 1);
}

#[test]
fn a_frame_with_an_error_does_not_stop_the_next() {
    let panel = RelativePanel::create();
    let child = border(100.0);
    let children = Panel::children(&panel).expect("children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append");
    let mut host = settled(&panel);
    let good = host.pixels();
    set(&child, PROP_RELATIVEPANEL_LEFTOF, Value::Str("missing".into()));
    UIElement::invalidate_measure(&panel);
    let error = host.run_until_idle().expect_err("missing constraint target");
    assert!(matches!(error, HostError::Layout(LayoutError::RelativePanelNameNotFound)), "{error}");

    child.clear_value(PropertyIndex(PROP_RELATIVEPANEL_LEFTOF)).expect("repair");
    UIElement::invalidate_measure(&panel);
    let paused = next(&host);
    assert!(!paused.draw, "a pause comes first");
    let end = paused.wake_at_ns.expect("the end of the pause");
    assert!(host.driver().next(end).draw, "the frame is owed");
    let frames = host.driver().frames();
    host.run_due(end).expect("frame");
    assert_eq!(host.driver().frames(), frames + 1);
    assert!(host.pixels() == good, "the picture of a host without the error");
}

#[test]
fn run_due_draws_only_what_is_due() {
    let content = border(100.0);
    let mut host = settled(&content);
    let start = now(&host);
    let frames = host.driver().frames();
    assert_eq!(host.run_due(start + 100 * MS).expect("nothing due"), AT_REST);
    assert_eq!(host.driver().frames(), frames);

    let before = host.pixels();
    set(&content, PROP_UIELEMENT_OPACITY, Value::F64(0.5));
    assert_eq!(host.run_due(start + 200 * MS).expect("one frame"), AT_REST);
    assert_eq!(host.driver().frames(), frames + 1);
    assert!(host.pixels() != before, "the frame shows the change");

    assert_eq!(host.run_due(start + 300 * MS).expect("nothing due"), AT_REST);
    assert_eq!(host.driver().frames(), frames + 1);
}

/// The catalog draws its pictures with many hosts on one thread. A host that was dropped must not
/// leave the thread as if the Loaded events of the next one were scheduled already: the next page
/// would then load one step later, and its animations would show another time.
#[test]
fn a_dropped_host_leaves_the_next_one_its_loaded_events() {
    for round in 1..=2 {
        let mut host = settled(&page());
        host.set_content(StackPanel::create()).expect("content");
        assert_eq!(host.driver().queue().next_wake(), Some(0), "host {round}: Loaded is posted");
        host.run_until_idle().expect("idle");
    }
}
