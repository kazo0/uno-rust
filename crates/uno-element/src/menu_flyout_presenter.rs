//! `Microsoft.UI.Xaml.Controls.MenuFlyoutPresenter`: the `ItemsControl` subclass a `MenuFlyout`
//! shows its items in (CTRL-02, CTRL-04; retires the Phase 5 D-09 code-built presenter).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/MenuFlyoutPresenter_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/components/controls/KeyDownUp/inc/MenuFlyoutKeyPressProcess.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/MenuFlyoutPresenter/MenuFlyoutPresenter.partial.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/MenuFlyoutPresenter/MenuFlyoutPresenterTemplateSettings.cs
//! Implements: Microsoft.UI.Xaml.Controls.MenuFlyoutPresenter, Microsoft.UI.Xaml.Controls.Primitives.MenuFlyoutPresenterTemplateSettings
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs
//!
//! `MenuFlyoutPresenter` is an `ItemsControl`: the menu items are their own containers
//! (`MenuFlyoutItemBase` derives `Control`), so `PrepareContainerForItemOverride` records the
//! parent presenter on each one and `OnItemsSourceChanged`/`OnItemsChanged` recompute the
//! `GetContainsToggleItems`/`GetContainsIconItems`/`GetContainsItemsWithKeyboardAcceleratorText`
//! flags every item's visual state reads and `UpdateTemplateSettings` fills
//! `MenuFlyoutPresenterTemplateSettings.FlyoutContentMinWidth` (the `FlyoutThemeMinWidth`
//! resource, clamped to the visible width) and each item's
//! `MenuFlyoutItemTemplateSettings.KeyboardAcceleratorTextMinWidth`.
//!
//! Keyboard navigation: `OnKeyDown` cycles focus with Up/Down (wrapping), consumes Tab, and
//! Left/Escape on a sub presenter closes the sub-menu (`HandleKeyDownLeftOrEscape`); a top-level
//! presenter leaves Escape to the popup so light dismiss closes the menu. `OnGotFocus`/
//! `OnLoaded` move focus to the first focusable item (`SetInitialFocus`/`CycleFocus`).
//!
//! Not ported: placement entrance animations and the pointer-exit sub-menu delay (the sub-menu
//! closes on Left/Escape, a click, or menu close).

use std::cell::RefCell;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_LOADED, EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN,
    PROP_MENUFLYOUTITEM_ICON, PROP_MENUFLYOUTPRESENTER_ISDEFAULTSHADOWENABLED,
    PROP_MENUFLYOUTPRESENTER_TEMPLATESETTINGS, PROP_MENUFLYOUTPRESENTERTEMPLATESETTINGS_FLYOUTCONTENTMINWIDTH,
    PROP_MENUFLYOUTSUBITEM_ICON, TYPE_MENUFLYOUTITEM, TYPE_MENUFLYOUTPRESENTER,
    TYPE_MENUFLYOUTPRESENTERTEMPLATESETTINGS, TYPE_MENUFLYOUTSEPARATOR, TYPE_MENUFLYOUTSUBITEM,
};
use uno_props::events::{EventIndex, RoutedEventHandlerFn};
use uno_props::{
    ClassVTable, CollectionChange, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs,
    Theme, Value,
};
use uno_styling::ResourceKey;

use crate::control::Control;
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::focus_properties;
use crate::item_collection::ItemCollection;
use crate::items_control::{ITEMS_CONTROL_VTABLE, ItemsControl, ItemsControlOverrides};
use crate::keyboard::KeyRoutedEventArgs;
use crate::menu_flyout_item::{
    self, MenuFlyoutItem, VK_DOWN, VK_ESCAPE, VK_GAMEPAD_DPAD_DOWN, VK_GAMEPAD_DPAD_UP,
    VK_GAMEPAD_LEFT_THUMBSTICK_DOWN, VK_GAMEPAD_LEFT_THUMBSTICK_UP, VK_LEFT, VK_TAB, VK_UP,
    keyboard_accelerator_text_desired_width, update_item_template_settings, update_visual_state,
};
use crate::ui_element::UIElement;

/// `MenuFlyoutPresenterTemplateSettings` (`Microsoft.UI.Xaml.Controls.Primitives`).
pub(crate) static MENU_FLYOUT_PRESENTER_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_MENUFLYOUTPRESENTERTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

