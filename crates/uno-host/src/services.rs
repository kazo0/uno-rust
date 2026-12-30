//! Host services table: the append-only vtable of calls the core makes back into its host
//! (ABI-05).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTipService_Partial.h:18 (hover-time source)
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/Devices/Input/Win32WindowWrapper.Pointers.cs
//!     (cursor and pointer-capture calls the host owns)
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Controls/TextBox/Win32ImeCaretManager.cs
//!     (IME on/off, caret rectangle and input scope)
//!
//! The table is `#[repr(C)]`, has a leading `size` and `abi_version`, and holds `extern "C"`
//! function pointers plus one context pointer — never stored closures (binary-size rules,
//! ADR 0003). A host installs one table per UI thread with [`install`]; the core calls the
//! free functions in this module, which copy the table out of the thread-local cell before
//! invoking a callback so no borrow is held across the call. An absent table, or an absent
//! entry in an installed table, is a no-op; [`hover_time_ms`] then returns
//! [`DEFAULT_HOVER_TIME_MS`] (WinUI's `SPI_GETMOUSEHOVERTIME` fallback, assumption A6).
//!
//! Append-only: a later version grows the table at the end and bumps
//! [`HOST_SERVICES_ABI_VERSION`] only for an incompatible change. A table larger than this
//! core knows is accepted and its tail ignored; a table smaller than the first version or
//! carrying another major version is rejected. `size` is what makes an append safe.
//!
//! Phase 6 (APP-05, D-07) appends the OS side effects of the `Windows.*` subset: clipboard
//! get/set, `Launcher.LaunchUri`, the `ApplicationData` root directory, reading a file under
//! that root, and `DisplayInformation`. Strings cross as UTF-8 pointer + length; a host
//! returns a string by calling the core's [`StrSink`] with the `sink_ctx` it was given, and
//! the bytes are copied before the callback returns.

use std::cell::Cell;
use std::ffi::c_void;

/// Major version of the [`HostServices`] layout this core understands.
pub const HOST_SERVICES_ABI_VERSION: u32 = 1;

/// Hover time used when the host supplies none (WinUI `SPI_GETMOUSEHOVERTIME` fallback, A6).
pub const DEFAULT_HOVER_TIME_MS: u32 = 400;

/// Size of the first-version [`HostServices`] table in bytes (through `get_hover_time_ms`);
/// a smaller table is rejected. Tables of this size predate the Phase 6 entries, which then
/// read as absent.
pub const HOST_SERVICES_V1_SIZE: u32 = (std::mem::offset_of!(HostServices, get_hover_time_ms)
    + std::mem::size_of::<Option<extern "C" fn(*mut c_void) -> u32>>()) as u32;

/// Size of the current [`HostServices`] table in bytes (Phase 6 entries included).
pub const HOST_SERVICES_SIZE: u32 = std::mem::size_of::<HostServices>() as u32;
const _: () = assert!(HOST_SERVICES_V1_SIZE < HOST_SERVICES_SIZE);

/// Size of the table through the last Phase 6 entry, `display_information`. A table of at least
/// this size carries all Phase 6 entries, however long [`HostServices`] is by now.
const HOST_SERVICES_PHASE6_SIZE: u32 = (std::mem::offset_of!(HostServices, display_information)
    + std::mem::size_of::<Option<extern "C" fn(*mut c_void, u64, *mut DisplayInfo) -> u32>>()) as u32;
// Fails when a field is added. Whoever adds one removes this assertion and keeps the constant: it
// is what an older host sends. The new entry needs a size and a check of its own.
const _: () = assert!(HOST_SERVICES_PHASE6_SIZE == HOST_SERVICES_SIZE);

/// Receives a UTF-8 string from the host: `sink_ctx` is the value the core passed, `ptr`/`len`
/// the bytes. The core copies the bytes before returning; invalid UTF-8 is dropped.
pub type StrSink = extern "C" fn(sink_ctx: *mut c_void, ptr: *const u8, len: usize);

