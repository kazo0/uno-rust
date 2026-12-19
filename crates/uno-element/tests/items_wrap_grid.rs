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
    ScrollContentPresenter, TemplateContext, TemplateFactory, TextBlock, UIElement,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_ITEMSWRAPGRID_CACHELENGTH, PROP_ITEMSWRAPGRID_ORIENTATION, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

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
    let root = load(&sv);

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
    let _ = root;
}
