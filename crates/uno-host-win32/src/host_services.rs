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
//!
//! APP-05 (D-07) side effects:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/ApplicationMode/DataTransfer/Win32ClipboardExtension.cs
//!     (CF_UNICODETEXT get/set)
//!   uno@2644c82a6f src/Uno.WinRT/System/Launcher.skia.cs (LaunchUriAsync; ShellExecute here)
//!   uno@2644c82a6f src/Uno.WinRT/Storage/ApplicationData.skia.cs (LocalApplicationData root)
//! The OS clipboard's text, `ShellExecuteW` for `Launcher.LaunchUriAsync`, the application data
//! root `%LOCALAPPDATA%/Uno/<exe name>`, file reads under it, the primary display's size and the DPI of
//! the window.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;

use std::path::{Path, PathBuf};

use uno_host::services::{
    BytesSink, DisplayInfo, HOST_SERVICES_ABI_VERSION, HOST_SERVICES_SIZE, HostServices,
    ServicesError, StrSink,
};
use windows_sys::core::PCWSTR;
use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HTCLIENT, IDC_APPSTARTING, IDC_ARROW, IDC_CROSS, IDC_HAND, IDC_HELP, IDC_IBEAM, IDC_NO,
    IDC_PERSON, IDC_PIN, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE,
    IDC_UPARROW, IDC_WAIT, SM_CXSCREEN, SM_CYSCREEN, SPI_GETMOUSEHOVERTIME, SW_SHOWNORMAL,
    GetSystemMetrics, SystemParametersInfoW, WM_POINTERCAPTURECHANGED,
};

/// `CF_UNICODETEXT` (UTF-16 clipboard text).
const CF_UNICODETEXT: u32 = 13;

thread_local! {
    static CURSOR_REQUESTS: RefCell<HashMap<u64, u32>> = RefCell::new(HashMap::new());
    static CAPTURED_WINDOW: Cell<u64> = const { Cell::new(0) };
    /// This host changed the capture, and no other pointer message came since.
    static CHANGED_CAPTURE: Cell<bool> = const { Cell::new(false) };
    /// The window of the host, for a question about "the current view"; 0 before it exists.
    static HOST_WINDOW: Cell<u64> = const { Cell::new(0) };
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

/// Whether a pointer message tells only that this host set or released the capture. This expects such a
/// `WM_POINTERCAPTURECHANGED` before any other pointer message; that was not seen with a real finger. Should
/// it come later, the finger is cancelled. A real loss that comes that early stays a lost capture.
pub(crate) fn is_own_capture_change(message: u32) -> bool {
    if message != WM_POINTERCAPTURECHANGED {
        CHANGED_CAPTURE.set(false);
    }
    CHANGED_CAPTURE.get()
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
        CHANGED_CAPTURE.set(true);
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

/// A core-passed UTF-8 buffer as text.
fn core_str(ptr: *const u8, len: usize) -> Option<String> {
    if ptr.is_null() || len == 0 {
        return Some(String::new());
    }
    // SAFETY: only the core calls these entries; it passes `ptr` valid for `len` bytes for the
    // duration of the call.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    std::str::from_utf8(bytes).ok().map(str::to_owned)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

extern "C" fn on_clipboard_get(_ctx: *mut c_void, sink_ctx: *mut c_void, sink: StrSink) -> u32 {
    // SAFETY: the clipboard is opened and closed on this thread around the read; the handle
    // GetClipboardData returns stays owned by the clipboard and is only read while locked.
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return 0;
        }
        let mut found = 0;
        let handle = GetClipboardData(CF_UNICODETEXT);
        if !handle.is_null() {
            let data = GlobalLock(handle).cast::<u16>();
            if !data.is_null() {
                // Another process wrote the block and the system does not enforce its NUL, so
                // the scan stops at the allocation's end (06-REVIEW WR-03).
                let capacity = GlobalSize(handle) / 2;
                let mut len = 0;
                while len < capacity && *data.add(len) != 0 {
                    len += 1;
                }
                let text = String::from_utf16_lossy(std::slice::from_raw_parts(data, len));
                GlobalUnlock(handle);
                sink(sink_ctx, text.as_ptr(), text.len());
                found = 1;
            }
        }
        CloseClipboard();
        found
    }
}

extern "C" fn on_clipboard_set(_ctx: *mut c_void, ptr: *const u8, len: usize) {
    let Some(text) = core_str(ptr, len) else {
        return;
    };
    let units = wide(&text);
    // SAFETY: the clipboard is opened and closed on this thread; the moveable block is sized for
    // `units` and filled while locked, and ownership passes to the clipboard on success.
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return;
        }
        EmptyClipboard();
        if !text.is_empty() {
            let block = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
            if !block.is_null() {
                let data = GlobalLock(block).cast::<u16>();
                if !data.is_null() {
                    std::ptr::copy_nonoverlapping(units.as_ptr(), data, units.len());
                    GlobalUnlock(block);
                    if SetClipboardData(CF_UNICODETEXT, block as HANDLE).is_null() {
                        // Ownership passes to the clipboard only on success.
                        GlobalFree(block);
                    }
                } else {
                    GlobalFree(block);
                }
            }
        }
        CloseClipboard();
    }
}

