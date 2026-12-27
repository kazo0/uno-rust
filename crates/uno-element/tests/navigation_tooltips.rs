//! The tooltips that NavigationView gives its buttons, its settings item and its items (CTRL-02,
//! CTRL-04), opened through input. The template is built in code and puts the buttons in a stack, so
//! it cannot show that one button covers another: `pane_buttons_show_their_own_tool_tips` of
//! `uno-theme-fluent/tests/navigation_fluent.rs` hovers and focuses them in the Fluent template.
//!
//! Written from:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp 519-524, 600-659, 1881-1919
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewItem.cpp 282-330, 487-510
//! The texts are from Strings/en-us/Resources.resw of the same folder.

mod support;

use std::cell::Cell;

use uno_base::Strong;
use uno_element::automation::automation_properties;
use uno_element::navigation::{
    NavigationView, NavigationViewItem, PANE_DISPLAY_MODE_LEFT, PANE_DISPLAY_MODE_LEFT_COMPACT,
    PANE_DISPLAY_MODE_LEFT_MINIMAL, PANE_DISPLAY_MODE_TOP,
};
use uno_element::repeater::ItemsRepeater;
use uno_element::{
    Border, Button, ContentControl, Control, ControlTemplate, FocusState, ItemCollection, Popup,
    StackPanel, TemplateContext, TemplateFactory, TextBlock, ToolTip, UIElement, VisualTreeHelper,
    get_tool_tip, set_tool_tip, window_input,
};
use uno_host::input_event::{InputKind, PointerDeviceKind};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_BUTTON,
    TYPE_NAVIGATIONVIEW, TYPE_NAVIGATIONVIEWITEM,
};
use uno_props::events::EventList;
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::SizeF;

type Element = Strong<DependencyObject>;

const MS: u64 = 1_000_000;

// ---- templates ----

fn block(width: f64, height: f64) -> Element {
    let border = Border::create();
    border
        .set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(SolidColorBrush::create()))
        .expect("Background");
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

fn button_template(_: &mut TemplateContext) -> Element {
    block(40.0, 30.0)
}

fn item_template(_: &mut TemplateContext) -> Element {
    block(100.0, 30.0)
}

/// An item template of the time before RS5, with a ToolTip part (NavigationViewItem.cpp:489-490).
fn item_template_with_tool_tip(cx: &mut TemplateContext) -> Element {
    let root = block(100.0, 30.0);
    let part = ToolTip::create();
    cx.register_name("ToolTip", &part).expect("ToolTip");
    set_tool_tip(&root, Value::Object(part)).expect("the part's owner");
    root
}

fn template(element: &Element, ty: u32, factory: fn(&mut TemplateContext) -> Element) {
    let template = ControlTemplate::create_for_target(TypeIndex(ty), TemplateFactory::new(factory));
    Control::set_template(element, Some(&template)).expect("Template");
}

const BUTTONS: [&str; 5] = [
    "TogglePaneButton",
    "NavigationViewBackButton",
    "NavigationViewCloseButton",
    "PaneAutoSuggestButton",
    "TopNavOverflowButton",
];

