//! The access-key display-mode state machine (`AKModeContainer`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/ModeContainer/ModeContainer.cpp
//!   winui@14364e6c src/dxaml/xcp/components/AccessKeys/inc/ModeContainer.h
//!   winui@14364e6c src/dxaml/xcp/pal/inc/paltypes.h (KEY_MODIFIER_* :536-540)
//!
//! A naked left-Alt press followed by its release toggles display mode: the key down arms
//! `can_enter_access_key_mode`; any other input between them disarms it so Alt+F4 or
//! Ctrl+Alt+Del never enters the mode. While active, Alt again exits on its release; arrow,
//! Tab, Space and Enter force an exit (`InputShouldCauseAKModeExit`, ModeContainer.h:499-508).
//! A key pressed while Alt is down (hot-key mode) evaluates the key without entering display
//! mode. The `InputMessage` here carries the platform `KEY_MODIFIER_*` bits, which are not the
//! `VirtualKeyModifiers` bits of the host event (`KEY_MODIFIER_ALT` is `0x1`, while
//! `VirtualKeyModifiers.Menu` is `0x2`); [`platform_modifiers_from_virtual_key_modifiers`]
//! converts.

use uno_host::input_event::InputEvent;

use crate::keyboard::{
    VIRTUAL_KEY_MODIFIER_CONTROL, VIRTUAL_KEY_MODIFIER_MENU, VIRTUAL_KEY_MODIFIER_SHIFT,
    VIRTUAL_KEY_MODIFIER_WINDOWS,
};
use uno_host::input_event::{UNO_INPUT_FLAG_KEY_EXTENDED, UNO_INPUT_FLAG_KEY_MENU, UNO_INPUT_FLAG_KEY_WAS_DOWN};

/// `Windows.System.VirtualKey::Tab`.
pub(crate) const VIRTUAL_KEY_TAB: u32 = 9;
/// `Windows.System.VirtualKey::Enter`.
pub(crate) const VIRTUAL_KEY_ENTER: u32 = 13;
/// `Windows.System.VirtualKey::Menu` (Alt).
pub(crate) const VIRTUAL_KEY_MENU: u32 = 18;
/// `Windows.System.VirtualKey::Escape`.
pub(crate) const VIRTUAL_KEY_ESCAPE: u32 = 27;
/// `Windows.System.VirtualKey::Space`.
pub(crate) const VIRTUAL_KEY_SPACE: u32 = 32;
/// `Windows.System.VirtualKey::Left`.
pub(crate) const VIRTUAL_KEY_LEFT: u32 = 37;
/// `Windows.System.VirtualKey::Up`.
pub(crate) const VIRTUAL_KEY_UP: u32 = 38;
/// `Windows.System.VirtualKey::Right`.
pub(crate) const VIRTUAL_KEY_RIGHT: u32 = 39;
/// `Windows.System.VirtualKey::Down`.
pub(crate) const VIRTUAL_KEY_DOWN: u32 = 40;
/// `Windows.System.VirtualKey::Number0`.
pub(crate) const VIRTUAL_KEY_NUMBER0: u32 = 48;
/// `Windows.System.VirtualKey::Z`.
pub(crate) const VIRTUAL_KEY_Z: u32 = 90;
/// `Windows.System.VirtualKey::NumberPad0`.
pub(crate) const VIRTUAL_KEY_NUMBERPAD0: u32 = 96;
/// `Windows.System.VirtualKey::NumberPad9`.
pub(crate) const VIRTUAL_KEY_NUMBERPAD9: u32 = 105;
/// `Windows.System.VirtualKey::F1`.
pub(crate) const VIRTUAL_KEY_F1: u32 = 112;
/// `Windows.System.VirtualKey::F12`.
pub(crate) const VIRTUAL_KEY_F12: u32 = 123;

/// `KEY_MODIFIER_ALT` (paltypes.h:537).
pub(crate) const KEY_MODIFIER_ALT: u32 = 0x0001;
/// `KEY_MODIFIER_CTRL` (paltypes.h:538).
pub(crate) const KEY_MODIFIER_CTRL: u32 = 0x0002;
/// `KEY_MODIFIER_SHIFT` (paltypes.h:539).
pub(crate) const KEY_MODIFIER_SHIFT: u32 = 0x0004;
/// `KEY_MODIFIER_WINDOWS` (paltypes.h:540).
pub(crate) const KEY_MODIFIER_WINDOWS: u32 = 0x0008;