/// Per-presenter state keyed by the presenter's identity (`ControlData::extra` belongs to the
/// `ItemsControl` base).
struct PresenterData {
    parent_flyout: Option<Weak<DependencyObject>>,
    owner_sub_item: Option<Weak<DependencyObject>>,
    focused_index: i32,
    contains_toggle_items: bool,
    contains_icon_items: bool,
    contains_items_with_keyboard_accelerator_text: bool,
    scroll_viewer: Option<Weak<DependencyObject>>,
    is_sub_presenter: bool,
    sub_presenter: Option<Weak<DependencyObject>>,
    depth: u32,
}

impl Default for PresenterData {
    fn default() -> Self {
        PresenterData {
            parent_flyout: None,
            owner_sub_item: None,
            focused_index: -1,
            contains_toggle_items: false,
            contains_icon_items: false,
            contains_items_with_keyboard_accelerator_text: false,
            scroll_viewer: None,
            is_sub_presenter: false,
            sub_presenter: None,
            depth: 0,
        }
    }
}

thread_local! {
    static PRESENTERS: RefCell<Vec<(Weak<DependencyObject>, PresenterData)>> = const { RefCell::new(Vec::new()) };
}

fn register_presenter(presenter: &Strong<DependencyObject>) {
    PRESENTERS.with(|list| {
        list.borrow_mut().push((presenter.downgrade(), PresenterData::default()));
    });
}

fn with_data<R>(presenter: &DependencyObject, f: impl FnOnce(&PresenterData) -> R) -> Option<R> {
    PRESENTERS.with(|list| {
        let mut list = list.borrow_mut();
        list.retain(|(weak, _)| weak.upgrade().is_some());
        let (_, data) = list.iter().find(|(weak, _)| {
            weak.upgrade().is_some_and(|object| std::ptr::eq(&*object, presenter))
        })?;
        Some(f(data))
    })
}

fn with_data_mut<R>(
    presenter: &DependencyObject,
    f: impl FnOnce(&mut PresenterData) -> R,
) -> Option<R> {
    PRESENTERS.with(|list| {
        let mut list = list.borrow_mut();
        list.retain(|(weak, _)| weak.upgrade().is_some());
        let (_, data) = list.iter_mut().find(|(weak, _)| {
            weak.upgrade().is_some_and(|object| std::ptr::eq(&*object, presenter))
        })?;
        Some(f(data))
    })
}

static PRESENTER_OVERRIDES: ItemsControlOverrides = ItemsControlOverrides {
    prepare_container_for_item_override: Some(prepare_container_for_item),
    clear_container_for_item_override: Some(clear_container_for_item),
    on_items_changed: Some(on_items_changed),
    ..ItemsControlOverrides::NONE
};

pub(crate) static MENU_FLYOUT_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_MENUFLYOUTPRESENTER),
    base: Some(&ITEMS_CONTROL_VTABLE),
    create: Some(create_menu_flyout_presenter),
    validate_set: ITEMS_CONTROL_VTABLE.validate_set,
    on_property_changed: Some(presenter_property_changed),
    drain_class_data: ITEMS_CONTROL_VTABLE.drain_class_data,
    for_each_child: ITEMS_CONTROL_VTABLE.for_each_child,
    overrides: Some(&PRESENTER_OVERRIDES),
    on_apply_template: Some(presenter_on_apply_template),
    on_create_automation_peer: Some(
        crate::menu_flyout_presenter_automation_peer::on_create_automation_peer,
    ),
    ..ClassVTable::EMPTY
};

fn create_menu_flyout_presenter(type_index: TypeIndex) -> Strong<DependencyObject> {
    let presenter = ItemsControl::create_derived(type_index, &MENU_FLYOUT_PRESENTER_VTABLE);
    register_presenter(&presenter);
    // `MenuFlyoutPresenter::PrepareState` (MenuFlyoutPresenter_Partial.cpp:55-78): TemplateSettings
    // is created with the presenter.
    let settings = DependencyObject::new(&MENU_FLYOUT_PRESENTER_TEMPLATE_SETTINGS_VTABLE);
    let _ = settings.set_value_internal(
        PropertyIndex(PROP_MENUFLYOUTPRESENTERTEMPLATESETTINGS_FLYOUTCONTENTMINWIDTH),
        Value::F64(0.0),
    );
    let _ = presenter.set_value_internal(
        PropertyIndex(PROP_MENUFLYOUTPRESENTER_TEMPLATESETTINGS),
        Value::Object(settings),
    );
    for (event, handler) in [
        (EVENT_UIELEMENT_KEYDOWN, presenter_on_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, presenter_on_got_focus as RoutedEventHandlerFn),
        (EVENT_FRAMEWORKELEMENT_LOADED, presenter_on_loaded as RoutedEventHandlerFn),
    ] {
        add_handler_record(
            &presenter,
            EventIndex(event),
            handler,
            std::ptr::null_mut(),
            None,
            false,
        );
    }
    presenter
}

