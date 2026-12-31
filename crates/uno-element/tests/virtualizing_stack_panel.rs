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
use uno_element::scrolling::{ScrollBar, ScrollEventArgs, ScrollEventType, ScrollViewer, ScrollViewerViewChangedEventArgs};
use uno_element::{
    ContentPresenter, Control, ControlTemplate, DataTemplate, Grid, ItemCollection, ItemsControl,
    ItemsPanelTemplate, ItemsPresenter, OrientedVirtualizingPanel, ScrollContentPresenter, StackPanel,
    TemplateContext, TemplateFactory, TextBlock, UIElement, VirtualizingStackPanel, window_input,
};
use uno_element::selectors::list_box::ListBox;
use uno_element::selectors::list_box_item::ListBoxItem;
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_SCROLLBAR_SCROLL, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_SCROLLBAR_ORIENTATION,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE,
    PROP_SCROLLVIEWER_HORIZONTALSNAPPOINTSTYPE, PROP_SCROLLVIEWER_ISHORIZONTALRAILENABLED,
    PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, PROP_SCROLLVIEWER_ISVERTICALRAILENABLED,
    PROP_SCROLLVIEWER_ISVERTICALSCROLLCHAININGENABLED,
    PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_VERTICALSCROLLMODE,
    PROP_SCROLLVIEWER_VERTICALSNAPPOINTSALIGNMENT, PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE,
    PROP_STACKPANEL_ORIENTATION, PROP_UIELEMENT_ISTABSTOP, PROP_VIRTUALIZINGSTACKPANEL_ISVIRTUALIZING,
    PROP_VIRTUALIZINGSTACKPANEL_ORIENTATION, TYPE_LISTBOX,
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

/// The release carries a last movement of its own, before any frame of the coast.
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
    assert!(ScrollViewer::is_fling_running(&list.sv()), "the coast follows");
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

// ---- Touch: ends, sizes, directions, nesting (13-01 Task 2) ----

/// `ScrollBarVisibility.Auto` / `ScrollMode.Enabled`.
const SCROLL_BAR_AUTO: i64 = 1;
const SCROLL_MODE_ENABLED: i64 = 1;

fn sized(width: Option<f64>, height: Option<f64>) -> Strong<DependencyObject> {
    let item = ListBoxItem::create();
    if let Some(width) = width {
        set_f64(&item, PROP_FRAMEWORKELEMENT_WIDTH, width);
    }
    if let Some(height) = height {
        set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    }
    item
}

/// A list of items with these heights in a view of 200 x 300, alone or inside an outer ScrollViewer
/// that can move by 100 px towards its start and by 500 px towards its end.
struct Heights {
    list: List,
    heights: Vec<f64>,
    root: support::TestRoot,
    outer: Option<Strong<DependencyObject>>,
}

impl Heights {
    fn load(heights: Vec<f64>) -> Heights {
        let list = Heights::list(&heights);
        let root = load(&list.list);
        Heights { list, heights, root, outer: None }
    }

    fn outer(&self) -> Strong<DependencyObject> {
        self.outer.clone().expect("nested")
    }

    fn nested(heights: Vec<f64>) -> Heights {
        Heights::nest(Heights::list(&heights), heights)
    }

    fn nest(list: List, heights: Vec<f64>) -> Heights {
        let content = StackPanel::create();
        for part in [filler(200.0), list.list.clone(), filler(600.0)] {
            support::append_child(&content, &part);
        }
        let outer = scroll_viewer(200.0, 500.0, &content);
        let root = load(&outer);
        ScrollViewer::change_view_with_animation(&outer, None, Some(100.0), None, true).expect("ChangeView");
        settle(&root);
        assert_eq!(place(&list.list).1, 100.0, "the list stands in the middle of the outer view");
        Heights { list, heights, root, outer: Some(outer) }
    }

    fn list(heights: &[f64]) -> List {
        let items = heights.iter().map(|height| Value::Object(sized(None, Some(*height)))).collect();
        List::new(items, (200.0, 300.0), false)
    }

    /// Where the list stands in the window, and where item 0 stands or would stand in the list.
    fn places(&self) -> (f64, f64) {
        let list = place(&self.list.list).1;
        if self.heights.is_empty() {
            return (list, 0.0);
        }
        let first = OrientedVirtualizingPanel::first_visible_index(&self.list.panel);
        let before: f64 = self.heights[..first as usize].iter().sum();
        (list, self.list.item(first as u32).1 - list - before)
    }

    /// Runs `moves` and a layout, and checks how far the list and the outer ScrollViewer went.
    fn check(&self, what: &str, moves: impl FnOnce(), (list, outer): (f64, f64)) {
        let before = self.places();
        moves();
        settle(&self.root);
        let after = self.places();
        let went = (after.1 - before.1, after.0 - before.0);
        assert!(
            (went.0 - list).abs() <= 0.5 && (went.1 - outer).abs() <= 0.5,
            "{what}: the list went {} px and the outer area {} px, expected {list} and {outer}",
            went.0,
            went.1
        );
    }

    fn pan(&self, dy: f64) -> Finger<'_> {
        Finger::pan(&self.root, (100.0, 250.0), (0.0, dy))
    }
}

