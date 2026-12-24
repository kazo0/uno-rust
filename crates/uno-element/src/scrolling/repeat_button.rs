//! `Microsoft.UI.Xaml.Controls.Primitives.RepeatButton`: a button that raises `Click`
//! repeatedly while pressed (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RepeatButton_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/RepeatButton/RepeatButton.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.RepeatButton
//!
//! Ported (RepeatButton_Partial.cpp): `Initialize` (`ClickMode = Press` as a local value,
//! :24-33), `ChangeVisualState` with the CommonStates and the focus states including
//! `PointerFocused` (:36-89), `OnClick` (the `InvokePatternOnInvoked` automation event before
//! `Click`, :92-113), the `Delay`/`Interval` checks (:149-182, here in `validate_set` so a bad
//! value is rejected before it is stored), `OnIsEnabledChanged` (:185-198), `OnKeyDown`/
//! `OnKeyUp` (:201-249), `OnLostFocus` (:252-271), `put_IgnoreTouchInput`/`ShouldIgnoreInput`
//! (:274-306), the pointer overrides (:309-469, each calling the `ButtonBase` class handler from
//! `button.rs` first), and `StartTimer`/`StopTimer`/`UpdateRepeatState`/`TickCallback`
//! (:493-578). The repeat timer is a `DispatcherQueueTimer` driven by the host pump clock: its
//! first tick comes `Delay` ms after the press and the following ones every `Interval` ms
//! (`TickCallback` re-arms it with `Interval`). Defaults are WinUI's metadata: `Delay` 500,
//! `Interval` 33.
//!
//! `ButtonBase` here is the 06-09 minimal one: it has no keyboard activation and no
//! `OnGotFocus`/`OnLostFocus`, so the Space key sets the repeat flag (`OnKeyDown`) but nothing
//! presses the button until the Phase 8 ButtonBase keyboard path lands; focus changes update the
//! visual state directly (`ButtonBase::OnGotFocus`, ButtonBase_Partial.cpp:386-395).
//!
//! Automation: `OnCreateAutomationPeer` (:472-491) returns a `RepeatButtonAutomationPeer`
//! (`repeat_button_automation_peer.rs`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_dispatch::DispatcherQueueTimer;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_KEYUP, EVENT_UIELEMENT_LOSTFOCUS,
    EVENT_UIELEMENT_POINTERCAPTURELOST, EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTEREXITED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED, PROP_BUTTONBASE_CLICKMODE,
    PROP_CONTROL_ISENABLED, PROP_REPEATBUTTON_DELAY, PROP_REPEATBUTTON_INTERVAL, TYPE_REPEATBUTTON,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Value};

use crate::automation::automation_event_sink::EVENT_INVOKE_PATTERN_ON_INVOKED;
use crate::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use crate::button::{
    BUTTON_BASE_VTABLE, ButtonBase, ButtonBaseOverrides, CLICK_MODE_PRESS, button_base_drain_class_data,
    button_base_property_changed,
    init_button_data, is_enabled, is_hover, on_pointer_capture_lost, on_pointer_entered, on_pointer_exited,
    on_pointer_pressed, on_pointer_released, update_visual_state, with_sub_data,
};
use crate::content_control::{content_control_for_each_child, content_control_validate_set};
use crate::control::create_control_with;
use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::keyboard::KeyRoutedEventArgs;
use crate::pointer::{PointerDeviceType, PointerRoutedEventArgs};
use crate::routed_event::{EventIndex, RoutedEventHandlerFn};
use crate::ui_element::UIElement;
use crate::visual_state_manager::VisualStateManager;

static REPEAT_BUTTON_OVERRIDES: ButtonBaseOverrides = ButtonBaseOverrides {
    on_click: Some(repeat_button_on_click),
    change_visual_state: Some(change_visual_state),
    ..ButtonBaseOverrides::NONE
};

