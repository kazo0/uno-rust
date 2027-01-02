//! Browser input boundary (10-04, T-10-10): DOM pointer, wheel, key and window packets crossing
//! from `apps/catalog/web/input.js`, validated here and routed once through `window_input`.
//!
//! Port of (the host side of a DOM input source):
//!   uno@2644c82a6f src/Uno.UI.Runtime.Skia.WebAssembly.Browser/Input/BrowserPointerInputSource.cs
//!   uno@2644c82a6f src/Uno.UI.Runtime.Skia.WebAssembly.Browser/Input/BrowserKeyboardInputSource.cs
//!
//! `input.js` normalizes DOM coordinates through the host element's rect into window DIPs and
//! sends raw DOM fields (`buttons`, `button`, `pressure`, `deltaY`, `deltaMode`, ...). Every field
//! is checked here before a core event exists, so a malformed packet changes no state. A valid
//! packet becomes one [`InputEvent`] routed through `window_input`.
//!
//! The core's host callbacks (`HostServices`) only record state on this single thread: capture
//! requests queue for the page ([`take_capture`]), the cursor shape and frame requests are read
//! after the call. The browser build links no JS import (10-01 design).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ffi::c_void;

use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_BARREL, UNO_INPUT_FLAG_ERASER, UNO_INPUT_FLAG_IN_CONTACT,
    UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_KEY_MENU, UNO_INPUT_FLAG_KEY_WAS_DOWN, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_MIDDLE_BUTTON, UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON, UNO_INPUT_FLAG_X1_BUTTON,
    UNO_INPUT_FLAG_X2_BUTTON,
};
use uno_host::services::{DisplayInfo, HOST_SERVICES_ABI_VERSION, HOST_SERVICES_SIZE, HostServices};

use crate::{BrowserHost, HostError, SIGNAL_FRAME, raise_signals};

/// [`PointerPacket::state`] bit: the DOM pointer is primary.
pub const STATE_PRIMARY: u32 = 1 << 16;
/// DOM `buttons` bits: left/contact 1, right/barrel 2, middle 4, back 8, forward 16, eraser 32.
const DOM_BUTTONS: u32 = 0x3F;
/// Largest |coordinate| in DIPs. Captured drags leave the window, so negative and past-size
/// values are valid; anything this far out is not a real pointer.
const MAX_COORD: f64 = 1_000_000.0;
/// Largest |wheel delta| accepted from the DOM in any delta mode.
const MAX_WHEEL: f64 = 100_000.0;
/// Win32 wheel units per DOM pixel: Chrome reports 100 px per notch, Win32 120 units.
// ponytail: fixed notch calibration; per-browser scale if Firefox/Safari pixel deltas differ.
const WHEEL_UNITS_PER_PIXEL: f64 = 1.2;
/// Win32 wheel units per DOM line (one notch = 3 lines = 120 units).
const WHEEL_UNITS_PER_LINE: f64 = 40.0;
/// Win32 wheel units per DOM page.
const WHEEL_UNITS_PER_PAGE: f64 = 360.0;
/// Pending capture requests kept for the page; the core makes at most a few per event.
const MAX_CAPTURE_QUEUE: usize = 64;

/// Why a packet was refused at the boundary. A refused packet changes no state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    /// An unknown or out-of-place event kind.
    Kind(u32),
    /// An unknown pointer device.
    Device(u32),
    /// A pointer id past `i32::MAX`.
    PointerId,
    /// A NaN, infinite or out-of-range numeric field.
    Field(&'static str),
    /// Unknown DOM button bits or button index.
    Buttons,
    /// Unknown modifier bits.
    Modifiers,
    /// An unknown wheel delta mode.
    DeltaMode(u32),
    /// A key code outside `VirtualKey` 1..=255.
    Key(u32),
    /// A timestamp that is not finite, nonnegative milliseconds.
    Time,
}

