//! APP-05 `Windows.*` subset (D-07, D-08): every member is callable headlessly with in-memory
//! or fake defaults, OS side effects go through `HostServices`, and the approved unsupported
//! members return `ApiError::NotSupported("Type.Member")`.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::Arc;

use uno_appmodel::{
    ApiError, ApplicationData, ApplicationDataLocality, Clipboard, DataPackage,
    DisplayInformation, FileAccessMode, Launcher, SettingValue, StorageFile, UIColorType,
    UISettings, resolve_app_data_uri, standard_data_formats,
};
use uno_host::services::{self, BytesSink, DisplayInfo, HostServices, StrSink};
use uno_styling::framework_theming::{FixedSystemSettings, install_system_settings};
use uno_types::Color;

const ROOT: &str = "C:/apps/demo";

thread_local! {
    static OS_CLIPBOARD: RefCell<Option<String>> = const { RefCell::new(None) };
    static LAUNCHED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CHANGED: Cell<u32> = const { Cell::new(0) };
}

fn str_arg<'a>(ptr: *const u8, len: usize) -> &'a str {
    // SAFETY: the core passes a UTF-8 buffer valid for `len` bytes during the call.
    unsafe { std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).unwrap() }
}

extern "C" fn host_clipboard_get(_ctx: *mut c_void, sink_ctx: *mut c_void, sink: StrSink) -> u32 {
    match OS_CLIPBOARD.with(|c| c.borrow().clone()) {
        Some(text) => {
            sink(sink_ctx, text.as_ptr(), text.len());
            1
        }
        None => 0,
    }
}

extern "C" fn host_clipboard_set(_ctx: *mut c_void, ptr: *const u8, len: usize) {
    let text = str_arg(ptr, len).to_string();
    OS_CLIPBOARD.with(|c| *c.borrow_mut() = if text.is_empty() { None } else { Some(text) });
}

extern "C" fn host_launch(_ctx: *mut c_void, ptr: *const u8, len: usize) -> u32 {
    LAUNCHED.with(|l| l.borrow_mut().push(str_arg(ptr, len).to_string()));
    1
}

extern "C" fn host_root(_ctx: *mut c_void, sink_ctx: *mut c_void, sink: StrSink) -> u32 {
    sink(sink_ctx, ROOT.as_ptr(), ROOT.len());
    1
}

extern "C" fn host_read(
    _ctx: *mut c_void,
    ptr: *const u8,
    len: usize,
    sink_ctx: *mut c_void,
    sink: BytesSink,
) -> u32 {
    if str_arg(ptr, len) == "C:/apps/demo/LocalState/notes/a.txt" {
        sink(sink_ctx, b"hello".as_ptr(), 5);
        1
    } else {
        0
    }
}

extern "C" fn host_display(_ctx: *mut c_void, _window: u64, out: *mut DisplayInfo) -> u32 {
    // SAFETY: the core passes a valid out pointer.
    unsafe {
        *out = DisplayInfo {
            screen_width_raw_pixels: 2560,
            screen_height_raw_pixels: 1600,
            raw_pixels_per_view_pixel: 1.5,
            logical_dpi: 144.0,
            current_orientation: 1,
        };
    }
    1
}

fn install_fake_host() {
    services::install(HostServices {
        clipboard_get: Some(host_clipboard_get),
        clipboard_set: Some(host_clipboard_set),
        launcher_launch_uri: Some(host_launch),
        application_data_root: Some(host_root),
        read_file: Some(host_read),
        display_information: Some(host_display),
        ..HostServices::EMPTY
    })
    .expect("install fake host");
}

extern "C" fn count_changed(_ctx: *mut c_void) {
    CHANGED.with(|c| c.set(c.get() + 1));
}

fn not_supported(member: &'static str) -> ApiError {
    ApiError::NotSupported(member)
}

// --- Clipboard / DataPackage --------------------------------------------------------------

