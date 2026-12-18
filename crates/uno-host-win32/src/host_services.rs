//! Win32 `HostServices` table: cursor, pointer capture, frame request and system hover time
//! (ABI-05, TREE-04).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Devices/Input/Win32WindowWrapper.Pointers.cs
//!     (cursor shape table, SetCapture/ReleaseCapture)
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTipService_Partial.h:18 (hover time)
//!
//! The table is installed on the UI thread at host start-up and cleared on exit. `set_ime_state`
//! drives the IMM32 IME through [`crate::ime::apply_state`] (plan 05-16, D-05). Cursor and
//! capture requests are remembered per window so the hook can apply the cursor on
//! `WM_SETCURSOR` and so the decision logic is testable without a window.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;

use uno_host::services::{
    HOST_SERVICES_ABI_VERSION, HOST_SERVICES_V1_SIZE, HostServices, ServicesError,
};
use windows_sys::core::PCWSTR;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HTCLIENT, IDC_APPSTARTING, IDC_ARROW, IDC_CROSS, IDC_HAND, IDC_HELP, IDC_IBEAM, IDC_NO,
    IDC_PERSON, IDC_PIN, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE,
    IDC_UPARROW, IDC_WAIT, SPI_GETMOUSEHOVERTIME, SystemParametersInfoW,
};

thread_local! {
    static CURSOR_REQUESTS: RefCell<HashMap<u64, u32>> = RefCell::new(HashMap::new());
    static CAPTURED_WINDOW: Cell<u64> = const { Cell::new(0) };
}

/// Maps an `InputSystemCursorShape` value to the Win32 `IDC_*` cursor id (Uno
/// `Win32WindowWrapper.Pointers.cs:46-72`; an unknown shape falls back to the arrow).
pub fn cursor_id_for_shape(shape: u32) -> PCWSTR {
    match shape {
        0 => IDC_ARROW,       // Arrow
        1 => IDC_CROSS,       // Cross
        3 => IDC_HAND,        // Hand
        4 => IDC_HELP,        // Help
        5 => IDC_IBEAM,       // IBeam
        6 => IDC_SIZEALL,     // SizeAll
        7 => IDC_SIZENESW,    // SizeNortheastSouthwest
        8 => IDC_SIZENS,      // SizeNorthSouth
        9 => IDC_SIZENWSE,    // SizeNorthwestSoutheast
        10 => IDC_SIZEWE,     // SizeWestEast
        11 => IDC_NO,         // UniversalNo
        12 => IDC_UPARROW,    // UpArrow
        13 => IDC_WAIT,       // Wait
        14 => IDC_PIN,        // Pin
        15 => IDC_PERSON,     // Person
        16 => IDC_APPSTARTING, // AppStarting
        _ => IDC_ARROW,
    }
}

/// What to do with a `WM_SETCURSOR` message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorDecision {
    /// Whether the hook reports the message handled.
    pub handled: bool,
    /// The cursor id to load and set when handled.
    pub cursor: Option<PCWSTR>,
}

/// Records the cursor the core requested for `window`.
pub fn set_requested_cursor(window: u64, shape: u32) {
    CURSOR_REQUESTS.with(|requests| {
        requests.borrow_mut().insert(window, shape);
    });
}

/// The cursor shape last requested for `window`.
pub fn requested_cursor(window: u64) -> Option<u32> {
    CURSOR_REQUESTS.with(|requests| requests.borrow().get(&window).copied())
}

/// Decides whether the hook handles `WM_SETCURSOR` for `window` at `hit_test`: only in the
/// client area (`HTCLIENT`) and only when the core requested a cursor for the window.
pub fn decide_set_cursor(window: u64, hit_test: u32) -> CursorDecision {
    if hit_test == HTCLIENT
        && let Some(shape) = requested_cursor(window)
    {
        return CursorDecision {
            handled: true,
            cursor: Some(cursor_id_for_shape(shape)),
        };
    }
    CursorDecision {
        handled: false,
        cursor: None,
    }
}

/// The Win32 action a capture request produces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureAction {
    /// Call `SetCapture`.
    Acquire,
    /// Call `ReleaseCapture`.
    Release,
}

/// Returns the Win32 action needed for `capture`, or `None` when nothing changes.
pub fn capture_transition(was_captured: bool, capture: bool) -> Option<CaptureAction> {
    match (was_captured, capture) {
        (false, true) => Some(CaptureAction::Acquire),
        (true, false) => Some(CaptureAction::Release),
        _ => None,
    }
}

/// Clears the tracked capture when Win32 reports `WM_POINTERCAPTURECHANGED` (T-05-23).
pub fn note_capture_lost(window: u64) {
    CAPTURED_WINDOW.with(|captured| {
        if captured.get() == window {
            captured.set(0);
        }
    });
}

/// Releases the capture this host holds at exit, if any (T-05-23).
pub fn release_capture_at_exit() {
    let captured = CAPTURED_WINDOW.with(Cell::get);
    if captured != 0 {
        // SAFETY: ReleaseCapture takes no arguments and releases this thread's capture.
        unsafe {
            ReleaseCapture();
        }
        CAPTURED_WINDOW.with(|cell| cell.set(0));
    }
}

extern "C" fn on_set_cursor(_ctx: *mut c_void, window: u64, shape: u32) {
    set_requested_cursor(window, shape);
}