/// One DOM pointer or wheel packet, as `input.js` sends it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointerPacket {
    /// `UNO_INPUT_POINTER_*` kind (1..=9).
    pub kind: u32,
    /// DOM `pointerId`.
    pub pointer_id: u32,
    /// 0 touch, 1 pen, 2 mouse.
    pub device: u32,
    /// Window DIPs.
    pub x: f64,
    /// Window DIPs.
    pub y: f64,
    /// DOM `buttons` bits plus [`STATE_PRIMARY`].
    pub state: u32,
    /// DOM `button` (`-1` none).
    pub button: i32,
    /// `VirtualKeyModifiers` bits.
    pub modifiers: u32,
    /// DOM `pressure`.
    pub pressure: f64,
    /// DOM `tiltX`.
    pub tilt_x: f64,
    /// DOM `tiltY`.
    pub tilt_y: f64,
    /// DOM `twist`.
    pub twist: f64,
    /// DOM `width`.
    pub contact_width: f64,
    /// DOM `height`.
    pub contact_height: f64,
    /// DOM `deltaY` (wheel) or `deltaX` (hwheel).
    pub wheel: f64,
    /// DOM `deltaMode`.
    pub delta_mode: u32,
}

fn field(name: &'static str, value: f64, min: f64, max: f64) -> Result<f64, Reject> {
    if value.is_finite() && value >= min && value <= max { Ok(value) } else { Err(Reject::Field(name)) }
}

/// The Win32 wheel delta for a DOM delta: vertical deltas flip sign (DOM down is positive,
/// `WM_MOUSEWHEEL` up is positive); horizontal deltas keep it (both scroll right when positive).
fn wheel_units(kind: InputKind, delta: f64, mode: u32) -> Result<i32, Reject> {
    let delta = field("wheel", delta, -MAX_WHEEL, MAX_WHEEL)?;
    let per = match mode {
        0 => WHEEL_UNITS_PER_PIXEL,
        1 => WHEEL_UNITS_PER_LINE,
        2 => WHEEL_UNITS_PER_PAGE,
        other => return Err(Reject::DeltaMode(other)),
    };
    let units = (delta * per).round() as i32; // |delta * per| <= 3.6e7 fits.
    Ok(if kind == InputKind::PointerWheel { -units } else { units })
}

/// `PointerUpdateKind` for a press or release of DOM `button` (0 left, 1 middle, 2 right,
/// 3 back, 4 forward, 5 pen eraser).
fn update_kind(kind: InputKind, button: i32) -> u32 {
    let pressed = match button {
        0 | 5 => 1,
        2 => 3,
        1 => 5,
        3 => 7,
        4 => 9,
        _ => return 0,
    };
    match kind {
        InputKind::PointerDown => pressed,
        InputKind::PointerUp => pressed + 1,
        _ => 0,
    }
}

