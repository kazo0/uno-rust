//! `VirtualizingStackPanel` and `OrientedVirtualizingPanel` (LAYT-03): the legacy
//! ItemContainerGenerator-driven virtualizing path (D-09). Uno has only the
//! `ComputeLayoutBoundary` stub (`VirtualizingStackPanel.mux.partial.cs`), so these tests are
//! written from WinUI's `VirtualizingStackPanel_Partial.cpp` and
//! `OrientedVirtualizingPanel_Partial.cpp` at 14364e6c.

mod support;

use std::rc::Rc;

use uno_base::Strong;
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    ContentPresenter, Control, ControlTemplate, DataTemplate, Grid, ItemCollection, ItemsControl,
    ItemsPanelTemplate, OrientedVirtualizingPanel, ScrollContentPresenter, TemplateContext,
    TemplateFactory, TextBlock, VirtualizingStackPanel,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const ITEM_HEIGHT: f64 = 30.0;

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

fn scroll_viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    support::append_child(&root, &presenter);
    root
}

fn scroll_viewer(width: f64, height: f64, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let sv = ScrollViewer::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_SCROLLVIEWER),
        TemplateFactory::new(scroll_viewer_template),
    );
    Control::set_template(&sv, Some(&template)).expect("template");
    uno_element::ContentControl::set_content(&sv, Value::Object(content.clone())).expect("content");
    set_f64(&sv, PROP_FRAMEWORKELEMENT_WIDTH, width);
    set_f64(&sv, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    align_top_left(&sv);
    sv
}

/// `<DataTemplate><TextBlock Height="30"/></DataTemplate>`.
fn item_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    set_f64(&block, PROP_FRAMEWORKELEMENT_HEIGHT, ITEM_HEIGHT);
    block
}

fn the_prepared(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    cx.ctx()
        .and_then(|ctx| ctx.downcast_ref::<Strong<DependencyObject>>())
        .cloned()
        .expect("the prepared panel")
}

fn items_control(item_count: usize, panel: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let control = ItemsControl::create();
    let items = ItemsControl::items(&control);
    for index in 0..item_count {
        ItemCollection::append(&items, text(&format!("item {index}")));
    }
    ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(item_template))))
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

fn settle(root: &support::TestRoot) {
    for _ in 0..8 {
        root.layout().expect("layout");
        root.pump();
    }
    root.layout().expect("layout");
}

fn load(content: &Strong<DependencyObject>) -> support::TestRoot {
    let root = window();
    root.set_content(content);
    settle(&root);
    root
}

fn children_count(panel: &DependencyObject) -> u32 {
    uno_element::UIElementCollection::size(&uno_element::Panel::children(panel).expect("children"))
}

#[allow(dead_code)]
fn realized_indices(control: &DependencyObject, _panel: &DependencyObject) -> Vec<i32> {
    let items = ItemsControl::items(control);
    let count = ItemCollection::size(&items) as i32;
    (0..count)
        .filter(|index| ItemsControl::container_from_index(control, *index as u32).is_some())
        .collect()
}

/// A `VirtualizingStackPanel` in `mode` (0 Standard, 1 Recycling) in an `ItemsControl` of
/// `item_count` items inside a 200x300 ScrollViewer.
fn vsp_in_scroll_viewer(
    item_count: usize,
    mode: i64,
) -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let panel = VirtualizingStackPanel::create();
    let control = items_control(item_count, &panel);
    VirtualizingStackPanel::set_virtualization_mode(&control, mode);
    let sv = scroll_viewer(200.0, 300.0, &control);
    let root = load(&sv);
    (root, sv, control, panel)
}

/// Tracer (07-29 Task 1): 1,000 items of 30 px in a `VirtualizingStackPanel` (Standard) inside a
/// 300 px ScrollViewer realize only the visible window plus the 200 px precache trail, driven
/// through the `ItemContainerGenerator` (WinUI `VirtualizingStackPanel::MeasureOverride`
/// `:675-1117`).
#[test]
fn tracer_virtualizing_stack_panel_realises_only_the_visible_window() {
    let (_root, sv, control, panel) = vsp_in_scroll_viewer(1000, 0);
    assert!(
        ItemsControl::items_panel_root(&control).is_some_and(|root| root.ptr_eq(&panel)),
        "the VirtualizingStackPanel is the items host"
    );
    assert!(VirtualizingStackPanel::is_virtualizing(&panel), "a scrolling panel virtualizes");
    assert_eq!(OrientedVirtualizingPanel::virtualization_mode(&panel), 0, "Standard");
    assert!(OrientedVirtualizingPanel::is_scrolling(&panel));

    let realized = OrientedVirtualizingPanel::realized_container_count(&panel);
    let visible = OrientedVirtualizingPanel::visible_count(&panel);
    let before = OrientedVirtualizingPanel::before_trail(&panel);
    assert_eq!(
        realized as i32,
        visible + before,
        "the realized containers are the generated window ({visible} + {before} pre-trail)"
    );
    assert!(realized <= 30, "1,000 items realize only the window, not all of them (got {realized})");
    assert_eq!(children_count(&panel), realized, "Standard mode keeps no extra children");

    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 0);
    assert_eq!(OrientedVirtualizingPanel::last_visible_index(&panel), 9, "10 items fill 300 px");
    assert_eq!(OrientedVirtualizingPanel::items_per_page(&panel), 10.0);

    let container = ItemsControl::container_from_index(&control, 0).expect("container 0");
    assert_eq!(ContentPresenter::content(&container), text("item 0"));
    let container = ItemsControl::container_from_index(&control, 9).expect("container 9");
    assert_eq!(ContentPresenter::content(&container), text("item 9"));
    assert!(ItemsControl::container_from_index(&control, 30).is_none(), "item 30 is not realized");
    assert_eq!(
        uno_element::UIElement::layout_slot(&container).map(|slot| slot.y),
        Some(270.0),
        "container 9 stacks at 9 x 30"
    );

    assert_eq!(OrientedVirtualizingPanel::extent_height(&panel), 1000.0, "extent in items");
    assert_eq!(OrientedVirtualizingPanel::viewport_height(&panel), 10.0, "viewport in items");
    assert_eq!(OrientedVirtualizingPanel::extent_width(&panel), 200.0);
    assert_eq!(ScrollViewer::scrollable_height(&sv), 990.0);
}