fn filler(height: f64) -> Strong<DependencyObject> {
    let border = uno_element::Border::create();
    set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

#[test]
fn items_of_different_height_move_by_the_pixels_of_the_finger() {
    let test = Heights::load((0..300).map(|index| [20.0, 60.0, 35.0][index % 3]).collect());
    test.list.scroll_to(&test.root, 100.0);
    let mut finger = test.pan(-1.0);
    for dy in [-50.0, -50.0, -50.0, 50.0, 50.0, 50.0, 50.0, -7.0, 13.0] {
        test.check(&format!("{dy} px"), || finger.moves(0.0, dy), (dy, 0.0));
    }
}

#[test]
fn two_moves_before_a_layout_share_the_edge_once() {
    let test = Heights::nested(vec![30.0; 1000]);
    test.list.scroll_to(&test.root, 989.0);
    let mut finger = test.pan(-1.0);
    test.check(
        "30 px from the end",
        || {
            finger.moves(0.0, -20.0);
            finger.moves(0.0, -20.0);
        },
        (-30.0, -10.0),
    );
    finger.lifts(0.0, 0.0);

    test.list.scroll_to(&test.root, 1.0);
    let mut finger = test.pan(1.0);
    test.check(
        "30 px from the start",
        || {
            finger.moves(0.0, 20.0);
            finger.moves(0.0, 20.0);
        },
        (30.0, 10.0),
    );
}

#[test]
fn the_rest_at_an_edge_moves_the_outer_area() {
    let test = Heights::nested(vec![30.0; 1000]);
    test.list.scroll_to(&test.root, 0.4);
    let mut finger = test.pan(1.0);
    test.check("12 px from the start", || finger.moves(0.0, 30.0), (12.0, 18.0));
    finger.lifts(0.0, 0.0);

    test.list.scroll_to(&test.root, 989.6);
    let mut finger = test.pan(-1.0);
    test.check("12 px from the end", || finger.moves(0.0, -30.0), (-12.0, -18.0));
}

/// `ScrollableHeight` is the count less the items in view, so it moves with their heights: with
/// 99 items of 20 px and one of 300 px it is 85 at offset 84, 300 px before the true end.
#[test]
fn the_finger_reaches_the_true_end_of_mixed_items() {
    let mut heights = vec![20.0; 99];
    heights.push(300.0);
    let test = Heights::nested(heights);
    test.list.scroll_to(&test.root, 84.0);
    let mut finger = test.pan(-1.0);
    test.check("300 px from the end", || finger.moves(0.0, -60.0), (-60.0, 0.0));
    for _ in 0..4 {
        test.check("into the large item", || finger.moves(0.0, -50.0), (-50.0, 0.0));
    }
    test.check("the last 40 px", || finger.moves(0.0, -60.0), (-40.0, -20.0));
    test.check("at the end", || finger.moves(0.0, -30.0), (0.0, -30.0));
    finger.lifts(0.0, 0.0);

    let mut heights = vec![300.0];
    heights.extend([20.0; 99]);
    let test = Heights::nested(heights);
    test.list.scroll_to(&test.root, 3.0);
    let mut finger = test.pan(1.0);
    for _ in 0..5 {
        test.check("back into the large item", || finger.moves(0.0, 60.0), (60.0, 0.0));
    }
    test.check("the last 40 px back", || finger.moves(0.0, 60.0), (40.0, 20.0));
    test.check("at the start", || finger.moves(0.0, 30.0), (0.0, 30.0));
}

#[test]
fn large_items_first_and_small_ones_last_reach_both_ends() {
    let mut heights = vec![100.0; 10];
    heights.extend([10.0; 100]);
    let test = Heights::nested(heights);
    // 2000 px of items in a view of 300 px.
    let mut finger = test.pan(-1.0);
    let mut left = 1700.0_f64;
    while left > 0.0 {
        let part = left.min(90.0);
        test.check(&format!("{left} px from the end"), || finger.moves(0.0, -90.0), (-part, part - 90.0));
        left -= part;
    }
    let mut left = 1700.0_f64;
    while left > 0.0 {
        let part = left.min(90.0);
        // The outer area went down by the rest at the end; it takes the rest at the start back.
        test.check(&format!("{left} px from the start"), || finger.moves(0.0, 90.0), (part, 90.0 - part));
        left -= part;
    }
}

/// Fewer pixels than the view has: no room in either direction, also not for a step back.
#[test]
fn a_short_list_leaves_the_finger_to_the_outer_area() {
    let test = Heights::nested(vec![20.0; 3]);
    let mut finger = test.pan(-1.0);
    test.check("up", || finger.moves(0.0, -30.0), (0.0, -30.0));
    test.check("down", || finger.moves(0.0, 30.0), (0.0, 30.0));
}

#[test]
fn an_empty_list_leaves_the_finger_to_the_outer_area() {
    let test = Heights::nested(Vec::new());
    let mut finger = test.pan(-1.0);
    test.check("up", || finger.moves(0.0, -30.0), (0.0, -30.0));
    test.check("down", || finger.moves(0.0, 30.0), (0.0, 30.0));
}

#[test]
fn one_item_leaves_the_finger_to_the_outer_area() {
    let test = Heights::nested(vec![30.0]);
    let mut finger = test.pan(-1.0);
    test.check("up", || finger.moves(0.0, -30.0), (0.0, -30.0));
    test.check("down", || finger.moves(0.0, 30.0), (0.0, 30.0));
}

#[test]
fn items_without_height_leave_the_finger_to_the_outer_area() {
    let test = Heights::nested(vec![0.0; 50]);
    let mut finger = test.pan(-1.0);
    test.check("up", || finger.moves(0.0, -30.0), (0.0, -30.0));
    test.check("down", || finger.moves(0.0, 30.0), (0.0, 30.0));
}

/// An item of height zero between others takes no pixels, and does not hold the finger.
#[test]
fn an_item_without_height_does_not_stop_the_finger() {
    let test = Heights::load((0..100).map(|index| if index % 4 == 2 { 0.0 } else { 30.0 }).collect());
    let mut finger = test.pan(-1.0);
    for dy in [-45.0, -45.0, -45.0, 45.0, 45.0] {
        test.check(&format!("{dy} px"), || finger.moves(0.0, dy), (dy, 0.0));
    }
}

/// The stacking axis across, 1000 items of 40 px; on the cross axis the list counts pixels.
#[test]
fn a_horizontal_list_moves_by_the_pixels_of_the_finger() {
    let items = (0..1000).map(|_| Value::Object(sized(Some(40.0), Some(500.0)))).collect();
    let list = List::new(items, (300.0, 200.0), true);
    let root = load(&list.list);
    set(&list.sv(), PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(SCROLL_BAR_AUTO));
    set(&list.sv(), PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(SCROLL_MODE_ENABLED));
    settle(&root);
    assert_eq!(ScrollViewer::scrollable_width(&list.sv()), 992.5, "the offset counts items");
    let cases: [(f64, u32, f64); 4] = [(0.0, 5, -30.0), (500.0, 503, -30.0), (500.0, 503, 30.0), (992.5, 995, 30.0)];
    for (offset, item, dx) in cases {
        list.scroll_to(&root, offset);
        let mut finger = Finger::pan(&root, (150.0, 100.0), (dx.signum(), 0.0));
        let before = list.item(item);
        finger.moves(dx, 0.0);
        settle(&root);
        assert_moved(before, list.item(item), (dx, 0.0), &format!("from offset {offset}"));
        finger.lifts(0.0, 0.0);
        settle(&root);
    }

    list.scroll_to(&root, 500.0);
    let mut finger = Finger::pan(&root, (150.0, 100.0), (0.0, -1.0));
    let before = list.item(503);
    finger.moves(0.0, -30.0);
    settle(&root);
    assert_moved(before, list.item(503), (0.0, -30.0), "the cross axis");
    assert_eq!(ScrollViewer::vertical_offset(&list.sv()), 30.0, "in pixels");
    finger.moves(0.0, -900.0);
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&list.sv()), 300.0, "it ends at its own edge");
}

/// The other list: vertical, with items that are wider than the view.
#[test]
fn the_cross_axis_of_a_vertical_list_moves_in_pixels() {
    let items = (0..1000).map(|_| Value::Object(sized(Some(500.0), Some(30.0)))).collect();
    let list = List::new(items, (200.0, 300.0), false);
    let root = load(&list.list);
    set(&list.sv(), PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(SCROLL_BAR_AUTO));
    set(&list.sv(), PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(SCROLL_MODE_ENABLED));
    // No rails: the finger may leave the axis it started on.
    set(&list.sv(), PROP_SCROLLVIEWER_ISHORIZONTALRAILENABLED, Value::Bool(false));
    settle(&root);
    assert_eq!(ScrollViewer::scrollable_width(&list.sv()), 300.0, "the ScrollViewer knows the wider content");
    let mut finger = Finger::pan(&root, (150.0, 100.0), (-1.0, 0.0));
    let before = list.item(5);
    finger.moves(-30.0, 0.0);
    settle(&root);
    assert_moved(before, list.item(5), (-30.0, 0.0), "the cross axis");
    finger.moves(-30.0, -30.0);
    settle(&root);
    assert_moved(before, list.item(5), (-60.0, -30.0), "both axes in one move");
}

