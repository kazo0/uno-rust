//! Keyboard routing (TREE-06): `KeyRoutedEventArgs`, `CharacterReceivedRoutedEventArgs` and the
//! ordered key-down / key-up processing steps.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/KeyboardInputProcessor.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/InputManager.Keyboard.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/KeyRoutedEventArgs.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Input/CharacterReceivedRoutedEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Input.KeyRoutedEventArgs, Microsoft.UI.Xaml.Input.CharacterReceivedRoutedEventArgs
//!
//! **Target.** `GetKeyRoutedSource` (KeyboardInputProcessor.cpp:752-773): the focused element of
//! the root, or the public root visual when nothing is focused. The target is resolved from the
//! focus manager with a liveness check (T-05-30): a focused element that has left the tree never
//! receives a key event, and the route falls back to the root.
//!
//! **Order.** `ProcessXCPKeydown` (KeyboardInputProcessor.cpp:407-641) raises `PreviewKeyDown`
//! tunnelling from the root down to the target (:507-515), re-resolves the target when a preview
//! handler moved focus (:518-527), then raises `KeyDown` bubbling from the target up to the root
//! (:532-540) with the same args object, so a handled preview keeps `Handled` set and ordinary
//! `KeyDown` handlers are skipped (eventmgr.cpp:1309-1395). `ProcessXCPKeyup` (:298-404) does
//! the same for `PreviewKeyUp` / `KeyUp`.
//!
//! **Privacy (T-05-31).** Typed characters and key sequences are never logged or retained: the
//! args carry only the current event's key, status and modifiers, and nothing in this path
//! writes to a log or a persistent buffer.

use uno_base::Strong;
use uno_host::input_event::{
    InputEvent, UNO_INPUT_FLAG_KEY_EXTENDED, UNO_INPUT_FLAG_KEY_MENU, UNO_INPUT_FLAG_KEY_WAS_DOWN,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_CHARACTERRECEIVED, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_KEYUP,
    EVENT_UIELEMENT_PREVIEWKEYDOWN, EVENT_UIELEMENT_PREVIEWKEYUP,
    PROP_UIELEMENT_XYFOCUSKEYBOARDNAVIGATION,
};
use uno_props::DependencyObject;
use uno_props::events::{EventIndex, RoutedEventArgs};

use crate::content_root::ContentRoot;
use crate::event_manager::{raise_routed_event, raise_tunneling_event};
use crate::focus_events::{FocusNavigationDirection, FocusState};
use crate::focus_manager::FocusManager;
use crate::keyboard_accelerator_utility::{
    is_key_valid_for_accelerators, live_accelerator_collections_for_root,
    map_virtual_key_modifiers_to_integers_modifiers, process_global_accelerators,
};
use crate::live_tree::is_live;
use crate::ui_element::is_ui_element;
use crate::xy_focus::{
    XY_FOCUS_KEYBOARD_NAVIGATION_DISABLED, XY_FOCUS_KEYBOARD_NAVIGATION_ENABLED,
};

/// `Windows.System.VirtualKey::Tab`.
const VIRTUAL_KEY_TAB: u32 = 9;
/// `Windows.System.VirtualKey::Escape`.
const VIRTUAL_KEY_ESCAPE: u32 = 27;
/// `Windows.System.VirtualKey::Left`.
const VIRTUAL_KEY_LEFT: u32 = 37;
/// `Windows.System.VirtualKey::Up`.
const VIRTUAL_KEY_UP: u32 = 38;
/// `Windows.System.VirtualKey::Right`.
const VIRTUAL_KEY_RIGHT: u32 = 39;
/// `Windows.System.VirtualKey::Down`.
const VIRTUAL_KEY_DOWN: u32 = 40;

