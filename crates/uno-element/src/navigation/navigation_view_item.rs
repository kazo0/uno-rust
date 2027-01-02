//! `Microsoft.UI.Xaml.Controls.NavigationViewItem`: one menu item of a NavigationView
//! (`CTRL-03`).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewItem.cpp
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewItem.h
//!   winui@14364e6c src/controls/dev/Generated/NavigationViewItem.properties.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewItem.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewItem.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.NavigationViewItem
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs
//!
//! `NavigationViewItem` is a `NavigationViewItemBase` (so a `ContentControl`) with `Icon`,
//! `CompactPaneLength` (read-only, synced from the owning NavigationView), `SelectsOnInvoked`,
//! `IsExpanded`, `HasUnrealizedChildren`, `IsChildSelected`, `MenuItems`/`MenuItemsSource` and
//! `InfoBadge`. `OnApplyTemplate` looks up the `NavigationViewItemPresenter` (or acts as its own
//! presenter), `NVIRootGrid`, the deferred `NavigationViewItemMenuItemsHost` repeater and
//! `FlyoutContentGrid`, hooks the pointer handlers and drives the visual states and the tooltip
//! of an item in a closed pane (`NavigationViewItem.cpp:47-715`):
//!
//! - `PointerStates`/`DisabledStates` on the presenter: `Enabled`/`Disabled` and
//!   `Normal`/`PointerOver`/`Pressed`/`Selected`/`PointerOverSelected`/`PressedSelected`.
//! - `ItemOnNavigationViewListPositionStates` on the item: `OnLeftNavigation` (the default
//!   `LeftNav`/`LeftFooter` position), `OnTopNavigationPrimary`, `OnTopNavigationOverflow`.
//! - `IconStates` (`IconVisible`/`IconCollapsed`), `InfoBadgeStates`, `ChevronStates` and
//!   `PointerChevronStates` on the presenter.
//!
//! A pointer release over an enabled item asks the owning NavigationView to invoke it
//! (`OnPresenterPointerReleased` -> `NavigationView::OnNavigationViewItemClicked`,
//! :1068-1103); `IsSelected`/`IsExpanded` changes notify the NavigationView. No borrow is held
//! across an event callback (ADR 0003).
//!
//! Not ported in this core plan (08-16): the children flyout presentation in the top/compact
//! modes, the automation peer, keyboard handling and the selection indicator composition
//! animation. 08-41 adds `GetSelectionIndicator`.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_POINTERCANCELED,
    EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED, PROP_CONTENTCONTROL_CONTENT,
    PROP_CONTROL_ISENABLED, PROP_ELEMENTSTUB_LOAD, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT,
    PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_NAVIGATIONVIEWITEM_COMPACTPANELENGTH,
    PROP_NAVIGATIONVIEWITEM_HASUNREALIZEDCHILDREN, PROP_NAVIGATIONVIEWITEM_ICON,
    PROP_NAVIGATIONVIEWITEM_INFOBADGE, PROP_NAVIGATIONVIEWITEM_ISCHILDSELECTED,
    PROP_NAVIGATIONVIEWITEMPRESENTER_ICON, PROP_NAVIGATIONVIEWITEMPRESENTER_INFOBADGE,
    PROP_NAVIGATIONVIEWITEM_ISEXPANDED, PROP_NAVIGATIONVIEWITEM_MENUITEMS,
    PROP_NAVIGATIONVIEWITEM_MENUITEMSSOURCE, PROP_NAVIGATIONVIEWITEM_SELECTSONINVOKED,
    PROP_NAVIGATIONVIEWITEMBASE_ISSELECTED, PROP_UIELEMENT_VISIBILITY, TYPE_ELEMENTSTUB, TYPE_GRID, TYPE_ITEMSREPEATER,
    TYPE_NAVIGATIONVIEWITEM, TYPE_NAVIGATIONVIEWITEMPRESENTER, TYPE_TOOLTIP,
};
use uno_props::events::{HandlerToken, RoutedEventArgs, RoutedEventHandlerFn};
use uno_props::{
    ClassVTable, CollectionSource, DependencyObject, PropertyChange, PropertyError, Value,
};

use crate::content_control::{ContentControl, content_control_for_each_child, content_control_validate_set};
use crate::control::{ControlData, control_drain_class_data, create_control_with};
use crate::event_manager::add_handler_record;
use crate::item_collection::ItemCollection;
use crate::keyboard::{KeyRoutedEventArgs, VIRTUAL_KEY_MODIFIER_MENU};
use crate::navigation::navigation_view_item_base::{
    NAVIGATION_VIEW_ITEM_BASE_VTABLE, NavigationViewItemBase, NavigationViewItemBaseData,
    POSITION_LEFT_FOOTER, POSITION_LEFT_NAV, POSITION_TOP_FOOTER, POSITION_TOP_OVERFLOW,
    POSITION_TOP_PRIMARY,
};
use crate::navigation::navigation_view_item_presenter::NavigationViewItemPresenter;
use crate::pointer::{PointerDeviceType, PointerRoutedEventArgs};
use crate::repeater::ItemsRepeater;
use crate::routed_event::EventIndex;
use crate::tool_tip_service::{get_tool_tip, set_tool_tip};
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

