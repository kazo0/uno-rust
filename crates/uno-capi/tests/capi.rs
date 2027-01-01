//! Behaviour tests for the C ABI slice (ABI-01, ABI-03), calling the exports directly.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

use uno_base::live_objects;
use uno_capi::*;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, property_by_name};
use uno_meta::tables::{
    TYPE_BUTTON, TYPE_CANVAS, TYPE_CONTENTCONTROL, TYPE_CONTROL, TYPE_FRAMEWORKELEMENT,
    TYPE_THICKNESS, VALUE_KIND_F64, VALUE_KIND_FOREIGN, VALUE_KIND_STRING,
};
use uno_props::{
    DependencyObject, DependencyProperty, PropertyChange, PropertyMetadata, Value,
};

fn prop(type_id: u32, name: &str) -> u32 {
    property_by_name(TypeIndex(type_id), name)
        .unwrap_or_else(|| panic!("property {name} not found on type {type_id}"))
        .0
}

fn init() {
    assert_eq!(uno_init(None, None, std::ptr::null_mut()), UNO_OK);
}

fn create_canvas() -> u64 {
    let mut handle = 0u64;
    // SAFETY: `handle` is a valid out pointer.
    let status = unsafe { uno_create(TYPE_CANVAS, &mut handle) };
    assert_eq!(status, UNO_OK);
    assert_ne!(handle, 0);
    handle
}

fn last_error() -> String {
    let mut buf = [0u8; 128];
    // SAFETY: `buf` is valid for writes of its length.
    let len = unsafe { uno_last_error(buf.as_mut_ptr(), buf.len()) };
    assert!(len >= 0, "uno_last_error returned {len}");
    String::from_utf8(buf[..len as usize].to_vec()).unwrap()
}

fn get_string(handle: u64, property: u32) -> String {
    let mut buf = [0u8; 64];
    // SAFETY: `buf` is valid for writes of its length.
    let len = unsafe { uno_get_string(handle, property, buf.as_mut_ptr(), buf.len()) };
    assert!(len >= 0, "uno_get_string returned {len}");
    String::from_utf8(buf[..len as usize].to_vec()).unwrap()
}

struct CallbackState {
    count: Cell<u32>,
    handle: Cell<u64>,
    prop: Cell<u32>,
}

impl CallbackState {
    fn new() -> Self {
        Self {
            count: Cell::new(0),
            handle: Cell::new(0),
            prop: Cell::new(0),
        }
    }
}

extern "C" fn record_callback(ctx: *mut c_void, handle: u64, prop: u32) {
    // SAFETY: `ctx` points at a live `CallbackState` for the duration of the call; the
    // fields use interior mutability so no `&mut` alias is created.
    let state = unsafe { &*(ctx as *const CallbackState) };
    state.count.set(state.count.get() + 1);
    state.handle.set(handle);
    state.prop.set(prop);
}

extern "C" fn count_release(ctx: *mut c_void) {
    // SAFETY: `ctx` points at a live `AtomicUsize` for the duration of the call.
    unsafe { (*(ctx as *const AtomicUsize)).fetch_add(1, Ordering::SeqCst) };
}

extern "C" fn noop_release(_: *mut c_void) {}

#[test]
fn every_setter_getter_pair_round_trips_for_its_kind() {
    init();
    let canvas = create_canvas();
    let opacity = prop(TYPE_CANVAS, "Opacity");
    let tab_index = prop(TYPE_CANVAS, "TabIndex");
    let hit_test = prop(TYPE_CANVAS, "IsHitTestVisible");
    let name = prop(TYPE_CANVAS, "Name");
    let tag = prop(TYPE_CANVAS, "Tag");
    let margin = prop(TYPE_CANVAS, "Margin");
    let visibility = prop(TYPE_CANVAS, "Visibility");

    assert_eq!(uno_set_f64(canvas, opacity, 0.25), UNO_OK);
    let mut f = 0.0;
    // SAFETY: `f` is a valid out pointer.
    assert_eq!(unsafe { uno_get_f64(canvas, opacity, &mut f) }, UNO_OK);
    assert_eq!(f, 0.25);

    assert_eq!(uno_set_i32(canvas, tab_index, 42), UNO_OK);
    let mut i = 0i32;
    // SAFETY: `i` is a valid out pointer.
    assert_eq!(unsafe { uno_get_i32(canvas, tab_index, &mut i) }, UNO_OK);
    assert_eq!(i, 42);

    assert_eq!(uno_set_bool(canvas, hit_test, false), UNO_OK);
    let mut b = true;
    // SAFETY: `b` is a valid out pointer.
    assert_eq!(unsafe { uno_get_bool(canvas, hit_test, &mut b) }, UNO_OK);
    assert!(!b);

    // SAFETY: `b"hello"` is valid for reads of 5 bytes.
    assert_eq!(
        unsafe { uno_set_string(canvas, name, b"hello".as_ptr(), 5) },
        UNO_OK
    );
    assert_eq!(get_string(canvas, name), "hello");
    // SAFETY: null buffer with len 0 queries the required length.
    assert_eq!(
        unsafe { uno_get_string(canvas, name, std::ptr::null_mut(), 0) },
        5
    );

    let child = create_canvas();
    assert_eq!(uno_set_object(canvas, tag, child), UNO_OK);
    let mut got_object = 0u64;
    // SAFETY: `got_object` is a valid out pointer.
    assert_eq!(
        unsafe { uno_get_object(canvas, tag, &mut got_object) },
        UNO_OK
    );
    assert_ne!(got_object, 0);
    assert_eq!(uno_set_f64(got_object, opacity, 0.75), UNO_OK);
    let mut child_opacity = 0.0;
    // SAFETY: `child_opacity` is a valid out pointer.
    assert_eq!(
        unsafe { uno_get_f64(got_object, opacity, &mut child_opacity) },
        UNO_OK
    );
    assert_eq!(child_opacity, 0.75);
    assert_eq!(uno_release(got_object), UNO_OK);
    assert_eq!(uno_release(child), UNO_OK);

    let comps = [1.0f64, 2.0, 3.0, 4.0];
    // SAFETY: `comps` is valid for reads of 4 f64s.
    assert_eq!(
        unsafe { uno_set_struct(canvas, margin, TYPE_THICKNESS, comps.as_ptr(), comps.len()) },
        UNO_OK
    );
    let mut out = [0.0f64; 4];
    // SAFETY: `out` is valid for writes of 4 f64s.
    assert_eq!(
        unsafe {
            uno_get_struct(canvas, margin, TYPE_THICKNESS, out.as_mut_ptr(), out.len())
        },
        UNO_OK
    );
    assert_eq!(out, comps);

    assert_eq!(uno_set_enum(canvas, visibility, 1), UNO_OK);
    let mut e = 0i64;
    // SAFETY: `e` is a valid out pointer.
    assert_eq!(unsafe { uno_get_enum(canvas, visibility, &mut e) }, UNO_OK);
    assert_eq!(e, 1);

    let mut foreign_prop = 0u32;
    // SAFETY: name bytes are valid for reads; `foreign_prop` is a valid out pointer.
    assert_eq!(
        unsafe {
            uno_register_property(
                TYPE_CANVAS,
                b"HostThing".as_ptr(),
                9,
                VALUE_KIND_FOREIGN,
                0,
                &mut foreign_prop,
            )
        },
        UNO_OK
    );
    assert!(foreign_prop >= UNO_DYNAMIC_BASE);

    let releases = AtomicUsize::new(0);
    let ud = &releases as *const AtomicUsize as *mut c_void;
    assert_eq!(
        uno_set_foreign(canvas, foreign_prop, ud, Some(count_release)),
        UNO_OK
    );
    let mut out_ud = std::ptr::null_mut();
    // SAFETY: `out_ud` is a valid out pointer.
    assert_eq!(
        unsafe { uno_get_foreign(canvas, foreign_prop, &mut out_ud) },
        UNO_OK
    );
    assert_eq!(out_ud, ud);
    // Overwriting releases the first Foreign value exactly once.
    assert_eq!(
        uno_set_foreign(canvas, foreign_prop, ud, Some(count_release)),
        UNO_OK
    );
    assert_eq!(releases.load(Ordering::SeqCst), 1);
    assert_eq!(uno_release(canvas), UNO_OK);
    assert_eq!(releases.load(Ordering::SeqCst), 2);
}

