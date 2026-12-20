//! `Microsoft.UI.Xaml.Controls.TabView`: a tabbed container with a tab strip, add/close
//! buttons, selection, drag reorder, keyboard navigation and automation peers (CTRL-03, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/TabView/TabView.cpp
//!   winui@14364e6c src/controls/dev/TabView/TabView.h
//!   winui@14364e6c src/controls/dev/TabView/TabView.idl
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TabView/TabView.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TabView/TabView.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.TabView
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TabView.cs
//!
//! Ported from `TabView.cpp` / Uno `TabView.cs`:
//! - `OnApplyTemplate` (:117-196): resolves `TabContainerGrid`, `TabListView` (a
//!   `TabViewListView`), `AddButton`, `TabContentPresenter` and the header/footer/column parts;
//!   hooks the add button's `Click` to `AddTabButtonClick` and the grid's pointer enter/exit
//!   to the tab-strip pointer flag.
//! - `TabItems`/`TabItemsSource` (`OnTabItemsSourcePropertyChanged`, :365-368; Uno
//!   `OnItemsChanged`, :825-900): `TabItems` is the canonical `ItemCollection`; a set
//!   `TabItemsSource` is mirrored into it, and when it is null the list view's items follow
//!   `TabItems` (in WinUI the two share the ListView's collection).
//! - `SelectedIndex`/`SelectedItem`/`SelectionChanged` (`OnSelectedIndexPropertyChanged`,
//!   :261-274; Uno `OnListViewSelectionChanged`, :903-916): selecting an index or item updates
//!   every `TabViewItem.IsSelected`, the `TabContentPresenter` content, the separator opacities
//!   and the bottom-border states, then raises `SelectionChanged`.
//! - `RequestCloseTab` (:1130-1200): raises `TabCloseRequested` on the TabView and
//!   `CloseRequested` on the item; the app removes the tab in its handler (a close button never
//!   removes a tab by itself, as in WinUI).
//! - `AddTabButtonClick` (:515-535): raises the event; `AddTabButtonCommand` execution is not
//!   ported because no `ICommand` implementation exists yet (the property is stored, as on
//!   `Button`).
//! - `UpdateTabWidths` (:1029-1128): `TabWidthMode.Equal` clamps each tab to
//!   `[TabViewItemMinWidth, TabViewItemMaxWidth]` of the available strip width; `SizeToContent`
//!   and `Compact` leave the width to content (`Compact` also switches unselected items to the
//!   `Compact` visual state in `TabViewItem`).
//! - `UpdateTabBottomBorderLineVisualStates`/`UpdateBottomBorderLineVisualStates` (:294-357),
//!   `SetTabSeparatorOpacity` (:198-222), `UpdateTabContent` (Uno :954-1018).
//! - `OnListViewDragItemsStarting`/`Completed` (:951-1030): `TabDragStarting` (cancellable),
//!   `TabDragCompleted` and `TabDroppedOutside`; the tear-out event args are typed types raised
//!   only by an explicit tear-out request, never opening an OS window (Phase 5 D-10 in-window
//!   scope). The drag gesture itself is driven by `TabViewListView` (see its module header).
//! - Keyboard (Task 2 of plan 08-17): Left/Right select the previous/next tab (wrapping),
//!   Home/End the first/last, Ctrl+Tab/Ctrl+Shift+Tab cycle the selection, Delete and Ctrl+F4
//!   request close of the selected closable tab. WinUI's `TabViewItem::OnKeyDown` moves focus
//!   through the close buttons instead (TabViewItem.cpp:542-571) and selects on click/Enter;
//!   the plan's CTRL-03 truth fixes Left/Right/Home/End as selection keys here.
//! - `OnCreateAutomationPeer` (:1400-1403): `TabViewAutomationPeer` (Selection pattern).

use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_TABVIEW_ADDTABBUTTONCLICK, EVENT_TABVIEW_EXTERNALTORNOUTTABSDROPPED,
    EVENT_TABVIEW_EXTERNALTORNOUTTABSDROPPING, EVENT_TABVIEW_SELECTIONCHANGED,
    EVENT_TABVIEW_TABCLOSEREQUESTED, EVENT_TABVIEW_TABDRAGCOMPLETED,
    EVENT_TABVIEW_TABDRAGSTARTING, EVENT_TABVIEW_TABDROPPEDOUTSIDE,
    EVENT_BUTTONBASE_CLICK, EVENT_TABVIEW_TABITEMSCHANGED, EVENT_TABVIEW_TABSTRIPDRAGOVER, EVENT_TABVIEW_TABSTRIPDROP,
    EVENT_TABVIEW_TABTEAROUTREQUESTED, EVENT_TABVIEW_TABTEAROUTWINDOWREQUESTED,
    EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED,
    PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTCONTROL_CONTENTTEMPLATE,
    PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR, PROP_CONTENTPRESENTER_CONTENTTEMPLATE,
    PROP_CONTENTPRESENTER_CONTENTTEMPLATESELECTOR, PROP_CONTROL_PADDING,
    PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_ITEMSCONTROL_ITEMSSOURCE, PROP_ITEMSCONTROL_ITEMTEMPLATE,
    PROP_ITEMSCONTROL_ITEMTEMPLATESELECTOR, PROP_LISTVIEWBASE_CANDRAGITEMS,
    PROP_LISTVIEWBASE_CANREORDERITEMS, PROP_TABVIEW_ADDTABBUTTONCOMMAND,
    PROP_TABVIEW_ADDTABBUTTONCOMMANDPARAMETER, PROP_TABVIEW_ALLOWDROPTABS,
    PROP_TABVIEW_CANDRAGTABS, PROP_TABVIEW_CANREORDERTABS, PROP_TABVIEW_CANTEAROUTTABS,
    PROP_TABVIEW_CLOSEBUTTONOVERLAYMODE, PROP_TABVIEW_ISADDTABBUTTONVISIBLE,
    PROP_TABVIEW_SELECTEDINDEX, PROP_TABVIEW_SELECTEDITEM, PROP_TABVIEW_TABITEMS,
    PROP_TABVIEW_TABITEMSSOURCE, PROP_TABVIEW_TABITEMTEMPLATE,
    PROP_TABVIEW_TABITEMTEMPLATESELECTOR, PROP_TABVIEW_TABSTRIPFOOTER,
    PROP_TABVIEW_TABSTRIPFOOTERTEMPLATE, PROP_TABVIEW_TABSTRIPHEADER,
    PROP_TABVIEW_TABSTRIPHEADERTEMPLATE, PROP_TABVIEW_TABWIDTHMODE, PROP_UIELEMENT_ALLOWDROP,
    PROP_UIELEMENT_OPACITY, PROP_UIELEMENT_VISIBILITY, TYPE_TABVIEW, TYPE_TABVIEWITEM,
};
use uno_props::events::{HandlerToken, raise_direct_event};
use uno_props::{
    ClassVTable, CollectionChange, CollectionSource, DependencyObject, PropertyChange,
    PropertyError, RoutedEventArgs, StructValue, Value,
};
use uno_types::Thickness;

use crate::content_presenter::ContentPresenter;
use crate::control::{CONTROL_VTABLE, Control, ControlData, create_control_with};
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::item_collection::ItemCollection;
use crate::items_control::ItemsControl;
use crate::keyboard::KeyRoutedEventArgs;
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::tabs::tab_view_automation_peer;
use crate::tabs::tab_view_item::{self, TabViewItem, WIDTH_MODE_EQUAL};
use crate::tabs::tab_view_list_view::TabViewListView;
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

/// `VirtualKey.Tab`.
const VK_TAB: u32 = 9;
/// `VirtualKey.End`.
const VK_END: u32 = 35;
/// `VirtualKey.Home`.
const VK_HOME: u32 = 36;
/// `VirtualKey.Left`.
const VK_LEFT: u32 = 37;
/// `VirtualKey.Right`.
const VK_RIGHT: u32 = 39;
/// `VirtualKey.Delete`.
const VK_DELETE: u32 = 46;
/// `VirtualKey.F4`.
const VK_F4: u32 = 115;

/// `TabViewItemMinWidth` / `TabViewItemMaxWidth` (TabView_themeresources.xaml).
const TAB_MIN_WIDTH: f64 = 100.0;
/// `TabViewItemMaxWidth`.
const TAB_MAX_WIDTH: f64 = 240.0;