extern "C" fn on_launch_uri(_ctx: *mut c_void, ptr: *const u8, len: usize) -> u32 {
    let Some(uri) = core_str(ptr, len) else {
        return 0;
    };
    // Defence in depth behind the core's `Launcher` check: `open` on a drive path or a `file:`
    // URI runs or opens local files (06-REVIEW WR-02).
    let Some((scheme, _)) = uri.split_once(':') else {
        return 0;
    };
    if scheme.len() < 2 || scheme.eq_ignore_ascii_case("file") {
        return 0;
    }
    let file = wide(&uri);
    let verb = wide("open");
    // SAFETY: both strings are NUL-terminated UTF-16 buffers alive for the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute reports success with a value greater than 32.
    u32::from(result as usize > 32)
}

/// `%LOCALAPPDATA%/Uno/<exe stem>` (Uno's Skia root is `LocalApplicationData/<publisher>/<app>`).
fn application_data_root() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    let exe = std::env::current_exe().ok()?;
    let name = exe.file_stem()?.to_owned();
    Some(Path::new(&base).join("Uno").join(name))
}

extern "C" fn on_application_data_root(_ctx: *mut c_void, sink_ctx: *mut c_void, sink: StrSink) -> u32 {
    let Some(root) = application_data_root() else {
        return 0;
    };
    let root = root.to_string_lossy().replace('\\', "/");
    sink(sink_ctx, root.as_ptr(), root.len());
    1
}

extern "C" fn on_read_file(
    _ctx: *mut c_void,
    ptr: *const u8,
    len: usize,
    sink_ctx: *mut c_void,
    sink: BytesSink,
) -> u32 {
    let (Some(path), Some(root)) = (core_str(ptr, len), application_data_root()) else {
        return 0;
    };
    // The core refused paths outside the application data folders; check the canonical path
    // again here (T-06-13).
    let (Ok(root), Ok(canonical)) = (root.canonicalize(), Path::new(&path).canonicalize()) else {
        return 0;
    };
    if !canonical.starts_with(&root) {
        return 0;
    }
    match std::fs::read(&canonical) {
        Ok(bytes) => {
            sink(sink_ctx, bytes.as_ptr(), bytes.len());
            1
        }
        Err(_) => 0,
    }
}

/// The window of the host is there.
pub(crate) fn set_host_window(window: u64) {
    HOST_WINDOW.set(window);
}

/// The display of `window`, or for 0 that of the window of the host (`GetForCurrentView`): each
/// display has its own scale. `dpi_of_window` is the question to Windows; its answer 0 means that it
/// knows no such window, and then the DPI of the system is taken.
pub(crate) fn display_info(window: u64, dpi_of_window: fn(u64) -> u32) -> DisplayInfo {
    let window = if window == 0 { HOST_WINDOW.get() } else { window };
    let window_dpi = if window == 0 { 0 } else { dpi_of_window(window) };
    // SAFETY: plain metric queries without pointers.
    let (width, height, system_dpi) =
        unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), GetDpiForSystem()) };
    let dpi = if window_dpi == 0 { system_dpi } else { window_dpi };
    let scale = f64::from(dpi.max(1)) / 96.0;
    DisplayInfo {
        screen_width_raw_pixels: width.max(0) as u32,
        screen_height_raw_pixels: height.max(0) as u32,
        raw_pixels_per_view_pixel: scale,
        logical_dpi: 96.0 * scale,
        current_orientation: if width >= height { 1 } else { 2 },
    }
}

extern "C" fn on_display_information(_ctx: *mut c_void, window: u64, out: *mut DisplayInfo) -> u32 {
    if out.is_null() {
        return 0;
    }
    // SAFETY: a query by handle; a window that is gone gives 0.
    let info = display_info(window, |window| unsafe { GetDpiForWindow(window as HWND) });
    // SAFETY: non-null; the core passes a valid, aligned out pointer for one `DisplayInfo`.
    unsafe { *out = info };
    1
}

