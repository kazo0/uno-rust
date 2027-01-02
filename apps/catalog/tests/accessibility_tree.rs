//! Feed full catalog updates to the checker and, on Windows, to one real adapter per host.
//! Only the headless host receives input. Never print a tree or the text of a control.

#[path = "../src/pages.rs"]
#[allow(dead_code)]
mod pages;
#[path = "../src/settings.rs"]
#[allow(dead_code)]
mod settings;
#[path = "../src/shell.rs"]
#[allow(dead_code)]
mod shell;
#[path = "../../../crates/uno-accessibility/tests/support/mod.rs"]
mod support;

use accesskit::{NodeId, Role, TreeUpdate};
use support::Element;
use uno_accessibility::AccessTree;
use uno_element::{
    Control, FlyoutBase, FocusState, FrameworkElement, ItemCollection, ItemsControl, MenuFlyout,
    MenuFlyoutSubItem, ToolTip, UIElement, VisualTreeHelper,
    commands::{AppBarButton, CommandBar},
    dialogs::content_dialog::ContentDialog,
    dropdowns::combo_box::ComboBox,
    get_actual_tool_tip, navigation::NavigationView, range::Slider,
};
use uno_host_headless::HeadlessHost;
use uno_meta::{
    metadata_api::PropertyIndex,
    tables::{PROP_BUTTON_FLYOUT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_UIELEMENT_CONTEXTFLYOUT},
};
use uno_props::Value;

#[derive(Default)]
struct Session {
    tree: AccessTree,
    #[cfg(windows)]
    reader: support::Reader,
}

fn ids(update: &TreeUpdate) -> Vec<NodeId> {
    update.nodes.iter().map(|(id, _)| *id).collect()
}

impl Session {
    fn read(&mut self, host: &HeadlessHost) -> TreeUpdate {
        // build runs the checker before the adapter can see the update.
        let update = support::build(&mut self.tree, host);
        #[cfg(windows)]
        self.reader.take(update.clone());
        update
    }

    fn page(&mut self, host: &HeadlessHost, name: &str) -> TreeUpdate {
        let first = self.read(host);
        assert!(first.nodes.len() >= 20, "{name}: too few nodes");
        // The shell itself can exceed 20 nodes. Look up a control in this page's namescope.
        let page = shell::current_page().expect("current page");
        assert!(first.nodes.iter().any(|(_, node)| {
            node.author_id().is_some_and(|id| FrameworkElement::find_name(&page, id).is_some())
        }), "{name}: no named control from the page");
        assert_eq!(ids(&first), ids(&self.read(host)), "{name}: ids on a second read");
        first
    }
}

fn navigate(host: &mut HeadlessHost, name: &str) {
    shell::navigate(name).expect("navigate");
    host.run_until_idle().unwrap_or_else(|_| panic!("{name} did not settle"));
}

fn startup(name: &str) -> HeadlessHost {
    settings::apply(&settings::CatalogSettings::DEFAULT);
    let mut host = HeadlessHost::new(shell::WINDOW.0, shell::WINDOW.1, 1.0).unwrap();
    host.set_content(shell::startup().unwrap()).unwrap();
    navigate(&mut host, name);
    host
}

#[test]
fn every_page_can_be_the_initial_tree() {
    assert!(pages::all_pages().count() >= 11);
    for name in pages::all_pages() {
        // Each launch gets fresh thread-local resources and activation factories.
        std::thread::spawn(move || {
            let host = startup(name);
            let update = Session::default().page(&host, name);
            println!("{name}: {} nodes", update.nodes.len());
            shell::shutdown();
        })
        .join()
        .unwrap();
    }
}

// Match the navigation items, since the header and page can repeat the same text.
fn shell_ids(update: &TreeUpdate) -> Vec<NodeId> {
    pages::all_pages().map(|name| {
        update.nodes.iter().find(|(_, node)| {
            node.role() == Role::ListItem && node.label() == Some(name)
        }).unwrap_or_else(|| panic!("missing shell item for {name}")).0
    }).collect()
}

#[test]
fn one_reader_keeps_the_shell_ids_across_pages_and_back() {
    let mut names = pages::all_pages();
    let first = names.next().expect("a starting page");
    let mut host = startup(first);
    let mut session = Session::default();
    let shell = shell_ids(&session.page(&host, first));
    for name in names.chain([first]) {
        navigate(&mut host, name);
        assert_eq!(shell_ids(&session.page(&host, name)), shell, "{name}: shell ids");
    }
    shell::shutdown();
}

fn named(name: &str) -> Element {
    FrameworkElement::find_name(&shell::current_page().unwrap(), name).expect("page control")
}

fn open_flyout(button: &Element, property: PropertyIndex) -> Element {
    let Value::Object(flyout) = button.get_value(property) else { panic!("missing flyout") };
    FlyoutBase::show_at(&flyout, button).unwrap();
    flyout
}

// A name such as "Settings" is also in the shell. Require it on a newly exposed node.
fn popup(page: &str, names: &[&str], open: impl FnOnce(&mut HeadlessHost)) {
    let mut host = startup(page);
    let mut session = Session::default();
    assert!(VisualTreeHelper::get_open_popups(host.content_root()).is_empty());
    let closed = ids(&session.read(&host));
    open(&mut host);
    host.pump_frames(60).expect("settle popup");
    assert!(!VisualTreeHelper::get_open_popups(host.content_root()).is_empty());
    let update = session.page(&host, page);
    for (index, name) in names.iter().enumerate() {
        assert!(update.nodes.iter().any(|(id, node)| {
            !closed.contains(id) && node.label().or(node.value()) == Some(*name)
        }), "{page}: missing popup item {index}");
    }
    shell::shutdown();
}