/// `AccessKeys::ALT` (AKCommon.h:12): the wchar value of the Alt key code.
pub(crate) const ALT: u16 = VIRTUAL_KEY_MENU as u16;
/// `AccessKeys::ESC` (AKCommon.h:13): the wchar value of Escape.
pub(crate) const ESC: u16 = VIRTUAL_KEY_ESCAPE as u16;

/// `MessageMap` values the access-key layer distinguishes (`XCP_KEYDOWN`, `XCP_KEYUP`,
/// `XCP_CHAR`; paltypes.h).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AkMessageKind {
    /// `XCP_KEYDOWN`.
    #[default]
    KeyDown,
    /// `XCP_KEYUP`.
    KeyUp,
    /// `XCP_CHAR`: `key_code` is the character code, not a virtual key.
    Char,
}

/// `InputMessage` (paltypes.h) reduced to what the access-key layer reads.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AkInputMessage {
    /// `m_msgID`.
    pub kind: AkMessageKind,
    /// `m_platformKeyCode`: a `VirtualKey` unless `kind` is `Char`, where it is the character.
    pub key_code: u32,
    /// `m_modifierKeys`: platform `KEY_MODIFIER_*` bits.
    pub modifiers: u32,
    /// `m_physicalKeyStatus.m_bIsExtendedKey`.
    pub is_extended_key: bool,
    /// `m_physicalKeyStatus.m_bIsMenuKeyDown`.
    pub is_menu_key_down: bool,
    /// `m_physicalKeyStatus.m_bWasKeyDown`.
    pub was_key_down: bool,
}

/// Builds the access-key message for a host key event (`XCP_KEYDOWN` / `XCP_KEYUP`).
pub(crate) fn message_from_key_event(event: &InputEvent<'_>, is_key_up: bool) -> AkInputMessage {
    AkInputMessage {
        kind: if is_key_up {
            AkMessageKind::KeyUp
        } else {
            AkMessageKind::KeyDown
        },
        key_code: event.key,
        modifiers: platform_modifiers_from_virtual_key_modifiers(event.modifiers),
        is_extended_key: event.flags & UNO_INPUT_FLAG_KEY_EXTENDED != 0,
        is_menu_key_down: event.flags & UNO_INPUT_FLAG_KEY_MENU != 0,
        // Always true for a key up (KeyboardInputProcessor.cpp:245-253); the hosts do not send it.
        // Without it, a letter that comes up before Alt is a second hotkey and clicks twice.
        was_key_down: is_key_up || event.flags & UNO_INPUT_FLAG_KEY_WAS_DOWN != 0,
    }
}

/// Builds the access-key message for one character (`XCP_CHAR`).
pub(crate) fn message_from_character(event: &InputEvent<'_>, character: u16) -> AkInputMessage {
    AkInputMessage {
        kind: AkMessageKind::Char,
        key_code: character as u32,
        modifiers: platform_modifiers_from_virtual_key_modifiers(event.modifiers),
        is_extended_key: event.flags & UNO_INPUT_FLAG_KEY_EXTENDED != 0,
        is_menu_key_down: event.flags & UNO_INPUT_FLAG_KEY_MENU != 0,
        was_key_down: event.flags & UNO_INPUT_FLAG_KEY_WAS_DOWN != 0,
    }
}

/// Converts `Windows.System.VirtualKeyModifiers` bits (the host event's `modifiers`) into the
/// platform `KEY_MODIFIER_*` bits the access-key layer reads.
pub(crate) fn platform_modifiers_from_virtual_key_modifiers(modifiers: u32) -> u32 {
    let mut platform = 0;
    if modifiers & VIRTUAL_KEY_MODIFIER_CONTROL != 0 {
        platform |= KEY_MODIFIER_CTRL;
    }
    if modifiers & VIRTUAL_KEY_MODIFIER_MENU != 0 {
        platform |= KEY_MODIFIER_ALT;
    }
    if modifiers & VIRTUAL_KEY_MODIFIER_SHIFT != 0 {
        platform |= KEY_MODIFIER_SHIFT;
    }
    if modifiers & VIRTUAL_KEY_MODIFIER_WINDOWS != 0 {
        platform |= KEY_MODIFIER_WINDOWS;
    }
    platform
}

