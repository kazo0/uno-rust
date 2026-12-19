//! `Microsoft.UI.Xaml.Controls.Primitives.TabViewListView`: the items list hosting a
//! `TabView`'s tabs (CTRL-03).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/TabView/TabViewListView.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TabView/TabViewListView.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.TabViewListView
//!
//! The model base `ListView` (`ListViewBase -> Selector -> ItemsControl`) arrives with 08-07, so
//! this wave chains to `ItemsControl` (the nearest implemented base) and uses the Phase 7
//! container generator: `GetContainerForItemOverride` returns a `TabViewItem`,
//! `IsItemItsOwnContainerOverride` accepts a `TabViewItem` item, and
//! `PrepareContainerForItemOverride` links the container to its parent `TabView` and pushes
//! the TabView's `TabWidthMode`/`CloseButtonOverlayMode` (:71-95).
//!
//! `OnItemsChanged` (:50-60) forwards the change to the parent `TabView` (`OnItemsChanged`) and
//! `UpdateBottomBorderVisualState` (:97-108) drives `LeftBottomBorderLineShort/Normal` and
//! `RightBottomBorderLineShort/Normal` from the selected index.
//!
//! **Drag reorder.** WinUI delegates the drag gesture to ListViewBase's drag/drop machinery
//! (`CanDragItems`/`CanReorderItems`/`AllowDrop`); with ListViewBase not yet implemented, this
//! port drives the same gesture on the list view's pointer route: a left press records the
//! pressed tab, a move past the drag threshold captures the pointer and raises
//! `TabView.TabDragStarting` (cancellable), the tab enters its `Dragging` state, and the
//! release reorders `TabItems` when `CanReorderTabs`/`CanReorderItems` are true, raises
//! `TabDragCompleted` with the `DataPackageOperation` result, and raises `TabDroppedOutside`
//! when the release lands outside the strip. No OS window is opened (Phase 5 D-10 in-window
//! scope); the tear-out event args are raised as typed args only.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_UIELEMENT_POINTERCANCELED, EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERMOVED, EVENT_UIELEMENT_POINTERPRESSED,
    EVENT_UIELEMENT_POINTERRELEASED, PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_LISTVIEWBASE_CANDRAGITEMS,
    PROP_LISTVIEWBASE_CANREORDERITEMS, TYPE_TABVIEWITEM,
};
use uno_props::{ClassVTable, CollectionChange, DependencyObject, RoutedEventArgs, Value};

use crate::event_manager::add_handler_record;
use crate::items_control::{
    ITEMS_CONTROL_VTABLE, ItemsControl, ItemsControlOverrides,
};
use crate::pointer::PointerRoutedEventArgs;
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::tabs::tab_view;
use crate::tabs::tab_view_item::TabViewItem;
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

/// The drag threshold in window pixels (WinUI uses `SM_CXDRAG * 2`; 8px here is the same
/// gesture shape in headless tests).
const DRAG_THRESHOLD: f64 = 8.0;

/// `DataPackageOperation.None` (the release landed outside the strip).
pub(crate) const DROP_RESULT_NONE: i64 = 0;
/// `DataPackageOperation.Move` (the release landed on the strip).
pub(crate) const DROP_RESULT_MOVE: i64 = 2;

#[derive(Default)]
struct TabViewListViewData {
    tracking: bool,
    pointer_id: i32,
    start_x: f64,
    start_y: f64,
    dragging: bool,
    source_index: i32,
    target_index: i32,
}

thread_local! {
    static LIST_VIEW_DATA: RefCell<Vec<(Weak<DependencyObject>, TabViewListViewData)>> =
        const { RefCell::new(Vec::new()) };
}

fn with_data<R>(
    list_view: &DependencyObject,
    f: impl FnOnce(&mut TabViewListViewData) -> R,
) -> Option<R> {
    LIST_VIEW_DATA.with(|cells| {
        let mut cells = cells.borrow_mut();
        cells.retain(|(key, _)| key.upgrade().is_some());
        let position = cells
            .iter()
            .position(|(key, _)| key.upgrade().is_some_and(|key| std::ptr::eq(&*key, list_view)))?;
        Some(f(&mut cells[position].1))
    })
}

static TAB_VIEW_LIST_VIEW_OVERRIDES: ItemsControlOverrides = ItemsControlOverrides {
    get_container_for_item_override: Some(get_container_for_item_override),
    prepare_container_for_item_override: Some(prepare_container_for_item_override),
    is_item_its_own_container_override: Some(is_item_its_own_container_override),
    on_items_changed: Some(on_items_changed),
    ..ItemsControlOverrides::NONE
};

