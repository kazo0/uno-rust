//! Pump-driven host contract exports (ABI-05): the wire input event, the host services table,
//! per-window input and frame calls, `uno_next_wake` and `uno_post`.
//!
//! Not a port: the C ABI has no WinUI counterpart (ARCHITECTURE §7 is the design). A C host
//! drives the core with `uno_init`, `uno_pump`, `uno_next_wake`, `uno_post`,
//! `uno_window_input` and `uno_window_frame` (plus window create/destroy/set-content and the
//! one-time `uno_host_services_install`); the core never owns a loop, blocks or spawns a
//! thread. `uno_window_frame` ticks animations, runs layout and syncs the composition tree for
//! the window and reports whether another frame is needed — it draws nothing (ABI-05 names no
//! render export).
//!
//! Wire shapes cross by pointer only, with a leading `size` for append-only growth: structs
//! never cross the ABI by value (Mono WASM P/Invoke rule). Every export body runs inside
//! [`guard`] so a panic becomes `UNO_ERR_PANIC`; all but `uno_post` require the UI thread
//! (T-05-17, T-05-19).

use std::ffi::c_void;
use std::rc::Rc;

use uno_element::composition_target::prepare_frame;
use uno_element::{ContentRoot, LiveTreeError, window_input};
use uno_host::input_event::{CompositionClause, InputEvent, InputKind, PointerDeviceKind};
use uno_types::SizeF;

use crate::exports::{
    current_queue, finish, guard, post_to_ui_thread, release_entry, require_ui_thread,
};
use crate::handles::{self, HandleObject};
use crate::status::{
    UNO_ERR_INVALID_ARGUMENT, UNO_ERR_NOT_INITIALIZED, UNO_ERR_NULL_POINTER, UNO_ERR_TYPE_MISMATCH,
    UNO_OK, fail,
};

/// `InputKind::PointerEnter` wire discriminant.
pub const UNO_INPUT_POINTER_ENTER: u32 = 1;
/// `InputKind::PointerLeave` wire discriminant.
pub const UNO_INPUT_POINTER_LEAVE: u32 = 2;
/// `InputKind::PointerMove` wire discriminant.
pub const UNO_INPUT_POINTER_MOVE: u32 = 3;
/// `InputKind::PointerDown` wire discriminant.
pub const UNO_INPUT_POINTER_DOWN: u32 = 4;
/// `InputKind::PointerUp` wire discriminant.
pub const UNO_INPUT_POINTER_UP: u32 = 5;
/// `InputKind::PointerWheel` wire discriminant.
pub const UNO_INPUT_POINTER_WHEEL: u32 = 6;
/// `InputKind::PointerHWheel` wire discriminant.
pub const UNO_INPUT_POINTER_HWHEEL: u32 = 7;
/// `InputKind::PointerCancel` wire discriminant.
pub const UNO_INPUT_POINTER_CANCEL: u32 = 8;
/// `InputKind::PointerCaptureLost` wire discriminant.
pub const UNO_INPUT_POINTER_CAPTURE_LOST: u32 = 9;
/// `InputKind::KeyDown` wire discriminant.
pub const UNO_INPUT_KEY_DOWN: u32 = 10;
/// `InputKind::KeyUp` wire discriminant.
pub const UNO_INPUT_KEY_UP: u32 = 11;
/// `InputKind::Character` wire discriminant.
pub const UNO_INPUT_CHARACTER: u32 = 12;
/// `InputKind::CompositionStart` wire discriminant.
pub const UNO_INPUT_COMPOSITION_START: u32 = 13;
/// `InputKind::CompositionUpdate` wire discriminant.
pub const UNO_INPUT_COMPOSITION_UPDATE: u32 = 14;
/// `InputKind::CompositionCommit` wire discriminant.
pub const UNO_INPUT_COMPOSITION_COMMIT: u32 = 15;
/// `InputKind::CompositionCancel` wire discriminant.
pub const UNO_INPUT_COMPOSITION_CANCEL: u32 = 16;
/// `InputKind::Resize` wire discriminant.
pub const UNO_INPUT_RESIZE: u32 = 17;
/// `InputKind::ScaleChanged` wire discriminant.
pub const UNO_INPUT_SCALE_CHANGED: u32 = 18;
/// `InputKind::Activated` wire discriminant.
pub const UNO_INPUT_ACTIVATED: u32 = 19;
/// `InputKind::Deactivated` wire discriminant.
pub const UNO_INPUT_DEACTIVATED: u32 = 20;

