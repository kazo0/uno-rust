//! The catalog is started, hidden, resumed and ended ten times in one process (D-02, criterion 2),
//! on the headless host.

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
use uno_base::{Strong, live_objects};
use uno_element::host_driver::Next;
use uno_element::{FlyoutBase, FocusState, FrameworkElement, Storyboard, UIElement};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_BUTTON_FLYOUT;
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_xaml::XamlReader;

const SECOND: u64 = 1_000_000_000;
/// The time from one frame to the next. Long, because each one is slow in a debug build.
const FRAME: u64 = SECOND / 4;

fn now(host: &HeadlessHost) -> u64 {
    host.driver().queue().now_ns().expect("the time of the queue")
}

fn named(name: &str) -> Strong<DependencyObject> {
    let page = shell::current_page().expect("page");
    FrameworkElement::find_name(&page, name).unwrap_or_else(|| panic!("no {name}"))
}

/// Changes the opacity of `brush` for ever: nothing stops the animation before the app ends.
fn animate_for_ever(brush: &Strong<DependencyObject>) {
    let text = r#"<Storyboard xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation">
        <DoubleAnimation To="0" RepeatBehavior="Forever" EnableDependentAnimation="True" Storyboard.TargetProperty="Opacity" />
    </Storyboard>"#;
    let storyboard = XamlReader::load(text, None).expect("storyboard");
    Storyboard::set_target(&Storyboard::children(&storyboard)[0], brush).expect("target");
    Storyboard::begin(&storyboard).expect("begin");
}

/// Runs what is due, as a host does, for two seconds or until the page asks for nothing. Says
/// whether it came to rest.
fn run(host: &mut HeadlessHost) -> bool {
    let end = now(host) + 2 * SECOND;
    while now(host) < end {
        let next = host.driver().next(now(host));
        if next == Next::default() {
            assert_eq!(host.driver().next(now(host) + 3600 * SECOND), next, "nor in an hour");
            return true;
        }
        let at = if next.draw { now(host) + FRAME } else { next.wake_at_ns.expect("a time") };
        host.run_due(at).expect("frame");
    }
    false
}

#[test]
fn ten_starts_in_one_process() {
    assert_eq!(pages::FAMILIES.len(), 10);
    let mut first_picture = None;
    // It outlives its app, as a brush of the theme does.
    let brush = SolidColorBrush::from_string("#FF2E7D32").expect("brush");
    for (cycle, page) in pages::FAMILIES.iter().copied().enumerate() {
        let mut host = HeadlessHost::new(400.0, 300.0, 1.0).expect("host");
        let root = shell::startup().expect("shell");
        let mut watched = vec![("the shell", root.downgrade())];
        host.set_content(root).expect("content");

        // The page that the catalog opens on first in each cycle, then another one from the second on.
        shell::navigate(pages::FAMILIES[0]).expect("navigate");
        assert!(run(&mut host), "the first page of start {cycle} comes to rest");
        watched.push(("the first page", shell::current_page().expect("page").downgrade()));
        let picture = host.pixels();
        let first = first_picture.get_or_insert_with(|| picture.clone());
        assert!(picture == *first, "the first picture of start {cycle}");

        shell::navigate(page).expect("navigate");
        watched.push(("the page", shell::current_page().expect("page").downgrade()));
        run(&mut host);
        match page {
            "Buttons" => animate_for_ever(&brush),
            "Toggles" => settings::apply(&CatalogSettings::DEFAULT.with_theme("dark").expect("dark")),
            "TextInput" => assert!(UIElement::focus(&named("TextFilled"), FocusState::Programmatic)),
            "FlyoutsDialogs" => {
                let button = named("FlyoutButton");
                let Value::Object(flyout) = button.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) else { panic!("no flyout") };
                FlyoutBase::show_at(&flyout, &button).expect("ShowAt");
                watched.push(("the open flyout", flyout.downgrade()));
            }
            _ => {}
        }
        // The animation, the indeterminate ring and the caret of these go on.
        let goes_on = ["Buttons", "RangeProgress", "TextInput"].contains(&page);
        assert_eq!(run(&mut host), !goes_on, "{page} comes to rest");

        let shown = host.pixels();
        host.set_visible(false);
        assert!(!host.driver().next(now(&host) + SECOND).draw, "{page} is hidden");
        host.set_visible(true);
        let at = now(&host);
        assert!(host.driver().next(at).draw, "{page} is seen again");
        host.run_due(at).expect("frame");
        assert!(host.pixels() == shown, "{page} looks as before it was hidden");

        host.end();
        shell::shutdown();
        let alive: Vec<_> = watched.iter().filter(|(_, weak)| weak.upgrade().is_some()).map(|(name, _)| *name).collect();
        assert!(alive.is_empty(), "start {cycle}, {page}: still alive: {alive:?}");
        assert_eq!(host.driver().queue().next_wake(), None, "{page}: no work and no timer is left");
        assert_eq!(settings::current(), CatalogSettings::DEFAULT);
    }
}

/// What an app leaves behind does not add up: a second start ends with as many objects as the first.
/// These pages have the lists, the drop-downs and most of the templates.
#[test]
fn a_second_start_leaves_no_object_more() {
    for page in ["TextInput", "Lists", "Dropdowns"] {
        let left: [usize; 2] = std::array::from_fn(|_| {
            let mut host = HeadlessHost::new(400.0, 300.0, 1.0).expect("host");
            host.set_content(shell::startup().expect("shell")).expect("content");
            shell::navigate(page).expect("navigate");
            run(&mut host);
            host.end();
            shell::shutdown();
            live_objects()
        });
        assert_eq!(left[0], left[1], "{page}");
    }
}
