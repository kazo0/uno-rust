//! ScrollViewer (LAYT-05, CTRL-01): Uno's managed ScrollViewer and ScrollContentPresenter with
//! wheel scrolling through `window_input` and `CompositionTarget.Rendering` pump time, and the
//! ported Uno `Given_ScrollViewer` rows.
//!
//! The ScrollViewer template here is a code-built copy of the Fluent one's layout (a `Root`
//! Border over a 2x2 Grid with the `ScrollContentPresenter` spanning it): uno-element cannot load
//! the Fluent corpus. The real Fluent style is exercised by
//! `crates/uno-theme-fluent/tests/template_contract.rs`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollContentPresenter/ScrollContentPresenter.Managed.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs

mod support;
#[path = "support/view_events.rs"]
mod view_events;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::scrolling::{ScrollBar, ScrollEventArgs, ScrollEventType, ScrollViewer, ScrollViewerViewChangedEventArgs};
use uno_element::{
    Border, ColumnDefinition, ColumnDefinitionCollection, ContentControl, Control, ControlTemplate, EventIndex, FocusState, Grid,
    ItemsControl, PointerRoutedEventArgs, RoutedEventArgs, ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory,
    TextBlock, UIElement, prepare_frame, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_COLUMNDEFINITION_WIDTH, PROP_CONTROL_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_GRID_COLUMN, PROP_SCROLLVIEWER_COMPUTEDHORIZONTALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_EXTENTHEIGHT, PROP_SCROLLVIEWER_EXTENTWIDTH, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_VERTICALSCROLLMODE, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE, PROP_SCROLLVIEWER_VIEWPORTHEIGHT, PROP_SCROLLVIEWER_VIEWPORTWIDTH,
    PROP_STACKPANEL_ORIENTATION, PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_TEXT, PROP_UIELEMENT_USELAYOUTROUNDING,
    PROP_UIELEMENT_VISIBILITY, TYPE_SCROLLVIEWER,
};
use uno_meta::tables::{
    EVENT_SCROLLBAR_SCROLL, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_POINTERCANCELED, EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED, EVENT_UIELEMENT_POINTERPRESSED,
    EVENT_UIELEMENT_POINTERRELEASED, PROP_SCROLLVIEWER_ISHORIZONTALRAILENABLED, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED,
    PROP_SCROLLBAR_ORIENTATION, PROP_SCROLLVIEWER_ISVERTICALRAILENABLED,
};
use uno_props::{DependencyObject, PropertyError, SolidColorBrush, StructValue, Value};
use uno_types::{GridLength, GridUnitType, SizeF, Thickness};

const TS: u64 = 1_000_000;
/// One 60 Hz frame of pump time.
const FRAME_NS: u64 = 16_666_667;

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("property");
}

fn brush(color: &str) -> Value {
    Value::Object(SolidColorBrush::from_string(color).expect("brush"))
}

/// The Fluent template's layout: `Root` > Grid > `ScrollContentPresenter`.
fn scroll_viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("Root", &root).expect("Root");
    let grid = Grid::create();
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    support::append_child(&grid, &presenter);
    Border::set_child(&root, Some(&grid)).expect("child");
    root
}

/// A ScrollViewer with the code-built template (`factory`) hosting `content`.
fn templated_with(factory: fn(&mut TemplateContext) -> Strong<DependencyObject>, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let sv = ScrollViewer::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(factory));
    Control::set_template(&sv, Some(&template)).expect("template");
    ContentControl::set_content(&sv, Value::Object(content.clone())).expect("content");
    sv
}

fn templated(content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    templated_with(scroll_viewer_template, content)
}

/// Sets `Width`/`Height` when they are not `NaN`.
fn size(element: &DependencyObject, width: f64, height: f64) {
    if !width.is_nan() {
        set(element, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    }
    if !height.is_nan() {
        set(element, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(height));
    }
}

/// `HorizontalAlignment`/`VerticalAlignment` (Left/Top 0, Center 1, Stretch 3).
fn align(element: &DependencyObject, horizontal: i64, vertical: i64) {
    set(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(horizontal));
    set(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(vertical));
}

/// A templated ScrollViewer of the given size at the window's top-left corner.
fn scroll_viewer(width: f64, height: f64, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let sv = templated(content);
    size(&sv, width, height);
    align(&sv, 0, 0);
    sv
}

/// A hit-testable Border of the given size (`NaN` leaves the axis unset).
fn tall_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set(&border, PROP_BORDER_BACKGROUND, brush("#FFFF1493"));
    size(&border, width, height);
    border
}

fn load(content: &Strong<DependencyObject>) -> support::TestRoot {
    let root = support::TestRoot::new(SizeF { width: 800.0, height: 800.0 }, 1.0);
    root.set_content(content);
    root.layout().expect("layout");
    root.pump();
    root
}

fn wheel(root: &support::TestRoot, x: f64, y: f64, delta: i32, modifiers: u32) {
    let event = support::pointer_event(InputKind::PointerWheel, 1, PointerDeviceKind::Mouse, x, y, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE)
        .with_modifiers(modifiers)
        .with_wheel_delta(delta);
    send(root, event);
}

fn send(root: &support::TestRoot, event: InputEvent<'_>) {
    window_input(&root.content_root(), &event).expect("valid input event");
}

/// Runs 60 Hz frames from `*now` (pump time, then the dispatcher) until no wheel motion runs and
/// no work is posted. Returns the number of frames.
fn run_frames(root: &support::TestRoot, now: &mut u64, scroll_viewers: &[&Strong<DependencyObject>]) -> usize {
    let mut frames = 0;
    loop {
        *now += FRAME_NS;
        prepare_frame(&root.content_root(), *now).expect("frame");
        root.pump_at(*now);
        frames += 1;
        let running = scroll_viewers.iter().any(|sv| ScrollViewer::is_wheel_motion_running(sv));
        if !running && !root.has_posted_work() {
            return frames;
        }
        assert!(frames < 600, "the wheel motion never settled");
    }
}

thread_local! {
    static VIEW_CHANGED: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_view_changed(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let payload = args.payload::<ScrollViewerViewChangedEventArgs>().expect("ViewChanged args");
    VIEW_CHANGED.with(|log| log.borrow_mut().push(payload.is_intermediate));
}

fn record(sv: &Strong<DependencyObject>) {
    VIEW_CHANGED.with(|log| log.borrow_mut().clear());
    UIElement::add_handler(sv, ScrollViewer::VIEW_CHANGED, record_view_changed, std::ptr::null_mut(), None, false);
}

fn view_changed() -> Vec<bool> {
    VIEW_CHANGED.with(|log| log.borrow().clone())
}

fn get_f64(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        other => panic!("not a double: {other:?}"),
    }
}

// ---- Task 1 tracer ----

/// One notch over a 200 px ScrollViewer on 1,000 px content scrolls 15% of the viewport (30 px)
/// on pump time and ends with a final `ViewChanged`.
#[test]
fn tracer_wheel_notch_scrolls_content_and_raises_final_view_changed() {
    let content = tall_border(180.0, 1000.0);
    let sv = scroll_viewer(200.0, 200.0, &content);
    let root = load(&sv);
    record(&sv);

    assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_VIEWPORTHEIGHT), 200.0);
    assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTHEIGHT), 1000.0);
    assert_eq!(ScrollViewer::scrollable_height(&sv), 800.0);

    wheel(&root, 100.0, 100.0, -120, 0);
    assert!(ScrollViewer::is_wheel_motion_running(&sv), "the notch starts the wheel motion");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0, "nothing moves before a frame");

    let mut now = 0;
    let frames = run_frames(&root, &mut now, &[&sv]);
    assert!(frames <= 16, "the 220 ms curve settles within its frames ({frames})");

    assert_eq!(ScrollViewer::vertical_offset(&sv), 30.0);
    let presenter = ScrollViewer::presenter(&sv).expect("presenter");
    assert_eq!(ScrollContentPresenter::vertical_offset(&presenter), 30.0, "the layout half arranged at the offset");
    assert_eq!(UIElement::layout_offset(&content).y, -30.0, "the content is arranged at -offset");
    let log = view_changed();
    assert_eq!(log.last(), Some(&false), "the motion ends with a final ViewChanged: {log:?}");
    assert!(log[..log.len() - 1].iter().all(|intermediate| *intermediate), "{log:?}");
    assert!(!ScrollViewer::is_wheel_motion_running(&sv), "the Rendering subscription ended (T-07-09)");
}

// ---- Touch (07-40) ----

/// A touch contact event at `ts_ms` of input time.
fn touch(kind: InputKind, x: f64, y: f64, ts_ms: f64) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if kind != InputKind::PointerUp {
        flags |= UNO_INPUT_FLAG_IN_CONTACT;
    }
    let event = InputEvent::new(kind, (ts_ms * 1_000_000.0) as u64)
        .with_pointer(1, PointerDeviceKind::Touch, x, y)
        .with_flags(flags);
    if kind == InputKind::PointerUp { event } else { event.with_pressure(1.0) }
}

/// A finger drag along `(x, from_y)` to `(x, to_y)` in `steps` moves, timed
/// `(start_ms, step_ms, rest_ms)`: pressed at `start_ms`, moves `step_ms` apart, lifted at the
/// last position `rest_ms` after the last move. Returns the release time.
fn drag(root: &support::TestRoot, (x, from_y, to_y): (f64, f64, f64), steps: u32, (start_ms, step_ms, rest_ms): (f64, f64, f64)) -> f64 {
    send(root, touch(InputKind::PointerDown, x, from_y, start_ms));
    for i in 1..=steps {
        let y = from_y + (to_y - from_y) * f64::from(i) / f64::from(steps);
        send(root, touch(InputKind::PointerMove, x, y, start_ms + step_ms * f64::from(i)));
    }
    let release = start_ms + step_ms * f64::from(steps) + rest_ms;
    send(root, touch(InputKind::PointerUp, x, to_y, release));
    release
}

/// Runs 60 Hz frames until no fling, wheel motion or posted work is left; returns the count.
fn settle(root: &support::TestRoot, now: &mut u64, sv: &Strong<DependencyObject>) -> usize {
    let mut count = 0;
    loop {
        frames(root, now, 1);
        count += 1;
        if !ScrollViewer::is_fling_running(sv) && !ScrollViewer::is_wheel_motion_running(sv) && !root.has_posted_work() {
            return count;
        }
        assert!(count < 1200, "the motion never settled");
    }
}

/// Tracer (07-40 Task 1): a 100 px finger drag (past the start threshold) over a 200 px ScrollViewer on 1,000 px content
/// moves `VerticalOffset` by 100 through `window_input` and the direct-manipulation seam; a
/// fast flick then coasts on pump time to `ScrollableHeight` and ends its Rendering subscription.
#[test]
fn tracer_touch_drag_scrolls_and_flick_coasts_to_the_extent() {
    let content = tall_border(180.0, 1000.0);
    let sv = scroll_viewer(200.0, 200.0, &content);
    let root = load(&sv);
    record(&sv);
    let mut now = 0;

    // Slow drag, resting before the lift: no fling. The first 10 px are the touch start
    // threshold, absorbed rather than replayed as a delta (Uno #20473), so 110 px of finger
    // travel scroll 100 px.
    drag(&root, (100.0, 190.0, 80.0), 22, (1000.0, 16.0, 100.0));
    settle(&root, &mut now, &sv);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 100.0, "the drag moved the content with the finger");
    assert_eq!(UIElement::layout_offset(&content).y, -100.0);
    assert_eq!(view_changed().last(), Some(&false), "the drag ends with a final ViewChanged");
    assert!(!ScrollViewer::is_fling_running(&sv));

    // Fast flick upwards: 150 px in 40 ms, lifted at once.
    drag(&root, (100.0, 190.0, 40.0), 5, (3000.0, 8.0, 0.0));
    assert!(ScrollViewer::is_fling_running(&sv), "the flick launches a fling");
    let at_release = ScrollViewer::vertical_offset(&sv);
    let count = settle(&root, &mut now, &sv);
    assert!(count > 2, "the fling coasts over several frames ({count})");
    assert!(at_release < 800.0);
    assert_eq!(ScrollViewer::vertical_offset(&sv), ScrollViewer::scrollable_height(&sv), "the fling stops at the extent");
    assert_eq!(view_changed().last(), Some(&false));
    assert!(!ScrollViewer::is_fling_running(&sv), "the fling's Rendering subscription ended (T-07-43)");
    assert!(!ScrollViewer::is_in_manipulation(&sv));
}

// ---- Keyboard and ChangeView (07-40 Task 2) ----

const VK_PAGE_UP: u32 = 33;
const VK_PAGE_DOWN: u32 = 34;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;
const VK_LEFT: u32 = 37;
const VK_UP: u32 = 38;
const VK_RIGHT: u32 = 39;
const VK_DOWN: u32 = 40;

/// Sends KeyDown then KeyUp for `key`; returns whether the KeyDown was handled.
fn press(root: &support::TestRoot, key: u32) -> bool {
    let down = window_input(&root.content_root(), &InputEvent::new(InputKind::KeyDown, TS).with_key(key, 0, 1))
        .expect("valid key event");
    window_input(&root.content_root(), &InputEvent::new(InputKind::KeyUp, TS).with_key(key, 0, 1)).expect("valid key event");
    root.pump();
    down.handled
}

/// Upstream's keyboard fixture: a `width` x `height` Border hosting a ScrollViewer (both scroll
/// modes enabled, horizontal bar visible) over a 2,000 px Border whose child (an ItemsControl,
/// any focusable element) has focus.
fn keyboard_fixture(width: f64, height: f64) -> (support::TestRoot, Strong<DependencyObject>) {
    let items = ItemsControl::create();
    let content = tall_border(2000.0, 2000.0);
    Border::set_child(&content, Some(&items)).expect("child");
    let sv = templated(&content);
    scroll_settings(&sv, SCROLL_BAR_VISIBLE, SCROLL_MODE_ENABLED, SCROLL_BAR_AUTO, SCROLL_MODE_ENABLED);
    let host = Border::create();
    size(&host, width, height);
    align(&host, 0, 0);
    Border::set_child(&host, Some(&sv)).expect("child");
    let root = load(&host);
    assert!(UIElement::focus(&items, FocusState::Programmatic), "the ItemsControl takes focus");
    root.pump();
    (root, sv)
}

/// End jumps to the end, PageDown moves one viewport, Home back to the top.
#[test]
fn keyboard_end_page_down_and_home() {
    let (root, sv) = keyboard_fixture(175.0, 175.0);
    assert!(press(&root, VK_END));
    assert_eq!(ScrollViewer::vertical_offset(&sv), ScrollViewer::scrollable_height(&sv));
    assert!(press(&root, VK_HOME));
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0);
    assert!(press(&root, VK_PAGE_DOWN));
    assert_eq!(ScrollViewer::vertical_offset(&sv), 175.0, "one viewport");
}

/// ChangeView beyond the extent clamps to `ScrollableHeight` and reports the clamp (Uno's
/// `Set` returns `success = false` for a clamped request); an in-range one returns true.
#[test]
fn change_view_clamps_to_the_scrollable_range() {
    let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 1000.0));
    let root = load(&sv);
    assert_eq!(ScrollViewer::change_view_with_animation(&sv, None, Some(5000.0), None, true), Ok(false));
    root.pump();
    assert_eq!(ScrollViewer::vertical_offset(&sv), 800.0);
    assert_eq!(ScrollViewer::change_view_with_animation(&sv, None, Some(-10.0), None, true), Ok(false));
    root.pump();
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0);
    assert_eq!(ScrollViewer::change_view_with_animation(&sv, None, Some(300.0), None, true), Ok(true));
    assert_eq!(ScrollViewer::change_view_with_animation(&sv, None, Some(300.0), None, true), Ok(false), "no change");
}

/// `disableAnimation` applies the offset at once, with one final ViewChanged and no frame.
#[test]
fn change_view_without_animation_applies_at_once() {
    let content = tall_border(180.0, 1000.0);
    let sv = scroll_viewer(200.0, 200.0, &content);
    let root = load(&sv);
    record(&sv);
    ScrollViewer::scroll_to_vertical_offset(&sv, 250.0).expect("finite");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 250.0);
    assert_eq!(view_changed(), [false]);
    assert!(!ScrollViewer::is_in_manipulation(&sv));
    root.layout().expect("layout");
    assert_eq!(UIElement::layout_offset(&content).y, -250.0);
}

/// Non-finite ChangeView/ScrollTo* arguments are rejected and never stored (T-07-08).
#[test]
fn change_view_rejects_non_finite_arguments() {
    let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 1000.0));
    let root = load(&sv);
    ScrollViewer::scroll_to_vertical_offset(&sv, 100.0).expect("finite");
    root.pump();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(ScrollViewer::change_view(&sv, None, Some(bad), None), Err(PropertyError::InvalidValue));
        assert_eq!(ScrollViewer::scroll_to_horizontal_offset(&sv, bad), Err(PropertyError::InvalidValue));
    }
    assert_eq!(ScrollViewer::change_view(&sv, None, Some(10.0), Some(f32::NAN)), Err(PropertyError::InvalidValue));
    assert_eq!(
        sv.set_value(PropertyIndex(uno_meta::tables::PROP_SCROLLVIEWER_MINZOOMFACTOR), Value::F64(f64::NAN)),
        Err(PropertyError::InvalidValue)
    );
    let mut now = 0;
    frames(&root, &mut now, 30);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 100.0, "the rejected calls changed nothing");
    assert_eq!(ScrollViewer::requested_zoom_factor(&sv), None);
}

/// An animated ChangeView eases on pump time, raises intermediate ViewChanged and ends on the
/// target with a final one; the zoom argument is stored for 07-19.
#[test]
fn change_view_animated_runs_on_pump_time() {
    let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 2000.0));
    let root = load(&sv);
    record(&sv);
    assert_eq!(ScrollViewer::change_view(&sv, None, Some(1500.0), Some(1.0)), Ok(true));
    assert_eq!(ScrollViewer::requested_zoom_factor(&sv), Some(1.0));
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0, "nothing moves before a frame");
    assert!(ScrollViewer::is_in_manipulation(&sv));
    let mut now = 0;
    let mut count = 0;
    while !view_changed().contains(&false) {
        frames(&root, &mut now, 1);
        count += 1;
        assert!(count < 60, "the animation never ended");
    }
    // 475 ms at 60 Hz.
    assert!((28..=30).contains(&count), "{count} frames");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 1500.0);
    assert!(!ScrollViewer::is_in_manipulation(&sv));
}

// ---- Given_ScrollViewer rows ----

