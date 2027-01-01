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
#[path = "support/view_events.rs"]
mod view_events;

use uno_base::Strong;
use std::cell::Cell;
use std::ffi::c_void;

use uno_element::{
    Border, ContentControl, Control, ControlTemplate, DoubleCollection, GeometryCollections, ItemsPresenter, RoutedEventArgs,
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
    PROP_ITEMSPRESENTER_PADDING, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_MAXZOOMFACTOR, PROP_SCROLLVIEWER_MINZOOMFACTOR,
    PROP_SCROLLVIEWER_EXTENTHEIGHT, PROP_SCROLLVIEWER_EXTENTWIDTH,
    PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE,
    PROP_SCROLLVIEWER_VIEWPORTHEIGHT, PROP_SCROLLVIEWER_VIEWPORTWIDTH, PROP_SCROLLVIEWER_ZOOMMODE,
    PROP_SCROLLVIEWER_ISZOOMINERTIAENABLED, PROP_SCROLLVIEWER_ZOOMSNAPPOINTS, PROP_SCROLLVIEWER_ZOOMSNAPPOINTSTYPE,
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

fn horizontal_stack(width: f64, height: f64, margins: [[f64; 4]; 3]) -> (support::TestRoot, Strong<DependencyObject>) {
    let grid = uno_element::Grid::create();
    size(&grid, 500.0, 500.0);
    let panel = StackPanel::create();
    support::set_enum(&panel, PROP_STACKPANEL_ORIENTATION, HORIZONTAL);
    support::set_thickness(
        &panel,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness { left: 29.0, top: 29.0, right: 29.0, bottom: 29.0 },
    );
    for ([left, top, right, bottom], color) in margins.into_iter().zip(["#FFFF0000", "#FF008000", "#FF0000FF"]) {
        let child = border(width, height);
        support::set_thickness(&child, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left, top, right, bottom });
        let ellipse = uno_element::Ellipse::create();
        set(
            &ellipse,
            uno_meta::tables::PROP_SHAPE_FILL,
            Value::Object(uno_props::SolidColorBrush::from_string(color).unwrap()),
        );
        Border::set_child(&child, Some(&ellipse)).unwrap();
        support::append_child(&panel, &child);
    }
    support::append_child(&grid, &panel);
    (load(&grid), panel)
}

/// Given_StackPanel.When_Big_Elements_Horizontal_SnapPoints.
#[test]
fn when_big_elements_horizontal_snap_points() {
    let (_root, panel) =
        horizontal_stack(400.0, 300.0, [[1.0, 2.0, 3.0, 4.0], [10.0, 20.0, 30.0, 40.0], [100.0, 200.0, 300.0, 400.0]]);
    let points = |alignment| StackPanel::get_irregular_snap_points(&panel, HORIZONTAL, alignment);
    assert_eq!(points(NEAR), [0.0, 433.0, 873.0]);
    assert_eq!(points(FAR), [433.0, 873.0, 1673.0]);
    assert_eq!(points(CENTER), [231.0, 653.0, 1273.0]);
}

/// Given_StackPanel.When_Small_Elements_Horizontal_SnapPoints.
#[test]
fn when_small_elements_horizontal_snap_points() {
    let (_root, panel) =
        horizontal_stack(40.0, 30.0, [[1.0, 2.0, 3.0, 4.0], [9.0, 11.0, 13.0, 15.0], [10.0, 20.0, 30.0, 40.0]]);
    let points = |alignment| StackPanel::get_irregular_snap_points(&panel, HORIZONTAL, alignment);
    assert_eq!(points(NEAR), [0.0, 73.0, 135.0]);
    assert_eq!(points(FAR), [73.0, 135.0, 215.0]);
    assert_eq!(points(CENTER), [51.0, 104.0, 175.0]);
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

// ---- Task 3: zoom rows (Given_ScrollViewer_Zoom) ----

const ZOOM_DISABLED: i64 = 0;
const ZOOM_ENABLED: i64 = 1;
const SCROLL_BAR_AUTO: i64 = 1;

fn zoom_scroll_viewer(
    content: &Strong<DependencyObject>,
    width: f64,
    height: f64,
    zoom_mode: i64,
    min: f32,
    max: f32,
    auto_scroll_bars: bool,
) -> Strong<DependencyObject> {
    let sv = scroll_viewer(width, height, content);
    set(&sv, PROP_SCROLLVIEWER_ZOOMMODE, Value::Enum(zoom_mode));
    set(&sv, PROP_SCROLLVIEWER_MINZOOMFACTOR, Value::F64(f64::from(min)));
    set(&sv, PROP_SCROLLVIEWER_MAXZOOMFACTOR, Value::F64(f64::from(max)));
    if auto_scroll_bars {
        set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(SCROLL_BAR_AUTO));
        set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(SCROLL_BAR_AUTO));
    }
    sv
}

fn get_f64(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        other => panic!("not a double: {other:?}"),
    }
}

fn assert_close(actual: f64, expected: f64, tolerance: f64, label: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{label}: expected {expected} ± {tolerance}, got {actual}"
    );
}

/// `Given_ScrollViewer_Zoom.When_ChangeView_With_ZoomFactor`.
#[test]
fn when_change_view_with_zoom_factor() {
    let content = border(500.0, 500.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, false);
    let _root = load(&sv);
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 1.0, 0.01, "initial zoom");

    let result = ScrollViewer::change_view_with_animation(&sv, None, None, Some(2.0), true).expect("ChangeView");
    assert!(result, "ChangeView should return true");
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 2.0, 0.01, "zoom after ChangeView");
}

/// `Given_ScrollViewer_Zoom.When_ZoomMode_Disabled_ZoomFactor_Stays_1`.
#[test]
fn when_zoom_mode_disabled_zoom_factor_stays_1() {
    let content = border(500.0, 500.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_DISABLED, 0.5, 4.0, false);
    let _root = load(&sv);
    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(2.0), true);
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 1.0, 0.01, "zoom stays 1 when disabled");
}

/// `Given_ScrollViewer_Zoom.When_Zoom_Respects_MinZoomFactor`.
#[test]
fn when_zoom_respects_min_zoom_factor() {
    let content = border(500.0, 500.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, false);
    let _root = load(&sv);
    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(0.1), true);
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 0.5, 0.01, "zoom clamped to MinZoomFactor");
}

/// `Given_ScrollViewer_Zoom.When_Zoom_Respects_MaxZoomFactor`.
#[test]
fn when_zoom_respects_max_zoom_factor() {
    let content = border(500.0, 500.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, false);
    let _root = load(&sv);
    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(10.0), true);
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 4.0, 0.01, "zoom clamped to MaxZoomFactor");
}

/// CR-01 regression: a `MinZoomFactor` above the presenter's current maximum (default 10) must
/// not invert the zoom range. `on_zoom_mode_changed` pushes the minimum before the maximum, so
/// `MinZoomFactor=15, MaxZoomFactor=20` used to panic in `f32::clamp` at template apply.
#[test]
fn when_min_zoom_factor_above_default_max_does_not_panic() {
    let content = border(500.0, 500.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 15.0, 20.0, false);
    let _root = load(&sv);
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 15.0, 0.01, "zoom raised to MinZoomFactor");
    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(50.0), true);
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 20.0, 0.01, "zoom clamped to MaxZoomFactor");

    // A run-time minimum above the maximum lifts the maximum instead of inverting the range.
    set(&sv, PROP_SCROLLVIEWER_MINZOOMFACTOR, Value::F64(30.0));
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 30.0, 0.01, "zoom follows the raised minimum");
    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(1.0), true);
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 30.0, 0.01, "zoom stays in the lifted range");

    // A finite f64 beyond f32::MAX saturates instead of reaching clamp as infinity.
    set(&sv, PROP_SCROLLVIEWER_MINZOOMFACTOR, Value::F64(1e300));
    assert!(ScrollViewer::zoom_factor(&sv).is_finite(), "zoom factor stays finite");
}

/// `Given_ScrollViewer_Zoom.When_Zoom_ScrollableExtent_Increases`.
#[test]
fn when_zoom_scrollable_extent_increases() {
    let content = border(300.0, 300.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, true);
    let _root = load(&sv);
    let initial_width = ScrollViewer::scrollable_width(&sv);
    let initial_height = ScrollViewer::scrollable_height(&sv);

    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(2.0), true);
    assert!(
        ScrollViewer::scrollable_width(&sv) > initial_width,
        "ScrollableWidth should increase after zoom (was {initial_width}, now {})",
        ScrollViewer::scrollable_width(&sv)
    );
    assert!(
        ScrollViewer::scrollable_height(&sv) > initial_height,
        "ScrollableHeight should increase after zoom (was {initial_height}, now {})",
        ScrollViewer::scrollable_height(&sv)
    );
}

/// `Given_ScrollViewer_Zoom.When_ZoomMode_Changed_At_Runtime`.
#[test]
fn when_zoom_mode_changed_at_runtime() {
    let content = border(500.0, 500.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, false);
    let root = load(&sv);
    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(2.0), true);
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 2.0, 0.01, "zoom when enabled");

    set(&sv, PROP_SCROLLVIEWER_ZOOMMODE, Value::Enum(ZOOM_DISABLED));
    root.layout().expect("layout");
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 1.0, 0.01, "zoom resets to 1 when disabled");
}

