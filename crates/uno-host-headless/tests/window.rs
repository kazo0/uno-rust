//! The headless host binds the core `Window` to its content root on the fake clock (APP-01,
//! D-06): an `Application` subclass fills the window from `on_launched`, `Window::activate`
//! asks the host for a frame, and the next pump renders the window's content.

mod support;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_APPLICATION;
use uno_props::{ClassVTable, DependencyObject, LaunchActivatedEventArgs};

use uno_element::Window;
use uno_host_headless::{HeadlessHost, ServiceCall};
use uno_styling::Application;

static APP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPLICATION),
    base: Some(Application::class_vtable()),
    on_launched: Some(on_launched),
    ..ClassVTable::EMPTY
};

fn on_launched(_app: &DependencyObject, _args: &mut LaunchActivatedEventArgs) {
    let window = Application::window().expect("window");
    Window::set_title(&window, "Headless");
    Window::set_content(&window, Some(support::build_border_basic())).expect("content");
}

fn create_app() -> Strong<DependencyObject> {
    Application::create_subclass(&APP_VTABLE)
}

#[test]
fn tracer_launched_window_binds_to_the_headless_root_and_renders_a_frame() {
    let mut host = HeadlessHost::new(200.0, 120.0, 1.0).expect("headless host");
    uno_element::window::install_window_factory();
    Application::start(create_app).expect("start");
    let window = Application::window().expect("window");

    host.bind_window(&window).expect("bind");
    Window::activate(&window);

    assert!(
        host.services_log()
            .iter()
            .any(|call| matches!(call, ServiceCall::Frame { .. })),
        "Activate asks the host for a frame"
    );
    assert!(host.pixels().is_empty(), "nothing is rendered before the pump");
    host.run_until_idle().expect("idle");

    let root = host.content_root();
    assert!(root.root_visual().is_some_and(|visual| {
        Window::content(&window).is_some_and(|content| content.ptr_eq(&visual))
    }));
    assert!(root.recorded_element_count() > 0, "the window's content was recorded");
    let pixels = host.pixels();
    assert_eq!(pixels.len(), 200 * 120 * 4);
    assert!(pixels.chunks(4).any(|px| px[3] != 0), "the border painted pixels");
}

#[test]
fn headless_host_installs_fake_app_services_for_the_windows_subset() {
    let scratch = std::env::temp_dir().join(format!("uno-headless-window-appdata-{}", std::process::id()));
    let host = HeadlessHost::new(100.0, 100.0, 1.5)
        .expect("headless host")
        .with_application_data_root(&scratch)
        .expect("root");
    use uno_host::services;

    // Clipboard: an in-memory OS clipboard.
    assert_eq!(services::clipboard_get(), None);
    assert!(services::clipboard_set("copied"));
    assert_eq!(services::clipboard_get().as_deref(), Some("copied"));

    // Launcher: recorded and reported launched.
    assert_eq!(services::launch_uri("https://platform.uno/"), Some(true));
    assert_eq!(host.launched_uris(), vec!["https://platform.uno/".to_string()]);

    // Application data: the scratch root, and reads only under it.
    let root = services::application_data_root().expect("root");
    assert_eq!(root, scratch.to_string_lossy().replace('\\', "/"));
    let file = scratch.join("LocalState").join("a.txt");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, b"abc").unwrap();
    assert_eq!(services::read_file(&format!("{root}/LocalState/a.txt")).as_deref(), Some(&b"abc"[..]));
    let outside = std::env::temp_dir().join(format!("uno-headless-outside-{}.txt", std::process::id()));
    std::fs::write(&outside, b"no").unwrap();
    assert_eq!(services::read_file(&outside.to_string_lossy()), None, "outside the root");

    // Display: 1920x1080 at 96 dpi times the host scale.
    let display = services::display_information(0).expect("display");
    assert_eq!((display.screen_width_raw_pixels, display.screen_height_raw_pixels), (1920, 1080));
    assert_eq!((display.raw_pixels_per_view_pixel, display.logical_dpi), (1.5, 144.0));

    let _ = std::fs::remove_file(outside);
    let _ = std::fs::remove_dir_all(scratch);
}

/// Renders a 48 px `FontIcon` with `glyph` in a 64x64 window served from `package_root` and
/// returns its RGBA pixels.
fn render_font_icon(package_root: &std::path::Path, glyph: &str) -> Vec<u8> {
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{PROP_FONTICON_FONTSIZE, PROP_FONTICON_GLYPH};
    use uno_props::Value;

    let mut host = HeadlessHost::new(64.0, 64.0, 1.0)
        .expect("headless host")
        .with_package_root(package_root)
        .expect("package root");
    let icon = uno_element::FontIcon::create();
    icon.set_value(PropertyIndex(PROP_FONTICON_GLYPH), Value::Str(std::rc::Rc::from(glyph)))
        .expect("glyph");
    icon.set_value(PropertyIndex(PROP_FONTICON_FONTSIZE), Value::F64(48.0)).expect("size");
    host.set_content(icon).expect("content");
    host.run_until_idle().expect("idle");
    host.pixels()
}

/// Uno's Skia head draws symbols from `FeatureConfiguration.Font.SymbolsFont`
/// (`ms-appx:///Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf`, Uno.Fonts.Fluent 2.9.4), which
/// the test package commits at that path: the CheckBox check glyph (U+E73E) draws from it, and
/// draws something else (fallback) when the package lacks the font (CTRL-02, A11Y-02).
#[test]
fn symbol_font_glyph_draws_from_package() {
    let package = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/assets/package");
    assert!(package.join("Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf").is_file());
    let with_font = render_font_icon(&package, "\u{E73E}");
    let inked = with_font.chunks(4).filter(|px| px[3] != 0).count();
    assert!(inked > 20, "the check glyph drew {inked} pixels");

    let empty = std::env::temp_dir().join(format!("uno-headless-empty-package-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    let without_font = render_font_icon(&empty, "\u{E73E}");
    let _ = std::fs::remove_dir_all(&empty);
    assert_ne!(with_font, without_font, "the glyph comes from the package's symbol font");
}