/// `TabViewTabCloseRequestedEventArgs`: `Item` (the tab's data item) and `Tab` (the container).
#[derive(Clone)]
pub struct TabViewTabCloseRequestedEventArgs {
    /// `Item`.
    pub item: Value,
    /// `Tab`.
    pub tab: Option<Strong<DependencyObject>>,
}

/// `TabViewTabDroppedOutsideEventArgs`.
#[derive(Clone)]
pub struct TabViewTabDroppedOutsideEventArgs {
    /// `Item`.
    pub item: Value,
    /// `Tab`.
    pub tab: Option<Strong<DependencyObject>>,
}

/// `TabViewTabDragStartingEventArgs`: `Cancel` is writable by a handler; `Data` is a
/// `DataPackage` in WinUI and stays `Value::Null` while no `DataPackage` type exists.
#[derive(Clone)]
pub struct TabViewTabDragStartingEventArgs {
    /// `Cancel`.
    pub cancel: bool,
    /// `Data`.
    pub data: Value,
    /// `Item`.
    pub item: Value,
    /// `Tab`.
    pub tab: Option<Strong<DependencyObject>>,
}

/// `TabViewTabDragCompletedEventArgs`: `DropResult` is a `DataPackageOperation` value
/// (`None = 0`, `Copy = 1`, `Move = 2`, `Link = 4`).
#[derive(Clone)]
pub struct TabViewTabDragCompletedEventArgs {
    /// `DropResult`.
    pub drop_result: i64,
    /// `Item`.
    pub item: Value,
    /// `Tab`.
    pub tab: Option<Strong<DependencyObject>>,
}

/// `TabViewTabTearOutWindowRequestedEventArgs` (raised as typed args only; no OS window is
/// opened in the in-window milestone, Phase 5 D-10).
#[derive(Clone)]
pub struct TabViewTabTearOutWindowRequestedEventArgs {
    /// `Items`.
    pub items: Vec<Value>,
    /// `Tabs`.
    pub tabs: Vec<Strong<DependencyObject>>,
    /// `NewWindowId` (`Microsoft.UI.WindowId`).
    pub new_window_id: i64,
}

/// `TabViewTabTearOutRequestedEventArgs`.
#[derive(Clone)]
pub struct TabViewTabTearOutRequestedEventArgs {
    /// `Items`.
    pub items: Vec<Value>,
    /// `Tabs`.
    pub tabs: Vec<Strong<DependencyObject>>,
    /// `NewWindowId`.
    pub new_window_id: i64,
}

/// `TabViewExternalTornOutTabsDroppingEventArgs`.
#[derive(Clone)]
pub struct TabViewExternalTornOutTabsDroppingEventArgs {
    /// `Items`.
    pub items: Vec<Value>,
    /// `Tabs`.
    pub tabs: Vec<Strong<DependencyObject>>,
    /// `DropIndex`.
    pub drop_index: i32,
    /// `AllowDrop`.
    pub allow_drop: bool,
}

/// `TabViewExternalTornOutTabsDroppedEventArgs`.
#[derive(Clone)]
pub struct TabViewExternalTornOutTabsDroppedEventArgs {
    /// `Items`.
    pub items: Vec<Value>,
    /// `Tabs`.
    pub tabs: Vec<Strong<DependencyObject>>,
    /// `DropIndex`.
    pub drop_index: i32,
}

/// `IVectorChangedEventArgs` payload of `TabItemsChanged`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabViewTabItemsChangedEventArgs {
    /// `CollectionChange` value (`Reset = 0`, `ItemInserted = 1`, `ItemRemoved = 2`,
    /// `ItemChanged = 3`).
    pub collection_change: i64,
    /// The index the change applies to.
    pub index: u32,
}

/// `SelectionChangedEventArgs` payload of `SelectionChanged`.
#[derive(Clone)]
pub struct TabViewSelectionChangedEventArgs {
    /// `AddedItems`.
    pub added_items: Vec<Value>,
    /// `RemovedItems`.
    pub removed_items: Vec<Value>,
}

/// `AddTabButtonClick` carries the click's `object` args; the click's `OriginalSource` is the
/// add button on the routed args.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TabViewAddTabButtonClickEventArgs;

/// `DataPackageOperation.None` (the drop landed outside the strip).
const DROP_RESULT_NONE: i64 = 0;

/// `TabViewCloseButtonOverlayMode` values (defined beside `TabViewItem`).
pub use crate::tabs::tab_view_item::{
    CLOSE_OVERLAY_ALWAYS, CLOSE_OVERLAY_AUTO, CLOSE_OVERLAY_ON_POINTER_OVER,
};

struct TabViewData {
    tab_items: Strong<DependencyObject>,
    link: u64,
    token: u64,
    source: Option<(Rc<dyn CollectionSource>, u64)>,
    list_view: Option<Weak<DependencyObject>>,
    add_button: Option<Weak<DependencyObject>>,
    tab_content_presenter: Option<Weak<DependencyObject>>,
    container_grid: Option<Weak<DependencyObject>>,
    add_button_token: Option<HandlerToken>,
    grid_pointer_entered_token: Option<HandlerToken>,
    grid_pointer_exited_token: Option<HandlerToken>,
    syncing_selection: bool,
    syncing_list: bool,
    reordering: bool,
    pointer_in_tabstrip: bool,
    is_item_being_dragged: bool,
    last_available_width: f64,
}

thread_local! {
    static LINKS: std::cell::RefCell<Vec<(u64, Weak<DependencyObject>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

fn link_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

fn control_for(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr() as u64;
    LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, control)| control.upgrade())
    })
}

fn with_data<R>(tab_view: &DependencyObject, f: impl FnOnce(&mut TabViewData) -> R) -> Option<R> {
    tab_view
        .class_data_mut::<ControlData, _>(|data| {
            data.extra
                .as_mut()
                .and_then(|extra| extra.downcast_mut::<TabViewData>())
                .map(f)
        })
        .flatten()
}

pub(crate) static TAB_VIEW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TABVIEW),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_tab_view),
    on_property_changed: Some(tab_view_property_changed),
    default_value: Some(tab_view_default_value),
    for_each_child: CONTROL_VTABLE.for_each_child,
    drain_class_data: Some(tab_view_drain_class_data),
    on_apply_template: Some(tab_view_on_apply_template),
    measure_override: Some(tab_view_measure),
    on_create_automation_peer: Some(tab_view_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_tab_view(type_index: TypeIndex) -> Strong<DependencyObject> {
    let tab_view = create_control_with(type_index, &TAB_VIEW_VTABLE);
    let items = ItemCollection::create();
    let link = NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    LINKS.with(|links| links.borrow_mut().push((link, tab_view.downgrade())));
    let token = ItemCollection::add_vector_changed(&items, on_tab_items_vector_changed, link_ctx(link));
    let _ = tab_view.set_value_internal(PropertyIndex(PROP_TABVIEW_TABITEMS), Value::Object(items.clone()));
    tab_view.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(TabViewData {
            tab_items: items,
            link,
            token,
            source: None,
            list_view: None,
            add_button: None,
            tab_content_presenter: None,
            container_grid: None,
            add_button_token: None,
            grid_pointer_entered_token: None,
            grid_pointer_exited_token: None,
            syncing_selection: false,
            syncing_list: false,
            reordering: false,
            pointer_in_tabstrip: false,
            is_item_being_dragged: false,
            last_available_width: 0.0,
        }));
    });
    add_handler_record(
        &tab_view,
        EventIndex(EVENT_UIELEMENT_KEYDOWN),
        on_key_down as RoutedEventHandlerFn,
        std::ptr::null_mut(),
        None,
        false,
    );
    tab_view
}

fn tab_view_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    if let Some(base) = CONTROL_VTABLE.drain_class_data {
        base(object, out);
    }
    let extra = object.class_data_mut::<ControlData, _>(|data| data.extra.take()).flatten();
    let Some(Ok(data)) = extra.map(|extra| extra.downcast::<TabViewData>()) else {
        return;
    };
    let data = *data;
    let _ = LINKS.try_with(|links| links.borrow_mut().retain(|(id, _)| *id != data.link));
    ItemCollection::remove_vector_changed(&data.tab_items, data.token);
    if let Some((source, token)) = data.source {
        source.remove_vector_changed(token);
    }
    if let (Some(token), Some(button)) = (
        data.add_button_token,
        data.add_button.as_ref().and_then(Weak::upgrade),
    ) {
        let _ = remove_handler_record(&button, token);
    }
    if let Some(grid) = data.container_grid.as_ref().and_then(Weak::upgrade) {
        if let Some(token) = data.grid_pointer_entered_token {
            let _ = remove_handler_record(&grid, token);
        }
        if let Some(token) = data.grid_pointer_exited_token {
            let _ = remove_handler_record(&grid, token);
        }
    }
    out.push(data.tab_items);
}