extern "C" fn on_pointer_capture(_ctx: *mut c_void, window: u64, _pointer_id: u32, capture: u32) {
    let captured = CAPTURED_WINDOW.with(Cell::get);
    let was_captured = captured != 0 && captured == window;
    if let Some(action) = capture_transition(was_captured, capture != 0) {
        match action {
            CaptureAction::Acquire => {
                // SAFETY: window is the host's live HWND token.
                unsafe {
                    SetCapture(window as HWND);
                }
                CAPTURED_WINDOW.with(|cell| cell.set(window));
            }
            CaptureAction::Release => {
                // SAFETY: ReleaseCapture takes no arguments and releases this thread's capture.
                unsafe {
                    ReleaseCapture();
                }
                CAPTURED_WINDOW.with(|cell| cell.set(0));
            }
        }
    }
}

/// `HostServices::set_ime_state` entry (D-05): applies the focused element's IME state to the
/// window, converting the caret rectangle from DIPs to client pixels at the window's DPI.
#[allow(clippy::too_many_arguments)]
extern "C" fn on_set_ime_state(
    _ctx: *mut c_void,
    window: u64,
    enabled: u32,
    caret_x: f64,
    caret_y: f64,
    caret_width: f64,
    caret_height: f64,
    input_scope: u32,
) {
    let hwnd = window as HWND;
    // SAFETY: GetDpiForWindow takes a live window handle; a null handle returns 0.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let scale = if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 };
    // SAFETY: window is the host's live HWND token on this UI thread (0 when there is none).
    unsafe {
        crate::ime::apply_state(
            hwnd,
            enabled != 0,
            (caret_x, caret_y, caret_width, caret_height),
            input_scope,
            scale,
        );
    }
}

extern "C" fn on_get_hover_time_ms(_ctx: *mut c_void) -> u32 {
    let mut ms: u32 = 0;
    // SAFETY: ms is a valid out buffer for SPI_GETMOUSEHOVERTIME (a UINT).
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETMOUSEHOVERTIME,
            0,
            (&mut ms as *mut u32).cast(),
            0,
        )
    };
    if ok != 0 { ms } else { 0 }
}

/// Builds the Win32 `HostServices` table. `request_frame` is the host's existing redraw callback.
pub fn table(request_frame: extern "C" fn(*mut c_void, u64)) -> HostServices {
    HostServices {
        size: HOST_SERVICES_V1_SIZE,
        abi_version: HOST_SERVICES_ABI_VERSION,
        ctx: std::ptr::null_mut(),
        request_frame: Some(request_frame),
        set_cursor: Some(on_set_cursor),
        set_pointer_capture: Some(on_pointer_capture),
        set_ime_state: Some(on_set_ime_state),
        get_hover_time_ms: Some(on_get_hover_time_ms),
    }
}

/// Installs the Win32 `HostServices` table on the calling (UI) thread.
pub fn install(request_frame: extern "C" fn(*mut c_void, u64)) -> Result<(), ServicesError> {
    uno_host::services::install(table(request_frame))
}

/// Clears the installed table and the per-window cursor and capture state.
pub fn uninstall() {
    uno_host::services::uninstall();
    CURSOR_REQUESTS.with(|requests| requests.borrow_mut().clear());
    CAPTURED_WINDOW.with(|captured| captured.set(0));
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{HTCAPTION, IDC_HAND, IDC_IBEAM};

    extern "C" fn noop_frame(_: *mut c_void, _: u64) {}

    #[test]
    fn cursor_shape_hand_maps_to_idc_hand() {
        assert_eq!(cursor_id_for_shape(3), IDC_HAND);
        assert_eq!(cursor_id_for_shape(5), IDC_IBEAM);
        assert_eq!(cursor_id_for_shape(0), IDC_ARROW);
        assert_eq!(cursor_id_for_shape(999), IDC_ARROW);
    }

    #[test]
    fn cursor_request_is_applied_in_client_area_and_forwarded_outside() {
        let window = 0x1234;
        set_requested_cursor(window, 3);
        assert_eq!(requested_cursor(window), Some(3));
        assert_eq!(
            decide_set_cursor(window, HTCLIENT),
            CursorDecision {
                handled: true,
                cursor: Some(IDC_HAND),
            }
        );
        assert_eq!(
            decide_set_cursor(window, HTCAPTION),
            CursorDecision {
                handled: false,
                cursor: None,
            }
        );
        assert_eq!(
            decide_set_cursor(window + 1, HTCLIENT),
            CursorDecision {
                handled: false,
                cursor: None,
            }
        );
        uninstall();
    }

    #[test]
    fn capture_request_one_then_zero_acquires_then_releases_once() {
        assert_eq!(capture_transition(false, true), Some(CaptureAction::Acquire));
        assert_eq!(capture_transition(true, true), None);
        assert_eq!(capture_transition(true, false), Some(CaptureAction::Release));
        assert_eq!(capture_transition(false, false), None);
    }

    #[test]
    fn table_carries_every_entry_including_ime() {
        let services = table(noop_frame);
        assert_eq!(services.size, HOST_SERVICES_V1_SIZE);
        assert_eq!(services.abi_version, HOST_SERVICES_ABI_VERSION);
        assert!(services.request_frame.is_some());
        assert!(services.set_cursor.is_some());
        assert!(services.set_pointer_capture.is_some());
        assert!(services.set_ime_state.is_some());
        assert!(services.get_hover_time_ms.is_some());
        assert_eq!(install(noop_frame), Ok(()));
        uninstall();
    }
}
