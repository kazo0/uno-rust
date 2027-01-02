//! The catalog as opened through its Frame, with the loader and with generated pages.
//! Check layout in window coordinates, including the shell header outside the Page.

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
use uno_element::focus_properties::{are_all_ancestors_visible, is_visible};
use uno_element::scrolling::ScrollViewer;
use uno_element::{Control, FrameworkElement, TextBlock, UIElement, UserControl, VisualTreeHelper, top_most_element_at};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from, type_info};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_NAME, TYPE_CONTROL, TYPE_SCROLLVIEWER, TYPE_TEXTBLOCK};
use uno_props::{DependencyObject, Value};
use uno_types::{Point, SizeF};

type Element = Strong<DependencyObject>;
const WIDTHS: [f32; 3] = [360.0, 390.0, 412.0];
const HEIGHT: f32 = 640.0;

fn show(name: &str, width: f32) -> (HeadlessHost, Element) {
    let mut host = HeadlessHost::new(width, HEIGHT, 1.0).expect("host");
    let nav = shell::startup().expect("shell");
    host.set_content(nav.clone()).expect("content");
    shell::navigate(name).expect("navigate");
    host.run_until_idle().expect("settles");
    (host, nav)
}

fn part(control: &Element, name: &str) -> Element {
    Control::get_template_child(control, name).unwrap_or_else(|| panic!("no {name}"))
}

fn named(name: &str) -> Element {
    FrameworkElement::find_name(&shell::current_page().expect("page"), name)
        .unwrap_or_else(|| panic!("no {name}"))
}

fn children(element: &Element) -> impl Iterator<Item = Element> {
    (0..VisualTreeHelper::get_children_count(element) as i32)
        .filter_map(|index| VisualTreeHelper::get_child(element, index))
}

fn descendants(root: &Element) -> impl Iterator<Item = Element> {
    let mut stack = vec![root.clone()];
    std::iter::from_fn(move || {
        let element = stack.pop()?;
        stack.extend(children(&element));
        Some(element)
    })
}

/// Left, top, right and bottom after scrolling.
fn bounds(element: &Element) -> [f64; 4] {
    let m = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    let (x, y) = (m.offset_x, m.offset_y);
    [x, y, x + m.m11 * f64::from(size.width), y + m.m22 * f64::from(size.height)]
}

fn center([left, top, right, bottom]: [f64; 4]) -> Point {
    Point { x: (left + right) / 2.0, y: (top + bottom) / 2.0 }
}

#[test]
fn the_title_is_whole_and_the_menu_button_is_free() {
    for width in WIDTHS {
        for name in pages::all_pages() {
            let (mut host, nav) = show(name, width);
            // Back is disabled on initial navigation. Enable it for a real input hit test.
            uno_element::navigation::NavigationView::set_is_back_enabled(&nav, true).expect("enable Back");
            host.run_until_idle().expect("Back enabled");
            let header = part(&nav, "HeaderContent");
            let title = descendants(&header).find(|e| {
                e.type_index().0 == TYPE_TEXTBLOCK && TextBlock::text(e) == Value::Str(name.into())
            }).unwrap_or_else(|| panic!("{name} at {width}: missing title"));
            let [left, top, right, bottom] = bounds(&title);
            assert!(is_visible(&title) && are_all_ancestors_visible(&title) && !UIElement::needs_clip(&title)
                && !TextBlock::is_text_trimmed(&title)
                && top >= 0.0 && bottom > top && bottom <= f64::from(HEIGHT)
                && right > left && right <= f64::from(width), "{name} at {width}: {:?}", bounds(&title));
            for button in ["NavigationViewBackButton", "TogglePaneButton"] {
                let target = part(&nav, button);
                let rect = bounds(&target);
                let hit = top_most_element_at(host.content_root(), center(rect));
                assert!(hit.is_some_and(|hit| descendants(&target).any(|e| e.ptr_eq(&hit))),
                    "{name} at {width}: {button} {rect:?} covered");
                assert!(left >= rect[2] || top >= rect[3], "{name} at {width}: title at {left} overlaps {button} {rect:?}");
            }
        }
    }
}

