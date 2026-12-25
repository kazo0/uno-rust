//! Open each catalog popup through the loader and the compiled by-use build and compare them.
//! A popup's contents are created by the framework, so no page names their types (CR-01).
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
use uno_base::Strong;
use uno_element::{
    Control, FlyoutBase, FrameworkElement, Page, Popup, UIElement, VisualTreeHelper,
    navigation::Frame,
};
use uno_host_headless::HeadlessHost;
use uno_meta::{
    dynamic_metadata::register_type,
    metadata_api::{PropertyIndex, TypeIndex, is_assignable_from, type_info},
    tables::*,
};
use uno_props::{DependencyObject, Value};
use uno_styling::{Application, ResourceDictionary};
use uno_xaml::{ParseOptions, XamlReader};

type Element = Strong<DependencyObject>;
type Open = fn(&mut HeadlessHost, &Element);

/// One popup: its page, a label for failures, and how to open it.
struct Case {
    page: &'static str,
    name: &'static str,
    open: Open,
}

#[derive(Debug)]
struct Shot {
    closed: Vec<u8>,
    open: Vec<u8>,
    /// The type of every element in the open popups, and whether a control has a template root.
    tree: Vec<String>,
    /// Pixel bounds of each open popup: left, top, right, bottom.
    bounds: Vec<[usize; 4]>,
}

const WIDTH: usize = shell::WINDOW.0 as usize;
const HEIGHT: usize = shell::WINDOW.1 as usize;

fn named(page: &Element, name: &str) -> Element {
    FrameworkElement::find_name(page, name).unwrap_or_else(|| panic!("no {name}"))
}

fn object(owner: &Element, property: u32) -> Element {
    match owner.get_value(PropertyIndex(property)) {
        Value::Object(value) => value,
        other => panic!("no object in property {property}: {other:?}"),
    }
}

fn show_flyout(host: &mut HeadlessHost, page: &Element) {
    let button = named(page, "FlyoutButton");
    FlyoutBase::show_at(&object(&button, PROP_BUTTON_FLYOUT), &button).unwrap();
    host.pump_frames(FRAMES).unwrap();
}

/// Enough for every opening transition. A page with a focused text box never goes idle,
/// because its caret timer keeps running.
const FRAMES: u32 = 60;

fn shoot(case: &Case, compiled: bool) -> Shot {
    let mut host = HeadlessHost::new(shell::WINDOW.0, shell::WINDOW.1, 1.0).unwrap();
    if compiled {
        shell::install_fluent().unwrap();
        pages::install().unwrap();
    } else {
        let dictionary = uno_theme_fluent::install().unwrap();
        ResourceDictionary::merge(&Application::resources(), &dictionary).unwrap();
        register_type(&format!("catalog.{}Page", case.page), TypeIndex(TYPE_PAGE)).unwrap();
    }
    settings::apply(&CatalogSettings::DEFAULT);
    let frame = Frame::create();
    Frame::navigate(&frame, pages::page_type(case.page).unwrap(), None).unwrap();
    let Value::Object(page) = Frame::content(&frame) else {
        panic!("no {} page", case.page)
    };
    assert_eq!(
        Page::component(&page).is_some(),
        compiled,
        "{} activation",
        case.page
    );
    if !compiled {
        let path = format!("{}/pages/{}.xaml", env!("CARGO_MANIFEST_DIR"), case.page);
        let uri = format!("ms-appx:///catalog/pages/{}.xaml", case.page);
        XamlReader::load_into_with_options(
            &std::fs::read_to_string(path).unwrap(),
            Some(&uri),
            &ParseOptions::untrusted(),
            Some(&page),
        )
        .unwrap();
    }
    pages::load_into(&page, case.page).unwrap();
    host.set_content(frame).unwrap();
    host.run_until_idle().unwrap();
    assert!(VisualTreeHelper::get_open_popups(host.content_root()).is_empty());
    let closed = host.pixels();
    (case.open)(&mut host, &page);

    let mut shot = Shot {
        closed,
        open: host.pixels(),
        tree: Vec::new(),
        bounds: Vec::new(),
    };
    for popup in VisualTreeHelper::get_open_popups(host.content_root()) {
        let child = Popup::child(&popup).expect("an open popup has a child");
        let matrix = UIElement::transform_to_visual(&child, None);
        let size = UIElement::render_size(&child);
        let clamp = |v: f64, max: usize| (v.max(0.0) as usize).min(max);
        shot.bounds.push([
            clamp(matrix.offset_x.floor(), WIDTH),
            clamp(matrix.offset_y.floor(), HEIGHT),
            clamp((matrix.offset_x + f64::from(size.width)).ceil(), WIDTH),
            clamp((matrix.offset_y + f64::from(size.height)).ceil(), HEIGHT),
        ]);
        let mut stack = vec![(0, child)];
        while let Some((depth, node)) = stack.pop() {
            let count = VisualTreeHelper::get_children_count(&node) as i32;
            stack.extend(
                (0..count)
                    .rev()
                    .filter_map(|i| VisualTreeHelper::get_child(&node, i))
                    .map(|child| (depth + 1, child)),
            );
            let bare = is_assignable_from(TypeIndex(TYPE_CONTROL), node.type_index())
                && Control::template_root(&node).is_none();
            shot.tree.push(format!(
                "{:depth$}{}{}",
                "",
                type_info(node.type_index()).unwrap().name(),
                if bare { " (no template)" } else { "" }
            ));
        }
    }
    shot
}

