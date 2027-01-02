//! Pure mapping from winit keyboard events to the platform-neutral [`InputEvent`] (TREE-06, D-01):
//! `KeyCode` -> `Windows.System.VirtualKey`, modifier bits, key and character events, and the
//! pressed-key set used to release keys when the window loses focus.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Devices/Input/Win32WindowWrapper.Keyboard.cs
//!   winui@14364e6c src/dxaml/xcp/components/input/lib/KeyboardUtility.cpp
//!
//! The table is a static `match` (binary-size rule: no startup registration and no runtime-built
//! map). Characters come from winit's `KeyEvent::text_with_all_modifiers`, the content of `WM_CHAR`.
//! `KeyEvent::text` leaves Ctrl out: it is "a" for Ctrl+A, where `WM_CHAR` is U+0001 and types
//! nothing. For the right Alt key of a layout with AltGr, winit removes Ctrl and Alt from the
//! modifiers. The known differences (dead keys, Alt+numpad) are recorded in
//! `tracking/deviations/05-11-win32-keyboard-through-winit.md`.

use uno_host::input_event::{
    InputEvent, InputKind, UNO_INPUT_FLAG_KEY_EXTENDED, UNO_INPUT_FLAG_KEY_MENU,
    UNO_INPUT_FLAG_KEY_WAS_DOWN,
};
use uno_types::SizeF;
use winit::keyboard::{Key, KeyCode, NamedKey};

/// `Windows.System.VirtualKeyModifiers::Control`.
pub const MODIFIER_CONTROL: u32 = 1;
/// `Windows.System.VirtualKeyModifiers::Menu`.
pub const MODIFIER_MENU: u32 = 2;
/// `Windows.System.VirtualKeyModifiers::Shift`.
pub const MODIFIER_SHIFT: u32 = 4;
/// `Windows.System.VirtualKeyModifiers::Windows`.
pub const MODIFIER_WINDOWS: u32 = 8;

/// `VirtualKey::Tab`.
const VK_TAB: u32 = 9;
/// `VK_PROCESSKEY`: the IME uses this key press.
const VK_PROCESSKEY: u32 = 229;