const SHIFT: u32 = 0x4;
const SCROLL_MODE_DISABLED: i64 = 0;
const SCROLL_MODE_ENABLED: i64 = 1;
const SCROLL_MODE_AUTO: i64 = 2;
const SCROLL_BAR_DISABLED: i64 = 0;
const SCROLL_BAR_AUTO: i64 = 1;
const SCROLL_BAR_VISIBLE: i64 = 3;

fn scroll_settings(sv: &DependencyObject, h_visibility: i64, h_mode: i64, v_visibility: i64, v_mode: i64) {
    set(sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(h_visibility));
    set(sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(h_mode));
    set(sv, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(v_visibility));
    set(sv, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(v_mode));
}

fn stack_panel(horizontal: bool, children: &[&Strong<DependencyObject>]) -> Strong<DependencyObject> {
    let panel = StackPanel::create();
    if horizontal {
        set(&panel, PROP_STACKPANEL_ORIENTATION, Value::Enum(1));
    }
    for child in children {
        support::append_child(&panel, child);
    }
    panel
}

fn text_block(text: &str, font_size: Option<f64>) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    set(&block, PROP_TEXTBLOCK_TEXT, Value::Str(text.into()));
    if let Some(font_size) = font_size {
        set(&block, PROP_TEXTBLOCK_FONTSIZE, Value::F64(font_size));
    }
    block
}

fn margin(element: &DependencyObject, left: f64, top: f64, right: f64, bottom: f64) {
    set(
        element,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Value::Struct(StructValue::Thickness(Thickness { left, top, right, bottom })),
    );
}

/// Runs `count` 60 Hz frames (pump time, then the dispatcher).
fn frames(root: &support::TestRoot, now: &mut u64, count: usize) {
    for _ in 0..count {
        *now += FRAME_NS;
        prepare_frame(&root.content_root(), *now).expect("frame");
        root.pump_at(*now);
    }
}

fn center(element: &Strong<DependencyObject>) -> (f64, f64) {
    let bounds = UIElement::transform_to_visual(element, None);
    let render = UIElement::render_size(element);
    (
        bounds.offset_x + f64::from(render.width) / 2.0,
        bounds.offset_y + f64::from(render.height) / 2.0,
    )
}

/// A vertical wheel over a ScrollViewer that may only scroll horizontally (and whose content
/// does not overflow) moves neither offset.
#[test]
fn when_wheel_changed_only_horizontally_scrollable() {
    support::install_committed_fonts();
    let content = stack_panel(true, &[&text_block("Hello, Uno platform!", Some(40.0))]);
    let sv = scroll_viewer(400.0, 300.0, &content);
    scroll_settings(&sv, SCROLL_BAR_VISIBLE, SCROLL_MODE_ENABLED, 3, SCROLL_MODE_DISABLED);
    let root = load(&sv);
    let presenter = ScrollViewer::presenter(&sv).expect("presenter");
    assert_eq!(ScrollContentPresenter::horizontal_offset(&presenter), 0.0);

    let mut now = 0;
    wheel(&root, 200.0, 150.0, -120, 0);
    run_frames(&root, &mut now, &[&sv]);
    assert_eq!(ScrollContentPresenter::horizontal_offset(&presenter), 0.0);
    assert_eq!(ScrollContentPresenter::vertical_offset(&presenter), 0.0);

    wheel(&root, 200.0, 150.0, 120, 0);
    run_frames(&root, &mut now, &[&sv]);
    assert_eq!(ScrollContentPresenter::horizontal_offset(&presenter), 0.0);
    assert_eq!(ScrollContentPresenter::vertical_offset(&presenter), 0.0);
}

/// The inner ScrollViewer takes the notches while it has room; once its motion is destined for
/// the end, the notches bubble to the outer one. The upstream inner content is a Button and the
/// outer items Rectangles; here they are Borders with a background (same sizes).
#[test]
fn when_nested_scroll_viewers_wheel_changed() {
    let inner_content = tall_border(f64::NAN, 100.0);
    let inner = templated(&inner_content);
    size(&inner, f64::NAN, 20.0);
    let top = tall_border(200.0, 100.0);
    let bottom = tall_border(200.0, 100.0);
    let outer = scroll_viewer(f64::NAN, 150.0, &stack_panel(false, &[&top, &inner, &bottom]));
    let root = load(&outer);
    let (x, y) = center(&inner);

    let mut now = 0;
    for _ in 0..5 {
        wheel(&root, x, y, -10, 0);
    }
    run_frames(&root, &mut now, &[&inner, &outer]);
    assert_eq!(ScrollViewer::vertical_offset(&outer), 0.0);
    assert!(ScrollViewer::vertical_offset(&inner) > 0.0, "Inner Vertical Offset is not greater than 0");

    // A notch scrolls 15% of the 20px inner viewport, so it takes many to saturate it before chaining.
    for _ in 0..40 {
        wheel(&root, x, y, -300, 0);
    }
    run_frames(&root, &mut now, &[&inner, &outer]);
    let expected = ScrollViewer::scrollable_height(&outer) / 2.0;
    assert!(
        ScrollViewer::vertical_offset(&outer) > expected,
        "Outer Vertical Offset ({}) is not greater than outer.ScrollableHeight/2 ({expected})",
        ScrollViewer::vertical_offset(&outer)
    );
    assert_eq!(ScrollViewer::vertical_offset(&inner), ScrollViewer::scrollable_height(&inner));
}

/// Notches 50 ms apart feed the motion in flight: the drawn position never reverses, and an
/// opposite notch takes effect.
#[test]
fn when_lot_of_wheel_events_then_ignore_irrelevant() {
    let content = tall_border(f64::NAN, 2000.0);
    let sv = scroll_viewer(100.0, 100.0, &content);
    let root = load(&sv);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0, "we have not scrolled yet");

    let mut now = 0;
    let mut positions = Vec::new();
    for _ in 0..6 {
        wheel(&root, 50.0, 50.0, -120, 0);
        for _ in 0..3 {
            frames(&root, &mut now, 1);
            positions.push(-f64::from(UIElement::layout_offset(&content).y));
        }
    }
    while ScrollViewer::is_wheel_motion_running(&sv) || root.has_posted_work() {
        frames(&root, &mut now, 1);
        positions.push(-f64::from(UIElement::layout_offset(&content).y));
    }
    assert!(ScrollViewer::vertical_offset(&sv) > 0.0, "the wheel events must scroll");
    for i in 1..positions.len() {
        assert!(
            positions[i] >= positions[i - 1] - 0.01,
            "same-direction wheel motion must never reverse (frame {i} of {}): {positions:?}",
            positions.len()
        );
    }

    let before_reverse = ScrollViewer::vertical_offset(&sv);
    wheel(&root, 50.0, 50.0, 240, 0);
    run_frames(&root, &mut now, &[&sv]);
    assert!(ScrollViewer::vertical_offset(&sv) < before_reverse, "the wheel event should scroll in the opposite direction");
}

/// Shift + wheel down scrolls right, Shift + wheel up scrolls left.
#[test]
fn when_shift_mouse_wheel_then_scroll_horizontally() {
    let sv = scroll_viewer(256.0, 256.0, &tall_border(4192.0, 256.0));
    scroll_settings(&sv, SCROLL_BAR_VISIBLE, SCROLL_MODE_ENABLED, SCROLL_BAR_DISABLED, SCROLL_MODE_ENABLED);
    let root = load(&sv);
    assert_eq!(ScrollViewer::horizontal_offset(&sv), 0.0);

    let mut now = 0;
    wheel(&root, 128.0, 128.0, -120, SHIFT);
    run_frames(&root, &mut now, &[&sv]);
    let after_wheel_down = ScrollViewer::horizontal_offset(&sv);
    assert!(after_wheel_down > 0.0);

    wheel(&root, 128.0, 128.0, 120, SHIFT);
    run_frames(&root, &mut now, &[&sv]);
    assert!(ScrollViewer::horizontal_offset(&sv) < after_wheel_down);
}

/// Each wheel scroll raises `ViewChanged` as `[true, true, ..., false]`. Upstream sets the
/// Uno-only `UpdatesMode = Synchronous`; the port keeps Uno's default deferred mode, whose
/// intermediate updates run on the next dispatcher pump.
#[test]
fn when_view_changed_from_mouse_wheel() {
    let sv = scroll_viewer(100.0, 100.0, &tall_border(f64::NAN, 2000.0));
    let root = load(&sv);
    record(&sv);

    let mut now = 0;
    wheel(&root, 50.0, 50.0, -400, 0);
    run_frames(&root, &mut now, &[&sv]);
    assert_eq!(view_changed().last(), Some(&false));
    wheel(&root, 50.0, 50.0, -200, 0);
    run_frames(&root, &mut now, &[&sv]);

    let mut sequence = view_changed();
    sequence.dedup();
    assert_eq!(sequence, [true, false, true, false]);
}

/// Notches 30 ms apart add to the motion in flight: the scroll ends, and reports a final offset,
/// once.
#[test]
fn when_wheel_notches_in_a_row_then_one_final_view_changed() {
    let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 20000.0));
    let root = load(&sv);
    record(&sv);

    let mut now = 0;
    for _ in 0..5 {
        wheel(&root, 100.0, 100.0, -120, 0);
        frames(&root, &mut now, 2);
    }
    run_frames(&root, &mut now, &[&sv]);
    frames(&root, &mut now, 12);
    let finals = view_changed().iter().filter(|intermediate| !**intermediate).count();
    assert_eq!(finals, 1, "Each notch ended the scroll in flight instead of adding to it.");
}

/// A precision delta moves the inner ScrollViewer by a fraction of a pixel: it still owns it,
/// so the page around it does not move.
#[test]
fn when_wheel_delta_too_fine_to_scroll_then_it_does_not_chain() {
    let inner = templated(&tall_border(180.0, 2000.0));
    size(&inner, 200.0, 100.0);
    let outer = scroll_viewer(300.0, 450.0, &stack_panel(false, &[&inner, &tall_border(f64::NAN, 4000.0)]));
    let root = load(&outer);
    let (x, y) = center(&inner);

    let mut now = 0;
    wheel(&root, x, y, -1, 0);
    run_frames(&root, &mut now, &[&inner, &outer]);
    assert_eq!(
        ScrollViewer::vertical_offset(&outer),
        0.0,
        "A precision wheel delta on the inner ScrollViewer scrolled the outer one (inner moved {}).",
        ScrollViewer::vertical_offset(&inner)
    );
}

/// 0.15 * viewport * delta / 120 per event, with no floor and no per-event rounding.
#[test]
fn when_wheel_then_scrolls_a_share_of_the_viewport() {
    for (height, delta, events, expected) in [(100.0, 120, 1, 15.0), (200.0, 120, 1, 30.0), (600.0, 30, 4, 90.0)] {
        let sv = scroll_viewer(200.0, height, &tall_border(180.0, 20000.0));
        let root = load(&sv);
        let mut now = 0;
        for _ in 0..events {
            wheel(&root, 100.0, height / 2.0, -delta, 0);
        }
        run_frames(&root, &mut now, &[&sv]);
        assert!(
            (ScrollViewer::vertical_offset(&sv) - expected).abs() < 0.01,
            "{height}/{delta}/{events}: {}",
            ScrollViewer::vertical_offset(&sv)
        );
    }
}

/// The scroll settles about 220 ms after the last notch, however many came before it.
#[test]
fn when_wheel_notches_then_settles_shortly_after_the_last() {
    let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 20000.0));
    let root = load(&sv);
    record(&sv);

    let mut now = 0;
    for _ in 0..3 {
        wheel(&root, 100.0, 100.0, -120, 0);
        frames(&root, &mut now, 4);
    }
    VIEW_CHANGED.with(|log| log.borrow_mut().clear());
    wheel(&root, 100.0, 100.0, -120, 0);
    let mut settled = None;
    for frame in 1..=60 {
        frames(&root, &mut now, 1);
        if view_changed().contains(&false) {
            settled = Some(frame);
            break;
        }
    }
    let settled_ms = settled.expect("the wheel scroll never settled") as f64 * 1000.0 / 60.0;
    let bound_ms = 220.0 + 4.0 * 1000.0 / 60.0;
    assert!(settled_ms <= bound_ms, "the scroll settled {settled_ms:.0}ms after the last notch (bound {bound_ms:.0}ms)");
    assert!((ScrollViewer::vertical_offset(&sv) - 4.0 * 30.0).abs() < 0.01, "four notches of 15% of the viewport");
}

/// A content with no size but a 150 px margin has a 300 px extent.
#[test]
fn when_zero_size_with_margin() {
    let content = Grid::create();
    margin(&content, 150.0, 150.0, 150.0, 150.0);
    let sv = scroll_viewer(100.0, 100.0, &content);
    scroll_settings(&sv, SCROLL_BAR_VISIBLE, SCROLL_MODE_AUTO, SCROLL_BAR_VISIBLE, SCROLL_MODE_AUTO);
    let _root = load(&sv);

    assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTWIDTH), 300.0);
    assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTHEIGHT), 300.0);
    assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_VIEWPORTWIDTH), 100.0);
    assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_VIEWPORTHEIGHT), 100.0);
    assert_eq!(ScrollViewer::scrollable_width(&sv), 200.0);
    assert_eq!(ScrollViewer::scrollable_height(&sv), 200.0);
}

/// A centered ScrollViewer sizes to its content plus margin, which is also its extent.
#[test]
fn when_scroll_viewer_centered_with_margin_inside_tall_rectangle() {
    let content = tall_border(300.0, 300.0);
    margin(&content, 10.0, 10.0, 10.0, 10.0);
    let sv = templated(&content);
    size(&sv, 50.0, f64::NAN);
    align(&sv, 1, 1);
    let _root = load(&sv);

    assert_eq!(UIElement::render_size(&sv).height, 320.0);
    assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTHEIGHT), 320.0);
}

#[test]
fn when_scroll_viewer_centered_with_margin_inside_wide_rectangle() {
    let content = tall_border(300.0, 300.0);
    margin(&content, 10.0, 10.0, 10.0, 10.0);
    let sv = templated(&content);
    size(&sv, f64::NAN, 50.0);
    align(&sv, 1, 1);
    let _root = load(&sv);

    assert_eq!(UIElement::render_size(&sv).width, 320.0);
    assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTWIDTH), 320.0);
}

/// A TextBlock's margin is counted once in the extent.
#[test]
fn when_hosting_text_block_with_margin() {
    support::install_committed_fonts();
    let block = text_block("Hello", None);
    margin(&block, 8.0, 8.0, 8.0, 8.0);
    let sv = templated(&block);
    align(&sv, 0, 0);
    let setup = Border::create();
    size(&setup, f64::NAN, 100.0);
    Border::set_child(&setup, Some(&sv)).expect("child");
    let _root = load(&setup);

    assert!(UIElement::render_size(&sv).height < 100.0, "ScrollViewer should be shorter than its parent");
    let viewport = get_f64(&sv, PROP_SCROLLVIEWER_VIEWPORTHEIGHT);
    let extent = get_f64(&sv, PROP_SCROLLVIEWER_EXTENTHEIGHT);
    assert!((viewport - extent).abs() <= 1.0, "In a free expanding SV, the Viewport should the same as the Extend ({viewport} vs {extent}).");
    assert!(ScrollViewer::scrollable_height(&sv).abs() <= 1.0, "In a free expanding SV, it should never be scrollable.");
}

/// A non-round TextBlock height gives an extent equal to the viewport. The ScrollViewer sizes
/// to its content, as it does in the upstream test host.
#[test]
fn when_non_round_content_height() {
    support::install_committed_fonts();
    let block = text_block("Hello", Some(26.756));
    set(&block, PROP_UIELEMENT_USELAYOUTROUNDING, Value::Bool(false));
    let sv = templated(&block);
    set(&sv, PROP_CONTROL_BACKGROUND, brush("#FFFFFF00"));
    align(&sv, 0, 0);
    let _root = load(&sv);

    let extent = get_f64(&sv, PROP_SCROLLVIEWER_EXTENTHEIGHT);
    let viewport = get_f64(&sv, PROP_SCROLLVIEWER_VIEWPORTHEIGHT);
    assert!((extent - viewport).abs() < 0.000_001, "extent {extent} viewport {viewport}");
}

/// An empty-sized content with a vertical margin settles without a layout cycle.
#[test]
fn when_scp_content_empty_sized_with_margin_layout_cycle() {
    let content = Border::create();
    margin(&content, 0.0, 4.0, 0.0, 4.0);
    align(&content, 0, 0);
    let sv = templated(&content);
    size(&sv, 100.0, f64::NAN);
    scroll_settings(&sv, SCROLL_BAR_AUTO, SCROLL_MODE_AUTO, SCROLL_BAR_AUTO, SCROLL_MODE_AUTO);
    let root = load(&sv);
    root.layout().expect("no layout cycle");
    assert!(uno_element::layout_is_clean(&root.content_root()));
    assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTHEIGHT), 8.0);
}

/// A stretched ScrollViewer follows its container's size, and so do its extent and stretched
/// content. Uno's internal `ViewportMeasureSize`/`ViewportArrangeSize` are not ported.
#[test]
fn when_scroll_viewer_resized() {
    let content = tall_border(f64::NAN, f64::NAN);
    let sv = templated(&content);
    let container = Border::create();
    Border::set_child(&container, Some(&sv)).expect("child");
    align(&container, 0, 0);
    let root = load(&container);

    for (width, height, name) in [
        (200.0, 400.0, "Initial"),
        (250.0, 450.0, "Growing 1st time"),
        (225.0, 425.0, "Shringking 1st time"),
        (16.0, 16.0, "Super-shrinking"),
        (200.0, 400.0, "Back Original"),
    ] {
        size(&container, width, height);
        root.layout().expect("layout");
        let (w, h) = (width as f32, height as f32);
        assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTWIDTH), width, "{name}: Extent");
        assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTHEIGHT), height, "{name}: Extent");
        assert_eq!(UIElement::render_size(&sv), SizeF { width: w, height: h }, "{name}: ScrollViewer RenderSize");
        assert_eq!(UIElement::render_size(&content), SizeF { width: w, height: h }, "{name}: content RenderSize");
    }
}

