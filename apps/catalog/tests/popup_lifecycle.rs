//! The catalog's own popups over more than one open: the first open must be placed like every
//! later one. Comparing the compiled build with the loader (`compiled_popups.rs`) cannot see a
//! wrong place, because both builds share the core that computes it (11-CONTEXT D-04).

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
use uno_element::activation::activate_type;
use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT;
use uno_element::{
    FlyoutBase, FocusState, FrameworkElement, ItemCollection, MenuFlyout, MenuFlyoutItem,
    MenuFlyoutSubItem, Popup, ToolTip, UIElement, VisualTreeHelper,
    dialogs::content_dialog::ContentDialog, dropdowns::combo_box::ComboBox, get_actual_tool_tip,
    set_tool_tip,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BUTTON_FLYOUT, PROP_MENUFLYOUTITEM_TEXT, PROP_MENUFLYOUTSUBITEM_TEXT,
    PROP_TOOLTIPSERVICE_TOOLTIP, PROP_UIELEMENT_CONTEXTFLYOUT, PROP_UIELEMENT_ISTABSTOP,
};
use uno_props::{DependencyObject, Value};
use uno_types::{PointF, RectF};

type Element = Strong<DependencyObject>;

/// Enough frames for every opening transition, as in `compiled_popups.rs`.
const FRAMES: u32 = 60;

fn flyouts_dialogs() -> (HeadlessHost, Element) {
    let mut host = HeadlessHost::new(shell::WINDOW.0, shell::WINDOW.1, 1.0).expect("host");
    shell::install_fluent().expect("Fluent theme");
    pages::install().expect("page registry");
    settings::apply(&CatalogSettings::DEFAULT);
    let page = activate_type(pages::page_type("FlyoutsDialogs").expect("page")).expect("activate");
    pages::load_into(&page, "FlyoutsDialogs").expect("load");
    host.set_content(page.clone()).expect("content");
    host.run_until_idle().expect("the page settles");
    (host, page)
}

fn named(page: &Element, name: &str) -> Element {
    FrameworkElement::find_name(page, name).unwrap_or_else(|| panic!("no {name}"))
}

fn flyout_of(button: &Element) -> Element {
    match button.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)) {
        Value::Object(flyout) => flyout,
        other => panic!("no flyout: {other:?}"),
    }
}

/// The element's rectangle in the window.
fn bounds(element: &Element) -> RectF {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    RectF {
        x: matrix.offset_x as f32,
        y: matrix.offset_y as f32,
        width: size.width,
        height: size.height,
    }
}

fn intersects(a: RectF, b: RectF) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

fn inside_window(rect: RectF) -> bool {
    rect.x >= 0.0
        && rect.y >= 0.0
        && rect.x + rect.width <= shell::WINDOW.0
        && rect.y + rect.height <= shell::WINDOW.1
}

/// The bounds of the topmost popup's child: in the first frame drawn, then settled.
fn topmost_bounds(host: &mut HeadlessHost) -> (RectF, RectF) {
    let read = |host: &HeadlessHost| {
        let popups = VisualTreeHelper::get_open_popups(host.content_root());
        bounds(&Popup::child(popups.first().expect("an open popup")).expect("a child"))
    };
    host.pump_frames(1).expect("first frame");
    let first = read(host);
    host.pump_frames(FRAMES).expect("settle");
    (first, read(host))
}

fn assert_open_popups(host: &HeadlessHost, expected: usize) {
    assert_eq!(
        VisualTreeHelper::get_open_popups(host.content_root()).len(),
        expected,
        "open popups"
    );
}

/// Opens the button's flyout, reads its bounds, and closes it.
fn open_once(host: &mut HeadlessHost, button: &Element) -> (RectF, RectF) {
    let flyout = flyout_of(button);
    FlyoutBase::show_at(&flyout, button).expect("ShowAt");
    assert_open_popups(host, 1);
    let result = topmost_bounds(host);
    FlyoutBase::hide(&flyout);
    host.pump_frames(FRAMES).expect("close");
    assert_open_popups(host, 0);
    result
}

#[test]
fn first_open_matches_the_second() {
    let (mut host, page) = flyouts_dialogs();
    for name in ["FlyoutButton", "MenuButton"] {
        let button = named(&page, name);
        let (first_frame, first) = open_once(&mut host, &button);
        let (_, second) = open_once(&mut host, &button);
        assert_eq!(first, second, "{name}: first and second open");
        assert_eq!(first_frame, first, "{name}: the first drawn frame has the final place");
    }
}