/// `Given_ScrollViewer_Zoom.When_ChangeView_With_Scroll_And_Zoom`.
#[test]
fn when_change_view_with_scroll_and_zoom() {
    let content = border(1000.0, 1000.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, true);
    let _root = load(&sv);

    let _ = ScrollViewer::change_view_with_animation(&sv, Some(100.0), Some(150.0), Some(2.0), true);
    assert_close(ScrollViewer::horizontal_offset(&sv), 100.0, 1.0, "HorizontalOffset");
    assert_close(ScrollViewer::vertical_offset(&sv), 150.0, 1.0, "VerticalOffset");
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 2.0, 0.01, "ZoomFactor");
}

/// `Given_ScrollViewer_Zoom.When_ChangeView_Offset_Only_Reachable_At_Target_Zoom`.
#[test]
fn when_change_view_offset_only_reachable_at_target_zoom() {
    let content = border(1000.0, 1000.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, true);
    let _root = load(&sv);

    let result = ScrollViewer::change_view_with_animation(&sv, Some(1500.0), Some(1500.0), Some(2.0), true)
        .expect("ChangeView");
    assert!(result, "ChangeView should succeed: the offset is valid at the target zoom factor");
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 2.0, 0.01, "ZoomFactor");
    assert_close(ScrollViewer::horizontal_offset(&sv), 1500.0, 5.0, "HorizontalOffset not clamped against old zoom");
    assert_close(ScrollViewer::vertical_offset(&sv), 1500.0, 5.0, "VerticalOffset not clamped against old zoom");
}

/// `Given_ScrollViewer_Zoom.When_Zoom_Visual_Scale_Applied`.
#[test]
fn when_zoom_visual_scale_applied() {
    let content = border(500.0, 500.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, false);
    let root = load(&sv);

    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(2.0), true);
    root.layout().expect("layout");
    let scale = UIElement::visual(&content).scale();
    assert_close(f64::from(scale[0]), 2.0, 0.01, "Visual Scale.X");
    assert_close(f64::from(scale[1]), 2.0, 0.01, "Visual Scale.Y");
}

/// `Given_ScrollViewer_Zoom.When_ZoomedOut_ScrollableExtent_Is_Zero`.
#[test]
fn when_zoomed_out_scrollable_extent_is_zero() {
    let content = border(400.0, 400.0);
    let sv = zoom_scroll_viewer(&content, 400.0, 400.0, ZOOM_ENABLED, 0.25, 4.0, true);
    let _root = load(&sv);
    assert_close(ScrollViewer::scrollable_width(&sv), 0.0, 1.0, "ScrollableWidth at zoom 1");
    assert_close(ScrollViewer::scrollable_height(&sv), 0.0, 1.0, "ScrollableHeight at zoom 1");

    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(0.5), true);
    assert_close(ScrollViewer::scrollable_width(&sv), 0.0, 1.0, "ScrollableWidth zoomed out");
    assert_close(ScrollViewer::scrollable_height(&sv), 0.0, 1.0, "ScrollableHeight zoomed out");
}

/// `Given_ScrollViewer_Zoom.When_ZoomedIn_ScrollableExtent_Scales_With_Zoom`.
#[test]
fn when_zoomed_in_scrollable_extent_scales_with_zoom() {
    let content = border(400.0, 400.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, true);
    let _root = load(&sv);
    assert_close(ScrollViewer::scrollable_width(&sv), 200.0, 5.0, "ScrollableWidth at zoom 1");
    assert_close(ScrollViewer::scrollable_height(&sv), 200.0, 5.0, "ScrollableHeight at zoom 1");

    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(2.0), true);
    assert_close(ScrollViewer::scrollable_width(&sv), 600.0, 5.0, "ScrollableWidth at zoom 2");
    assert_close(ScrollViewer::scrollable_height(&sv), 600.0, 5.0, "ScrollableHeight at zoom 2");
}

/// `Given_ScrollViewer_Zoom.When_ZoomedOut_ScrollOffset_Is_Clamped`.
#[test]
fn when_zoomed_out_scroll_offset_is_clamped() {
    let content = border(600.0, 600.0);
    let sv = zoom_scroll_viewer(&content, 400.0, 400.0, ZOOM_ENABLED, 0.25, 4.0, true);
    let _root = load(&sv);
    let _ = ScrollViewer::change_view_with_animation(&sv, Some(100.0), Some(100.0), None, true);
    assert_close(ScrollViewer::horizontal_offset(&sv), 100.0, 5.0, "HorizontalOffset");
    assert_close(ScrollViewer::vertical_offset(&sv), 100.0, 5.0, "VerticalOffset");

    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(0.5), true);
    assert_close(ScrollViewer::scrollable_width(&sv), 0.0, 1.0, "ScrollableWidth zoomed out");
    assert_close(ScrollViewer::scrollable_height(&sv), 0.0, 1.0, "ScrollableHeight zoomed out");
    assert_close(ScrollViewer::horizontal_offset(&sv), 0.0, 1.0, "HorizontalOffset clamped");
    assert_close(ScrollViewer::vertical_offset(&sv), 0.0, 1.0, "VerticalOffset clamped");
}

/// `Given_ScrollViewer_Zoom.When_Zoomed_ExtentSize_Does_Not_Change`.
#[test]
fn when_zoomed_extent_size_does_not_change() {
    let content = border(500.0, 500.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.25, 4.0, false);
    let _root = load(&sv);
    let initial_width = get_f64(&sv, PROP_SCROLLVIEWER_EXTENTWIDTH);
    let initial_height = get_f64(&sv, PROP_SCROLLVIEWER_EXTENTHEIGHT);

    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(2.0), true);
    assert_close(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTWIDTH), initial_width, 1.0, "ExtentWidth zoom 2");
    assert_close(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTHEIGHT), initial_height, 1.0, "ExtentHeight zoom 2");

    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(0.5), true);
    assert_close(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTWIDTH), initial_width, 1.0, "ExtentWidth zoom 0.5");
    assert_close(get_f64(&sv, PROP_SCROLLVIEWER_EXTENTHEIGHT), initial_height, 1.0, "ExtentHeight zoom 0.5");
}

/// `Given_ScrollViewer_Zoom.When_Zoomed_ViewportSize_Does_Not_Change`.
#[test]
fn when_zoomed_viewport_size_does_not_change() {
    let content = border(500.0, 500.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.25, 4.0, false);
    let _root = load(&sv);
    let initial_width = get_f64(&sv, PROP_SCROLLVIEWER_VIEWPORTWIDTH);
    let initial_height = get_f64(&sv, PROP_SCROLLVIEWER_VIEWPORTHEIGHT);

    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(2.0), true);
    assert_close(get_f64(&sv, PROP_SCROLLVIEWER_VIEWPORTWIDTH), initial_width, 1.0, "ViewportWidth zoom 2");
    assert_close(get_f64(&sv, PROP_SCROLLVIEWER_VIEWPORTHEIGHT), initial_height, 1.0, "ViewportHeight zoom 2");

    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(0.5), true);
    assert_close(get_f64(&sv, PROP_SCROLLVIEWER_VIEWPORTWIDTH), initial_width, 1.0, "ViewportWidth zoom 0.5");
    assert_close(get_f64(&sv, PROP_SCROLLVIEWER_VIEWPORTHEIGHT), initial_height, 1.0, "ViewportHeight zoom 0.5");
}

/// `Given_ScrollViewer_Zoom.When_ScrollOffset_Exceeds_NewScrollable_After_ZoomOut`.
#[test]
fn when_scroll_offset_exceeds_new_scrollable_after_zoom_out() {
    let content = border(800.0, 800.0);
    let sv = zoom_scroll_viewer(&content, 400.0, 400.0, ZOOM_ENABLED, 0.5, 4.0, true);
    let _root = load(&sv);
    let _ = ScrollViewer::change_view_with_animation(&sv, Some(400.0), Some(400.0), None, true);
    assert_close(ScrollViewer::horizontal_offset(&sv), 400.0, 5.0, "scrolled to max horizontally");
    assert_close(ScrollViewer::vertical_offset(&sv), 400.0, 5.0, "scrolled to max vertically");

    let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(0.5), true);
    assert_close(ScrollViewer::scrollable_width(&sv), 0.0, 1.0, "ScrollableWidth zoomed out");
    assert_close(ScrollViewer::scrollable_height(&sv), 0.0, 1.0, "ScrollableHeight zoomed out");
    assert_close(ScrollViewer::horizontal_offset(&sv), 0.0, 1.0, "HorizontalOffset clamped");
    assert_close(ScrollViewer::vertical_offset(&sv), 0.0, 1.0, "VerticalOffset clamped");
}

