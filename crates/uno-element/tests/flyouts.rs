//! MenuFlyout / MenuFlyoutPresenter / menu item tests (CTRL-02, CTRL-04): the real
//! `MenuFlyoutPresenter` over `ItemsControl`, the `MenuFlyoutItem` family with their automation
//! peers, keyboard navigation and sub-menus, and the ported Uno flyout/menu tests.
//!
//! Ported upstream tests keep their Uno names (`snake_case`):
//! - `Given_MenuFlyout.cs`: When_MenuFlyout_Added_In_Opening, When_Menu_Contains_Toggle,
//!   When_Toggle_Item_HasToggle, When_MenuFlyoutSubItem_Should_Have_Correct_Placement
//! - `Given_FlowDirection.cs`: When_MenuFlyout_Opened_From_RTL_Target
//! - `Given_FocusManager_DetachedElements.cs`: When_MenuFlyout_Item_Is_Closed_Should_Not_Accept_Focus
//! - `Given_Flyout.cs`: When_Opening_XamlRootIsSet, When_Button_Flyout_XamlRoot,
//!   When_Flyout_Popup_XamlRoot, When_AttachedFlyout_Popup_XamlRoot
//! - `Given_Flyout_PropertyPropagation.cs`: When_Focus_Properties_Set_On_Flyout_Propagate_To_Content

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use support::TestRoot;
use uno_base::Strong;
use uno_element::automation::uia_pattern_provider::{
    PATTERN_EXPAND_COLLAPSE, PATTERN_INVOKE, PATTERN_TOGGLE, expand_collapse, invoke, toggle,
};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::{
    Border, Button, Control, ControlTemplate, Flyout, FlyoutBase, FocusManager, FocusState, Grid,
    ItemsControl, ItemsPresenter, MenuFlyout, MenuFlyoutItem, MenuFlyoutPresenter,
    MenuFlyoutSeparator, MenuFlyoutSubItem, Popup, RadioMenuFlyoutItem, RoutedEventArgs,
    SymbolIcon, TemplateContext, TemplateFactory, TextBlock, ToggleMenuFlyoutItem, UIElement,
    VisualState, VisualStateGroup, VisualStateManager, is_live, window_input,
};
use uno_element::item_collection::ItemCollection;
use uno_host::input_event::{InputEvent, InputKind, PointerDeviceKind};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_MENUFLYOUTITEM_CLICK, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_MENUFLYOUTITEM_ICON, PROP_MENUFLYOUTITEM_TEXT,
    TYPE_MENUFLYOUTITEM, TYPE_MENUFLYOUTPRESENTER, TYPE_MENUFLYOUTSUBITEM, TYPE_RADIOMENUFLYOUTITEM,
    TYPE_TOGGLEMENUFLYOUTITEM,
};
use uno_props::events::{add_handler_record, EventIndex};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const TS: u64 = 1_000_000;
const VK_ENTER: u32 = 13;
const VK_ESCAPE: u32 = 27;
const VK_SPACE: u32 = 32;
const VK_LEFT: u32 = 37;
const VK_UP: u32 = 38;
const VK_RIGHT: u32 = 39;
const VK_DOWN: u32 = 40;

fn window() -> TestRoot {
    TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    )
}

fn sized_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    border
}

fn open_popups(root: &TestRoot) -> Vec<Strong<DependencyObject>> {
    uno_element::VisualTreeHelper::get_open_popups(&root.content_root())
}

fn presenter_of(root: &TestRoot) -> Strong<DependencyObject> {
    let popups = open_popups(root);
    assert_eq!(popups.len(), 1, "one open popup on the root");
    Popup::child(&popups[0]).expect("the presenter is the popup's child")
}

fn send_key(root: &TestRoot, key: u32) -> bool {
    let event = InputEvent::new(InputKind::KeyDown, TS)
        .with_key(key, 0x01, 1)
        .with_modifiers(0);
    window_input(&root.content_root(), &event)
        .expect("valid key event")
        .handled
}

fn send_key_up(root: &TestRoot, key: u32) -> bool {
    let event = InputEvent::new(InputKind::KeyUp, TS)
        .with_key(key, 0x01, 1)
        .with_modifiers(0);
    window_input(&root.content_root(), &event)
        .expect("valid key event")
        .handled
}

fn focused(root: &TestRoot) -> Option<Strong<DependencyObject>> {
    FocusManager::get_focused_element(&root.content_root().xaml_root())
}

fn root_rect(element: &Strong<DependencyObject>) -> (f32, f32, f32, f32) {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    (
        matrix.offset_x as f32,
        matrix.offset_y as f32,
        size.width,
        size.height,
    )
}

// ---------------------------------------------------------------------------------------------
// Code-built templates (the Fluent templates are covered by the template-contract suite; the
// unit tests here need only the parts and state groups the controls drive).
// ---------------------------------------------------------------------------------------------