pub(crate) static NAVIGATION_VIEW_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NAVIGATIONVIEWITEM),
    base: Some(&NAVIGATION_VIEW_ITEM_BASE_VTABLE),
    create: Some(create_navigation_view_item),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(item_property_changed),
    default_value: Some(item_default_value),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(item_drain_class_data),
    on_apply_template: Some(item_on_apply_template),
    on_create_automation_peer: Some(
        crate::navigation::navigation_view_item_automation_peer::on_create_automation_peer,
    ),
    ..ClassVTable::EMPTY
};

/// The template parts the item looks up (`NavigationViewItem.cpp:13-16`).
#[derive(Default)]
struct ItemParts {
    presenter: Option<Weak<DependencyObject>>,
    root_grid: Option<Weak<DependencyObject>>,
    menu_items_host: Option<Weak<DependencyObject>>,
    flyout_content_grid: Option<Weak<DependencyObject>>,
    /// `m_toolTip`: a ToolTip part, which the Fluent template does not have.
    tool_tip: Option<Weak<DependencyObject>>,
}

/// Per-item state (`NavigationViewItem` members).
#[derive(Default)]
pub(crate) struct ItemData {
    /// The shared `NavigationViewItemBase` state (position, depth, owning NavigationView).
    pub(crate) base: NavigationViewItemBaseData,
    parts: ItemParts,
    /// The handlers attached to the presenter (or the item itself), removed on re-template.
    part_handlers: Vec<(Weak<DependencyObject>, HandlerToken)>,
    /// `MenuItems`: the read-only `IVector` collection (kept in class data: the model types it
    /// `IVector`, which the value system does not model).
    pub(crate) menu_items: Option<Strong<DependencyObject>>,
    /// `MenuItemsSource`'s subscription.
    source: Option<(Rc<dyn CollectionSource>, u64)>,
    /// `m_appliedTemplate`.
    applied_template: bool,
    /// `m_isPointerOver` / `m_isPressed`.
    is_pointer_over: bool,
    is_pressed: bool,
    /// `m_hasHadChildren`: the chevron pointer states apply once children were seen.
    has_had_children: bool,
    /// `m_restoreToExpandedState`: the pane closed while the item was expanded.
    restore_to_expanded_state: bool,
    /// `m_isClosedCompact`: the pane is closed in a compact display mode.
    is_closed_compact: bool,
    /// `CreatedByNavigationViewItemsFactory`: the container is not an entry of the app itself.
    created_by_items_factory: bool,
    /// `m_suggestedToolTipContent`: the content, when it is a text.
    suggested_tool_tip: Option<Rc<str>>,
}

thread_local! {
    static LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

fn link_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

fn item_for_link(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr() as u64;
    LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, item)| item.upgrade())
    })
}

fn create_navigation_view_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    let item = create_control_with(type_index, &NAVIGATION_VIEW_ITEM_VTABLE);
    let link = NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    LINKS.with(|links| links.borrow_mut().push((link, item.downgrade())));
    let menu_items = ItemCollection::create();
    // `MenuItemsSource` is mirrored into this collection, so its changes arrive here too. The
    // handler is not removed: it lives as long as the collection and finds the item by its link.
    ItemCollection::add_framework_vector_changed(&menu_items, on_menu_items_changed, link_ctx(link));
    item.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(ItemData {
            menu_items: Some(menu_items),
            ..ItemData::default()
        }));
    });
    item
}

fn item_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let old = object
        .class_data_mut::<ControlData, _>(|data| data.extra.take())
        .flatten();
    if let Some(Ok(mut data)) = old.map(|extra| extra.downcast::<ItemData>()) {
        for (element, token) in data.part_handlers.drain(..) {
            if let Some(element) = element.upgrade() {
                UIElement::remove_handler(&element, token);
            }
        }
        if let Some((source, token)) = data.source.take() {
            source.remove_vector_changed(token);
        }
        if let Some(host) = data.parts.menu_items_host.as_ref().and_then(Weak::upgrade) {
            out.push(host);
        }
        if let Some(presenter) = data.parts.presenter.as_ref().and_then(Weak::upgrade) {
            out.push(presenter);
        }
    }
    control_drain_class_data(object, out);
}

fn with_data<R>(item: &DependencyObject, f: impl FnOnce(&ItemData) -> R) -> Option<R> {
    item.class_data::<ControlData, _>(|data| {
        data.extra
            .as_ref()
            .and_then(|extra| extra.downcast_ref::<ItemData>())
            .map(f)
    })
    .flatten()
}

fn with_data_mut<R>(item: &DependencyObject, f: impl FnOnce(&mut ItemData) -> R) -> Option<R> {
    item.class_data_mut::<ControlData, _>(|data| {
        data.extra
            .as_mut()
            .and_then(|extra| extra.downcast_mut::<ItemData>())
            .map(f)
    })
    .flatten()
}

/// `NavigationViewItem` metadata defaults (`NavigationViewItem.Properties.cs`): a 48px compact
/// pane length and `SelectsOnInvoked = true`.
fn item_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        // The get-only `MenuItems` vector: a read returns the collection the item was created
        // with, so `<NavigationViewItem.MenuItems>` in XAML adds to it.
        PROP_NAVIGATIONVIEWITEM_MENUITEMS => NavigationViewItem::menu_items(object).map(Value::Object),
        PROP_NAVIGATIONVIEWITEM_COMPACTPANELENGTH => Some(Value::F64(48.0)),
        PROP_NAVIGATIONVIEWITEM_SELECTSONINVOKED => Some(Value::Bool(true)),
        _ => None,
    }
}

fn is_enabled(item: &DependencyObject) -> bool {
    matches!(item.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(true))
}

