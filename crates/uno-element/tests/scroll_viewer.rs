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
    Border, ContentControl, Control, ControlTemplate, Grid, RoutedEventArgs, ScrollContentPresenter, TemplateContext,
    TemplateFactory, UIElement, prepare_frame, window_input,
};
use uno_host::input_event::{InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_RANGE};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_SCROLLVIEWER_EXTENTHEIGHT,
    PROP_SCROLLVIEWER_VIEWPORTHEIGHT, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::SizeF;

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

/// A templated ScrollViewer of the given size at the window's top-left corner.
fn scroll_viewer(width: f64, height: f64, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let sv = ScrollViewer::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(scroll_viewer_template));
    Control::set_template(&sv, Some(&template)).expect("template");
    set(&sv, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    set(&sv, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(height));
    set(&sv, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&sv, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    ContentControl::set_content(&sv, Value::Object(content.clone())).expect("content");
    sv
}

/// A hit-testable Border of the given size (`NaN` leaves the axis unset).
fn tall_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set(&border, PROP_BORDER_BACKGROUND, brush("#FFFF1493"));
    if !width.is_nan() {
        set(&border, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    }
    if !height.is_nan() {
        set(&border, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(height));
    }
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
