//! Concrete repeater layouts (LAYT-04, SC3): `StackLayout`, `UniformGridLayout` and
//! `FlowLayout` over `FlowLayoutAlgorithm`, virtualising against the effective viewport through
//! `ViewportManagerWithPlatformFeatures`.

mod support;

use std::cell::RefCell;

use uno_base::Strong;
use uno_meta::tables::{
    PROP_CANVAS_TOP, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH, PROP_ITEMSREPEATER_VERTICALCACHELENGTH,
};
use uno_props::{DependencyObject, Value};
use uno_types::{RectF, SizeF};

use uno_element::repeater::{
    FlowLayout, ItemsRepeater, ItemsRepeaterElementPreparedEventArgs, StackLayout, UniformGridLayout,
};
use uno_element::{Border, Canvas, ItemCollection, UIElement, UIElementCollection};

// --- helpers ---------------------------------------------------------------------------------

fn root(width: f32, height: f32) -> support::TestRoot {
    support::TestRoot::new(SizeF { width, height }, 1.0)
}

/// A Border of the given size (`NaN` leaves a dimension unset).
fn sized_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    if !width.is_nan() {
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    }
    if !height.is_nan() {
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    }
    border
}

/// An `ItemCollection` of `count` Borders (data as elements) built by `make`.
fn items(count: usize, make: impl Fn(usize) -> Strong<DependencyObject>) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for index in 0..count {
        ItemCollection::append(&collection, Value::Object(make(index)));
    }
    collection
}

fn repeater(collection: &Strong<DependencyObject>, layout: Option<&Strong<DependencyObject>>) -> Strong<DependencyObject> {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(collection.clone())).expect("ItemsSource");
    ItemsRepeater::set_layout(&repeater, layout).expect("Layout");
    repeater
}

fn zero_cache(repeater: &DependencyObject) {
    support::set_f64(repeater, PROP_ITEMSREPEATER_HORIZONTALCACHELENGTH, 0.0);
    support::set_f64(repeater, PROP_ITEMSREPEATER_VERTICALCACHELENGTH, 0.0);
}

/// The data indices realised by the repeater's layout.
fn realized(repeater: &Strong<DependencyObject>, count: i32) -> Vec<i32> {
    (0..count)
        .filter(|&index| ItemsRepeater::try_get_element(repeater, index).is_some())
        .collect()
}

fn element(repeater: &Strong<DependencyObject>, index: i32) -> Strong<DependencyObject> {
    ItemsRepeater::try_get_element(repeater, index).unwrap_or_else(|| panic!("index {index} realised"))
}

fn slot(repeater: &Strong<DependencyObject>, index: i32) -> RectF {
    UIElement::layout_slot(&element(repeater, index)).expect("arranged")
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
    RectF { x, y, width, height }
}