#[test]
fn clipboard_round_trips_an_in_memory_buffer_and_raises_content_changed() {
    services::uninstall();
    let token = Clipboard::add_content_changed(count_changed, std::ptr::null_mut());
    let mut package = DataPackage::new();
    package.set_text("copied");
    Clipboard::set_content(&package);
    assert_eq!(CHANGED.with(Cell::get), 1);
    assert_eq!(Clipboard::get_content().get_text().as_deref(), Ok("copied"));

    Clipboard::clear();
    assert_eq!(CHANGED.with(Cell::get), 2);
    assert!(!Clipboard::get_content().contains(standard_data_formats::TEXT));

    assert!(Clipboard::remove_content_changed(token));
    Clipboard::set_content(&package);
    assert_eq!(CHANGED.with(Cell::get), 2, "a removed handler does not run");
    assert_eq!(Clipboard::flush(), Err(not_supported("Clipboard.Flush")));
}

#[test]
fn clipboard_text_goes_through_the_host_slots_when_installed() {
    install_fake_host();
    let mut package = DataPackage::new();
    package.set_text("to the os");
    Clipboard::set_content(&package);
    assert_eq!(OS_CLIPBOARD.with(|c| c.borrow().clone()).as_deref(), Some("to the os"));

    // Another app changed the OS clipboard: GetContent reads it.
    OS_CLIPBOARD.with(|c| *c.borrow_mut() = Some("from the os".to_string()));
    assert_eq!(Clipboard::get_content().get_text().as_deref(), Ok("from the os"));

    Clipboard::clear();
    assert_eq!(OS_CLIPBOARD.with(|c| c.borrow().clone()), None);
    services::uninstall();
}

#[test]
fn clipboard_does_not_mix_stale_or_foreign_formats() {
    // 06-REVIEW WR-04.
    install_fake_host();
    let mut text = DataPackage::new();
    text.set_text("old text");
    Clipboard::set_content(&text);

    // A package without text clears the OS text instead of inheriting it.
    let mut html = DataPackage::new();
    html.set_html_format("<b>x</b>");
    Clipboard::set_content(&html);
    let view = Clipboard::get_content();
    assert!(!view.contains(standard_data_formats::TEXT), "the old OS text is not this package's");
    assert!(view.contains(standard_data_formats::HTML));

    // Another app replaces the clipboard: this app's HTML is no longer reported.
    OS_CLIPBOARD.with(|c| *c.borrow_mut() = Some("from another app".to_string()));
    let view = Clipboard::get_content();
    assert_eq!(view.get_text().as_deref(), Ok("from another app"));
    assert!(!view.contains(standard_data_formats::HTML), "foreign text is not mixed with our HTML");

    Clipboard::clear();
    services::uninstall();
}

#[test]
fn data_package_stores_each_format_and_the_view_reads_them() {
    let mut package = DataPackage::new();
    assert_eq!(package.requested_operation(), DataPackage::OPERATION_NONE);
    package.set_text("t");
    package.set_web_link("https://platform.uno/");
    package.set_html_format("<b>x</b>");
    package.set_rtf("{\\rtf1 x}");
    package.set_bitmap("ms-appx:///Assets/logo.png");
    package.set_data("Custom", "v");
    package.set_requested_operation(DataPackage::OPERATION_COPY | DataPackage::OPERATION_MOVE);
    package.properties_mut().insert("Title".to_string(), "Share".to_string());

    let view = package.get_view();
    assert_eq!(view.get_text().as_deref(), Ok("t"));
    assert_eq!(view.get_web_link().as_deref(), Ok("https://platform.uno/"));
    assert_eq!(view.get_uri().as_deref(), Ok("https://platform.uno/"), "Uri and WebLink share a format");
    assert_eq!(view.get_html_format().as_deref(), Ok("<b>x</b>"));
    assert_eq!(view.get_rtf().as_deref(), Ok("{\\rtf1 x}"));
    assert_eq!(view.get_bitmap().as_deref(), Ok("ms-appx:///Assets/logo.png"));
    assert_eq!(view.get_data("Custom").as_deref(), Ok("v"));
    assert_eq!(view.requested_operation(), 3);
    assert_eq!(view.properties().get("Title").map(String::as_str), Some("Share"));
    assert!(view.available_formats().contains(&standard_data_formats::HTML.to_string()));
    assert!(matches!(view.get_data("Missing"), Err(ApiError::NotFound(_))));

    // The view is a snapshot: later package changes do not reach it.
    package.set_text("changed");
    assert_eq!(view.get_text().as_deref(), Ok("t"));
    // SetUri stores the same format as SetWebLink (StandardDataFormats.Uri == WebLink).
    package.set_uri("https://example.com/");
    assert_eq!(package.get_view().get_web_link().as_deref(), Ok("https://example.com/"));
}