/// `Windows.System.VirtualKeyModifiers::Control` bit.
pub const VIRTUAL_KEY_MODIFIER_CONTROL: u32 = 1;
/// `Windows.System.VirtualKeyModifiers::Menu` bit.
pub const VIRTUAL_KEY_MODIFIER_MENU: u32 = 2;
/// `Windows.System.VirtualKeyModifiers::Shift` bit.
pub const VIRTUAL_KEY_MODIFIER_SHIFT: u32 = 4;
/// `Windows.System.VirtualKeyModifiers::Windows` bit.
pub const VIRTUAL_KEY_MODIFIER_WINDOWS: u32 = 8;

const PREVIEW_KEY_DOWN: EventIndex = EventIndex(EVENT_UIELEMENT_PREVIEWKEYDOWN);
const PREVIEW_KEY_UP: EventIndex = EventIndex(EVENT_UIELEMENT_PREVIEWKEYUP);
const KEY_DOWN: EventIndex = EventIndex(EVENT_UIELEMENT_KEYDOWN);
const KEY_UP: EventIndex = EventIndex(EVENT_UIELEMENT_KEYUP);
const CHARACTER_RECEIVED: EventIndex = EventIndex(EVENT_UIELEMENT_CHARACTERRECEIVED);

/// `Windows.UI.Core.CorePhysicalKeyStatus`: the physical state of the key that raised a key or
/// character event (`PhysicalKeyStatus`, KeyboardInputProcessor.cpp:238-259).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CorePhysicalKeyStatus {
    /// `RepeatCount`: how many times the key was pressed (1 for a first press).
    pub repeat_count: u32,
    /// `ScanCode`: host scan code for the key.
    pub scan_code: u32,
    /// `IsExtendedKey`: the extended-key flag was set (arrow keys, right-hand modifiers, ...).
    pub is_extended_key: bool,
    /// `IsMenuKeyDown`: the menu (Alt) key was down.
    pub is_menu_key_down: bool,
    /// `WasKeyDown`: the key was already down (auto-repeat).
    pub was_key_down: bool,
    /// `IsKeyReleased`: this status belongs to a key-up event.
    pub is_key_released: bool,
}

/// `Microsoft.UI.Xaml.Input.KeyRoutedEventArgs`, carried in the `RoutedEventArgs` payload.
///
/// `Handled` and `OriginalSource` stay on the shared `RoutedEventArgs` (`RoutedEventArgs::handled`,
/// `RoutedEventArgs::original_source`); the payload carries the key, its physical status, the
/// modifier bits and the device id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRoutedEventArgs {
    key: u32,
    original_key: u32,
    key_status: CorePhysicalKeyStatus,
    modifiers: u32,
    device_id: String,
    accelerator_ran: bool,
}

impl KeyRoutedEventArgs {
    /// Builds the args for one key event. `key` and `original_key` are `Windows.System.VirtualKey`
    /// values; `modifiers` are `Windows.System.VirtualKeyModifiers` bits.
    pub fn new(
        key: u32,
        original_key: u32,
        key_status: CorePhysicalKeyStatus,
        modifiers: u32,
        device_id: String,
    ) -> Self {
        KeyRoutedEventArgs {
            key,
            original_key,
            key_status,
            modifiers,
            device_id,
            accelerator_ran: false,
        }
    }

    /// Builds the args from a host key event (`ProcessKeyboardInput`, KeyboardInputProcessor.cpp:105-123).
    /// WinUI passes no device id to key events (`ProcessKeyEvent` passes `nullptr`), so `DeviceId`
    /// is empty.
    pub(crate) fn from_input(event: &InputEvent<'_>, is_key_released: bool) -> Self {
        KeyRoutedEventArgs {
            key: event.key,
            original_key: event.key,
            key_status: key_status_from_input(event, is_key_released),
            modifiers: event.modifiers,
            device_id: String::new(),
            accelerator_ran: false,
        }
    }

    /// `KeyRoutedEventArgs.Key` (remapped `VirtualKey`; identity here — no remap table is ported).
    pub fn key(&self) -> u32 {
        self.key
    }