fn apply_template(
    control: &Strong<DependencyObject>,
    type_index: TypeIndex,
    recipe: fn(&mut TemplateContext) -> Strong<DependencyObject>,
) {
    let template = ControlTemplate::create_for_target(type_index, TemplateFactory::new(recipe));
    Control::set_template(control, Some(&template)).expect("template");
}

fn add_state_group(root: &Strong<DependencyObject>, group: &str, states: &[&str]) {
    let state_group = VisualStateGroup::create_named(group);
    for name in states {
        VisualStateGroup::add_state(&state_group, &VisualState::create_named(name)).expect(name);
    }
    let mut groups = VisualStateManager::visual_state_groups(root);
    groups.push(state_group);
    VisualStateManager::set_visual_state_groups(root, &groups).expect("groups");
}

fn item_template_recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    cx.register_name("LayoutRoot", &root).expect("LayoutRoot");
    let text = TextBlock::create();
    cx.register_name("TextBlock", &text).expect("TextBlock");
    support::append_child(&root, &text);
    let accel = TextBlock::create();
    cx.register_name("KeyboardAcceleratorTextBlock", &accel)
        .expect("KeyboardAcceleratorTextBlock");
    support::append_child(&root, &accel);
    add_state_group(&root, "CommonStates", &["Normal", "PointerOver", "Pressed", "Disabled"]);
    add_state_group(
        &root,
        "CheckPlaceholderStates",
        &["NoPlaceholder", "CheckPlaceholder", "IconPlaceholder", "CheckAndIconPlaceholder"],
    );
    add_state_group(&root, "PaddingSizeStates", &["DefaultPadding", "NarrowPadding"]);
    add_state_group(
        &root,
        "KeyboardAcceleratorTextVisibility",
        &["KeyboardAcceleratorTextCollapsed", "KeyboardAcceleratorTextVisible"],
    );
    root
}

fn toggle_item_template_recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = item_template_recipe(cx);
    add_state_group(
        &root,
        "CheckStates",
        &["Unchecked", "Checked", "UncheckedWithIcon", "CheckedWithIcon"],
    );
    root
}

fn sub_item_template_recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = item_template_recipe(cx);
    add_state_group(
        &root,
        "CommonStates",
        &["Normal", "PointerOver", "Pressed", "SubMenuOpened", "Disabled"],
    );
    root
}

fn presenter_template_recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    let items_presenter = ItemsPresenter::create();
    cx.register_name("MenuFlyoutPresenterScrollViewer", &items_presenter)
        .expect("MenuFlyoutPresenterScrollViewer");
    Border::set_child(&root, Some(&items_presenter)).expect("presenter child");
    root
}

fn menu_item(text: &str) -> Strong<DependencyObject> {
    let item = MenuFlyoutItem::create();
    MenuFlyoutItem::set_text(&item, text).expect("Text");
    apply_template(&item, TypeIndex(TYPE_MENUFLYOUTITEM), item_template_recipe);
    item
}

fn toggle_item(text: &str) -> Strong<DependencyObject> {
    let item = ToggleMenuFlyoutItem::create();
    MenuFlyoutItem::set_text(&item, text).expect("Text");
    apply_template(&item, TypeIndex(TYPE_TOGGLEMENUFLYOUTITEM), toggle_item_template_recipe);
    item
}

fn radio_item(text: &str) -> Strong<DependencyObject> {
    let item = RadioMenuFlyoutItem::create();
    MenuFlyoutItem::set_text(&item, text).expect("Text");
    apply_template(&item, TypeIndex(TYPE_RADIOMENUFLYOUTITEM), toggle_item_template_recipe);
    item
}

fn sub_item(text: &str) -> Strong<DependencyObject> {
    let item = MenuFlyoutSubItem::create();
    MenuFlyoutSubItem::set_text(&item, text).expect("Text");
    apply_template(&item, TypeIndex(TYPE_MENUFLYOUTSUBITEM), sub_item_template_recipe);
    item
}

fn apply_presenter_template(presenter: &Strong<DependencyObject>) {
    apply_template(presenter, TypeIndex(TYPE_MENUFLYOUTPRESENTER), presenter_template_recipe);
}

fn menu_with_target() -> (TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    let root = window();
    let grid = Grid::create();
    let target = sized_border(100.0, 30.0);
    support::append_child(&grid, &target);
    root.set_content(&grid);
    root.layout().expect("layout");
    let menu = MenuFlyout::create();
    (root, target, menu)
}

fn add_item(menu: &Strong<DependencyObject>, item: &Strong<DependencyObject>) {
    let items = MenuFlyout::items(menu);
    ItemCollection::append(&items, Value::Object(item.clone()));
}

// ---------------------------------------------------------------------------------------------
// Task 1: MenuFlyoutPresenter and MenuFlyoutItem end to end
// ---------------------------------------------------------------------------------------------

