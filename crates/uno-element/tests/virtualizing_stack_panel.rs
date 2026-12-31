//! `VirtualizingStackPanel` and `OrientedVirtualizingPanel` (LAYT-03): the legacy
//! ItemContainerGenerator-driven virtualizing path (D-09). Uno has only the
//! `ComputeLayoutBoundary` stub (`VirtualizingStackPanel.mux.partial.cs`), so these tests are
//! written from WinUI's `VirtualizingStackPanel_Partial.cpp` and
//! `OrientedVirtualizingPanel_Partial.cpp` at 14364e6c.
//!
//! The touch tests (13-01) read the place of an item in the window: a list that scrolls by items
//! still moves by the pixels of the finger (`ScrollViewer::ScrollByPixelDelta`).

mod support;

use std::rc::Rc;

use uno_base::Strong;
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    ContentPresenter, Control, ControlTemplate, DataTemplate, Grid, ItemCollection, ItemsControl,
    ItemsPanelTemplate, ItemsPresenter, OrientedVirtualizingPanel, ScrollContentPresenter, StackPanel,
    TemplateContext, TemplateFactory, TextBlock, UIElement, VirtualizingStackPanel, window_input,
};
use uno_element::selectors::list_box::ListBox;
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
    PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_VERTICALSCROLLMODE,
    PROP_STACKPANEL_ORIENTATION, PROP_VIRTUALIZINGSTACKPANEL_ORIENTATION, TYPE_LISTBOX,
    TYPE_LISTBOXITEM, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, Value};
use uno_styling::{Setter, SetterBaseCollection, Style};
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

/// Every realized container shows the item at its index and stacks at `index x 30`.
fn assert_realized_consistent(control: &DependencyObject, context: &str) {
    let items = ItemsControl::items(control);
    let count = ItemCollection::size(&items) as i32;
    for index in 0..count {
        if let Some(container) = ItemsControl::container_from_index(control, index as u32) {
            assert_eq!(
                ContentPresenter::content(&container),
                ItemCollection::get_at(&items, index as u32).expect("item"),
                "{context}: container {index} shows item {index}"
            );
            assert_eq!(ItemsControl::index_from_container(control, &container), index, "{context}");
        }
    }
}

/// `LineDown`/`LineUp`/`PageDown`/`PageUp`/`SetVerticalOffset` on the panel's `IScrollInfo`
/// move the logical (item) offset (`OrientedVirtualizingPanel_Partial.cpp:101-220`,
/// `:363-454`); `MakeVisible` returns an empty rect (`:484-504`). The ScrollViewer follows.
#[test]
fn logical_scrolling_methods_move_the_item_offset() {
    let (root, sv, _control, panel) = vsp_in_scroll_viewer(1000, 0);
    assert_eq!(OrientedVirtualizingPanel::vertical_offset(&panel), 0.0);
    assert_eq!(OrientedVirtualizingPanel::viewport_height(&panel), 10.0);
    assert_eq!(OrientedVirtualizingPanel::extent_height(&panel), 1000.0);

    // One line is 16 px; items are 30 px, so LineDown advances 16 / 30 of an item.
    OrientedVirtualizingPanel::line_down(&panel);
    settle(&root);
    assert!((OrientedVirtualizingPanel::vertical_offset(&panel) - 16.0 / 30.0).abs() < 1e-6);
    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 0, "still on item 0");

    OrientedVirtualizingPanel::line_up(&panel);
    settle(&root);
    assert!(OrientedVirtualizingPanel::vertical_offset(&panel).abs() < 1e-6, "back to the top");

    OrientedVirtualizingPanel::set_vertical_offset(&panel, 100.0);
    settle(&root);
    assert_eq!(OrientedVirtualizingPanel::vertical_offset(&panel), 100.0);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 100.0, "the ScrollViewer follows the panel");
    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 100);
    assert_eq!(OrientedVirtualizingPanel::last_visible_index(&panel), 109);
    assert_realized_consistent(&_control, "at offset 100");

    // PageDown moves one viewport (10 items).
    OrientedVirtualizingPanel::page_down(&panel);
    settle(&root);
    assert_eq!(OrientedVirtualizingPanel::vertical_offset(&panel), 110.0);
    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 110);
    assert_eq!(OrientedVirtualizingPanel::last_visible_index(&panel), 119);
    OrientedVirtualizingPanel::page_up(&panel);
    settle(&root);
    assert_eq!(OrientedVirtualizingPanel::vertical_offset(&panel), 100.0);

    let container = ItemsControl::container_from_index(&_control, 100).expect("item 100");
    assert_eq!(
        OrientedVirtualizingPanel::make_visible(&panel, &container, uno_types::RectF::default()),
        uno_types::RectF::default(),
        "MakeVisible is not supported by OVP"
    );
}