fn flag(item: &DependencyObject, property: u32) -> bool {
    matches!(item.get_value(PropertyIndex(property)), Value::Bool(true))
}

fn compact_pane_length(item: &DependencyObject) -> f64 {
    match item.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_COMPACTPANELENGTH)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

/// `NavigationViewItem::OnCreateAutomationPeer` and the pointer/keyboard handlers are 08-16;
/// here `OnApplyTemplate` hooks the pointer events on the presenter (or the item itself).
fn item_on_apply_template(item: &Strong<DependencyObject>) {
    let old = with_data_mut(item, |data| std::mem::take(&mut data.part_handlers)).unwrap_or_default();
    for (element, token) in old {
        if let Some(element) = element.upgrade() {
            UIElement::remove_handler(&element, token);
        }
    }

    let presenter = crate::control::Control::get_template_child(item, "NavigationViewItemPresenter")
        .filter(|child| is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMPRESENTER), child.type_index()))
        .map(|child| child.downgrade());
    let root_grid = template_part(item, "NVIRootGrid", TYPE_GRID);
    let flyout_content_grid = template_part(item, "FlyoutContentGrid", TYPE_GRID);
    let menu_items_host = template_part(item, "NavigationViewItemMenuItemsHost", TYPE_ITEMSREPEATER);
    // Looked up without a diagnostic: most templates do not have it.
    let tool_tip = uno_props::namescope::find_template_name(item, "ToolTip")
        .filter(|part| part.type_index() == TypeIndex(TYPE_TOOLTIP))
        .map(|part| part.downgrade());

    with_data_mut(item, |data| {
        data.parts.tool_tip = tool_tip;
        data.parts.presenter = presenter.clone();
        data.parts.root_grid = root_grid;
        data.parts.flyout_content_grid = flyout_content_grid;
        data.parts.menu_items_host = menu_items_host.clone();
        data.applied_template = true;
    });

    // The presenter (or the item as its own presenter) takes the pointer handlers.
    let target = presenter
        .as_ref()
        .and_then(Weak::upgrade)
        .unwrap_or_else(|| item.clone());
    let mut handlers = Vec::new();
    let mut attach = |event: u32, handler: RoutedEventHandlerFn, handled_events_too: bool| {
        let token = add_handler_record(
            &target,
            EventIndex(event),
            handler,
            std::ptr::null_mut(),
            None,
            handled_events_too,
        );
        handlers.push((target.downgrade(), token));
    };
    attach(EVENT_UIELEMENT_POINTERPRESSED, on_presenter_pointer_pressed, false);
    attach(EVENT_UIELEMENT_POINTERENTERED, on_presenter_pointer_entered, false);
    attach(EVENT_UIELEMENT_POINTERMOVED, on_presenter_pointer_moved, false);
    attach(EVENT_UIELEMENT_POINTERRELEASED, on_presenter_pointer_released, true);
    attach(EVENT_UIELEMENT_POINTEREXITED, on_presenter_pointer_exited, true);
    attach(EVENT_UIELEMENT_POINTERCANCELED, on_presenter_pointer_canceled, true);
    attach(EVENT_UIELEMENT_POINTERCAPTURELOST, on_presenter_pointer_capture_lost, true);
    // Keyboard and focus handlers live on the item itself (`OnNavigationViewItemKeyDown` /
    // `OnNavigationViewItemOnGotFocus`).
    for (event, handler) in [
        (EVENT_UIELEMENT_KEYDOWN, on_item_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_item_got_focus),
    ] {
        let token = add_handler_record(item, EventIndex(event), handler, std::ptr::null_mut(), None, false);
        handlers.push((item.downgrade(), token));
    }
    with_data_mut(item, |data| data.part_handlers = handlers);

    sync_presenter_from_item(item);
    update_repeater_items_source(item);
    update_visual_state(item, false);
    update_children_visibility(item);
}

fn template_part(
    item: &Strong<DependencyObject>,
    name: &str,
    expected: u32,
) -> Option<Weak<DependencyObject>> {
    let child = crate::control::Control::get_template_child(item, name)?;
    if is_assignable_from(TypeIndex(expected), child.type_index()) {
        return Some(child.downgrade());
    }
    // `x:Load="False"` leaves an `ElementStub` under the name; materialize it and look again.
    if is_assignable_from(TypeIndex(TYPE_ELEMENTSTUB), child.type_index()) {
        let _ = child.set_value(PropertyIndex(PROP_ELEMENTSTUB_LOAD), Value::Bool(true));
        let materialized = crate::control::Control::get_template_child(item, name)?;
        if is_assignable_from(TypeIndex(expected), materialized.type_index()) {
            return Some(materialized.downgrade());
        }
    }
    None
}

/// Pushes `Icon`, `InfoBadge` and the compact pane length to the presenter
/// (`NavigationViewItem::UpdateCompactPaneLength`, :234-246).
fn sync_presenter_from_item(item: &DependencyObject) {
    let Some(presenter) = with_data(item, |data| {
        data.parts.presenter.as_ref().and_then(Weak::upgrade)
    })
    .flatten() else {
        return;
    };
    let icon = item.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_ICON));
    if presenter.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEMPRESENTER_ICON)) != icon {
        let _ = NavigationViewItemPresenter::set_icon(&presenter, icon);
    }
    let badge = item.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_INFOBADGE));
    if presenter.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEMPRESENTER_INFOBADGE)) != badge {
        let _ = NavigationViewItemPresenter::set_info_badge(&presenter, badge);
    }
    let length = compact_pane_length(item);
    let should_update = matches!(
        NavigationViewItemBase::position(item),
        POSITION_LEFT_NAV | POSITION_LEFT_FOOTER
    );
    NavigationViewItemPresenter::update_compact_pane_length(&presenter, length, should_update);
}

