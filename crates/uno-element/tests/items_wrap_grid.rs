//! `ItemsWrapGrid` on WinUI's `ModernCollectionBasePanel` core with the wrapping layout
//! strategy (LAYT-03). No upstream test file exists and Uno has no Skia implementation
//! (07-RESEARCH Pitfall 1): these tests are written from WinUI's `ItemsWrapGrid_Partial.cpp`,
//! `WrappingLayoutStrategy_Partial.cpp` and `WrappingLayoutStrategyImpl.cpp` at 14364e6c.

mod support;

use std::rc::Rc;

use uno_base::Strong;
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    Border, ContentControl, ContentPresenter, Control, ControlTemplate, DataTemplate, Grid, ItemCollection,
    ItemsControl, ItemsPanelTemplate, ItemsWrapGrid, ModernCollectionBasePanel,
    ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory, TextBlock, UIElement,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_ITEMSWRAPGRID_ARESTICKYGROUPHEADERSENABLED, PROP_ITEMSWRAPGRID_CACHELENGTH,
    PROP_ITEMSWRAPGRID_GROUPHEADERPLACEMENT, PROP_ITEMSWRAPGRID_GROUPPADDING,
    PROP_ITEMSWRAPGRID_ITEMHEIGHT, PROP_ITEMSWRAPGRID_ITEMWIDTH,
    PROP_ITEMSWRAPGRID_MAXIMUMROWSORCOLUMNS, PROP_ITEMSWRAPGRID_ORIENTATION,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
    PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_VERTICALSCROLLMODE,
    TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::{RectF, SizeF, Thickness};
use uno_element::virtualization::layout_strategy_base::Orientation;

const CELL: f64 = 100.0;

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("property");
}

fn set_f64(element: &DependencyObject, property: u32, value: f64) {
    set(element, property, Value::F64(value));
}

fn align_top_left(element: &DependencyObject) {
    set(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
}

fn text(value: &str) -> Value {
    Value::Str(Rc::from(value))
}

/// The ScrollViewer template: `Root` Border > Grid > `ScrollContentPresenter`.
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

fn scroll_viewer(width: f64, height: f64, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let sv = ScrollViewer::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_SCROLLVIEWER),
        TemplateFactory::new(scroll_viewer_template),
    );
    Control::set_template(&sv, Some(&template)).expect("template");
    ContentControl::set_content(&sv, Value::Object(content.clone())).expect("content");
    set_f64(&sv, PROP_FRAMEWORKELEMENT_WIDTH, width);
    set_f64(&sv, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    align_top_left(&sv);
    sv
}

/// `<DataTemplate><TextBlock Width="100" Height="100"/></DataTemplate>`.
fn cell_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, CELL);
    set_f64(&block, PROP_FRAMEWORKELEMENT_HEIGHT, CELL);
    block
}

/// `new ItemsPanelTemplate(null, (_, _) => panel)`: the recipe returns the prepared panel.
fn the_prepared(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    cx.ctx()
        .and_then(|ctx| ctx.downcast_ref::<Strong<DependencyObject>>())
        .cloned()
        .expect("the prepared panel")
}

/// An `ItemsControl` with `item_count` items, `template` as its item template and `panel` as
/// its `ItemsPanel`.
fn items_control(
    item_count: usize,
    panel: &Strong<DependencyObject>,
    template: fn(&mut TemplateContext) -> Strong<DependencyObject>,
) -> Strong<DependencyObject> {
    let control = ItemsControl::create();
    let items = ItemsControl::items(&control);
    for index in 0..item_count {
        ItemCollection::append(&items, text(&format!("item {index}")));
    }
    ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(template))))
        .expect("ItemTemplate");
    ItemsControl::set_items_panel(
        &control,
        Some(&ItemsPanelTemplate::create(TemplateFactory::with_context(
            the_prepared,
            Rc::new(panel.clone()),
        ))),
    )
    .expect("ItemsPanel");
    control
}

fn window() -> support::TestRoot {
    support::TestRoot::new(
        SizeF {
            width: 800.0,
            height: 800.0,
        },
        1.0,
    )
}

/// Loads `content` and lets layout and the effective-viewport pass settle.
fn load(content: &Strong<DependencyObject>) -> support::TestRoot {
    let root = window();
    root.set_content(content);
    settle(&root);
    root
}

fn settle(root: &support::TestRoot) {
    for _ in 0..8 {
        root.layout().expect("layout");
        root.pump();
    }
    root.layout().expect("layout");
}

fn children_count(panel: &DependencyObject) -> u32 {
    uno_element::UIElementCollection::size(&uno_element::Panel::children(panel).expect("children"))
}

fn realized_indices(control: &DependencyObject, panel: &DependencyObject) -> Vec<i32> {
    let first = ModernCollectionBasePanel::first_realized_index(panel);
    let count = ModernCollectionBasePanel::realized_container_count(panel);
    (first..first + count)
        .filter(|index| ItemsControl::container_from_index(control, *index as u32).is_some())
        .collect()
}