/// Receives bytes from the host (a file's content); copied before the callback returns.
pub type BytesSink = extern "C" fn(sink_ctx: *mut c_void, ptr: *const u8, len: usize);

/// `DisplayInformation` values the host reports for a window (D-07).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayInfo {
    /// `ScreenWidthInRawPixels`.
    pub screen_width_raw_pixels: u32,
    /// `ScreenHeightInRawPixels`.
    pub screen_height_raw_pixels: u32,
    /// `RawPixelsPerViewPixel` (the scale: 1.0 at 96 dpi).
    pub raw_pixels_per_view_pixel: f64,
    /// `LogicalDpi` (96 x scale).
    pub logical_dpi: f64,
    /// `CurrentOrientation` (`DisplayOrientations`: Landscape = 1, Portrait = 2,
    /// LandscapeFlipped = 4, PortraitFlipped = 8).
    pub current_orientation: u32,
}

/// Host callbacks the core invokes. `ctx` is the host's context pointer and stays valid for
/// as long as the table is installed. Every entry is optional; `None` is a no-op.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct HostServices {
    /// Byte size of the host's table; at least [`HOST_SERVICES_V1_SIZE`].
    pub size: u32,
    /// Major ABI version; must equal [`HOST_SERVICES_ABI_VERSION`].
    pub abi_version: u32,
    /// Host context passed to every entry.
    pub ctx: *mut c_void,
    /// Ask the host to schedule a frame for `window`.
    pub request_frame: Option<extern "C" fn(ctx: *mut c_void, window: u64)>,
    /// Ask the host to show cursor `shape` (`InputSystemCursorShape` value) over `window`.
    pub set_cursor: Option<extern "C" fn(ctx: *mut c_void, window: u64, shape: u32)>,
    /// Ask the host to capture (`capture != 0`) or release pointer `pointer_id` on `window`.
    pub set_pointer_capture:
        Option<extern "C" fn(ctx: *mut c_void, window: u64, pointer_id: u32, capture: u32)>,
    /// Tell the host the focused element's IME state: on/off, caret rectangle in DIPs and
    /// input scope value.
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
    /// Read the host's hover time in milliseconds; `0` or absent means use the default.
    pub get_hover_time_ms: Option<extern "C" fn(ctx: *mut c_void) -> u32>,
    // --- Phase 6 (APP-05, D-07): append-only from here. ---
    /// Read the OS clipboard's text: call `sink(sink_ctx, ptr, len)` and return 1, or return 0
    /// when the clipboard holds no text.
    pub clipboard_get:
        Option<extern "C" fn(ctx: *mut c_void, sink_ctx: *mut c_void, sink: StrSink) -> u32>,
    /// Replace the OS clipboard's text with `ptr`/`len` (UTF-8); an empty string clears it.
    pub clipboard_set: Option<extern "C" fn(ctx: *mut c_void, ptr: *const u8, len: usize)>,
    /// `Launcher.LaunchUriAsync`: open the absolute URI `ptr`/`len`; return 1 when launched.
    pub launcher_launch_uri: Option<extern "C" fn(ctx: *mut c_void, ptr: *const u8, len: usize) -> u32>,
    /// The `ApplicationData` root directory: call `sink` with its absolute path and return 1.
    pub application_data_root:
        Option<extern "C" fn(ctx: *mut c_void, sink_ctx: *mut c_void, sink: StrSink) -> u32>,
    /// Read the file at the absolute path `ptr`/`len` (under the application data root): call
    /// `sink` with its bytes and return 1, or return 0 when it does not exist.
    pub read_file: Option<
        extern "C" fn(
            ctx: *mut c_void,
            ptr: *const u8,
            len: usize,
            sink_ctx: *mut c_void,
            sink: BytesSink,
        ) -> u32,
    >,
    /// `DisplayInformation` for `window`: fill `out` and return 1, or return 0 when unknown.
    pub display_information:
        Option<extern "C" fn(ctx: *mut c_void, window: u64, out: *mut DisplayInfo) -> u32>,
}

