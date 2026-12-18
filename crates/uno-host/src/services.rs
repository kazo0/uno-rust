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
//! carrying another major version is rejected. Clipboard entries are Phase 6 and append
//! then; `size` is what makes that append safe.

use std::cell::Cell;
use std::ffi::c_void;

/// Major version of the [`HostServices`] layout this core understands.
pub const HOST_SERVICES_ABI_VERSION: u32 = 1;

/// Hover time used when the host supplies none (WinUI `SPI_GETMOUSEHOVERTIME` fallback, A6).
pub const DEFAULT_HOVER_TIME_MS: u32 = 400;

/// Size of the first-version [`HostServices`] table in bytes; a smaller table is rejected.
pub const HOST_SERVICES_V1_SIZE: u32 = std::mem::size_of::<HostServices>() as u32;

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
            abi_version: HOST_SERVICES_ABI_VERSION,
            ctx: 0x1234 as *mut c_void,
            request_frame: Some(on_frame),
            set_cursor: Some(on_cursor),
            set_pointer_capture: Some(on_capture),
            set_ime_state: Some(on_ime),
            get_hover_time_ms: Some(on_hover),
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
        let empty = HostServices {
            size: HOST_SERVICES_V1_SIZE,
            abi_version: HOST_SERVICES_ABI_VERSION,
            ctx: std::ptr::null_mut(),
            request_frame: None,
            set_cursor: None,
            set_pointer_capture: None,
            set_ime_state: None,
            get_hover_time_ms: None,
        };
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
}