fn slot_of(control: &DependencyObject, index: u32) -> (f32, f32) {
    let container = ItemsControl::container_from_index(control, index).expect("realized container");
    let slot = UIElement::layout_slot(&container).expect("arranged");
    (slot.x, slot.y)
}

/// Tracer (07-28 Task 1): 1,000 100x100 items in an `ItemsWrapGrid` 400 px wide with
/// `Orientation` `Horizontal` (rows laid left-to-right, vertical scrolling) inside a 300 px
/// ScrollViewer with `CacheLength` 0 realize only the three visible rows: 4 columns x 3 rows =
/// 12 containers on the 100 px grid. The panel's extent is 400 x 25,000
/// (`WrappingLayoutStrategyImpl::EstimateNonGroupedExtent`).
#[test]
fn tracer_items_wrap_grid_realises_only_the_visible_rows() {
    let panel = ItemsWrapGrid::create();
    set(&panel, PROP_ITEMSWRAPGRID_ORIENTATION, Value::Enum(1)); // Horizontal: stacking rows
    set_f64(&panel, PROP_ITEMSWRAPGRID_CACHELENGTH, 0.0);
    let control = items_control(1000, &panel, cell_template);
    let sv = scroll_viewer(400.0, 300.0, &control);
    let _root = load(&sv);

    assert!(
        ItemsControl::items_panel_root(&control).is_some_and(|root| root.ptr_eq(&panel)),
        "the ItemsWrapGrid is the items host"
    );
    let realized = ModernCollectionBasePanel::realized_container_count(&panel);
    assert_eq!(realized, 12, "three visible rows x four columns");
    assert_eq!(realized_indices(&control, &panel), (0..12).collect::<Vec<_>>());
    assert!(ItemsControl::container_from_index(&control, 12).is_none(), "row 4 is not realized");

    for index in 0..12u32 {
        let column = index % 4;
        let row = index / 4;
        assert_eq!(
            slot_of(&control, index),
            ((column * 100) as f32, (row * 100) as f32),
            "item {index} sits on the 100 px grid"
        );
        let container = ItemsControl::container_from_index(&control, index).expect("realized");
        assert_eq!(ContentPresenter::content(&container), text(&format!("item {index}")));
    }
    assert_eq!(ItemsWrapGrid::first_visible_index(&panel), 0);
    assert_eq!(ItemsWrapGrid::last_visible_index(&panel), 11);
    assert_eq!(UIElement::desired_size(&panel).width, 400.0, "four columns wide");
    assert_eq!(UIElement::desired_size(&panel).height, 25_000.0, "250 rows of 100 px");
    assert_eq!(ScrollViewer::scrollable_height(&sv), 25_000.0 - 300.0);
}

// --- Scrolling, recycling, orientation, MaximumRowsOrColumns and collection changes ----------

/// An `ItemsWrapGrid` of `item_count` items with `orientation` (`0` = Vertical: stacking
/// columns, horizontal scrolling; `1` = Horizontal: stacking rows, vertical scrolling) and
/// `CacheLength` `cache_length`, inside a 400x300 ScrollViewer.
fn wrap_grid(
    item_count: usize,
    orientation: i64,
    cache_length: f64,
) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>, Strong<DependencyObject>) {
    let panel = ItemsWrapGrid::create();
    set(&panel, PROP_ITEMSWRAPGRID_ORIENTATION, Value::Enum(orientation));
    set_f64(&panel, PROP_ITEMSWRAPGRID_CACHELENGTH, cache_length);
    let control = items_control(item_count, &panel, cell_template);
    let sv = scroll_viewer(400.0, 300.0, &control);
    let root = load(&sv);
    (root, sv, control, panel)
}

/// Lets the `BuildTree` passes grow the cache to `CacheLength`'s potential.
fn settle_cache(root: &support::TestRoot, panel: &DependencyObject) {
    let mut last = -1;
    for _ in 0..64 {
        settle(root);
        let realized = ModernCollectionBasePanel::realized_container_count(panel);
        if realized == last {
            return;
        }
        last = realized;
    }
}

/// Every realized container shows the item at its index and sits on the 4-column, 100 px grid.
fn assert_realized_consistent(control: &DependencyObject, panel: &DependencyObject, context: &str) {
    let items = ItemsControl::items(control);
    for index in realized_indices(control, panel) {
        let container = ItemsControl::container_from_index(control, index as u32).expect("realized");
        assert_eq!(
            ContentPresenter::content(&container),
            ItemCollection::get_at(&items, index as u32).expect("item"),
            "{context}: container {index} shows item {index}"
        );
        assert_eq!(ItemsControl::index_from_container(control, &container), index, "{context}");
        assert_eq!(
            slot_of(control, index as u32),
            (((index % 4) * 100) as f32, ((index / 4) * 100) as f32),
            "{context}: container {index} sits on the 100 px grid"
        );
    }
}