impl HostServices {
    /// A current-size table with every entry absent; hosts fill the entries they supply.
    pub const EMPTY: HostServices = HostServices {
        size: HOST_SERVICES_SIZE,
        abi_version: HOST_SERVICES_ABI_VERSION,
        ctx: std::ptr::null_mut(),
        request_frame: None,
        set_cursor: None,
        set_pointer_capture: None,
        set_ime_state: None,
        get_hover_time_ms: None,
        clipboard_get: None,
        clipboard_set: None,
        launcher_launch_uri: None,
        application_data_root: None,
        read_file: None,
        display_information: None,
    };
}

/// Why [`install`] refused a host's table (T-05-04).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServicesError {
    /// The table's `size` is below the first-version size.
    TooSmall {
        /// The size the host reported.
        size: u32,
        /// The minimum accepted size.
        minimum: u32,
    },
    /// The table's `abi_version` is not the major version this core speaks.
    UnsupportedVersion {
        /// The version the host reported.
        abi_version: u32,
        /// The version this core supports.
        supported: u32,
    },
}

impl std::fmt::Display for ServicesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ServicesError::TooSmall { size, minimum } => {
                write!(f, "HostServices table size {size} is below the minimum {minimum}")
            }
            ServicesError::UnsupportedVersion { abi_version, supported } => {
                write!(f, "HostServices ABI version {abi_version} is not supported (expected {supported})")
            }
        }
    }
}

impl std::error::Error for ServicesError {}

thread_local! {
    static HOST_SERVICES: Cell<Option<HostServices>> = const { Cell::new(None) };
}

/// Installs the calling thread's host services table, replacing any previous one.
///
/// Rejects a table smaller than [`HOST_SERVICES_V1_SIZE`] or carrying a major version other
/// than [`HOST_SERVICES_ABI_VERSION`]. A larger table is accepted and its tail ignored.
pub fn install(services: HostServices) -> Result<(), ServicesError> {
    if services.size < HOST_SERVICES_V1_SIZE {
        return Err(ServicesError::TooSmall {
            size: services.size,
            minimum: HOST_SERVICES_V1_SIZE,
        });
    }
    if services.abi_version != HOST_SERVICES_ABI_VERSION {
        return Err(ServicesError::UnsupportedVersion {
            abi_version: services.abi_version,
            supported: HOST_SERVICES_ABI_VERSION,
        });
    }
    HOST_SERVICES.with(|slot| slot.set(Some(services)));
    Ok(())
}

/// Uninstalls the calling thread's host services table (every wrapper becomes a no-op).
pub fn uninstall() {
    HOST_SERVICES.with(|slot| slot.set(None));
}

/// Copies the installed table out of the thread-local cell so no borrow is held across a call.
fn current() -> Option<HostServices> {
    HOST_SERVICES.with(|slot| slot.get())
}

/// Asks the host to schedule a frame for `window`. No-op without a table or entry.
pub fn request_frame(window: u64) {
    if let Some(services) = current()
        && let Some(callback) = services.request_frame
    {
        callback(services.ctx, window);
    }
}

/// Asks the host to show cursor `shape` over `window`. No-op without a table or entry.
pub fn set_cursor(window: u64, shape: u32) {
    if let Some(services) = current()
        && let Some(callback) = services.set_cursor
    {
        callback(services.ctx, window, shape);
    }
}

/// Asks the host to capture or release pointer `pointer_id` on `window`. No-op without a
/// table or entry.
pub fn set_pointer_capture(window: u64, pointer_id: u32, capture: bool) {
    if let Some(services) = current()
        && let Some(callback) = services.set_pointer_capture
    {
        callback(services.ctx, window, pointer_id, u32::from(capture));
    }
}