fn tab_view_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        // `TabView.TabItems` is a get-only vector (the XAML content property): reads return the
        // collection the TabView was created with, so `<TabView><TabViewItem/></TabView>` adds
        // to it.
        PROP_TABVIEW_TABITEMS => with_data(object, |data| Value::Object(data.tab_items.clone())),
        PROP_TABVIEW_ISADDTABBUTTONVISIBLE | PROP_TABVIEW_CANREORDERTABS | PROP_TABVIEW_ALLOWDROPTABS => {
            Some(Value::Bool(true))
        }
        PROP_TABVIEW_CANDRAGTABS | PROP_TABVIEW_CANTEAROUTTABS => Some(Value::Bool(false)),
        PROP_TABVIEW_TABWIDTHMODE => Some(Value::Enum(WIDTH_MODE_EQUAL)),
        PROP_TABVIEW_CLOSEBUTTONOVERLAYMODE => Some(Value::Enum(CLOSE_OVERLAY_AUTO)),
        PROP_TABVIEW_SELECTEDINDEX => Some(Value::I32(0)),
        _ => None,
    }
}

fn tab_view_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(tab_view) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_TABVIEW_SELECTEDINDEX => {
            if !with_data(&tab_view, |data| data.syncing_selection).unwrap_or(false) {
                let index = match change.new_value {
                    Value::I32(index) => index,
                    _ => -1,
                };
                select_index_internal(&tab_view, index, true);
            }
        }
        PROP_TABVIEW_SELECTEDITEM => {
            if !with_data(&tab_view, |data| data.syncing_selection).unwrap_or(false) {
                let index = index_of_value(&tab_view, &change.new_value);
                select_index_internal(&tab_view, index, true);
            }
        }
        PROP_TABVIEW_TABITEMSSOURCE => on_tab_items_source_changed(&tab_view, &change.new_value),
        PROP_TABVIEW_TABWIDTHMODE => {
            update_all_width_modes(&tab_view);
            update_tab_widths(&tab_view);
        }
        PROP_TABVIEW_CLOSEBUTTONOVERLAYMODE => update_all_overlay_modes(&tab_view),
        PROP_TABVIEW_ISADDTABBUTTONVISIBLE => update_add_button_visibility(&tab_view),
        PROP_TABVIEW_CANDRAGTABS | PROP_TABVIEW_CANREORDERTABS | PROP_TABVIEW_ALLOWDROPTABS => {
            sync_list_view_dragging(&tab_view)
        }
        PROP_TABVIEW_TABITEMTEMPLATE
        | PROP_TABVIEW_TABITEMTEMPLATESELECTOR
        | PROP_CONTROL_PADDING => sync_list_view_template(&tab_view),
        _ => {}
    }
}

/// `MeasureOverride` (Uno TabView.cs:1104-1112): a changed available width recomputes the
/// equal tab widths before the template root is measured.
fn tab_view_measure(element: &DependencyObject, available: uno_types::SizeF) -> uno_types::SizeF {
    if let Some(tab_view) = Weak::from_ref(element).upgrade() {
        let changed = with_data(&tab_view, |data| {
            let changed = data.last_available_width != f64::from(available.width);
            data.last_available_width = f64::from(available.width);
            changed
        })
        .unwrap_or(false);
        if changed {
            update_tab_widths(&tab_view);
        }
    }
    match CONTROL_VTABLE.measure_override {
        Some(measure) => measure(element, available),
        None => uno_types::SizeF::default(),
    }
}

fn tab_view_on_apply_template(tab_view: &Strong<DependencyObject>) {
    // Detach handlers from the previous template's parts.
    let old = with_data(tab_view, |data| {
        (
            data.add_button_token.take(),
            data.add_button.as_ref().and_then(Weak::upgrade),
            data.grid_pointer_entered_token.take(),
            data.grid_pointer_exited_token.take(),
            data.container_grid.as_ref().and_then(Weak::upgrade),
        )
    });
    if let Some((add_token, add_button, enter_token, exit_token, grid)) = old {
        if let (Some(token), Some(button)) = (add_token, add_button) {
            let _ = remove_handler_record(&button, token);
        }
        if let Some(grid) = grid {
            if let Some(token) = enter_token {
                let _ = remove_handler_record(&grid, token);
            }
            if let Some(token) = exit_token {
                let _ = remove_handler_record(&grid, token);
            }
        }
    }

    let tab_content_presenter = Control::get_template_child(tab_view, "TabContentPresenter");
    let container_grid = Control::get_template_child(tab_view, "TabContainerGrid");
    let list_view = Control::get_template_child(tab_view, "TabListView");
    let add_button = Control::get_template_child(tab_view, "AddButton");
    with_data(tab_view, |data| {
        data.tab_content_presenter = tab_content_presenter.as_ref().map(Strong::downgrade);
        data.container_grid = container_grid.as_ref().map(Strong::downgrade);
        data.list_view = list_view.as_ref().map(Strong::downgrade);
        data.add_button = add_button.as_ref().map(Strong::downgrade);
    });
    if let Some(button) = add_button {
        let token = UIElement::add_handler(
            &button,
            EventIndex(EVENT_BUTTONBASE_CLICK),
            on_add_button_click,
            std::ptr::null_mut(),
            None,
            false,
        );
        with_data(tab_view, |data| data.add_button_token = Some(token));
    }
    if let Some(grid) = container_grid {
        let enter = UIElement::add_handler(
            &grid,
            EventIndex(EVENT_UIELEMENT_POINTERENTERED),
            on_grid_pointer_entered,
            std::ptr::null_mut(),
            None,
            false,
        );
        let exit = UIElement::add_handler(
            &grid,
            EventIndex(EVENT_UIELEMENT_POINTEREXITED),
            on_grid_pointer_exited,
            std::ptr::null_mut(),
            None,
            false,
        );
        with_data(tab_view, |data| {
            data.grid_pointer_entered_token = Some(enter);
            data.grid_pointer_exited_token = Some(exit);
        });
    }
    sync_list_view_template(tab_view);
    sync_list_view_dragging(tab_view);
    sync_list_view_items(tab_view);
    update_all_width_modes(tab_view);
    update_all_overlay_modes(tab_view);
    update_add_button_visibility(tab_view);
    ensure_selection(tab_view);
    update_bottom_border_states(tab_view);
    update_tab_widths(tab_view);
}

// ---- collection plumbing --------------------------------------------------------------------

fn collection_of(value: &Value) -> Option<Rc<dyn CollectionSource>> {
    let Value::Object(object) = value else {
        return None;
    };
    object.class().find_collection().and_then(|hook| hook(object))
}

fn snapshot(source: &dyn CollectionSource) -> Vec<Value> {
    (0..source.size()).filter_map(|index| source.get_at(index)).collect()
}

fn snapshot_items(tab_view: &DependencyObject) -> Vec<Value> {
    let items = tab_items(tab_view);
    (0..ItemCollection::size(&items))
        .filter_map(|index| ItemCollection::get_at(&items, index).ok())
        .collect()
}

extern "C" fn on_tab_items_vector_changed(ctx: *mut c_void, change: CollectionChange, index: u32) {
    let Some(tab_view) = control_for(ctx) else {
        return;
    };
    raise_tab_items_changed(&tab_view, change, index);
    if with_data(&tab_view, |data| data.reordering).unwrap_or(false) {
        update_bottom_border_states(&tab_view);
        return;
    }
    fix_selection_after_items(&tab_view);
    sync_list_view_items(&tab_view);
    update_tab_widths(&tab_view);
    update_separators(&tab_view);
    update_bottom_border_states(&tab_view);
}

extern "C" fn on_source_vector_changed(ctx: *mut c_void, _change: CollectionChange, _index: u32) {
    let Some(tab_view) = control_for(ctx) else {
        return;
    };
    let Some(source) = with_data(&tab_view, |data| data.source.as_ref().map(|(s, _)| Rc::clone(s))).flatten() else {
        return;
    };
    let items = tab_items(&tab_view);
    ItemCollection::replace_all(&items, snapshot(&*source));
}

