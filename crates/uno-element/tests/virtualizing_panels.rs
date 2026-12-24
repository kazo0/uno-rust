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
    ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory, TextBlock, UIElement,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_ITEMSSTACKPANEL_ARESTICKYGROUPHEADERSENABLED, PROP_ITEMSSTACKPANEL_CACHELENGTH,
    PROP_ITEMSSTACKPANEL_GROUPHEADERPLACEMENT, PROP_ITEMSSTACKPANEL_GROUPPADDING,
    PROP_ITEMSSTACKPANEL_ITEMSUPDATINGSCROLLMODE, PROP_ITEMSSTACKPANEL_ORIENTATION,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
    PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, TYPE_SCROLLVIEWER,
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

/// The item indices of the panel's valid (realized) containers, in valid order.
fn realized_indices(control: &DependencyObject, panel: &DependencyObject) -> Vec<i32> {
    let first = ModernCollectionBasePanel::first_realized_index(panel);
    let count = ModernCollectionBasePanel::realized_container_count(panel);
    (first..first + count)
        .filter(|index| ItemsControl::container_from_index(control, *index as u32).is_some())
        .collect()
}

/// Tracer (07-41 Task 1): scrolling 3,000 px in 300 px steps moves the realization window
/// (`OnScrollViewChanged` -> `DetectAndHandleDisconnectedView`/`Generate`/`RemoveMeasureLeftOvers`
/// at 14364e6c). With `CacheLength` 0, every step realizes exactly the items intersecting the
/// viewport: the 10 visible ones plus the two touching its edges (`ShouldContinueFillingUpSpace`
/// compares with `>=` forward and `<=` backward, and `RectUtil::AreDisjoint` keeps a container
/// whose edge touches the window). The visible/cache indices follow, containers leaving the
/// window are unlinked and reused through the recycle queue (`EnsureRecycleContainerCandidate`),
/// and the live container count stays bounded (T-07-44).
#[test]
fn tracer_scrolling_moves_the_realisation_window() {
    let (root, sv, control, panel) = stack_panel_in_scroll_viewer(1000, 0.0);
    for step in 1..=10 {
        let offset = f64::from(step) * 300.0;
        ScrollViewer::change_view_with_animation(&sv, None, Some(offset), None, true).expect("ChangeView");
        settle(&root);
        assert_eq!(ScrollViewer::vertical_offset(&sv), offset, "step {step}");

        let first = step * 10;
        let expected: Vec<i32> = (first - 1..=first + 10).collect();
        assert_eq!(realized_indices(&control, &panel), expected, "step {step}: realized = visible window");
        assert_eq!(ModernCollectionBasePanel::realized_container_count(&panel), 12, "step {step}");
        assert_eq!(ItemsStackPanel::first_visible_index(&panel), first, "step {step}");
        assert_eq!(ItemsStackPanel::last_visible_index(&panel), first + 9, "step {step}");
        assert_eq!(ItemsStackPanel::first_cache_index(&panel), first - 1, "step {step}");
        assert_eq!(ItemsStackPanel::last_cache_index(&panel), first + 10, "step {step}");
        assert!(ItemsControl::container_from_index(&control, (first - 2) as u32).is_none());
        assert!(ItemsControl::container_from_index(&control, (first + 11) as u32).is_none());

        let container = ItemsControl::container_from_index(&control, first as u32).expect("first visible");
        assert_eq!(ContentPresenter::content(&container), text(&format!("item {first}")));
        assert_eq!(
            UIElement::layout_slot(&container).map(|slot| slot.y),
            Some(offset as f32),
            "step {step}: item {first} stacks at {first} x 30"
        );
        // Recycled containers are reused before any new one is created: the live children are
        // the realized window plus the strategy's special item 0, pinned in the garbage
        // section (`MeasureSpecialElements`).
        assert_eq!(children_count(&panel), 13, "step {step}: no container leaks");
    }
}

/// `CorrectForEstimationErrors`: items 0..100 are 60 px and the rest 30 px, so the window a
/// far jump anchors on is estimated from the wrong average. Jumping back to the top re-anchors
/// on an estimate; whatever it guessed, item 0 ends up exactly at the start of the panel and
/// the ScrollViewer is handed the coerced window, so the top of the list is reachable.
#[test]
fn estimation_errors_are_corrected_so_item_zero_starts_the_panel() {
    let panel = ItemsStackPanel::create();
    set_f64(&panel, PROP_ITEMSSTACKPANEL_CACHELENGTH, 0.0);
    let control = ItemsControl::create();
    let items = ItemsControl::items(&control);
    for index in 0..1000 {
        // An own-container item with its own height.
        let item = Border::create();
        set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, if index < 100 { 60.0 } else { ITEM_HEIGHT });
        ItemCollection::append(&items, Value::Object(item));
    }
    ItemsControl::set_items_panel(
        &control,
        Some(&ItemsPanelTemplate::create(TemplateFactory::with_context(
            the_prepared,
            Rc::new(panel.clone()),
        ))),
    )
    .expect("ItemsPanel");
    let sv = scroll_viewer(200.0, 300.0, &control);
    let root = load(&sv);
    assert_eq!(ItemsStackPanel::last_visible_index(&panel), 4, "five 60 px items fill 300 px");

    ScrollViewer::change_view_with_animation(&sv, None, Some(30_000.0), None, true).expect("ChangeView");
    settle(&root);
    assert!(ItemsStackPanel::first_visible_index(&panel) > 100, "a disconnected jump re-anchors far down");

    ScrollViewer::change_view_with_animation(&sv, None, Some(0.0), None, true).expect("ChangeView");
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0);
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 0);
    assert_eq!(ItemsStackPanel::last_visible_index(&panel), 4);
    let first = ItemsControl::container_from_index(&control, 0).expect("item 0 realized");
    assert_eq!(UIElement::layout_slot(&first).map(|slot| slot.y), Some(0.0), "item 0 starts the panel");
    let fifth = ItemsControl::container_from_index(&control, 4).expect("item 4 realized");
    assert_eq!(UIElement::layout_slot(&fifth).map(|slot| slot.y), Some(240.0));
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

