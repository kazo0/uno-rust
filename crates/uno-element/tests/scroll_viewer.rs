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

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::scrolling::{ScrollViewer, ScrollViewerViewChangedEventArgs};
use uno_element::{
    Border, ColumnDefinition, ColumnDefinitionCollection, ContentControl, Control, ControlTemplate, FocusState, Grid,
    ItemsControl, RoutedEventArgs, ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory,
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
    PROP_SCROLLVIEWER_VERTICALSCROLLMODE, PROP_SCROLLVIEWER_VIEWPORTHEIGHT, PROP_SCROLLVIEWER_VIEWPORTWIDTH,
    PROP_STACKPANEL_ORIENTATION, PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_TEXT, PROP_UIELEMENT_USELAYOUTROUNDING,
    PROP_UIELEMENT_VISIBILITY, TYPE_SCROLLVIEWER,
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

const VK_PAGE_DOWN: u32 = 34;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;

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