#[test]
fn kind_mismatch_returns_type_mismatch() {
    init();
    let canvas = create_canvas();
    let opacity = prop(TYPE_CANVAS, "Opacity");
    let tab_index = prop(TYPE_CANVAS, "TabIndex");

    let mut i = 0i32;
    // SAFETY: `i` is a valid out pointer.
    assert_eq!(
        unsafe { uno_get_i32(canvas, opacity, &mut i) },
        UNO_ERR_TYPE_MISMATCH
    );
    assert_eq!(uno_set_i32(canvas, opacity, 1), UNO_ERR_TYPE_MISMATCH);
    let mut f = 0.0;
    // SAFETY: `f` is a valid out pointer.
    assert_eq!(
        unsafe { uno_get_f64(canvas, tab_index, &mut f) },
        UNO_ERR_TYPE_MISMATCH
    );
    assert_eq!(uno_release(canvas), UNO_OK);
}

#[test]
fn unknown_property_returns_unknown_property() {
    init();
    let canvas = create_canvas();
    let missing = 0x00FF_FFFFu32;

    let mut f = 0.0;
    // SAFETY: `f` is a valid out pointer.
    assert_eq!(
        unsafe { uno_get_f64(canvas, missing, &mut f) },
        UNO_ERR_UNKNOWN_PROPERTY
    );
    assert_eq!(uno_set_f64(canvas, missing, 1.0), UNO_ERR_UNKNOWN_PROPERTY);
    assert_eq!(uno_clear_value(canvas, missing), UNO_ERR_UNKNOWN_PROPERTY);
    assert_eq!(uno_release(canvas), UNO_OK);
}

#[test]
fn read_only_property_returns_read_only() {
    init();
    let canvas = create_canvas();
    let actual_width = prop(TYPE_CANVAS, "ActualWidth");

    assert_eq!(uno_set_f64(canvas, actual_width, 5.0), UNO_ERR_READ_ONLY);
    assert_eq!(uno_release(canvas), UNO_OK);
}

#[test]
fn set_object_content_to_itself_returns_invalid_argument() {
    init();
    let mut content_control = 0u64;
    // SAFETY: `content_control` is a valid out pointer.
    assert_eq!(
        unsafe { uno_create(TYPE_CONTENTCONTROL, &mut content_control) },
        UNO_OK
    );
    let content = prop(TYPE_CONTENTCONTROL, "Content");
    assert_eq!(
        uno_set_object(content_control, content, content_control),
        UNO_ERR_INVALID_ARGUMENT
    );
    assert!(
        last_error().contains("ancestor"),
        "last error names the cycle: {}",
        last_error()
    );
    assert_eq!(uno_release(content_control), UNO_OK);
}

#[test]
fn wrong_thread_returns_wrong_thread() {
    init();
    let canvas = create_canvas();
    let opacity = prop(TYPE_CANVAS, "Opacity");

    let join = std::thread::spawn(move || {
        let mut handle = 0u64;
        // SAFETY: `handle` is a valid out pointer.
        let create = unsafe { uno_create(TYPE_CANVAS, &mut handle) };
        let set = uno_set_f64(canvas, opacity, 1.0);
        // ID lookups and version are allowed from any thread.
        let count = uno_type_count();
        (create, set, count)
    });
    let (create, set, count) = join.join().unwrap();
    assert_eq!(create, UNO_ERR_WRONG_THREAD);
    assert_eq!(set, UNO_ERR_WRONG_THREAD);
    assert!(count > 0);
    assert_eq!(uno_release(canvas), UNO_OK);
}

#[test]
fn post_release_from_other_thread_frees_at_next_pump() {
    init();
    let before = live_objects();
    let canvas = create_canvas();
    let after_create = live_objects();
    assert!(after_create > before, "the canvas and its children collection are live");

    let join = std::thread::spawn(move || uno_post_release(canvas));
    assert_eq!(join.join().unwrap(), UNO_OK);
    assert_eq!(live_objects(), after_create, "still alive until the pump");

    // SAFETY: null out pointer is allowed.
    assert_eq!(unsafe { uno_pump(0, std::ptr::null_mut()) }, UNO_OK);
    assert_eq!(live_objects(), before, "released during the pump");

    let mut f = 0.0;
    // SAFETY: `f` is a valid out pointer.
    assert_eq!(
        unsafe { uno_get_f64(canvas, prop(TYPE_CANVAS, "Opacity"), &mut f) },
        UNO_ERR_STALE_HANDLE
    );
}

fn panicking_changed(_: &DependencyObject, _: &PropertyChange) {
    panic!("boom");
}

#[test]
fn panicking_property_change_callback_returns_panic() {
    init();
    let canvas = create_canvas();
    let custom = DependencyProperty::register(
        TypeIndex(TYPE_CANVAS),
        "PanicProp",
        VALUE_KIND_F64,
        PropertyMetadata {
            default: Value::F64(0.0),
            create_default: None,
            changed: Some(panicking_changed),
        },
        0,
    )
    .unwrap();

    assert_eq!(uno_set_f64(canvas, custom.0, 1.0), UNO_ERR_PANIC);

    // The handle table is still consistent after the caught panic.
    let opacity = prop(TYPE_CANVAS, "Opacity");
    assert_eq!(uno_set_f64(canvas, opacity, 0.5), UNO_OK);
    let mut f = 0.0;
    // SAFETY: `f` is a valid out pointer.
    assert_eq!(unsafe { uno_get_f64(canvas, opacity, &mut f) }, UNO_OK);
    assert_eq!(f, 0.5);
    assert_eq!(uno_release(canvas), UNO_OK);
}

#[test]
fn invalid_utf8_name_returns_invalid_argument() {
    init();
    let mut handle = 0u64;
    let bad = [0xFFu8, 0xFE];
    // SAFETY: `bad` is valid for reads of 2 bytes; `handle` is a valid out pointer.
    assert_eq!(
        unsafe { uno_create_by_name(bad.as_ptr(), bad.len(), &mut handle) },
        UNO_ERR_INVALID_ARGUMENT
    );
    let mut prop_id = 0u32;
    // SAFETY: `bad` is valid for reads of 2 bytes; `prop_id` is a valid out pointer.
    assert_eq!(
        unsafe {
            uno_register_property(
                TYPE_CANVAS,
                bad.as_ptr(),
                bad.len(),
                VALUE_KIND_F64,
                0,
                &mut prop_id,
            )
        },
        UNO_ERR_INVALID_ARGUMENT
    );
}

