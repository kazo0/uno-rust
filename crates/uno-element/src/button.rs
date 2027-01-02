//! `Microsoft.UI.Xaml.Controls.Primitives.ButtonBase` and `Microsoft.UI.Xaml.Controls.Button`:
//! the minimal Button the Fluent template runs on (RES-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ButtonBase_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Button_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/ButtonBase/ButtonBase.mux.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Button/Button.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.ButtonBase, Microsoft.UI.Xaml.Controls.Button
//!
//! Pointer handling follows `ButtonBase::OnPointerEntered/Exited/Pressed/Released/CaptureLost`:
//! a left press on an enabled button (not `ClickMode.Hover`) takes focus, captures the pointer and
//! sets `IsPressed`; while it is held, `IsPressed` is "the pointer is over the button"
//! (`OnPointerMoved`, :613-645), so a release outside does not click. RepeatButton has its own
//! handler list and stays out, as in WinUI. The release clears `IsPressed`, raises `Click` under
//! `ClickMode.Release` when the button was pressed, and releases the capture. `ClickMode.Press`
//! clicks on the press and `ClickMode.Hover` on pointer enter. `IsPressed`, `IsPointerOver`,
//! `IsEnabled` and `Visibility` changes, and `OnApplyTemplate`, run `Button::ChangeVisualState`:
//! `Disabled`, else `Pressed`, else `PointerOver`, else `Normal`. Disabling or hiding the button
//! clears both flags (`ClearStateFlags`). The WinUI class handlers are registered as the button's
//! first instance handlers when it is created, so they run before handlers the app adds.
//!
//! Plan 08-02 adds the per-button state (`ButtonBaseData`, the ButtonBase_Partial.h members),
//! keyboard activation (`OnKeyDown`/`OnKeyUp` through `KeyPress::ButtonBase`, ButtonBaseKeyProcess.h:
//! Space, Enter when the class accepts it, and GamepadA press the button; `ClickMode.Release`
//! clicks on the key up), `OnGotFocus`/`OnLostFocus` (ButtonBase_Partial.cpp:386-445), the
//! pointer-up bookkeeping (`m_bIsPointerLeftButtonDown`, `m_shouldPerformActions`,
//! `PerformPointerUpAction`, :724-803) and the focus group of `Button::ChangeVisualState`
//! (`Focused`/`PointerFocused`/`Unfocused`, which the Fluent template does not define; focus
//! visuals come from the style's `UseSystemFocusVisuals`/`FocusVisualMargin` setters).
//!
//! `Command`/`CommandParameter` (ButtonBase_Partial.cpp:245-371): `OnCommandChanged` subscribes
//! `CanExecuteChanged` on the new command, `UpdateCanExecute` disables the button while
//! `CanExecute(CommandParameter)` is false (`CControl::SuppressIsEnabled`), and `OnClick` runs
//! `ExecuteCommand` after `Click`. The API model records no interface implementations, so an
//! object is an `ICommand` when its class carries an [`ICommandFns`] table (the
//! `overrides`-slot precedent of `ButtonBaseOverrides`). `XamlUICommand`'s label/accelerator/
//! access-key/description bindings (`CommandingHelpers`) arrive with `XamlUICommand`.
//! `SuppressIsEnabled` feeds the tree-wide `IsEnabled` coercion (`CUIElement::CoerceIsEnabled`,
//! `ui_element::coerce_is_enabled`, plan 08-26): `IsEnabled` reads false while the command
//! cannot execute or a parent control is disabled, and input, visual states and the peers'
//! Invoke read that coerced value.
//!
//! `Button` (Button_Partial.cpp): `OnClick` (:67-91) raises `InvokePatternOnInvoked` for listening
//! clients, then `ButtonBase::OnClick`, then `OpenAssociatedFlyout` (:136-155, `Flyout.ShowAt(this)`);
//! `OnCreateAutomationPeer` (:93-112) returns a `ButtonAutomationPeer`
//! (`buttons/button_automation_peer.rs`). `m_suppressFlyoutOpening` (`SuppressFlyoutOpening`,
//! :167-179) is set by the core when a click dismisses the flyout the button opened; no caller
//! exists in this port, so the flag and its pointer-exit/capture-lost resets are not carried.
//! `OnProcessKeyboardAcceleratorsImplLocal` (:157-165, [`on_process_keyboard_accelerators_impl_local`])
//! forwards `TryInvokeKeyboardAccelerator` to `Button.Flyout`; `UIElement`'s base
//! `OnProcessKeyboardAccelerators` calls it after the `ContextFlyout` (08-37). Accelerators in
//! the flyout's content or menu items also join the live accelerator list through the flyout's
//! dead enter (`keyboard_accelerator_utility`).
//!
//! Not ported yet: the right-tap pending path (`GestureFollowing::RightTapped`,
//! `OnRightTappedUnhandled`). See `tracking/deviations/06-09-minimal-button.md`.
//!
//! Plan 07-16 adds [`ButtonBaseOverrides`] so `RepeatButton` (`scrolling/repeat_button.rs`)
//! replaces the virtual `OnClick` and `ChangeVisualState` and reuses these pointer class handlers
//! from its own; Button's behaviour is unchanged.
//!
//! Automation: WinUI's `ButtonBase` has no `OnCreateAutomationPeer`; `Button`'s vtable fills the
//! slot with `ButtonAutomationPeer`, which derives from `ButtonBaseAutomationPeer`.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_ICOMMAND_CANEXECUTECHANGED, EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_KEYUP,
    EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERCAPTURELOST, EVENT_UIELEMENT_POINTERENTERED,
    EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERMOVED, EVENT_UIELEMENT_POINTERPRESSED,
    EVENT_UIELEMENT_POINTERRELEASED,
    PROP_BUTTON_FLYOUT, PROP_BUTTONBASE_CLICKMODE, PROP_BUTTONBASE_COMMAND, PROP_BUTTONBASE_COMMANDPARAMETER,
    PROP_BUTTONBASE_ISPOINTEROVER, PROP_BUTTONBASE_ISPRESSED, PROP_CONTROL_ISENABLED,
    PROP_UIELEMENT_VISIBILITY, TYPE_BUTTON, TYPE_BUTTONBASE,
};
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::events::raise_direct_event;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, RoutedEventArgs, Value};
use uno_types::Point;