fn nav_template(cx: &mut TemplateContext) -> Element {
    let root = StackPanel::create();
    for name in BUTTONS {
        let button = Button::create();
        template(&button, TYPE_BUTTON, button_template);
        support::set_enum(&button, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
        cx.register_name(name, &button).expect(name);
        if name == "NavigationViewBackButton" || name == "NavigationViewCloseButton" {
            // As the Fluent template: an empty ToolTip that the control fills.
            let tool_tip = ToolTip::create();
            cx.register_name(&format!("{name}ToolTip"), &tool_tip).expect("ToolTip");
            set_tool_tip(&button, Value::Object(tool_tip)).expect("ToolTipService.ToolTip");
        }
        support::append_child(&root, &button);
    }
    for (name, height) in [
        ("MenuItemsHost", 100.0),
        ("FooterMenuItemsHost", 40.0),
        ("TopNavMenuItemsHost", 100.0),
        ("TopFooterMenuItemsHost", 40.0),
    ] {
        let host = ItemsRepeater::create();
        support::set_f64(&host, PROP_FRAMEWORKELEMENT_HEIGHT, height);
        cx.register_name(name, &host).expect(name);
        support::append_child(&root, &host);
    }
    root
}

/// [`nav_template`] of an app that gave the overflow button a tooltip.
fn nav_template_with_app_tool_tip(cx: &mut TemplateContext) -> Element {
    let root = nav_template(cx);
    let overflow = VisualTreeHelper::get_child(&root, BUTTONS.len() as i32 - 1).expect("overflow button");
    set_tool_tip(&overflow, Value::Str("The app's".into())).expect("ToolTipService.ToolTip");
    root
}

// ---- the window ----

/// A live window with one NavigationView, and the clock of its input.
struct Window {
    root: support::TestRoot,
    nav: Element,
    now: Cell<u64>,
}

fn item(content: Value) -> Element {
    let item = NavigationViewItem::create();
    template(&item, TYPE_NAVIGATIONVIEWITEM, item_template);
    ContentControl::set_content(&item, content).expect("Content");
    item
}

fn text(value: &str) -> Value {
    Value::Str(value.into())
}

impl Window {
    fn new(mode: i64, open: bool, items: &[&Element]) -> Window {
        Self::with_template(mode, open, items, nav_template)
    }

    fn with_template(
        mode: i64,
        open: bool,
        items: &[&Element],
        factory: fn(&mut TemplateContext) -> Element,
    ) -> Window {
        let nav = NavigationView::create();
        template(&nav, TYPE_NAVIGATIONVIEW, factory);
        NavigationView::set_pane_display_mode(&nav, mode).expect("PaneDisplayMode");
        let menu = NavigationView::menu_items(&nav).expect("MenuItems");
        for item in items {
            ItemCollection::append(&menu, Value::Object((*item).clone()));
        }
        let root = support::TestRoot::new(SizeF { width: 300.0, height: 600.0 }, 1.0);
        root.set_content(&nav);
        let window = Window { root, nav, now: Cell::new(0) };
        window.layout();
        let settings = window.settings();
        template(&settings, TYPE_NAVIGATIONVIEWITEM, item_template);
        window.set_open(open);
        window
    }

    fn layout(&self) {
        self.root.pump_at(self.now.get());
        self.root.layout().expect("layout");
    }

    fn set_open(&self, open: bool) {
        NavigationView::set_is_pane_open(&self.nav, open).expect("IsPaneOpen");
        self.layout();
    }

    fn part(&self, name: &str) -> Element {
        Control::get_template_child(&self.nav, name).unwrap_or_else(|| panic!("no {name}"))
    }

    fn settings(&self) -> Element {
        match NavigationView::settings_item(&self.nav) {
            Value::Object(item) => item,
            other => panic!("no settings item: {other:?}"),
        }
    }

    fn move_to(&self, x: f64, y: f64) {
        let event = support::pointer_event(
            InputKind::PointerMove, 1, PointerDeviceKind::Mouse, x, y, self.now.get(),
        );
        window_input(&self.root.content_root(), &event).expect("pointer event");
    }

    fn wait(&self, ms: u64) {
        self.now.set(self.now.get() + ms * MS);
        self.root.pump_at(self.now.get());
    }

    fn open_tool_tip(&self) -> Option<Element> {
        let mut open: Vec<_> = VisualTreeHelper::get_open_popups(&self.root.content_root())
            .iter()
            .filter_map(|popup| Popup::child(popup).filter(|child| ToolTip::is_tool_tip(child)))
            .collect();
        assert!(open.len() < 2, "one tooltip at a time");
        open.pop()
    }

    fn open_text(&self) -> Option<String> {
        self.open_tool_tip().map(|tool_tip| match ContentControl::content(&tool_tip) {
            Value::Str(text) => text.to_string(),
            Value::Object(block) => match TextBlock::text(&block) {
                Value::Str(text) => text.to_string(),
                other => panic!("{other:?}"),
            },
            other => panic!("a tooltip without content: {other:?}"),
        })
    }

    /// Rests the mouse on `element` until its tooltip had time to open.
    fn rest_on(&self, element: &Element) -> Option<String> {
        self.move_to(299.0, 599.0);
        assert!(self.open_tool_tip().is_none(), "the pointer left");
        // Past the time in which a second tooltip opens with another delay.
        self.wait(10_000);
        self.layout();
        let size = UIElement::render_size(element);
        assert!(size.width > 0.0 && size.height > 0.0, "the element is visible");
        let at = UIElement::transform_to_visual(element, None);
        self.move_to(at.offset_x + f64::from(size.width) / 2.0, at.offset_y + f64::from(size.height) / 2.0);
        self.wait(1600);
        self.open_text()
    }

    fn hover(&self, element: &Element) -> Option<String> {
        let text = self.rest_on(element);
        self.move_to(299.0, 599.0);
        text
    }

    /// Focuses `element` with the keyboard and waits as [`Window::rest_on`] does.
    fn focus(&self, element: &Element) -> Option<String> {
        self.wait(10_000);
        assert!(UIElement::focus(element, FocusState::Keyboard), "focusable");
        support::drain_posted_work();
        self.wait(1600);
        self.open_text()
    }
}

/// Three items of 100 px do not fit in the window's 300 px together with the overflow button.
fn wide_items() -> [Element; 4] {
    ["One", "Two", "Three", "Four"].map(|name| item(text(name)))
}

// ---- NavigationView ----

/// The buttons, with the pane state that shows them, their tooltip and their automation name. This
/// template is made by hand and cannot show an overlap; see the Fluent test named above.
#[test]
fn every_button_shows_a_tool_tip_on_hover_and_keyboard_focus() {
    let rows = [
        (PANE_DISPLAY_MODE_LEFT_COMPACT, false, "TogglePaneButton", "Open Navigation", "Open Navigation"),
        (PANE_DISPLAY_MODE_LEFT_COMPACT, false, "NavigationViewBackButton", "Back", "Back"),
        (PANE_DISPLAY_MODE_LEFT_COMPACT, false, "PaneAutoSuggestButton", "Click to search", "Click to search"),
        // NavigationView.cpp:655-659 takes the text of the open menu button.
        (PANE_DISPLAY_MODE_LEFT_MINIMAL, true, "NavigationViewCloseButton", "Close Navigation", "Close"),
        (PANE_DISPLAY_MODE_TOP, false, "TopNavOverflowButton", "More", "More"),
    ];
    let mut failed = Vec::new();
    for (mode, open, part, expected, name) in rows {
        let items = wide_items();
        let window = Window::new(mode, open, &items.each_ref());
        let button = window.part(part);
        let hover = window.hover(&button);
        let focus = window.focus(&button);
        let actual_name = automation_properties::get_name(&button);
        if hover.as_deref() != Some(expected) || focus.as_deref() != Some(expected) || &*actual_name != name {
            failed.push(format!("{part}: hover {hover:?}, focus {focus:?}, name {actual_name:?}"));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn the_tool_tip_of_the_menu_button_follows_the_pane() {
    let window = Window::new(PANE_DISPLAY_MODE_LEFT_COMPACT, false, &[]);
    let button = window.part("TogglePaneButton");
    for (open, expected) in [(false, "Open Navigation"), (true, "Close Navigation"), (false, "Open Navigation")] {
        window.set_open(open);
        assert_eq!(window.hover(&button).as_deref(), Some(expected), "open: {open}");
        assert_eq!(&*automation_properties::get_name(&button), expected);
    }
    // Pressed while its tooltip is open.
    assert!(window.rest_on(&button).is_some());
    window.set_open(true);
    assert!(window.open_tool_tip().is_none(), "the old text closes");
}

#[test]
fn a_tool_tip_that_the_app_gave_the_overflow_button_stays() {
    let items = wide_items();
    let window = Window::with_template(
        PANE_DISPLAY_MODE_TOP, false, &items.each_ref(), nav_template_with_app_tool_tip,
    );
    let button = window.part("TopNavOverflowButton");
    assert_eq!(window.hover(&button).as_deref(), Some("The app's"));
    assert_eq!(&*automation_properties::get_name(&button), "More");
}

/// `UpdateSettingsItemToolTip` (NavigationView.cpp:1904-1919).
#[test]
fn the_settings_item_has_a_tool_tip_unless_the_left_pane_is_open() {
    let window = Window::new(PANE_DISPLAY_MODE_LEFT_COMPACT, false, &[]);
    let settings = window.settings();
    assert_eq!(&*automation_properties::get_name(&settings), "Settings");
    assert_eq!(window.hover(&settings).as_deref(), Some("Settings"), "closed pane");
    assert_eq!(window.focus(&settings).as_deref(), Some("Settings"), "closed pane, keyboard");
    window.set_open(true);
    assert_eq!(window.hover(&settings), None, "open pane");
    window.set_open(false);
    assert_eq!(window.hover(&settings).as_deref(), Some("Settings"), "closed again");

    let window = Window::new(PANE_DISPLAY_MODE_LEFT, true, &[]);
    assert_eq!(window.hover(&window.settings()), None, "Left");
    // Without a label, the item needs its tooltip also with an open pane.
    NavigationView::set_pane_display_mode(&window.nav, PANE_DISPLAY_MODE_TOP).expect("PaneDisplayMode");
    for open in [false, true] {
        window.set_open(open);
        assert_eq!(window.hover(&window.settings()).as_deref(), Some("Settings"), "Top, open: {open}");
    }
}

fn handler_count(owner: &DependencyObject) -> usize {
    owner.event_list::<EventList, _>(|list| list.records.len()).unwrap_or(0)
}

#[test]
fn a_second_template_adds_no_second_tool_tip() {
    let mail = item(text("Mail"));
    let window = Window::new(PANE_DISPLAY_MODE_LEFT_COMPACT, false, &[&mail]);
    let settings = window.settings();
    let handlers = (handler_count(&settings), handler_count(&mail));
    for _ in 0..3 {
        template(&window.nav, TYPE_NAVIGATIONVIEW, nav_template);
        window.layout();
    }
    assert_eq!((handler_count(&settings), handler_count(&mail)), handlers);
    // `open_tool_tip` fails when two are open.
    for (element, expected) in [
        (window.part("TogglePaneButton"), "Open Navigation"),
        (window.part("NavigationViewBackButton"), "Back"),
        (settings, "Settings"),
        (mail, "Mail"),
    ] {
        assert_eq!(window.hover(&element).as_deref(), Some(expected));
    }
}

#[test]
fn the_tool_tips_are_freed_with_the_control() {
    let mail = item(text("Mail"));
    let window = Window::new(PANE_DISPLAY_MODE_LEFT_COMPACT, false, &[&mail]);
    let settings = window.settings();
    let button = window.part("TogglePaneButton");
    for owner in [&settings, &button, &mail] {
        assert!(window.hover(owner).is_some());
    }
    let weak: Vec<_> = [&settings, &button, &mail]
        .into_iter()
        .flat_map(|owner| [owner.downgrade(), uno_element::get_actual_tool_tip(owner).expect("tooltip").downgrade()])
        .collect();
    drop((mail, settings, button, window));
    assert_eq!(weak.iter().filter(|weak| weak.upgrade().is_some()).count(), 0);
}

// ---- NavigationViewItem ----

#[test]
fn an_item_in_a_closed_pane_shows_its_text() {
    let mail = item(text("Mail"));
    let window = Window::new(PANE_DISPLAY_MODE_LEFT_COMPACT, false, &[&mail]);
    assert_eq!(window.hover(&mail).as_deref(), Some("Mail"));
    assert_eq!(window.focus(&mail).as_deref(), Some("Mail"));
    window.set_open(true);
    assert_eq!(window.hover(&mail), None, "the open pane shows the text itself");
    window.set_open(false);
    assert_eq!(window.hover(&mail).as_deref(), Some("Mail"));

    // `SuggestedToolTipChanged` (NavigationViewItem.cpp:304-330).
    ContentControl::set_content(&mail, text("Inbox")).expect("Content");
    assert_eq!(window.hover(&mail).as_deref(), Some("Inbox"));
    for content in [Value::Object(block(100.0, 30.0)), text(""), Value::Null] {
        ContentControl::set_content(&mail, content.clone()).expect("Content");
        assert_eq!(window.hover(&mail), None, "{content:?}");
    }
    ContentControl::set_content(&mail, text("Mail")).expect("Content");
    assert_eq!(window.hover(&mail).as_deref(), Some("Mail"));

    // Only items on the left get one (`ShouldEnableToolTip`, :742-746).
    NavigationView::set_pane_display_mode(&window.nav, PANE_DISPLAY_MODE_TOP).expect("PaneDisplayMode");
    window.layout();
    assert_eq!(window.hover(&mail), None, "Top");
}

#[test]
fn an_item_without_a_text_has_no_tool_tip() {
    let picture = item(Value::Object(block(100.0, 30.0)));
    let window = Window::new(PANE_DISPLAY_MODE_LEFT_COMPACT, false, &[&picture]);
    assert_eq!(window.hover(&picture), None);
}

/// The text of the third one equals the item's own, and it is still the app's.
#[test]
fn a_tool_tip_that_the_app_gave_an_item_stays() {
    let own = ToolTip::create();
    ContentControl::set_content(&own, text("The app's")).expect("Content");
    for (value, expected) in [
        (text("The app's"), "The app's"),
        (Value::Object(own), "The app's"),
        (text("Mail"), "Mail"),
    ] {
        for before_loading in [true, false] {
            let mail = item(text("Mail"));
            if before_loading {
                set_tool_tip(&mail, value.clone()).expect("ToolTipService.ToolTip");
            }
            let window = Window::new(PANE_DISPLAY_MODE_LEFT_COMPACT, false, &[&mail]);
            if !before_loading {
                set_tool_tip(&mail, value.clone()).expect("ToolTipService.ToolTip");
            }
            for open in [false, true, false] {
                window.set_open(open);
                assert_eq!(
                    window.hover(&mail).as_deref(),
                    Some(expected),
                    "{value:?}, before loading: {before_loading}, open: {open}"
                );
            }
            ContentControl::set_content(&mail, text("Inbox")).expect("Content");
            assert_eq!(window.hover(&mail).as_deref(), Some(expected), "{value:?}, new content");
            set_tool_tip(&mail, Value::Null).expect("ToolTipService.ToolTip");
        }
    }
}

/// "Don't SetToolTip with the same parameter because it close/re-open the ToolTip" (:291).
#[test]
fn a_state_change_keeps_the_tool_tip_open() {
    let mail = item(text("Mail"));
    let window = Window::new(PANE_DISPLAY_MODE_LEFT_COMPACT, false, &[&mail]);
    assert_eq!(window.rest_on(&mail).as_deref(), Some("Mail"));
    let open = window.open_tool_tip().expect("open");
    NavigationView::set_selected_item(&window.nav, Value::Object(mail.clone())).expect("SelectedItem");
    NavigationViewItem::set_icon(&mail, Value::Null).expect("Icon");
    assert!(window.open_tool_tip().is_some_and(|now| now.ptr_eq(&open)));
}

/// `UpdateVisualStateForToolTip` (:487-510).
#[test]
fn a_tool_tip_part_of_the_item_template_is_used_instead() {
    let mail = item(text("Mail"));
    template(&mail, TYPE_NAVIGATIONVIEWITEM, item_template_with_tool_tip);
    let window = Window::new(PANE_DISPLAY_MODE_LEFT_COMPACT, false, &[&mail]);
    let part = Control::get_template_child(&mail, "ToolTip").expect("ToolTip");
    let enabled = || part.get_value(PropertyIndex(PROP_CONTROL_ISENABLED));
    assert_eq!(get_tool_tip(&mail), Value::Null);
    assert_eq!((ContentControl::content(&part), enabled()), (text("Mail"), Value::Bool(true)));
    assert_eq!(window.hover(&mail).as_deref(), Some("Mail"));
    window.set_open(true);
    assert_eq!((ContentControl::content(&part), enabled()), (Value::Null, Value::Bool(false)));
}
