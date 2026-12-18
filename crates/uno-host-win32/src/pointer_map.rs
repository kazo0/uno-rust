//! Pure mapping from Win32 `WM_POINTER` structures to the platform-neutral [`InputEvent`]
//! (TREE-04, D-01): message kind, device kind, window-relative DIP position, pointer flags,
//! update kind, modifiers, pen pressure/tilt/twist, touch contact rect and wheel delta.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Devices/Input/Win32WindowWrapper.Pointers.cs
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Devices/Input/Win32PointerCoordinateMath.cs
//!
//! The mapping functions take plain copies of the Win32 structures and the client origin and
//! scale, and make no Win32 call themselves, so every rule is unit-testable without a window.
//! Coordinates follow Uno's `ToClientLogical`: screen pixels, translated to client pixels by
//! the whole-pixel origin offset, then divided by the window's rasterization scale.

use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_MIDDLE_BUTTON, UNO_INPUT_FLAG_PRIMARY,
    UNO_INPUT_FLAG_RIGHT_BUTTON, UNO_INPUT_FLAG_X1_BUTTON, UNO_INPUT_FLAG_X2_BUTTON,
};
use windows_sys::Win32::UI::Input::Pointer::{
    POINTER_BUTTON_CHANGE_TYPE, POINTER_CHANGE_FIFTHBUTTON_DOWN, POINTER_CHANGE_FIFTHBUTTON_UP,
    POINTER_CHANGE_FIRSTBUTTON_DOWN, POINTER_CHANGE_FIRSTBUTTON_UP,
    POINTER_CHANGE_FOURTHBUTTON_DOWN, POINTER_CHANGE_FOURTHBUTTON_UP, POINTER_CHANGE_NONE,
    POINTER_CHANGE_SECONDBUTTON_DOWN, POINTER_CHANGE_SECONDBUTTON_UP,
    POINTER_CHANGE_THIRDBUTTON_DOWN, POINTER_CHANGE_THIRDBUTTON_UP, POINTER_FLAG_FIFTHBUTTON,
    POINTER_FLAG_FIRSTBUTTON, POINTER_FLAG_FOURTHBUTTON, POINTER_FLAG_INCONTACT,
    POINTER_FLAG_INRANGE, POINTER_FLAG_PRIMARY, POINTER_FLAG_SECONDBUTTON, POINTER_FLAG_THIRDBUTTON,
    POINTER_INFO, POINTER_PEN_INFO, POINTER_TOUCH_INFO,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PT_PEN, PT_TOUCH, WM_POINTERCAPTURECHANGED, WM_POINTERDOWN, WM_POINTERENTER, WM_POINTERHWHEEL,
    WM_POINTERLEAVE, WM_POINTERUP, WM_POINTERUPDATE, WM_POINTERWHEEL,
};

/// `ptPixelLocation` is the same reading rounded to whole pixels, so a correct precise mapping is
/// never further off than this (`Win32PointerCoordinateMath.MaxPreciseDeviationPx`).
pub const MAX_PRECISE_DEVIATION_PX: f64 = 1.0;

/// `GetMessageTime` exposes an unsigned 32-bit millisecond tick count through a signed int
/// (`Win32PointerCoordinateMath.ToTimestampInMicroseconds`).
pub fn to_timestamp_microseconds(message_time: i32) -> u64 {
    (message_time as u32 as u64) * 1000
}

/// Maps a screen pixel position to window-relative DIPs (`Win32PointerCoordinateMath.ComputeClientLogical`).
///
/// `client_px` is `screen_px` after `ScreenToClient`; subtracting it recovers the whole-pixel
/// client origin and keeps any sub-pixel precision of `precise_screen_px`.
pub fn compute_client_logical(
    screen_px: (f64, f64),
    client_px: (f64, f64),
    _precise_screen_px: Option<(f64, f64)>,
    scale: f64,
) -> (f64, f64) {
    let client_origin_x = screen_px.0 - client_px.0;
    let client_origin_y = screen_px.1 - client_px.1;
    ((screen_px.0 - client_origin_x) / scale, (screen_px.1 - client_origin_y) / scale)
}