/// `AKCommon::IsLeftAltKey`: the left Alt key (not the extended right Alt / AltGr).
pub(crate) fn is_left_alt_key(message: &AkInputMessage) -> bool {
    message.key_code == VIRTUAL_KEY_MENU && !message.is_extended_key
}

/// `AKCommon::IsMenuKeyDown`: Alt is down on this message and this is the first press.
pub(crate) fn is_menu_key_down(message: &AkInputMessage) -> bool {
    message.is_menu_key_down && !message.was_key_down
}

/// The result of evaluating one input message against the mode state machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ModeEvaluation {
    /// `shouldEvaluate`: the message is an access-key message and must go to the scope tree.
    pub should_evaluate: bool,
    /// The mode state changed (the caller notifies the thread-wide display-mode state).
    pub active_changed: bool,
}

/// `AccessKeys::AKModeContainer`: the per-root Alt state machine.
#[derive(Clone, Debug, Default)]
pub struct ModeContainer {
    is_active: bool,
    ak_mode_changed: bool,
    force_quit: bool,
    /// Only enter display mode when an Alt key was pressed and released without other input.
    can_enter_access_key_mode: bool,
    lock_entering_access_key_mode_until_alt_up: bool,
    lock_exiting_access_key_mode_on_alt_up: bool,
}

impl ModeContainer {
    /// `SetIsActive` without the global callback: returns whether the state changed, so the
    /// caller can notify after releasing its borrow of the export.
    pub(crate) fn set_is_active(&mut self, new_value: bool) -> bool {
        if self.is_active == new_value {
            return false;
        }
        self.is_active = new_value;
        true
    }

    /// `GetIsActive`.
    pub fn is_active(&self) -> bool {
        self.is_active
    }

    /// `HasAKModeChanged`.
    pub(crate) fn has_ak_mode_changed(&self) -> bool {
        self.ak_mode_changed
    }

    /// `ShouldForciblyExitAKMode`.
    pub(crate) fn should_forcibly_exit_ak_mode(&self) -> bool {
        self.force_quit
    }