/// Builds the core event for a pointer packet, or refuses it.
pub fn pointer_event(packet: &PointerPacket, timestamp_ns: u64) -> Result<InputEvent<'static>, Reject> {
    let kind = match InputKind::from_u32(packet.kind) {
        Some(kind @ (InputKind::PointerEnter
        | InputKind::PointerLeave
        | InputKind::PointerMove
        | InputKind::PointerDown
        | InputKind::PointerUp
        | InputKind::PointerWheel
        | InputKind::PointerHWheel
        | InputKind::PointerCancel
        | InputKind::PointerCaptureLost)) => kind,
        _ => return Err(Reject::Kind(packet.kind)),
    };
    let device = PointerDeviceKind::from_u32(packet.device).ok_or(Reject::Device(packet.device))?;
    if packet.pointer_id > i32::MAX as u32 {
        return Err(Reject::PointerId);
    }
    let x = field("x", packet.x, -MAX_COORD, MAX_COORD)?;
    let y = field("y", packet.y, -MAX_COORD, MAX_COORD)?;
    let pressure = field("pressure", packet.pressure, 0.0, 1.0)?;
    let tilt_x = field("tilt_x", packet.tilt_x, -90.0, 90.0)?;
    let tilt_y = field("tilt_y", packet.tilt_y, -90.0, 90.0)?;
    let twist = field("twist", packet.twist, 0.0, 359.999)?;
    let contact_width = field("contact_width", packet.contact_width, 0.0, MAX_COORD)?;
    let contact_height = field("contact_height", packet.contact_height, 0.0, MAX_COORD)?;
    if packet.state & !(DOM_BUTTONS | STATE_PRIMARY) != 0 || !(-1..=5).contains(&packet.button) {
        return Err(Reject::Buttons);
    }
    if packet.modifiers > 0xF {
        return Err(Reject::Modifiers);
    }
    let is_wheel = matches!(kind, InputKind::PointerWheel | InputKind::PointerHWheel);
    let wheel_delta = if is_wheel { wheel_units(kind, packet.wheel, packet.delta_mode)? } else { 0 };

    let buttons = packet.state & DOM_BUTTONS;
    let mut flags = 0;
    if !matches!(kind, InputKind::PointerLeave | InputKind::PointerCancel | InputKind::PointerCaptureLost) {
        flags |= UNO_INPUT_FLAG_IN_RANGE;
    }
    if packet.state & STATE_PRIMARY != 0 {
        flags |= UNO_INPUT_FLAG_PRIMARY;
    }
    match device {
        PointerDeviceKind::Mouse => {
            for (bit, flag) in [
                (1, UNO_INPUT_FLAG_LEFT_BUTTON),
                (2, UNO_INPUT_FLAG_RIGHT_BUTTON),
                (4, UNO_INPUT_FLAG_MIDDLE_BUTTON),
                (8, UNO_INPUT_FLAG_X1_BUTTON),
                (16, UNO_INPUT_FLAG_X2_BUTTON),
            ] {
                if buttons & bit != 0 {
                    flags |= flag;
                }
            }
            if buttons != 0 && !is_wheel {
                flags |= UNO_INPUT_FLAG_IN_CONTACT;
            }
        }
        PointerDeviceKind::Pen | PointerDeviceKind::Touch => {
            if buttons & (1 | 32) != 0 && !is_wheel {
                flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
            }
            if device == PointerDeviceKind::Pen {
                if buttons & 2 != 0 {
                    flags |= UNO_INPUT_FLAG_BARREL;
                }
                if buttons & 32 != 0 {
                    flags |= UNO_INPUT_FLAG_ERASER;
                }
            }
        }
    }
    let event = InputEvent::new(kind, timestamp_ns)
        .with_pointer(packet.pointer_id, device, x, y)
        .with_flags(flags)
        .with_update_kind(update_kind(kind, packet.button))
        .with_modifiers(packet.modifiers)
        .with_pressure(pressure as f32)
        .with_tilt(tilt_x as f32, tilt_y as f32)
        .with_twist(twist as f32)
        .with_contact_size(contact_width, contact_height)
        .with_wheel_delta(wheel_delta);
    event.validate().map_err(|_| Reject::Field("event"))?;
    Ok(event)
}

/// Builds the core event for a key packet: `kind` is `KeyDown` or `KeyUp`, `key` a
/// `VirtualKey` (1..=255), `repeat` 1 for an auto-repeated key down.
pub fn key_event(kind: u32, key: u32, modifiers: u32, repeat: u32, timestamp_ns: u64) -> Result<InputEvent<'static>, Reject> {
    let kind = match InputKind::from_u32(kind) {
        Some(kind @ (InputKind::KeyDown | InputKind::KeyUp)) => kind,
        _ => return Err(Reject::Kind(kind)),
    };
    if !(1..=255).contains(&key) {
        return Err(Reject::Key(key));
    }
    if modifiers > 0xF {
        return Err(Reject::Modifiers);
    }
    if repeat > 1 {
        return Err(Reject::Field("repeat"));
    }
    let mut flags = 0;
    if repeat == 1 {
        flags |= UNO_INPUT_FLAG_KEY_WAS_DOWN;
    }
    if modifiers & 2 != 0 {
        flags |= UNO_INPUT_FLAG_KEY_MENU;
    }
    Ok(InputEvent::new(kind, timestamp_ns).with_key(key, 0, 1).with_modifiers(modifiers).with_flags(flags))
}

/// Builds an `Activated` / `Deactivated` event (window focus and blur).
pub fn window_event(kind: u32, timestamp_ns: u64) -> Result<InputEvent<'static>, Reject> {
    match InputKind::from_u32(kind) {
        Some(kind @ (InputKind::Activated | InputKind::Deactivated)) => Ok(InputEvent::new(kind, timestamp_ns)),
        _ => Err(Reject::Kind(kind)),
    }
}