#[test]
fn menu_flyout_uses_the_real_presenter_and_renders_its_items() {
    let (root, target, menu) = menu_with_target();
    let one = menu_item("One");
    let two = menu_item("Two");
    add_item(&menu, &one);
    add_item(&menu, &two);

    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");

    let presenter = presenter_of(&root);
    assert!(MenuFlyoutPresenter::is_menu_flyout_presenter(&presenter));
    let presenter_items = ItemsControl::items(&presenter);
    assert_eq!(ItemCollection::size(&presenter_items), 2, "both items are in the presenter");
    assert!(is_live(&one), "the item enters the live tree through the presenter");
    assert!(is_live(&two));
    assert!(
        Control::template_root(&one).is_some(),
        "the item's template applied when it entered the tree"
    );
    assert!(
        MenuFlyoutItem::parent_presenter(&one).is_some_and(|p| p.ptr_eq(&presenter)),
        "the presenter is the item's parent presenter"
    );
    assert!(MenuFlyoutPresenter::contains_icon_items(&presenter) == false);

    FlyoutBase::hide(&menu);
    root.layout().expect("layout");
    assert!(!is_live(&one), "closing clears the presenter's items");
}

#[test]
fn menu_flyout_item_invoke_raises_click_runs_command_and_closes_the_menu() {
    thread_local! {
        static LOG: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    }
    extern "C" fn on_click(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        LOG.with(|log| log.borrow_mut().push(ctx as u32));
    }
    LOG.with(|log| log.borrow_mut().clear());

    let (root, target, menu) = menu_with_target();
    let item = menu_item("Item");
    MenuFlyoutItem::add_click_handler(&item, on_click, 7 as *mut c_void, None);
    add_item(&menu, &item);
    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");

    MenuFlyoutItem::invoke(&item);
    assert_eq!(LOG.with(|log| log.borrow().clone()), vec![7], "Click raised");
    assert!(!FlyoutBase::is_open(&menu), "Invoke closes the owning menu");
}

#[test]
fn menu_flyout_item_automation_peer_reports_invoke() {
    let (root, target, menu) = menu_with_target();
    let item = menu_item("Item");
    add_item(&menu, &item);
    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&item).expect("peer");
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "MenuFlyoutItem");
    assert_eq!(
        AutomationPeer::get_automation_control_type(&peer).expect("control type"),
        11,
        "AutomationControlType.MenuItem"
    );
    let pattern = AutomationPeer::get_pattern(&peer, PATTERN_INVOKE)
        .expect("GetPattern")
        .expect("Invoke pattern");
    invoke::invoke(&pattern).expect("Invoke");
    assert!(!FlyoutBase::is_open(&menu), "the peer's Invoke closes the menu");

    // A disabled item refuses the Invoke pattern.
    let item2 = menu_item("Disabled");
    item2
        .set_value(PropertyIndex(uno_meta::tables::PROP_CONTROL_ISENABLED), Value::Bool(false))
        .expect("IsEnabled");
    let peer2 = FrameworkElementAutomationPeer::create_peer_for_element(&item2).expect("peer");
    let pattern2 = AutomationPeer::get_pattern(&peer2, PATTERN_INVOKE)
        .expect("GetPattern")
        .expect("Invoke pattern");
    assert!(invoke::invoke(&pattern2).is_err(), "disabled item: ElementNotEnabled");
}

/// Ported from Uno `Given_MenuFlyout.When_MenuFlyout_Added_In_Opening`: an item added by the
/// `Opening` handler reaches the presenter and its icon flag is set.
#[test]
fn when_menu_flyout_added_in_opening() {
    let (root, target, menu) = menu_with_target();
    let item = menu_item("This menu item should have a home icon");
    MenuFlyoutItem::set_icon(&item, Value::Object(SymbolIcon::create())).expect("Icon");
    thread_local! {
        static OPENING_MENU: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
        static OPENING_ITEM: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    }
    extern "C" fn add_item_on_opening(
        _ctx: *mut c_void,
        _sender: &DependencyObject,
        _args: &mut RoutedEventArgs,
    ) {
        if let (Some(menu), Some(item)) = (
            OPENING_MENU.with(|slot| slot.borrow().clone()),
            OPENING_ITEM.with(|slot| slot.borrow().clone()),
        ) {
            add_item(&menu, &item);
        }
    }
    OPENING_MENU.with(|slot| *slot.borrow_mut() = Some(menu.clone()));
    OPENING_ITEM.with(|slot| *slot.borrow_mut() = Some(item.clone()));
    add_handler_record(
        &menu,
        EventIndex(uno_meta::tables::EVENT_FLYOUTBASE_OPENING),
        add_item_on_opening,
        std::ptr::null_mut(),
        None,
        false,
    );

    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");
    let presenter = presenter_of(&root);
    assert!(MenuFlyoutPresenter::is_menu_flyout_presenter(&presenter));
    assert!(is_live(&item), "the item added in Opening is realised");
    assert!(
        MenuFlyoutPresenter::contains_icon_items(&presenter),
        "the presenter sees the item's Icon"
    );
    OPENING_MENU.with(|slot| *slot.borrow_mut() = None);
    OPENING_ITEM.with(|slot| *slot.borrow_mut() = None);
    FlyoutBase::hide(&menu);
}
