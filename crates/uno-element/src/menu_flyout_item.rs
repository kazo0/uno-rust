//! `Microsoft.UI.Xaml.Controls.MenuFlyoutItemBase` and `MenuFlyoutItem`: the menu item base
//! and the command item (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/MenuFlyoutItemBase_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/MenuFlyoutItem_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/components/controls/KeyDownUp/inc/MenuFlyoutKeyPressProcess.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/MenuFlyoutItem/MenuFlyoutItem.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/MenuFlyout/MenuFlyoutItem/MenuFlyoutItemBase.cs
//! Implements: Microsoft.UI.Xaml.Controls.MenuFlyoutItemBase, Microsoft.UI.Xaml.Controls.MenuFlyoutItem, Microsoft.UI.Xaml.Controls.Primitives.MenuFlyoutItemTemplateSettings
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_MenuFlyout.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FlowDirection.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager_DetachedElements.cs
//!
//! `MenuFlyoutItemBase` is the `Control` base of the menu items: it holds the weak parent
//! presenter link (`SetParentMenuFlyoutPresenter`), the `HasToggle` virtual (false here; true on
//! `ToggleMenuFlyoutItem` and `RadioMenuFlyoutItem`) and `GetShouldBeNarrow`
//! (MenuFlyoutItemBase_Partial.cpp:39-59).
//!
//! `MenuFlyoutItem` ports `Text`, `Icon`, `Command`/`CommandParameter`, `Click`,
//! `KeyboardAcceleratorTextOverride`, `TemplateSettings`, the pointer/keyboard press state
//! machine (`OnPointerPressed`/`Released`/`Entered`/`Exited`/`CaptureLost`, `OnKeyDown`/`KeyUp`
//! through `KeyPress::MenuFlyout`), `Invoke` (raises `Click`, `InvokePatternOnInvoked`, runs
//! `Command`, closes the owning menu), `UpdateCanExecute` (a command whose `CanExecute` is false
//! suppresses the item's enabled state), `InitializeKeyboardAcceleratorText` (stored only: the
//! `KeyboardAccelerator::GetStringRepresentation` table is not ported yet) and
//! `ChangeVisualState` (CommonStates, CheckPlaceholderStates, PaddingSizeStates,
//! KeyboardAcceleratorTextVisibility, and FocusStates when the template defines them).
//!
//! **Re-entrancy (T-08-14).** No class-data borrow is held across `Click`/`Command` handlers,
//! `CanExecute` or sub-menu callbacks: state is copied out, the call runs, then the state is
//! read again. Input device type used to open is not tracked yet, so `GetShouldBeNarrow` is
//! always false (the `DefaultPadding` state); keyboard presence is assumed true so accelerator
//! text shows when any item has accelerator text.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_ICOMMAND_CANEXECUTECHANGED, EVENT_MENUFLYOUTITEM_CLICK,
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_KEYUP,
    EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERCAPTURELOST,
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED,
    PROP_CONTROL_ISENABLED, PROP_MENUFLYOUTITEM_COMMAND, PROP_MENUFLYOUTITEM_COMMANDPARAMETER,
    PROP_MENUFLYOUTITEM_ICON, PROP_MENUFLYOUTITEM_KEYBOARDACCELERATORTEXTOVERRIDE,
    PROP_MENUFLYOUTITEM_TEMPLATESETTINGS, PROP_MENUFLYOUTITEM_TEXT,
    PROP_MENUFLYOUTITEMTEMPLATESETTINGS_KEYBOARDACCELERATORTEXTMINWIDTH,
    PROP_UIELEMENT_VISIBILITY, TYPE_MENUFLYOUTITEM, TYPE_MENUFLYOUTITEMBASE,
    TYPE_MENUFLYOUTITEMTEMPLATESETTINGS,
};
use uno_props::events::{self, EventIndex, HandlerToken, RoutedEventHandlerFn};
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Value,
};

use crate::button::ICommand;
use crate::control::{
    CONTROL_VTABLE, Control, control_drain_class_data, create_control_with, template_child,
};
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::keyboard::KeyRoutedEventArgs;
use crate::menu_flyout_item_automation_peer;
use crate::menu_flyout_presenter::MenuFlyoutPresenter;
use crate::pointer::PointerRoutedEventArgs;
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

/// `Windows.System.VirtualKey` values the menu family reads.
pub(crate) const VK_TAB: u32 = 9;
pub(crate) const VK_ENTER: u32 = 13;
pub(crate) const VK_ESCAPE: u32 = 27;
pub(crate) const VK_SPACE: u32 = 32;
pub(crate) const VK_LEFT: u32 = 37;
pub(crate) const VK_UP: u32 = 38;
pub(crate) const VK_RIGHT: u32 = 39;
pub(crate) const VK_DOWN: u32 = 40;
pub(crate) const VK_GAMEPAD_A: u32 = 195;
pub(crate) const VK_GAMEPAD_DPAD_UP: u32 = 203;
pub(crate) const VK_GAMEPAD_DPAD_DOWN: u32 = 204;
pub(crate) const VK_GAMEPAD_LEFT_THUMBSTICK_UP: u32 = 211;
pub(crate) const VK_GAMEPAD_LEFT_THUMBSTICK_DOWN: u32 = 212;