#[test]
fn create_by_name_calendar_view_is_not_activatable() {
    init();
    let mut handle = 0u64;
    // 06-09 gave Button a vtable and 08-03 Slider; CalendarView (Tier 3) is still table-only.
    let calendar = b"Microsoft.UI.Xaml.Controls.CalendarView";
    // SAFETY: `calendar` is valid for reads; `handle` is a valid out pointer.
    assert_eq!(
        unsafe { uno_create_by_name(calendar.as_ptr(), calendar.len(), &mut handle) },
        UNO_ERR_NOT_ACTIVATABLE
    );
    let missing = b"Microsoft.UI.Xaml.Controls.NotAType";
    // SAFETY: `missing` is valid for reads; `handle` is a valid out pointer.
    assert_eq!(
        unsafe { uno_create_by_name(missing.as_ptr(), missing.len(), &mut handle) },
        UNO_ERR_UNKNOWN_TYPE
    );
}

#[test]
fn null_pointers_and_buffer_sizes_are_checked() {
    init();
    // SAFETY: null out pointer is the input under test.
    assert_eq!(
        unsafe { uno_create(TYPE_CANVAS, std::ptr::null_mut()) },
        UNO_ERR_NULL_POINTER
    );
    let canvas = create_canvas();
    let opacity = prop(TYPE_CANVAS, "Opacity");
    // SAFETY: null out pointer is the input under test.
    assert_eq!(
        unsafe { uno_get_f64(canvas, opacity, std::ptr::null_mut()) },
        UNO_ERR_NULL_POINTER
    );
    let mut small = [0u8; 2];
    // SAFETY: `small` is valid for writes of 2 bytes.
    assert_eq!(
        unsafe { uno_type_name(TYPE_CANVAS, small.as_mut_ptr(), small.len()) },
        UNO_ERR_BUFFER_TOO_SMALL
    );
    // SAFETY: null buffer with len 0 queries the required length.
    let required = unsafe { uno_type_name(TYPE_CANVAS, std::ptr::null_mut(), 0) };
    assert_eq!(required, "Microsoft.UI.Xaml.Controls.Canvas".len() as i32);
    assert_eq!(uno_release(canvas), UNO_OK);
}

#[test]
fn change_callback_receives_handle_and_property() {
    init();
    let canvas = create_canvas();
    let mut foreign_prop = 0u32;
    // SAFETY: name bytes are valid for reads; `foreign_prop` is a valid out pointer.
    assert_eq!(
        unsafe {
            uno_register_property(
                TYPE_CANVAS,
                b"HostCallback".as_ptr(),
                12,
                VALUE_KIND_FOREIGN,
                0,
                &mut foreign_prop,
            )
        },
        UNO_OK
    );

    let state = CallbackState::new();
    let ctx = &state as *const CallbackState as *mut c_void;
    let mut token = 0u64;
    // SAFETY: `ctx` is valid for the duration of the test; `token` is a valid out pointer.
    assert_eq!(
        unsafe {
            uno_subscribe_property_changed(
                canvas,
                foreign_prop,
                Some(record_callback),
                ctx,
                None,
                &mut token,
            )
        },
        UNO_OK
    );
    assert_ne!(token, 0);

    let first = 0x10usize as *mut c_void;
    let second = 0x20usize as *mut c_void;
    assert_eq!(
        uno_set_foreign(canvas, foreign_prop, first, Some(noop_release)),
        UNO_OK
    );
    assert_eq!(
        uno_set_foreign(canvas, foreign_prop, second, Some(noop_release)),
        UNO_OK
    );
    assert_eq!(state.count.get(), 2);
    assert_eq!(state.handle.get(), canvas);
    assert_eq!(state.prop.get(), foreign_prop);

    assert_eq!(uno_unsubscribe(canvas, token), UNO_OK);
    assert_eq!(
        uno_set_foreign(canvas, foreign_prop, first, Some(noop_release)),
        UNO_OK
    );
    assert_eq!(state.count.get(), 2, "unsubscribed callback no longer fires");
    assert_eq!(uno_release(canvas), UNO_OK);
}

#[test]
fn null_handle_is_stale_and_leaves_first_object_alive() {
    init();
    let canvas = create_canvas();
    let opacity = prop(TYPE_CANVAS, "Opacity");
    assert_eq!(uno_set_f64(canvas, opacity, 0.5), UNO_OK);

    // Handle 0 is the ABI null reference; it must not alias the first issued handle.
    assert_eq!(uno_release(0), UNO_ERR_STALE_HANDLE);
    assert_eq!(uno_post_release(0), UNO_OK);
    let mut f = 0.0;
    // SAFETY: `f` is a valid out pointer.
    assert_eq!(unsafe { uno_get_f64(canvas, opacity, &mut f) }, UNO_OK);
    assert_eq!(f, 0.5);

    // An even-version handle that `from_ffi` would normalize to the live version is stale too.
    assert_eq!(uno_release(0x0000_0002_0000_0000), UNO_ERR_STALE_HANDLE);
    assert_eq!(uno_set_f64(0, opacity, 1.0), UNO_ERR_STALE_HANDLE);

    assert_eq!(uno_release(canvas), UNO_OK);
}

// --- D-08: unsupported members (APP-05) ----------------------------------------------------

/// The approved UNO_ERR_NOT_SUPPORTED list (tracking/deviations/06-08-app05-unsupported-members.md).
const APPROVED_UNSUPPORTED: [&str; 5] = [
    "ApplicationData.GetPublisherCacheFolder",
    "ApplicationData.SignalDataChanged",
    "Clipboard.Flush",
    "Launcher.LaunchFileAsync",
    "StorageFile.OpenAsync",
];

fn package_file(_ctx: *mut c_void, path: &uno_imaging::PackagePath) -> Option<&'static [u8]> {
    (path.as_str() == "data.bin").then_some(&b"x"[..])
}

/// Calls the Rust implementation of `member` the way the projection will, returning its error.
fn call_unsupported_member(member: &str) -> uno_appmodel::ApiError {
    use uno_appmodel::{ApplicationData, Clipboard, FileAccessMode, Launcher, StorageFile};
    uno_imaging::package_provider::install_package_bytes_provider(std::ptr::null_mut(), package_file);
    let file = StorageFile::get_file_from_application_uri_async("ms-appx:///data.bin").expect("package file");
    match member {
        "ApplicationData.GetPublisherCacheFolder" => {
            ApplicationData::current().get_publisher_cache_folder("cache").unwrap_err()
        }
        "ApplicationData.SignalDataChanged" => ApplicationData::current().signal_data_changed().unwrap_err(),
        "Clipboard.Flush" => Clipboard::flush().unwrap_err(),
        "Launcher.LaunchFileAsync" => Launcher::launch_file_async(&file).unwrap_err(),
        "StorageFile.OpenAsync" => file.open_async(FileAccessMode::ReadWrite).unwrap_err(),
        other => panic!("no Rust call for unsupported member {other}"),
    }
}

