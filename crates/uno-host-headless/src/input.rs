//! Headless synthetic input helpers (TREE-04, D-02): `Finger`, `Mouse`, `Pen` and `Keyboard`
//! over the same `window_input` entry the Win32 host uses, plus the recording `HostServices`
//! log the headless host installs.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Extras/DevTools/Input/InputInjectorExtensions.cs
//!   uno@2644c82a6f src/Uno.UI.Extras/DevTools/Input/InjectedPointerExtensions.cs
//!   uno@2644c82a6f src/Uno.UI.Extras/DevTools/Input/Finger.cs
//!   uno@2644c82a6f src/Uno.UI.Extras/DevTools/Input/Mouse.cs
//!   uno@2644c82a6f src/Uno.UI.Extras/DevTools/Input/Pen.cs
//!   uno@2644c82a6f src/Uno.WinRT/UI/Input/Preview.Injection/InputInjector.cs
//! Implements:
//!
//! Each helper method builds a platform-neutral `InputEvent` stamped from the host clock,
//! advances the clock by a fixed step and calls [`HeadlessHost::input`]; the helpers contain no
//! routing logic of their own. The method names mirror Uno's `InputInjectorExtensions` /
//! `InjectedPointerExtensions` (`press`, `move_to`, `release`, `tap`, `drag`, `wheel`; keyboard
//! `key_down`, `key_up`, `press_key`, `type_text`, composition start/update/commit/cancel).

use std::cell::RefCell;
use std::ffi::c_void;

use uno_element::InputResult;
use uno_host::input_event::{
    CompositionClause, InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT,
    UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_host::services::{HOST_SERVICES_ABI_VERSION, HOST_SERVICES_SIZE, HostServices, install};

use crate::headless_host::{HeadlessHost, HostError};

/// A host-service call recorded by the headless host's `HostServices` table.
#[derive(Clone, Debug, PartialEq)]
pub enum ServiceCall {
    /// `request_frame(window)`.
    Frame {
        /// The host window token.
        window: u64,
    },
    /// `set_cursor(window, shape)`.
    Cursor {
        /// The host window token.
        window: u64,
        /// The `InputSystemCursorShape` value.
        shape: u32,
    },
    /// `set_pointer_capture(window, pointer_id, capture)`.
    Capture {
        /// The host window token.
        window: u64,
        /// The host pointer id.
        pointer_id: u32,
        /// Whether the host was asked to capture (`true`) or release (`false`).
        capture: bool,
    },
    /// `set_ime_state(window, enabled, caret rect, input scope)`.
    Ime {
        /// The host window token.
        window: u64,
        /// Whether IME is enabled.
        enabled: bool,
        /// Caret rectangle X in DIPs.
        caret_x: f64,
        /// Caret rectangle Y in DIPs.
        caret_y: f64,
        /// Caret rectangle width in DIPs.
        caret_width: f64,
        /// Caret rectangle height in DIPs.
        caret_height: f64,
        /// Input scope value.
        input_scope: u32,
    },
}

thread_local! {
    static SERVICE_LOG: RefCell<Vec<ServiceCall>> = const { RefCell::new(Vec::new()) };
}

fn record(call: ServiceCall) {
    SERVICE_LOG.with(|log| log.borrow_mut().push(call));
}

extern "C" fn on_request_frame(_ctx: *mut c_void, window: u64) {
    record(ServiceCall::Frame { window });
}

extern "C" fn on_set_cursor(_ctx: *mut c_void, window: u64, shape: u32) {
    record(ServiceCall::Cursor { window, shape });
}

extern "C" fn on_set_pointer_capture(
    _ctx: *mut c_void,
    window: u64,
    pointer_id: u32,
    capture: u32,
) {
    record(ServiceCall::Capture {
        window,
        pointer_id,
        capture: capture != 0,
    });
}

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
    record(ServiceCall::Ime {
        window,
        enabled: enabled != 0,
        caret_x,
        caret_y,
        caret_width,
        caret_height,
        input_scope,
    });
}

/// Installs the recording `HostServices` table on the current thread and clears its log. The
/// headless host calls this in [`HeadlessHost::new`].
pub(crate) fn install_recording_services() {
    SERVICE_LOG.with(|log| log.borrow_mut().clear());
    let table = HostServices {
        size: HOST_SERVICES_SIZE,
        abi_version: HOST_SERVICES_ABI_VERSION,
        ctx: std::ptr::null_mut(),
        request_frame: Some(on_request_frame),
        set_cursor: Some(on_set_cursor),
        set_pointer_capture: Some(on_set_pointer_capture),
        set_ime_state: Some(on_set_ime_state),
        get_hover_time_ms: None,
        // APP-05 fakes (D-07): in-memory clipboard, launch recorder, scratch application data
        // root, file reads under it and the host's display metrics.
        ..crate::headless_host::FAKE_APP_SERVICES
    };
    let _ = install(table);
}

