//! Keyboard focus across the catalog shell's Frame navigation (SC2, A11Y-02, gap G6).
//!
//! The shell navigates every page through a `Frame` (shell.rs). WinUI/Uno leave focus outside
//! the frame alone when it navigates, and move focus held inside the outgoing page to the next
//! focus stop outside it (Uno `Frame.MoveFocusFromCurrentContent`, ported in frame.rs; the
//! `Given_FocusManager.When_Page_Navigates_*` rows in uno-element's frame_navigation tests). So
//! keyboard focus is never lost to null by a shell navigation, and Tab from where it lands
//! reaches the new page. Only keyboard input is sent, and every walk is bounded (T-08-26).
//!
//! G7: Shift+Tab into the shell menu lands on the selected item (NavigationView
//! `OnRepeaterGettingFocus`).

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

use settings::CatalogSettings;
use uno_base::Strong;
use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT;
use uno_element::navigation::NavigationView;
use uno_element::{FocusManager, VisualTreeHelper};
use uno_host::input_event::{InputEvent, InputKind};
use uno_host_headless::HeadlessHost;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_FRAMEWORKELEMENT_TAG;
use uno_props::{DependencyObject, Value};

const VK_TAB: u32 = 9;
const VK_ENTER: u32 = 13;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;
const VK_DOWN: u32 = 40;

/// Frames rendered after each key (0.2 s on the fake clock), past every Fluent state transition.
const KEY_FRAMES: u32 = 12;

/// Upper bound on Tab presses per walk (T-08-26): several full cycles of the shell and a page.
const MAX_TAB_STOPS: usize = 60;

thread_local! {
    static TIMESTAMP: Cell<u64> = const { Cell::new(1_000_000) };
}

/// A headless host showing the catalog shell on page `name`, run until idle.
fn show(name: &str) -> HeadlessHost {
    settings::apply(&CatalogSettings::DEFAULT);
    let (width, height) = shell::WINDOW;
    let mut host = HeadlessHost::new(width, height, 1.0).expect("host");
    host.set_content(shell::startup().expect("shell")).expect("content");
    shell::navigate(name).unwrap_or_else(|e| panic!("navigate to {name}: {e}"));
    host.run_until_idle().unwrap_or_else(|e| panic!("{name} settles: {e}"));
    host
}

/// One key down + up, then fixed frames (a focused text box's caret timer never idles).
fn key(host: &mut HeadlessHost, key: u32) {
    key_with(host, key, 0);
}

/// `key` with modifier bits held (Shift+Tab).
fn key_with(host: &mut HeadlessHost, key: u32, modifiers: u32) {
    for kind in [InputKind::KeyDown, InputKind::KeyUp] {
        let timestamp = TIMESTAMP.with(|t| {
            t.set(t.get() + 16_000_000);
            t.get()
        });
        let event = InputEvent::new(kind, timestamp).with_key(key, 0, 1).with_modifiers(modifiers);
        host.input(&event).expect("key input");
    }
    host.pump_frames(KEY_FRAMES).expect("frames after a key");
}

fn focused(host: &HeadlessHost) -> Option<Strong<DependencyObject>> {
    FocusManager::get_focused_element(&host.content_root().xaml_root())
}

/// Whether `element` is `ancestor` or inside it in the visual tree.
fn is_within(element: &Strong<DependencyObject>, ancestor: &DependencyObject) -> bool {
    let mut current = Some(element.clone());
    while let Some(node) = current {
        if std::ptr::eq(&*node, ancestor) {
            return true;
        }
        current = VisualTreeHelper::get_parent(&node);
    }
    false
}

/// The shell item (or its part) `element` belongs to: the nearest ancestor-or-self `Tag`.
fn shell_tag(element: &Strong<DependencyObject>) -> Option<String> {
    let mut current = Some(element.clone());
    while let Some(node) = current {
        if let Value::Str(tag) = node.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)) {
            return Some(tag.to_string());
        }
        current = VisualTreeHelper::get_parent(&node);
    }
    None
}

/// Tabs until `found` accepts the focused element; panics on a focus loss or after the bound.
fn tab_until(
    host: &mut HeadlessHost,
    what: &str,
    found: impl Fn(&Strong<DependencyObject>) -> bool,
) -> Strong<DependencyObject> {
    for _ in 0..MAX_TAB_STOPS {
        key(host, VK_TAB);
        let now = focused(host).unwrap_or_else(|| panic!("Tab towards {what} lost focus"));
        if found(&now) {
            return now;
        }
    }
    panic!("Tab never reaches {what}");
}