// ---------------------------------------------------------------------------------------------
// Host services: state the page reads after each call
// ---------------------------------------------------------------------------------------------

thread_local! {
    static CAPTURES: RefCell<VecDeque<(u32, bool)>> = const { RefCell::new(VecDeque::new()) };
    static CURSOR: Cell<i32> = const { Cell::new(-1) };
    static DISPLAY: Cell<Option<DisplayInfo>> = const { Cell::new(None) };
}

/// Sets what the display service of the core answers. The screen is the canvas: the size of the real
/// screen comes with the service of phase 24 (APP-13).
pub(crate) fn set_display((width, height): (u32, u32), scale: f64) {
    DISPLAY.set(Some(DisplayInfo {
        screen_width_raw_pixels: width,
        screen_height_raw_pixels: height,
        raw_pixels_per_view_pixel: scale,
        logical_dpi: 96.0 * scale,
        current_orientation: if width >= height { 1 } else { 2 }, // Landscape, Portrait
    }));
}

extern "C" fn on_display_information(_: *mut c_void, _: u64, out: *mut DisplayInfo) -> u32 {
    let Some(info) = DISPLAY.get().filter(|_| !out.is_null()) else { return 0 };
    // SAFETY: non-null; the core passes a valid, aligned out pointer for one `DisplayInfo`.
    unsafe { *out = info };
    1
}

/// The next capture request the core made, oldest first: `(pointer_id, capture)`.
pub fn take_capture() -> Option<(u32, bool)> {
    CAPTURES.with(|queue| queue.borrow_mut().pop_front())
}

/// The cursor shape (`InputSystemCursorShape`) the core last asked for; `-1` before any.
pub fn cursor() -> i32 {
    CURSOR.with(Cell::get)
}

extern "C" fn on_request_frame(_: *mut c_void, _: u64) {
    raise_signals(SIGNAL_FRAME);
}

extern "C" fn on_set_cursor(_: *mut c_void, _: u64, shape: u32) {
    CURSOR.with(|cursor| cursor.set(i32::try_from(shape).unwrap_or(0)));
}

extern "C" fn on_set_pointer_capture(_: *mut c_void, _: u64, pointer_id: u32, capture: u32) {
    CAPTURES.with(|queue| {
        let mut queue = queue.borrow_mut();
        if queue.len() == MAX_CAPTURE_QUEUE {
            queue.pop_front();
        }
        queue.push_back((pointer_id, capture != 0));
    });
}

/// The browser `HostServices` table (versioned, current size).
pub fn services() -> HostServices {
    HostServices {
        size: HOST_SERVICES_SIZE,
        abi_version: HOST_SERVICES_ABI_VERSION,
        ctx: std::ptr::null_mut(),
        request_frame: Some(on_request_frame),
        set_cursor: Some(on_set_cursor),
        set_pointer_capture: Some(on_set_pointer_capture),
        set_ime_state: Some(on_set_ime_state),
        clipboard_get: Some(on_clipboard_get),
        clipboard_set: Some(on_clipboard_set),
        display_information: Some(on_display_information),
        ..HostServices::EMPTY
    }
}

/// Installs [`services`] on this (UI) thread and clears stale page-facing state.
pub(crate) fn install_services() {
    CAPTURES.with(|queue| queue.borrow_mut().clear());
    CURSOR.with(|cursor| cursor.set(-1));
    IME.with(|ime| ime.set(ImeState::default()));
    CLIPBOARD.with(|c| *c.borrow_mut() = None);
    // The table is built here with the current size and version, so it is always accepted.
    let _ = uno_host::services::install(services());
}

impl BrowserHost {
    /// Routes one validated event at the browser time `now_ms`; returns whether a handler
    /// handled it.
    ///
    /// The dispatcher's clock is advanced to the event's time and due work runs first (10-03
    /// carry-forward), so posted work comes before the event, and a timer an input handler starts
    /// counts from the input. Afterwards it asks for the frame that the driver owes, and for a wake
    /// when work is due.
    pub fn input(&mut self, event: &InputEvent<'_>, now_ms: f64) -> Result<bool, HostError> {
        let now = self.advance(now_ms)?;
        self.driver.drain(now)?;
        let mut event = *event;
        event.timestamp_ns = now;
        let result = self.driver.input(&event, now).map_err(|e| HostError::Input(e.to_string()))?;
        self.signal(self.driver.next(now), now);
        Ok(result.handled)
    }
}

