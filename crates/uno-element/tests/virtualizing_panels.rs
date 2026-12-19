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
