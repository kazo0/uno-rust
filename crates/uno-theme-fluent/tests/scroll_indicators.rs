//! The scroll bars of a ScrollViewer with the default (auto-hiding) setting and the Fluent
//! template (CTRL-01, CTRL-02; plan 11-18). Every step is a pointer event that goes through the
//! host and its hit test. No test sets a visual state or `IndicatorMode`: only the ScrollViewer
//! makes its bars appear and go away. No upstream test covers this.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollViewer_Partial.cpp:2616-2715, 14560-14677
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.cs:1657-1765

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::scrolling::{ScrollBar, ScrollViewer};
use uno_element::{Control, FrameworkElement, Panel, UIElement, UIElementCollection};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_PRIMARY,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_CONTROL_ISENABLED, PROP_SCROLLBAR_INDICATORMODE, PROP_UIELEMENT_OPACITY};
use uno_props::{DependencyObject, PropertyChange, Value};

type Element = Strong<DependencyObject>;

/// `ScrollingIndicatorMode`.
const NONE: i64 = 0;
const TOUCH: i64 = 1;
const MOUSE: i64 = 2;

/// A point on the content, away from the bars, and one outside the ScrollViewer.
const CONTENT: (f64, f64) = (100.0, 150.0);
const OUTSIDE: (f64, f64) = (600.0, 150.0);

/// A 300x300 ScrollViewer in the top-left corner of an 800x600 window.
struct Page {
    host: HeadlessHost,
    page: Element,
    viewer: Element,
}

impl Page {
    /// `attributes` go to the ScrollViewer; `content` is the size of its content.
    fn new(attributes: &str, content: (u32, u32)) -> Page {
        let (width, height) = content;
        let (host, page) = support::load_page(
            &format!(
                r##"<Page xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"><Grid x:Name="Host">
    <ScrollViewer x:Name="Viewer" Width="300" Height="300" HorizontalAlignment="Left"
        VerticalAlignment="Top" {attributes}>
        <Border Width="{width}" Height="{height}" Background="#FF1493" /></ScrollViewer></Grid></Page>"##
            ),
            (800.0, 600.0),
        );
        let viewer = FrameworkElement::find_name(&page, "Viewer").expect("the ScrollViewer");
        Page { host, page, viewer }
    }

    fn tall() -> Page {
        Page::new("", (200, 2000))
    }

    fn part(&self, name: &str) -> Element {
        Control::get_template_child(&self.viewer, name).unwrap_or_else(|| panic!("no {name}"))
    }

    fn mode(&self) -> i64 {
        ScrollBar::indicator_mode(&self.part("VerticalScrollBar"))
    }

    fn offset(&self) -> f64 {
        ScrollViewer::vertical_offset(&self.viewer)
    }

    /// Lets `seconds` of host time pass.
    fn wait(&mut self, seconds: f64) {
        self.host.pump_frames((seconds * 60.0).round() as u32).expect("frames");
    }

    fn move_to(&mut self, (x, y): (f64, f64)) {
        self.host.mouse().move_to(&mut self.host, x, y).expect("move");
    }

    /// Sends an event of the hovering pointer `device`.
    fn send(&mut self, kind: InputKind, device: PointerDeviceKind, (x, y): (f64, f64)) {
        let event = InputEvent::new(kind, 0)
            .with_pointer(1, device, x, y)
            .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY);
        self.host.input(&event).expect("input");
    }

    /// Goes onto `name`, a part of the vertical bar, as a person does: to the place where it
    /// rests, then a little further once the bar is there. The bar expands under the pointer, so
    /// the centre is taken again.
    fn move_onto(&mut self, name: &str) -> (f64, f64) {
        let part = Control::get_template_child(&self.part("VerticalScrollBar"), name).expect("the part");
        let (x, y) = center(&part);
        self.move_to((x, y));
        self.wait(0.5);
        self.move_to((x, y + 1.0));
        self.wait(1.0);
        center(&part)
    }

    /// The bar is there now, and gone 2.1 s later.
    fn expect_the_bar_to_hide(&mut self) {
        assert_eq!(self.mode(), MOUSE, "the bar is still there");
        self.wait(2.1);
        assert_eq!(self.mode(), NONE, "the bar is gone after 2.1 s");
    }
}

fn center(element: &Element) -> (f64, f64) {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    assert!(size.width > 0.0 && size.height > 0.0, "the element has a size: {size:?}");
    (matrix.offset_x + f64::from(size.width) / 2.0, matrix.offset_y + f64::from(size.height) / 2.0)
}