use crate::content_control::{CONTENT_CONTROL_VTABLE, content_control_for_each_child, content_control_validate_set};
use crate::control::{ControlData, control_drain_class_data, create_control_with};
use crate::automation::automation_event_sink::EVENT_INVOKE_PATTERN_ON_INVOKED;
use crate::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::focus_events::FocusState;
use crate::keyboard::KeyRoutedEventArgs;
use crate::pointer::{PointerDeviceType, PointerRoutedEventArgs};
use crate::routed_event::{EventIndex, HandlerToken, RoutedEventHandlerFn};
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

pub(crate) static BUTTON_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BUTTONBASE),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_button_base),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(button_base_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(button_base_drain_class_data),
    on_apply_template: Some(button_base_on_apply_template),
    ..ClassVTable::EMPTY
};

static BUTTON_OVERRIDES: ButtonBaseOverrides = ButtonBaseOverrides { on_click: Some(button_on_click), ..ButtonBaseOverrides::NONE };

pub(crate) static BUTTON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BUTTON),
    base: Some(&BUTTON_BASE_VTABLE),
    create: Some(create_button),
    validate_set: Some(content_control_validate_set),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(button_base_drain_class_data),
    overrides: Some(&BUTTON_OVERRIDES),
    on_create_automation_peer: Some(crate::buttons::button_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// The `ButtonBase` overridables a subclass replaces (`OnClick`, `ChangeVisualState`), on the
/// subclass's `overrides` slot. A `None` slot inherits the base behaviour: `OnClick` raises
/// `Click` ([`ButtonBase::on_click_base`]) and `ChangeVisualState` is Button's CommonStates walk.
pub struct ButtonBaseOverrides {
    /// `OnClick` (ButtonBase_Partial.cpp:876); an override that wants the base behaviour calls
    /// [`ButtonBase::on_click_base`].
    pub on_click: Option<fn(&Strong<DependencyObject>)>,
    /// `ChangeVisualState(useTransitions)`.
    pub change_visual_state: Option<fn(&Strong<DependencyObject>, bool)>,
    /// `ToggleButton.OnToggle` (ToggleButton_Partial.cpp:249): the toggle family's virtual,
    /// on the same table because a class carries one `overrides` table. `None` is
    /// ToggleButton's cycle (`buttons::toggle_button`); `RadioButton` only checks.
    pub on_toggle: Option<fn(&Strong<DependencyObject>)>,
    /// `ToggleButton.OnChecked` (ToggleButton_Partial.cpp:189): `RadioButton` updates its group
    /// first. `None` is ToggleButton's (`buttons::toggle_button`).
    pub on_checked: Option<fn(&Strong<DependencyObject>)>,
}

impl ButtonBaseOverrides {
    /// A table that overrides nothing.
    pub const NONE: ButtonBaseOverrides =
        ButtonBaseOverrides { on_click: None, change_visual_state: None, on_toggle: None, on_checked: None };
}

/// Per-button `ButtonBase` state (the ButtonBase_Partial.h members), in `ControlData::extra`.
pub(crate) struct ButtonBaseData {
    /// `m_bIsSpaceOrEnterKeyDown`.
    is_space_or_enter_key_down: bool,
    /// `m_bIsNavigationAcceptOrGamepadAKeyDown`.
    is_gamepad_a_key_down: bool,
    /// `m_bIsPointerLeftButtonDown`.
    is_pointer_left_button_down: bool,
    /// `m_bIsPointerCaptured`.
    is_pointer_captured: bool,
    /// `m_shouldPerformActions`.
    should_perform_actions: bool,
    /// `m_bKeyboardNavigationAcceptsReturn` (`SetAcceptsReturn`): true for ButtonBase, false for
    /// CheckBox and RadioButton.
    accepts_return: bool,
    /// `m_epCanExecuteChangedHandler`: the command, its handler token and the registry key.
    can_execute_changed: Option<(Weak<DependencyObject>, HandlerToken, usize)>,
    /// A subclass's own state (RepeatButton's timer, ToggleSwitch-free; HyperlinkButton's URI).
    pub(crate) sub: Option<Box<dyn Any>>,
}

/// `Windows.System.VirtualKey` values the button family reads.
pub(crate) const VIRTUAL_KEY_ENTER: u32 = 13;
pub(crate) const VIRTUAL_KEY_SPACE: u32 = 32;
pub(crate) const VIRTUAL_KEY_GAMEPAD_A: u32 = 195;

/// Installs the `ButtonBase` state on a freshly created button (`ButtonBase::Initialize`).
pub(crate) fn init_button_data(button: &DependencyObject, accepts_return: bool, sub: Option<Box<dyn Any>>) {
    button.class_data_mut::<ControlData, _>(|data| {
        data.extra = Some(Box::new(ButtonBaseData {
            is_space_or_enter_key_down: false,
            is_gamepad_a_key_down: false,
            is_pointer_left_button_down: false,
            is_pointer_captured: false,
            should_perform_actions: false,
            accepts_return,
            can_execute_changed: None,
            sub,
        }));
    });
}

fn with_data<R>(button: &DependencyObject, f: impl FnOnce(&mut ButtonBaseData) -> R) -> Option<R> {
    button
        .class_data_mut::<ControlData, _>(|data| {
            data.extra.as_mut().and_then(|extra| extra.downcast_mut::<ButtonBaseData>()).map(f)
        })
        .flatten()
}

/// `SetAcceptsReturn` (ButtonBase_Partial.cpp:905-908): CheckBox and RadioButton ignore Enter.
pub(crate) fn set_accepts_return(button: &DependencyObject, value: bool) {
    with_data(button, |data| data.accepts_return = value);
}

/// The subclass state `T` stored with [`init_button_data`]; no callout may run inside `f`.
pub(crate) fn with_sub_data<T: 'static, R>(button: &DependencyObject, f: impl FnOnce(&mut T) -> R) -> Option<R> {
    with_data(button, |data| data.sub.as_mut().and_then(|sub| sub.downcast_mut::<T>()).map(f)).flatten()
}