/// `ScrollViewerCrowdedTemplateStyle` (TestsResources.xaml:303-342): two 29 px buttons beside
/// the presenter, shown with `ComputedHorizontalScrollBarVisibility`. The buttons are Borders
/// here (RepeatButton's look does not matter to the viewport).
fn crowded_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let grid = Grid::create();
    for unit in [GridUnitType::Auto, GridUnitType::Star, GridUnitType::Auto] {
        let column = ColumnDefinition::create();
        set(&column, PROP_COLUMNDEFINITION_WIDTH, Value::Struct(StructValue::GridLength(GridLength { value: 1.0, unit })));
        ColumnDefinitionCollection::append(&Grid::column_definitions(&grid), Value::Object(column)).expect("column");
    }
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    set(&presenter, PROP_GRID_COLUMN, Value::I32(1));
    for column in [0, 2] {
        let button = tall_border(29.0, 29.0);
        set(&button, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(2));
        if column == 2 {
            set(&button, PROP_GRID_COLUMN, Value::I32(2));
        }
        cx.template_bind(
            &button,
            PropertyIndex(PROP_UIELEMENT_VISIBILITY),
            PropertyIndex(PROP_SCROLLVIEWER_COMPUTEDHORIZONTALSCROLLBARVISIBILITY),
        );
        support::append_child(&grid, &button);
    }
    support::append_child(&grid, &presenter);
    grid
}

/// The viewport is the presenter's size, not the ScrollViewer's.
#[test]
fn when_presenter_doesnt_take_up_all_space() {
    let content = tall_border(700.0, f64::NAN);
    let sv = templated_with(crowded_template, &content);
    scroll_settings(&sv, SCROLL_BAR_AUTO, SCROLL_MODE_ENABLED, SCROLL_BAR_VISIBLE, SCROLL_MODE_ENABLED);
    size(&sv, 300.0, 200.0);
    let _root = load(&sv);

    let presenter_width = 300.0 - 2.0 * 29.0;
    assert_eq!(UIElement::render_size(&sv).width, 300.0);
    assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_VIEWPORTWIDTH), presenter_width);
    assert_eq!(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTWIDTH), 700.0);
    assert_eq!(ScrollViewer::scrollable_width(&sv), 700.0 - presenter_width);
}

// ---- Rows handed over by 07-06 (07-40 Task 3) ----

fn set_bool(element: &DependencyObject, property: u32, value: bool) {
    set(element, property, Value::Bool(value));
}

/// Upstream's `FlickUp`: a fast 150 px upward flick from `(x, y)`, lifted at once.
fn flick_up(root: &support::TestRoot, x: f64, y: f64, start_ms: f64) {
    drag(root, (x, y, y - 150.0), 5, (start_ms, 8.0, 0.0));
}

/// A 400 x 600 ScrollViewer on 60,000 px content (inertia is on by default).
fn flung_fixture() -> (support::TestRoot, Strong<DependencyObject>) {
    let sv = scroll_viewer(400.0, 600.0, &tall_border(380.0, 60000.0));
    let root = load(&sv);
    (root, sv)
}

/// Runs frames until the offset passes `after + 20` (the fling is coasting).
fn wait_for_coast(root: &support::TestRoot, now: &mut u64, sv: &Strong<DependencyObject>, after: f64) {
    while ScrollViewer::vertical_offset(sv) <= after + 20.0 {
        frames(root, now, 1);
        assert!(*now < 2_000_000_000, "the flick did not produce a fling");
    }
}

thread_local! {
    static POINTER_LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static KEY_DOWN_COUNT: RefCell<usize> = const { RefCell::new(0) };
}

extern "C" fn log_pointer(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let name = ["enter", "exited", "pressed", "release", "capturelost", "cancel"][ctx as usize];
    POINTER_LOG.with(|log| log.borrow_mut().push(name));
}

fn log_pointer_events(element: &Strong<DependencyObject>) {
    POINTER_LOG.with(|log| log.borrow_mut().clear());
    let events = [
        EVENT_UIELEMENT_POINTERENTERED,
        EVENT_UIELEMENT_POINTEREXITED,
        EVENT_UIELEMENT_POINTERPRESSED,
        EVENT_UIELEMENT_POINTERRELEASED,
        EVENT_UIELEMENT_POINTERCAPTURELOST,
        EVENT_UIELEMENT_POINTERCANCELED,
    ];
    for (i, event) in events.into_iter().enumerate() {
        UIElement::add_handler(element, uno_element::EventIndex(event), log_pointer, i as *mut c_void, None, false);
    }
}

fn pointer_log() -> Vec<&'static str> {
    POINTER_LOG.with(|log| log.borrow().clone())
}

extern "C" fn count_key_down(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    KEY_DOWN_COUNT.with(|count| *count.borrow_mut() += 1);
}

/// The keyboard fixture with a `KeyDown` counter on the ScrollViewer: only unhandled keys reach it.
fn counted_keyboard_fixture() -> (support::TestRoot, Strong<DependencyObject>) {
    let (root, sv) = keyboard_fixture(175.0, 175.0);
    KEY_DOWN_COUNT.with(|count| *count.borrow_mut() = 0);
    UIElement::add_handler(&sv, uno_element::EventIndex(EVENT_UIELEMENT_KEYDOWN), count_key_down, std::ptr::null_mut(), None, false);
    (root, sv)
}

fn key_down_count() -> usize {
    KEY_DOWN_COUNT.with(|count| *count.borrow())
}

/// Arrow keys scroll by WinUI's line delta, which depends on the ScrollViewer's length.
#[test]
fn when_arrow_keys_pressed() {
    for (width, height, horizontal_delta, vertical_delta) in [
        (175.0, 175.0, 26.0, 26.0),
        (1.0, 150.0, 2.0, 22.0),
        (16.0, 17.0, 2.0, 3.0),
        (123.0, 456.0, 18.0, 68.0),
        (96.0, 97.0, 14.0, 15.0),
        (393.0, 277.0, 59.0, 42.0),
    ] {
        let (root, sv) = keyboard_fixture(width, height);
        for key in [VK_DOWN, VK_DOWN, VK_RIGHT, VK_RIGHT] {
            press(&root, key);
        }
        assert_eq!(ScrollViewer::vertical_offset(&sv), vertical_delta * 2.0, "{width}x{height}");
        assert_eq!(ScrollViewer::horizontal_offset(&sv), horizontal_delta * 2.0, "{width}x{height}");
        press(&root, VK_UP);
        press(&root, VK_LEFT);
        assert_eq!(ScrollViewer::vertical_offset(&sv), vertical_delta, "{width}x{height}");
        assert_eq!(ScrollViewer::horizontal_offset(&sv), horizontal_delta, "{width}x{height}");
    }
}

#[test]
fn when_home_end_page_down_page_up() {
    let (root, sv) = keyboard_fixture(175.0, 175.0);
    for (key, expected) in [(VK_PAGE_DOWN, 175.0), (VK_PAGE_DOWN, 350.0), (VK_PAGE_UP, 175.0), (VK_HOME, 0.0), (VK_END, 1825.0)] {
        press(&root, key);
        assert_eq!(ScrollViewer::vertical_offset(&sv), expected, "after key {key}");
        assert_eq!(ScrollViewer::horizontal_offset(&sv), 0.0);
    }
}

/// PageUp/PageDown are always handled; Home/End only when they move the offset.
#[test]
fn when_args_handled_home_end_page_down_page_up() {
    let (root, _sv) = counted_keyboard_fixture();
    for (key, expected) in [
        (VK_PAGE_UP, 0),
        (VK_PAGE_DOWN, 0),
        (VK_PAGE_UP, 0),
        (VK_HOME, 1),
        (VK_END, 1),
        (VK_END, 2),
        (VK_PAGE_DOWN, 2),
        (VK_HOME, 2),
    ] {
        press(&root, key);
        assert_eq!(key_down_count(), expected, "after key {key}");
    }
}

/// An arrow key is handled only when it moves the offset.
#[test]
fn when_args_handled_arrow_keys() {
    let (root, sv) = counted_keyboard_fixture();
    for (key, expected) in [(VK_LEFT, 1), (VK_UP, 2), (VK_DOWN, 2), (VK_UP, 2), (VK_RIGHT, 2), (VK_LEFT, 2)] {
        press(&root, key);
        assert_eq!(key_down_count(), expected, "after key {key}");
    }
    let presenter = ScrollViewer::presenter(&sv).expect("presenter");
    ScrollContentPresenter::set_horizontal_offset(&presenter, 999_999.0);
    ScrollContentPresenter::set_vertical_offset(&presenter, 999_999.0);
    root.layout().expect("layout");
    press(&root, VK_DOWN);
    assert_eq!(key_down_count(), 3);
    press(&root, VK_RIGHT);
    assert_eq!(key_down_count(), 4);
}

/// ChangeView(null, 100, null, true) brings a target 200 px down to 100 px from the top.
#[test]
fn when_change_view_offset() {
    let panel = StackPanel::create();
    size(&panel, f64::NAN, 5000.0);
    support::append_child(&panel, &tall_border(f64::NAN, 200.0));
    let target = tall_border(f64::NAN, 50.0);
    support::append_child(&panel, &target);
    let sv = templated(&panel);
    let container = Border::create();
    Border::set_child(&container, Some(&sv)).expect("child");
    let root = load(&container);
    record(&sv);
    let _ = ScrollViewer::change_view_with_animation(&sv, None, Some(100.0), None, true).expect("finite");
    root.layout().expect("layout");
    assert!(!view_changed().is_empty(), "ViewChanged was raised");
    assert_eq!(UIElement::transform_to_visual(&target, Some(&sv)).offset_y, 100.0);
}

/// Runs frames until a final ViewChanged; returns the frame count.
fn frames_until_final(root: &support::TestRoot, now: &mut u64) -> usize {
    let mut count = 0;
    while !view_changed().contains(&false) {
        frames(root, now, 1);
        count += 1;
        assert!(count < 180, "The animated scroll never completed.");
    }
    count
}

/// A 20 px animated ChangeView settles in its 175 ms minimum.
#[test]
fn when_change_view_animated_short_distance_then_settles_quickly() {
    let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 2000.0));
    let root = load(&sv);
    record(&sv);
    let _ = ScrollViewer::change_view(&sv, None, Some(20.0), None).expect("finite");
    let mut now = 0;
    let elapsed_ms = frames_until_final(&root, &mut now) as f64 * 1000.0 / 60.0;
    assert!((ScrollViewer::vertical_offset(&sv) - 20.0).abs() <= 0.5);
    assert!(elapsed_ms < 800.0, "A 20px animated scroll took {elapsed_ms}ms.");
}

/// A long animated scroll follows a quartic ease-out over 475 ms.
#[test]
fn when_change_view_animated_then_eases_like_win_ui() {
    const DISTANCE: f64 = 1500.0;
    const DURATION_MS: f64 = 475.0;
    let content = tall_border(180.0, 2000.0);
    let sv = scroll_viewer(200.0, 200.0, &content);
    let root = load(&sv);
    let _ = ScrollViewer::change_view(&sv, None, Some(DISTANCE), None).expect("finite");
    let quartic = |ms: f64| 1.0 - (1.0 - (ms / DURATION_MS).clamp(0.0, 1.0)).powi(4);
    let mut now = 0;
    let mut frame = 0;
    while ScrollViewer::is_in_manipulation(&sv) {
        frames(&root, &mut now, 1);
        root.layout().expect("layout");
        frame += 1;
        // The first frame is anchored one interval back, so it shows one frame of progress.
        let ms = f64::from(frame) * 1000.0 / 60.0;
        let progress = -f64::from(UIElement::layout_offset(&content).y) / DISTANCE;
        assert!((progress - quartic(ms)).abs() <= 0.02, "{ms:.0}ms in, the scroll covered {progress:.3}, expected {:.3}", quartic(ms));
        assert!(frame < 60);
    }
    assert_eq!(ScrollViewer::vertical_offset(&sv), DISTANCE);
}

#[test]
fn when_change_view_animated_then_final_offset_is_the_target() {
    let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 2000.0));
    let root = load(&sv);
    record(&sv);
    let _ = ScrollViewer::change_view(&sv, None, Some(1500.0), None).expect("finite");
    let mut now = 0;
    frames_until_final(&root, &mut now);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 1500.0);
}

/// Each reported offset is the drawn pixel kept between a fractional start and target.
#[test]
fn when_change_view_animated_to_a_fraction_then_offsets_never_move_back() {
    for (start, target) in [(0.0, 1000.7), (1500.0, 500.3), (100.3, 100.9)] {
        let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 2000.0));
        let root = load(&sv);
        let _ = ScrollViewer::change_view_with_animation(&sv, None, Some(start), None, true).expect("finite");
        root.pump();
        assert!((ScrollViewer::vertical_offset(&sv) - start).abs() <= 0.001);
        record(&sv);
        let mut offsets = vec![ScrollViewer::vertical_offset(&sv)];
        let _ = ScrollViewer::change_view(&sv, None, Some(target), None).expect("finite");
        let mut now = 0;
        while !view_changed().contains(&false) {
            frames(&root, &mut now, 1);
            offsets.push(ScrollViewer::vertical_offset(&sv));
            assert!(now < 2_000_000_000);
        }
        let direction = (target - start).signum();
        assert!(offsets.windows(2).all(|w| (w[1] - w[0]) * direction >= -0.001), "The offsets moved back: {offsets:?}");
        assert!((ScrollViewer::vertical_offset(&sv) - target).abs() <= 0.001);
    }
}

/// The scroll is in motion until its last frame applies, however late that frame is.
#[test]
fn when_change_view_animated_then_in_motion_until_final_view_changed() {
    let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 2000.0));
    let root = load(&sv);
    record(&sv);
    let _ = ScrollViewer::change_view(&sv, None, Some(1500.0), None).expect("finite");
    let mut now = 0;
    frames(&root, &mut now, 1);
    assert!(!view_changed().is_empty(), "the scroll started");
    // Outlast the longest animation (475 ms) with no frame.
    now += 600_000_000;
    root.pump_at(now);
    assert!(!view_changed().contains(&false));
    assert!(ScrollViewer::is_in_manipulation(&sv), "Out of motion before the animation applied its last frame.");
    frames(&root, &mut now, 1);
    assert_eq!(view_changed().last(), Some(&false));
    assert_eq!(ScrollViewer::vertical_offset(&sv), 1500.0);
    assert!(!ScrollViewer::is_in_manipulation(&sv), "Still in motion after the final ViewChanged.");
}

/// The request is clamped when it is made: a later extent growth does not chase it.
#[test]
fn when_change_view_past_extent_then_extent_growth_does_not_chase_it() {
    for disable_animation in [true, false] {
        let content = tall_border(180.0, 1000.0);
        let sv = scroll_viewer(200.0, 600.0, &content);
        let root = load(&sv);
        let _ = ScrollViewer::change_view_with_animation(&sv, None, Some(10000.0), None, disable_animation).expect("finite");
        let mut now = 0;
        frames(&root, &mut now, 40);
        assert_eq!(ScrollViewer::vertical_offset(&sv), 400.0);
        size(&content, f64::NAN, 3000.0);
        root.layout().expect("layout");
        frames(&root, &mut now, 30);
        assert_eq!(ScrollViewer::scrollable_height(&sv), 2400.0);
        assert_eq!(ScrollViewer::vertical_offset(&sv), 400.0, "The offset chased the request past the extent it was clamped to.");
    }
}

/// Moves of exactly one start threshold: the first is absorbed (#20473), the rest scroll.
#[test]
fn when_scroll_viewer_touch_scrolled() {
    let squares: Vec<_> = (0..10).map(|_| tall_border(50.0, 50.0)).collect();
    let panel = stack_panel(false, &squares.iter().collect::<Vec<_>>());
    let sv = templated(&panel);
    size(&sv, f64::NAN, 300.0);
    align(&sv, 0, 0);
    set_bool(&sv, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, false);
    let root = load(&sv);
    let (x, y) = center(&sv);
    const THRESHOLD: f64 = 10.0;
    const DRAG: f64 = 50.0;
    // `MoveTo(center - drag, steps: drag / threshold - 1)`: the injector's moves land on the
    // target in `steps + 1` equal moves of one threshold each.
    drag(&root, (x, y, y - DRAG), 5, (1000.0, 16.0, 0.0));
    root.pump();
    assert_eq!(ScrollViewer::vertical_offset(&sv), DRAG - THRESHOLD);
}

/// The presenter hit-tests itself, so content with no background still scrolls by touch.
#[test]
fn when_content_has_no_background_then_still_touch_scrollable() {
    let content = Grid::create();
    size(&content, 100.0, 200.0);
    let sv = scroll_viewer(100.0, 100.0, &content);
    scroll_settings(&sv, SCROLL_BAR_VISIBLE, SCROLL_MODE_AUTO, SCROLL_BAR_VISIBLE, SCROLL_MODE_AUTO);
    let root = load(&sv);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0);
    drag(&root, (50.0, 50.0, 0.0), 50, (1000.0, 16.0, 100.0));
    root.pump();
    assert_ne!(ScrollViewer::vertical_offset(&sv), 0.0);
}

/// Every 1 px move after the start threshold advances the offset (no delta quantization).
#[test]
fn when_slow_touch_drag_then_scroll_advances_every_move() {
    let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 2000.0));
    set_bool(&sv, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, false);
    let root = load(&sv);
    let (x, mut y) = (100.0, 100.0);
    send(&root, touch(InputKind::PointerDown, x, y, 1000.0));
    y -= 30.0;
    send(&root, touch(InputKind::PointerMove, x, y, 1016.0));
    root.pump();
    let mut offsets = Vec::new();
    for i in 0..6 {
        y -= 1.0;
        send(&root, touch(InputKind::PointerMove, x, y, 1032.0 + 16.0 * f64::from(i)));
        root.pump();
        offsets.push(ScrollViewer::vertical_offset(&sv));
    }
    send(&root, touch(InputKind::PointerUp, x, y, 1200.0));
    let advanced = offsets.windows(2).filter(|w| w[1] > w[0]).count();
    assert_eq!(advanced, 5, "Every 1px move should advance the offset, got {offsets:?}.");
}

/// The release 60 px past the last move is applied before the fling coasts.
#[test]
fn when_flick_released_past_last_move_then_release_delta_is_applied() {
    let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 20000.0));
    let root = load(&sv);
    let (x, mut y) = (100.0, 170.0);
    send(&root, touch(InputKind::PointerDown, x, y, 1000.0));
    for i in 1..=8 {
        y -= 10.0;
        send(&root, touch(InputKind::PointerMove, x, y, 1000.0 + 8.0 * f64::from(i)));
    }
    root.pump();
    let dragged = ScrollViewer::vertical_offset(&sv);
    send(&root, touch(InputKind::PointerUp, x, y - 60.0, 1072.0));
    root.pump();
    let released = ScrollViewer::vertical_offset(&sv);
    assert!(
        (released - (dragged + 60.0)).abs() <= 1.0,
        "The release moved the finger 60px further, but the content only followed by {}px.",
        released - dragged
    );
}