/// Maps a winit physical key to its `Windows.System.VirtualKey` value; 0 (`VirtualKey.None`) for
/// anything unmapped (including keys winit reports as unidentified).
pub fn virtual_key(code: KeyCode) -> u32 {
    match code {
        // Letters (A..Z = 65..90).
        KeyCode::KeyA => 65,
        KeyCode::KeyB => 66,
        KeyCode::KeyC => 67,
        KeyCode::KeyD => 68,
        KeyCode::KeyE => 69,
        KeyCode::KeyF => 70,
        KeyCode::KeyG => 71,
        KeyCode::KeyH => 72,
        KeyCode::KeyI => 73,
        KeyCode::KeyJ => 74,
        KeyCode::KeyK => 75,
        KeyCode::KeyL => 76,
        KeyCode::KeyM => 77,
        KeyCode::KeyN => 78,
        KeyCode::KeyO => 79,
        KeyCode::KeyP => 80,
        KeyCode::KeyQ => 81,
        KeyCode::KeyR => 82,
        KeyCode::KeyS => 83,
        KeyCode::KeyT => 84,
        KeyCode::KeyU => 85,
        KeyCode::KeyV => 86,
        KeyCode::KeyW => 87,
        KeyCode::KeyX => 88,
        KeyCode::KeyY => 89,
        KeyCode::KeyZ => 90,

        // Digits (Number0..Number9 = 48..57).
        KeyCode::Digit0 => 48,
        KeyCode::Digit1 => 49,
        KeyCode::Digit2 => 50,
        KeyCode::Digit3 => 51,
        KeyCode::Digit4 => 52,
        KeyCode::Digit5 => 53,
        KeyCode::Digit6 => 54,
        KeyCode::Digit7 => 55,
        KeyCode::Digit8 => 56,
        KeyCode::Digit9 => 57,

        // Function keys (F1..F24 = 112..135).
        KeyCode::F1 => 112,
        KeyCode::F2 => 113,
        KeyCode::F3 => 114,
        KeyCode::F4 => 115,
        KeyCode::F5 => 116,
        KeyCode::F6 => 117,
        KeyCode::F7 => 118,
        KeyCode::F8 => 119,
        KeyCode::F9 => 120,
        KeyCode::F10 => 121,
        KeyCode::F11 => 122,
        KeyCode::F12 => 123,
        KeyCode::F13 => 124,
        KeyCode::F14 => 125,
        KeyCode::F15 => 126,
        KeyCode::F16 => 127,
        KeyCode::F17 => 128,
        KeyCode::F18 => 129,
        KeyCode::F19 => 130,
        KeyCode::F20 => 131,
        KeyCode::F21 => 132,
        KeyCode::F22 => 133,
        KeyCode::F23 => 134,
        KeyCode::F24 => 135,

        // Navigation and editing.
        KeyCode::Backspace => 8,
        KeyCode::Tab => 9,
        KeyCode::Enter => 13,
        KeyCode::Pause => 19,
        KeyCode::CapsLock => 20,
        KeyCode::Escape => 27,
        KeyCode::Convert => 28,
        KeyCode::NonConvert => 29,
        KeyCode::Space => 32,
        KeyCode::PageUp => 33,
        KeyCode::PageDown => 34,
        KeyCode::End => 35,
        KeyCode::Home => 36,
        KeyCode::ArrowLeft => 37,
        KeyCode::ArrowUp => 38,
        KeyCode::ArrowRight => 39,
        KeyCode::ArrowDown => 40,
        KeyCode::Select => 41,
        KeyCode::PrintScreen => 44,
        KeyCode::Insert => 45,
        KeyCode::Delete => 46,
        KeyCode::Help => 47,
        KeyCode::ContextMenu => 93,
        KeyCode::Sleep => 95,
        KeyCode::NumLock => 144,
        KeyCode::ScrollLock => 145,
        KeyCode::KanaMode | KeyCode::Hiragana | KeyCode::Katakana => 21,

        // Modifiers, left/right variants.
        KeyCode::SuperLeft => 91,
        KeyCode::SuperRight => 92,
        KeyCode::ShiftLeft => 160,
        KeyCode::ShiftRight => 161,
        KeyCode::ControlLeft => 162,
        KeyCode::ControlRight => 163,
        KeyCode::AltLeft => 164,
        KeyCode::AltRight => 165,

        // Numpad (NumberPad0..NumberPad9 = 96..105).
        KeyCode::Numpad0 => 96,
        KeyCode::Numpad1 => 97,
        KeyCode::Numpad2 => 98,
        KeyCode::Numpad3 => 99,
        KeyCode::Numpad4 => 100,
        KeyCode::Numpad5 => 101,
        KeyCode::Numpad6 => 102,
        KeyCode::Numpad7 => 103,
        KeyCode::Numpad8 => 104,
        KeyCode::Numpad9 => 105,
        KeyCode::NumpadMultiply => 106,
        KeyCode::NumpadAdd => 107,
        KeyCode::NumpadSubtract => 109,
        KeyCode::NumpadDecimal => 110,
        KeyCode::NumpadDivide => 111,
        KeyCode::NumpadEnter => 13,

        // OEM punctuation (VK_OEM_*).
        KeyCode::Semicolon => 186,
        KeyCode::Equal => 187,
        KeyCode::Comma => 188,
        KeyCode::Minus => 189,
        KeyCode::Period => 190,
        KeyCode::Slash => 191,
        KeyCode::Backquote => 192,
        KeyCode::BracketLeft => 219,
        KeyCode::Backslash => 220,
        KeyCode::BracketRight => 221,
        KeyCode::Quote => 222,
        KeyCode::IntlRo => 193,
        KeyCode::IntlBackslash => 226,
        KeyCode::IntlYen => 220,

        // Browser, media and launch keys (WinRT VirtualKey 166..183).
        KeyCode::BrowserBack => 166,
        KeyCode::BrowserForward => 167,
        KeyCode::BrowserRefresh => 168,
        KeyCode::BrowserStop => 169,
        KeyCode::BrowserSearch => 170,
        KeyCode::BrowserFavorites => 171,
        KeyCode::BrowserHome => 172,
        KeyCode::AudioVolumeMute => 173,
        KeyCode::AudioVolumeDown => 174,
        KeyCode::AudioVolumeUp => 175,
        KeyCode::MediaTrackNext => 176,
        KeyCode::MediaTrackPrevious => 177,
        KeyCode::MediaStop => 178,
        KeyCode::MediaPlayPause => 179,
        KeyCode::LaunchMail => 180,
        KeyCode::MediaSelect => 181,
        KeyCode::LaunchApp1 => 182,
        KeyCode::LaunchApp2 => 183,

        _ => 0,
    }
}