fn raise_tab_items_changed(tab_view: &Strong<DependencyObject>, change: CollectionChange, index: u32) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(tab_view.clone()));
    args.set_payload(TabViewTabItemsChangedEventArgs {
        collection_change: change as i64,
        index,
    });
    raise_direct_event(
        tab_view,
        EventIndex(EVENT_TABVIEW_TABITEMSCHANGED),
        &mut args,
    );
}

fn on_tab_items_source_changed(tab_view: &Strong<DependencyObject>, value: &Value) {
    let old = with_data(tab_view, |data| data.source.take()).flatten();
    if let Some((source, token)) = old {
        source.remove_vector_changed(token);
    }
    let items = tab_items(tab_view);
    match collection_of(value) {
        Some(source) => {
            let link = with_data(tab_view, |data| data.link).unwrap_or(0);
            let token = source.add_vector_changed(on_source_vector_changed, link_ctx(link));
            with_data(tab_view, |data| data.source = Some((Rc::clone(&source), token)));
            ItemCollection::replace_all(&items, snapshot(&*source));
        }
        None => ItemCollection::clear(&items),
    }
    sync_list_view_items(tab_view);
}

// ---- parts ---------------------------------------------------------------------------------

fn list_view(tab_view: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(tab_view, |data| data.list_view.as_ref().and_then(Weak::upgrade)).flatten()
}

fn add_button(tab_view: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(tab_view, |data| data.add_button.as_ref().and_then(Weak::upgrade)).flatten()
}

fn tab_content_presenter(tab_view: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(tab_view, |data| data.tab_content_presenter.as_ref().and_then(Weak::upgrade)).flatten()
}

fn sync_list_view_template(tab_view: &DependencyObject) {
    let Some(lv) = list_view(tab_view) else { return };
    let _ = lv.set_value(
        PropertyIndex(PROP_ITEMSCONTROL_ITEMTEMPLATE),
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_TABITEMTEMPLATE)),
    );
    let _ = lv.set_value(
        PropertyIndex(PROP_ITEMSCONTROL_ITEMTEMPLATESELECTOR),
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_TABITEMTEMPLATESELECTOR)),
    );
    let _ = lv.set_value(
        PropertyIndex(PROP_CONTROL_PADDING),
        tab_view.get_value(PropertyIndex(PROP_CONTROL_PADDING)),
    );
}

fn sync_list_view_dragging(tab_view: &DependencyObject) {
    let Some(lv) = list_view(tab_view) else { return };
    let _ = lv.set_value(
        PropertyIndex(PROP_LISTVIEWBASE_CANDRAGITEMS),
        Value::Bool(can_drag_tabs(tab_view)),
    );
    let _ = lv.set_value(
        PropertyIndex(PROP_LISTVIEWBASE_CANREORDERITEMS),
        Value::Bool(can_reorder_tabs(tab_view)),
    );
    let _ = lv.set_value(
        PropertyIndex(PROP_UIELEMENT_ALLOWDROP),
        Value::Bool(allow_drop_tabs(tab_view)),
    );
}

fn sync_list_view_items(tab_view: &DependencyObject) {
    let Some(lv) = list_view(tab_view) else { return };
    let source = tab_view.get_value(PropertyIndex(PROP_TABVIEW_TABITEMSSOURCE));
    if matches!(source, Value::Object(_)) {
        let _ = ItemsControl::set_items_source(&lv, source);
    } else {
        if matches!(
            lv.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMSSOURCE)),
            Value::Object(_)
        ) {
            let _ = ItemsControl::set_items_source(&lv, Value::Null);
        }
        let values = snapshot_items(tab_view);
        with_data(tab_view, |data| data.syncing_list = true);
        ItemCollection::replace_all(&ItemsControl::items(&lv), values);
        with_data(tab_view, |data| data.syncing_list = false);
    }
}

fn update_add_button_visibility(tab_view: &DependencyObject) {
    let Some(button) = add_button(tab_view) else { return };
    let visible = matches!(
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_ISADDTABBUTTONVISIBLE)),
        Value::Bool(true)
    );
    let _ = button.set_value(
        PropertyIndex(PROP_UIELEMENT_VISIBILITY),
        Value::Enum(if visible { 0 } else { 1 }),
    );
}

fn update_all_width_modes(tab_view: &Strong<DependencyObject>) {
    let mode = tab_width_mode(tab_view);
    let count = tab_items_size(tab_view) as i32;
    for index in 0..count {
        if let Some(item) = tab_item_at(tab_view, index) {
            TabViewItem::on_tab_view_width_mode_changed(&item, mode);
        }
    }
}

fn update_all_overlay_modes(tab_view: &Strong<DependencyObject>) {
    let mode = close_button_overlay_mode(tab_view);
    let count = tab_items_size(tab_view) as i32;
    for index in 0..count {
        if let Some(item) = tab_item_at(tab_view, index) {
            TabViewItem::on_close_button_overlay_mode_changed(&item, mode);
        }
    }
}

// ---- selection and content -----------------------------------------------------------------

fn tab_items(tab_view: &DependencyObject) -> Strong<DependencyObject> {
    with_data(tab_view, |data| data.tab_items.clone())
        .or_else(|| match tab_view.get_value(PropertyIndex(PROP_TABVIEW_TABITEMS)) {
            Value::Object(items) => Some(items),
            _ => None,
        })
        .expect("a TabView is created with its TabItems collection")
}

fn tab_items_size(tab_view: &DependencyObject) -> u32 {
    ItemCollection::size(&tab_items(tab_view))
}

fn item_at(tab_view: &DependencyObject, index: u32) -> Value {
    ItemCollection::get_at(&tab_items(tab_view), index).unwrap_or(Value::Null)
}

fn index_of_value(tab_view: &DependencyObject, value: &Value) -> i32 {
    ItemCollection::index_of(&tab_items(tab_view), value)
}

fn is_tab_view_item_type(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_TABVIEWITEM), object.type_index())
}

fn tab_item_at(tab_view: &DependencyObject, index: i32) -> Option<Strong<DependencyObject>> {
    if index < 0 {
        return None;
    }
    let item = item_at(tab_view, index as u32);
    if let Some(container) = container_from_index(tab_view, index)
        && is_tab_view_item_type(&container)
    {
        return Some(container);
    }
    match item {
        Value::Object(object) if is_tab_view_item_type(&object) => Some(object),
        _ => None,
    }
}

/// `SelectedIndex` as an `i32` (`-1` when nothing is selected).
pub(crate) fn selected_index(tab_view: &DependencyObject) -> i32 {
    match tab_view.get_value(PropertyIndex(PROP_TABVIEW_SELECTEDINDEX)) {
        Value::I32(index) => index,
        _ => -1,
    }
}

/// `SelectedItem`.
pub(crate) fn selected_item(tab_view: &DependencyObject) -> Value {
    tab_view.get_value(PropertyIndex(PROP_TABVIEW_SELECTEDITEM))
}

/// `TabWidthMode`.
pub(crate) fn tab_width_mode(tab_view: &DependencyObject) -> i64 {
    match tab_view.get_value(PropertyIndex(PROP_TABVIEW_TABWIDTHMODE)) {
        Value::Enum(mode) => mode,
        _ => WIDTH_MODE_EQUAL,
    }
}

/// `CloseButtonOverlayMode`.
pub(crate) fn close_button_overlay_mode(tab_view: &DependencyObject) -> i64 {
    match tab_view.get_value(PropertyIndex(PROP_TABVIEW_CLOSEBUTTONOVERLAYMODE)) {
        Value::Enum(mode) => mode,
        _ => CLOSE_OVERLAY_AUTO,
    }
}

/// `CanDragTabs`, or the bound list view's `CanDragItems`.
pub(crate) fn can_drag_tabs(tab_view: &DependencyObject) -> bool {
    let from_tab_view = matches!(
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_CANDRAGTABS)),
        Value::Bool(true)
    );
    let from_list = list_view(tab_view)
        .is_some_and(|lv| TabViewListView::can_drag_items(&lv));
    from_tab_view || from_list
}

/// `CanReorderTabs`, or the bound list view's `CanReorderItems`.
pub(crate) fn can_reorder_tabs(tab_view: &DependencyObject) -> bool {
    let from_tab_view = matches!(
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_CANREORDERTABS)),
        Value::Bool(true)
    );
    let from_list = list_view(tab_view)
        .is_some_and(|lv| TabViewListView::can_reorder_items(&lv));
    from_tab_view || from_list
}

