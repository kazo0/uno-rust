//! The automation peers of an open `Flyout` and `MenuFlyout` (CTRL-04, A11Y-02; plan 11-12): what
//! assistive technology finds from the window root, over code-built templates.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlyoutPresenterAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/MenuFlyoutPresenterAutomationPeer_Partial.cpp

mod support;

use support::TestRoot;
use uno_base::Strong;
use uno_element::automation::uia_pattern_provider::{
    PATTERN_INVOKE, PATTERN_ITEM_CONTAINER, invoke, item_container,
};
use uno_element::automation::{
    AutomationError, AutomationPeer, FrameworkElementAutomationPeer, window_root_children,
};
use uno_element::item_collection::ItemCollection;
use uno_element::{
    ActivationError, Border, Button, ContentControl, ControlTemplate, Flyout, FlyoutBase,
    FlyoutPresenter, FlyoutPresenterAutomationPeer, Grid, ItemsPresenter, MenuFlyout, MenuFlyoutItem, MenuFlyoutPresenter, MenuFlyoutSeparator,
    MenuFlyoutPresenterAutomationPeer, MenuFlyoutSubItem, TemplateContext, TemplateFactory, ToggleMenuFlyoutItem, activate,
    namescope, window_input,
};
use uno_host::input_event::{InputKind, PointerDeviceKind};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_AUTOMATIONPROPERTIES_AUTOMATIONID, PROP_CONTROL_TEMPLATE, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_NAME,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    TYPE_FLYOUTPRESENTERAUTOMATIONPEER, TYPE_MENUFLYOUTPRESENTER,
    TYPE_MENUFLYOUTPRESENTERAUTOMATIONPEER,
};
use uno_props::{DependencyObject, Value};
use uno_styling::{Setter, SetterBaseCollection, Style};
use uno_types::SizeF;

type Element = Strong<DependencyObject>;
type Peer = Strong<DependencyObject>;

/// A 100 x 30 target in the top left corner of a 400 x 300 window.
struct Page {
    root: TestRoot,
    grid: Element,
    target: Element,
}

fn page() -> Page {
    let root = TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    let grid = Grid::create();
    let target = Border::create();
    support::set_f64(&target, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&target, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    support::set_enum(&target, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&target, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::append_child(&grid, &target);
    root.set_content(&grid);
    root.layout().expect("layout");
    Page { root, grid, target }
}

impl Page {
    fn show(&self, flyout: &Element) {
        FlyoutBase::show_at(flyout, &self.target).expect("ShowAt");
        self.root.layout().expect("layout");
        assert!(FlyoutBase::is_open(flyout), "ShowAt");
    }

    /// What `x:Name` in the markup of the page does.
    fn name(&self, flyout: &Element, name: &str) {
        namescope::register_name(&self.grid, name, flyout).expect("x:Name");
    }

    /// The peers of the open popups' children, from the window root as a client walks it.
    fn popup_contents(&self) -> Vec<Peer> {
        window_root_children(&self.root.content_root())
            .iter()
            .filter(|peer| class_name(peer) == "Popup")
            .flat_map(|popup| AutomationPeer::get_children(popup).expect("GetChildren"))
            .collect()
    }

    fn only_popup_content(&self) -> Peer {
        let mut contents = self.popup_contents();
        assert_eq!(contents.len(), 1, "one open popup with one child");
        contents.remove(0)
    }

    fn press_outside(&self) {
        let press =
            support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, 390.0, 290.0, 1);
        window_input(&self.root.content_root(), &press).expect("a pointer event");
        self.root.layout().expect("layout");
    }
}

fn class_name(peer: &Peer) -> String {
    AutomationPeer::get_class_name(peer).expect("GetClassName")
}

fn control_type(peer: &Peer) -> String {
    AutomationPeer::get_localized_control_type(peer).expect("GetLocalizedControlType")
}

fn automation_id(peer: &Peer) -> String {
    AutomationPeer::get_automation_id(peer).expect("GetAutomationId")
}

fn names(peers: &[Peer]) -> Vec<String> {
    peers.iter().map(|peer| AutomationPeer::get_name(peer).expect("GetName")).collect()
}

fn children(peer: &Peer) -> Vec<Peer> {
    AutomationPeer::get_children(peer).expect("GetChildren")
}

fn owner(peer: &Peer) -> Element {
    FrameworkElementAutomationPeer::owner(peer).expect("Owner")
}

fn set_text(element: &DependencyObject, property: u32, text: &str) {
    element.set_value(PropertyIndex(property), Value::Str(text.into())).expect("a string");
}

fn flyout_with_button(text: &str) -> (Element, Element) {
    let button = Button::create();
    ContentControl::set_content(&button, Value::Str(text.into())).expect("Content");
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(button.clone())).expect("Content");
    (flyout, button)
}

