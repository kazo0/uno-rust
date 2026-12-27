//! `Microsoft.UI.Xaml.Controls.MenuFlyoutSubItem`: a menu item that opens a cascading sub-menu
//! (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/MenuFlyoutSubItem_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/MenuFlyoutSubItem.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/MenuFlyoutSubItem/MenuFlyoutSubItem.partial.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/CascadingMenuHelper.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.MenuFlyoutSubItem
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs
//!
//! `CMenuFlyoutSubItem::EnterImpl` (core MenuFlyoutSubItem.cpp) dead-enters `Items` for keyboard
//! accelerator registration; `keyboard_accelerator_utility`'s live walk follows it.
//!
//! The sub-item owns an `Items` collection (`PROP_MENUFLYOUTSUBITEM_ITEMS`; an `ItemCollection`
//! of `MenuFlyoutItemBase`) and,
//! lazily, an in-window `Popup` hosting a child `MenuFlyoutPresenter` (an `ItemsControl` with
//! `ItemsSource = Items`, `IsSubPresenter = true`). `Open` forwards the parent flyout's
//! presenter style/theme/DataContext/FlowDirection, opens the popup, places the child presenter
//! beside the parent item — to its right, flipping to its left when it does not fit inside the
//! root bounds — and focuses its first focusable item. The presenter is placed again when its
//! size changes. `Close` closes the child sub-menus, closes the popup and returns focus to the
//! sub-item. Keyboard: Up/Down navigate the parent presenter, Right/Enter/Space open the
//! sub-menu, Left/Escape close it (handled by the parent presenter when the event bubbles).
//! Pointer enter (non-touch) and release open it.
//! `ChangeVisualState` drives CommonStates (including `SubMenuOpened`), the placeholder and
//! padding states, and the radio `CheckedStates` when `RadioMenuFlyoutItem.AreCheckStatesEnabled`
//! is set on this sub-menu.

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_SIZECHANGED, EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN,
    EVENT_UIELEMENT_KEYUP, EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERENTERED,
    EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED,
    PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_MENUFLYOUTSUBITEM_ICON,
    PROP_MENUFLYOUTSUBITEM_TEXT, TYPE_MENUFLYOUTSUBITEM,
};
use uno_props::events::{EventIndex, RoutedEventHandlerFn};
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Value,
};
use uno_types::SizeF;

use crate::content_root::rasterization_scale_for;
use crate::event_manager::add_handler_record;
use crate::flyout_base::{element_root_bounds, natural_presenter_size};
use crate::focus_events::FocusState;
use crate::item_collection::ItemCollection;
use crate::items_control::ItemsControl;
use crate::keyboard::KeyRoutedEventArgs;
use crate::menu_flyout_item::{
    self, MENU_FLYOUT_ITEM_BASE_VTABLE, MenuFlyoutItemOverrides, VK_DOWN, VK_ENTER, VK_RIGHT,
    VK_SPACE, VK_UP, create_item_object, item_base_property_changed, item_for_each_child,
    item_is_enabled, parent_presenter, should_be_narrow, update_visual_state,
};
use crate::menu_flyout_presenter::{self, MenuFlyoutPresenter};
use crate::menu_flyout_sub_item_automation_peer;
use crate::pointer::PointerRoutedEventArgs;
use crate::popup::{self, Popup};
use crate::ui_element::{UIElement, layout_round_value, use_layout_rounding};
use crate::visual_state_manager::VisualStateManager;

/// Per-sub-item state.
struct SubItemData {
    items: Strong<DependencyObject>,
    popup: Option<Strong<DependencyObject>>,
    presenter: Option<Strong<DependencyObject>>,
    is_open: bool,
    is_pointer_over: bool,
    is_pressed: bool,
}

fn new_sub_item_data() -> SubItemData {
    SubItemData {
        items: ItemCollection::create(),
        popup: None,
            presenter: None,
            is_open: false,
        is_pointer_over: false,
        is_pressed: false,
    }
}

static SUB_ITEM_OVERRIDES: MenuFlyoutItemOverrides = MenuFlyoutItemOverrides {
    invoke: None,
    change_visual_state: Some(sub_item_change_visual_state),
    has_toggle: None,
};