/// `AllowDropTabs`.
fn allow_drop_tabs(tab_view: &DependencyObject) -> bool {
    matches!(
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_ALLOWDROPTABS)),
        Value::Bool(true)
    )
}

/// Whether `object` is a `TabView` (or a subclass).
pub(crate) fn is_tab_view(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_TABVIEW), object.type_index())
}

fn ensure_selection(tab_view: &Strong<DependencyObject>) {
    let count = tab_items_size(tab_view) as i32;
    if count == 0 {
        if selected_index(tab_view) != -1 || selected_item(tab_view) != Value::Null {
            select_index_internal(tab_view, -1, false);
        }
        return;
    }
    let selected = selected_item(tab_view);
    if selected != Value::Null {
        let index = index_of_value(tab_view, &selected);
        if index >= 0 {
            select_index_internal(tab_view, index, false);
            return;
        }
    }
    let index = selected_index(tab_view);
    let index = if (0..count).contains(&index) { index } else { 0 };
    select_index_internal(tab_view, index, false);
}

fn fix_selection_after_items(tab_view: &Strong<DependencyObject>) {
    let count = tab_items_size(tab_view) as i32;
    if count == 0 {
        if selected_item(tab_view) != Value::Null || selected_index(tab_view) != -1 {
            select_index_internal(tab_view, -1, true);
        }
        return;
    }
    let selected = selected_item(tab_view);
    if selected == Value::Null {
        let index = selected_index(tab_view);
        let index = if (0..count).contains(&index) { index } else { 0 };
        select_index_internal(tab_view, index, true);
        return;
    }
    let found = index_of_value(tab_view, &selected);
    if found >= 0 {
        if selected_index(tab_view) != found {
            select_index_internal(tab_view, found, false);
        }
    } else {
        // The selected tab was removed: pick the nearest remaining tab.
        let nearest = selected_index(tab_view).clamp(0, count - 1);
        select_index_internal(tab_view, nearest, true);
    }
}

fn select_index_internal(tab_view: &Strong<DependencyObject>, index: i32, raise_events: bool) {
    if with_data(tab_view, |data| data.syncing_selection).unwrap_or(false) {
        return;
    }
    let count = tab_items_size(tab_view) as i32;
    let clamped = if index < 0 || index >= count { -1 } else { index };
    let old_index = selected_index(tab_view);
    let old_item = selected_item(tab_view);
    let new_item = if clamped >= 0 {
        item_at(tab_view, clamped as u32)
    } else {
        Value::Null
    };
    with_data(tab_view, |data| data.syncing_selection = true);
    for i in 0..count {
        let wanted = i == clamped;
        if let Some(item) = tab_item_at(tab_view, i)
            && TabViewItem::is_selected(&item) != wanted
        {
            let _ = TabViewItem::set_is_selected(&item, wanted);
        }
    }
    let _ = tab_view.set_value(PropertyIndex(PROP_TABVIEW_SELECTEDINDEX), Value::I32(clamped));
    let _ = tab_view.set_value(PropertyIndex(PROP_TABVIEW_SELECTEDITEM), new_item.clone());
    with_data(tab_view, |data| data.syncing_selection = false);
    update_tab_content(tab_view);
    update_separators(tab_view);
    update_bottom_border_states(tab_view);
    update_tab_widths(tab_view);
    if raise_events && (old_index != clamped || old_item != new_item) {
        let args = TabViewSelectionChangedEventArgs {
            added_items: if new_item != Value::Null { vec![new_item] } else { Vec::new() },
            removed_items: if old_item != Value::Null { vec![old_item] } else { Vec::new() },
        };
        let mut routed = RoutedEventArgs::new();
        routed.set_original_source(Some(tab_view.clone()));
        routed.set_payload(args);
        raise_direct_event(tab_view, EventIndex(EVENT_TABVIEW_SELECTIONCHANGED), &mut routed);
    }
}

/// Selects the tab item `item` (a `TabViewItem` container or a data item's container).
pub(crate) fn select_item_for_tab(tab_view: &Strong<DependencyObject>, item: &Strong<DependencyObject>) {
    let index = index_of_value(tab_view, &Value::Object(item.clone()));
    if index >= 0 {
        select_index_internal(tab_view, index, true);
    }
}

/// Called by `TabViewItem` when its `IsSelected` became true (`OnIsSelectedPropertyChanged`).
pub(crate) fn on_item_selected(tab_view: &Strong<DependencyObject>, item: &Strong<DependencyObject>) {
    if with_data(tab_view, |data| data.syncing_selection || data.reordering).unwrap_or(false) {
        return;
    }
    let index = index_of_value(tab_view, &Value::Object(item.clone()));
    if index >= 0 && index != selected_index(tab_view) {
        select_index_internal(tab_view, index, true);
    }
}

/// `UpdateTabContent` (Uno TabView.cs:954-1018): the content presenter shows the selected
/// tab's `Content`/`ContentTemplate`/`ContentTemplateSelector`.
pub(crate) fn update_tab_content(tab_view: &Strong<DependencyObject>) {
    let Some(presenter) = tab_content_presenter(tab_view) else {
        return;
    };
    let selected = selected_item(tab_view);
    if selected == Value::Null {
        let _ = ContentPresenter::set_content(&presenter, Value::Null);
        let _ = ContentPresenter::set_content_template(&presenter, None);
        let _ = ContentPresenter::set_content_template_selector(&presenter, None);
        return;
    }
    let container = container_from_item(tab_view, &selected).or_else(|| match &selected {
        Value::Object(object) if is_tab_view_item_type(object) => Some(object.clone()),
        _ => None,
    });
    match container {
        Some(tab_item) => {
            let content = tab_item.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT));
            let template = tab_item.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATE));
            let selector = tab_item.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR));
            release_logical_content(&tab_item, &content);
            let _ = ContentPresenter::set_content(&presenter, content);
            let _ = presenter.set_value(PropertyIndex(PROP_CONTENTPRESENTER_CONTENTTEMPLATE), template);
            let _ = presenter.set_value(
                PropertyIndex(PROP_CONTENTPRESENTER_CONTENTTEMPLATESELECTOR),
                selector,
            );
        }
        None => {
            let _ = ContentPresenter::set_content(&presenter, selected);
            let _ = ContentPresenter::set_content_template(&presenter, None);
            let _ = ContentPresenter::set_content_template_selector(&presenter, None);
        }
    }
}

/// The selected `TabViewItem`'s UIElement `Content` is presented by `TabContentPresenter`, not by
/// the item: the TabViewItem template shows `Header` only, so the item is the content's logical
/// parent and never its visual one. WinUI keeps the two apart (`CFrameworkElement`'s logical
/// parent vs the ContentPresenter's visual child); the port's element tree has one parent link,
/// held by the item since `Content` was set. The item gives that link up here so the presenter
/// can parent the content, as it does in WinUI and in Uno (whose ContentPresenter "becomes the
/// parent of the Content", TabView.cs:1083-1087).
fn release_logical_content(tab_item: &Strong<DependencyObject>, content: &Value) {
    let Value::Object(child) = content else { return };
    if !child.parent().is_some_and(|parent| parent.ptr_eq(tab_item)) {
        return;
    }
    if crate::live_tree::is_live(child) {
        crate::live_tree::leave(child);
    }
    child.set_parent(None);
}

fn update_separators(tab_view: &Strong<DependencyObject>) {
    let selected = selected_index(tab_view);
    let count = tab_items_size(tab_view) as i32;
    for index in 0..count {
        let Some(item) = tab_item_at(tab_view, index) else { continue };
        let Some(separator) = Control::get_template_child(&item, "TabSeparator") else {
            continue;
        };
        let opacity = if index == selected || index + 1 == selected {
            0.0
        } else {
            1.0
        };
        let _ = separator.set_value(PropertyIndex(PROP_UIELEMENT_OPACITY), Value::F64(opacity));
    }
}