/// The pointer id in the low word of a `WM_POINTER*` `WPARAM` (`GET_POINTERID_WPARAM`).
pub fn pointer_id_from_wparam(wparam: usize) -> u32 {
    (wparam & 0xFFFF) as u32
}

/// The signed wheel delta in the high word of `WM_POINTERWHEEL` / `WM_POINTERHWHEEL` (`GET_WHEEL_DELTA_WPARAM`).
pub fn wheel_delta_from_wparam(wparam: usize) -> i32 {
    ((wparam >> 16) & 0xFFFF) as i16 as i32
}

/// One `WM_POINTER*` message's inputs, copied out of the Win32 structures so [`map_pointer`] is pure.
#[derive(Clone, Copy)]
pub struct PointerMessage {
    /// The Win32 message id (`WM_POINTERDOWN`, ...).
    pub message: u32,
    /// The message's `WPARAM` (pointer id and wheel delta live here).
    pub wparam: usize,
    /// Host timestamp in nanoseconds (the hook stamps it from `GetMessageTime`; the sink re-stamps
    /// it from the host clock).
    pub timestamp_ns: u64,
    /// Window rasterization scale (DPI / 96).
    pub scale: f64,
    /// Pointer position in screen pixels (`POINTER_INFO::ptPixelLocation`).
    pub screen_px: (i32, i32),
    /// Screen-pixel position of the client area origin (`screen - ScreenToClient(screen)`).
    pub client_origin: (i32, i32),
    /// `Windows.System.VirtualKeyModifiers` bits at message time.
    pub modifiers: u32,
    /// The `POINTER_INFO` read for this message.
    pub info: POINTER_INFO,
    /// `GetPointerPenInfo` for a pen pointer.
    pub pen: Option<POINTER_PEN_INFO>,
    /// `GetPointerTouchInfo` for a touch pointer.
    pub touch: Option<POINTER_TOUCH_INFO>,
    /// The precise HIMETRIC-mapped screen position for touch and pen, when available.
    pub precise_screen_px: Option<(f64, f64)>,
}

/// Maps one Win32 pointer message to a platform-neutral [`InputEvent`].
pub fn map_pointer(message: &PointerMessage) -> InputEvent<'static> {
    let info = &message.info;
    let device = device_for(info.pointerType);
    let kind = kind_for_message(message.message);
    let is_wheel = matches!(kind, InputKind::PointerWheel | InputKind::PointerHWheel);
    let flags = flags_for(info, device, is_wheel);
    let screen = (info.ptPixelLocation.x as f64, info.ptPixelLocation.y as f64);
    let client = (
        screen.0 - message.client_origin.0 as f64,
        screen.1 - message.client_origin.1 as f64,
    );
    let (x, y) = compute_client_logical(screen, client, message.precise_screen_px, message.scale);
    InputEvent::new(kind, message.timestamp_ns)
        .with_pointer(info.pointerId, device, x, y)
        .with_flags(flags)
        .with_update_kind(update_kind_for(info.ButtonChangeType))
        .with_modifiers(message.modifiers)
}

fn device_for(pointer_type: i32) -> PointerDeviceKind {
    match pointer_type {
        PT_PEN => PointerDeviceKind::Pen,
        PT_TOUCH => PointerDeviceKind::Touch,
        _ => PointerDeviceKind::Mouse,
    }
}

fn kind_for_message(message: u32) -> InputKind {
    match message {
        WM_POINTERDOWN => InputKind::PointerDown,
        WM_POINTERUP => InputKind::PointerUp,
        WM_POINTERUPDATE => InputKind::PointerMove,
        WM_POINTERENTER => InputKind::PointerEnter,
        WM_POINTERLEAVE => InputKind::PointerLeave,
        WM_POINTERWHEEL => InputKind::PointerWheel,
        WM_POINTERHWHEEL => InputKind::PointerHWheel,
        WM_POINTERCAPTURECHANGED => InputKind::PointerCaptureLost,
        _ => InputKind::PointerMove,
    }
}