    /// `KeyRoutedEventArgs.OriginalKey`.
    pub fn original_key(&self) -> u32 {
        self.original_key
    }

    /// `KeyRoutedEventArgs.KeyStatus`.
    pub fn key_status(&self) -> CorePhysicalKeyStatus {
        self.key_status
    }

    /// `KeyRoutedEventArgs.DeviceId`.
    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    /// The `Windows.System.VirtualKeyModifiers` bits carried by the event.
    pub fn modifiers(&self) -> u32 {
        self.modifiers
    }

    /// `KeyRoutedEventArgs.Ctrl`: the Control modifier was down.
    pub fn ctrl(&self) -> bool {
        self.modifiers & VIRTUAL_KEY_MODIFIER_CONTROL != 0
    }

    /// `KeyRoutedEventArgs.Shift`: the Shift modifier was down.
    pub fn shift(&self) -> bool {
        self.modifiers & VIRTUAL_KEY_MODIFIER_SHIFT != 0
    }
}

/// Whether an accelerator ran for this key, on the route up to here or in place of a text control
/// (14-07). It can have left the key unhandled.
pub(crate) fn accelerator_ran(args: &RoutedEventArgs) -> bool {
    args.payload::<KeyRoutedEventArgs>().is_some_and(|key_args| key_args.accelerator_ran)
}

pub(crate) fn set_accelerator_ran(args: &mut RoutedEventArgs) {
    if let Some(key_args) = args.payload_mut::<KeyRoutedEventArgs>() {
        key_args.accelerator_ran = true;
    }
}

/// `Microsoft.UI.Xaml.Input.CharacterReceivedRoutedEventArgs`, carried in the `RoutedEventArgs`
/// payload (`RaiseCharacterReceivedEvent`, KeyboardInputProcessor.cpp:647-735).
///
/// `Handled` and `OriginalSource` stay on the shared `RoutedEventArgs`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharacterReceivedRoutedEventArgs {
    character: u16,
    key_status: CorePhysicalKeyStatus,
}

impl CharacterReceivedRoutedEventArgs {
    /// Builds the args for one UTF-16 code unit and its physical key status.
    pub fn new(character: u16, key_status: CorePhysicalKeyStatus) -> Self {
        CharacterReceivedRoutedEventArgs {
            character,
            key_status,
        }
    }

    /// `CharacterReceivedRoutedEventArgs.Character` (one UTF-16 code unit).
    pub fn character(&self) -> u16 {
        self.character
    }

    /// `CharacterReceivedRoutedEventArgs.KeyStatus`.
    pub fn key_status(&self) -> CorePhysicalKeyStatus {
        self.key_status
    }
}

fn key_status_from_input(event: &InputEvent<'_>, is_key_released: bool) -> CorePhysicalKeyStatus {
    CorePhysicalKeyStatus {
        repeat_count: event.repeat_count,
        scan_code: event.scan_code,
        is_extended_key: event.flags & UNO_INPUT_FLAG_KEY_EXTENDED != 0,
        is_menu_key_down: event.flags & UNO_INPUT_FLAG_KEY_MENU != 0,
        was_key_down: event.flags & UNO_INPUT_FLAG_KEY_WAS_DOWN != 0,
        is_key_released,
    }
}

/// `FocusSelection::GetNavigationDirectionForKeyboardArrow` (FocusSelection.cpp:40-50): the XY
/// direction of an arrow key, or `None` for every other key.
fn arrow_direction(key: u32) -> Option<FocusNavigationDirection> {
    match key {
        VIRTUAL_KEY_LEFT => Some(FocusNavigationDirection::Left),
        VIRTUAL_KEY_UP => Some(FocusNavigationDirection::Up),
        VIRTUAL_KEY_RIGHT => Some(FocusNavigationDirection::Right),
        VIRTUAL_KEY_DOWN => Some(FocusNavigationDirection::Down),
        _ => None,
    }
}

