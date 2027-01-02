//! Every page of the catalog shows each change without continuous drawing (HOST-02, D-07). What was
//! drawn because the driver asked for it must equal a frame that is drawn anyway. Where the two
//! differ, something changed and did not ask for its frame: on Windows the page would look frozen.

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
use uno_element::host_driver::Next;
use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_MENU;
use uno_element::{access_key_manager, FocusManager, FocusState, FrameworkElement, UIElement, VisualTreeHelper};
use uno_host::input_event::{InputEvent, InputKind, UNO_INPUT_FLAG_KEY_MENU};
use uno_host_headless::HeadlessHost;
use uno_imaging::BitmapImage;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_IMAGE_SOURCE, PROP_UIELEMENT_OPACITY};
use uno_props::{DependencyObject, Value};
use uno_xaml::XamlReader;

const MS: u64 = 1_000_000;
const SECOND: u64 = 1_000 * MS;
/// From one frame to the next while the page is not at rest.
const FRAME: u64 = 16 * MS;
/// Small, because each frame is drawn on the processor.
const WINDOW: (f32, f32) = (400.0, 300.0);

/// The pages that draw for ever, with the reason. All others are at rest 10 s after the start.
const NEVER_AT_REST: [&str; 1] = [
    // A ProgressRing and a ProgressBar without an end.
    "RangeProgress",
];

fn now(host: &HeadlessHost) -> u64 {
    host.driver().queue().now_ns().expect("the time of the queue")
}

/// Does what a host does until `end`: it draws only when the driver says so, and sleeps until the next
/// wake.
fn run_to(host: &mut HeadlessHost, end: u64) {
    let mut at_once = 0;
    loop {
        let now = now(host);
        let next = host.run_due(now).expect("frame");
        if now >= end {
            return;
        }
        let at = if next.draw { now + FRAME } else { next.wake_at_ns.unwrap_or(end).max(now) };
        at_once = if at == now { at_once + 1 } else { 0 };
        assert!(at_once < 100, "work that posts itself");
        host.run_due(at.min(end)).expect("frame");
    }
}

/// Where two pictures differ: the number of pixels, and the corners.
fn difference(left: &[u8], right: &[u8]) -> String {
    let width = WINDOW.0 as usize;
    let differ = || {
        let pixels = left.as_chunks::<4>().0.iter().zip(right.as_chunks::<4>().0);
        pixels.enumerate().filter(|(_, (left, right))| left != right).map(|(index, _)| (index % width, index / width))
    };
    let (columns, rows) = (differ().map(|at| at.0), differ().map(|at| at.1));
    let edge = (columns.clone().min(), rows.clone().min(), columns.max(), rows.max());
    format!("{} pixels differ, from left, top to right, bottom: {edge:?}", differ().count())
}

/// The picture at the time of now, after the frames that were due, and after one that was not.
fn compare(host: &mut HeadlessHost, what: &str) -> Vec<u8> {
    let now = now(host);
    for _ in 0..8 {
        let next = host.run_due(now).expect("frame");
        if !next.draw && next.wake_at_ns.is_none_or(|wake| wake > now) {
            break;
        }
    }
    let (shown, frames) = (host.pixels(), host.driver().frames());
    host.driver().owe_frame();
    host.run_due(now).expect("frame");
    assert_eq!(host.driver().frames(), frames + 1, "{what}: one frame was drawn");
    let anyway = host.pixels();
    assert!(shown == anyway, "{what}: a change did not ask for its frame: {}", difference(&shown, &anyway));
    shown
}

fn centre(element: &Strong<DependencyObject>) -> (f64, f64) {
    let size = UIElement::render_size(element);
    let origin = UIElement::transform_to_visual(element, None);
    let (x, y) = (origin.offset_x + f64::from(size.width) / 2.0, origin.offset_y + f64::from(size.height) / 2.0);
    assert!(x < f64::from(WINDOW.0) && y < f64::from(WINDOW.1), "the control is in the window: {x}, {y}");
    (x, y)
}

fn move_over(host: &mut HeadlessHost, element: &Strong<DependencyObject>) {
    let (x, y) = centre(element);
    host.mouse().move_to(host, x, y).expect("move");
}

fn click(host: &mut HeadlessHost, element: &Strong<DependencyObject>) {
    let (x, y) = centre(element);
    host.mouse().tap(host, x, y).expect("click");
}