/// A railed vertical flick that drifts sideways flings vertically only.
#[test]
fn when_railed_flick_drifts_sideways_then_fling_stays_on_its_axis() {
    let sv = scroll_viewer(300.0, 300.0, &tall_border(3000.0, 20000.0));
    scroll_settings(&sv, SCROLL_BAR_AUTO, SCROLL_MODE_ENABLED, SCROLL_BAR_AUTO, SCROLL_MODE_ENABLED);
    set_bool(&sv, PROP_SCROLLVIEWER_ISHORIZONTALRAILENABLED, true);
    set_bool(&sv, PROP_SCROLLVIEWER_ISVERTICALRAILENABLED, true);
    let root = load(&sv);
    let (mut x, mut y) = (150.0, 250.0);
    send(&root, touch(InputKind::PointerDown, x, y, 1000.0));
    for i in 1..=10 {
        x -= 2.0;
        y -= 15.0;
        send(&root, touch(InputKind::PointerMove, x, y, 1000.0 + 8.0 * f64::from(i)));
    }
    send(&root, touch(InputKind::PointerUp, x, y, 1080.0));
    let mut now = 0;
    settle(&root, &mut now, &sv);
    assert!(ScrollViewer::vertical_offset(&sv) > 100.0, "The flick did not fling.");
    assert_eq!(ScrollViewer::horizontal_offset(&sv), 0.0, "The fling left the rail the drag was locked to.");
}

/// A finger that rests 150 ms before lifting does not fling at its drag speed.
#[test]
fn when_finger_rests_before_lifting_then_it_does_not_fling_at_drag_speed() {
    let sv = scroll_viewer(300.0, 300.0, &tall_border(280.0, 20000.0));
    let root = load(&sv);
    let (x, mut y) = (150.0, 250.0);
    send(&root, touch(InputKind::PointerDown, x, y, 1000.0));
    for i in 1..=10 {
        y -= 15.0;
        send(&root, touch(InputKind::PointerMove, x, y, 1000.0 + f64::from(i)));
    }
    root.pump();
    let dragged = ScrollViewer::vertical_offset(&sv);
    send(&root, touch(InputKind::PointerUp, x, y, 1010.0 + 150.0));
    let mut now = 0;
    settle(&root, &mut now, &sv);
    let coasted = ScrollViewer::vertical_offset(&sv) - dragged;
    assert!(coasted < 200.0, "The content coasted {coasted:.0}px after a finger that had come to rest.");
}

/// The fling stays proportionate to the flick (fitted velocity, not the last two samples).
#[test]
fn when_fling_then_distance_matches_the_gesture() {
    let (root, sv) = flung_fixture();
    let (x, y) = (200.0, 300.0);
    send(&root, touch(InputKind::PointerDown, x, y, 1000.0));
    for i in 1..=12 {
        send(&root, touch(InputKind::PointerMove, x, y - f64::from(i) * 22.0, 1000.0 + 8.0 * f64::from(i)));
    }
    root.pump();
    let drag_distance = ScrollViewer::vertical_offset(&sv);
    send(&root, touch(InputKind::PointerUp, x, y - 12.0 * 22.0, 1096.0));
    let mut now = 0;
    settle(&root, &mut now, &sv);
    let inertia = ScrollViewer::vertical_offset(&sv) - drag_distance;
    assert!(inertia > 0.0, "a flick must produce a fling");
    assert!(inertia < drag_distance * 30.0, "the fling must stay proportionate to the {drag_distance:.0}px flick");
}

/// A flick on content smaller than the viewport scrolls nothing (and does not assert).
#[test]
fn when_touch_flick_on_non_scrollable_then_inertia_does_not_assert() {
    let sv = scroll_viewer(200.0, 400.0, &tall_border(180.0, 100.0));
    let root = load(&sv);
    assert_eq!(ScrollViewer::scrollable_height(&sv), 0.0, "Content is smaller than viewport, nothing to scroll");
    send(&root, touch(InputKind::PointerDown, 100.0, 300.0, 1000.0));
    send(&root, touch(InputKind::PointerMove, 100.0, 100.0, 1001.0));
    send(&root, touch(InputKind::PointerUp, 100.0, 100.0, 1002.0));
    let mut now = 0;
    settle(&root, &mut now, &sv);
    frames(&root, &mut now, 60);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0, "Should not have scrolled");
}

/// Unloading mid-fling releases the frame driver.
#[test]
fn when_unloaded_mid_fling_then_frame_driver_is_released() {
    let (root, sv) = flung_fixture();
    assert!(!uno_element::composition_target::has_rendering_handlers());
    flick_up(&root, 200.0, 300.0, 1000.0);
    let mut now = 0;
    frames(&root, &mut now, 2);
    assert!(ScrollViewer::is_fling_running(&sv), "the flick did not start a fling");
    root.set_content(&Border::create());
    root.layout().expect("layout");
    root.pump();
    frames(&root, &mut now, 2);
    assert!(!ScrollViewer::is_fling_running(&sv));
    assert!(!uno_element::composition_target::has_rendering_handlers(), "a frame driver outlived the unloaded ScrollViewer");
}

/// Unloading mid wheel decay publishes the final offset.
#[test]
fn when_unloaded_mid_wheel_decay_then_final_offset_is_published() {
    let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 20000.0));
    let root = load(&sv);
    record(&sv);
    for _ in 0..5 {
        wheel(&root, 100.0, 100.0, -120, 0);
    }
    let mut now = 0;
    frames(&root, &mut now, 2);
    assert_eq!(view_changed().last(), Some(&true), "the wheel decay is running");
    root.set_content(&Border::create());
    root.layout().expect("layout");
    root.pump();
    assert_eq!(view_changed().last(), Some(&false), "Unloading cut the wheel decay short without publishing a final offset.");
    assert!(!ScrollViewer::is_wheel_motion_running(&sv));
}

/// So does everything that cuts an animated ChangeView short, also one that belongs to no gesture. The view
/// is where the content stands then. A new template takes the rest of the way in one step, and that is a
/// final view too.
#[test]
fn an_animated_change_view_that_is_cut_short_has_a_final_view() {
    type Cut = fn(&support::TestRoot, &Strong<DependencyObject>);
    let cuts: [(&str, &str, Cut); 3] = [
        ("unload", "gF", |root, _| root.set_content(&Border::create())),
        ("no template", "gF", |_, sv| Control::set_template(sv, None).expect("template")),
        ("a new template", "gFgF", |_, sv| {
            let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(scroll_viewer_template));
            Control::set_template(sv, Some(&template)).expect("template");
        }),
    ];
    for (what, expected, cut) in cuts {
        let (root, sv) = flung_fixture();
        watch(&sv);
        let mut now = 0;
        ScrollViewer::change_view(&sv, None, Some(5000.0), None).expect("ChangeView");
        frames(&root, &mut now, 6);
        let at = ScrollViewer::vertical_offset(&sv);
        assert!(at > 0.0 && at < 5000.0, "{what}: {at}");
        assert_eq!(order(&take(&sv)).replace("gi", ""), "", "{what}: on its way");
        cut(&root, &sv);
        root.layout().expect("layout");
        frames(&root, &mut now, 2);
        let events = take(&sv);
        // While it moves, it stands at whole pixels.
        let first = changing(&events).first().map(|args| args.next_view.vertical_offset);
        assert!(first.is_some_and(|first| (first - at).abs() < 1.0), "{what}: {first:?}, it stood at {at}");
        assert_eq!(order(&events), expected, "{what}");
        assert_nothing_follows(&root, &mut now, &sv, what);
    }
}

/// A wheel notch during a fling takes the motion over: the offset never goes backwards.
#[test]
fn when_wheel_during_fling_then_offset_never_goes_backwards() {
    let (root, sv) = flung_fixture();
    flick_up(&root, 200.0, 300.0, 1000.0);
    let after_drag = ScrollViewer::vertical_offset(&sv);
    let mut now = 0;
    wait_for_coast(&root, &mut now, &sv, after_drag);
    wheel(&root, 200.0, 300.0, -120, 0);
    let mut published = vec![ScrollViewer::vertical_offset(&sv)];
    loop {
        frames(&root, &mut now, 1);
        published.push(ScrollViewer::vertical_offset(&sv));
        if !ScrollViewer::is_fling_running(&sv) && !ScrollViewer::is_wheel_motion_running(&sv) && !root.has_posted_work() {
            break;
        }
        assert!(now < 10_000_000_000, "The scroll never came to rest.");
    }
    assert!(published.windows(2).all(|w| w[1] >= w[0] - 0.5), "The offset went backwards: {published:?}");
}

/// A press during a fling stops it and publishes a final offset.
#[test]
fn when_fling_is_interrupted_then_final_offset_is_published() {
    let (root, sv) = flung_fixture();
    record(&sv);
    flick_up(&root, 200.0, 300.0, 1000.0);
    let after_drag = ScrollViewer::vertical_offset(&sv);
    let mut now = 0;
    wait_for_coast(&root, &mut now, &sv, after_drag);
    send(&root, touch(InputKind::PointerDown, 200.0, 300.0, 2000.0));
    send(&root, touch(InputKind::PointerUp, 200.0, 300.0, 2010.0));
    root.pump();
    assert!(!ScrollViewer::is_fling_running(&sv));
    assert_eq!(view_changed().last(), Some(&false), "the interrupted fling never published a final, non-intermediate offset");
    let stopped = ScrollViewer::vertical_offset(&sv);
    frames(&root, &mut now, 15);
    assert!((ScrollViewer::vertical_offset(&sv) - stopped).abs() <= 1.0, "The tap did not stop the coasting content.");
}

/// A press on coasting content stops it and is swallowed: nothing under the finger sees it. Once
/// nothing coasts, the same tap reaches the content (positive control).
#[test]
fn when_tap_during_fling_then_it_stops_and_is_not_delivered() {
    let content = tall_border(380.0, 60000.0);
    let sv = scroll_viewer(400.0, 600.0, &content);
    let root = load(&sv);
    log_pointer_events(&content);
    flick_up(&root, 200.0, 300.0, 1000.0);
    let after_drag = ScrollViewer::vertical_offset(&sv);
    let mut now = 0;
    wait_for_coast(&root, &mut now, &sv, after_drag);
    POINTER_LOG.with(|log| log.borrow_mut().clear());

    send(&root, touch(InputKind::PointerDown, 200.0, 300.0, 2000.0));
    send(&root, touch(InputKind::PointerUp, 200.0, 300.0, 2010.0));
    root.pump();
    let stopped = ScrollViewer::vertical_offset(&sv);
    frames(&root, &mut now, 15);
    assert!((ScrollViewer::vertical_offset(&sv) - stopped).abs() <= 1.0, "The tap did not stop the coasting content.");
    let log = pointer_log();
    assert!(
        !log.contains(&"pressed") && !log.contains(&"release"),
        "The stopping press was delivered to the content under the finger (got {log:?})."
    );

    POINTER_LOG.with(|log| log.borrow_mut().clear());
    send(&root, touch(InputKind::PointerDown, 200.0, 300.0, 3000.0));
    send(&root, touch(InputKind::PointerUp, 200.0, 300.0, 3010.0));
    root.pump();
    let log = pointer_log();
    assert!(log.contains(&"pressed") && log.contains(&"release"), "A tap on settled content must still reach it ({log:?}).");
}

/// A notch during an animated ChangeView continues from where the content is drawn.
#[test]
fn when_wheel_during_animated_change_view_then_it_continues_from_the_drawn_offset() {
    const TARGET: f64 = 5000.0;
    let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 20000.0));
    let root = load(&sv);
    let _ = ScrollViewer::change_view(&sv, None, Some(TARGET), None).expect("finite");
    let mut now = 0;
    frames(&root, &mut now, 2);
    let drawn = ScrollViewer::vertical_offset(&sv);
    assert!(drawn > 0.0 && drawn < TARGET * 0.9, "{drawn}");
    record(&sv);
    wheel(&root, 100.0, 100.0, -120, 0);
    run_frames(&root, &mut now, &[&sv]);
    let finals = view_changed().iter().filter(|intermediate| !**intermediate).count();
    assert!((ScrollViewer::vertical_offset(&sv) - (drawn + 30.0)).abs() <= 2.0, "The notch did not continue from the drawn offset {drawn}.");
    assert_eq!(finals, 1, "The scroll was reported as finished before the wheel motion ended.");
}

/// Growing the viewport trims the scroll left past the content.
#[test]
fn when_size_changed_offsets_adjusted() {
    let content = tall_border(100.0, 200.0);
    let sv = templated(&content);
    size(&sv, f64::NAN, 100.0);
    align(&sv, 0, 0);
    let root = load(&sv);
    ScrollViewer::scroll_to_vertical_offset(&sv, 50.0).expect("finite");
    root.layout().expect("layout");
    assert_eq!(UIElement::transform_to_visual(&content, Some(&sv)).offset_y, -50.0);
    size(&sv, f64::NAN, 200.0);
    root.layout().expect("layout");
    root.pump();
    root.layout().expect("layout");
    assert_eq!(UIElement::transform_to_visual(&content, Some(&sv)).offset_y, 0.0);
}

/// The content moves inside the presenter; the presenter itself does not.
#[test]
fn when_scp_transform_to_visual() {
    let content = tall_border(256.0, 4192.0);
    let sv = scroll_viewer(256.0, 512.0, &content);
    let root = load(&sv);
    let presenter = ScrollViewer::presenter(&sv).expect("presenter");
    let presenter_before = UIElement::transform_to_visual(&presenter, None);
    let content_before = UIElement::transform_to_visual(&content, None);
    ScrollViewer::scroll_to_vertical_offset(&sv, 100.0).expect("finite");
    root.layout().expect("layout");
    root.pump();
    assert_eq!(UIElement::transform_to_visual(&presenter, None), presenter_before);
    let content_after = UIElement::transform_to_visual(&content, None);
    assert_eq!(content_after.offset_y, content_before.offset_y - 100.0);
    assert_eq!(content_after.offset_x, content_before.offset_x);
}

/// ChangeView on content narrower than the viewport changes nothing on screen. Upstream
/// compares screenshots; the port compares the content's arranged position.
#[test]
fn when_scrolled_viewport_size_larger_than_content() {
    support::install_committed_fonts();
    let content = stack_panel(true, &[&text_block("Hello, Uno platform!", Some(40.0))]);
    let sv = scroll_viewer(450.0, 300.0, &content);
    let root = load(&sv);
    let before = UIElement::transform_to_visual(&content, Some(&sv));
    let _ = ScrollViewer::change_view(&sv, Some(5.0), None, None).expect("finite");
    let mut now = 0;
    frames(&root, &mut now, 40);
    root.layout().expect("layout");
    assert_eq!(UIElement::transform_to_visual(&content, Some(&sv)), before);
    assert_eq!(ScrollViewer::horizontal_offset(&sv), 0.0);
}

/// A touch drag over a nested element: it sees the press, then loses the contact to the
/// manipulation, and never a release (which would click it).
#[test]
fn when_touch_scroll_then_nested_element_receive_pointer_events() {
    let nested = tall_border(256.0, 4192.0);
    let sv = scroll_viewer(256.0, 512.0, &nested);
    let root = load(&sv);
    log_pointer_events(&nested);
    drag(&root, (5.0, 480.0, 5.0), 10, (1000.0, 16.0, 100.0));
    root.pump();
    let log = pointer_log();
    assert!(log.starts_with(&["enter", "pressed"]), "{log:?}");
    assert!(!log.contains(&"release"), "a scroll must not release (click) the nested element: {log:?}");
}

/// A touch tap reaches the nested element as enter, pressed, release, exited.
#[test]
fn when_touch_tap_then_nested_element_receive_pointer_events() {
    let nested = tall_border(256.0, 4192.0);
    let sv = scroll_viewer(256.0, 512.0, &nested);
    let root = load(&sv);
    log_pointer_events(&nested);
    send(&root, touch(InputKind::PointerDown, 5.0, 5.0, 1000.0));
    send(&root, touch(InputKind::PointerUp, 5.0, 5.0, 1050.0));
    root.pump();
    assert_eq!(pointer_log(), ["enter", "pressed", "release", "exited"]);
}

/// A touch drag of `travel` px along one axis from `(x, y)` past the start threshold, held
/// (not released): the presenter moves by `travel - 10` as intermediate updates.
fn touch_hold(root: &support::TestRoot, (x, y): (f64, f64), (dx, dy): (f64, f64)) {
    send(root, touch(InputKind::PointerDown, x, y, 1000.0));
    send(root, touch(InputKind::PointerMove, x + dx.signum() * 10.0, y + dy.signum() * 10.0, 1016.0));
    send(root, touch(InputKind::PointerMove, x + dx, y + dy, 1032.0));
}

/// Touch moves run ahead of the deferred `VerticalOffset`; a viewport change before the
/// update keeps the presenter's offset. Upstream sets the presenter offset with the internal
/// `Set(isTouch: true)`; the port drags, and reads the presenter's offset after a layout pass
/// (the layout half's `ScrollContentPresenter::vertical_offset` is the arranged offset).
#[test]
fn when_viewport_resized_during_touch_scroll_then_offset_not_reverted() {
    let content = tall_border(100.0, 1000.0);
    let sv = scroll_viewer(100.0, 300.0, &content);
    let root = load(&sv);
    ScrollViewer::scroll_to_vertical_offset(&sv, 700.0).expect("finite");
    root.pump();
    let presenter = ScrollViewer::presenter(&sv).expect("presenter");
    touch_hold(&root, (50.0, 10.0), (0.0, 610.0));
    // The layout half applies the requested offset on the next arrange (`computed` offset).
    root.layout().expect("layout");
    assert_eq!(ScrollContentPresenter::vertical_offset(&presenter), 100.0);
    size(&sv, f64::NAN, 299.0);
    size(&content, f64::NAN, 998.0);
    root.layout().expect("layout");
    assert!((ScrollContentPresenter::vertical_offset(&presenter) - 100.0).abs() <= 0.5);
    root.pump();
    assert!((ScrollViewer::vertical_offset(&sv) - 100.0).abs() <= 0.5);
}