pub(crate) static REPEAT_BUTTON_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_REPEATBUTTON),
    base: Some(&BUTTON_BASE_VTABLE),
    create: Some(create_repeat_button),
    validate_set: Some(repeat_button_validate_set),
    on_property_changed: Some(repeat_button_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(repeat_button_drain_class_data),
    overrides: Some(&REPEAT_BUTTON_OVERRIDES),
    on_create_automation_peer: Some(super::repeat_button_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// `Windows.System.VirtualKey.Space`.
const VIRTUAL_KEY_SPACE: u32 = 32;

/// 100-ns `TimeSpan` ticks per millisecond.
const TICKS_PER_MS: i64 = 10_000;

/// Per-button state (`RepeatButton` members, RepeatButton_Partial.h), the `ButtonBase` state's
/// subclass slot.
#[derive(Default)]
struct RepeatButtonData {
    /// `m_keyboardCausingRepeat`.
    keyboard_causing_repeat: bool,
    /// `m_pointerCausingRepeat`.
    pointer_causing_repeat: bool,
    /// `m_ignoreTouchInput`.
    ignore_touch_input: bool,
    /// `m_tpTimer`, created on first use; ticks find the button through `TIMER_OWNERS`.
    timer: Option<DispatcherQueueTimer>,
    timer_key: usize,
}

thread_local! {
    /// Timer key -> button: the tick context is a plain integer, never a pointer.
    static TIMER_OWNERS: RefCell<HashMap<usize, Weak<DependencyObject>>> = RefCell::new(HashMap::new());
    static NEXT_TIMER_KEY: std::cell::Cell<usize> = const { std::cell::Cell::new(1) };
}

fn with_data<R>(button: &DependencyObject, f: impl FnOnce(&mut RepeatButtonData) -> R) -> Option<R> {
    with_sub_data::<RepeatButtonData, R>(button, f)
}

fn create_repeat_button(type_index: TypeIndex) -> Strong<DependencyObject> {
    let button = create_control_with(type_index, &REPEAT_BUTTON_VTABLE);
    init_button_data(&button, true, Some(Box::new(RepeatButtonData::default())));
    for (event, handler) in [
        (EVENT_UIELEMENT_POINTERENTERED, on_entered as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTEREXITED, on_exited as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERPRESSED, on_pressed as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERRELEASED, on_released as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_POINTERCAPTURELOST, on_pointer_capture_lost as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_GOTFOCUS, on_got_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_LOSTFOCUS, on_lost_focus as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYDOWN, on_key_down as RoutedEventHandlerFn),
        (EVENT_UIELEMENT_KEYUP, on_key_up as RoutedEventHandlerFn),
    ] {
        add_handler_record(&button, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    // `Initialize`: `put_ClickMode(ClickMode_Press)`.
    let _ = button.set_value(PropertyIndex(PROP_BUTTONBASE_CLICKMODE), Value::Enum(CLICK_MODE_PRESS));
    button
}

fn repeat_button_drain_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    button_base_drain_class_data(object, out);
    if let Some((Some(timer), key)) = with_data(object, |data| (data.timer.take(), data.timer_key)) {
        let _ = timer.stop();
        // At thread exit the table may already be destroyed: nothing is left to remove then.
        let _ = TIMER_OWNERS.try_with(|owners| owners.borrow_mut().remove(&key));
    }
}

fn int(button: &DependencyObject, property: u32) -> i32 {
    match button.get_value(PropertyIndex(property)) {
        Value::I32(value) => value,
        _ => 0,
    }
}

/// `OnDelayPropertyChanged`/`OnIntervalPropertyChanged` (RepeatButton_Partial.cpp:149-182):
/// `Delay` must not be negative and `Interval` must be positive.
fn repeat_button_validate_set(object: &DependencyObject, property: PropertyIndex, value: &Value) -> Result<(), PropertyError> {
    match (property.0, value) {
        (PROP_REPEATBUTTON_DELAY, Value::I32(delay)) if *delay < 0 => Err(PropertyError::InvalidValue),
        (PROP_REPEATBUTTON_INTERVAL, Value::I32(interval)) if *interval <= 0 => Err(PropertyError::InvalidValue),
        _ => content_control_validate_set(object, property, value),
    }
}

/// `OnIsEnabledChanged` (RepeatButton_Partial.cpp:185-198) after the ButtonBase handling.
fn repeat_button_property_changed(object: &DependencyObject, change: &PropertyChange) {
    button_base_property_changed(object, change);
    if change.property.0 == PROP_CONTROL_ISENABLED {
        with_data(object, |data| {
            data.keyboard_causing_repeat = false;
            data.pointer_causing_repeat = false;
        });
        update_repeat_state(object);
    }
}

/// `ChangeVisualState` (RepeatButton_Partial.cpp:36-89).
fn change_visual_state(button: &Strong<DependencyObject>, use_transitions: bool) {
    let enabled = is_enabled(button);
    let common = if !enabled {
        "Disabled"
    } else if ButtonBase::is_pressed(button) {
        "Pressed"
    } else if ButtonBase::is_pointer_over(button) {
        "PointerOver"
    } else {
        "Normal"
    };
    VisualStateManager::go_to_state(button, common, use_transitions);
    let focus = match UIElement::focus_state(button) {
        FocusState::Unfocused => "Unfocused",
        _ if !enabled => "Unfocused",
        FocusState::Pointer => "PointerFocused",
        _ => "Focused",
    };
    VisualStateManager::go_to_state(button, focus, use_transitions);
}

/// `OnClick` (RepeatButton_Partial.cpp:92-113): `InvokePatternOnInvoked` to listening
/// automation clients, then `ButtonBase::OnClick`.
fn repeat_button_on_click(button: &Strong<DependencyObject>) {
    if AutomationPeer::listener_exists(EVENT_INVOKE_PATTERN_ON_INVOKED)
        && let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(button)
    {
        AutomationPeer::raise_automation_event(&peer, EVENT_INVOKE_PATTERN_ON_INVOKED);
    }
    ButtonBase::on_click_base(button);
}

/// `ShouldIgnoreInput` (RepeatButton_Partial.cpp:281-306).
fn should_ignore_input(button: &DependencyObject, args: &RoutedEventArgs) -> bool {
    with_data(button, |data| data.ignore_touch_input).unwrap_or(false)
        && args
            .payload::<PointerRoutedEventArgs>()
            .is_some_and(|pointer| pointer.current_point().device_type == PointerDeviceType::Touch)
}

fn upgrade(object: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Weak::from_ref(object).upgrade()
}

fn set_pointer_causing_repeat(button: &DependencyObject, value: bool) {
    with_data(button, |data| data.pointer_causing_repeat = value);
}

extern "C" fn on_entered(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(button) = upgrade(sender) else { return };
    if should_ignore_input(&button, args) {
        return;
    }
    on_pointer_entered(ctx, sender, args);
    if is_hover(&button) {
        set_pointer_causing_repeat(&button, true);
    }
    update_repeat_state(&button);
    update_visual_state(&button, true);
}

extern "C" fn on_exited(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(button) = upgrade(sender) else { return };
    if should_ignore_input(&button, args) {
        return;
    }
    on_pointer_exited(ctx, sender, args);
    if is_hover(&button) {
        set_pointer_causing_repeat(&button, false);
        update_repeat_state(&button);
    }
    update_visual_state(&button, true);
}

extern "C" fn on_pressed(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(button) = upgrade(sender) else { return };
    if should_ignore_input(&button, args) {
        return;
    }
    on_pointer_pressed(ctx, sender, args);
    let left = args
        .payload::<PointerRoutedEventArgs>()
        .is_some_and(|pointer| pointer.current_point().properties.is_left_button_pressed);
    if left && !is_hover(&button) {
        set_pointer_causing_repeat(&button, true);
        update_repeat_state(&button);
    }
}

extern "C" fn on_released(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if args.handled() {
        return;
    }
    let Some(button) = upgrade(sender) else { return };
    if should_ignore_input(&button, args) {
        return;
    }
    on_pointer_released(ctx, sender, args);
    if !is_hover(&button) {
        set_pointer_causing_repeat(&button, false);
        update_repeat_state(&button);
    }
    update_visual_state(&button, true);
}

extern "C" fn on_got_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(button) = upgrade(sender) {
        update_visual_state(&button, true);
    }
}

extern "C" fn on_lost_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let Some(button) = upgrade(sender) else { return };
    if !is_hover(&button) {
        with_data(&button, |data| {
            data.keyboard_causing_repeat = false;
            data.pointer_causing_repeat = false;
        });
        update_repeat_state(&button);
    }
    update_visual_state(&button, true);
}

fn space_key(args: &RoutedEventArgs) -> bool {
    args.payload::<KeyRoutedEventArgs>().is_some_and(|key| key.key() == VIRTUAL_KEY_SPACE)
}

/// `OnKeyDown` (RepeatButton_Partial.cpp:200-222): Space starts the keyboard repeat, then
/// `RepeatButtonGenerated::OnKeyDown`, i.e. `ButtonBase::OnKeyDown` (Space/Enter press and the
/// `ClickMode.Press` click).
extern "C" fn on_key_down(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let Some(button) = upgrade(sender) else { return };
    if space_key(args) && !is_hover(&button) {
        with_data(&button, |data| data.keyboard_causing_repeat = true);
        update_repeat_state(&button);
    }
    crate::button::on_key_down(ctx, sender, args);
}

/// `OnKeyUp` (RepeatButton_Partial.cpp:225-250): `ButtonBase::OnKeyUp` first, then Space stops
/// the keyboard repeat.
extern "C" fn on_key_up(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    crate::button::on_key_up(ctx, sender, args);
    let Some(button) = upgrade(sender) else { return };
    if space_key(args) && !is_hover(&button) {
        with_data(&button, |data| data.keyboard_causing_repeat = false);
        update_repeat_state(&button);
    }
    update_visual_state(&button, true);
}

/// `UpdateRepeatState` (RepeatButton_Partial.cpp:530-548).
fn update_repeat_state(button: &DependencyObject) {
    let pointer_over = ButtonBase::is_pointer_over(button);
    let repeat = with_data(button, |data| {
        (data.pointer_causing_repeat && pointer_over) || data.keyboard_causing_repeat
    })
    .unwrap_or(false);
    if repeat {
        start_timer(button);
    } else {
        stop_timer(button);
    }
}

/// `StartTimer` (RepeatButton_Partial.cpp:493-515): first tick after `Delay`.
fn start_timer(button: &DependencyObject) {
    let delay = i64::from(int(button, PROP_REPEATBUTTON_DELAY));
    let weak = Weak::from_ref(button);
    with_data(button, |data| {
        if data.timer.is_none() {
            let key = NEXT_TIMER_KEY.with(|next| next.replace(next.get() + 1));
            TIMER_OWNERS.with(|owners| owners.borrow_mut().insert(key, weak));
            let timer = DispatcherQueueTimer::new();
            timer.add_tick(on_tick, key as *mut c_void);
            data.timer_key = key;
            data.timer = Some(timer);
        }
        if let Some(timer) = data.timer.as_ref().filter(|timer| !timer.is_running()) {
            // Errors mean no dispatcher on this thread: nothing can tick, as in WinUI without one.
            let _ = timer.set_interval(delay * TICKS_PER_MS);
            let _ = timer.start();
        }
    });
}

/// `StopTimer` (RepeatButton_Partial.cpp:517-528).
fn stop_timer(button: &DependencyObject) {
    with_data(button, |data| {
        if let Some(timer) = data.timer.as_ref().filter(|timer| timer.is_running()) {
            let _ = timer.stop();
        }
    });
}

/// `TickCallback` (RepeatButton_Partial.cpp:550-578): re-arm with `Interval`, then click while
/// the button is still pressed under the pointer (or by the keyboard), else stop.
extern "C" fn on_tick(ctx: *mut c_void) {
    let key = ctx as usize;
    let Some(button) = TIMER_OWNERS.with(|owners| owners.borrow().get(&key).and_then(Weak::upgrade)) else {
        return;
    };
    let interval = i64::from(int(&button, PROP_REPEATBUTTON_INTERVAL)) * TICKS_PER_MS;
    with_data(&button, |data| {
        if let Some(timer) = data.timer.as_ref().filter(|timer| timer.interval() != interval) {
            let _ = timer.set_interval(interval);
        }
    });
    let pressed = ButtonBase::is_pressed(&button);
    let keyboard = with_data(&button, |data| data.keyboard_causing_repeat).unwrap_or(false);
    if pressed && (ButtonBase::is_pointer_over(&button) || keyboard) {
        ButtonBase::on_click(&button);
    } else {
        stop_timer(&button);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.RepeatButton`.
pub struct RepeatButton;

impl RepeatButton {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &REPEAT_BUTTON_VTABLE
    }

    /// Creates a RepeatButton (`new RepeatButton()`).
    pub fn create() -> Strong<DependencyObject> {
        create_repeat_button(TypeIndex(TYPE_REPEATBUTTON))
    }

    /// `Delay` in milliseconds.
    pub fn delay(button: &DependencyObject) -> i32 {
        int(button, PROP_REPEATBUTTON_DELAY)
    }

    /// `Interval` in milliseconds.
    pub fn interval(button: &DependencyObject) -> i32 {
        int(button, PROP_REPEATBUTTON_INTERVAL)
    }

    /// `put_IgnoreTouchInput` (RepeatButton_Partial.cpp:274-279): ScrollBar's switch.
    pub fn set_ignore_touch_input(button: &DependencyObject, value: bool) {
        with_data(button, |data| data.ignore_touch_input = value);
    }
}