/// A11Y-02 / G6: keyboard-only shell navigation never drops focus.
///
/// 1. Tab into the shell menu (one tab stop, on the selected Buttons item), Down to the Toggles
///    item and press Enter: the frame navigates, focus stays on the item (focus outside the frame is left alone, `When_Page_Navigates_Focus_Outside_Frame`),
///    and Tab from there reaches the new page.
/// 2. With focus on a control inside that page, navigate the shell to another page: the focused
///    control leaves with its page, and focus moves to the next stop outside the frame
///    (`When_Page_Navigates_Focus_With_Outer_*`), never to null and never into the dead page.
#[test]
fn shell_navigation_keeps_keyboard_focus() {
    let mut host = show("Buttons");
    let buttons_page = shell::current_page().expect("Buttons page");

    tab_until(&mut host, "the selected shell item", |now| shell_tag(now).as_deref() == Some("Buttons"));
    key(&mut host, VK_DOWN);
    let item = focused(&host).expect("Down keeps focus in the menu");
    assert_eq!(shell_tag(&item).as_deref(), Some("Toggles"), "Down moves to the next shell item");
    key(&mut host, VK_ENTER);
    let toggles_page = shell::current_page().expect("page after Enter");
    assert!(!toggles_page.ptr_eq(&buttons_page), "Enter on the Toggles item navigates the frame");
    let after_enter = focused(&host).expect("focus survives the Enter navigation");
    assert!(after_enter.ptr_eq(&item), "focus stays on the shell item that navigated");

    let on_page = tab_until(&mut host, "the Toggles page", |now| is_within(now, &toggles_page));
    assert!(is_within(&on_page, &toggles_page));

    shell::navigate("Buttons").expect("navigate back to Buttons");
    host.run_until_idle().expect("Buttons settles");
    let new_page = shell::current_page().expect("Buttons page again");
    let after = focused(&host).expect("focus inside the old page is handed on, not lost");
    assert!(!is_within(&after, &toggles_page), "focus left the page that navigated away");
    let window_root = host.content_root().xaml_root().content().expect("window content");
    assert!(is_within(&after, &window_root), "focus is on an element of the live window");
    assert!(
        shell::frame().is_some_and(|frame| !is_within(&after, &frame) || is_within(&after, &new_page)),
        "focus is outside the frame or inside the new page"
    );
}

/// A11Y-02 / G7: Shift+Tab from the page back into the shell menu lands on the selected item
/// (WinUI `NavigationView::OnRepeaterGettingFocus`), not on the menu's last item. The stop is
/// compared exactly: the first menu item Shift+Tab reaches is the selected container.
#[test]
fn shell_shift_tab_enters_menu_on_selected_item() {
    let mut host = show("RangeProgress");
    let page = shell::current_page().expect("RangeProgress page");
    let nav = host.content_root().xaml_root().content().expect("the shell NavigationView");
    let Value::Object(selected) = NavigationView::selected_item(&nav) else { panic!("a selected shell item") };
    assert_eq!(shell_tag(&selected).as_deref(), Some("RangeProgress"));

    tab_until(&mut host, "the RangeProgress page", |now| is_within(now, &page));
    let is_menu_item = |now: &Strong<DependencyObject>| {
        shell_tag(now).is_some_and(|tag| pages::FAMILIES.contains(&tag.as_str()))
    };
    let mut entered = None;
    for _ in 0..MAX_TAB_STOPS {
        key_with(&mut host, VK_TAB, VIRTUAL_KEY_MODIFIER_SHIFT);
        let now = focused(&host).expect("Shift+Tab towards the shell menu lost focus");
        if is_menu_item(&now) {
            entered = Some(now);
            break;
        }
    }
    let entered = entered.expect("Shift+Tab never reaches the shell menu");
    assert!(
        entered.ptr_eq(&selected),
        "Shift+Tab enters the shell menu on the selected item, got {:?}",
        shell_tag(&entered)
    );

    // Tab from the selected item leaves the menu (one tab stop), it does not walk the items.
    key(&mut host, VK_TAB);
    let after = focused(&host).expect("Tab from the shell menu keeps focus");
    assert!(!is_menu_item(&after), "Tab from the selected item leaves the shell menu, got {:?}", shell_tag(&after));
}