/// Resolves the `XYFocusKeyboardNavigation` scope for a focused element by walking up the tree
/// (`FocusSelection::TryDirectionalFocus`, FocusSelection.h:61-90; `UnoFocusInputHandler`
/// `TryHandleDirectionalFocus`): the first `Enabled` element is the search root, a `Disabled`
/// element stops the walk (no directional focus), and `Auto` keeps walking. `None` means
/// directional focus is not enabled anywhere on the chain.
fn directional_focus_scope(focused: &uno_base::Strong<DependencyObject>) -> Option<uno_base::Strong<DependencyObject>> {
    let mut current = Some(focused.clone());
    while let Some(element) = current {
        if is_ui_element(&element) {
            match element.get_value(PropertyIndex(PROP_UIELEMENT_XYFOCUSKEYBOARDNAVIGATION)) {
                uno_props::Value::Enum(XY_FOCUS_KEYBOARD_NAVIGATION_ENABLED) => {
                    return Some(element);
                }
                uno_props::Value::Enum(XY_FOCUS_KEYBOARD_NAVIGATION_DISABLED) => return None,
                _ => {}
            }
        }
        current = element.parent();
    }
    None
}

/// `GetKeyRoutedSource` (KeyboardInputProcessor.cpp:752-773): the focused element of the root
/// when it is still live in the tree, else the root visual. Returns `None` when the root has no
/// visual at all.
fn keyboard_target(root: &ContentRoot) -> Option<Strong<DependencyObject>> {
    if let Some(focused) = FocusManager::get_focused_element(&root.xaml_root())
        && crate::live_tree::is_live_object(&focused)
    {
        return Some(focused);
    }
    root.root_visual()
}