/// `ClickMode` values (`Microsoft.UI.Xaml.Controls.ClickMode`; the `ENUM_CLICKMODE_*` table
/// constants are member ids, not values).
pub const CLICK_MODE_RELEASE: i64 = 0;
pub const CLICK_MODE_PRESS: i64 = 1;
pub const CLICK_MODE_HOVER: i64 = 2;

fn create_button_base(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_with_handlers(type_index, &BUTTON_BASE_VTABLE)
}

fn create_button(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_with_handlers(type_index, &BUTTON_VTABLE)
}

/// Allocates the control and registers the `ButtonBase` pointer class handlers.
pub(crate) fn create_with_handlers(type_index: TypeIndex, vtable: &'static ClassVTable) -> Strong<DependencyObject> {
    let button = create_control_with(type_index, vtable);
    init_button_data(&button, true, None);
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERENTERED, on_pointer_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_pointer_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERPRESSED, on_pointer_pressed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERMOVED, on_pointer_moved as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, on_pointer_released as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_pointer_capture_lost as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_got_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_lost_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYDOWN, on_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYUP, on_key_up as RoutedEventHandlerFn),
    ] {
        add_handler_record(&button, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    button
}

fn flag(button: &DependencyObject, property: u32) -> bool {
    matches!(button.get_value(PropertyIndex(property)), Value::Bool(true))
}

fn set_flag(button: &DependencyObject, property: u32, value: bool) {
    // Both flags are plain bool properties of ButtonBase; the set cannot fail validation.
    let _ = button.set_value(PropertyIndex(property), Value::Bool(value));
}

fn click_mode(button: &DependencyObject) -> i64 {
    match button.get_value(PropertyIndex(PROP_BUTTONBASE_CLICKMODE)) {
        Value::Enum(mode) => mode,
        _ => CLICK_MODE_RELEASE,
    }
}

pub(crate) fn is_hover(button: &DependencyObject) -> bool {
    click_mode(button) == CLICK_MODE_HOVER
}

/// The button's coerced `IsEnabled` (`CUIElement::IsEnabled()`): false under a disabled parent
/// or while `UpdateCanExecute` suppresses it (`ui_element::coerce_is_enabled`).
pub(crate) fn is_enabled(button: &DependencyObject) -> bool {
    !matches!(button.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false))
}