/// The seconds until the core wants its next frame: `Some(0.0)` for "now", `None` for never.
fn next_frame_in() -> Option<f64> {
    let now = DispatcherQueue::get_for_current_thread().and_then(|queue| queue.now_ns()).expect("the host time");
    uno_anim::time_manager::next_tick_ns().map(|at| at.saturating_sub(now) as f64 / 1e9)
}

thread_local! {
    /// The watched bar and every value its `IndicatorMode` got.
    static WATCHED: RefCell<Option<Element>> = const { RefCell::new(None) };
    static MODES: RefCell<Vec<i64>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_mode(_: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    let mode = WATCHED.with_borrow(|bar| ScrollBar::indicator_mode(bar.as_ref().expect("a watched bar")));
    MODES.with_borrow_mut(|modes| modes.push(mode));
}

fn watch(page: &Page) {
    let bar = page.part("VerticalScrollBar");
    let property = PropertyIndex(PROP_SCROLLBAR_INDICATORMODE);
    bar.register_property_changed_callback(property, record_mode, std::ptr::null_mut());
    WATCHED.set(Some(bar));
}

// ---- The mouse uses the bar ----

fn drag_the_thumb(page: &mut Page) {
    let (x, y) = page.move_onto("VerticalThumb");
    page.host.mouse().drag(&mut page.host, (x, y), (x, y + 100.0)).expect("drag");
    page.wait(0.5);
    assert!(page.offset() > 100.0, "the drag scrolled to {}", page.offset());
}

#[test]
fn dragging_the_thumb_scrolls() {
    drag_the_thumb(&mut Page::tall());
}

#[test]
fn pressing_the_arrow_scrolls() {
    let mut page = Page::tall();
    let (x, y) = page.move_onto("VerticalSmallIncrease");
    page.host.mouse().tap(&mut page.host, x, y).expect("click");
    page.wait(0.5);
    assert!(page.offset() > 0.0, "the arrow scrolls");
}

#[test]
fn the_thumb_can_be_dragged_and_the_bar_hides_when_animations_are_off() {
    ScrollBar::set_animations_enabled(false);
    let mut page = Page::tall();
    drag_the_thumb(&mut page);
    page.move_to(CONTENT);
    page.expect_the_bar_to_hide();
}

// ---- Show and hide ----

#[test]
fn a_move_shows_the_bar_for_two_seconds() {
    let mut page = Page::tall();
    assert_eq!(page.mode(), NONE, "a page starts without the bar");
    page.move_to(CONTENT);
    page.wait(0.1);
    assert_eq!(page.mode(), MOUSE, "a move shows the bar");
    page.wait(1.8);
    assert_eq!(page.mode(), MOUSE, "after 1.9 s");
    page.wait(0.2);
    assert_eq!(page.mode(), NONE, "after 2.1 s");
}

#[test]
fn the_bar_stays_without_a_gap_while_the_mouse_moves() {
    let mut page = Page::tall();
    watch(&page);
    for step in 0..10 {
        page.move_to((CONTENT.0 + f64::from(step), CONTENT.1));
        page.wait(1.0);
    }
    let modes = MODES.take();
    assert!(!modes.is_empty() && modes.iter().all(|mode| *mode == MOUSE), "IndicatorMode was {modes:?}");
}

fn rest_on_the_bar() -> Page {
    let mut page = Page::tall();
    page.move_onto("VerticalThumb");
    page.wait(5.0);
    assert_eq!(page.mode(), MOUSE, "the bar stays while the pointer rests on it");
    page
}

#[test]
fn the_bar_stays_under_the_pointer_and_hides_when_it_goes_to_the_content() {
    let mut page = rest_on_the_bar();
    page.move_to(CONTENT);
    page.expect_the_bar_to_hide();
}

#[test]
fn the_bar_hides_when_the_pointer_leaves_the_scroll_viewer_across_it() {
    let mut page = rest_on_the_bar();
    page.move_to(OUTSIDE);
    page.expect_the_bar_to_hide();
}

#[test]
fn the_bar_hides_when_the_pointer_leaves_the_window() {
    let mut page = rest_on_the_bar();
    page.send(InputKind::PointerLeave, PointerDeviceKind::Mouse, (-1.0, 150.0));
    page.expect_the_bar_to_hide();
}

#[test]
fn the_bar_stays_while_its_thumb_is_held_outside_the_scroll_viewer() {
    let mut page = Page::tall();
    let (x, y) = page.move_onto("VerticalThumb");
    let mut mouse = page.host.mouse();
    mouse.press(&mut page.host, x, y).expect("press");
    mouse.move_to(&mut page.host, OUTSIDE.0, OUTSIDE.1).expect("move");
    page.wait(5.0);
    assert!(page.offset() > 0.0, "the drag scrolls");
    assert_eq!(page.mode(), MOUSE, "the bar stays during the drag");
    mouse.release(&mut page.host).expect("release");
    page.expect_the_bar_to_hide();
}

/// The end of a drag starts the hide. A second press must stop it, or the thumb would go away under
/// the pressed button.
#[test]
fn the_bar_stays_while_its_thumb_is_pressed_again_without_a_move() {
    let mut page = Page::tall();
    let (x, y) = page.move_onto("VerticalThumb");
    let mut mouse = page.host.mouse();
    mouse.tap(&mut page.host, x, y).expect("click");
    page.wait(1.0);
    mouse.press(&mut page.host, x, y).expect("press");
    page.wait(3.0);
    assert_eq!(page.mode(), MOUSE, "the bar stays under the button");
    mouse.release(&mut page.host).expect("release");
    page.expect_the_bar_to_hide();
}

/// The scroll replays the last move after its frame, and the mouse did not move.
#[test]
fn a_scroll_under_a_resting_mouse_does_not_show_the_bar() {
    let mut page = Page::tall();
    page.move_to(CONTENT);
    page.wait(3.0);
    watch(&page);
    ScrollViewer::change_view_with_animation(&page.viewer, None, Some(500.0), None, true).expect("finite");
    page.wait(1.0);
    assert_eq!(page.offset(), 500.0);
    assert_eq!((page.mode(), MODES.take()), (NONE, vec![]));
}

#[test]
fn the_wheel_shows_the_mouse_indicator() {
    let mut page = Page::tall();
    let mut wheel = InputEvent::new(InputKind::PointerWheel, 0)
        .with_pointer(1, PointerDeviceKind::Mouse, CONTENT.0, CONTENT.1)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY);
    wheel = wheel.with_wheel_delta(-120);
    page.host.input(&wheel).expect("wheel");
    page.wait(0.5);
    assert!(page.offset() > 0.0, "the wheel scrolls");
    page.expect_the_bar_to_hide();
}

