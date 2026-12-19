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
    PROP_ITEMSSTACKPANEL_ARESTICKYGROUPHEADERSENABLED, PROP_ITEMSSTACKPANEL_CACHELENGTH,
    PROP_ITEMSSTACKPANEL_GROUPHEADERPLACEMENT, PROP_ITEMSSTACKPANEL_GROUPPADDING,
    PROP_ITEMSSTACKPANEL_ITEMSUPDATINGSCROLLMODE, PROP_ITEMSSTACKPANEL_ORIENTATION, TYPE_SCROLLVIEWER,
};
use uno_element::virtualization::layout_strategy_base::Orientation;
use uno_props::{DependencyObject, PropertyError, StructValue, Value};
use uno_types::{SizeF, Thickness};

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

/// `<DataTemplate><TextBlock Width="40" Height="30"/></DataTemplate>`.
fn sized_item_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    set_f64(&block, PROP_FRAMEWORKELEMENT_HEIGHT, ITEM_HEIGHT);
    block
}

/// A 400x300 `ItemsControl` of `item_count` 40x30 items on an `ItemsStackPanel`, no ScrollViewer.
fn stack_panel_in_items_control(
    item_count: usize,
) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    let panel = ItemsStackPanel::create();
    let control = items_control(item_count, &panel);
    ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(sized_item_template))))
        .expect("ItemTemplate");
    set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    align_top_left(&control);
    let root = load(&control);
    (root, control, panel)
}

fn slot_of(control: &DependencyObject, index: u32) -> (f32, f32) {
    let container = ItemsControl::container_from_index(control, index).expect("realized container");
    let slot = UIElement::layout_slot(&container).expect("arranged");
    (slot.x, slot.y)
}

/// `ItemsStackPanel` defaults: `CacheLength` 4 (`GetDefaultCacheLength`), vertical,
/// `KeepItemsInView`, sticky headers enabled, top header placement, and -1 indices before the
/// first arrange.
#[test]
fn items_stack_panel_defaults() {
    let panel = ItemsStackPanel::create();
    assert_eq!(ItemsStackPanel::cache_length(&panel), 4.0);
    assert_eq!(panel.get_value(PropertyIndex(PROP_ITEMSSTACKPANEL_ORIENTATION)), Value::Enum(0));
    assert_eq!(panel.get_value(PropertyIndex(PROP_ITEMSSTACKPANEL_ITEMSUPDATINGSCROLLMODE)), Value::Enum(0));
    assert_eq!(
        panel.get_value(PropertyIndex(PROP_ITEMSSTACKPANEL_ARESTICKYGROUPHEADERSENABLED)),
        Value::Bool(true)
    );
    assert_eq!(panel.get_value(PropertyIndex(PROP_ITEMSSTACKPANEL_GROUPHEADERPLACEMENT)), Value::Enum(0));
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), -1);
    assert_eq!(ItemsStackPanel::last_visible_index(&panel), -1);
    assert_eq!(ItemsStackPanel::first_cache_index(&panel), -1);
    assert_eq!(ItemsStackPanel::last_cache_index(&panel), -1);
    assert_eq!(ItemsStackPanel::logical_orientation(&panel), Orientation::Vertical);
}

/// Switching `Orientation` re-lays the realized containers out along the new axis
/// (`OnPropertyChanged2` -> `SetVirtualizationDirection` + `ProcessOrientationChange`).
#[test]
fn orientation_switch_relays_out_the_containers() {
    let (root, control, panel) = stack_panel_in_items_control(5);
    assert_eq!(ModernCollectionBasePanel::realized_container_count(&panel), 5);
    assert_eq!(slot_of(&control, 0), (0.0, 0.0));
    assert_eq!(slot_of(&control, 3), (0.0, 90.0), "vertical: item 3 at 3 x 30");

    set(&panel, PROP_ITEMSSTACKPANEL_ORIENTATION, Value::Enum(1));
    settle(&root);
    assert_eq!(ItemsStackPanel::physical_orientation(&panel), Orientation::Horizontal);
    assert_eq!(slot_of(&control, 0), (0.0, 0.0));
    assert_eq!(slot_of(&control, 3), (120.0, 0.0), "horizontal: item 3 at 3 x 40");
    assert_eq!(UIElement::desired_size(&panel).width, 200.0, "five 40 px items");
}