/// The trim runs from the presenter's (touch) offset, not the lagging committed one.
#[test]
fn when_viewport_resized_during_touch_scroll_then_overscroll_trimmed_from_presenter_offset_vertical() {
    let content = tall_border(100.0, 1000.0);
    let sv = scroll_viewer(100.0, 300.0, &content);
    let root = load(&sv);
    ScrollViewer::scroll_to_vertical_offset(&sv, 600.0).expect("finite");
    root.pump();
    let presenter = ScrollViewer::presenter(&sv).expect("presenter");
    touch_hold(&root, (50.0, 200.0), (0.0, -60.0));
    // The layout half applies the requested offset on the next arrange (`computed` offset).
    root.layout().expect("layout");
    assert_eq!(ScrollContentPresenter::vertical_offset(&presenter), 650.0);
    assert!((ScrollViewer::vertical_offset(&sv) - 600.0).abs() <= 0.5);
    size(&sv, f64::NAN, 299.0);
    size(&content, f64::NAN, 939.0);
    root.layout().expect("layout");
    assert!((ScrollContentPresenter::vertical_offset(&presenter) - 640.0).abs() <= 0.5);
    root.pump();
    assert!((ScrollViewer::vertical_offset(&sv) - 640.0).abs() <= 0.5);
}

#[test]
fn when_viewport_resized_during_touch_scroll_then_overscroll_trimmed_from_presenter_offset_horizontal() {
    let content = tall_border(1000.0, 100.0);
    let sv = scroll_viewer(300.0, 100.0, &content);
    scroll_settings(&sv, SCROLL_BAR_AUTO, SCROLL_MODE_ENABLED, SCROLL_BAR_DISABLED, SCROLL_MODE_DISABLED);
    let root = load(&sv);
    ScrollViewer::scroll_to_horizontal_offset(&sv, 600.0).expect("finite");
    root.pump();
    let presenter = ScrollViewer::presenter(&sv).expect("presenter");
    touch_hold(&root, (200.0, 50.0), (-60.0, 0.0));
    // The layout half applies the requested offset on the next arrange (`computed` offset).
    root.layout().expect("layout");
    assert_eq!(ScrollContentPresenter::horizontal_offset(&presenter), 650.0);
    assert!((ScrollViewer::horizontal_offset(&sv) - 600.0).abs() <= 0.5);
    size(&sv, 299.0, f64::NAN);
    size(&content, 939.0, f64::NAN);
    root.layout().expect("layout");
    assert!((ScrollContentPresenter::horizontal_offset(&presenter) - 640.0).abs() <= 0.5);
    root.pump();
    assert!((ScrollViewer::horizontal_offset(&sv) - 640.0).abs() <= 0.5);
}

/// Given_ScrollViewer.When_ScrollViewer_Pressed: a left mouse press and release in the middle of
/// a scrollable ScrollViewer focuses the ItemsControl inside its content. The Fluent style's
/// `IsTabStop=False` is set explicitly (no theme is loaded here), so `Focus(FocusState.Pointer)`
/// on the ScrollViewer lands on its first focusable descendant
/// (ScrollViewer_Partial.cpp:2501-2580, Uno ScrollViewer.MuxInternal.cs:113-180).
#[test]
fn when_scroll_viewer_pressed() {
    let items = ItemsControl::create();
    let content = tall_border(2000.0, 2000.0);
    Border::set_child(&content, Some(&items)).expect("child");
    let sv = templated(&content);
    scroll_settings(&sv, SCROLL_BAR_VISIBLE, SCROLL_MODE_ENABLED, SCROLL_BAR_AUTO, SCROLL_MODE_ENABLED);
    set(&sv, uno_meta::tables::PROP_UIELEMENT_ISTABSTOP, Value::Bool(false));
    let host = Border::create();
    size(&host, 175.0, 175.0);
    align(&host, 0, 0);
    Border::set_child(&host, Some(&sv)).expect("child");
    let root = load(&host);
    let focused = || uno_element::FocusManager::get_focused_element(&root.content_root().xaml_root());
    assert!(focused().is_none(), "nothing has focus before the press");

    let (x, y) = center(&host);
    let left = uno_host::input_event::UNO_INPUT_FLAG_LEFT_BUTTON;
    send(
        &root,
        support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, x, y, TS)
            .with_flags(left | UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_IN_RANGE)
            .with_update_kind(1),
    );
    send(
        &root,
        support::pointer_event(InputKind::PointerUp, 1, PointerDeviceKind::Mouse, x, y, TS + 1_000_000)
            .with_flags(UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_IN_RANGE)
            .with_update_kind(2),
    );
    root.pump();

    assert!(focused().is_some_and(|element| element.ptr_eq(&items)), "the ItemsControl has focus");
}

// ---- Replayed pointer moves (WinUI PointerInputProcessor.cpp:373; plan 11-18) ----

thread_local! {
    /// `IsGenerated` and X of every `PointerMoved` the content got.
    static MOVES: RefCell<Vec<(bool, f64)>> = const { RefCell::new(Vec::new()) };
    /// The root that gets one more move from the handler of the next generated one.
    static SEND_FROM_HANDLER: RefCell<Option<std::rc::Rc<uno_element::ContentRoot>>> = const { RefCell::new(None) };
}

extern "C" fn record_move(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let pointer = args.payload::<PointerRoutedEventArgs>().expect("pointer args");
    let (generated, x) = (pointer.is_generated(), pointer.current_point().position.x);
    MOVES.with(|log| log.borrow_mut().push((generated, x)));
    if generated && let Some(root) = SEND_FROM_HANDLER.take() {
        window_input(&root, &mouse_move(70.0)).expect("valid input event");
    }
}

fn mouse_move(x: f64) -> InputEvent<'static> {
    support::pointer_event(InputKind::PointerMove, 1, PointerDeviceKind::Mouse, x, 100.0, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY)
}

/// The mouse rests on the content at x = 50, and a scroll without animation moves the content
/// under it.
fn scroll_under_a_resting_mouse(root: &support::TestRoot, content: &Strong<DependencyObject>, sv: &Strong<DependencyObject>) {
    UIElement::add_handler(content, EventIndex(EVENT_UIELEMENT_POINTERMOVED), record_move, std::ptr::null_mut(), None, false);
    send(root, mouse_move(50.0));
    ScrollViewer::change_view_with_animation(sv, None, Some(100.0), None, true).expect("finite");
    frames(root, &mut 0, 1);
}

#[test]
fn a_move_replayed_after_a_scroll_is_generated() {
    let content = tall_border(180.0, 1000.0);
    let sv = scroll_viewer(200.0, 200.0, &content);
    let root = load(&sv);
    scroll_under_a_resting_mouse(&root, &content, &sv);
    send(&root, mouse_move(60.0));
    assert_eq!(MOVES.take(), [(false, 50.0), (true, 50.0), (false, 60.0)]);
}

/// The event waits in the queue until the replay is over, and it is a real one.
#[test]
fn a_move_sent_from_the_handler_of_a_replayed_one_is_not_generated() {
    let content = tall_border(180.0, 1000.0);
    let sv = scroll_viewer(200.0, 200.0, &content);
    let root = load(&sv);
    SEND_FROM_HANDLER.set(Some(root.content_root()));
    scroll_under_a_resting_mouse(&root, &content, &sv);
    assert_eq!(MOVES.take(), [(false, 50.0), (true, 50.0), (false, 70.0)]);
}

// ---- Single snap points (13-03 Task 1) ----

/// Twenty boxes of 100 px in a view of 200 px with this `SnapPointsType`. The finger moves the
/// content to 80 px, then lifts 40 px further, still fast. Returns where the content comes to rest.
fn release_past_a_snap_point(snap_points_type: i64) -> f64 {
    let boxes: Vec<_> = (0..20).map(|_| tall_border(180.0, 100.0)).collect();
    let sv = scroll_viewer(200.0, 200.0, &stack_panel(false, &boxes.iter().collect::<Vec<_>>()));
    set(&sv, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE, Value::Enum(snap_points_type));
    let root = load(&sv);
    send(&root, touch(InputKind::PointerDown, 100.0, 190.0, 1000.0));
    // The first 10 px are the start distance.
    for (i, y) in [180.0, 160.0, 140.0, 120.0, 100.0].into_iter().enumerate() {
        send(&root, touch(InputKind::PointerMove, 100.0, y, 1008.0 + 8.0 * i as f64));
        root.pump();
    }
    assert_eq!(ScrollViewer::vertical_offset(&sv), 80.0);
    send(&root, touch(InputKind::PointerUp, 100.0, 60.0, 1048.0));
    frames(&root, &mut 0, 300);
    assert!(!ScrollViewer::is_in_manipulation(&sv));
    ScrollViewer::vertical_offset(&sv)
}

/// The content stands at 120 px when the finger lets go: the next point forwards is 200, not 100.
#[test]
fn a_single_snap_counts_the_last_movement_of_the_release() {
    assert_eq!(release_past_a_snap_point(4), 200.0, "MandatorySingle");
}

/// Without a mandatory point the content goes where the coast would end, from 120 px on.
#[test]
fn an_optional_single_snap_runs_the_way_of_the_coast() {
    let rest = release_past_a_snap_point(3);
    assert!(rest > 220.0, "the content rests at {rest} px");
}

/// The Fluent parts with the two scroll bars, without a look.
fn template_with_scroll_bars(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let grid = Grid::create();
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    support::append_child(&grid, &presenter);
    for (name, orientation) in [("VerticalScrollBar", 0), ("HorizontalScrollBar", 1)] {
        let bar = ScrollBar::create();
        set(&bar, PROP_SCROLLBAR_ORIENTATION, Value::Enum(orientation));
        cx.register_name(name, &bar).expect("name");
        support::append_child(&grid, &bar);
    }
    grid
}

/// Pixel content: an arrow is 16 px and the track the size of the ScrollViewer, both animated
/// (`OnVerticalScrollBarScrolled`, ScrollViewer.cs:1148). The thumb applies its value at once.
#[test]
fn the_scroll_bar_moves_pixel_content_by_sixteen_pixels_and_by_its_size() {
    let sv = templated_with(template_with_scroll_bars, &tall_border(2000.0, 2000.0));
    size(&sv, 200.0, 300.0);
    align(&sv, 0, 0);
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1));
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1));
    let root = load(&sv);
    let mut now = 0;
    for (part, page, offset) in [
        ("VerticalScrollBar", 300.0, ScrollViewer::vertical_offset as fn(&DependencyObject) -> f64),
        ("HorizontalScrollBar", 200.0, ScrollViewer::horizontal_offset),
    ] {
        let bar = Control::get_template_child(&sv, part).expect("scroll bar");
        for (scroll_event_type, new_value, expected, animated) in [
            (ScrollEventType::SmallIncrement, 0.0, 16.0, true),
            (ScrollEventType::LargeIncrement, 0.0, 16.0 + page, true),
            (ScrollEventType::SmallDecrement, 0.0, page, true),
            (ScrollEventType::LargeDecrement, 0.0, 0.0, true),
            (ScrollEventType::ThumbTrack, 700.0, 700.0, false),
        ] {
            let before = offset(&sv);
            let mut args = RoutedEventArgs::new();
            args.set_payload(ScrollEventArgs { scroll_event_type, new_value });
            uno_element::raise_direct_event(&bar, EventIndex(EVENT_SCROLLBAR_SCROLL), &mut args);
            assert_eq!(offset(&sv), if animated { before } else { expected }, "{part} {scroll_event_type:?}: at once");
            frames(&root, &mut now, 60);
            assert_eq!(offset(&sv), expected, "{part} {scroll_event_type:?}");
        }
    }
}

// ---- The end of a motion of an item panel (13-05) ----

thread_local! {
    /// The offset of each ViewChanged, and whether it was an intermediate one.
    static VIEWS: RefCell<Vec<(f64, bool)>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_view(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let payload = args.payload::<ScrollViewerViewChangedEventArgs>().expect("ViewChanged args");
    VIEWS.with_borrow_mut(|views| views.push((ScrollViewer::vertical_offset(sender), payload.is_intermediate)));
}

fn list_box_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let sv = templated(&uno_element::ItemsPresenter::create());
    cx.register_name("ScrollViewer", &sv).expect("ScrollViewer");
    sv
}

fn virtualizing_panel(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    uno_element::virtualization::virtualizing_stack_panel::VirtualizingStackPanel::create()
}

/// A ListBox with an item panel in a Grid: 100 items of 30 px in a view of 300 px. `on_size` is called
/// with the Grid when item 20 gets its size, which is when the list first comes near it.
struct ItemList {
    root: support::TestRoot,
    grid: Box<Strong<DependencyObject>>,
    list: Strong<DependencyObject>,
}

type Handler = extern "C" fn(*mut c_void, &DependencyObject, &mut RoutedEventArgs);

impl ItemList {
    fn new(snap_points_type: i64, on_size: Option<Handler>) -> ItemList {
        use uno_element::selectors::{list_box::ListBox, list_box_item::ListBoxItem};
        let list = ListBox::create();
        let template = ControlTemplate::create_for_target(
            TypeIndex(uno_meta::tables::TYPE_LISTBOX),
            TemplateFactory::new(list_box_template),
        );
        Control::set_template(&list, Some(&template)).expect("template");
        let panel = uno_element::ItemsPanelTemplate::create(TemplateFactory::new(virtualizing_panel));
        ItemsControl::set_items_panel(&list, Some(&panel)).expect("ItemsPanel");
        let grid = Box::new(Grid::create());
        for index in 0..100 {
            let item = ListBoxItem::create();
            size(&item, f64::NAN, 30.0);
            if index == 20
                && let Some(handler) = on_size
            {
                let ctx = std::ptr::from_ref(&*grid).cast_mut().cast();
                let event = EventIndex(uno_meta::tables::EVENT_FRAMEWORKELEMENT_SIZECHANGED);
                UIElement::add_handler(&item, event, handler, ctx, None, false);
            }
            uno_element::ItemCollection::append(&ItemsControl::items(&list), Value::Object(item));
        }
        size(&list, 200.0, 300.0);
        align(&list, 0, 0);
        support::append_child(&grid, &list);
        let root = load(&grid);
        let list = ItemList { root, grid, list };
        set(&list.sv(), PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE, Value::Enum(snap_points_type));
        UIElement::add_handler(&list.sv(), ScrollViewer::VIEW_CHANGED, record_view, std::ptr::null_mut(), None, false);
        VIEWS.take();
        list
    }

    fn sv(&self) -> Strong<DependencyObject> {
        Control::template_root(&self.list).expect("ScrollViewer")
    }

    /// A finger moves the list up by `way` px in three moves, with no layout and no frame.
    fn moves(&self, way: f64, step_ms: f64) {
        send(&self.root, touch(InputKind::PointerDown, 100.0, 290.0, 1000.0));
        // The first 10 px are the start distance.
        for step in 0..=3 {
            let y = 280.0 - way * f64::from(step) / 3.0;
            send(&self.root, touch(InputKind::PointerMove, 100.0, y, 1000.0 + step_ms * f64::from(step + 1)));
        }
    }

    fn lifts(&self, way: f64, step_ms: f64) {
        send(&self.root, touch(InputKind::PointerUp, 100.0, 280.0 - way, 1000.0 + step_ms * 4.0));
    }

    fn two_layouts(&self) {
        for _ in 0..2 {
            self.root.pump();
            UIElement::invalidate_measure(&self.sv());
            self.root.layout().expect("layout");
        }
        self.root.pump();
    }
}

/// The last view is the only final one.
#[track_caller]
fn assert_ends_once(offset: f64, what: &str) {
    let views = VIEWS.take();
    let is_right = views.split_last().is_some_and(|(last, before)| {
        (last.0 - offset).abs() < 1e-9 && !last.1 && before.iter().all(|(_, is_intermediate)| *is_intermediate)
    });
    assert!(is_right, "{what}: {views:?}, expected one final view at {offset}");
}

/// The panel knows its new offset only after its measure, so that runs before the final view.
#[test]
fn a_release_before_the_layout_ends_once() {
    // (SnapPointsType, ms between the moves, px, items)
    for (snap_points_type, step_ms, way, expected) in
        [(0, 500.0, 45.0, 1.5), (2, 500.0, 50.0, 2.0), (4, 500.0, 40.0, 1.0), (4, 8.0, 9.0, 1.0), (4, 8.0, 40.0, 2.0)]
    {
        let what = format!("type {snap_points_type}, {way} px in steps of {step_ms} ms");
        let list = ItemList::new(snap_points_type, None);
        watch(&list.sv());
        list.moves(way, step_ms);
        assert_eq!(VIEWS.take(), [], "{what}: no frame, no view");
        list.lifts(way, step_ms);
        assert_ends_once(expected, &what);
        let events = order(&take(&list.sv()));
        assert!(is_one_gesture(&events), "{what}: {events}");
        assert!(!ScrollViewer::is_in_manipulation(&list.sv()), "{what}");
        list.two_layouts();
        assert_eq!(VIEWS.take(), [], "{what}: nothing follows");
        assert_eq!(order(&take(&list.sv())), "", "{what}: nothing follows");
        assert!((ScrollViewer::vertical_offset(&list.sv()) - expected).abs() < 1e-9, "{what}");
    }
}