/// A template with only an `ItemsPresenter`, set through the presenter's style.
fn presenter_style() -> Value {
    fn recipe(_: &mut TemplateContext) -> Element {
        let root = Border::create();
        Border::set_child(&root, Some(&ItemsPresenter::create())).expect("Child");
        root
    }
    let ty = TypeIndex(TYPE_MENUFLYOUTPRESENTER);
    let style = Style::create_for_target(ty);
    let template = ControlTemplate::create_for_target(ty, TemplateFactory::new(recipe));
    let setter = Setter::create_with(PropertyIndex(PROP_CONTROL_TEMPLATE), Value::Object(template));
    SetterBaseCollection::add(&Style::setters(&style), &setter).expect("Setter");
    Value::Object(style)
}

fn item(text: &str) -> Element {
    let item = MenuFlyoutItem::create();
    MenuFlyoutItem::set_text(&item, text).expect("Text");
    item
}

fn menu(items: &[&Element]) -> Element {
    let menu = MenuFlyout::create();
    MenuFlyout::set_menu_flyout_presenter_style(&menu, presenter_style()).expect("style");
    for item in items {
        ItemCollection::append(&MenuFlyout::items(&menu), Value::Object((*item).clone()));
    }
    menu
}

// ---- FlyoutPresenterAutomationPeer ----

/// `GetClassNameCore`, `GetAutomationControlTypeCore` and the default `GetChildrenCore`.
#[test]
fn an_open_flyout_is_a_pane_around_its_content() {
    let page = page();
    let (flyout, button) = flyout_with_button("Save");
    page.show(&flyout);

    let pane = page.only_popup_content();
    assert_eq!(pane.type_index(), TypeIndex(TYPE_FLYOUTPRESENTERAUTOMATIONPEER));
    assert_eq!(class_name(&pane), "Flyout");
    assert_eq!(control_type(&pane), "pane");
    let content = children(&pane);
    assert_eq!(names(&content), ["Save"]);
    assert!(owner(&content[0]).ptr_eq(&button));
    assert!(AutomationPeer::get_parent(&content[0]).is_some_and(|parent| parent.ptr_eq(&pane)));
}

/// `GetPatternCore` returns the peer for Invoke. WinUI's class has no `IInvokeProvider` behind
/// it; Uno's hides the flyout, once.
#[test]
fn invoke_hides_the_flyout() {
    let page = page();
    let (flyout, _) = flyout_with_button("Save");
    page.show(&flyout);

    let pane = page.only_popup_content();
    let provider = AutomationPeer::get_pattern(&pane, PATTERN_INVOKE).expect("GetPattern").expect("Invoke");
    assert!(provider.ptr_eq(&pane), "the peer is its own provider");
    let other = AutomationPeer::get_pattern(&pane, PATTERN_ITEM_CONTAINER).expect("GetPattern");
    assert!(other.is_none(), "no other pattern");

    invoke::invoke(&provider).expect("Invoke");
    assert!(!FlyoutBase::is_open(&flyout));
    assert_eq!(invoke::invoke(&provider), Err(AutomationError::ElementNotAvailable), "closed");
}

/// `GetAutomationIdCore`: the presenter's id, its name, then the name of the flyout.
#[test]
fn the_automation_id_of_a_flyout_falls_back_to_its_name() {
    let page = page();
    let (flyout, _) = flyout_with_button("Save");
    page.show(&flyout);
    let pane = page.only_popup_content();
    assert_eq!(automation_id(&pane), "", "no id and no name");

    page.name(&flyout, "SaveFlyout");
    assert_eq!(automation_id(&pane), "SaveFlyout");
    let presenter = owner(&pane);
    set_text(&presenter, PROP_FRAMEWORKELEMENT_NAME, "Presenter");
    assert_eq!(automation_id(&pane), "Presenter");
    set_text(&presenter, PROP_AUTOMATIONPROPERTIES_AUTOMATIONID, "id");
    assert_eq!(automation_id(&pane), "id");
}