/// `IItemContainerMapping` on the panel: for every realized container, `IndexFromContainer`
/// and `ContainerFromIndex` agree (`Interface_IndexFromElement`/`Interface_ElementFromDataIndex`);
/// unrealized indices have no container, and a recycled container answers -1. The paginated
/// panel queries (`GetLastItemIndexInViewport`, `GetItemsPerPage`) read the same window.
#[test]
fn index_from_container_and_container_from_index_agree() {
    let (root, sv, control, panel) = stack_panel_in_scroll_viewer(1000, 0.0);
    let recycled = ItemsControl::container_from_index(&control, 3).expect("item 3 realized at the top");
    assert_eq!(ItemsControl::index_from_container(&control, &recycled), 3);
    assert_eq!(ModernCollectionBasePanel::last_item_index_in_viewport(&panel), 9, "item 10 starts at the far edge");
    // `m_elementCountAtLastMeasure * (windowSize / panelExtent)`, the ratio in FLOAT as upstream.
    let items_per_page = ModernCollectionBasePanel::items_per_page(&panel);
    assert!((items_per_page - 10.0).abs() < 1e-6, "1,000 items over 100 pages (got {items_per_page})");

    ScrollViewer::change_view_with_animation(&sv, None, Some(1500.0), None, true).expect("ChangeView");
    settle(&root);
    let realized = realized_indices(&control, &panel);
    assert_eq!(realized, (49..=60).collect::<Vec<_>>());
    for index in realized {
        let container = ItemsControl::container_from_index(&control, index as u32).expect("realized");
        assert_eq!(ItemsControl::index_from_container(&control, &container), index, "item {index}");
        assert_eq!(ContentPresenter::content(&container), text(&format!("item {index}")));
    }
    for index in [1, 48, 61, 999] {
        assert!(ItemsControl::container_from_index(&control, index).is_none(), "item {index} is not realized");
    }
    // Item 3's container now shows another item, or waits unlinked in the garbage section.
    let reused = ItemsControl::index_from_container(&control, &recycled);
    assert!(reused == -1 || (49..=60).contains(&reused), "a recycled container maps to its new item only");
    let stranger = TextBlock::create();
    assert_eq!(ItemsControl::index_from_container(&control, &stranger), -1);
    assert_eq!(ModernCollectionBasePanel::last_item_index_in_viewport(&panel), 59);
    assert!((ModernCollectionBasePanel::items_per_page(&panel) - 10.0).abs() < 1e-6);
}

/// `Orientation="Horizontal"`: the same stacking strategy virtualizes along X. 1,000 items of
/// 40 px in a 300 px wide horizontal ScrollViewer realize the columns intersecting the
/// viewport, and scrolling 400 px at a time moves the window the same way as vertically.
#[test]
fn horizontal_orientation_realises_and_scrolls_the_visible_columns() {
    let panel = ItemsStackPanel::create();
    set(&panel, PROP_ITEMSSTACKPANEL_ORIENTATION, Value::Enum(1));
    set_f64(&panel, PROP_ITEMSSTACKPANEL_CACHELENGTH, 0.0);
    let control = items_control(1000, &panel);
    ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(sized_item_template))))
        .expect("ItemTemplate");
    let sv = scroll_viewer(300.0, 200.0, &control);
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1)); // Auto
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1)); // Enabled
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(0)); // Disabled
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(0)); // Disabled
    let root = load(&sv);

    // 300 / 40: items 0..=7 intersect [0, 300] (item 7 ends at 320).
    assert_eq!(realized_indices(&control, &panel), (0..=7).collect::<Vec<_>>());
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 0);
    assert_eq!(ItemsStackPanel::last_visible_index(&panel), 7);
    assert_eq!(slot_of(&control, 7), (280.0, 0.0));
    assert_eq!(UIElement::desired_size(&panel).width, 40_000.0);
    assert_eq!(ScrollViewer::scrollable_width(&sv), 40_000.0 - 300.0);

    for step in 1..=5 {
        let offset = f64::from(step) * 400.0;
        ScrollViewer::change_view_with_animation(&sv, Some(offset), None, None, true).expect("ChangeView");
        settle(&root);
        assert_eq!(ScrollViewer::horizontal_offset(&sv), offset, "step {step}");
        // [offset, offset + 300]: item first - 1 touches the start, first + 7 starts at
        // offset + 280.
        let first = step * 10;
        assert_eq!(realized_indices(&control, &panel), (first - 1..=first + 7).collect::<Vec<_>>(), "step {step}");
        assert_eq!(ItemsStackPanel::first_visible_index(&panel), first, "step {step}");
        assert_eq!(ItemsStackPanel::last_visible_index(&panel), first + 7, "step {step}");
        assert_eq!(slot_of(&control, first as u32), (offset as f32, 0.0), "step {step}");
        assert_eq!(children_count(&panel), 10, "step {step}: the window plus the pinned special item");
    }
}

/// Lets the `BuildTree` passes grow the cache to `CacheLength`'s potential: each idle pass adds
/// `CacheBufferPerSideInflationPixelDelta` (40 px) per side, so settle until the realized set
/// stops changing.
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

/// Tracer (07-27 Task 1): scrolling 1,000 items from top to bottom in 50 steps recycles
/// containers instead of creating new ones (`EnsureRecycleContainerCandidate` ->
/// `RecycleLinkedContainer` -> `ClearContainerForItem`, then `GenerateContainerAtIndex` takes
/// the recycle queue's container and `PrepareItemContainer` links it,
/// ModernCollectionBasePanel_Partial.cpp/_IICG2_Partial.cpp at 14364e6c). With the default
/// `CacheLength` 4 and a 300 px viewport the realization window is the viewport plus 600 px per
/// side, so about 52 containers are realized at a time; every container ever used is one of
/// them plus the strategy's special item, and the live object count after the scroll is the
/// count after the first layout (T-07-33: the pool never grows while scrolling).
#[test]
fn tracer_scrolling_recycles_containers_with_a_flat_live_count() {
    let (root, sv, control, panel) = stack_panel_in_scroll_viewer(1000, 4.0);
    settle_cache(&root, &panel);
    let realized_at_rest = ModernCollectionBasePanel::realized_container_count(&panel);
    // `SetRealizationWindowFromVisibleWindow` clamps the window's start at 0 but keeps its
    // 1,500 px length: items 0..=50 (item 50 touches the far edge).
    assert_eq!(realized_at_rest, 51);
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
            distinct.insert(std::ptr::from_ref::<DependencyObject>(&container).addr());
        }
        // The realized window, the recycle queue and the pinned special item 0 (in the garbage
        // section once it leaves the window) are all the children there are.
        let special_outside = usize::from(first > 0);
        assert_eq!(
            children_count(&panel) as usize,
            count as usize + ModernCollectionBasePanel::recycle_queue_length(&panel) + special_outside,
            "step {step}"
        );
    }
    assert_eq!(ItemsStackPanel::last_visible_index(&panel), 999, "scrolled to the end");
    // Realized: the viewport plus 600 px on each side (10 + 2 x 20 items, plus the two
    // touching the window's edges).
    assert_eq!(max_realized, 52);
    assert!(
        distinct.len() <= max_realized as usize + 1,
        "{} distinct containers for a window of {max_realized}: containers are reused",
        distinct.len()
    );
    assert!(
        children_count(&panel) <= max_realized as u32 + 1,
        "the panel holds at most the largest window plus the special item"
    );
    // The first layout realized 51 containers; the scroll needs one more for a 52-item window
    // and one for item 0, pinned outside it. Each container is the same handful of objects
    // (4 measured: the ContentPresenter, its templated TextBlock and their storage), so the
    // live count grows by those two containers and nothing else.
    let grown = children_count(&panel) - children_after_first_layout;
    assert_eq!(grown, 2);
    let live_growth = uno_base::live_objects() - live_after_first_layout;
    assert!(live_growth <= grown as usize * 4, "{live_growth} objects stayed alive for {grown} containers");
}