/// Pointer is in contact with the digitizer (pressed or touching).
pub const UNO_INPUT_FLAG_IN_CONTACT: u32 = 1 << 0;
/// Pointer is in range of the digitizer (hover).
pub const UNO_INPUT_FLAG_IN_RANGE: u32 = 1 << 1;
/// Pointer is the primary pointer: the first finger (or pen) while no other one is down. A press
/// with this flag ends every older finger that the core still has.
pub const UNO_INPUT_FLAG_PRIMARY: u32 = 1 << 2;
/// Left button is pressed.
pub const UNO_INPUT_FLAG_LEFT_BUTTON: u32 = 1 << 3;
/// Right button is pressed.
pub const UNO_INPUT_FLAG_RIGHT_BUTTON: u32 = 1 << 4;
/// Middle button is pressed.
pub const UNO_INPUT_FLAG_MIDDLE_BUTTON: u32 = 1 << 5;
/// XButton1 is pressed.
pub const UNO_INPUT_FLAG_X1_BUTTON: u32 = 1 << 6;
/// XButton2 is pressed.
pub const UNO_INPUT_FLAG_X2_BUTTON: u32 = 1 << 7;
/// Pen barrel button is pressed.
pub const UNO_INPUT_FLAG_BARREL: u32 = 1 << 8;
/// Pen is in eraser mode.
pub const UNO_INPUT_FLAG_ERASER: u32 = 1 << 9;
/// Pen is inverted.
pub const UNO_INPUT_FLAG_INVERTED: u32 = 1 << 10;
/// Key event carries an extended-key flag.
pub const UNO_INPUT_FLAG_KEY_EXTENDED: u32 = 1 << 11;
/// Key event: the key was already down (auto-repeat).
pub const UNO_INPUT_FLAG_KEY_WAS_DOWN: u32 = 1 << 12;
/// Key event: the menu (Alt) key was down.
pub const UNO_INPUT_FLAG_KEY_MENU: u32 = 1 << 13;

/// Wire event passed by pointer to `uno_window_input` (ABI-05).
///
/// `size` is the first member and must be at least `sizeof(UnoInputEvent)`; a larger host
/// struct is accepted and its tail ignored. `text`/`text_len` is UTF-8 (null is allowed only
/// with `text_len == 0`, which is at most 65536 bytes). `clauses` is `clause_count` triples
/// of `start, len, attribute` (UTF-16 code-unit offsets, `clause_count` at most 1024).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct UnoInputEvent {
    /// Byte size of the host's event struct; at least `sizeof(UnoInputEvent)`.
    pub size: u32,
    /// `UNO_INPUT_*` event kind.
    pub kind: u32,
    /// Host timestamp in nanoseconds.
    pub timestamp_ns: u64,
    /// Pointer identifier from the host.
    pub pointer_id: u32,
    /// Pointer device kind (`0` touch, `1` pen, `2` mouse).
    pub device: u32,
    /// Pointer X in window-relative DIPs.
    pub x: f64,
    /// Pointer Y in window-relative DIPs.
    pub y: f64,
    /// Bitmask of the `UNO_INPUT_FLAG_*` constants.
    pub flags: u32,
    /// `Microsoft.UI.Input.PointerUpdateKind` value for pointer transitions.
    pub update_kind: u32,
    /// `Windows.System.VirtualKeyModifiers` bits.
    pub modifiers: u32,
    /// Wheel delta (vertical or horizontal, per `kind`).
    pub wheel_delta: i32,
    /// Pen/touch pressure (`0.0..=1.0`).
    pub pressure: f32,
    /// Pen X tilt.
    pub tilt_x: f32,
    /// Pen Y tilt.
    pub tilt_y: f32,
    /// Pen twist.
    pub twist: f32,
    /// Contact rectangle width in DIPs.
    pub contact_width: f64,
    /// Contact rectangle height in DIPs.
    pub contact_height: f64,
    /// `Windows.System.VirtualKey` value for key events.
    pub key: u32,
    /// Host scan code for key events.
    pub scan_code: u32,
    /// Auto-repeat count for key events.
    pub repeat_count: u32,
    /// IME caret start in UTF-16 code units of `text`.
    pub caret_start: u32,
    /// IME caret length in UTF-16 code units of `text`.
    pub caret_len: u32,
    /// Number of composition clauses (triples) at `clauses`.
    pub clause_count: u32,
    /// UTF-8 text for `Character` and composition events (null only when `text_len == 0`).
    pub text: *const u8,
    /// Byte length of `text`.
    pub text_len: usize,
    /// Composition clauses: `clause_count` triples of start, length, attribute.
    pub clauses: *const u32,
    /// Surface width in DIPs for `Resize` events.
    pub width: f64,
    /// Surface height in DIPs for `Resize` events.
    pub height: f64,
    /// Rasterization scale for `ScaleChanged` events.
    pub scale: f64,
}

/// Size of the first-version [`UnoInputEvent`] in bytes (through `scale`); a smaller `size` is
/// rejected.
const INPUT_EVENT_V1_SIZE: usize = std::mem::offset_of!(UnoInputEvent, scale) + size_of::<f64>();
// Fails when a field is added. Whoever adds one removes this assertion and keeps the constant: it
// is what an older host sends. `parse_event` has to change with it (see its read of the event).
const _: () = assert!(INPUT_EVENT_V1_SIZE == size_of::<UnoInputEvent>());