/// Pixels in `area` whose channels differ by more than `threshold`, and the area.
fn differing(
    a: &[u8],
    b: &[u8],
    [left, top, right, bottom]: [usize; 4],
    threshold: u8,
) -> (usize, usize) {
    let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
    let count = (top..bottom)
        .flat_map(|y| (left..right).map(move |x| y * WIDTH + x))
        .filter(|&i| {
            a[i].iter()
                .zip(b[i])
                .any(|(x, y)| x.abs_diff(y) > threshold)
        })
        .count();
    (
        count,
        right.saturating_sub(left) * bottom.saturating_sub(top),
    )
}

fn check(case: &'static Case) {
    // The two scalar limits of the frozen CPU policy, as in compiled_theme_flip.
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
    // Application resources, theme caches and activation factories are thread-local.
    let loader = std::thread::spawn(move || shoot(case, false));
    let compiled = std::thread::spawn(move || shoot(case, true));
    let (loader, compiled) = (loader.join().unwrap(), compiled.join().unwrap());
    let name = case.name;

    // Two blank images must not pass: the loader build drew something inside each popup.
    assert!(!loader.bounds.is_empty(), "{name}: no popup is open");
    for area in &loader.bounds {
        let (drawn, _) = differing(&loader.open, &loader.closed, *area, threshold);
        assert!(drawn > 0, "{name}: the loader drew nothing in {area:?}");
    }
    let (count, total) = differing(
        &compiled.open,
        &loader.open,
        [0, 0, WIDTH, HEIGHT],
        threshold,
    );
    assert!(
        count as f64 / total as f64 <= fraction,
        "{name}: {count}/{total} pixels differ\nloader {:#?}\ncompiled {:#?}",
        loader.tree,
        compiled.tree
    );
    // A small popup is less than the allowed fraction of a whole frame, so apply the same
    // limits to its own area, and compare what is inside it.
    assert_eq!(compiled.tree, loader.tree, "{name}: popup contents");
    assert_eq!(compiled.bounds, loader.bounds, "{name}: popup bounds");
    for area in &loader.bounds {
        let (count, total) = differing(&compiled.open, &loader.open, *area, threshold);
        assert!(
            count as f64 / total as f64 <= fraction,
            "{name}: {count}/{total} pixels differ in {area:?}"
        );
    }
}

#[test]
fn tracer_flyout_matches_the_loader() {
    check(&Case {
        page: "FlyoutsDialogs",
        name: "Flyout",
        open: show_flyout,
    });
}