/// WinUI turns `IsVirtualizing` on for each scrolling items host and does not read what the app set
/// on the control (`VirtualizingStackPanel::SetVirtualizationState`, `:1616-1657`), nor does the port.
#[test]
fn a_list_that_asks_for_no_virtualizing_moves_by_pixels() {
    let list = List::of_strings(1000);
    let _ = list.list.set_value(PropertyIndex(PROP_VIRTUALIZINGSTACKPANEL_ISVIRTUALIZING), Value::Bool(false));
    let root = load(&list.list);
    let before = list.item(5);
    let wheel = support::pointer_event(InputKind::PointerWheel, 1, PointerDeviceKind::Mouse, 100.0, 100.0, 0)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE)
        .with_wheel_delta(-120);
    window_input(&root.content_root(), &wheel).expect("input");
    settle(&root);
    // 15 % of the view of 300 px.
    assert_moved(before, list.item(5), (0.0, -45.0), "a wheel notch");

    let mut finger = Finger::pan(&root, (100.0, 200.0), (0.0, -1.0));
    let before = list.item(8);
    finger.moves(0.0, -30.0);
    settle(&root);
    assert_moved(before, list.item(8), (0.0, -30.0), "the finger");
}

/// Numbers from outside end at an edge: at most one step per item, nothing out of range.
#[test]
fn a_huge_movement_ends_at_the_edge() {
    for (dy, offset) in [(-1e30, 990.0), (1e30, 0.0)] {
        let list = List::of_strings(1000);
        let root = load(&list.list);
        list.scroll_to(&root, 500.0);
        let mut finger = Finger::pan(&root, (100.0, 150.0), (0.0, if dy < 0.0 { -1.0 } else { 1.0 }));
        finger.moves(0.0, dy);
        settle(&root);
        finger.lifts(0.0, 0.0);
        settle(&root);
        let stands = OrientedVirtualizingPanel::vertical_offset(&list.panel);
        assert!((stands - offset).abs() < 1e-6, "{dy} px end at {offset}, not at {stands}");
    }
}

thread_local! {
    static VIEW_CHANGED: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
}

extern "C" fn record_view_changed(
    _ctx: *mut std::ffi::c_void,
    _sender: &DependencyObject,
    args: &mut uno_props::events::RoutedEventArgs,
) {
    let payload = args.payload::<ScrollViewerViewChangedEventArgs>().expect("ViewChanged args");
    VIEW_CHANGED.with(|log| log.borrow_mut().push(payload.is_intermediate));
}

/// A panel reports its offset out of its measure; while the finger is down that is not the last one.
#[test]
fn every_view_changed_during_a_pan_is_intermediate() {
    let list = List::of_strings(1000);
    let root = load(&list.list);
    let mut finger = Finger::pan(&root, (100.0, 250.0), (0.0, -1.0));
    UIElement::add_handler(&list.sv(), ScrollViewer::VIEW_CHANGED, record_view_changed, std::ptr::null_mut(), None, false);
    for _ in 0..5 {
        finger.moves(0.0, -20.0);
        settle(&root);
    }
    let log = VIEW_CHANGED.with(std::cell::RefCell::take);
    assert!(!log.is_empty() && log.iter().all(|intermediate| *intermediate), "during the pan: {log:?}");
    assert!((ScrollViewer::vertical_offset(&list.sv()) - 100.0 / 30.0).abs() < 1e-6, "the property follows");
    finger.lifts(0.0, 0.0);
    settle(&root);
    let log = VIEW_CHANGED.with(std::cell::RefCell::take);
    assert_eq!(log, [false], "after the release");
}

/// The items in view change with the offset, and so does the scrollable length of the ScrollViewer,
/// also while its ViewChanged is only intermediate.
#[test]
fn the_scrollable_length_follows_the_items_in_view_during_a_pan() {
    let mut heights = vec![20.0; 99];
    heights.push(300.0);
    let test = Heights::load(heights);
    test.list.scroll_to(&test.root, 84.0);
    let sv = test.list.sv();
    assert_eq!(ScrollViewer::scrollable_height(&sv), 85.0);
    let mut finger = test.pan(-1.0);
    test.check("300 px from the end", || finger.moves(0.0, -200.0), (-200.0, 0.0));
    let panel = &test.list.panel;
    let length = OrientedVirtualizingPanel::extent_height(panel) - OrientedVirtualizingPanel::viewport_height(panel);
    assert!(length > 90.0, "fewer items in view: {length}");
    assert_eq!(ScrollViewer::scrollable_height(&sv), length);
}

/// The list used its last pixels, so the outer area takes the flick; the list still ends its gesture.
#[test]
fn a_list_at_its_end_reports_a_final_view_when_the_outer_area_takes_the_flick() {
    let test = Heights::nested(vec![30.0; 1000]);
    test.list.scroll_to(&test.root, 989.0);
    let mut finger = test.pan(-1.0);
    finger.step_ms = 8.0;
    UIElement::add_handler(&test.list.sv(), ScrollViewer::VIEW_CHANGED, record_view_changed, std::ptr::null_mut(), None, false);
    for _ in 0..4 {
        finger.moves(0.0, -20.0);
        settle(&test.root);
    }
    let log = VIEW_CHANGED.with(std::cell::RefCell::take);
    assert!(!log.is_empty() && log.iter().all(|intermediate| *intermediate), "during the pan: {log:?}");
    let outer = test.places().0;
    finger.lifts(0.0, -20.0);
    // Two seconds of frames: the outer area coasts and ends the gesture.
    for frame in 1..=120 {
        uno_element::prepare_frame(&test.root.content_root(), frame * 16_666_667).expect("frame");
        test.root.pump_at(frame * 16_666_667);
        test.root.layout().expect("layout");
    }
    assert!(test.places().0 < outer - 100.0, "the outer area took the flick");
    assert_eq!(VIEW_CHANGED.with(std::cell::RefCell::take), [false], "after the release");
    assert!(!ScrollViewer::is_in_manipulation(&test.list.sv()));
}

// ---- Flicks (13-03 Task 1) ----

const FRAME_NS: u64 = 16_666_667;

/// The clock of the frames. Each frame gets its layout, as in a window: the panel follows an offset
/// in its measure.
struct Frames<'a> {
    root: &'a support::TestRoot,
    now: u64,
}

