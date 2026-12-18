//! Keyboard key state tracking (TREE-06): per-root key down/locked state and modifier bits.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.WinRT/UI/Core/Internal/KeyboardStateTracker.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/InputManager.Keyboard.cs (SyncModifierStates)
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Uno_UI_Core/Given_KeyboardStateTracker.cs
//!
//! The tracker is per content root (not process-wide static state as in Uno), and keeps only
//! down/locked bits per key — no text buffer, no history (T-05-31).

use std::collections::HashMap;

/// `Windows.System.VirtualKey::None`.
pub const VIRTUAL_KEY_NONE: u32 = 0;
/// `Windows.System.VirtualKey::Shift`.
pub const VIRTUAL_KEY_SHIFT: u32 = 16;
/// `Windows.System.VirtualKey::Control`.
pub const VIRTUAL_KEY_CONTROL: u32 = 17;
/// `Windows.System.VirtualKey::Menu` (Alt).
pub const VIRTUAL_KEY_MENU: u32 = 18;
/// `Windows.System.VirtualKey::CapitalLock` (Caps Lock).
pub const VIRTUAL_KEY_CAPITAL_LOCK: u32 = 20;
/// `Windows.System.VirtualKey::LeftWindows`.
pub const VIRTUAL_KEY_LEFT_WINDOWS: u32 = 91;
/// `Windows.System.VirtualKey::RightWindows`.
pub const VIRTUAL_KEY_RIGHT_WINDOWS: u32 = 92;
/// `Windows.System.VirtualKey::LeftShift`.
pub const VIRTUAL_KEY_LEFT_SHIFT: u32 = 160;
/// `Windows.System.VirtualKey::RightShift`.
pub const VIRTUAL_KEY_RIGHT_SHIFT: u32 = 161;
/// `Windows.System.VirtualKey::LeftControl`.
pub const VIRTUAL_KEY_LEFT_CONTROL: u32 = 162;
/// `Windows.System.VirtualKey::RightControl`.
pub const VIRTUAL_KEY_RIGHT_CONTROL: u32 = 163;
/// `Windows.System.VirtualKey::LeftMenu`.
pub const VIRTUAL_KEY_LEFT_MENU: u32 = 164;
/// `Windows.System.VirtualKey::RightMenu`.
pub const VIRTUAL_KEY_RIGHT_MENU: u32 = 165;

/// `Windows.UI.Core.CoreVirtualKeyStates` bits for one key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyState {
    /// `CoreVirtualKeyStates.Down`.
    pub down: bool,
    /// `CoreVirtualKeyStates.Locked` (the Caps Lock toggle bit).
    pub locked: bool,
}

impl KeyState {
    /// Neither down nor locked.
    pub const NONE: KeyState = KeyState {
        down: false,
        locked: false,
    };
    /// Down and not locked.
    pub const DOWN: KeyState = KeyState {
        down: true,
        locked: false,
    };

    /// Whether the key is down.
    pub fn is_down(self) -> bool {
        self.down
    }

    /// Whether the key is locked (toggled).
    pub fn is_locked(self) -> bool {
        self.locked
    }
}

/// `KeyboardStateTracker`: per-key down/locked state for one content root.
#[derive(Clone, Debug, Default)]
pub struct KeyboardStateTracker {
    states: HashMap<u32, KeyState>,
}

impl KeyboardStateTracker {
    /// An empty tracker: every key reports [`KeyState::NONE`].
    pub fn new() -> Self {
        Self::default()
    }

    /// `KeyboardStateTracker.GetKeyState(key)`.
    pub fn get_key_state(&self, virtual_key: u32) -> KeyState {
        self.states
            .get(&virtual_key)
            .copied()
            .unwrap_or(KeyState::NONE)
    }