#[test]
fn every_unsupported_member_returns_not_supported_naming_type_member() {
    use uno_meta::tables::{METHOD_CLIPBOARD_SETCONTENT, UNSUPPORTED_MEMBERS};

    let mut names: Vec<&str> = UNSUPPORTED_MEMBERS.iter().map(|&(_, name)| name).collect();
    names.sort_unstable();
    assert_eq!(names, APPROVED_UNSUPPORTED, "the model's unsupported flags match the approved list");

    for &(id, name) in UNSUPPORTED_MEMBERS {
        // Through the ABI: the member query.
        assert_eq!(uno_member_supported(id), UNO_ERR_NOT_SUPPORTED, "{name}");
        assert!(last_error().contains(name), "{name}: last error {:?}", last_error());

        // Through the Rust implementation: a typed NotSupported naming the same member, which
        // the boundary maps to the same status (no panic, no generic error).
        let error = call_unsupported_member(name);
        assert_eq!(error, uno_appmodel::ApiError::NotSupported(name));
        assert_eq!(map_api_error(error), UNO_ERR_NOT_SUPPORTED, "{name}");
        assert!(last_error().contains(name), "{name}: last error {:?}", last_error());
    }

    // A supported member is OK; an unknown member ID is UNO_ERR_UNKNOWN_PROPERTY, not -13.
    assert_eq!(uno_member_supported(METHOD_CLIPBOARD_SETCONTENT), UNO_OK);
    assert_eq!(uno_member_supported(u32::MAX), UNO_ERR_UNKNOWN_PROPERTY);
}

// --- Projection readiness (ABI-02, ABI-04): foreign classes, metadata provider, XAML, events,
// --- Application launch and foreign view-model binding.

fn register_class(base: u32, name: &str) -> u32 {
    let mut type_id = 0u32;
    // SAFETY: `name` is valid for reads of its length; `type_id` is a valid out pointer.
    let status = unsafe { uno_register_class(base, name.as_ptr(), name.len(), &mut type_id) };
    assert_eq!(status, UNO_OK, "register {name}: {}", last_error());
    assert!(type_id >= UNO_DYNAMIC_BASE);
    type_id
}

fn create(type_id: u32) -> u64 {
    let mut handle = 0u64;
    // SAFETY: `handle` is a valid out pointer.
    let status = unsafe { uno_create(type_id, &mut handle) };
    assert_eq!(status, UNO_OK, "create {type_id}: {}", last_error());
    handle
}

fn object_type(handle: u64) -> u32 {
    let mut type_id = 0u32;
    // SAFETY: `type_id` is a valid out pointer.
    assert_eq!(unsafe { uno_object_type(handle, &mut type_id) }, UNO_OK);
    type_id
}

fn xaml_load(text: &str) -> Result<u64, i32> {
    let mut handle = 0u64;
    // SAFETY: `text` is valid for reads of its length; a null base URI with length 0 is allowed.
    let status =
        unsafe { uno_xaml_load(text.as_ptr(), text.len(), std::ptr::null(), 0, &mut handle) };
    if status == UNO_OK { Ok(handle) } else { Err(status) }
}

fn set_callback(type_id: u32, slot: u32, f: unsafe extern "C" fn(), ctx: *mut c_void) {
    assert_eq!(uno_class_set_callback(type_id, slot, Some(f), ctx), UNO_OK, "{}", last_error());
}

/// Runs one layout pass over `content` in a 200x100 host window.
fn layout(content: u64) {
    let mut window = 0u64;
    // SAFETY: `window` is a valid out pointer.
    assert_eq!(unsafe { uno_window_create(200.0, 100.0, 1.0, &mut window) }, UNO_OK);
    assert_eq!(uno_window_set_content(window, content), UNO_OK);
    let mut needs_frame = 0i32;
    // SAFETY: `needs_frame` is a valid out pointer.
    assert_eq!(unsafe { uno_window_frame(window, 0, &mut needs_frame) }, UNO_OK);
    assert_eq!(uno_window_destroy(window), UNO_OK);
}

extern "C" fn count_measure(
    ctx: *mut c_void,
    _handle: u64,
    _w: f64,
    _h: f64,
    out_w: *mut f64,
    out_h: *mut f64,
) {
    // SAFETY: `ctx` points at a live `Cell<u32>`; the out pointers are valid for one write.
    unsafe {
        let count = &*(ctx as *const Cell<u32>);
        count.set(count.get() + 1);
        *out_w = 10.0;
        *out_h = 10.0;
    }
}

fn as_callback<T>(f: T) -> unsafe extern "C" fn() {
    assert_eq!(size_of::<T>(), size_of::<unsafe extern "C" fn()>());
    // SAFETY: `T` is an `extern "C"` function pointer; the core casts it back to the slot's
    // documented signature before calling it.
    unsafe { std::mem::transmute_copy(&f) }
}

#[test]
fn metadata_provider_registers_and_resolves_host_types() {
    init();
    let name = "Host.Meta.Widget";
    let mut ty = 0u32;
    // SAFETY: `name` is valid for reads; `ty` is a valid out pointer.
    let status = unsafe { uno_register_type(TYPE_CONTROL, name.as_ptr(), name.len(), &mut ty) };
    assert_eq!(status, UNO_OK, "{}", last_error());
    assert!(ty >= UNO_DYNAMIC_BASE);

    let mut found = 0u32;
    // SAFETY: as above.
    assert_eq!(unsafe { uno_type_by_name(name.as_ptr(), name.len(), &mut found) }, UNO_OK);
    assert_eq!(found, ty);
    let button = "Microsoft.UI.Xaml.Controls.Button";
    // SAFETY: as above.
    assert_eq!(unsafe { uno_type_by_name(button.as_ptr(), button.len(), &mut found) }, UNO_OK);
    assert_eq!(found, TYPE_BUTTON);
    // SAFETY: as above.
    let missing = unsafe { uno_type_by_name(b"No.Such".as_ptr(), 7, &mut found) };
    assert_eq!(missing, UNO_ERR_UNKNOWN_TYPE);

    let mut size_prop = 0u32;
    // SAFETY: as above.
    let status = unsafe {
        uno_register_property(ty, b"Size".as_ptr(), 4, VALUE_KIND_F64, 0, &mut size_prop)
    };
    assert_eq!(status, UNO_OK);
    let mut by_name = 0u32;
    // SAFETY: as above.
    assert_eq!(unsafe { uno_property_by_name(ty, b"Size".as_ptr(), 4, &mut by_name) }, UNO_OK);
    assert_eq!(by_name, size_prop);
    // An inherited property resolves through the base chain.
    // SAFETY: as above.
    assert_eq!(unsafe { uno_property_by_name(ty, b"Width".as_ptr(), 5, &mut by_name) }, UNO_OK);
    assert_eq!(by_name, prop(TYPE_CONTROL, "Width"));
    // SAFETY: as above.
    let none = unsafe { uno_property_by_name(ty, b"Nope".as_ptr(), 4, &mut by_name) };
    assert_eq!(none, UNO_ERR_UNKNOWN_PROPERTY);

    assert_eq!(uno_type_is_assignable(TYPE_CONTROL, ty), 1);
    assert_eq!(uno_type_is_assignable(ty, TYPE_CONTROL), 0);
    assert_eq!(uno_type_is_assignable(u32::MAX, ty), UNO_ERR_UNKNOWN_TYPE);

    // A host type activates through its base (metadata only, no vtable of its own).
    let widget = create(ty);
    assert_eq!(object_type(widget), ty);
    assert_eq!(uno_set_f64(widget, size_prop, 3.0), UNO_OK);
    assert_eq!(uno_release(widget), UNO_OK);

    // Names that collide with a static or registered type are refused (T-06-18).
    // SAFETY: as above.
    let collide = unsafe { uno_register_type(TYPE_CONTROL, button.as_ptr(), button.len(), &mut ty) };
    assert_eq!(collide, UNO_ERR_INVALID_ARGUMENT);
    let mut class = 0u32;
    // SAFETY: as above.
    let collide = unsafe { uno_register_class(TYPE_CONTROL, name.as_ptr(), name.len(), &mut class) };
    assert_eq!(collide, UNO_ERR_INVALID_ARGUMENT);
    // A base with no class implementation is refused.
    // SAFETY: as above.
    let no_vtable = unsafe { uno_register_class(table_only_type(), b"Host.S".as_ptr(), 6, &mut class) };
    assert_eq!(no_vtable, UNO_ERR_INVALID_ARGUMENT);
}