thread_local! {
    static CALLS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The Grid of [`ItemList`].
fn grid_of<'a>(ctx: *mut c_void) -> &'a Strong<DependencyObject> {
    CALLS.set(CALLS.get() + 1);
    // SAFETY: `ItemList` keeps the box of the Grid as long as its tree.
    unsafe { &*ctx.cast::<Strong<DependencyObject>>() }
}

fn children(grid: &DependencyObject) -> Strong<DependencyObject> {
    uno_element::Panel::children(grid).expect("Children")
}

fn list_in(grid: &DependencyObject) -> Strong<DependencyObject> {
    match uno_element::UIElementCollection::get_at(&children(grid), 0) {
        Ok(Value::Object(list)) => list,
        other => panic!("no list: {other:?}"),
    }
}

extern "C" fn take_the_list_out(ctx: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    uno_element::UIElementCollection::clear(&children(grid_of(ctx))).expect("clear");
}

extern "C" fn take_the_template_away(ctx: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    Control::set_template(&list_in(grid_of(ctx)), None).expect("template");
}

thread_local! {
    static WINDOW: RefCell<Option<std::rc::Rc<uno_element::ContentRoot>>> = const { RefCell::new(None) };
}

/// As in a handler that shows a modal window of the system, which takes the next input.
extern "C" fn lift_the_finger(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    let Some(window) = WINDOW.take() else {
        return;
    };
    CALLS.set(CALLS.get() + 1);
    window_input(&window, &touch(InputKind::PointerUp, 100.0, 80.0, 3000.0)).expect("input");
}

extern "C" fn scroll_on(ctx: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    let sv = Control::template_root(&list_in(grid_of(ctx))).expect("ScrollViewer");
    ScrollViewer::change_view_with_animation(&sv, None, Some(30.0), None, true).expect("ChangeView");
}

/// The layout at the end of a motion runs handlers of the app, and one takes the ScrollViewer away.
#[test]
fn a_list_that_goes_away_in_the_last_layout_ends_once() {
    for (what, handler) in [("list", take_the_list_out as Handler), ("template", take_the_template_away)] {
        CALLS.set(0);
        let list = ItemList::new(0, Some(handler));
        let sv = list.sv();
        list.moves(200.0, 500.0);
        assert_eq!(CALLS.get(), 0, "{what}: item 20 is far away before the layout");
        list.lifts(200.0, 500.0);
        assert_eq!(CALLS.get(), 1, "{what}: the last layout shows item 20");
        let views = VIEWS.take();
        assert_eq!(views.len(), 1, "{what}: {views:?}");
        assert!(!views[0].1, "{what}: {views:?}");
        assert!(!ScrollViewer::is_in_manipulation(&sv), "{what}");
        list.root.pump();
        list.root.layout().expect("layout");
        list.root.pump();
        assert_eq!(VIEWS.take(), [], "{what}: nothing follows");
        // The Grid lives on without the list.
        assert_eq!(uno_element::UIElementCollection::size(&children(&list.grid)), u32::from(what == "template"));
    }
}

/// A handler in that layout scrolls: this is a motion of its own, and it has the last word.
#[test]
fn a_change_view_in_the_last_layout_wins() {
    CALLS.set(0);
    let list = ItemList::new(0, Some(scroll_on));
    list.moves(200.0, 500.0);
    list.lifts(200.0, 500.0);
    assert_eq!(CALLS.get(), 1);
    list.two_layouts();
    assert_eq!(ScrollViewer::vertical_offset(&list.sv()), 30.0);
    assert_eq!(VIEWS.take().last(), Some(&(30.0, false)));
    assert!(!ScrollViewer::is_in_manipulation(&list.sv()));
}

/// Inside a layout there is no second one: the measure that follows ends the motion.
#[test]
fn a_motion_that_ends_inside_a_layout_ends_once() {
    CALLS.set(0);
    let list = ItemList::new(2, Some(lift_the_finger));
    list.moves(200.0, 500.0);
    WINDOW.set(Some(list.root.content_root()));
    list.root.layout().expect("layout");
    assert_eq!(CALLS.get(), 1);
    list.root.pump();
    assert_ends_once(7.0, "in a layout");
    assert!(!ScrollViewer::is_in_manipulation(&list.sv()));
    list.two_layouts();
    assert_eq!(VIEWS.take(), []);
}

// ---- The events of a gesture (13-07) ----

use view_events::{ViewEvent, changing, is_one_gesture, order, put_back, take, take_unchecked, view, watch};

/// Two layouts and some frames after the end: nothing follows.
#[track_caller]
fn assert_nothing_follows(root: &support::TestRoot, now: &mut u64, sv: &Strong<DependencyObject>, what: &str) {
    for _ in 0..2 {
        UIElement::invalidate_measure(sv);
        root.layout().expect("layout");
        frames(root, now, 2);
    }
    assert_eq!(order(&take(sv)), "", "{what}: something follows");
}

/// A finger on [`flung_fixture`] that goes up 50 px in five moves with a frame after each. The first
/// 10 px are the start distance. `rest_ms` is the time before it lifts.
fn finger_goes_up(root: &support::TestRoot, now: &mut u64, start_ms: f64) {
    send(root, touch(InputKind::PointerDown, 200.0, 300.0, start_ms));
    frames(root, now, 1);
    for step in 1..=5 {
        send(root, touch(InputKind::PointerMove, 200.0, 300.0 - 10.0 * f64::from(step), start_ms + 8.0 * f64::from(step)));
        frames(root, now, 1);
    }
}

fn finger_lifts(root: &support::TestRoot, now: &mut u64, time_ms: f64) {
    send(root, touch(InputKind::PointerUp, 200.0, 250.0, time_ms));
    frames(root, now, 1);
}

#[test]
fn a_pan_and_its_coast_are_one_gesture() {
    let (root, sv) = flung_fixture();
    watch(&sv);
    let mut now = 0;
    finger_goes_up(&root, &mut now, 1000.0);
    let mut events = take(&sv);
    assert_eq!(order(&events), "Sgigigigi", "the finger");
    for args in changing(&events) {
        assert!(!args.is_inertial, "{args:?}");
        assert_eq!(args.final_view, args.next_view);
    }
    send(&root, touch(InputKind::PointerUp, 200.0, 250.0, 1040.0));
    let mut coast = Vec::new();
    while ScrollViewer::is_fling_running(&sv) {
        coast.extend(take(&sv));
        assert_eq!(order(&coast).replace("gi", ""), "", "the coast runs still");
        frames(&root, &mut now, 1);
    }
    coast.extend(take(&sv));
    let rest = ScrollViewer::vertical_offset(&sv);
    let inertial = changing(&coast);
    assert!(inertial.len() > 10, "{}", order(&coast));
    for args in inertial {
        assert!(args.is_inertial, "{args:?}");
        assert!((args.final_view.vertical_offset - rest).abs() <= 1.0, "{args:?}, it stands at {rest}");
    }
    events.extend(coast);
    assert!(is_one_gesture(&order(&events)), "{}", order(&events));
    assert!(!ScrollViewer::is_in_manipulation(&sv));
    assert_nothing_follows(&root, &mut now, &sv, "the coast");
}

/// The end view of a coast that reaches the edge is the edge.
#[test]
fn a_coast_names_the_edge_where_it_stops() {
    let sv = scroll_viewer(400.0, 600.0, &tall_border(380.0, 900.0));
    let root = load(&sv);
    watch(&sv);
    flick_up(&root, 200.0, 500.0, 1000.0);
    let mut now = 0;
    settle(&root, &mut now, &sv);
    let events = take(&sv);
    let inertial: Vec<_> = changing(&events).into_iter().filter(|args| args.is_inertial).collect();
    assert!(!inertial.is_empty());
    assert!(inertial.iter().all(|args| args.final_view.vertical_offset == 300.0), "{inertial:?}");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 300.0);
    assert!(order(&events).ends_with("FC"), "{}", order(&events));
}

#[test]
fn a_finger_that_moves_nothing_raises_nothing() {
    let (root, sv) = flung_fixture();
    watch(&sv);
    let mut now = 0;
    for (what, to_y) in [("tap", 300.0), ("less than the start distance", 295.0), ("beyond the edge", 380.0)] {
        send(&root, touch(InputKind::PointerDown, 200.0, 300.0, 1000.0));
        send(&root, touch(InputKind::PointerMove, 200.0, to_y, 1500.0));
        frames(&root, &mut now, 1);
        send(&root, touch(InputKind::PointerUp, 200.0, to_y, 2000.0));
        frames(&root, &mut now, 2);
        assert_nothing_follows(&root, &mut now, &sv, what);
        assert!(!ScrollViewer::is_in_manipulation(&sv), "{what}");
    }
}

/// Each way to end a gesture ends it once, and what comes later adds nothing.
#[test]
fn every_end_of_a_gesture_comes_once() {
    fn change_view(sv: &DependencyObject, offset: f64, disable_animation: bool) {
        ScrollViewer::change_view_with_animation(sv, None, Some(offset), None, disable_animation).expect("ChangeView");
    }
    fn take_out(root: &support::TestRoot) {
        root.set_content(&Border::create());
        root.layout().expect("layout");
    }
    type End = fn(&support::TestRoot, &Strong<DependencyObject>);
    // Whether the finger is still down, what happens, and whether the finger still lifts after it.
    let ends: [(&str, bool, End, bool); 16] = [
        ("release", true, |_, _| {}, true),
        ("cancel", true, |root, _| send(root, touch(InputKind::PointerCancel, 200.0, 250.0, 1100.0)), false),
        ("unload", true, |root, _| take_out(root), true),
        ("no template", true, |root, sv| {
            Control::set_template(sv, None).expect("template");
            root.layout().expect("layout");
        }, true),
        ("ChangeView", true, |_, sv| change_view(sv, 500.0, true), true),
        ("animated ChangeView", true, |_, sv| change_view(sv, 500.0, false), true),
        ("ChangeView before the last movement", true, |root, sv| {
            change_view(sv, 500.0, true);
            send(root, touch(InputKind::PointerMove, 200.0, 240.0, 1100.0));
        }, true),
        ("press on the coast", false, |root, _| {
            send(root, touch(InputKind::PointerDown, 200.0, 250.0, 1500.0));
        }, true),
        ("ChangeView in the coast", false, |_, sv| change_view(sv, 500.0, true), false),
        ("animated ChangeView in the coast", false, |_, sv| change_view(sv, 500.0, false), false),
        ("ChangeView to where the coast is", false, |_, sv| {
            let presenter = ScrollViewer::presenter(sv).expect("presenter");
            change_view(sv, ScrollContentPresenter::vertical_offset(&presenter), true);
        }, false),
        ("wheel in the coast", false, |root, _| wheel(root, 200.0, 250.0, -120, 0), false),
        ("no content", true, |_, sv| ContentControl::set_content(sv, Value::Null).expect("content"), true),
        ("no content in the coast", false, |_, sv| {
            ContentControl::set_content(sv, Value::Null).expect("content");
        }, false),
        ("unload in the coast", false, |root, _| take_out(root), false),
        ("unload in an animated ChangeView in the coast", false, |root, sv| {
            change_view(sv, 500.0, false);
            frames(root, &mut 100_000_000_000, 2);
            take_out(root);
        }, false),
    ];
    let mut wrong = Vec::new();
    for (what, is_down, end, lifts) in ends {
        let (root, sv) = flung_fixture();
        watch(&sv);
        let mut now = 0;
        finger_goes_up(&root, &mut now, 1000.0);
        if !is_down {
            finger_lifts(&root, &mut now, 1040.0);
            frames(&root, &mut now, 3);
            assert!(ScrollViewer::is_fling_running(&sv), "{what}");
            assert!(!order(&take_keep(&sv)).contains(['F', 'C']), "{what}");
        }
        end(&root, &sv);
        frames(&root, &mut now, 1);
        if lifts {
            // The finger rested: no coast.
            finger_lifts(&root, &mut now, 3000.0);
        }
        for _ in 0..60 {
            frames(&root, &mut now, 1);
        }
        let order = order(&take(&sv));
        let ended_right = order.starts_with('S') && order.ends_with("FC");
        let once = |letter| order.matches(letter).count() == 1;
        if !(ended_right && once('S') && once('F') && once('C')) || ScrollViewer::is_in_manipulation(&sv) {
            wrong.push(format!("{what}: {order}"));
        }
        assert_nothing_follows(&root, &mut now, &sv, what);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The events so far, which stay.
fn take_keep(sv: &Strong<DependencyObject>) -> Vec<ViewEvent> {
    let events = take(sv);
    view_events::put_back(sv, &events);
    events
}

/// The inner one is at its end: it hands the finger on and says nothing.
#[test]
fn only_the_scroll_viewer_that_moves_raises() {
    let inner = scroll_viewer(180.0, 200.0, &tall_border(160.0, 1000.0));
    let outer = scroll_viewer(200.0, 300.0, &stack_panel(false, &[&inner, &tall_border(180.0, 1000.0)]));
    let root = load(&outer);
    let mut now = 0;
    ScrollViewer::change_view_with_animation(&inner, None, Some(800.0), None, true).expect("ChangeView");
    frames(&root, &mut now, 2);
    watch(&inner);
    watch(&outer);
    drag(&root, (100.0, 150.0, 90.0), 6, (1000.0, 50.0, 500.0));
    frames(&root, &mut now, 3);
    assert_eq!(order(&take(&inner)), "", "the inner one stands at its end");
    let outer_order = order(&take(&outer));
    assert!(outer_order.starts_with("Sg") && outer_order.ends_with("FC"), "{outer_order}");
    assert_eq!(ScrollViewer::vertical_offset(&outer), 50.0);

    // The inner one moves as far as it can, and the outer one goes on: two gestures.
    ScrollViewer::change_view_with_animation(&inner, None, Some(780.0), None, true).expect("ChangeView");
    frames(&root, &mut now, 2);
    let _ = (take(&inner), take(&outer));
    drag(&root, (100.0, 140.0, 80.0), 6, (5000.0, 50.0, 500.0));
    frames(&root, &mut now, 3);
    for (what, sv) in [("inner", &inner), ("outer", &outer)] {
        let order = order(&take(sv));
        assert!(order.starts_with("Sg") && order.ends_with("FC") && order.matches('C').count() == 1, "{what}: {order}");
    }
    assert_eq!((ScrollViewer::vertical_offset(&inner), ScrollViewer::vertical_offset(&outer)), (800.0, 80.0));
}

/// No finger: no DirectManipulation event.
#[test]
fn a_scroll_without_a_finger_is_no_gesture() {
    let (root, sv) = flung_fixture();
    watch(&sv);
    let mut now = 0;
    ScrollViewer::change_view_with_animation(&sv, None, Some(100.0), None, true).expect("ChangeView");
    let events = take(&sv);
    assert_eq!(order(&events), "gF", "ChangeView");
    let args = changing(&events)[0];
    assert!(!args.is_inertial && args.final_view == args.next_view && args.next_view.vertical_offset == 100.0, "{args:?}");
    assert_nothing_follows(&root, &mut now, &sv, "ChangeView");

    // WinUI's animated ChangeView is an inertia of DirectManipulation, and so is the mouse wheel.
    ScrollViewer::change_view(&sv, None, Some(400.0), None).expect("ChangeView");
    frames(&root, &mut now, 60);
    let animated = take(&sv);
    wheel(&root, 200.0, 300.0, -120, 0);
    run_frames(&root, &mut now, &[&sv]);
    let wheel = take(&sv);
    let end = ScrollViewer::vertical_offset(&sv);
    assert_eq!(end, 490.0);
    for (what, events, end) in [("animated ChangeView", animated, 400.0), ("wheel", wheel, end)] {
        let order = order(&events);
        assert!(is_one_gesture(&format!("S{order}C")), "{what}: {order}");
        assert!(changing(&events).len() > 3, "{what}: {order}");
        for args in changing(&events) {
            assert!(args.is_inertial, "{what}: {args:?}");
            assert!((args.final_view.vertical_offset - end).abs() < 0.01, "{what}: {args:?}");
        }
    }
    assert_nothing_follows(&root, &mut now, &sv, "wheel");
}

/// Its offset counts items, and is known only after a layout. The order is the same.
#[test]
fn an_item_panel_raises_the_same_events() {
    let list = ItemList::new(0, None);
    let sv = list.sv();
    watch(&sv);
    let mut now = 0;
    send(&list.root, touch(InputKind::PointerDown, 100.0, 290.0, 1000.0));
    for step in 0..=3 {
        let y = 280.0 - 15.0 * f64::from(step);
        send(&list.root, touch(InputKind::PointerMove, 100.0, y, 1000.0 + 500.0 * f64::from(step + 1)));
        frames(&list.root, &mut now, 1);
    }
    send(&list.root, touch(InputKind::PointerUp, 100.0, 235.0, 5000.0));
    frames(&list.root, &mut now, 2);
    let events = take(&sv);
    assert_eq!(order(&events), "SgigigiFC");
    let offsets: Vec<_> = changing(&events)
        .into_iter()
        .map(|args| {
            assert_eq!(args.next_view, args.final_view);
            args.next_view.vertical_offset
        })
        .collect();
    assert_eq!(offsets, [0.5, 1.0, 1.5]);

    // The coast: the end is not named.
    list.moves(100.0, 8.0);
    list.lifts(100.0, 8.0);
    settle(&list.root, &mut now, &sv);
    let events = take(&sv);
    assert!(changing(&events).iter().all(|args| args.next_view == args.final_view));
    assert!(changing(&events).iter().any(|args| args.is_inertial));
    let order = order(&events);
    assert!(order.starts_with("Sg") && order.ends_with("FC") && order.matches(['S', 'F', 'C']).count() == 3, "{order}");
    assert_nothing_follows(&list.root, &mut now, &sv, "item panel");
}

/// What a handler of ViewChanging does once.
extern "C" fn act_once(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    if let Some(act) = ACT.take() {
        act(sender);
    }
}

thread_local! {
    static ACT: std::cell::Cell<Option<fn(&DependencyObject)>> = const { std::cell::Cell::new(None) };
}

fn act_in(sv: &Strong<DependencyObject>, event: u32) {
    UIElement::add_handler(sv, EventIndex(event), act_once, std::ptr::null_mut(), None, false);
}

const EVENTS_OF_A_GESTURE: [(&str, u32); 4] = [
    ("Started", uno_meta::tables::EVENT_SCROLLVIEWER_DIRECTMANIPULATIONSTARTED),
    ("ViewChanging", uno_meta::tables::EVENT_SCROLLVIEWER_VIEWCHANGING),
    ("ViewChanged", uno_meta::tables::EVENT_SCROLLVIEWER_VIEWCHANGED),
    ("Completed", uno_meta::tables::EVENT_SCROLLVIEWER_DIRECTMANIPULATIONCOMPLETED),
];

/// The handler of an event scrolls once, and the gesture still ends once. Its scroll wins; only after
/// Started, which comes before the first movement, the finger goes on from there. For ViewChanged and
/// Completed this is the end of the gesture.
#[test]
fn a_change_view_in_a_handler_wins() {
    fn jump(sv: &DependencyObject) {
        ScrollViewer::change_view_with_animation(sv, None, Some(700.0), None, true).expect("ChangeView");
    }
    fn glide(sv: &DependencyObject) {
        ScrollViewer::change_view(sv, None, Some(700.0), None).expect("ChangeView");
    }
    for (name, event) in EVENTS_OF_A_GESTURE {
        for (how, act, after_start) in [("jump", jump as fn(&DependencyObject), 740.0), ("glide", glide, 40.0)] {
            for coasts in [false, true] {
                if name == "Started" && coasts {
                    // It comes before the coast.
                    continue;
                }
                let what = format!("{how} in {name}, coasts {coasts}");
                let (root, sv) = flung_fixture();
                watch(&sv);
                act_in(&sv, event);
                let mut now = 0;
                send(&root, touch(InputKind::PointerDown, 200.0, 300.0, 1000.0));
                send(&root, touch(InputKind::PointerMove, 200.0, 290.0, 1008.0));
                if !coasts && name != "ViewChanged" {
                    ACT.set(Some(act));
                }
                send(&root, touch(InputKind::PointerMove, 200.0, 250.0, 1016.0));
                if coasts {
                    finger_lifts(&root, &mut now, 1016.0);
                    frames(&root, &mut now, 3);
                    assert!(ScrollViewer::is_fling_running(&sv), "{what}");
                    ACT.set(Some(act));
                } else {
                    if name == "ViewChanged" {
                        // The last one, which is final.
                        root.pump();
                        ACT.set(Some(act));
                    }
                    finger_lifts(&root, &mut now, 3000.0);
                }
                settle(&root, &mut now, &sv);
                frames(&root, &mut now, 60);
                let events = take(&sv);
                let order = order(&events);
                let expected = if name == "Started" { after_start } else { 700.0 };
                assert_eq!(ScrollViewer::vertical_offset(&sv), expected, "{what}: {order}");
                let gesture = order.split_inclusive('C').next().unwrap_or_default();
                let count = |letter| order.matches(letter).count();
                assert_eq!((count('S'), count('C')), (1, 1), "{what}: {order}");
                assert!(gesture.starts_with('S') && gesture.ends_with("FC"), "{what}: {order}");
                assert!(!ScrollViewer::is_in_manipulation(&sv), "{what}");
                assert_nothing_follows(&root, &mut now, &sv, &what);
            }
        }
    }
}

/// The events of an item panel come from its measure, which goes on after the handler.
#[test]
fn a_change_view_in_a_handler_of_an_item_panel_wins() {
    fn jump(sv: &DependencyObject) {
        ScrollViewer::change_view_with_animation(sv, None, Some(30.0), None, true).expect("ChangeView");
    }
    for (name, event, expected) in [
        ("ViewChanging", uno_meta::tables::EVENT_SCROLLVIEWER_VIEWCHANGING, "SgiggiFC"),
        ("ViewChanged", uno_meta::tables::EVENT_SCROLLVIEWER_VIEWCHANGED, "SgigigFC"),
        ("Completed", uno_meta::tables::EVENT_SCROLLVIEWER_DIRECTMANIPULATIONCOMPLETED, "SgigiFCgF"),
    ] {
        let list = ItemList::new(0, None);
        let sv = list.sv();
        watch(&sv);
        act_in(&sv, event);
        let mut now = 0;
        list.moves(20.0, 500.0);
        frames(&list.root, &mut now, 1);
        ACT.set(Some(jump));
        send(&list.root, touch(InputKind::PointerMove, 100.0, 245.0, 3500.0));
        frames(&list.root, &mut now, 1);
        send(&list.root, touch(InputKind::PointerUp, 100.0, 245.0, 5000.0));
        frames(&list.root, &mut now, 5);
        let order = order(&take(&sv));
        assert_eq!(ScrollViewer::vertical_offset(&sv), 30.0, "{name}: {order}");
        assert_eq!(order, expected, "{name}");
        assert_nothing_follows(&list.root, &mut now, &sv, name);
    }
}

/// A handler of ViewChanging that wants the view that the properties still have.
#[test]
fn a_handler_of_view_changing_can_bring_the_old_view_back() {
    fn stay(sv: &DependencyObject) {
        let old = ScrollViewer::vertical_offset(sv);
        ScrollViewer::change_view_with_animation(sv, None, Some(old), None, true).expect("ChangeView");
    }
    let (root, sv) = flung_fixture();
    watch(&sv);
    act_in(&sv, uno_meta::tables::EVENT_SCROLLVIEWER_VIEWCHANGING);
    ACT.set(Some(stay));
    ScrollViewer::change_view_with_animation(&sv, None, Some(100.0), None, true).expect("ChangeView");
    // 100 is announced, then the old view again, which comes as a final one.
    let events = take_unchecked(&sv);
    assert_eq!(order(&events), "ggF");
    assert_eq!(events.last(), Some(&ViewEvent::Changed(view(&sv), false)));
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0);
    assert_nothing_follows(&root, &mut 0, &sv, "the old view");
}

/// The handler of each event takes the ScrollViewer out of the tree (T-13-20).
#[test]
fn a_scroll_viewer_that_a_handler_takes_out_ends_its_gesture() {
    thread_local! {
        static ROOT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    }
    fn take_out(_: &DependencyObject) {
        let grid = ROOT.take().expect("the Grid");
        uno_element::UIElementCollection::clear(&children(&grid)).expect("clear");
    }
    for (name, event) in EVENTS_OF_A_GESTURE {
        for coasts in [false, true] {
            let what = format!("{name}, coasts {coasts}");
            let sv = scroll_viewer(400.0, 600.0, &tall_border(380.0, 60000.0));
            let grid = Grid::create();
            support::append_child(&grid, &sv);
            let root = load(&grid);
            ROOT.set(Some(grid.clone()));
            watch(&sv);
            act_in(&sv, event);
            let mut now = 0;
            if !coasts {
                ACT.set(Some(take_out));
            }
            finger_goes_up(&root, &mut now, 1000.0);
            if coasts {
                finger_lifts(&root, &mut now, 1040.0);
                ACT.set(Some(take_out));
            } else {
                finger_lifts(&root, &mut now, 3000.0);
            }
            frames(&root, &mut now, if coasts { 600 } else { 5 });
            let order = order(&take(&sv));
            assert_eq!((order.matches('S').count(), order.matches('C').count()), (1, 1), "{what}: {order}");
            assert!(order.ends_with('C'), "{what}: {order}");
            assert!(!ScrollViewer::is_in_manipulation(&sv), "{what}");
            ACT.set(None);
            assert_nothing_follows(&root, &mut now, &sv, &what);
        }
    }
}

/// The view changes in one piece: zoom and offsets have one event each.
#[test]
fn a_change_view_with_zoom_raises_once() {
    let sv = scroll_viewer(200.0, 200.0, &tall_border(400.0, 400.0));
    set(&sv, uno_meta::tables::PROP_SCROLLVIEWER_ZOOMMODE, Value::Enum(1));
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1));
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1));
    let root = load(&sv);
    watch(&sv);
    ScrollViewer::change_view_with_animation(&sv, Some(30.0), Some(40.0), Some(2.0), true).expect("ChangeView");
    let events = take(&sv);
    assert_eq!(order(&events), "gF");
    let next = changing(&events)[0].next_view;
    assert_eq!((next.horizontal_offset, next.vertical_offset, next.zoom_factor), (30.0, 40.0, 2.0));
    assert_nothing_follows(&root, &mut 0, &sv, "zoom");
}