/// `CacheLength` grows the realization window by WinUI's buffer formula: `CacheLength *
/// viewport / 2` per side (`SetRealizationWindowFromVisibleWindow`), never above offset 0.
/// At offset 0 with a 300 px viewport, `CacheLength` 1 realizes [0, 600): items 0..=20.
#[test]
fn cache_length_grows_the_realised_range_by_the_winui_buffer_formula() {
    let (root, _sv, control, panel) = stack_panel_in_scroll_viewer(1000, 0.0);
    assert_eq!(ItemsStackPanel::last_cache_index(&panel), 10);

    set_f64(&panel, PROP_ITEMSSTACKPANEL_CACHELENGTH, 1.0);
    settle(&root);
    assert_eq!(ModernCollectionBasePanel::cache_length(&panel), 1.0);
    assert_eq!(ModernCollectionBasePanel::realized_container_count(&panel), 21);
    assert_eq!(ItemsStackPanel::first_cache_index(&panel), 0);
    assert_eq!(ItemsStackPanel::last_cache_index(&panel), 20, "item 20 starts at 600, the buffer's end");
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 0);
    assert_eq!(ItemsStackPanel::last_visible_index(&panel), 9, "the visible range is unchanged");
    assert!(ItemsControl::container_from_index(&control, 21).is_none());

    // A negative length is E_INVALIDARG (`put_CacheLengthBase`).
    assert_eq!(
        panel.set_value(PropertyIndex(PROP_ITEMSSTACKPANEL_CACHELENGTH), Value::F64(-1.0)),
        Err(PropertyError::InvalidValue)
    );
    assert_eq!(ItemsStackPanel::cache_length(&panel), 1.0);
}

/// The group properties are stored DPs until grouping lands (08-04,
/// `tracking/deviations/07-26-mcbp-listview-only-files.md`); `GroupPadding` already reaches the
/// stacking strategy, which places the first item at the padding's start
/// (`GetPositionOfFirstElement`, `GetContainerBounds`).
#[test]
fn group_properties_store_and_read_back() {
    let (root, control, panel) = stack_panel_in_items_control(3);
    let padding = Thickness {
        left: 10.0,
        top: 5.0,
        right: 0.0,
        bottom: 0.0,
    };
    set(&panel, PROP_ITEMSSTACKPANEL_GROUPPADDING, Value::Struct(StructValue::Thickness(padding)));
    set(&panel, PROP_ITEMSSTACKPANEL_GROUPHEADERPLACEMENT, Value::Enum(1));
    set(&panel, PROP_ITEMSSTACKPANEL_ARESTICKYGROUPHEADERSENABLED, Value::Bool(false));
    set(&panel, PROP_ITEMSSTACKPANEL_ITEMSUPDATINGSCROLLMODE, Value::Enum(2));
    settle(&root);

    assert_eq!(
        panel.get_value(PropertyIndex(PROP_ITEMSSTACKPANEL_GROUPPADDING)),
        Value::Struct(StructValue::Thickness(padding))
    );
    assert_eq!(panel.get_value(PropertyIndex(PROP_ITEMSSTACKPANEL_GROUPHEADERPLACEMENT)), Value::Enum(1));
    assert_eq!(
        panel.get_value(PropertyIndex(PROP_ITEMSSTACKPANEL_ARESTICKYGROUPHEADERSENABLED)),
        Value::Bool(false)
    );
    assert_eq!(ItemsStackPanel::items_updating_scroll_mode(&panel), 2, "KeepLastItemInView");
    assert_eq!(ItemsStackPanel::group_padding_size_in_virtualizing_direction(&panel), 5.0);
    // Item 0 was realized before the padding was set: `Generate` re-places it against its own
    // bounds along the stack, while the non-virtualizing offset applies at once.
    let (x0, y0) = slot_of(&control, 0);
    let (_, y1) = slot_of(&control, 1);
    assert_eq!(x0, 10.0, "the padding's left edge offsets the non-virtualizing axis");
    assert_eq!(y1 - y0, 30.0);
}