pub(crate) fn button_base_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let property = change.property.0;
    // `OnIsEnabledChanged` / `OnVisibilityChanged`: a disabled or hidden button is neither
    // pressed nor under the pointer (`ClearStateFlags`).
    if property == PROP_CONTROL_ISENABLED && !is_enabled(object)
        || property == PROP_UIELEMENT_VISIBILITY && !matches!(change.new_value, Value::Enum(0))
    {
        set_flag(object, PROP_BUTTONBASE_ISPRESSED, false);
        set_flag(object, PROP_BUTTONBASE_ISPOINTEROVER, false);
    }
    if matches!(
        property,
        PROP_BUTTONBASE_ISPRESSED | PROP_BUTTONBASE_ISPOINTEROVER | PROP_CONTROL_ISENABLED | PROP_UIELEMENT_VISIBILITY
    ) && let Some(button) = Weak::from_ref(object).upgrade()
    {
        update_visual_state(&button, true);
    }
    if matches!(property, PROP_BUTTONBASE_COMMAND | PROP_BUTTONBASE_COMMANDPARAMETER)
        && let Some(button) = Weak::from_ref(object).upgrade()
    {
        if property == PROP_BUTTONBASE_COMMAND {
            on_command_changed(&button, &change.new_value);
        }
        update_can_execute(&button);
    }
    // `Button.Flyout` is a logical child (FrameworkPropertyMetadataOptions.LogicalChild): the
    // flyout resolves its `XamlRoot` through the button before it is shown.
    if property == PROP_BUTTON_FLYOUT
        && let Some(button) = Weak::from_ref(object).upgrade()
    {
        if let Value::Object(flyout) = &change.old_value {
            crate::flyout_base::set_attached_owner(flyout, None);
        }
        if let Value::Object(flyout) = &change.new_value {
            crate::flyout_base::set_attached_owner(flyout, Some(&button));
        }
    }
}

/// The `ButtonBase` class-data drain: detaches the `CanExecuteChanged` handler
/// (`~ButtonBase` releasing `m_epCanExecuteChangedHandler`), then the Control drain.
pub(crate) fn button_base_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    detach_can_execute_changed(object);
    control_drain_class_data(object, out);
}

// ---------------------------------------------------------------------------------------------
// Command

/// `Microsoft.UI.Xaml.Input.ICommand` as a function table on the command object's class
/// `overrides` slot. An object whose class chain carries no table is not an `ICommand`.
pub struct ICommandFns {
    /// `CanExecute(parameter)`.
    pub can_execute: fn(&Strong<DependencyObject>, &Value) -> bool,
    /// `Execute(parameter)`.
    pub execute: fn(&Strong<DependencyObject>, &Value),
}

/// Entry points for `Microsoft.UI.Xaml.Input.ICommand` objects.
pub struct ICommand;

impl ICommand {
    fn fns(command: &DependencyObject) -> Option<&'static ICommandFns> {
        command.class().overrides_chain::<ICommandFns>().next()
    }

    /// Whether `command`'s class implements `ICommand`.
    pub fn is_command(command: &DependencyObject) -> bool {
        Self::fns(command).is_some()
    }

    /// `ICommand.CanExecute(parameter)`; `None` when `command` is not an `ICommand`.
    pub fn can_execute(command: &Strong<DependencyObject>, parameter: &Value) -> Option<bool> {
        let can_execute = Self::fns(command)?.can_execute;
        let Some(_nested) = handler_nesting::enter(
            Raised::Text("ICommand.CanExecute keeps calling itself."),
            can_execute as usize,
            0,
            Some(command),
            Listener::App,
        ) else {
            // As with no command. The outer call supplies the final answer.
            return Some(true);
        };
        Some(can_execute(command, parameter))
    }

    /// `ICommand.Execute(parameter)`; false when `command` is not an `ICommand`.
    pub fn execute(command: &Strong<DependencyObject>, parameter: &Value) -> bool {
        let Some(fns) = Self::fns(command) else { return false };
        if let Some(_nested) = handler_nesting::enter(
            Raised::Text("ICommand.Execute keeps calling itself."),
            fns.execute as usize,
            0,
            Some(command),
            Listener::App,
        ) {
            (fns.execute)(command, parameter);
        }
        true
    }

    /// Raises `ICommand.CanExecuteChanged` on `command` (the implementer's notification).
    pub fn raise_can_execute_changed(command: &Strong<DependencyObject>) {
        let mut args = RoutedEventArgs::new();
        raise_direct_event(command, EventIndex(EVENT_ICOMMAND_CANEXECUTECHANGED), &mut args);
    }
}

thread_local! {
    /// `CanExecuteChanged` subscription key -> button: the handler context is a plain integer.
    static COMMAND_SUBSCRIBERS: RefCell<HashMap<usize, Weak<DependencyObject>>> = RefCell::new(HashMap::new());
    static NEXT_SUBSCRIBER_KEY: Cell<usize> = const { Cell::new(1) };
}

fn command_of(button: &DependencyObject) -> Option<Strong<DependencyObject>> {
    match button.get_value(PropertyIndex(PROP_BUTTONBASE_COMMAND)) {
        Value::Object(command) => Some(command),
        _ => None,
    }
}