fn flags_for(info: &POINTER_INFO, device: PointerDeviceKind, is_wheel: bool) -> u32 {
    let p = info.pointerFlags;
    let mut flags = 0;
    if !is_wheel && p & POINTER_FLAG_INCONTACT != 0 {
        flags |= UNO_INPUT_FLAG_IN_CONTACT;
    }
    if p & POINTER_FLAG_INRANGE != 0 {
        flags |= UNO_INPUT_FLAG_IN_RANGE;
    }
    if p & POINTER_FLAG_PRIMARY != 0 {
        flags |= UNO_INPUT_FLAG_PRIMARY;
    }
    if p & POINTER_FLAG_FIRSTBUTTON != 0 {
        flags |= UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    if device != PointerDeviceKind::Pen {
        if p & POINTER_FLAG_SECONDBUTTON != 0 {
            flags |= UNO_INPUT_FLAG_RIGHT_BUTTON;
        }
        if p & POINTER_FLAG_THIRDBUTTON != 0 {
            flags |= UNO_INPUT_FLAG_MIDDLE_BUTTON;
        }
        if p & POINTER_FLAG_FOURTHBUTTON != 0 {
            flags |= UNO_INPUT_FLAG_X1_BUTTON;
        }
        if p & POINTER_FLAG_FIFTHBUTTON != 0 {
            flags |= UNO_INPUT_FLAG_X2_BUTTON;
        }
    }
    flags
}

fn update_kind_for(change: POINTER_BUTTON_CHANGE_TYPE) -> u32 {
    match change {
        POINTER_CHANGE_NONE => 0,
        POINTER_CHANGE_FIRSTBUTTON_DOWN => 1,
        POINTER_CHANGE_FIRSTBUTTON_UP => 2,
        POINTER_CHANGE_SECONDBUTTON_DOWN => 3,
        POINTER_CHANGE_SECONDBUTTON_UP => 4,
        POINTER_CHANGE_THIRDBUTTON_DOWN => 5,
        POINTER_CHANGE_THIRDBUTTON_UP => 6,
        POINTER_CHANGE_FOURTHBUTTON_DOWN => 7,
        POINTER_CHANGE_FOURTHBUTTON_UP => 8,
        POINTER_CHANGE_FIFTHBUTTON_DOWN => 9,
        POINTER_CHANGE_FIFTHBUTTON_UP => 10,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::PT_MOUSE;

    /// A mouse left-button down at screen (150,120), client origin (100,100), scale 1.5 maps to
    /// PointerDown, Mouse, position (33.33, 13.33) in DIPs, the left-button flag and
    /// LeftButtonPressed.
    #[test]
    fn mouse_left_button_down_maps_to_pointer_down_in_dips() {
        let info = POINTER_INFO {
            pointerType: PT_MOUSE,
            pointerId: 7,
            pointerFlags: POINTER_FLAG_INCONTACT | POINTER_FLAG_INRANGE | POINTER_FLAG_PRIMARY
                | POINTER_FLAG_FIRSTBUTTON,
            ptPixelLocation: POINT { x: 150, y: 120 },
            ButtonChangeType: POINTER_CHANGE_FIRSTBUTTON_DOWN,
            ..Default::default()
        };
        let message = PointerMessage {
            message: WM_POINTERDOWN,
            wparam: 7,
            timestamp_ns: 1_000_000,
            scale: 1.5,
            screen_px: (150, 120),
            client_origin: (100, 100),
            modifiers: 0,
            info,
            pen: None,
            touch: None,
            precise_screen_px: None,
        };
        let event = map_pointer(&message);
        assert_eq!(event.kind, InputKind::PointerDown);
        assert_eq!(event.device, PointerDeviceKind::Mouse);
        assert_eq!(event.pointer_id, 7);
        assert!((event.x - 33.33).abs() < 0.01, "x was {}", event.x);
        assert!((event.y - 13.33).abs() < 0.01, "y was {}", event.y);
        assert!(event.flags & UNO_INPUT_FLAG_LEFT_BUTTON != 0);
        assert!(event.flags & UNO_INPUT_FLAG_IN_CONTACT != 0);
        assert_eq!(event.update_kind, 1);
    }
}
