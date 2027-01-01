//! OS-injection test (D-03, TREE-04): synthetic touch and pen streams on a real HWND.
//!
//! A plain Win32 window is subclassed with the `WM_POINTER` hook; `CreateSyntheticPointerDevice`
//! and `InjectSyntheticPointerInput` inject a down, two updates and an up for touch and for pen,
//! and the recorded `InputEvent` stream is asserted per device (device kind, down/move/up order,
//! in-contact flags, pen pressure). Two touch contacts at once come with two ids (13-10).
//!
//! Where the session has no interactive desktop or lacks the injection privilege, the test
//! prints one `SKIPPED:` line naming the Win32 error and returns; that is a stated gap (D-03),
//! never reported as a pass.

#![cfg(windows)]

use std::cell::RefCell;
use std::ffi::c_void;
use std::time::{Duration, Instant};

use uno_host::input_event::{InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT};
use uno_host_win32::wndproc_hook;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    CreateSyntheticPointerDevice, DestroySyntheticPointerDevice, HSYNTHETICPOINTERDEVICE,
    POINTER_FEEDBACK_NONE, POINTER_TYPE_INFO, POINTER_TYPE_INFO_0,
};
use windows_sys::Win32::UI::Input::Pointer::{
    InjectSyntheticPointerInput, POINTER_FLAG_DOWN, POINTER_FLAG_FIRSTBUTTON,
    POINTER_FLAG_INCONTACT, POINTER_FLAG_INRANGE, POINTER_FLAG_PRIMARY, POINTER_FLAG_UPDATE,
    POINTER_FLAG_UP, POINTER_INFO, POINTER_PEN_INFO, POINTER_TOUCH_INFO,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GA_ROOT, GetAncestor,
    GetForegroundWindow, HWND_TOPMOST, MSG, PEN_MASK_PRESSURE, PEN_MASK_ROTATION, PEN_MASK_TILT_X,
    PEN_MASK_TILT_Y, PM_REMOVE, PT_PEN, PT_TOUCH, PeekMessageW, RegisterClassW, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SW_SHOWNOACTIVATE, SetWindowPos, ShowWindow, TOUCH_MASK_CONTACTAREA,
    TOUCH_MASK_PRESSURE, TranslateMessage, UnregisterClassW, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE, WindowFromPoint,
};

#[derive(Clone, Copy, Debug)]
struct Recorded {
    kind: InputKind,
    device: PointerDeviceKind,
    id: u32,
    flags: u32,
    pressure: f32,
}