/// `<DataTemplate><ContentControl Height="30"/></DataTemplate>`: a focusable template root.
fn focusable_item_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let control = uno_element::ContentControl::create();
    set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, ITEM_HEIGHT);
    control
}

/// The focused container is not recycled (`EnsureRecycleContainerCandidate`'s focus branch and
/// `ContainerManager::SetFocusedContainer`): scrolled out of the window it leaves the valid
/// range but stays in the tree, still linked to its item and still answering
/// `ContainerFromIndex`/`IndexFromContainer`. Once focus moves elsewhere, the next measure's
/// `VerifyStoredFocusedContainer` releases it into the recycle queue
/// (`ReleaseStoredFocusedContainer`), at 14364e6c.
#[test]
fn focused_container_survives_scrolling_out_until_focus_leaves() {
    let panel = ItemsStackPanel::create();
    set_f64(&panel, PROP_ITEMSSTACKPANEL_CACHELENGTH, 0.0);
    let control = items_control(1000, &panel);
    ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(focusable_item_template))))
        .expect("ItemTemplate");
    let sv = scroll_viewer(200.0, 300.0, &control);
    let root = load(&sv);

    let focused = ItemsControl::container_from_index(&control, 2).expect("item 2 realized");
    let focus_target = ContentPresenter::child(&focused).expect("template root");
    assert!(UIElement::focus(&focus_target, uno_element::FocusState::Programmatic), "focusable");

    for step in 1..=5 {
        ScrollViewer::change_view_with_animation(&sv, None, Some(f64::from(step) * 300.0), None, true)
            .expect("ChangeView");
        settle(&root);
    }
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 50);
    assert!(!realized_indices(&control, &panel).contains(&2), "item 2 left the valid range");
    let mapped = ItemsControl::container_from_index(&control, 2).expect("the focused container stays");
    assert!(mapped.ptr_eq(&focused));
    assert_eq!(ItemsControl::index_from_container(&control, &focused), 2);
    assert_eq!(ContentPresenter::content(&focused), text("item 2"), "still linked to its item");
    assert!(focused.parent().is_some_and(|parent| parent.ptr_eq(&panel)), "still a child of the panel");

    // Focus moves to a visible container: the stored one is released on the next measure.
    let visible = ItemsControl::container_from_index(&control, 55).expect("item 55 realized");
    let visible_target = ContentPresenter::child(&visible).expect("template root");
    assert!(UIElement::focus(&visible_target, uno_element::FocusState::Programmatic));
    ScrollViewer::change_view_with_animation(&sv, None, Some(1800.0), None, true).expect("ChangeView");
    settle(&root);
    assert!(ItemsControl::container_from_index(&control, 2).is_none(), "released");
    let reused = ItemsControl::index_from_container(&control, &focused);
    assert!(reused == -1 || (59..=70).contains(&reused), "recycled: unlinked or showing a new item");
}

// --- Collection changes while virtualized and viewport maintenance (07-27 Task 2) ---------

/// Every realized container shows the item at its index and stacks at `index x 30`.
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
            UIElement::layout_slot(&container).map(|slot| slot.y),
            Some(index as f32 * 30.0),
            "{context}: container {index} stacks at {index} x 30"
        );
    }
}

/// A `CacheLength` 0 panel of 1,000 items with `ItemsUpdatingScrollMode` = `mode`, scrolled to
/// `offset`.
fn scrolled_panel(
    mode: i64,
    offset: f64,
) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>, Strong<DependencyObject>) {
    let panel = ItemsStackPanel::create();
    set_f64(&panel, PROP_ITEMSSTACKPANEL_CACHELENGTH, 0.0);
    set(&panel, PROP_ITEMSSTACKPANEL_ITEMSUPDATINGSCROLLMODE, Value::Enum(mode));
    let control = items_control(1000, &panel);
    let sv = scroll_viewer(200.0, 300.0, &control);
    let root = load(&sv);
    if offset > 0.0 {
        ScrollViewer::change_view_with_animation(&sv, None, Some(offset), None, true).expect("ChangeView");
        settle(&root);
    }
    (root, sv, control, panel)
}

/// `KeepItemsInView` (the default): five items inserted before the realized range push the
/// content down, and the viewport follows the first visible item (`BeginTrackingOnCollectionChange`
/// -> `ApplyTrackedElementShift` -> `EndTrackingFirstVisibleElement`, ViewportManagement at
/// 14364e6c): "item 20" stays at the top, now at index 25 and offset 750.
#[test]
fn insert_before_the_realized_range_keeps_items_in_view() {
    let (root, sv, control, panel) = scrolled_panel(0, 600.0);
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 20);
    let items = ItemsControl::items(&control);
    for n in 0..5 {
        ItemCollection::insert_at(&items, 0, text(&format!("new {n}"))).expect("insert");
    }
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 750.0, "the viewport followed the content");
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 25);
    let top = ItemsControl::container_from_index(&control, 25).expect("realized");
    assert_eq!(ContentPresenter::content(&top), text("item 20"), "the same item stays at the top");
    assert_realized_consistent(&control, &panel, "after the inserts");
}

/// `KeepScrollOffset`: nothing is tracked, so the offset stays and the inserted items move the
/// content under the viewport.
#[test]
fn insert_before_the_realized_range_keeps_the_scroll_offset() {
    let (root, sv, control, panel) = scrolled_panel(1, 600.0);
    let items = ItemsControl::items(&control);
    for n in 0..5 {
        ItemCollection::insert_at(&items, 0, text(&format!("new {n}"))).expect("insert");
    }
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 600.0);
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 20);
    let top = ItemsControl::container_from_index(&control, 20).expect("realized");
    assert_eq!(ContentPresenter::content(&top), text("item 15"), "the content moved under the viewport");
    assert_realized_consistent(&control, &panel, "after the inserts");
}