/// `UpdateRepeaterItemsSource` (:186-207): the children repeater shows `MenuItems`.
fn update_repeater_items_source(item: &DependencyObject) {
    let Some(host) = NavigationViewItem::repeater(item) else { return };
    let menu_items = with_data(item, |data| data.menu_items.clone()).flatten();
    let _ = ItemsRepeater::set_items_source(
        &host,
        menu_items.map_or(Value::Null, Value::Object),
    );
    if let Some(factory) = crate::navigation::navigation_view::create_items_factory() {
        let _ = ItemsRepeater::set_item_template(&host, Some(&factory));
    }
}

/// `ShowHideChildren` (:796-831): the children repeater is visible while expanded.
fn update_children_visibility(item: &DependencyObject) {
    let Some(host) = NavigationViewItem::repeater(item) else { return };
    let has_children = NavigationViewItem::has_children(item);
    if has_children {
        with_data_mut(item, |data| data.has_had_children = true);
    }
    let visible = NavigationViewItem::is_expanded(item) && has_children;
    let _ = host.set_value(
        PropertyIndex(PROP_UIELEMENT_VISIBILITY),
        Value::Enum(if visible { 0 } else { 1 }),
    );
}

fn item_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = NAVIGATION_VIEW_ITEM_BASE_VTABLE.find_property_changed() {
        base(object, change);
    }
    let Some(item) = Weak::from_ref(object).upgrade() else {
        return;
    };
    match change.property.0 {
        PROP_NAVIGATIONVIEWITEMBASE_ISSELECTED => {
            if NavigationViewItemBase::is_selected(&item) {
                let _ = item.set_value(
                    PropertyIndex(PROP_NAVIGATIONVIEWITEM_ISCHILDSELECTED),
                    Value::Bool(false),
                );
            }
            update_visual_state(&item, true);
        }
        PROP_NAVIGATIONVIEWITEM_ISEXPANDED => {
            let expanded = matches!(change.new_value, Value::Bool(true));
            update_children_visibility(&item);
            if let Some(nav) = NavigationViewItemBase::navigation_view(&item) {
                crate::navigation::navigation_view::on_item_is_expanded_changed(&nav, &item, expanded);
            }
            update_visual_state(&item, true);
        }
        PROP_NAVIGATIONVIEWITEM_ICON => {
            sync_presenter_from_item(&item);
            update_visual_state(&item, false);
        }
        PROP_CONTENTCONTROL_CONTENT => {
            suggested_tool_tip_changed(&item);
            update_visual_state(&item, false);
            if !NavigationViewItem::is_on_left_nav(&item)
                && let Some(nav) = NavigationViewItemBase::navigation_view(&item)
            {
                crate::navigation::navigation_view::top_navigation_view_item_content_changed(&nav);
            }
        }
        PROP_CONTROL_ISENABLED => {
            if !is_enabled(&item) {
                with_data_mut(&item, |data| {
                    data.is_pressed = false;
                    data.is_pointer_over = false;
                });
            }
            update_visual_state(&item, true);
        }
        PROP_NAVIGATIONVIEWITEM_COMPACTPANELENGTH => sync_presenter_from_item(&item),
        PROP_NAVIGATIONVIEWITEM_MENUITEMS | PROP_NAVIGATIONVIEWITEM_HASUNREALIZEDCHILDREN => {
            update_children_visibility(&item);
            update_visual_state(&item, false);
        }
        PROP_NAVIGATIONVIEWITEM_MENUITEMSSOURCE => {
            on_menu_items_source_changed(&item, &change.new_value);
        }
        _ => {}
    }
}

/// `OnMenuItemsSourcePropertyChanged` (:384-390): mirror a collection source into `MenuItems`
/// and follow its later changes.
fn on_menu_items_source_changed(item: &Strong<DependencyObject>, value: &Value) {
    let old = with_data_mut(item, |data| data.source.take()).flatten();
    if let Some((source, token)) = old {
        source.remove_vector_changed(token);
    }
    let source = match value {
        Value::Object(object) => object.class().find_collection().and_then(|hook| hook(object)),
        _ => None,
    };
    if let Some(source) = &source {
        let token = source.add_framework_vector_changed(on_source_vector_changed, link_ctx(NavigationViewItem::link_of(item)));
        with_data_mut(item, |data| data.source = Some((Rc::clone(source), token)));
    }
    mirror_menu_items_source(item, source.as_deref());
}

/// Copies the `MenuItemsSource` collection into `MenuItems`.
fn mirror_menu_items_source(item: &DependencyObject, source: Option<&dyn CollectionSource>) {
    let Some(menu_items) = with_data(item, |data| data.menu_items.clone()).flatten() else {
        return;
    };
    match source {
        Some(source) => {
            let snapshot: Vec<Value> = (0..source.size())
                .filter_map(|index| source.get_at(index))
                .collect();
            ItemCollection::replace_all(&menu_items, snapshot);
        }
        None => ItemCollection::clear(&menu_items),
    }
}

extern "C" fn on_source_vector_changed(ctx: *mut c_void, _change: uno_props::CollectionChange, _index: u32) {
    let Some(item) = item_for_link(ctx) else { return };
    let source = with_data(&item, |data| data.source.as_ref().map(|(source, _)| Rc::clone(source))).flatten();
    mirror_menu_items_source(&item, source.as_deref());
}