/// Scrolling 3,000 px in 300 px steps (three rows, twelve items each) moves the realization
/// window down the grid: each step realizes exactly the three visible rows (12 containers),
/// containers leaving the window are reused through the recycle queue, and the live count
/// stays bounded (T-07-33).
#[test]
fn scrolling_moves_the_realisation_window_and_recycles_containers() {
    let (root, sv, control, panel) = wrap_grid(1000, 1, 0.0);
    let mut distinct = std::collections::HashSet::new();
    for step in 1..=10 {
        let offset = f64::from(step) * 300.0;
        ScrollViewer::change_view_with_animation(&sv, None, Some(offset), None, true).expect("ChangeView");
        settle(&root);
        assert_eq!(ScrollViewer::vertical_offset(&sv), offset, "step {step}");

        let first = step * 12;
        let realized = realized_indices(&control, &panel);
        // The three visible rows, plus the previous row whose edge touches the realization
        // window (`RectUtil::AreDisjoint` keeps a touching container until the window moves on).
        assert_range(&realized, first - 4, first + 11, &format!("step {step}"));
        assert_eq!(ItemsWrapGrid::first_visible_index(&panel), first, "step {step}");
        assert_eq!(ItemsWrapGrid::last_visible_index(&panel), first + 11, "step {step}");
        assert_eq!(slot_of(&control, first as u32), (0.0, offset as f32), "step {step}");
        assert_eq!(slot_of(&control, (first + 11) as u32), (300.0, (offset + 200.0) as f32), "step {step}");
        for index in &realized {
            let container = ItemsControl::container_from_index(&control, *index as u32).expect("realized");
            assert_eq!(ContentPresenter::content(&container), text(&format!("item {index}")), "step {step}");
            assert_eq!(
                slot_of(&control, *index as u32),
                (((index % 4) * 100) as f32, ((index / 4) * 100) as f32),
                "step {step}: container {index}"
            );
            distinct.insert(std::ptr::from_ref::<DependencyObject>(&container).addr());
        }
        assert!(realized.len() <= 16, "step {step}: {} containers for a 12-container window", realized.len());
        assert!(children_count(&panel) <= 17, "step {step}: the window plus the pinned special item");
    }
    assert!(
        distinct.len() <= 17,
        "{} distinct containers for a 16-container window: containers are reused",
        distinct.len()
    );
}

/// Asserts `indices` is a contiguous range from `low` (or `low + 1`: the touching row may have
/// been recycled before the window settled) through `high`.
fn assert_range(indices: &[i32], low: i32, high: i32, context: &str) {
    assert!(!indices.is_empty(), "{context}: nothing realized");
    assert_eq!(*indices.last().expect("last"), high, "{context}: realized {indices:?}");
    let start = indices[0];
    assert!(start >= low && start <= low + 1, "{context}: realized starts at {start} (expected {low} or {})", low + 1);
    for pair in indices.windows(2) {
        assert_eq!(pair[1], pair[0] + 1, "{context}: realized {indices:?} is contiguous");
    }
}

/// The default `CacheLength` 4 grows the realization window to the viewport plus 600 px per
/// side (15 rows, 60 containers at rest); scrolling to the end recycles containers with a flat
/// live count and never leaks one.
#[test]
fn default_cache_length_recycles_containers_with_a_flat_live_count() {
    let (root, sv, control, panel) = wrap_grid(1000, 1, 4.0);
    settle_cache(&root, &panel);
    let realized_at_rest = ModernCollectionBasePanel::realized_container_count(&panel);
    assert_eq!(realized_at_rest, 60, "1,500 px / 100 px rows x 4 columns");
    let live_after_first_layout = uno_base::live_objects();
    let children_after_first_layout = children_count(&panel);

    let scrollable = ScrollViewer::scrollable_height(&sv);
    let mut distinct = std::collections::HashSet::new();
    let mut max_realized = 0;
    for step in 1..=50 {
        let offset = scrollable * f64::from(step) / 50.0;
        ScrollViewer::change_view_with_animation(&sv, None, Some(offset), None, true).expect("ChangeView");
        settle_cache(&root, &panel);
        assert_eq!(ScrollViewer::vertical_offset(&sv), offset, "step {step}");
        let first = ModernCollectionBasePanel::first_realized_index(&panel);
        let count = ModernCollectionBasePanel::realized_container_count(&panel);
        max_realized = max_realized.max(count);
        for index in first..first + count {
            let container = ItemsControl::container_from_index(&control, index as u32).expect("realized");
            assert_eq!(ContentPresenter::content(&container), text(&format!("item {index}")), "step {step}");
            assert_eq!(
                slot_of(&control, index as u32),
                (((index % 4) * 100) as f32, ((index / 4) * 100) as f32),
                "step {step}: container {index}"
            );
            distinct.insert(std::ptr::from_ref::<DependencyObject>(&container).addr());
        }
        let special_outside = usize::from(first > 0);
        assert_eq!(
            children_count(&panel) as usize,
            count as usize + ModernCollectionBasePanel::recycle_queue_length(&panel) + special_outside,
            "step {step}"
        );
    }
    assert_eq!(ItemsWrapGrid::last_visible_index(&panel), 999, "scrolled to the end");
    assert!((60..=64).contains(&max_realized), "a 1,500 px window holds at most 16 rows (got {max_realized})");
    assert!(
        distinct.len() <= max_realized as usize + 1,
        "{} distinct containers for a window of {max_realized}: containers are reused",
        distinct.len()
    );
    assert!(
        children_count(&panel) <= max_realized as u32 + 1,
        "the panel holds at most the largest window plus the special item"
    );
    let grown = children_count(&panel) - children_after_first_layout;
    let live_growth = uno_base::live_objects() - live_after_first_layout;
    assert!(live_growth <= grown as usize * 4, "{live_growth} objects stayed alive for {grown} containers");
}

