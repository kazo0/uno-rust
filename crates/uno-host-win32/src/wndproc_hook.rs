//! The `WM_POINTER` + `WM_IME_*` window hook (D-01, D-05, TREE-04, TREE-09): subclasses the
//! winit `HWND` with `SetWindowLongPtrW`, reads the pointer structures for each `WM_POINTER*`
//! message and the IMM32 composition buffers for each `WM_IME_*` message, and feeds an
//! [`InputEvent`] to a plain function-pointer sink. A `WM_IME_COMPOSITION` whose result string
//! was consumed is not forwarded, so no duplicate `WM_CHAR` characters follow; other IME
//! messages are forwarded. Messages the hook does not handle, and any message whose handling
//! panics (T-05-21), go to the previous window procedure through `CallWindowProcW`; the hook is
//! removed on `WM_NCDESTROY` (T-05-23). `WM_SETTINGCHANGE` and `WM_DISPLAYCHANGE` only raise a flag
//! each that the host drains ([`take_settings_changed`], [`take_display_changed`]).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Devices/Input/Win32WindowWrapper.Pointers.cs
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Window/Win32WindowWrapper.cs (WM_IME_*, WM_DISPLAYCHANGE)

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use uno_host::input_event::InputEvent;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows_sys::Win32::UI::Input::Pointer::{
    EnableMouseInPointer, GetPointerDeviceRects, GetPointerInfo, GetPointerPenInfo,
    GetPointerTouchInfo, GetPointerType, POINTER_INFO, POINTER_PEN_INFO, POINTER_TOUCH_INFO,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, GWLP_WNDPROC, GetMessageTime, LoadCursorW,
    POINTER_INPUT_TYPE, PT_PEN, PT_TOUCH, SetCursor, SetWindowLongPtrW, WM_IME_COMPOSITION,
    WM_DISPLAYCHANGE, WM_IME_ENDCOMPOSITION, WM_IME_SETCONTEXT, WM_IME_STARTCOMPOSITION, WM_NCDESTROY,
    WM_POINTERCAPTURECHANGED, WM_POINTERDOWN, WM_POINTERENTER, WM_POINTERHWHEEL,
    WM_POINTERLEAVE, WM_POINTERUP, WM_POINTERUPDATE, WM_POINTERWHEEL, WM_SETCURSOR,
    WM_SETTINGCHANGE, WNDPROC,
};

use crate::ime::{self, ImeMessageKind};
use crate::pointer_map::{self, PointerMessage};

/// A plain sink callback: function pointer plus context, never a boxed closure (binary-size rules).
pub type PointerSinkFn = extern "C" fn(ctx: *mut c_void, event: &InputEvent<'_>);

struct HookState {
    previous: isize,
    sink: PointerSinkFn,
    ctx: *mut c_void,
}

thread_local! {
    static HOOKS: RefCell<HashMap<isize, HookState>> = RefCell::new(HashMap::new());
    /// Set by `WM_DISPLAYCHANGE`. The window procedure and the pump run on the same thread.
    static DISPLAY_CHANGED: Cell<bool> = const { Cell::new(false) };
}

/// Set by `WM_SETTINGCHANGE` (theme, high contrast, colors, text scale) and drained by the host's
/// next pump, outside the window procedure, so no core state is touched re-entrantly from a
/// broadcast that arrives mid-dispatch (A11Y-02).
static SETTINGS_CHANGED: AtomicBool = AtomicBool::new(false);

/// Whether a `WM_SETTINGCHANGE` arrived since the last call (clears the flag).
pub fn take_settings_changed() -> bool {
    SETTINGS_CHANGED.swap(false, Ordering::Relaxed)
}

/// Whether a `WM_DISPLAYCHANGE` arrived on this thread since the last call (clears the flag).
pub fn take_display_changed() -> bool {
    DISPLAY_CHANGED.take()
}

static ENABLE_MOUSE: Once = Once::new();
static ENABLE_RESULT: AtomicI32 = AtomicI32::new(0);

fn enable_mouse_in_pointer() -> Result<(), String> {
    ENABLE_MOUSE.call_once(|| {
        // SAFETY: EnableMouseInPointer takes a BOOL and has no pointer arguments.
        let ok = unsafe { EnableMouseInPointer(1) };
        let code = if ok != 0 {
            0
        } else {
            std::io::Error::last_os_error().raw_os_error().unwrap_or(-1)
        };
        ENABLE_RESULT.store(code, Ordering::Relaxed);
    });
    let code = ENABLE_RESULT.load(Ordering::Relaxed);
    if code == 0 {
        Ok(())
    } else {
        Err(format!("EnableMouseInPointer failed (Win32 error {code})"))
    }
}

/// Subclasses `hwnd` with the pointer hook and starts sending its pointer events to `sink(ctx, event)`.
///
/// `EnableMouseInPointer(TRUE)` is called once per process. Installing twice on the same window
/// replaces the sink and keeps the original window procedure.
///
/// # Safety
/// `hwnd` must be a live window handle owned by the calling thread.
pub unsafe fn install(hwnd: HWND, sink: PointerSinkFn, ctx: *mut c_void) -> Result<(), String> {
    enable_mouse_in_pointer()?;
    let previous = HOOKS.with(|hooks| hooks.borrow().get(&(hwnd as isize)).map(|s| s.previous));
    let previous = match previous {
        Some(previous) => previous,
        None => {
            // SAFETY: hwnd is a live window created on this thread; the proc is a valid
            // extern "system" function with the WNDPROC signature.
            let previous =
                unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, hook_proc as *const () as isize) };
            if previous == 0 {
                return Err(format!(
                    "SetWindowLongPtrW failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
            previous
        }
    };
    HOOKS.with(|hooks| {
        hooks
            .borrow_mut()
            .insert(hwnd as isize, HookState { previous, sink, ctx });
    });
    Ok(())
}

/// Restores the previous window procedure and stops forwarding pointer events.
///
/// # Safety
/// `hwnd` must be a window handle this thread owns (a destroyed window is a no-op).
pub unsafe fn remove(hwnd: HWND) {
    let state = HOOKS.with(|hooks| hooks.borrow_mut().remove(&(hwnd as isize)));
    if let Some(state) = state {
        // SAFETY: the window procedure was installed by `install` on this window.
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, state.previous);
        }
        ime::remove_window(hwnd);
    }
}