/// `CreateInstanceWithOwner`.
#[test]
fn a_flyout_peer_is_for_a_flyout_presenter_only() {
    let presenter = FlyoutPresenter::create();
    let peer = FlyoutPresenterAutomationPeer::create(&presenter).expect("the peer");
    assert_eq!(class_name(&peer), "Flyout");
    assert!(owner(&peer).ptr_eq(&presenter));
    assert_eq!(automation_id(&peer), "", "a presenter without a flyout");
    assert_eq!(invoke::invoke(&peer), Err(AutomationError::ElementNotAvailable));
    assert_eq!(
        FlyoutPresenterAutomationPeer::create(&Button::create()).err(),
        Some(AutomationError::InvalidArgument)
    );
}

// ---- MenuFlyoutPresenterAutomationPeer ----

/// `GetClassNameCore`, `GetAutomationControlTypeCore`, and `OnCreateItemAutomationPeerImpl` in
/// `ItemsControlAutomationPeer::GetChildrenCore`: no peer for a separator or a collapsed item.
#[test]
fn an_open_menu_flyout_is_a_menu_with_its_items() {
    let page = page();
    let toggle = ToggleMenuFlyoutItem::create();
    MenuFlyoutItem::set_text(&toggle, "Wrap").expect("Text");
    let sub = MenuFlyoutSubItem::create();
    MenuFlyoutSubItem::set_text(&sub, "More").expect("Text");
    let hidden = item("Hidden");
    support::set_visibility(&hidden, false);
    let open = item("Open");
    let menu = menu(&[&open, &MenuFlyoutSeparator::create(), &hidden, &toggle, &sub]);
    page.show(&menu);

    let peer = page.only_popup_content();
    assert_eq!(peer.type_index(), TypeIndex(TYPE_MENUFLYOUTPRESENTERAUTOMATIONPEER));
    assert_eq!(class_name(&peer), "MenuFlyout");
    assert_eq!(control_type(&peer), "menu");

    let items = children(&peer);
    assert_eq!(names(&items), ["Open", "Wrap", "More"]);
    for (index, item) in items.iter().enumerate() {
        assert_eq!(control_type(item), "menu item");
        assert_eq!(AutomationPeer::get_position_in_set(item).expect("position"), index as i32 + 1);
        assert_eq!(AutomationPeer::get_size_of_set(item).expect("size"), 3);
        assert!(AutomationPeer::get_parent(item).is_some_and(|parent| parent.ptr_eq(&peer)));
    }
}

/// `ItemsControlAutomationPeer::GetPatternCore`, inherited: ItemContainer, and no Invoke.
#[test]
fn a_menu_finds_its_items_by_name() {
    let page = page();
    let (one, two) = (item("One"), item("Two"));
    let menu = menu(&[&one, &MenuFlyoutSeparator::create(), &two]);
    page.show(&menu);

    let peer = page.only_popup_content();
    assert!(AutomationPeer::get_pattern(&peer, PATTERN_INVOKE).expect("GetPattern").is_none());
    let provider =
        AutomationPeer::get_pattern(&peer, PATTERN_ITEM_CONTAINER).expect("GetPattern").expect("ItemContainer");
    const UIA_NAME_PROPERTY_ID: i64 = 30005;
    let found = item_container::find_item_by_property(&provider, None, UIA_NAME_PROPERTY_ID, "Two")
        .expect("FindItemByProperty")
        .expect("the item");
    assert!(owner(&found).ptr_eq(&two));
}