/// A walk with Tab through the Lists page changes no selection, and an arrow key goes on from the
/// selected item (`SingleSelectionFollowsFocus`, 261228-g46).
#[test]
fn tab_through_the_lists_page_keeps_every_selection() {
    use uno_element::FrameworkElement;
    use uno_element::selectors::selector::Selector;

    let mut host = show("Lists");
    let page = shell::current_page().expect("Lists page");
    let lists = ["SampleListBox", "SampleListView", "SampleGridView"]
        .map(|name| FrameworkElement::find_name(&page, name).unwrap_or_else(|| panic!("no {name}")));
    let selections = || lists.each_ref().map(|list| Selector::selected_index(list));
    assert_eq!(selections(), [1, 0, 2]);

    for list in &lists {
        tab_until(&mut host, "a list", |now| is_within(now, list));
        assert_eq!(selections(), [1, 0, 2]);
    }
    tab_until(&mut host, "the end of the page", |now| !is_within(now, &page));
    assert_eq!(selections(), [1, 0, 2], "Tab through the page changes no selection");

    tab_until(&mut host, "SampleListBox", |now| is_within(now, &lists[0]));
    key(&mut host, VK_DOWN);
    assert_eq!(selections(), [2, 0, 2], "Down goes on from the selected item");
}

/// End and Home in the lists of the Lists page move the focus, and in a list with a selection the
/// selection, to the last and the first item, which the list then shows; the page keeps the list in
/// view (261228-k83).
#[test]
fn home_and_end_reach_the_ends_of_the_lists() {
    use uno_element::selectors::selector::Selector;
    use uno_element::{FrameworkElement, ItemCollection, ItemsControl, UIElement};

    // The top and the bottom in the window.
    let span = |element: &Strong<DependencyObject>| {
        let top = UIElement::transform_to_visual(element, None).offset_y;
        (top, top + f64::from(UIElement::render_size(element).height))
    };
    let mut host = show("Lists");
    let page = shell::current_page().expect("Lists page");
    for (name, selects) in [("SampleListBox", true), ("GroupedListView", false)] {
        let list = FrameworkElement::find_name(&page, name).unwrap_or_else(|| panic!("no {name}"));
        let last = ItemCollection::size(&ItemsControl::items(&list)) as i32 - 1;
        assert!(last > 0, "{name} has items");
        tab_until(&mut host, name, |now| is_within(now, &list));
        for (pressed, index) in [(VK_END, last), (VK_HOME, 0)] {
            key(&mut host, pressed);
            let item = ItemsControl::container_from_index(&list, index as u32).expect("container");
            let now = focused(&host).expect("the key keeps the focus");
            assert!(now.ptr_eq(&item), "{name} key {pressed}: the focus is on item {index}");
            assert_eq!(Selector::selected_index(&list), if selects { index } else { -1 }, "{name} key {pressed}");
            let ((top, bottom), (list_top, list_bottom)) = (span(&item), span(&list));
            assert!(
                top >= list_top - 0.5 && bottom <= list_bottom + 0.5,
                "{name} key {pressed}: item {index} at {top}..{bottom} is in the list at {list_top}..{list_bottom}"
            );
            assert!(top >= 0.0 && bottom <= f64::from(shell::WINDOW.1), "{name}: item {index} is in the window");
        }
    }
}

// G13. Keep these routed pointer checks separate from the keyboard-only shell walks.
mod pointer {
    use super::*;
    use uno_element::text_editing::TextBox;
    use uno_element::{FocusState, FrameworkElement, UIElement, client_of};

    fn field(name: &str) -> Strong<DependencyObject> {
        FrameworkElement::find_name(&shell::current_page().expect("TextInput"), name).expect("field")
    }

    fn centre(element: &Strong<DependencyObject>) -> (f64, f64) {
        let m = UIElement::transform_to_visual(element, None);
        let size = UIElement::render_size(element);
        (m.offset_x + f64::from(size.width) / 2.0, m.offset_y + f64::from(size.height) / 2.0)
    }

    // A known keyboard stop's window-space IME rectangle, independent of hit testing.
    fn stop(editor: &DependencyObject) -> (f64, f64) {
        let client = client_of(editor).expect("editor");
        let rect = (client.caret_rect)(client.ctx);
        assert!(rect.height > 1.0);
        (f64::from(rect.x), f64::from(rect.y + rect.height / 2.0))
    }

    fn tap(host: &mut HeadlessHost, (x, y): (f64, f64)) {
        host.mouse().tap(host, x, y).expect("tap");
        host.pump_frames(KEY_FRAMES).expect("after tap");
    }

    fn selection(editor: &DependencyObject) -> (i32, i32) {
        (TextBox::selection_start(editor), TextBox::selection_length(editor))
    }

