//! Host-contract exports called before `uno_init` (ABI-05): every UI-thread export and
//! `uno_post` return `UNO_ERR_NOT_INITIALIZED`.
//!
//! Own test binary: `uno_init` records its thread process-wide, so the not-initialized state
//! is only observable in a process where no test has initialised yet.

use std::ffi::c_void;
use std::ptr;

use uno_capi::*;

extern "C" fn noop(_: *mut c_void) {}

fn event(kind: u32) -> UnoInputEvent {
    UnoInputEvent {
        size: std::mem::size_of::<UnoInputEvent>() as u32,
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
fn exports_before_uno_init_return_not_initialized() {
    let valid = event(UNO_INPUT_POINTER_MOVE);
    let mut handled = 0i32;
    // SAFETY: `valid` and `handled` are valid for the call.
    assert_eq!(
        unsafe { uno_window_input(0, &valid, &mut handled) },
        UNO_ERR_NOT_INITIALIZED
    );
    let mut needs_frame = 0i32;
    // SAFETY: `needs_frame` is a valid out pointer.
    assert_eq!(
        unsafe { uno_window_frame(0, 0, &mut needs_frame) },
        UNO_ERR_NOT_INITIALIZED
    );
    let mut next = 0u64;
    // SAFETY: `next` is a valid out pointer.
    assert_eq!(unsafe { uno_next_wake(&mut next) }, UNO_ERR_NOT_INITIALIZED);
    let mut window = 0u64;
    // SAFETY: `window` is a valid out pointer.
    assert_eq!(
        unsafe { uno_window_create(10.0, 10.0, 1.0, &mut window) },
        UNO_ERR_NOT_INITIALIZED
    );
    assert_eq!(uno_window_destroy(0), UNO_ERR_NOT_INITIALIZED);
    assert_eq!(uno_window_set_content(0, 0), UNO_ERR_NOT_INITIALIZED);
    // SAFETY: null clears the table, but the call is refused before init.
    assert_eq!(
        unsafe { uno_host_services_install(ptr::null()) },
        UNO_ERR_NOT_INITIALIZED
    );
    assert_eq!(uno_post(Some(noop), ptr::null_mut()), UNO_ERR_NOT_INITIALIZED);
}