/// Per-item state (`MenuFlyoutItem` fields, MenuFlyoutItem_Partial.h).
pub(crate) struct MenuFlyoutItemData {
    /// `m_wrParentMenuFlyoutPresenter`.
    pub(crate) parent_presenter: Option<Weak<DependencyObject>>,
    /// `CControl::m_fSuppressIsEnabled`, set by `UpdateCanExecute`.
    pub(crate) suppress_is_enabled: bool,
    /// `m_epCanExecuteChangedHandler`: command, token, registry key.
    pub(crate) can_execute_changed: Option<(Weak<DependencyObject>, HandlerToken, usize)>,
    /// `m_bIsPointerOver`.
    pub(crate) is_pointer_over: bool,
    /// `m_bIsPressed`.
    pub(crate) is_pressed: bool,
    /// `m_bIsPointerLeftButtonDown`.
    pub(crate) is_pointer_left_button_down: bool,
    /// `m_bIsSpaceOrEnterKeyDown`.
    pub(crate) is_space_or_enter_key_down: bool,
    /// `m_bIsNavigationAcceptOrGamepadAKeyDown`.
    pub(crate) is_navigation_accept_key_down: bool,
    /// `m_shouldPerformActions`.
    pub(crate) should_perform_actions: bool,
    /// `m_ownsKeyboardAcceleratorTextOverride`.
    pub(crate) owns_keyboard_accelerator_text_override: bool,
    /// `m_isSettingKeyboardAcceleratorTextOverride`.
    pub(crate) is_setting_keyboard_accelerator_text_override: bool,
    /// `m_maxKeyboardAcceleratorTextWidth`.
    pub(crate) max_keyboard_accelerator_text_width: f64,
    /// `m_tpKeyboardAcceleratorTextBlock`.
    pub(crate) keyboard_accelerator_text_block: Option<Strong<DependencyObject>>,
    /// A subclass's own state (toggle/radio/sub-item).
    pub(crate) sub: Option<Box<dyn Any>>,
}

impl Default for MenuFlyoutItemData {
    fn default() -> Self {
        MenuFlyoutItemData {
            parent_presenter: None,
            suppress_is_enabled: false,
            can_execute_changed: None,
            is_pointer_over: false,
            is_pressed: false,
            is_pointer_left_button_down: false,
            is_space_or_enter_key_down: false,
            is_navigation_accept_key_down: false,
            should_perform_actions: false,
            owns_keyboard_accelerator_text_override: true,
            is_setting_keyboard_accelerator_text_override: false,
            max_keyboard_accelerator_text_width: 0.0,
            keyboard_accelerator_text_block: None,
            sub: None,
        }
    }
}

/// The menu-item overridables a subclass replaces (`Invoke`, `ChangeVisualState`,
/// `HasToggle`), on the subclass's `overrides` slot.
pub struct MenuFlyoutItemOverrides {
    /// `MenuFlyoutItem::Invoke` (MenuFlyoutItem_Partial.cpp:171-218).
    pub invoke: Option<fn(&Strong<DependencyObject>)>,
    /// `ChangeVisualState(useTransitions)`.
    pub change_visual_state: Option<fn(&Strong<DependencyObject>, bool)>,
    /// `MenuFlyoutItem::HasToggle` (MenuFlyoutItem_Partial.h:99): false here, true on the
    /// toggle and radio items.
    pub has_toggle: Option<fn(&DependencyObject) -> bool>,
}

impl MenuFlyoutItemOverrides {
    /// A table that overrides nothing.
    pub const NONE: MenuFlyoutItemOverrides =
        MenuFlyoutItemOverrides { invoke: None, change_visual_state: None, has_toggle: None };
}

static MENU_FLYOUT_ITEM_OVERRIDES: MenuFlyoutItemOverrides = MenuFlyoutItemOverrides {
    invoke: Some(item_invoke),
    change_visual_state: Some(item_change_visual_state),
    has_toggle: Some(item_has_toggle_default),
};

pub(crate) static MENU_FLYOUT_ITEM_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_MENUFLYOUTITEMBASE),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_menu_flyout_item_base),
    on_property_changed: Some(item_base_property_changed),
    drain_class_data: Some(item_base_drain_class_data),
    for_each_child: Some(item_for_each_child),
    ..ClassVTable::EMPTY
};