/// `OnItemsSourceViewChanged` (:186-210): the children appear, and the chevron shows whether there
/// are any.
extern "C" fn on_menu_items_changed(ctx: *mut c_void, _change: uno_props::CollectionChange, _index: u32) {
    let Some(item) = item_for_link(ctx) else { return };
    update_children_visibility(&item);
    update_visual_state_for_chevron(&item, true);
}

/// The NavigationViewItem whose presenter (or the item itself) raised a pointer event.
fn sender_item(sender: &DependencyObject) -> Option<Strong<DependencyObject>> {
    if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEM), sender.type_index()) {
        return Weak::from_ref(sender).upgrade();
    }
    let mut current = sender.parent();
    while let Some(node) = current {
        if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEM), node.type_index()) {
            return Some(node);
        }
        current = node.parent();
    }
    None
}

extern "C" fn on_presenter_pointer_pressed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if args.handled() {
        return;
    }
    let Some(item) = sender_item(sender) else { return };
    if !is_enabled(&item) {
        return;
    }
    let Some(pointer) = args.payload::<PointerRoutedEventArgs>() else { return };
    if !pointer.current_point().properties.is_left_button_pressed {
        return;
    }
    with_data_mut(&item, |data| data.is_pressed = true);
    update_visual_state(&item, true);
    args.set_handled(true);
}

extern "C" fn on_presenter_pointer_released(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(item) = sender_item(sender) else { return };
    let pressed = with_data(&item, |data| data.is_pressed).unwrap_or(false);
    if !pressed {
        return;
    }
    with_data_mut(&item, |data| data.is_pressed = false);
    let inside = args
        .payload::<PointerRoutedEventArgs>()
        .is_some_and(|pointer| is_inside(&item, pointer));
    if inside && is_enabled(&item)
        && let Some(nav) = NavigationViewItemBase::navigation_view(&item)
    {
        crate::navigation::navigation_view::on_item_clicked(&nav, &item);
        args.set_handled(true);
    }
    update_visual_state(&item, true);
}

fn is_inside(item: &DependencyObject, pointer: &PointerRoutedEventArgs) -> bool {
    let Some(strong) = Weak::from_ref(item).upgrade() else {
        return false;
    };
    let point = pointer.get_current_point(Some(&strong));
    let width = actual_size(item, PROP_FRAMEWORKELEMENT_ACTUALWIDTH);
    let height = actual_size(item, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT);
    let tolerance = 1.0;
    point.position.x >= tolerance
        && point.position.y >= tolerance
        && (width <= 0.0 || point.position.x <= width - tolerance)
        && (height <= 0.0 || point.position.y <= height - tolerance)
}

fn actual_size(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

extern "C" fn on_presenter_pointer_entered(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    process_pointer_over(sender);
}

extern "C" fn on_presenter_pointer_moved(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    process_pointer_over(sender);
}

fn process_pointer_over(sender: &DependencyObject) {
    let Some(item) = sender_item(sender) else { return };
    let was_over = with_data(&item, |data| data.is_pointer_over).unwrap_or(false);
    if !was_over {
        with_data_mut(&item, |data| data.is_pointer_over = true);
        update_visual_state(&item, true);
    }
}

extern "C" fn on_presenter_pointer_exited(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(item) = sender_item(sender) else { return };
    with_data_mut(&item, |data| data.is_pointer_over = false);
    update_visual_state(&item, true);
}

extern "C" fn on_presenter_pointer_canceled(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    process_pointer_canceled(sender, args);
}

extern "C" fn on_presenter_pointer_capture_lost(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    process_pointer_canceled(sender, args);
}

fn process_pointer_canceled(sender: &DependencyObject, args: &RoutedEventArgs) {
    let Some(item) = sender_item(sender) else { return };
    let touch = args
        .payload::<PointerRoutedEventArgs>()
        .is_some_and(|pointer| pointer.pointer().pointer_device_type() == PointerDeviceType::Touch);
    with_data_mut(&item, |data| {
        data.is_pressed = false;
        if touch {
            data.is_pointer_over = false;
        }
    });
    update_visual_state(&item, true);
}

/// `OnNavigationViewItemKeyDown` (:2868-2930): Enter/Space invoke, Home/End and arrows traverse.
extern "C" fn on_item_key_down(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if args.handled() {
        return;
    }
    let Some(item) = sender_item(sender) else { return };
    if !is_enabled(&item) {
        return;
    }
    let Some(key_args) = args.payload::<KeyRoutedEventArgs>() else { return };
    let key = key_args.key();
    let alt = key_args.modifiers() & VIRTUAL_KEY_MODIFIER_MENU != 0;
    if crate::navigation::navigation_view::handle_item_key_down(&item, key, alt) {
        args.set_handled(true);
    }
}

/// `OnNavigationViewItemOnGotFocus` (:3224-3250): selection follows focus.
extern "C" fn on_item_got_focus(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(item) = sender_item(sender) {
        crate::navigation::navigation_view::on_item_got_focus(&item);
    }
}

/// The visual-state target: the presenter when the template has one, else the item itself
/// (`GetPresenterOrItem`, :773-783).
fn state_target(item: &DependencyObject) -> Strong<DependencyObject> {
    with_data(item, |data| data.parts.presenter.as_ref().and_then(Weak::upgrade))
        .flatten()
        .or_else(|| Weak::from_ref(item).upgrade())
        .expect("the item is alive while updating its visual state")
}

fn is_on_left_nav(item: &DependencyObject) -> bool {
    matches!(
        NavigationViewItemBase::position(item),
        POSITION_LEFT_NAV | POSITION_LEFT_FOOTER
    )
}

fn is_top_level_item(item: &DependencyObject) -> bool {
    NavigationViewItemBase::depth(item) == 0
}

/// `UpdateVisualState` (:577-610): pointer states, position, icon/content, badge and chevron.
pub(crate) fn update_visual_state(item: &Strong<DependencyObject>, use_transitions: bool) {
    if !with_data(item, |data| data.applied_template).unwrap_or(false) {
        return;
    }
    update_visual_state_for_pointer(item, use_transitions);
    update_visual_state_for_position(item);
    let target = state_target(item);
    let show_icon = NavigationViewItem::should_show_icon(item);
    let show_content = NavigationViewItem::should_show_content(item);
    if is_on_left_nav(item) {
        VisualStateManager::go_to_state(
            &target,
            if show_icon { "IconVisible" } else { "IconCollapsed" },
            use_transitions,
        );
        let is_closed_compact = with_data(item, |data| data.is_closed_compact).unwrap_or(false);
        if is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMPRESENTER), target.type_index()) {
            NavigationViewItemPresenter::update_closed_compact_visual_state(
                &target,
                is_top_level_item(item),
                is_closed_compact,
            );
        }
    }
    update_visual_state_for_tool_tip(item);
    let icon_content_state = if show_icon {
        if show_content { "IconOnLeft" } else { "IconOnly" }
    } else {
        "ContentOnly"
    };
    VisualStateManager::go_to_state(&target, icon_content_state, false);
    VisualStateManager::go_to_state(
        &target,
        if NavigationViewItem::should_show_info_badge(item) {
            "InfoBadgeVisible"
        } else {
            "InfoBadgeCollapsed"
        },
        false,
    );
    update_visual_state_for_chevron(item, use_transitions);
}