// --- ApplicationData / StorageFile --------------------------------------------------------

#[test]
fn application_data_folders_resolve_under_the_host_root() {
    install_fake_host();
    let data = ApplicationData::current();
    assert_eq!(data.local_folder().unwrap().path(), "C:/apps/demo/LocalState");
    assert_eq!(data.roaming_folder().unwrap().path(), "C:/apps/demo/RoamingState");
    assert_eq!(data.local_cache_folder().unwrap().path(), "C:/apps/demo/LocalCache");
    assert_eq!(data.temporary_folder().unwrap().path(), "C:/apps/demo/TempState");
    assert_eq!(data.local_folder().unwrap().name(), "LocalState");
    assert_eq!(data.version(), 0);
    services::uninstall();
    assert!(matches!(ApplicationData::current().local_folder(), Err(ApiError::NotFound(_))));
}

#[test]
fn application_data_settings_are_key_value_containers_per_locality() {
    let local = ApplicationData::current().local_settings();
    let roaming = ApplicationData::current().roaming_settings();
    assert_eq!(local.locality(), ApplicationDataLocality::Local);
    assert_eq!(roaming.locality(), ApplicationDataLocality::Roaming);
    local.insert("count", SettingValue::I64(3));
    local.insert("name", SettingValue::Str("a".to_string()));
    assert_eq!(local.get("count"), Some(SettingValue::I64(3)));
    assert_eq!(roaming.get("count"), None, "localities are separate");
    assert_eq!(local.len(), 2);
    assert_eq!(local.remove("count"), Some(SettingValue::I64(3)));
    // A second handle sees the same values.
    assert_eq!(ApplicationData::current().local_settings().get("name"), Some(SettingValue::Str("a".to_string())));
    local.clear();
    assert_eq!(local.len(), 0);
}

#[test]
fn application_data_unsupported_members_return_not_supported() {
    let data = ApplicationData::current();
    assert_eq!(data.signal_data_changed(), Err(not_supported("ApplicationData.SignalDataChanged")));
    assert!(matches!(
        data.get_publisher_cache_folder("x"),
        Err(ApiError::NotSupported("ApplicationData.GetPublisherCacheFolder"))
    ));
}

#[test]
fn storage_file_from_path_reads_through_the_host_and_rejects_escapes() {
    install_fake_host();
    let file = StorageFile::get_file_from_path_async("C:/apps/demo/LocalState/notes/a.txt").expect("file");
    assert_eq!(file.name(), "a.txt");
    assert_eq!(file.path(), "C:/apps/demo/LocalState/notes/a.txt");
    assert!(file.exists());
    assert_eq!(file.open_async(FileAccessMode::Read).as_deref(), Ok(&b"hello"[..]));
    assert!(matches!(
        file.open_async(FileAccessMode::ReadWrite),
        Err(ApiError::NotSupported("StorageFile.OpenAsync"))
    ));

    assert!(matches!(
        StorageFile::get_file_from_path_async("C:/apps/demo/LocalState/missing.txt"),
        Err(ApiError::NotFound(_))
    ));
    for escape in [
        "C:/apps/demo/LocalState/../../secret.txt",
        "C:/elsewhere/a.txt",
        "notes/a.txt",
    ] {
        assert!(
            matches!(StorageFile::get_file_from_path_async(escape), Err(ApiError::AccessDenied(_))),
            "{escape} must be rejected"
        );
    }
    services::uninstall();
}

