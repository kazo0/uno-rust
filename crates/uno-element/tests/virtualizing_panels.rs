//! Virtualizing items panels (LAYT-03): `ItemsStackPanel` on WinUI's
//! `ModernCollectionBasePanel` core. Uno has no ItemsStackPanel tests (07-RESEARCH Pitfall 1):
//! these are written from WinUI's `ModernCollectionBasePanel_Partial.cpp`,
//! `ModernCollectionBasePanel_WindowManagement_Partial.cpp`, `StackingLayoutStrategyImpl.cpp`
//! and `ItemsStackPanel_Partial.cpp` at 14364e6c, with small item counts.

mod support;

use std::rc::Rc;

use uno_base::Strong;
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    Border, ContentControl, ContentPresenter, Control, ControlTemplate, DataTemplate, Grid,
    ItemCollection, ItemsControl, ItemsPanelTemplate, ItemsStackPanel, ModernCollectionBasePanel,
    ScrollContentPresenter, TemplateContext, TemplateFactory, TextBlock, UIElement,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_ITEMSSTACKPANEL_CACHELENGTH, TYPE_SCROLLVIEWER,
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

/// `<DataTemplate><TextBlock Height="30"/></DataTemplate>`.
fn item_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    set_f64(&block, PROP_FRAMEWORKELEMENT_HEIGHT, ITEM_HEIGHT);
    block
}

/// `new ItemsPanelTemplate(null, (_, _) => panel)`: the recipe returns the prepared panel.
fn the_prepared(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    cx.ctx()
        .and_then(|ctx| ctx.downcast_ref::<Strong<DependencyObject>>())
        .cloned()
        .expect("the prepared panel")
}

/// An `ItemsControl` with `item_count` items, a 30 px item template and `panel` as its
/// `ItemsPanel`.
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

/// An `ItemsStackPanel` with `CacheLength` = `cache_length` in an `ItemsControl` of
/// `item_count` items inside a 200x300 ScrollViewer.
fn stack_panel_in_scroll_viewer(
    item_count: usize,
    cache_length: f64,
) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>, Strong<DependencyObject>) {
    let panel = ItemsStackPanel::create();
    set_f64(&panel, PROP_ITEMSSTACKPANEL_CACHELENGTH, cache_length);
    let control = items_control(item_count, &panel);
    let sv = scroll_viewer(200.0, 300.0, &control);
    let root = load(&sv);
    (root, sv, control, panel)
}

fn children_count(panel: &DependencyObject) -> u32 {
    uno_element::UIElementCollection::size(&uno_element::Panel::children(panel).expect("children"))
}

/// Tracer (07-26 Task 1): 1,000 items of 30 px in an `ItemsStackPanel` inside a 300 px
/// ScrollViewer with `CacheLength` 0 realize only the containers intersecting the viewport,
/// through the `ItemsControl`'s generator host, and the panel's extent is estimated from the
/// average container size (`StackingLayoutStrategyImpl::EstimateNonGroupedExtent`).
#[test]
fn tracer_items_stack_panel_realises_only_visible_containers() {
    let (_root, sv, control, panel) = stack_panel_in_scroll_viewer(1000, 0.0);
    assert!(
        ItemsControl::items_panel_root(&control).is_some_and(|root| root.ptr_eq(&panel)),
        "the ItemsStackPanel is the items host"
    );
    let realized = ModernCollectionBasePanel::realized_container_count(&panel);
    assert!(
        (10..=11).contains(&realized),
        "about the visible count is realized, never more than visible + 1 (got {realized})"
    );
    assert!(children_count(&panel) <= 11, "the panel holds no other children");
    assert_eq!(ModernCollectionBasePanel::first_realized_index(&panel), 0);

    let container = ItemsControl::container_from_index(&control, 0).expect("container 0");
    assert_eq!(ContentPresenter::content(&container), text("item 0"), "container 0 shows item 0");
    let container = ItemsControl::container_from_index(&control, 9).expect("container 9");
    assert_eq!(ContentPresenter::content(&container), text("item 9"));
    assert!(ItemsControl::container_from_index(&control, 12).is_none(), "item 12 is not realized");
    assert_eq!(
        UIElement::layout_slot(&container).map(|slot| slot.y),
        Some(270.0),
        "container 9 stacks at 9 x 30"
    );

    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 0);
    assert_eq!(ItemsStackPanel::last_visible_index(&panel), 9);
    assert_eq!(
        UIElement::desired_size(&panel).height,
        30_000.0,
        "the extent is the last realized container's end plus 30 px per unrealized item"
    );
    assert_eq!(ScrollViewer::scrollable_height(&sv), 30_000.0 - 300.0);
}

/// Flagged assumption (LAYT-03): a container whose leading edge touches the end of the
/// realization window is still generated (`ShouldContinueFillingUpSpace` compares with `>=`),
/// but it is not visible: `ArrangeOverride` shrinks the visible window by
/// `EdgeOverlayDisambiguationDelta` on both ends before `RectUtil::AreDisjoint`.
#[test]
fn container_touching_the_window_edge_is_realized_but_not_visible() {
    let (_root, _sv, control, panel) = stack_panel_in_scroll_viewer(1000, 0.0);
    let edge = ItemsControl::container_from_index(&control, 10).expect("item 10 starts at y = 300");
    assert_eq!(UIElement::layout_slot(&edge).map(|slot| slot.y), Some(300.0));
    assert!(ItemsControl::container_from_index(&control, 11).is_none());
    assert_eq!(ItemsStackPanel::last_visible_index(&panel), 9, "item 10 is cache, not visible");
    assert_eq!(ItemsStackPanel::last_cache_index(&panel), 10);
    assert_eq!(ItemsStackPanel::first_cache_index(&panel), 0);
}