/// Maximum accepted `text_len` in bytes (T-05-16).
const MAX_TEXT_LEN: usize = 65_536;
/// Maximum accepted `clause_count` (T-05-16).
const MAX_CLAUSE_COUNT: usize = 1_024;

/// Host services table passed by pointer to `uno_host_services_install` (ABI-05).
///
/// Mirrors `uno_host::services::HostServices`: `size` must cover at least the first-version
/// table (through `get_hover_time_ms`) and `abi_version` must be `1`. A first-version table
/// reads the Phase 6 entries as absent; a larger host table is accepted and its tail ignored.
/// The host keeps `ctx` alive while the table is installed.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct UnoHostServices {
    /// Byte size of the host's table.
    pub size: u32,
    /// Major ABI version; must equal `1`.
    pub abi_version: u32,
    /// Host context passed to every entry.
    pub ctx: *mut c_void,
    /// Ask the host to schedule a frame for `window`.
    pub request_frame: Option<extern "C" fn(ctx: *mut c_void, window: u64)>,
    /// Ask the host to show cursor `shape` over `window`.
    pub set_cursor: Option<extern "C" fn(ctx: *mut c_void, window: u64, shape: u32)>,
    /// Ask the host to capture (`capture != 0`) or release pointer `pointer_id` on `window`.
    pub set_pointer_capture:
        Option<extern "C" fn(ctx: *mut c_void, window: u64, pointer_id: u32, capture: u32)>,
    /// Tell the host the focused element's IME state: on/off, caret rectangle and input scope.
    pub set_ime_state: Option<
        extern "C" fn(
            ctx: *mut c_void,
            window: u64,
            enabled: u32,
            caret_x: f64,
            caret_y: f64,
            caret_width: f64,
            caret_height: f64,
            input_scope: u32,
        ),
    >,
    /// Read the host's hover time in milliseconds; `0` or absent means the default.
    pub get_hover_time_ms: Option<extern "C" fn(ctx: *mut c_void) -> u32>,
    // --- Phase 6 (APP-05): appended. ---
    /// Read the OS clipboard's text: call `sink(sink_ctx, ptr, len)` and return 1, or return 0
    /// when it holds no text. The core copies the bytes before `sink` returns.
    pub clipboard_get: Option<
        extern "C" fn(
            ctx: *mut c_void,
            sink_ctx: *mut c_void,
            sink: extern "C" fn(*mut c_void, *const u8, usize),
        ) -> u32,
    >,
    /// Replace the OS clipboard's text with `ptr`/`len` (UTF-8); an empty string clears it.
    pub clipboard_set: Option<extern "C" fn(ctx: *mut c_void, ptr: *const u8, len: usize)>,
    /// `Launcher.LaunchUriAsync`: open the absolute URI `ptr`/`len`; return 1 when launched.
    pub launcher_launch_uri:
        Option<extern "C" fn(ctx: *mut c_void, ptr: *const u8, len: usize) -> u32>,
    /// The `ApplicationData` root directory: call `sink` with its absolute path and return 1.
    pub application_data_root: Option<
        extern "C" fn(
            ctx: *mut c_void,
            sink_ctx: *mut c_void,
            sink: extern "C" fn(*mut c_void, *const u8, usize),
        ) -> u32,
    >,
    /// Read the file at the absolute path `ptr`/`len` (under the application data root): call
    /// `sink` with its bytes and return 1, or return 0 when it does not exist.
    pub read_file: Option<
        extern "C" fn(
            ctx: *mut c_void,
            ptr: *const u8,
            len: usize,
            sink_ctx: *mut c_void,
            sink: extern "C" fn(*mut c_void, *const u8, usize),
        ) -> u32,
    >,
    /// `DisplayInformation` for `window`: fill `out` and return 1, or return 0 when unknown.
    pub display_information:
        Option<extern "C" fn(ctx: *mut c_void, window: u64, out: *mut UnoDisplayInfo) -> u32>,
}

/// `DisplayInformation` values a host reports for a window; mirrors
/// `uno_host::services::DisplayInfo`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct UnoDisplayInfo {
    /// `ScreenWidthInRawPixels`.
    pub screen_width_raw_pixels: u32,
    /// `ScreenHeightInRawPixels`.
    pub screen_height_raw_pixels: u32,
    /// `RawPixelsPerViewPixel` (1.0 at 96 dpi).
    pub raw_pixels_per_view_pixel: f64,
    /// `LogicalDpi` (96 x scale).
    pub logical_dpi: f64,
    /// `CurrentOrientation` (`DisplayOrientations`: Landscape = 1, Portrait = 2,
    /// LandscapeFlipped = 4, PortraitFlipped = 8).
    pub current_orientation: u32,
}

/// Size of the first-version [`UnoHostServices`] table (through `get_hover_time_ms`).
const HOST_SERVICES_V1_SIZE: usize = std::mem::offset_of!(UnoHostServices, get_hover_time_ms)
    + size_of::<Option<extern "C" fn(*mut c_void) -> u32>>();