/// A copy of the calls recorded since the host was created.
pub(crate) fn recorded_services() -> Vec<ServiceCall> {
    SERVICE_LOG.with(|log| log.borrow().clone())
}

/// A synthetic pointer source over `HeadlessHost::input` (mirrors Uno's `Finger`, `Mouse` and
/// `Pen` dev-tools helpers, D-02). No routing logic lives here: each method builds one
/// `InputEvent` and forwards it through `window_input`.
pub struct InjectedPointer {
    device: PointerDeviceKind,
    pointer_id: u32,
    position: Option<(f64, f64)>,
    pressed: bool,
    /// Not for a finger that was pressed while another one was down, as in the real hosts.
    is_primary: bool,
}

/// Synthetic touch source (`InputInjectorExtensions.GetFinger`, default pointer id 42).
pub type Finger = InjectedPointer;
/// Synthetic mouse source (`InputInjectorExtensions.GetMouse`, pointer id 1).
pub type Mouse = InjectedPointer;
/// Synthetic pen source (`InputInjectorExtensions.GetPen`, default pointer id 1).
pub type Pen = InjectedPointer;

impl InjectedPointer {
    fn new(device: PointerDeviceKind, pointer_id: u32) -> Self {
        InjectedPointer {
            device,
            pointer_id,
            position: None,
            pressed: false,
            is_primary: true,
        }
    }

    fn flags(&self) -> u32 {
        let mut flags = UNO_INPUT_FLAG_IN_RANGE;
        if self.is_primary {
            flags |= UNO_INPUT_FLAG_PRIMARY;
        }
        if self.pressed {
            // A contact of a finger or a pen is the first button too (Uno `Finger.GetPress` and
            // `Pen.GetPress`: `InjectedInputPointerOptions.FirstButton`), as in the real hosts.
            flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
        }
        flags
    }

    fn send(
        &mut self,
        host: &mut HeadlessHost,
        kind: InputKind,
        x: f64,
        y: f64,
        flags: u32,
        wheel_delta: i32,
    ) -> Result<InputResult, HostError> {
        let timestamp_ns = host.next_input_timestamp();
        let mut event = InputEvent::new(kind, timestamp_ns)
            .with_pointer(self.pointer_id, self.device, x, y)
            .with_flags(flags)
            .with_wheel_delta(wheel_delta);
        if self.device == PointerDeviceKind::Pen {
            event = event.with_pressure(0.5);
        }
        host.input(&event)
    }

    /// Presses the pointer at `(x, y)` (Uno `Press`). A press while already pressed is ignored,
    /// as in Uno's `Finger.Press`.
    pub fn press(
        &mut self,
        host: &mut HeadlessHost,
        x: f64,
        y: f64,
    ) -> Result<InputResult, HostError> {
        if self.pressed {
            return Ok(InputResult::default());
        }
        self.pressed = true;
        self.position = Some((x, y));
        if self.device == PointerDeviceKind::Touch {
            host.fingers_down.retain(|id| *id != self.pointer_id);
            self.is_primary = host.fingers_down.is_empty();
            host.fingers_down.push(self.pointer_id);
        }
        self.send(host, InputKind::PointerDown, x, y, self.flags(), 0)
    }

    /// Moves the pointer to `(x, y)` (Uno `MoveTo`), in contact while pressed.
    pub fn move_to(
        &mut self,
        host: &mut HeadlessHost,
        x: f64,
        y: f64,
    ) -> Result<InputResult, HostError> {
        self.position = Some((x, y));
        self.send(host, InputKind::PointerMove, x, y, self.flags(), 0)
    }

    /// Releases the pointer at its current position (Uno `Release`).
    pub fn release(&mut self, host: &mut HeadlessHost) -> Result<InputResult, HostError> {
        let (x, y) = self.position.unwrap_or((0.0, 0.0));
        self.pressed = false;
        self.position = None;
        if self.device == PointerDeviceKind::Touch {
            host.fingers_down.retain(|id| *id != self.pointer_id);
        }
        self.send(host, InputKind::PointerUp, x, y, self.flags(), 0)
    }

    /// Presses and releases at `(x, y)` (Uno `Tap`).
    pub fn tap(
        &mut self,
        host: &mut HeadlessHost,
        x: f64,
        y: f64,
    ) -> Result<InputResult, HostError> {
        self.press(host, x, y)?;
        self.release(host)
    }

    /// Presses at `from`, moves to `to` and releases (Uno `Drag`).
    pub fn drag(
        &mut self,
        host: &mut HeadlessHost,
        from: (f64, f64),
        to: (f64, f64),
    ) -> Result<InputResult, HostError> {
        self.press(host, from.0, from.1)?;
        self.move_to(host, to.0, to.1)?;
        self.release(host)
    }