/// Scrolling through the ScrollViewer's `ChangeView` moves the realization window in Standard
/// mode: the visible items, the precache trail before/after and the arranged slots follow the
/// logical offset (`VirtualizingStackPanel::MeasureOverride`/`ArrangeOverride`).
#[test]
fn scrolling_moves_the_window_in_standard_mode() {
    let (root, sv, control, panel) = vsp_in_scroll_viewer(1000, 0);
    for step in 1..=5 {
        let offset = f64::from(step) * 100.0;
        ScrollViewer::change_view_with_animation(&sv, None, Some(offset), None, true).expect("ChangeView");
        settle(&root);
        assert_eq!(ScrollViewer::vertical_offset(&sv), offset, "step {step}");
        assert_eq!(panel_vertical_offset(&panel), offset, "step {step}");
        let first = step * 100;
        assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), first, "step {step}");
        assert_eq!(OrientedVirtualizingPanel::last_visible_index(&panel), first + 9, "step {step}");
        assert!(ItemsControl::container_from_index(&control, first as u32).is_some());
        assert!(ItemsControl::container_from_index(&control, (first + 9) as u32).is_some());
        assert!(ItemsControl::container_from_index(&control, (first + 40) as u32).is_none());
        assert_realized_consistent(&control, &format!("step {step}"));
        let container = ItemsControl::container_from_index(&control, first as u32).expect("first visible");
        assert_eq!(
            uno_element::UIElement::layout_slot(&container).map(|slot| slot.y),
            Some(offset as f32 * 30.0),
            "step {step}: item {first} arranges at {first} x 30"
        );
    }
}

fn panel_vertical_offset(panel: &DependencyObject) -> f64 {
    OrientedVirtualizingPanel::vertical_offset(panel)
}

/// Recycling mode reuses containers as it scrolls: the realized window follows the offset,
/// and the distinct containers ever used stay bounded by the largest window (WinUI
/// `CleanupRange` calls `Generator.Recycle`, `InsertRecycledContainer` reuses the recycled
/// containers).
#[test]
fn recycling_mode_scrolls_and_reuses_containers() {
    let (root, sv, control, panel) = vsp_in_scroll_viewer(1000, 1);
    assert_eq!(OrientedVirtualizingPanel::virtualization_mode(&panel), 1, "Recycling");
    assert!(VirtualizingStackPanel::is_virtualizing(&panel));
    let mut distinct = std::collections::HashSet::new();
    let mut max_realized = 0u32;
    let scrollable = ScrollViewer::scrollable_height(&sv);
    assert_eq!(scrollable, 990.0);
    for step in 0..=30 {
        if step > 0 {
            let offset = scrollable * f64::from(step) / 30.0;
            ScrollViewer::change_view_with_animation(&sv, None, Some(offset), None, true).expect("ChangeView");
            settle(&root);
            assert_eq!(ScrollViewer::vertical_offset(&sv), offset, "step {step}");
        }
        let first = OrientedVirtualizingPanel::first_visible_index(&panel);
        let last = OrientedVirtualizingPanel::last_visible_index(&panel);
        assert_eq!(last - first, 9, "step {step}: 10 visible items");
        assert_realized_consistent(&control, &format!("step {step}"));
        let realized = OrientedVirtualizingPanel::realized_container_count(&panel);
        max_realized = max_realized.max(realized);
        for index in 0..1000u32 {
            if let Some(container) = ItemsControl::container_from_index(&control, index) {
                distinct.insert(std::ptr::from_ref::<DependencyObject>(&container).addr());
            }
        }
        assert!(
            children_count(&panel) <= max_realized + 2,
            "step {step}: the panel holds the realized window, not one container per item ({} children, {max_realized} realized)",
            children_count(&panel)
        );
    }
    assert_eq!(panel_last_visible_index(&panel), 999, "scrolled to the end");
    assert!(
        distinct.len() <= max_realized as usize + 1,
        "{} distinct containers for a window of {max_realized}: containers are reused",
        distinct.len()
    );
    assert!(
        distinct.len() < 100,
        "1,000 items reused a bounded pool of containers ({} distinct)",
        distinct.len()
    );
}