    /// `KeyboardStateTracker.OnKeyDown(key)`. A Caps Lock press toggles the locked bit.
    pub fn on_key_down(&mut self, virtual_key: u32) {
        let locked = self.get_key_state(virtual_key).locked;
        self.set_state(virtual_key, true);
        if virtual_key == VIRTUAL_KEY_CAPITAL_LOCK {
            self.states.insert(
                virtual_key,
                KeyState {
                    down: true,
                    locked: !locked,
                },
            );
        }
    }

    /// `KeyboardStateTracker.OnKeyUp(key)`.
    pub fn on_key_up(&mut self, virtual_key: u32) {
        self.set_state(virtual_key, false);
    }

    /// `KeyboardStateTracker.SyncModifierState(key, isDown)`: corrects a modifier that drifted
    /// (a lost key up leaves it reported down forever otherwise).
    pub fn sync_modifier_state(&mut self, virtual_key: u32, is_down: bool) {
        if self.get_key_state(virtual_key).down == is_down {
            return;
        }
        self.set_state(virtual_key, is_down);
    }

    /// Repairs the modifier keys from the `VirtualKeyModifiers` bits an input event carries
    /// (`InputManager.Keyboard.cs` `SyncModifierStates`). The event's own key down/up is applied
    /// after this and wins.
    pub fn sync_modifier_bits(&mut self, modifiers: u32) {
        self.sync_modifier_state(
            VIRTUAL_KEY_CONTROL,
            modifiers & crate::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL != 0,
        );
        self.sync_modifier_state(
            VIRTUAL_KEY_SHIFT,
            modifiers & crate::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT != 0,
        );
        self.sync_modifier_state(
            VIRTUAL_KEY_MENU,
            modifiers & crate::keyboard::VIRTUAL_KEY_MODIFIER_MENU != 0,
        );
        if modifiers & crate::keyboard::VIRTUAL_KEY_MODIFIER_WINDOWS == 0 {
            // There is no combined Windows key to correct, and a press cannot be attributed to a
            // side, so only the release — which rules out both — is applied here.
            self.sync_modifier_state(VIRTUAL_KEY_LEFT_WINDOWS, false);
            self.sync_modifier_state(VIRTUAL_KEY_RIGHT_WINDOWS, false);
        }
    }

    /// The currently held modifier keys as `Windows.System.VirtualKeyModifiers` bits.
    pub fn modifiers(&self) -> u32 {
        let mut bits = 0;
        if self.get_key_state(VIRTUAL_KEY_CONTROL).down {
            bits |= crate::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL;
        }
        if self.get_key_state(VIRTUAL_KEY_MENU).down {
            bits |= crate::keyboard::VIRTUAL_KEY_MODIFIER_MENU;
        }
        if self.get_key_state(VIRTUAL_KEY_SHIFT).down {
            bits |= crate::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT;
        }
        if self.get_key_state(VIRTUAL_KEY_LEFT_WINDOWS).down
            || self.get_key_state(VIRTUAL_KEY_RIGHT_WINDOWS).down
        {
            bits |= crate::keyboard::VIRTUAL_KEY_MODIFIER_WINDOWS;
        }
        bits
    }

    /// `KeyboardStateTracker.Reset()`: every key reports not down.
    pub fn reset(&mut self) {
        self.states.clear();
    }

    /// `KeyboardStateTracker.SetState`: writes the key, then the aggregate modifier and (on
    /// release) both side keys, as upstream does.
    fn set_state(&mut self, virtual_key: u32, down: bool) {
        let locked = self.get_key_state(virtual_key).locked;
        self.states
            .insert(virtual_key, KeyState { down, locked });
        self.set_state_on_non_side_keys(virtual_key, down);
        self.set_state_on_side_keys(virtual_key, down);
    }