#[test]
fn an_open_flyout_does_not_cover_its_button() {
    let (mut host, page) = flyouts_dialogs();
    for name in ["FlyoutButton", "MenuButton"] {
        let button = named(&page, name);
        let target = bounds(&button);
        let (_, first) = open_once(&mut host, &button);
        assert!(first.width > 0.0 && first.height > 0.0, "{name}: {first:?}");
        assert!(
            !intersects(first, target),
            "{name}: the flyout {first:?} covers its button {target:?}"
        );
        assert!(inside_window(first), "{name}: {first:?} is outside the window");
    }
}

/// The "More" sub-menu, with the menu beside its button and in the window's bottom right corner,
/// where the sub-menu has room only on the left.
#[test]
fn first_sub_menu_open_matches_the_second() {
    for corner in [false, true] {
        let (mut host, page) = flyouts_dialogs();
        let button = named(&page, "MenuButton");
        let menu = flyout_of(&button);
        if corner {
            let point = PointF { x: shell::WINDOW.0, y: shell::WINDOW.1 };
            MenuFlyout::show_at_point(&menu, &button, point).expect("ShowAt");
        } else {
            FlyoutBase::show_at(&menu, &button).expect("ShowAt");
        }
        host.pump_frames(FRAMES).expect("the menu settles");
        let items = MenuFlyout::items(&menu);
        let Ok(Value::Object(more)) = ItemCollection::get_at(&items, ItemCollection::size(&items) - 1)
        else {
            panic!("no sub-item")
        };
        let item = bounds(&more);
        let mut opens = Vec::new();
        for _ in 0..2 {
            MenuFlyoutSubItem::open(&more);
            assert_open_popups(&host, 2);
            opens.push(topmost_bounds(&mut host));
            MenuFlyoutSubItem::close(&more);
            host.pump_frames(FRAMES).expect("close");
            assert_open_popups(&host, 1);
        }
        let ((first_frame, first), (_, second)) = (opens[0], opens[1]);
        assert_eq!(first, second, "corner {corner}: first and second open");
        assert_eq!(first_frame, first, "corner {corner}: the first drawn frame");
        assert!(inside_window(first), "corner {corner}: {first:?} is outside the window");
        assert!(!intersects(first, item), "corner {corner}: {first:?} covers {item:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// Context menus and tooltips (11-14). The page has neither, so each test sets its own.
// ---------------------------------------------------------------------------------------------

fn right_click(host: &mut HeadlessHost, x: f64, y: f64) {
    let hover = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    let pressed = hover | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON;
    for (kind, flags) in [(InputKind::PointerDown, pressed), (InputKind::PointerUp, hover)] {
        let event = InputEvent::new(kind, 0)
            .with_pointer(1, PointerDeviceKind::Mouse, x, y)
            .with_flags(flags);
        host.input(&event).expect("input");
    }
}

fn shift_f10(host: &mut HeadlessHost) {
    const VK_F10: u32 = 0x79;
    let event = InputEvent::new(InputKind::KeyDown, 0)
        .with_key(VK_F10, 0, 0)
        .with_modifiers(VIRTUAL_KEY_MODIFIER_SHIFT);
    host.input(&event).expect("input");
}

/// The panel's menu opens for a label in it, at the pointer or, from the keyboard, at the panel.
#[test]
fn a_context_flyout_on_the_page_opens_from_a_label_in_it() {
    let (mut host, page) = flyouts_dialogs();
    let panel = named(&page, "FlyoutButton").parent().expect("the StackPanel");
    let label = VisualTreeHelper::get_child(&panel, 0).expect("the first TextBlock");
    let menu = MenuFlyout::create();
    let item = MenuFlyoutItem::create();
    MenuFlyoutItem::set_text(&item, "From the page").expect("Text");
    ItemCollection::append(&MenuFlyout::items(&menu), Value::Object(item));
    panel
        .set_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT), Value::Object(menu.clone()))
        .expect("ContextFlyout");
    // A label takes the focus only when the app asks for it.
    label.set_value(PropertyIndex(PROP_UIELEMENT_ISTABSTOP), Value::Bool(true)).expect("IsTabStop");
    host.run_until_idle().expect("the page settles");

    let area = bounds(&label);
    let (x, y) = (area.x + 10.0, area.y + area.height / 2.0);
    let mut opens = Vec::new();
    for from_keyboard in [false, true] {
        if from_keyboard {
            assert!(UIElement::focus(&label, FocusState::Keyboard), "the label has the focus");
            shift_f10(&mut host);
        } else {
            right_click(&mut host, x.into(), y.into());
        }
        assert_open_popups(&host, 1);
        let target = FlyoutBase::target(&menu).expect("a target");
        assert!(target.ptr_eq(&panel), "keyboard {from_keyboard}: the panel has the flyout");
        let (first_frame, settled) = topmost_bounds(&mut host);
        assert_eq!(first_frame, settled, "keyboard {from_keyboard}: the first drawn frame");
        assert!(settled.width > 0.0 && inside_window(settled), "{from_keyboard}: {settled:?}");
        opens.push(settled);
        FlyoutBase::hide(&menu);
        host.pump_frames(FRAMES).expect("close");
        assert_open_popups(&host, 0);
    }
    assert_eq!((opens[0].x, opens[0].y), (x, y), "the menu starts at the pointer");
    // The panel is almost as tall as the window, so the menu lies over its top edge.
    let centre = |rect: RectF| rect.x + rect.width / 2.0;
    let distance = (centre(opens[1]) - centre(bounds(&panel))).abs();
    assert!(distance <= 1.0, "the menu {:?} is centred on the panel", opens[1]);
}

/// Hovering shows the tooltip that the property holds, and the click still opens the flyout.
#[test]
fn a_tool_tip_set_as_a_property_does_not_stop_the_click() {
    let (mut host, page) = flyouts_dialogs();
    let button = named(&page, "FlyoutButton");
    button
        .set_value(PropertyIndex(PROP_TOOLTIPSERVICE_TOOLTIP), Value::Str("Opens a flyout".into()))
        .expect("ToolTip");
    let tooltip = get_actual_tool_tip(&button).expect("the property registers the button");
    let area = bounds(&button);
    let (x, y) = (area.x + area.width / 2.0, area.y + area.height / 2.0);
    let mut mouse = host.mouse();
    mouse.move_to(&mut host, x.into(), y.into()).expect("hover");
    host.pump_frames(FRAMES).expect("the hover time passes");
    assert!(ToolTip::is_open(&tooltip), "hovering opens the tooltip");
    assert_open_popups(&host, 1);

    mouse.press(&mut host, x.into(), y.into()).expect("press");
    mouse.release(&mut host).expect("release");
    host.pump_frames(FRAMES).expect("the flyout settles");
    assert!(FlyoutBase::is_open(&flyout_of(&button)), "the click opens the flyout");
    assert!(!ToolTip::is_open(&tooltip), "the press closes the tooltip");
    assert_open_popups(&host, 1);
}

// ---------------------------------------------------------------------------------------------
// The menu with the mouse alone (11-15).
// ---------------------------------------------------------------------------------------------

/// Moves the mouse to the element's centre, clicks there if `click`, and lets the popups settle.
fn point_at(host: &mut HeadlessHost, element: &Element, click: bool) {
    let area = bounds(element);
    assert!(area.width > 0.0 && area.height > 0.0, "{area:?}");
    let (x, y) = (area.x + area.width / 2.0, area.y + area.height / 2.0);
    let mut mouse = host.mouse();
    mouse.move_to(host, x.into(), y.into()).expect("move");
    if click {
        mouse.tap(host, x.into(), y.into()).expect("click");
    }
    host.pump_frames(FRAMES).expect("settle");
}

/// The item of `items` with this text.
fn item_with_text(items: &Element, text: &str) -> Element {
    (0..ItemCollection::size(items))
        .find_map(|index| match ItemCollection::get_at(items, index) {
            Ok(Value::Object(item)) if menu_text(&item) == text => Some(item),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no item {text}"))
}

fn menu_text(item: &Element) -> String {
    let property = if MenuFlyoutSubItem::is_menu_flyout_sub_item(item) {
        PROP_MENUFLYOUTSUBITEM_TEXT
    } else {
        PROP_MENUFLYOUTITEM_TEXT
    };
    match item.get_value(PropertyIndex(property)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    }
}

#[test]
fn a_click_on_a_menu_item_closes_the_menu() {
    let (mut host, page) = flyouts_dialogs();
    let button = named(&page, "MenuButton");
    point_at(&mut host, &button, true);
    assert_open_popups(&host, 1);
    let open = item_with_text(&MenuFlyout::items(&flyout_of(&button)), "Open");
    point_at(&mut host, &open, true);
    assert_open_popups(&host, 0);
    assert!(!FlyoutBase::is_open(&flyout_of(&button)));
}

#[test]
fn an_item_of_the_sub_menu_can_be_chosen_with_the_mouse() {
    let (mut host, page) = flyouts_dialogs();
    let button = named(&page, "MenuButton");
    point_at(&mut host, &button, true);
    let more = item_with_text(&MenuFlyout::items(&flyout_of(&button)), "More");
    point_at(&mut host, &more, false);
    assert!(MenuFlyoutSubItem::is_open(&more), "resting on the item opens the sub-menu");
    assert_open_popups(&host, 2);
    let settings = item_with_text(&MenuFlyoutSubItem::items(&more), "Settings");
    point_at(&mut host, &settings, true);
    assert_open_popups(&host, 0);
}

// ---------------------------------------------------------------------------------------------
// Theme changes (11-04): a popup shows the current theme, open or reopened. Every frame is
// compared byte for byte with that of a fresh host that started under the theme.
// ---------------------------------------------------------------------------------------------

const THEMES: [&str; 3] = ["light", "dark", "highcontrast"];

/// The popups of the catalog. `ComboBox` is the control group: its popup has a parent.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Flyout,
    Menu,
    ToolTip,
    Dialog,
    /// A dialog made in code: it and its popups have no parent.
    CodeDialog,
    ComboBox,
}

thread_local! {
    static CODE_DIALOG: std::cell::OnceCell<Element> = const { std::cell::OnceCell::new() };
}

fn code_dialog() -> Element {
    CODE_DIALOG.with(|slot| {
        let create = || {
            let dialog = ContentDialog::create();
            ContentDialog::set_title(&dialog, Value::Str("Made in code".into())).expect("Title");
            ContentDialog::set_close_button_text(&dialog, "Close").expect("CloseButtonText");
            dialog
        };
        slot.get_or_init(create).clone()
    })
}

fn apply_theme(theme: &str) {
    settings::apply(&CatalogSettings::DEFAULT.with_theme(theme).expect("theme"));
}

impl Kind {
    fn page(self) -> &'static str {
        if matches!(self, Kind::ComboBox) { "Dropdowns" } else { "FlyoutsDialogs" }
    }

    /// The page of the popup in a new host that starts under `theme`.
    fn host(self, theme: &str) -> (HeadlessHost, Element) {
        let mut host = HeadlessHost::new(shell::WINDOW.0, shell::WINDOW.1, 1.0).expect("host");
        shell::install_fluent().expect("Fluent theme");
        pages::install().expect("page registry");
        apply_theme(theme);
        let page = activate_type(pages::page_type(self.page()).expect("page")).expect("activate");
        pages::load_into(&page, self.page()).expect("load");
        host.set_content(page.clone()).expect("content");
        if matches!(self, Kind::ToolTip) {
            // The page has no tooltip of its own.
            let text = Value::Str("A tooltip's text".into());
            set_tool_tip(&named(&page, "MenuButton"), text).expect("SetToolTip");
        }
        host.run_until_idle().expect("the page settles");
        (host, page)
    }

    fn open(self, host: &mut HeadlessHost, page: &Element) {
        match self {
            Kind::Flyout => {
                let button = named(page, "FlyoutButton");
                FlyoutBase::show_at(&flyout_of(&button), &button).expect("ShowAt");
            }
            Kind::Menu => {
                let button = named(page, "MenuButton");
                let menu = flyout_of(&button);
                FlyoutBase::show_at(&menu, &button).expect("ShowAt");
                host.pump_frames(FRAMES).expect("the menu settles");
                let items = MenuFlyout::items(&menu);
                let Ok(Value::Object(more)) =
                    ItemCollection::get_at(&items, ItemCollection::size(&items) - 1)
                else {
                    panic!("no sub-item")
                };
                MenuFlyoutSubItem::open(&more);
            }
            Kind::ToolTip => {
                let tooltip = get_actual_tool_tip(&named(page, "MenuButton")).expect("a tooltip");
                ToolTip::set_is_open(&tooltip, true).expect("IsOpen");
            }
            Kind::Dialog => {
                ContentDialog::show_async(&named(page, "SampleDialog")).expect("ShowAsync");
            }
            Kind::CodeDialog => {
                ContentDialog::show_async(&code_dialog()).expect("ShowAsync");
            }
            Kind::ComboBox => {
                ComboBox::set_is_drop_down_open(&named(page, "ComboSelected"), true).expect("open");
            }
        }
        host.pump_frames(FRAMES).expect("the popup settles");
        assert!(
            !VisualTreeHelper::get_open_popups(host.content_root()).is_empty(),
            "{self:?} is open"
        );
    }

    fn close(self, host: &mut HeadlessHost, page: &Element) {
        match self {
            Kind::Flyout => FlyoutBase::hide(&flyout_of(&named(page, "FlyoutButton"))),
            Kind::Menu => FlyoutBase::hide(&flyout_of(&named(page, "MenuButton"))),
            Kind::ToolTip => {
                let tooltip = get_actual_tool_tip(&named(page, "MenuButton")).expect("a tooltip");
                ToolTip::set_is_open(&tooltip, false).expect("IsOpen");
            }
            Kind::Dialog => ContentDialog::hide(&named(page, "SampleDialog")),
            Kind::CodeDialog => ContentDialog::hide(&code_dialog()),
            Kind::ComboBox => {
                ComboBox::set_is_drop_down_open(&named(page, "ComboSelected"), false).expect("close");
            }
        }
        host.pump_frames(FRAMES).expect("the popup closes");
        assert_open_popups(host, 0);
    }
}

/// Resources, theme caches and activation factories are thread-local, so each host has a thread.
fn on_thread<R: Send + 'static>(run: impl FnOnce() -> R + Send + 'static) -> R {
    std::thread::spawn(run).join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// The page with the popup open for the first time, in a host that started under `theme`.
fn fresh(kind: Kind, theme: &'static str) -> Vec<u8> {
    on_thread(move || {
        let (mut host, page) = kind.host(theme);
        kind.open(&mut host, &page);
        host.pixels()
    })
}

fn assert_same_frame(actual: &[u8], expected: &[u8], label: &str) {
    let differing = actual
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.as_chunks::<4>().0)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(actual.len(), expected.len(), "{label}: frame size");
    assert_eq!(differing, 0, "{label}: pixels that differ from a fresh host");
}