/// Tells the host the focused element's IME state. No-op without a table or entry.
#[allow(clippy::too_many_arguments)]
pub fn set_ime_state(
    window: u64,
    enabled: bool,
    caret_x: f64,
    caret_y: f64,
    caret_width: f64,
    caret_height: f64,
    input_scope: u32,
) {
    if let Some(services) = current()
        && let Some(callback) = services.set_ime_state
    {
        callback(
            services.ctx,
            window,
            u32::from(enabled),
            caret_x,
            caret_y,
            caret_width,
            caret_height,
            input_scope,
        );
    }
}

/// The host's hover time in milliseconds, or [`DEFAULT_HOVER_TIME_MS`] when no table is
/// installed, the entry is absent, or the host returns `0`.
pub fn hover_time_ms() -> u32 {
    let Some(services) = current() else {
        return DEFAULT_HOVER_TIME_MS;
    };
    let Some(callback) = services.get_hover_time_ms else {
        return DEFAULT_HOVER_TIME_MS;
    };
    let ms = callback(services.ctx);
    if ms == 0 { DEFAULT_HOVER_TIME_MS } else { ms }
}

extern "C" fn collect_string(sink_ctx: *mut c_void, ptr: *const u8, len: usize) {
    if sink_ctx.is_null() || (ptr.is_null() && len != 0) {
        return;
    }
    let bytes = if len == 0 {
        &[][..]
    } else {
        // SAFETY: the host passes `ptr` valid for `len` bytes for the duration of this call.
        unsafe { std::slice::from_raw_parts(ptr, len) }
    };
    // SAFETY: `sink_ctx` is the `&mut Option<Vec<u8>>` the wrapper below passed and still owns.
    let out = unsafe { &mut *sink_ctx.cast::<Option<Vec<u8>>>() };
    *out = Some(bytes.to_vec());
}

/// The installed table when it is large enough to carry the Phase 6 entries; a first-version
/// table (from a host built before them) reads them as absent.
fn current_phase6() -> Option<HostServices> {
    current().filter(|services| services.size >= HOST_SERVICES_PHASE6_SIZE)
}

/// Calls a sink-style entry and returns the bytes the host delivered when it returned 1.
fn receive(call: impl FnOnce(*mut c_void, StrSink) -> u32) -> Option<Vec<u8>> {
    let mut out: Option<Vec<u8>> = None;
    let found = call(std::ptr::from_mut(&mut out).cast(), collect_string);
    if found == 0 { None } else { out }
}

/// The OS clipboard's text, or `None` without an entry, without text, or with invalid UTF-8.
pub fn clipboard_get() -> Option<String> {
    let services = current_phase6()?;
    let callback = services.clipboard_get?;
    receive(|sink_ctx, sink| callback(services.ctx, sink_ctx, sink))
        .and_then(|bytes| String::from_utf8(bytes).ok())
}

/// Replaces the OS clipboard's text (`""` clears it). Returns whether a host entry ran.
pub fn clipboard_set(text: &str) -> bool {
    match current_phase6().and_then(|services| services.clipboard_set.map(|cb| (services.ctx, cb))) {
        Some((ctx, callback)) => {
            callback(ctx, text.as_ptr(), text.len());
            true
        }
        None => false,
    }
}

/// Asks the host to launch `uri`. `None` without an entry, else whether it launched.
pub fn launch_uri(uri: &str) -> Option<bool> {
    let services = current_phase6()?;
    let callback = services.launcher_launch_uri?;
    Some(callback(services.ctx, uri.as_ptr(), uri.len()) != 0)
}

/// The host's `ApplicationData` root directory, or `None` without an entry.
pub fn application_data_root() -> Option<String> {
    let services = current_phase6()?;
    let callback = services.application_data_root?;
    receive(|sink_ctx, sink| callback(services.ctx, sink_ctx, sink))
        .and_then(|bytes| String::from_utf8(bytes).ok())
}