/// The JS-facing input exports (`browser` feature). Every entry returns `1` handled, `0` not
/// handled, `-1` refused (invalid packet, bad time or no host); a refusal changes no state.
#[cfg(feature = "browser")]
pub mod exports {
    use super::{MAX_TEXT_UNITS, PointerPacket, cursor, key_event, pointer_event, take_capture, window_event};
    use crate::browser::with_host;
    use crate::ms_to_ns;

    thread_local! {
        static STATS: std::cell::Cell<[u32; 2]> = const { std::cell::Cell::new([0, 0]) };
    }

    fn count(accepted: bool) {
        STATS.with(|s| {
            let mut v = s.get();
            v[usize::from(!accepted)] = v[usize::from(!accepted)].saturating_add(1);
            s.set(v);
        });
    }

    fn route(event: Result<uno_host::input_event::InputEvent<'static>, super::Reject>, time_ms: f64) -> i32 {
        let Ok(event) = event else {
            count(false);
            return -1;
        };
        match with_host(|host| host.input(&event, time_ms)) {
            Some(Ok(handled)) => {
                count(true);
                i32::from(handled)
            }
            _ => {
                count(false);
                -1
            }
        }
    }

    /// One DOM pointer or wheel packet ([`PointerPacket`] field order).
    #[allow(clippy::too_many_arguments)]
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_input_pointer(
        kind: u32,
        pointer_id: u32,
        device: u32,
        x: f64,
        y: f64,
        state: u32,
        button: i32,
        modifiers: u32,
        pressure: f64,
        tilt_x: f64,
        tilt_y: f64,
        twist: f64,
        contact_width: f64,
        contact_height: f64,
        wheel: f64,
        delta_mode: u32,
        time_ms: f64,
    ) -> i32 {
        let packet = PointerPacket {
            kind, pointer_id, device, x, y, state, button, modifiers, pressure, tilt_x, tilt_y, twist,
            contact_width, contact_height, wheel, delta_mode,
        };
        // The timestamp is re-stamped from the clamped host clock inside `input`.
        let event = ms_to_ns(time_ms).ok_or(super::Reject::Time).and_then(|ns| pointer_event(&packet, ns));
        route(event, time_ms)
    }

