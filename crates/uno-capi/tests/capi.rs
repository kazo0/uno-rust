//! Behaviour tests for the C ABI slice (ABI-01, ABI-03), calling the exports directly.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

use uno_base::live_objects;
use uno_capi::*;
use uno_meta::metadata_api::{TypeIndex, property_by_name};
use uno_meta::tables::{
    TYPE_CANVAS, TYPE_CONTENTCONTROL, TYPE_THICKNESS, VALUE_KIND_F64, VALUE_KIND_FOREIGN,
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
fn create_by_name_slider_is_not_activatable() {
    init();
    let mut handle = 0u64;
    // 06-09 gave Button a vtable; Slider is still table-only.
    let slider = b"Microsoft.UI.Xaml.Controls.Slider";
    // SAFETY: `slider` is valid for reads; `handle` is a valid out pointer.
    assert_eq!(
        unsafe { uno_create_by_name(slider.as_ptr(), slider.len(), &mut handle) },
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