/// The get-only `Items` vector (the XAML content property): reads return the collection the
/// sub-item was created with.
fn sub_item_default_value(item: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    (property.0 == uno_meta::tables::PROP_MENUFLYOUTSUBITEM_ITEMS)
        .then(|| with_sub_data(item, |data| data.items.clone()).map(Value::Object))
        .flatten()
}

pub(crate) static MENU_FLYOUT_SUB_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_MENUFLYOUTSUBITEM),
    base: Some(&MENU_FLYOUT_ITEM_BASE_VTABLE),
    create: Some(create_menu_flyout_sub_item),
    default_value: Some(sub_item_default_value),
    on_property_changed: Some(sub_item_property_changed),
    drain_class_data: MENU_FLYOUT_ITEM_BASE_VTABLE.drain_class_data,
    for_each_child: Some(item_for_each_child),
    overrides: Some(&SUB_ITEM_OVERRIDES),
    on_create_automation_peer: Some(menu_flyout_sub_item_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

fn create_menu_flyout_sub_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    let item = create_item_object(type_index, &MENU_FLYOUT_SUB_ITEM_VTABLE);
    menu_flyout_init_sub_item(&item);
    item
}

fn menu_flyout_init_sub_item(item: &Strong<DependencyObject>) {
    menu_flyout_item::init_item_sub_data(item, new_sub_item_data());
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERPRESSED, on_pointer_pressed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, on_pointer_released as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_got_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_lost_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYDOWN, on_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYUP, on_key_up as RoutedEventHandlerFn),
    ] {
        add_handler_record(item, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
}

fn with_sub_data<R>(item: &DependencyObject, f: impl FnOnce(&SubItemData) -> R) -> Option<R> {
    menu_flyout_item::with_item_sub_data(item, |data: &mut SubItemData| f(data))
}

fn with_sub_data_mut<R>(
    item: &DependencyObject,
    f: impl FnOnce(&mut SubItemData) -> R,
) -> Option<R> {
    menu_flyout_item::with_item_sub_data(item, f)
}

fn sub_item_property_changed(object: &DependencyObject, change: &PropertyChange) {
    item_base_property_changed(object, change);
    if change.property.0
        == uno_meta::tables::PROP_RADIOMENUFLYOUTITEM_ARECHECKSTATESENABLED
        && let Some(item) = Weak::from_ref(object).upgrade()
    {
        update_visual_state(&item, false);
    }
}

// ---------------------------------------------------------------------------------------------
// Open / close

/// `MenuFlyoutSubItem::EnsurePopupAndPresenter` (MenuFlyoutSubItem_Partial.cpp:464-531): creates
/// the in-window popup and the child `MenuFlyoutPresenter` once.
fn ensure_popup_and_presenter(item: &Strong<DependencyObject>) {
    if with_sub_data(item, |data| data.popup.is_some()).unwrap_or(false) {
        return;
    }
    let popup = Popup::create();
    let _ = Popup::set_is_light_dismiss_enabled(&popup, false);
    let presenter = MenuFlyoutPresenter::create();
    // `m_epPresenterSizeChangedHandler` (MenuFlyoutSubItem_Partial.cpp:309-315).
    add_handler_record(
        &presenter,
        EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED),
        on_presenter_size_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    MenuFlyoutPresenter::set_is_sub_presenter(&presenter, true);
    MenuFlyoutPresenter::set_owner_sub_item(&presenter, Some(item));
    let parent_depth = parent_presenter(item)
        .map(|parent| MenuFlyoutPresenter::depth(&parent))
        .unwrap_or(0);
    MenuFlyoutPresenter::set_depth(&presenter, parent_depth + 1);
    let _ = Popup::set_child(&popup, Some(&presenter));
    if let Some(items) = with_sub_data(item, |data| data.items.clone()) {
        let _ = ItemsControl::set_items_source(&presenter, Value::Object(items));
    }
    with_sub_data_mut(item, |data| {
        data.presenter = Some(presenter);
        data.popup = Some(popup);
    });
}

/// `MenuFlyoutSubItem::ForwardPresenterProperties` (MenuFlyoutSubItem_Partial.cpp:533-599).
fn forward_presenter_properties(
    item: &Strong<DependencyObject>,
    parent_presenter: &Strong<DependencyObject>,
    sub_presenter: &Strong<DependencyObject>,
) {
    if let Some(parent_flyout) = MenuFlyoutPresenter::parent_flyout(parent_presenter) {
        MenuFlyoutPresenter::set_parent_flyout(sub_presenter, Some(&parent_flyout));
        let style = crate::menu_flyout::MenuFlyout::menu_flyout_presenter_style(&parent_flyout);
        crate::flyout::apply_presenter_style(sub_presenter, &style);
        MenuFlyoutPresenter::update_template_settings(sub_presenter);
    }
    let data_context = parent_presenter.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT));
    let flow_direction = item.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION));
    forward_theme(item, parent_presenter, sub_presenter);
    let _ = sub_presenter.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), data_context);
    let _ = sub_presenter.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION), flow_direction.clone());
    if let Some(popup) = with_sub_data(item, |data| data.popup.clone()).flatten() {
        let _ = popup.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION), flow_direction);
    }
}