/// Removing items before the realized range with `KeepItemsInView`: the viewport moves up with
/// the first visible item ("item 20", now index 15 at 450).
#[test]
fn remove_before_the_realized_range_keeps_items_in_view() {
    let (root, sv, control, panel) = scrolled_panel(0, 600.0);
    let items = ItemsControl::items(&control);
    for _ in 0..5 {
        ItemCollection::remove_at(&items, 0).expect("remove");
    }
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 450.0);
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 15);
    let top = ItemsControl::container_from_index(&control, 15).expect("realized");
    assert_eq!(ContentPresenter::content(&top), text("item 20"));
    assert_realized_consistent(&control, &panel, "after the removals");
}

/// Inserting and removing inside the realized range at the top of the list
/// (`InsertSentinelContainer`, `RemoveFromValidContainers(isForItemRemoval)`,
/// `FinishUnlinkingContainer`): the new item gets a container where the sentinel was, later
/// containers keep their items under new indices, and a removed item's container is recycled.
#[test]
fn insert_and_remove_inside_the_realized_range_shift_the_containers() {
    let (root, _sv, control, panel) = scrolled_panel(0, 0.0);
    let items = ItemsControl::items(&control);
    let item_3 = ItemsControl::container_from_index(&control, 3).expect("item 3");

    ItemCollection::insert_at(&items, 3, text("inserted")).expect("insert");
    settle(&root);
    let inserted = ItemsControl::container_from_index(&control, 3).expect("inserted realized");
    assert_eq!(ContentPresenter::content(&inserted), text("inserted"));
    let moved = ItemsControl::container_from_index(&control, 4).expect("item 3 moved");
    assert!(moved.ptr_eq(&item_3), "item 3 keeps its container at index 4");
    assert_realized_consistent(&control, &panel, "after the insert");
    // `Generate` keeps measuring existing containers past the window (only new ones are checked
    // against it): old item 10, now at index 11 (330 px), stays realized until recycling needs it.
    assert_eq!(realized_indices(&control, &panel), (0..=11).collect::<Vec<_>>());

    let removed = ItemsControl::container_from_index(&control, 5).expect("item 4");
    ItemCollection::remove_at(&items, 5).expect("remove");
    settle(&root);
    assert_ne!(ItemsControl::index_from_container(&control, &removed), 5);
    assert_eq!(ContentPresenter::content(&ItemsControl::container_from_index(&control, 5).expect("5")), text("item 5"));
    assert_realized_consistent(&control, &panel, "after the removal");
    assert_eq!(realized_indices(&control, &panel), (0..=10).collect::<Vec<_>>());
    assert_eq!(children_count(&panel), 11 + ModernCollectionBasePanel::recycle_queue_length(&panel) as u32);
}

/// Changes after the realized range only change the extent.
#[test]
fn changes_after_the_realized_range_only_change_the_extent() {
    let (root, sv, control, panel) = scrolled_panel(0, 0.0);
    let before: Vec<_> = (0..=10)
        .map(|index| ItemsControl::container_from_index(&control, index).expect("realized"))
        .collect();
    let items = ItemsControl::items(&control);
    ItemCollection::insert_at(&items, 500, text("far")).expect("insert");
    ItemCollection::remove_at(&items, 900).expect("remove");
    ItemCollection::append(&items, text("last"));
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0);
    for (index, container) in before.iter().enumerate() {
        let now = ItemsControl::container_from_index(&control, index as u32).expect("realized");
        assert!(now.ptr_eq(container), "container {index} untouched");
    }
    assert_eq!(UIElement::desired_size(&panel).height, 1001.0 * 30.0);
    assert_realized_consistent(&control, &panel, "after far changes");
}

/// Replacing a realized item (`OnDataElementReplaced`): a container for the new item takes the
/// old one's slot and bounds; the old container is recycled.
#[test]
fn replacing_a_realized_item_regenerates_its_container() {
    let (root, _sv, control, panel) = scrolled_panel(0, 0.0);
    let old = ItemsControl::container_from_index(&control, 2).expect("item 2");
    let neighbour = ItemsControl::container_from_index(&control, 1).expect("item 1");
    ItemCollection::set_at(&ItemsControl::items(&control), 2, text("replaced")).expect("replace");
    settle(&root);
    let new = ItemsControl::container_from_index(&control, 2).expect("realized");
    assert!(!new.ptr_eq(&old), "a new container, not new content");
    assert_eq!(ContentPresenter::content(&new), text("replaced"));
    assert_eq!(ItemsControl::item_from_container(&control, &new), text("replaced"));
    assert_eq!(ItemsControl::container_from_item(&control, &text("replaced")).map(|c| c.ptr_eq(&new)), Some(true));
    assert!(ItemsControl::container_from_index(&control, 1).is_some_and(|c| c.ptr_eq(&neighbour)));
    assert_eq!(ItemsControl::index_from_container(&control, &old), -1, "the old container is unlinked");
    assert_realized_consistent(&control, &panel, "after the replace");
}

/// A reset (`OnCollectionReset`): the first visible container's item is looked up in the new
/// collection and scrolled back to the top of the viewport (`ScrollItemIntoView` Leading with
/// the old offset); when it is gone, the ScrollViewer goes back to the start.
#[test]
fn reset_keeps_the_first_visible_item_in_view() {
    let (root, sv, control, panel) = scrolled_panel(0, 615.0);
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 20, "item 20 is half visible");
    let items = ItemsControl::items(&control);
    let mut new_items: Vec<Value> = (0..10).map(|n| text(&format!("front {n}"))).collect();
    new_items.extend((0..1000).map(|n| text(&format!("item {n}"))));
    ItemCollection::replace_all(&items, new_items);
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 915.0, "item 20 is at index 30, 15 px above the top");
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 30);
    assert_realized_consistent(&control, &panel, "after the reset");

    ItemCollection::replace_all(&items, (0..1000).map(|n| text(&format!("other {n}"))).collect());
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0, "the first visible item is gone");
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 0);
    assert_realized_consistent(&control, &panel, "after the second reset");
}