fn detach_can_execute_changed(button: &DependencyObject) {
    if let Some(Some((command, token, key))) = with_data(button, |data| data.can_execute_changed.take()) {
        // A button that goes at the end of its thread: the table can be gone before it.
        let _ = COMMAND_SUBSCRIBERS.try_with(|subscribers| subscribers.borrow_mut().remove(&key));
        if let Some(command) = command.upgrade() {
            remove_handler_record(&command, token);
        }
    }
}

/// `OnCommandChanged` (ButtonBase_Partial.cpp:245-302): move the `CanExecuteChanged` handler from
/// the old command to the new one.
fn on_command_changed(button: &Strong<DependencyObject>, new_value: &Value) {
    detach_can_execute_changed(button);
    let Value::Object(command) = new_value else { return };
    if !ICommand::is_command(command) {
        return;
    }
    let key = NEXT_SUBSCRIBER_KEY.with(|next| next.replace(next.get() + 1));
    COMMAND_SUBSCRIBERS.with(|subscribers| subscribers.borrow_mut().insert(key, button.downgrade()));
    let token = add_handler_record(
        command,
        EventIndex(EVENT_ICOMMAND_CANEXECUTECHANGED),
        on_can_execute_changed,
        key as *mut c_void,
        None,
        false,
    );
    with_data(button, |data| data.can_execute_changed = Some((command.downgrade(), token, key)));
}

extern "C" fn on_can_execute_changed(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let key = ctx as usize;
    let button = COMMAND_SUBSCRIBERS.with(|subscribers| subscribers.borrow().get(&key).and_then(Weak::upgrade));
    if let Some(button) = button {
        update_can_execute(&button);
    }
}

/// `UpdateCanExecute` (ButtonBase_Partial.cpp:311-337): a present command that cannot execute
/// suppresses the button's `IsEnabled` (`CControl::SuppressIsEnabled`); the coerced change runs
/// `OnIsEnabledChanged` (state flags, visual state) through the property callouts. The
/// `CanExecute` call runs with no borrow held.
fn update_can_execute(button: &Strong<DependencyObject>) {
    let parameter = button.get_value(PropertyIndex(PROP_BUTTONBASE_COMMANDPARAMETER));
    let can_execute = command_of(button).and_then(|command| ICommand::can_execute(&command, &parameter)).unwrap_or(true);
    crate::control::suppress_is_enabled(button, !can_execute);
}

/// `ExecuteCommand` (ButtonBase_Partial.cpp:345-371).
fn execute_command(button: &Strong<DependencyObject>) {
    let Some(command) = command_of(button) else { return };
    let parameter = button.get_value(PropertyIndex(PROP_BUTTONBASE_COMMANDPARAMETER));
    if ICommand::can_execute(&command, &parameter) == Some(true) {
        ICommand::execute(&command, &parameter);
    }
}

/// `Button::OnClick` (Button_Partial.cpp:67-91).
pub(crate) fn button_on_click(button: &Strong<DependencyObject>) {
    raise_invoke_pattern_on_invoked(button);
    ButtonBase::on_click_base(button);
    open_associated_flyout(button);
}

/// The `InvokePatternOnInvoked` raise every invoking button's `OnClick` starts with.
pub(crate) fn raise_invoke_pattern_on_invoked(button: &Strong<DependencyObject>) {
    if AutomationPeer::listener_exists(EVENT_INVOKE_PATTERN_ON_INVOKED)
        && let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(button)
    {
        AutomationPeer::raise_automation_event(&peer, EVENT_INVOKE_PATTERN_ON_INVOKED);
    }
}

/// `OpenAssociatedFlyout` (Button_Partial.cpp:136-155): `Flyout.ShowAt(this)`.
fn open_associated_flyout(button: &Strong<DependencyObject>) {
    if let Value::Object(flyout) = button.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) {
        // ShowAt fails only for a target outside a live tree, where WinUI's call fails too.
        let _ = crate::flyout_base::show_at(&flyout, button);
    }
}

/// `ButtonBase::OnApplyTemplate`: sync the visual state with the logical state, no transitions.
pub(crate) fn button_base_on_apply_template(button: &Strong<DependencyObject>) {
    update_visual_state(button, false);
}

/// `UpdateVisualState`: the class's `ChangeVisualState` override, else Button's.
pub(crate) fn update_visual_state(button: &Strong<DependencyObject>, use_transitions: bool) {
    let change = button
        .class()
        .overrides_chain::<ButtonBaseOverrides>()
        .find_map(|table| table.change_visual_state)
        .unwrap_or(button_change_visual_state);
    change(button, use_transitions);
}

/// `Button::ChangeVisualState` (Button_Partial.cpp:12-63): CommonStates, then the focus group.
pub(crate) fn button_change_visual_state(button: &Strong<DependencyObject>, use_transitions: bool) {
    let state = if !is_enabled(button) {
        "Disabled"
    } else if flag(button, PROP_BUTTONBASE_ISPRESSED) {
        "Pressed"
    } else if flag(button, PROP_BUTTONBASE_ISPOINTEROVER) {
        "PointerOver"
    } else {
        "Normal"
    };
    VisualStateManager::go_to_state(button, state, use_transitions);
    go_to_focus_state(button, use_transitions);
}