impl<'a> Frames<'a> {
    fn new(root: &'a support::TestRoot) -> Frames<'a> {
        Frames { root, now: 0 }
    }

    fn run(&mut self, count: usize) {
        for _ in 0..count {
            self.now += FRAME_NS;
            uno_element::prepare_frame(&self.root.content_root(), self.now).expect("frame");
            self.root.pump_at(self.now);
            self.root.layout().expect("layout");
        }
    }

    /// Runs until `sv` does not coast any more, and a little further; returns the frames of the coast.
    fn coast(&mut self, sv: &DependencyObject) -> usize {
        let mut count = 0;
        while ScrollViewer::is_fling_running(sv) {
            self.run(1);
            count += 1;
            assert!(count < 1200, "the coast never ends");
        }
        self.run(60);
        settle(self.root);
        count
    }
}

/// Five moves of `(dx, dy)` 8 ms apart, and a release with one more. The first step passes the start
/// distance of a pan.
fn flick(root: &support::TestRoot, at: (f64, f64), (dx, dy): (f64, f64)) {
    let along = if dx.abs() > dy.abs() { (dx.signum(), 0.0) } else { (0.0, dy.signum()) };
    let mut finger = Finger::pan(root, at, along);
    finger.step_ms = 8.0;
    for _ in 0..5 {
        finger.moves(dx, dy);
        settle(root);
    }
    finger.lifts(dx, dy);
}

/// How far the flick moves pixel content of 30,000 px in a view of 200 x 300, release and coast.
fn pixel_flick(dy: f64) -> f64 {
    let sv = scroll_viewer(200.0, 300.0, &filler(30_000.0));
    let root = load(&sv);
    flick(&root, (100.0, 250.0), (0.0, dy));
    Frames::new(&root).coast(&sv);
    ScrollViewer::vertical_offset(&sv)
}

fn snap_vertically(list: &List, snap_points_type: i64) {
    set(&list.sv(), PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE, Value::Enum(snap_points_type));
}

/// `SnapPointsType`.
const OPTIONAL: i64 = 1;
const MANDATORY: i64 = 2;
const OPTIONAL_SINGLE: i64 = 3;
const MANDATORY_SINGLE: i64 = 4;

#[test]
fn a_flick_moves_a_long_list_as_far_as_pixel_content() {
    for dy in [-20.0, -6.0] {
        let expected = pixel_flick(dy);
        assert!(expected > 6.0 * -dy + 100.0, "the pixel content coasts: {expected}");
        let test = Heights::load(vec![30.0; 1000]);
        let before = test.places().1;
        flick(&test.root, (100.0, 250.0), (0.0, dy));
        let frames = Frames::new(&test.root).coast(&test.list.sv());
        assert!(frames > 10, "it runs over several frames: {frames}");
        let went = before - test.places().1;
        assert!((went - expected).abs() <= 1.0, "the list went {went} px, pixel content {expected} px");
    }
}

/// The same across: items of 30 px beside each other, and a single mandatory snap on that axis.
#[test]
fn a_flick_moves_a_horizontal_list_by_pixels_too() {
    let expected = pixel_flick(-20.0);
    let items = (0..1000).map(|_| Value::Object(sized(Some(30.0), Some(200.0)))).collect();
    let list = List::new(items, (300.0, 200.0), true);
    let root = load(&list.list);
    let sv = list.sv();
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(SCROLL_BAR_AUTO));
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(SCROLL_MODE_ENABLED));
    settle(&root);
    flick(&root, (250.0, 100.0), (-20.0, 0.0));
    Frames::new(&root).coast(&sv);
    let went = ScrollViewer::horizontal_offset(&sv) * 30.0;
    assert!((went - expected).abs() <= 1.0, "the list went {went} px, pixel content {expected} px");

    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSNAPPOINTSTYPE, Value::Enum(MANDATORY_SINGLE));
    list.scroll_to(&root, 100.0);
    // Six moves of 20 px are four items: the next one is the fifth.
    flick(&root, (250.0, 100.0), (-20.0, 0.0));
    Frames::new(&root).coast(&sv);
    assert_eq!(ScrollViewer::horizontal_offset(&sv), 105.0);
}

#[test]
fn a_flick_that_is_too_strong_ends_at_the_last_offset() {
    let test = Heights::load(vec![30.0; 1000]);
    let sv = test.list.sv();
    test.list.scroll_to(&test.root, 970.0);
    UIElement::add_handler(&sv, ScrollViewer::VIEW_CHANGED, record_view_changed, std::ptr::null_mut(), None, false);
    flick(&test.root, (100.0, 250.0), (0.0, -20.0));
    let frames = Frames::new(&test.root).coast(&sv);
    assert!((1..60).contains(&frames), "it does not run on at the edge: {frames} frames");
    assert_eq!(ScrollViewer::vertical_offset(&sv), 990.0);
    let log = VIEW_CHANGED.with(std::cell::RefCell::take);
    assert_eq!(log.iter().filter(|intermediate| !**intermediate).count(), 1, "one final view: {log:?}");
    assert_eq!(log.last(), Some(&false));
    assert!(!uno_element::composition_target::has_rendering_handlers(), "no frame callback stays");
    assert!(!ScrollViewer::is_in_manipulation(&sv));
}

/// Both axes at once: the one that ends at its edge does not keep the other, and does not hold it.
#[test]
fn an_axis_that_ended_leaves_the_flick_to_the_other_one() {
    let load_wide = |width: f64| {
        let items = (0..1000).map(|_| Value::Object(sized(Some(width), Some(30.0)))).collect();
        let list = List::new(items, (200.0, 300.0), false);
        let root = load(&list.list);
        for property in [PROP_SCROLLVIEWER_ISHORIZONTALRAILENABLED, PROP_SCROLLVIEWER_ISVERTICALRAILENABLED] {
            set(&list.sv(), property, Value::Bool(false));
        }
        set(&list.sv(), PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(SCROLL_BAR_AUTO));
        set(&list.sv(), PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(SCROLL_MODE_ENABLED));
        settle(&root);
        (list, root)
    };
    // Ends when the last axis stands: 500 ms after the last movement nothing may run any more.
    let run = |list: &List, root: &support::TestRoot| {
        let sv = list.sv();
        let mut frames = Frames::new(root);
        let (mut stands_since, mut last) = (0, (f64::NAN, f64::NAN));
        while ScrollViewer::is_fling_running(&sv) {
            frames.run(1);
            let now = (ScrollViewer::horizontal_offset(&sv), ScrollViewer::vertical_offset(&sv));
            stands_since = if now == last { stands_since + 1 } else { 0 };
            last = now;
            assert!(stands_since <= 2, "it stands at {now:?} and the frames go on");
        }
        last
    };

    let (list, root) = load_wide(450.0);
    flick(&root, (190.0, 250.0), (-30.0, -20.0));
    let (h, v) = run(&list, &root);
    assert_eq!(h, 250.0, "the cross axis ends at its edge");
    let expected = pixel_flick(-20.0);
    assert!((v * 30.0 - expected).abs() <= 1.0, "the items run the full way: {} of {expected}", v * 30.0);

    let (list, root) = load_wide(5000.0);
    list.scroll_to(&root, 985.0);
    flick(&root, (190.0, 250.0), (-20.0, -30.0));
    let (h, v) = run(&list, &root);
    assert_eq!(v, 990.0, "the items end at their edge");
    assert!((h - expected).abs() <= 1.0, "the cross axis runs the full way: {h} of {expected}");
}