#[test]
fn storage_file_from_application_uri_resolves_appdata_and_package_files() {
    install_fake_host();
    let file = StorageFile::get_file_from_application_uri_async("ms-appdata:///local/notes/a.txt").expect("appdata file");
    assert_eq!(file.path(), "C:/apps/demo/LocalState/notes/a.txt");
    assert_eq!(file.open_async(FileAccessMode::Read).as_deref(), Ok(&b"hello"[..]));

    uno_imaging::package_provider::install_package_bytes_provider(std::ptr::null_mut(), package_bytes);
    let packaged = StorageFile::get_file_from_application_uri_async("ms-appx:///Assets/data.bin").expect("package file");
    assert_eq!(packaged.name(), "data.bin");
    assert_eq!(packaged.open_async(FileAccessMode::Read).as_deref(), Ok(&[1u8, 2, 3][..]));
    assert!(matches!(
        StorageFile::get_file_from_application_uri_async("ms-appx:///Assets/none.bin"),
        Err(ApiError::NotFound(_))
    ));
    assert!(matches!(
        StorageFile::get_file_from_application_uri_async("https://example.com/a"),
        Err(ApiError::InvalidArgument(_))
    ));
    services::uninstall();
}

fn package_bytes(_ctx: *mut c_void, path: &uno_imaging::PackagePath) -> Option<&'static [u8]> {
    (path.as_str() == "Assets/data.bin").then_some(&[1u8, 2, 3][..])
}

#[test]
fn ms_appdata_uris_map_to_the_four_folders_and_reject_traversal() {
    install_fake_host();
    assert_eq!(resolve_app_data_uri("ms-appdata:///local/a/b.png").as_deref(), Ok("C:/apps/demo/LocalState/a/b.png"));
    assert_eq!(resolve_app_data_uri("ms-appdata:///roaming/x").as_deref(), Ok("C:/apps/demo/RoamingState/x"));
    assert_eq!(resolve_app_data_uri("ms-appdata:///temp/x").as_deref(), Ok("C:/apps/demo/TempState/x"));
    assert_eq!(resolve_app_data_uri("MS-APPDATA:///LocalCache/x").as_deref(), Ok("C:/apps/demo/LocalCache/x"));
    for bad in [
        "ms-appdata:///local/../x",
        "ms-appdata:///other/x",
        "ms-appdata:///local/",
        "ms-appx:///x",
        "ms-appdata:///local/..\\..\\..\\Windows\\win.ini",
        "ms-appdata:///local/C:/Windows/win.ini",
    ] {
        assert!(resolve_app_data_uri(bad).is_err(), "{bad}");
    }
    services::uninstall();
}

// --- Launcher -----------------------------------------------------------------------------

#[test]
fn launcher_validates_the_uri_and_calls_the_host() {
    services::uninstall();
    assert_eq!(Launcher::launch_uri_async("https://platform.uno/"), Ok(false), "no host: not launched");
    install_fake_host();
    assert_eq!(Launcher::launch_uri_async("https://platform.uno/"), Ok(true));
    assert_eq!(LAUNCHED.with(|l| l.borrow().clone()), vec!["https://platform.uno/".to_string()]);
    for bad in [
        "",
        "no-scheme",
        "1http://x",
        "://x",
        // 06-REVIEW WR-02: drive paths and `file:` URIs never reach the host's launcher.
        "C:\\Windows\\System32\\cmd.exe",
        "c:/Windows/System32/cmd.exe",
        "file:///C:/Windows/System32/cmd.exe",
        "FILE://server/share/x.exe",
    ] {
        assert!(matches!(Launcher::launch_uri_async(bad), Err(ApiError::InvalidArgument(_))), "{bad}");
    }
    assert_eq!(
        LAUNCHED.with(|l| l.borrow().len()),
        1,
        "refused URIs are not passed to the host"
    );
    let file = StorageFile::get_file_from_path_async("C:/apps/demo/LocalState/notes/a.txt").unwrap();
    assert_eq!(Launcher::launch_file_async(&file), Err(not_supported("Launcher.LaunchFileAsync")));
    services::uninstall();
}

// --- UISettings / DisplayInformation ------------------------------------------------------