fn presenter_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = ITEMS_CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
}

// ---------------------------------------------------------------------------------------------
// ItemsControl overrides

fn prepare_container_for_item(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    ItemsControl::prepare_container_for_item_override_default(control, container, item);
    if is_assignable_from(TypeIndex(TYPE_MENUFLYOUTITEM), container.type_index())
        || is_assignable_from(TypeIndex(TYPE_MENUFLYOUTSUBITEM), container.type_index())
        || is_assignable_from(
            TypeIndex(uno_meta::tables::TYPE_MENUFLYOUTITEMBASE),
            container.type_index(),
        )
    {
        menu_flyout_item::set_parent_presenter(container, Some(control));
    }
}

fn clear_container_for_item(
    control: &Strong<DependencyObject>,
    container: &Strong<DependencyObject>,
    item: &Value,
) {
    ItemsControl::clear_container_for_item_override_default(control, container, item);
    if is_assignable_from(
        TypeIndex(uno_meta::tables::TYPE_MENUFLYOUTITEMBASE),
        container.type_index(),
    ) {
        menu_flyout_item::set_parent_presenter(container, None);
    }
}

/// `MenuFlyoutPresenter::OnItemsSourceChanged` (MenuFlyoutPresenter_Partial.cpp:270-350) and the
/// `OnItemsChanged` tail: recompute the containment flags and the template settings.
fn on_items_changed(control: &Strong<DependencyObject>, _change: CollectionChange, _index: u32) {
    refresh_item_flags(control);
    update_template_settings(control);
}

fn refresh_item_flags(presenter: &Strong<DependencyObject>) {
    let items = ItemsControl::items(presenter);
    let count = ItemCollection::size(&items);
    let mut has_toggle = false;
    let mut has_icon = false;
    let mut has_accel = false;
    for index in 0..count {
        let Ok(Value::Object(item)) = ItemCollection::get_at(&items, index) else { continue };
        if is_assignable_from(TypeIndex(TYPE_MENUFLYOUTITEM), item.type_index()) {
            has_toggle |= menu_flyout_item::item_has_toggle(&item);
            has_icon |= matches!(
                item.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_ICON)),
                Value::Object(_)
            );
            has_accel |= !MenuFlyoutItem::keyboard_accelerator_text_override(&item).is_empty();
        } else if is_assignable_from(TypeIndex(TYPE_MENUFLYOUTSUBITEM), item.type_index()) {
            has_icon |= matches!(
                item.get_value(PropertyIndex(PROP_MENUFLYOUTSUBITEM_ICON)),
                Value::Object(_)
            );
        }
        if has_toggle && has_icon && has_accel {
            break;
        }
    }
    with_data_mut(presenter, |data| {
        data.focused_index = -1;
        data.contains_toggle_items = has_toggle;
        data.contains_icon_items = has_icon;
        data.contains_items_with_keyboard_accelerator_text = has_accel;
    });
    for index in 0..count {
        if let Ok(Value::Object(item)) = ItemCollection::get_at(&items, index)
            && is_assignable_from(
                TypeIndex(uno_meta::tables::TYPE_MENUFLYOUTITEMBASE),
                item.type_index(),
            )
        {
            update_visual_state(&item, false);
        }
    }
}