/// `KeepLastItemInView`: the first layout scrolls the last item into view
/// (`BeginTrackingOnRefresh`), and at the end of the list appended items keep the viewport on
/// the last item (`TrackLastElement`'s shift command).
#[test]
fn keep_last_item_in_view_follows_appended_items() {
    let (root, sv, control, panel) = scrolled_panel(2, 0.0);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 30_000.0 - 300.0, "starts at the end");
    assert_eq!(ItemsStackPanel::last_visible_index(&panel), 999);

    let items = ItemsControl::items(&control);
    for n in 0..3 {
        ItemCollection::append(&items, text(&format!("appended {n}")));
    }
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 30_090.0 - 300.0);
    assert_eq!(ItemsStackPanel::last_visible_index(&panel), 1002);
    let last = ItemsControl::container_from_index(&control, 1002).expect("realized");
    assert_eq!(ContentPresenter::content(&last), text("appended 2"));
    assert_realized_consistent(&control, &panel, "after the appends");
}

thread_local! {
    static MCBP_REENTRANT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn mcbp_reentrant_prepare(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    ItemsControl::prepare_container_for_item_override_default(control, container, item);
    if *item == text("replaced") && !MCBP_REENTRANT.with(std::cell::Cell::get) {
        MCBP_REENTRANT.with(|flag| flag.set(true));
        ItemCollection::insert_at(&ItemsControl::items(control), 0, text("added during prepare")).expect("insert");
    }
}

static MCBP_REENTRANT_OVERRIDES: uno_element::ItemsControlOverrides = uno_element::ItemsControlOverrides {
    prepare_container_for_item_override: Some(mcbp_reentrant_prepare),
    ..uno_element::ItemsControlOverrides::NONE
};

static MCBP_REENTRANT_VTABLE: uno_props::ClassVTable = uno_props::ClassVTable {
    type_index: TypeIndex(uno_meta::tables::TYPE_ITEMSCONTROL),
    base: Some(ItemsControl::class_vtable()),
    overrides: Some(&MCBP_REENTRANT_OVERRIDES),
    ..uno_props::ClassVTable::EMPTY
};

/// T-07-33: an item inserted from `PrepareContainerForItemOverride` while the panel handles a
/// replacement (`OnDataElementReplaced` prepares the new container) is queued and applied after
/// it, instead of WinUI's fail-fast; the containers end up consistent.
#[test]
fn a_change_raised_while_handling_a_change_is_queued() {
    MCBP_REENTRANT.with(|flag| flag.set(false));
    let panel = ItemsStackPanel::create();
    set_f64(&panel, PROP_ITEMSSTACKPANEL_CACHELENGTH, 0.0);
    let control = ItemsControl::create_derived(TypeIndex(uno_meta::tables::TYPE_ITEMSCONTROL), &MCBP_REENTRANT_VTABLE);
    let items = ItemsControl::items(&control);
    for index in 0..100 {
        ItemCollection::append(&items, text(&format!("item {index}")));
    }
    ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(item_template))))
        .expect("ItemTemplate");
    ItemsControl::set_items_panel(
        &control,
        Some(&ItemsPanelTemplate::create(TemplateFactory::with_context(the_prepared, Rc::new(panel.clone())))),
    )
    .expect("ItemsPanel");
    let sv = scroll_viewer(200.0, 300.0, &control);
    let root = load(&sv);

    ItemCollection::set_at(&items, 2, text("replaced")).expect("replace");
    settle(&root);
    assert!(MCBP_REENTRANT.with(std::cell::Cell::get), "the prepare override inserted an item");
    assert_eq!(ItemCollection::size(&items), 101);
    let replaced = ItemsControl::container_from_index(&control, 3).expect("realized");
    assert_eq!(ContentPresenter::content(&replaced), text("replaced"), "the queued insert shifted it");
    assert_realized_consistent(&control, &panel, "after the queued insert");
}

/// Switching `Orientation` keeps the first visible item in view
/// (`CacheFirstVisibleElementBeforeOrientationChange` -> `BeginTrackingOnOrientationChange`,
/// which estimates the item's place along the new axis and puts the window's start on it).
#[test]
fn orientation_change_keeps_the_first_visible_item() {
    let panel = ItemsStackPanel::create();
    set_f64(&panel, PROP_ITEMSSTACKPANEL_CACHELENGTH, 0.0);
    let control = items_control(1000, &panel);
    ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(sized_item_template))))
        .expect("ItemTemplate");
    let sv = scroll_viewer(200.0, 300.0, &control);
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1)); // Auto
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1)); // Enabled
    let root = load(&sv);
    ScrollViewer::change_view_with_animation(&sv, None, Some(600.0), None, true).expect("ChangeView");
    settle(&root);
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 20);

    set(&panel, PROP_ITEMSSTACKPANEL_ORIENTATION, Value::Enum(1));
    settle(&root);
    // The window's start lands on item 20's estimated column. Positions along the new axis are
    // estimates (WinUI does not preserve the offset into the element), so they need not be
    // whole pixels: the arranged slot is layout-rounded, the offset is not.
    let first = ItemsControl::container_from_index(&control, 20).expect("item 20 realized");
    let slot = UIElement::layout_slot(&first).expect("arranged");
    assert!(
        (ScrollViewer::horizontal_offset(&sv) - f64::from(slot.x)).abs() < 1.0,
        "the viewport starts on item 20 (offset {}, slot {})",
        ScrollViewer::horizontal_offset(&sv),
        slot.x
    );
    assert_eq!(slot.y, 0.0);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 0.0);
    assert!(slot.x > 300.0, "not reset to the start");
}

/// `KeepItemsInView` with the first visible item itself removed: `ElectNewTrackedElement` tracks
/// the next item (30 px below the viewport's top), whose offset to the viewport is kept, so the
/// items after the removed one stay where they were on screen and item 19 comes down into the
/// freed slot at the top (offset 570).
#[test]
fn removing_the_first_visible_item_tracks_the_next_one() {
    let (root, sv, control, panel) = scrolled_panel(0, 600.0);
    let item_21 = ItemsControl::container_from_index(&control, 21).expect("item 21");
    ItemCollection::remove_at(&ItemsControl::items(&control), 20).expect("remove");
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 570.0);
    assert_eq!(ItemsStackPanel::first_visible_index(&panel), 19);
    let tracked = ItemsControl::container_from_index(&control, 20).expect("realized");
    assert!(tracked.ptr_eq(&item_21), "item 21 kept its container");
    assert_eq!(
        UIElement::layout_slot(&tracked).map(|slot| f64::from(slot.y) - ScrollViewer::vertical_offset(&sv)),
        Some(30.0),
        "item 21 stays 30 px below the top"
    );
    assert_realized_consistent(&control, &panel, "after removing the tracked item");
}

// --- Snap points and the layout-data provider (07-27 Task 3) -------------------------------