fn update_bottom_border_states(tab_view: &Strong<DependencyObject>) {
    let dragging = with_data(tab_view, |data| data.is_item_being_dragged).unwrap_or(false);
    let selected = selected_index(tab_view);
    let count = tab_items_size(tab_view) as i32;
    for index in 0..count {
        let state = if dragging {
            "NoBottomBorderLine"
        } else if selected != -1 {
            if index == selected {
                "NoBottomBorderLine"
            } else if index == selected - 1 {
                "LeftOfSelectedTab"
            } else if index == selected + 1 {
                "RightOfSelectedTab"
            } else {
                "NormalBottomBorderLine"
            }
        } else {
            "NormalBottomBorderLine"
        };
        if let Some(item) = tab_item_at(tab_view, index) {
            tab_view_item::set_bottom_border_state(&item, state);
        }
    }
    VisualStateManager::go_to_state(
        tab_view,
        if dragging { "SingleBottomBorderLine" } else { "NormalBottomBorderLine" },
        false,
    );
    if let Some(lv) = list_view(tab_view) {
        VisualStateManager::go_to_state(
            &lv,
            if dragging { "NoBottomBorderLine" } else { "NormalBottomBorderLine" },
            false,
        );
        crate::tabs::tab_view_list_view::update_bottom_border_visual_state(&lv);
    }
}

pub(crate) fn update_tab_widths(tab_view: &Strong<DependencyObject>) {
    let count = tab_items_size(tab_view) as i32;
    if count <= 0 {
        return;
    }
    if tab_width_mode(tab_view) == WIDTH_MODE_EQUAL {
        let actual = match tab_view.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALWIDTH)) {
            Value::F64(value) if value.is_finite() && value > 0.0 => value,
            _ => 0.0,
        };
        let available = if actual > 0.0 {
            actual
        } else {
            with_data(tab_view, |data| data.last_available_width).unwrap_or(0.0)
        };
        if available <= 0.0 {
            return;
        }
        let padding = match tab_view.get_value(PropertyIndex(PROP_CONTROL_PADDING)) {
            Value::Struct(StructValue::Thickness(Thickness { left, right, .. })) => {
                left + right
            }
            _ => 0.0,
        };
        let width = ((available - padding) / f64::from(count)).clamp(TAB_MIN_WIDTH, TAB_MAX_WIDTH);
        for index in 0..count {
            if let Some(item) = tab_item_at(tab_view, index) {
                let _ = item.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(width));
            }
        }
    } else {
        for index in 0..count {
            if let Some(item) = tab_item_at(tab_view, index) {
                let _ = item.clear_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH));
            }
        }
    }
}

// ---- closing and adding --------------------------------------------------------------------

/// `RequestCloseTab` (TabView.cpp:1130-1200; Uno TabView.cs:1031-1101): raises
/// `TabCloseRequested` on the TabView and `CloseRequested` on the item. The app removes the
/// tab in its handler.
pub(crate) fn request_close_tab(tab_view: &Strong<DependencyObject>, container: &Strong<DependencyObject>) {
    let item = ItemsControl::item_from_container(
        &list_view(tab_view).unwrap_or_else(|| container.clone()),
        container,
    );
    let item = if item == Value::Null {
        Value::Object(container.clone())
    } else {
        item
    };
    let args = TabViewTabCloseRequestedEventArgs {
        item,
        tab: Some(container.clone()),
    };
    let mut routed = RoutedEventArgs::new();
    routed.set_original_source(Some(tab_view.clone()));
    routed.set_payload(args.clone());
    raise_direct_event(tab_view, EventIndex(EVENT_TABVIEW_TABCLOSEREQUESTED), &mut routed);
    TabViewItem::raise_close_requested(container, &args);
    update_tab_widths(tab_view);
}

extern "C" fn on_add_button_click(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(button) = Weak::from_ref(sender).upgrade() else { return };
    let Some(tab_view) = uno_props::namescope::templated_parent(&button) else {
        return;
    };
    if !is_tab_view(&tab_view) {
        return;
    }
    let mut routed = RoutedEventArgs::new();
    routed.set_original_source(Some(button));
    routed.set_payload(TabViewAddTabButtonClickEventArgs);
    raise_direct_event(&tab_view, EventIndex(EVENT_TABVIEW_ADDTABBUTTONCLICK), &mut routed);
}

extern "C" fn on_grid_pointer_entered(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(grid) = Weak::from_ref(sender).upgrade() else { return };
    if let Some(tab_view) = uno_props::namescope::templated_parent(&grid) {
        with_data(&tab_view, |data| data.pointer_in_tabstrip = true);
    }
}

extern "C" fn on_grid_pointer_exited(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(grid) = Weak::from_ref(sender).upgrade() else { return };
    if let Some(tab_view) = uno_props::namescope::templated_parent(&grid) {
        with_data(&tab_view, |data| data.pointer_in_tabstrip = false);
        if tab_width_mode(&tab_view) == WIDTH_MODE_EQUAL {
            update_tab_widths(&tab_view);
        }
    }
}

// ---- keyboard ------------------------------------------------------------------------------

extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(tab_view) = Weak::from_ref(sender).upgrade() else { return };
    if !is_tab_view(&tab_view) {
        return;
    }
    let Some(key) = args.payload::<KeyRoutedEventArgs>() else {
        return;
    };
    let key_code = key.key();
    let ctrl = key.ctrl();
    let shift = key.shift();
    let handled = if ctrl && key_code == VK_TAB {
        move_selection(&tab_view, !shift)
    } else if ctrl && key_code == VK_F4 {
        request_close_current_tab(&tab_view)
    } else if ctrl || key.modifiers() & crate::keyboard::VIRTUAL_KEY_MODIFIER_MENU != 0 {
        false
    } else {
        match key_code {
            VK_LEFT => move_selection(&tab_view, false),
            VK_RIGHT => move_selection(&tab_view, true),
            VK_HOME => select_edge_tab(&tab_view, true),
            VK_END => select_edge_tab(&tab_view, false),
            VK_DELETE => request_close_current_tab(&tab_view),
            _ => false,
        }
    };
    if handled {
        args.set_handled(true);
    }
}

/// `MoveSelection` (Uno TabView.cs:1549-1575): moves the selection by one tab, wrapping.
fn move_selection(tab_view: &Strong<DependencyObject>, forward: bool) -> bool {
    let count = tab_items_size(tab_view) as i32;
    if count == 0 {
        return false;
    }
    let current = selected_index(tab_view);
    let next = if forward {
        if current < 0 || current + 1 >= count { 0 } else { current + 1 }
    } else if current <= 0 {
        count - 1
    } else {
        current - 1
    };
    select_index_internal(tab_view, next, true);
    true
}

fn select_edge_tab(tab_view: &Strong<DependencyObject>, first: bool) -> bool {
    let count = tab_items_size(tab_view) as i32;
    if count == 0 {
        return false;
    }
    select_index_internal(tab_view, if first { 0 } else { count - 1 }, true);
    true
}

/// `RequestCloseCurrentTab` (Uno TabView.cs:1577-1590): Delete / Ctrl+F4 closes the selected
/// closable tab by raising the close events.
fn request_close_current_tab(tab_view: &Strong<DependencyObject>) -> bool {
    let index = selected_index(tab_view);
    let Some(container) = tab_item_at(tab_view, index) else {
        return false;
    };
    if !TabViewItem::is_closable(&container) {
        return false;
    }
    request_close_tab(tab_view, &container);
    true
}

// ---- drag and tear-out ---------------------------------------------------------------------

/// `OnListViewDragItemsStarting` (TabView.cpp:951-963): raises `TabDragStarting`; returns
/// whether a handler cancelled the drag.
pub(crate) fn raise_tab_drag_starting(
    tab_view: &Strong<DependencyObject>,
    item: Value,
    tab: &Strong<DependencyObject>,
) -> bool {
    let args = TabViewTabDragStartingEventArgs {
        cancel: false,
        data: Value::Null,
        item,
        tab: Some(tab.clone()),
    };
    let mut routed = RoutedEventArgs::new();
    routed.set_original_source(Some(tab_view.clone()));
    routed.set_payload(args);
    raise_direct_event(tab_view, EventIndex(EVENT_TABVIEW_TABDRAGSTARTING), &mut routed);
    routed
        .payload::<TabViewTabDragStartingEventArgs>()
        .is_some_and(|args| args.cancel)
}

pub(crate) fn on_tab_drag_started(tab_view: &Strong<DependencyObject>, tab: &Strong<DependencyObject>) {
    with_data(tab_view, |data| data.is_item_being_dragged = true);
    TabViewItem::on_tab_drag_starting(tab);
    tab_view_item::update_drag_drop_visual_state(tab, true);
    VisualStateManager::go_to_state(tab, "Dragging", false);
    update_bottom_border_states(tab_view);
}