thread_local! {
    static PREPARED: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_prepared(
    _ctx: *mut std::ffi::c_void,
    _sender: &DependencyObject,
    args: &mut uno_props::RoutedEventArgs,
) {
    let args = args
        .payload::<Strong<DependencyObject>>()
        .expect("prepared args payload")
        .clone();
    let index = ItemsRepeaterElementPreparedEventArgs::index(&args);
    PREPARED.with(|prepared| prepared.borrow_mut().push(index));
}

fn record_element_prepared(repeater: &Strong<DependencyObject>) {
    PREPARED.with(|prepared| prepared.borrow_mut().clear());
    UIElement::add_handler(
        repeater,
        uno_props::EventIndex(uno_meta::tables::EVENT_ITEMSREPEATER_ELEMENTPREPARED),
        record_prepared,
        std::ptr::null_mut(),
        None,
        false,
    );
}

fn prepared() -> Vec<i32> {
    PREPARED.with(|prepared| prepared.borrow().clone())
}

// --- Task 1: tracer -------------------------------------------------------------------------

#[test]
fn stack_layout_realises_only_the_visible_items_of_a_thousand() {
    let root = root(400.0, 300.0);
    let collection = items(1000, |_| sized_border(f64::NAN, 30.0));
    let layout = StackLayout::create();
    let repeater = repeater(&collection, Some(&layout));
    zero_cache(&repeater);
    record_element_prepared(&repeater);
    root.set_content(&repeater);
    root.layout().expect("layout");

    // 10 items fill the 300 px viewport; item 10 starts exactly at its edge and is realised
    // too (the flow algorithm stops after the first element at or past the window end).
    let realised = realized(&repeater, 1000);
    assert_eq!(realised, (0..=10).collect::<Vec<_>>());
    let children = ItemsRepeater::children(&repeater).expect("children");
    assert!(UIElementCollection::size(&children) <= 11, "no element beyond the window is kept");

    let mut prepared = prepared();
    prepared.sort_unstable();
    prepared.dedup();
    assert_eq!(prepared, realised, "ElementPrepared was raised for exactly the realised items");

    for index in 0..=10 {
        assert_eq!(slot(&repeater, index), rect(0.0, 30.0 * index as f32, 400.0, 30.0));
    }
}

/// A repeater in a Canvas is measured with infinite space; the Canvas offset moves the window.
fn canvas_with(repeater: &Strong<DependencyObject>, top: f64) -> Strong<DependencyObject> {
    let canvas = Canvas::create();
    support::append_child(&canvas, repeater);
    support::set_f64(repeater, PROP_CANVAS_TOP, top);
    canvas
}

#[test]
fn stack_layout_realises_a_disconnected_window_from_the_estimated_anchor() {
    let root = root(400.0, 300.0);
    let collection = items(1000, |_| sized_border(100.0, 30.0));
    let layout = StackLayout::create();
    let repeater = repeater(&collection, Some(&layout));
    // A finite width keeps the minor axis finite (an infinite minor size is a single line in
    // the scrolling direction, `m_scrollOrientationSameAsFlow`).
    support::set_f64(&repeater, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    root.set_content(&canvas_with(&repeater, -3000.0));
    root.layout().expect("layout");

    // The effective viewport is y = 3000..3300 in repeater space. The anchor is estimated at
    // 3000 / 30 = item 100; generating backward realises item 99, whose end touches the window.
    assert_eq!(realized(&repeater, 1000), (99..=110).collect::<Vec<_>>());
    for index in 99..=110 {
        assert_eq!(slot(&repeater, index), rect(0.0, 30.0 * index as f32, 400.0, 30.0));
    }
    // The extent is estimated from the average item size (30 px x 1000 items).
    assert_eq!(UIElement::desired_size(&repeater), SizeF { width: 400.0, height: 30000.0 });

    // Moving the window to 3150..3450 recycles what left it (keeping one element outside, as
    // ElementManager::DiscardElementsOutsideWindow tolerates) and realises what entered it.
    support::set_f64(&repeater, PROP_CANVAS_TOP, -3150.0);
    root.layout().expect("relayout");
    assert_eq!(realized(&repeater, 1000), (103..=115).collect::<Vec<_>>());
}

#[test]
fn zero_size_items_realise_every_item_and_terminate() {
    let root = root(400.0, 300.0);
    let collection = items(50, |_| sized_border(f64::NAN, 0.0));
    let layout = StackLayout::create();
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout terminates");
    // Every zero-height item starts inside the window, so generation runs to the item count.
    assert_eq!(realized(&repeater, 50), (0..50).collect::<Vec<_>>());
}

#[test]
fn stack_layout_spacing_and_horizontal_orientation() {
    let root = root(300.0, 200.0);
    let collection = items(100, |_| sized_border(40.0, f64::NAN));
    let layout = StackLayout::create();
    StackLayout::set_orientation(&layout, 1).expect("Orientation");
    StackLayout::set_spacing(&layout, 10.0).expect("Spacing");
    assert_eq!(uno_element::repeater::Layout::index_based_layout_orientation(&layout), 2, "LeftToRight");
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    // 40 px items every 50 px: 0, 50, ... 250 start inside 300 px, 300 is the edge item.
    assert_eq!(realized(&repeater, 100), (0..=6).collect::<Vec<_>>());
    for index in 0..=6 {
        assert_eq!(slot(&repeater, index), rect(50.0 * index as f32, 0.0, 40.0, 200.0));
    }
}

#[test]
fn stack_layout_with_virtualization_disabled_realises_every_item() {
    let root = root(400.0, 300.0);
    let collection = items(40, |_| sized_border(f64::NAN, 30.0));
    let layout = StackLayout::create();
    StackLayout::set_is_virtualization_enabled(&layout, false).expect("IsVirtualizationEnabled");
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");
    assert_eq!(realized(&repeater, 40), (0..40).collect::<Vec<_>>());
    assert_eq!(slot(&repeater, 39), rect(0.0, 1170.0, 400.0, 30.0));
}

#[test]
fn null_layout_is_the_shared_default_stack_layout() {
    let root = root(400.0, 300.0);
    let collection = items(100, |_| sized_border(f64::NAN, 50.0));
    let repeater = repeater(&collection, None);
    assert!(ItemsRepeater::layout(&repeater).is_none(), "Layout stays null");
    root.set_content(&repeater);
    root.layout().expect("layout");
    assert_eq!(realized(&repeater, 100), (0..=6).collect::<Vec<_>>());
    assert_eq!(slot(&repeater, 3), rect(0.0, 150.0, 400.0, 50.0));
}

#[test]
fn one_stack_layout_serves_two_repeaters_with_separate_state() {
    let root = root(400.0, 300.0);
    let layout = StackLayout::create();
    let first = repeater(&items(100, |_| sized_border(f64::NAN, 30.0)), Some(&layout));
    let second = repeater(&items(100, |_| sized_border(f64::NAN, 100.0)), Some(&layout));
    let panel = uno_element::StackPanel::create();
    support::set_f64(&first, PROP_FRAMEWORKELEMENT_HEIGHT, 150.0);
    support::set_f64(&second, PROP_FRAMEWORKELEMENT_HEIGHT, 150.0);
    support::append_child(&panel, &first);
    support::append_child(&panel, &second);
    root.set_content(&panel);
    root.layout().expect("layout");

    // An effective viewport is not clipped to the element itself: the first repeater sees the
    // whole 300 px window, the second (at y = 150) sees y = -150..150.
    assert_eq!(realized(&first, 100), (0..=10).collect::<Vec<_>>());
    assert_eq!(realized(&second, 100), (0..=2).collect::<Vec<_>>());
    assert_eq!(slot(&second, 1), rect(0.0, 100.0, 400.0, 100.0));
    assert_eq!(slot(&first, 4), rect(0.0, 120.0, 400.0, 30.0));
}

// --- Task 2: UniformGridLayout and FlowLayout ------------------------------------------------

#[test]
fn uniform_grid_layout_realises_only_the_visible_rows_of_a_thousand() {
    let root = root(400.0, 300.0);
    let collection = items(1000, |_| sized_border(100.0, 50.0));
    let layout = UniformGridLayout::create();
    assert_eq!(uno_element::repeater::Layout::index_based_layout_orientation(&layout), 2, "LeftToRight");
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    // Four 100 px columns; six 50 px rows fill 300 px, and item 24 (row 6, y = 300) is the
    // item past the window edge the generator realises before it stops.
    assert_eq!(realized(&repeater, 1000), (0..=24).collect::<Vec<_>>());
    assert_eq!(slot(&repeater, 0), rect(0.0, 0.0, 100.0, 50.0));
    assert_eq!(slot(&repeater, 5), rect(100.0, 50.0, 100.0, 50.0));
    assert_eq!(slot(&repeater, 23), rect(300.0, 250.0, 100.0, 50.0));
}

#[test]
fn uniform_grid_layout_vertical_orientation_scrolls_horizontally() {
    let root = root(400.0, 300.0);
    let collection = items(1000, |_| sized_border(100.0, 50.0));
    let layout = UniformGridLayout::create();
    UniformGridLayout::set_orientation(&layout, 0).expect("Orientation");
    UniformGridLayout::set_min_row_spacing(&layout, 10.0).expect("MinRowSpacing");
    UniformGridLayout::set_min_column_spacing(&layout, 20.0).expect("MinColumnSpacing");
    assert_eq!(uno_element::repeater::Layout::index_based_layout_orientation(&layout), 1, "TopToBottom");
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    // Items flow top to bottom: (300 + 10) / 60 = 5 per column; columns every 120 px.
    assert_eq!(slot(&repeater, 1), rect(0.0, 60.0, 100.0, 50.0));
    assert_eq!(slot(&repeater, 5), rect(120.0, 0.0, 100.0, 50.0));
    // Columns at x = 0, 120, 240, 360 start inside 400 px; item 20 (column 5, x = 480) is the
    // one element past the window the generator realises before it stops.
    let realised = realized(&repeater, 1000);
    assert_eq!(realised, (0..=20).collect::<Vec<_>>());
}

#[test]
fn uniform_grid_layout_maximum_rows_or_columns_caps_the_line() {
    let root = root(400.0, 300.0);
    let collection = items(10, |_| sized_border(50.0, 50.0));
    let layout = UniformGridLayout::create();
    UniformGridLayout::set_maximum_rows_or_columns(&layout, 3).expect("MaximumRowsOrColumns");
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");
    assert_eq!(slot(&repeater, 2), rect(100.0, 0.0, 50.0, 50.0));
    assert_eq!(slot(&repeater, 3), rect(0.0, 50.0, 50.0, 50.0));
    assert_eq!(slot(&repeater, 9), rect(0.0, 150.0, 50.0, 50.0));
}

#[test]
fn flow_layout_realises_only_the_visible_lines_of_a_thousand() {
    let root = root(300.0, 200.0);
    let collection = items(1000, |_| sized_border(60.0, 40.0));
    let layout = FlowLayout::create();
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    // Five 60 px items fill each 300 px line (remaining space 0 still fits); five 40 px lines
    // fill 200 px, and item 25 (line 6, y = 200) is the edge item.
    assert_eq!(realized(&repeater, 1000), (0..=25).collect::<Vec<_>>());
    assert_eq!(slot(&repeater, 4), rect(240.0, 0.0, 60.0, 40.0));
    assert_eq!(slot(&repeater, 7), rect(120.0, 40.0, 60.0, 40.0));
}

#[test]
fn flow_layout_lines_take_the_tallest_item_and_wrap_on_overflow() {
    let root = root(300.0, 400.0);
    // 100 px wide items: three fit per line. Heights vary inside each line.
    let heights = [30.0, 50.0, 40.0, 20.0, 20.0, 60.0, 10.0];
    let collection = items(heights.len(), |index| sized_border(100.0, heights[index]));
    let layout = FlowLayout::create();
    FlowLayout::set_min_row_spacing(&layout, 5.0).expect("MinRowSpacing");
    let repeater = repeater(&collection, Some(&layout));
    root.set_content(&repeater);
    root.layout().expect("layout");

    // Line 1 is 50 tall, so line 2 starts at 55; line 2 is 60 tall, so line 3 starts at 120.
    // Arrange gives every item of a line the line's height.
    assert_eq!(slot(&repeater, 0), rect(0.0, 0.0, 100.0, 50.0));
    assert_eq!(slot(&repeater, 2), rect(200.0, 0.0, 100.0, 50.0));
    assert_eq!(slot(&repeater, 3), rect(0.0, 55.0, 100.0, 60.0));
    assert_eq!(slot(&repeater, 5), rect(200.0, 55.0, 100.0, 60.0));
    assert_eq!(slot(&repeater, 6), rect(0.0, 120.0, 100.0, 10.0));
}