/// The panel does not know the size of an item before it comes into view.
#[test]
fn items_of_different_height_do_not_jump_during_a_flick() {
    let test = Heights::load((0..600).map(|index| [20.0, 60.0, 35.0, 90.0][index % 4]).collect());
    for (start, dy) in [(100.0, -20.0), (400.0, 20.0)] {
        test.list.scroll_to(&test.root, start);
        flick(&test.root, (100.0, 150.0), (0.0, dy));
        settle(&test.root);
        let sv = test.list.sv();
        let mut frames = Frames::new(&test.root);
        let mut last = test.places().1;
        let mut count = 0;
        while ScrollViewer::is_fling_running(&sv) {
            frames.run(1);
            count += 1;
            let now = test.places().1;
            let step = (now - last) * dy.signum();
            // The finger ran at 2.5 px/ms, that is 42 px in a frame.
            assert!((-0.5..=42.5).contains(&step), "frame {count} went {step} px");
            last = now;
        }
        assert!(count > 30, "it coasts: {count} frames");
    }
}

/// Moves the list by 18 px, that is 0.6 items, and lets go, with speed or after a rest.
fn swipe(test: &Heights, start: f64, down: f64, with_speed: bool) -> f64 {
    test.list.scroll_to(&test.root, start);
    let mut finger = test.pan(down);
    if with_speed {
        finger.step_ms = 8.0;
        finger.moves(0.0, down * 6.0);
        settle(&test.root);
        finger.moves(0.0, down * 6.0);
        settle(&test.root);
        finger.lifts(0.0, down * 6.0);
    } else {
        finger.moves(0.0, down * 18.0);
        settle(&test.root);
        finger.lifts(0.0, 0.0);
    }
    settle(&test.root);
    Frames::new(&test.root).coast(&test.list.sv());
    assert!(!ScrollViewer::is_in_manipulation(&test.list.sv()), "the gesture is over");
    ScrollViewer::vertical_offset(&test.list.sv())
}

/// "The next snap point in the direction of the speed" (`SnapPointsType`), which is a whole item.
#[test]
fn a_single_mandatory_snap_ends_at_the_next_item() {
    let test = Heights::load(vec![30.0; 1000]);
    snap_vertically(&test.list, MANDATORY_SINGLE);
    let cases = [
        (2.8, -1.0, 4.0, "3.4 forwards"),
        (4.0, 1.0, 3.0, "3.4 backwards"),
        (2.4, -1.0, 4.0, "3 forwards"),
        (3.6, 1.0, 2.0, "3 backwards"),
        (0.6, 1.0, 0.0, "the start backwards"),
        (989.8, -1.0, 990.0, "the end forwards"),
    ];
    for (start, down, expected, what) in cases {
        assert_eq!(swipe(&test, start, down, true), expected, "released at {what}");
    }
}

#[test]
fn a_mandatory_snap_without_speed_ends_at_the_nearest_item() {
    for snap_points_type in [MANDATORY, MANDATORY_SINGLE] {
        let test = Heights::load(vec![30.0; 1000]);
        snap_vertically(&test.list, snap_points_type);
        for (start, down, expected) in [(2.8, -1.0, 3.0), (3.0, -1.0, 4.0), (4.0, 1.0, 3.0), (4.2, 1.0, 4.0)] {
            let stands = swipe(&test, start, down, false);
            assert_eq!(stands, expected, "type {snap_points_type}, from {start}");
        }
    }
}

#[test]
fn the_other_snap_kinds_let_a_flick_of_a_list_run() {
    let expected = pixel_flick(-20.0) / 30.0;
    assert!((expected - expected.round()).abs() > 0.02, "the end is not a whole item by chance: {expected}");
    for (snap_points_type, expected) in
        [(OPTIONAL, expected), (OPTIONAL_SINGLE, expected), (MANDATORY, expected.round())]
    {
        let test = Heights::load(vec![30.0; 1000]);
        snap_vertically(&test.list, snap_points_type);
        flick(&test.root, (100.0, 250.0), (0.0, -20.0));
        Frames::new(&test.root).coast(&test.list.sv());
        let stands = ScrollViewer::vertical_offset(&test.list.sv());
        assert!((stands - expected).abs() <= 0.01, "type {snap_points_type}: {stands}, expected {expected}");
    }
}

/// WinUI adjusts an offset in items for the alignment Near only (ScrollViewer_Partial.cpp:12329).
#[test]
fn a_mandatory_snap_that_is_not_near_leaves_a_list_alone() {
    for snap_points_type in [MANDATORY, MANDATORY_SINGLE] {
        for alignment in [1, 2] {
            let test = Heights::load(vec![30.0; 1000]);
            snap_vertically(&test.list, snap_points_type);
            set(&test.list.sv(), PROP_SCROLLVIEWER_VERTICALSNAPPOINTSALIGNMENT, Value::Enum(alignment));
            let what = format!("type {snap_points_type}, alignment {alignment}");
            let stands = swipe(&test, 2.8, -1.0, false);
            assert!((stands - 3.4).abs() < 1e-6, "{what}: {stands}");
            assert!(swipe(&test, 2.8, -1.0, true) > 4.5, "{what}: the flick runs");
        }
    }
}

/// The panel still stands at 2.4 when the finger lifts; 3.4 was asked for.
#[test]
fn a_snap_without_a_layout_starts_at_the_requested_offset() {
    let test = Heights::load(vec![30.0; 1000]);
    snap_vertically(&test.list, MANDATORY_SINGLE);
    test.list.scroll_to(&test.root, 2.4);
    let mut finger = test.pan(-1.0);
    finger.step_ms = 8.0;
    finger.moves(0.0, -12.0);
    finger.moves(0.0, -12.0);
    finger.lifts(0.0, -6.0);
    settle(&test.root);
    assert_eq!(ScrollViewer::vertical_offset(&test.list.sv()), 4.0);
}

/// A coast stays with the area that took it (upstream `When_TouchScrollDownWithInertia_Then_DoNot`-
/// `ChainInertia`). So the list runs to its last pixel, and the next movement goes to the outer area.
#[test]
fn a_flick_reaches_the_true_end_of_mixed_items_before_the_outer_area_moves() {
    let mut large_last = vec![20.0; 99];
    large_last.push(300.0);
    let mut large_first = vec![300.0];
    large_first.extend([20.0; 99]);
    let mut large_ones_first = vec![100.0; 10];
    large_ones_first.extend([10.0; 100]);
    // (heights, first offset, direction, place of item 0 in the list at that end)
    let cases = [
        (large_last, 50.0, -1.0, -1980.0),
        (large_first, 40.0, 1.0, 0.0),
        (large_ones_first.clone(), 0.0, -1.0, -1700.0),
        (large_ones_first, 80.0, 1.0, 0.0),
    ];
    for (heights, start, down, end) in cases {
        let what = format!("{} and {}, {down}", heights[0], heights[heights.len() - 1]);
        let test = Heights::nested(heights);
        test.list.scroll_to(&test.root, start);
        let outer = test.places().0;
        flick(&test.root, (100.0, 250.0), (0.0, down * 30.0));
        Frames::new(&test.root).coast(&test.list.sv());
        let places = test.places();
        assert!((places.1 - end).abs() <= 0.5, "{what}: the list stands at {} px, its end is {end}", places.1);
        assert_eq!(places.0, outer, "{what}: the outer area waits");
        let mut finger = test.pan(down);
        test.check(&what, || finger.moves(0.0, down * 30.0), (0.0, down * 30.0));
    }
}