#[test]
fn flyout() {
    popup("FlyoutsDialogs", &["A flyout's content"], |_| {
        open_flyout(&named("FlyoutButton"), PropertyIndex(PROP_BUTTON_FLYOUT));
    });
}

#[test]
fn menu() {
    popup("FlyoutsDialogs", &["Open", "Word wrap", "Small", "Large", "More"], |_| {
        open_flyout(&named("MenuButton"), PropertyIndex(PROP_BUTTON_FLYOUT));
    });
}

#[test]
fn menu_and_submenu() {
    popup("FlyoutsDialogs", &["Open", "Word wrap", "Small", "Large", "More", "Settings"], |host| {
        let menu = open_flyout(&named("MenuButton"), PropertyIndex(PROP_BUTTON_FLYOUT));
        host.pump_frames(60).unwrap();
        let items = MenuFlyout::items(&menu);
        let Ok(Value::Object(more)) = ItemCollection::get_at(&items, ItemCollection::size(&items) - 1)
        else { panic!("missing submenu") };
        MenuFlyoutSubItem::open(&more);
        assert_eq!(VisualTreeHelper::get_open_popups(host.content_root()).len(), 2);
    });
}

#[test]
fn dialog() {
    popup("FlyoutsDialogs", &["Save changes?", "Save", "Don't save", "Cancel"], |_| {
        ContentDialog::show_async(&named("SampleDialog")).unwrap();
    });
}

#[test]
fn combo_box() {
    popup("Dropdowns", &["Small", "Large"], |_| {
        ComboBox::set_is_drop_down_open(&named("ComboEmpty"), true).unwrap();
    });
    popup("Dropdowns", &["Small", "Medium", "Large"], |_| {
        ComboBox::set_is_drop_down_open(&named("ComboSelected"), true).unwrap();
    });
}

#[test]
fn suggestions() {
    for (page, name) in [
        ("Dropdowns", "SuggestQuery"),
        ("TextInput", "SuggestEmpty"),
        ("TextInput", "SuggestFilled"),
    ] {
        popup(page, &["Apple", "Apricot"], |host| {
            let query = named(name);
            for text in ["Apple", "Apricot"] {
                ItemCollection::append(&ItemsControl::items(&query), Value::Str(text.into()));
            }
            assert!(UIElement::focus(&query, FocusState::Programmatic));
            host.keyboard().type_text(host, "a").unwrap();
        });
    }
}

#[test]
fn command_bar_overflow() {
    popup("CommandsLayout", &["Settings"], |_| {
        CommandBar::set_is_open(&named("SampleCommandBar"), true).unwrap();
    });
}

#[test]
fn text_context_menus() {
    for name in ["TextFilled", "PasswordFilled"] {
        popup("TextInput", &["Select All"], |_| {
            open_flyout(&named(name), PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT));
        });
    }
}

#[test]
fn slider_tool_tip() {
    popup("RangeProgress", &["30"], |host| {
        let thumb = Slider::thumb(&named("SliderDefault")).unwrap();
        let matrix = UIElement::transform_to_visual(&thumb, None);
        let size = UIElement::render_size(&thumb);
        let x = matrix.offset_x + f64::from(size.width) / 2.0;
        let y = matrix.offset_y + f64::from(size.height) / 2.0;
        host.mouse().press(host, x, y).unwrap();
    });
}

fn show_tip(element: &Element) {
    let tip = get_actual_tool_tip(element).expect("registered tooltip");
    ToolTip::set_is_open(&tip, true).unwrap();
}

#[test]
fn command_tool_tips() {
    popup("CommandsLayout", &["Close"], |_| {
        show_tip(&Control::get_template_child(&named("InfoInformational"), "CloseButton").unwrap());
    });
    popup("CommandsLayout", &["Add (Ctrl+N)"], |_| {
        let add = named("AddButton");
        AppBarButton::set_keyboard_accelerator_text_override(&add, "Ctrl+N").unwrap();
        show_tip(&add);
    });
}

#[test]
fn navigation_tool_tips() {
    popup("NavigationView", &["Open Navigation"], |_| {
        show_tip(&Control::get_template_child(&named("NavLeftCompact"), "TogglePaneButton").unwrap());
    });
    popup("NavigationView", &["Mail"], |_| {
        let items = NavigationView::menu_items(&named("NavLeftCompact")).unwrap();
        let Ok(Value::Object(mail)) = ItemCollection::get_at(&items, 1) else { panic!("missing item") };
        show_tip(&mail);
    });
}

#[test]
fn navigation_overflow() {
    popup("NavigationView", &["Disabled"], |host| {
        let nav = named("NavTop");
        nav.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(220.0)).unwrap();
        host.run_until_idle().unwrap();
        let button = Control::get_template_child(&nav, "TopNavOverflowButton").unwrap();
        open_flyout(&button, PropertyIndex(PROP_BUTTON_FLYOUT));
    });
}

#[cfg(all(feature = "touch-page", not(feature = "compiled")))]
#[test]
fn touch_context_menus() {
    for (name, items) in [
        ("TouchHoldPlain", ["First (plain page)", "Second (plain page)"]),
        ("TouchHoldInside", ["First (inside)", "Second (inside)"]),
    ] {
        popup("Touch", &items, |_| {
            open_flyout(&named(name), PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT));
        });
    }
}