/// The sub-menu's presenter and popup take the theme of the menu it opens from.
fn forward_theme(
    item: &DependencyObject,
    parent_presenter: &DependencyObject,
    sub_presenter: &DependencyObject,
) {
    let property = PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME);
    let theme = parent_presenter.get_value(property);
    let _ = sub_presenter.set_value(property, theme.clone());
    if let Some(popup) = with_sub_data(item, |data| data.popup.clone()).flatten() {
        let _ = popup.set_value(property, theme);
    }
}

/// The theme of a menu changed while its sub-menu is open: the sub-menu, and the one open from
/// it, take it too. WinUI forwards it only when the sub-menu opens, so there an open one keeps
/// the old theme.
pub(crate) fn forward_theme_to_sub_menu_of(presenter: &DependencyObject) {
    if let Some(sub) = MenuFlyoutPresenter::sub_presenter(presenter)
        && let Some(item) = menu_flyout_presenter::owner_sub_item(&sub)
        && with_sub_data(&item, |data| data.is_open).unwrap_or(false)
    {
        forward_theme(&item, presenter, &sub);
        forward_theme_to_sub_menu_of(&sub);
    }
}

/// Places the open sub-menu for a presenter of this size: beside its item, on the left when the
/// right has no room, and moved up when it would leave the window (`CascadingMenuHelper::
/// GetPositionAndDirection`, CascadingMenuHelper.cpp:962-1110, without its 4 px overlap).
fn place(item: &Strong<DependencyObject>, size: SizeF) {
    let Some(popup) = with_sub_data(item, |data| data.popup.clone()).flatten() else {
        return;
    };
    let Some(root_state) = popup::registered_root_state(&popup) else {
        return;
    };
    let window = root_state.size();
    let mut item_bounds = element_root_bounds(item);
    // The parent menu may have been placed again in this layout (a border of another theme changes
    // the size of both). Its popup knows the new place, its presenter moves there with the next
    // arrange. In WinUI a popup's offset moves its child at once.
    if let Some(parent) = parent_presenter(item)
        && let Some(popup) = parent.parent().filter(|popup| popup::is_popup(popup))
        && let Some(arranged) = UIElement::layout_slot(&parent)
    {
        let scale = rasterization_scale_for(&parent);
        // As `popup_root::layout` rounds it.
        let round = |offset: f64| {
            if use_layout_rounding(&parent) {
                layout_round_value(offset as f32, scale)
            } else {
                offset as f32
            }
        };
        item_bounds.x += round(Popup::horizontal_offset(&popup)) - arranged.x;
        item_bounds.y += round(Popup::vertical_offset(&popup)) - arranged.y;
    }
    let mut x = item_bounds.x + item_bounds.width;
    if x + size.width > window.width {
        x = item_bounds.x - size.width;
    }
    let y = item_bounds.y.min(window.height - size.height);
    let _ = Popup::set_horizontal_offset(&popup, f64::from(x.max(0.0)));
    let _ = Popup::set_vertical_offset(&popup, f64::from(y.max(0.0)));
    if let Some(presenter) = with_sub_data(item, |data| data.presenter.clone()).flatten() {
        place_sub_menu_of(&presenter);
    }
}

/// Places the open sub-menu of a presenter again, whose items moved with it. A sub-menu's own
/// SizeChanged can come before the one that places its parent.
pub(crate) fn place_sub_menu_of(presenter: &DependencyObject) {
    if let Some(sub) = MenuFlyoutPresenter::sub_presenter(presenter)
        && let Some(item) = menu_flyout_presenter::owner_sub_item(&sub)
        && with_sub_data(&item, |data| data.is_open).unwrap_or(false)
    {
        place(&item, UIElement::render_size(&sub));
    }
}