/// `true` when `hwnd` currently has the hook installed.
pub fn is_installed(hwnd: HWND) -> bool {
    HOOKS.with(|hooks| hooks.borrow().contains_key(&(hwnd as isize)))
}

fn as_wndproc(raw: isize) -> WNDPROC {
    // SAFETY: the value came from SetWindowLongPtrW(GWLP_WNDPROC) on the same window.
    unsafe { std::mem::transmute::<isize, WNDPROC>(raw) }
}

fn is_ime_message(msg: u32) -> bool {
    matches!(
        msg,
        WM_IME_STARTCOMPOSITION | WM_IME_COMPOSITION | WM_IME_ENDCOMPOSITION
    )
}

fn is_pointer_message(msg: u32) -> bool {
    matches!(
        msg,
        WM_POINTERUPDATE
            | WM_POINTERDOWN
            | WM_POINTERUP
            | WM_POINTERENTER
            | WM_POINTERLEAVE
            | WM_POINTERWHEEL
            | WM_POINTERHWHEEL
            | WM_POINTERCAPTURECHANGED
    )
}

unsafe extern "system" fn hook_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state = HOOKS.with(|hooks| {
        hooks
            .borrow()
            .get(&(hwnd as isize))
            .map(|s| (s.previous, s.sink, s.ctx))
    });
    let Some((previous, sink, ctx)) = state else {
        // SAFETY: no hook state (already removed); default handling is the only option.
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    };

    if msg == WM_NCDESTROY {
        // SAFETY: forwarding the destruction message to the previous procedure.
        let result = unsafe { CallWindowProcW(as_wndproc(previous), hwnd, msg, wparam, lparam) };
        // SAFETY: the hook is installed on this hwnd; restoring the previous procedure is valid
        // while the window is being destroyed.
        unsafe { remove(hwnd) };
        return result;
    }

    if msg == WM_SETTINGCHANGE {
        SETTINGS_CHANGED.store(true, Ordering::Relaxed);
    }

    if msg == WM_DISPLAYCHANGE {
        DISPLAY_CHANGED.set(true);
    }

    if msg == WM_SETCURSOR {
        if let Some(result) = handle_set_cursor(hwnd, lparam) {
            return result;
        }
        // SAFETY: forwarding an unhandled cursor message to the previous procedure.
        return unsafe { CallWindowProcW(as_wndproc(previous), hwnd, msg, wparam, lparam) };
    }

    if msg == WM_IME_SETCONTEXT {
        // D-05: the app draws its own composition text; keep the candidate window.
        let lparam = ime::setcontext_lparam(lparam);
        // SAFETY: forwarding the adjusted message to the window procedure this hook replaced.
        return unsafe { CallWindowProcW(as_wndproc(previous), hwnd, msg, wparam, lparam) };
    }

    if is_ime_message(msg) {
        // T-05-37: the hook body stays inside `catch_unwind`; a panic forwards the message.
        let consumed = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: hwnd, wparam and lparam come from the message the window received.
            unsafe { handle_ime_message(hwnd, msg, lparam, sink, ctx) }
        }))
        .unwrap_or(false);
        if consumed {
            return 0;
        }
    }

    if is_pointer_message(msg) {
        // T-05-21: a panic must never unwind out of the window procedure into Win32. On a panic
        // (or when the pointer structures cannot be read, T-05-22) the message is forwarded.
        let handled = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: hwnd, wparam and the pointer structures are read under the same rules as
            // the previous procedure's dispatch; all reads are null-checked by Win32.
            unsafe { handle_pointer_message(hwnd, msg, wparam, sink, ctx) }
        }))
        .unwrap_or(false);
        if handled {
            return 0;
        }
    }

    // SAFETY: forwarding to the window procedure this hook replaced.
    unsafe { CallWindowProcW(as_wndproc(previous), hwnd, msg, wparam, lparam) }
}