    /// `SetStateOnNonSideKeys`: like Win32 `GetKeyState(VK_SHIFT)`, the aggregate key stays down
    /// while either side is held.
    fn set_state_on_non_side_keys(&mut self, virtual_key: u32, down: bool) {
        let (aggregate, other_side) = match virtual_key {
            VIRTUAL_KEY_LEFT_SHIFT => (VIRTUAL_KEY_SHIFT, VIRTUAL_KEY_RIGHT_SHIFT),
            VIRTUAL_KEY_RIGHT_SHIFT => (VIRTUAL_KEY_SHIFT, VIRTUAL_KEY_LEFT_SHIFT),
            VIRTUAL_KEY_LEFT_CONTROL => (VIRTUAL_KEY_CONTROL, VIRTUAL_KEY_RIGHT_CONTROL),
            VIRTUAL_KEY_RIGHT_CONTROL => (VIRTUAL_KEY_CONTROL, VIRTUAL_KEY_LEFT_CONTROL),
            VIRTUAL_KEY_LEFT_MENU => (VIRTUAL_KEY_MENU, VIRTUAL_KEY_RIGHT_MENU),
            VIRTUAL_KEY_RIGHT_MENU => (VIRTUAL_KEY_MENU, VIRTUAL_KEY_LEFT_MENU),
            _ => return,
        };
        let locked = self.get_key_state(aggregate).locked;
        let aggregate_down = down || self.get_key_state(other_side).down;
        self.states.insert(
            aggregate,
            KeyState {
                down: aggregate_down,
                locked,
            },
        );
    }