thread_local! {
    static SNAP_CHANGES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

extern "C" fn count_snap_changes(_ctx: *mut std::ffi::c_void, _sender: &DependencyObject, _args: &mut uno_props::events::RoutedEventArgs) {
    SNAP_CHANGES.with(|count| count.set(count.get() + 1));
}

/// `IScrollSnapPointsInfo` on ItemsStackPanel (`ModernCollectionBasePanel_SnapPoints.cpp` at
/// 14364e6c): the stacking strategy has no regular snap points, so the irregular ones are the
/// arranged realized containers' starts plus the last one's end. With `CacheLength` 0 at the
/// top, items 0..=10 give near edges 0, 30, ..., 300, far edges 30, ..., 330 and centres 15,
/// ..., 315; the other orientation has none. After scrolling 300 px the realized items 9..=20
/// move them to 270..=600, and `VerticalSnapPointsChanged` fires. The `ItemsPresenter` hosting
/// the panel forwards them, as for a StackPanel (07-19).
#[test]
fn snap_points_follow_the_realized_containers() {
    SNAP_CHANGES.with(|count| count.set(0));
    let (root, sv, control, panel) = scrolled_panel(0, 0.0);
    UIElement::add_handler(
        &panel,
        uno_element::StackPanel::VERTICAL_SNAP_POINTS_CHANGED,
        count_snap_changes,
        std::ptr::null_mut(),
        None,
        false,
    );
    assert!(!ModernCollectionBasePanel::are_vertical_snap_points_regular(&panel));
    assert!(!ModernCollectionBasePanel::are_horizontal_snap_points_regular(&panel));
    let near = ModernCollectionBasePanel::get_irregular_snap_points(&panel, 0, 0).expect("vertical");
    assert_eq!(near, (0..=10).map(|i| i as f32 * 30.0).collect::<Vec<_>>());
    let far = ModernCollectionBasePanel::get_irregular_snap_points(&panel, 0, 2).expect("vertical");
    assert_eq!(far, (1..=11).map(|i| i as f32 * 30.0).collect::<Vec<_>>());
    let center = ModernCollectionBasePanel::get_irregular_snap_points(&panel, 0, 1).expect("vertical");
    assert_eq!(center, (0..=10).map(|i| i as f32 * 30.0 + 15.0).collect::<Vec<_>>());
    assert_eq!(ModernCollectionBasePanel::get_irregular_snap_points(&panel, 1, 0), None, "not the panel's orientation");
    assert_eq!(ModernCollectionBasePanel::get_regular_snap_points(&panel, 0, 0), (0.0, 0.0), "irregular");

    ScrollViewer::change_view_with_animation(&sv, None, Some(300.0), None, true).expect("ChangeView");
    settle(&root);
    let near = ModernCollectionBasePanel::get_irregular_snap_points(&panel, 0, 0).expect("vertical");
    assert_eq!(near, (9..=20).map(|i| i as f32 * 30.0).collect::<Vec<_>>(), "the realized range moved");
    assert!(SNAP_CHANGES.with(std::cell::Cell::get) >= 1, "VerticalSnapPointsChanged fired");

    let presenter = panel.parent().expect("the ItemsPresenter hosts the panel");
    assert_eq!(
        uno_element::ItemsPresenter::get_irregular_snap_points(&presenter, 0, 0),
        Some(near),
        "the ItemsPresenter forwards the panel's points (no header or footer)"
    );
    assert!(!uno_element::ItemsPresenter::are_vertical_snap_points_regular(&presenter));
    assert_eq!(ModernCollectionBasePanel::total_item_count(&panel), 1000, "ILayoutDataInfoProvider");
    assert_eq!(ModernCollectionBasePanel::total_group_count(&panel), 0, "no grouping");
    let _ = control;
}

/// A horizontal ItemsStackPanel answers along X: 40 px columns give near edges 0, 40, ...;
/// vertical queries answer `None` (`SnapPointState` keeps the virtualizing orientation).
#[test]
fn horizontal_snap_points_follow_the_columns() {
    let (_root, _control, panel) = {
        let panel = ItemsStackPanel::create();
        set(&panel, PROP_ITEMSSTACKPANEL_ORIENTATION, Value::Enum(1));
        let control = items_control(5, &panel);
        ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(sized_item_template))))
            .expect("ItemTemplate");
        set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
        set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
        align_top_left(&control);
        let root = load(&control);
        (root, control, panel)
    };
    assert_eq!(
        ModernCollectionBasePanel::get_irregular_snap_points(&panel, 1, 0),
        Some(vec![0.0, 40.0, 80.0, 120.0, 160.0])
    );
    assert_eq!(
        ModernCollectionBasePanel::get_irregular_snap_points(&panel, 1, 2),
        Some(vec![40.0, 80.0, 120.0, 160.0, 200.0])
    );
    assert_eq!(ModernCollectionBasePanel::get_irregular_snap_points(&panel, 0, 0), None);
}

#[test]
fn group_header_sticks_while_scrolling() {
    use uno_element::selectors::collection_view_source::CollectionViewSource;
    use uno_element::selectors::list_view::ListView;
    use uno_element::virtualization::modern_collection_base_panel_sticky_headers::sticky_offset;
    use uno_element::{DependencyObjectCollection, GroupStyle};

    let source = ItemCollection::create();
    for label in ["first", "second", "third"] {
        let group = ItemCollection::create();
        for _ in 0..8 {
            let item = uno_element::selectors::list_view_item::ListViewItem::create();
            set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, ITEM_HEIGHT);
            ContentControl::set_content(&item, text(label)).expect("label");
            ItemCollection::append(&group, Value::Object(item));
        }
        ItemCollection::append(&source, Value::Object(group));
    }
    let cvs = CollectionViewSource::create();
    CollectionViewSource::set_is_source_grouped(&cvs, true).expect("grouped");
    CollectionViewSource::set_source(&cvs, Value::Object(source)).expect("source");
    let list = ListView::create();
    DependencyObjectCollection::append(&ItemsControl::group_style(&list), Value::Object(GroupStyle::create()))
        .expect("style");
    ItemsControl::set_items_source(&list, Value::Object(cvs)).expect("view");
    let sv = scroll_viewer(240.0, 120.0, &list);
    let root = load(&sv);
    let panel = ItemsControl::items_panel_root(&list).expect("panel");
    set_f64(&panel, PROP_ITEMSSTACKPANEL_CACHELENGTH, 0.0);
    settle(&root);
    let first = ModernCollectionBasePanel::header_from_index(&panel, 0).expect("first");
    let height = f64::from(UIElement::layout_slot(&first).expect("slot").height);
    let item = ModernCollectionBasePanel::container_from_index(&panel, 0).expect("first item");
    let item_height = f64::from(UIElement::layout_slot(&item).expect("item slot").height);
    assert!(height > 0.0 && item_height > 0.0, "header {height}, item {item_height}");
    let scroll = |offset| {
        ScrollViewer::change_view_with_animation(&sv, None, Some(offset), None, true).expect("change view");
        settle(&root);
        assert_eq!(ScrollViewer::vertical_offset(&sv), offset);
    };
    scroll(50.0);
    assert_eq!(sticky_offset(&first), 50.0, "sticks at the visible top");
    let next_top = height + 8.0 * item_height;
    scroll(next_top - 5.0);
    let second = ModernCollectionBasePanel::header_from_index(&panel, 1).expect("second");
    assert_eq!(f64::from(UIElement::layout_slot(&second).expect("slot").y), next_top);
    assert_eq!(sticky_offset(&first), next_top - height, "pushed up by the next header");
    scroll(next_top + 20.0);
    assert_eq!(sticky_offset(&second), 20.0);
    assert_eq!(sticky_offset(&first), 0.0, "released header loses its transform");
    assert!(ModernCollectionBasePanel::header_from_index(&panel, 0).is_none());
    assert!(ModernCollectionBasePanel::realized_container_count(&panel) < 8);
    scroll(0.0);
    assert_eq!(sticky_offset(&second), 0.0);
}