/// `MenuFlyoutSubItem::OnPresenterSizeChanged` (MenuFlyoutSubItem_Partial.cpp:715-750): an open
/// sub-menu whose presenter changes size is placed again. Only the offsets change, so this
/// cannot lead to another size change.
extern "C" fn on_presenter_size_changed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(size) = args.size_changed().map(|args| args.new_size) else { return };
    let Some(item) = menu_flyout_presenter::owner_sub_item(sender) else { return };
    if with_sub_data(&item, |data| data.is_open).unwrap_or(false) {
        place(&item, SizeF { width: size.width as f32, height: size.height as f32 });
    }
}

/// `MenuFlyoutSubItem::Open` / `CascadingMenuHelper::OpenSubMenu`: shows the sub-menu beside
/// the parent item, flipping to the left when it does not fit.
pub(crate) fn open(item: &Strong<DependencyObject>) {
    if with_sub_data(item, |data| data.is_open).unwrap_or(false) {
        return;
    }
    ensure_popup_and_presenter(item);
    let Some(presenter) = with_sub_data(item, |data| data.presenter.clone()).flatten() else {
        return;
    };
    let Some(popup) = with_sub_data(item, |data| data.popup.clone()).flatten() else {
        return;
    };
    // Close any sibling sub-menu open on the parent presenter.
    let parent_presenter = parent_presenter(item);
    if let Some(parent) = &parent_presenter {
        let sibling = MenuFlyoutPresenter::sub_presenter(parent)
            .filter(|sub| !sub.ptr_eq(&presenter));
        if let Some(sibling) = sibling {
            MenuFlyoutPresenter::close_sub_menu(&sibling);
        }
        MenuFlyoutPresenter::set_sub_presenter(parent, Some(&presenter));
        forward_presenter_properties(item, parent, &presenter);
    }
    if let Some(root_state) = crate::content_root::root_state_for_element(item) {
        popup::set_visual_tree_root(&popup, &root_state);
    }
    with_sub_data_mut(item, |data| data.is_open = true);
    if Popup::set_is_open(&popup, true).is_err() {
        with_sub_data_mut(item, |data| data.is_open = false);
        return;
    }
    // As in `flyout_base::on_popup_opened`: the presenter has its style and template now, and a
    // reopen at the same size raises no SizeChanged.
    place(item, natural_presenter_size(&presenter));
    let focus_target = crate::focus_properties::first_focusable_element(&presenter)
        .unwrap_or_else(|| presenter.clone());
    let _ = UIElement::focus(&focus_target, FocusState::Programmatic);
    update_visual_state(item, true);
    menu_flyout_sub_item_automation_peer::raise_expand_collapse_automation_event(item, true);
}

/// `MenuFlyoutSubItem::Close`: closes the child sub-menus and the popup, and returns focus to
/// the sub-item.
pub(crate) fn close(item: &Strong<DependencyObject>) {
    if !with_sub_data(item, |data| data.is_open).unwrap_or(false) {
        return;
    }
    let presenter = with_sub_data(item, |data| data.presenter.clone()).flatten();
    let popup = with_sub_data(item, |data| data.popup.clone()).flatten();
    if let Some(presenter) = &presenter
        && let Some(sub) = MenuFlyoutPresenter::sub_presenter(presenter)
    {
        MenuFlyoutPresenter::close_sub_menu(&sub);
    }
    if let Some(popup) = &popup
        && popup::is_open(popup)
    {
        popup::set_open(popup, false);
    }
    if let (Some(parent), Some(presenter)) = (parent_presenter(item), &presenter)
        && MenuFlyoutPresenter::sub_presenter(&parent)
            .is_some_and(|sub| sub.ptr_eq(presenter))
    {
        MenuFlyoutPresenter::set_sub_presenter(&parent, None);
    }
    with_sub_data_mut(item, |data| data.is_open = false);
    let _ = UIElement::focus(item, FocusState::Programmatic);
    update_visual_state(item, true);
    menu_flyout_sub_item_automation_peer::raise_expand_collapse_automation_event(item, false);
}

