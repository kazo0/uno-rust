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
//! sets `IsPressed`; the release clears `IsPressed`, raises `Click` under `ClickMode.Release` when
//! the button was pressed, and releases the capture. `ClickMode.Press` clicks on the press and
//! `ClickMode.Hover` on pointer enter. `IsPressed`, `IsPointerOver`, `IsEnabled` and
//! `Visibility` changes, and `OnApplyTemplate`, run `Button::ChangeVisualState`: `Disabled`,
//! else `Pressed`, else `PointerOver`, else `Normal`. Disabling or hiding the button clears both
//! flags (`ClearStateFlags`). The WinUI class handlers are registered as the button's first
//! instance handlers when it is created, so they run before handlers the app adds.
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
//! Not ported yet: `IsPressed` tracking while a captured pointer moves off the button
//! (`OnPointerMoved`), `Command` execution, `Flyout`, and the automation peer. See
//! `tracking/deviations/06-09-minimal-button.md`.
//!
//! Plan 07-16 adds [`ButtonBaseOverrides`] so `RepeatButton` (`scrolling/repeat_button.rs`)
//! replaces the virtual `OnClick` and `ChangeVisualState` and reuses these pointer class handlers
//! from its own; Button's behaviour is unchanged.
//!
//! Automation: WinUI's `ButtonBase` has no `OnCreateAutomationPeer`, so neither vtable here
//! fills `on_create_automation_peer`. `Button::OnCreateAutomationPeer` (Button_Partial.cpp:93)
//! returns a `ButtonAutomationPeer`, which derives from `ButtonBaseAutomationPeer`
//! (`automation/button_base_automation_peer.rs`) and arrives with the Phase 8 Button (08-02);
//! until then `CreatePeerForElement(Button)` returns `None`.

use std::any::Any;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_KEYUP,
    EVENT_UIELEMENT_LOSTFOCUS, EVENT_UIELEMENT_POINTERCAPTURELOST, EVENT_UIELEMENT_POINTERENTERED,
    EVENT_UIELEMENT_POINTEREXITED, EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED,
    PROP_BUTTONBASE_CLICKMODE, PROP_BUTTONBASE_ISPOINTEROVER, PROP_BUTTONBASE_ISPRESSED, PROP_CONTROL_ISENABLED,
    PROP_UIELEMENT_VISIBILITY, TYPE_BUTTON, TYPE_BUTTONBASE,
};
use uno_props::events::raise_direct_event;
use uno_props::{ClassVTable, DependencyObject, PropertyChange, RoutedEventArgs, Value};

use crate::content_control::{CONTENT_CONTROL_VTABLE, content_control_for_each_child, content_control_validate_set};
use crate::control::{ControlData, control_drain_class_data, create_control_with};
use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::keyboard::KeyRoutedEventArgs;
use crate::pointer::{PointerDeviceType, PointerRoutedEventArgs};
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

pub(crate) static BUTTON_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BUTTONBASE),
    base: Some(&CONTENT_CONTROL_VTABLE),
    create: Some(create_button_base),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(button_base_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    on_apply_template: Some(button_base_on_apply_template),
    ..ClassVTable::EMPTY
};

pub(crate) static BUTTON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BUTTON),
    base: Some(&BUTTON_BASE_VTABLE),
    create: Some(create_button),
    validate_set: Some(content_control_validate_set),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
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
}

/// `ButtonBase::OnApplyTemplate`: sync the visual state with the logical state, no transitions.
fn button_base_on_apply_template(button: &Strong<DependencyObject>) {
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
fn button_change_visual_state(button: &Strong<DependencyObject>, use_transitions: bool) {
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
/// `PointerFocused`/`Focused` while focused and enabled, else `Unfocused`.
pub(crate) fn go_to_focus_state(button: &Strong<DependencyObject>, use_transitions: bool) {
    let state = match UIElement::focus_state(button) {
        FocusState::Unfocused => "Unfocused",
        _ if !is_enabled(button) => "Unfocused",
        FocusState::Pointer => "PointerFocused",
        _ => "Focused",
    };
    VisualStateManager::go_to_state(button, state, use_transitions);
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
extern "C" fn on_key_down(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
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
extern "C" fn on_key_up(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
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
    /// direct event whose `OriginalSource` is the button). `Command` execution and the invoke
    /// sound are not ported (see the module header).
    pub fn on_click_base(button: &Strong<DependencyObject>) {
        let mut args = RoutedEventArgs::new();
        args.set_original_source(Some(button.clone()));
        raise_direct_event(button, EventIndex(EVENT_BUTTONBASE_CLICK), &mut args);
    }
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
}