const _: () = {
    assert!(HOST_SERVICES_V1_SIZE == uno_host::services::HOST_SERVICES_V1_SIZE as usize);
    assert!(size_of::<UnoHostServices>() == uno_host::services::HOST_SERVICES_SIZE as usize);
};

const _: () = {
    use uno_host::services::DisplayInfo;
    assert!(size_of::<UnoDisplayInfo>() == size_of::<DisplayInfo>());
    assert!(align_of::<UnoDisplayInfo>() == align_of::<DisplayInfo>());
    assert!(
        std::mem::offset_of!(UnoDisplayInfo, raw_pixels_per_view_pixel)
            == std::mem::offset_of!(DisplayInfo, raw_pixels_per_view_pixel)
    );
    assert!(
        std::mem::offset_of!(UnoDisplayInfo, current_orientation)
            == std::mem::offset_of!(DisplayInfo, current_orientation)
    );
};

/// An owned copy of the wire event, parsed and validated at the boundary.
struct ParsedEvent {
    kind: InputKind,
    timestamp_ns: u64,
    pointer_id: u32,
    device: PointerDeviceKind,
    x: f64,
    y: f64,
    flags: u32,
    update_kind: u32,
    modifiers: u32,
    pressure: f32,
    tilt_x: f32,
    tilt_y: f32,
    twist: f32,
    contact_width: f64,
    contact_height: f64,
    wheel_delta: i32,
    key: u32,
    scan_code: u32,
    repeat_count: u32,
    text: String,
    caret_start: u32,
    caret_len: u32,
    clauses: Vec<CompositionClause>,
    width: f64,
    height: f64,
    scale: f64,
}

impl ParsedEvent {
    fn as_event(&self) -> InputEvent<'_> {
        InputEvent {
            kind: self.kind,
            timestamp_ns: self.timestamp_ns,
            pointer_id: self.pointer_id,
            device: self.device,
            x: self.x,
            y: self.y,
            flags: self.flags,
            update_kind: self.update_kind,
            modifiers: self.modifiers,
            pressure: self.pressure,
            tilt_x: self.tilt_x,
            tilt_y: self.tilt_y,
            twist: self.twist,
            contact_width: self.contact_width,
            contact_height: self.contact_height,
            wheel_delta: self.wheel_delta,
            key: self.key,
            scan_code: self.scan_code,
            repeat_count: self.repeat_count,
            text: &self.text,
            caret_start: self.caret_start,
            caret_len: self.caret_len,
            clauses: &self.clauses,
            width: self.width,
            height: self.height,
            scale: self.scale,
        }
    }
}