// ---- Two fingers, one on a list and one on the page around it ----

const LIST: usize = 0;
const PAGE: usize = 1;

/// A page of 400 x 400 px. Its first item is a list of 200 px height, the others are 100 px each. One
/// finger starts at y 150 on the list, the other one at y 350 on the page.
struct Hands {
    root: support::TestRoot,
    page: Strong<DependencyObject>,
    list: Strong<DependencyObject>,
    frame: u64,
    ms: f64,
    y: [f64; 2],
    down: support::FingersDown,
}

impl Hands {
    /// The list scrolls by `range` px, and the page has this kind of snap points at its items.
    fn on(range: f64, snap_points: i64) -> Hands {
        let list = scroll_viewer(400.0, 200.0, &tall_border(400.0, 200.0 + range));
        let items: Vec<_> = std::iter::once(list.clone()).chain((0..80).map(|_| tall_border(400.0, 100.0))).collect();
        let page = scroll_viewer(400.0, 400.0, &stack_panel(false, &items.iter().collect::<Vec<_>>()));
        set(&page, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE, Value::Enum(snap_points));
        let root = load(&page);
        watch(&page);
        Hands { root, page, list, frame: 0, ms: 1000.0, y: [150.0, 350.0], down: Default::default() }
    }

    fn send(&mut self, kind: InputKind, finger: usize) {
        let id = finger as u32 + 1;
        let mut event = touch(kind, 200.0, self.y[finger], self.ms).with_pointer(
            id,
            PointerDeviceKind::Touch,
            200.0,
            self.y[finger],
        );
        event.flags = event.flags & !UNO_INPUT_FLAG_PRIMARY | self.down.primary_flag(kind, id);
        send(&self.root, event);
        frames(&self.root, &mut self.frame, 1);
    }

    fn down(&mut self, finger: usize) {
        self.ms += 4.0;
        self.send(InputKind::PointerDown, finger);
    }

    /// `count` movements up by `step` px. The first one of a finger is the start distance.
    fn up_by(&mut self, finger: usize, step: f64, count: usize) {
        for _ in 0..count {
            self.ms += 4.0;
            self.y[finger] -= step;
            self.send(InputKind::PointerMove, finger);
        }
    }

    fn leave(&mut self, kind: InputKind, finger: usize, after_ms: f64) {
        self.ms += after_ms;
        self.send(kind, finger);
    }

    fn offset(&self) -> f64 {
        ScrollViewer::vertical_offset(&self.page)
    }

    /// The gesture of the page has begun and goes on, also when time passes.
    #[track_caller]
    fn assert_goes_on(&mut self, what: &str) {
        let (at, events) = (self.offset(), take(&self.page));
        frames(&self.root, &mut self.frame, 40);
        let later = order(&take(&self.page));
        put_back(&self.page, &events);
        let events = order(&events);
        assert!(ScrollViewer::is_in_manipulation(&self.page), "{what}: {events} {later}");
        assert!(events.starts_with('S') && !events.contains(['F', 'C']), "{what}: {events}");
        assert_eq!((self.offset(), later.as_str()), (at, ""), "{what}: it moves without a finger");
    }

    /// The page comes to rest with one gesture behind it, and a scroll of the app is a final view again.
    #[track_caller]
    fn assert_ended_once(&mut self, what: &str) {
        settle(&self.root, &mut self.frame, &self.page);
        frames(&self.root, &mut self.frame, 40);
        let events = order(&take(&self.page));
        let count = |letter| events.matches(letter).count();
        assert_eq!((count('S'), count('F'), count('C')), (1, 1, 1), "{what}: {events}");
        assert!(events.starts_with('S') && events.ends_with("FC"), "{what}: {events}");
        self.assert_is_free(what);
    }

    #[track_caller]
    fn assert_is_free(&mut self, what: &str) {
        assert!(!ScrollViewer::is_in_manipulation(&self.page), "{what}");
        assert_nothing_follows(&self.root, &mut self.frame, &self.page, what);
        let to = if self.offset() == 1000.0 { 1100.0 } else { 1000.0 };
        ScrollViewer::change_view_with_animation(&self.page, None, Some(to), None, true).expect("ChangeView");
        assert_eq!(order(&take(&self.page)), "gF", "{what}: a scroll of the app");
    }
}