#[test]
fn ui_settings_reads_the_system_settings_provider() {
    let accent = Color { a: 255, r: 0x10, g: 0x60, b: 0xB0 };
    let mut light = FixedSystemSettings::light();
    light.accent_color = accent;
    install_system_settings(Arc::new(light));
    let settings = UISettings::new();
    assert_eq!(settings.get_color_value(UIColorType::Background), Color { a: 255, r: 255, g: 255, b: 255 });
    assert_eq!(settings.get_color_value(UIColorType::Foreground), Color { a: 255, r: 0, g: 0, b: 0 });
    assert_eq!(settings.get_color_value(UIColorType::Accent), accent);
    assert_ne!(settings.get_color_value(UIColorType::AccentDark1), accent);
    assert_eq!(settings.get_color_value(UIColorType::Complement), Color { a: 0, r: 0, g: 0, b: 0 });

    install_system_settings(Arc::new(FixedSystemSettings::dark()));
    assert_eq!(settings.get_color_value(UIColorType::Background), Color { a: 255, r: 0, g: 0, b: 0 });
    assert_eq!(settings.text_scale_factor(), 1.0);
    assert!(settings.animations_enabled());
}

#[test]
fn display_information_reads_the_host_slot_or_the_headless_default() {
    services::uninstall();
    let default = DisplayInformation::get_for_current_view();
    assert_eq!((default.screen_width_in_raw_pixels(), default.screen_height_in_raw_pixels()), (1920, 1080));
    assert_eq!(default.logical_dpi(), 96.0);
    assert_eq!(default.raw_pixels_per_view_pixel(), 1.0);
    assert_eq!(default.resolution_scale(), 100);
    assert_eq!(default.current_orientation(), DisplayInformation::ORIENTATION_LANDSCAPE);

    install_fake_host();
    let info = DisplayInformation::get_for_current_view();
    assert_eq!((info.screen_width_in_raw_pixels(), info.screen_height_in_raw_pixels()), (2560, 1600));
    assert_eq!(info.logical_dpi(), 144.0);
    assert_eq!(info.raw_pixels_per_view_pixel(), 1.5);
    assert_eq!(info.resolution_scale(), 150);
    services::uninstall();
}

#[test]
fn display_information_events_subscribe_raise_and_unsubscribe() {
    CHANGED.with(|c| c.set(0));
    let dpi = DisplayInformation::add_dpi_changed(count_changed, std::ptr::null_mut());
    let orientation = DisplayInformation::add_orientation_changed(count_changed, std::ptr::null_mut());
    DisplayInformation::notify_dpi_changed();
    DisplayInformation::notify_orientation_changed();
    assert_eq!(CHANGED.with(Cell::get), 2);
    assert!(DisplayInformation::remove_dpi_changed(dpi));
    assert!(!DisplayInformation::remove_dpi_changed(dpi), "a token removes once");
    assert!(DisplayInformation::remove_orientation_changed(orientation));
    DisplayInformation::notify_dpi_changed();
    DisplayInformation::notify_orientation_changed();
    assert_eq!(CHANGED.with(Cell::get), 2);
}

// --- Given_Image.When_Loaded_From_AppData_LocalFolder (ms-appdata, RES-07/APP-05) ---------

const TEST_IMAGE_100_150: &[u8] = include_bytes!("../../../tests/assets/package/Assets/test_image_100_150.png");

thread_local! {
    static DISK_ROOT: RefCell<String> = const { RefCell::new(String::new()) };
    static OPENED: Cell<u32> = const { Cell::new(0) };
}

fn image_package(_ctx: *mut c_void, path: &uno_imaging::PackagePath) -> Option<&'static [u8]> {
    (path.as_str() == "Assets/test_image_100_150.png").then_some(TEST_IMAGE_100_150)
}

extern "C" fn disk_root(_ctx: *mut c_void, sink_ctx: *mut c_void, sink: StrSink) -> u32 {
    let root = DISK_ROOT.with(|root| root.borrow().clone());
    sink(sink_ctx, root.as_ptr(), root.len());
    1
}

/// The test plays the host: it reads files under its scratch root from disk.
extern "C" fn disk_read(
    _ctx: *mut c_void,
    ptr: *const u8,
    len: usize,
    sink_ctx: *mut c_void,
    sink: BytesSink,
) -> u32 {
    match std::fs::read(str_arg(ptr, len)) {
        Ok(bytes) => {
            sink(sink_ctx, bytes.as_ptr(), bytes.len());
            1
        }
        Err(_) => 0,
    }
}