pub(crate) static MENU_FLYOUT_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_MENUFLYOUTITEM),
    base: Some(&MENU_FLYOUT_ITEM_BASE_VTABLE),
    create: Some(create_menu_flyout_item),
    on_property_changed: Some(item_property_changed),
    drain_class_data: Some(item_base_drain_class_data),
    for_each_child: Some(item_for_each_child),
    overrides: Some(&MENU_FLYOUT_ITEM_OVERRIDES),
    on_apply_template: Some(item_on_apply_template),
    on_create_automation_peer: Some(menu_flyout_item_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// `MenuFlyoutItemTemplateSettings` (`Microsoft.UI.Xaml.Controls.Primitives`).
pub(crate) static MENU_FLYOUT_ITEM_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_MENUFLYOUTITEMTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

fn create_menu_flyout_item_base(type_index: TypeIndex) -> Strong<DependencyObject> {
    let item = create_control_with(type_index, &MENU_FLYOUT_ITEM_BASE_VTABLE);
    item.class_data_mut::<crate::control::ControlData, _>(|data| {
        data.extra = Some(Box::new(MenuFlyoutItemData::default()));
    });
    item
}

/// Allocates an item object of `type_index` with `vtable` and its `MenuFlyoutItemData`.
pub(crate) fn create_item_object(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let item = create_control_with(type_index, vtable);
    item.class_data_mut::<crate::control::ControlData, _>(|data| {
        data.extra = Some(Box::new(MenuFlyoutItemData::default()));
    });
    item
}

fn create_menu_flyout_item(type_index: TypeIndex) -> Strong<DependencyObject> {
    let item = create_item_object(type_index, &MENU_FLYOUT_ITEM_VTABLE);
    register_item_handlers(&item);
    attach_item_template_settings(&item);
    item
}

/// The pointer/keyboard/focus class handlers every `MenuFlyoutItem` (and its toggle/radio
/// subclasses) installs.
pub(crate) fn register_item_handlers(item: &Strong<DependencyObject>) {
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERPRESSED, on_pointer_pressed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, on_pointer_released as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_pointer_capture_lost as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_got_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_lost_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYDOWN, on_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYUP, on_key_up as RoutedEventHandlerFn),
    ] {
        add_handler_record(item, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
}

/// Creates the item's `TemplateSettings` up front (WinUI creates it lazily in
/// `UpdateTemplateSettings`; creating it now keeps the template's binding non-null).
pub(crate) fn attach_item_template_settings(item: &Strong<DependencyObject>) {
    let settings = DependencyObject::new(&MENU_FLYOUT_ITEM_TEMPLATE_SETTINGS_VTABLE);
    let _ = settings.set_value_internal(
        PropertyIndex(PROP_MENUFLYOUTITEMTEMPLATESETTINGS_KEYBOARDACCELERATORTEXTMINWIDTH),
        Value::F64(0.0),
    );
    let _ = item.set_value_internal(
        PropertyIndex(PROP_MENUFLYOUTITEM_TEMPLATESETTINGS),
        Value::Object(settings),
    );
}

pub(crate) fn item_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    if let Some(child) = template_child(object) {
        f(&child);
    }
}

// ---------------------------------------------------------------------------------------------
// Item data access

pub(crate) fn with_item_data<R>(
    item: &DependencyObject,
    f: impl FnOnce(&MenuFlyoutItemData) -> R,
) -> Option<R> {
    item.class_data::<crate::control::ControlData, _>(|data| {
        data.extra
            .as_ref()
            .and_then(|extra| extra.downcast_ref::<MenuFlyoutItemData>())
            .map(f)
    })
    .flatten()
}

pub(crate) fn with_item_data_mut<R>(
    item: &DependencyObject,
    f: impl FnOnce(&mut MenuFlyoutItemData) -> R,
) -> Option<R> {
    item.class_data_mut::<crate::control::ControlData, _>(|data| {
        data.extra
            .as_mut()
            .and_then(|extra| extra.downcast_mut::<MenuFlyoutItemData>())
            .map(f)
    })
    .flatten()
}

/// A subclass state `T` stored on the item; no callout may run inside `f`.
pub(crate) fn with_item_sub_data<T: 'static, R>(
    item: &DependencyObject,
    f: impl FnOnce(&mut T) -> R,
) -> Option<R> {
    with_item_data_mut(item, |data| {
        data.sub.as_mut().and_then(|sub| sub.downcast_mut::<T>()).map(f)
    })
    .flatten()
}

pub(crate) fn init_item_sub_data<T: 'static>(item: &DependencyObject, value: T) {
    with_item_data_mut(item, |data| data.sub = Some(Box::new(value)));
}

pub(crate) fn parent_presenter(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_item_data(item, |data| data.parent_presenter.as_ref().and_then(Weak::upgrade)).flatten()
}

/// `MenuFlyoutItemBase::SetParentMenuFlyoutPresenter` (MenuFlyoutItemBase_Partial.cpp:27-31).
pub(crate) fn set_parent_presenter(
    item: &DependencyObject,
    presenter: Option<&Strong<DependencyObject>>,
) {
    with_item_data_mut(item, |data| {
        data.parent_presenter = presenter.map(|presenter| presenter.downgrade());
    });
}