/// T-14-09: the theme layer registers its properties when the first animation of the thread needs them.
#[test]
fn the_hidden_properties_of_the_theme_layer_have_no_name_here() {
    use uno_element::theme_layer::{OPACITY_NAME, TRANSFORM_ORIGIN_NAME, opacity_property, transform_origin_property};
    use uno_meta::tables::{TYPE_BORDER, TYPE_UIELEMENT};
    init();
    let find = |ty: u32, name: &str| {
        let mut id = 7u32;
        // SAFETY: `name` is valid for reads; `id` is a valid out pointer.
        let status = unsafe { uno_property_by_name(ty, name.as_ptr(), name.len(), &mut id) };
        (status, id)
    };
    for registered in [false, true] {
        if registered {
            let border = uno_element::Border::create();
            assert!(opacity_property(&border).is_some() && transform_origin_property(&border).is_some());
        }
        for name in [OPACITY_NAME, TRANSFORM_ORIGIN_NAME] {
            for ty in [TYPE_UIELEMENT, TYPE_BORDER] {
                assert_eq!(find(ty, name), (UNO_ERR_UNKNOWN_PROPERTY, 7), "{name:?}, registered: {registered}");
                assert_eq!(last_error(), format!("unknown property {name}"));
            }
            // Nor can a caller be first and own the property that the theme layer then finds.
            let mut id = 7u32;
            // SAFETY: as above.
            let status = unsafe {
                uno_register_property(TYPE_UIELEMENT, name.as_ptr(), name.len(), VALUE_KIND_F64, 0, &mut id)
            };
            assert_eq!((status, id), (UNO_ERR_INVALID_ARGUMENT, 7), "{name:?}, registered: {registered}");
        }
    }
    assert_eq!(find(TYPE_BORDER, "Opacity").0, UNO_OK);
}

fn table_only_type() -> u32 {
    uno_meta::metadata_api::type_by_name("Microsoft.UI.Xaml.Controls.CalendarView").unwrap().0
}

#[test]
fn metadata_xaml_load_resolves_host_type_by_element_name_and_x_type() {
    init();
    let ty = register_class(TYPE_CONTROL, "HostXaml.GateControl");
    let root = xaml_load(
        r#"<local:GateControl xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
             xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
             xmlns:local="using:HostXaml" Tag="{x:Type local:GateControl}" />"#,
    )
    .unwrap_or_else(|status| panic!("load failed {status}: {}", last_error()));
    assert_eq!(object_type(root), ty);
    assert_eq!(get_string(root, prop(TYPE_CONTROL, "Tag")), "HostXaml.GateControl");
    assert_eq!(uno_release(root), UNO_OK);
}

#[test]
fn xaml_load_reports_positioned_parse_errors() {
    init();
    assert_eq!(xaml_load("<Grid"), Err(UNO_ERR_XAML_PARSE));
    let message = last_error();
    assert!(message.starts_with("<string>:1:"), "message {message:?}");

    let uri = "ms-appx:///Gate.xaml";
    let text = "<Grid xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\">\n  <NoSuchElement />\n</Grid>";
    let mut handle = 0u64;
    // SAFETY: both strings are valid for reads; `handle` is a valid out pointer.
    let status =
        unsafe { uno_xaml_load(text.as_ptr(), text.len(), uri.as_ptr(), uri.len(), &mut handle) };
    assert_eq!(status, UNO_ERR_XAML_PARSE);
    assert!(last_error().starts_with("ms-appx:///Gate.xaml:2:"), "{}", last_error());
}

#[test]
fn foreign_state_is_released_once_and_stale_handles_are_refused() {
    init();
    let ty = register_class(TYPE_FRAMEWORKELEMENT, "Host.State.Element");
    let element = create(ty);
    let releases = AtomicUsize::new(0);
    let ctx = &releases as *const AtomicUsize as *mut c_void;
    assert_eq!(uno_set_foreign_state(element, ctx, Some(count_release)), UNO_OK);
    let mut ud = std::ptr::null_mut();
    // SAFETY: `ud` is a valid out pointer.
    assert_eq!(unsafe { uno_get_foreign_state(element, &mut ud) }, UNO_OK);
    assert_eq!(ud, ctx);
    assert_eq!(releases.load(Ordering::SeqCst), 0);
    assert_eq!(uno_release(element), UNO_OK);
    assert_eq!(releases.load(Ordering::SeqCst), 1, "released once on destroy");
    // SAFETY: as above.
    assert_eq!(unsafe { uno_get_foreign_state(element, &mut ud) }, UNO_ERR_STALE_HANDLE);
    assert_eq!(uno_set_foreign_state(element, ctx, Some(count_release)), UNO_ERR_STALE_HANDLE);
    assert_eq!(releases.load(Ordering::SeqCst), 1);
}

#[test]
fn foreign_typed_property_on_a_foreign_class_round_trips_and_releases_once() {
    init();
    let ty = register_class(TYPE_CONTROL, "Host.Foreign.Control");
    let mut foreign_prop = 0u32;
    // SAFETY: valid name and out pointer.
    let status = unsafe {
        uno_register_property(ty, b"HostData".as_ptr(), 8, VALUE_KIND_FOREIGN, 0, &mut foreign_prop)
    };
    assert_eq!(status, UNO_OK);
    let control = create(ty);
    let first = AtomicUsize::new(0);
    let second = AtomicUsize::new(0);
    let first_ctx = &first as *const AtomicUsize as *mut c_void;
    let second_ctx = &second as *const AtomicUsize as *mut c_void;
    assert_eq!(uno_set_foreign(control, foreign_prop, first_ctx, Some(count_release)), UNO_OK);
    assert_eq!(uno_set_foreign(control, foreign_prop, second_ctx, Some(count_release)), UNO_OK);
    assert_eq!(first.load(Ordering::SeqCst), 1);
    let mut ud = std::ptr::null_mut();
    // SAFETY: `ud` is a valid out pointer.
    assert_eq!(unsafe { uno_get_foreign(control, foreign_prop, &mut ud) }, UNO_OK);
    assert_eq!(ud, second_ctx);
    assert_eq!(uno_release(control), UNO_OK);
    assert_eq!((first.load(Ordering::SeqCst), second.load(Ordering::SeqCst)), (1, 1));
}

struct EventState {
    count: Cell<u32>,
    handle: Cell<u64>,
    event: Cell<u32>,
}

extern "C" fn record_event(ctx: *mut c_void, handle: u64, event: u32) {
    // SAFETY: `ctx` points at a live `EventState`.
    let state = unsafe { &*(ctx as *const EventState) };
    state.count.set(state.count.get() + 1);
    state.handle.set(handle);
    state.event.set(event);
}