extern "C" fn on_image_opened(_ctx: *mut c_void, _sender: &uno_props::DependencyObject) {
    OPENED.with(|opened| opened.set(opened.get() + 1));
}

extern "C" fn noop(_: *mut c_void) {}

/// Port of uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Image.cs
/// `When_Loaded_From_AppData_LocalFolder`: a package image is copied into
/// `ApplicationData.Current.LocalFolder` and loaded through `ms-appdata:///Local/newfile.png`.
/// Adaptations: the core has no file-write API (D-18), so the test, acting as the host, writes
/// the copy; and the assertion is the `BitmapImage` opening at the image's 100x150 pixel size
/// instead of `WaitForLoaded` on an `Image` in the window.
extern "C" fn shown(_ctx: *mut std::ffi::c_void, _source: &uno_props::DependencyObject, _data: &uno_imaging::ImageData) {}

#[test]
fn when_loaded_from_app_data_local_folder() {
    use uno_gfx::DrawingFactory;
    let queue = uno_dispatch::DispatcherQueue::create_on_current_thread(uno_host::HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    let factory = uno_gfx_skia::SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
    uno_imaging::install_image_decoder(factory.create_image_decoder());
    uno_imaging::package_provider::install_package_bytes_provider(std::ptr::null_mut(), image_package);
    let scratch = std::env::temp_dir().join(format!("uno-appmodel-appdata-{}", std::process::id()));
    DISK_ROOT.with(|root| *root.borrow_mut() = scratch.to_string_lossy().replace('\\', "/"));
    services::install(HostServices {
        application_data_root: Some(disk_root),
        read_file: Some(disk_read),
        ..HostServices::EMPTY
    })
    .expect("install disk host");

    // var file = await StorageFile.GetFileFromApplicationUriAsync(new Uri("ms-appx:///Assets/test_image_100_150.png"));
    let file = StorageFile::get_file_from_application_uri_async("ms-appx:///Assets/test_image_100_150.png")
        .expect("package image");
    let bytes = file.open_async(FileAccessMode::Read).expect("read the package image");
    // await file.CopyAsync(ApplicationData.Current.LocalFolder, "newfile.png", ReplaceExisting);
    let local = ApplicationData::current().local_folder().expect("local folder");
    std::fs::create_dir_all(local.path()).unwrap();
    std::fs::write(format!("{}/newfile.png", local.path()), &bytes).unwrap();

    // var bitmapImage = new BitmapImage(new Uri("ms-appdata:///Local/newfile.png"));
    let bitmap = uno_imaging::BitmapImage::create();
    uno_imaging::BitmapImage::add_image_opened_handler(&bitmap, on_image_opened, std::ptr::null_mut(), None);
    uno_imaging::BitmapImage::set_uri_source_from_string(&bitmap, Some("ms-appdata:///Local/newfile.png"));
    // A source opens once something displays it (Uno's test shows it in an Image).
    let _shown = uno_imaging::subscribe(&bitmap, shown, std::ptr::null_mut(), None, None, true);
    assert_eq!(OPENED.with(Cell::get), 0, "opens asynchronously, on the next pump");
    queue.pump(0).expect("pump");

    assert_eq!(OPENED.with(Cell::get), 1, "ImageOpened");
    assert_eq!(uno_imaging::BitmapImage::pixel_width(&bitmap), 100);
    assert_eq!(uno_imaging::BitmapImage::pixel_height(&bitmap), 150);

    // A missing ms-appdata file fails instead of opening.
    let missing = uno_imaging::BitmapImage::create();
    uno_imaging::BitmapImage::set_uri_source_from_string(&missing, Some("ms-appdata:///local/none.png"));
    let _missing_shown = uno_imaging::subscribe(&missing, shown, std::ptr::null_mut(), None, None, true);
    queue.pump(0).expect("pump");
    assert_eq!(uno_imaging::BitmapImage::pixel_width(&missing), 0);

    services::uninstall();
    let _ = std::fs::remove_dir_all(scratch);
}