fn panel_last_visible_index(panel: &DependencyObject) -> i32 {
    OrientedVirtualizingPanel::last_visible_index(panel)
}

/// `CleanUpVirtualizedItemEvent`: a handler that sets `Cancel` keeps the container realized
/// (`NotifyCleanupItem`, `OrientedVirtualizingPanel_Partial.cpp:2489-2512`); without it the
/// container is recycled.
#[test]
fn cancelling_cleanup_keeps_the_container() {
    let (root, sv, control, panel) = vsp_in_scroll_viewer(1000, 1);
    let old = ItemsControl::container_from_index(&control, 3).expect("item 3 realized at the top");

    // Scroll far enough that item 3 leaves the 200 px precache window before the visible start.
    ScrollViewer::change_view_with_animation(&sv, None, Some(200.0), None, true).expect("ChangeView");
    settle(&root);
    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 200);
    assert!(
        ItemsControl::container_from_index(&control, 3).is_none()
            || ItemsControl::index_from_container(&control, &old) != 3,
        "item 3 is recycled and its container reused"
    );

    // Now cancel cleanup for every item and scroll: the container is kept.
    let mut cancel_cleanup = |_ctx: *mut std::ffi::c_void,
                              _sender: &DependencyObject,
                              args: &mut uno_props::events::RoutedEventArgs| {
        if let Some(payload) = args.payload_mut::<uno_element::CleanUpVirtualizedItemEventArgs>() {
            payload.cancel = true;
        }
    };
    // The closure above cannot be an `extern "C"` fn; register a real handler below.
    let _ = &mut cancel_cleanup;
    CLEANUP_CANCEL.with(|flag| flag.set(true));
    CLEANUP_EVENTS.with(|count| count.set(0));
    uno_element::UIElement::add_handler(
        &panel,
        uno_props::events::EventIndex(uno_meta::tables::EVENT_VIRTUALIZINGSTACKPANEL_CLEANUPVIRTUALIZEDITEMEVENT),
        cancel_cleanup_handler,
        std::ptr::null_mut(),
        None,
        false,
    );
    ScrollViewer::change_view_with_animation(&sv, None, Some(0.0), None, true).expect("ChangeView");
    settle(&root);
    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 0);
    // Scroll away again: cleanup runs for item 3 but is cancelled, so it stays realized.
    scroll_viewer_to(&sv, 200.0);
    settle(&root);
    assert!(CLEANUP_EVENTS.with(std::cell::Cell::get) > 0, "CleanUpVirtualizedItemEvent fired");
    let kept = ItemsControl::container_from_index(&control, 3).expect("cancelled cleanup keeps the container");
    assert_eq!(ContentPresenter::content(&kept), text("item 3"));
}

fn scroll_viewer_to(sv: &DependencyObject, offset: f64) {
    ScrollViewer::change_view_with_animation(sv, None, Some(offset), None, true).expect("ChangeView");
}

thread_local! {
    static CLEANUP_CANCEL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CLEANUP_EVENTS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

extern "C" fn cancel_cleanup_handler(
    _ctx: *mut std::ffi::c_void,
    _sender: &DependencyObject,
    args: &mut uno_props::events::RoutedEventArgs,
) {
    CLEANUP_EVENTS.with(|count| count.set(count.get() + 1));
    if CLEANUP_CANCEL.with(std::cell::Cell::get)
        && let Some(payload) = args.payload_mut::<uno_element::CleanUpVirtualizedItemEventArgs>()
    {
        payload.cancel = true;
    }
}

/// `<DataTemplate><TextBlock Width="40" Height="30"/></DataTemplate>`.
fn sized_item_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    set_f64(&block, PROP_FRAMEWORKELEMENT_HEIGHT, ITEM_HEIGHT);
    block
}