#[test]
fn a_hovering_pen_shows_the_mouse_indicator() {
    let mut page = Page::tall();
    page.send(InputKind::PointerMove, PointerDeviceKind::Pen, CONTENT);
    page.wait(0.1);
    page.expect_the_bar_to_hide();
}

// ---- Touch ----

#[test]
fn a_finger_pan_shows_the_touch_indicator_only() {
    let mut page = Page::tall();
    watch(&page);
    let mut finger = page.host.finger();
    finger.press(&mut page.host, 100.0, 280.0).expect("press");
    for step in 1..=120 {
        finger.move_to(&mut page.host, 100.0, 280.0 - 2.0 * f64::from(step)).expect("pan");
        page.wait(1.0 / 60.0);
    }
    assert!(page.offset() > 100.0, "the pan scrolls");
    assert_eq!(MODES.with_borrow(Vec::clone), [TOUCH], "during a pan of 2 s");

    finger.release(&mut page.host).expect("release");
    let mut frames = 0;
    while ScrollViewer::is_in_manipulation(&page.viewer) {
        page.wait(1.0 / 60.0);
        frames += 1;
        assert!(frames < 600, "the fling ends");
    }
    page.wait(0.4);
    assert_eq!(page.mode(), TOUCH, "0.4 s after the end of the scrolling");
    page.wait(0.2);
    assert_eq!(MODES.take(), [TOUCH, NONE], "0.6 s after the end of the scrolling");
}

#[test]
fn a_finger_that_does_not_pan_shows_nothing() {
    let mut page = Page::tall();
    watch(&page);
    page.host.finger().tap(&mut page.host, CONTENT.0, CONTENT.1).expect("tap");
    page.wait(1.0);
    assert_eq!(MODES.take(), []);
}

// ---- Nothing to show ----

fn set_enabled(page: &Page, enabled: bool) {
    let property = PropertyIndex(PROP_CONTROL_ISENABLED);
    page.viewer.set_value(property, Value::Bool(enabled)).expect("IsEnabled");
}

#[test]
fn a_disabled_scroll_viewer_shows_nothing() {
    let mut page = Page::tall();
    set_enabled(&page, false);
    watch(&page);
    page.move_to(CONTENT);
    page.wait(1.0);
    assert_eq!(MODES.take(), []);
}