// ---------------------------------------------------------------------------------------------
// Input handlers

fn pointer_is_touch(args: &RoutedEventArgs) -> bool {
    args.payload::<PointerRoutedEventArgs>()
        .is_some_and(|pointer| pointer.pointer().pointer_device_type() == crate::pointer::PointerDeviceType::Touch)
}

extern "C" fn on_pointer_entered(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if args.handled() {
        return;
    }
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    with_sub_data_mut(&item, |data| data.is_pointer_over = true);
    update_visual_state(&item, true);
    // CascadingMenuHelper opens on hover after a delay; the hover timer is not ported, so a
    // non-touch pointer opens immediately.
    if !pointer_is_touch(args) {
        open(&item);
    }
    args.set_handled(true);
}

extern "C" fn on_pointer_exited(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    with_sub_data_mut(&item, |data| {
        data.is_pointer_over = false;
        data.is_pressed = false;
    });
    update_visual_state(&item, true);
}

extern "C" fn on_pointer_pressed(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if args.handled() {
        return;
    }
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    if !item_is_enabled(&item) {
        return;
    }
    with_sub_data_mut(&item, |data| data.is_pressed = true);
    update_visual_state(&item, true);
    args.set_handled(true);
}

extern "C" fn on_pointer_released(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if args.handled() {
        return;
    }
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    with_sub_data_mut(&item, |data| data.is_pressed = false);
    update_visual_state(&item, true);
    open(&item);
    args.set_handled(true);
}

extern "C" fn on_got_focus(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(item) = Weak::from_ref(sender).upgrade() {
        update_visual_state(&item, true);
    }
}

extern "C" fn on_lost_focus(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(item) = Weak::from_ref(sender).upgrade() {
        with_sub_data_mut(&item, |data| data.is_pressed = false);
        update_visual_state(&item, true);
    }
}

/// `MenuFlyoutSubItem::OnKeyDown` + `CascadingMenuHelper::OnKeyDown`: Up/Down navigate the parent
/// presenter; Right/Enter/Space open the sub-menu.
extern "C" fn on_key_down(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if args.handled() {
        return;
    }
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    let Some(key_args) = args.payload::<KeyRoutedEventArgs>() else { return };
    let key = key_args.key();
    if matches!(key, VK_UP | VK_DOWN)
        && let Some(presenter) = parent_presenter(&item)
    {
        MenuFlyoutPresenter::handle_up_or_down_key(&presenter, key == VK_DOWN);
        update_visual_state(&item, true);
        args.set_handled(true);
        return;
    }
    if matches!(key, VK_RIGHT | VK_ENTER | VK_SPACE) {
        open(&item);
        args.set_handled(true);
    }
}

extern "C" fn on_key_up(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if args.handled() {
        return;
    }
    if let Some(item) = Weak::from_ref(sender).upgrade() {
        update_visual_state(&item, true);
    }
    args.set_handled(true);
}

// ---------------------------------------------------------------------------------------------
// Visual states