/// Whether the ToolTip `value` is the one the item suggested. WinUI compares the objects, not the
/// texts, so an app's tooltip with the item's own text stays the app's.
fn is_suggested(value: &Value, suggested: Option<&Rc<str>>) -> bool {
    matches!((value, suggested), (Value::Str(value), Some(suggested)) if Rc::ptr_eq(value, suggested))
}

/// `SuggestedToolTipChanged` (:304-330), for the current content.
fn suggested_tool_tip_changed(item: &Strong<DependencyObject>) {
    let suggested = match item.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT)) {
        Value::Str(text) if !text.is_empty() => Some(text),
        _ => None,
    };
    // Stored first: closing the old tooltip can run app code that changes the content again.
    let old = with_data_mut(item, |data| std::mem::replace(&mut data.suggested_tool_tip, suggested)).flatten();
    if is_suggested(&get_tool_tip(item), old.as_ref()) {
        let _ = set_tool_tip(item, Value::Null);
    }
}

/// `UpdateVisualStateForToolTip` (:487-510) and `UpdateNavigationViewItemToolTip` (:282-302): in a
/// closed left pane the item shows its text as a tooltip, unless the app gave it another one.
fn update_visual_state_for_tool_tip(item: &Strong<DependencyObject>) {
    let Some((part, suggested, closed)) = with_data(item, |data| {
        let part = data.parts.tool_tip.as_ref().and_then(Weak::upgrade);
        (part, data.suggested_tool_tip.clone(), data.is_closed_compact)
    }) else {
        return;
    };
    // `ShouldEnableToolTip` (:742-746).
    let content = suggested.clone().filter(|_| closed && is_on_left_nav(item)).map_or(Value::Null, Value::Str);
    let show = content != Value::Null;
    if let Some(part) = part {
        let _ = ContentControl::set_content(&part, content);
        let _ = part.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(show));
        return;
    }
    let current = get_tool_tip(item);
    let shown = is_suggested(&current, suggested.as_ref());
    // A write closes an open tooltip, so only a change is written.
    if (shown || current == Value::Null) && shown != show {
        let _ = set_tool_tip(item, content);
    }
}

fn update_visual_state_for_pointer(item: &Strong<DependencyObject>, use_transitions: bool) {
    let enabled = is_enabled(item);
    let selected = NavigationViewItemBase::is_selected(item);
    let (is_pointer_over, is_pressed) = with_data(item, |data| (data.is_pointer_over, data.is_pressed))
        .unwrap_or((false, false));
    let enabled_state = if enabled { "Enabled" } else { "Disabled" };
    let selected_state = if enabled {
        if selected {
            if is_pressed {
                "PressedSelected"
            } else if is_pointer_over {
                "PointerOverSelected"
            } else {
                "Selected"
            }
        } else if is_pointer_over {
            if is_pressed { "Pressed" } else { "PointerOver" }
        } else if is_pressed {
            "Pressed"
        } else {
            "Normal"
        }
    } else if selected {
        "Selected"
    } else {
        "Normal"
    };
    let target = state_target(item);
    VisualStateManager::go_to_state(&target, enabled_state, use_transitions);
    VisualStateManager::go_to_state(&target, selected_state, use_transitions);
}

fn update_visual_state_for_position(item: &Strong<DependencyObject>) {
    let state = match NavigationViewItemBase::position(item) {
        POSITION_TOP_PRIMARY | POSITION_TOP_FOOTER => "OnTopNavigationPrimary",
        POSITION_TOP_OVERFLOW => "OnTopNavigationOverflow",
        _ => "OnLeftNavigation",
    };
    VisualStateManager::go_to_state(item, state, false);
}

