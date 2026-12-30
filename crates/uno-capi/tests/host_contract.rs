//! Host-contract exports-only tests (ABI-05): the boundary validation suite for
//! `uno_window_input`, the pump contract (`uno_next_wake`, `uno_post`), the `HostServices`
//! table and the window lifecycle. Every call goes through the exported C ABI.
//!
//! The exports share one process-wide poster slot, so this binary serialises its tests on
//! `TEST_LOCK`; each test thread still calls `uno_init` to become a UI thread.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use uno_base::{Strong, Weak};
use uno_capi::*;
use uno_dispatch::DispatcherQueueTimer;
use uno_element::Storyboard;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_FRAMEWORKELEMENT_LOADED, EVENT_FRAMEWORKELEMENT_LOADING,
    PROP_BORDER_BACKGROUND, PROP_DOUBLEANIMATION_TO, PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_TIMELINE_BEGINTIME,
    PROP_TIMELINE_REPEATBEHAVIOR, TYPE_BORDER, TYPE_SOLIDCOLORBRUSH,
};
use uno_props::{DependencyObject, StructValue, Value};
use uno_types::RepeatBehavior;
use uno_xaml::uno_anim::DoubleAnimation;

static TEST_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn init() {
    assert_eq!(uno_init(None, None, ptr::null_mut()), UNO_OK);
}

fn last_error() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: `buf` is valid for writes of its length.
    let len = unsafe { uno_last_error(buf.as_mut_ptr(), buf.len()) };
    assert!(len >= 0, "uno_last_error returned {len}");
    String::from_utf8(buf[..len as usize].to_vec()).unwrap()
}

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

fn create(type_id: u32) -> u64 {
    let mut handle = 0u64;
    // SAFETY: `handle` is a valid out pointer.
    let status = unsafe { uno_create(type_id, &mut handle) };
    assert_eq!(status, UNO_OK, "create type {type_id}");
    assert_ne!(handle, 0);
    handle
}

fn create_window(width: f64, height: f64) -> u64 {
    let mut window = 0u64;
    // SAFETY: `window` is a valid out pointer.
    let status = unsafe { uno_window_create(width, height, 1.0, &mut window) };
    assert_eq!(status, UNO_OK);
    assert_ne!(window, 0);
    window
}

fn send(window: u64, event: &UnoInputEvent) -> i32 {
    let mut handled = 0i32;
    // SAFETY: `event` and `handled` are valid for the call.
    unsafe { uno_window_input(window, event, &mut handled) }
}

fn send_handled(window: u64, event: &UnoInputEvent) -> (i32, i32) {
    let mut handled = 0i32;
    // SAFETY: `event` and `handled` are valid for the call.
    let status = unsafe { uno_window_input(window, event, &mut handled) };
    (status, handled)
}

fn frame(window: u64) -> (i32, i32) {
    frame_at(window, 0)
}

fn frame_at(window: u64, now_ms: u64) -> (i32, i32) {
    let mut needs_frame = 0i32;
    // SAFETY: `needs_frame` is a valid out pointer.
    let status = unsafe { uno_window_frame(window, now_ms * 1_000_000, &mut needs_frame) };
    (status, needs_frame)
}

fn actual_width(border: u64) -> f64 {
    let mut width = 0.0;
    // SAFETY: `width` is a valid out pointer.
    let status = unsafe { uno_get_f64(border, PROP_FRAMEWORKELEMENT_ACTUALWIDTH, &mut width) };
    assert_eq!(status, UNO_OK);
    width
}

/// A border with a background brush (so hit testing hits it) set as the window content.
fn border_content(window: u64) -> u64 {
    let border = create(TYPE_BORDER);
    let brush = create(TYPE_SOLIDCOLORBRUSH);
    assert_eq!(uno_set_object(border, PROP_BORDER_BACKGROUND, brush), UNO_OK);
    assert_eq!(uno_release(brush), UNO_OK);
    assert_eq!(uno_window_set_content(window, border), UNO_OK);
    border
}

fn resize_event(width: f64, height: f64) -> UnoInputEvent {
    let mut resize = event(UNO_INPUT_RESIZE);
    resize.width = width;
    resize.height = height;
    resize
}

fn assert_rejected(status: i32, what: &str) {
    assert!(status < 0, "{what} must be rejected, got {status}");
    assert!(
        !last_error().is_empty(),
        "{what} rejection must set uno_last_error"
    );
}