/// `MenuFlyoutSubItem::ChangeVisualState` (MenuFlyoutSubItem.partial.mux.cs:428-536).
fn sub_item_change_visual_state(item: &Strong<DependencyObject>, use_transitions: bool) {
    let (has_toggle, has_icon) = parent_presenter(item)
        .map(|presenter| {
            (
                MenuFlyoutPresenter::contains_toggle_items(&presenter),
                MenuFlyoutPresenter::contains_icon_items(&presenter),
            )
        })
        .unwrap_or((false, false));
    let enabled = item_is_enabled(item);
    let (is_open, pressed, pointer_over) = with_sub_data(item, |data| {
        (data.is_open, data.is_pressed, data.is_pointer_over)
    })
    .unwrap_or((false, false, false));

    // CommonStates
    let common = if !enabled {
        "Disabled"
    } else if is_open {
        "SubMenuOpened"
    } else if pressed {
        "Pressed"
    } else if pointer_over {
        "PointerOver"
    } else {
        "Normal"
    };
    VisualStateManager::go_to_state(item, common, use_transitions);

    // FocusStates
    if crate::button::template_has_state(item, "Unfocused") {
        let focus = UIElement::focus_state(item);
        let focus_state = if focus != FocusState::Unfocused && enabled {
            if focus == FocusState::Pointer { "PointerFocused" } else { "Focused" }
        } else {
            "Unfocused"
        };
        VisualStateManager::go_to_state(item, focus_state, use_transitions);
    }

    // CheckPlaceholderStates
    let placeholder = match (has_toggle, has_icon) {
        (true, true) => "CheckAndIconPlaceholder",
        (true, false) => "CheckPlaceholder",
        (false, true) => "IconPlaceholder",
        (false, false) => "NoPlaceholder",
    };
    VisualStateManager::go_to_state(item, placeholder, use_transitions);

    // PaddingSizeStates
    let padding = if should_be_narrow(item) { "NarrowPadding" } else { "DefaultPadding" };
    VisualStateManager::go_to_state(item, padding, use_transitions);

    // CheckedStates (the radio sub-menu style, when AreCheckStatesEnabled is set).
    if crate::radio_menu_flyout_item::RadioMenuFlyoutItem::are_check_states_enabled(item)
        && crate::button::template_has_state(item, "Checked")
    {
        let any_checked = {
            let mut checked = false;
            if let Some(items) = with_sub_data(item, |data| data.items.clone()) {
                for index in 0..ItemCollection::size(&items) {
                    if let Ok(Value::Object(entry)) = ItemCollection::get_at(&items, index)
                        && is_assignable_from(
                            TypeIndex(uno_meta::tables::TYPE_RADIOMENUFLYOUTITEM),
                            entry.type_index(),
                        )
                        && crate::radio_menu_flyout_item::RadioMenuFlyoutItem::is_checked(&entry)
                    {
                        checked = true;
                        break;
                    }
                }
            }
            checked
        };
        VisualStateManager::go_to_state(
            item,
            if any_checked { "Checked" } else { "Unchecked" },
            use_transitions,
        );
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.MenuFlyoutSubItem`.
pub struct MenuFlyoutSubItem;

impl MenuFlyoutSubItem {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &MENU_FLYOUT_SUB_ITEM_VTABLE
    }

    /// Creates an empty sub-menu item.
    pub fn create() -> Strong<DependencyObject> {
        create_menu_flyout_sub_item(TypeIndex(TYPE_MENUFLYOUTSUBITEM))
    }

    /// Whether `object` is a `MenuFlyoutSubItem`.
    pub fn is_menu_flyout_sub_item(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_MENUFLYOUTSUBITEM), object.type_index())
    }

    /// `MenuFlyoutSubItem.Text` (empty when unset).
    pub fn text(item: &DependencyObject) -> String {
        match item.get_value(PropertyIndex(PROP_MENUFLYOUTSUBITEM_TEXT)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `MenuFlyoutSubItem.Text`.
    pub fn set_text(item: &DependencyObject, text: &str) -> Result<(), PropertyError> {
        item.set_value(PropertyIndex(PROP_MENUFLYOUTSUBITEM_TEXT), Value::Str(text.into()))
    }

    /// `MenuFlyoutSubItem.Icon`.
    pub fn icon(item: &DependencyObject) -> Value {
        item.get_value(PropertyIndex(PROP_MENUFLYOUTSUBITEM_ICON))
    }

    /// Sets `MenuFlyoutSubItem.Icon`.
    pub fn set_icon(item: &DependencyObject, icon: Value) -> Result<(), PropertyError> {
        item.set_value(PropertyIndex(PROP_MENUFLYOUTSUBITEM_ICON), icon)
    }

    /// `MenuFlyoutSubItem.Items`.
    pub fn items(item: &DependencyObject) -> Strong<DependencyObject> {
        with_sub_data(item, |data| data.items.clone())
            .expect("a MenuFlyoutSubItem is created with its Items collection")
    }

    /// `MenuFlyoutSubItem.Open()`: opens the sub-menu.
    pub fn open(item: &Strong<DependencyObject>) {
        open(item);
    }

    /// `MenuFlyoutSubItem.Close()`: closes the sub-menu.
    pub fn close(item: &Strong<DependencyObject>) {
        close(item);
    }

    /// `MenuFlyoutSubItem.IsOpen`.
    pub fn is_open(item: &DependencyObject) -> bool {
        with_sub_data(item, |data| data.is_open).unwrap_or(false)
    }

    /// The sub-menu presenter once the popup has been created.
    pub fn presenter(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        with_sub_data(item, |data| data.presenter.clone()).flatten()
    }
}