#[test]
fn lists_has_two_columns_from_900() {
    let (mut host, _) = show("Lists", 899.0);
    let columns = || {
        let column = |name| bounds(&VisualTreeHelper::get_parent(&named(name)).expect("column"));
        (column("SampleListBox"), column("SampleFlipView"))
    };
    let (first, second) = columns();
    assert!(first[0] == second[0] && second[1] >= first[3], "{first:?}, {second:?}");
    host.set_metrics(SizeF { width: 900.0, height: HEIGHT }, 1.0);
    host.run_until_idle().expect("widen");
    let (first, second) = columns();
    let origin = bounds(&shell::current_page().expect("page"))[0];
    assert_eq!((first[0] - origin, first[2] - origin), (24.0, 384.0));
    assert_eq!((second[0] - origin, second[2] - origin), (408.0, 828.0));
    assert_eq!(first[1], second[1]);
    host.set_metrics(SizeF { width: 899.0, height: HEIGHT }, 1.0);
    host.run_until_idle().expect("narrow");
    let (first, second) = columns();
    assert!(first[0] == second[0] && second[1] >= first[3], "{first:?}, {second:?}");
}

#[test]
fn every_page_fits_a_phone() {
    let mut failures = Vec::new();
    for width in WIDTHS {
        for name in pages::all_pages() {
            let (mut host, nav) = show(name, width);
            let page = shell::current_page().expect("page");
            let Value::Object(viewer) = UserControl::content(&page) else { panic!("page content") };
            assert_eq!(viewer.type_index().0, TYPE_SCROLLVIEWER);
            let end = ScrollViewer::scrollable_height(&viewer);
            if name == "Lists" {
                let flip = bounds(&named("SampleFlipView"));
                eprintln!("Lists at {width}: second column {flip:?}");
                assert!(flip[2] > flip[0] && flip[3] > flip[1]);
            }
            if name == "TabView" {
                let add = part(&named("SampleTabView"), "AddButton");
                let hit = top_most_element_at(host.content_root(), center(bounds(&add)));
                assert!(hit.is_some_and(|hit| descendants(&add).any(|e| e.ptr_eq(&hit))),
                    "TabView at {width}: cannot click Add at {:?}", bounds(&add));
            }
            let mut edge = 0.0_f64;
            for offset in [0.0, end] {
                ScrollViewer::change_view_with_animation(&viewer, None, Some(offset), None, true).expect("scroll");
                host.run_until_idle().expect("scrolled");
                assert_eq!(ScrollViewer::vertical_offset(&viewer), offset);
                let mut stack: Vec<_> = children(&viewer).collect();
                if let Value::Object(header) = uno_element::navigation::NavigationView::header(&nav) {
                    stack.push(header);
                }
                while let Some(element) = stack.pop() {
                    if !is_visible(&element) {
                        continue;
                    }
                    let ty = element.type_index();
                    // A horizontal viewport can show different children on the next swipe.
                    // Check the viewport itself, not its off-screen items.
                    if ty.0 != TYPE_SCROLLVIEWER || ScrollViewer::scrollable_width(&element) == 0.0 {
                        stack.extend(children(&element));
                    }
                    if !is_assignable_from(TypeIndex(TYPE_CONTROL), ty) && ty.0 != TYPE_TEXTBLOCK {
                        continue;
                    }
                    let [left, top, right, bottom] = bounds(&element);
                    if right <= left || bottom <= top {
                        continue;
                    }
                    edge = edge.max(right);
                    if left < 0.0 || right > f64::from(width) {
                        let id = element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME));
                        failures.push(format!("{name} at {width}: {:?} {id:?} {left}..{right}", type_info(ty).unwrap().name()));
                    }
                }
            }
            assert!(edge > 0.0);
            eprintln!("{name} at {width}: right edge {edge}");
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn click(host: &mut HeadlessHost, button: &Element) {
    let [left, top, right, bottom] = bounds(button);
    assert!(left >= 0.0 && right > left && right <= 360.0
        && top >= 0.0 && bottom > top && bottom <= f64::from(HEIGHT), "{:?}", bounds(button));
    let point = center(bounds(button));
    host.mouse().tap(host, point.x, point.y).expect("tap");
    host.pump_frames(60).expect("opening transition");
}

#[test]
fn the_dialog_opens_from_the_header_at_360() {
    use uno_element::dialogs::content_dialog::ContentDialog;

    let (mut host, nav) = show("FlyoutsDialogs", 360.0);
    let button = descendants(&part(&nav, "HeaderContent")).find(|e| {
        e.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) == Value::Str("ShowDialogButton".into())
    }).expect("dialog launcher");
    let label = descendants(&button).find(|e| {
        e.type_index().0 == TYPE_TEXTBLOCK && TextBlock::text(e) == Value::Str("Show dialog".into())
    }).expect("dialog label");
    assert!(!UIElement::needs_clip(&label) && !TextBlock::is_text_trimmed(&label));
    let dialog = named("SampleDialog");
    assert!(!ContentDialog::is_showing(&dialog));
    click(&mut host, &button);
    assert!(ContentDialog::is_showing(&dialog));
}