/// `GetAutomationIdCore`; a sub-menu has the same peer, and the name of the menu it belongs to
/// (`GetParentMenuFlyout`).
#[test]
fn a_sub_menu_is_a_menu_too_and_both_have_the_name_of_the_menu_flyout() {
    let page = page();
    let child = item("Child");
    let sub = MenuFlyoutSubItem::create();
    ItemCollection::append(&MenuFlyoutSubItem::items(&sub), Value::Object(child.clone()));
    let menu = menu(&[&sub]);
    page.show(&menu);
    let peer = page.only_popup_content();
    assert_eq!(automation_id(&peer), "", "no id and no name");
    page.name(&menu, "EditMenu");

    MenuFlyoutSubItem::open(&sub);
    page.root.layout().expect("layout");
    let menus = page.popup_contents();
    assert_eq!(menus.len(), 2, "the menu and its sub-menu");
    for menu in &menus {
        assert_eq!(class_name(menu), "MenuFlyout");
        assert_eq!(control_type(menu), "menu");
        assert_eq!(automation_id(menu), "EditMenu");
    }
    assert!(MenuFlyoutPresenter::is_sub_presenter(&owner(&menus[1])));
    assert_eq!(children(&menus[1]).len(), 1);
    assert!(owner(&children(&menus[1])[0]).ptr_eq(&child));

    set_text(&owner(&menus[0]), PROP_AUTOMATIONPROPERTIES_AUTOMATIONID, "id");
    assert_eq!(automation_id(&menus[0]), "id");
}

/// `CreateInstanceWithOwner`.
#[test]
fn a_menu_peer_is_for_a_menu_flyout_presenter_only() {
    let presenter = MenuFlyoutPresenter::create();
    let peer = MenuFlyoutPresenterAutomationPeer::create(&presenter).expect("the peer");
    assert_eq!(class_name(&peer), "MenuFlyout");
    assert!(owner(&peer).ptr_eq(&presenter));
    assert_eq!(automation_id(&peer), "", "a presenter without a menu");
    assert!(children(&peer).is_empty(), "no template yet");
    assert_eq!(
        MenuFlyoutPresenterAutomationPeer::create(&FlyoutPresenter::create()).err(),
        Some(AutomationError::InvalidArgument)
    );
}

// ---- both ----

/// T-11-25. The flyout keeps its presenter for the next open, as in WinUI, so the peer lives as
/// long as the flyout; but a client no longer reaches it, and it has nothing in it to act on.
#[test]
fn after_a_light_dismiss_close_the_peer_is_out_of_the_tree_and_dies_with_the_flyout() {
    let page = page();
    let one = item("One");
    let (flyout, button) = flyout_with_button("Save");
    for (flyout, class) in [(flyout, "Flyout"), (menu(&[&one]), "MenuFlyout")] {
        page.show(&flyout);
        let peer = page.only_popup_content();
        assert_eq!(class_name(&peer), class);

        page.press_outside();
        assert!(!FlyoutBase::is_open(&flyout), "{class}: light dismiss");
        assert!(page.popup_contents().is_empty(), "{class}: still in the tree");
        assert!(AutomationPeer::is_offscreen(&peer).expect("IsOffscreen"), "{class}");
        if class == "MenuFlyout" {
            assert!(children(&peer).is_empty(), "the items of a closed menu");
        }

        page.show(&flyout);
        assert!(page.only_popup_content().ptr_eq(&peer), "{class}: the same peer after a reopen");
        page.press_outside();
        page.root.pump();
        drop(flyout);
        let gone = Err(AutomationError::ElementNotAvailable);
        assert_eq!(AutomationPeer::get_automation_id(&peer), gone, "{class}");
        assert_eq!(AutomationPeer::get_name(&peer), gone, "{class}");
        assert!(AutomationPeer::get_children(&peer).is_err(), "{class}");
        assert!(invoke::invoke(&peer).is_err(), "{class}");
    }
    drop(button);
}

/// The constructors need an owner, so the types are not activatable by name, like
/// `ButtonAutomationPeer`.
#[test]
fn a_peer_needs_an_owner() {
    for name in ["ButtonAutomationPeer", "FlyoutPresenterAutomationPeer", "MenuFlyoutPresenterAutomationPeer"] {
        let result = activate(&format!("Microsoft.UI.Xaml.Automation.Peers.{name}"));
        assert_eq!(result.err(), Some(ActivationError::NotActivatable), "{name}");
    }
}