/// `Orientation="Vertical"` (the default): items stack top-to-bottom into columns of three
/// (300 px / 100 px) and wrap into columns, scrolling horizontally.
#[test]
fn vertical_orientation_wraps_columns_and_scrolls_horizontally() {
    let panel = ItemsWrapGrid::create();
    set_f64(&panel, PROP_ITEMSWRAPGRID_CACHELENGTH, 0.0);
    let control = items_control(1000, &panel, cell_template);
    let sv = scroll_viewer(400.0, 300.0, &control);
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1)); // Auto
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1)); // Enabled
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(0)); // Disabled
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(0)); // Disabled
    let root = load(&sv);

    assert_eq!(ItemsWrapGrid::logical_orientation(&panel), Orientation::Vertical);
    assert_eq!(ItemsWrapGrid::physical_orientation(&panel), Orientation::Horizontal);
    assert_eq!(realized_indices(&control, &panel), (0..12).collect::<Vec<_>>());
    assert_eq!(slot_of(&control, 3), (100.0, 0.0), "item 3 starts column 1");
    assert_eq!(slot_of(&control, 11), (300.0, 200.0), "item 11 is column 3, row 2");
    assert_eq!(UIElement::desired_size(&panel).width, 33_400.0, "334 columns of 3 items");
    assert_eq!(UIElement::desired_size(&panel).height, 300.0);
    assert_eq!(ScrollViewer::scrollable_width(&sv), 33_400.0 - 400.0);

    for step in 1..=3 {
        let offset = f64::from(step) * 200.0;
        ScrollViewer::change_view_with_animation(&sv, Some(offset), None, None, true).expect("ChangeView");
        settle(&root);
        assert_eq!(ScrollViewer::horizontal_offset(&sv), offset, "step {step}");
        let first = step * 6;
        // The four visible columns, plus the previous column whose edge touches the window.
        assert_range(&realized_indices(&control, &panel), first - 3, first + 11, &format!("step {step}"));
        assert_eq!(ItemsWrapGrid::first_visible_index(&panel), first, "step {step}");
        assert_eq!(ItemsWrapGrid::last_visible_index(&panel), first + 11, "step {step}");
        assert_eq!(slot_of(&control, first as u32), (offset as f32, 0.0), "step {step}");
        for index in first..first + 12 {
            assert_eq!(
                slot_of(&control, index as u32),
                (((index / 3) * 100) as f32, ((index % 3) * 100) as f32),
                "step {step}: container {index}"
            );
        }
    }
}

/// `MaximumRowsOrColumns` caps the stacking lines: with rows (horizontal orientation) a 400 px
/// panel normally fits four columns; a cap of 2 makes rows of two, a cap of 3 rows of three,
/// and 0 is unset (`m_maxRowsOrColumns > 0`).
#[test]
fn maximum_rows_or_columns_limits_the_stacking_lines() {
    let (root, _sv, control, panel) = wrap_grid(1000, 1, 0.0);
    assert_eq!(ModernCollectionBasePanel::realized_container_count(&panel), 12, "four columns");

    set(&panel, PROP_ITEMSWRAPGRID_MAXIMUMROWSORCOLUMNS, Value::I32(2));
    settle(&root);
    // Containers beyond the new window are recycled on the next generation (WinUI's
    // `EnsureRecycleContainerCandidate`); the visible set and the layout follow at once.
    assert_eq!(ItemsWrapGrid::first_visible_index(&panel), 0);
    assert_eq!(ItemsWrapGrid::last_visible_index(&panel), 5, "two columns x three visible rows");
    for index in 0..6u32 {
        assert_eq_visible(&control, &panel, index, ((index % 2) * 100, (index / 2) * 100), "cap 2");
    }
    assert_eq!(UIElement::desired_size(&panel).width, 200.0, "two columns wide");
    assert_eq!(UIElement::desired_size(&panel).height, 50_000.0, "500 rows of 100 px");

    set(&panel, PROP_ITEMSWRAPGRID_MAXIMUMROWSORCOLUMNS, Value::I32(3));
    settle(&root);
    assert_eq!(ItemsWrapGrid::last_visible_index(&panel), 8, "three columns x three visible rows");
    for index in 0..9u32 {
        assert_eq_visible(&control, &panel, index, ((index % 3) * 100, (index / 3) * 100), "cap 3");
    }
    assert_eq!(UIElement::desired_size(&panel).width, 300.0);

    set(&panel, PROP_ITEMSWRAPGRID_MAXIMUMROWSORCOLUMNS, Value::I32(0));
    settle(&root);
    assert_eq!(ItemsWrapGrid::last_visible_index(&panel), 11, "0 is unset: four columns again");
    assert_eq!(UIElement::desired_size(&panel).width, 400.0);
}

