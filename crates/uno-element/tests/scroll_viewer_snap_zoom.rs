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
use std::cell::Cell;
use std::ffi::c_void;

use uno_element::{
    Border, ContentControl, Control, ControlTemplate, ItemsPresenter, RoutedEventArgs,
    ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory, UIElement, prepare_frame,
    window_input,
};
use uno_element::scrolling::ScrollViewer;
use uno_host::input_event::{InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_PRIMARY};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_ITEMSPRESENTER_FOOTER, PROP_ITEMSPRESENTER_HEADER,
    PROP_ITEMSPRESENTER_PADDING, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE,
    PROP_STACKPANEL_ORIENTATION, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, Value};
use uno_types::{RectF, SizeF, Thickness};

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

// ---- Task 2: snap point rows (Given_StackPanel, Given_ItemsPresenter) ----

const VERTICAL: i64 = 0;
const HORIZONTAL: i64 = 1;
const NEAR: i64 = 0;
const CENTER: i64 = 1;
const FAR: i64 = 2;

thread_local! {
    static SNAP_CHANGED: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_snap_changed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    SNAP_CHANGED.with(|count| count.set(count.get() + 1));
}

fn snap_changed() -> u32 {
    SNAP_CHANGED.with(Cell::get)
}

/// `Given_StackPanel.When_No_Children_SnapPoints`.
#[test]
fn when_no_children_snap_points() {
    let panel = StackPanel::create();
    size(&panel, 100.0, 100.0);
    support::set_thickness(&panel, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 });
    let _root = load(&panel);
    for orientation in [VERTICAL, HORIZONTAL] {
        for alignment in [NEAR, CENTER, FAR] {
            assert!(StackPanel::get_irregular_snap_points(&panel, orientation, alignment).is_empty());
        }
    }
}

/// `Given_StackPanel.When_Many_Children_IrregularSnapPoints_Capped`.
#[test]
fn when_many_children_irregular_snap_points_capped() {
    let panel = StackPanel::create();
    for _ in 0..300 {
        let child = border(10.0, 10.0);
        support::append_child(&panel, &child);
    }
    let _root = load(&panel);
    let snap_points = StackPanel::get_irregular_snap_points(&panel, VERTICAL, NEAR);
    assert_eq!(snap_points.len(), 254, "WinUI stores the key count in a byte, so at most 254 points");
    assert_eq!(snap_points[253], 2530.0);
}

/// `Given_StackPanel.When_Orientation_Changes_Before_SnapPoints_Queried`.
#[test]
fn when_orientation_changes_before_snap_points_queried() {
    SNAP_CHANGED.with(|count| count.set(0));
    let panel = StackPanel::create();
    set(&panel, PROP_STACKPANEL_ORIENTATION, Value::Enum(HORIZONTAL));
    let child = border(10.0, 10.0);
    support::append_child(&panel, &child);
    UIElement::add_handler(&panel, StackPanel::VERTICAL_SNAP_POINTS_CHANGED, count_snap_changed, std::ptr::null_mut(), None, false);
    let root = load(&panel);
    assert_eq!(snap_changed(), 0);

    set(&panel, PROP_STACKPANEL_ORIENTATION, Value::Enum(VERTICAL));
    root.layout().expect("layout");
    assert_eq!(snap_changed(), 0, "changing orientation before any snap points were queried raises nothing");
}

/// `Given_StackPanel.When_One_Of_Two_SnapPointsChanged_Handlers_Removed`.
#[test]
fn when_one_of_two_snap_points_changed_handlers_removed() {
    SNAP_CHANGED.with(|count| count.set(0));
    let child = border(10.0, 10.0);
    let panel = StackPanel::create();
    support::append_child(&panel, &child);
    let other = UIElement::add_handler(&panel, StackPanel::VERTICAL_SNAP_POINTS_CHANGED, count_snap_changed, std::ptr::null_mut(), None, false);
    UIElement::add_handler(&panel, StackPanel::VERTICAL_SNAP_POINTS_CHANGED, count_snap_changed, std::ptr::null_mut(), None, false);
    UIElement::remove_handler(&panel, other);
    let root = load(&panel);

    let _ = StackPanel::get_irregular_snap_points(&panel, VERTICAL, NEAR);
    let before = snap_changed();

    set(&child, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(20.0));
    root.layout().expect("layout");
    assert_eq!(snap_changed(), before + 1, "a child size change raises one VerticalSnapPointsChanged");
}

fn item_with_margin(width: f64, height: f64, margin: f64) -> Strong<DependencyObject> {
    let item = border(width, height);
    support::set_thickness(&item, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left: margin, top: margin, right: margin, bottom: margin });
    item
}