#[test]
fn null_event_and_out_pointers_return_error_without_crash() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);
    let valid = event(UNO_INPUT_POINTER_MOVE);

    let mut handled = 0i32;
    // SAFETY: null event pointer is explicitly allowed to be rejected.
    assert_rejected(
        unsafe { uno_window_input(window, ptr::null(), &mut handled) },
        "null event pointer",
    );
    assert_rejected(
        unsafe { uno_window_input(window, &valid, ptr::null_mut()) },
        "null out_handled",
    );
    assert_rejected(
        unsafe { uno_next_wake(ptr::null_mut()) },
        "null out_next_wake_ns",
    );
    assert_rejected(
        unsafe { uno_window_frame(window, 0, ptr::null_mut()) },
        "null out_needs_frame",
    );
    assert_rejected(
        unsafe { uno_window_create(10.0, 10.0, 1.0, ptr::null_mut()) },
        "null out_window",
    );
    assert_rejected(uno_post(None, ptr::null_mut()), "null work");
    // SAFETY: null clears the installed table.
    assert_eq!(unsafe { uno_host_services_install(ptr::null()) }, UNO_OK);
    assert_eq!(uno_window_destroy(window), UNO_OK);
}

#[test]
fn malformed_event_size_smaller_than_v1_is_rejected_and_larger_tail_ignored() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);

    let mut small = event(UNO_INPUT_POINTER_MOVE);
    small.size = (std::mem::size_of::<UnoInputEvent>() - 1) as u32;
    assert_rejected(send(window, &small), "event size below v1");

    small.size = 4;
    assert_rejected(send(window, &small), "event size 4");

    #[repr(C)]
    struct LargerEvent {
        event: UnoInputEvent,
        tail: [u8; 16],
    }
    let mut large = LargerEvent {
        event: event(UNO_INPUT_POINTER_MOVE),
        tail: [0; 16],
    };
    large.event.size = std::mem::size_of::<LargerEvent>() as u32;
    let (status, _) = send_handled(window, &large.event);
    assert_eq!(status, UNO_OK, "larger host struct is accepted, tail ignored");
    assert_eq!(uno_window_destroy(window), UNO_OK);
}

/// The size a C host built with the first header sends. A literal, so that a field added to the
/// structure cannot move it.
#[cfg(target_pointer_width = "64")]
#[test]
fn an_event_of_the_first_size_is_accepted_and_one_byte_less_is_refused() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);

    let mut first = event(UNO_INPUT_POINTER_MOVE);
    first.size = 160;
    let (status, _) = send_handled(window, &first);
    assert_eq!(status, UNO_OK, "160 bytes");
    first.size = 159;
    assert_rejected(send(window, &first), "159 bytes");
    assert_eq!(uno_window_destroy(window), UNO_OK);
}

#[test]
fn malformed_unknown_kind_and_device_are_rejected() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);

    let mut unknown_kind = event(999);
    assert_rejected(send(window, &unknown_kind), "unknown kind");

    unknown_kind.kind = UNO_INPUT_POINTER_MOVE;
    unknown_kind.device = 3;
    assert_rejected(send(window, &unknown_kind), "unknown device");
    assert_eq!(uno_window_destroy(window), UNO_OK);
}

#[test]
fn text_null_with_zero_length_is_accepted_and_null_with_length_is_rejected() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);

    let mut character = event(UNO_INPUT_CHARACTER);
    let (status, _) = send_handled(window, &character);
    assert_eq!(status, UNO_OK, "null text with text_len 0 is the empty string");

    character.text_len = 5;
    assert_rejected(send(window, &character), "null text with text_len 5");
    assert_eq!(uno_window_destroy(window), UNO_OK);
}

#[test]
fn malformed_text_length_above_cap_is_rejected() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);

    let mut character = event(UNO_INPUT_CHARACTER);
    let text = vec![b'x'; 65_536];
    character.text = text.as_ptr();
    character.text_len = text.len();
    let (status, _) = send_handled(window, &character);
    assert_eq!(status, UNO_OK, "text at the cap is accepted");

    character.text_len = 65_537;
    assert_rejected(send(window, &character), "text above the cap");
    assert_eq!(uno_window_destroy(window), UNO_OK);
}

#[test]
fn utf8_invalid_text_is_rejected() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);

    let bytes = [0xFFu8, 0xFE];
    let mut character = event(UNO_INPUT_CHARACTER);
    character.text = bytes.as_ptr();
    character.text_len = bytes.len();
    assert_rejected(send(window, &character), "invalid UTF-8 text");
    assert_eq!(uno_window_destroy(window), UNO_OK);
}

#[test]
fn malformed_clause_null_count_cap_and_range_are_rejected() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);

    let text = b"ab";
    let mut composition = event(UNO_INPUT_COMPOSITION_UPDATE);
    composition.text = text.as_ptr();
    composition.text_len = text.len();

    composition.clause_count = 2;
    composition.clauses = ptr::null();
    assert_rejected(send(window, &composition), "null clauses with count 2");

    let dummy = [0u32; 3];
    composition.clauses = dummy.as_ptr();
    composition.clause_count = 1025;
    assert_rejected(send(window, &composition), "clause count above cap");

    let out_of_range = [1u32, 3, 0];
    composition.clauses = out_of_range.as_ptr();
    composition.clause_count = 1;
    assert_rejected(send(window, &composition), "clause range past the text");

    let valid_clause = [0u32, 2, 1];
    composition.clauses = valid_clause.as_ptr();
    composition.clause_count = 1;
    let (status, _) = send_handled(window, &composition);
    assert_eq!(status, UNO_OK, "in-range clause is accepted");
    assert_eq!(uno_window_destroy(window), UNO_OK);
}