/// Asserts the realized container for `index` sits at `(x, y)` on the grid.
fn assert_eq_visible(
    control: &DependencyObject,
    panel: &DependencyObject,
    index: u32,
    (x, y): (u32, u32),
    context: &str,
) {
    assert!(
        ItemsControl::container_from_index(control, index).is_some(),
        "{context}: container {index} is realized"
    );
    assert_eq!(slot_of(control, index), (x as f32, y as f32), "{context}: container {index}");
    let _ = panel;
}

/// `<DataTemplate><TextBlock Width="120" Height="80"/></DataTemplate>`.
fn rectangle_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 120.0);
    set_f64(&block, PROP_FRAMEWORKELEMENT_HEIGHT, 80.0);
    block
}

/// `<DataTemplate><TextBlock/></DataTemplate>`: a 0x0 desired size.
fn empty_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    TextBlock::create()
}

/// With `ItemWidth`/`ItemHeight` NaN (their default) the first container's desired size seeds
/// the cell: 120x80 items in a 400 px panel make three columns and four rows (the fourth row
/// partly visible, y = 240..320). Explicit `ItemWidth`/`ItemHeight` override the template.
#[test]
fn first_item_size_seeds_the_cell_when_item_size_is_nan() {
    let panel = ItemsWrapGrid::create();
    set(&panel, PROP_ITEMSWRAPGRID_ORIENTATION, Value::Enum(1));
    set_f64(&panel, PROP_ITEMSWRAPGRID_CACHELENGTH, 0.0);
    let control = items_control(1000, &panel, rectangle_template);
    let sv = scroll_viewer(400.0, 300.0, &control);
    let root = load(&sv);

    assert_eq!(realized_indices(&control, &panel), (0..12).collect::<Vec<_>>(), "four rows x three columns");
    assert_eq!(slot_of(&control, 1), (120.0, 0.0));
    assert_eq!(slot_of(&control, 3), (0.0, 80.0), "item 3 wraps to row 1");
    assert_eq!(slot_of(&control, 9), (0.0, 240.0), "row 3 starts at y = 240");
    assert_eq!(slot_of(&control, 11), (240.0, 240.0));
    assert_eq!(ItemsWrapGrid::last_visible_index(&panel), 11, "the partial fourth row is visible");
    assert_eq!(UIElement::desired_size(&panel).width, 360.0, "three columns of 120 px");
    assert_eq!(UIElement::desired_size(&panel).height, 334.0 * 80.0, "334 rows of 80 px");

    set_f64(&panel, PROP_ITEMSWRAPGRID_ITEMWIDTH, 100.0);
    set_f64(&panel, PROP_ITEMSWRAPGRID_ITEMHEIGHT, 100.0);
    settle(&root);
    assert_eq!(realized_indices(&control, &panel), (0..12).collect::<Vec<_>>(), "4 columns x 3 rows of 100");
    assert_eq!(slot_of(&control, 4), (0.0, 100.0));
    assert_eq!(slot_of(&control, 11), (300.0, 200.0));
    assert_eq!(UIElement::desired_size(&panel).width, 400.0);
    assert_eq!(UIElement::desired_size(&panel).height, 25_000.0);

    // Only the width set: the height still comes from the first container.
    set_f64(&panel, PROP_ITEMSWRAPGRID_ITEMHEIGHT, f64::NAN);
    settle(&root);
    assert_eq!(realized_indices(&control, &panel), (0..16).collect::<Vec<_>>(), "4 columns x 4 rows of 80");
    assert_eq!(slot_of(&control, 4), (0.0, 80.0));
    assert_eq!(UIElement::desired_size(&panel).width, 400.0);
    assert_eq!(UIElement::desired_size(&panel).height, 250.0 * 80.0);
    let _ = sv;
}