/// Builds an ItemsPresenter with padding, optional header/footer and a StackPanel items panel,
/// arranged by a slot panel in a `size` x `size` slot (the presenters' final size inside the
/// upstream ItemsControl/Grid scenes).
#[allow(clippy::too_many_arguments)]
fn presenter_scene(
    horizontal: bool,
    padding: f64,
    header: Option<(f64, f64, f64)>,
    footer: Option<(f64, f64, f64)>,
    panel_margin: f64,
    items: &[(f64, f64, f64)],
    size: f32,
) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(SizeF { width: size, height: size }, 1.0);
    let slot_panel = support::slot_panel::create();
    let ip = ItemsPresenter::create();
    if padding != 0.0 {
        support::set_thickness(&ip, PROP_ITEMSPRESENTER_PADDING, Thickness { left: padding, top: padding, right: padding, bottom: padding });
    }
    if let Some((width, height, margin)) = header {
        let header = item_with_margin(width, height, margin);
        set(&ip, PROP_ITEMSPRESENTER_HEADER, Value::Object(header));
    }
    if let Some((width, height, margin)) = footer {
        let footer = item_with_margin(width, height, margin);
        set(&ip, PROP_ITEMSPRESENTER_FOOTER, Value::Object(footer));
    }
    let panel = StackPanel::create();
    set(&panel, PROP_STACKPANEL_ORIENTATION, Value::Enum(if horizontal { HORIZONTAL } else { VERTICAL }));
    support::set_thickness(&panel, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left: panel_margin, top: panel_margin, right: panel_margin, bottom: panel_margin });
    for &(width, height, margin) in items {
        let item = item_with_margin(width, height, margin);
        support::append_child(&panel, &item);
    }
    ItemsPresenter::set_items_panel(&ip, Some(panel.clone()));
    support::slot_panel::add(&slot_panel, ip.clone(), SizeF { width: size, height: size }, RectF { x: 0.0, y: 0.0, width: size, height: size });
    root.set_content(&slot_panel);
    root.layout().expect("layout");
    (root, ip, panel)
}

fn assert_items_snap_points(presenter: &DependencyObject, orientation: i64, near: &[f32], far: &[f32], center: &[f32]) {
    assert_eq!(ItemsPresenter::get_irregular_snap_points(presenter, orientation, NEAR).expect("near"), near);
    assert_eq!(ItemsPresenter::get_irregular_snap_points(presenter, orientation, FAR).expect("far"), far);
    assert_eq!(ItemsPresenter::get_irregular_snap_points(presenter, orientation, CENTER).expect("center"), center);
    let wrong = if orientation == VERTICAL { HORIZONTAL } else { VERTICAL };
    for alignment in [NEAR, CENTER, FAR] {
        assert_eq!(ItemsPresenter::get_irregular_snap_points(presenter, wrong, alignment), None);
    }
}

/// `Given_ItemsPresenter.When_Vertical_With_Padding_Header_Footer`.
#[test]
fn when_vertical_with_padding_header_footer() {
    let (_root, ip, panel) = presenter_scene(
        false,
        100.0,
        Some((30.0, 20.0, 0.0)),
        Some((30.0, 20.0, 0.0)),
        0.0,
        &[(30.0, 40.0, 1.0), (30.0, 40.0, 3.0)],
        290.0,
    );
    let header = ItemsPresenter::header_host(&ip).expect("header host");
    assert_eq!(UIElement::layout_slot(&header).expect("header slot"), RectF { x: 100.0, y: 100.0, width: 90.0, height: 20.0 });
    // The panel's arrange slot grows to the presenter's unclipped desired height (328) in this
    // port's WinUI ArrangeCore; the snap points below depend on the panel's desired size, not
    // on the extra slot height, and match the upstream numbers.
    assert_eq!(UIElement::desired_size(&panel), SizeF { width: 36.0, height: 88.0 });
    assert_items_snap_points(
        &ip,
        VERTICAL,
        &[100.0, 120.0, 162.0, 208.0],
        &[120.0, 162.0, 208.0, 228.0],
        &[110.0, 141.0, 185.0, 218.0],
    );
}

/// `Given_ItemsPresenter.When_Big_Elements_Horizontal_Many_Margins`.
#[test]
fn when_big_elements_horizontal_many_margins() {
    let items = [(400.0, 300.0, 1.0), (400.0, 300.0, 3.0), (400.0, 300.0, 9.0)];
    let (_root, ip, panel) = presenter_scene(true, 0.0, Some((200.0, 200.0, 59.0)), Some((200.0, 200.0, 39.0)), 29.0, &items, 496.0);
    assert_eq!(UIElement::layout_slot(&panel).expect("panel slot"), RectF { x: 318.0, y: 0.0, width: 496.0, height: 496.0 });
    assert_items_snap_points(
        &ip,
        HORIZONTAL,
        &[0.0, 318.0, 749.0, 1155.0, 814.0],
        &[318.0, 749.0, 1155.0, 1573.0, 1092.0],
        &[159.0, 548.0, 952.0, 1364.0, 953.0],
    );
}