    /// One key packet: `kind` KeyDown (10) / KeyUp (11), `VirtualKey`, modifiers, repeat 0/1.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_input_key(kind: u32, key: u32, modifiers: u32, repeat: u32, time_ms: f64) -> i32 {
        let event = ms_to_ns(time_ms).ok_or(super::Reject::Time).and_then(|ns| key_event(kind, key, modifiers, repeat, ns));
        route(event, time_ms)
    }

    /// Window activation: `Activated` (19) on focus, `Deactivated` (20) on blur.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_input_window(kind: u32, time_ms: f64) -> i32 {
        let event = ms_to_ns(time_ms).ok_or(super::Reject::Time).and_then(|ns| window_event(kind, ns));
        route(event, time_ms)
    }

    /// The next capture request as `pointer_id * 2 + capture`, or `-1` when none is pending.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_input_take_capture() -> f64 {
        take_capture().map_or(-1.0, |(id, capture)| f64::from(id) * 2.0 + f64::from(u8::from(capture)))
    }

    /// The cursor shape the core last asked for (`InputSystemCursorShape`), `-1` before any.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_input_cursor() -> i32 {
        cursor()
    }

    /// Boundary counters for evidence: 0 accepted, 1 refused.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_input_stat(which: u32) -> u32 {
        STATS.with(|s| s.get().get(which as usize).copied().unwrap_or(0))
    }

    thread_local! {
        /// The owned staging buffer the page writes one UTF-16 transfer into.
        static STAGING: std::cell::RefCell<Vec<u16>> = const { std::cell::RefCell::new(Vec::new()) };
        /// The text the last copy or cut wrote, until the page takes it.
        static RESULT: std::cell::RefCell<Vec<u16>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    /// Takes the staged transfer when it holds exactly `units` code units; any other staged
    /// content is scrubbed and refused.
    fn take_staged(units: u32) -> Option<Vec<u16>> {
        let mut staged = STAGING.with(|s| std::mem::take(&mut *s.borrow_mut()));
        if staged.len() == units as usize {
            Some(staged)
        } else {
            staged.fill(0);
            None
        }
    }

    /// Allocates the staging buffer for `units` UTF-16 code units (1..=[`MAX_TEXT_UNITS`]) and
    /// returns where the page writes them; null when out of range. The next `uno_input_text` or
    /// `uno_clipboard_command` copies and scrubs it.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_input_text_buffer(units: u32) -> *mut u16 {
        if units == 0 || units as usize > MAX_TEXT_UNITS {
            return std::ptr::null_mut();
        }
        STAGING.with(|s| {
            let mut s = s.borrow_mut();
            s.fill(0);
            s.clear();
            s.resize(units as usize, 0);
            s.as_mut_ptr()
        })
    }

    /// One text or composition packet of `units` staged code units ([`super::text_event`]).
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_input_text(kind: u32, units: u32, caret_start: u32, caret_len: u32, time_ms: f64) -> i32 {
        let Some(mut staged) = take_staged(units) else {
            count(false);
            return -1;
        };
        let result = with_host(|host| host.text_input(kind, &staged, caret_start, caret_len, time_ms));
        staged.fill(0);
        match result {
            Some(Ok(handled)) => {
                count(true);
                i32::from(handled)
            }
            _ => {
                count(false);
                -1
            }
        }
    }

    /// One trusted clipboard event ([`super::CLIPBOARD_COPY`], `CUT`, `PASTE`); a paste carries
    /// `units` staged code units of `text/plain`. Copy/cut: `1` when text was written (read it
    /// with `uno_clipboard_result_*`, then `uno_clipboard_clear`), `0` when nothing was. Paste:
    /// `1` once routed. `-1` refused, with no state change.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_clipboard_command(kind: u32, units: u32, time_ms: f64) -> i32 {
        let Some(mut staged) = take_staged(units) else {
            count(false);
            return -1;
        };
        let paste = (kind == super::CLIPBOARD_PASTE || units > 0).then_some(&staged[..]);
        let result = with_host(|host| host.clipboard_command(kind, paste, time_ms));
        staged.fill(0);
        match result {
            Some(Ok(written)) => {
                count(true);
                let wrote = written.is_some();
                RESULT.with(|r| {
                    let mut r = r.borrow_mut();
                    r.fill(0);
                    *r = written.map(|text| text.encode_utf16().collect()).unwrap_or_default();
                });
                i32::from(wrote || kind == super::CLIPBOARD_PASTE)
            }
            _ => {
                count(false);
                -1
            }
        }
    }

    /// Where the last copy or cut result lives (UTF-16).
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_clipboard_result_ptr() -> *const u16 {
        RESULT.with(|r| r.borrow().as_ptr())
    }

    /// Length of the last copy or cut result in code units.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_clipboard_result_len() -> u32 {
        RESULT.with(|r| r.borrow().len() as u32) // at most MAX_TEXT_UNITS
    }

    /// Scrubs the copy or cut result once the page has handed it to the DOM event.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_clipboard_clear() {
        RESULT.with(|r| {
            let mut r = r.borrow_mut();
            r.fill(0);
            r.clear();
        });
    }

    /// The IME state the core last reported: 0 enabled, 1 x, 2 y, 3 width, 4 height (window
    /// DIPs), 5 input scope, 6 generation, 7 how often it was turned off.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_ime_state(field: u32) -> f64 {
        let ime = super::ime_state();
        match field {
            0 => f64::from(u8::from(ime.enabled)),
            1 => ime.x,
            2 => ime.y,
            3 => ime.width,
            4 => ime.height,
            5 => f64::from(ime.input_scope),
            6 => f64::from(ime.generation),
            7 => f64::from(ime.offs),
            _ => -1.0,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// 10-04-2: text, composition and clipboard
// ---------------------------------------------------------------------------------------------

/// Clipboard command: copy (`Ctrl+C` in the focused control).
pub const CLIPBOARD_COPY: u32 = 1;
/// Clipboard command: cut (`Ctrl+X`).
pub const CLIPBOARD_CUT: u32 = 2;
/// Clipboard command: paste (`Ctrl+V`) of the event's `text/plain`.
pub const CLIPBOARD_PASTE: u32 = 3;
/// Largest text transfer in UTF-16 code units (1 MiB).
pub const MAX_TEXT_UNITS: usize = 512 * 1024;
const VK_C: u32 = 67;
const VK_V: u32 = 86;
const VK_X: u32 = 88;
const MODIFIER_CONTROL: u32 = 1;

/// The IME state the core last reported through `set_ime_state`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ImeState {
    /// IME on (a text control has focus).
    pub enabled: bool,
    /// Caret rectangle, window DIPs.
    pub x: f64,
    /// Caret rectangle, window DIPs.
    pub y: f64,
    /// Caret rectangle, window DIPs.
    pub width: f64,
    /// Caret rectangle, window DIPs.
    pub height: f64,
    /// `InputScopeNameValue`.
    pub input_scope: u32,
    /// Bumped on every report, so the page repositions only on change.
    pub generation: u32,
    /// Bumped on every "off". The page sees only the last report of a call, and an "off" with an "on"
    /// behind it still ends the open composition.
    pub offs: u32,
}