/// Parses and validates a wire event at the boundary (T-05-16).
///
/// Reads at most `min(event.size, size_of::<UnoInputEvent>())` bytes: `size` is read first so
/// a short host struct is rejected before the rest is read. Every pointer/length pair, the
/// text and clause caps, UTF-8 and every numeric rule are checked before any state changes.
fn parse_event(event: *const UnoInputEvent) -> Result<ParsedEvent, i32> {
    if event.is_null() {
        return Err(fail(UNO_ERR_NULL_POINTER, "null input event"));
    }
    // SAFETY: non-null; `size` is the first member of the wire struct (offset 0, checked in
    // tests/c/header_smoke.c), so reading the leading u32 is within any host struct.
    let size = unsafe { std::ptr::read_unaligned(event.cast::<u32>()) };
    if (size as usize) < INPUT_EVENT_V1_SIZE {
        return Err(fail(
            UNO_ERR_INVALID_ARGUMENT,
            format!("UnoInputEvent size {size} is below the minimum {INPUT_EVENT_V1_SIZE}"),
        ));
    }
    // SAFETY: `size` is at least the core's struct size, so the caller guarantees `event` is
    // valid for reads of that many bytes; a larger host struct's tail is ignored.
    // This reads the whole structure, which is right only while it has the first-version size. Once
    // a field is added, copy only the `min(size, size_of)` bytes the host sent into a zeroed
    // structure, as `uno_host_services_install` does.
    let raw = unsafe { std::ptr::read_unaligned(event) };
    let kind = InputKind::from_u32(raw.kind)
        .ok_or_else(|| fail(UNO_ERR_INVALID_ARGUMENT, format!("unknown input kind {}", raw.kind)))?;
    let device = PointerDeviceKind::from_u32(raw.device).ok_or_else(|| {
        fail(
            UNO_ERR_INVALID_ARGUMENT,
            format!("unknown pointer device {}", raw.device),
        )
    })?;
    if raw.text_len > MAX_TEXT_LEN {
        return Err(fail(
            UNO_ERR_INVALID_ARGUMENT,
            format!("text length {} exceeds the maximum {MAX_TEXT_LEN}", raw.text_len),
        ));
    }
    let text = if raw.text_len == 0 {
        String::new()
    } else {
        if raw.text.is_null() {
            return Err(fail(
                UNO_ERR_NULL_POINTER,
                "null text pointer with non-zero text_len",
            ));
        }
        // SAFETY: non-null; the caller guarantees `text` is valid for reads of `text_len`
        // bytes for the duration of the call.
        let bytes = unsafe { std::slice::from_raw_parts(raw.text, raw.text_len) };
        std::str::from_utf8(bytes)
            .map_err(|_| fail(UNO_ERR_INVALID_ARGUMENT, "event text is not valid UTF-8"))?
            .to_owned()
    };
    let clause_count = raw.clause_count as usize;
    if clause_count > MAX_CLAUSE_COUNT {
        return Err(fail(
            UNO_ERR_INVALID_ARGUMENT,
            format!("clause count {clause_count} exceeds the maximum {MAX_CLAUSE_COUNT}"),
        ));
    }
    let mut clauses = Vec::with_capacity(clause_count);
    if clause_count > 0 {
        if raw.clauses.is_null() {
            return Err(fail(
                UNO_ERR_NULL_POINTER,
                "null clauses pointer with non-zero clause_count",
            ));
        }
        // SAFETY: non-null; `clause_count <= MAX_CLAUSE_COUNT` and the caller guarantees
        // `clauses` is valid for reads of `clause_count * 3` u32 values.
        let words = unsafe { std::slice::from_raw_parts(raw.clauses, clause_count * 3) };
        for [start, len, attribute] in words.as_chunks::<3>().0 {
            clauses.push(CompositionClause {
                start: *start,
                len: *len,
                attribute: *attribute,
            });
        }
    }
    let parsed = ParsedEvent {
        kind,
        timestamp_ns: raw.timestamp_ns,
        pointer_id: raw.pointer_id,
        device,
        x: raw.x,
        y: raw.y,
        flags: raw.flags,
        update_kind: raw.update_kind,
        modifiers: raw.modifiers,
        pressure: raw.pressure,
        tilt_x: raw.tilt_x,
        tilt_y: raw.tilt_y,
        twist: raw.twist,
        contact_width: raw.contact_width,
        contact_height: raw.contact_height,
        wheel_delta: raw.wheel_delta,
        key: raw.key,
        scan_code: raw.scan_code,
        repeat_count: raw.repeat_count,
        text,
        caret_start: raw.caret_start,
        caret_len: raw.caret_len,
        clauses,
        width: raw.width,
        height: raw.height,
        scale: raw.scale,
    };
    parsed
        .as_event()
        .validate()
        .map_err(|error| fail(UNO_ERR_INVALID_ARGUMENT, error.to_string()))?;
    Ok(parsed)
}

fn map_live_tree_error(error: LiveTreeError) -> i32 {
    let code = match error {
        LiveTreeError::NoDispatcherQueue => UNO_ERR_NOT_INITIALIZED,
        LiveTreeError::NotUIElement => UNO_ERR_TYPE_MISMATCH,
        LiveTreeError::AlreadyParented => UNO_ERR_INVALID_ARGUMENT,
        LiveTreeError::AlreadyLive => UNO_ERR_INVALID_ARGUMENT,
    };
    fail(code, error.to_string())
}