pub(crate) static TAB_VIEW_LIST_VIEW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(uno_meta::tables::TYPE_TABVIEWLISTVIEW),
    base: Some(&ITEMS_CONTROL_VTABLE),
    create: Some(create_tab_view_list_view),
    for_each_child: ITEMS_CONTROL_VTABLE.for_each_child,
    drain_class_data: ITEMS_CONTROL_VTABLE.drain_class_data,
    overrides: Some(&TAB_VIEW_LIST_VIEW_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_tab_view_list_view(type_index: TypeIndex) -> Strong<DependencyObject> {
    let list_view = ItemsControl::create_derived(type_index, &TAB_VIEW_LIST_VIEW_VTABLE);
    LIST_VIEW_DATA.with(|cells| {
        cells.borrow_mut().push((list_view.downgrade(), TabViewListViewData::default()));
    });
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERPRESSED, on_pointer_pressed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERMOVED, on_pointer_moved as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, on_pointer_released as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCANCELED, on_pointer_canceled as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_pointer_capture_lost as RoutedEventHandlerFn),
    ] {
        add_handler_record(&list_view, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    list_view
}

/// `GetContainerForItemOverride` (TabViewListView.cpp:33-36): a `TabViewItem`.
fn get_container_for_item_override(_control: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    TabViewItem::create()
}

/// `IsItemItsOwnContainerOverride` (TabViewListView.cpp:38-46).
fn is_item_its_own_container_override(
    _control: &Strong<DependencyObject>,
    item: &Value,
) -> bool {
    matches!(item, Value::Object(object)
        if is_assignable_from(TypeIndex(TYPE_TABVIEWITEM), object.type_index()))
}

/// `PrepareContainerForItemOverride` (TabViewListView.cpp:71-95).
fn prepare_container_for_item_override(
    control: &Strong<DependencyObject>,
    element: &Strong<DependencyObject>,
    item: &Value,
) {
    if is_assignable_from(TypeIndex(TYPE_TABVIEWITEM), element.type_index()) {
        if TabViewItem::parent_tab_view(element).is_none()
            && let Some(tab_view) = parent_tab_view(control)
        {
            TabViewItem::set_parent_tab_view(element, Some(&tab_view));
            TabViewItem::on_tab_view_width_mode_changed(
                element,
                tab_view::tab_width_mode(&tab_view),
            );
            TabViewItem::on_close_button_overlay_mode_changed(
                element,
                tab_view::close_button_overlay_mode(&tab_view),
            );
        }
        if let Some(tab_view) = TabViewItem::parent_tab_view(element) {
            tab_view::update_tab_widths(&tab_view);
        }
    }
    ItemsControl::prepare_container_for_item_override_default(control, element, item);
    // A data item's generated container takes the TabView's current selection and content.
    if is_assignable_from(TypeIndex(TYPE_TABVIEWITEM), element.type_index())
        && let Some(tab_view) = parent_tab_view(control)
    {
        let selected = tab_view::selected_item(&tab_view);
        if selected != Value::Null && selected == *item {
            let _ = TabViewItem::set_is_selected(element, true);
            tab_view::update_tab_content(&tab_view);
        }
    }
}

/// `OnItemsChanged` (TabViewListView.cpp:50-60).
fn on_items_changed(control: &Strong<DependencyObject>, change: CollectionChange, index: u32) {
    if let Some(tab_view) = parent_tab_view(control) {
        tab_view::on_list_view_items_changed(&tab_view, change, index);
    }
    update_bottom_border_visual_state(control);
}

/// The owning `TabView`: the first `TabView` ancestor.
fn parent_tab_view(list_view: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    let mut node = list_view.parent();
    while let Some(current) = node {
        if tab_view::is_tab_view(&current) {
            return Some(current);
        }
        node = current.parent();
    }
    None
}

/// `UpdateBottomBorderVisualState` (TabViewListView.cpp:97-108).
pub(crate) fn update_bottom_border_visual_state(list_view: &Strong<DependencyObject>) {
    let selected_index = parent_tab_view(list_view)
        .map(|tab_view| tab_view::selected_index(&tab_view))
        .unwrap_or(-1);
    let item_count = item_count(list_view);
    VisualStateManager::go_to_state(
        list_view,
        if selected_index == 0 {
            "LeftBottomBorderLineShort"
        } else {
            "LeftBottomBorderLineNormal"
        },
        false,
    );
    VisualStateManager::go_to_state(
        list_view,
        if selected_index == item_count - 1 {
            "RightBottomBorderLineShort"
        } else {
            "RightBottomBorderLineNormal"
        },
        false,
    );
}

fn item_count(list_view: &DependencyObject) -> i32 {
    let items = ItemsControl::items(list_view);
    crate::item_collection::ItemCollection::size(&items) as i32
}

/// The `TabViewItem` container under `source` on the pointer route.
fn tab_item_for_source(
    list_view: &Strong<DependencyObject>,
    source: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    let mut node = Some(source.clone());
    while let Some(current) = node {
        if is_assignable_from(TypeIndex(TYPE_TABVIEWITEM), current.type_index())
            && ItemsControl::index_from_container(list_view, &current) >= 0
        {
            return Some(current);
        }
        if current.ptr_eq(list_view) {
            return None;
        }
        node = current.parent();
    }
    None
}

/// The index of the tab item under the pointer (window point mapped into each item's local
/// space), or -1 when the pointer is over no item.
fn target_index_at(
    list_view: &Strong<DependencyObject>,
    pointer: &PointerRoutedEventArgs,
) -> i32 {
    let count = item_count(list_view);
    for index in 0..count {
        let Some(item) = ItemsControl::container_from_index(list_view, index as u32) else {
            continue;
        };
        let point = pointer.get_current_point(Some(&item));
        let size = UIElement::render_size(&item);
        if point.position.x >= 0.0
            && point.position.y >= 0.0
            && point.position.x < f64::from(size.width)
            && point.position.y < f64::from(size.height)
        {
            return index;
        }
    }
    -1
}

fn inside_list_view(list_view: &Strong<DependencyObject>, pointer: &PointerRoutedEventArgs) -> bool {
    let point = pointer.get_current_point(Some(list_view));
    let size = UIElement::render_size(list_view);
    let width = match list_view.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALWIDTH)) {
        Value::F64(value) if value > 0.0 => value,
        _ => f64::from(size.width),
    };
    let height = match list_view.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_ACTUALHEIGHT)) {
        Value::F64(value) if value > 0.0 => value,
        _ => f64::from(size.height),
    };
    point.position.x >= 0.0
        && point.position.y >= 0.0
        && point.position.x <= width
        && point.position.y <= height
}