/// Reads one IMM32 message, runs it through the window's [`ime::ImeState`] and sends each
/// output to `sink` as a composition [`InputEvent`]. Returns `true` when a result string was
/// consumed: the message must then not be forwarded, so the previous procedure generates no
/// duplicate `WM_CHAR` characters.
///
/// # Safety
/// `hwnd` must be a live window handle on the calling thread.
unsafe fn handle_ime_message(
    hwnd: HWND,
    msg: u32,
    lparam: LPARAM,
    sink: PointerSinkFn,
    ctx: *mut c_void,
) -> bool {
    // SAFETY: hwnd is a live window handle owned by this thread.
    let Some(message) = (unsafe { ime::read_message(hwnd, msg, lparam) }) else {
        return false;
    };
    let consumed = message.kind == ImeMessageKind::Composition && message.result.is_some();
    let outputs = ime::run_message(hwnd, &message);
    // SAFETY: GetMessageTime takes no arguments.
    let timestamp_ns = pointer_map::to_timestamp_microseconds(unsafe { GetMessageTime() }) * 1000;
    for output in &outputs {
        let event = ime::output_to_event(output, timestamp_ns);
        sink(ctx, &event);
    }
    consumed
}

/// Reads the pointer structures for one message and sends the mapped event to `sink`.
/// Returns `false` when the pointer structures cannot be read (T-05-22): the message is then
/// forwarded untouched and no event is produced.
unsafe fn handle_pointer_message(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    sink: PointerSinkFn,
    ctx: *mut c_void,
) -> bool {
    let pointer_id = pointer_map::pointer_id_from_wparam(wparam);
    let mut pointer_type: POINTER_INPUT_TYPE = 0;
    // SAFETY: pointer_type is a valid out pointer for GetPointerType.
    if unsafe { GetPointerType(pointer_id, &mut pointer_type) } == 0 {
        return false;
    }
    let mut info = POINTER_INFO::default();
    // SAFETY: info is a valid out pointer for GetPointerInfo.
    if unsafe { GetPointerInfo(pointer_id, &mut info) } == 0 {
        return false;
    }
    info.pointerType = pointer_type;

    let mut pen = None;
    let mut touch = None;
    if pointer_type == PT_PEN {
        let mut pen_info = POINTER_PEN_INFO::default();
        // SAFETY: pen_info is a valid out pointer for GetPointerPenInfo.
        if unsafe { GetPointerPenInfo(pointer_id, &mut pen_info) } != 0 {
            pen = Some(pen_info);
        }
    } else if pointer_type == PT_TOUCH {
        let mut touch_info = POINTER_TOUCH_INFO::default();
        // SAFETY: touch_info is a valid out pointer for GetPointerTouchInfo.
        if unsafe { GetPointerTouchInfo(pointer_id, &mut touch_info) } != 0 {
            touch = Some(touch_info);
        }
    }

    let screen = info.ptPixelLocation;
    let mut client = POINT {
        x: screen.x,
        y: screen.y,
    };
    // SAFETY: hwnd is a live window; client is a valid in/out POINT.
    unsafe { ScreenToClient(hwnd, &mut client) };
    let client_origin = (screen.x - client.x, screen.y - client.y);

    let precise_screen_px = if matches!(pointer_type, PT_PEN | PT_TOUCH) {
        let mut device_rect = RECT::default();
        let mut display_rect = RECT::default();
        // SAFETY: both rects are valid out pointers for GetPointerDeviceRects.
        if unsafe { GetPointerDeviceRects(info.sourceDevice, &mut device_rect, &mut display_rect) }
            != 0
        {
            pointer_map::try_map_himetric_to_screen_px(
                (
                    info.ptHimetricLocation.x as f64,
                    info.ptHimetricLocation.y as f64,
                ),
                rect_tuple(device_rect),
                rect_tuple(display_rect),
            )
        } else {
            None
        }
    } else {
        None
    };

    // SAFETY: GetDpiForWindow takes a live window handle and has no other requirements.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let scale = if dpi == 0 { 1.0 } else { dpi as f64 / 96.0 };

    // SAFETY: GetMessageTime takes no arguments.
    let timestamp_ns = pointer_map::to_timestamp_microseconds(unsafe { GetMessageTime() }) * 1000;

    if msg == WM_POINTERCAPTURECHANGED {
        crate::host_services::note_capture_lost(hwnd as usize as u64);
    }

    let message = PointerMessage {
        message: msg,
        wparam,
        timestamp_ns,
        scale,
        screen_px: (screen.x, screen.y),
        client_origin,
        modifiers: key_modifiers(),
        info,
        pen,
        touch,
        precise_screen_px,
        is_own_capture_change: crate::host_services::is_own_capture_change(msg),
    };
    let event = pointer_map::map_pointer(&message);
    sink(ctx, &event);
    true
}