/// `ProcessXCPKeydown` (KeyboardInputProcessor.cpp:407-641).
///
/// Ordered steps: resolve target, raise `PreviewKeyDown` tunnelling, raise `KeyDown` bubbling,
/// then the default-processing steps in WinUI's order. Only routing is implemented in plan
/// 05-13; each later step is listed at the point it will run.
pub(crate) fn process_key_down(root: &ContentRoot, event: &InputEvent<'_>) -> bool {
    // KeyboardInputProcessor.cpp:146: access keys see key down before XAML routes it; when the
    // access-key layer consumes the key, routing is skipped.
    if crate::access_keys::try_process_input_for_access_key(
        root,
        &crate::access_keys::message_from_key_event(event, false),
    ) {
        return true;
    }
    let Some(source) = keyboard_target(root) else {
        return false;
    };
    let mut routed_args = RoutedEventArgs::new();
    routed_args.set_payload(KeyRoutedEventArgs::from_input(event, false));

    // KeyboardInputProcessor.cpp:507-515: PreviewKeyDown is raised tunnelling (root -> target).
    raise_tunneling_event(&source, PREVIEW_KEY_DOWN, &mut routed_args);

    // KeyboardInputProcessor.cpp:518-527: if a preview handler moved focus, the KeyDown route
    // starts from the newly focused element; otherwise it starts from the same target.
    let Some(target) = keyboard_target(root) else {
        crate::context_menu_processor::process_key_down(&source, event.key, event.modifiers);
        return routed_args.handled();
    };

    // KeyboardInputProcessor.cpp:532-540: KeyDown is raised bubbling (target -> root) with the
    // same args, so a handled preview leaves Handled set and ordinary KeyDown handlers skip.
    //
    // Class handler (CUIElement::OnKeyDown, uielement.cpp:11947; Control::OnKeyDown,
    // Control_Partial.cpp:493): each element on the route runs ProcessKeyboardAccelerators —
    // local accelerators, owned accelerators, then the ProcessKeyboardAccelerators event —
    // before its instance handlers, only while the key is unhandled. The live accelerator
    // collections are snapshotted once before the bubble (T-05-41).
    let accelerator_key_valid =
        is_key_valid_for_accelerators(event.key, map_virtual_key_modifiers_to_integers_modifiers(event.modifiers));
    let live_accelerators = if accelerator_key_valid {
        live_accelerator_collections_for_root(root)
    } else {
        Vec::new()
    };
    let mut handled_should_not_impede_text_input = false;
    if accelerator_key_valid {
        let mut class_handler = |element: &Strong<DependencyObject>, args: &mut RoutedEventArgs| {
            // `CPopup::OnKeyDown` -> `ClosePopupOnKeyEventIfNecessary` (Popup.cpp:3435-3445,
            // 3558-3578; Uno `Popup.OnKeyDown`, Popup.cs:96-110): Escape raised on the popup
            // closes it and is handled, regardless of light dismiss.
            if event.key == VIRTUAL_KEY_ESCAPE
                && crate::popup::is_popup(element)
                && crate::popup::handle_escape_key_down(element)
            {
                args.set_handled(true);
                return;
            }
            let (ran, handled, should_not_impede) =
                crate::keyboard_accelerator_utility::process_keyboard_accelerators(
                    event.key,
                    event.modifiers,
                    &live_accelerators,
                    element,
                    None,
                    false,
                );
            if ran {
                set_accelerator_ran(args);
            }
            if handled {
                args.set_handled(true);
            }
            if should_not_impede {
                handled_should_not_impede_text_input = true;
            }
        };
        crate::event_manager::raise_routed_event_with_class_handler(
            &target,
            KEY_DOWN,
            &mut routed_args,
            &mut class_handler,
        );
    } else {
        raise_routed_event(&target, KEY_DOWN, &mut routed_args);
    }

    // Default processing, in KeyboardInputProcessor.cpp order:
    // - 05-19: Escape closes the topmost light-dismiss-enabled popup. WinUI handles it in
    //   `CPopupRoot::OnKeyDown` (Popup.cpp:5155-5169) as a class handler on the KeyDown route
    //   (and `CPopup::ClosePopupOnKeyEventIfNecessary`, Popup.cpp:3558-3578, when the popup
    //   itself is focused); the popup root is not on this port's parent chain, so it runs here
    //   after the KeyDown bubble. The key is handled when a popup closed.
    if !routed_args.handled()
        && event.key == VIRTUAL_KEY_ESCAPE
        && crate::popup_root::handle_escape_key(root.state())
    {
        routed_args.set_handled(true);
    }

    // - 05-15: Tab navigation (KeyboardInputProcessor.cpp:558-579,
    //   ContentRootEventListener::TabProcessingEventListener -> FocusManager::ProcessTabStop).
    // - 05-17: arrow and gamepad directional focus (KeyboardInputProcessor.cpp:596-630).
    //
    // Tab is processed only when the key down is unhandled and neither Ctrl nor Alt is held
    // (KeyboardInputProcessor.cpp:558-565); the key is reported handled when focus moved.
    if !routed_args.handled()
        && event.key == VIRTUAL_KEY_TAB
        && event.modifiers & (VIRTUAL_KEY_MODIFIER_CONTROL | VIRTUAL_KEY_MODIFIER_MENU) == 0
    {
        let shift = event.modifiers & VIRTUAL_KEY_MODIFIER_SHIFT != 0;
        let direction = if shift {
            FocusNavigationDirection::Previous
        } else {
            FocusNavigationDirection::Next
        };
        if crate::focus_manager::try_move_focus_in_root(root, direction, FocusState::Keyboard) {
            routed_args.set_handled(true);
        }
    }

    // 05-17: arrow keys drive XY focus when an ancestor (or the focused element) has
    // `XYFocusKeyboardNavigation` enabled (`FocusSelection.h:61-90`, `eventmgr.cpp:1389-1396`).
    // The key is reported handled when focus moved; a `Disabled` scope or no enabled ancestor
    // leaves the key alone.
    if !routed_args.handled()
        && let Some(direction) = arrow_direction(event.key)
        && let Some(focused) = FocusManager::get_focused_element(&root.xaml_root())
        && is_live(&focused)
        && let Some(scope) = directional_focus_scope(&focused)
        && crate::focus_manager::try_directional_focus_in_root(root, direction, &scope)
    {
        routed_args.set_handled(true);
    }

    // KeyboardInputProcessor.cpp:171-179: the context request comes after the key was processed,
    // handled or not, on the element that had the focus before PreviewKeyDown.
    crate::context_menu_processor::process_key_down(&source, event.key, event.modifiers);

    // KeyboardInputProcessor.cpp:181-185: once ProcessXCPKeydown returns unhandled, a key valid
    // for accelerators runs the global accelerator search over the root's live tree — the
    // accelerators with no `ScopeOwner` (`ProcessGlobalAccelerators`).
    if !routed_args.handled()
        && !handled_should_not_impede_text_input
        && accelerator_key_valid
        && process_global_accelerators(root, event.key, event.modifiers)
    {
        routed_args.set_handled(true);
    }

    routed_args.handled()
}