#[test]
fn malformed_non_finite_values_and_zero_scale_are_rejected() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);

    let mut nan_x = event(UNO_INPUT_POINTER_MOVE);
    nan_x.x = f64::NAN;
    assert_rejected(send(window, &nan_x), "NaN x");

    let infinite_width = resize_event(f64::INFINITY, 10.0);
    assert_rejected(send(window, &infinite_width), "infinite width");

    let mut zero_scale = event(UNO_INPUT_SCALE_CHANGED);
    zero_scale.scale = 0.0;
    assert_rejected(send(window, &zero_scale), "zero scale on ScaleChanged");
    assert_eq!(uno_window_destroy(window), UNO_OK);
}

#[test]
fn rejection_leaves_last_error_non_empty_and_state_unchanged() {
    let _guard = lock();
    init();
    let window = create_window(200.0, 100.0);
    let border = border_content(window);

    let (status, _) = send_handled(window, &resize_event(300.0, 150.0));
    assert_eq!(status, UNO_OK);
    assert_eq!(frame(window).0, UNO_OK);
    assert_eq!(actual_width(border), 300.0);

    // A malformed Resize must not change the window size.
    let (status, _) = send_handled(window, &resize_event(f64::NAN, 50.0));
    assert_rejected(status, "NaN resize");
    assert_eq!(frame(window).0, UNO_OK);
    assert_eq!(actual_width(border), 300.0, "window size unchanged");

    // A malformed pointer event must not disturb the content or pointer state.
    let mut bad_pointer = event(UNO_INPUT_POINTER_DOWN);
    bad_pointer.x = f64::INFINITY;
    assert_rejected(send(window, &bad_pointer), "infinite pointer x");
    assert_eq!(frame(window).0, UNO_OK);
    assert_eq!(actual_width(border), 300.0, "content unchanged");

    let mut good_down = event(UNO_INPUT_POINTER_DOWN);
    good_down.device = 2;
    good_down.pointer_id = 1;
    good_down.x = 10.0;
    good_down.y = 10.0;
    good_down.flags = UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    let (status, _) = send_handled(window, &good_down);
    assert_eq!(status, UNO_OK, "valid input still dispatches after rejections");

    assert_eq!(uno_window_destroy(window), UNO_OK);
    assert_eq!(uno_release(border), UNO_OK);
}

#[test]
fn stale_zero_destroyed_and_element_handles_are_rejected_as_windows() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);
    let border = create(TYPE_BORDER);
    let valid = event(UNO_INPUT_POINTER_MOVE);

    assert_eq!(send(0, &valid), UNO_ERR_STALE_HANDLE);
    assert_eq!(frame(0).0, UNO_ERR_STALE_HANDLE);
    assert_eq!(send(border, &valid), UNO_ERR_TYPE_MISMATCH);
    assert_eq!(frame(border).0, UNO_ERR_TYPE_MISMATCH);

    assert_eq!(uno_window_destroy(border), UNO_ERR_TYPE_MISMATCH);
    assert_eq!(
        uno_release(border),
        UNO_OK,
        "a wrong-kind destroy must not release the element handle"
    );

    assert_eq!(uno_window_destroy(window), UNO_OK);
    assert_eq!(send(window, &valid), UNO_ERR_STALE_HANDLE);
    assert_eq!(frame(window).0, UNO_ERR_STALE_HANDLE);
    assert_eq!(uno_window_destroy(window), UNO_ERR_STALE_HANDLE);
    assert_eq!(uno_window_set_content(window, 0), UNO_ERR_STALE_HANDLE);
}

#[test]
fn wrong_thread_window_input_and_frame_are_rejected() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);

    let result = std::thread::spawn(move || {
        let valid = event(UNO_INPUT_POINTER_MOVE);
        let mut handled = 0i32;
        // SAFETY: `valid` and `handled` are valid for the call.
        let input = unsafe { uno_window_input(window, &valid, &mut handled) };
        let mut needs = 0i32;
        // SAFETY: `needs` is a valid out pointer.
        let frame = unsafe { uno_window_frame(window, 0, &mut needs) };
        let mut created = 0u64;
        // SAFETY: `created` is a valid out pointer.
        let create = unsafe { uno_window_create(10.0, 10.0, 1.0, &mut created) };
        (input, frame, create)
    })
    .join()
    .unwrap();

    assert_eq!(result.0, UNO_ERR_WRONG_THREAD);
    assert_eq!(result.1, UNO_ERR_WRONG_THREAD);
    assert_eq!(result.2, UNO_ERR_WRONG_THREAD);
    assert_eq!(uno_window_destroy(window), UNO_OK);
}

#[derive(Default)]
struct PostState {
    wakes: AtomicUsize,
    runs: AtomicUsize,
}