/// `Orientation="Horizontal"`: the same logical scrolling along X. 1,000 items of 40 px in a
/// 300 px wide ScrollViewer have an extent of 1,000 items, a viewport of 7.5 items (300 / 40),
/// and scrolling to logical offset 100 puts item 100 at the left edge.
#[test]
fn horizontal_orientation_scrolls_logically_along_x() {
    let panel = VirtualizingStackPanel::create();
    set(&panel, PROP_VIRTUALIZINGSTACKPANEL_ORIENTATION, Value::Enum(1));
    let control = items_control(1000, &panel);
    VirtualizingStackPanel::set_virtualization_mode(&control, 0);
    ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(sized_item_template))))
        .expect("ItemTemplate");
    let sv = scroll_viewer(300.0, 200.0, &control);
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1)); // Auto
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1)); // Enabled
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(0)); // Disabled
    set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(0)); // Disabled
    let root = load(&sv);

    assert_eq!(VirtualizingStackPanel::orientation(&panel), uno_element::virtualization::layout_strategy_base::Orientation::Horizontal);
    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 0);
    assert_eq!(OrientedVirtualizingPanel::last_visible_index(&panel), 7);
    assert_eq!(OrientedVirtualizingPanel::extent_width(&panel), 1000.0, "extent in items along X");
    assert!((OrientedVirtualizingPanel::viewport_width(&panel) - 7.5).abs() < 1e-6, "300 / 40 items");
    assert_eq!(OrientedVirtualizingPanel::extent_height(&panel), 200.0, "non-virtualizing axis in pixels");
    assert!((ScrollViewer::scrollable_width(&sv) - 992.5).abs() < 1e-6);

    ScrollViewer::change_view_with_animation(&sv, Some(100.0), None, None, true).expect("ChangeView");
    settle(&root);
    assert_eq!(ScrollViewer::horizontal_offset(&sv), 100.0);
    assert_eq!(OrientedVirtualizingPanel::horizontal_offset(&panel), 100.0);
    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 100);
    assert_eq!(OrientedVirtualizingPanel::last_visible_index(&panel), 107);
    assert_realized_consistent(&control, "horizontal at offset 100");
    let container = ItemsControl::container_from_index(&control, 100).expect("item 100");
    assert_eq!(
        uno_element::UIElement::layout_slot(&container).map(|slot| slot.x),
        Some(4000.0),
        "item 100 arranges at 100 x 40"
    );
    assert!(ItemsControl::container_from_index(&control, 200).is_none());
    assert_eq!(OrientedVirtualizingPanel::vertical_offset(&panel), 0.0);
}

/// Unlimited space along the panel's axis: the viewport is infinite, and the coerced offset stays 0
/// (`OrientedVirtualizingPanel_Partial.cpp:1235-1237`), so the panel is as large as its items.
#[test]
fn unlimited_space_gives_the_size_of_the_items() {
    let measured = [false, true].map(|horizontal| {
        let panel = VirtualizingStackPanel::create();
        let control = items_control(3, &panel);
        ItemsControl::set_item_template(&control, Some(&DataTemplate::create(TemplateFactory::new(sized_item_template))))
            .expect("ItemTemplate");
        let stack = StackPanel::create();
        let sv = if horizontal {
            set(&panel, PROP_VIRTUALIZINGSTACKPANEL_ORIENTATION, Value::Enum(1));
            set(&stack, PROP_STACKPANEL_ORIENTATION, Value::Enum(1));
            let sv = scroll_viewer(f64::NAN, 200.0, &control);
            set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1)); // Auto
            set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1)); // Enabled
            set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, Value::Enum(0)); // Disabled
            set(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, Value::Enum(0)); // Disabled
            sv
        } else {
            scroll_viewer(200.0, f64::NAN, &control)
        };
        support::append_child(&stack, &sv);
        let _root = load(&stack);

        let desired = uno_element::UIElement::desired_size(&panel);
        (
            if horizontal { desired.width } else { desired.height },
            OrientedVirtualizingPanel::horizontal_offset(&panel),
            OrientedVirtualizingPanel::vertical_offset(&panel),
        )
    });
    assert_eq!(measured, [(90.0, 0.0, 0.0), (120.0, 0.0, 0.0)], "size and offsets, vertical and horizontal");
}

// --- Collection changes, layout boundary and BringIndexIntoView (07-29 Task 3) ------------

