//! Open each catalog popup through the loader and the compiled by-use build and compare them.
//! A popup's contents are created by the framework, so no page names their types (CR-01).
//! The popups of FlyoutsDialogs are also reopened and recoloured (TREE-08, RES-05, A11Y-02).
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
    ContentControl, Control, FlyoutBase, FocusState, FrameworkElement, ItemCollection, ItemsControl, MenuFlyout,
    MenuFlyoutSubItem, Page, Popup, UIElement, VisualTreeHelper,
    commands::{AppBarButton, CommandBar},
    dialogs::content_dialog::ContentDialog,
    dropdowns::combo_box::ComboBox,
    navigation::{Frame, NavigationView},
    range::Slider,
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

/// One popup: its page, a label for failures, what to do before the closed frame, and how to
/// open it.
struct Case {
    page: &'static str,
    name: &'static str,
    prepare: Open,
    open: Open,
}

/// One frame and what its open popups are.
#[derive(Debug)]
struct Shot {
    pixels: Vec<u8>,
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

/// Enough for every opening transition. A page with a focused text box never goes idle,
/// because its caret timer keeps running.
const FRAMES: u32 = 60;

/// The catalog page `name` in a new host, built by the compiler or read by the loader.
fn load(name: &'static str, compiled: bool) -> (HeadlessHost, Element) {
    let mut host = HeadlessHost::new(shell::WINDOW.0, shell::WINDOW.1, 1.0).unwrap();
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
        let path = format!("{}/pages/{name}.xaml", env!("CARGO_MANIFEST_DIR"));
        let uri = format!("ms-appx:///catalog/pages/{name}.xaml");
        XamlReader::load_into_with_events(
            &std::fs::read_to_string(path).unwrap(),
            Some(&uri),
            &ParseOptions::untrusted(),
            &page,
            settings::connect_event,
        )
        .unwrap();
    }
    pages::load_into(&page, name).unwrap();
    host.set_content(frame).unwrap();
    host.run_until_idle().unwrap();
    (host, page)
}

/// The page of `case` before and after its popup opened.
fn shoot(case: &Case, compiled: bool) -> [Shot; 2] {
    let (mut host, page) = load(case.page, compiled);
    (case.prepare)(&mut host, &page);
    let closed = settle(&mut host);
    assert!(VisualTreeHelper::get_open_popups(host.content_root()).is_empty());
    (case.open)(&mut host, &page);
    [closed, settle(&mut host)]
}