fn update_visual_state_for_chevron(item: &Strong<DependencyObject>, use_transitions: bool) {
    let target = state_target(item);
    if !is_assignable_from(TypeIndex(TYPE_NAVIGATIONVIEWITEMPRESENTER), target.type_index()) {
        return;
    }
    let (is_pointer_over, is_pressed, is_closed_compact) = with_data(item, |data| {
        (data.is_pointer_over, data.is_pressed, data.is_closed_compact)
    })
    .unwrap_or((false, false, false));
    let enabled = is_enabled(item);
    let pointer_state = if enabled && is_pointer_over {
        if is_pressed { "Pressed" } else { "PointerOver" }
    } else if enabled && is_pressed {
        "Pressed"
    } else {
        "Normal"
    };
    let has_children = NavigationViewItem::has_children(item);
    let show_in_flyout = is_closed_compact && is_top_level_item(item);
    let chevron_state = if has_children && !show_in_flyout {
        if NavigationViewItem::is_expanded(item) {
            "ChevronVisibleOpen"
        } else {
            "ChevronVisibleClosed"
        }
    } else {
        "ChevronHidden"
    };
    VisualStateManager::go_to_state(&target, chevron_state, use_transitions);
    let has_had_children = with_data(item, |data| data.has_had_children).unwrap_or(false);
    if !has_had_children {
        return;
    }
    let pointer_chevron = match (pointer_state, chevron_state) {
        ("Normal", "ChevronHidden") => "NormalChevronHidden",
        ("Normal", "ChevronVisibleOpen") => "NormalChevronVisibleOpen",
        ("Normal", "ChevronVisibleClosed") => "NormalChevronVisibleClosed",
        ("PointerOver", "ChevronHidden") => "PointerOverChevronHidden",
        ("PointerOver", "ChevronVisibleOpen") => "PointerOverChevronVisibleOpen",
        ("PointerOver", "ChevronVisibleClosed") => "PointerOverChevronVisibleClosed",
        ("Pressed", "ChevronHidden") => "PressedChevronHidden",
        ("Pressed", "ChevronVisibleOpen") => "PressedChevronVisibleOpen",
        ("Pressed", "ChevronVisibleClosed") => "PressedChevronVisibleClosed",
        _ => "NormalChevronHidden",
    };
    VisualStateManager::go_to_state(&target, pointer_chevron, use_transitions);
}

/// `NavigationViewItem::OnIsExpandedPropertyChanged`/`UpdateIsClosedCompact`: updates the closed
/// compact flag from the owning NavigationView.
pub(crate) fn set_closed_compact(item: &Strong<DependencyObject>, is_closed_compact: bool) {
    let changed = with_data_mut(item, |data| {
        if data.is_closed_compact == is_closed_compact {
            false
        } else {
            data.is_closed_compact = is_closed_compact;
            true
        }
    })
    .unwrap_or(false);
    if changed {
        update_visual_state(item, true);
    }
}

/// `NavigationViewItemBase::Depth` change: indent the presenter's content grid.
pub(crate) fn update_item_indentation(item: &Strong<DependencyObject>) {
    if let Some(presenter) = with_data(item, |data| {
        data.parts.presenter.as_ref().and_then(Weak::upgrade)
    })
    .flatten()
    {
        let depth = NavigationViewItemBase::depth(item);
        NavigationViewItemPresenter::update_content_left_indentation(
            &presenter,
            f64::from(depth) * ITEM_INDENTATION,
        );
    }
}

/// `c_itemIndentation` (`NavigationViewItem.cpp`): 16 DIP per nesting level.
const ITEM_INDENTATION: f64 = 16.0;

/// Entry points for `Microsoft.UI.Xaml.Controls.NavigationViewItem`.
pub struct NavigationViewItem;