/// `MenuFlyoutPresenter::UpdateTemplateSettings` (MenuFlyoutPresenter_Partial.cpp:918-977).
pub(crate) fn update_template_settings(presenter: &Strong<DependencyObject>) {
    let Some(settings) = template_settings(presenter) else { return };
    if let Some(flyout) = parent_flyout(presenter) {
        let touch = matches!(
            crate::menu_flyout::input_device_type_used_to_open(&flyout),
            2 | 5
        );
        let key = if touch { "FlyoutThemeTouchMinWidth" } else { "FlyoutThemeMinWidth" };
        let theme = match uno_props::theming::effective_theme(presenter) {
            Theme::None => uno_styling::framework_theming::effective_base_theme(),
            theme => theme,
        };
        let min_width = uno_styling::lookup_with_scope(
            presenter,
            None,
            &ResourceKey::string(key),
            theme,
            uno_styling::framework_theming::high_contrast(),
        )
        .and_then(|value| match value {
            Value::F64(value) => Some(value),
            Value::I32(value) => Some(f64::from(value)),
            _ => None,
        })
        .unwrap_or(0.0);
        let visible_width = crate::content_root::root_state_for_element(presenter)
            .map_or(f64::INFINITY, |state| f64::from(state.size().width));
        let _ = settings.set_value_internal(
            PropertyIndex(PROP_MENUFLYOUTPRESENTERTEMPLATESETTINGS_FLYOUTCONTENTMINWIDTH),
            Value::F64(min_width.min(visible_width)),
        );
    }
    let items = ItemsControl::items(presenter);
    let count = ItemCollection::size(&items);
    let mut max_width = 0.0f64;
    for index in 0..count {
        if let Ok(Value::Object(item)) = ItemCollection::get_at(&items, index)
            && is_assignable_from(TypeIndex(TYPE_MENUFLYOUTITEM), item.type_index())
        {
            max_width = max_width.max(keyboard_accelerator_text_desired_width(&item));
        }
    }
    for index in 0..count {
        if let Ok(Value::Object(item)) = ItemCollection::get_at(&items, index)
            && is_assignable_from(TypeIndex(TYPE_MENUFLYOUTITEM), item.type_index())
        {
            update_item_template_settings(&item, max_width);
        }
    }
}

fn presenter_on_apply_template(presenter: &Strong<DependencyObject>) {
    let scroll_viewer = Control::get_template_child(presenter, "MenuFlyoutPresenterScrollViewer");
    with_data_mut(presenter, |data| {
        data.scroll_viewer = scroll_viewer.map(|viewer| viewer.downgrade());
    });
    update_template_settings(presenter);
}

// ---------------------------------------------------------------------------------------------
// Keyboard and focus

pub(crate) fn handle_up_or_down_key(presenter: &Strong<DependencyObject>, is_down: bool) {
    cycle_focus(presenter, is_down, FocusState::Keyboard);
}

fn cycle_focus(
    presenter: &Strong<DependencyObject>,
    should_cycle_down: bool,
    focus_state: FocusState,
) {
    ensure_initial_focus_index(presenter);
    let original_focused_index = with_data(presenter, |data| data.focused_index).unwrap_or(-1);
    let mut original = original_focused_index;
    let items = ItemsControl::items(presenter);
    let count = ItemCollection::size(&items) as i32;
    let delta = if should_cycle_down { 1 } else { -1 };
    let wrap = |index: i32| -> i32 {
        if index < 0 {
            count - 1
        } else if index >= count {
            0
        } else {
            index
        }
    };
    let mut index = if original_focused_index == -1 {
        let start = if should_cycle_down { 0 } else { count - 1 };
        original = wrap(start - delta);
        start
    } else {
        wrap(original_focused_index + delta)
    };
    while index >= 0 && index < count {
        let Ok(Value::Object(item)) = ItemCollection::get_at(&items, index as u32) else {
            break;
        };
        let focusable = is_assignable_from(TypeIndex(TYPE_MENUFLYOUTITEM), item.type_index())
            || is_assignable_from(TypeIndex(TYPE_MENUFLYOUTSUBITEM), item.type_index());
        if focusable
            && focus_properties::is_focusable(&item)
            && UIElement::focus(&item, focus_state)
        {
            with_data_mut(presenter, |data| data.focused_index = index);
            break;
        }
        if index == original {
            break;
        }
        index = wrap(index + delta);
    }
}

fn ensure_initial_focus_index(presenter: &Strong<DependencyObject>) {
    if with_data(presenter, |data| data.focused_index).unwrap_or(-1) != -1 {
        return;
    }
    let Some(focused) = crate::focus_manager::focused_element_for(presenter) else {
        return;
    };
    if focused.ptr_eq(presenter) {
        return;
    }
    let items = ItemsControl::items(presenter);
    for index in 0..ItemCollection::size(&items) {
        if let Ok(Value::Object(item)) = ItemCollection::get_at(&items, index)
            && item.ptr_eq(&focused)
        {
            with_data_mut(presenter, |data| data.focused_index = index as i32);
            break;
        }
    }
}