extern "C" fn on_pointer_pressed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(list_view) = Weak::from_ref(sender).upgrade() else { return };
    let Some(pointer) = args.payload::<PointerRoutedEventArgs>() else { return };
    if !pointer.current_point().properties.is_left_button_pressed {
        return;
    }
    let Some(source) = args.original_source().cloned() else { return };
    let Some(tab_item) = tab_item_for_source(&list_view, &source) else {
        return;
    };
    let index = ItemsControl::index_from_container(&list_view, &tab_item);
    let point = pointer.current_point().position;
    with_data(&list_view, |data| {
        data.tracking = true;
        data.pointer_id = pointer.pointer().pointer_id();
        data.start_x = point.x;
        data.start_y = point.y;
        data.dragging = false;
        data.source_index = index;
        data.target_index = index;
    });
}

extern "C" fn on_pointer_moved(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(list_view) = Weak::from_ref(sender).upgrade() else { return };
    let Some(pointer) = args.payload::<PointerRoutedEventArgs>() else { return };
    let pointer_id = pointer.pointer().pointer_id();
    let point = pointer.current_point().position;
    let pressed = pointer.current_point().properties.is_left_button_pressed;
    let (tracking, dragging) = with_data(&list_view, |data| {
        if !data.tracking || data.pointer_id != pointer_id {
            return (false, false);
        }
        (true, data.dragging)
    })
    .unwrap_or((false, false));
    if !tracking {
        return;
    }
    if !dragging {
        if !pressed {
            with_data(&list_view, |data| data.tracking = false);
            return;
        }
        let (start_x, start_y, source_index) = with_data(&list_view, |data| {
            (data.start_x, data.start_y, data.source_index)
        })
        .unwrap_or((0.0, 0.0, -1));
        if (point.x - start_x).abs() < DRAG_THRESHOLD && (point.y - start_y).abs() < DRAG_THRESHOLD {
            return;
        }
        if source_index < 0 {
            with_data(&list_view, |data| data.tracking = false);
            return;
        }
        let Some(tab_view) = parent_tab_view(&list_view) else {
            with_data(&list_view, |data| data.tracking = false);
            return;
        };
        if !tab_view::can_drag_tabs(&tab_view) {
            with_data(&list_view, |data| data.tracking = false);
            return;
        }
        let Some(container) = ItemsControl::container_from_index(&list_view, source_index as u32) else {
            with_data(&list_view, |data| data.tracking = false);
            return;
        };
        let item = ItemsControl::item_from_container(&list_view, &container);
        if tab_view::raise_tab_drag_starting(&tab_view, item, &container) {
            with_data(&list_view, |data| data.tracking = false);
            return;
        }
        with_data(&list_view, |data| data.dragging = true);
        UIElement::capture_pointer(&list_view, &pointer.pointer());
        tab_view::on_tab_drag_started(&tab_view, &container);
        let target = target_index_at(&list_view, pointer);
        with_data(&list_view, |data| {
            data.target_index = if target < 0 { data.source_index } else { target };
        });
        return;
    }
    let target = target_index_at(&list_view, pointer);
    if target >= 0 {
        with_data(&list_view, |data| data.target_index = target);
    }
}

