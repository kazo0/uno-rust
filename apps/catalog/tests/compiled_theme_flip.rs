//! Compare live theme changes on the same Frame and page through both backends.
#![cfg(feature = "compiled")]

#[path = "../src/pages.rs"]
#[allow(dead_code)]
mod pages;
#[path = "../src/settings.rs"]
#[allow(dead_code)]
mod settings;
#[path = "../src/shell.rs"]
#[allow(dead_code)]
mod shell;

use settings::CatalogSettings;
use uno_element::{Page, navigation::Frame};
use uno_host_headless::HeadlessHost;
use uno_meta::{dynamic_metadata::register_type, metadata_api::TypeIndex, tables::TYPE_PAGE};
use uno_props::Value;
use uno_styling::{Application, ResourceDictionary};
use uno_xaml::{ParseOptions, XamlReader};

const THEMES: [&str; 4] = ["light", "dark", "highcontrast", "light"];

fn render(name: &'static str, compiled: bool) -> [Vec<u8>; THEMES.len()] {
    let (width, height) = shell::WINDOW;
    let mut host = HeadlessHost::new(width, height, 1.0).unwrap();
    if compiled {
        shell::install_fluent().unwrap();
        pages::install().unwrap();
    } else {
        let dictionary = uno_theme_fluent::install().unwrap();
        ResourceDictionary::merge(&Application::resources(), &dictionary).unwrap();
        register_type(&format!("catalog.{name}Page"), TypeIndex(TYPE_PAGE)).unwrap();
    }
    settings::apply(&CatalogSettings::DEFAULT);
    let frame = Frame::create();
    Frame::navigate(&frame, pages::page_type(name).unwrap(), None).unwrap();
    let Value::Object(page) = Frame::content(&frame) else {
        panic!("no {name} page")
    };
    assert_eq!(
        Page::component(&page).is_some(),
        compiled,
        "{name} activation"
    );
    if !compiled {
        // Use the loader's existing-component entry so Frame retains the navigated
        // Page, including its resources and namescope, just as in the loader build.
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("pages/{name}.xaml"));
        let text = std::fs::read_to_string(path).unwrap();
        let uri = format!("ms-appx:///catalog/pages/{name}.xaml");
        XamlReader::load_into_with_events(
            &text,
            Some(&uri),
            &ParseOptions::untrusted(),
            &page,
            settings::connect_event,
        )
        .unwrap();
    }
    // In this build load_into only supplies the app data (including grouped Lists).
    pages::load_into(&page, name).unwrap();
    host.set_content(frame).unwrap();
    THEMES.map(|theme| {
        settings::apply(&CatalogSettings::DEFAULT.with_theme(theme).unwrap());
        host.run_until_idle()
            .unwrap_or_else(|e| panic!("{name} {theme}: {e}"));
        let pixels = host.pixels();
        assert_eq!(pixels.len(), width as usize * height as usize * 4);
        pixels
    })
}

#[test]
fn compiled_pages_follow_loader_through_live_theme_changes() {
    // Read the two scalar limits from the same frozen CPU policy as image-diff.
    let limit = |key: &str| {
        include_str!("../../../image-diff-policy.toml")
            .lines()
            .filter_map(|line| line.split('#').next()?.split_once('='))
            .find(|(name, _)| name.trim() == key)
            .unwrap()
            .1
            .trim()
    };
    let threshold = limit("channel_threshold").parse::<u8>().unwrap();
    let fraction = limit("max_diff_fraction").parse::<f64>().unwrap();
    let names: std::collections::BTreeSet<_> = pages::all_pages().collect();
    assert_eq!(names.len(), 11, "distinct catalog pages");
    for name in pages::all_pages() {
        // Application resources, theme caches and activation factories are thread-local.
        let loader = std::thread::spawn(move || render(name, false));
        let compiled = std::thread::spawn(move || render(name, true));
        let (loader, compiled) = (loader.join().unwrap(), compiled.join().unwrap());
        for (i, theme) in THEMES.iter().enumerate() {
            let differing = compiled[i]
                .as_chunks::<4>()
                .0
                .iter()
                .zip(loader[i].as_chunks::<4>().0)
                .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > threshold))
                .count();
            let compared = loader[i].len() / 4;
            assert!(
                differing as f64 / compared as f64 <= fraction,
                "{name} step {i} {theme}: {differing}/{compared} pixels differ"
            );
            if i > 0 {
                assert!(
                    loader[i] != loader[i - 1],
                    "{name} loader did not change to {theme}"
                );
                assert!(
                    compiled[i] != compiled[i - 1],
                    "{name} compiled did not change to {theme}"
                );
            }
        }
    }
}
