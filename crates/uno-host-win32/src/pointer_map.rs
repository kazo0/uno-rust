//! Pure mapping from Win32 `WM_POINTER` structures to the platform-neutral [`InputEvent`]
//! (TREE-04, D-01): message kind, device kind, window-relative DIP position, pointer flags,
//! update kind, modifiers, pen pressure/tilt/twist, touch contact rect and wheel delta.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Devices/Input/Win32WindowWrapper.Pointers.cs
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Devices/Input/Win32PointerCoordinateMath.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Input/Given_Win32PointerCoordinateMath.cs
//!
//! The mapping functions take plain copies of the Win32 structures and the client origin and
//! scale, and make no Win32 call themselves, so every rule is unit-testable without a window.
//! Coordinates follow Uno's `ToClientLogical`: screen pixels, translated to client pixels by
//! the whole-pixel origin offset, then divided by the window's rasterization scale.

use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_BARREL, UNO_INPUT_FLAG_ERASER,
    UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_INVERTED,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_MIDDLE_BUTTON, UNO_INPUT_FLAG_PRIMARY,
    UNO_INPUT_FLAG_RIGHT_BUTTON, UNO_INPUT_FLAG_X1_BUTTON, UNO_INPUT_FLAG_X2_BUTTON,
};
use windows_sys::Win32::UI::Input::Pointer::{
    POINTER_BUTTON_CHANGE_TYPE, POINTER_FLAG_CANCELED, POINTER_CHANGE_FIFTHBUTTON_DOWN, POINTER_CHANGE_FIFTHBUTTON_UP,
    POINTER_CHANGE_FIRSTBUTTON_DOWN, POINTER_CHANGE_FIRSTBUTTON_UP,
    POINTER_CHANGE_FOURTHBUTTON_DOWN, POINTER_CHANGE_FOURTHBUTTON_UP, POINTER_CHANGE_NONE,
    POINTER_CHANGE_SECONDBUTTON_DOWN, POINTER_CHANGE_SECONDBUTTON_UP,
    POINTER_CHANGE_THIRDBUTTON_DOWN, POINTER_CHANGE_THIRDBUTTON_UP, POINTER_FLAG_FIFTHBUTTON,
    POINTER_FLAG_FIRSTBUTTON, POINTER_FLAG_FOURTHBUTTON, POINTER_FLAG_INCONTACT,
    POINTER_FLAG_INRANGE, POINTER_FLAG_PRIMARY, POINTER_FLAG_SECONDBUTTON, POINTER_FLAG_THIRDBUTTON,
    POINTER_INFO, POINTER_PEN_INFO, POINTER_TOUCH_INFO,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PEN_FLAG_BARREL, PEN_FLAG_ERASER, PEN_FLAG_INVERTED, PEN_MASK_PRESSURE, PEN_MASK_ROTATION,
    PEN_MASK_TILT_X, PEN_MASK_TILT_Y, PT_PEN, PT_TOUCH, TOUCH_MASK_CONTACTAREA, TOUCH_MASK_PRESSURE,
    WM_POINTERCAPTURECHANGED, WM_POINTERDOWN, WM_POINTERENTER, WM_POINTERHWHEEL, WM_POINTERLEAVE,
    WM_POINTERUP, WM_POINTERUPDATE, WM_POINTERWHEEL,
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
/// client origin and keeps any sub-pixel precision of `precise_screen_px`. A precise position
/// disagreeing with the pixel location by more than [`MAX_PRECISE_DEVIATION_PX`] means the
/// device-to-display mapping is not what we assume (e.g. a rotated display), so the integer
/// pixel position the system resolved wins.
pub fn compute_client_logical(
    screen_px: (f64, f64),
    client_px: (f64, f64),
    precise_screen_px: Option<(f64, f64)>,
    scale: f64,
) -> (f64, f64) {
    let client_origin_x = screen_px.0 - client_px.0;
    let client_origin_y = screen_px.1 - client_px.1;
    let (x, y) = match precise_screen_px {
        Some(precise)
            if (precise.0 - screen_px.0).abs() <= MAX_PRECISE_DEVIATION_PX
                && (precise.1 - screen_px.1).abs() <= MAX_PRECISE_DEVIATION_PX =>
        {
            precise
        }
        _ => screen_px,
    };
    ((x - client_origin_x) / scale, (y - client_origin_y) / scale)
}

/// Maps a HIMETRIC digitizer position onto the display rectangle in screen pixels
/// (`Win32PointerCoordinateMath.TryMapHimetricToScreenPx`). `None` when the device rectangle is empty.
pub fn try_map_himetric_to_screen_px(
    himetric: (f64, f64),
    device_rect: (f64, f64, f64, f64),
    display_rect: (f64, f64, f64, f64),
) -> Option<(f64, f64)> {
    let (device_left, device_top, device_right, device_bottom) = device_rect;
    let device_width = device_right - device_left;
    let device_height = device_bottom - device_top;
    if device_width <= 0.0 || device_height <= 0.0 {
        return None;
    }
    let (display_left, display_top, display_right, display_bottom) = display_rect;
    Some((
        display_left
            + (himetric.0 - device_left) * (display_right - display_left) / device_width,
        display_top
            + (himetric.1 - device_top) * (display_bottom - display_top) / device_height,
    ))
}

/// The `Windows.System.VirtualKeyModifiers` bits for the modifier key states (`Shift` = 4,
/// `Control` = 1, `Menu` = 2).
pub fn modifiers_from_key_state(shift_down: bool, control_down: bool, menu_down: bool) -> u32 {
    let mut modifiers = 0;
    if shift_down {
        modifiers |= 4;
    }
    if control_down {
        modifiers |= 1;
    }
    if menu_down {
        modifiers |= 2;
    }
    modifiers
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
    /// The host itself set or released the capture, and a `WM_POINTERCAPTURECHANGED` tells only that.
    pub is_own_capture_change: bool,
}

/// Maps one Win32 pointer message to a platform-neutral [`InputEvent`].
pub fn map_pointer(message: &PointerMessage) -> InputEvent<'static> {
    let info = &message.info;
    let device = device_for(info.pointerType);
    let kind = kind_for(message, device);
    let is_wheel = matches!(kind, InputKind::PointerWheel | InputKind::PointerHWheel);
    let flags = flags_for(message, device, is_wheel);
    let screen = (info.ptPixelLocation.x as f64, info.ptPixelLocation.y as f64);
    let client = (
        screen.0 - message.client_origin.0 as f64,
        screen.1 - message.client_origin.1 as f64,
    );
    let (x, y) = compute_client_logical(screen, client, message.precise_screen_px, message.scale);
    let mut event = InputEvent::new(kind, message.timestamp_ns)
        .with_pointer(info.pointerId, device, x, y)
        .with_flags(flags)
        .with_update_kind(update_kind_for(info.ButtonChangeType))
        .with_modifiers(message.modifiers);
    if is_wheel {
        event = event.with_wheel_delta(wheel_delta_from_wparam(message.wparam));
    }
    match device {
        PointerDeviceKind::Pen => {
            if let Some(pen) = &message.pen {
                if pen.penMask & PEN_MASK_PRESSURE != 0 {
                    event = event.with_pressure(pen.pressure as f32 / 1024.0);
                }
                let tilt_x = if pen.penMask & PEN_MASK_TILT_X != 0 {
                    pen.tiltX as f32
                } else {
                    0.0
                };
                let tilt_y = if pen.penMask & PEN_MASK_TILT_Y != 0 {
                    pen.tiltY as f32
                } else {
                    0.0
                };
                event = event.with_tilt(tilt_x, tilt_y);
                if pen.penMask & PEN_MASK_ROTATION != 0 {
                    event = event.with_twist(pen.rotation as f32);
                }
            }
        }
        PointerDeviceKind::Touch => {
            if let Some(touch) = &message.touch {
                if touch.touchMask & TOUCH_MASK_PRESSURE != 0 {
                    event = event.with_pressure(touch.pressure as f32 / 1024.0);
                }
                if touch.touchMask & TOUCH_MASK_CONTACTAREA != 0 {
                    let width = (touch.rcContact.right - touch.rcContact.left) as f64
                        / message.scale;
                    let height = (touch.rcContact.bottom - touch.rcContact.top) as f64
                        / message.scale;
                    event = event.with_contact_size(width, height);
                }
            }
        }
        PointerDeviceKind::Mouse => {}
    }
    event
}