/// The focus-group tail every button `ChangeVisualState` shares (Button_Partial.cpp:45-60):
/// `PointerFocused`/`Focused` while focused and enabled, else `Unfocused`. The pinned Fluent
/// button templates define no focus group (focus visuals come from `UseSystemFocusVisuals`), so
/// the request is skipped when the template has no `Unfocused` state rather than recording a
/// strict-mode `VisualStateMissing` for every button (`tracking/deviations/06-09-minimal-button.md`).
pub(crate) fn go_to_focus_state(button: &Strong<DependencyObject>, use_transitions: bool) {
    if !template_has_state(button, "Unfocused") {
        return;
    }
    let state = match UIElement::focus_state(button) {
        FocusState::Unfocused => "Unfocused",
        _ if !is_enabled(button) => "Unfocused",
        FocusState::Pointer => "PointerFocused",
        _ => "Focused",
    };
    VisualStateManager::go_to_state(button, state, use_transitions);
}

/// Whether the applied template's root declares a visual state named `name`.
pub(crate) fn template_has_state(control: &DependencyObject, name: &str) -> bool {
    crate::control::Control::template_root(control).is_some_and(|root| {
        VisualStateManager::visual_state_groups(&root).iter().any(|group| {
            crate::visual_state_group::VisualStateGroup::states(group)
                .iter()
                .any(|state| crate::visual_state::VisualState::name(state).as_deref() == Some(name))
        })
    })
}

fn sender_button(sender: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Weak::from_ref(sender).upgrade()
}

pub(crate) extern "C" fn on_pointer_entered(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(button) = sender_button(sender) else { return };
    set_flag(&button, PROP_BUTTONBASE_ISPOINTEROVER, true);
    if is_hover(&button) && is_enabled(&button) {
        set_flag(&button, PROP_BUTTONBASE_ISPRESSED, true);
        ButtonBase::on_click(&button);
    }
}

pub(crate) extern "C" fn on_pointer_exited(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(button) = sender_button(sender) else { return };
    set_flag(&button, PROP_BUTTONBASE_ISPOINTEROVER, false);
    if is_hover(&button) && is_enabled(&button) {
        set_flag(&button, PROP_BUTTONBASE_ISPRESSED, false);
    }
}

pub(crate) extern "C" fn on_pointer_pressed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(button) = sender_button(sender) else { return };
    let Some(pointer_args) = args.payload::<PointerRoutedEventArgs>() else { return };
    if !pointer_args.current_point().properties.is_left_button_pressed {
        return;
    }
    let pointer = pointer_args.pointer();
    with_data(&button, |data| data.is_pointer_left_button_down = true);
    if !is_enabled(&button) || is_hover(&button) {
        return;
    }
    args.set_handled(true);
    UIElement::focus(&button, FocusState::Pointer);
    // `CapturePointerInternal`.
    let captured = UIElement::capture_pointer(&button, &pointer);
    with_data(&button, |data| data.is_pointer_captured = captured);
    if captured {
        set_flag(&button, PROP_BUTTONBASE_ISPRESSED, true);
    }
    if click_mode(&button) == CLICK_MODE_PRESS {
        ButtonBase::on_click(&button);
    }
}

/// `OnPointerMoved` (ButtonBase_Partial.cpp:613-645): `IsPressed` follows the captured pointer.
/// The event stays unhandled. RepeatButton must not register this: it would end the repeating.
extern "C" fn on_pointer_moved(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(button) = sender_button(sender) else { return };
    let held = with_data(&button, |data| data.is_pointer_left_button_down && data.is_pointer_captured).unwrap_or(false);
    if !held || !is_enabled(&button) || is_hover(&button) || key_down_flags(&button) {
        return;
    }
    let Some(pointer_args) = args.payload::<PointerRoutedEventArgs>() else { return };
    let point = pointer_args.get_current_point(Some(&button)).position;
    set_flag(&button, PROP_BUTTONBASE_ISPRESSED, is_valid_pointer_position(&button, point));
}

/// `IsValidPointerPosition` (ButtonBase_Partial.cpp:584-610): the tolerance is for the rounding
/// of positions finer than a pixel.
fn is_valid_pointer_position(button: &DependencyObject, point: Point) -> bool {
    const TOLERANCE: f64 = 0.05;
    let size = UIElement::render_size(button);
    (-TOLERANCE..=f64::from(size.width) + TOLERANCE).contains(&point.x)
        && (-TOLERANCE..=f64::from(size.height) + TOLERANCE).contains(&point.y)
}

fn key_down_flags(button: &DependencyObject) -> bool {
    with_data(button, |data| data.is_space_or_enter_key_down || data.is_gamepad_a_key_down).unwrap_or(false)
}