/// `MenuFlyoutPresenter::SetInitialFocus` (MenuFlyoutPresenter_Partial.cpp:979-1017).
fn set_initial_focus(presenter: &Strong<DependencyObject>) {
    let focus_state = element_focus_state(presenter);
    let focused_index = with_data(presenter, |data| data.focused_index).unwrap_or(-1);
    if focused_index == -1 && focus_state != FocusState::Unfocused {
        cycle_focus(presenter, true, focus_state);
    } else if focus_state == FocusState::Unfocused
        && let Some(focused) = crate::focus_manager::focused_element_for(presenter)
    {
        let items = ItemsControl::items(presenter);
        for index in 0..ItemCollection::size(&items) {
            if let Ok(Value::Object(item)) = ItemCollection::get_at(&items, index)
                && item.ptr_eq(&focused)
            {
                with_data_mut(presenter, |data| data.focused_index = index as i32);
                break;
            }
        }
    }
}

fn element_focus_state(element: &DependencyObject) -> FocusState {
    UIElement::focus_state(element)
}

extern "C" fn presenter_on_key_down(
    _ctx: *mut std::ffi::c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if args.handled() {
        return;
    }
    let Some(presenter) = Weak::from_ref(sender).upgrade() else { return };
    let Some(key_args) = args.payload::<KeyRoutedEventArgs>() else { return };
    let key = key_args.key();
    let handled = if matches!(key, VK_UP | VK_GAMEPAD_DPAD_UP | VK_GAMEPAD_LEFT_THUMBSTICK_UP) {
        handle_up_or_down_key(&presenter, false);
        true
    } else if matches!(
        key,
        VK_DOWN | VK_GAMEPAD_DPAD_DOWN | VK_GAMEPAD_LEFT_THUMBSTICK_DOWN
    ) {
        handle_up_or_down_key(&presenter, true);
        true
    } else if key == VK_TAB {
        true
    } else if matches!(key, VK_LEFT | VK_ESCAPE) {
        if is_sub_presenter(&presenter) {
            close_sub_menu(&presenter);
            true
        } else {
            // A top-level menu leaves Escape to the popup so light dismiss closes it.
            false
        }
    } else {
        false
    };
    if handled {
        args.set_handled(true);
    }
}

extern "C" fn presenter_on_got_focus(
    _ctx: *mut std::ffi::c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(presenter) = Weak::from_ref(sender).upgrade() {
        set_initial_focus(&presenter);
    }
}

extern "C" fn presenter_on_loaded(
    _ctx: *mut std::ffi::c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    if let Some(presenter) = Weak::from_ref(sender).upgrade() {
        set_initial_focus(&presenter);
    }
}

// ---------------------------------------------------------------------------------------------
// Sub-menu bookkeeping

/// `IMenuPresenter.CloseSubMenu`: closes this presenter's open sub-menu tree.
pub(crate) fn close_sub_menu(presenter: &Strong<DependencyObject>) {
    let sub = sub_presenter(presenter);
    if let Some(sub) = sub {
        close_sub_menu(&sub);
    }
    if let Some(owner) = owner_sub_item(presenter) {
        crate::menu_flyout_sub_item::MenuFlyoutSubItem::close(&owner);
    }
    reset_focused_index(presenter);
}

pub(crate) fn reset_focused_index(presenter: &DependencyObject) {
    with_data_mut(presenter, |data| data.focused_index = -1);
}

// ---------------------------------------------------------------------------------------------
// Position-in-set helpers (`MenuFlyoutPresenter::GetPositionInSetHelper`/`GetSizeOfSetHelper`)

fn visible(item: &DependencyObject) -> bool {
    focus_properties::is_visible(item)
}

pub(crate) fn position_in_set(item: &DependencyObject) -> i32 {
    let Some(presenter) = menu_flyout_item::parent_presenter(item) else {
        return -1;
    };
    let items = ItemsControl::items(&presenter);
    let count = ItemCollection::size(&items);
    let mut index_of = None;
    for index in 0..count {
        if let Ok(Value::Object(candidate)) = ItemCollection::get_at(&items, index)
            && std::ptr::eq(&*candidate, item)
        {
            index_of = Some(index);
            break;
        }
    }
    let Some(index_of) = index_of else { return -1 };
    let mut position = index_of as i32;
    for index in 0..index_of {
        if let Ok(Value::Object(previous)) = ItemCollection::get_at(&items, index)
            && (is_assignable_from(TypeIndex(TYPE_MENUFLYOUTSEPARATOR), previous.type_index())
                || !visible(&previous))
        {
            position -= 1;
        }
    }
    position + 1
}