/// `ZoomToFactor` (model method): sets the zoom factor without animation; non-finite and
/// non-positive factors are rejected (T-07-25).
#[test]
fn zoom_to_factor_sets_zoom_and_rejects_invalid_factors() {
    let content = border(500.0, 500.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, false);
    let _root = load(&sv);

    ScrollViewer::zoom_to_factor(&sv, 2.0).expect("ZoomToFactor");
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 2.0, 0.01, "ZoomToFactor");

    assert!(ScrollViewer::zoom_to_factor(&sv, f32::NAN).is_err(), "NaN rejected");
    assert!(ScrollViewer::zoom_to_factor(&sv, f32::INFINITY).is_err(), "inf rejected");
    assert!(ScrollViewer::zoom_to_factor(&sv, 0.0).is_err(), "non-positive rejected");
    assert!(ScrollViewer::zoom_to_factor(&sv, -2.0).is_err(), "negative rejected");
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 2.0, 0.01, "zoom unchanged after rejected factors");
}

/// Not upstream: zoomed content is longer than the extent of the presenter, and shorter when it is
/// zoomed out. A finger, a flick and a chained delta all end at its true end.
#[test]
fn a_finger_a_flick_and_a_chained_delta_reach_the_end_of_zoomed_content() {
    let mut ends = Vec::new();
    for zoom in [2.0, 0.5] {
        for what in ["finger", "flick", "chained"] {
            let content = border(180.0, 1000.0);
            let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, false);
            let root = load(&sv);
            let _ = ScrollViewer::change_view_with_animation(&sv, None, None, Some(zoom), true);
            let mut now = 0;
            settle(&root, &mut now, &sv);
            let end = ScrollViewer::scrollable_height(&sv);
            assert_close(end, 1000.0 * f64::from(zoom) - 200.0, 1.0, "the zoomed length");
            let mut rest = 0.0;
            for turn in 0..15 {
                match what {
                    "finger" => drag(&root, (100.0, 180.0, 30.0), 5, (1000.0 + 2000.0 * f64::from(turn), 8.0, 200.0)),
                    "flick" => drag(&root, (100.0, 180.0, 30.0), 5, (1000.0 + 2000.0 * f64::from(turn), 8.0, 0.0)),
                    _ => {
                        rest += ScrollViewer::chain_scroll_from_descendant(&content, 0.0, 150.0, true, false)
                            .remaining_vertical_delta;
                        0.0
                    }
                };
                settle(&root, &mut now, &sv);
            }
            let stands = ScrollViewer::vertical_offset(&sv);
            let rest_is_right = what != "chained" || (stands + rest - 15.0 * 150.0).abs() < 0.01;
            if (stands - end).abs() > 0.5 || !rest_is_right {
                ends.push(format!("{what} at zoom {zoom}: {stands} of {end}, rest {rest}"));
            }
        }
    }
    assert!(ends.is_empty(), "{ends:?}");
}

// ---- The end of a swipe with single snap points (13-05) ----

const MANDATORY: i64 = 2;
const OPTIONAL_SINGLE: i64 = 3;
const MANDATORY_SINGLE: i64 = 4;

/// Regular snap points, 100 px apart, in a view of 200 px; the content is `length` px long.
fn regular(length: f64, interval: f64, snap_points_type: i64) -> Strong<DependencyObject> {
    let panel = StackPanel::create();
    StackPanel::set_are_scroll_snap_points_regular(&panel, true).expect("AreScrollSnapPointsRegular");
    // Rounding would make a tiny interval 0.
    set(&panel, uno_meta::tables::PROP_UIELEMENT_USELAYOUTROUNDING, Value::Bool(false));
    for height in [interval, length - interval] {
        let child = border(180.0, height);
        set(&child, uno_meta::tables::PROP_UIELEMENT_USELAYOUTROUNDING, Value::Bool(false));
        support::append_child(&panel, &child);
    }
    let sv = zoom_scroll_viewer(&panel, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, false);
    set(&sv, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE, Value::Enum(snap_points_type));
    sv
}

/// The finger brings the content from `start` to `release` and lifts, still fast, on its way `down`
/// (-1 moves the content forwards). Returns where the content comes to rest. With `frames` false the
/// offsets of the ScrollViewer lag behind.
fn let_go(
    root: &support::TestRoot,
    sv: &Strong<DependencyObject>,
    (start, release): (f64, f64),
    down: f64,
    frames: bool,
) -> f64 {
    // Without the snap points, to stand between them.
    let snap = sv.get_value(PropertyIndex(PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE));
    set(sv, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE, Value::Enum(0));
    ScrollViewer::change_view_with_animation(sv, None, Some(start), None, true).expect("ChangeView");
    let mut now = 0;
    settle(root, &mut now, sv);
    assert_eq!(ScrollViewer::vertical_offset(sv), start);
    set(sv, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE, snap);
    let mut time = 1000.0;
    let mut y = 100.0 - 50.0 * down;
    send(root, touch(InputKind::PointerDown, 100.0, y, time));
    // The first 10 px are the start distance.
    let mut offset = start;
    y += 10.0 * down;
    for step in 0..=3 {
        time += 8.0;
        if step > 0 {
            let to = start + (release - start) * f64::from(step) / 3.0;
            y -= to - offset;
            offset = to;
        }
        send(root, touch(InputKind::PointerMove, 100.0, y, time));
        if frames {
            root.pump();
        }
    }
    send(root, touch(InputKind::PointerUp, 100.0, y, time));
    settle(root, &mut now, sv);
    ScrollViewer::vertical_offset(sv)
}