#[test]
fn event_subscription_receives_click_raised_through_raise_event() {
    use uno_meta::tables::EVENT_BUTTONBASE_CLICK;
    init();
    let button = create(TYPE_BUTTON);
    let state = EventState { count: Cell::new(0), handle: Cell::new(0), event: Cell::new(0) };
    let releases = AtomicUsize::new(0);
    let mut token = 0u64;
    // SAFETY: `state` and `releases` outlive the subscription; `token` is a valid out pointer.
    let status = unsafe {
        uno_subscribe_event(
            button,
            EVENT_BUTTONBASE_CLICK,
            Some(record_event),
            &state as *const EventState as *mut c_void,
            None,
            &mut token,
        )
    };
    assert_eq!(status, UNO_OK, "{}", last_error());
    assert_ne!(token, 0);
    assert_eq!(uno_raise_event(button, EVENT_BUTTONBASE_CLICK), UNO_OK);
    assert_eq!(state.count.get(), 1);
    assert_eq!(state.handle.get(), button);
    assert_eq!(state.event.get(), EVENT_BUTTONBASE_CLICK);

    assert_eq!(uno_unsubscribe_event(button, token), UNO_OK);
    assert_eq!(uno_raise_event(button, EVENT_BUTTONBASE_CLICK), UNO_OK);
    assert_eq!(state.count.get(), 1, "unsubscribed handler does not run");
    assert_eq!(uno_unsubscribe_event(button, token), UNO_ERR_INVALID_ARGUMENT);

    // A release callback runs once when the handle goes away with the subscription live.
    let mut token2 = 0u64;
    // SAFETY: as above.
    let status = unsafe {
        uno_subscribe_event(
            button,
            EVENT_BUTTONBASE_CLICK,
            Some(record_event),
            &releases as *const AtomicUsize as *mut c_void,
            Some(count_release),
            &mut token2,
        )
    };
    assert_eq!(status, UNO_OK);
    assert_eq!(uno_release(button), UNO_OK);
    assert_eq!(releases.load(Ordering::SeqCst), 1);
}

#[test]
fn raise_event_refuses_an_event_not_declared_on_the_type() {
    use uno_meta::tables::EVENT_BUTTONBASE_CLICK;
    init();
    let canvas = create_canvas();
    assert_eq!(uno_raise_event(canvas, EVENT_BUTTONBASE_CLICK), UNO_ERR_INVALID_ARGUMENT);
    assert_eq!(uno_raise_event(canvas, u32::MAX), UNO_ERR_INVALID_ARGUMENT);
    assert_eq!(uno_release(canvas), UNO_OK);
}