/// Inserts, removes, replaces and resets while virtualised keep the realised containers
/// consistent with the items (`OrientedVirtualizingPanel_Partial.cpp` `OnItemsChanged`,
/// `OnItemsAdd`, `OnItemsRemove`, `OnItemsReplace`, `RemoveChildRange`).
#[test]
fn collection_changes_while_virtualised_keep_the_window_consistent() {
    let (root, sv, control, panel) = vsp_in_scroll_viewer(1000, 0);
    ScrollViewer::change_view_with_animation(&sv, None, Some(100.0), None, true).expect("ChangeView");
    settle(&root);
    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 100);
    let items = ItemsControl::items(&control);

    // Insert before the realised range: the offset stays and the items shift down by one.
    ItemCollection::insert_at(&items, 0, text("new 0")).expect("insert");
    settle(&root);
    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 100);
    let top = ItemsControl::container_from_index(&control, 100).expect("realized");
    assert_eq!(ContentPresenter::content(&top), text("item 99"), "the content shifted under the viewport");
    assert_realized_consistent(&control, "after the insert before the range");

    // Insert inside the realised range.
    ItemCollection::insert_at(&items, 105, text("inserted")).expect("insert");
    settle(&root);
    let inserted = ItemsControl::container_from_index(&control, 105).expect("inserted realized");
    assert_eq!(ContentPresenter::content(&inserted), text("inserted"));
    assert_realized_consistent(&control, "after the insert inside the range");

    // Remove inside the realised range.
    let removed = ItemsControl::container_from_index(&control, 105).expect("item 105");
    ItemCollection::remove_at(&items, 105).expect("remove");
    settle(&root);
    assert_ne!(ItemsControl::index_from_container(&control, &removed), 105, "the removed container is unlinked");
    let next = ItemsControl::container_from_index(&control, 105).expect("realized");
    assert_eq!(ContentPresenter::content(&next), text("item 104"), "the items after the removed one shifted up");
    assert_realized_consistent(&control, "after the remove inside the range");

    // Replace a realised item: the new container takes the slot and the old one is unlinked.
    let old = ItemsControl::container_from_index(&control, 105).expect("item 105");
    ItemCollection::set_at(&items, 105, text("replaced")).expect("replace");
    settle(&root);
    let new = ItemsControl::container_from_index(&control, 105).expect("replaced realized");
    assert!(!new.ptr_eq(&old), "a new container, not new content");
    assert_eq!(ContentPresenter::content(&new), text("replaced"));
    assert_eq!(ItemsControl::index_from_container(&control, &old), -1);
    assert_realized_consistent(&control, "after the replace");

    // Reset: the children clear and the window regenerates from the offset over the new items.
    ItemCollection::replace_all(&items, (0..1000).map(|n| text(&format!("other {n}"))).collect());
    settle(&root);
    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 100);
    let top = ItemsControl::container_from_index(&control, 100).expect("realized");
    assert_eq!(ContentPresenter::content(&top), text("other 100"));
    assert_realized_consistent(&control, "after the reset");
    assert_eq!(
        OrientedVirtualizingPanel::realized_container_count(&panel),
        OrientedVirtualizingPanel::visible_count(&panel) as u32
            + OrientedVirtualizingPanel::before_trail(&panel) as u32,
        "no container leaks across the changes"
    );
}

/// `ComputeLayoutBoundary` (`VirtualizingStackPanel_Partial.cpp:1873-1906`) against Uno's
/// `VirtualizingStackPanel.mux.partial.cs`: identical (horizontal: left = index 0, right = last,
/// top/bottom true; vertical: top = index 0, bottom = last, left/right true).
#[test]
fn compute_layout_boundary_matches_uno() {
    // Horizontal: items are columns.
    assert_eq!(VirtualizingStackPanel::compute_layout_boundary(0, 5, true), (true, true, false, true));
    assert_eq!(VirtualizingStackPanel::compute_layout_boundary(2, 5, true), (false, true, false, true));
    assert_eq!(VirtualizingStackPanel::compute_layout_boundary(4, 5, true), (false, true, true, true));
    // Vertical: items are rows.
    assert_eq!(VirtualizingStackPanel::compute_layout_boundary(0, 5, false), (true, true, true, false));
    assert_eq!(VirtualizingStackPanel::compute_layout_boundary(2, 5, false), (true, false, true, false));
    assert_eq!(VirtualizingStackPanel::compute_layout_boundary(4, 5, false), (true, false, true, true));

    // IsLayoutBoundary reads the panel's item count (1,000) and physical orientation.
    let (_root, _sv, _control, panel) = vsp_in_scroll_viewer(1000, 0);
    assert_eq!(VirtualizingStackPanel::is_layout_boundary(&panel, 0), (true, true, true, false));
    assert_eq!(VirtualizingStackPanel::is_layout_boundary(&panel, 999), (true, false, true, true));
    assert_eq!(VirtualizingStackPanel::is_layout_boundary(&panel, 500), (true, false, true, false));
}