/// `OnListViewDragItemsCompleted` (TabView.cpp:994-1030): raises `TabDragCompleted`, then
/// `TabDroppedOutside` when the drop landed outside the strip.
pub(crate) fn on_tab_drag_finished(
    tab_view: &Strong<DependencyObject>,
    item: Value,
    tab: Option<&Strong<DependencyObject>>,
    drop_result: i64,
) {
    with_data(tab_view, |data| data.is_item_being_dragged = false);
    if let Some(tab) = tab {
        TabViewItem::on_tab_drag_completed(tab);
        VisualStateManager::go_to_state(tab, "NotDragging", false);
    }
    let mut routed = RoutedEventArgs::new();
    routed.set_original_source(Some(tab_view.clone()));
    routed.set_payload(TabViewTabDragCompletedEventArgs {
        drop_result,
        item: item.clone(),
        tab: tab.cloned(),
    });
    raise_direct_event(tab_view, EventIndex(EVENT_TABVIEW_TABDRAGCOMPLETED), &mut routed);
    if drop_result == DROP_RESULT_NONE {
        let mut outside = RoutedEventArgs::new();
        outside.set_original_source(Some(tab_view.clone()));
        outside.set_payload(TabViewTabDroppedOutsideEventArgs {
            item,
            tab: tab.cloned(),
        });
        raise_direct_event(tab_view, EventIndex(EVENT_TABVIEW_TABDROPPEDOUTSIDE), &mut outside);
    }
    update_bottom_border_states(tab_view);
}

/// Moves the tab at `from` to `to` (`CanReorderItems` drop).
pub(crate) fn move_tab(tab_view: &Strong<DependencyObject>, from: i32, to: i32) {
    let count = tab_items_size(tab_view) as i32;
    if from < 0 || from >= count || to < 0 || to >= count || from == to {
        return;
    }
    let item = item_at(tab_view, from as u32);
    if item == Value::Null {
        return;
    }
    let items = tab_items(tab_view);
    with_data(tab_view, |data| data.reordering = true);
    let _ = ItemCollection::remove_at(&items, from as u32);
    let insert = to.clamp(0, ItemCollection::size(&items) as i32);
    let _ = ItemCollection::insert_at(&items, insert as u32, item);
    with_data(tab_view, |data| data.reordering = false);
    // Keep the selection on the same item after the move.
    let selected = selected_item(tab_view);
    let index = if selected == Value::Null {
        selected_index(tab_view)
    } else {
        index_of_value(tab_view, &selected)
    };
    if index >= 0 {
        select_index_internal(tab_view, index, false);
    }
    update_tab_widths(tab_view);
}

/// `OnItemsChanged` forwarded from the list view (TabViewListView.cpp:50-60). The canonical
/// `TabItems` observer raises `TabItemsChanged`, so here only the visual states and content
/// follow the regenerated containers.
pub(crate) fn on_list_view_items_changed(
    tab_view: &Strong<DependencyObject>,
    _change: CollectionChange,
    _index: u32,
) {
    update_tab_content(tab_view);
    update_bottom_border_states(tab_view);
}

/// Raised by the tear-out API surface: `TabTearOutWindowRequested` as typed args only (no OS
/// window is opened in the in-window milestone).
pub fn raise_tab_tear_out_window_requested(
    tab_view: &Strong<DependencyObject>,
    items: Vec<Value>,
    tabs: Vec<Strong<DependencyObject>>,
) {
    let mut routed = RoutedEventArgs::new();
    routed.set_original_source(Some(tab_view.clone()));
    routed.set_payload(TabViewTabTearOutWindowRequestedEventArgs {
        items,
        tabs,
        new_window_id: 0,
    });
    raise_direct_event(
        tab_view,
        EventIndex(EVENT_TABVIEW_TABTEAROUTWINDOWREQUESTED),
        &mut routed,
    );
}

/// Raised by the tear-out API surface: `TabTearOutRequested`.
pub fn raise_tab_tear_out_requested(
    tab_view: &Strong<DependencyObject>,
    items: Vec<Value>,
    tabs: Vec<Strong<DependencyObject>>,
    new_window_id: i64,
) {
    let mut routed = RoutedEventArgs::new();
    routed.set_original_source(Some(tab_view.clone()));
    routed.set_payload(TabViewTabTearOutRequestedEventArgs {
        items,
        tabs,
        new_window_id,
    });
    raise_direct_event(tab_view, EventIndex(EVENT_TABVIEW_TABTEAROUTREQUESTED), &mut routed);
}

/// `ExternalTornOutTabsDropping`: raises the cancelling drop event and returns whether the
/// drop is allowed.
pub fn raise_external_torn_out_tabs_dropping(
    tab_view: &Strong<DependencyObject>,
    items: Vec<Value>,
    tabs: Vec<Strong<DependencyObject>>,
    drop_index: i32,
) -> bool {
    let mut routed = RoutedEventArgs::new();
    routed.set_original_source(Some(tab_view.clone()));
    routed.set_payload(TabViewExternalTornOutTabsDroppingEventArgs {
        items,
        tabs,
        drop_index,
        allow_drop: true,
    });
    raise_direct_event(
        tab_view,
        EventIndex(EVENT_TABVIEW_EXTERNALTORNOUTTABSDROPPING),
        &mut routed,
    );
    routed
        .payload::<TabViewExternalTornOutTabsDroppingEventArgs>()
        .is_none_or(|args| args.allow_drop)
}

/// `ExternalTornOutTabsDropped`: raises the dropped event.
pub fn raise_external_torn_out_tabs_dropped(
    tab_view: &Strong<DependencyObject>,
    items: Vec<Value>,
    tabs: Vec<Strong<DependencyObject>>,
    drop_index: i32,
) {
    let mut routed = RoutedEventArgs::new();
    routed.set_original_source(Some(tab_view.clone()));
    routed.set_payload(TabViewExternalTornOutTabsDroppedEventArgs {
        items,
        tabs,
        drop_index,
    });
    raise_direct_event(
        tab_view,
        EventIndex(EVENT_TABVIEW_EXTERNALTORNOUTTABSDROPPED),
        &mut routed,
    );
}

/// Raises `TabStripDragOver` with the given drag args payload (the model event the Fluent
/// template's list view forwards).
pub fn raise_tab_strip_drag_over(tab_view: &Strong<DependencyObject>, payload: impl std::any::Any) {
    let mut routed = RoutedEventArgs::new();
    routed.set_original_source(Some(tab_view.clone()));
    routed.set_payload(payload);
    raise_direct_event(tab_view, EventIndex(EVENT_TABVIEW_TABSTRIPDRAGOVER), &mut routed);
}

/// Raises `TabStripDrop` with the given drag args payload.
pub fn raise_tab_strip_drop(tab_view: &Strong<DependencyObject>, payload: impl std::any::Any) {
    let mut routed = RoutedEventArgs::new();
    routed.set_original_source(Some(tab_view.clone()));
    routed.set_payload(payload);
    raise_direct_event(tab_view, EventIndex(EVENT_TABVIEW_TABSTRIPDROP), &mut routed);
}

// ---- public API ----------------------------------------------------------------------------

/// Entry points for `Microsoft.UI.Xaml.Controls.TabView`; instances are
/// `Strong<DependencyObject>`.
pub struct TabView;