/// The clipboard of one trusted DOM clipboard event: `read` is the event's `text/plain` for a
/// paste, `written` what the core wrote during a copy or cut. It exists only while
/// [`BrowserHost::clipboard_command`] runs; outside it the host clipboard is empty and writes
/// are dropped, so no stale or cross-event data is ever served.
#[derive(Default)]
struct ClipboardScope {
    read: Option<String>,
    written: Option<String>,
}

thread_local! {
    static IME: Cell<ImeState> = const { Cell::new(ImeState {
        enabled: false, x: 0.0, y: 0.0, width: 0.0, height: 0.0, input_scope: 0, generation: 0, offs: 0 }) };
    static CLIPBOARD: RefCell<Option<ClipboardScope>> = const { RefCell::new(None) };
}

/// The IME state the core last reported.
pub fn ime_state() -> ImeState {
    IME.with(Cell::get)
}

#[allow(clippy::too_many_arguments)]
extern "C" fn on_set_ime_state(
    _: *mut c_void,
    _: u64,
    enabled: u32,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    input_scope: u32,
) {
    IME.with(|ime| {
        let last = ime.get();
        let generation = last.generation.wrapping_add(1);
        let offs = last.offs.wrapping_add(u32::from(enabled == 0));
        ime.set(ImeState { enabled: enabled != 0, x, y, width, height, input_scope, generation, offs });
    });
}

extern "C" fn on_clipboard_get(_: *mut c_void, sink_ctx: *mut c_void, sink: uno_host::services::StrSink) -> u32 {
    // Cloned first: no borrow is held while the core's sink runs.
    let text = CLIPBOARD.with(|c| c.borrow().as_ref().and_then(|scope| scope.read.clone()));
    match text {
        Some(text) => {
            sink(sink_ctx, text.as_ptr(), text.len());
            1
        }
        None => 0,
    }
}

extern "C" fn on_clipboard_set(_: *mut c_void, ptr: *const u8, len: usize) {
    let bytes = if ptr.is_null() || len == 0 {
        &[][..]
    } else {
        // SAFETY: only the core calls this entry, with `ptr` valid for `len` bytes for the call.
        unsafe { std::slice::from_raw_parts(ptr, len) }
    };
    let Ok(text) = std::str::from_utf8(bytes) else { return };
    CLIPBOARD.with(|c| {
        if let Some(scope) = c.borrow_mut().as_mut() {
            scope.written = Some(text.to_owned());
        }
    });
}

fn refused(reject: Reject) -> HostError {
    // Kinds and field names only: payloads never enter diagnostics.
    HostError::Input(format!("refused {reject:?}"))
}