/// Whether the key carries Win32's extended-key bit (`WM_KEYDOWN` lParam bit 24). Right-hand
/// modifiers, navigation keys, numpad divide/enter and the Windows keys are extended.
pub fn extended_key(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::ArrowLeft
            | KeyCode::ArrowRight
            | KeyCode::ArrowUp
            | KeyCode::ArrowDown
            | KeyCode::Insert
            | KeyCode::Delete
            | KeyCode::Home
            | KeyCode::End
            | KeyCode::PageUp
            | KeyCode::PageDown
            | KeyCode::NumLock
            | KeyCode::PrintScreen
            | KeyCode::NumpadDivide
            | KeyCode::NumpadEnter
            | KeyCode::ControlRight
            | KeyCode::AltRight
            | KeyCode::SuperLeft
            | KeyCode::SuperRight
            | KeyCode::ContextMenu
    )
}

/// The `Windows.System.VirtualKeyModifiers` bits (Control = 1, Menu = 2, Shift = 4, Windows = 8).
pub fn modifiers_bits(shift: bool, control: bool, alt: bool, windows: bool) -> u32 {
    let mut bits = 0;
    if control {
        bits |= MODIFIER_CONTROL;
    }
    if alt {
        bits |= MODIFIER_MENU;
    }
    if shift {
        bits |= MODIFIER_SHIFT;
    }
    if windows {
        bits |= MODIFIER_WINDOWS;
    }
    bits
}

/// Builds a `KeyDown` or `KeyUp` event for a mapped winit `KeyCode`.
pub fn key_event(
    code: KeyCode,
    pressed: bool,
    repeat: bool,
    scan_code: u32,
    extended: bool,
    modifiers: u32,
    timestamp_ns: u64,
) -> InputEvent<'static> {
    key_event_raw(
        virtual_key(code),
        pressed,
        repeat,
        scan_code,
        extended,
        modifiers,
        timestamp_ns,
    )
}

/// The `VirtualKey` value of a key press whose physical key maps to `key`.
///
/// `WM_KEYDOWN` has `VK_PROCESSKEY` in `wParam` for a press that the IME uses, such as the Enter
/// or the Backspace of a composition, and WinUI and Uno pass that on. winit reports it only as the
/// logical key. With the physical key instead, Backspace would delete committed text and Enter
/// would submit it. The key-up has the real key in both.
pub fn pressed_key(key: u32, logical: &Key) -> u32 {
    if matches!(logical, Key::Named(NamedKey::Process)) {
        return VK_PROCESSKEY;
    }
    key
}

/// Builds a key event from an already-mapped `VirtualKey` value (0 for unidentified keys).
///
/// A repeat press sets the was-down flag, an extended key sets the extended flag, and Alt being
/// held sets the menu flag. The repeat count is 1, as Uno's `Win32WindowWrapper.Keyboard.cs` sets
/// on every `CorePhysicalKeyStatus`.
pub fn key_event_raw(
    key: u32,
    pressed: bool,
    repeat: bool,
    scan_code: u32,
    extended: bool,
    modifiers: u32,
    timestamp_ns: u64,
) -> InputEvent<'static> {
    let kind = if pressed {
        InputKind::KeyDown
    } else {
        InputKind::KeyUp
    };
    let mut flags = 0;
    if extended {
        flags |= UNO_INPUT_FLAG_KEY_EXTENDED;
    }
    if repeat {
        flags |= UNO_INPUT_FLAG_KEY_WAS_DOWN;
    }
    if modifiers & MODIFIER_MENU != 0 {
        flags |= UNO_INPUT_FLAG_KEY_MENU;
    }
    InputEvent::new(kind, timestamp_ns)
        .with_key(key, scan_code, 1)
        .with_flags(flags)
        .with_modifiers(modifiers)
}