/// `ProcessXCPKeyup` (KeyboardInputProcessor.cpp:298-404): resolve target, raise `PreviewKeyUp`
/// tunnelling, raise `KeyUp` bubbling.
pub(crate) fn process_key_up(root: &ContentRoot, event: &InputEvent<'_>) -> bool {
    // KeyboardInputProcessor.cpp:146: access keys see key up before XAML routes it.
    if crate::access_keys::try_process_input_for_access_key(
        root,
        &crate::access_keys::message_from_key_event(event, true),
    ) {
        return true;
    }
    let Some(target) = keyboard_target(root) else {
        return false;
    };
    let mut routed_args = RoutedEventArgs::new();
    routed_args.set_payload(KeyRoutedEventArgs::from_input(event, true));

    // KeyboardInputProcessor.cpp:317-329: PreviewKeyUp is raised tunnelling (root -> target).
    raise_tunneling_event(&target, PREVIEW_KEY_UP, &mut routed_args);

    // KeyboardInputProcessor.cpp:334-341: re-resolve the source if focus moved in preview.
    let Some(target) = keyboard_target(root) else {
        return routed_args.handled();
    };

    // KeyboardInputProcessor.cpp:370-377: KeyUp is raised bubbling (target -> root).
    raise_routed_event(&target, KEY_UP, &mut routed_args);

    routed_args.handled()
}

/// `RaiseCharacterReceivedEvent` (KeyboardInputProcessor.cpp:647-735) for a `Character` host
/// event: one `CharacterReceived` bubbling raise per UTF-16 code unit of `text`, in order,
/// from the same target (`GetKeyRoutedSource`). Empty text raises nothing.
pub(crate) fn process_character(root: &ContentRoot, event: &InputEvent<'_>) -> bool {
    if event.text.is_empty() {
        return false;
    }
    let Some(target) = keyboard_target(root) else {
        return false;
    };
    let key_status = key_status_from_input(event, false);
    let mut handled = false;
    for unit in event.text.encode_utf16() {
        // KeyboardInputProcessor.cpp:674-681: a character goes to the access-key layer first;
        // when it is consumed, or while display mode is active, CharacterReceived is skipped.
        let message = crate::access_keys::message_from_character(event, unit);
        if crate::access_keys::try_process_input_for_access_key(root, &message)
            || crate::access_keys::is_display_mode_active(root)
        {
            handled = true;
            continue;
        }
        let mut routed_args = RoutedEventArgs::new();
        routed_args.set_payload(CharacterReceivedRoutedEventArgs::new(unit, key_status));
        // KeyboardInputProcessor.cpp:725-733: CharacterReceived is raised bubbling from the
        // focused element (or the root visual when nothing is focused).
        handled |= raise_routed_event(&target, CHARACTER_RECEIVED, &mut routed_args);
    }
    handled
}