    /// `AKModeContainer::EvaluateAccessKeyMode(const InputMessage*, bool*)` (ModeContainer.h:428)
    /// plus the exit condition of `InputShouldCauseAKModeExit` (:499). Updates the state in
    /// place (including `is_active`, like upstream's `SetIsActive`) and reports whether the
    /// caller must notify the thread-wide display-mode change.
    pub(crate) fn evaluate_access_key_mode(&mut self, message: &AkInputMessage) -> ModeEvaluation {
        self.force_quit = false;
        self.update_ak_mode_state_change_lockout(message);

        if message.kind != AkMessageKind::Char
            && ((message.modifiers & KEY_MODIFIER_CTRL) == KEY_MODIFIER_CTRL
                || self.is_unicode_keypad_input(message)
                || is_function_key(message))
        {
            return ModeEvaluation::default();
        }

        if input_should_cause_ak_mode_exit(message) {
            let mut active_changed = false;
            let mut should_evaluate = false;
            if self.is_active {
                self.ak_mode_changed = true;
                self.force_quit = true;
                should_evaluate = true; // hide events on the currently shown elements
                active_changed = self.set_is_active(false);
            }
            ModeEvaluation {
                should_evaluate,
                active_changed,
            }
        } else {
            self.evaluate_access_key_mode_inner(
                is_left_alt_key(message),
                message.kind,
                message.key_code,
                is_menu_key_down(message),
                is_numpad_input(message),
            )
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_access_key_mode_inner(
        &mut self,
        is_alt_key: bool,
        msg_id: AkMessageKind,
        key_code: u32,
        is_menu_key: bool,
        is_numpad_input: bool,
    ) -> ModeEvaluation {
        let mut is_valid =
            self.is_valid_access_key_message(is_alt_key, msg_id, key_code, is_menu_key, is_numpad_input);
        let is_alt_ak_message = self.is_alt_access_key_message(is_alt_key, msg_id, key_code, is_menu_key);
            is_valid |= is_alt_ak_message;

        self.ak_mode_changed = false;
        let mut active_changed = false;

        // An Alt + key down is recognised as a hotkey and processed without display mode.
        if is_valid && is_menu_key && !self.is_active {
            self.ak_mode_changed = true;
        } else if is_alt_key {
            let is_key_up = msg_id == AkMessageKind::KeyUp;
            if is_key_up && is_valid && !is_menu_key {
                // Never activate on the release that ends a hotkey.
                if (!self.is_active && self.can_enter_access_key_mode)
                    || (self.is_active && !self.lock_exiting_access_key_mode_on_alt_up)
                {
                    self.ak_mode_changed = true;
                    self.can_enter_access_key_mode = false;
                    active_changed = self.set_is_active(!self.is_active);
                }
            }
        }

        ModeEvaluation {
            should_evaluate: is_valid,
            active_changed,
        }
    }

    /// `IsAltAccessKeyMessage` (ModeContainer.cpp:71-80): blocks repeatedly navigating down an
    /// access-key hierarchy without lifting and re-pressing Alt.
    fn is_alt_access_key_message(
        &self,
        _is_alt_key: bool,
        msg_id: AkMessageKind,
        key_code: u32,
        is_menu_key: bool,
    ) -> bool {
        self.is_active
            && is_menu_key
            && (VIRTUAL_KEY_NUMBER0..=VIRTUAL_KEY_Z).contains(&key_code)
            && msg_id == AkMessageKind::KeyDown
    }

    /// `IsValidAccessKeyMessage` (ModeContainer.cpp:82-97).
    fn is_valid_access_key_message(
        &self,
        is_alt_key: bool,
        msg_id: AkMessageKind,
        key_code: u32,
        is_menu_key: bool,
        is_numpad_input: bool,
    ) -> bool {
        (self.is_active && msg_id == AkMessageKind::Char)
            || (is_alt_key && msg_id == AkMessageKind::KeyUp)
            || (key_code == VIRTUAL_KEY_ESCAPE && msg_id == AkMessageKind::KeyDown && self.is_active)
            || (!is_alt_key && !self.is_active && is_menu_key && !is_numpad_input)
    }

    /// `UpdateAKModeStateChangeLockout` (ModeContainer.cpp:99-126).
    fn update_ak_mode_state_change_lockout(&mut self, message: &AkInputMessage) {
        if is_naked_alt_key_down(message) && !self.lock_entering_access_key_mode_until_alt_up {
            self.can_enter_access_key_mode = true;
            self.lock_exiting_access_key_mode_on_alt_up = false;
        } else if !is_naked_alt_key_up(message) || self.lock_entering_access_key_mode_until_alt_up {
            // Any input after the Alt down that is not an Alt up disarms entering display mode
            // (Ctrl+Alt+Del, Alt+F4, ...). An Alt release without its press does nothing.
            self.can_enter_access_key_mode = false;
            if (message.modifiers & KEY_MODIFIER_ALT) == KEY_MODIFIER_ALT {
                self.lock_entering_access_key_mode_until_alt_up = true;
            } else if message.modifiers == 0 {
                self.lock_entering_access_key_mode_until_alt_up = false;
                // The Alt up that ends an Alt+key invocation must not exit display mode.
                self.lock_exiting_access_key_mode_on_alt_up = true;
            }
        }
    }

    /// `IsUnicodeKeypadInput` (ModeContainer.h:510-515).
    fn is_unicode_keypad_input(&self, message: &AkInputMessage) -> bool {
        self.is_active && (message.modifiers & KEY_MODIFIER_ALT) != 0 && is_numpad_input(message)
    }
}

/// `IsNakedAltKeyDown` (ModeContainer.cpp:127-130).
fn is_naked_alt_key_down(message: &AkInputMessage) -> bool {
    message.kind == AkMessageKind::KeyDown
        && is_left_alt_key(message)
        && message.modifiers == KEY_MODIFIER_ALT
}

/// `IsNakedAltKeyUp` (ModeContainer.cpp:132-135).
fn is_naked_alt_key_up(message: &AkInputMessage) -> bool {
    message.kind == AkMessageKind::KeyUp
        && is_left_alt_key(message)
        && message.modifiers == 0
}

/// `IsNumpadInput` (ModeContainer.h:517-520).
fn is_numpad_input(message: &AkInputMessage) -> bool {
    (VIRTUAL_KEY_NUMBERPAD0..=VIRTUAL_KEY_NUMBERPAD9).contains(&message.key_code)
}

/// `IsFunctionKey` (ModeContainer.h:522-525).
fn is_function_key(message: &AkInputMessage) -> bool {
    (VIRTUAL_KEY_F1..=VIRTUAL_KEY_F12).contains(&message.key_code)
}

/// `InputShouldCauseAKModeExit` (ModeContainer.h:499-508).
fn input_should_cause_ak_mode_exit(message: &AkInputMessage) -> bool {
    matches!(
        message.key_code,
        VIRTUAL_KEY_UP
            | VIRTUAL_KEY_DOWN
            | VIRTUAL_KEY_LEFT
            | VIRTUAL_KEY_RIGHT
            | VIRTUAL_KEY_TAB
            | VIRTUAL_KEY_SPACE
            | VIRTUAL_KEY_ENTER
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(kind: AkMessageKind, key_code: u32, modifiers: u32) -> AkInputMessage {
        AkInputMessage {
            kind,
            key_code,
            modifiers,
            is_extended_key: false,
            is_menu_key_down: kind == AkMessageKind::KeyDown && key_code == VIRTUAL_KEY_MENU,
            was_key_down: false,
        }
    }

    #[test]
    fn naked_alt_press_and_release_enters_display_mode() {
        let mut container = ModeContainer::default();
        let down = container.evaluate_access_key_mode(&key(AkMessageKind::KeyDown, VIRTUAL_KEY_MENU, KEY_MODIFIER_ALT));
        assert!(!down.should_evaluate);
        assert!(!down.active_changed);
        assert!(!container.is_active());

        let up = container.evaluate_access_key_mode(&key(AkMessageKind::KeyUp, VIRTUAL_KEY_MENU, 0));
        assert!(up.should_evaluate, "the Alt up is sent to the scope tree");
        assert!(up.active_changed);
        assert!(container.is_active());
        assert!(container.has_ak_mode_changed());
    }

    #[test]
    fn other_input_between_alt_press_and_release_disarms_the_toggle() {
        let mut container = ModeContainer::default();
        container.evaluate_access_key_mode(&key(AkMessageKind::KeyDown, VIRTUAL_KEY_MENU, KEY_MODIFIER_ALT));
        // Alt+F4: F4 down with Alt held, then the Alt up.
        container.evaluate_access_key_mode(&key(AkMessageKind::KeyDown, VIRTUAL_KEY_F1, KEY_MODIFIER_ALT));
        let up = container.evaluate_access_key_mode(&key(AkMessageKind::KeyUp, VIRTUAL_KEY_MENU, 0));
        assert!(!up.active_changed);
        assert!(!container.is_active());
    }

    #[test]
    fn alt_again_exits_and_escape_forces_exit_while_active() {
        let mut container = ModeContainer::default();
        container.set_is_active(true);
        // Alt down while active: consumed, state unchanged.
        let down = container.evaluate_access_key_mode(&key(AkMessageKind::KeyDown, VIRTUAL_KEY_MENU, KEY_MODIFIER_ALT));
        assert!(!down.active_changed);
        assert!(container.is_active());
        let up = container.evaluate_access_key_mode(&key(AkMessageKind::KeyUp, VIRTUAL_KEY_MENU, 0));
        assert!(up.active_changed);
        assert!(!container.is_active());

        let mut container = ModeContainer::default();
        container.set_is_active(true);
        let tab = container.evaluate_access_key_mode(&key(AkMessageKind::KeyDown, VIRTUAL_KEY_TAB, 0));
        assert!(tab.should_evaluate);
        assert!(tab.active_changed);
        assert!(!container.is_active());
        assert!(container.should_forcibly_exit_ak_mode());
    }

    #[test]
    fn platform_modifier_bits_differ_from_virtual_key_modifier_bits() {
        assert_eq!(
            platform_modifiers_from_virtual_key_modifiers(VIRTUAL_KEY_MODIFIER_MENU),
            KEY_MODIFIER_ALT
        );
        assert_eq!(
            platform_modifiers_from_virtual_key_modifiers(VIRTUAL_KEY_MODIFIER_CONTROL),
            KEY_MODIFIER_CTRL
        );
    }
}