    /// Sends a vertical wheel event with `delta` at the current position (Uno `Wheel`).
    pub fn wheel(
        &mut self,
        host: &mut HeadlessHost,
        delta: i32,
    ) -> Result<InputResult, HostError> {
        let (x, y) = self.position.unwrap_or((0.0, 0.0));
        self.send(
            host,
            InputKind::PointerWheel,
            x,
            y,
            UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY,
            delta,
        )
    }
}

/// Synthetic keyboard and IME source over `HeadlessHost::input` (D-02). Like the pointer
/// helpers it only builds `InputEvent` values and forwards them through `window_input`.
pub struct Keyboard;

impl Keyboard {
    /// Sends a key-down for `key` (`Windows.System.VirtualKey` value).
    pub fn key_down(&mut self, host: &mut HeadlessHost, key: u32) -> Result<InputResult, HostError> {
        let timestamp_ns = host.next_input_timestamp();
        let event = InputEvent::new(InputKind::KeyDown, timestamp_ns).with_key(key, 0, 0);
        host.input(&event)
    }

    /// Sends a key-up for `key`.
    pub fn key_up(&mut self, host: &mut HeadlessHost, key: u32) -> Result<InputResult, HostError> {
        let timestamp_ns = host.next_input_timestamp();
        let event = InputEvent::new(InputKind::KeyUp, timestamp_ns).with_key(key, 0, 0);
        host.input(&event)
    }

    /// Sends a key-down followed by a key-up for `key`.
    pub fn press_key(&mut self, host: &mut HeadlessHost, key: u32) -> Result<InputResult, HostError> {
        let down = self.key_down(host, key)?;
        let up = self.key_up(host, key)?;
        Ok(InputResult {
            handled: down.handled || up.handled,
        })
    }

    /// Sends one `Character` event per Unicode scalar value of `text`.
    pub fn type_text(
        &mut self,
        host: &mut HeadlessHost,
        text: &str,
    ) -> Result<InputResult, HostError> {
        let mut handled = false;
        for ch in text.chars() {
            let mut buffer = [0u8; 4];
            let encoded: &str = ch.encode_utf8(&mut buffer);
            let timestamp_ns = host.next_input_timestamp();
            let event = InputEvent::new(InputKind::Character, timestamp_ns).with_text(encoded);
            handled |= host.input(&event)?.handled;
        }
        Ok(InputResult { handled })
    }

    /// Starts an IME composition.
    pub fn composition_start(&mut self, host: &mut HeadlessHost) -> Result<InputResult, HostError> {
        let timestamp_ns = host.next_input_timestamp();
        let event = InputEvent::new(InputKind::CompositionStart, timestamp_ns);
        host.input(&event)
    }

    /// Updates the IME composition with `text`, caret range and clause attributes.
    pub fn composition_update(
        &mut self,
        host: &mut HeadlessHost,
        text: &str,
        caret_start: u32,
        caret_len: u32,
        clauses: &[CompositionClause],
    ) -> Result<InputResult, HostError> {
        let timestamp_ns = host.next_input_timestamp();
        let event = InputEvent::new(InputKind::CompositionUpdate, timestamp_ns)
            .with_text(text)
            .with_caret(caret_start, caret_len)
            .with_clauses(clauses);
        host.input(&event)
    }

    /// Commits the IME composition as `text`.
    pub fn composition_commit(
        &mut self,
        host: &mut HeadlessHost,
        text: &str,
    ) -> Result<InputResult, HostError> {
        let timestamp_ns = host.next_input_timestamp();
        let event = InputEvent::new(InputKind::CompositionCommit, timestamp_ns).with_text(text);
        host.input(&event)
    }

    /// Cancels the IME composition.
    pub fn composition_cancel(&mut self, host: &mut HeadlessHost) -> Result<InputResult, HostError> {
        let timestamp_ns = host.next_input_timestamp();
        let event = InputEvent::new(InputKind::CompositionCancel, timestamp_ns);
        host.input(&event)
    }
}

impl HeadlessHost {
    /// A synthetic touch source (`Finger`, default pointer id 42).
    pub fn finger(&self) -> Finger {
        InjectedPointer::new(PointerDeviceKind::Touch, 42)
    }

    /// A synthetic touch source with its own pointer id (`GetFinger(id)`), for several fingers at once.
    pub fn finger_with_id(&self, pointer_id: u32) -> Finger {
        InjectedPointer::new(PointerDeviceKind::Touch, pointer_id)
    }

    /// A synthetic mouse source (`Mouse`, pointer id 1).
    pub fn mouse(&self) -> Mouse {
        InjectedPointer::new(PointerDeviceKind::Mouse, 1)
    }

    /// A synthetic pen source (`Pen`, default pointer id 1).
    pub fn pen(&self) -> Pen {
        InjectedPointer::new(PointerDeviceKind::Pen, 1)
    }

    /// A synthetic keyboard and IME source.
    pub fn keyboard(&self) -> Keyboard {
        Keyboard
    }
}