/// The last movement of the finger comes with the release: 12 px are for the list, 18 for the outer
/// area, whose view then ends too.
#[test]
fn the_rest_of_a_release_moves_the_outer_area_once() {
    let test = Heights::nested(vec![30.0; 1000]);
    let outer = ScrollViewer::vertical_offset(&test.outer());
    test.list.scroll_to(&test.root, 988.6);
    let mut finger = test.pan(-1.0);
    finger.step_ms = 8.0;
    test.check("the pan", || finger.moves(0.0, -30.0), (-30.0, 0.0));
    UIElement::add_handler(&test.outer(), ScrollViewer::VIEW_CHANGED, record_view_changed, std::ptr::null_mut(), None, false);
    test.check("the release", || finger.lifts(0.0, -30.0), (-12.0, -18.0));
    Frames::new(&test.root).run(200);
    assert_eq!(ScrollViewer::vertical_offset(&test.list.sv()), 990.0);
    assert!((ScrollViewer::vertical_offset(&test.outer()) - outer - 18.0).abs() < 0.01, "and nothing after it");
    assert_eq!(VIEW_CHANGED.with(std::cell::RefCell::take).last(), Some(&false), "the outer view ends");
}

/// A flick over ten frames, then `stop`; checks that it moves the list by `expected` px and that no
/// frame of the flick comes after it. Returns the offset.
fn stop_a_flick(what: &str, stop: impl FnOnce(&Heights), expected: Option<f64>) -> f64 {
    let test = heights_with_scroll_bars();
    let sv = test.list.sv();
    test.list.scroll_to(&test.root, 100.0);
    flick(&test.root, (100.0, 250.0), (0.0, -20.0));
    let mut frames = Frames::new(&test.root);
    frames.run(10);
    assert!(ScrollViewer::is_fling_running(&sv), "{what}: the list coasts");
    let before = test.places().1;
    UIElement::add_handler(&sv, ScrollViewer::VIEW_CHANGED, record_view_changed, std::ptr::null_mut(), None, false);
    stop(&test);
    assert!(!ScrollViewer::is_fling_running(&sv), "{what} ends the flick");
    settle(&test.root);
    let after = test.places().1;
    if let Some(expected) = expected {
        assert!((before - after - expected).abs() <= 0.5, "{what}: went {} px, expected {expected}", before - after);
    }
    frames.run(120);
    settle(&test.root);
    assert_eq!(test.places().1, after, "{what}: a frame of the flick came after it");
    assert!(!uno_element::composition_target::has_rendering_handlers(), "{what}: no frame callback stays");
    assert!(!ScrollViewer::is_in_manipulation(&sv), "{what}: nothing moves");
    assert_eq!(VIEW_CHANGED.with(std::cell::RefCell::take).last(), Some(&false), "{what}: the view ends");
    ScrollViewer::vertical_offset(&sv)
}

#[test]
fn a_wheel_notch_ends_the_flick_of_a_long_list() {
    let notch = |test: &Heights| {
        let wheel = support::pointer_event(InputKind::PointerWheel, 1, PointerDeviceKind::Mouse, 100.0, 100.0, 0)
            .with_flags(UNO_INPUT_FLAG_IN_RANGE)
            .with_wheel_delta(-120);
        window_input(&test.root.content_root(), &wheel).expect("input");
    };
    // 15 % of the view of 300 px.
    stop_a_flick("a wheel notch", notch, Some(45.0));
}

/// `VK_PRIOR`, `VK_NEXT`, `VK_UP`, `VK_DOWN`.
const PAGE_UP: u32 = 33;
const PAGE_DOWN: u32 = 34;
const ARROW_UP: u32 = 38;
const ARROW_DOWN: u32 = 40;

/// A list without a selection, whose ScrollViewer takes the keys itself, at `offset`.
fn list_with_keys(offset: f64) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    let (root, sv, _control, panel) = vsp_in_scroll_viewer(1000, 1);
    set(&sv, PROP_UIELEMENT_ISTABSTOP, Value::Bool(true));
    assert!(UIElement::focus(&sv, uno_element::FocusState::Programmatic), "the ScrollViewer takes the focus");
    scroll_viewer_to(&sv, offset);
    settle(&root);
    (root, sv, panel)
}

#[test]
fn a_key_ends_the_flick_of_a_long_list() {
    for (key, expected) in [(PAGE_DOWN, 300.0), (PAGE_UP, -300.0), (ARROW_DOWN, 16.0), (ARROW_UP, -16.0)] {
        let (root, sv, panel) = list_with_keys(100.0);
        flick(&root, (100.0, 250.0), (0.0, -20.0));
        let mut frames = Frames::new(&root);
        frames.run(10);
        assert!(ScrollViewer::is_fling_running(&sv), "the list coasts");
        let before = panel_vertical_offset(&panel);
        window_input(&root.content_root(), &InputEvent::new(InputKind::KeyDown, 0).with_key(key, 0, 1)).expect("key");
        assert!(!ScrollViewer::is_fling_running(&sv), "key {key} ends the flick");
        frames.run(120);
        settle(&root);
        let went = (panel_vertical_offset(&panel) - before) * ITEM_HEIGHT;
        assert!((went - expected).abs() <= 0.5, "key {key}: went {went} px, expected {expected}");
        assert!(!uno_element::composition_target::has_rendering_handlers());
    }
}

/// `ChangeView` returns early for an offset that the property still has: before the next layout.
#[test]
fn a_key_that_changes_nothing_ends_the_flick_too() {
    const END: u32 = 35;
    let (root, sv, _panel) = list_with_keys(990.0);
    let mut finger = Finger::pan(&root, (100.0, 50.0), (0.0, 1.0));
    finger.step_ms = 8.0;
    for _ in 0..5 {
        finger.moves(0.0, 20.0);
    }
    finger.lifts(0.0, 20.0);
    assert!(ScrollViewer::is_fling_running(&sv));
    assert_eq!(ScrollViewer::vertical_offset(&sv), 990.0, "no layout yet");
    window_input(&root.content_root(), &InputEvent::new(InputKind::KeyDown, 0).with_key(END, 0, 1)).expect("key");
    assert!(!ScrollViewer::is_fling_running(&sv));
}

#[test]
fn a_programmatic_scroll_ends_the_flick_of_a_long_list() {
    let change_view = |test: &Heights| {
        ScrollViewer::change_view_with_animation(&test.list.sv(), None, Some(500.0), None, true).expect("ChangeView");
    };
    assert_eq!(stop_a_flick("ChangeView", change_view, None), 500.0);
    let into_view =
        |test: &Heights| VirtualizingStackPanel::scroll_into_view(&test.list.panel, 700, false, SCROLL_INTO_VIEW_LEADING);
    assert_eq!(stop_a_flick("ScrollIntoView", into_view, None), 700.0);
}

/// `ScrollIntoViewAlignment.Leading`.
const SCROLL_INTO_VIEW_LEADING: i64 = 1;

#[test]
fn a_press_ends_the_flick_of_a_long_list() {
    let press = |test: &Heights| {
        let finger = Finger { root: &test.root, x: 100.0, y: 150.0, ts_ms: 3000.0, step_ms: 10.0 };
        finger.send(InputKind::PointerDown);
        finger.lifts(0.0, 0.0);
    };
    stop_a_flick("a press", press, Some(0.0));
}