/// Reads the file at `path` through the host. `None` without an entry or when it is missing.
pub fn read_file(path: &str) -> Option<Vec<u8>> {
    let services = current_phase6()?;
    let callback = services.read_file?;
    receive(|sink_ctx, sink| callback(services.ctx, path.as_ptr(), path.len(), sink_ctx, sink))
}

/// `DisplayInformation` for `window`, or `None` without an entry or when the host has none.
pub fn display_information(window: u64) -> Option<DisplayInfo> {
    let services = current_phase6()?;
    let callback = services.display_information?;
    let mut info = DisplayInfo {
        screen_width_raw_pixels: 0,
        screen_height_raw_pixels: 0,
        raw_pixels_per_view_pixel: 0.0,
        logical_dpi: 0.0,
        current_orientation: 0,
    };
    (callback(services.ctx, window, &raw mut info) != 0).then_some(info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Clone, Debug, PartialEq)]
    enum Call {
        Frame(u64),
        Cursor(u64, u32),
        Capture(u64, u32, u32),
        Ime(u64, u32, f64, f64, f64, f64, u32),
        Hover,
    }

    thread_local! {
        static CALLS: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
    }

    fn record(call: Call) {
        CALLS.with(|calls| calls.borrow_mut().push(call));
    }

    fn take_calls() -> Vec<Call> {
        CALLS.with(|calls| std::mem::take(&mut *calls.borrow_mut()))
    }

    extern "C" fn on_frame(ctx: *mut c_void, window: u64) {
        assert_eq!(ctx as usize, 0x1234);
        record(Call::Frame(window));
    }

    extern "C" fn on_cursor(ctx: *mut c_void, window: u64, shape: u32) {
        assert_eq!(ctx as usize, 0x1234);
        record(Call::Cursor(window, shape));
    }

    extern "C" fn on_capture(ctx: *mut c_void, window: u64, pointer_id: u32, capture: u32) {
        assert_eq!(ctx as usize, 0x1234);
        record(Call::Capture(window, pointer_id, capture));
    }

    #[allow(clippy::too_many_arguments)]
    extern "C" fn on_ime(
        ctx: *mut c_void,
        window: u64,
        enabled: u32,
        caret_x: f64,
        caret_y: f64,
        caret_width: f64,
        caret_height: f64,
        input_scope: u32,
    ) {
        assert_eq!(ctx as usize, 0x1234);
        record(Call::Ime(
            window, enabled, caret_x, caret_y, caret_width, caret_height, input_scope,
        ));
    }

    extern "C" fn on_hover(ctx: *mut c_void) -> u32 {
        assert_eq!(ctx as usize, 0x1234);
        record(Call::Hover);
        750
    }

    fn full_table() -> HostServices {
        HostServices {
            size: HOST_SERVICES_V1_SIZE,
            ctx: 0x1234 as *mut c_void,
            request_frame: Some(on_frame),
            set_cursor: Some(on_cursor),
            set_pointer_capture: Some(on_capture),
            set_ime_state: Some(on_ime),
            get_hover_time_ms: Some(on_hover),
            ..HostServices::EMPTY
        }
    }

    #[test]
    fn installed_entries_receive_the_arguments_given() {
        uninstall();
        take_calls();
        assert_eq!(install(full_table()), Ok(()));

        request_frame(7);
        set_cursor(7, 5);
        set_pointer_capture(7, 3, true);
        set_pointer_capture(7, 3, false);
        set_ime_state(7, true, 1.5, 2.5, 3.5, 4.5, 9);
        assert_eq!(hover_time_ms(), 750);

        assert_eq!(
            take_calls(),
            vec![
                Call::Frame(7),
                Call::Cursor(7, 5),
                Call::Capture(7, 3, 1),
                Call::Capture(7, 3, 0),
                Call::Ime(7, 1, 1.5, 2.5, 3.5, 4.5, 9),
                Call::Hover,
            ]
        );
        uninstall();
    }

    #[test]
    fn absent_entries_and_absent_table_are_no_ops() {
        uninstall();
        take_calls();
        // No table installed: every wrapper no-ops and hover time is the default.
        request_frame(1);
        set_cursor(1, 2);
        set_pointer_capture(1, 2, true);
        set_ime_state(1, true, 0.0, 0.0, 0.0, 0.0, 0);
        assert_eq!(hover_time_ms(), DEFAULT_HOVER_TIME_MS);
        assert!(take_calls().is_empty());

        // Installed table with every entry absent: still no-ops.
        let empty = HostServices::EMPTY;
        assert_eq!(install(empty), Ok(()));
        request_frame(1);
        set_cursor(1, 2);
        set_pointer_capture(1, 2, true);
        set_ime_state(1, true, 0.0, 0.0, 0.0, 0.0, 0);
        assert_eq!(hover_time_ms(), DEFAULT_HOVER_TIME_MS);
        assert!(take_calls().is_empty());
        uninstall();
    }

    #[test]
    fn zero_hover_time_from_host_falls_back_to_default() {
        uninstall();
        extern "C" fn zero(_: *mut c_void) -> u32 {
            0
        }
        let table = HostServices {
            get_hover_time_ms: Some(zero),
            ..full_table()
        };
        assert_eq!(install(table), Ok(()));
        assert_eq!(hover_time_ms(), DEFAULT_HOVER_TIME_MS);
        uninstall();
    }

    #[test]
    fn install_rejects_too_small_table() {
        uninstall();
        let mut table = full_table();
        table.size = HOST_SERVICES_V1_SIZE - 1;
        assert_eq!(
            install(table),
            Err(ServicesError::TooSmall {
                size: HOST_SERVICES_V1_SIZE - 1,
                minimum: HOST_SERVICES_V1_SIZE,
            })
        );
        // The rejected table was not installed.
        assert_eq!(hover_time_ms(), DEFAULT_HOVER_TIME_MS);
    }

    #[test]
    fn install_rejects_other_major_version() {
        uninstall();
        let mut table = full_table();
        table.abi_version = HOST_SERVICES_ABI_VERSION + 1;
        assert_eq!(
            install(table),
            Err(ServicesError::UnsupportedVersion {
                abi_version: HOST_SERVICES_ABI_VERSION + 1,
                supported: HOST_SERVICES_ABI_VERSION,
            })
        );
        assert_eq!(hover_time_ms(), DEFAULT_HOVER_TIME_MS);
    }

    #[test]
    fn install_accepts_a_larger_table_and_ignores_its_tail() {
        uninstall();
        let mut table = full_table();
        table.size = HOST_SERVICES_V1_SIZE + 64;
        assert_eq!(install(table), Ok(()));
        request_frame(4);
        assert_eq!(take_calls(), vec![Call::Frame(4)]);
        uninstall();
    }

    extern "C" fn host_clipboard_get(_ctx: *mut c_void, sink_ctx: *mut c_void, sink: StrSink) -> u32 {
        let text = CLIPBOARD.with(|c| c.borrow().clone());
        match text {
            Some(text) => {
                sink(sink_ctx, text.as_ptr(), text.len());
                1
            }
            None => 0,
        }
    }

    extern "C" fn host_clipboard_set(_ctx: *mut c_void, ptr: *const u8, len: usize) {
        // SAFETY: the core passes a valid UTF-8 buffer of `len` bytes.
        let text = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(ptr, len)) };
        CLIPBOARD.with(|c| *c.borrow_mut() = Some(text.to_string()));
    }

    extern "C" fn host_launch(_ctx: *mut c_void, ptr: *const u8, len: usize) -> u32 {
        // SAFETY: as above.
        let uri = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(ptr, len)) };
        u32::from(uri.starts_with("https:"))
    }

    extern "C" fn host_root(_ctx: *mut c_void, sink_ctx: *mut c_void, sink: StrSink) -> u32 {
        let root = "C:/data/app";
        sink(sink_ctx, root.as_ptr(), root.len());
        1
    }

    extern "C" fn host_read(
        _ctx: *mut c_void,
        ptr: *const u8,
        len: usize,
        sink_ctx: *mut c_void,
        sink: BytesSink,
    ) -> u32 {
        // SAFETY: as above.
        let path = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(ptr, len)) };
        if path == "C:/data/app/LocalState/a.txt" {
            sink(sink_ctx, b"abc".as_ptr(), 3);
            1
        } else {
            0
        }
    }

    extern "C" fn host_display(_ctx: *mut c_void, window: u64, out: *mut DisplayInfo) -> u32 {
        // SAFETY: the core passes a valid out pointer.
        unsafe {
            *out = DisplayInfo {
                screen_width_raw_pixels: 2560,
                screen_height_raw_pixels: 1440,
                raw_pixels_per_view_pixel: 1.5,
                logical_dpi: 144.0,
                current_orientation: window as u32,
            };
        }
        1
    }

    thread_local! {
        static CLIPBOARD: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    #[test]
    fn phase6_entries_round_trip_strings_bytes_and_display_info() {
        uninstall();
        // Without a table every Phase 6 wrapper reports "no host".
        assert_eq!(clipboard_get(), None);
        assert!(!clipboard_set("x"));
        assert_eq!(launch_uri("https://a"), None);
        assert_eq!(application_data_root(), None);
        assert_eq!(read_file("C:/data/app/LocalState/a.txt"), None);
        assert_eq!(display_information(1), None);

        let table = HostServices {
            clipboard_get: Some(host_clipboard_get),
            clipboard_set: Some(host_clipboard_set),
            launcher_launch_uri: Some(host_launch),
            application_data_root: Some(host_root),
            read_file: Some(host_read),
            display_information: Some(host_display),
            ..HostServices::EMPTY
        };
        assert_eq!(install(table), Ok(()));
        assert_eq!(clipboard_get(), None, "empty OS clipboard");
        assert!(clipboard_set("héllo"));
        assert_eq!(clipboard_get().as_deref(), Some("héllo"));
        assert_eq!(launch_uri("https://platform.uno"), Some(true));
        assert_eq!(launch_uri("mailto:a@b"), Some(false));
        assert_eq!(application_data_root().as_deref(), Some("C:/data/app"));
        assert_eq!(read_file("C:/data/app/LocalState/a.txt").as_deref(), Some(&b"abc"[..]));
        assert_eq!(read_file("C:/data/app/LocalState/missing"), None);
        let info = display_information(1).expect("display info");
        assert_eq!((info.screen_width_raw_pixels, info.logical_dpi, info.current_orientation), (2560, 144.0, 1));
        uninstall();
    }

    /// The size a host built with the Phase 6 header sends. A literal, so that a field added to
    /// the table cannot move it.
    #[cfg(target_pointer_width = "64")]
    #[test]
    fn a_table_of_the_phase6_size_keeps_its_entries() {
        uninstall();
        let table = HostServices {
            size: 104,
            display_information: Some(host_display),
            ..HostServices::EMPTY
        };
        assert_eq!(install(table), Ok(()));
        assert_eq!(HOST_SERVICES_PHASE6_SIZE, 104);
        assert!(display_information(1).is_some());
        assert_eq!(install(HostServices { size: 103, ..table }), Ok(()));
        assert_eq!(display_information(1), None, "the last entry is not complete");
        uninstall();
    }

    #[test]
    fn a_first_version_sized_table_is_accepted_and_reads_phase6_entries_as_absent() {
        uninstall();
        let table = HostServices {
            size: HOST_SERVICES_V1_SIZE,
            clipboard_get: Some(host_clipboard_get),
            ..HostServices::EMPTY
        };
        assert_eq!(install(table), Ok(()));
        CLIPBOARD.with(|c| *c.borrow_mut() = Some("os".to_string()));
        assert_eq!(clipboard_get(), None, "entries past the declared size are not read");
        uninstall();
    }
}
