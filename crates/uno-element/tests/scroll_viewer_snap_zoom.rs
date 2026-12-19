//! ScrollViewer snap points and zoom (LAYT-05): the ported Uno snap-point rows
//! (`Given_StackPanel`, `Given_ItemsPresenter`) and zoom rows (`Given_ScrollViewer_Zoom`),
//! plus the tracer that a mandatory-snap ScrollViewer over a StackPanel settles a drag on a
//! child boundary.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.SnapPoints.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_StackPanel.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ItemsPresenter.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer_Zoom.cs

mod support;

use uno_base::Strong;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, ScrollContentPresenter, StackPanel,
    TemplateContext, TemplateFactory, prepare_frame, window_input,
};
use uno_element::scrolling::ScrollViewer;
use uno_host::input_event::{InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_PRIMARY};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

/// One 60 Hz frame of pump time.
const FRAME_NS: u64 = 16_666_667;

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("property");
}

/// The Fluent template's layout: `Root` > Grid > `ScrollContentPresenter`.
fn scroll_viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("Root", &root).expect("Root");
    let grid = uno_element::Grid::create();
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    support::append_child(&grid, &presenter);
    Border::set_child(&root, Some(&grid)).expect("child");
    root
}

fn templated(content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let sv = ScrollViewer::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(scroll_viewer_template));
    Control::set_template(&sv, Some(&template)).expect("template");
    ContentControl::set_content(&sv, Value::Object(content.clone())).expect("content");
    sv
}

fn size(element: &DependencyObject, width: f64, height: f64) {
    set(element, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    set(element, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(height));
}

/// A templated ScrollViewer of the given size at the window's top-left corner.
fn scroll_viewer(width: f64, height: f64, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let sv = templated(content);
    size(&sv, width, height);
    set(&sv, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&sv, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    sv
}

fn border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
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

fn send(root: &support::TestRoot, event: InputEvent<'_>) {
    window_input(&root.content_root(), &event).expect("valid input event");
}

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

/// Runs 60 Hz frames until no fling, wheel motion, scroll animation or posted work is left.
fn settle(root: &support::TestRoot, now: &mut u64, sv: &Strong<DependencyObject>) -> usize {
    let mut count = 0;
    loop {
        *now += FRAME_NS;
        prepare_frame(&root.content_root(), *now).expect("frame");
        root.pump_at(*now);
        count += 1;
        if !ScrollViewer::is_fling_running(sv)
            && !ScrollViewer::is_wheel_motion_running(sv)
            && !ScrollViewer::is_in_manipulation(sv)
            && !root.has_posted_work()
        {
            return count;
        }
        assert!(count < 1200, "the motion never settled");
    }
}

// ---- Task 1 tracer ----

/// A StackPanel of 100 px children under a mandatory-snap vertical ScrollViewer: a slow 130 px
/// drag ends on the 100 px boundary.
#[test]
fn tracer_mandatory_snap_settles_drag_on_child_boundary() {
    let panel = StackPanel::create();
    for _ in 0..10 {
        let child = border(180.0, 100.0);
        support::append_child(&panel, &child);
    }
    let sv = scroll_viewer(200.0, 200.0, &panel);
    set(&sv, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE, Value::Enum(2)); // Mandatory
    let root = load(&sv);

    assert_eq!(ScrollViewer::scrollable_height(&sv), 800.0);

    drag(&root, (100.0, 180.0, 50.0), 5, (0.0, 60.0, 120.0));
    let mut now = 0;
    settle(&root, &mut now, &sv);

    assert_eq!(ScrollViewer::vertical_offset(&sv), 100.0, "mandatory snap lands on the child boundary");
}