#[test]
fn an_unload_ends_the_flick_of_a_long_list() {
    let test = Heights::load(vec![30.0; 1000]);
    flick(&test.root, (100.0, 250.0), (0.0, -20.0));
    let mut frames = Frames::new(&test.root);
    frames.run(5);
    assert!(ScrollViewer::is_fling_running(&test.list.sv()));
    test.root.set_content(&filler(10.0));
    settle(&test.root);
    frames.run(2);
    assert!(!ScrollViewer::is_fling_running(&test.list.sv()));
    assert!(!uno_element::composition_target::has_rendering_handlers());
}

// ---- The scroll bar (13-03 Task 2) ----

/// The template with the two scroll bars, without a look.
fn template_with_scroll_bars(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = scroll_viewer_template(cx);
    for (name, orientation) in [("VerticalScrollBar", 0), ("HorizontalScrollBar", 1)] {
        let bar = ScrollBar::create();
        set(&bar, PROP_SCROLLBAR_ORIENTATION, Value::Enum(orientation));
        cx.register_name(name, &bar).expect("name");
        support::append_child(&root, &bar);
    }
    root
}

/// Before the list is loaded: its ScrollViewer gets the template with the scroll bars.
fn add_scroll_bars(list: &List) {
    fn list_box(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let sv = list_box_template(cx);
        let factory = TemplateFactory::new(template_with_scroll_bars);
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), factory);
        Control::set_template(&sv, Some(&template)).expect("template");
        sv
    }
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_LISTBOX), TemplateFactory::new(list_box));
    Control::set_template(&list.list, Some(&template)).expect("template");
}

/// 1000 items of 30 px in a list with scroll bars.
fn heights_with_scroll_bars() -> Heights {
    let heights = vec![30.0; 1000];
    let list = Heights::list(&heights);
    add_scroll_bars(&list);
    let root = load(&list.list);
    Heights { list, heights, root, outer: None }
}

/// The bar of the template raises its Scroll event, as an arrow, the track or the thumb makes it.
fn scroll_bar(sv: &DependencyObject, bar: &str, scroll_event_type: ScrollEventType, new_value: f64) {
    let bar = Control::get_template_child(sv, bar).expect("scroll bar");
    let mut args = uno_element::RoutedEventArgs::new();
    args.set_payload(ScrollEventArgs { scroll_event_type, new_value });
    uno_element::raise_direct_event(&bar, uno_element::EventIndex(EVENT_SCROLLBAR_SCROLL), &mut args);
}

const VERTICAL: &str = "VerticalScrollBar";
const HORIZONTAL: &str = "HorizontalScrollBar";

/// `LineDown` and `LineUp` of the panel (`ScrollViewer::HandleVerticalScroll`,
/// ScrollViewer_Partial.cpp:3104). The later layouts do not bring back what `ChangeView` asked for.
#[test]
fn a_scroll_bar_arrow_moves_a_long_list_by_sixteen_pixels() {
    let test = heights_with_scroll_bars();
    let sv = test.list.sv();
    for start in [0.0, 100.0] {
        test.list.scroll_to(&test.root, start);
        test.check("an arrow down", || scroll_bar(&sv, VERTICAL, ScrollEventType::SmallIncrement, 0.0), (-16.0, 0.0));
        test.check("a layout", || UIElement::invalidate_measure(&test.list.panel), (0.0, 0.0));
        test.check("an arrow up", || scroll_bar(&sv, VERTICAL, ScrollEventType::SmallDecrement, 0.0), (16.0, 0.0));
        let twice = || {
            scroll_bar(&sv, VERTICAL, ScrollEventType::SmallIncrement, 0.0);
            scroll_bar(&sv, VERTICAL, ScrollEventType::SmallIncrement, 0.0);
        };
        test.check("two arrows before a layout", twice, (-32.0, 0.0));
    }
    assert!(!uno_element::composition_target::has_rendering_handlers(), "a list is never animated");
}

/// `PageDown` and `PageUp` of the panel: the items in view.
#[test]
fn the_track_of_the_scroll_bar_moves_a_long_list_by_a_page() {
    let test = heights_with_scroll_bars();
    let sv = test.list.sv();
    for (event, expected) in [
        (ScrollEventType::LargeIncrement, 10.0),
        (ScrollEventType::LargeIncrement, 20.0),
        (ScrollEventType::LargeDecrement, 10.0),
        (ScrollEventType::LargeDecrement, 0.0),
    ] {
        scroll_bar(&sv, VERTICAL, event, 0.0);
        settle(&test.root);
        assert_eq!(ScrollViewer::vertical_offset(&sv), expected, "{event:?}");
    }
}

#[test]
fn the_scroll_bar_moves_no_list_past_its_ends() {
    let test = heights_with_scroll_bars();
    let sv = test.list.sv();
    for (offset, events) in [
        (0.0, [ScrollEventType::SmallDecrement, ScrollEventType::LargeDecrement]),
        (990.0, [ScrollEventType::SmallIncrement, ScrollEventType::LargeIncrement]),
    ] {
        test.list.scroll_to(&test.root, offset);
        for event in events {
            scroll_bar(&sv, VERTICAL, event, 0.0);
            settle(&test.root);
            assert_eq!(ScrollViewer::vertical_offset(&sv), offset, "{event:?}");
            assert_eq!(panel_vertical_offset(&test.list.panel), offset, "{event:?}");
        }
    }
}

/// The same numbers across; on the cross axis a line is 16 px and a page the view, both in pixels.
#[test]
fn the_scroll_bars_of_a_horizontal_list_move_it_by_the_same_numbers() {
    let items = (0..1000).map(|_| Value::Object(sized(Some(30.0), Some(1000.0)))).collect();
    let list = List::new(items, (300.0, 200.0), true);
    add_scroll_bars(&list);
    let root = load(&list.list);
    let sv = list.sv();
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(SCROLL_BAR_AUTO));
    set(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(SCROLL_MODE_ENABLED));
    settle(&root);
    for (bar, event, expected) in [
        (HORIZONTAL, ScrollEventType::SmallIncrement, (16.0 / 30.0, 0.0)),
        (HORIZONTAL, ScrollEventType::SmallDecrement, (0.0, 0.0)),
        (HORIZONTAL, ScrollEventType::LargeIncrement, (10.0, 0.0)),
        (HORIZONTAL, ScrollEventType::LargeDecrement, (0.0, 0.0)),
        (VERTICAL, ScrollEventType::SmallIncrement, (0.0, 16.0)),
        (VERTICAL, ScrollEventType::LargeIncrement, (0.0, 216.0)),
        (VERTICAL, ScrollEventType::SmallDecrement, (0.0, 200.0)),
        (VERTICAL, ScrollEventType::LargeDecrement, (0.0, 0.0)),
    ] {
        scroll_bar(&sv, bar, event, 0.0);
        settle(&root);
        let stands = (ScrollViewer::horizontal_offset(&sv), ScrollViewer::vertical_offset(&sv));
        assert!(
            (stands.0 - expected.0).abs() < 1e-6 && (stands.1 - expected.1).abs() < 1e-6,
            "{bar} {event:?}: {stands:?}, expected {expected:?}"
        );
    }
}