pub(crate) extern "C" fn on_pointer_released(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(button) = sender_button(sender) else { return };
    with_data(&button, |data| data.is_pointer_left_button_down = false);
    if !is_enabled(&button) || is_hover(&button) {
        return;
    }
    let Some(pointer) = args.payload::<PointerRoutedEventArgs>().map(PointerRoutedEventArgs::pointer) else { return };
    let keys_down = key_down_flags(&button);
    let perform = flag(&button, PROP_BUTTONBASE_ISPRESSED) && !keys_down;
    with_data(&button, |data| data.should_perform_actions = perform);
    if !keys_down {
        set_flag(&button, PROP_BUTTONBASE_ISPRESSED, false);
    }
    args.set_handled(true);
    perform_pointer_up_action(&button);
    if !keys_down {
        release_pointer_capture_internal(&button, Some(&pointer));
    }
}

/// `PerformPointerUpAction` (ButtonBase_Partial.cpp:787-803).
fn perform_pointer_up_action(button: &Strong<DependencyObject>) {
    let perform = with_data(button, |data| std::mem::take(&mut data.should_perform_actions)).unwrap_or(false);
    if perform && click_mode(button) == CLICK_MODE_RELEASE {
        ButtonBase::on_click(button);
    }
}

/// `ReleasePointerCaptureInternal` (ButtonBase_Partial.cpp:398-416): `None` releases every capture.
fn release_pointer_capture_internal(button: &Strong<DependencyObject>, pointer: Option<&crate::pointer::Pointer>) {
    match pointer {
        Some(pointer) => UIElement::release_pointer_capture(button, pointer),
        None => UIElement::release_pointer_captures(button),
    }
    with_data(button, |data| data.is_pointer_captured = false);
}

pub(crate) extern "C" fn on_pointer_capture_lost(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(button) = sender_button(sender) else { return };
    with_data(&button, |data| data.is_pointer_captured = false);
    // Touch clears PointerOver here (the finger is gone); a mouse waits for PointerExited.
    let touch = args
        .payload::<PointerRoutedEventArgs>()
        .is_some_and(|pointer| pointer.pointer().pointer_device_type() == PointerDeviceType::Touch);
    if touch {
        set_flag(&button, PROP_BUTTONBASE_ISPOINTEROVER, false);
    }
    set_flag(&button, PROP_BUTTONBASE_ISPRESSED, false);
}

/// `OnGotFocus` (ButtonBase_Partial.cpp:386-395).
extern "C" fn on_got_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(button) = sender_button(sender) {
        update_visual_state(&button, true);
    }
}

/// `OnLostFocus` (ButtonBase_Partial.cpp:418-445): a button that lost focus is no longer
/// pressed by the keyboard or a captured pointer.
extern "C" fn on_lost_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(button) = sender_button(sender) else { return };
    if UIElement::focus_state(&button) == FocusState::Unfocused && !is_hover(&button) {
        set_flag(&button, PROP_BUTTONBASE_ISPRESSED, false);
        release_pointer_capture_internal(&button, None);
        with_data(&button, |data| {
            data.is_space_or_enter_key_down = false;
            data.is_gamepad_a_key_down = false;
        });
    }
    update_visual_state(&button, true);
}

fn key_of(args: &RoutedEventArgs) -> Option<u32> {
    args.payload::<KeyRoutedEventArgs>().map(KeyRoutedEventArgs::key)
}

/// `KeyPress::ButtonBase::IsPress` (ButtonBaseKeyProcess.h:12-19).
fn is_press(key: u32, accepts_return: bool) -> bool {
    key == VIRTUAL_KEY_SPACE || (key == VIRTUAL_KEY_ENTER && accepts_return) || key == VIRTUAL_KEY_GAMEPAD_A
}

/// `OnKeyDown` -> `KeyPress::ButtonBase::KeyDown` (ButtonBaseKeyProcess.h:21-74): Space, Enter
/// (when the button accepts it) or GamepadA presses the button; `ClickMode.Press` clicks now.
pub(crate) extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(button) = sender_button(sender) else { return };
    let Some(key) = key_of(args) else { return };
    if !is_enabled(&button) || is_hover(&button) {
        return;
    }
    let Some((accepts_return, captured, keys_down)) = with_data(&button, |data| {
        (data.accepts_return, data.is_pointer_captured, data.is_space_or_enter_key_down || data.is_gamepad_a_key_down)
    }) else {
        return;
    };
    if is_press(key, accepts_return) {
        if !captured && !keys_down {
            with_data(&button, |data| {
                if key == VIRTUAL_KEY_GAMEPAD_A {
                    data.is_gamepad_a_key_down = true;
                } else {
                    data.is_space_or_enter_key_down = true;
                }
            });
            set_flag(&button, PROP_BUTTONBASE_ISPRESSED, true);
            if click_mode(&button) == CLICK_MODE_PRESS {
                ButtonBase::on_click(&button);
            }
            args.set_handled(true);
        }
    } else if keys_down {
        // Any other key cancels the keyboard press.
        set_flag(&button, PROP_BUTTONBASE_ISPRESSED, false);
        with_data(&button, |data| {
            data.is_space_or_enter_key_down = false;
            data.is_gamepad_a_key_down = false;
        });
    }
}