    /// `SetStateOnSideKeys`: a press cannot be attributed to a side, so only a release of the
    /// combined key clears both sides (platforms disagree on which entry a press writes).
    fn set_state_on_side_keys(&mut self, virtual_key: u32, down: bool) {
        if down {
            return;
        }
        let sides: &[u32] = match virtual_key {
            VIRTUAL_KEY_SHIFT => &[VIRTUAL_KEY_LEFT_SHIFT, VIRTUAL_KEY_RIGHT_SHIFT],
            VIRTUAL_KEY_CONTROL => &[VIRTUAL_KEY_LEFT_CONTROL, VIRTUAL_KEY_RIGHT_CONTROL],
            VIRTUAL_KEY_MENU => &[VIRTUAL_KEY_LEFT_MENU, VIRTUAL_KEY_RIGHT_MENU],
            _ => return,
        };
        for &side in sides {
            let locked = self.get_key_state(side).locked;
            self.states
                .insert(side, KeyState { down: false, locked });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Given_KeyboardStateTracker.cs cases, mapped to snake_case under their upstream names.

    #[test]
    fn when_clean_slate() {
        let tracker = KeyboardStateTracker::new();
        assert_eq!(
            tracker.get_key_state(65),
            KeyState::NONE,
            "a fresh tracker reports no key state"
        );
    }

    #[test]
    fn when_press() {
        let mut tracker = KeyboardStateTracker::new();
        tracker.on_key_down(66);
        assert_eq!(tracker.get_key_state(66), KeyState::DOWN);
    }

    #[test]
    fn when_release() {
        let mut tracker = KeyboardStateTracker::new();
        tracker.on_key_down(67);
        tracker.on_key_up(67);
        assert_eq!(tracker.get_key_state(67), KeyState::NONE);
    }

    #[test]
    fn when_one_side_released_aggregate_stays_down() {
        for (released, held, aggregate) in [
            (VIRTUAL_KEY_LEFT_SHIFT, VIRTUAL_KEY_RIGHT_SHIFT, VIRTUAL_KEY_SHIFT),
            (VIRTUAL_KEY_RIGHT_CONTROL, VIRTUAL_KEY_LEFT_CONTROL, VIRTUAL_KEY_CONTROL),
            (VIRTUAL_KEY_LEFT_MENU, VIRTUAL_KEY_RIGHT_MENU, VIRTUAL_KEY_MENU),
        ] {
            let mut tracker = KeyboardStateTracker::new();
            tracker.on_key_down(released);
            tracker.on_key_down(held);
            tracker.on_key_up(released);
            assert!(
                tracker.get_key_state(aggregate).is_down(),
                "the aggregate stays down while the other side is held"
            );
            tracker.on_key_up(held);
            assert!(
                !tracker.get_key_state(aggregate).is_down(),
                "the aggregate clears when both sides are released"
            );
        }
    }

    #[test]
    fn when_press_release_repeatedly() {
        let mut tracker = KeyboardStateTracker::new();
        for _ in 0..10 {
            tracker.on_key_down(68);
            assert_eq!(tracker.get_key_state(68), KeyState::DOWN);
            tracker.on_key_up(68);
            assert_eq!(tracker.get_key_state(68), KeyState::NONE);
        }
    }

    #[test]
    fn when_key_down_repeats_while_held() {
        let mut tracker = KeyboardStateTracker::new();
        tracker.on_key_down(69);
        for _ in 0..10 {
            tracker.on_key_down(69);
            assert_eq!(tracker.get_key_state(69), KeyState::DOWN);
        }
        tracker.on_key_up(69);
        assert_eq!(tracker.get_key_state(69), KeyState::NONE);
    }

    #[test]
    fn when_key_up_repeats() {
        let mut tracker = KeyboardStateTracker::new();
        tracker.on_key_down(70);
        tracker.on_key_up(70);
        tracker.on_key_up(70);
        assert_eq!(tracker.get_key_state(70), KeyState::NONE);
    }

    #[test]
    fn when_side_key_pressed_then_combined_key_follows() {
        let mut tracker = KeyboardStateTracker::new();
        tracker.on_key_down(VIRTUAL_KEY_LEFT_CONTROL);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_LEFT_CONTROL), KeyState::DOWN);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_CONTROL), KeyState::DOWN);
        tracker.on_key_up(VIRTUAL_KEY_LEFT_CONTROL);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_LEFT_CONTROL), KeyState::NONE);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_CONTROL), KeyState::NONE);
    }

    #[test]
    fn when_combined_key_released_then_side_keys_follow() {
        let mut tracker = KeyboardStateTracker::new();
        tracker.on_key_down(VIRTUAL_KEY_LEFT_MENU);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_LEFT_MENU), KeyState::DOWN);
        tracker.on_key_up(VIRTUAL_KEY_MENU);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_MENU), KeyState::NONE);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_LEFT_MENU), KeyState::NONE);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_RIGHT_MENU), KeyState::NONE);
    }

    #[test]
    fn when_sync_modifier_state_overrides_stuck_down() {
        let mut tracker = KeyboardStateTracker::new();
        tracker.on_key_down(VIRTUAL_KEY_SHIFT);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_SHIFT), KeyState::DOWN);
        tracker.sync_modifier_state(VIRTUAL_KEY_SHIFT, false);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_SHIFT), KeyState::NONE);
    }

    #[test]
    fn when_sync_modifier_state_sets_down() {
        let mut tracker = KeyboardStateTracker::new();
        tracker.sync_modifier_state(VIRTUAL_KEY_RIGHT_CONTROL, true);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_RIGHT_CONTROL), KeyState::DOWN);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_CONTROL), KeyState::DOWN);
    }

    #[test]
    fn when_sync_modifier_state_interleaves_with_a_real_press() {
        let mut tracker = KeyboardStateTracker::new();
        tracker.on_key_down(VIRTUAL_KEY_RIGHT_SHIFT);
        tracker.sync_modifier_state(VIRTUAL_KEY_SHIFT, true);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_SHIFT), KeyState::DOWN);
        tracker.on_key_up(VIRTUAL_KEY_RIGHT_SHIFT);
        assert_eq!(tracker.get_key_state(VIRTUAL_KEY_SHIFT), KeyState::NONE);
    }

    #[test]
    fn when_reset() {
        let mut tracker = KeyboardStateTracker::new();
        tracker.on_key_down(71);
        assert_eq!(tracker.get_key_state(71), KeyState::DOWN);
        tracker.reset();
        assert_eq!(tracker.get_key_state(71), KeyState::NONE);
    }
}