/// Validates a text packet: `kind` is `Character`, `CompositionStart/Update/Commit/Cancel`;
/// `units` is UTF-16 (well-formed, at most [`MAX_TEXT_UNITS`]); the caret range lies within it
/// and never splits a surrogate pair. Character and commit text is nonempty; start and cancel
/// carry none. Returns the kind, the owned text and the caret.
pub fn text_event(kind: u32, units: &[u16], caret_start: u32, caret_len: u32) -> Result<(InputKind, String, u32, u32), Reject> {
    let kind = match InputKind::from_u32(kind) {
        Some(kind @ (InputKind::Character
        | InputKind::CompositionStart
        | InputKind::CompositionUpdate
        | InputKind::CompositionCommit
        | InputKind::CompositionCancel)) => kind,
        _ => return Err(Reject::Kind(kind)),
    };
    if units.len() > MAX_TEXT_UNITS {
        return Err(Reject::Field("text length"));
    }
    let text = String::from_utf16(units).map_err(|_| Reject::Field("text encoding"))?;
    match kind {
        InputKind::Character | InputKind::CompositionCommit if text.is_empty() => return Err(Reject::Field("empty text")),
        InputKind::CompositionStart | InputKind::CompositionCancel if !text.is_empty() => {
            return Err(Reject::Field("unexpected text"));
        }
        _ => {}
    }
    let end = u64::from(caret_start) + u64::from(caret_len);
    if end > units.len() as u64 {
        return Err(Reject::Field("caret"));
    }
    let splits = |at: u64| {
        let at = at as usize;
        at > 0 && at < units.len() && (0xDC00..=0xDFFF).contains(&units[at])
    };
    if splits(u64::from(caret_start)) || splits(end) {
        return Err(Reject::Field("caret"));
    }
    Ok((kind, text, caret_start, caret_len))
}

impl BrowserHost {
    /// Routes one text or composition packet ([`text_event`]) at `now_ms`; returns whether it
    /// was handled. A refused packet changes nothing.
    pub fn text_input(&mut self, kind: u32, units: &[u16], caret_start: u32, caret_len: u32, now_ms: f64) -> Result<bool, HostError> {
        let (kind, text, caret_start, caret_len) = text_event(kind, units, caret_start, caret_len).map_err(refused)?;
        let event = InputEvent::new(kind, 0).with_text(&text).with_caret(caret_start, caret_len);
        self.input(&event, now_ms)
    }

    /// Runs one trusted clipboard event as the matching `Ctrl` command in the focused control,
    /// inside a one-event clipboard scope. A paste needs the event's `text/plain` (`paste`);
    /// without it the paste is refused before the core could fall back to its own stale
    /// clipboard. Returns the text a copy or cut wrote (`None` when nothing was written).
    pub fn clipboard_command(&mut self, kind: u32, paste: Option<&[u16]>, now_ms: f64) -> Result<Option<String>, HostError> {
        let key = match kind {
            CLIPBOARD_COPY => VK_C,
            CLIPBOARD_CUT => VK_X,
            CLIPBOARD_PASTE => VK_V,
            other => return Err(refused(Reject::Kind(other))),
        };
        let read = match (kind, paste) {
            (CLIPBOARD_PASTE, Some(units)) if !units.is_empty() && units.len() <= MAX_TEXT_UNITS => {
                Some(String::from_utf16(units).map_err(|_| refused(Reject::Field("text encoding")))?)
            }
            (CLIPBOARD_PASTE, _) => return Err(refused(Reject::Field("paste text"))),
            (_, None) => None,
            (_, Some(_)) => return Err(refused(Reject::Field("unexpected text"))),
        };
        crate::ms_to_ns(now_ms).ok_or(HostError::InvalidTime(now_ms))?;
        CLIPBOARD.with(|c| *c.borrow_mut() = Some(ClipboardScope { read, written: None }));
        let mut routed = Ok(());
        for kind in [InputKind::KeyDown, InputKind::KeyUp] {
            let event = InputEvent::new(kind, 0).with_key(key, 0, 1).with_modifiers(MODIFIER_CONTROL);
            if let Err(error) = self.input(&event, now_ms) {
                routed = Err(error);
                break;
            }
        }
        let scope = CLIPBOARD.with(|c| c.borrow_mut().take());
        routed?;
        Ok(scope.and_then(|scope| scope.written).filter(|text| !text.is_empty()))
    }
}