/// `BringIndexIntoView` (`VirtualizingPanel_Partial.cpp:249-253`) -> VSP `ScrollIntoView`
/// (`VirtualizingStackPanel_Partial.cpp:2044-2289`): scrolling to an unrealized index estimates
/// the offset, measures backwards from the index (`CorrectOffsetForScrollIntoView`) so its
/// bottom edge sits at the viewport's bottom.
#[test]
fn bring_index_into_view_scrolls_the_index_into_view() {
    let (root, sv, control, panel) = vsp_in_scroll_viewer(1000, 0);
    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 0);
    assert!(ItemsControl::container_from_index(&control, 200).is_none());

    uno_element::VirtualizingPanel::bring_index_into_view(&panel, 200);
    settle(&root);
    assert_eq!(OrientedVirtualizingPanel::first_visible_index(&panel), 191, "10 items end at item 200");
    assert_eq!(OrientedVirtualizingPanel::last_visible_index(&panel), 200);
    assert_eq!(ScrollViewer::vertical_offset(&sv), 191.0);
    let target = ItemsControl::container_from_index(&control, 200).expect("item 200 realized");
    assert_eq!(
        uno_element::UIElement::layout_slot(&target).map(|slot| slot.y),
        Some(6000.0),
        "item 200 arranges at 200 x 30"
    );
    assert_realized_consistent(&control, "after BringIndexIntoView");
}

/// `GetInsertionIndex`/`GetClosestElementInfo` (`VirtualizingStackPanel_Partial.cpp:1807-2040`)
/// map a point in the viewport to the item under it, honouring the logical offset and the
/// fractional offset of the first visible item.
#[test]
fn insertion_index_follows_the_logical_offset() {
    let (root, sv, control, panel) = vsp_in_scroll_viewer(1000, 0);
    assert_eq!(
        VirtualizingStackPanel::get_insertion_index(&panel, uno_types::PointF { x: 10.0, y: 0.0 }),
        0
    );
    assert_eq!(
        VirtualizingStackPanel::get_closest_element_info(&panel, uno_types::PointF { x: 10.0, y: 45.0 }),
        1
    );
    // A point past the last visible item gives the insertion slot after it.
    assert_eq!(
        VirtualizingStackPanel::get_insertion_index(&panel, uno_types::PointF { x: 10.0, y: 295.0 }),
        10
    );

    ScrollViewer::change_view_with_animation(&sv, None, Some(100.0), None, true).expect("ChangeView");
    settle(&root);
    assert_eq!(
        VirtualizingStackPanel::get_closest_element_info(&panel, uno_types::PointF { x: 10.0, y: 5.0 }),
        100,
        "the viewport's top is item 100"
    );
    // The point is in the panel's coordinate space: item 100 arranges at 100 x 30 = 3000 px.
    assert_eq!(
        VirtualizingStackPanel::get_insertion_index(&panel, uno_types::PointF { x: 10.0, y: 3065.0 }),
        102
    );
    let _ = control;
}

// ---- Touch (13-01) ----

/// The start distance of a pan: these pixels are absorbed (`tracer_touch_drag_…` in
/// `scroll_viewer.rs`).
const START_DISTANCE: f64 = 10.0;

/// The Fluent shape: a ScrollViewer around the ItemsPresenter.
fn list_box_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let sv = ScrollViewer::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(scroll_viewer_template));
    Control::set_template(&sv, Some(&template)).expect("template");
    uno_element::ContentControl::set_content(&sv, Value::Object(ItemsPresenter::create())).expect("content");
    cx.register_name("ScrollViewer", &sv).expect("ScrollViewer");
    sv
}

/// A `ListBox` of `width` x `height` on a `VirtualizingStackPanel`, as the default style makes it.
struct List {
    list: Strong<DependencyObject>,
    panel: Strong<DependencyObject>,
}