/// Installs the calling thread's host services table; a null pointer clears it.
///
/// UI thread only. The host keeps the table's `ctx` alive until it clears the table with a
/// null call or replaces it. Only the leading `size` field is read before the size check, so
/// a table smaller than the first-version table is rejected (`UNO_ERR_INVALID_ARGUMENT`)
/// without reading past its declared size. At most `min(size, sizeof(UnoHostServices))` bytes
/// are read: a first-version table (from a host built before the Phase 6 entries) is accepted
/// and reads those entries as absent. A table with another `abi_version` is rejected
/// (`UNO_ERR_INVALID_ARGUMENT`); a larger table is accepted and its tail ignored.
///
/// # Safety
/// `services` must be null or valid for reads of at least its leading `size` field (4 bytes);
/// when `size` covers the first-version table, it must be valid for reads of
/// `min(size, sizeof(UnoHostServices))` bytes for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_host_services_install(services: *const UnoHostServices) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if services.is_null() {
                uno_host::services::uninstall();
                return Ok(());
            }
            // SAFETY: non-null; the caller guarantees `services` is valid for reads of its
            // leading `size` field (4 bytes).
            let size = unsafe { std::ptr::read_unaligned::<u32>(services.cast::<u32>()) };
            if (size as usize) < HOST_SERVICES_V1_SIZE {
                return Err(fail(
                    UNO_ERR_INVALID_ARGUMENT,
                    format!(
                        "host services table size {size} is smaller than {HOST_SERVICES_V1_SIZE}"
                    ),
                ));
            }
            // Append-only growth: copy the bytes the host declared into a zeroed table, so an
            // entry past an older host's `size` reads as `None` (06-REVIEW WR-01).
            let mut raw = std::mem::MaybeUninit::<UnoHostServices>::zeroed();
            let len = (size as usize).min(size_of::<UnoHostServices>());
            // SAFETY: non-null; the caller guarantees `services` is valid for reads of
            // `min(size, sizeof)` bytes, and `raw` is a distinct local of at least `len` bytes.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    services.cast::<u8>(),
                    raw.as_mut_ptr().cast::<u8>(),
                    len,
                );
            }
            // SAFETY: every field is an integer, a raw pointer or an `Option` of a function
            // pointer, for which all-zero bytes are valid (`0`, null, `None`).
            let raw = unsafe { raw.assume_init() };
            // SAFETY: `UnoDisplayInfo` and `DisplayInfo` have the same `repr(C)` layout (asserted
            // above), so the two function pointer types have the same ABI.
            let display_information = raw.display_information.map(|f| unsafe {
                std::mem::transmute::<
                    extern "C" fn(*mut c_void, u64, *mut UnoDisplayInfo) -> u32,
                    extern "C" fn(*mut c_void, u64, *mut uno_host::services::DisplayInfo) -> u32,
                >(f)
            });
            let table = uno_host::services::HostServices {
                // The host's own size, so a first-version table reads the Phase 6 entries as
                // absent (`uno_host::services` gates them on it).
                size: size.min(uno_host::services::HOST_SERVICES_SIZE),
                abi_version: raw.abi_version,
                ctx: raw.ctx,
                request_frame: raw.request_frame,
                set_cursor: raw.set_cursor,
                set_pointer_capture: raw.set_pointer_capture,
                set_ime_state: raw.set_ime_state,
                get_hover_time_ms: raw.get_hover_time_ms,
                clipboard_get: raw.clipboard_get,
                clipboard_set: raw.clipboard_set,
                launcher_launch_uri: raw.launcher_launch_uri,
                application_data_root: raw.application_data_root,
                read_file: raw.read_file,
                display_information,
            };
            uno_host::services::install(table)
                .map_err(|error| fail(UNO_ERR_INVALID_ARGUMENT, error.to_string()))
        };
        finish(run())
    })
}

/// Writes the absolute host time of the next required pump: `0` when posted work is pending,
/// the next timer deadline otherwise, or `UINT64_MAX` when idle.
///
/// UI thread only.
///
/// # Safety
/// `out_next_wake_ns` must be valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_next_wake(out_next_wake_ns: *mut u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_next_wake_ns.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_next_wake_ns"));
            }
            let queue = current_queue().ok_or_else(|| {
                fail(
                    UNO_ERR_NOT_INITIALIZED,
                    "dispatcher queue is not available on this thread",
                )
            })?;
            let next_wake_ns = queue.next_wake().unwrap_or(u64::MAX);
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u64 write.
            unsafe { *out_next_wake_ns = next_wake_ns };
            Ok(())
        };
        finish(run())
    })
}

/// Posts `work(ctx)` to the UI thread's dispatcher. Callable from any thread.
///
/// The work item runs exactly once during a later `uno_pump` on the UI thread, and the host's
/// wake callback is invoked. The poster keeps `ctx` alive until the work item has run. A null
/// `work` pointer is `UNO_ERR_NULL_POINTER`; calling before `uno_init` is
/// `UNO_ERR_NOT_INITIALIZED`.
#[unsafe(no_mangle)]
pub extern "C" fn uno_post(
    work: Option<extern "C" fn(*mut c_void)>,
    ctx: *mut c_void,
) -> i32 {
    guard(|| {
        let Some(work) = work else {
            return fail(UNO_ERR_NULL_POINTER, "null work callback");
        };
        match post_to_ui_thread(work, ctx) {
            Ok(()) => UNO_OK,
            Err(code) => code,
        }
    })
}

/// Creates a window with a `ContentRoot` of `width` x `height` DIPs at `scale`, and writes its
/// handle to `out_window` (the same value is set as the root's host-window token).
///
/// UI thread only. `width`/`height` must be finite and non-negative and `scale` finite and
/// positive, all representable as `f32` (`UNO_ERR_INVALID_ARGUMENT`). Release the window with
/// `uno_window_destroy`.
///
/// # Safety
/// `out_window` must be valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_window_create(
    width: f64,
    height: f64,
    scale: f64,
    out_window: *mut u64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_window.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_window"));
            }
            if !width.is_finite() || !height.is_finite() || width < 0.0 || height < 0.0 {
                return Err(fail(
                    UNO_ERR_INVALID_ARGUMENT,
                    "window size must be finite and non-negative",
                ));
            }
            if !scale.is_finite() || scale <= 0.0 {
                return Err(fail(
                    UNO_ERR_INVALID_ARGUMENT,
                    "window scale must be finite and positive",
                ));
            }
            let (w, h, s) = (width as f32, height as f32, scale as f32);
            if !w.is_finite() || !h.is_finite() || !s.is_finite() || s <= 0.0 {
                return Err(fail(
                    UNO_ERR_INVALID_ARGUMENT,
                    "window size/scale out of f32 range",
                ));
            }
            let root = Rc::new(ContentRoot::new());
            root.set_size(SizeF {
                width: w,
                height: h,
            });
            root.set_rasterization_scale(s);
            let handle = handles::insert(HandleObject::Window(Rc::clone(&root)));
            root.set_host_window(handle);
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u64 write.
            unsafe { *out_window = handle };
            Ok(())
        };
        finish(run())
    })
}