thread_local! {
    static LAUNCHED: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn on_launched(ctx: *mut c_void, _handle: u64, _args: *const u8, _len: usize, kind: i32) {
    assert!(ctx.is_null());
    assert_eq!(kind, 0, "ActivationKind.Launch");
    LAUNCHED.with(|count| count.set(count.get() + 1));
}

#[test]
fn application_subclass_launches_through_start_with_object() {
    use uno_meta::tables::TYPE_APPLICATION;
    use uno_styling::application::Application;
    init();
    let ty = register_class(TYPE_APPLICATION, "Host.App.GateApplication");
    set_callback(ty, UNO_SLOT_ON_LAUNCHED, as_callback(on_launched as extern "C" fn(_, _, _, _, _)), std::ptr::null_mut());
    let app = create(ty);
    assert_eq!(uno_application_start(app), UNO_OK, "{}", last_error());
    assert_eq!(LAUNCHED.with(Cell::get), 1, "OnLaunched ran once");
    assert!(Application::window().is_some(), "the core Window exists");
    assert_eq!(Application::existing().map(|app| app.type_index().0), Some(ty));

    // A non-Application object is refused.
    let canvas = create_canvas();
    assert_eq!(uno_application_start(canvas), UNO_ERR_TYPE_MISMATCH);
    assert_eq!(uno_release(canvas), UNO_OK);
    assert_eq!(uno_release(app), UNO_OK);
}

#[test]
fn bases_every_abi02_base_is_subclassable() {
    use uno_meta::tables::{
        TYPE_DEPENDENCYOBJECT, TYPE_ITEMSCONTROL, TYPE_PAGE, TYPE_PANEL, TYPE_SELECTOR,
        TYPE_USERCONTROL,
    };
    init();
    let bases = [
        ("Control", TYPE_CONTROL),
        ("ContentControl", TYPE_CONTENTCONTROL),
        ("Panel", TYPE_PANEL),
        ("FrameworkElement", TYPE_FRAMEWORKELEMENT),
        ("UserControl", TYPE_USERCONTROL),
        ("Page", TYPE_PAGE),
        ("ItemsControl", TYPE_ITEMSCONTROL),
        ("Selector", TYPE_SELECTOR),
        ("DependencyObject", TYPE_DEPENDENCYOBJECT),
    ];
    for (label, base) in bases {
        let ty = register_class(base, &format!("Host.Bases.{label}Sub"));
        let measures = Cell::new(0u32);
        if base != TYPE_DEPENDENCYOBJECT {
            set_callback(ty, UNO_SLOT_MEASURE_OVERRIDE, as_callback(count_measure as extern "C" fn(_, _, _, _, _, _)), &measures as *const Cell<u32> as *mut c_void);
        }
        let object = create(ty);
        assert_eq!(object_type(object), ty, "{label}");
        assert_eq!(uno_type_is_assignable(base, ty), 1, "{label}");
        if base != TYPE_DEPENDENCYOBJECT {
            layout(object);
            assert!(measures.get() >= 1, "{label}: measure callback ran");
        }
        assert_eq!(uno_release(object), UNO_OK, "{label}");
    }
}

extern "C" fn reentrant_measure(
    ctx: *mut c_void,
    handle: u64,
    _w: f64,
    _h: f64,
    out_w: *mut f64,
    out_h: *mut f64,
) {
    // SAFETY: `ctx` points at a live `u32` property ID; the out pointers are valid.
    let opacity = unsafe { *(ctx as *const u32) };
    // Re-enter the core from inside the callback.
    assert_eq!(uno_set_f64(handle, opacity, 0.5), UNO_OK);
    let mut value = 0.0;
    // SAFETY: `value` is a valid out pointer.
    assert_eq!(unsafe { uno_get_f64(handle, opacity, &mut value) }, UNO_OK);
    assert_eq!(value, 0.5);
    // SAFETY: the out pointers are valid for one write.
    unsafe {
        *out_w = 5.0;
        *out_h = 5.0;
    }
}

#[test]
fn reentry_from_a_measure_callback_into_the_core_is_safe() {
    init();
    let ty = register_class(TYPE_CONTROL, "Host.Reentry.Control");
    let opacity = prop(TYPE_CONTROL, "Opacity");
    set_callback(ty, UNO_SLOT_MEASURE_OVERRIDE, as_callback(reentrant_measure as extern "C" fn(_, _, _, _, _, _)), &opacity as *const u32 as *mut c_void);
    let control = create(ty);
    layout(control);
    let mut value = 0.0;
    // SAFETY: `value` is a valid out pointer.
    assert_eq!(unsafe { uno_get_f64(control, opacity, &mut value) }, UNO_OK);
    assert_eq!(value, 0.5);
    assert_eq!(uno_release(control), UNO_OK);
}

/// A host view-model with one string property, `Name`.
struct HostViewModel {
    name: std::cell::RefCell<String>,
    observer: Cell<Option<(extern "C" fn(*mut c_void), *mut c_void)>>,
    releases: Cell<u32>,
}

extern "C" fn vm_get(
    ctx: *mut c_void,
    name_ptr: *const u8,
    name_len: usize,
    out_kind: *mut i32,
    _out_f64: *mut f64,
    out_ptr: *mut *const u8,
    out_len: *mut usize,
) -> i32 {
    // SAFETY: `ctx` is the live `HostViewModel`; the name and out pointers are valid.
    unsafe {
        let vm = &*(ctx as *const HostViewModel);
        if std::slice::from_raw_parts(name_ptr, name_len) != b"Name" {
            return 1;
        }
        let name = vm.name.borrow();
        *out_kind = VALUE_KIND_STRING;
        *out_ptr = name.as_ptr();
        *out_len = name.len();
    }
    0
}

extern "C" fn vm_set(
    _ctx: *mut c_void,
    _name_ptr: *const u8,
    _name_len: usize,
    _kind: i32,
    _f64_value: f64,
    _ptr: *const u8,
    _len: usize,
) -> i32 {
    1
}

extern "C" fn vm_subscribe(
    ctx: *mut c_void,
    _name_ptr: *const u8,
    _name_len: usize,
    cb: extern "C" fn(*mut c_void),
    cb_ctx: *mut c_void,
) -> u64 {
    // SAFETY: `ctx` is the live `HostViewModel`.
    let vm = unsafe { &*(ctx as *const HostViewModel) };
    vm.observer.set(Some((cb, cb_ctx)));
    7
}

extern "C" fn vm_unsubscribe(ctx: *mut c_void, _name_ptr: *const u8, _name_len: usize, token: u64) {
    assert_eq!(token, 7);
    // SAFETY: `ctx` is the live `HostViewModel`.
    let vm = unsafe { &*(ctx as *const HostViewModel) };
    vm.observer.set(None);
}

extern "C" fn vm_release(ctx: *mut c_void) {
    // SAFETY: `ctx` is the live `HostViewModel`.
    let vm = unsafe { &*(ctx as *const HostViewModel) };
    vm.releases.set(vm.releases.get() + 1);
}

#[test]
fn foreign_bindable_view_model_binds_through_data_context() {
    use uno_meta::tables::{PROP_FRAMEWORKELEMENT_DATACONTEXT, TYPE_TEXTBLOCK};
    init();
    let vm = HostViewModel {
        name: std::cell::RefCell::new("first".to_owned()),
        observer: Cell::new(None),
        releases: Cell::new(0),
    };
    let mut vm_handle = 0u64;
    // SAFETY: `vm` outlives the handle; `vm_handle` is a valid out pointer.
    let status = unsafe {
        uno_create_foreign_bindable(
            Some(vm_get),
            Some(vm_set),
            Some(vm_subscribe),
            Some(vm_unsubscribe),
            &vm as *const HostViewModel as *mut c_void,
            Some(vm_release),
            &mut vm_handle,
        )
    };
    assert_eq!(status, UNO_OK, "{}", last_error());

    let text_block = xaml_load(
        r#"<TextBlock xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Text="{Binding Name}" />"#,
    )
    .unwrap_or_else(|status| panic!("load failed {status}: {}", last_error()));
    let text = prop(TYPE_TEXTBLOCK, "Text");
    assert_eq!(uno_set_object(text_block, PROP_FRAMEWORKELEMENT_DATACONTEXT, vm_handle), UNO_OK);
    assert_eq!(get_string(text_block, text), "first");

    // The host raises a change through the callback the binding subscribed.
    *vm.name.borrow_mut() = "second".to_owned();
    let (cb, cb_ctx) = vm.observer.get().expect("the binding subscribed to Name");
    cb(cb_ctx);
    assert_eq!(get_string(text_block, text), "second");

    assert_eq!(uno_release(vm_handle), UNO_OK);
    assert_eq!(vm.releases.get(), 0, "the DataContext still holds the view-model");
    assert_eq!(uno_release(text_block), UNO_OK);
    assert_eq!(vm.releases.get(), 1, "released once when the last reference goes");
}

/// Rust counterpart of the C readiness gate's teardown (ROADMAP SC5): after releasing every
/// handle, no handle is live and the object count is back to its value before the scenario.
#[test]
fn teardown_leaves_no_live_handles_or_objects() {
    use uno_meta::tables::{
        EVENT_BUTTONBASE_CLICK, PROP_FRAMEWORKELEMENT_DATACONTEXT, TYPE_BUTTON,
    };
    init();
    // The first frame with a Control creates the thread's framework caches; warm them first.
    let warm = create(TYPE_CONTENTCONTROL);
    layout(warm);
    assert_eq!(uno_release(warm), UNO_OK);
    assert_eq!(uno_live_handle_count(), 0);
    let objects_before = uno_live_object_count();

    let ty = register_class(TYPE_CONTROL, "Host.Teardown.Control");
    let measures = Cell::new(0u32);
    set_callback(
        ty,
        UNO_SLOT_MEASURE_OVERRIDE,
        as_callback(count_measure as extern "C" fn(_, _, _, _, _, _)),
        &measures as *const Cell<u32> as *mut c_void,
    );
    let control = xaml_load(
        r#"<local:Control xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
             xmlns:local="using:Host.Teardown" Tag="{Binding Name}" />"#,
    )
    .unwrap_or_else(|status| panic!("load failed {status}: {}", last_error()));
    let vm = HostViewModel {
        name: std::cell::RefCell::new("v".to_owned()),
        observer: Cell::new(None),
        releases: Cell::new(0),
    };
    let mut vm_handle = 0u64;
    // SAFETY: `vm` outlives the handle; `vm_handle` is a valid out pointer.
    let status = unsafe {
        uno_create_foreign_bindable(
            Some(vm_get),
            Some(vm_set),
            Some(vm_subscribe),
            Some(vm_unsubscribe),
            &vm as *const HostViewModel as *mut c_void,
            Some(vm_release),
            &mut vm_handle,
        )
    };
    assert_eq!(status, UNO_OK);
    assert_eq!(uno_set_object(control, PROP_FRAMEWORKELEMENT_DATACONTEXT, vm_handle), UNO_OK);
    layout(control);
    assert!(measures.get() >= 1);
    let button = create(TYPE_BUTTON);
    let state = EventState { count: Cell::new(0), handle: Cell::new(0), event: Cell::new(0) };
    let mut token = 0u64;
    // SAFETY: `state` outlives the subscription; `token` is a valid out pointer.
    let status = unsafe {
        uno_subscribe_event(
            button,
            EVENT_BUTTONBASE_CLICK,
            Some(record_event),
            &state as *const EventState as *mut c_void,
            None,
            &mut token,
        )
    };
    assert_eq!(status, UNO_OK);
    assert_eq!(uno_raise_event(button, EVENT_BUTTONBASE_CLICK), UNO_OK);
    assert_eq!(state.count.get(), 1);
    assert!(uno_live_handle_count() >= 3);

    for handle in [button, vm_handle, control] {
        assert_eq!(uno_release(handle), UNO_OK);
    }
    assert_eq!(vm.releases.get(), 1);
    assert_eq!(uno_live_handle_count(), 0);
    assert_eq!(uno_live_object_count(), objects_before);
}

thread_local! {
    static REVEALED: std::cell::RefCell<Option<uno_base::Strong<DependencyObject>>> =
        const { std::cell::RefCell::new(None) };
}

fn reveal(object: &DependencyObject, _: &PropertyChange) {
    REVEALED.set(uno_base::Weak::from_ref(object).upgrade());
}

/// A property whose changed callback gives the object behind a handle.
fn register_probe(name: &'static str) -> u32 {
    DependencyProperty::register(
        TypeIndex(uno_meta::tables::TYPE_DEPENDENCYOBJECT),
        name,
        VALUE_KIND_F64,
        PropertyMetadata { default: Value::F64(0.0), changed: Some(reveal), create_default: None },
        0,
    )
    .expect("probe property")
    .0
}

fn object_behind(handle: u64, probe: u32) -> uno_base::Strong<DependencyObject> {
    assert_eq!(uno_set_f64(handle, probe, 1.0), UNO_OK);
    assert_eq!(uno_clear_value(handle, probe), UNO_OK);
    REVEALED.take().expect("the object behind the handle")
}

/// A 200x100 window with `content`, after its first frame.
fn open_window(content: u64) -> u64 {
    let mut window = 0u64;
    // SAFETY: `window` is a valid out pointer.
    assert_eq!(unsafe { uno_window_create(200.0, 100.0, 1.0, &mut window) }, UNO_OK);
    assert_eq!(uno_window_set_content(window, content), UNO_OK);
    let mut needs_frame = 0i32;
    // SAFETY: `needs_frame` is a valid out pointer.
    assert_eq!(unsafe { uno_window_frame(window, 0, &mut needs_frame) }, UNO_OK);
    window
}

fn pump_ms(ms: u64) {
    // SAFETY: a null out pointer is allowed.
    assert_eq!(unsafe { uno_pump(ms * 1_000_000, std::ptr::null_mut()) }, UNO_OK);
}

/// A C host has no other way to give an element a tooltip than ToolTipService.ToolTip (11-03).
#[test]
fn tool_tip_property_set_by_the_host_opens_the_tool_tip() {
    use uno_element::{FocusState, ToolTip, UIElement, get_actual_tool_tip};
    use uno_meta::tables::{TYPE_TOOLTIP, TYPE_TOOLTIPSERVICE};
    init();
    let property = prop(TYPE_TOOLTIPSERVICE, "ToolTip");
    let probe = register_probe("ToolTipProbe");
    let object = |handle: u64| object_behind(handle, probe);
    // The first round fills the framework caches of the thread.
    let mut objects_before = 0;
    for round in 0..3u64 {
        let button = create(TYPE_BUTTON);
        if round == 1 {
            let tooltip = create(TYPE_TOOLTIP);
            assert_eq!(uno_set_object(button, property, tooltip), UNO_OK);
            let own = object(tooltip);
            let actual = get_actual_tool_tip(&object(button));
            assert!(actual.is_some_and(|actual| actual.ptr_eq(&own)), "the host's ToolTip");
            assert_eq!(uno_release(tooltip), UNO_OK);
        } else {
            // SAFETY: the literal is valid for reads of its length.
            assert_eq!(unsafe { uno_set_string(button, property, b"Save".as_ptr(), 4) }, UNO_OK);
            assert_eq!(get_string(button, property), "Save");
        }
        let element = object(button);
        let tooltip = get_actual_tool_tip(&element).expect("the property registers the Button");

        let window = open_window(button);
        let start = round * 10_000;
        pump_ms(start);
        assert!(UIElement::focus(&element, FocusState::Keyboard), "keyboard focus");
        pump_ms(start);
        pump_ms(start + 799);
        assert!(!ToolTip::is_open(&tooltip));
        pump_ms(start + 800);
        assert!(ToolTip::is_open(&tooltip), "keyboard focus opens the tooltip");
        drop((tooltip, element));

        assert_eq!(uno_window_destroy(window), UNO_OK);
        assert_eq!(uno_release(button), UNO_OK);
        pump_ms(start + 1000);
        assert_eq!(uno_live_handle_count(), 0);
        if round == 0 {
            objects_before = uno_live_object_count();
        }
    }
    assert_eq!(uno_live_object_count(), objects_before, "no object outlives its handles");
}

/// The same with a page: its markup brings the first tooltip, and the host replaces it (11-14).
#[test]
fn tool_tip_of_a_loaded_page_is_replaced_by_the_host() {
    use uno_element::{ToolTip, get_actual_tool_tip};
    use uno_host::input_event::{
        PointerDeviceKind, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_POINTER_MOVE,
    };
    use uno_meta::tables::{
        PROP_CONTENTCONTROL_CONTENT, PROP_TEXTBLOCK_TEXT, TYPE_PAGE, TYPE_TOOLTIPSERVICE,
    };
    init();
    let property = prop(TYPE_TOOLTIPSERVICE, "ToolTip");
    let content = prop(TYPE_PAGE, "Content");
    let probe = register_probe("PageToolTipProbe");
    let move_to = |window: u64, x: f64, ms: u64| {
        // SAFETY: every field is a number or a pointer that may be null.
        let mut event: UnoInputEvent = unsafe { std::mem::zeroed() };
        event.size = size_of::<UnoInputEvent>() as u32;
        event.kind = UNO_INPUT_POINTER_MOVE;
        event.timestamp_ns = ms * 1_000_000;
        event.pointer_id = 1;
        event.device = PointerDeviceKind::Mouse as u32;
        event.flags = UNO_INPUT_FLAG_IN_RANGE;
        (event.x, event.y) = (x, 50.0);
        let mut handled = 0i32;
        // SAFETY: `event` and `handled` are valid for the call.
        let status = unsafe { uno_window_input(window, &event, &mut handled) };
        assert_eq!(status, UNO_OK, "{}", last_error());
    };
    // The first round fills the framework caches of the thread.
    let mut objects_before = 0;
    for round in 0..3u64 {
        // The tooltip owner covers the left half of the page.
        let page = xaml_load(
            r#"<Page xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
                 <Border Width="100" HorizontalAlignment="Left" Background="Red" ToolTipService.ToolTip="Save" />
               </Page>"#,
        )
        .unwrap_or_else(|status| panic!("load failed {status}: {}", last_error()));
        let mut owner = 0u64;
        // SAFETY: `owner` is a valid out pointer.
        assert_eq!(unsafe { uno_get_object(page, content, &mut owner) }, UNO_OK);
        assert_eq!(get_string(owner, property), "Save");
        let element = object_behind(owner, probe);
        let window = open_window(page);

        let mut now = 1000 + round * 10_000;
        let mut hover = |text: &str| {
            let tooltip = get_actual_tool_tip(&element).expect("the owner is registered");
            // A string is shown by a TextBlock.
            let Value::Object(block) = tooltip.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT))
            else {
                panic!("{text}: no content")
            };
            assert_eq!(block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)), Value::Str(text.into()));
            pump_ms(now);
            move_to(window, 50.0, now);
            pump_ms(now + 799);
            assert!(!ToolTip::is_open(&tooltip), "{text}: open before the hover time");
            pump_ms(now + 800);
            assert!(ToolTip::is_open(&tooltip), "{text}: hovering opens it");
            now += 1000;
            tooltip
        };
        let first = hover("Save");
        // SAFETY: the literal is valid for reads of its length.
        assert_eq!(unsafe { uno_set_string(owner, property, b"Save all".as_ptr(), 8) }, UNO_OK);
        assert!(!ToolTip::is_open(&first), "the replaced tooltip closes");
        move_to(window, 150.0, 2000 + round * 10_000);
        let second = hover("Save all");
        assert!(!second.ptr_eq(&first));
        drop((first, second, element));

        // Shut down with the tooltip open.
        assert_eq!(uno_window_destroy(window), UNO_OK);
        for handle in [owner, page] {
            assert_eq!(uno_release(handle), UNO_OK);
        }
        pump_ms(9000 + round * 10_000);
        assert_eq!(uno_live_handle_count(), 0);
        if round == 0 {
            objects_before = uno_live_object_count();
        }
    }
    assert_eq!(uno_live_object_count(), objects_before, "no object outlives its handles");
}