/// The value of the bar is an offset, so it counts items.
#[test]
fn the_thumb_of_a_long_list_applies_the_value_of_the_bar() {
    let test = heights_with_scroll_bars();
    let sv = test.list.sv();
    for (event, value) in [
        (ScrollEventType::ThumbTrack, 400.25),
        (ScrollEventType::ThumbPosition, 500.0),
        (ScrollEventType::First, 0.0),
        (ScrollEventType::Last, 990.0),
    ] {
        scroll_bar(&sv, VERTICAL, event, value);
        settle(&test.root);
        assert_eq!(ScrollViewer::vertical_offset(&sv), value, "{event:?}");
    }
}

#[test]
fn the_scroll_bar_ends_the_flick_of_a_long_list() {
    for (event, expected) in [
        (ScrollEventType::SmallIncrement, 16.0),
        (ScrollEventType::SmallDecrement, -16.0),
        (ScrollEventType::LargeIncrement, 300.0),
        (ScrollEventType::LargeDecrement, -300.0),
    ] {
        let click = |test: &Heights| scroll_bar(&test.list.sv(), VERTICAL, event, 0.0);
        stop_a_flick(&format!("{event:?}"), click, Some(expected));
    }
}

// ---- Chaining from inner elements (13-03 Task 3) ----

/// Chains `delta` from inside the list; returns what no ScrollViewer could use.
fn chain(test: &Heights, delta: f64, is_inertial: bool) -> f64 {
    let result = ScrollViewer::chain_scroll_from_descendant(&test.list.panel, 0.0, delta, true, is_inertial);
    assert_eq!(result.remaining_horizontal_delta, 0.0);
    result.remaining_vertical_delta
}

#[test]
fn a_chained_delta_moves_a_long_list_by_its_pixels() {
    let test = Heights::nested(vec![30.0; 1000]);
    test.list.scroll_to(&test.root, 100.0);
    for delta in [50.0, -50.0] {
        test.check("room", || assert!(chain(&test, delta, false).abs() < 0.01), (-delta, 0.0));
        test.check("a layout", || UIElement::invalidate_measure(&test.list.panel), (0.0, 0.0));
    }
    let twice = || {
        chain(&test, 50.0, false);
        chain(&test, 50.0, false);
    };
    test.check("two before a layout", twice, (-100.0, 0.0));
}

#[test]
fn a_chained_delta_leaves_a_list_at_its_end_for_the_outer_area() {
    let test = Heights::nested(vec![30.0; 1000]);
    test.list.scroll_to(&test.root, 990.0 - 20.0 / 30.0);
    test.check("20 px of room", || assert!(chain(&test, 50.0, false).abs() < 0.01), (-20.0, -30.0));
    test.list.scroll_to(&test.root, 20.0 / 30.0);
    test.check("back", || assert!(chain(&test, -50.0, false).abs() < 0.01), (20.0, 30.0));
}

/// Pixel content of 50 px of room, in an item of a list of 100 px of room, in an area of 500 px. The
/// first item is 100 px high, so the offset of the list stays below 1.
#[test]
fn three_scroll_viewers_share_a_chained_delta_without_a_rest() {
    let mut heights = vec![30.0; 10];
    heights.insert(0, 100.0);
    for (delta, expected) in [
        (40.0, [40.0, 0.0, 0.0, 0.0]),
        (120.3, [50.0, 70.3, 0.0, 0.0]),
        (300.7, [50.0, 100.0, 150.7, 0.0]),
        (1000.0, [50.0, 100.0, 500.0, 350.0]),
        (-40.0, [0.0, 0.0, -40.0, 0.0]),
        (-150.5, [0.0, 0.0, -100.0, -50.5]),
    ] {
        let origin = filler(150.0);
        let inner = scroll_viewer(180.0, 100.0, &origin);
        let first = sized(None, Some(100.0));
        let template = TemplateFactory::with_context(the_prepared, Rc::new(inner.clone()));
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_LISTBOXITEM), template);
        Control::set_template(&first, Some(&template)).expect("template");
        let items = std::iter::once(first).chain((1..11).map(|_| sized(None, Some(30.0))));
        let list = List::new(items.map(Value::Object).collect(), (200.0, 300.0), false);
        let test = Heights::nest(list, heights.clone());
        let outer = ScrollViewer::vertical_offset(&test.outer());
        let result = ScrollViewer::chain_scroll_from_descendant(&origin, 0.0, delta, true, false);
        settle(&test.root);
        // From the offsets: the layout puts everything on whole pixels.
        let parts = [
            ScrollViewer::vertical_offset(&inner),
            ScrollViewer::vertical_offset(&test.list.sv()) * 100.0,
            ScrollViewer::vertical_offset(&test.outer()) - outer,
            result.remaining_vertical_delta,
        ];
        for (part, expected) in parts.iter().zip(expected) {
            assert!((part - expected).abs() < 0.01, "{delta} px: {parts:?}, expected {expected}");
        }
        assert!((parts.iter().sum::<f64>() - delta).abs() < 0.01, "{delta} px: {parts:?}");
    }
}

#[test]
fn a_list_that_opts_out_of_inertia_or_chaining_keeps_a_chained_delta() {
    let test = Heights::nested(vec![30.0; 1000]);
    let sv = test.list.sv();
    test.list.scroll_to(&test.root, 990.0 - 20.0 / 30.0);
    set(&sv, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(false));
    test.check("no inertia", || assert_eq!(chain(&test, 50.0, true), 0.0), (0.0, 0.0));
    set(&sv, PROP_SCROLLVIEWER_ISVERTICALSCROLLCHAININGENABLED, Value::Bool(false));
    test.check("no chaining", || assert_eq!(chain(&test, 50.0, false), 0.0), (-20.0, 0.0));
}

#[test]
fn the_outer_area_goes_on_and_the_list_comes_back_when_the_finger_turns() {
    let test = Heights::nested(vec![30.0; 1000]);
    test.list.scroll_to(&test.root, 990.0 - 20.0 / 30.0);
    let mut finger = test.pan(-1.0);
    test.check("past the end", || finger.moves(0.0, -50.0), (-20.0, -30.0));
    test.check("further", || finger.moves(0.0, -40.0), (0.0, -40.0));
    test.check("the finger turns", || finger.moves(0.0, 60.0), (60.0, 0.0));
    finger.lifts(0.0, 0.0);
}

#[test]
fn a_chained_delta_out_of_range_harms_no_list() {
    let test = Heights::nested(vec![30.0; 1000]);
    test.list.scroll_to(&test.root, 100.0);
    for delta in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        test.check("not finite", || assert_eq!(chain(&test, delta, false), 0.0), (0.0, 0.0));
    }
    let rest = chain(&test, 1e9, false);
    settle(&test.root);
    assert_eq!(ScrollViewer::vertical_offset(&test.list.sv()), 990.0);
    assert_eq!(ScrollViewer::vertical_offset(&test.outer()), 600.0);
    assert!((rest - (1e9 - 890.0 * 30.0 - 500.0)).abs() < 0.01, "{rest}");
}