extern "C" fn on_wake(ctx: *mut c_void) {
    // SAFETY: `ctx` points at a live `PostState` for the duration of the test.
    let state = unsafe { &*(ctx as *const PostState) };
    state.wakes.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn on_posted_work(ctx: *mut c_void) {
    // SAFETY: `ctx` points at a live `PostState` for the duration of the test.
    let state = unsafe { &*(ctx as *const PostState) };
    state.runs.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn post_from_second_thread_wakes_and_runs_once_on_pump() {
    let _guard = lock();
    let state = PostState::default();
    let ctx = &state as *const PostState as *mut c_void;
    assert_eq!(uno_init(Some(on_wake), None, ctx), UNO_OK);

    let addr = ctx as usize;
    let posted = std::thread::spawn(move || {
        uno_post(Some(on_posted_work), addr as *mut c_void)
    })
    .join()
    .unwrap();
    assert_eq!(posted, UNO_OK);
    assert!(
        state.wakes.load(Ordering::SeqCst) >= 1,
        "the wake callback fires when work is posted"
    );
    assert_eq!(
        state.runs.load(Ordering::SeqCst),
        0,
        "work does not run before the pump"
    );

    // SAFETY: null out pointer is allowed.
    assert_eq!(unsafe { uno_pump(0, ptr::null_mut()) }, UNO_OK);
    assert_eq!(state.runs.load(Ordering::SeqCst), 1, "work runs once");

    // SAFETY: null out pointer is allowed.
    assert_eq!(unsafe { uno_pump(0, ptr::null_mut()) }, UNO_OK);
    assert_eq!(
        state.runs.load(Ordering::SeqCst),
        1,
        "work never runs again after the first pump"
    );
}

#[test]
fn next_wake_reports_idle_pending_and_timer_deadline() {
    let _guard = lock();
    init();

    let mut next = 0u64;
    // SAFETY: `next` is a valid out pointer.
    assert_eq!(unsafe { uno_next_wake(&mut next) }, UNO_OK);
    assert_eq!(next, u64::MAX, "idle");

    let state = AtomicUsize::new(0);
    let addr = &state as *const AtomicUsize as usize;
    extern "C" fn count(ctx: *mut c_void) {
        // SAFETY: `ctx` points at a live AtomicUsize for the duration of the test.
        unsafe { &*(ctx as *const AtomicUsize) }.fetch_add(1, Ordering::SeqCst);
    }
    assert_eq!(uno_post(Some(count), addr as *mut c_void), UNO_OK);
    // SAFETY: `next` is a valid out pointer.
    assert_eq!(unsafe { uno_next_wake(&mut next) }, UNO_OK);
    assert_eq!(next, 0, "posted work pending");

    // SAFETY: null out pointer is allowed.
    assert_eq!(unsafe { uno_pump(0, ptr::null_mut()) }, UNO_OK);
    // SAFETY: `next` is a valid out pointer.
    assert_eq!(unsafe { uno_next_wake(&mut next) }, UNO_OK);
    assert_eq!(next, u64::MAX, "drained back to idle");
    assert_eq!(state.load(Ordering::SeqCst), 1);

    let timer = DispatcherQueueTimer::new();
    timer.set_interval(5).expect("timer interval");
    timer.start().expect("timer start");
    // SAFETY: `next` is a valid out pointer.
    assert_eq!(unsafe { uno_next_wake(&mut next) }, UNO_OK);
    assert_eq!(next, 500, "5 ticks of 100 ns armed on the pump clock");
    timer.stop().expect("timer stop");
    // SAFETY: `next` is a valid out pointer.
    assert_eq!(unsafe { uno_next_wake(&mut next) }, UNO_OK);
    assert_eq!(next, u64::MAX, "timer disarmed");
}

#[derive(Default)]
struct FrameState {
    calls: AtomicUsize,
    window: AtomicU64,
}

extern "C" fn on_request_frame(ctx: *mut c_void, window: u64) {
    // SAFETY: `ctx` points at a live `FrameState` for the duration of the test.
    let state = unsafe { &*(ctx as *const FrameState) };
    state.calls.fetch_add(1, Ordering::SeqCst);
    state.window.store(window, Ordering::SeqCst);
}

fn services_table(state: &FrameState) -> UnoHostServices {
    UnoHostServices {
        size: std::mem::size_of::<UnoHostServices>() as u32,
        abi_version: 1,
        ctx: state as *const FrameState as *mut c_void,
        request_frame: Some(on_request_frame),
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
    }
}

#[test]
fn host_services_request_frame_fires_for_layout_invalidating_input_and_null_clears() {
    let _guard = lock();
    init();
    let state = FrameState::default();
    let table = services_table(&state);
    // SAFETY: `table` is valid for reads of its size for the call.
    assert_eq!(unsafe { uno_host_services_install(&table) }, UNO_OK);

    let window = create_window(200.0, 100.0);
    let border = border_content(window);
    // Clean the layout so only the next layout-invalidating input requests a frame.
    assert_eq!(frame(window).0, UNO_OK);
    state.calls.store(0, Ordering::SeqCst);

    let mut move_event = event(UNO_INPUT_POINTER_MOVE);
    move_event.device = 2;
    move_event.x = 5.0;
    move_event.y = 5.0;
    let (status, _) = send_handled(window, &move_event);
    assert_eq!(status, UNO_OK);
    assert_eq!(
        state.calls.load(Ordering::SeqCst),
        0,
        "input that leaves layout clean does not request a frame"
    );

    let (status, _) = send_handled(window, &resize_event(300.0, 150.0));
    assert_eq!(status, UNO_OK);
    assert_eq!(
        state.calls.load(Ordering::SeqCst),
        1,
        "a resize that invalidates layout requests a frame"
    );
    assert_eq!(
        state.window.load(Ordering::SeqCst),
        window,
        "request_frame receives the window handle"
    );

    // Clearing the table with null stops further callbacks.
    assert_eq!(frame(window).0, UNO_OK);
    // SAFETY: null clears the installed table.
    assert_eq!(unsafe { uno_host_services_install(ptr::null()) }, UNO_OK);
    let (status, _) = send_handled(window, &resize_event(400.0, 200.0));
    assert_eq!(status, UNO_OK);
    assert_eq!(
        state.calls.load(Ordering::SeqCst),
        1,
        "null install clears the table"
    );

    assert_eq!(uno_window_destroy(window), UNO_OK);
    assert_eq!(uno_release(border), UNO_OK);
}

#[test]
fn host_services_install_rejects_small_size_without_reading_full_table() {
    let _guard = lock();
    init();
    // A 4-byte buffer holding only the leading `size` field; the rest of the table does not
    // exist. The export must reject on the size alone, without reading past the buffer.
    let size = uno_host::services::HOST_SERVICES_V1_SIZE - 1;
    let buffer = size.to_ne_bytes();
    // SAFETY: `buffer` is valid for reads of its leading `size` field (4 bytes); the declared
    // size is smaller than the first-version table, so no further bytes are read.
    let status = unsafe { uno_host_services_install(buffer.as_ptr().cast::<UnoHostServices>()) };
    assert_eq!(status, UNO_ERR_INVALID_ARGUMENT);
    assert!(!last_error().is_empty(), "rejection must set uno_last_error");
}

#[test]
fn host_services_install_rejects_small_or_wrong_version_table() {
    let _guard = lock();
    init();
    let state = FrameState::default();

    let mut small = services_table(&state);
    small.size = uno_host::services::HOST_SERVICES_V1_SIZE - 1;
    // SAFETY: `small` is valid for reads of its size for the call.
    assert_rejected(unsafe { uno_host_services_install(&small) }, "small table");

    let mut wrong_version = services_table(&state);
    wrong_version.abi_version = 2;
    // SAFETY: `wrong_version` is valid for reads of its size for the call.
    assert_rejected(
        unsafe { uno_host_services_install(&wrong_version) },
        "wrong ABI version",
    );

    // A valid table still installs and clears.
    let table = services_table(&state);
    // SAFETY: `table` is valid for reads of its size for the call.
    assert_eq!(unsafe { uno_host_services_install(&table) }, UNO_OK);
    // SAFETY: null clears the installed table.
    assert_eq!(unsafe { uno_host_services_install(ptr::null()) }, UNO_OK);
}

#[test]
fn window_create_validates_size_and_scale() {
    let _guard = lock();
    init();
    let mut window = 0u64;

    for (width, height, scale, what) in [
        (f64::NAN, 100.0, 1.0, "NaN width"),
        (100.0, f64::INFINITY, 1.0, "infinite height"),
        (-1.0, 100.0, 1.0, "negative width"),
        (100.0, 100.0, 0.0, "zero scale"),
        (100.0, 100.0, f64::NAN, "NaN scale"),
        (1e39, 100.0, 1.0, "width beyond f32"),
        (100.0, 1e39, 1.0, "height beyond f32"),
        (100.0, 100.0, 1e39, "scale beyond f32"),
        (100.0, 100.0, 1e-50, "scale underflows f32"),
    ] {
        // SAFETY: `window` is a valid out pointer.
        assert_rejected(
            unsafe { uno_window_create(width, height, scale, &mut window) },
            what,
        );
        assert_eq!(window, 0, "{what} must not write a handle");
    }

    // SAFETY: `window` is a valid out pointer.
    assert_eq!(unsafe { uno_window_create(100.0, 50.0, 1.5, &mut window) }, UNO_OK);
    assert_ne!(window, 0);
    assert_eq!(uno_window_destroy(window), UNO_OK);
}

static LIVE_ENTER: AtomicUsize = AtomicUsize::new(0);
static LIVE_LEAVE: AtomicUsize = AtomicUsize::new(0);

fn record_live_tree(_element: &DependencyObject, entering: bool) {
    if entering {
        LIVE_ENTER.fetch_add(1, Ordering::SeqCst);
    } else {
        LIVE_LEAVE.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn window_destroy_leaves_live_tree_so_element_reenters_next_window() {
    let _guard = lock();
    init();
    LIVE_ENTER.store(0, Ordering::SeqCst);
    LIVE_LEAVE.store(0, Ordering::SeqCst);
    uno_element::set_live_tree_observer(Some(record_live_tree));

    let window = create_window(100.0, 100.0);
    let border = create(TYPE_BORDER);
    assert_eq!(uno_window_set_content(window, border), UNO_OK);
    assert_eq!(
        LIVE_ENTER.load(Ordering::SeqCst),
        1,
        "setting the content enters the live tree"
    );
    assert_eq!(uno_window_destroy(window), UNO_OK);
    assert_eq!(
        LIVE_LEAVE.load(Ordering::SeqCst),
        1,
        "destroying the window leaves its live tree"
    );

    let second = create_window(100.0, 100.0);
    assert_eq!(
        uno_window_set_content(second, border),
        UNO_OK,
        "a surviving element re-enters a later window"
    );
    assert_eq!(
        LIVE_ENTER.load(Ordering::SeqCst),
        2,
        "the element enters the second window"
    );
    assert_eq!(uno_window_destroy(second), UNO_OK);
    assert_eq!(uno_release(border), UNO_OK);
    uno_element::set_live_tree_observer(None);
}

#[test]
fn window_set_content_rejects_root_of_another_window() {
    let _guard = lock();
    init();
    LIVE_ENTER.store(0, Ordering::SeqCst);
    LIVE_LEAVE.store(0, Ordering::SeqCst);
    uno_element::set_live_tree_observer(Some(record_live_tree));

    let a = create_window(100.0, 100.0);
    let b = create_window(300.0, 150.0);
    let border = create(TYPE_BORDER);
    assert_eq!(uno_window_set_content(a, border), UNO_OK);
    assert_eq!(LIVE_ENTER.load(Ordering::SeqCst), 1);

    assert_eq!(
        uno_window_set_content(b, border),
        UNO_ERR_INVALID_ARGUMENT,
        "an element that is already a window's root cannot become another window's root"
    );
    assert!(!last_error().is_empty(), "rejection must set uno_last_error");
    assert_eq!(LIVE_ENTER.load(Ordering::SeqCst), 1, "the rejected call enters nothing");
    assert_eq!(LIVE_LEAVE.load(Ordering::SeqCst), 0, "the rejected call leaves nothing");

    let (status, _) = frame(a);
    assert_eq!(status, UNO_OK);
    assert_eq!(actual_width(border), 100.0, "window A still owns and sizes the element");

    assert_eq!(uno_window_destroy(a), UNO_OK);
    assert_eq!(LIVE_LEAVE.load(Ordering::SeqCst), 1, "destroying A leaves its tree");
    assert_eq!(
        uno_window_set_content(b, border),
        UNO_OK,
        "after A releases the root, B can take it"
    );
    assert_eq!(LIVE_ENTER.load(Ordering::SeqCst), 2);

    assert_eq!(uno_window_destroy(b), UNO_OK);
    assert_eq!(uno_release(border), UNO_OK);
    uno_element::set_live_tree_observer(None);
}

#[test]
fn window_with_content_left_at_thread_exit_does_not_abort() {
    let _guard = lock();
    std::thread::spawn(|| {
        init();
        let window = create_window(100.0, 100.0);
        let border = create(TYPE_BORDER);
        assert_eq!(uno_window_set_content(window, border), UNO_OK);
        // The window still has content and is never destroyed: thread-local teardown must not
        // drop the handle table's window (a panic in a thread-local destructor aborts the process).
    })
    .join()
    .expect("thread exit with a live window must not panic or abort");
}

#[test]
fn window_set_content_accepts_zero_to_clear_and_rejects_wrong_kind() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);
    let border = create(TYPE_BORDER);
    let brush = create(TYPE_SOLIDCOLORBRUSH);

    assert_eq!(uno_window_set_content(window, border), UNO_OK);
    assert_eq!(uno_window_set_content(window, 0), UNO_OK, "0 clears the content");
    assert_eq!(
        uno_window_set_content(window, brush),
        UNO_ERR_TYPE_MISMATCH,
        "a non-UIElement cannot be the root content"
    );
    assert_eq!(uno_window_set_content(window, border), UNO_OK);
    assert_eq!(uno_window_set_content(border, border), UNO_ERR_TYPE_MISMATCH);

    assert_eq!(uno_window_destroy(window), UNO_OK);
    assert_eq!(uno_release(border), UNO_OK);
    assert_eq!(uno_release(brush), UNO_OK);
}

#[test]
fn window_frame_applies_resize_and_reports_settled() {
    let _guard = lock();
    init();
    let window = create_window(200.0, 100.0);
    let border = border_content(window);

    let (status, _) = send_handled(window, &resize_event(300.0, 150.0));
    assert_eq!(status, UNO_OK);
    let (status, needs_frame) = frame(window);
    assert_eq!(status, UNO_OK);
    assert_eq!(needs_frame, 0, "a settled tree with no active timeline needs no frame");
    assert_eq!(actual_width(border), 300.0);

    let (status, needs_frame) = frame(window);
    assert_eq!(status, UNO_OK);
    assert_eq!(needs_frame, 0, "a second frame stays settled");

    assert_eq!(uno_window_destroy(window), UNO_OK);
    assert_eq!(uno_release(border), UNO_OK);
}

thread_local! {
    static EVENTS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_event(_ctx: *mut c_void, _handle: u64, event: u32) {
    EVENTS.with(|events| events.borrow_mut().push(event));
}

/// D-22: Loaded follows layout (winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:6166-6177), so
/// it comes from `uno_window_frame` whether or not the host pumps first.
#[test]
fn window_frame_raises_loading_then_loaded_with_or_without_a_pump_before_it() {
    let _guard = lock();
    init();
    let pump = || {
        // SAFETY: a null out pointer is allowed.
        assert_eq!(unsafe { uno_pump(0, ptr::null_mut()) }, UNO_OK, "{}", last_error());
    };
    for pump_first in [true, false] {
        let window = create_window(100.0, 100.0);
        let border = create(TYPE_BORDER);
        for event in [EVENT_FRAMEWORKELEMENT_LOADING, EVENT_FRAMEWORKELEMENT_LOADED] {
            let mut token = 0u64;
            // SAFETY: `token` is a valid out pointer and the callback ignores its null context.
            let status = unsafe {
                uno_subscribe_event(border, event, Some(record_event), ptr::null_mut(), None, &mut token)
            };
            assert_eq!(status, UNO_OK, "{}", last_error());
        }
        assert_eq!(uno_window_set_content(window, border), UNO_OK);
        if pump_first {
            pump();
            assert!(EVENTS.take().is_empty(), "a pump alone raises neither");
        }
        assert_eq!(frame(window), (UNO_OK, 0));
        assert_eq!(EVENTS.take(), [EVENT_FRAMEWORKELEMENT_LOADING, EVENT_FRAMEWORKELEMENT_LOADED]);
        assert_eq!(frame(window), (UNO_OK, 0));
        pump();
        assert!(EVENTS.take().is_empty(), "each once");

        assert_eq!(uno_window_destroy(window), UNO_OK);
        assert_eq!(uno_release(border), UNO_OK);
    }
}

thread_local! {
    static ENTERED: RefCell<Vec<Strong<DependencyObject>>> = const { RefCell::new(Vec::new()) };
}

fn record_entered(element: &DependencyObject, entering: bool) {
    if entering {
        ENTERED.with(|e| e.borrow_mut().extend(Weak::from_ref(element).upgrade()));
    }
}

/// No export begins or pauses a storyboard, so this test does that in Rust, on the element the
/// live-tree observer sees when the border becomes the window's content.
#[test]
fn window_frame_needs_a_frame_for_a_running_or_delayed_storyboard_only() {
    let _guard = lock();
    init();
    let window = create_window(100.0, 100.0);
    uno_element::set_live_tree_observer(Some(record_entered));
    let border = border_content(window);
    uno_element::set_live_tree_observer(None);
    let element = ENTERED.with(|e| e.take()).remove(0);
    assert_eq!(frame_at(window, 0), (UNO_OK, 0));

    let set = |timeline: &DependencyObject, property: u32, value: Value| {
        timeline.set_value(PropertyIndex(property), value).expect("property");
    };
    let animation = DoubleAnimation::create();
    set(&animation, PROP_DOUBLEANIMATION_TO, Value::F64(0.0));
    Storyboard::set_target(&animation, &element).expect("target");
    Storyboard::set_target_property(&animation, "Opacity").expect("target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    set(&storyboard, PROP_TIMELINE_REPEATBEHAVIOR, Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Forever)));

    Storyboard::begin(&storyboard).expect("begin");
    assert_eq!(frame_at(window, 16), (UNO_OK, 1));
    assert_eq!(frame_at(window, 32), (UNO_OK, 1), "running");
    Storyboard::pause(&storyboard).expect("pause");
    assert_eq!(frame_at(window, 48), (UNO_OK, 0), "paused");
    Storyboard::resume(&storyboard).expect("resume");
    assert_eq!(frame_at(window, 64), (UNO_OK, 1), "resumed");

    let other = create(TYPE_BORDER);
    assert_eq!(uno_window_set_content(window, other), UNO_OK);
    frame_at(window, 80);
    assert_eq!(frame_at(window, 96), (UNO_OK, 0), "endless, off the live tree");
    assert_eq!(uno_window_set_content(window, border), UNO_OK);
    assert_eq!(frame_at(window, 112), (UNO_OK, 1), "back on it");
    Storyboard::stop(&storyboard).expect("stop");
    frame_at(window, 128);
    assert_eq!(frame_at(window, 144), (UNO_OK, 0), "stopped");

    // The host cannot learn the deadline from `uno_next_wake`, so a delay keeps frames coming.
    set(&storyboard, PROP_TIMELINE_BEGINTIME, Value::Struct(StructValue::TimeSpan(500 * 10_000)));
    Storyboard::begin(&storyboard).expect("begin");
    assert_eq!(frame_at(window, 160), (UNO_OK, 1));
    assert_eq!(frame_at(window, 176), (UNO_OK, 1), "delayed");
    Storyboard::stop(&storyboard).expect("stop");

    drop((element, storyboard));
    assert_eq!(uno_window_destroy(window), UNO_OK);
    assert_eq!(uno_release(border), UNO_OK);
    assert_eq!(uno_release(other), UNO_OK);
}

extern "C" fn host_launch(_ctx: *mut c_void, ptr: *const u8, len: usize) -> u32 {
    // SAFETY: the core passes a UTF-8 buffer valid for `len` bytes.
    let uri = unsafe { std::slice::from_raw_parts(ptr, len) };
    u32::from(uri == b"https://platform.uno/")
}

extern "C" fn host_data_root(
    _ctx: *mut c_void,
    sink_ctx: *mut c_void,
    sink: extern "C" fn(*mut c_void, *const u8, usize),
) -> u32 {
    let root = b"/data/app";
    sink(sink_ctx, root.as_ptr(), root.len());
    1
}

extern "C" fn host_display(_ctx: *mut c_void, _window: u64, out: *mut UnoDisplayInfo) -> u32 {
    // SAFETY: the core passes a valid out pointer.
    unsafe {
        *out = UnoDisplayInfo {
            screen_width_raw_pixels: 2560,
            screen_height_raw_pixels: 1440,
            raw_pixels_per_view_pixel: 2.0,
            logical_dpi: 192.0,
            current_orientation: 1,
        };
    }
    1
}

/// 06-08 follow-up: the C table carries the Phase 6 (APP-05) entries through to the core.
#[test]
fn host_services_phase6_entries_reach_the_core() {
    let _guard = lock();
    init();
    let state = FrameState::default();
    let table = UnoHostServices {
        launcher_launch_uri: Some(host_launch),
        application_data_root: Some(host_data_root),
        display_information: Some(host_display),
        ..services_table(&state)
    };
    // SAFETY: `table` is valid for reads of its size for the call.
    assert_eq!(unsafe { uno_host_services_install(&table) }, UNO_OK);
    assert_eq!(uno_host::services::launch_uri("https://platform.uno/"), Some(true));
    assert_eq!(uno_host::services::application_data_root().as_deref(), Some("/data/app"));
    let display = uno_host::services::display_information(1).expect("display information");
    assert_eq!(display.screen_width_raw_pixels, 2560);
    assert_eq!(display.raw_pixels_per_view_pixel, 2.0);
    assert_eq!(display.current_orientation, 1);
    assert_eq!(uno_host::services::clipboard_get(), None, "absent entry stays absent");
    // SAFETY: null clears the installed table.
    assert_eq!(unsafe { uno_host_services_install(ptr::null()) }, UNO_OK);
}

/// 06-REVIEW WR-01: a C host built against the Phase 5 header passes the first-version table
/// size. It is accepted (append-only growth), its entries work, and the Phase 6 entries past
/// its `size` read as absent without the core reading past the host's table.
#[test]
fn host_services_install_accepts_a_first_version_table() {
    let _guard = lock();
    init();
    let state = FrameState::default();
    let v1_size = uno_host::services::HOST_SERVICES_V1_SIZE as usize;
    let full = UnoHostServices {
        size: v1_size as u32,
        launcher_launch_uri: Some(host_launch),
        ..services_table(&state)
    };
    // Only the first-version bytes exist, as in a Phase 5 host's table.
    // SAFETY: `full` is a live table of at least `v1_size` bytes.
    let bytes = unsafe {
        std::slice::from_raw_parts((&full as *const UnoHostServices).cast::<u8>(), v1_size)
    }
    .to_vec();
    // SAFETY: `bytes` is valid for reads of its declared size (`v1_size`) for the call.
    let status = unsafe { uno_host_services_install(bytes.as_ptr().cast::<UnoHostServices>()) };
    assert_eq!(status, UNO_OK);
    uno_host::services::request_frame(7);
    assert_eq!(
        state.calls.load(Ordering::SeqCst),
        1,
        "first-version entries reach the core"
    );
    assert_eq!(state.window.load(Ordering::SeqCst), 7);
    assert_eq!(
        uno_host::services::launch_uri("https://platform.uno/"),
        None,
        "Phase 6 entries read as absent"
    );
    // SAFETY: null clears the installed table.
    assert_eq!(unsafe { uno_host_services_install(ptr::null()) }, UNO_OK);
}