pub(crate) fn size_of_set(item: &DependencyObject) -> i32 {
    let Some(presenter) = menu_flyout_item::parent_presenter(item) else {
        return -1;
    };
    let items = ItemsControl::items(&presenter);
    let count = ItemCollection::size(&items);
    let mut size = count as i32;
    for index in 0..count {
        if let Ok(Value::Object(entry)) = ItemCollection::get_at(&items, index)
            && (is_assignable_from(TypeIndex(TYPE_MENUFLYOUTSEPARATOR), entry.type_index())
                || !visible(&entry))
        {
            size -= 1;
        }
    }
    size
}

// ---------------------------------------------------------------------------------------------
// Accessors

pub(crate) fn parent_flyout(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(presenter, |data| data.parent_flyout.as_ref().and_then(Weak::upgrade)).flatten()
}

pub(crate) fn set_parent_flyout(
    presenter: &DependencyObject,
    flyout: Option<&Strong<DependencyObject>>,
) {
    with_data_mut(presenter, |data| {
        data.parent_flyout = flyout.map(|flyout| flyout.downgrade());
    });
}

pub(crate) fn sub_presenter(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(presenter, |data| data.sub_presenter.as_ref().and_then(Weak::upgrade)).flatten()
}

pub(crate) fn set_sub_presenter(
    presenter: &DependencyObject,
    sub: Option<&Strong<DependencyObject>>,
) {
    with_data_mut(presenter, |data| {
        data.sub_presenter = sub.map(|sub| sub.downgrade());
    });
}

/// The sub-item that owns this sub-menu presenter, while it is alive.
pub(crate) fn owner_sub_item(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_data(presenter, |data| {
        data.owner_sub_item.as_ref().and_then(Weak::upgrade)
    })
    .flatten()
}

pub(crate) fn set_owner_sub_item(
    presenter: &DependencyObject,
    owner: Option<&Strong<DependencyObject>>,
) {
    with_data_mut(presenter, |data| {
        data.owner_sub_item = owner.map(|owner| owner.downgrade());
    });
}

pub(crate) fn is_sub_presenter(presenter: &DependencyObject) -> bool {
    with_data(presenter, |data| data.is_sub_presenter).unwrap_or(false)
}

pub(crate) fn set_is_sub_presenter(presenter: &DependencyObject, value: bool) {
    with_data_mut(presenter, |data| data.is_sub_presenter = value);
}

pub(crate) fn depth(presenter: &DependencyObject) -> u32 {
    with_data(presenter, |data| data.depth).unwrap_or(0)
}

pub(crate) fn set_depth(presenter: &DependencyObject, value: u32) {
    with_data_mut(presenter, |data| data.depth = value);
}

pub(crate) fn contains_toggle_items(presenter: &DependencyObject) -> bool {
    with_data(presenter, |data| data.contains_toggle_items).unwrap_or(false)
}

pub(crate) fn contains_icon_items(presenter: &DependencyObject) -> bool {
    with_data(presenter, |data| data.contains_icon_items).unwrap_or(false)
}

pub(crate) fn contains_items_with_keyboard_accelerator_text(
    presenter: &DependencyObject,
) -> bool {
    with_data(presenter, |data| data.contains_items_with_keyboard_accelerator_text)
        .unwrap_or(false)
}