/// Applies the core's requested cursor on `WM_SETCURSOR` in the client area; returns `Some(1)`
/// when the message is handled and `None` when it must be forwarded (T-05-24 cursor requests).
fn handle_set_cursor(hwnd: HWND, lparam: LPARAM) -> Option<LRESULT> {
    let hit_test = (lparam & 0xFFFF) as u32;
    let decision = crate::host_services::decide_set_cursor(hwnd as usize as u64, hit_test);
    if !decision.handled {
        return None;
    }
    if let Some(cursor_id) = decision.cursor {
        // SAFETY: cursor_id is an IDC_* system cursor id; a null hInstance selects the shared
        // system cursor resources.
        let hcursor = unsafe { LoadCursorW(std::ptr::null_mut(), cursor_id) };
        if !hcursor.is_null() {
            // SAFETY: hcursor is a valid cursor handle.
            unsafe {
                SetCursor(hcursor);
            }
        }
    }
    Some(1)
}

fn key_modifiers() -> u32 {
    // SAFETY: GetKeyState takes a virtual-key code and has no pointer arguments.
    let (shift, control, menu) = unsafe {
        (
            GetKeyState(VK_SHIFT as i32) < 0,
            GetKeyState(VK_CONTROL as i32) < 0,
            GetKeyState(VK_MENU as i32) < 0,
        )
    };
    pointer_map::modifiers_from_key_state(shift, control, menu)
}

fn rect_tuple(rect: RECT) -> (f64, f64, f64, f64) {
    (
        rect.left as f64,
        rect.top as f64,
        rect.right as f64,
        rect.bottom as f64,
    )
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_MESSAGE, RegisterClassW, SendMessageW, WNDCLASSW,
    };

    use super::*;

    thread_local! {
        /// The messages that reached the window procedure from before the hook.
        static SEEN: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    }

    unsafe extern "system" fn first_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        SEEN.with(|seen| seen.borrow_mut().push(msg));
        // SAFETY: the values of the message as they came.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    extern "C" fn no_sink(_: *mut c_void, _: &InputEvent<'_>) {}

    /// The messages go to a message-only window of this test, which is never shown and gets no
    /// broadcast.
    #[test]
    fn a_display_change_asks_for_one_frame() {
        let class_name: Vec<u16> = "UnoDisplayChangeTest\0".encode_utf16().collect();
        // SAFETY: the class name ends with NUL and outlives the window, which lives on this thread
        // until DestroyWindow.
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(first_proc),
                hInstance: instance,
                lpszClassName: class_name.as_ptr(),
                ..WNDCLASSW::default()
            };
            assert_ne!(RegisterClassW(&class), 0);
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            );
            assert!(!hwnd.is_null());
            install(hwnd, no_sink, std::ptr::null_mut()).expect("hook");
            SEEN.take();

            SendMessageW(hwnd, WM_SETTINGCHANGE, 0, 0);
            assert!(!take_display_changed(), "a change of the settings is no change of the display");
            SendMessageW(hwnd, WM_DISPLAYCHANGE, 32, 0);
            SendMessageW(hwnd, WM_DISPLAYCHANGE, 32, 0);
            assert!(take_display_changed());
            assert!(!take_display_changed(), "one frame for both");
            assert_eq!(SEEN.take(), [WM_SETTINGCHANGE, WM_DISPLAYCHANGE, WM_DISPLAYCHANGE]);
            DestroyWindow(hwnd);
        }
    }
}