/// The next snap point from the release point in the direction of the speed (`SnapPointsType`).
#[test]
fn a_fast_finger_goes_to_the_next_regular_snap_point() {
    // (length, start, release, down, expected)
    let cases = [
        (1000.0, 140.0, 170.0, -1.0, 200.0),
        (1000.0, 90.0, 120.0, -1.0, 200.0),
        (1000.0, 200.0, 170.0, 1.0, 100.0),
        (1000.0, 260.0, 230.0, 1.0, 200.0),
        (1000.0, 70.0, 100.0, -1.0, 200.0),
        (1000.0, 130.0, 100.0, 1.0, 0.0),
        (1000.0, 60.0, 30.0, 1.0, 0.0),
        // The range is 250 px, and 200 the last point in it.
        (450.0, 180.0, 210.0, -1.0, 200.0),
        (450.0, 150.0, 180.0, -1.0, 200.0),
    ];
    let mut wrong = Vec::new();
    for frames in [true, false] {
        for (length, start, release, down, expected) in cases {
            let sv = regular(length, 100.0, MANDATORY_SINGLE);
            let rest = let_go(&load(&sv), &sv, (start, release), down, frames);
            if (rest - expected).abs() > 0.01 {
                wrong.push(format!("let go at {release} of {length}, down {down}, frames {frames}: {rest}, expected {expected}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// At zoom 2 the points are 200 px apart, and the last offset is 800 * 2 - 200.
#[test]
fn single_snap_points_scale_with_the_zoom() {
    let mut wrong = Vec::new();
    for (start, release, down, expected) in [
        (100.0, 130.0, -1.0, 200.0),
        (900.0, 930.0, -1.0, 1000.0),
        (1210.0, 1240.0, -1.0, 1400.0),
        (1240.0, 1210.0, 1.0, 1200.0),
    ] {
        let sv = regular(800.0, 100.0, MANDATORY_SINGLE);
        let root = load(&sv);
        ScrollViewer::change_view_with_animation(&sv, None, None, Some(2.0), true).expect("zoom");
        let rest = let_go(&root, &sv, (start, release), down, true);
        if (rest - expected).abs() > 0.01 {
            wrong.push(format!("let go at {release}, down {down}: {rest}, expected {expected}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// `ChangeView` and the end of a slow finger go to the nearest point, as before, and optional points stop
/// neither.
#[test]
fn the_other_ways_to_a_regular_snap_point_stay() {
    for (snap_points_type, to, expected) in [
        (MANDATORY, 170.0, 200.0),
        (MANDATORY, 120.0, 100.0),
        (MANDATORY_SINGLE, 170.0, 200.0),
        (MANDATORY_SINGLE, 120.0, 100.0),
        (OPTIONAL_SINGLE, 170.0, 170.0),
        (1, 170.0, 170.0),
    ] {
        let sv = regular(1000.0, 100.0, snap_points_type);
        let root = load(&sv);
        ScrollViewer::change_view_with_animation(&sv, None, Some(to), None, true).expect("ChangeView");
        settle(&root, &mut 0, &sv);
        assert_eq!(ScrollViewer::vertical_offset(&sv), expected, "type {snap_points_type}, to {to}");
    }
}

/// Regular points count from the near edge with the alignment Far too. The range is 850 px: WinUI counts
/// from its end and goes to 150 (`tracking/deviations/13-11-far-aligned-regular-snap-points.md`).
#[test]
fn regular_far_snap_points_count_from_the_near_edge() {
    let sv = regular(1050.0, 100.0, MANDATORY);
    set(&sv, uno_meta::tables::PROP_SCROLLVIEWER_VERTICALSNAPPOINTSALIGNMENT, Value::Enum(2));
    let root = load(&sv);
    ScrollViewer::change_view_with_animation(&sv, None, Some(170.0), None, true).expect("ChangeView");
    settle(&root, &mut 0, &sv);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 200.0);
}

/// The points of zoomed content beyond its unzoomed length count too: 800 * 2 - 200 is the last offset
/// (`AdjustTargetHorizontalOffset`).
#[test]
fn a_change_view_reaches_every_point_of_zoomed_content() {
    for (to, expected) in [(170.0, 200.0), (1130.0, 1200.0), (1070.0, 1000.0), (1390.0, 1400.0)] {
        let sv = regular(800.0, 100.0, MANDATORY);
        let root = load(&sv);
        ScrollViewer::change_view_with_animation(&sv, None, None, Some(2.0), true).expect("zoom");
        ScrollViewer::change_view_with_animation(&sv, None, Some(to), None, true).expect("ChangeView");
        settle(&root, &mut 0, &sv);
        assert_eq!(ScrollViewer::vertical_offset(&sv), expected, "to {to}");
    }
}

/// Centred points start at the first one that is not before the content. An app chooses the interval.
#[test]
fn a_tiny_interval_of_centred_snap_points_ends() {
    for interval in [1e-6, 1e-30, 0.0] {
        for snap_points_type in [MANDATORY, MANDATORY_SINGLE] {
            let sv = regular(1000.0, interval, snap_points_type);
            set(&sv, uno_meta::tables::PROP_SCROLLVIEWER_VERTICALSNAPPOINTSALIGNMENT, Value::Enum(CENTER));
            set(&sv, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(200.0));
            let rest = let_go(&load(&sv), &sv, (150.0, 180.0), -1.0, true);
            assert!((0.0..=800.0).contains(&rest), "interval {interval}, type {snap_points_type}: {rest}");
        }
    }
}

// ---- The events of a gesture (13-07) ----

use view_events::{ViewEvent, changing, coalesced, is_one_gesture, order, put_back, take, watch};

fn frames(root: &support::TestRoot, now: &mut u64, count: u32) {
    for _ in 0..count {
        *now += FRAME_NS;
        prepare_frame(&root.content_root(), *now).expect("frame");
        root.pump_at(*now);
    }
}

/// Two layouts and some frames after the end: nothing follows.
#[track_caller]
fn assert_nothing_follows(root: &support::TestRoot, now: &mut u64, sv: &Strong<DependencyObject>, what: &str) {
    for _ in 0..2 {
        UIElement::invalidate_measure(sv);
        root.layout().expect("layout");
        frames(root, now, 40);
    }
    assert_eq!(order(&take(sv)), "", "{what}: something follows");
}

/// Two fingers zoom in ten movements: every view on the way is an intermediate one, and has the zoom
/// factor and the offsets of the same movement.
#[test]
fn a_pinch_raises_one_final_view_changed() {
    let content = border(400.0, 400.0);
    let sv = zoom_scroll_viewer(&content, 200.0, 200.0, ZOOM_ENABLED, 0.5, 4.0, true);
    let root = load(&sv);
    let finger = |kind, id: u32, y: f64, time: f64| {
        let flags = if kind == InputKind::PointerUp { 0 } else { UNO_INPUT_FLAG_IN_CONTACT } | UNO_INPUT_FLAG_IN_RANGE;
        let event = InputEvent::new(kind, (time * 1_000_000.0) as u64)
            .with_pointer(id, PointerDeviceKind::Touch, 100.0, y)
            .with_flags(flags | if id == 1 { UNO_INPUT_FLAG_PRIMARY } else { 0 });
        send(&root, if kind == InputKind::PointerUp { event } else { event.with_pressure(1.0) });
        root.layout().expect("layout");
        root.pump();
    };
    finger(InputKind::PointerDown, 1, 60.0, 1000.0);
    finger(InputKind::PointerDown, 2, 100.0, 1000.0);
    // The start distance.
    finger(InputKind::PointerMove, 2, 120.0, 1010.0);
    watch(&sv);
    for step in 1..=10 {
        finger(InputKind::PointerMove, 2, 120.0 + 6.0 * f64::from(step), 1010.0 + 10.0 * f64::from(step));
    }
    finger(InputKind::PointerUp, 2, 180.0, 2000.0);
    finger(InputKind::PointerUp, 1, 60.0, 3000.0);
    let events = take(&sv);
    assert_eq!(order(&events), format!("S{}FC", "gi".repeat(10)));
    for pair in events[1..21].chunks(2) {
        let [ViewEvent::Changing(args, _), ViewEvent::Changed(view, true)] = pair else { panic!("{pair:?}") };
        assert_eq!(args.next_view, *view);
        assert!(!args.is_inertial && args.final_view == args.next_view, "{args:?}");
    }
    assert_eq!(ScrollViewer::zoom_factor(&sv), 2.0);
    assert!(!ScrollViewer::is_in_manipulation(&sv));
    assert_nothing_follows(&root, &mut 0, &sv, "pinch");
}

fn take_and_keep(sv: &Strong<DependencyObject>) -> Vec<ViewEvent> {
    let events = take(sv);
    put_back(sv, &events);
    events
}

/// 60 Hz frames until the gesture ends, at most `most` of them. In the frame of Completed the content
/// stands, and the gesture is over.
#[track_caller]
fn frames_to_the_end(root: &support::TestRoot, now: &mut u64, sv: &Strong<DependencyObject>, most: u32, what: &str) -> u32 {
    for count in 0..=most {
        if take_and_keep(sv).last() == Some(&ViewEvent::Completed) {
            assert!(!ScrollViewer::is_in_manipulation(sv), "{what}: Completed, and the gesture goes on");
            return count;
        }
        frames(root, now, 1);
    }
    panic!("{what}: no end after {most} frames: {}", order(&take(sv)));
}

/// The view that the finger leaves and those of the snap are intermediate ones, the one on the point is
/// the final one, and Completed comes with it.
#[test]
fn a_snap_that_glides_ends_once() {
    const OPTIONAL_SINGLE: i64 = 3;
    // The longest animated scroll takes 475 ms.
    const SNAP_FRAMES: u32 = 30;
    type Then = fn(&support::TestRoot, &mut u64);
    let nothing: Then = |_, _| {};
    let tap: Then = |root, _| {
        send(root, touch(InputKind::PointerDown, 100.0, 100.0, 5000.0));
        send(root, touch(InputKind::PointerUp, 100.0, 100.0, 5050.0));
    };
    let drag_on: Then = |root, _| {
        drag(root, (100.0, 190.0, 80.0), 5, (5000.0, 100.0, 300.0));
    };
    let unload: Then = |root, now| {
        root.set_content(&border(10.0, 10.0));
        frames(root, now, 1);
    };
    // (what, kind, way of the finger, ms between its moves, rest before it lifts, in the middle of the snap,
    // where the content comes to rest, most frames to the end). The first of the five moves only starts the gesture.
    for (what, kind, way, step_ms, rest_ms, then, rest, most) in [
        ("forwards", MANDATORY, 80.0, 100.0, 300.0, nothing, Some(100.0), SNAP_FRAMES),
        ("backwards", MANDATORY, 40.0, 100.0, 300.0, nothing, Some(0.0), SNAP_FRAMES),
        ("a tap", MANDATORY, 80.0, 100.0, 300.0, tap, Some(100.0), SNAP_FRAMES),
        ("a new drag", MANDATORY, 80.0, 100.0, 300.0, drag_on, Some(200.0), SNAP_FRAMES),
        ("on a point", MANDATORY, 125.0, 100.0, 300.0, nothing, Some(100.0), 0),
        ("unloaded", MANDATORY, 80.0, 100.0, 300.0, unload, None, 0),
        ("fast, one point", MANDATORY_SINGLE, 80.0, 8.0, 0.0, nothing, Some(100.0), SNAP_FRAMES),
        ("very fast, one point", MANDATORY_SINGLE, 80.0, 1.0, 0.0, nothing, Some(100.0), SNAP_FRAMES),
        ("fast, where the coast ends", OPTIONAL_SINGLE, 80.0, 8.0, 0.0, nothing, None, SNAP_FRAMES),
    ] {
        let sv = regular(2000.0, 100.0, kind);
        let root = load(&sv);
        let mut now = 0;
        watch(&sv);
        drag(&root, (100.0, 190.0, 190.0 - way), 5, (1000.0, step_ms, rest_ms));
        if most > 0 || rest.is_none() {
            let events = order(&take_and_keep(&sv));
            assert!(!events.contains(['F', 'C']), "{what}: {events} when the finger lifts");
            assert!(ScrollViewer::is_in_manipulation(&sv), "{what}: the snap belongs to the gesture");
            frames(&root, &mut now, 2);
            assert!(!order(&take_and_keep(&sv)).contains(['F', 'C']), "{what}: in the snap");
        }
        then(&root, &mut now);
        let count = frames_to_the_end(&root, &mut now, &sv, most, what);
        let events = take(&sv);
        assert!(is_one_gesture(&coalesced(&order(&events))), "{what}: {}", order(&events));
        let offset = ScrollViewer::vertical_offset(&sv);
        if let Some(rest) = rest {
            assert_eq!(offset, rest, "{what}: after {count} frames");
        }
        // The views of the last snap name its end.
        for args in changing(&events).iter().rev().take_while(|args| args.is_inertial && what != "unloaded") {
            assert_eq!(args.final_view.vertical_offset, offset, "{what}");
        }
        assert_nothing_follows(&root, &mut now, &sv, what);
    }
}

/// The app scrolls to a place between two points: the scroll to that place and the snap that follows
/// have one final view.
#[test]
fn an_animated_change_view_between_two_points_ends_once() {
    let sv = regular(2000.0, 100.0, MANDATORY);
    let root = load(&sv);
    let mut now = 0;
    watch(&sv);
    for (disable_animation, to, rest) in [(false, 130.0, 100.0), (false, 370.0, 400.0), (true, 130.0, 100.0)] {
        let what = format!("to {to}, disable_animation {disable_animation}");
        ScrollViewer::change_view_with_animation(&sv, None, Some(to), None, disable_animation).expect("ChangeView");
        frames(&root, &mut now, 90);
        let order = order(&take(&sv));
        assert_eq!(ScrollViewer::vertical_offset(&sv), rest, "{what}: {order}");
        assert!(order.strip_suffix('F').is_some_and(|views| !views.contains(['F', 'S', 'C'])), "{what}: {order}");
        assert_nothing_follows(&root, &mut now, &sv, &what);
    }
}


// ---- Zoom snap points, and the zoom that glides out (13-08) ----

const OPTIONAL: i64 = 1;
/// A snap of the zoom takes 0.25 s.
const ZOOM_SNAP_FRAMES: u32 = 16;

fn zoom_snap_points(sv: &DependencyObject) -> Strong<DependencyObject> {
    match sv.get_value(PropertyIndex(PROP_SCROLLVIEWER_ZOOMSNAPPOINTS)) {
        Value::Object(list) => list,
        other => panic!("no list: {other:?}"),
    }
}

fn set_zoom_snap_points(sv: &DependencyObject, kind: i64, points: &[f64]) {
    set(sv, PROP_SCROLLVIEWER_ZOOMSNAPPOINTSTYPE, Value::Enum(kind));
    for point in points {
        GeometryCollections::append(&zoom_snap_points(sv), Value::F64(*point)).expect("a point");
    }
}

/// A view of 400 px on content of 4000 px, at 1500, 1500 and this zoom factor.
fn zoomed(min: f32, max: f32, zoom: f32) -> (support::TestRoot, Strong<DependencyObject>) {
    let sv = zoom_scroll_viewer(&border(4000.0, 4000.0), 400.0, 400.0, ZOOM_ENABLED, min, max, true);
    let root = load(&sv);
    ScrollViewer::change_view_with_animation(&sv, Some(1500.0), Some(1500.0), Some(zoom), true).expect("ChangeView");
    root.layout().expect("layout");
    (root, sv)
}

/// Two fingers on a horizontal line around `centre`. `ms` is the input time.
struct Fingers<'a> {
    root: &'a support::TestRoot,
    sv: &'a Strong<DependencyObject>,
    centre: (f64, f64),
    distance: f64,
    ms: f64,
}

impl<'a> Fingers<'a> {
    /// Presses them and lets the gesture begin, with a movement towards each other.
    fn down(root: &'a support::TestRoot, sv: &'a Strong<DependencyObject>, centre: (f64, f64), distance: f64, ms: f64) -> Self {
        let mut fingers = Fingers { root, sv, centre, distance: distance + 24.0, ms };
        fingers.send(InputKind::PointerDown, 1);
        fingers.send(InputKind::PointerDown, 2);
        fingers.to(distance, 8.0);
        fingers
    }

    fn send(&self, kind: InputKind, id: u32) {
        let side = if id == 1 { -0.5 } else { 0.5 };
        let in_contact = matches!(kind, InputKind::PointerDown | InputKind::PointerMove);
        let primary = if id == 1 { UNO_INPUT_FLAG_PRIMARY } else { 0 };
        let event = InputEvent::new(kind, (self.ms * 1_000_000.0) as u64)
            .with_pointer(id, PointerDeviceKind::Touch, self.centre.0 + side * self.distance, self.centre.1)
            .with_flags(UNO_INPUT_FLAG_IN_RANGE | primary | if in_contact { UNO_INPUT_FLAG_IN_CONTACT } else { 0 });
        send(self.root, if in_contact { event.with_pressure(1.0) } else { event });
        self.root.layout().expect("layout");
        self.root.pump();
    }

    /// Both are this far apart `after_ms` later.
    fn to(&mut self, distance: f64, after_ms: f64) {
        self.distance = distance;
        self.ms += after_ms;
        self.send(InputKind::PointerMove, 1);
        self.send(InputKind::PointerMove, 2);
    }

    /// In five movements of 8 ms to this zoom factor.
    fn zoom_to(&mut self, zoom: f64) {
        let (distance, per_pixel) = (self.distance, f64::from(ScrollViewer::zoom_factor(self.sv)) / self.distance);
        for step in 1..=5 {
            self.to(distance + (zoom / per_pixel - distance) * f64::from(step) / 5.0, 8.0);
        }
    }

    fn up(&mut self, id: u32, after_ms: f64) {
        self.ms += after_ms;
        self.send(InputKind::PointerUp, id);
    }

    /// The point of the content that stands under the centre, by the numbers of the ScrollViewer.
    fn held(&self) -> (f64, f64) {
        let zoom = f64::from(ScrollViewer::zoom_factor(self.sv));
        (
            (ScrollViewer::horizontal_offset(self.sv) + self.centre.0) / zoom,
            (ScrollViewer::vertical_offset(self.sv) + self.centre.1) / zoom,
        )
    }

    #[track_caller]
    fn assert_holds(&self, held: (f64, f64), what: &str) {
        let (zoom, now) = (f64::from(ScrollViewer::zoom_factor(self.sv)), self.held());
        let (x, y) = ((now.0 - held.0) * zoom, (now.1 - held.1) * zoom);
        assert!(x.abs() < 0.5 && y.abs() < 0.5, "{what}: at {zoom} the point stands {x}, {y} px beside the centre");
    }
}

/// Each ViewChanging without a finger names the view where the content came to rest.
#[track_caller]
fn assert_names_its_end(events: &[ViewEvent], sv: &DependencyObject, what: &str) {
    let inertial: Vec<_> = changing(events).into_iter().filter(|args| args.is_inertial).collect();
    assert!(!inertial.is_empty(), "{what}: nothing moved by itself");
    for args in inertial {
        let (named, end) = (args.final_view, view_events::view(sv));
        let is_near = (named.horizontal_offset - end.horizontal_offset).abs() < 0.01
            && (named.vertical_offset - end.vertical_offset).abs() < 0.01;
        assert!(is_near && named.zoom_factor == end.zoom_factor, "{what}: {named:?}, and it ends at {end:?}");
    }
}

/// The list is there without a step of the app, and each ScrollViewer has its own.
#[test]
fn zoom_snap_points_are_a_list_of_each_scroll_viewer() {
    let (one, two) = (ScrollViewer::create(), ScrollViewer::create());
    assert!(DoubleCollection::values(&zoom_snap_points(&one)).is_empty());
    set_zoom_snap_points(&one, MANDATORY, &[1.0, 2.0, 4.0]);
    assert_eq!(DoubleCollection::values(&zoom_snap_points(&one)), [1.0, 2.0, 4.0]);
    assert!(DoubleCollection::values(&zoom_snap_points(&two)).is_empty());
}

#[test]
fn a_pinch_ends_on_the_nearest_zoom_snap_point() {
    for kind in [MANDATORY, MANDATORY_SINGLE] {
        // (limits, zoom at the start, where the fingers let go, where it ends)
        for ((min, max), start, release, end) in [
            ((0.5, 4.0), 1.0, 1.4, 1.0),
            ((0.5, 4.0), 1.0, 1.6, 2.0),
            ((0.5, 4.0), 2.0, 3.2, 4.0),
            ((0.5, 4.0), 1.0, 0.6, 1.0),
            // 4 is nearer, and beyond the limit.
            ((0.5, 3.0), 3.0, 3.0, 2.0),
            ((0.5, 3.0), 3.0, 2.9, 2.0),
        ] {
            let what = format!("type {kind}, {min} to {max}, from {start}, let go at {release}");
            let (root, sv) = zoomed(min, max, start);
            set_zoom_snap_points(&sv, kind, &[1.0, 2.0, 4.0]);
            watch(&sv);
            let mut fingers = Fingers::down(&root, &sv, (180.0, 210.0), 150.0, 1000.0);
            fingers.zoom_to(release);
            assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), release, 0.001, &what);
            let held = fingers.held();
            fingers.up(1, 200.0);
            fingers.up(2, 8.0);
            assert!(!order(&take_and_keep(&sv)).contains(['F', 'C']), "{what}: the way to the point belongs to the gesture");
            let mut now = 0;
            for _ in 0..ZOOM_SNAP_FRAMES {
                fingers.assert_holds(held, &what);
                frames(&root, &mut now, 1);
            }
            let events = take(&sv);
            assert!(is_one_gesture(&coalesced(&order(&events))), "{what}: {}", order(&events));
            assert_eq!(f64::from(ScrollViewer::zoom_factor(&sv)), end, "{what}");
            assert_names_its_end(&events, &sv, &what);
            assert_nothing_follows(&root, &mut now, &sv, &what);
        }
    }
}

#[test]
fn a_zoom_without_a_mandatory_snap_point_stays() {
    for (kind, points) in [
        (0, &[1.0, 2.0][..]),
        (OPTIONAL, &[1.0, 2.0]),
        (OPTIONAL_SINGLE, &[1.0, 2.0]),
        (MANDATORY, &[]),
        (MANDATORY, &[-1.0, 0.0, 0.4, 5.0, 1e300]),
    ] {
        let what = format!("type {kind}, {points:?}");
        let (root, sv) = zoomed(0.5, 4.0, 1.0);
        set_zoom_snap_points(&sv, kind, points);
        watch(&sv);
        let mut fingers = Fingers::down(&root, &sv, (180.0, 210.0), 150.0, 1000.0);
        fingers.zoom_to(1.6);
        let view = view_events::view(&sv);
        fingers.up(1, 200.0);
        fingers.up(2, 8.0);
        assert!(is_one_gesture(&coalesced(&order(&take(&sv)))), "{what}: it ends at once");
        assert_nothing_follows(&root, &mut 0, &sv, &what);
        assert_eq!(view_events::view(&sv), view, "{what}");
    }
}

/// `ChangeView` goes to the nearest point, also when it names no zoom factor (`ChangeViewInternal`,
/// ScrollViewer_Partial.cpp:3683 and :4291). `ZoomToFactor`, `ScrollToVerticalOffset` and the wheel do not.
#[test]
fn a_change_view_goes_to_the_nearest_zoom_snap_point() {
    for disable_animation in [true, false] {
        for (zoom, end) in [(Some(1.4), 1.0), (Some(1.6), 2.0), (Some(100.0), 2.0), (None, 1.0)] {
            let what = format!("to {zoom:?}, disable_animation {disable_animation}");
            let (root, sv) = zoomed(0.5, 3.0, 1.2);
            set_zoom_snap_points(&sv, MANDATORY, &[1.0, 2.0, 4.0]);
            ScrollViewer::change_view_with_animation(&sv, None, Some(900.0), zoom, disable_animation).expect("ChangeView");
            settle(&root, &mut 0, &sv);
            assert_eq!((ScrollViewer::vertical_offset(&sv), f64::from(ScrollViewer::zoom_factor(&sv))), (900.0, end), "{what}");
        }
    }
    let (root, sv) = zoomed(0.5, 3.0, 1.2);
    set_zoom_snap_points(&sv, MANDATORY, &[1.0, 2.0, 4.0]);
    ScrollViewer::scroll_to_vertical_offset(&sv, 900.0).expect("ScrollToVerticalOffset");
    ScrollViewer::zoom_to_factor(&sv, 1.6).expect("ZoomToFactor");
    settle(&root, &mut 0, &sv);
    assert_eq!((ScrollViewer::vertical_offset(&sv), ScrollViewer::zoom_factor(&sv)), (900.0, 1.6));
    let wheel = InputEvent::new(InputKind::PointerWheel, 1_000_000)
        .with_pointer(9, PointerDeviceKind::Mouse, 100.0, 100.0)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY)
        .with_modifiers(1)
        .with_wheel_delta(120);
    send(&root, wheel);
    settle(&root, &mut 0, &sv);
    assert_close(f64::from(ScrollViewer::zoom_factor(&sv)), 1.76, 0.001, "Ctrl and the wheel");
}

/// What comes in the middle of the way to the point. A tap does not stop it, as with the offsets; a finger
/// that moves takes it over in the same gesture.
#[test]
fn a_zoom_on_its_way_to_a_point_ends_once() {
    type Then = fn(&support::TestRoot, &Strong<DependencyObject>, &mut u64);
    let cases: [(&str, Then, Option<f64>); 6] = [
        ("a tap", |root, _, _| {
            send(root, touch(InputKind::PointerDown, 100.0, 100.0, 5000.0));
            send(root, touch(InputKind::PointerUp, 100.0, 100.0, 5050.0));
        }, Some(2.0)),
        ("a finger that pans", |root, _, _| {
            drag(root, (100.0, 190.0, 80.0), 5, (5000.0, 100.0, 300.0));
        }, Some(2.0)),
        ("two fingers", |root, sv, _| {
            let mut fingers = Fingers::down(root, sv, (180.0, 210.0), 150.0, 5000.0);
            fingers.zoom_to(3.5);
            fingers.up(2, 200.0);
            fingers.up(1, 200.0);
        }, Some(4.0)),
        ("ChangeView", |_, sv, _| {
            ScrollViewer::change_view_with_animation(sv, None, None, Some(1.1), true).expect("ChangeView");
        }, Some(1.0)),
        ("no zoom any more", |_, sv, _| set(sv, PROP_SCROLLVIEWER_ZOOMMODE, Value::Enum(ZOOM_DISABLED)), Some(1.0)),
        ("unloaded", |root, _, now| {
            root.set_content(&border(10.0, 10.0));
            root.layout().expect("layout");
            frames(root, now, 1);
            assert!(!uno_element::composition_target::has_rendering_handlers(), "a frame callback stays");
        }, None),
    ];
    for (what, then, end) in cases {
        let (root, sv) = zoomed(0.5, 4.0, 1.0);
        set_zoom_snap_points(&sv, MANDATORY, &[1.0, 2.0, 4.0]);
        watch(&sv);
        let mut now = 0;
        let mut fingers = Fingers::down(&root, &sv, (180.0, 210.0), 150.0, 1000.0);
        fingers.zoom_to(1.6);
        fingers.up(1, 200.0);
        fingers.up(2, 8.0);
        frames(&root, &mut now, 3);
        let zoom = ScrollViewer::zoom_factor(&sv);
        assert!(zoom > 1.61 && zoom < 1.99, "{what}: in the middle, {zoom}");
        then(&root, &sv, &mut now);
        frames(&root, &mut now, 60);
        let events = order(&take(&sv));
        assert!(is_one_gesture(&coalesced(&events)), "{what}: {events}");
        if let Some(end) = end {
            assert_eq!(f64::from(ScrollViewer::zoom_factor(&sv)), end, "{what}");
        }
        assert!(!ScrollViewer::is_in_manipulation(&sv), "{what}");
        assert_nothing_follows(&root, &mut now, &sv, what);
    }
}

// Zoom inertia.

/// The frames of a glide. In each one the zoom goes on in its direction, and the point under the centre
/// stays there. Returns the zoom factors.
#[track_caller]
fn glide(fingers: &Fingers<'_>, now: &mut u64, what: &str) -> Vec<f32> {
    let held = fingers.held();
    let mut zooms = vec![ScrollViewer::zoom_factor(fingers.sv)];
    for _ in 0..240 {
        if !ScrollViewer::is_in_manipulation(fingers.sv) {
            return zooms;
        }
        frames(fingers.root, now, 1);
        fingers.assert_holds(held, what);
        zooms.push(ScrollViewer::zoom_factor(fingers.sv));
    }
    panic!("{what}: it does not end: {zooms:?}");
}

/// A pinch whose distance goes on by 4 px every 8 ms, 500 px/s, until the fingers lift one after the other.
fn fast_pinch<'a>(root: &'a support::TestRoot, sv: &'a Strong<DependencyObject>, step: f64) -> Fingers<'a> {
    let mut fingers = Fingers::down(root, sv, (180.0, 210.0), 200.0, 1000.0);
    for _ in 0..8 {
        fingers.to(fingers.distance + step, 8.0);
    }
    fingers
}

#[test]
fn a_fast_pinch_glides_out_around_the_last_centre() {
    // (limits, px for each movement, whether a limit stops it)
    for ((min, max), step, limit) in [
        ((0.1, 10.0), 4.0, None),
        ((0.1, 10.0), -4.0, None),
        ((0.1, 3.0), 8.0, Some(3.0)),
        ((1.1, 10.0), -8.0, Some(1.1)),
    ] {
        let what = format!("{min} to {max}, {step} px");
        let (root, sv) = zoomed(min, max, 2.0);
        watch(&sv);
        let mut fingers = fast_pinch(&root, &sv, step);
        fingers.up(2, 8.0);
        fingers.up(1, 30.0);
        assert!(!order(&take_and_keep(&sv)).contains(['F', 'C']), "{what}: the glide belongs to the gesture");
        let release = ScrollViewer::zoom_factor(&sv);
        let mut now = 0;
        let zooms = glide(&fingers, &mut now, &what);
        assert!(zooms.len() > 6, "{what}: several frames: {zooms:?}");
        let grows = |a: f32, b: f32| if step > 0.0 { b >= a } else { b <= a };
        assert!(zooms.windows(2).all(|pair| grows(pair[0], pair[1])), "{what}: {zooms:?}");
        let end = *zooms.last().expect("zooms");
        assert!((end / release - 1.0).abs() > 0.05, "{what}: it goes on: {zooms:?}");
        if let Some(limit) = limit {
            assert_eq!(end, limit, "{what}: {zooms:?}");
        }
        // It begins with the speed of the fingers, and slows down.
        if limit.is_none() {
            let speed = f64::from((zooms[1] - zooms[0]) / release) * fingers.distance / 0.016_667;
            assert!((speed.abs() - 500.0).abs() < 100.0, "{what}: {speed} px/s");
            let last = zooms.len() - 1;
            assert!((zooms[1] - zooms[0]).abs() > 2.0 * (zooms[last - 1] - zooms[last - 2]).abs(), "{what}: {zooms:?}");
        }
        let events = take(&sv);
        assert!(is_one_gesture(&coalesced(&order(&events))), "{what}: {}", order(&events));
        assert_names_its_end(&events, &sv, &what);
        assert_nothing_follows(&root, &mut now, &sv, &what);
    }
}

thread_local! {
    /// Cancels in this event of the ScrollViewer, when it has come so often.
    static CANCEL_AT: Cell<u32> = const { Cell::new(0) };
    static CANCELLED: Cell<Option<bool>> = const { Cell::new(None) };
}

extern "C" fn cancel_in_event(_: *mut c_void, sv: &DependencyObject, _: &mut RoutedEventArgs) {
    CANCEL_AT.set(CANCEL_AT.get().wrapping_sub(1));
    if CANCEL_AT.get() == 0 {
        let Value::Object(content) = ContentControl::content(sv) else { panic!("no content") };
        CANCELLED.set(Some(UIElement::cancel_direct_manipulations(&content)));
    }
}

/// The zoom stands where the event of the cancel was, also when the last movement came with the release.
#[test]
fn a_cancel_in_an_event_of_the_pinch_stops_it() {
    use uno_meta::tables::{EVENT_SCROLLVIEWER_DIRECTMANIPULATIONSTARTED, EVENT_SCROLLVIEWER_VIEWCHANGED, EVENT_SCROLLVIEWER_VIEWCHANGING};
    for (name, event, cancel_at) in [
        ("Started", EVENT_SCROLLVIEWER_DIRECTMANIPULATIONSTARTED, 1),
        ("ViewChanging", EVENT_SCROLLVIEWER_VIEWCHANGING, 1),
        ("ViewChanging", EVENT_SCROLLVIEWER_VIEWCHANGING, 9),
        ("ViewChanged", EVENT_SCROLLVIEWER_VIEWCHANGED, 1),
        ("ViewChanged", EVENT_SCROLLVIEWER_VIEWCHANGED, 9),
        ("ViewChanging in the release", EVENT_SCROLLVIEWER_VIEWCHANGING, u32::MAX),
    ] {
        let what = format!("{name} {cancel_at}");
        let (root, sv) = zoomed(0.1, 10.0, 1.8);
        UIElement::add_handler(&sv, uno_element::EventIndex(event), cancel_in_event, std::ptr::null_mut(), None, false);
        CANCELLED.set(None);
        CANCEL_AT.set(cancel_at);
        watch(&sv);
        let mut fingers = fast_pinch(&root, &sv, 4.0);
        if cancel_at == u32::MAX {
            CANCEL_AT.set(1);
            fingers.distance += 8.0;
        } else {
            let at = ScrollViewer::zoom_factor(&sv);
            assert_eq!(CANCELLED.get(), Some(true), "{what}");
            fingers.to(fingers.distance + 40.0, 8.0);
            assert_eq!(ScrollViewer::zoom_factor(&sv), at, "{what}: the movement after it");
            assert!(at < 2.0, "{what}: {at}");
        }
        fingers.up(2, 8.0);
        let at = ScrollViewer::zoom_factor(&sv);
        fingers.up(1, 8.0);
        let mut now = 0;
        frames(&root, &mut now, 60);
        assert_eq!(CANCELLED.get(), Some(true), "{what}");
        assert_eq!(ScrollViewer::zoom_factor(&sv), at, "{what}: it glides");
        let order = order(&take(&sv));
        assert_eq!((order.matches('S').count(), order.matches('C').count()), (1, 1), "{what}: {order}");
        assert!(order.ends_with("FC"), "{what}: {order}");
    }
}

/// Where the fingers leave it, it stays, or goes to its snap point.
#[test]
fn a_pinch_without_speed_stands() {
    type Before = fn(&mut Fingers<'_>);
    let cases: [(&str, bool, Before); 7] = [
        ("200 ms after the last movement", true, |fingers| {
            fingers.up(2, 8.0);
            fingers.up(1, 192.0);
        }),
        ("the fingers stand before they lift", true, |fingers| {
            for step in 0..20 {
                // Both go the same way.
                fingers.centre.0 += if step % 2 == 0 { 1.0 } else { -1.0 };
                fingers.to(fingers.distance, 8.0);
            }
            fingers.up(2, 8.0);
            fingers.up(1, 8.0);
        }),
        ("no inertia", false, |fingers| {
            fingers.up(2, 8.0);
            fingers.up(1, 8.0);
        }),
        ("no inertia, a slow end", false, |fingers| {
            fingers.up(2, 8.0);
            fingers.up(1, 192.0);
        }),
        ("one pans on for 300 ms", true, |fingers| {
            fingers.up(2, 8.0);
            for _ in 0..30 {
                fingers.centre.1 -= 1.0;
                fingers.ms += 10.0;
                fingers.send(InputKind::PointerMove, 1);
            }
            fingers.up(1, 8.0);
        }),
        ("the system takes the fingers away", true, |fingers| {
            fingers.ms += 8.0;
            fingers.send(InputKind::PointerCancel, 2);
            fingers.send(InputKind::PointerCancel, 1);
        }),
        ("the app ends the gesture", true, |fingers| {
            let Value::Object(content) = ContentControl::content(fingers.sv) else { panic!("no content") };
            assert!(UIElement::cancel_direct_manipulations(&content));
            fingers.up(2, 8.0);
            fingers.up(1, 8.0);
        }),
    ];
    for kind in [OPTIONAL, MANDATORY] {
        for (what, inertia, lift) in cases {
            let what = format!("{what}, type {kind}");
            let (root, sv) = zoomed(0.1, 10.0, 1.8);
            set(&sv, PROP_SCROLLVIEWER_ISZOOMINERTIAENABLED, Value::Bool(inertia));
            set_zoom_snap_points(&sv, kind, &[1.0, 2.0, 4.0]);
            watch(&sv);
            let mut fingers = fast_pinch(&root, &sv, 4.0);
            let release = ScrollViewer::zoom_factor(&sv);
            lift(&mut fingers);
            let mut now = 0;
            frames(&root, &mut now, 240);
            let end = ScrollViewer::zoom_factor(&sv);
            if kind == MANDATORY {
                assert_eq!(end, 2.0, "{what}: from {release}");
            } else {
                assert!((end - release).abs() < 0.001, "{what}: {end}, let go at {release}");
            }
            let events = order(&take(&sv));
            assert!(is_one_gesture(&coalesced(&events)), "{what}: {events}");
            assert_nothing_follows(&root, &mut now, &sv, &what);
        }
    }
}

/// It goes to the point that is nearest to the end of its way, not to where the fingers leave it.
#[test]
fn a_gliding_zoom_ends_on_a_snap_point() {
    for kind in [MANDATORY, MANDATORY_SINGLE] {
        for (step, max, end) in [(4.0, 10.0, 4.0), (-4.0, 10.0, 1.0), (4.0, 3.5, 2.0)] {
            let what = format!("type {kind}, {step} px, up to {max}");
            let (root, sv) = zoomed(0.1, max, 2.1);
            set_zoom_snap_points(&sv, kind, &[1.0, 2.0, 4.0]);
            watch(&sv);
            let mut fingers = fast_pinch(&root, &sv, step);
            fingers.up(2, 8.0);
            fingers.up(1, 30.0);
            let mut now = 0;
            let zooms = glide(&fingers, &mut now, &what);
            assert_eq!(zooms.last(), Some(&end), "{what}: {zooms:?}");
            let events = take(&sv);
            assert!(is_one_gesture(&coalesced(&order(&events))), "{what}: {}", order(&events));
            assert_names_its_end(&events, &sv, &what);
            assert_nothing_follows(&root, &mut now, &sv, &what);
        }
    }
}

/// Small content stands in the middle and then grows out of the view, and large content shrinks back into
/// it. The first ViewChanging names the end of that way too.
#[test]
fn a_gliding_zoom_that_leaves_the_middle_names_its_end() {
    for (size, zoom, step) in [(300.0, 1.0, 6.0), (300.0, 1.8, -4.0)] {
        let what = format!("{size} px, from {zoom}");
        let sv = zoom_scroll_viewer(&border(size, size), 400.0, 400.0, ZOOM_ENABLED, 0.5, 4.0, true);
        let root = load(&sv);
        ScrollViewer::change_view_with_animation(&sv, None, None, Some(zoom), true).expect("ChangeView");
        root.layout().expect("layout");
        watch(&sv);
        let mut fingers = fast_pinch(&root, &sv, step);
        fingers.up(2, 8.0);
        fingers.up(1, 8.0);
        let before = f64::from(ScrollViewer::zoom_factor(&sv)) * size;
        let mut now = 0;
        frames(&root, &mut now, 200);
        let after = f64::from(ScrollViewer::zoom_factor(&sv)) * size;
        assert!((before < 400.0) != (after < 400.0), "{what}: {before} px, then {after}");
        assert_names_its_end(&take(&sv), &sv, &what);
    }
}

/// What ends the glide before its end. The zoom stays where it was, or as it was asked for.
#[test]
fn every_stop_of_a_gliding_zoom_ends_it_once() {
    type Stop = fn(&support::TestRoot, &Strong<DependencyObject>);
    fn wheel(root: &support::TestRoot) {
        let wheel = InputEvent::new(InputKind::PointerWheel, 1_000_000)
            .with_pointer(9, PointerDeviceKind::Mouse, 100.0, 100.0)
            .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY)
            .with_wheel_delta(-120);
        send(root, wheel);
    }
    let stops: [(&str, Stop, Option<f32>); 9] = [
        ("a press", |root, _| {
            send(root, touch(InputKind::PointerDown, 100.0, 100.0, 1150.0));
            send(root, touch(InputKind::PointerUp, 100.0, 100.0, 1160.0));
        }, None),
        ("the wheel", |root, _| wheel(root), None),
        ("the wheel, at the end", |root, sv| {
            set(sv, uno_meta::tables::PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(0));
            set(sv, uno_meta::tables::PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(0));
            wheel(root);
        }, None),
        ("ChangeView", |_, sv| {
            ScrollViewer::change_view_with_animation(sv, Some(500.0), None, Some(1.5), true).expect("ChangeView");
        }, Some(1.5)),
        ("animated ChangeView", |_, sv| {
            ScrollViewer::change_view(sv, None, Some(500.0), None).expect("ChangeView");
        }, None),
        ("ChangeView to where it is", |_, sv| {
            let zoom = ScrollViewer::zoom_factor(sv);
            ScrollViewer::change_view_with_animation(sv, None, None, Some(zoom), true).expect("ChangeView");
        }, None),
        ("no content", |_, sv| ContentControl::set_content(sv, Value::Null).expect("content"), None),
        ("no template", |root, sv| {
            Control::set_template(sv, None).expect("template");
            root.layout().expect("layout");
        }, None),
        ("unloaded", |root, _| {
            root.set_content(&border(10.0, 10.0));
            root.layout().expect("layout");
            root.pump();
            assert!(!uno_element::composition_target::has_rendering_handlers(), "a frame callback stays");
        }, None),
    ];
    for (what, stop, expected) in stops {
        let (root, sv) = zoomed(0.1, 10.0, 2.0);
        watch(&sv);
        let mut fingers = fast_pinch(&root, &sv, 4.0);
        fingers.up(2, 8.0);
        fingers.up(1, 30.0);
        let release = ScrollViewer::zoom_factor(&sv);
        let mut now = 0;
        frames(&root, &mut now, 3);
        let zoom = ScrollViewer::zoom_factor(&sv);
        assert!(zoom > release, "{what}: it glides");
        stop(&root, &sv);
        frames(&root, &mut now, 60);
        assert_eq!(ScrollViewer::zoom_factor(&sv), expected.unwrap_or(zoom), "{what}");
        let events = order(&take(&sv));
        let (gesture, after) = events.split_once('C').expect(what);
        assert!(is_one_gesture(&coalesced(&format!("{gesture}C"))), "{what}: {events}");
        assert!(after.is_empty() || (what == "the wheel" && !after.contains(['S', 'C'])), "{what}: {events}");
        assert!(!uno_element::composition_target::has_rendering_handlers(), "{what}: a frame callback stays");
        assert_nothing_follows(&root, &mut now, &sv, what);
    }
}

thread_local! {
    static JUMPS: Cell<u32> = const { Cell::new(0) };
}

/// The app scrolls in the event of a gliding zoom: its view stays.
#[test]
fn a_change_view_in_a_handler_stops_a_gliding_zoom() {
    extern "C" fn jump(_: *mut c_void, sv: &DependencyObject, args: &mut RoutedEventArgs) {
        let args = *args.payload::<uno_element::scrolling::ScrollViewerViewChangingEventArgs>().expect("args");
        if args.is_inertial {
            JUMPS.set(JUMPS.get() + 1);
            if JUMPS.get() == 4 {
                ScrollViewer::change_view_with_animation(sv, Some(300.0), Some(200.0), Some(3.0), true).expect("ChangeView");
            }
        }
    }
    let (root, sv) = zoomed(0.1, 10.0, 2.0);
    UIElement::add_handler(&sv, uno_element::EventIndex(uno_meta::tables::EVENT_SCROLLVIEWER_VIEWCHANGING), jump, std::ptr::null_mut(), None, false);
    let mut fingers = fast_pinch(&root, &sv, 4.0);
    fingers.up(2, 8.0);
    fingers.up(1, 8.0);
    frames(&root, &mut 0, 60);
    assert_eq!(JUMPS.get(), 4, "nothing glides after it");
    let view = view_events::view(&sv);
    assert_eq!((view.horizontal_offset, view.vertical_offset, view.zoom_factor), (300.0, 200.0, 3.0));
    assert!(!ScrollViewer::is_in_manipulation(&sv));
}

/// Movements without time between them, and fingers that meet, give no jump.
#[test]
fn strange_movements_make_no_jump() {
    type Moves = fn(&mut Fingers<'_>);
    let cases: [(&str, Moves); 4] = [
        ("all at one time", |fingers| (1..=8).for_each(|_| fingers.to(fingers.distance + 20.0, 0.0))),
        ("two times", |fingers| (1..=8).for_each(|step| fingers.to(fingers.distance + 20.0, if step == 4 { 8.0 } else { 0.0 }))),
        ("they meet", |fingers| (1..=10).for_each(|step| fingers.to(200.0 - 20.0 * f64::from(step), 8.0))),
        ("nearly", |fingers| (1..=10).for_each(|step| fingers.to(200.5 - 20.0 * f64::from(step), 8.0))),
    ];
    for (what, moves) in cases {
        let (root, sv) = zoomed(0.1, 10.0, 2.0);
        let mut fingers = Fingers::down(&root, &sv, (180.0, 210.0), 200.0, 1000.0);
        moves(&mut fingers);
        let release = ScrollViewer::zoom_factor(&sv);
        fingers.up(2, 0.0);
        fingers.up(1, 0.0);
        frames(&root, &mut 0, 240);
        let view = view_events::view(&sv);
        assert!(view.horizontal_offset.is_finite() && view.vertical_offset.is_finite(), "{what}: {view:?}");
        assert_eq!(view.zoom_factor, release, "{what}");
        assert!(!ScrollViewer::is_in_manipulation(&sv), "{what}");
    }
}

/// The inner one takes the scale: the one around it does not glide.
#[test]
fn only_the_inner_scroll_viewer_zooms_on() {
    let inner = zoom_scroll_viewer(&border(2000.0, 2000.0), 300.0, 300.0, ZOOM_ENABLED, 0.1, 10.0, true);
    let panel = StackPanel::create();
    support::append_child(&panel, &inner);
    support::append_child(&panel, &border(1000.0, 1000.0));
    let outer = zoom_scroll_viewer(&panel, 400.0, 400.0, ZOOM_ENABLED, 0.1, 10.0, true);
    let root = load(&outer);
    let mut fingers = fast_pinch(&root, &inner, 4.0);
    fingers.up(2, 8.0);
    fingers.up(1, 8.0);
    let release = ScrollViewer::zoom_factor(&inner);
    frames(&root, &mut 0, 60);
    assert!(ScrollViewer::zoom_factor(&inner) > release * 1.05);
    assert_eq!(ScrollViewer::zoom_factor(&outer), 1.0);
}

/// The last finger may leave up to 100 ms after the last movement of both. When it moves on with a speed of
/// its own, the content coasts and the zoom stands.
#[test]
fn the_last_finger_decides_whether_the_zoom_glides() {
    type Lift = fn(&mut Fingers<'_>);
    let cases: [(&str, Lift, bool, bool); 4] = [
        ("after 95 ms", |fingers| {
            let zoom = ScrollViewer::zoom_factor(fingers.sv);
            frames(fingers.root, &mut 0, 5);
            assert_eq!(ScrollViewer::zoom_factor(fingers.sv), zoom, "not while one finger is there");
            fingers.up(1, 87.0);
        }, true, false),
        ("after 105 ms", |fingers| fingers.up(1, 97.0), false, false),
        ("with two short movements", |fingers| {
            for _ in 0..2 {
                fingers.centre.1 -= 2.0;
                fingers.ms += 8.0;
                fingers.send(InputKind::PointerMove, 1);
            }
            fingers.up(1, 8.0);
        }, true, false),
        ("with a flick", |fingers| {
            for _ in 0..8 {
                fingers.centre.1 -= 8.0;
                fingers.ms += 8.0;
                fingers.send(InputKind::PointerMove, 1);
            }
            fingers.up(1, 8.0);
        }, false, true),
    ];
    for (what, lift, zooms, pans) in cases {
        let (root, sv) = zoomed(0.1, 10.0, 2.0);
        set(&sv, uno_meta::tables::PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(true));
        watch(&sv);
        let mut fingers = fast_pinch(&root, &sv, 4.0);
        fingers.up(2, 8.0);
        lift(&mut fingers);
        let (release, held) = (view_events::view(&sv), fingers.held());
        frames(&root, &mut 0, 240);
        let end = view_events::view(&sv);
        assert_eq!(end.zoom_factor > release.zoom_factor * 1.05, zooms, "{what}: {release:?}, then {end:?}");
        assert_eq!(end.zoom_factor == release.zoom_factor, !zooms, "{what}: {release:?}, then {end:?}");
        assert_eq!((fingers.held().1 - held.1).abs() > 50.0, pans, "{what}: {release:?}, then {end:?}");
        let events = order(&take(&sv));
        assert!(is_one_gesture(&coalesced(&events)), "{what}: {events}");
    }
}