/// Without a popup the pages follow the theme exactly, so whole frames can be compared below.
#[test]
fn a_page_without_a_popup_follows_the_theme() {
    for kind in [Kind::Flyout, Kind::ComboBox] {
        let expected = THEMES.map(|theme| on_thread(move || kind.host(theme).0.pixels()));
        for first in THEMES {
            // From each theme to each other one: the first change of a host is a case of its own.
            for (to, second) in THEMES.into_iter().enumerate().filter(|(_, name)| *name != first) {
                let frame = on_thread(move || {
                    let (mut host, _page) = kind.host(first);
                    apply_theme(second);
                    host.pump_frames(FRAMES).expect("settle");
                    host.pixels()
                });
                assert_same_frame(&frame, &expected[to], &format!("{} {first} to {second}", kind.page()));
            }
        }
    }
}

fn open_popup_follows_the_theme(kind: Kind) {
    let expected = THEMES.map(|theme| (theme, fresh(kind, theme)));
    let live = on_thread(move || {
        let (mut host, page) = kind.host("light");
        kind.open(&mut host, &page);
        ["dark", "highcontrast", "light"].map(|theme| {
            apply_theme(theme);
            host.pump_frames(FRAMES).expect("settle");
            (theme, host.pixels())
        })
    });
    for (theme, frame) in live {
        let (_, expected) = expected.iter().find(|(name, _)| *name == theme).expect("theme");
        assert_same_frame(&frame, expected, &format!("{kind:?} open, now {theme}"));
    }
}

