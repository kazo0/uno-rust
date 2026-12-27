//! The overflow menu of the CommandBar on the catalog page CommandsLayout, opened and used with
//! real pointer events, through the loader and as a compiled page (CTRL-02; quick plan
//! 261227-f73).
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

use std::cell::Cell;
use std::ffi::c_void;

use settings::CatalogSettings;
use uno_base::Strong;
use uno_element::{
    Control, EventIndex, FrameworkElement, Page, RoutedEventArgs, UIElement, commands::CommandBar,
    navigation::Frame,
};
use uno_host_headless::HeadlessHost;
use uno_meta::{
    dynamic_metadata::register_type,
    metadata_api::TypeIndex,
    tables::{EVENT_BUTTONBASE_CLICK, TYPE_PAGE},
};
use uno_props::{DependencyObject, Value};
use uno_styling::{Application, ResourceDictionary};
use uno_xaml::{ParseOptions, XamlReader};

type Element = Strong<DependencyObject>;

/// Enough for every opening and closing transition.
const FRAMES: u32 = 60;
const PAGE: &str = "CommandsLayout";

/// The page in a new host, built by the compiler or read by the loader.
fn load(compiled: bool) -> (HeadlessHost, Element) {
    let mut host = HeadlessHost::new(shell::WINDOW.0, shell::WINDOW.1, 1.0).unwrap();
    if compiled {
        shell::install_fluent().unwrap();
        pages::install().unwrap();
    } else {
        let dictionary = uno_theme_fluent::install().unwrap();
        ResourceDictionary::merge(&Application::resources(), &dictionary).unwrap();
        register_type(&format!("catalog.{PAGE}Page"), TypeIndex(TYPE_PAGE)).unwrap();
    }
    settings::apply(&CatalogSettings::DEFAULT);
    let frame = Frame::create();
    Frame::navigate(&frame, pages::page_type(PAGE).unwrap(), None).unwrap();
    let Value::Object(page) = Frame::content(&frame) else { panic!("no page") };
    assert_eq!(Page::component(&page).is_some(), compiled, "activation");
    if !compiled {
        XamlReader::load_into_with_events(
            include_str!("../pages/CommandsLayout.xaml"),
            Some("ms-appx:///catalog/pages/CommandsLayout.xaml"),
            &ParseOptions::untrusted(),
            &page,
            settings::connect_event,
        )
        .unwrap();
    }
    pages::load_into(&page, PAGE).unwrap();
    host.set_content(frame).unwrap();
    host.run_until_idle().unwrap();
    (host, page)
}

/// Left, top, right and bottom of `element` in the window.
fn bounds(element: &Element) -> [f64; 4] {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    let (x, y) = (matrix.offset_x, matrix.offset_y);
    [x, y, x + f64::from(size.width), y + f64::from(size.height)]
}

fn part(control: &Element, name: &str) -> Element {
    Control::get_template_child(control, name).unwrap_or_else(|| panic!("no part {name}"))
}

/// A click of the mouse, or a tap with a finger, at the centre of `element`.
fn press(host: &mut HeadlessHost, touch: bool, element: &Element) {
    let [left, top, right, bottom] = bounds(element);
    let (x, y) = ((left + right) / 2.0, (top + bottom) / 2.0);
    if touch {
        host.finger().tap(host, x, y).unwrap();
    } else {
        let mut mouse = host.mouse();
        mouse.move_to(host, x, y).unwrap();
        host.pump_frames(1).unwrap();
        mouse.tap(host, x, y).unwrap();
    }
    host.pump_frames(FRAMES).unwrap();
}

/// The colours of the frame inside `area`.
fn crop(host: &HeadlessHost, [left, top, right, bottom]: [f64; 4]) -> Vec<[u8; 4]> {
    let frame = host.pixels();
    let columns = left.round() as usize..right.round() as usize;
    (top.round() as usize..bottom.round() as usize)
        .flat_map(|y| columns.clone().map(move |x| (y * shell::WINDOW.0 as usize + x) * 4))
        .map(|i| frame[i..i + 4].try_into().unwrap())
        .collect()
}

thread_local! {
    static CLICKS: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_click(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    CLICKS.set(CLICKS.get() + 1);
}

/// Opens the menu, looks at it and chooses "Settings". Returns the bounds and the pixels of the
/// open menu.
fn open_and_choose(compiled: bool, touch: bool) -> ([f64; 4], Vec<[u8; 4]>) {
    let (mut host, page) = load(compiled);
    let bar = FrameworkElement::find_name(&page, "SampleCommandBar").unwrap();
    let command = CommandBar::dynamic_secondary_commands(&bar).pop().unwrap();
    let click = EventIndex(EVENT_BUTTONBASE_CLICK);
    UIElement::add_handler(&command, click, count_click, std::ptr::null_mut(), None, false);

    let more = part(&bar, "MoreButton");
    // The mouse rests on the More button in both frames.
    let [left, top, right, bottom] = bounds(&more);
    if !touch {
        host.mouse().move_to(&mut host, (left + right) / 2.0, (top + bottom) / 2.0).unwrap();
        host.pump_frames(FRAMES).unwrap();
    }
    let build = if compiled { "compiled" } else { "loader" };
    press(&mut host, touch, &more);
    assert!(CommandBar::is_open(&bar), "{build}: open");
    let menu = bounds(&part(&bar, "SecondaryItemsControl"));
    let content = bounds(&part(&bar, "ContentRoot"));
    assert!(menu[1] >= content[3], "{build}: the menu {menu:?} lies on the bar {content:?}");
    assert!((menu[1] - content[3]).abs() <= 1.0, "{build}: {menu:?} is not below {content:?}");
    assert!((menu[2] - content[2]).abs() <= 1.0, "{build}: {menu:?} is not at the right end of {content:?}");
    let pixels = crop(&host, menu);
    let label = crop(&host, bounds(&part(&command, "OverflowTextLabel")));
    assert!(label.iter().any(|pixel| *pixel != label[0]), "{build}: the label is drawn");

    press(&mut host, touch, &command);
    assert_eq!(CLICKS.take(), 1, "{build}: Click");
    assert!(!CommandBar::is_open(&bar), "{build}: the command closes the bar");
    let after = crop(&host, menu);
    let changed = pixels.iter().zip(&after).filter(|(open, closed)| open != closed).count();
    assert!(changed * 10 > pixels.len() * 5, "{build}: only {changed} of {} pixels show the menu", pixels.len());
    (menu, pixels)
}

fn both_builds_agree(touch: bool) {
    // Application resources, theme caches and activation factories are thread-local.
    let [loader, compiled] = [false, true]
        .map(|compiled| std::thread::spawn(move || open_and_choose(compiled, touch)))
        .map(|build| build.join().unwrap());
    assert_eq!(compiled.0, loader.0, "the bounds of the menu");
    assert!(compiled.1 == loader.1, "the pixels of the menu");
}

#[test]
fn the_overflow_menu_works_by_mouse_in_both_builds() {
    both_builds_agree(false);
}

#[test]
fn the_overflow_menu_works_by_touch_in_both_builds() {
    both_builds_agree(true);
}