/// Destroys a window created with `uno_window_create`; its handle becomes stale.
///
/// UI thread only. The window's content root leaves its live tree (`set_root_visual(None)`)
/// before the handle is released, so a surviving element is Unloaded and can enter a later
/// window. A leave failure is returned with `uno_last_error()` set and the handle stays valid.
/// A zero, stale or non-window handle is `UNO_ERR_STALE_HANDLE` or `UNO_ERR_TYPE_MISMATCH`.
#[unsafe(no_mangle)]
pub extern "C" fn uno_window_destroy(window: u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            // Check the kind before removing so a wrong-kind handle is left untouched.
            let root = handles::get_window(window)?;
            // Leave the live tree normally (captures and focus released, IN_LIVE_TREE cleared,
            // Unloaded queued) so a surviving element can re-enter a later window (WR-02). A
            // failure is reported and the handle stays valid so the caller can retry (IN-04).
            root.set_root_visual(None).map_err(map_live_tree_error)?;
            let entry = handles::remove(window)?;
            release_entry(entry);
            Ok(())
        };
        finish(run())
    })
}

/// Sets the window's root content element; `element == 0` clears it.
///
/// UI thread only. The element must be a `UIElement` with no parent that is not already
/// another window's root (`UNO_ERR_TYPE_MISMATCH` / `UNO_ERR_INVALID_ARGUMENT`); setting the
/// current content again is a no-op.
#[unsafe(no_mangle)]
pub extern "C" fn uno_window_set_content(window: u64, element: u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let root = handles::get_window(window)?;
            let content = if element == 0 {
                None
            } else {
                Some(handles::get_dependency_object(element)?)
            };
            root.set_root_visual(content).map_err(map_live_tree_error)
        };
        finish(run())
    })
}

/// Sends one input event to a window, writing whether a handler marked it handled to
/// `out_handled` (`0` or `1`).
///
/// UI thread only. The event's `size`, `kind`, `device`, pointer/length pairs, text and clause
/// caps, UTF-8 and numeric fields are validated before dispatch (T-05-16); a malformed event
/// returns a negative status with `uno_last_error()` set and changes no state. A zero, stale
/// or non-window handle is `UNO_ERR_STALE_HANDLE` / `UNO_ERR_TYPE_MISMATCH` (T-05-18).
///
/// # Safety
/// `event` must be valid for reads of its `size` bytes; `out_handled` must be valid for one
/// `i32` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_window_input(
    window: u64,
    event: *const UnoInputEvent,
    out_handled: *mut i32,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_handled.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_handled"));
            }
            let root = handles::get_window(window)?;
            let parsed = parse_event(event)?;
            let result = window_input(&root, &parsed.as_event())
                .map_err(|error| fail(UNO_ERR_INVALID_ARGUMENT, error.to_string()))?;
            // Input that invalidated layout asks the host for a frame through HostServices.
            if !uno_element::layout_is_clean(&root) {
                uno_host::services::request_frame(window);
            }
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one i32 write.
            unsafe { *out_handled = i32::from(result.handled) };
            Ok(())
        };
        finish(run())
    })
}