/// The pointer rests on the bar, which would keep it there.
#[test]
fn disabling_a_scroll_viewer_hides_its_bar() {
    let mut page = Page::tall();
    page.move_onto("VerticalThumb");
    set_enabled(&page, false);
    page.expect_the_bar_to_hide();
}

#[test]
fn content_that_fits_shows_nothing() {
    for attributes in ["", r#"VerticalScrollBarVisibility="Visible""#] {
        let mut page = Page::new(attributes, (200, 200));
        watch(&page);
        page.move_to(CONTENT);
        page.wait(1.0);
        assert_eq!(MODES.take(), [], "{attributes}");
    }
}

// ---- Both bars ----

#[test]
fn the_separator_shows_while_the_pointer_is_on_one_of_two_bars() {
    let mut page = Page::new(r#"HorizontalScrollBarVisibility="Auto""#, (2000, 2000));
    let opacity = |page: &Page| page.part("ScrollBarSeparator").get_value(PropertyIndex(PROP_UIELEMENT_OPACITY));
    page.move_onto("VerticalThumb");
    assert_eq!(page.mode(), MOUSE);
    assert_eq!(ScrollBar::indicator_mode(&page.part("HorizontalScrollBar")), MOUSE);
    assert_eq!(opacity(&page), Value::F64(1.0));
    page.move_to(CONTENT);
    page.expect_the_bar_to_hide();
    assert_eq!(ScrollBar::indicator_mode(&page.part("HorizontalScrollBar")), NONE);
    page.wait(1.0);
    assert_eq!(opacity(&page), Value::F64(0.0));
}

// ---- Idle and lifetime (T-11-36) ----

/// 60 more frames change nothing, and the core asks for none of them.
fn expect_idle(page: &mut Page) {
    let (mode, pixels) = (page.mode(), page.host.pixels());
    watch(page);
    for _ in 0..60 {
        page.wait(1.0 / 60.0);
        assert_eq!(next_frame_in(), None);
    }
    assert_eq!((page.mode(), MODES.take()), (mode, vec![]));
    assert!(page.host.pixels() == pixels, "the frames are equal");
}

#[test]
fn a_scroll_viewer_is_idle_after_its_bar_has_hidden() {
    let mut page = Page::tall();
    page.move_to(CONTENT);
    page.wait(3.0);
    expect_idle(&mut page);
}

#[test]
fn a_scroll_viewer_is_idle_while_the_pointer_rests_on_its_bar() {
    expect_idle(&mut rest_on_the_bar());
}

/// Between a move and the hide the core needs one frame: the one that hides the bar.
#[test]
fn the_wait_before_the_hide_is_one_deadline() {
    let mut page = Page::tall();
    page.move_to(CONTENT);
    page.wait(1.0);
    for waited in [1.0, 1.5] {
        let next = next_frame_in().expect("a deadline");
        assert!((next - (2.0 - waited)).abs() < 0.05, "{next} s after waiting {waited} s");
        page.wait(0.5);
    }
}

#[test]
fn an_unloaded_scroll_viewer_leaves_nothing_behind() {
    let mut page = Page::tall();
    let grid = FrameworkElement::find_name(&page.page, "Host").expect("the Grid");
    let children = Panel::children(&grid).expect("its children");
    page.move_onto("VerticalThumb");
    assert_eq!(page.mode(), MOUSE);
    let viewer = Value::Object(page.viewer.clone());
    assert!(UIElementCollection::remove(&children, &viewer), "removed");
    page.wait(0.1);
    assert_eq!(page.mode(), NONE, "unloading hides the bar at once");
    // The `NoIndicator` state of the ScrollBar's own template lasts 0.167 s.
    page.wait(0.2);
    assert_eq!(next_frame_in(), None);

    UIElementCollection::append(&children, viewer).expect("put back");
    page.wait(0.1);
    assert_eq!(page.mode(), NONE, "it comes back without its bar");
    page.move_to(CONTENT);
    page.wait(0.1);
    assert_eq!(page.mode(), MOUSE, "a move shows it again");

    // The page goes away while the bar waits to hide.
    let weak = page.viewer.downgrade();
    drop((children, grid));
    let Page { mut host, page, viewer } = page;
    drop((page, viewer));
    host.set_content(uno_element::Grid::create()).expect("another page");
    host.pump_frames(6).expect("frames");
    assert!(weak.upgrade().is_none(), "the ScrollViewer is gone");
    // The ScrollBar's own storyboards end within 1 s; the 2 s of the ScrollViewer's would not.
    host.pump_frames(54).expect("frames");
    assert_eq!(next_frame_in(), None);
}