/// Every way in which the finger of the list leaves, whether it has moved the page or not. The finger of
/// the page pans on, so nothing of the page ends, snaps or coasts.
#[test]
fn a_finger_that_leaves_the_list_does_not_end_the_gesture_of_the_page() {
    let mut wrong = Vec::new();
    for (moves, range) in [("the list follows", 1000.0), ("the list comes to its end", 30.0), ("the list is at its end", 20.0)] {
        for snap_points in [0, 2, 4] {
            for (leaves, kind, after_ms, inertia) in [
                ("fast", InputKind::PointerUp, 4.0, true),
                ("after a rest", InputKind::PointerUp, 300.0, true),
                ("without inertia", InputKind::PointerUp, 4.0, false),
                ("cancelled", InputKind::PointerCancel, 4.0, true),
            ] {
                let what = format!("{moves}, snap points {snap_points}, {leaves}");
                let run = || {
                    let mut hands = Hands::on(range, snap_points);
                    for sv in [&hands.page, &hands.list] {
                        set(sv, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(inertia));
                    }
                    if range == 20.0 {
                        ScrollViewer::change_view_with_animation(&hands.list, None, Some(20.0), None, true).expect("ChangeView");
                        frames(&hands.root, &mut hands.frame, 1);
                    }
                    hands.down(PAGE);
                    hands.up_by(PAGE, 10.0, 4);
                    hands.down(LIST);
                    hands.up_by(LIST, 12.0, 6);
                    // The first 12 px are the start distance. What the list cannot take moves the page.
                    let taken = if range == 20.0 { 0.0 } else { range.min(60.0) };
                    assert_eq!(hands.offset(), 30.0 + 60.0 - taken, "{what}: two fingers, two manipulations");
                    hands.leave(kind, LIST, after_ms);
                    hands.assert_goes_on(&what);
                    let at = hands.offset();
                    hands.up_by(PAGE, 10.0, 2);
                    assert_eq!(hands.offset(), at + 20.0, "{what}: the finger that is left");
                    hands.leave(InputKind::PointerUp, PAGE, 300.0);
                    hands.assert_ended_once(&what);
                };
                if let Err(error) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
                    wrong.push(error.downcast_ref::<String>().cloned().unwrap_or(what));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of 36: {wrong:#?}", wrong.len());
}

/// The movement that comes with the release takes the list to its end, and the rest of it goes to the page.
#[test]
fn the_last_movement_of_the_list_does_not_end_the_gesture_of_the_page() {
    let mut hands = Hands::on(60.0, 2);
    hands.down(PAGE);
    hands.up_by(PAGE, 10.0, 4);
    hands.down(LIST);
    hands.up_by(LIST, 10.0, 6);
    assert_eq!((ScrollViewer::vertical_offset(&hands.list), hands.offset()), (50.0, 30.0));
    hands.y[LIST] -= 25.0;
    hands.leave(InputKind::PointerUp, LIST, 4.0);
    assert_eq!((ScrollViewer::vertical_offset(&hands.list), hands.offset()), (60.0, 45.0));
    hands.assert_goes_on("25 px with the release");
    hands.leave(InputKind::PointerUp, PAGE, 300.0);
    hands.assert_ended_once("25 px with the release");
}

/// The page coasts with the speed of the finger that lifts last, whatever the other one did.
#[test]
fn the_page_coasts_with_the_speed_of_the_last_finger() {
    // How far it coasts when a finger on the list has moved by `other` px in each step, and left `after`
    // movements before the end.
    let coast = |other: Option<f64>, after: usize| {
        let mut hands = Hands::on(20.0, 0);
        hands.down(PAGE);
        if other.is_some() {
            hands.down(LIST);
        } else {
            hands.ms += 4.0;
        }
        let steps = 12;
        for step in 0..steps {
            hands.up_by(PAGE, 6.0, 1);
            let Some(other) = other.filter(|_| step <= steps - after) else {
                hands.ms += 4.0;
                continue;
            };
            if step == steps - after {
                hands.leave(InputKind::PointerUp, LIST, 4.0);
            } else {
                hands.up_by(LIST, other, 1);
            }
        }
        let release = hands.offset();
        hands.leave(InputKind::PointerUp, PAGE, 4.0);
        assert!(ScrollViewer::is_fling_running(&hands.page), "{other:?}, {after}");
        settle(&hands.root, &mut hands.frame, &hands.page);
        let distance = hands.offset() - release;
        hands.assert_ended_once(&format!("{other:?}, {after}"));
        distance
    };
    let alone = coast(None, 0);
    assert!(alone > 50.0, "{alone}");
    let mut wrong = Vec::new();
    for other in [6.0, 14.0, 30.0] {
        for after in [1, 2, 4, 8] {
            let distance = coast(Some(other), after);
            if (distance - alone).abs() > 1.0 {
                wrong.push(format!("the other one goes {other} px each, and left {after} before: {distance}"));
            }
        }
    }
    assert!(wrong.is_empty(), "alone {alone} px: {wrong:#?}");
}

/// Both have moved the page. The one that lifts first, also a fast one, leaves it to the other.
#[test]
fn the_page_waits_for_the_finger_that_came_over_from_the_list() {
    for snap_points in [0, 2, 4] {
        let what = format!("snap points {snap_points}");
        let mut hands = Hands::on(20.0, snap_points);
        hands.down(PAGE);
        hands.up_by(PAGE, 10.0, 4);
        hands.down(LIST);
        hands.up_by(LIST, 12.0, 5);
        hands.up_by(PAGE, 10.0, 4);
        hands.leave(InputKind::PointerUp, PAGE, 4.0);
        hands.assert_goes_on(&what);
        let at = hands.offset();
        hands.up_by(LIST, 12.0, 1);
        assert_eq!(hands.offset(), at + 12.0, "{what}");
        hands.leave(InputKind::PointerUp, LIST, 300.0);
        hands.assert_ended_once(&what);
    }
}

/// A finger that moves only the list does not hold the page, so the page coasts.
#[test]
fn the_page_coasts_while_a_finger_is_on_the_list() {
    let mut hands = Hands::on(1000.0, 0);
    hands.down(LIST);
    hands.up_by(LIST, 10.0, 4);
    hands.down(PAGE);
    hands.up_by(PAGE, 10.0, 6);
    let release = hands.offset();
    hands.leave(InputKind::PointerUp, PAGE, 4.0);
    assert!(ScrollViewer::is_fling_running(&hands.page));
    hands.assert_ended_once("the finger on the list is still down");
    assert!(hands.offset() > release + 50.0);
    hands.up_by(LIST, 10.0, 1);
    hands.leave(InputKind::PointerUp, LIST, 300.0);
    frames(&hands.root, &mut hands.frame, 5);
    assert_eq!(order(&take(&hands.page)), "");
}

/// The app ends the gesture of the first finger, which stays down. A second one pans on. The first one
/// moves nothing any more, so its end is none for the page, and the second one need not wait for it.
#[test]
fn a_cancelled_finger_does_not_end_the_gesture_of_a_new_one() {
    for cancelled_first in [true, false] {
        for kind in [InputKind::PointerUp, InputKind::PointerCancel] {
            let what = format!("the cancelled one leaves first: {cancelled_first}, {kind:?}");
            let mut hands = Hands::on(1000.0, 0);
            hands.down(PAGE);
            hands.up_by(PAGE, 10.0, 4);
            assert!(UIElement::cancel_direct_manipulations(&hands.list), "{what}");
            // Not on the list, but the other finger of the two.
            hands.y[LIST] = 250.0;
            hands.down(LIST);
            hands.up_by(LIST, 10.0, 6);
            let release = hands.offset();
            if cancelled_first {
                hands.leave(kind, PAGE, 4.0);
                hands.assert_goes_on(&what);
                hands.leave(kind, LIST, 300.0);
            } else {
                hands.leave(kind, LIST, 4.0);
                settle(&hands.root, &mut hands.frame, &hands.page);
                assert_eq!(hands.offset() > release + 50.0, kind == InputKind::PointerUp, "{what}: the coast");
                hands.leave(kind, PAGE, 4.0);
            }
            hands.assert_ended_once(&what);
        }
    }
}

/// T-13-22: whatever takes the fingers of the page away, it does not stay held. Two fingers hold it; the
/// one of the list came over.
#[test]
fn a_page_never_stays_held() {
    type End = fn(&mut Hands);
    fn lift_both(hands: &mut Hands) {
        hands.leave(InputKind::PointerUp, PAGE, 300.0);
        hands.leave(InputKind::PointerUp, LIST, 300.0);
    }
    fn change_content(hands: &mut Hands) {
        ContentControl::set_content(&hands.page, Value::Object(tall_border(400.0, 9000.0))).expect("content");
        hands.root.layout().expect("layout");
    }
    // What happens, and how many gestures the page has had then.
    let ends: [(&str, usize, End); 11] = [
        ("both lift", 1, lift_both),
        ("both are cancelled", 1, |hands| {
            hands.leave(InputKind::PointerCancel, LIST, 4.0);
            hands.leave(InputKind::PointerCancel, PAGE, 4.0);
        }),
        // The host never says that it lifts.
        ("one is lost", 1, |hands| {
            hands.leave(InputKind::PointerCaptureLost, LIST, 4.0);
            hands.leave(InputKind::PointerUp, PAGE, 300.0);
        }),
        ("one is lost and comes back", 2, |hands| {
            hands.leave(InputKind::PointerCaptureLost, LIST, 4.0);
            hands.leave(InputKind::PointerUp, PAGE, 300.0);
            hands.up_by(LIST, 10.0, 1);
            hands.leave(InputKind::PointerUp, LIST, 300.0);
        }),
        // The press that comes instead ends the first one like a cancel.
        ("one is pressed twice", 1, |hands| {
            hands.down(LIST);
            hands.leave(InputKind::PointerUp, LIST, 300.0);
            hands.leave(InputKind::PointerUp, PAGE, 300.0);
        }),
        ("the app cancels both", 1, |hands| {
            assert!(UIElement::cancel_direct_manipulations(&hands.list));
            lift_both(hands);
        }),
        ("the app cancels both and one is lost", 1, |hands| {
            assert!(UIElement::cancel_direct_manipulations(&hands.list));
            hands.leave(InputKind::PointerCaptureLost, LIST, 4.0);
            hands.leave(InputKind::PointerUp, PAGE, 300.0);
        }),
        ("out of the tree and back", 1, |hands| {
            hands.root.set_content(&Border::create());
            frames(&hands.root, &mut hands.frame, 2);
            let page = hands.page.clone();
            hands.root.set_content(&page);
            frames(&hands.root, &mut hands.frame, 2);
            lift_both(hands);
        }),
        ("out of the tree and back, and they pan on", 2, |hands| {
            hands.root.set_content(&Border::create());
            frames(&hands.root, &mut hands.frame, 2);
            let page = hands.page.clone();
            hands.root.set_content(&page);
            frames(&hands.root, &mut hands.frame, 2);
            hands.up_by(PAGE, 10.0, 2);
            lift_both(hands);
        }),
        ("a new template", 1, |hands| {
            let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(scroll_viewer_template));
            Control::set_template(&hands.page, Some(&template)).expect("template");
            hands.root.layout().expect("layout");
            hands.up_by(PAGE, 10.0, 1);
            lift_both(hands);
        }),
        ("new content", 1, |hands| {
            change_content(hands);
            lift_both(hands);
        }),
    ];
    let mut wrong = Vec::new();
    for (what, gestures, end) in ends {
        let run = || {
            let mut hands = Hands::on(20.0, 0);
            hands.down(PAGE);
            hands.up_by(PAGE, 10.0, 4);
            hands.down(LIST);
            hands.up_by(LIST, 12.0, 5);
            hands.assert_goes_on(what);
            end(&mut hands);
            settle(&hands.root, &mut hands.frame, &hands.page);
            let events = order(&take(&hands.page));
            let count = |letter| events.matches(letter).count();
            assert_eq!((count('S'), count('C')), (gestures, gestures), "{what}: {events}");
            assert!(events.ends_with('C'), "{what}: {events}");
            hands.assert_is_free(what);
            // And it follows a finger again.
            hands.y[PAGE] = 350.0;
            hands.down(PAGE);
            hands.up_by(PAGE, 10.0, 3);
            hands.leave(InputKind::PointerUp, PAGE, 300.0);
            hands.assert_ended_once(what);
        };
        if let Err(error) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)) {
            wrong.push(error.downcast_ref::<String>().cloned().unwrap_or(what.to_string()));
        }
    }
    assert!(wrong.is_empty(), "{} of 11: {wrong:#?}", wrong.len());
}

/// Both manipulations go with their window and hear of no end.
#[test]
fn a_page_that_outlives_its_window_is_not_held() {
    let mut hands = Hands::on(20.0, 0);
    hands.down(PAGE);
    hands.up_by(PAGE, 10.0, 4);
    hands.down(LIST);
    hands.up_by(LIST, 12.0, 5);
    let Hands { root, page, list, mut frame, .. } = hands;
    root.set_content(&Border::create());
    frames(&root, &mut frame, 2);
    drop(root);
    let root = load(&page);
    let mut hands = Hands { root, page, list, frame: 0, ms: 1000.0, y: [150.0, 350.0], down: Default::default() };
    frames(&hands.root, &mut hands.frame, 2);
    take_unchecked(&hands.page);
    hands.assert_is_free("a new window");
    hands.down(PAGE);
    hands.up_by(PAGE, 10.0, 3);
    hands.leave(InputKind::PointerUp, PAGE, 300.0);
    hands.assert_ended_once("a new window");
}

// ---- CancelDirectManipulations in a handler ----

thread_local! {
    static CONTENT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    /// What the call gave.
    static CANCELLED: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

fn cancel_from_content(_: &DependencyObject) {
    let content = CONTENT.with_borrow(|content| content.clone()).expect("the content");
    CANCELLED.set(Some(UIElement::cancel_direct_manipulations(&content)));
}

/// [`flung_fixture`] that cancels in the next `event`, of the ScrollViewer or of its content.
fn cancels_in(event: u32) -> (support::TestRoot, Strong<DependencyObject>) {
    let (root, sv) = flung_fixture();
    let Value::Object(content) = ContentControl::content(&sv) else { panic!("no content") };
    act_in(if event == EVENT_UIELEMENT_POINTERCANCELED { &content } else { &sv }, event);
    CONTENT.set(Some(content));
    CANCELLED.set(None);
    watch(&sv);
    (root, sv)
}

/// The gesture ended where the content stands, and the next finger pans again.
#[track_caller]
fn assert_stands_after_cancel(root: &support::TestRoot, now: &mut u64, sv: &Strong<DependencyObject>, at: f64, what: &str) {
    assert_eq!(CANCELLED.get(), Some(true), "{what}: what the call gives");
    assert!(!ScrollViewer::is_fling_running(sv), "{what}: it coasts");
    frames(root, now, 60);
    assert_eq!(ScrollViewer::vertical_offset(sv), at, "{what}");
    assert!(!ScrollViewer::is_in_manipulation(sv), "{what}");
    let events = order(&take(sv));
    if at > 0.0 {
        assert_eq!((events.matches('S').count(), events.matches('C').count()), (1, 1), "{what}: {events}");
        assert!(events.starts_with('S') && events.ends_with("FC"), "{what}: {events}");
    } else {
        // PointerCanceled comes before the content moves, and Started may come with a coast that never was.
        assert!(["", "SC"].contains(&events.as_str()), "{what}: {events}");
    }
    finger_goes_up(root, now, 5000.0);
    assert_eq!(ScrollViewer::vertical_offset(sv), at + 40.0, "{what}: the next finger");
    finger_lifts(root, now, 7000.0);
}

/// The call finds the manipulation whose event is running, and the finger moves nothing more.
#[test]
fn a_cancel_in_an_event_of_the_pan_stops_it() {
    let events = EVENTS_OF_A_GESTURE[..3].iter().chain([&("PointerCanceled", EVENT_UIELEMENT_POINTERCANCELED)]);
    for (name, event) in events {
        for first in [true, false] {
            if !first && ["Started", "PointerCanceled"].contains(name) {
                // They come with the first movement only.
                continue;
            }
            let what = format!("{name}, in the first movement: {first}");
            let (root, sv) = cancels_in(*event);
            let mut now = 0;
            let mut step = |y: f64, ms: f64| {
                send(&root, touch(InputKind::PointerMove, 200.0, y, ms));
                frames(&root, &mut now, 1);
                ScrollViewer::vertical_offset(&sv)
            };
            send(&root, touch(InputKind::PointerDown, 200.0, 300.0, 1000.0));
            if first {
                ACT.set(Some(cancel_from_content));
            }
            step(290.0, 1008.0);
            let mut at = step(280.0, 1016.0);
            if !first {
                assert_eq!(at, 10.0, "{what}");
                ACT.set(Some(cancel_from_content));
                at = step(270.0, 1024.0);
            }
            // The movement whose event it was is still made.
            assert_eq!(step(260.0, 1032.0), at, "{what}: the movement after it");
            assert_eq!(step(250.0, 1040.0), at, "{what}: the movement after it");
            send(&root, touch(InputKind::PointerUp, 200.0, 230.0, 1048.0));
            assert_stands_after_cancel(&root, &mut now, &sv, at, &what);
        }
    }
}

/// The last movement comes with the release, and the coast begins after it.
#[test]
fn nothing_coasts_after_a_cancel_in_the_release() {
    for (name, event) in &EVENTS_OF_A_GESTURE[..2] {
        for (moves, up_at) in [(5, 230.0), (1, 230.0), (1, 290.0)] {
            if (moves == 5) == (*name == "Started") || (up_at == 290.0 && *name == "ViewChanging") {
                // Started comes with the first movement, and ViewChanging needs one.
                continue;
            }
            let what = format!("{name}, {moves} movements, up at {up_at}");
            let (root, sv) = cancels_in(*event);
            let mut now = 0;
            send(&root, touch(InputKind::PointerDown, 200.0, 300.0, 1000.0));
            for step in 1..=moves {
                send(&root, touch(InputKind::PointerMove, 200.0, 300.0 - 10.0 * f64::from(step), 1000.0 + 8.0 * f64::from(step)));
                frames(&root, &mut now, 1);
            }
            let last = 300.0 - 10.0 * f64::from(moves);
            let at = ScrollViewer::vertical_offset(&sv) + last - up_at;
            ACT.set(Some(cancel_from_content));
            send(&root, touch(InputKind::PointerUp, 200.0, up_at, 1000.0 + 8.0 * f64::from(moves + 1)));
            assert_stands_after_cancel(&root, &mut now, &sv, at, &what);
        }
    }
}

/// What the list leaves of a movement does not go on to the page after a cancel.
#[test]
fn a_cancel_in_an_event_of_the_list_stops_the_page_too() {
    let mut hands = Hands::on(30.0, 0);
    hands.down(LIST);
    hands.up_by(LIST, 12.0, 3);
    assert_eq!((ScrollViewer::vertical_offset(&hands.list), hands.offset()), (24.0, 0.0));
    act_in(&hands.list, EVENTS_OF_A_GESTURE[1].1);
    let Value::Object(content) = ContentControl::content(&hands.list) else { panic!("no content") };
    CONTENT.set(Some(content));
    ACT.set(Some(cancel_from_content));
    hands.up_by(LIST, 12.0, 3);
    hands.leave(InputKind::PointerUp, LIST, 4.0);
    frames(&hands.root, &mut hands.frame, 30);
    assert_eq!(CANCELLED.get(), Some(true));
    assert_eq!((ScrollViewer::vertical_offset(&hands.list), hands.offset()), (30.0, 0.0));
}

// ---- A finger that the system takes away (PointerCancel) ----

thread_local! {
    static CLICKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

extern "C" fn count_click(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    CLICKS.set(CLICKS.get() + 1);
}

/// The gesture ends at once. Windows says that typically nothing more comes of such a finger, but not
/// never: what it still sends scrolls nothing, clicks nothing and begins no gesture.
#[test]
fn a_finger_that_was_taken_away_does_nothing_more() {
    for (what, moves, lifts_first) in [("in a pan", 5, false), ("before a pan", 0, false), ("in the coast after it", 5, true)] {
        for still_sends in [false, true] {
            let what = format!("{what}, still sends: {still_sends}");
            CLICKS.set(0);
            let button = uno_element::Button::create();
            let template = ControlTemplate::create_for_target(
                TypeIndex(uno_meta::tables::TYPE_BUTTON),
                TemplateFactory::new(|_| tall_border(f64::NAN, f64::NAN)),
            );
            Control::set_template(&button, Some(&template)).expect("template");
            size(&button, 380.0, 60000.0);
            UIElement::add_handler(&button, EventIndex(uno_meta::tables::EVENT_BUTTONBASE_CLICK), count_click, std::ptr::null_mut(), None, false);
            let sv = scroll_viewer(400.0, 600.0, &button);
            let root = load(&sv);
            watch(&sv);
            // The first button is the contact: a press without it is no click.
            let finger = |kind, y: f64, ms: f64| {
                let event = touch(kind, 200.0, y, ms);
                let buttons = if kind == InputKind::PointerUp { 0 } else { uno_host::input_event::UNO_INPUT_FLAG_LEFT_BUTTON };
                send(&root, event.with_flags(event.flags | buttons));
            };
            let mut now = 0;
            let tap = |ms: f64| {
                finger(InputKind::PointerDown, 300.0, ms);
                finger(InputKind::PointerUp, 300.0, ms + 50.0);
                root.pump();
                CLICKS.take()
            };
            assert_eq!(tap(100.0), 1, "{what}: before it");
            finger(InputKind::PointerDown, 300.0, 1000.0);
            for step in 1..=moves {
                finger(InputKind::PointerMove, 300.0 - 10.0 * f64::from(step), 1000.0 + 8.0 * f64::from(step));
                frames(&root, &mut now, 1);
            }
            if lifts_first {
                finger(InputKind::PointerUp, 250.0, 1048.0);
            }
            finger(InputKind::PointerCancel, 250.0, 1056.0);
            assert_eq!(ScrollViewer::is_fling_running(&sv), lifts_first, "{what}: a coast goes on");
            let at = ScrollViewer::vertical_offset(&sv);
            if still_sends {
                for (kind, y) in [(InputKind::PointerMove, 230.0), (InputKind::PointerMove, 200.0), (InputKind::PointerUp, 200.0)] {
                    finger(kind, y, 1064.0);
                }
                assert_eq!(ScrollViewer::vertical_offset(&sv), at, "{what}");
            }
            settle(&root, &mut now, &sv);
            let order = order(&take(&sv));
            if moves == 0 {
                assert_eq!(order, "", "{what}");
            } else {
                assert!(is_one_gesture(&order), "{what}: {order}");
            }
            assert!(!ScrollViewer::is_in_manipulation(&sv), "{what}");
            assert_nothing_follows(&root, &mut now, &sv, &what);
            assert_eq!(CLICKS.get(), 0, "{what}");

            // The next finger has the same id. It taps, and then pans.
            assert_eq!(tap(5000.0), 1, "{what}: a tap");
            let at = ScrollViewer::vertical_offset(&sv);
            finger_goes_up(&root, &mut now, 6000.0);
            assert_eq!(ScrollViewer::vertical_offset(&sv), at + 40.0, "{what}: a pan");
            finger(InputKind::PointerUp, 250.0, 8000.0);
        }
    }
}

// ---- A new template in a handler ----

thread_local! {
    static LAYOUT: RefCell<Option<std::rc::Rc<uno_element::ContentRoot>>> = const { RefCell::new(None) };
}

fn no_template(sv: &DependencyObject) {
    Control::set_template(sv, None).expect("template");
}

fn new_template(sv: &DependencyObject) {
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(scroll_viewer_template));
    Control::set_template(sv, Some(&template)).expect("template");
}

fn new_template_with_layout(sv: &DependencyObject) {
    new_template(sv);
    let root = LAYOUT.with_borrow(|root| root.clone()).expect("the root");
    uno_element::update_layout(&root).expect("layout");
}

/// The presenter goes away with its template, which ends the gesture. The movement whose event it was does
/// not go on with the old one, so no view follows the end.
#[test]
fn a_new_template_in_a_handler_ends_the_gesture() {
    let mut wrong = Vec::new();
    for ((name, event), expected) in EVENTS_OF_A_GESTURE[..3].iter().zip(["SC", "SgFC", "SgiFC"]) {
        for (how, act) in [
            ("no template", no_template as fn(&DependencyObject)),
            ("a new one", new_template),
            ("a new one with a layout", new_template_with_layout),
        ] {
            for fingers in [1, 2] {
                let (root, sv) = flung_fixture();
                set(&sv, uno_meta::tables::PROP_SCROLLVIEWER_ZOOMMODE, Value::Enum(1));
                root.layout().expect("layout");
                LAYOUT.set(Some(root.content_root()));
                watch(&sv);
                act_in(&sv, *event);
                ACT.set(Some(act));
                let mut now = 0;
                let all = |kind, way: f64, ms: f64| {
                    for (id, y) in [(1, 300.0 - way), (2, 400.0 + way)].into_iter().take(fingers) {
                        let mut event = touch(kind, 200.0, y, ms).with_pointer(id, PointerDeviceKind::Touch, 200.0, y);
                        if id != 1 {
                            event.flags &= !UNO_INPUT_FLAG_PRIMARY;
                        }
                        send(&root, event);
                    }
                };
                all(InputKind::PointerDown, 0.0, 1000.0);
                for step in 1..=5 {
                    all(InputKind::PointerMove, 10.0 * f64::from(step), 1000.0 + 8.0 * f64::from(step));
                    frames(&root, &mut now, 1);
                }
                all(InputKind::PointerUp, 50.0, 3000.0);
                frames(&root, &mut now, 30);
                let order = order(&take(&sv));
                if order != expected || ScrollViewer::is_in_manipulation(&sv) {
                    wrong.push(format!("{how} in {name}, {fingers} fingers: {order}"));
                }
            }
        }
    }
    LAYOUT.set(None);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What a finger moves with its release counts only when the content then coasts, as in Uno
/// (`tracking/deviations/13-11-last-movement-without-inertia.md`).
#[test]
fn a_release_without_a_coast_leaves_its_own_movement_out() {
    for (has_inertia, rest_ms, by_release) in [(true, 8.0, 30.0), (true, 3000.0, 0.0), (false, 8.0, 0.0), (false, 3000.0, 0.0)] {
        let sv = scroll_viewer(200.0, 200.0, &tall_border(180.0, 2000.0));
        set_bool(&sv, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, has_inertia);
        let root = load(&sv);
        send(&root, touch(InputKind::PointerDown, 100.0, 190.0, 1000.0));
        send(&root, touch(InputKind::PointerMove, 100.0, 180.0, 1008.0));
        send(&root, touch(InputKind::PointerMove, 100.0, 150.0, 1016.0));
        send(&root, touch(InputKind::PointerUp, 100.0, 120.0, 1016.0 + rest_ms));
        root.pump();
        root.layout().expect("layout");
        // No frame has run, so this is before any coast.
        assert_eq!(ScrollViewer::vertical_offset(&sv), 30.0 + by_release, "inertia {has_inertia}, {rest_ms} ms");
    }
}