    #[test]
    fn pointer_text_filled() {
        let mut host = show("TextInput");
        let text = field("TextFilled");
        tap(&mut host, centre(&text));
        assert_eq!(UIElement::focus_state(&text), FocusState::Pointer);
        let before = selection(&text);
        host.keyboard().type_text(&mut host, "X").unwrap();
        host.pump_frames(KEY_FRAMES).unwrap();
        assert_eq!((before, TextBox::text(&text)), ((10, 0), "Hello, UnoX".into()));

        key(&mut host, 36); // Home
        let left = stop(&text);
        for _ in 0..3 {
            key(&mut host, 39); // Right, through unequal glyph widths
        }
        let interior = stop(&text);
        key_with(&mut host, 39, VIRTUAL_KEY_MODIFIER_SHIFT);
        assert_eq!(selection(&text), (3, 1));
        tap(&mut host, left);
        assert_eq!(selection(&text), (0, 0));
        tap(&mut host, interior);
        assert_eq!(selection(&text), (3, 0));
        drag(&mut host, interior, left);
        assert_eq!(selection(&text), (0, 3));
        host.keyboard().type_text(&mut host, "Y").unwrap();
        host.pump_frames(KEY_FRAMES).unwrap();
        assert_eq!(TextBox::text(&text), "Ylo, UnoX");
    }

    fn drag(host: &mut HeadlessHost, from: (f64, f64), to: (f64, f64)) {
        host.mouse().drag(host, from, to).unwrap();
        host.pump_frames(KEY_FRAMES).unwrap();
    }

    #[test]
    fn pointer_password_filled() {
        use uno_element::text_editing::PasswordBox;
        let mut host = show("TextInput");
        let field = field("PasswordFilled");
        tap(&mut host, centre(&field));
        assert_eq!(UIElement::focus_state(&field), FocusState::Pointer);
        assert_eq!(PasswordBox::selection(&field), (6, 0));
        assert!(PasswordBox::display_text(&field).as_deref() == Some("●●●●●●"));
        let end = stop(&field);
        key(&mut host, 37); // Left
        key(&mut host, 37);
        drag(&mut host, end, stop(&field));
        assert_eq!(PasswordBox::selection(&field), (4, 2));
        host.keyboard().type_text(&mut host, "X").unwrap();
        host.pump_frames(KEY_FRAMES).unwrap();
        assert!(PasswordBox::password(&field) == "secrX");
        assert!(PasswordBox::display_text(&field).as_deref() == Some("●●●●●"));
    }

    fn bring_into_view(host: &mut HeadlessHost, owner: &Strong<DependencyObject>) {
        UIElement::start_bring_into_view(owner);
        host.pump_frames(30).unwrap();
        let (_, y) = centre(owner);
        assert!(y > 0.0 && y < f64::from(shell::WINDOW.1), "field center at {y}");
    }

    #[test]
    fn pointer_number_inline() {
        use uno_element::text_editing::NumberBox;
        let mut host = show("TextInput");
        let number = field("NumberInline");
        bring_into_view(&mut host, &number);
        let text = NumberBox::text_box(&number).expect("InputBox");
        tap(&mut host, centre(&text));
        assert_eq!(UIElement::focus_state(&text), FocusState::Pointer);
        assert_eq!(selection(&text), (2, 0), "pointer placement survives GotFocus");
        key(&mut host, 37);
        let middle = stop(&text);
        tap(&mut host, centre(&field("PasswordFilled")));
        assert!(!focused(&host).is_some_and(|f| f.ptr_eq(&text)));
        tap(&mut host, middle);
        assert_eq!(selection(&text), (1, 0));
        host.keyboard().type_text(&mut host, "3").unwrap();
        key(&mut host, VK_ENTER);
        assert_eq!(TextBox::text(&text), "432");
        assert_eq!(NumberBox::value(&number), 432.0);
        key(&mut host, 36);
        key(&mut host, 39);
        let start = stop(&text);
        key(&mut host, 39);
        drag(&mut host, start, stop(&text));
        assert_eq!(selection(&text), (1, 1));
        host.keyboard().type_text(&mut host, "5").unwrap();
        key(&mut host, VK_ENTER);
        assert_eq!(TextBox::text(&text), "452");
        assert_eq!(NumberBox::value(&number), 452.0);
    }

    #[test]
    fn pointer_suggest_filled() {
        use uno_element::{Control, dropdowns::auto_suggest_box::AutoSuggestBox};
        let mut host = show("TextInput");
        let owner = field("SuggestFilled");
        bring_into_view(&mut host, &owner);
        let text = Control::get_template_child(&owner, "TextBox").expect("embedded TextBox");
        tap(&mut host, centre(&text));
        assert_eq!(selection(&text), (6, 0));
        key(&mut host, 36);
        let start = stop(&text);
        for _ in 0..3 {
            key(&mut host, 39);
        }
        drag(&mut host, start, stop(&text));
        assert_eq!(selection(&text), (0, 3));
        host.keyboard().type_text(&mut host, "Cot").unwrap();
        host.pump_frames(KEY_FRAMES).unwrap();
        assert_eq!(TextBox::text(&text), "Cotton");
        assert_eq!(AutoSuggestBox::text(&owner), "Cotton");
    }
}