impl TabView {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TAB_VIEW_VTABLE
    }

    /// Creates a `TabView` (`new TabView()`).
    pub fn create() -> Strong<DependencyObject> {
        create_tab_view(TypeIndex(TYPE_TABVIEW))
    }

    /// `TabItems`.
    pub fn tab_items(tab_view: &DependencyObject) -> Strong<DependencyObject> {
        tab_items(tab_view)
    }

    /// `TabItemsSource`.
    pub fn tab_items_source(tab_view: &DependencyObject) -> Value {
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_TABITEMSSOURCE))
    }

    /// Sets `TabItemsSource`.
    pub fn set_tab_items_source(tab_view: &DependencyObject, value: Value) -> Result<(), PropertyError> {
        tab_view.set_value(PropertyIndex(PROP_TABVIEW_TABITEMSSOURCE), value)
    }

    /// `SelectedIndex`.
    pub fn selected_index(tab_view: &DependencyObject) -> i32 {
        selected_index(tab_view)
    }

    /// Sets `SelectedIndex`.
    pub fn set_selected_index(tab_view: &DependencyObject, index: i32) -> Result<(), PropertyError> {
        tab_view.set_value(PropertyIndex(PROP_TABVIEW_SELECTEDINDEX), Value::I32(index))
    }

    /// `SelectedItem`.
    pub fn selected_item(tab_view: &DependencyObject) -> Value {
        selected_item(tab_view)
    }

    /// Sets `SelectedItem`.
    pub fn set_selected_item(tab_view: &DependencyObject, item: Value) -> Result<(), PropertyError> {
        tab_view.set_value(PropertyIndex(PROP_TABVIEW_SELECTEDITEM), item)
    }

    /// `TabWidthMode`.
    pub fn tab_width_mode(tab_view: &DependencyObject) -> i64 {
        tab_width_mode(tab_view)
    }

    /// Sets `TabWidthMode`.
    pub fn set_tab_width_mode(tab_view: &DependencyObject, mode: i64) -> Result<(), PropertyError> {
        tab_view.set_value(PropertyIndex(PROP_TABVIEW_TABWIDTHMODE), Value::Enum(mode))
    }

    /// `CloseButtonOverlayMode`.
    pub fn close_button_overlay_mode(tab_view: &DependencyObject) -> i64 {
        close_button_overlay_mode(tab_view)
    }

    /// Sets `CloseButtonOverlayMode`.
    pub fn set_close_button_overlay_mode(
        tab_view: &DependencyObject,
        mode: i64,
    ) -> Result<(), PropertyError> {
        tab_view.set_value(PropertyIndex(PROP_TABVIEW_CLOSEBUTTONOVERLAYMODE), Value::Enum(mode))
    }

    /// `IsAddTabButtonVisible`.
    pub fn is_add_tab_button_visible(tab_view: &DependencyObject) -> bool {
        !matches!(
            tab_view.get_value(PropertyIndex(PROP_TABVIEW_ISADDTABBUTTONVISIBLE)),
            Value::Bool(false)
        )
    }

    /// Sets `IsAddTabButtonVisible`.
    pub fn set_is_add_tab_button_visible(
        tab_view: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        tab_view.set_value(PropertyIndex(PROP_TABVIEW_ISADDTABBUTTONVISIBLE), Value::Bool(value))
    }

    /// `CanDragTabs`.
    pub fn can_drag_tabs(tab_view: &DependencyObject) -> bool {
        can_drag_tabs(tab_view)
    }

    /// Sets `CanDragTabs`.
    pub fn set_can_drag_tabs(tab_view: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        tab_view.set_value(PropertyIndex(PROP_TABVIEW_CANDRAGTABS), Value::Bool(value))
    }

    /// `CanReorderTabs`.
    pub fn can_reorder_tabs(tab_view: &DependencyObject) -> bool {
        can_reorder_tabs(tab_view)
    }

    /// Sets `CanReorderTabs`.
    pub fn set_can_reorder_tabs(tab_view: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        tab_view.set_value(PropertyIndex(PROP_TABVIEW_CANREORDERTABS), Value::Bool(value))
    }

    /// `AllowDropTabs`.
    pub fn allow_drop_tabs(tab_view: &DependencyObject) -> bool {
        allow_drop_tabs(tab_view)
    }

    /// Sets `AllowDropTabs`.
    pub fn set_allow_drop_tabs(tab_view: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        tab_view.set_value(PropertyIndex(PROP_TABVIEW_ALLOWDROPTABS), Value::Bool(value))
    }

    /// `CanTearOutTabs`.
    pub fn can_tear_out_tabs(tab_view: &DependencyObject) -> bool {
        matches!(
            tab_view.get_value(PropertyIndex(PROP_TABVIEW_CANTEAROUTTABS)),
            Value::Bool(true)
        )
    }

    /// Sets `CanTearOutTabs`.
    pub fn set_can_tear_out_tabs(tab_view: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        tab_view.set_value(PropertyIndex(PROP_TABVIEW_CANTEAROUTTABS), Value::Bool(value))
    }

    /// `AddTabButtonCommand`.
    pub fn add_tab_button_command(tab_view: &DependencyObject) -> Value {
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_ADDTABBUTTONCOMMAND))
    }

    /// `AddTabButtonCommandParameter`.
    pub fn add_tab_button_command_parameter(tab_view: &DependencyObject) -> Value {
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_ADDTABBUTTONCOMMANDPARAMETER))
    }

    /// `TabItemTemplate`.
    pub fn tab_item_template(tab_view: &DependencyObject) -> Value {
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_TABITEMTEMPLATE))
    }

    /// Sets `TabItemTemplate`.
    pub fn set_tab_item_template(
        tab_view: &DependencyObject,
        template: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        tab_view.set_value(
            PropertyIndex(PROP_TABVIEW_TABITEMTEMPLATE),
            template.map_or(Value::Null, |template| Value::Object(template.clone())),
        )
    }

    /// `TabItemTemplateSelector`.
    pub fn tab_item_template_selector(tab_view: &DependencyObject) -> Value {
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_TABITEMTEMPLATESELECTOR))
    }

    /// `TabStripHeader`.
    pub fn tab_strip_header(tab_view: &DependencyObject) -> Value {
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_TABSTRIPHEADER))
    }

    /// `TabStripHeaderTemplate`.
    pub fn tab_strip_header_template(tab_view: &DependencyObject) -> Value {
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_TABSTRIPHEADERTEMPLATE))
    }

    /// `TabStripFooter`.
    pub fn tab_strip_footer(tab_view: &DependencyObject) -> Value {
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_TABSTRIPFOOTER))
    }

    /// `TabStripFooterTemplate`.
    pub fn tab_strip_footer_template(tab_view: &DependencyObject) -> Value {
        tab_view.get_value(PropertyIndex(PROP_TABVIEW_TABSTRIPFOOTERTEMPLATE))
    }

    /// `ContainerFromIndex` (TabView.idl): the tab's `TabViewItem` container.
    pub fn container_from_index(
        tab_view: &DependencyObject,
        index: i32,
    ) -> Option<Strong<DependencyObject>> {
        container_from_index(tab_view, index)
    }

    /// `ContainerFromItem`: the `TabViewItem` showing `item`.
    pub fn container_from_item(
        tab_view: &DependencyObject,
        item: &Value,
    ) -> Option<Strong<DependencyObject>> {
        container_from_item(tab_view, item)
    }

    /// `IndexFromContainer` (Uno TabView.cs:1460-1467).
    pub fn index_from_container(tab_view: &DependencyObject, container: &DependencyObject) -> i32 {
        if let Some(lv) = list_view(tab_view) {
            let index = TabViewListView::index_from_container(&lv, container);
            if index >= 0 {
                return index;
            }
        }
        let Some(object) = Weak::from_ref(container).upgrade() else {
            return -1;
        };
        ItemCollection::index_of(&tab_items(tab_view), &Value::Object(object))
    }

    /// `ItemFromContainer` (Uno TabView.cs:1469-1476).
    pub fn item_from_container(tab_view: &DependencyObject, container: &DependencyObject) -> Value {
        if let Some(lv) = list_view(tab_view) {
            let item = TabViewListView::item_from_container(&lv, container);
            if item != Value::Null {
                return item;
            }
        }
        let Some(object) = Weak::from_ref(container).upgrade() else {
            return Value::Null;
        };
        let value = Value::Object(object);
        let index = ItemCollection::index_of(&tab_items(tab_view), &value);
        if index >= 0 {
            item_at(tab_view, index as u32)
        } else {
            value
        }
    }
}

fn container_from_index(tab_view: &DependencyObject, index: i32) -> Option<Strong<DependencyObject>> {
    if index < 0 {
        return None;
    }
    if let Some(lv) = list_view(tab_view)
        && let Some(container) = TabViewListView::container_from_index(&lv, index)
    {
        return Some(container);
    }
    match item_at(tab_view, index as u32) {
        Value::Object(object) if is_tab_view_item_type(&object) => Some(object),
        _ => None,
    }
}

fn container_from_item(tab_view: &DependencyObject, item: &Value) -> Option<Strong<DependencyObject>> {
    if let Some(lv) = list_view(tab_view)
        && let Some(container) = ItemsControl::container_from_item(&lv, item)
    {
        return Some(container);
    }
    match item {
        Value::Object(object) if is_tab_view_item_type(object) => Some(object.clone()),
        _ => None,
    }
}