/// `MenuFlyoutItemBase::GetShouldBeNarrow` (MenuFlyoutItemBase_Partial.cpp:39-59): true for a
/// mouse, pen or keyboard open. The input device used to open is not tracked in this port yet,
/// so it stays false (`DefaultPadding`).
pub(crate) fn should_be_narrow(_item: &DependencyObject) -> bool {
    false
}

/// The item's effective enabled state: `Control.IsEnabled`, unless `UpdateCanExecute`
/// suppressed it.
pub(crate) fn item_is_enabled(item: &DependencyObject) -> bool {
    !matches!(item.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false))
        && !with_item_data(item, |data| data.suppress_is_enabled).unwrap_or(false)
}

/// `MenuFlyoutItem::HasToggle` (MenuFlyoutItem_Partial.h:99): the class's override, else false.
pub(crate) fn item_has_toggle(item: &DependencyObject) -> bool {
    item.class()
        .overrides_chain::<MenuFlyoutItemOverrides>()
        .find_map(|table| table.has_toggle)
        .is_some_and(|hook| hook(item))
}

fn item_has_toggle_default(_item: &DependencyObject) -> bool {
    false
}

/// `UpdateVisualState` through the class's `ChangeVisualState` override.
pub(crate) fn update_visual_state(item: &Strong<DependencyObject>, use_transitions: bool) {
    let change = item
        .class()
        .overrides_chain::<MenuFlyoutItemOverrides>()
        .find_map(|table| table.change_visual_state)
        .unwrap_or(item_change_visual_state);
    change(item, use_transitions);
}

// ---------------------------------------------------------------------------------------------
// Property changed / drain / template

pub(crate) fn item_base_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
}

pub(crate) fn item_property_changed(object: &DependencyObject, change: &PropertyChange) {
    item_base_property_changed(object, change);
    let Some(item) = Weak::from_ref(object).upgrade() else { return };
    match change.property.0 {
        PROP_UIELEMENT_VISIBILITY => {
            if !matches!(change.new_value, Value::Enum(0)) {
                clear_state_flags(&item);
            }
        }
        PROP_MENUFLYOUTITEM_COMMAND => {
            on_command_changed(&item, &change.new_value);
            update_can_execute(&item);
        }
        PROP_MENUFLYOUTITEM_COMMANDPARAMETER => update_can_execute(&item),
        PROP_MENUFLYOUTITEM_KEYBOARDACCELERATORTEXTOVERRIDE => {
            let setting = with_item_data(&item, |data| {
                data.is_setting_keyboard_accelerator_text_override
            })
            .unwrap_or(false);
            if !setting {
                with_item_data_mut(&item, |data| {
                    data.owns_keyboard_accelerator_text_override = false;
                });
            }
        }
        PROP_CONTROL_ISENABLED => {
            if !item_is_enabled(&item) {
                clear_state_flags(&item);
            } else {
                update_visual_state(&item, true);
            }
        }
        _ => {}
    }
}

fn item_base_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    detach_can_execute_changed(object);
    with_item_data_mut(object, |data| {
        data.keyboard_accelerator_text_block = None;
    });
    control_drain_class_data(object, out);
}

fn clear_state_flags(item: &Strong<DependencyObject>) {
    with_item_data_mut(item, |data| {
        data.is_pressed = false;
        data.is_pointer_left_button_down = false;
        data.is_pointer_over = false;
        data.is_space_or_enter_key_down = false;
        data.is_navigation_accept_key_down = false;
    });
    update_visual_state(item, true);
}

/// `MenuFlyoutItem::OnApplyTemplate` (MenuFlyoutItem_Partial.cpp:61-82).
fn item_on_apply_template(item: &Strong<DependencyObject>) {
    let block = Control::get_template_child(item, "KeyboardAcceleratorTextBlock");
    with_item_data_mut(item, |data| data.keyboard_accelerator_text_block = block);
    update_can_execute(item);
    initialize_keyboard_accelerator_text(item);
    update_visual_state(item, false);
}

/// `MenuFlyoutItem::InitializeKeyboardAcceleratorText` (MenuFlyoutItem_Partial.cpp:938-958):
/// builds the accelerator text from the item's `KeyboardAccelerators` when the app has not set
/// `KeyboardAcceleratorTextOverride`. The `KeyboardAccelerator::GetStringRepresentation` table is
/// not ported yet, so this keeps the app's value (documented in the 08-11 deviations).
fn initialize_keyboard_accelerator_text(item: &Strong<DependencyObject>) {
    // The KeyboardAccelerator::GetStringRepresentation table is not ported yet; the app's
    // KeyboardAcceleratorTextOverride stays as set (tracking/deviations/08-11-menu-flyout.md).
    let _ = with_item_data(item, |data| data.owns_keyboard_accelerator_text_override);
}