/// T-07-34: zero, negative, NaN and infinite `ItemWidth`/`ItemHeight` fall back to the first
/// container's measured size (WinUI's fallback sizing), and a 0x0 item is clamped to a 1x1 cell
/// so the stacking-line count never divides by zero or runs away.
#[test]
fn zero_and_non_finite_item_sizes_fall_back_to_the_first_item_size() {
    let panel = ItemsWrapGrid::create();
    set(&panel, PROP_ITEMSWRAPGRID_ORIENTATION, Value::Enum(1));
    set_f64(&panel, PROP_ITEMSWRAPGRID_CACHELENGTH, 0.0);
    let control = items_control(100, &panel, cell_template);
    let sv = scroll_viewer(400.0, 300.0, &control);
    let root = load(&sv);
    for width in [0.0, -50.0, f64::NAN, f64::INFINITY] {
        set_f64(&panel, PROP_ITEMSWRAPGRID_ITEMWIDTH, width);
        settle(&root);
        assert_eq!(realized_indices(&control, &panel), (0..12).collect::<Vec<_>>(), "ItemWidth {width}");
        assert_eq!(slot_of(&control, 4), (0.0, 100.0), "ItemWidth {width}: falls back to 100x100");
        assert_eq!(UIElement::desired_size(&panel).width, 400.0, "ItemWidth {width}");
        assert_eq!(UIElement::desired_size(&panel).height, 2500.0, "ItemWidth {width}");
    }
    for height in [0.0, -50.0, f64::NAN, f64::INFINITY] {
        set_f64(&panel, PROP_ITEMSWRAPGRID_ITEMWIDTH, f64::NAN);
        set_f64(&panel, PROP_ITEMSWRAPGRID_ITEMHEIGHT, height);
        settle(&root);
        assert_eq!(realized_indices(&control, &panel), (0..12).collect::<Vec<_>>(), "ItemHeight {height}");
        assert_eq!(slot_of(&control, 4), (0.0, 100.0), "ItemHeight {height}: falls back to 100x100");
    }
    let _ = sv;

    // A 0x0 template: the cell clamps to 1x1 and the layout still terminates, bounded.
    let panel = ItemsWrapGrid::create();
    set(&panel, PROP_ITEMSWRAPGRID_ORIENTATION, Value::Enum(1));
    let control = items_control(50, &panel, empty_template);
    set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
    set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    align_top_left(&control);
    let _root = load(&control);
    assert_eq!(UIElement::desired_size(&panel).width, 10.0, "ten 1 px columns");
    assert_eq!(UIElement::desired_size(&panel).height, 5.0, "50 items in ten 1 px columns = 5 rows");
    assert_eq!(realized_indices(&control, &panel), (0..50).collect::<Vec<_>>(), "all 50 fit in the 10x10 view");
}

/// Collection changes while virtualised, mirroring the `ItemsStackPanel` ones. `ItemsWrapGrid`
/// does not override `GetItemsUpdatingScrollMode`, so the panel keeps the scroll offset
/// (`ModernCollectionBasePanel_Partial.h:261`) rather than tracking the first visible element:
/// changes before the realized range move the content under the viewport, changes inside shift
/// containers, changes after only move the extent, and a reset scrolls the first visible item
/// back into view.
#[test]
fn collection_changes_while_virtualised() {
    let (root, sv, control, panel) = wrap_grid(1000, 1, 0.0);
    ScrollViewer::change_view_with_animation(&sv, None, Some(1200.0), None, true).expect("ChangeView");
    settle(&root);
    assert_eq!(ItemsWrapGrid::first_visible_index(&panel), 48, "item 48 starts row 12");

    // Five items inserted before the realized range: the offset stays, the content moves under
    // the viewport (index 48 now shows the old "item 43").
    let items = ItemsControl::items(&control);
    for n in 0..5 {
        ItemCollection::insert_at(&items, 0, text(&format!("new {n}"))).expect("insert");
    }
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 1200.0, "the scroll offset is kept");
    assert_eq!(ItemsWrapGrid::first_visible_index(&panel), 48);
    let top = ItemsControl::container_from_index(&control, 48).expect("realized");
    assert_eq!(ContentPresenter::content(&top), text("item 43"), "the content moved under the viewport");
    assert_realized_consistent(&control, &panel, "after the inserts");

    // Five items removed before the realized range: "item 48" is back at the top.
    for _ in 0..5 {
        ItemCollection::remove_at(&items, 0).expect("remove");
    }
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 1200.0);
    assert_eq!(ItemsWrapGrid::first_visible_index(&panel), 48);
    assert_eq!(ContentPresenter::content(&ItemsControl::container_from_index(&control, 48).expect("48")), text("item 48"));
    assert_realized_consistent(&control, &panel, "after the removals");

    // A reset with two new rows in front: "item 48" is now index 56 at y = 1400, and the reset
    // scrolls it back to the top of the viewport.
    let mut new_items: Vec<Value> = (0..8).map(|n| text(&format!("front {n}"))).collect();
    new_items.extend((0..1000).map(|n| text(&format!("item {n}"))));
    ItemCollection::replace_all(&items, new_items);
    settle(&root);
    assert_eq!(ItemsWrapGrid::first_visible_index(&panel), 56);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 1400.0);
    assert_eq!(ContentPresenter::content(&ItemsControl::container_from_index(&control, 56).expect("56")), text("item 48"));
    assert_realized_consistent(&control, &panel, "after the reset");
    // A reset to unrelated items: the first visible item is gone, back to the start.
    ItemCollection::replace_all(&items, (0..1000).map(|n| text(&format!("other {n}"))).collect());
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0);
    assert_eq!(ItemsWrapGrid::first_visible_index(&panel), 0);
    assert_realized_consistent(&control, &panel, "after the second reset");

    // Changes after the realized range only move the extent.
    let before: Vec<_> = (0..12)
        .map(|index| ItemsControl::container_from_index(&control, index).expect("realized"))
        .collect();
    ItemCollection::insert_at(&items, 500, text("far")).expect("insert");
    ItemCollection::append(&items, text("last"));
    settle(&root);
    assert_eq!(UIElement::desired_size(&panel).height, 251.0 * 100.0, "1,002 items in 251 rows");
    for (index, container) in before.iter().enumerate() {
        assert!(
            ItemsControl::container_from_index(&control, index as u32).is_some_and(|now| now.ptr_eq(container)),
            "container {index} untouched"
        );
    }

    // Insert and remove inside the realized range at the top of the list.
    let item_3 = ItemsControl::container_from_index(&control, 3).expect("item 3");
    ItemCollection::insert_at(&items, 3, text("inserted")).expect("insert");
    settle(&root);
    let inserted = ItemsControl::container_from_index(&control, 3).expect("inserted realized");
    assert_eq!(ContentPresenter::content(&inserted), text("inserted"));
    let moved = ItemsControl::container_from_index(&control, 4).expect("item 3 moved");
    assert!(moved.ptr_eq(&item_3), "item 3 keeps its container at index 4");
    assert_realized_consistent(&control, &panel, "after the insert inside");
    ItemCollection::remove_at(&items, 3).expect("remove");
    settle(&root);
    assert_eq!(ContentPresenter::content(&ItemsControl::container_from_index(&control, 3).expect("3")), text("other 3"));
    assert_realized_consistent(&control, &panel, "after the removal inside");
}

