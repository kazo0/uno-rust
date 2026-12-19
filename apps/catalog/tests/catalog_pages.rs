//! The catalog pages (SC1, A11Y-02): the NavigationView/Frame shell loads each embedded XAML
//! family page through the Phase 6 loader under the Fluent theme and renders it headlessly.

#[path = "../src/pages.rs"]
#[allow(dead_code)]
mod pages;
#[path = "../src/shell.rs"]
#[allow(dead_code)]
mod shell;

use uno_element::navigation::Frame;
use uno_host_headless::HeadlessHost;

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