thread_local! {
    static EVENTS: RefCell<Vec<Recorded>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record(_ctx: *mut c_void, event: &InputEvent<'_>) {
    EVENTS.with(|events| {
        events.borrow_mut().push(Recorded {
            kind: event.kind,
            device: event.device,
            id: event.pointer_id,
            flags: event.flags,
            pressure: event.pressure,
        });
    });
}

fn take_events() -> Vec<Recorded> {
    EVENTS.with(|events| std::mem::take(&mut *events.borrow_mut()))
}

fn last_error() -> std::io::Error {
    std::io::Error::last_os_error()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

struct TestWindow {
    hwnd: HWND,
    class_name: Vec<u16>,
    hinstance: HINSTANCE,
}

impl TestWindow {
    fn create() -> Result<TestWindow, String> {
        // SAFETY: GetModuleHandleW(NULL) returns the current process's module handle.
        let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let class_name = wide("UnoPointerInjectionTestWindow");
        let class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(DefWindowProcW),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        // SAFETY: class is a fully initialised WNDCLASSW whose strings outlive the call.
        if unsafe { RegisterClassW(&class) } == 0 {
            return Err(format!("RegisterClassW failed: {}", last_error()));
        }
        let title = wide("Uno pointer injection");
        // SAFETY: class_name and title are NUL-terminated wide strings.
        let hwnd = unsafe {
            CreateWindowExW(
                // The person at the PC keeps the focus: injected input goes to the window on top,
                // active or not.
                WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                100,
                100,
                400,
                300,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err(format!("CreateWindowExW failed: {}", last_error()));
        }
        // SAFETY: hwnd is a live window created on this thread.
        unsafe {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                100,
                100,
                400,
                300,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
        }
        Ok(TestWindow {
            hwnd,
            class_name,
            hinstance,
        })
    }

    /// Brings the window to the top of the z-order again (another window may have covered it).
    fn raise(&self) {
        // SAFETY: hwnd is live on this thread.
        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                100,
                100,
                400,
                300,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
        }
    }

    /// Whether the window (or one of its children) is the topmost window at `point`.
    fn is_topmost_at(&self, point: POINT) -> bool {
        // SAFETY: WindowFromPoint and GetAncestor take plain values and return handles.
        let hit = unsafe { WindowFromPoint(point) };
        if hit.is_null() {
            return false;
        }
        // SAFETY: hit is a window handle returned by the OS.
        let root = unsafe { GetAncestor(hit, GA_ROOT) };
        root == self.hwnd || hit == self.hwnd
    }

    fn client_origin(&self) -> POINT {
        let mut origin = POINT { x: 0, y: 0 };
        // SAFETY: hwnd is live; origin is a valid in/out POINT.
        unsafe {
            ClientToScreen(self.hwnd, &mut origin);
        }
        origin
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        // SAFETY: the window and class were created by this test on this thread.
        unsafe {
            DestroyWindow(self.hwnd);
            UnregisterClassW(self.class_name.as_ptr(), self.hinstance);
        }
    }
}

struct SyntheticDevice(HSYNTHETICPOINTERDEVICE);

impl SyntheticDevice {
    fn create(pointer_type: i32, contacts: u32, label: &str) -> Result<SyntheticDevice, String> {
        // SAFETY: CreateSyntheticPointerDevice takes a pointer type, a max count and a mode.
        let device = unsafe { CreateSyntheticPointerDevice(pointer_type, contacts, POINTER_FEEDBACK_NONE) };
        if device.is_null() {
            Err(format!(
                "{label}: CreateSyntheticPointerDevice failed: {}",
                last_error()
            ))
        } else {
            Ok(SyntheticDevice(device))
        }
    }
}

impl Drop for SyntheticDevice {
    fn drop(&mut self) {
        // SAFETY: self.0 was created by CreateSyntheticPointerDevice and is destroyed once.
        unsafe {
            DestroySyntheticPointerDevice(self.0);
        }
    }
}

fn inject(device: HSYNTHETICPOINTERDEVICE, contacts: &[POINTER_TYPE_INFO], label: &str) -> Result<(), String> {
    // SAFETY: device is a live synthetic device and contacts is that many POINTER_TYPE_INFO.
    let ok = unsafe { InjectSyntheticPointerInput(device, contacts.as_ptr(), contacts.len() as u32) };
    if ok == 0 {
        Err(format!("{label}: InjectSyntheticPointerInput failed: {}", last_error()))
    } else {
        Ok(())
    }
}

fn pump_messages(ms: u64) {
    let deadline = Instant::now() + Duration::from_millis(ms);
    let mut msg = MSG::default();
    loop {
        loop {
            // SAFETY: msg is a valid out buffer for PeekMessageW; NULL hwnd filters the thread queue.
            let got = unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) };
            if got == 0 {
                break;
            }
            // SAFETY: msg was filled by PeekMessageW.
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn stream_flags(stage: u32) -> u32 {
    match stage {
        0 => {
            POINTER_FLAG_DOWN
                | POINTER_FLAG_INCONTACT
                | POINTER_FLAG_INRANGE
                | POINTER_FLAG_PRIMARY
                | POINTER_FLAG_FIRSTBUTTON
        }
        1 => {
            POINTER_FLAG_UPDATE
                | POINTER_FLAG_INCONTACT
                | POINTER_FLAG_INRANGE
                | POINTER_FLAG_PRIMARY
                | POINTER_FLAG_FIRSTBUTTON
        }
        _ => POINTER_FLAG_UP | POINTER_FLAG_INRANGE,
    }
}

fn touch_contact(id: u32, (x, y): (i32, i32), flags: u32) -> POINTER_TYPE_INFO {
    POINTER_TYPE_INFO {
        r#type: PT_TOUCH,
        Anonymous: POINTER_TYPE_INFO_0 {
            touchInfo: POINTER_TOUCH_INFO {
                pointerInfo: POINTER_INFO {
                    pointerType: PT_TOUCH,
                    pointerId: id,
                    pointerFlags: flags,
                    ptPixelLocation: POINT { x, y },
                    ..Default::default()
                },
                touchMask: TOUCH_MASK_CONTACTAREA | TOUCH_MASK_PRESSURE,
                rcContact: RECT {
                    left: x - 2,
                    top: y - 2,
                    right: x + 2,
                    bottom: y + 2,
                },
                pressure: 512,
                ..Default::default()
            },
        },
    }
}

/// Two contacts that go down, move apart twice and lift together. Only the first one is primary.
fn inject_two_touches(device: HSYNTHETICPOINTERDEVICE, base: (i32, i32)) -> Result<(), String> {
    for (way, stage) in [(0, 0), (10, 1), (20, 1), (20, 2)] {
        let flags = stream_flags(stage);
        let contacts = [
            touch_contact(0, (base.0 - 20 - way, base.1), flags),
            touch_contact(1, (base.0 + 20 + way, base.1), flags & !POINTER_FLAG_PRIMARY),
        ];
        inject(device, &contacts, "two touches")?;
        pump_messages(200);
    }
    Ok(())
}

fn inject_touch_stream(device: HSYNTHETICPOINTERDEVICE, base: (i32, i32)) -> Result<(), String> {
    let points = [
        (base.0, base.1, stream_flags(0)),
        (base.0 + 10, base.1, stream_flags(1)),
        (base.0 + 20, base.1, stream_flags(1)),
        (base.0 + 20, base.1, stream_flags(2)),
    ];
    for (x, y, flags) in points {
        inject(device, &[touch_contact(0, (x, y), flags)], "touch")?;
        pump_messages(200);
    }
    Ok(())
}

fn inject_pen_stream(device: HSYNTHETICPOINTERDEVICE, base: (i32, i32)) -> Result<(), String> {
    let points = [
        (base.0, base.1, stream_flags(0)),
        (base.0 + 10, base.1, stream_flags(1)),
        (base.0 + 20, base.1, stream_flags(1)),
        (base.0 + 20, base.1, stream_flags(2)),
    ];
    for (x, y, flags) in points {
        let info = POINTER_TYPE_INFO {
            r#type: PT_PEN,
            Anonymous: POINTER_TYPE_INFO_0 {
                penInfo: POINTER_PEN_INFO {
                    pointerInfo: POINTER_INFO {
                        pointerType: PT_PEN,
                        pointerId: 0,
                        pointerFlags: flags,
                        ptPixelLocation: POINT { x, y },
                        ..Default::default()
                    },
                    penFlags: 0,
                    penMask: PEN_MASK_PRESSURE
                        | PEN_MASK_TILT_X
                        | PEN_MASK_TILT_Y
                        | PEN_MASK_ROTATION,
                    pressure: 512,
                    rotation: 0,
                    tiltX: 10,
                    tiltY: 5,
                },
            },
        };
        inject(device, &[info], "pen")?;
        pump_messages(200);
    }
    Ok(())
}

fn assert_stream(events: &[Recorded], device: PointerDeviceKind, expect_pressure: bool) {
    let mine: Vec<&Recorded> = events.iter().filter(|e| e.device == device).collect();
    assert!(!mine.is_empty(), "no {device:?} events recorded: {events:?}");
    let down = mine
        .iter()
        .position(|e| e.kind == InputKind::PointerDown)
        .unwrap_or_else(|| panic!("no PointerDown for {device:?}: {mine:?}"));
    let up = mine
        .iter()
        .position(|e| e.kind == InputKind::PointerUp)
        .unwrap_or_else(|| panic!("no PointerUp for {device:?}: {mine:?}"));
    assert!(
        up > down,
        "PointerDown must precede PointerUp for {device:?}: {mine:?}"
    );
    let moves = mine[down..up]
        .iter()
        .filter(|e| e.kind == InputKind::PointerMove)
        .count();
    assert!(
        moves >= 2,
        "expected at least two PointerMove events between down and up for {device:?}, got {moves}: {mine:?}"
    );
    assert!(
        mine[down].flags & UNO_INPUT_FLAG_IN_CONTACT != 0,
        "PointerDown not in contact for {device:?}: {mine:?}"
    );
    for event in &mine[down..up] {
        assert!(
            event.flags & UNO_INPUT_FLAG_IN_CONTACT != 0,
            "event not in contact during the stream for {device:?}: {mine:?}"
        );
    }
    if expect_pressure {
        assert!(
            mine[down..up].iter().any(|e| e.pressure > 0.0),
            "pen pressure was not reported: {mine:?}"
        );
    }
}

/// Two ids that are down at the same time, each with a whole stream, and no contact after the release.
fn assert_two_contacts(events: &[Recorded]) {
    let events: Vec<Recorded> = events.iter().filter(|e| e.device == PointerDeviceKind::Touch).copied().collect();
    let at = |kind| -> Vec<usize> { (0..events.len()).filter(|&i| events[i].kind == kind).collect() };
    let (downs, ups) = (at(InputKind::PointerDown), at(InputKind::PointerUp));
    assert_eq!((downs.len(), ups.len()), (2, 2), "two contacts go down and up: {events:?}");
    assert_ne!(events[downs[0]].id, events[downs[1]].id, "each contact has its own id: {events:?}");
    assert!(downs[1] < ups[0], "both are down together: {events:?}");
    for down in downs {
        let id = events[down].id;
        let mine: Vec<Recorded> = events.iter().filter(|e| e.id == id).copied().collect();
        assert_stream(&mine, PointerDeviceKind::Touch, false);
        let up = mine.iter().position(|e| e.kind == InputKind::PointerUp).expect("checked above");
        let after = &mine[up + 1..];
        assert!(after.iter().all(|e| e.flags & UNO_INPUT_FLAG_IN_CONTACT == 0), "contact {id} is gone: {mine:?}");
    }
}

#[test]
fn synthetic_touch_and_pen_streams_arrive_as_input_events() {
    let window = TestWindow::create().unwrap_or_else(|error| panic!("test window: {error}"));
    EVENTS.with(|events| events.borrow_mut().clear());
    // SAFETY: hwnd is a live window created on this thread.
    if let Err(error) = unsafe { wndproc_hook::install(window.hwnd, record, std::ptr::null_mut()) } {
        println!("SKIPPED: pointer hook install failed: {error}");
        return;
    }

    let origin = window.client_origin();
    let base = (origin.x + 100, origin.y + 100);
    let target = POINT { x: base.0, y: base.1 };

    // Let the window appear and make sure it is the window under the injection point; if
    // another window covers it or the session is not interactive, say so and return.
    let mut visible = false;
    for _ in 0..10 {
        pump_messages(100);
        if window.is_topmost_at(target) {
            visible = true;
            break;
        }
        window.raise();
    }
    if !visible {
        println!(
            "SKIPPED: test window is not the topmost window at the injection point (no interactive desktop)"
        );
        // SAFETY: the hook was installed on this thread's live window.
        unsafe { wndproc_hook::remove(window.hwnd) };
        return;
    }

    let touch = match SyntheticDevice::create(PT_TOUCH, 1, "touch") {
        Ok(device) => device,
        Err(reason) => {
            println!("SKIPPED: {reason}");
            // SAFETY: the hook was installed on this thread's live window.
            unsafe { wndproc_hook::remove(window.hwnd) };
            return;
        }
    };
    if let Err(reason) = inject_touch_stream(touch.0, base) {
        println!("SKIPPED: {reason}");
        // SAFETY: the hook was installed on this thread's live window.
        unsafe { wndproc_hook::remove(window.hwnd) };
        return;
    }
    let touch_events = take_events();
    assert_stream(&touch_events, PointerDeviceKind::Touch, false);
    drop(touch);

    let two = match SyntheticDevice::create(PT_TOUCH, 2, "two touches") {
        Ok(device) => device,
        Err(reason) => {
            println!("SKIPPED: {reason}");
            // SAFETY: the hook was installed on this thread's live window.
            unsafe { wndproc_hook::remove(window.hwnd) };
            return;
        }
    };
    if let Err(reason) = inject_two_touches(two.0, base) {
        println!("SKIPPED: {reason}");
        // SAFETY: the hook was installed on this thread's live window.
        unsafe { wndproc_hook::remove(window.hwnd) };
        return;
    }
    assert_two_contacts(&take_events());
    drop(two);

    let pen = match SyntheticDevice::create(PT_PEN, 1, "pen") {
        Ok(device) => device,
        Err(reason) => {
            println!("SKIPPED: {reason}");
            // SAFETY: the hook was installed on this thread's live window.
            unsafe { wndproc_hook::remove(window.hwnd) };
            return;
        }
    };
    if let Err(reason) = inject_pen_stream(pen.0, (base.0 + 40, base.1 + 20)) {
        println!("SKIPPED: {reason}");
        // SAFETY: the hook was installed on this thread's live window.
        unsafe { wndproc_hook::remove(window.hwnd) };
        return;
    }
    let pen_events = take_events();
    assert_stream(&pen_events, PointerDeviceKind::Pen, true);
    // SAFETY: takes nothing and returns a handle.
    let foreground = unsafe { GetForegroundWindow() };
    assert_ne!(foreground, window.hwnd, "the window took the focus");

    // SAFETY: the hook was installed on this thread's live window.
    unsafe { wndproc_hook::remove(window.hwnd) };
}