fn check_page(name: &str) {
    let mut host = HeadlessHost::new(WINDOW.0, WINDOW.1, 1.0).expect("host");
    host.set_content(shell::startup().expect("shell")).expect("content");
    shell::navigate(name).expect("navigate");
    let start = now(&host);
    for seconds in [1, 3, 10] {
        run_to(&mut host, start + seconds * SECOND);
        compare(&mut host, &format!("{name}, {seconds} s after the start"));
    }
    let at_rest = host.driver().next(now(&host)) == Next::default();
    assert_eq!(at_rest, !NEVER_AT_REST.contains(&name), "{name} is at rest after 10 s: {at_rest}");
    let before = host.pixels();

    let page = shell::current_page().expect("page");
    let control = FocusManager::find_first_focusable_element(&page).expect("a control that takes the focus");
    click(&mut host, &control);
    compare(&mut host, &format!("{name}, after a click"));
    // The caret of a text field is off then, for the first time.
    let caret_off = now(&host) + 750 * MS;
    run_to(&mut host, caret_off);
    let clicked = compare(&mut host, &format!("{name}, 750 ms after a click"));

    settings::apply(&CatalogSettings::DEFAULT.with_theme("dark").expect("dark"));
    let dark = compare(&mut host, &format!("{name}, after the change to the dark theme"));
    // As posted work or a timer of the app does it: no input and no new layout asks for this frame.
    page.set_value(PropertyIndex(PROP_UIELEMENT_OPACITY), Value::F64(0.5)).expect("Opacity");
    let faded = compare(&mut host, &format!("{name}, after a change of its opacity"));
    if name == "Toggles" {
        assert!(before != clicked, "the click changed the page");
    }
    assert!(clicked != dark, "{name}: the theme changed the page");
    assert!(dark != faded, "{name}: the opacity changed the page");
    host.end();
    shell::shutdown();
}

const CHANGES: &str = r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Padding="20" Spacing="8">
    <Button x:Name="Button" Content="Button" AccessKey="B" ToolTipService.ToolTip="Help" />
    <TextBox />
    <ScrollViewer x:Name="Scroller" Height="60"><TextBlock Text="A&#10;B&#10;C&#10;D&#10;E&#10;F&#10;G&#10;H" /></ScrollViewer>
    <Image x:Name="Picture" Width="40" Height="40" />
</StackPanel>"#;

/// Each way in which a page can change, one after the other: what was drawn because it was due shows
/// the change. Posted work, a timer of the app and an animation are in
/// `crates/uno-host-headless/tests/idle.rs` and `crates/uno-element/tests/host_driver.rs`, a change of
/// the theme is above.
#[test]
fn each_kind_of_change_is_drawn() {
    const TAB: u32 = 9;
    const MENU: u32 = 18;
    shell::install_fluent().expect("theme");
    let mut host = HeadlessHost::new(WINDOW.0, WINDOW.1, 1.0).expect("host");
    let page = XamlReader::load(CHANGES, None).expect("page");
    let named = |name: &str| FrameworkElement::find_name(&page, name).expect("element");
    host.set_content(page.clone()).expect("content");
    run_to(&mut host, SECOND);
    let root = host.driver().content_root().clone();
    let popups = || VisualTreeHelper::get_open_popups(&root).len();
    let mut after = |change: &str, ms: u64, step: &dyn Fn(&mut HeadlessHost)| {
        let before = host.pixels();
        step(&mut host);
        let end = now(&host) + ms * MS;
        run_to(&mut host, end);
        assert!(compare(&mut host, change) != before, "{change}: nothing to see");
    };
    let (button, scroller, picture) = (named("Button"), named("Scroller"), named("Picture"));
    after("the pointer comes", 0, &|host| move_over(host, &button));
    assert_eq!(popups(), 0);
    after("a tooltip after its delay", 2_000, &|_| ());
    assert_eq!(popups(), 1);
    after("a press closes the tooltip", 500, &|host| click(host, &button));
    assert_eq!(popups(), 0);
    after("the wheel", 1_000, &|host| {
        let mut mouse = host.mouse();
        let (x, y) = centre(&scroller);
        mouse.move_to(host, x, y).expect("move");
        mouse.wheel(host, -120).expect("wheel");
    });
    after("a key moves the focus", 0, &|host| _ = host.keyboard().press_key(host, TAB).expect("key"));
    after("the caret is off", 750, &|_| ());
    after("a text", 0, &|host| _ = host.keyboard().type_text(host, "x").expect("text"));
    after("the focus changes", 500, &|_| assert!(UIElement::focus(&button, FocusState::Keyboard)));
    after("an image that has loaded", 500, &|_| {
        let source = BitmapImage::create();
        BitmapImage::set_uri_source_from_string(&source, Some("ms-appx:///Assets/square100.png"));
        picture.set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(source)).expect("Source");
    });
    after("key tips", 0, &|host| {
        let down = InputEvent::new(InputKind::KeyDown, 0).with_key(MENU, 0, 1);
        let down = down.with_modifiers(VIRTUAL_KEY_MODIFIER_MENU).with_flags(UNO_INPUT_FLAG_KEY_MENU);
        host.input(&down).expect("down");
        host.input(&InputEvent::new(InputKind::KeyUp, 0).with_key(MENU, 0, 1)).expect("up");
        assert!(access_key_manager::is_display_mode_enabled());
    });
    after("an access key", 500, &|host| {
        _ = host.keyboard().type_text(host, "b").expect("key");
        assert!(!access_key_manager::is_display_mode_enabled());
    });
    host.end();
}

/// Every fourth page, from `first` on.
fn check_pages(first: usize) {
    let start = std::time::Instant::now();
    for name in pages::all_pages().skip(first).step_by(4) {
        check_page(name);
    }
    println!("{:.1} s", start.elapsed().as_secs_f32());
}

#[test]
fn pages_from_the_first_on() {
    check_pages(0);
}

#[test]
fn pages_from_the_second_on() {
    check_pages(1);
}

#[test]
fn pages_from_the_third_on() {
    check_pages(2);
}

#[test]
fn pages_from_the_fourth_on() {
    check_pages(3);
}