/// An `ItemCollection` holding `values`.
fn collection_of(values: &[Value]) -> Strong<DependencyObject> {
    let collection = ItemCollection::create();
    for value in values {
        ItemCollection::append(&collection, value.clone());
    }
    collection
}

/// The MCBP group cache (`ModernCollectionBasePanel_CacheManager_Partial.cpp` `GuaranteeCache`,
/// `GetGroupInformationFromItemIndex`, `GetGroupInformationFromGroupIndex`,
/// `DataIndexToLayoutIndex`): a grouped `CollectionViewSource` with groups of 2, 0 and 3 items
/// and a `GroupStyle` gives three groups starting at 0, 2 and 2; the empty group never claims an
/// item; `HidesIfEmpty` drops it from the layout groups; a mutation renews the cache.
#[test]
fn mcbp_group_cache_maps_items_to_groups() {
    use uno_element::selectors::collection_view_source::CollectionViewSource;
    use uno_element::virtualization::modern_collection_base_panel_container_mapper::ElementType;
    use uno_element::{DependencyObjectCollection, GroupStyle};

    let group_items = [
        collection_of(&[text("a1"), text("a2")]),
        collection_of(&[]),
        collection_of(&[text("c1"), text("c2"), text("c3")]),
    ];
    let source = collection_of(&group_items.iter().map(|items| Value::Object(items.clone())).collect::<Vec<_>>());
    let cvs = CollectionViewSource::create();
    CollectionViewSource::set_is_source_grouped(&cvs, true).expect("IsSourceGrouped");
    CollectionViewSource::set_source(&cvs, Value::Object(source)).expect("Source");

    let panel = ItemsStackPanel::create();
    let control = items_control(0, &panel);
    ItemsControl::set_items_source(&control, Value::Object(cvs.clone())).expect("ItemsSource");
    let sv = scroll_viewer(200.0, 300.0, &control);
    let root = load(&sv);

    // No GroupStyle: the items display as non-grouped (what ICG did for legacy panels).
    assert!(!ModernCollectionBasePanel::is_grouping(&panel), "no GroupStyle, no grouped layout");
    assert_eq!(ModernCollectionBasePanel::total_group_count(&panel), 0);
    assert_eq!(ModernCollectionBasePanel::get_group_information_from_item_index(&panel, 0), (-1, -1, -1));

    let style = GroupStyle::create();
    DependencyObjectCollection::append(&ItemsControl::group_style(&control), Value::Object(style.clone()))
        .expect("GroupStyle");
    // The GroupStyle arriving is a cache reset in WinUI (UpdateGroupStyle); the port's
    // collection change from the CVS re-mirror does the same, so re-set the source.
    ItemsControl::set_items_source(&control, Value::Null).expect("ItemsSource");
    ItemsControl::set_items_source(&control, Value::Object(cvs.clone())).expect("ItemsSource");
    settle(&root);

    assert!(ModernCollectionBasePanel::is_grouping(&panel), "a grouped view with a GroupStyle groups");
    assert_eq!(ModernCollectionBasePanel::total_item_count(&panel), 5);
    assert_eq!(ModernCollectionBasePanel::total_group_count(&panel), 3, "the empty group counts");
    let starts: Vec<(i32, i32)> =
        (0..3).map(|group| ModernCollectionBasePanel::get_group_information_from_group_index(&panel, group)).collect();
    assert_eq!(starts, vec![(0, 2), (2, 0), (2, 3)], "group start indices [0, 2, 2]");
    let mapping: Vec<(i32, i32, i32)> =
        (0..5).map(|item| ModernCollectionBasePanel::get_group_information_from_item_index(&panel, item)).collect();
    assert_eq!(
        mapping,
        vec![(0, 0, 2), (0, 1, 2), (2, 0, 3), (2, 1, 3), (2, 2, 3)],
        "item 2 lands in group 2: the empty group 1 holds nothing"
    );
    // T-08-43: out-of-range indices answer -1, never index out of bounds.
    assert_eq!(ModernCollectionBasePanel::get_group_information_from_item_index(&panel, 5), (-1, -1, -1));
    assert_eq!(ModernCollectionBasePanel::get_group_information_from_item_index(&panel, -1), (-1, -1, -1));
    assert_eq!(ModernCollectionBasePanel::get_group_information_from_group_index(&panel, 3), (-1, -1));
    assert_eq!(ModernCollectionBasePanel::get_group_information_from_group_index(&panel, -1), (-1, -1));
    assert_eq!(ModernCollectionBasePanel::get_last_element_in_layout(&panel), (4, ElementType::ItemContainer));
    assert_eq!(
        ModernCollectionBasePanel::get_group(&panel, 2).map(|group| (group.start, group.count)),
        Some((2, 3))
    );

    // HidesIfEmpty: the layout skips the empty group (GetTotalLayoutGroupCount).
    GroupStyle::set_hides_if_empty(&style, true).expect("HidesIfEmpty");
    UIElement::invalidate_measure(&panel);
    settle(&root);
    assert_eq!(ModernCollectionBasePanel::total_group_count(&panel), 2, "two layout groups");
    assert_eq!(ModernCollectionBasePanel::get_group_information_from_item_index(&panel, 2), (2, 0, 3));

    // A group gaining an item: the cache follows the source.
    ItemCollection::append(&group_items[1], text("b1"));
    settle(&root);
    let starts: Vec<(i32, i32)> =
        (0..3).map(|group| ModernCollectionBasePanel::get_group_information_from_group_index(&panel, group)).collect();
    assert_eq!(starts, vec![(0, 2), (2, 1), (3, 3)]);
    assert_eq!(ModernCollectionBasePanel::get_group_information_from_item_index(&panel, 2), (1, 0, 1));
    assert_eq!(ModernCollectionBasePanel::total_group_count(&panel), 3, "no empty group left to hide");
}