/// `Given_ItemsPresenter.When_Big_Elements_Vertical_Many_Margins`.
#[test]
fn when_big_elements_vertical_many_margins() {
    let items = [(400.0, 300.0, 1.0), (400.0, 300.0, 3.0), (400.0, 300.0, 9.0)];
    let (_root, ip, panel) = presenter_scene(false, 0.0, Some((200.0, 200.0, 59.0)), Some((200.0, 200.0, 39.0)), 29.0, &items, 496.0);
    assert_eq!(UIElement::layout_slot(&panel).expect("panel slot"), RectF { x: 0.0, y: 318.0, width: 496.0, height: 496.0 });
    assert_items_snap_points(
        &ip,
        VERTICAL,
        &[0.0, 318.0, 649.0, 955.0, 814.0],
        &[318.0, 649.0, 955.0, 1273.0, 1092.0],
        &[159.0, 498.0, 802.0, 1114.0, 953.0],
    );
}

/// `Given_ItemsPresenter.When_Small_Elements_Horizontal_Many_Margins`.
#[test]
fn when_small_elements_horizontal_many_margins() {
    let items = [(40.0, 30.0, 1.0), (40.0, 30.0, 3.0), (40.0, 30.0, 9.0)];
    let (_root, ip, panel) = presenter_scene(true, 0.0, Some((20.0, 20.0, 59.0)), Some((20.0, 20.0, 39.0)), 29.0, &items, 496.0);
    assert_eq!(UIElement::layout_slot(&panel).expect("panel slot"), RectF { x: 138.0, y: 0.0, width: 260.0, height: 496.0 });
    assert_items_snap_points(
        &ip,
        HORIZONTAL,
        &[0.0, 138.0, 209.0, 255.0, 342.0],
        &[138.0, 209.0, 255.0, 313.0, 440.0],
        &[69.0, 188.0, 232.0, 284.0, 391.0],
    );
}

/// `Given_ItemsPresenter.When_Small_Elements_Vertical_Many_Margins`.
#[test]
fn when_small_elements_vertical_many_margins() {
    let items = [(40.0, 30.0, 1.0), (40.0, 30.0, 3.0), (40.0, 30.0, 9.0)];
    let (_root, ip, panel) = presenter_scene(false, 0.0, Some((20.0, 20.0, 59.0)), Some((20.0, 20.0, 39.0)), 29.0, &items, 496.0);
    assert_eq!(UIElement::layout_slot(&panel).expect("panel slot"), RectF { x: 0.0, y: 138.0, width: 496.0, height: 260.0 });
    assert_items_snap_points(
        &ip,
        VERTICAL,
        &[0.0, 138.0, 199.0, 235.0, 312.0],
        &[138.0, 199.0, 235.0, 283.0, 410.0],
        &[69.0, 183.0, 217.0, 259.0, 361.0],
    );
}

/// `Given_ItemsPresenter.When_Small_Elements_Horizontal_Many_Margins_No_Footer`.
#[test]
fn when_small_elements_horizontal_many_margins_no_footer() {
    let items = [(40.0, 30.0, 1.0), (40.0, 30.0, 3.0), (40.0, 30.0, 9.0)];
    let (_root, ip, panel) = presenter_scene(true, 0.0, Some((20.0, 20.0, 59.0)), None, 29.0, &items, 496.0);
    assert_eq!(UIElement::layout_slot(&panel).expect("panel slot"), RectF { x: 138.0, y: 0.0, width: 358.0, height: 496.0 });
    assert_items_snap_points(
        &ip,
        HORIZONTAL,
        &[0.0, 138.0, 209.0, 255.0],
        &[138.0, 209.0, 255.0, 313.0],
        &[69.0, 188.0, 232.0, 284.0],
    );
}

/// `Given_ItemsPresenter.When_Small_Elements_Horizontal_Many_Margins_No_Header`.
#[test]
fn when_small_elements_horizontal_many_margins_no_header() {
    let items = [(40.0, 30.0, 1.0), (40.0, 30.0, 3.0), (40.0, 30.0, 9.0)];
    let (_root, ip, panel) = presenter_scene(true, 0.0, None, Some((20.0, 20.0, 39.0)), 29.0, &items, 496.0);
    assert_eq!(UIElement::layout_slot(&panel).expect("panel slot"), RectF { x: 0.0, y: 0.0, width: 398.0, height: 496.0 });
    assert_items_snap_points(
        &ip,
        HORIZONTAL,
        &[0.0, 71.0, 117.0, 204.0],
        &[71.0, 117.0, 175.0, 302.0],
        &[50.0, 94.0, 146.0, 253.0],
    );
}

/// `Given_ItemsPresenter.When_Small_Elements_Horizontal_Many_Margins_No_Items`.
#[test]
fn when_small_elements_horizontal_many_margins_no_items() {
    let (_root, ip, panel) = presenter_scene(true, 0.0, Some((20.0, 20.0, 59.0)), Some((20.0, 20.0, 39.0)), 29.0, &[], 496.0);
    assert_eq!(UIElement::layout_slot(&panel).expect("panel slot"), RectF { x: 138.0, y: 0.0, width: 260.0, height: 496.0 });
    assert_items_snap_points(&ip, HORIZONTAL, &[0.0, 196.0], &[138.0, 294.0], &[69.0, 245.0]);
}