/// Runs the transitions to their end and describes the last frame.
fn settle(host: &mut HeadlessHost) -> Shot {
    host.pump_frames(FRAMES).unwrap();
    let mut shot = Shot {
        pixels: host.pixels(),
        tree: Vec::new(),
        bounds: Vec::new(),
    };
    for popup in VisualTreeHelper::get_open_popups(host.content_root()) {
        let child = Popup::child(&popup).expect("an open popup has a child");
        // The input layer below a CommandBar overflow is a bare element that never draws.
        if child.type_index().0 == TYPE_UIELEMENT {
            continue;
        }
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

/// The two scalar limits of the frozen CPU policy, as in compiled_theme_flip.
fn policy() -> (u8, f64) {
    let limit = |key: &str| {
        include_str!("../../../image-diff-policy.toml")
            .lines()
            .filter_map(|line| line.split('#').next()?.split_once('='))
            .find(|(name, _)| name.trim() == key)
            .unwrap()
            .1
            .trim()
    };
    (
        limit("channel_threshold").parse().unwrap(),
        limit("max_diff_fraction").parse().unwrap(),
    )
}

/// Runs `shoot` for the loader and for the compiled build.
fn in_both_builds<const N: usize>(
    shoot: impl Fn(bool) -> [Shot; N] + Copy + Send + 'static,
) -> [[Shot; N]; 2] {
    // Application resources, theme caches and activation factories are thread-local.
    [false, true]
        .map(|compiled| std::thread::spawn(move || shoot(compiled)))
        .map(|build| build.join().unwrap())
}

fn check(case: &'static Case) {
    let [[closed, loader], [_, compiled]] = in_both_builds(move |compiled| shoot(case, compiled));
    let name = case.name;

    // Two blank images must not pass: the loader build drew something inside each popup.
    assert!(!loader.bounds.is_empty(), "{name}: no popup is open");
    for area in &loader.bounds {
        let (drawn, _) = differing(&loader.pixels, &closed.pixels, *area, policy().0);
        assert!(drawn > 0, "{name}: the loader drew nothing in {area:?}");
    }
    assert_same(name, &loader, &compiled);
}

fn assert_same(name: &str, loader: &Shot, compiled: &Shot) {
    let (threshold, fraction) = policy();
    let (count, total) = differing(
        &compiled.pixels,
        &loader.pixels,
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
        let (count, total) = differing(&compiled.pixels, &loader.pixels, *area, threshold);
        assert!(
            count as f64 / total as f64 <= fraction,
            "{name}: {count}/{total} pixels differ in {area:?}"
        );
    }
}

fn nothing(_: &mut HeadlessHost, _: &Element) {}

fn show_context_menu(page: &Element, name: &str) {
    let target = named(page, name);
    FlyoutBase::show_at(&object(&target, PROP_UIELEMENT_CONTEXTFLYOUT), &target).unwrap();
}

/// The centre of `element` in the window.
fn center(element: &Element) -> (f64, f64) {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    (
        matrix.offset_x + f64::from(size.width) / 2.0,
        matrix.offset_y + f64::from(size.height) / 2.0,
    )
}

fn hover(host: &mut HeadlessHost, element: &Element) {
    let (x, y) = center(element);
    host.mouse().move_to(host, x, y).unwrap();
}

static CASES: &[Case] = &[
    Case {
        page: "FlyoutsDialogs",
        name: "Flyout",
        prepare: nothing,
        open: |_, page| {
            let button = named(page, "FlyoutButton");
            FlyoutBase::show_at(&object(&button, PROP_BUTTON_FLYOUT), &button).unwrap();
        },
    },
    Case {
        page: "FlyoutsDialogs",
        name: "MenuFlyout and its sub-item",
        prepare: nothing,
        open: |host, page| {
            let button = named(page, "MenuButton");
            let menu = object(&button, PROP_BUTTON_FLYOUT);
            FlyoutBase::show_at(&menu, &button).unwrap();
            host.pump_frames(FRAMES).unwrap();
            let items = MenuFlyout::items(&menu);
            let last = ItemCollection::size(&items) - 1;
            let Ok(Value::Object(item)) = ItemCollection::get_at(&items, last) else {
                panic!("no sub-item")
            };
            assert!(MenuFlyoutSubItem::is_menu_flyout_sub_item(&item));
            MenuFlyoutSubItem::open(&item);
        },
    },
    Case {
        page: "FlyoutsDialogs",
        name: "ContentDialog",
        prepare: nothing,
        open: |_, page| {
            ContentDialog::show_async(&named(page, "SampleDialog")).unwrap();
        },
    },
    Case {
        page: "Dropdowns",
        name: "ComboBox",
        prepare: nothing,
        open: |_, page| {
            ComboBox::set_is_drop_down_open(&named(page, "ComboSelected"), true).unwrap()
        },
    },
    Case {
        page: "Dropdowns",
        name: "AutoSuggestBox",
        prepare: |_, page| {
            let list = named(page, "SuggestQuery");
            for text in ["Apple", "Apricot"] {
                ItemCollection::append(&ItemsControl::items(&list), Value::Str(text.into()));
            }
            assert!(UIElement::focus(&list, FocusState::Programmatic));
        },
        open: |host, _| {
            host.keyboard().type_text(host, "a").unwrap();
        },
    },
    Case {
        page: "RangeProgress",
        name: "Slider thumb tooltip",
        prepare: nothing,
        open: |host, page| {
            let thumb = Slider::thumb(&named(page, "SliderDefault")).expect("thumb");
            let (x, y) = center(&thumb);
            host.mouse().press(host, x, y).unwrap();
        },
    },
    Case {
        page: "TextInput",
        name: "TextBox context menu",
        prepare: nothing,
        open: |_, page| show_context_menu(page, "TextFilled"),
    },
    Case {
        page: "TextInput",
        name: "PasswordBox context menu",
        prepare: nothing,
        open: |_, page| show_context_menu(page, "PasswordFilled"),
    },
    Case {
        page: "CommandsLayout",
        name: "CommandBar overflow",
        prepare: nothing,
        open: |_, page| CommandBar::set_is_open(&named(page, "SampleCommandBar"), true).unwrap(),
    },
    Case {
        page: "CommandsLayout",
        name: "InfoBar close button tooltip",
        prepare: nothing,
        open: |host, page| {
            let button =
                Control::get_template_child(&named(page, "InfoInformational"), "CloseButton")
                    .expect("close button");
            hover(host, &button);
        },
    },
    Case {
        page: "CommandsLayout",
        name: "AppBarButton accelerator tooltip",
        // No button of the page has an accelerator text.
        prepare: |_, page| {
            AppBarButton::set_keyboard_accelerator_text_override(
                &named(page, "AddButton"),
                "Ctrl+N",
            )
            .unwrap();
        },
        open: |host, page| hover(host, &named(page, "AddButton")),
    },
    Case {
        page: "NavigationView",
        name: "NavigationView menu button tooltip",
        prepare: nothing,
        open: |host, page| {
            let nav = named(page, "NavLeftCompact");
            // The control finds and fills the empty ToolTips of the real template.
            for (part, text) in [
                ("NavigationViewBackButtonToolTip", "Back"),
                ("NavigationViewCloseButtonToolTip", "Close Navigation"),
            ] {
                let tool_tip = Control::get_template_child(&nav, part).expect(part);
                assert_eq!(ContentControl::content(&tool_tip), Value::Str(text.into()));
            }
            hover(
                host,
                &Control::get_template_child(&nav, "TogglePaneButton").expect("menu button"),
            );
        },
    },
    Case {
        page: "NavigationView",
        name: "NavigationView compact item tooltip",
        prepare: nothing,
        open: |host, page| {
            let items = NavigationView::menu_items(&named(page, "NavLeftCompact")).unwrap();
            let Ok(Value::Object(mail)) = ItemCollection::get_at(&items, 1) else {
                panic!("no second item")
            };
            hover(host, &mail);
        },
    },
    Case {
        page: "NavigationView",
        name: "NavigationView overflow menu",
        // The page is too wide for the top pane to overflow.
        prepare: |_, page| {
            named(page, "NavTop")
                .set_value(
                    PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH),
                    Value::F64(220.0),
                )
                .unwrap();
        },
        open: |_, page| {
            let button =
                Control::get_template_child(&named(page, "NavTop"), "TopNavOverflowButton")
                    .expect("overflow button");
            assert!(
                UIElement::render_size(&button).width > 0.0,
                "the overflow button is visible"
            );
            FlyoutBase::show_at(&object(&button, PROP_BUTTON_FLYOUT), &button).unwrap();
        },
    },
];

#[test]
fn tracer_flyout_matches_the_loader() {
    check(&CASES[0]);
}

#[test]
fn every_catalog_popup_matches_the_loader() {
    // Report all the failing popups, not only the first one.
    let failed: Vec<_> = CASES
        .iter()
        .filter(|case| std::panic::catch_unwind(|| check(case)).is_err())
        .map(|case| case.name)
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}

fn set_theme(theme: &str) {
    settings::apply(&CatalogSettings::DEFAULT.with_theme(theme).unwrap());
}

fn hide_flyout_of(page: &Element, button: &str) {
    FlyoutBase::hide(&object(&named(page, button), PROP_BUTTON_FLYOUT));
}

const STEPS: [&str; 7] = [
    "first open",
    "closed",
    "reopened",
    "dark while open",
    "closed in dark",
    "high contrast while closed",
    "reopened in high contrast",
];

/// The frame after each of `STEPS`, all in one host: a second open in the same session is what
/// comparing first opens left out.
fn reopen_and_recolour(case: &Case, close: Open, compiled: bool) -> [Shot; STEPS.len()] {
    let (mut host, page) = load(case.page, compiled);
    let host = &mut host;
    let mut step = |run: &dyn Fn(&mut HeadlessHost)| {
        run(host);
        settle(host)
    };
    [
        step(&|host| (case.open)(host, &page)),
        step(&|host| close(host, &page)),
        step(&|host| (case.open)(host, &page)),
        step(&|_| set_theme("dark")),
        step(&|host| close(host, &page)),
        step(&|_| set_theme("highcontrast")),
        step(&|host| (case.open)(host, &page)),
    ]
}

/// Both builds share the popup code, so they can agree on a wrong frame. The checks inside each
/// build see that; `popup_lifecycle.rs` compares the same steps with fresh hosts.
#[test]
fn popups_reopen_and_recolour_like_the_loader() {
    let cases: [(&'static Case, Open); 3] = [
        (&CASES[0], |_, page| hide_flyout_of(page, "FlyoutButton")),
        (&CASES[1], |_, page| hide_flyout_of(page, "MenuButton")),
        (&CASES[2], |_, page| {
            ContentDialog::hide(&named(page, "SampleDialog"))
        }),
    ];
    for (case, close) in cases {
        let [loader, compiled] =
            in_both_builds(move |compiled| reopen_and_recolour(case, close, compiled));
        for (build, shots) in [("loader", &loader), ("compiled", &compiled)] {
            let name = format!("{}, {build}", case.name);
            for (step, shot) in STEPS.iter().zip(shots) {
                let closed = step.contains("closed");
                assert_eq!(shot.bounds.is_empty(), closed, "{name}: {step}");
            }
            let [first, _, reopened, dark, _, _, contrast] = shots;
            assert_eq!(reopened.bounds, first.bounds, "{name}: first open and reopen");
            for (theme, shot) in [("dark", dark), ("high contrast", contrast)] {
                for area in &shot.bounds {
                    let (changed, total) =
                        differing(&shot.pixels, &reopened.pixels, *area, policy().0);
                    // The popups of a dialog cover the window, and its card is a tenth of that.
                    let part = if *area == [0, 0, WIDTH, HEIGHT] { 20 } else { 2 };
                    assert!(
                        changed * part > total,
                        "{name}: only {changed}/{total} pixels in {area:?} changed to {theme}"
                    );
                }
            }
        }
        for (step, (loader, compiled)) in STEPS.iter().zip(loader.iter().zip(&compiled)) {
            assert_same(&format!("{}, {step}", case.name), loader, compiled);
        }
    }
}

#[test]
fn picker_popups_need_rows_once_the_pickers_are_ported() {
    for ty in [TYPE_DATEPICKER, TYPE_TIMEPICKER, TYPE_CALENDARDATEPICKER] {
        assert!(
            uno_element::find_vtable(TypeIndex(ty)).is_none(),
            "{} is ported now: add it to the catalog and its popup to CASES",
            type_info(TypeIndex(ty)).unwrap().name()
        );
    }
}