/// `StackingLayoutStrategyImpl::EstimateGroupedExtent` and
/// `WrappingLayoutStrategyImpl::EstimateGroupedExtent`/`EnsureGroupCache`: grouped estimation
/// adds every group's header to the items' extent.
#[test]
fn grouped_extent_includes_headers() {
    use uno_element::virtualization::layout_strategy_base::{
        EstimationReference, GroupHeaderStrategy, LayoutDataInfo,
    };
    use uno_element::virtualization::stacking_layout_strategy_impl::StackingLayoutStrategyImpl;
    use uno_element::virtualization::wrapping_layout_strategy_impl::WrappingLayoutStrategyImpl;
    use uno_types::RectF;

    // Groups of 2, 0 and 3 items.
    let data_info = LayoutDataInfo {
        total_item_count: 5,
        layout_groups: vec![(0, 2), (2, 0), (2, 3)],
    };
    let window = RectF { x: 0.0, y: 0.0, width: 200.0, height: 300.0 };
    let header = EstimationReference {
        element_index: 0,
        element_bounds: RectF { x: 0.0, y: 0.0, width: 200.0, height: 40.0 },
    };

    // Stacking: 30 px containers, 40 px inline headers.
    let mut stacking = StackingLayoutStrategyImpl::new();
    stacking.base.set_virtualization_direction(Orientation::Vertical);
    stacking.base.set_group_header_strategy(GroupHeaderStrategy::Inline);
    stacking.data_info = data_info.clone();
    stacking.register_special_header_size(0, SizeF { width: 200.0, height: 40.0 });
    stacking.register_special_container_size(0, SizeF { width: 200.0, height: 30.0 });
    let container = EstimationReference {
        element_index: 1,
        element_bounds: RectF { x: 0.0, y: 70.0, width: 200.0, height: 30.0 },
    };
    // End of group 0 at 100, then 2 groups averaging 1.5 items: 2 * (45 + 40) = 170.
    assert_eq!(stacking.estimate_panel_extent(header, container, window).height, 270.0);
    assert_eq!(
        stacking.estimate_panel_extent(header, EstimationReference::default(), window).height,
        270.0,
        "from the header alone: 0 + 2 * 30 + 40"
    );
    stacking.base.set_group_header_strategy(GroupHeaderStrategy::None);
    assert_eq!(
        stacking.estimate_panel_extent(header, container, window).height,
        190.0,
        "non-grouped: no header extent"
    );

    // Wrapping: 100x30 cells, two per row, 40 px inline headers.
    let mut wrapping = WrappingLayoutStrategyImpl::new();
    wrapping.base.set_virtualization_direction(Orientation::Vertical);
    wrapping.base.set_group_header_strategy(GroupHeaderStrategy::Inline);
    wrapping.data_info = data_info;
    wrapping.set_item_width(100.0);
    wrapping.set_item_height(30.0);
    wrapping.register_special_header_size(0, SizeF { width: 200.0, height: 40.0 });
    // (30 + 40) + (0 + 40) + (60 + 40): three headers on top of three rows.
    let extent = wrapping.estimate_panel_extent(header, EstimationReference::default(), window);
    assert_eq!(extent.height, 210.0);
    assert_eq!(extent.width, 200.0);
    // The realized header sits 10 px lower than the estimate: the extent follows it.
    let moved = EstimationReference {
        element_bounds: RectF { y: 10.0, ..header.element_bounds },
        ..header
    };
    assert_eq!(wrapping.estimate_panel_extent(moved, EstimationReference::default(), window).height, 220.0);
    // T-08-43: an invalid header reference estimates from the cache alone.
    assert_eq!(
        wrapping.estimate_panel_extent(EstimationReference::default(), EstimationReference::default(), window).height,
        210.0
    );
    wrapping.base.set_group_header_strategy(GroupHeaderStrategy::None);
    assert_eq!(
        wrapping.estimate_panel_extent(header, EstimationReference::default(), window).height,
        90.0,
        "non-grouped: three rows of cells only"
    );
}

/// A list that was visible and is then scrolled out by an outer scroller keeps the containers its
/// own ScrollViewer shows (`CalculateVisibleWindowFromScrollData`,
/// ModernCollectionBasePanel_WindowManagement_Partial.cpp:90-132: no outer scroller takes part).
#[test]
fn a_list_scrolled_out_by_an_outer_scroller_keeps_its_containers() {
    // Its window is gone before the next one exists: a thread has one `DispatcherQueue`.
    let expected = {
        let (_root, _sv, control, panel) = stack_panel_in_scroll_viewer(1000, 0.0);
        realized_indices(&control, &panel)
    };
    assert_eq!(expected.first(), Some(&0));

    let panel = ItemsStackPanel::create();
    set_f64(&panel, PROP_ITEMSSTACKPANEL_CACHELENGTH, 0.0);
    let control = items_control(1000, &panel);
    let list = scroll_viewer(200.0, 300.0, &control);
    let spacer = Border::create();
    set_f64(&spacer, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    let page = StackPanel::create();
    support::append_child(&page, &list);
    support::append_child(&page, &spacer);
    let outer = scroll_viewer(200.0, 300.0, &page);
    let root = load(&outer);
    assert_eq!(realized_indices(&control, &panel), expected, "in view");

    // Partly out, wholly out, and back.
    for offset in [150.0, 450.0, 150.0, 0.0] {
        ScrollViewer::change_view_with_animation(&outer, None, Some(offset), None, true).expect("ChangeView");
        settle(&root);
        assert_eq!(ScrollViewer::vertical_offset(&outer), offset);
        assert_eq!(realized_indices(&control, &panel), expected, "page at {offset}");
        for index in &expected {
            assert_eq!(slot_of(&control, *index as u32).1, (f64::from(*index) * ITEM_HEIGHT) as f32, "page at {offset}");
        }
    }
}