fn device_for(pointer_type: i32) -> PointerDeviceKind {
    match pointer_type {
        PT_PEN => PointerDeviceKind::Pen,
        PT_TOUCH => PointerDeviceKind::Touch,
        _ => PointerDeviceKind::Mouse,
    }
}

/// The system says in two ways that it took a finger or a pen away: with a release that has
/// `POINTER_FLAG_CANCELED`, or with a lost capture, after which typically nothing more comes of that
/// pointer, not even a release. Both are a cancel, as in WinUI (`m_bCanceled`,
/// PointerInputProcessor.cpp:395). A mouse goes on without its capture.
fn kind_for(message: &PointerMessage, device: PointerDeviceKind) -> InputKind {
    let is_taken_away = match message.message {
        WM_POINTERUP => message.info.pointerFlags & POINTER_FLAG_CANCELED != 0,
        WM_POINTERCAPTURECHANGED => !message.is_own_capture_change,
        _ => false,
    };
    if is_taken_away && device != PointerDeviceKind::Mouse {
        return InputKind::PointerCancel;
    }
    match message.message {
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

fn flags_for(message: &PointerMessage, device: PointerDeviceKind, is_wheel: bool) -> u32 {
    let p = message.info.pointerFlags;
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
    if device == PointerDeviceKind::Pen {
        let pen_flags = message.pen.map_or(0, |pen| pen.penFlags);
        if p & POINTER_FLAG_SECONDBUTTON != 0 || pen_flags & PEN_FLAG_BARREL != 0 {
            flags |= UNO_INPUT_FLAG_BARREL;
        }
        if pen_flags & PEN_FLAG_ERASER != 0 {
            flags |= UNO_INPUT_FLAG_ERASER;
        }
        if pen_flags & PEN_FLAG_INVERTED != 0 {
            flags |= UNO_INPUT_FLAG_INVERTED;
        }
    } else {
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
    use uno_host::input_event::{
        UNO_INPUT_FLAG_BARREL, UNO_INPUT_FLAG_ERASER, UNO_INPUT_FLAG_INVERTED,
    };
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        PEN_FLAG_BARREL, PEN_FLAG_ERASER, PEN_FLAG_INVERTED, PEN_MASK_PRESSURE, PEN_MASK_ROTATION,
        PEN_MASK_TILT_X, PEN_MASK_TILT_Y, PT_MOUSE, PT_PEN, PT_TOUCH, TOUCH_MASK_CONTACTAREA,
        TOUCH_MASK_PRESSURE,
    };

    const TOLERANCE: f64 = 0.01;

    fn message(message: u32, pointer_type: i32) -> PointerMessage {
        PointerMessage {
            message,
            wparam: 0,
            timestamp_ns: 1_000_000,
            scale: 1.0,
            screen_px: (150, 120),
            client_origin: (100, 100),
            modifiers: 0,
            info: POINTER_INFO {
                pointerType: pointer_type,
                pointerId: 7,
                ptPixelLocation: POINT { x: 150, y: 120 },
                ..Default::default()
            },
            pen: None,
            touch: None,
            precise_screen_px: None,
            is_own_capture_change: false,
        }
    }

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
            is_own_capture_change: false,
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

    #[test]
    fn pen_structure_maps_pressure_tilt_twist_barrel_and_device() {
        let mut m = message(WM_POINTERUPDATE, PT_PEN);
        m.info.pointerFlags = POINTER_FLAG_INCONTACT | POINTER_FLAG_INRANGE | POINTER_FLAG_FIRSTBUTTON;
        m.pen = Some(POINTER_PEN_INFO {
            pointerInfo: m.info,
            penFlags: PEN_FLAG_BARREL,
            penMask: PEN_MASK_PRESSURE | PEN_MASK_TILT_X | PEN_MASK_TILT_Y | PEN_MASK_ROTATION,
            pressure: 512,
            rotation: 90,
            tiltX: 30,
            tiltY: -10,
        });
        let event = map_pointer(&m);
        assert_eq!(event.device, PointerDeviceKind::Pen);
        assert!((event.pressure - 0.5).abs() < 0.001, "pressure {}", event.pressure);
        assert!((event.tilt_x - 30.0).abs() < 0.001, "tilt_x {}", event.tilt_x);
        assert!((event.tilt_y + 10.0).abs() < 0.001, "tilt_y {}", event.tilt_y);
        assert!((event.twist - 90.0).abs() < 0.001, "twist {}", event.twist);
        assert!(event.flags & UNO_INPUT_FLAG_BARREL != 0);
    }

    #[test]
    fn pen_inverted_and_eraser_flags_are_set() {
        let mut m = message(WM_POINTERUPDATE, PT_PEN);
        m.pen = Some(POINTER_PEN_INFO {
            pointerInfo: m.info,
            penFlags: PEN_FLAG_INVERTED | PEN_FLAG_ERASER,
            ..Default::default()
        });
        let event = map_pointer(&m);
        assert!(event.flags & UNO_INPUT_FLAG_INVERTED != 0);
        assert!(event.flags & UNO_INPUT_FLAG_ERASER != 0);
    }

    #[test]
    fn touch_contact_rect_is_scaled_to_dips() {
        let mut m = message(WM_POINTERUPDATE, PT_TOUCH);
        m.scale = 2.0;
        m.touch = Some(POINTER_TOUCH_INFO {
            pointerInfo: m.info,
            touchMask: TOUCH_MASK_CONTACTAREA | TOUCH_MASK_PRESSURE,
            rcContact: RECT {
                left: 100,
                top: 100,
                right: 120,
                bottom: 114,
            },
            pressure: 256,
            ..Default::default()
        });
        let event = map_pointer(&m);
        assert_eq!(event.device, PointerDeviceKind::Touch);
        assert!((event.contact_width - 10.0).abs() < 0.001, "width {}", event.contact_width);
        assert!((event.contact_height - 7.0).abs() < 0.001, "height {}", event.contact_height);
        assert!((event.pressure - 0.25).abs() < 0.001, "pressure {}", event.pressure);
    }

    #[test]
    fn wheel_messages_map_to_vertical_and_horizontal_wheel() {
        let mut vertical = message(WM_POINTERWHEEL, PT_MOUSE);
        vertical.wparam = (120i32 as u32 as usize) << 16;
        let event = map_pointer(&vertical);
        assert_eq!(event.kind, InputKind::PointerWheel);
        assert_eq!(event.wheel_delta, 120);

        let mut horizontal = message(WM_POINTERHWHEEL, PT_MOUSE);
        horizontal.wparam = (-120i32 as u32 as usize) << 16;
        let event = map_pointer(&horizontal);
        assert_eq!(event.kind, InputKind::PointerHWheel);
        assert_eq!(event.wheel_delta, -120);
    }

    #[test]
    fn leave_and_capture_changed_map_to_pointer_leave_and_capture_lost() {
        let leave = map_pointer(&message(WM_POINTERLEAVE, PT_MOUSE));
        assert_eq!(leave.kind, InputKind::PointerLeave);
        let lost = map_pointer(&message(WM_POINTERCAPTURECHANGED, PT_MOUSE));
        assert_eq!(lost.kind, InputKind::PointerCaptureLost);
    }

    /// A finger or a pen that the system took away is a cancel. Our own change of the capture is none,
    /// and a mouse keeps what it had.
    #[test]
    fn a_pointer_that_the_system_takes_away_is_a_cancel() {
        let flags = POINTER_FLAG_INRANGE | POINTER_FLAG_PRIMARY;
        for (what, id, pointer_flags, is_own_capture_change, touch_and_pen, mouse) in [
            ("a real loss", WM_POINTERCAPTURECHANGED, flags, false, InputKind::PointerCancel, InputKind::PointerCaptureLost),
            ("our own change", WM_POINTERCAPTURECHANGED, flags, true, InputKind::PointerCaptureLost, InputKind::PointerCaptureLost),
            ("a cancelled release", WM_POINTERUP, flags | POINTER_FLAG_CANCELED, false, InputKind::PointerCancel, InputKind::PointerUp),
            ("a release", WM_POINTERUP, flags, false, InputKind::PointerUp, InputKind::PointerUp),
            ("a movement after our own change", WM_POINTERUPDATE, flags, true, InputKind::PointerMove, InputKind::PointerMove),
        ] {
            for (pointer_type, expected) in [(PT_TOUCH, touch_and_pen), (PT_PEN, touch_and_pen), (PT_MOUSE, mouse)] {
                let mut message = message(id, pointer_type);
                message.info.pointerFlags = pointer_flags;
                message.is_own_capture_change = is_own_capture_change;
                let event = map_pointer(&message);
                assert_eq!((event.kind, event.pointer_id), (expected, 7), "{what}, pointer type {pointer_type}");
                assert!(event.validate().is_ok(), "{what}, pointer type {pointer_type}");
            }
        }
    }

    #[test]
    fn right_and_middle_button_transitions_map_to_update_kinds() {
        let mut m = message(WM_POINTERDOWN, PT_MOUSE);
        m.info.pointerFlags = POINTER_FLAG_SECONDBUTTON;
        m.info.ButtonChangeType = POINTER_CHANGE_SECONDBUTTON_DOWN;
        let event = map_pointer(&m);
        assert_eq!(event.update_kind, 3);
        assert!(event.flags & UNO_INPUT_FLAG_RIGHT_BUTTON != 0);
        m.info.pointerFlags = 0;
        m.info.ButtonChangeType = POINTER_CHANGE_SECONDBUTTON_UP;
        assert_eq!(map_pointer(&m).update_kind, 4);

        m.info.pointerFlags = POINTER_FLAG_THIRDBUTTON;
        m.info.ButtonChangeType = POINTER_CHANGE_THIRDBUTTON_DOWN;
        let event = map_pointer(&m);
        assert_eq!(event.update_kind, 5);
        assert!(event.flags & UNO_INPUT_FLAG_MIDDLE_BUTTON != 0);
        m.info.ButtonChangeType = POINTER_CHANGE_THIRDBUTTON_UP;
        assert_eq!(map_pointer(&m).update_kind, 6);
    }

    #[test]
    fn shift_and_control_key_state_bits_map_to_modifiers() {
        assert_eq!(modifiers_from_key_state(true, false, false), 4);
        assert_eq!(modifiers_from_key_state(false, true, false), 1);
        assert_eq!(modifiers_from_key_state(true, true, false), 5);
        assert_eq!(modifiers_from_key_state(false, false, true), 2);
        assert_eq!(modifiers_from_key_state(false, false, false), 0);
    }

    // Ported from uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Input/Given_Win32PointerCoordinateMath.cs

    #[test]
    fn when_message_time_then_converts_without_signed_overflow() {
        assert_eq!(to_timestamp_microseconds(2_147_483), 2_147_483_000);
        assert_eq!(to_timestamp_microseconds(2_147_484), 2_147_484_000);
        assert_eq!(to_timestamp_microseconds(-1), 4_294_967_295_000);
    }

    #[test]
    fn when_mouse_then_client_pixels_are_divided_by_scale() {
        let result = compute_client_logical((550.0, 300.0), (150.0, 200.0), None, 2.0);
        assert!((result.0 - 75.0).abs() < TOLERANCE, "x was {}", result.0);
        assert!((result.1 - 100.0).abs() < TOLERANCE, "y was {}", result.1);
    }

    #[test]
    fn when_synthetic_device_then_matches_pixel_location() {
        let screen = try_map_himetric_to_screen_px(
            (12559.0, 9613.0),
            (0.0, 0.0, 135466.0, 38100.0),
            (0.0, 0.0, 7680.0, 2160.0),
        )
        .expect("himetric mapping");
        let result = compute_client_logical((712.0, 545.0), (101.0, 200.0), Some(screen), 1.5);
        assert!((result.0 - 101.0 / 1.5).abs() < TOLERANCE, "x was {}", result.0);
        assert!((result.1 - 200.0 / 1.5).abs() < TOLERANCE, "y was {}", result.1);
    }

    #[test]
    fn when_panel_density_differs_from_scale_then_device_rects_drive_the_mapping() {
        let screen = try_map_himetric_to_screen_px(
            (14330.0, 8953.0),
            (0.0, 0.0, 28650.0, 17906.0),
            (0.0, 0.0, 2560.0, 1600.0),
        )
        .expect("himetric mapping");
        assert!((screen.0 - 1280.45).abs() < TOLERANCE, "screen x was {}", screen.0);
        assert!((screen.1 - 800.0).abs() < TOLERANCE, "screen y was {}", screen.1);
        let result = compute_client_logical((1280.0, 800.0), (1280.0, 800.0), Some(screen), 2.0);
        assert!((result.0 - 640.22).abs() < TOLERANCE, "x was {}", result.0);
        assert!((result.1 - 400.0).abs() < TOLERANCE, "y was {}", result.1);
    }

    #[test]
    fn when_display_is_left_of_primary_then_device_origin_maps_to_display_origin() {
        let screen = try_map_himetric_to_screen_px(
            (2650.0, 1325.0),
            (0.0, 0.0, 53000.0, 29800.0),
            (-1920.0, 0.0, 0.0, 1080.0),
        )
        .expect("himetric mapping");
        let result = compute_client_logical((-1824.0, 48.0), (176.0, 48.0), Some(screen), 1.0);
        assert!((result.0 - 176.0).abs() < TOLERANCE, "x was {}", result.0);
        assert!((result.1 - 48.02).abs() < TOLERANCE, "y was {}", result.1);
    }

    #[test]
    fn when_precise_is_sub_pixel_then_fraction_survives_client_translation() {
        let result = compute_client_logical(
            (1000.0, 500.0),
            (100.0, 50.0),
            Some((1000.6, 500.3)),
            1.5,
        );
        assert!((result.0 - 100.6 / 1.5).abs() < TOLERANCE, "x was {}", result.0);
        assert!((result.1 - 50.3 / 1.5).abs() < TOLERANCE, "y was {}", result.1);
    }

    #[test]
    fn when_precise_disagrees_with_pixel_location_then_pixel_location_wins() {
        let result = compute_client_logical(
            (1000.0, 500.0),
            (100.0, 50.0),
            Some((1180.0, 500.0)),
            1.0,
        );
        assert!((result.0 - 100.0).abs() < TOLERANCE, "x was {}", result.0);
        assert!((result.1 - 50.0).abs() < TOLERANCE, "y was {}", result.1);
    }

    #[test]
    fn when_device_rect_is_empty_then_mapping_fails() {
        assert!(
            try_map_himetric_to_screen_px(
                (100.0, 100.0),
                (0.0, 0.0, 0.0, 0.0),
                (0.0, 0.0, 1920.0, 1080.0),
            )
            .is_none()
        );
    }
}