/// Builds the Win32 `HostServices` table. `request_frame` is the host's existing redraw callback.
pub fn table(request_frame: extern "C" fn(*mut c_void, u64)) -> HostServices {
    HostServices {
        size: HOST_SERVICES_SIZE,
        abi_version: HOST_SERVICES_ABI_VERSION,
        ctx: std::ptr::null_mut(),
        request_frame: Some(request_frame),
        set_cursor: Some(on_set_cursor),
        set_pointer_capture: Some(on_pointer_capture),
        set_ime_state: Some(on_set_ime_state),
        get_hover_time_ms: Some(on_get_hover_time_ms),
        clipboard_get: Some(on_clipboard_get),
        clipboard_set: Some(on_clipboard_set),
        launcher_launch_uri: Some(on_launch_uri),
        application_data_root: Some(on_application_data_root),
        read_file: Some(on_read_file),
        display_information: Some(on_display_information),
    }
}

/// Installs the Win32 `HostServices` table on the calling (UI) thread.
pub fn install(request_frame: extern "C" fn(*mut c_void, u64)) -> Result<(), ServicesError> {
    uno_host::services::install(table(request_frame))
}

/// Clears the installed table, the window of the host and the per-window cursor and capture state.
pub fn uninstall() {
    uno_host::services::uninstall();
    CURSOR_REQUESTS.with(|requests| requests.borrow_mut().clear());
    CAPTURED_WINDOW.with(|captured| captured.set(0));
    CHANGED_CAPTURE.set(false);
    HOST_WINDOW.set(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{HTCAPTION, IDC_HAND, IDC_IBEAM, WM_POINTERUPDATE};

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

    /// `WM_POINTERCAPTURECHANGED` is our own after a change that we made, until another pointer message
    /// comes. There is no such window, so Windows changes nothing.
    #[test]
    fn a_lost_capture_is_our_own_until_the_next_pointer_message() {
        let window = 0x1234;
        let is_own = || is_own_capture_change(WM_POINTERCAPTURECHANGED);
        uninstall();
        assert!(!is_own(), "nobody changed it");
        for capture in [1, 0] {
            on_pointer_capture(std::ptr::null_mut(), window, 7, capture);
            assert!(is_own() && is_own(), "one for each finger, capture {capture}");
            assert!(!is_own_capture_change(WM_POINTERUPDATE));
            assert!(!is_own(), "the system took it, capture {capture}");
            // There is nothing to change.
            on_pointer_capture(std::ptr::null_mut(), window, 7, capture);
            assert!(!is_own(), "no change, capture {capture}");
        }
        uninstall();
    }

    #[test]
    fn table_carries_every_entry_including_ime() {
        let services = table(noop_frame);
        assert_eq!(services.size, HOST_SERVICES_SIZE);
        assert_eq!(services.abi_version, HOST_SERVICES_ABI_VERSION);
        assert!(services.request_frame.is_some());
        assert!(services.set_cursor.is_some());
        assert!(services.set_pointer_capture.is_some());
        assert!(services.set_ime_state.is_some());
        assert!(services.get_hover_time_ms.is_some());
        assert!(services.clipboard_get.is_some() && services.clipboard_set.is_some());
        assert!(services.launcher_launch_uri.is_some());
        assert!(services.application_data_root.is_some() && services.read_file.is_some());
        assert!(services.display_information.is_some());
        assert_eq!(install(noop_frame), Ok(()));
        uninstall();
    }

    #[test]
    fn the_handler_of_dpi_changed_reads_the_window() {
        assert_ne!(display_info(0, |_| 264).logical_dpi, 264.0, "the system, without a window");
        set_host_window(0x10);
        let info = display_info(0, |window| {
            assert_eq!(window, 0x10);
            264
        });
        assert_eq!(info.logical_dpi, 264.0);
        uninstall();
    }

    #[test]
    fn app_services_report_the_data_root_and_display_metrics() {
        assert_eq!(install(noop_frame), Ok(()));
        let root = uno_host::services::application_data_root().expect("root");
        assert!(root.contains("/Uno/"), "{root}");
        let info = uno_host::services::display_information(0).expect("display");
        assert!(info.screen_width_raw_pixels > 0 && info.logical_dpi >= 96.0);
        uninstall();
    }
}