impl NavigationViewItem {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &NAVIGATION_VIEW_ITEM_VTABLE
    }

    /// Creates an empty item with its `MenuItems` collection.
    pub fn create() -> Strong<DependencyObject> {
        create_navigation_view_item(TypeIndex(TYPE_NAVIGATIONVIEWITEM))
    }

    /// `GetSelectionIndicator` (:209-217): the presenter's `SelectionIndicator` template part
    /// (`NavigationViewItemHelper::Init`), or `None` before the presenter has a template.
    pub(crate) fn selection_indicator(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        let presenter = with_data(item, |data| data.parts.presenter.as_ref().and_then(Weak::upgrade)).flatten()?;
        crate::control::Control::get_template_child(&presenter, "SelectionIndicator")
    }

    /// `GetRepeater`: the repeater of the children.
    pub(crate) fn repeater(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_data(item, |data| data.parts.menu_items_host.as_ref().and_then(Weak::upgrade)).flatten()
    }

    /// `CreatedByNavigationViewItemsFactory`.
    pub(crate) fn created_by_items_factory(item: &DependencyObject) -> bool {
        with_data(item, |data| data.created_by_items_factory).unwrap_or(false)
    }

    pub(crate) fn set_created_by_items_factory(item: &DependencyObject) {
        with_data_mut(item, |data| data.created_by_items_factory = true);
    }

    /// `Icon`.
    pub fn icon(item: &DependencyObject) -> Value {
        item.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_ICON))
    }

    /// Writes `Icon`.
    pub fn set_icon(item: &DependencyObject, icon: Value) -> Result<(), PropertyError> {
        item.set_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_ICON), icon)
    }

    /// `CompactPaneLength` (read-only; synced from the owning NavigationView).
    pub fn compact_pane_length(item: &DependencyObject) -> f64 {
        compact_pane_length(item)
    }

    /// The owning NavigationView's write of `CompactPaneLength` (read-only for app code).
    pub fn set_compact_pane_length(
        item: &DependencyObject,
        length: f64,
    ) -> Result<(), PropertyError> {
        item.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWITEM_COMPACTPANELENGTH),
            Value::F64(length),
        )
    }

    /// `SelectsOnInvoked`.
    pub fn selects_on_invoked(item: &DependencyObject) -> bool {
        flag(item, PROP_NAVIGATIONVIEWITEM_SELECTSONINVOKED)
    }

    /// Writes `SelectsOnInvoked`.
    pub fn set_selects_on_invoked(
        item: &DependencyObject,
        selects: bool,
    ) -> Result<(), PropertyError> {
        item.set_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_SELECTSONINVOKED), Value::Bool(selects))
    }

    /// `IsExpanded`.
    pub fn is_expanded(item: &DependencyObject) -> bool {
        flag(item, PROP_NAVIGATIONVIEWITEM_ISEXPANDED)
    }

    /// Writes `IsExpanded`.
    pub fn set_is_expanded(item: &DependencyObject, expanded: bool) -> Result<(), PropertyError> {
        item.set_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_ISEXPANDED), Value::Bool(expanded))
    }

    /// `HasUnrealizedChildren`.
    pub fn has_unrealized_children(item: &DependencyObject) -> bool {
        flag(item, PROP_NAVIGATIONVIEWITEM_HASUNREALIZEDCHILDREN)
    }

    /// `IsChildSelected`.
    pub fn is_child_selected(item: &DependencyObject) -> bool {
        flag(item, PROP_NAVIGATIONVIEWITEM_ISCHILDSELECTED)
    }

    /// Writes `IsChildSelected`.
    pub fn set_is_child_selected(
        item: &DependencyObject,
        selected: bool,
    ) -> Result<(), PropertyError> {
        item.set_value(
            PropertyIndex(PROP_NAVIGATIONVIEWITEM_ISCHILDSELECTED),
            Value::Bool(selected),
        )
    }

    /// `MenuItems`: the read-only collection of child items.
    pub fn menu_items(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_data(item, |data| data.menu_items.clone()).flatten()
    }

    /// `MenuItemsSource`.
    pub fn menu_items_source(item: &DependencyObject) -> Value {
        item.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_MENUITEMSSOURCE))
    }

    /// `HasChildren` (:715-723): the item has `MenuItems` or unrealized children. The items of a
    /// `MenuItemsSource` are mirrored into `MenuItems`, so an empty source has no children.
    pub fn has_children(item: &DependencyObject) -> bool {
        Self::menu_items(item)
            .map(|items| ItemCollection::size(&items) > 0)
            .unwrap_or(false)
            || Self::has_unrealized_children(item)
    }

    /// `HasPotentialChildren` (:725-730): also a `MenuItemsSource` that is empty.
    pub fn has_potential_children(item: &DependencyObject) -> bool {
        Self::menu_items(item)
            .map(|items| ItemCollection::size(&items) > 0)
            .unwrap_or(false)
            || Self::has_unrealized_children(item)
            || !matches!(
                item.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_MENUITEMSSOURCE)),
                Value::Null
            )
    }

    /// `ShouldShowIcon` (:732-735).
    pub fn should_show_icon(item: &DependencyObject) -> bool {
        !matches!(item.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_ICON)), Value::Null)
    }

    /// `ShouldShowInfoBadge` (:737-740).
    pub fn should_show_info_badge(item: &DependencyObject) -> bool {
        !matches!(item.get_value(PropertyIndex(PROP_NAVIGATIONVIEWITEM_INFOBADGE)), Value::Null)
    }

    /// `ShouldShowContent` (:748-751).
    pub fn should_show_content(item: &DependencyObject) -> bool {
        !matches!(
            item.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT)),
            Value::Null
        )
    }

    /// `IsOnLeftNav` (:753-757).
    pub fn is_on_left_nav(item: &DependencyObject) -> bool {
        is_on_left_nav(item)
    }

    /// `ForceCollapse` (:833-840): collapse an expanded item and remember to restore it.
    pub fn force_collapse(item: &Strong<DependencyObject>) {
        if Self::is_expanded(item) {
            let _ = Self::set_is_expanded(item, false);
            with_data_mut(item, |data| data.restore_to_expanded_state = true);
        }
    }

    /// `RestoreExpandedState` (:842-849).
    pub fn restore_expanded_state(item: &Strong<DependencyObject>) {
        let restore = with_data(item, |data| data.restore_to_expanded_state).unwrap_or(false);
        if restore {
            let _ = Self::set_is_expanded(item, true);
            with_data_mut(item, |data| data.restore_to_expanded_state = false);
        }
    }

    /// The item's `link` context, for the source-change handler (kept for symmetry with
    /// `ItemsControl`).
    pub(crate) fn link_of(item: &DependencyObject) -> u64 {
        LINKS.with(|links| {
            links
                .borrow()
                .iter()
                .find(|(_, weak)| {
                    weak.upgrade()
                        .is_some_and(|upgraded| Weak::from_ref(item).upgrade().is_some_and(|item| upgraded.ptr_eq(&item)))
                })
                .map(|(id, _)| *id)
                .unwrap_or(0)
        })
    }
}