fn reopened_popup_matches_a_fresh_one(kind: Kind) {
    let expected = THEMES.map(|theme| fresh(kind, theme));
    for (from, first) in THEMES.into_iter().enumerate() {
        for (to, second) in THEMES.into_iter().enumerate() {
            if from == to {
                continue;
            }
            let frame = on_thread(move || {
                let (mut host, page) = kind.host(first);
                kind.open(&mut host, &page);
                kind.close(&mut host, &page);
                apply_theme(second);
                host.pump_frames(FRAMES).expect("settle");
                kind.open(&mut host, &page);
                host.pixels()
            });
            assert_same_frame(&frame, &expected[to], &format!("{kind:?} {first} to {second}"));
        }
    }
}

#[test]
fn an_open_popup_follows_the_theme() {
    for kind in [Kind::Flyout, Kind::Menu, Kind::ToolTip, Kind::CodeDialog] {
        open_popup_follows_the_theme(kind);
    }
}

#[test]
fn an_open_popup_with_a_parent_follows_the_theme() {
    for kind in [Kind::Dialog, Kind::ComboBox] {
        open_popup_follows_the_theme(kind);
    }
}

#[test]
fn a_reopened_popup_matches_a_fresh_one() {
    for kind in [Kind::Flyout, Kind::Menu, Kind::ToolTip, Kind::CodeDialog] {
        reopened_popup_matches_a_fresh_one(kind);
    }
}

#[test]
fn a_reopened_popup_with_a_parent_matches_a_fresh_one() {
    for kind in [Kind::Dialog, Kind::ComboBox] {
        reopened_popup_matches_a_fresh_one(kind);
    }
}