impl List {
    fn new(items: Vec<Value>, (width, height): (f64, f64), horizontal: bool) -> List {
        let panel = VirtualizingStackPanel::create();
        set(&panel, PROP_VIRTUALIZINGSTACKPANEL_ORIENTATION, Value::Enum(i64::from(horizontal)));
        let list = ListBox::create();
        let template =
            ControlTemplate::create_for_target(TypeIndex(TYPE_LISTBOX), TemplateFactory::new(list_box_template));
        Control::set_template(&list, Some(&template)).expect("template");
        ItemsControl::set_items_panel(
            &list,
            Some(&ItemsPanelTemplate::create(TemplateFactory::with_context(the_prepared, Rc::new(panel.clone())))),
        )
        .expect("ItemsPanel");
        let collection = ItemsControl::items(&list);
        for item in items {
            ItemCollection::append(&collection, item);
        }
        set_f64(&list, PROP_FRAMEWORKELEMENT_WIDTH, width);
        set_f64(&list, PROP_FRAMEWORKELEMENT_HEIGHT, height);
        align_top_left(&list);
        List { list, panel }
    }

    /// `count` strings, each in a `ListBoxItem` that the style makes 30 px high.
    fn of_strings(count: usize) -> List {
        let list = List::new((0..count).map(|index| text(&format!("item {index}"))).collect(), (200.0, 300.0), false);
        let style = Style::create_for_target(TypeIndex(TYPE_LISTBOXITEM));
        let setter = Setter::create_with(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(ITEM_HEIGHT));
        SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
        ItemsControl::set_item_container_style(&list.list, Some(&style)).expect("ItemContainerStyle");
        list
    }

    /// The ScrollViewer of the template.
    fn sv(&self) -> Strong<DependencyObject> {
        Control::template_root(&self.list).expect("ScrollViewer")
    }

    /// Where item `index` stands in the window.
    fn item(&self, index: u32) -> (f64, f64) {
        let container = ItemsControl::container_from_index(&self.list, index).unwrap_or_else(|| {
            let offset = ScrollViewer::vertical_offset(&self.sv());
            panic!("item {index} is out of sight: the list stands at offset {offset}")
        });
        place(&container)
    }

    fn scroll_to(&self, root: &support::TestRoot, offset: f64) {
        let sv = self.sv();
        if VirtualizingStackPanel::orientation(&self.panel) == uno_element::virtualization::layout_strategy_base::Orientation::Horizontal {
            ScrollViewer::change_view_with_animation(&sv, Some(offset), None, None, true).expect("ChangeView");
        } else {
            ScrollViewer::change_view_with_animation(&sv, None, Some(offset), None, true).expect("ChangeView");
        }
        settle(root);
    }
}

/// Where the top left corner of `element` stands in the window.
fn place(element: &Strong<DependencyObject>) -> (f64, f64) {
    let matrix = UIElement::transform_to_visual(element, None);
    (matrix.offset_x, matrix.offset_y)
}

fn assert_moved(from: (f64, f64), to: (f64, f64), by: (f64, f64), what: &str) {
    let moved = (to.0 - from.0, to.1 - from.1);
    assert!(
        (moved.0 - by.0).abs() <= 0.5 && (moved.1 - by.1).abs() <= 0.5,
        "{what}: moved by {moved:?} px, the finger by {by:?}"
    );
}

/// One finger on the window. It lifts slowly, so nothing coasts, unless a test sets `step_ms`.
struct Finger<'a> {
    root: &'a support::TestRoot,
    x: f64,
    y: f64,
    ts_ms: f64,
    step_ms: f64,
}

impl Finger<'_> {
    /// Puts the finger down and passes the start distance of a pan in the direction `(x, y)`.
    fn pan(root: &support::TestRoot, (x, y): (f64, f64), (dx, dy): (f64, f64)) -> Finger<'_> {
        let mut finger = Finger { root, x, y, ts_ms: 1000.0, step_ms: 100.0 };
        finger.send(InputKind::PointerDown);
        finger.moves(dx * START_DISTANCE, dy * START_DISTANCE);
        settle(root);
        finger
    }

    fn send(&self, kind: InputKind) {
        let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
        if kind != InputKind::PointerUp {
            flags |= UNO_INPUT_FLAG_IN_CONTACT;
        }
        let event = InputEvent::new(kind, (self.ts_ms * 1_000_000.0) as u64)
            .with_pointer(1, PointerDeviceKind::Touch, self.x, self.y)
            .with_flags(flags);
        let event = if kind == InputKind::PointerUp { event } else { event.with_pressure(1.0) };
        window_input(&self.root.content_root(), &event).expect("input");
    }

    fn step(&mut self, kind: InputKind, dx: f64, dy: f64) {
        self.x += dx;
        self.y += dy;
        self.ts_ms += self.step_ms;
        self.send(kind);
    }

    /// Moves without a layout.
    fn moves(&mut self, dx: f64, dy: f64) {
        self.step(InputKind::PointerMove, dx, dy);
    }

    /// Lifts after a last movement, without a layout.
    fn lifts(mut self, dx: f64, dy: f64) {
        self.step(InputKind::PointerUp, dx, dy);
    }
}