pub(crate) fn template_settings(
    presenter: &DependencyObject,
) -> Option<Strong<DependencyObject>> {
    match presenter.get_value(PropertyIndex(PROP_MENUFLYOUTPRESENTER_TEMPLATESETTINGS)) {
        Value::Object(settings) => Some(settings),
        _ => None,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.MenuFlyoutPresenter`.
pub struct MenuFlyoutPresenter;

impl MenuFlyoutPresenter {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &MENU_FLYOUT_PRESENTER_VTABLE
    }

    /// Creates an empty presenter.
    pub fn create() -> Strong<DependencyObject> {
        create_menu_flyout_presenter(TypeIndex(TYPE_MENUFLYOUTPRESENTER))
    }

    /// Whether `object` is a `MenuFlyoutPresenter`.
    pub fn is_menu_flyout_presenter(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_MENUFLYOUTPRESENTER), object.type_index())
    }

    /// `MenuFlyoutPresenter.TemplateSettings`.
    pub fn template_settings(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
        template_settings(presenter)
    }

    /// `MenuFlyoutPresenter.IsDefaultShadowEnabled` (default true; stored only).
    pub fn is_default_shadow_enabled(presenter: &DependencyObject) -> bool {
        matches!(
            presenter.get_value(PropertyIndex(PROP_MENUFLYOUTPRESENTER_ISDEFAULTSHADOWENABLED)),
            Value::Bool(true)
        )
    }

    /// Sets `MenuFlyoutPresenter.IsDefaultShadowEnabled`.
    pub fn set_is_default_shadow_enabled(
        presenter: &DependencyObject,
        enabled: bool,
    ) -> Result<(), PropertyError> {
        presenter.set_value(
            PropertyIndex(PROP_MENUFLYOUTPRESENTER_ISDEFAULTSHADOWENABLED),
            Value::Bool(enabled),
        )
    }

    /// `GetContainsToggleItems`: whether any item reserves the check column.
    pub fn contains_toggle_items(presenter: &DependencyObject) -> bool {
        contains_toggle_items(presenter)
    }

    /// `GetContainsIconItems`: whether any item has an icon.
    pub fn contains_icon_items(presenter: &DependencyObject) -> bool {
        contains_icon_items(presenter)
    }

    /// `GetContainsItemsWithKeyboardAcceleratorText`.
    pub fn contains_items_with_keyboard_accelerator_text(presenter: &DependencyObject) -> bool {
        contains_items_with_keyboard_accelerator_text(presenter)
    }

    /// The parent `MenuFlyout` while attached.
    pub fn parent_flyout(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
        parent_flyout(presenter)
    }

    /// Sets the parent `MenuFlyout`.
    pub fn set_parent_flyout(
        presenter: &DependencyObject,
        flyout: Option<&Strong<DependencyObject>>,
    ) {
        set_parent_flyout(presenter, flyout);
    }

    /// `MenuFlyoutPresenter.HandleUpOrDownKey`.
    pub fn handle_up_or_down_key(presenter: &Strong<DependencyObject>, is_down: bool) {
        handle_up_or_down_key(presenter, is_down);
    }

    /// `MenuFlyoutPresenter.UpdateTemplateSettings`.
    pub fn update_template_settings(presenter: &Strong<DependencyObject>) {
        update_template_settings(presenter);
    }

    /// Whether the presenter is a sub-menu presenter.
    pub fn is_sub_presenter(presenter: &DependencyObject) -> bool {
        is_sub_presenter(presenter)
    }

    /// Sets whether the presenter is a sub-menu presenter.
    pub fn set_is_sub_presenter(presenter: &DependencyObject, value: bool) {
        set_is_sub_presenter(presenter, value);
    }

    /// The presenter's sub-menu presenter while one is open.
    pub fn sub_presenter(presenter: &DependencyObject) -> Option<Strong<DependencyObject>> {
        sub_presenter(presenter)
    }

    /// Sets the presenter's sub-menu presenter.
    pub fn set_sub_presenter(
        presenter: &DependencyObject,
        sub: Option<&Strong<DependencyObject>>,
    ) {
        set_sub_presenter(presenter, sub);
    }

    /// Closes any open sub-menu of this presenter.
    pub fn close_sub_menu(presenter: &Strong<DependencyObject>) {
        close_sub_menu(presenter);
    }

    /// `GetPositionInSetHelper`: the item's 1-based position among non-separator, visible items.
    pub fn position_in_set(item: &DependencyObject) -> i32 {
        position_in_set(item)
    }

    /// `GetSizeOfSetHelper`: the number of non-separator, visible items in the presenter.
    pub fn size_of_set(item: &DependencyObject) -> i32 {
        size_of_set(item)
    }

    /// Sets the sub-item that owns this sub-menu presenter.
    pub fn set_owner_sub_item(
        presenter: &DependencyObject,
        owner: Option<&Strong<DependencyObject>>,
    ) {
        set_owner_sub_item(presenter, owner);
    }

    /// The sub-menu nesting depth (0 for the top-level presenter).
    pub fn depth(presenter: &DependencyObject) -> u32 {
        depth(presenter)
    }

    /// Sets the sub-menu nesting depth.
    pub fn set_depth(presenter: &DependencyObject, value: u32) {
        set_depth(presenter, value);
    }
}