/// Builds a `Character` event carrying `text` unchanged.
pub fn character_event(text: &str, modifiers: u32, timestamp_ns: u64) -> InputEvent<'_> {
    InputEvent::new(InputKind::Character, timestamp_ns)
        .with_text(text)
        .with_modifiers(modifiers)
}

/// The text a key press produces, or `None` when Uno would discard it
/// (`Win32WindowWrapper.Keyboard.cs`): Tab is never a character, and Unicode control characters
/// other than CR/LF (e.g. Ctrl+letter codes) are not inserted as text.
pub fn character_for_key(key: u32, text: &str) -> Option<&str> {
    if key == VK_TAB || text.is_empty() {
        return None;
    }
    let mut chars = text.chars();
    if let (Some(c), None) = (chars.next(), chars.next())
        && c.is_control()
        && c != '\r'
        && c != '\n'
    {
        return None;
    }
    Some(text)
}

/// The `Character` event text for a key press: `None` when the key was not pressed, when an
/// IME composition is open (characters produced during a composition are discarded;
/// `Win32WindowWrapper.Keyboard.cs:37-43`), or when [`character_for_key`] rejects the text.
pub fn character_for_press(pressed: bool, composing: bool, key: u32, text: &str) -> Option<&str> {
    if !pressed || composing {
        return None;
    }
    character_for_key(key, text)
}

/// One key currently reported down, kept so a focus loss can release it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PressedKey {
    key: u32,
    scan_code: u32,
    extended: bool,
}

/// The set of keys the host has reported down (T-05-26), used to synthesise `KeyUp` events when
/// the window loses focus so the core's key state cannot stick.
#[derive(Clone, Debug, Default)]
pub struct PressedKeys {
    keys: Vec<PressedKey>,
}

impl PressedKeys {
    /// An empty set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a key press (`key` is the `VirtualKey` value). 0 is not tracked, and neither is
    /// `VK_PROCESSKEY`, whose key-up has another key.
    pub fn press(&mut self, key: u32, scan_code: u32, extended: bool) {
        if key == 0 || key == VK_PROCESSKEY {
            return;
        }
        if let Some(existing) = self.keys.iter_mut().find(|k| k.key == key) {
            existing.scan_code = scan_code;
            existing.extended = extended;
        } else {
            self.keys.push(PressedKey {
                key,
                scan_code,
                extended,
            });
        }
    }

    /// Removes a released key.
    pub fn release(&mut self, key: u32) {
        if let Some(index) = self.keys.iter().position(|k| k.key == key) {
            self.keys.remove(index);
        }
    }

    /// Whether no key is currently down.
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// How many keys are currently down.
    pub fn len(&self) -> usize {
        self.keys.len()
    }
}

/// The size in DIPs of a window with `size_px` pixels. The one calculation for the `Resize` event and
/// for the metrics of the driver: two that differ in the last bit would count as two sizes, and the
/// app would hear of both.
pub fn size_in_dips((width, height): (u32, u32), scale: f32) -> SizeF {
    SizeF { width: width as f32 / scale, height: height as f32 / scale }
}

/// Builds a `Resize` event in DIPs from a physical pixel size and scale. A zero (minimised) or
/// non-finite size, or a non-finite/non-positive scale, produces no event.
pub fn resize_event(
    width_px: u32,
    height_px: u32,
    scale: f64,
    timestamp_ns: u64,
) -> Option<InputEvent<'static>> {
    if width_px == 0 || height_px == 0 || !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let size = size_in_dips((width_px, height_px), scale as f32);
    Some(
        InputEvent::new(InputKind::Resize, timestamp_ns)
            .with_size(f64::from(size.width), f64::from(size.height))
            .with_scale(scale),
    )
}