/// Runs one frame for the window: ticks animations, runs layout and syncs the composition
/// tree, writing whether another frame is needed to `out_needs_frame` (`0` or `1`). It raises
/// Loaded after layout, so a host that only pumps gets no Loaded.
///
/// UI thread only. Draws nothing (ABI-05 names no render export). A zero, stale or non-window
/// handle is `UNO_ERR_STALE_HANDLE` / `UNO_ERR_TYPE_MISMATCH`.
///
/// # Safety
/// `out_needs_frame` must be valid for one `i32` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_window_frame(
    window: u64,
    now_ns: u64,
    out_needs_frame: *mut i32,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_needs_frame.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_needs_frame"));
            }
            let root = handles::get_window(window)?;
            // An animation that is running or waits for its BeginTime needs a frame: `uno_next_wake`
            // reports only the dispatcher, so the host has no other way to learn that deadline. A
            // paused storyboard needs none, nor does an endless one whose element is off the tree.
            let needs_frame = prepare_frame(&root, now_ns)
                .map_err(|error| fail(UNO_ERR_INVALID_ARGUMENT, error.to_string()))?;
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one i32 write.
            unsafe { *out_needs_frame = i32::from(needs_frame) };
            Ok(())
        };
        finish(run())
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::ffi::c_void;
    use std::ptr;

    use uno_element::{EventIndex, RoutedEventArgs, UIElement};
    use uno_meta::tables::{
        EVENT_UIELEMENT_POINTERPRESSED, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_ACTUALWIDTH,
        TYPE_BORDER, TYPE_SOLIDCOLORBRUSH,
    };
    use uno_props::DependencyObject;

    use super::*;
    use crate::exports::{uno_create, uno_get_f64, uno_init, uno_set_object};

    thread_local! {
        static PRESS_COUNT: Cell<u32> = const { Cell::new(0) };
    }

    extern "C" fn on_pressed(
        _ctx: *mut c_void,
        _sender: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        PRESS_COUNT.with(|count| count.set(count.get() + 1));
        args.set_handled(true);
    }

    fn wire_event(kind: u32) -> UnoInputEvent {
        UnoInputEvent {
            size: INPUT_EVENT_V1_SIZE as u32,
            kind,
            timestamp_ns: 0,
            pointer_id: 0,
            device: 0,
            x: 0.0,
            y: 0.0,
            flags: 0,
            update_kind: 0,
            modifiers: 0,
            wheel_delta: 0,
            pressure: 0.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            twist: 0.0,
            contact_width: 0.0,
            contact_height: 0.0,
            key: 0,
            scan_code: 0,
            repeat_count: 0,
            caret_start: 0,
            caret_len: 0,
            clause_count: 0,
            text: ptr::null(),
            text_len: 0,
            clauses: ptr::null(),
            width: 0.0,
            height: 0.0,
            scale: 1.0,
        }
    }

    #[test]
    fn tracer_resize_and_pointer_press_through_window_exports() {
        PRESS_COUNT.with(|count| count.set(0));
        assert_eq!(uno_init(None, None, ptr::null_mut()), UNO_OK);

        let mut window = 0u64;
        // SAFETY: `window` is a valid out pointer.
        assert_eq!(
            unsafe { uno_window_create(200.0, 100.0, 1.0, &mut window) },
            UNO_OK
        );
        assert_ne!(window, 0);

        let mut border = 0u64;
        // SAFETY: `border` is a valid out pointer.
        assert_eq!(unsafe { uno_create(TYPE_BORDER, &mut border) }, UNO_OK);
        let mut brush = 0u64;
        // SAFETY: `brush` is a valid out pointer.
        assert_eq!(
            unsafe { uno_create(TYPE_SOLIDCOLORBRUSH, &mut brush) },
            UNO_OK
        );
        assert_eq!(
            uno_set_object(border, PROP_BORDER_BACKGROUND, brush),
            UNO_OK
        );
        assert_eq!(uno_window_set_content(window, border), UNO_OK);

        // A resize through the wire event changes the window size; the frame lays the border out.
        let mut resize = wire_event(UNO_INPUT_RESIZE);
        resize.width = 300.0;
        resize.height = 150.0;
        let mut handled = 1i32;
        // SAFETY: `resize` and `handled` are valid for the call.
        assert_eq!(
            unsafe { uno_window_input(window, &resize, &mut handled) },
            UNO_OK
        );
        assert_eq!(handled, 0);

        let mut needs_frame = 1i32;
        // SAFETY: `needs_frame` is a valid out pointer.
        assert_eq!(
            unsafe { uno_window_frame(window, 0, &mut needs_frame) },
            UNO_OK
        );
        let mut actual_width = 0.0;
        // SAFETY: `actual_width` is a valid out pointer.
        assert_eq!(
            unsafe { uno_get_f64(border, PROP_FRAMEWORKELEMENT_ACTUALWIDTH, &mut actual_width) },
            UNO_OK
        );
        assert_eq!(actual_width, 300.0, "resize reached ActualWidth");

        // Attach a Rust PointerPressed handler through the handle table.
        let border_object = handles::get_dependency_object(border).expect("border handle");
        UIElement::add_handler(
            &border_object,
            EventIndex(EVENT_UIELEMENT_POINTERPRESSED),
            on_pressed,
            ptr::null_mut(),
            None,
            false,
        );

        let mut down = wire_event(UNO_INPUT_POINTER_DOWN);
        down.pointer_id = 1;
        down.device = 2; // Mouse
        down.x = 10.0;
        down.y = 10.0;
        down.flags = UNO_INPUT_FLAG_IN_CONTACT
            | UNO_INPUT_FLAG_LEFT_BUTTON
            | UNO_INPUT_FLAG_PRIMARY;
        down.update_kind = 1; // LeftButtonPressed
        // SAFETY: `down` and `handled` are valid for the call.
        assert_eq!(
            unsafe { uno_window_input(window, &down, &mut handled) },
            UNO_OK
        );
        assert_eq!(PRESS_COUNT.with(Cell::get), 1, "handler ran once");
        assert_eq!(handled, 1, "out_handled reports the handler's Handled");

        assert_eq!(uno_window_destroy(window), UNO_OK);
        assert_eq!(crate::exports::uno_release(border), UNO_OK);
        assert_eq!(crate::exports::uno_release(brush), UNO_OK);
    }
}