#[test]
fn the_more_button_of_the_command_bar_can_be_reached_at_360() {
    use uno_element::commands::CommandBar;

    let (mut host, _) = show("CommandsLayout", 360.0);
    let bar = named("SampleCommandBar");
    assert!(!CommandBar::is_open(&bar));
    click(&mut host, &part(&bar, "MoreButton"));
    assert!(CommandBar::is_open(&bar));
    let label = descendants(&part(&bar, "SecondaryItemsControl")).find(|e| {
        e.type_index().0 == TYPE_TEXTBLOCK && TextBlock::text(e) == Value::Str("Settings".into())
    }).expect("Settings in overflow");
    let [left, top, right, bottom] = bounds(&label);
    assert!(is_visible(&label) && are_all_ancestors_visible(&label)
        && left >= 0.0 && right > left && right <= 360.0
        && top >= 0.0 && bottom > top && bottom <= f64::from(HEIGHT), "{:?}", bounds(&label));
}

#[test]
fn the_menu_shows_all_pages_at_the_first_opening() {
    use uno_element::navigation::NavigationView;
    use uno_element::repeater::ItemsRepeater;
    use uno_element::ContentControl;

    for width in WIDTHS {
        let mut host = HeadlessHost::new(width, HEIGHT, 1.0).expect("host");
        let nav = shell::startup().expect("shell");
        host.set_content(nav.clone()).expect("content");
        host.run_until_idle().expect("closed");
        assert!(!NavigationView::is_pane_open(&nav));
        click(&mut host, &part(&nav, "TogglePaneButton"));
        host.run_until_idle().expect("pane opens");
        assert!(NavigationView::is_pane_open(&nav));
        let menu = part(&nav, "MenuItemsHost");
        let items: Vec<_> = (0..pages::FAMILIES.len() as i32)
            .filter_map(|i| ItemsRepeater::try_get_element(&menu, i)).collect();
        assert_eq!(items.len(), pages::FAMILIES.len(), "menu at {width}");
        for (item, &page) in items.iter().zip(pages::FAMILIES) {
            assert_eq!(ContentControl::content(item), Value::Str(page.into()));
        }
        let Value::Object(settings) = NavigationView::settings_item(&nav) else { panic!("Settings") };
        for item in items.iter().chain([&settings]) {
            let [left, top, right, bottom] = bounds(item);
            assert!(is_visible(item) && are_all_ancestors_visible(item)
                && left >= 0.0 && right > left && right <= f64::from(width)
                && top >= 0.0 && bottom > top && bottom <= f64::from(HEIGHT),
                "menu at {width}: {:?}", bounds(item));
        }
    }
}