/// `OnKeyUp` -> `KeyPress::ButtonBase::KeyUp` (ButtonBaseKeyProcess.h:76-124): releasing the
/// press key clicks under `ClickMode.Release` unless a pointer holds the button.
pub(crate) extern "C" fn on_key_up(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(button) = sender_button(sender) else { return };
    let Some(key) = key_of(args) else { return };
    let Some(accepts_return) = with_data(&button, |data| data.accepts_return) else { return };
    if !is_enabled(&button) || is_hover(&button) || !is_press(key, accepts_return) {
        return;
    }
    let pointer_down = with_data(&button, |data| {
        if key == VIRTUAL_KEY_GAMEPAD_A {
            data.is_gamepad_a_key_down = false;
        } else {
            data.is_space_or_enter_key_down = false;
        }
        data.is_pointer_left_button_down
    })
    .unwrap_or(false);
    if !pointer_down {
        if ButtonBase::is_pressed(&button) && click_mode(&button) == CLICK_MODE_RELEASE {
            ButtonBase::on_click(&button);
        }
        set_flag(&button, PROP_BUTTONBASE_ISPRESSED, false);
    }
    args.set_handled(true);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.ButtonBase`.
pub struct ButtonBase;

impl ButtonBase {
    /// The class vtable, for base chaining.
    pub const fn class_vtable() -> &'static ClassVTable {
        &BUTTON_BASE_VTABLE
    }

    /// `IsPressed`.
    pub fn is_pressed(button: &DependencyObject) -> bool {
        flag(button, PROP_BUTTONBASE_ISPRESSED)
    }

    /// `IsPointerOver`.
    pub fn is_pointer_over(button: &DependencyObject) -> bool {
        flag(button, PROP_BUTTONBASE_ISPOINTEROVER)
    }

    /// `ClickMode` (`CLICK_MODE_*`; default `Release`).
    pub fn click_mode(button: &DependencyObject) -> i64 {
        click_mode(button)
    }

    /// `OnClick`: the class's `OnClick` override ([`ButtonBaseOverrides::on_click`]), else
    /// [`ButtonBase::on_click_base`].
    pub fn on_click(button: &Strong<DependencyObject>) {
        let on_click = button
            .class()
            .overrides_chain::<ButtonBaseOverrides>()
            .find_map(|table| table.on_click)
            .unwrap_or(Self::on_click_base);
        on_click(button);
    }

    /// `ButtonBase::OnClick` (ButtonBase_Partial.cpp:876-898): raises `Click` on the button (a
    /// direct event whose `OriginalSource` is the button), then `ExecuteCommand`. No borrow is
    /// held across the handlers or the command (ADR 0003). The invoke sound
    /// (`ElementSoundPlayerService`) is not ported.
    pub fn on_click_base(button: &Strong<DependencyObject>) {
        let mut args = RoutedEventArgs::new();
        args.set_original_source(Some(button.clone()));
        raise_direct_event(button, EventIndex(EVENT_BUTTONBASE_CLICK), &mut args);
        execute_command(button);
    }

    /// `ProgrammaticClick` (ButtonBase_Partial.cpp:900-903): the virtual `OnClick`.
    pub fn programmatic_click(button: &Strong<DependencyObject>) {
        Self::on_click(button);
    }

    /// `Command`.
    pub fn command(button: &DependencyObject) -> Option<Strong<DependencyObject>> {
        command_of(button)
    }
}

/// `Button::OnProcessKeyboardAcceleratorsImplLocal` (Button_Partial.cpp:157-169): the
/// non-virtual stand-in for a Button override of `OnProcessKeyboardAcceleratorsImpl`, called by
/// `UIElement::OnProcessKeyboardAcceleratorsImpl`: `Flyout.TryInvokeKeyboardAccelerator(args)`.
pub(crate) fn on_process_keyboard_accelerators_impl_local(
    button: &Strong<DependencyObject>,
    args: &mut crate::keyboard_accelerator::ProcessKeyboardAcceleratorEventArgs,
) {
    let Value::Object(flyout) = button.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) else {
        return;
    };
    crate::flyout_base::try_invoke_keyboard_accelerator(&flyout, args);
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Button`.
pub struct Button;

impl Button {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &BUTTON_VTABLE
    }

    /// Creates a Button (`new Button()`).
    pub fn create() -> Strong<DependencyObject> {
        create_button(TypeIndex(TYPE_BUTTON))
    }

    /// Creates an instance of a `Button` subclass described by `vtable` (whose chain reaches
    /// Button's), with the `ButtonBase` class handlers a `Button` registers.
    pub fn create_derived(vtable: &'static ClassVTable) -> Strong<DependencyObject> {
        create_with_handlers(vtable.type_index, vtable)
    }
}