/// Task 1 (D-01, D-94): 30 px of finger are 30 px of content, at the start, in the middle and at
/// the end of 1000 items (`ScrollViewer::ScrollByPixelDelta`, ScrollViewer_Partial.cpp:6126).
#[test]
fn a_finger_moves_a_long_list_by_its_own_distance() {
    let list = List::of_strings(1000);
    let root = load(&list.list);
    assert!(VirtualizingStackPanel::is_virtualizing(&list.panel));
    assert_eq!(ScrollViewer::scrollable_height(&list.sv()), 990.0, "the offset counts items");
    let cases: [(f64, u32, f64); 5] =
        [(0.0, 5, -30.0), (500.0, 505, -30.0), (500.0, 505, 30.0), (989.0, 995, -30.0), (990.0, 995, 30.0)];
    for (offset, item, dy) in cases {
        list.scroll_to(&root, offset);
        let mut finger = Finger::pan(&root, (100.0, 150.0), (0.0, dy.signum()));
        let before = list.item(item);
        finger.moves(0.0, dy);
        settle(&root);
        assert_moved(before, list.item(item), (0.0, dy), &format!("from offset {offset}"));
        finger.lifts(0.0, 0.0);
        settle(&root);
        assert_moved(before, list.item(item), (0.0, dy), &format!("from offset {offset}, after the release"));
    }
}

#[test]
fn many_small_moves_add_up_to_the_distance_of_the_finger() {
    let list = List::of_strings(1000);
    let root = load(&list.list);
    list.scroll_to(&root, 100.0);
    let mut finger = Finger::pan(&root, (100.0, 200.0), (0.0, -1.0));
    let before = list.item(105);
    for _ in 0..10 {
        finger.moves(0.0, -3.0);
        settle(&root);
    }
    assert_moved(before, list.item(105), (0.0, -30.0), "ten moves of 3 px");
    for _ in 0..3 {
        finger.moves(0.0, -20.0);
    }
    settle(&root);
    assert_moved(before, list.item(105), (0.0, -90.0), "three moves of 20 px without a layout in between");
}

/// The release carries a last movement of its own; nothing coasts after it until 13-03.
#[test]
fn the_release_moves_a_long_list_by_its_last_part() {
    let list = List::of_strings(1000);
    let root = load(&list.list);
    let mut finger = Finger::pan(&root, (100.0, 250.0), (0.0, -1.0));
    finger.step_ms = 8.0;
    let before = list.item(5);
    for _ in 0..5 {
        finger.moves(0.0, -6.0);
        settle(&root);
    }
    assert_moved(before, list.item(5), (0.0, -30.0), "before the release");
    finger.lifts(0.0, -6.0);
    settle(&root);
    assert_moved(before, list.item(5), (0.0, -36.0), "the release");
    assert!(!ScrollViewer::is_in_manipulation(&list.sv()), "the gesture is over");
}

#[test]
fn the_offset_of_a_long_list_stays_a_number_of_items() {
    let list = List::of_strings(1000);
    let root = load(&list.list);
    let mut finger = Finger::pan(&root, (100.0, 250.0), (0.0, -1.0));
    finger.moves(0.0, -45.0);
    settle(&root);
    assert!((OrientedVirtualizingPanel::vertical_offset(&list.panel) - 1.5).abs() < 1e-6);
    assert!((ScrollViewer::vertical_offset(&list.sv()) - 1.5).abs() < 1e-6);
}

/// The panel computes its offset in the measure, so until then the last requested one counts.
#[test]
fn moves_before_a_layout_add_up_and_the_release_keeps_them() {
    let list = List::of_strings(1000);
    let root = load(&list.list);
    let mut finger = Finger::pan(&root, (100.0, 250.0), (0.0, -1.0));
    let before = list.item(5);
    finger.moves(0.0, -20.0);
    finger.moves(0.0, -20.0);
    finger.lifts(0.0, 0.0);
    settle(&root);
    assert_moved(before, list.item(5), (0.0, -40.0), "two moves and the release");
}
