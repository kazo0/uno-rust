//! The catalog pages (SC1, A11Y-02): the NavigationView/Frame shell loads each embedded XAML
//! family page through the Phase 6 loader under the Fluent theme and renders it headlessly.

#[path = "../src/pages.rs"]
#[allow(dead_code)]
mod pages;
#[path = "../src/settings.rs"]
#[allow(dead_code)]
mod settings;
#[path = "../src/shell.rs"]
#[allow(dead_code)]
mod shell;

use uno_base::Strong;
use uno_element::FrameworkElement;
use uno_element::buttons::ToggleButton;
use uno_element::navigation::Frame;
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_FRAMEWORKELEMENT_ACTUALWIDTH;
use uno_props::{DependencyObject, Theme, Value};
use settings::CatalogSettings;

/// A headless host showing the catalog shell on page `name`, run until idle.
fn show(name: &str) -> HeadlessHost {
    let (width, height) = shell::WINDOW;
    let mut host = HeadlessHost::new(width, height, 1.0).expect("host");
    host.set_content(shell::startup().expect("shell")).expect("content");
    shell::navigate(name).unwrap_or_else(|e| panic!("navigate to {name}: {e}"));
    host.run_until_idle().unwrap_or_else(|e| panic!("{name} settles: {e}"));
    host
}

/// Distinct RGBA values in a rendered frame.
fn distinct_colors(pixels: &[u8]) -> usize {
    let mut colors: Vec<[u8; 4]> = pixels.as_chunks::<4>().0.to_vec();
    colors.sort_unstable();
    colors.dedup();
    colors.len()
}

/// Tracer: the shell navigates its Frame to the registered Buttons page type, the page's XAML
/// loads into it, and the headless host writes a non-blank PNG.
#[test]
fn buttons_page_renders_through_the_shell() {
    let host = show("Buttons");
    let frame = shell::frame().expect("frame");
    assert_eq!(Frame::source_page_type(&frame), pages::page_type("Buttons"), "SourcePageType is the registered type");
    assert!(shell::current_page().is_some(), "the frame shows a page");

    let out = std::env::temp_dir().join(format!("catalog-buttons-{}.png", std::process::id()));
    host.write_png(&out).expect("write PNG");
    let bytes = std::fs::read(&out).expect("read PNG");
    let _ = std::fs::remove_file(&out);
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG header");
    assert!(distinct_colors(&host.pixels()) > 8, "the page is not blank");
}

/// The named element `name` on the current page.
fn named(name: &str) -> Strong<DependencyObject> {
    let page = shell::current_page().expect("page");
    FrameworkElement::find_name(&page, name).unwrap_or_else(|| panic!("no {name} on the page"))
}

fn actual_width(element: &DependencyObject) -> f64 {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALWIDTH)) {
        Value::F64(width) => width,
        other => panic!("ActualWidth is {other:?}"),
    }
}

/// Applies `settings` through the catalog settings path and renders the next idle frame.
fn apply(host: &mut HeadlessHost, settings: &CatalogSettings) -> Vec<u8> {
    settings::apply(settings);
    host.run_until_idle().expect("settles after the settings change");
    host.pixels()
}

/// D-04: Dark and HighContrast each change the rendered page through the settings path.
/// (A round trip back to Light is not compared pixel-exact: two pre-existing gaps leave
/// differences, see deferred-items.md: CheckBox checked-state visuals are lost on a theme walk,
/// and the AcrylicBrush pane background, deferred to v2, keeps its HighContrast value.)
#[test]
fn theme_settings_change_the_rendered_page() {
    let mut host = show("Buttons");
    let light = host.pixels();
    let base = CatalogSettings::DEFAULT;
    let dark = apply(&mut host, &base.with_theme("dark").expect("dark"));
    assert!(light != dark, "Dark changes the page");
    let high_contrast = apply(&mut host, &base.with_theme("highcontrast").expect("highcontrast"));
    assert!(high_contrast != light && high_contrast != dark, "HighContrast changes the page");
}

/// D-04: text scale 150% and 200% re-lay out text (the button grows with its label) and change
/// the rendered page.
#[test]
fn text_scale_settings_relayout_text() {
    let mut host = show("Buttons");
    let button = named("DefaultButton");
    let mut width = actual_width(&button);
    let mut pixels = host.pixels();
    for text in ["150", "200"] {
        let next = apply(&mut host, &CatalogSettings::DEFAULT.with_text_scale(text).expect("scale"));
        let next_width = actual_width(&button);
        assert!(next_width > width, "{text}%: the button re-measures wider ({next_width} > {width})");
        assert!(pixels != next, "{text}%: the page changes");
        width = next_width;
        pixels = next;
    }
}

/// The Settings page drives the same path: checking its radio buttons (as a click or keyboard
/// selection does) changes the applied settings and the rendered frame.
#[test]
fn settings_page_radio_buttons_apply_the_settings() {
    let mut host = show("Settings");
    assert_eq!(ToggleButton::is_checked(&named("ThemeLight")), Some(true), "Light is checked");
    assert_eq!(ToggleButton::is_checked(&named("TextScale100")), Some(true), "100% is checked");
    let light = host.pixels();

    ToggleButton::set_is_checked(&named("ThemeDark"), Some(true)).expect("check Dark");
    host.run_until_idle().expect("settles");
    assert_eq!(settings::current().base_theme, Theme::Dark);
    assert!(light != host.pixels(), "Dark changes the frame");

    ToggleButton::set_is_checked(&named("ThemeHighContrast"), Some(true)).expect("check HighContrast");
    host.run_until_idle().expect("settles");
    assert!(settings::current().high_contrast);

    let before = host.pixels();
    ToggleButton::set_is_checked(&named("TextScale200"), Some(true)).expect("check 200%");
    host.run_until_idle().expect("settles");
    assert_eq!(settings::current().text_scale, 2.0);
    assert!(before != host.pixels(), "200% changes the frame");
}