extern "C" fn on_pointer_released(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(list_view) = Weak::from_ref(sender).upgrade() else { return };
    let Some(pointer) = args.payload::<PointerRoutedEventArgs>().cloned() else { return };
    let pointer_id = pointer.pointer().pointer_id();
    let state = with_data(&list_view, |data| {
        if !data.tracking || data.pointer_id != pointer_id {
            return None;
        }
        let state = (data.dragging, data.source_index, data.target_index);
        data.tracking = false;
        data.dragging = false;
        Some(state)
    })
    .flatten();
    let Some((dragging, source_index, mut target_index)) = state else {
        return;
    };
    if !dragging {
        return;
    }
    let Some(tab_view) = parent_tab_view(&list_view) else {
        return;
    };
    let target_at_release = target_index_at(&list_view, &pointer);
    if target_at_release >= 0 {
        target_index = target_at_release;
    }
    let inside = inside_list_view(&list_view, &pointer);
    let drop_result = if inside { DROP_RESULT_MOVE } else { DROP_RESULT_NONE };
    let Some(container) = ItemsControl::container_from_index(&list_view, source_index as u32) else {
        return;
    };
    let item = ItemsControl::item_from_container(&list_view, &container);
    if inside
        && target_index >= 0
        && target_index != source_index
        && tab_view::can_reorder_tabs(&tab_view)
    {
        tab_view::move_tab(&tab_view, source_index, target_index);
    }
    UIElement::release_pointer_capture(&list_view, &pointer.pointer());
    tab_view::on_tab_drag_finished(&tab_view, item, Some(&container), drop_result);
}

extern "C" fn on_pointer_canceled(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(list_view) = Weak::from_ref(sender).upgrade() else { return };
    finish_cancelled(&list_view);
}

extern "C" fn on_pointer_capture_lost(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(list_view) = Weak::from_ref(sender).upgrade() else { return };
    finish_cancelled(&list_view);
}

fn finish_cancelled(list_view: &Strong<DependencyObject>) {
    let state = with_data(list_view, |data| {
        let dragging = data.dragging;
        let source_index = data.source_index;
        data.tracking = false;
        data.dragging = false;
        (dragging, source_index)
    });
    let Some((true, source_index)) = state else {
        return;
    };
    let Some(tab_view) = parent_tab_view(list_view) else {
        return;
    };
    let Some(container) = container_at(list_view, source_index) else {
        return;
    };
    let item = ItemsControl::item_from_container(list_view, &container);
    tab_view::on_tab_drag_finished(&tab_view, item, Some(&container), DROP_RESULT_NONE);
}

fn container_at(
    list_view: &Strong<DependencyObject>,
    index: i32,
) -> Option<Strong<DependencyObject>> {
    if index < 0 {
        return None;
    }
    ItemsControl::container_from_index(list_view, index as u32)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.TabViewListView`; instances are
/// `Strong<DependencyObject>`.
pub struct TabViewListView;

impl TabViewListView {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TAB_VIEW_LIST_VIEW_VTABLE
    }

    /// Creates a `TabViewListView`.
    pub fn create() -> Strong<DependencyObject> {
        create_tab_view_list_view(TypeIndex(uno_meta::tables::TYPE_TABVIEWLISTVIEW))
    }

    /// `CanReorderItems` (the ListViewBase property the Fluent template binds to
    /// `TabView.CanReorderTabs`).
    pub fn can_reorder_items(list_view: &DependencyObject) -> bool {
        matches!(
            list_view.get_value(PropertyIndex(PROP_LISTVIEWBASE_CANREORDERITEMS)),
            Value::Bool(true)
        )
    }

    /// `CanDragItems`.
    pub fn can_drag_items(list_view: &DependencyObject) -> bool {
        matches!(
            list_view.get_value(PropertyIndex(PROP_LISTVIEWBASE_CANDRAGITEMS)),
            Value::Bool(true)
        )
    }

    /// `ContainerFromIndex` on the list's ItemsControl surface.
    pub fn container_from_index(
        list_view: &DependencyObject,
        index: i32,
    ) -> Option<Strong<DependencyObject>> {
        if index < 0 {
            return None;
        }
        ItemsControl::container_from_index(list_view, index as u32)
    }

    /// `IndexFromContainer`.
    pub fn index_from_container(list_view: &DependencyObject, container: &DependencyObject) -> i32 {
        ItemsControl::index_from_container(list_view, container)
    }

    /// `ItemFromContainer`.
    pub fn item_from_container(list_view: &DependencyObject, container: &DependencyObject) -> Value {
        ItemsControl::item_from_container(list_view, container)
    }
}