/// Defaults and the panel's snap points/items-per-page: `Orientation` Vertical, `ItemWidth`/
/// `ItemHeight` NaN, `MaximumRowsOrColumns` -1, `CacheLength` 4, indices -1, sticky headers on,
/// top header placement, no padding. Non-grouped wrapping has regular snap points at the cell
/// spacing along the virtualizing direction.
#[test]
fn defaults_snap_points_and_items_per_page() {
    let panel = ItemsWrapGrid::create();
    assert_eq!(ItemsWrapGrid::logical_orientation(&panel), Orientation::Vertical);
    assert_eq!(ItemsWrapGrid::physical_orientation(&panel), Orientation::Horizontal);
    assert!(matches!(panel.get_value(PropertyIndex(PROP_ITEMSWRAPGRID_ITEMWIDTH)), Value::F64(v) if v.is_nan()));
    assert!(matches!(panel.get_value(PropertyIndex(PROP_ITEMSWRAPGRID_ITEMHEIGHT)), Value::F64(v) if v.is_nan()));
    assert_eq!(panel.get_value(PropertyIndex(PROP_ITEMSWRAPGRID_MAXIMUMROWSORCOLUMNS)), Value::I32(-1));
    assert_eq!(ItemsWrapGrid::cache_length(&panel), 4.0);
    assert_eq!(panel.get_value(PropertyIndex(PROP_ITEMSWRAPGRID_ARESTICKYGROUPHEADERSENABLED)), Value::Bool(true));
    assert_eq!(panel.get_value(PropertyIndex(PROP_ITEMSWRAPGRID_GROUPHEADERPLACEMENT)), Value::Enum(0));
    assert_eq!(
        panel.get_value(PropertyIndex(PROP_ITEMSWRAPGRID_GROUPPADDING)),
        Value::Struct(StructValue::Thickness(Thickness::default()))
    );
    assert_eq!(ItemsWrapGrid::first_visible_index(&panel), -1);
    assert_eq!(ItemsWrapGrid::last_visible_index(&panel), -1);
    assert_eq!(ItemsWrapGrid::first_cache_index(&panel), -1);
    assert_eq!(ItemsWrapGrid::last_cache_index(&panel), -1);

    let (_root, _sv, _control, panel) = wrap_grid(1000, 1, 0.0);
    let window = RectF {
        width: 400.0,
        height: 300.0,
        ..RectF::default()
    };
    assert_eq!(ItemsWrapGrid::get_items_per_page(&panel, window), 12.0, "4 columns x 3 rows");
    assert!((ModernCollectionBasePanel::items_per_page(&panel) - 12.0).abs() < 1e-6);
    assert!(ModernCollectionBasePanel::are_vertical_snap_points_regular(&panel), "regular vertical snap points");
    assert_eq!(
        ModernCollectionBasePanel::get_regular_snap_points(&panel, 0, 0),
        (0.0, 100.0),
        "near offset 0, spacing 100 along the vertical (virtualizing) axis"
    );
    assert_eq!(
        ModernCollectionBasePanel::get_regular_snap_points(&panel, 1, 0),
        (0.0, 0.0),
        "no horizontal snap points for a vertical virtualizing axis"
    );
    assert_eq!(ModernCollectionBasePanel::get_irregular_snap_points(&panel, 0, 0), None);
}