/// `MenuFlyoutItem::UpdateTemplateSettings` (MenuFlyoutItem_Partial.cpp:960-981).
pub(crate) fn update_item_template_settings(item: &DependencyObject, max_width: f64) {
    let changed = with_item_data_mut(item, |data| {
        if data.max_keyboard_accelerator_text_width == max_width {
            false
        } else {
            data.max_keyboard_accelerator_text_width = max_width;
            true
        }
    })
    .unwrap_or(false);
    if !changed {
        return;
    }
    if let Value::Object(settings) =
        item.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_TEMPLATESETTINGS))
    {
        let _ = settings.set_value_internal(
            PropertyIndex(PROP_MENUFLYOUTITEMTEMPLATESETTINGS_KEYBOARDACCELERATORTEXTMINWIDTH),
            Value::F64(max_width),
        );
    }
}

/// `MenuFlyoutItem::GetKeyboardAcceleratorTextDesiredSize` (MenuFlyoutItem_Partial.cpp:922-936):
/// measures the `KeyboardAcceleratorTextBlock` unconstrained and returns its width less the
/// horizontal margin.
pub(crate) fn keyboard_accelerator_text_desired_width(item: &Strong<DependencyObject>) -> f64 {
    let block = with_item_data(item, |data| data.keyboard_accelerator_text_block.clone()).flatten();
    let Some(block) = block else { return 0.0 };
    UIElement::measure(
        &block,
        uno_types::SizeF {
            width: f32::INFINITY,
            height: f32::INFINITY,
        },
    );
    let desired = UIElement::desired_size(&block);
    let margin = match block.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_MARGIN))
    {
        Value::Struct(uno_props::StructValue::Thickness(thickness)) => {
            thickness.left + thickness.right
        }
        _ => 0.0,
    };
    f64::from(desired.width) - margin
}

// ---------------------------------------------------------------------------------------------
// Command

thread_local! {
    /// `CanExecuteChanged` subscription key -> menu item (the handler context is the key).
    static COMMAND_SUBSCRIBERS: RefCell<HashMap<usize, Weak<DependencyObject>>> = RefCell::new(HashMap::new());
    static NEXT_SUBSCRIBER_KEY: Cell<usize> = const { Cell::new(1) };
}

fn command_of(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match item.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_COMMAND)) {
        Value::Object(command) => Some(command),
        _ => None,
    }
}

fn detach_can_execute_changed(item: &DependencyObject) {
    let Some(Some((command, token, key))) =
        with_item_data_mut(item, |data| data.can_execute_changed.take())
    else {
        return;
    };
    let _ = COMMAND_SUBSCRIBERS.try_with(|subscribers| {
        subscribers.borrow_mut().remove(&key);
    });
    if let Some(command) = command.upgrade() {
        events::remove_handler_record(&command, token);
    }
}

/// `OnCommandChanged` (MenuFlyoutItem_Partial.cpp:508-590): move the `CanExecuteChanged` handler
/// from the old command to the new one, then update the enabled state.
fn on_command_changed(item: &Strong<DependencyObject>, new_value: &Value) {
    detach_can_execute_changed(item);
    if let Value::Object(command) = new_value
        && ICommand::is_command(command)
    {
        let key = NEXT_SUBSCRIBER_KEY.with(|next| next.replace(next.get() + 1));
        COMMAND_SUBSCRIBERS.with(|subscribers| {
            subscribers.borrow_mut().insert(key, item.downgrade());
        });
        let token = add_handler_record(
            command,
            EventIndex(EVENT_ICOMMAND_CANEXECUTECHANGED),
            on_can_execute_changed,
            key as *mut c_void,
            None,
            false,
        );
        with_item_data_mut(item, |data| {
            data.can_execute_changed = Some((command.downgrade(), token, key));
        });
    }
}

extern "C" fn on_can_execute_changed(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let key = ctx as usize;
    let item = COMMAND_SUBSCRIBERS
        .try_with(|subscribers| subscribers.borrow().get(&key).and_then(Weak::upgrade))
        .ok()
        .flatten();
    if let Some(item) = item {
        update_can_execute(&item);
    }
}

/// `MenuFlyoutItem::UpdateCanExecute` (MenuFlyoutItem_Partial.cpp:593-612): a present command
/// whose `CanExecute` is false suppresses the item's enabled state. The `CanExecute` call runs
/// with no borrow held.
fn update_can_execute(item: &Strong<DependencyObject>) {
    let parameter = item.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_COMMANDPARAMETER));
    let can_execute = command_of(item)
        .and_then(|command| ICommand::can_execute(&command, &parameter))
        .unwrap_or(true);
    let changed = with_item_data_mut(item, |data| {
        let old = data.suppress_is_enabled;
        data.suppress_is_enabled = !can_execute;
        old != !can_execute
    })
    .unwrap_or(false);
    if changed {
        if !can_execute {
            clear_state_flags(item);
        } else {
            update_visual_state(item, true);
        }
    }
}

/// `MenuFlyoutItem::ExecuteCommand` (MenuFlyoutItem_Partial.cpp:282-303).
fn execute_command(item: &DependencyObject) {
    let Some(command) = command_of(item) else { return };
    let parameter = item.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_COMMANDPARAMETER));
    if ICommand::can_execute(&command, &parameter) == Some(true) {
        ICommand::execute(&command, &parameter);
    }
}