/// Builds a `ScaleChanged` event; a non-finite or non-positive scale produces no event.
pub fn scale_event(scale: f64, timestamp_ns: u64) -> Option<InputEvent<'static>> {
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    Some(InputEvent::new(InputKind::ScaleChanged, timestamp_ns).with_scale(scale))
}

/// Builds an `Activated` (`active`) or `Deactivated` event.
pub fn activation_event(active: bool, timestamp_ns: u64) -> InputEvent<'static> {
    let kind = if active {
        InputKind::Activated
    } else {
        InputKind::Deactivated
    };
    InputEvent::new(kind, timestamp_ns)
}

/// Drains the pressed-key set into `KeyUp` events so a focus loss cannot leave keys stuck in the
/// core (T-05-26).
pub fn release_all(keys: &mut PressedKeys, timestamp_ns: u64) -> Vec<InputEvent<'static>> {
    keys.keys
        .drain(..)
        .map(|key| {
            key_event_raw(
                key.key,
                false,
                false,
                key.scan_code,
                key.extended,
                0,
                timestamp_ns,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_code_maps_to_windows_virtual_key() {
        assert_eq!(virtual_key(KeyCode::KeyA), 65);
        assert_eq!(virtual_key(KeyCode::Enter), 13);
        assert_eq!(virtual_key(KeyCode::Tab), 9);
        assert_eq!(virtual_key(KeyCode::Escape), 27);
        assert_eq!(virtual_key(KeyCode::F10), 121);
        assert_eq!(virtual_key(KeyCode::ArrowLeft), 37);
        assert_eq!(virtual_key(KeyCode::Numpad0), 96);
        assert_eq!(virtual_key(KeyCode::ShiftLeft), 160);
        assert_eq!(virtual_key(KeyCode::ShiftRight), 161);
        assert_eq!(virtual_key(KeyCode::ControlLeft), 162);
        assert_eq!(virtual_key(KeyCode::AltLeft), 164);
        assert_eq!(virtual_key(KeyCode::Space), 32);
        assert_eq!(virtual_key(KeyCode::Semicolon), 186);
        assert_eq!(virtual_key(KeyCode::BrowserBack), 166);
        assert_eq!(virtual_key(KeyCode::MediaPlayPause), 179);
        assert_eq!(virtual_key(KeyCode::F24), 135);
    }

    #[test]
    fn unmapped_key_code_maps_to_virtual_key_none() {
        assert_eq!(virtual_key(KeyCode::Fn), 0);
        assert_eq!(virtual_key(KeyCode::Power), 0);
    }

    #[test]
    fn a_press_that_the_ime_uses_is_the_process_key() {
        let process = Key::Named(NamedKey::Process);
        assert_eq!(pressed_key(virtual_key(KeyCode::Enter), &process), 229);
        assert_eq!(pressed_key(virtual_key(KeyCode::Backspace), &process), 229);
        assert_eq!(pressed_key(0, &process), 229);
        assert_eq!(pressed_key(virtual_key(KeyCode::Enter), &Key::Named(NamedKey::Enter)), 13);
        assert_eq!(pressed_key(virtual_key(KeyCode::KeyA), &Key::Character("a".into())), 65);
        let mut keys = PressedKeys::new();
        keys.press(229, 28, false);
        assert!(keys.is_empty());
    }

    #[test]
    fn repeat_press_sets_the_was_down_flag() {
        let first = key_event(KeyCode::KeyA, true, false, 0x1E, false, 0, 10);
        assert_eq!(first.kind, InputKind::KeyDown);
        assert_eq!(first.flags & UNO_INPUT_FLAG_KEY_WAS_DOWN, 0);
        let repeat = key_event(KeyCode::KeyA, true, true, 0x1E, false, 0, 20);
        assert_ne!(repeat.flags & UNO_INPUT_FLAG_KEY_WAS_DOWN, 0);
        let release = key_event(KeyCode::KeyA, false, false, 0x1E, false, 0, 30);
        assert_eq!(release.kind, InputKind::KeyUp);
        assert_eq!(release.flags & UNO_INPUT_FLAG_KEY_WAS_DOWN, 0);
    }

    #[test]
    fn alt_held_sets_the_menu_flag() {
        let with_alt = key_event(KeyCode::KeyF, true, false, 0x21, false, MODIFIER_MENU, 10);
        assert_ne!(with_alt.flags & UNO_INPUT_FLAG_KEY_MENU, 0);
        let without_alt = key_event(KeyCode::KeyF, true, false, 0x21, false, MODIFIER_SHIFT, 10);
        assert_eq!(without_alt.flags & UNO_INPUT_FLAG_KEY_MENU, 0);
    }

    #[test]
    fn extended_keys_are_flagged() {
        let left = key_event(KeyCode::ArrowLeft, true, false, 0x4B, extended_key(KeyCode::ArrowLeft), 0, 10);
        assert_ne!(left.flags & UNO_INPUT_FLAG_KEY_EXTENDED, 0);
        let letter = key_event(KeyCode::KeyA, true, false, 0x1E, extended_key(KeyCode::KeyA), 0, 10);
        assert_eq!(letter.flags & UNO_INPUT_FLAG_KEY_EXTENDED, 0);
        assert!(extended_key(KeyCode::NumpadDivide));
        assert!(extended_key(KeyCode::ControlRight));
        assert!(!extended_key(KeyCode::ShiftRight));
    }

    #[test]
    fn key_event_carries_key_scan_code_and_modifiers() {
        let event = key_event(
            KeyCode::KeyA,
            true,
            false,
            0x1E,
            false,
            MODIFIER_CONTROL | MODIFIER_SHIFT,
            42,
        );
        assert_eq!(event.kind, InputKind::KeyDown);
        assert_eq!(event.key, 65);
        assert_eq!(event.scan_code, 0x1E);
        assert_eq!(event.repeat_count, 1);
        assert_eq!(event.modifiers, MODIFIER_CONTROL | MODIFIER_SHIFT);
        assert_eq!(event.timestamp_ns, 42);
    }

    #[test]
    fn modifier_bits_follow_the_virtual_key_modifiers_enum() {
        assert_eq!(modifiers_bits(false, false, false, false), 0);
        assert_eq!(modifiers_bits(false, true, false, false), 1);
        assert_eq!(modifiers_bits(false, false, true, false), 2);
        assert_eq!(modifiers_bits(true, false, false, false), 4);
        assert_eq!(modifiers_bits(false, false, false, true), 8);
        assert_eq!(modifiers_bits(true, true, true, true), 15);
    }

    #[test]
    fn character_event_carries_the_text_unchanged() {
        let event = character_event("é", MODIFIER_SHIFT, 99);
        assert_eq!(event.kind, InputKind::Character);
        assert_eq!(event.text, "é");
        assert_eq!(event.modifiers, MODIFIER_SHIFT);
        assert_eq!(event.timestamp_ns, 99);
    }

    #[test]
    fn character_for_key_filters_tab_and_control_characters() {
        assert_eq!(character_for_key(65, "a"), Some("a"));
        assert_eq!(character_for_key(13, "\r"), Some("\r"));
        assert_eq!(character_for_key(9, "\t"), None);
        assert_eq!(character_for_key(70, "\u{6}"), None);
        assert_eq!(character_for_key(65, ""), None);
        // A dead-key sequence yields two characters and is kept whole.
        assert_eq!(character_for_key(65, "´a"), Some("´a"));
    }

    #[test]
    fn character_for_press_suppressed_while_composing() {
        assert_eq!(character_for_press(true, false, 65, "a"), Some("a"));
        assert_eq!(character_for_press(true, true, 65, "a"), None);
        assert_eq!(character_for_press(false, false, 65, "a"), None);
        assert_eq!(character_for_press(true, false, 9, "\t"), None);
    }

    #[test]
    fn pressed_keys_track_press_and_release() {
        let mut keys = PressedKeys::new();
        assert!(keys.is_empty());
        keys.press(65, 0x1E, false);
        keys.press(160, 0x2A, false);
        keys.press(65, 0x1E, false); // repeat does not duplicate
        assert_eq!(keys.len(), 2);
        keys.release(65);
        assert_eq!(keys.len(), 1);
        keys.release(160);
        assert!(keys.is_empty());
        keys.press(0, 0, false); // VirtualKey.None is not tracked
        assert!(keys.is_empty());
    }

    #[test]
    fn resize_converts_pixels_to_dips_at_scale() {
        let event = resize_event(1200, 800, 1.5, 10).expect("resize event");
        assert_eq!(event.kind, InputKind::Resize);
        assert!((event.width - 800.0).abs() < 0.01, "width was {}", event.width);
        assert!((event.height - 533.3333).abs() < 0.01, "height was {}", event.height);
        assert!((event.scale - 1.5).abs() < 1e-9, "scale was {}", event.scale);
        assert_eq!(event.timestamp_ns, 10);
        assert_eq!(event.validate(), Ok(()));
    }

    /// At 110 %, 1,201 of these widths differ in the last bit when one of the two divides in f64.
    #[test]
    fn event_and_metrics_have_the_same_size() {
        let scale = 106.0 / 96.0;
        for width in 200..=2_999 {
            let event = resize_event(width, width, scale, 0).expect("resize event");
            let metrics = size_in_dips((width, width), scale as f32);
            assert_eq!((event.width as f32).to_bits(), metrics.width.to_bits(), "{width}");
            assert_eq!((event.height as f32).to_bits(), metrics.height.to_bits(), "{width}");
        }
    }

    #[test]
    fn zero_size_or_invalid_scale_resize_produces_no_event() {
        assert!(resize_event(0, 0, 1.5, 10).is_none());
        assert!(resize_event(0, 800, 1.5, 10).is_none());
        assert!(resize_event(1200, 800, f64::NAN, 10).is_none());
        assert!(resize_event(1200, 800, 0.0, 10).is_none());
        assert!(resize_event(1200, 800, -1.0, 10).is_none());
    }

    #[test]
    fn scale_event_carries_scale_and_rejects_invalid() {
        let event = scale_event(2.0, 20).expect("scale event");
        assert_eq!(event.kind, InputKind::ScaleChanged);
        assert!((event.scale - 2.0).abs() < 1e-9, "scale was {}", event.scale);
        assert_eq!(event.timestamp_ns, 20);
        assert_eq!(event.validate(), Ok(()));
        assert!(scale_event(0.0, 20).is_none());
        assert!(scale_event(-1.0, 20).is_none());
        assert!(scale_event(f64::INFINITY, 20).is_none());
        assert!(scale_event(f64::NAN, 20).is_none());
    }

    #[test]
    fn activation_event_maps_to_activated_and_deactivated() {
        let gained = activation_event(true, 30);
        assert_eq!(gained.kind, InputKind::Activated);
        assert_eq!(gained.timestamp_ns, 30);
        let lost = activation_event(false, 31);
        assert_eq!(lost.kind, InputKind::Deactivated);
        assert_eq!(lost.timestamp_ns, 31);
    }

    #[test]
    fn release_all_emits_key_up_for_every_pressed_key_and_clears() {
        let mut keys = PressedKeys::new();
        keys.press(65, 0x1E, false);
        keys.press(160, 0x2A, false);
        let events = release_all(&mut keys, 40);
        assert_eq!(events.len(), 2);
        assert!(keys.is_empty());
        for event in &events {
            assert_eq!(event.kind, InputKind::KeyUp);
            assert_eq!(event.timestamp_ns, 40);
            assert_eq!(event.flags & UNO_INPUT_FLAG_KEY_WAS_DOWN, 0);
        }
        assert_eq!(events[0].key, 65);
        assert_eq!(events[0].scan_code, 0x1E);
        assert_eq!(events[1].key, 160);
        assert_eq!(events[1].scan_code, 0x2A);
        assert!(release_all(&mut keys, 41).is_empty());
    }
}