// --- Inside another scroller (261223-l6c) ----------------------------------------------------

/// [`wrap_grid`]'s 400x300 list with `CacheLength` 0, 500 px down a 400x300 outer ScrollViewer:
/// the page is 800 px tall and the list starts out of view.
fn wrap_grid_below_the_fold() -> (support::TestRoot, Strong<DependencyObject>, [Strong<DependencyObject>; 3]) {
    let panel = ItemsWrapGrid::create();
    set(&panel, PROP_ITEMSWRAPGRID_ORIENTATION, Value::Enum(1));
    set_f64(&panel, PROP_ITEMSWRAPGRID_CACHELENGTH, 0.0);
    let control = items_control(1000, &panel, cell_template);
    let list = scroll_viewer(400.0, 300.0, &control);
    let spacer = Border::create();
    set_f64(&spacer, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    let page = StackPanel::create();
    support::append_child(&page, &spacer);
    support::append_child(&page, &list);
    let outer = scroll_viewer(400.0, 300.0, &page);
    let root = load(&outer);
    (root, outer, [list, control, panel])
}

/// What the same list realizes without an outer scroller after its own scroller visited
/// `offsets`. Its window is gone on return: a thread has one `DispatcherQueue`.
fn realized_alone(offsets: &[f64]) -> Vec<i32> {
    let (root, sv, control, panel) = wrap_grid(1000, 1, 0.0);
    for offset in offsets {
        ScrollViewer::change_view_with_animation(&sv, None, Some(*offset), None, true).expect("ChangeView");
        settle(&root);
    }
    realized_indices(&control, &panel)
}

/// `CalculateVisibleWindowFromScrollData` (ModernCollectionBasePanel_WindowManagement_Partial.cpp
/// :90-132) reads the panel's own ScrollViewer: a list an outer scroller hides realizes what it
/// realizes on its own.
#[test]
fn a_list_hidden_by_an_outer_scroller_realises_its_own_viewport() {
    let expected = realized_alone(&[]);
    assert_eq!(expected, (0..12).collect::<Vec<_>>());

    let (_root, outer, [_list, control, panel]) = wrap_grid_below_the_fold();
    assert_eq!(ScrollViewer::scrollable_height(&outer), 500.0, "the list starts 200 px below the fold");
    assert_eq!(realized_indices(&control, &panel), expected);
    assert_realized_consistent(&control, &panel, "hidden");
}

/// The effective viewport stays "nothing visible" while the hidden list's own scroller moves;
/// the realized range still follows it, and bringing the list into view changes nothing.
#[test]
fn a_hidden_list_follows_its_own_scroller() {
    let offsets = [600.0, 3000.0, 1200.0];
    let alone = [1, 2, 3].map(|visited| realized_alone(&offsets[..visited]));
    let (root, outer, [list, control, panel]) = wrap_grid_below_the_fold();
    for (offset, expected) in offsets.into_iter().zip(alone) {
        ScrollViewer::change_view_with_animation(&list, None, Some(offset), None, true).expect("ChangeView");
        settle(&root);
        assert!(expected.contains(&((offset / 100.0) as i32 * 4)), "the reference list scrolled to {offset}");
        assert_eq!(realized_indices(&control, &panel), expected, "hidden at {offset}");
        assert_realized_consistent(&control, &panel, "hidden and scrolled");
    }

    let hidden = realized_indices(&control, &panel);
    for page_offset in [250.0, 500.0] {
        ScrollViewer::change_view_with_animation(&outer, None, Some(page_offset), None, true).expect("ChangeView");
        settle(&root);
        assert_eq!(realized_indices(&control, &panel), hidden, "page at {page_offset}");
    }
    assert_realized_consistent(&control, &panel, "in view");
}

/// 50,000 cells per line (an unconstrained cross size without `MaximumRowsOrColumns`) times
/// line 50,000 does not fit an `i32`: the estimate is the last item.
#[test]
fn an_estimate_far_down_an_unbounded_line_is_the_last_item() {
    use uno_element::virtualization::layout_strategy_base::{EstimationReference, LayoutDataInfo};
    use uno_element::virtualization::wrapping_layout_strategy_impl::WrappingLayoutStrategyImpl;

    let mut strategy = WrappingLayoutStrategyImpl::new();
    strategy.base.set_virtualization_direction(Orientation::Vertical);
    strategy.data_info = LayoutDataInfo {
        total_item_count: 100_000,
        ..LayoutDataInfo::default()
    };
    strategy.set_item_width(CELL);
    strategy.set_item_height(CELL);
    strategy.register_special_container_size(0, SizeF { width: 100.0, height: 100.0 });
    let window = RectF {
        x: 0.0,
        y: 5_000_000.0,
        width: f32::INFINITY,
        height: 300.0,
    };
    let none = EstimationReference::default();
    assert_eq!(strategy.estimate_element_index(none, none, window).0, 99_999);
}