// ---------------------------------------------------------------------------------------------
// Invoke

/// `MenuFlyoutItem::Invoke` (MenuFlyoutItem_Partial.cpp:171-218): the class's override, else
/// the base implementation.
pub(crate) fn invoke(item: &Strong<DependencyObject>) {
    let hook = item
        .class()
        .overrides_chain::<MenuFlyoutItemOverrides>()
        .find_map(|table| table.invoke)
        .unwrap_or(item_invoke);
    hook(item);
}

/// The base `MenuFlyoutItem::Invoke`.
pub(crate) fn item_invoke(item: &Strong<DependencyObject>) {
    let mut args = RoutedEventArgs::new();
    args.set_original_source(Some(item.clone()));
    events::raise_direct_event(item, EventIndex(EVENT_MENUFLYOUTITEM_CLICK), &mut args);
    crate::button::raise_invoke_pattern_on_invoked(item);
    execute_command(item);
    // Close the owning menu through its presenter (no borrow is held here, T-08-14).
    if let Some(presenter) = parent_presenter(item) {
        MenuFlyoutPresenter::close_sub_menu(&presenter);
        if let Some(flyout) = MenuFlyoutPresenter::parent_flyout(&presenter) {
            crate::flyout_base::hide(&flyout);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Input handlers

fn left_button_pressed(args: &RoutedEventArgs) -> bool {
    args.payload::<PointerRoutedEventArgs>()
        .is_some_and(|pointer| pointer.current_point().properties.is_left_button_pressed)
}

extern "C" fn on_pointer_entered(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    with_item_data_mut(&item, |data| data.is_pointer_over = true);
    update_visual_state(&item, true);
}

extern "C" fn on_pointer_exited(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    with_item_data_mut(&item, |data| {
        data.is_pressed = false;
        data.is_pointer_left_button_down = false;
        data.is_pointer_over = false;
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
    if !item_is_enabled(&item) || !left_button_pressed(args) {
        return;
    }
    with_item_data_mut(&item, |data| {
        data.is_pointer_left_button_down = true;
        data.is_pressed = true;
    });
    args.set_handled(true);
    update_visual_state(&item, true);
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
    let (was_pressed, key_down) = with_item_data(&item, |data| {
        (data.is_pressed, data.is_space_or_enter_key_down || data.is_navigation_accept_key_down)
    })
    .unwrap_or((false, false));
    let perform = was_pressed && !key_down;
    with_item_data_mut(&item, |data| {
        data.is_pointer_left_button_down = false;
        data.should_perform_actions = perform;
    });
    if !perform {
        return;
    }
    with_item_data_mut(&item, |data| data.is_pressed = false);
    update_visual_state(&item, true);
    args.set_handled(true);
    perform_pointer_up_action(&item);
}

extern "C" fn on_pointer_capture_lost(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    with_item_data_mut(&item, |data| {
        data.is_pressed = false;
        data.is_pointer_left_button_down = false;
        data.is_pointer_over = false;
    });
    update_visual_state(&item, true);
}

/// `MenuFlyoutItem::PerformPointerUpAction` (MenuFlyoutItem_Partial.cpp:160-169).
fn perform_pointer_up_action(item: &Strong<DependencyObject>) {
    let should = with_item_data(item, |data| data.should_perform_actions).unwrap_or(false);
    if should {
        let _ = UIElement::focus(item, FocusState::Pointer);
        invoke(item);
    }
    with_item_data_mut(item, |data| data.should_perform_actions = false);
}

extern "C" fn on_got_focus(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    update_visual_state(&item, true);
}

extern "C" fn on_lost_focus(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    let pointer_down = with_item_data(&item, |data| data.is_pointer_left_button_down).unwrap_or(false);
    if !pointer_down {
        with_item_data_mut(&item, |data| {
            data.is_space_or_enter_key_down = false;
            data.is_navigation_accept_key_down = false;
            data.is_pressed = false;
        });
    }
    update_visual_state(&item, true);
}

/// `MenuFlyoutItem::OnKeyDown` -> `KeyPress::MenuFlyout::KeyDown` (MenuFlyoutKeyPressProcess.h:
/// 63-143).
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
    let (space_enter, nav_accept) = with_item_data(&item, |data| {
        (data.is_space_or_enter_key_down, data.is_navigation_accept_key_down)
    })
    .unwrap_or((false, false));
    if space_enter || nav_accept {
        let mut changed = false;
        with_item_data_mut(&item, |data| {
            if data.is_space_or_enter_key_down && key != VK_SPACE && key != VK_ENTER {
                data.is_space_or_enter_key_down = false;
                changed = true;
            }
            if data.is_navigation_accept_key_down && key != VK_GAMEPAD_A {
                data.is_navigation_accept_key_down = false;
                changed = true;
            }
            if changed {
                data.is_pressed = false;
            }
        });
        if changed {
            update_visual_state(&item, true);
        }
    }
    if matches!(key, VK_UP | VK_GAMEPAD_DPAD_UP | VK_GAMEPAD_LEFT_THUMBSTICK_UP) {
        if let Some(presenter) = parent_presenter(&item) {
            MenuFlyoutPresenter::handle_up_or_down_key(&presenter, false);
            args.set_handled(true);
        }
    } else if matches!(key, VK_DOWN | VK_GAMEPAD_DPAD_DOWN | VK_GAMEPAD_LEFT_THUMBSTICK_DOWN) {
        if let Some(presenter) = parent_presenter(&item) {
            MenuFlyoutPresenter::handle_up_or_down_key(&presenter, true);
            args.set_handled(true);
        }
    } else if matches!(key, VK_SPACE | VK_ENTER | VK_GAMEPAD_A) {
        with_item_data_mut(&item, |data| {
            data.is_pressed = true;
            if key == VK_GAMEPAD_A {
                data.is_navigation_accept_key_down = true;
            } else {
                data.is_space_or_enter_key_down = true;
            }
        });
        update_visual_state(&item, true);
        args.set_handled(true);
    }
}

/// `MenuFlyoutItem::OnKeyUp` -> `KeyPress::MenuFlyout::KeyUp` (MenuFlyoutKeyPressProcess.h:
/// 145-172).
extern "C" fn on_key_up(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if args.handled() {
        return;
    }
    let Some(item) = Weak::from_ref(sender).upgrade() else { return };
    let key = args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::key);
    if let Some(key) = key
        && matches!(key, VK_SPACE | VK_ENTER | VK_GAMEPAD_A)
    {
        with_item_data_mut(&item, |data| {
            if key == VK_GAMEPAD_A {
                data.is_navigation_accept_key_down = false;
            } else {
                data.is_space_or_enter_key_down = false;
            }
        });
        let invoke_now = with_item_data(&item, |data| {
            data.is_pressed && !data.is_pointer_left_button_down
        })
        .unwrap_or(false);
        if invoke_now {
            with_item_data_mut(&item, |data| data.is_pressed = false);
            update_visual_state(&item, true);
            invoke(&item);
        }
    }
    args.set_handled(true);
}

// ---------------------------------------------------------------------------------------------
// Visual states

/// `MenuFlyoutItem::ChangeVisualState` (MenuFlyoutItem_Partial.cpp:666-782).
fn item_change_visual_state(item: &Strong<DependencyObject>, use_transitions: bool) {
    let (has_toggle, has_icon, has_accel) = parent_presenter(item)
        .map(|presenter| {
            (
                MenuFlyoutPresenter::contains_toggle_items(&presenter),
                MenuFlyoutPresenter::contains_icon_items(&presenter),
                MenuFlyoutPresenter::contains_items_with_keyboard_accelerator_text(&presenter),
            )
        })
        .unwrap_or((false, false, false));
    let enabled = item_is_enabled(item);
    let (pressed, pointer_over) = with_item_data(item, |data| (data.is_pressed, data.is_pointer_over))
        .unwrap_or((false, false));

    // CommonStates
    let common = if !enabled {
        "Disabled"
    } else if pressed {
        "Pressed"
    } else if pointer_over {
        "PointerOver"
    } else {
        "Normal"
    };
    VisualStateManager::go_to_state(item, common, use_transitions);

    // FocusStates (the Fluent template has no FocusStates group; skip when absent).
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

    // KeyboardAcceleratorTextVisibility: keyboard presence is assumed true.
    let accel = if has_accel { "KeyboardAcceleratorTextVisible" } else { "KeyboardAcceleratorTextCollapsed" };
    VisualStateManager::go_to_state(item, accel, use_transitions);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.MenuFlyoutItemBase`.
pub struct MenuFlyoutItemBase;

impl MenuFlyoutItemBase {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &MENU_FLYOUT_ITEM_BASE_VTABLE
    }

    /// Creates a bare base item.
    pub fn create() -> Strong<DependencyObject> {
        create_menu_flyout_item_base(TypeIndex(TYPE_MENUFLYOUTITEMBASE))
    }

    /// Whether `object` is a `MenuFlyoutItemBase` (or derived).
    pub fn is_menu_flyout_item_base(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_MENUFLYOUTITEMBASE), object.type_index())
    }

    /// `HasToggle`: whether the item reserves the check column.
    pub fn has_toggle(item: &DependencyObject) -> bool {
        item_has_toggle(item)
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.MenuFlyoutItem`.
pub struct MenuFlyoutItem;

impl MenuFlyoutItem {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &MENU_FLYOUT_ITEM_VTABLE
    }

    /// Creates an empty menu item.
    pub fn create() -> Strong<DependencyObject> {
        create_menu_flyout_item(TypeIndex(TYPE_MENUFLYOUTITEM))
    }

    /// Whether `object` is a `MenuFlyoutItem` (or derived).
    pub fn is_menu_flyout_item(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_MENUFLYOUTITEM), object.type_index())
    }

    /// `MenuFlyoutItem.Text` (empty when unset).
    pub fn text(item: &DependencyObject) -> String {
        match item.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_TEXT)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `MenuFlyoutItem.Text`.
    pub fn set_text(item: &DependencyObject, text: &str) -> Result<(), PropertyError> {
        item.set_value(PropertyIndex(PROP_MENUFLYOUTITEM_TEXT), Value::Str(text.into()))
    }

    /// `MenuFlyoutItem.Icon` (an `IconElement`, or null).
    pub fn icon(item: &DependencyObject) -> Value {
        item.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_ICON))
    }

    /// Sets `MenuFlyoutItem.Icon`.
    pub fn set_icon(item: &DependencyObject, icon: Value) -> Result<(), PropertyError> {
        item.set_value(PropertyIndex(PROP_MENUFLYOUTITEM_ICON), icon)
    }

    /// `MenuFlyoutItem.Command`.
    pub fn command(item: &DependencyObject) -> Value {
        item.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_COMMAND))
    }

    /// Sets `MenuFlyoutItem.Command`.
    pub fn set_command(item: &DependencyObject, command: Value) -> Result<(), PropertyError> {
        item.set_value(PropertyIndex(PROP_MENUFLYOUTITEM_COMMAND), command)
    }

    /// `MenuFlyoutItem.CommandParameter`.
    pub fn command_parameter(item: &DependencyObject) -> Value {
        item.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_COMMANDPARAMETER))
    }

    /// Sets `MenuFlyoutItem.CommandParameter`.
    pub fn set_command_parameter(
        item: &DependencyObject,
        parameter: Value,
    ) -> Result<(), PropertyError> {
        item.set_value(PropertyIndex(PROP_MENUFLYOUTITEM_COMMANDPARAMETER), parameter)
    }

    /// `MenuFlyoutItem.KeyboardAcceleratorTextOverride` (empty when unset).
    pub fn keyboard_accelerator_text_override(item: &DependencyObject) -> String {
        match item.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_KEYBOARDACCELERATORTEXTOVERRIDE)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `MenuFlyoutItem.KeyboardAcceleratorTextOverride`.
    pub fn set_keyboard_accelerator_text_override(
        item: &DependencyObject,
        text: &str,
    ) -> Result<(), PropertyError> {
        item.set_value(
            PropertyIndex(PROP_MENUFLYOUTITEM_KEYBOARDACCELERATORTEXTOVERRIDE),
            Value::Str(text.into()),
        )
    }

    /// `MenuFlyoutItem.TemplateSettings`.
    pub fn template_settings(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match item.get_value(PropertyIndex(PROP_MENUFLYOUTITEM_TEMPLATESETTINGS)) {
            Value::Object(settings) => Some(settings),
            _ => None,
        }
    }

    /// `MenuFlyoutItem.Invoke`: raises `Click`, `InvokePatternOnInvoked`, runs `Command` and
    /// closes the owning menu.
    pub fn invoke(item: &Strong<DependencyObject>) {
        invoke(item);
    }

    /// `MenuFlyoutItem.Click += handler`.
    pub fn add_click_handler(
        item: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut c_void,
        release: Option<uno_props::events::ReleaseFn>,
    ) -> HandlerToken {
        events::add_handler_record(
            item,
            EventIndex(EVENT_MENUFLYOUTITEM_CLICK),
            handler,
            ctx,
            release,
            false,
        )
    }

    /// Removes a handler added by [`Self::add_click_handler`].
    pub fn remove_handler(item: &DependencyObject, token: HandlerToken) -> bool {
        events::remove_handler_record(item, token).is_some()
    }

    /// `MenuFlyoutItem::HasToggle`.
    pub fn has_toggle(item: &DependencyObject) -> bool {
        item_has_toggle(item)
    }

    /// The item's parent `MenuFlyoutPresenter`, while it is in one.
    pub fn parent_presenter(item: &DependencyObject) -> Option<Strong<DependencyObject>> {
        parent_presenter(item)
    }

    /// The item's effective enabled state (`IsEnabled` and `Command.CanExecute`).
    pub fn is_enabled(item: &DependencyObject) -> bool {
        item_is_enabled(item)
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.MenuFlyoutItemTemplateSettings`.
pub struct MenuFlyoutItemTemplateSettings;

impl MenuFlyoutItemTemplateSettings {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &MENU_FLYOUT_ITEM_TEMPLATE_SETTINGS_VTABLE
    }

    /// `KeyboardAcceleratorTextMinWidth`.
    pub fn keyboard_accelerator_text_min_width(settings: &DependencyObject) -> f64 {
        match settings.get_value(PropertyIndex(
            PROP_MENUFLYOUTITEMTEMPLATESETTINGS_KEYBOARDACCELERATORTEXTMINWIDTH,
        )) {
            Value::F64(value) => value,
            _ => 0.0,
        }
    }
}
