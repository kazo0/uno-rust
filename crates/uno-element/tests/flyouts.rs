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
use uno_element::automation::uia_pattern_provider::{PATTERN_INVOKE, PATTERN_TOGGLE, invoke, toggle};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::{
    Border, Button, ButtonBase, Control, ControlTemplate, Flyout, FlyoutBase, FocusManager, FocusState, Grid,
    ItemsControl, ItemsPresenter, MenuFlyout, MenuFlyoutItem, MenuFlyoutItemBase,
    MenuFlyoutPresenter, MenuFlyoutSeparator, MenuFlyoutSubItem, Popup, RadioMenuFlyoutItem,
    RoutedEventArgs, SymbolIcon, TemplateContext, TemplateFactory, TextBlock, ToggleMenuFlyoutItem,
    UIElement, VisualState, VisualStateGroup, VisualStateManager, is_live, window_input,
};
use uno_element::item_collection::ItemCollection;
use uno_host::input_event::{InputEvent, InputKind};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_CONTROL_TEMPLATE, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_MENUFLYOUTITEM,
    TYPE_MENUFLYOUTSUBITEM, TYPE_RADIOMENUFLYOUTITEM, TYPE_TOGGLEMENUFLYOUTITEM,
};
use uno_props::events::{add_handler_record, EventIndex};
use uno_props::{DependencyObject, Value};
use uno_styling::{ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style};
use uno_types::SizeF;

const TS: u64 = 1_000_000;
const VK_ESCAPE: u32 = 27;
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
    assert!(!MenuFlyoutPresenter::contains_icon_items(&presenter));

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

// ---------------------------------------------------------------------------------------------
// Task 2: ToggleMenuFlyoutItem, RadioMenuFlyoutItem, MenuFlyoutSubItem, MenuFlyoutSeparator
// ---------------------------------------------------------------------------------------------

#[test]
fn toggle_menu_flyout_item_toggles_checked_and_reports_the_toggle_pattern() {
    let (root, target, menu) = menu_with_target();
    let item = toggle_item("Toggle!");
    add_item(&menu, &item);
    assert!(MenuFlyoutItemBase::has_toggle(&item), "a toggle item reserves the check column");
    assert!(!ToggleMenuFlyoutItem::is_checked(&item));

    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&item).expect("peer");
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "ToggleMenuFlyoutItem");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer).expect("type"), 11);
    let pattern = AutomationPeer::get_pattern(&peer, PATTERN_TOGGLE)
        .expect("GetPattern")
        .expect("Toggle pattern");
    assert_eq!(toggle::toggle_state(&pattern).expect("state"), 0, "Off");

    toggle::toggle(&pattern).expect("Toggle");
    assert!(ToggleMenuFlyoutItem::is_checked(&item), "Toggle checks the item");
    assert_eq!(toggle::toggle_state(&pattern).expect("state"), 1, "On");
    assert!(!FlyoutBase::is_open(&menu), "Invoke closes the menu");
}

#[test]
fn radio_menu_flyout_item_checks_exclusively_within_a_group() {
    let first = radio_item("First");
    let second = radio_item("Second");
    let other = radio_item("Other");
    RadioMenuFlyoutItem::set_group_name(&first, "g").expect("GroupName");
    RadioMenuFlyoutItem::set_group_name(&second, "g").expect("GroupName");
    RadioMenuFlyoutItem::set_group_name(&other, "other").expect("GroupName");
    assert!(MenuFlyoutItemBase::has_toggle(&first), "a radio item reserves the check column");

    RadioMenuFlyoutItem::set_is_checked(&first, true).expect("IsChecked");
    assert!(RadioMenuFlyoutItem::is_checked(&first));
    assert!(!RadioMenuFlyoutItem::is_checked(&second));

    RadioMenuFlyoutItem::set_is_checked(&other, true).expect("IsChecked");
    MenuFlyoutItem::invoke(&second);
    assert!(RadioMenuFlyoutItem::is_checked(&second));
    assert!(!RadioMenuFlyoutItem::is_checked(&first), "the group's previous item is unchecked");
    assert!(RadioMenuFlyoutItem::is_checked(&other), "another group is unaffected");

    MenuFlyoutItem::invoke(&second);
    assert!(RadioMenuFlyoutItem::is_checked(&second), "invoking a checked radio item keeps it checked");

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&second).expect("peer");
    let pattern = AutomationPeer::get_pattern(&peer, PATTERN_TOGGLE)
        .expect("GetPattern")
        .expect("Toggle pattern");
    assert_eq!(toggle::toggle_state(&pattern).expect("state"), 1, "On");
}

#[test]
fn menu_flyout_sub_item_opens_a_nested_presenter_and_closes_on_escape() {
    let (root, target, menu) = menu_with_target();
    let sub = sub_item("Open submenu");
    let child = menu_item("First item");
    let child_items = MenuFlyoutSubItem::items(&sub);
    ItemCollection::append(&child_items, Value::Object(child.clone()));
    add_item(&menu, &sub);

    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(!MenuFlyoutSubItem::is_open(&sub));

    MenuFlyoutSubItem::open(&sub);
    root.layout().expect("layout");
    assert!(MenuFlyoutSubItem::is_open(&sub), "the sub-menu is open");
    let sub_presenter = MenuFlyoutSubItem::presenter(&sub).expect("sub presenter");
    assert!(MenuFlyoutPresenter::is_sub_presenter(&sub_presenter));
    assert!(is_live(&child), "the sub-menu's item is realised in the nested presenter");
    let nested_items = ItemsControl::items(&sub_presenter);
    assert_eq!(ItemCollection::size(&nested_items), 1);
    let (sx, sy, sw, sh) = root_rect(&sub_presenter);
    let (ix, iy, iw, _ih) = root_rect(&sub);
    let fits_right = (sx - (ix + iw)).abs() < 0.5;
    let flipped_left = (sx - (ix - sw)).abs() < 0.5;
    assert!(
        fits_right || flipped_left,
        "the sub presenter ({sx},{sy},{sw},{sh}) sits beside the sub item ({ix},{iy},{iw})"
    );
    assert!((sy - iy).abs() < 0.5, "the sub presenter aligns with the item's top");

    // Escape closes the sub-menu (the nested item does not handle Escape; the sub presenter does).
    let handled = send_key(&root, VK_ESCAPE);
    assert!(handled);
    assert!(!MenuFlyoutSubItem::is_open(&sub), "Escape closes the sub-menu");
    assert!(FlyoutBase::is_open(&menu), "the top-level menu stays open");
}

#[test]
fn menu_flyout_sub_item_keyboard_right_opens_and_left_closes() {
    let (root, target, menu) = menu_with_target();
    let sub = sub_item("Open submenu");
    let child = menu_item("First item");
    let child_items = MenuFlyoutSubItem::items(&sub);
    ItemCollection::append(&child_items, Value::Object(child.clone()));
    add_item(&menu, &sub);

    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(focused(&root).is_some_and(|element| element.ptr_eq(&sub)), "focus starts on the sub item");

    assert!(send_key(&root, VK_RIGHT));
    root.layout().expect("layout");
    assert!(MenuFlyoutSubItem::is_open(&sub), "Right opens the sub-menu");
    assert!(focused(&root).is_some_and(|element| element.ptr_eq(&child)), "focus moves into the sub-menu");

    assert!(send_key(&root, VK_LEFT));
    root.layout().expect("layout");
    assert!(!MenuFlyoutSubItem::is_open(&sub), "Left closes the sub-menu");
    assert!(focused(&root).is_some_and(|element| element.ptr_eq(&sub)), "focus returns to the sub item");
}

#[test]
fn menu_flyout_presenter_keyboard_up_down_wraps_focus_and_skips_separators() {
    let (root, target, menu) = menu_with_target();
    let one = menu_item("One");
    let separator = MenuFlyoutSeparator::create();
    apply_template(
        &separator,
        TypeIndex(uno_meta::tables::TYPE_MENUFLYOUTSEPARATOR),
        presenter_template_recipe,
    );
    let two = menu_item("Two");
    add_item(&menu, &one);
    add_item(&menu, &separator);
    add_item(&menu, &two);

    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");
    assert!(is_live(&separator));
    assert!(Control::template_root(&separator).is_some(), "the separator's template applied");
    assert!(focused(&root).is_some_and(|element| element.ptr_eq(&one)), "focus starts on the first item");

    assert!(send_key(&root, VK_DOWN));
    assert!(focused(&root).is_some_and(|element| element.ptr_eq(&two)), "Down skips the separator");
    assert!(send_key(&root, VK_DOWN));
    assert!(focused(&root).is_some_and(|element| element.ptr_eq(&one)), "Down wraps to the first item");
    assert!(send_key(&root, VK_UP));
    assert!(focused(&root).is_some_and(|element| element.ptr_eq(&two)), "Up wraps to the last item");
    assert!(send_key(&root, VK_UP));
    assert!(focused(&root).is_some_and(|element| element.ptr_eq(&one)), "Up skips the separator");
}

/// Ported from Uno `Given_MenuFlyout.When_Menu_Contains_Toggle`: the presenter reports whether
/// any item reserves the check column as toggle items are added and removed.
#[test]
fn when_menu_contains_toggle() {
    let (root, target, menu) = menu_with_target();
    add_item(&menu, &menu_item("Text"));
    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");
    let presenter = presenter_of(&root);
    assert!(!MenuFlyoutPresenter::contains_toggle_items(&presenter));
    FlyoutBase::hide(&menu);

    let toggle = toggle_item("Toggle!");
    add_item(&menu, &toggle);
    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");
    let presenter = presenter_of(&root);
    assert!(MenuFlyoutPresenter::contains_toggle_items(&presenter));
    FlyoutBase::hide(&menu);

    let items = MenuFlyout::items(&menu);
    assert!(ItemCollection::remove(&items, &Value::Object(toggle)));
    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");
    let presenter = presenter_of(&root);
    assert!(!MenuFlyoutPresenter::contains_toggle_items(&presenter));
    FlyoutBase::hide(&menu);
}

/// Ported from Uno `Given_MenuFlyout.When_Toggle_Item_HasToggle`.
#[test]
fn when_toggle_item_has_toggle() {
    let item = ToggleMenuFlyoutItem::create();
    assert!(MenuFlyoutItemBase::has_toggle(&item));
    assert!(!MenuFlyoutItemBase::has_toggle(&MenuFlyoutItem::create()));
    assert!(MenuFlyoutItemBase::has_toggle(&RadioMenuFlyoutItem::create()));
}

/// Ported from Uno `Given_MenuFlyout.When_MenuFlyoutSubItem_Should_Have_Correct_Placement`:
/// a sub-menu at the right edge opens on its item's left.
#[test]
fn when_menu_flyout_sub_item_should_have_correct_placement() {
    let root = window();
    let grid = Grid::create();
    let target = sized_border(100.0, 30.0);
    // The target sits at the right edge: the sub-menu does not fit on its right.
    support::set_thickness(
        &target,
        uno_meta::tables::PROP_FRAMEWORKELEMENT_MARGIN,
        uno_types::Thickness { left: 300.0, top: 20.0, right: 0.0, bottom: 0.0 },
    );
    support::append_child(&grid, &target);
    root.set_content(&grid);
    root.layout().expect("layout");

    let menu = MenuFlyout::create();
    let sub = sub_item("Open submenu");
    let sub_sub = sub_item("First item");
    let sub_items = MenuFlyoutSubItem::items(&sub);
    ItemCollection::append(&sub_items, Value::Object(sub_sub.clone()));
    add_item(&menu, &sub);

    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");
    MenuFlyoutSubItem::open(&sub);
    root.layout().expect("layout");

    let (sx, _sy, sw, _sh) = root_rect(&sub);
    let (cx, _cy, cw, _ch) = root_rect(&sub_sub);
    let difference = (sx - (cx + cw)).abs();
    assert!(
        difference <= 5.0,
        "sub item x {sx} (width {sw}) and sub-sub item right {} differ by {difference}",
        cx + cw
    );
    MenuFlyoutSubItem::close(&sub);
    FlyoutBase::hide(&menu);
}

/// A menu shown at a point in a 400x300 window.
fn menu_at(
    x: f32,
    y: f32,
    item: &Strong<DependencyObject>,
) -> (TestRoot, Strong<DependencyObject>) {
    let (root, target, menu) = menu_with_target();
    add_item(&menu, item);
    MenuFlyout::show_at_point(&menu, &target, uno_types::PointF { x, y }).expect("ShowAt");
    root.layout().expect("layout");
    (root, menu)
}

/// Default styles that give an item its template, and with it its size, once it is live.
fn install_sized_item_styles() {
    fn recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = item_template_recipe(cx);
        support::set_f64(&root, PROP_FRAMEWORKELEMENT_WIDTH, 90.0);
        support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
        root
    }
    for item_type in [TYPE_MENUFLYOUTITEM, TYPE_MENUFLYOUTSUBITEM].map(TypeIndex) {
        let template = ControlTemplate::create_for_target(item_type, TemplateFactory::new(recipe));
        let style = Style::create_for_target(item_type);
        let setter = Setter::create_with(
            PropertyIndex(PROP_CONTROL_TEMPLATE),
            Value::Object(template),
        );
        SetterBaseCollection::add(&Style::setters(&style), &setter).expect("add setter");
        ResourceDictionary::insert(
            &uno_styling::framework_generic(),
            ResourceKey::type_key(item_type),
            Value::Object(style),
        );
    }
}

fn append(sub: &Strong<DependencyObject>, item: &Strong<DependencyObject>) {
    ItemCollection::append(&MenuFlyoutSubItem::items(sub), Value::Object(item.clone()));
}

/// The sub-menu lies inside the window, beside its item.
fn assert_sub_menu_beside(sub: &Strong<DependencyObject>, height: f32, label: &str) {
    let (x, y, w, h) = root_rect(&MenuFlyoutSubItem::presenter(sub).expect("sub presenter"));
    let (ix, _, iw, _) = root_rect(sub);
    assert_eq!((w, h), (90.0, height), "{label}: size");
    assert!(
        x >= 0.0 && y >= 0.0 && x + w <= 400.0 && y + h <= 300.0,
        "{label}: ({x}, {y}, {w}, {h}) is outside the window"
    );
    assert!(x + w <= ix || ix + iw <= x, "{label}: ({x}, {w}) covers the item ({ix}, {iw})");
}

#[test]
fn first_sub_menu_open_near_an_edge_lies_inside_the_window_beside_its_item() {
    install_sized_item_styles();
    for (x, y) in [(300.0, 20.0), (300.0, 250.0), (0.0, 250.0), (220.0, 100.0)] {
        let sub = MenuFlyoutSubItem::create();
        append(&sub, &MenuFlyoutItem::create());
        append(&sub, &MenuFlyoutItem::create());
        let (root, _menu) = menu_at(x, y, &sub);
        let mut opens = Vec::new();
        for open in ["first", "second"] {
            MenuFlyoutSubItem::open(&sub);
            root.layout().expect("layout");
            assert_sub_menu_beside(&sub, 80.0, &format!("{open} open at ({x}, {y})"));
            opens.push(root_rect(&MenuFlyoutSubItem::presenter(&sub).expect("presenter")));
            MenuFlyoutSubItem::close(&sub);
            root.layout().expect("layout");
        }
        assert_eq!(opens[0], opens[1]);
    }
}

#[test]
fn an_item_added_to_an_open_sub_menu_places_it_again() {
    install_sized_item_styles();
    // One level, then a sub-menu of a sub-menu.
    for nested in [false, true] {
        let inner = MenuFlyoutSubItem::create();
        append(&inner, &MenuFlyoutItem::create());
        let outer = if nested {
            let outer = MenuFlyoutSubItem::create();
            append(&outer, &inner);
            outer
        } else {
            inner.clone()
        };
        let (root, menu) = menu_at(300.0, 250.0, &outer);
        MenuFlyoutSubItem::open(&outer);
        root.layout().expect("layout");
        if nested {
            MenuFlyoutSubItem::open(&inner);
            root.layout().expect("layout");
        }
        assert_sub_menu_beside(&inner, 40.0, "one item");
        append(&inner, &MenuFlyoutItem::create());
        root.layout().expect("layout");
        assert_sub_menu_beside(&inner, 80.0, "two items");
        assert_sub_menu_beside(&outer, if nested { 40.0 } else { 80.0 }, "the outer sub-menu");

        // Closed, it does not come back by itself.
        FlyoutBase::hide(&menu);
        append(&inner, &MenuFlyoutItem::create());
        root.layout().expect("layout");
        assert!(open_popups(&root).is_empty());
    }
}

// ---------------------------------------------------------------------------------------------
// Task 3: Flyout/MenuFlyout placement and property propagation, XamlRoot, ported rows
// ---------------------------------------------------------------------------------------------

/// Ported from Uno `Given_FlowDirection.When_MenuFlyout_Opened_From_RTL_Target`: the target's
/// RightToLeft flow direction reaches the presenter and the item.
#[test]
fn when_menu_flyout_opened_from_rtl_target() {
    let (root, target, menu) = menu_with_target();
    support::set_enum(
        &target,
        uno_meta::tables::PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
        1,
    );
    let item = menu_item("Item");
    add_item(&menu, &item);

    FlyoutBase::show_at(&menu, &target).expect("ShowAt");
    root.layout().expect("layout");

    let presenter = presenter_of(&root);
    assert_eq!(
        presenter.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
        Value::Enum(1),
        "the presenter forwards the target's RightToLeft flow direction"
    );
    assert_eq!(
        item.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
        Value::Enum(1),
        "the item inherits the presenter's RightToLeft flow direction"
    );
    FlyoutBase::hide(&menu);
}

/// Ported from Uno `Given_FocusManager_DetachedElements.When_MenuFlyout_Item_Is_Closed_Should_Not_Accept_Focus`:
/// after the menu closes the item is out of the live tree and cannot take focus.
#[test]
fn when_menu_flyout_item_is_closed_should_not_accept_focus() {
    let root = window();
    let grid = Grid::create();
    let owner = Button::create();
    support::set_f64(&owner, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&owner, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    support::append_child(&grid, &owner);
    root.set_content(&grid);
    root.layout().expect("layout");

    let menu = MenuFlyout::create();
    let item = menu_item("Item");
    add_item(&menu, &item);
    FlyoutBase::show_at(&menu, &owner).expect("ShowAt");
    root.layout().expect("layout");
    assert!(is_live(&item));

    FlyoutBase::hide(&menu);
    root.layout().expect("layout");
    assert!(!is_live(&item), "closing detaches the item from the live tree");
    assert!(uno_element::focus_manager::focus_element(
        &owner,
        FocusState::Programmatic
    ));
    assert!(!UIElement::focus(&item, FocusState::Programmatic));
    assert!(
        focused(&root).is_some_and(|element| element.ptr_eq(&owner)),
        "focus stays on the owner"
    );
}

/// Ported from Uno `Given_Flyout.When_Opening_XamlRootIsSet`: the flyout's `XamlRoot` is the
/// placement target's before `Opening` is raised.
#[test]
fn when_opening_xaml_root_is_set() {
    let root = window();
    let grid = Grid::create();
    let host = Button::create();
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    support::append_child(&grid, &host);
    root.set_content(&grid);
    root.layout().expect("layout");

    let flyout = Flyout::create();
    let flyout_slot = flyout.clone();
    thread_local! {
        static CAPTURED_XAML_ROOT: RefCell<Option<uno_element::xaml_root::XamlRoot>> = const { RefCell::new(None) };
    }
    CAPTURED_XAML_ROOT.with(|slot| *slot.borrow_mut() = None);
    extern "C" fn capture_opening_xaml_root(
        _ctx: *mut c_void,
        sender: &DependencyObject,
        _args: &mut RoutedEventArgs,
    ) {
        CAPTURED_XAML_ROOT.with(|slot| *slot.borrow_mut() = FlyoutBase::xaml_root(sender));
    }
    add_handler_record(
        &flyout_slot,
        EventIndex(uno_meta::tables::EVENT_FLYOUTBASE_OPENING),
        capture_opening_xaml_root,
        std::ptr::null_mut(),
        None,
        false,
    );

    FlyoutBase::show_at(&flyout, &host).expect("ShowAt");
    let captured = CAPTURED_XAML_ROOT.with(|slot| slot.borrow().clone());
    let host_root = UIElement::xaml_root(&host).expect("host is in a root");
    assert!(captured == Some(host_root), "Opening sees the target's XamlRoot");
    FlyoutBase::hide(&flyout);
}

/// Ported from Uno `Given_Flyout.When_Button_Flyout_XamlRoot`: a `Button.Flyout` resolves the
/// button's `XamlRoot` before it is shown.
#[test]
fn when_button_flyout_xaml_root() {
    let root = window();
    let grid = Grid::create();
    let host = Button::create();
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    support::append_child(&grid, &host);
    root.set_content(&grid);
    root.layout().expect("layout");

    let flyout = Flyout::create();
    host.set_value(PropertyIndex(uno_meta::tables::PROP_BUTTON_FLYOUT), Value::Object(flyout.clone()))
        .expect("Button.Flyout");
    assert!(
        FlyoutBase::xaml_root(&flyout) == UIElement::xaml_root(&host),
        "the Button.Flyout owner's XamlRoot"
    );
}

/// Ported from Uno `Given_Flyout.When_Flyout_Popup_XamlRoot`: the flyout, its popup and the
/// popup's child all report the target's `XamlRoot` while open.
#[test]
fn when_flyout_popup_xaml_root() {
    let root = window();
    let grid = Grid::create();
    let host = Button::create();
    support::append_child(&grid, &host);
    root.set_content(&grid);
    root.layout().expect("layout");

    let content = Button::create();
    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(content)).expect("Content");
    FlyoutBase::show_at(&flyout, &host).expect("ShowAt");
    root.layout().expect("layout");

    let host_root = UIElement::xaml_root(&host).expect("host root");
    let popups = open_popups(&root);
    assert_eq!(popups.len(), 1);
    let child = Popup::child(&popups[0]).expect("presenter");
    assert!(FlyoutBase::xaml_root(&flyout) == Some(host_root.clone()));
    assert!(UIElement::xaml_root(&popups[0]) == Some(host_root.clone()));
    assert!(UIElement::xaml_root(&child) == Some(host_root));
    FlyoutBase::hide(&flyout);
}

/// Ported from Uno `Given_Flyout.When_AttachedFlyout_Popup_XamlRoot`: an attached flyout has no
/// `XamlRoot` until it is shown, then reports the target's on the flyout, popup and child.
#[test]
fn when_attached_flyout_popup_xaml_root() {
    let root = window();
    let grid = Grid::create();
    let host = Button::create();
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    support::append_child(&grid, &host);
    root.set_content(&grid);
    root.layout().expect("layout");

    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(Button::create())).expect("Content");
    FlyoutBase::set_attached_flyout(&host, Some(&flyout)).expect("SetAttachedFlyout");
    assert!(
        FlyoutBase::xaml_root(&flyout).is_none(),
        "an attached flyout is not a logical child: no XamlRoot before show"
    );

    FlyoutBase::show_attached_flyout(&host);
    root.layout().expect("layout");
    let host_root = UIElement::xaml_root(&host).expect("host root");
    let popups = open_popups(&root);
    assert_eq!(popups.len(), 1);
    let child = Popup::child(&popups[0]).expect("presenter");
    assert!(FlyoutBase::xaml_root(&flyout) == Some(host_root.clone()));
    assert!(UIElement::xaml_root(&popups[0]) == Some(host_root.clone()));
    assert!(UIElement::xaml_root(&child) == Some(host_root));
    FlyoutBase::hide(&flyout);
}

/// Ported from Uno `Given_Flyout_PropertyPropagation.When_Focus_Properties_Set_On_Flyout_Propagate_To_Content`:
/// the flyout's `AllowFocusOnInteraction`/`AllowFocusWhenDisabled` reach the content at open and
/// on later changes (inherited properties on the presenter).
#[test]
fn when_focus_properties_set_on_flyout_propagate_to_content() {
    let root = window();
    let grid = Grid::create();
    let host = Button::create();
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    support::append_child(&grid, &host);
    root.set_content(&grid);
    root.layout().expect("layout");

    let sut = Button::create();
    let content = Grid::create();
    support::append_child(&content, &sut);
    let flyout = Flyout::create();
    FlyoutBase::set_allow_focus_on_interaction(&flyout, false).expect("AllowFocusOnInteraction");
    FlyoutBase::set_allow_focus_when_disabled(&flyout, true).expect("AllowFocusWhenDisabled");
    Flyout::set_content(&flyout, Value::Object(content)).expect("Content");

    FlyoutBase::show_at(&flyout, &host).expect("ShowAt");
    root.layout().expect("layout");
    let allow_interaction = PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_ALLOWFOCUSONINTERACTION);
    let allow_disabled = PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED);
    assert_eq!(sut.get_value(allow_interaction), Value::Bool(false), "AllowFocusOnInteraction=false reaches the content");
    assert_eq!(sut.get_value(allow_disabled), Value::Bool(true), "AllowFocusWhenDisabled=true reaches the content");

    FlyoutBase::set_allow_focus_on_interaction(&flyout, true).expect("AllowFocusOnInteraction");
    FlyoutBase::set_allow_focus_when_disabled(&flyout, false).expect("AllowFocusWhenDisabled");
    assert_eq!(sut.get_value(allow_interaction), Value::Bool(true), "live AllowFocusOnInteraction propagation");
    assert_eq!(sut.get_value(allow_disabled), Value::Bool(false), "live AllowFocusWhenDisabled propagation");
    FlyoutBase::hide(&flyout);
}

/// Ported from Uno `Given_VisualTreeHelper.OpenPopups_MenuFlyout_HitTest`: the open menu's
/// presenter is found by a hit test at an item's centre.
#[test]
fn open_popups_menu_flyout_hit_test() {
    let root = window();
    let grid = Grid::create();
    let button = Button::create();
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    support::append_child(&grid, &button);
    root.set_content(&grid);
    root.layout().expect("layout");

    let menu = MenuFlyout::create();
    let item = menu_item("QweQweQwe QweQweQwe");
    support::set_f64(&item, PROP_FRAMEWORKELEMENT_WIDTH, 120.0);
    support::set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, 24.0);
    add_item(&menu, &item);
    button
        .set_value(PropertyIndex(uno_meta::tables::PROP_BUTTON_FLYOUT), Value::Object(menu.clone()))
        .expect("Button.Flyout");
    ButtonBase::programmatic_click(&button);
    root.layout().expect("layout");

    let popup = open_popups(&root)
        .into_iter()
        .find(|popup| {
            Popup::child(popup).is_some_and(|child| MenuFlyoutPresenter::is_menu_flyout_presenter(&child))
        })
        .expect("the MenuFlyout's popup");
    let presenter = Popup::child(&popup).expect("presenter");
    let matrix = UIElement::transform_to_visual(&item, None);
    let size = UIElement::render_size(&item);
    let center = uno_types::Point {
        x: matrix.offset_x + f64::from(size.width) / 2.0,
        y: matrix.offset_y + f64::from(size.height) / 2.0,
    };
    let matches = uno_element::VisualTreeHelper::find_elements_in_host_coordinates_point(
        center,
        &presenter,
        true,
    );
    assert!(
        matches.iter().any(|element| element.ptr_eq(&presenter)),
        "the hit test finds the presenter at the item's centre"
    );
    FlyoutBase::hide(&menu);
}

// =============================================================================================
// ContentDialog (08-12, CTRL-02/CTRL-04). Ported Uno rows keep their names:
// - `Given_ContentDialog.cs`: When_Press_Should_Not_Lose_Focus, When_Not_FullSizeDesired,
//   When_Initial_Focus_With_Focusable_Content, When_Initial_Focus_With_DefaultButton_Not_Set,
//   When_Initial_Focus_With_DefaultButton_Set, When_CloseDeferred, When_Hide_In_Click,
//   When_Button_Click, When_Popup_Closed
// - `KeyboardAcceleratorTests.cs`: ValidateContentDialogPreventsBackgroundAcceleratorInvoke,
//   ValidateTextBoxInContentDialogReceivesInput
// =============================================================================================

use uno_element::dialogs::content_dialog::{
    AsyncStatus, ContentDialog, ContentDialogButton, ContentDialogButtonClickEventArgs,
    ContentDialogClosedEventArgs, ContentDialogClosingDeferral, ContentDialogClosingEventArgs,
    ContentDialogError, ContentDialogPlacement, ContentDialogResult,
};
use uno_element::automation::uia_pattern_provider::{PATTERN_WINDOW, window};
use uno_element::{ContentControl, ContentPresenter, KeyboardAccelerator, KeyboardAcceleratorCollection, StackPanel};
use uno_element::text_editing::TextBox;
use uno_host::input_event::{
    PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::tables::{
    PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTDIALOG_CLOSEBUTTONTEXT,
    PROP_CONTENTDIALOG_ISPRIMARYBUTTONENABLED, PROP_CONTENTDIALOG_ISSECONDARYBUTTONENABLED,
    PROP_CONTENTDIALOG_PRIMARYBUTTONTEXT, PROP_CONTENTDIALOG_SECONDARYBUTTONTEXT,
    PROP_CONTENTDIALOG_TITLE, PROP_CONTENTPRESENTER_CONTENT, PROP_CONTROL_ISENABLED, PROP_SHAPE_FILL,
    TYPE_CONTENTDIALOG,
};
use uno_props::SolidColorBrush;

const VK_TAB: u32 = 9;
const VK_ENTER: u32 = 13;
const VK_A: u32 = 65;
const CTRL: u32 = 1;

/// A code-built ContentDialog template with the Fluent part names and state groups
/// (`ContentDialog_themeresources.xaml`): Container > LayoutRoot > [SmokeLayerBackground,
/// BackgroundElement > DialogSpace > [Title, Content, CommandSpace > buttons]].
fn dialog_template_recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let container = Border::create();
    cx.register_name("Container", &container).expect("Container");
    let layout_root = Grid::create();
    cx.register_name("LayoutRoot", &layout_root).expect("LayoutRoot");
    Border::set_child(&container, Some(&layout_root)).expect("container child");

    let smoke = uno_element::shapes::rectangle::Rectangle::create();
    cx.register_name("SmokeLayerBackground", &smoke).expect("SmokeLayerBackground");
    let fill = SolidColorBrush::from_string("#99000000").expect("fill");
    smoke.set_value(PropertyIndex(PROP_SHAPE_FILL), Value::Object(fill)).expect("fill");
    support::append_child(&layout_root, &smoke);

    let background = sized_border(f64::NAN, f64::NAN);
    support::set_enum(&background, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 1);
    support::set_enum(&background, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 1);
    cx.register_name("BackgroundElement", &background).expect("BackgroundElement");
    support::append_child(&layout_root, &background);

    let space = StackPanel::create();
    cx.register_name("DialogSpace", &space).expect("DialogSpace");
    Border::set_child(&background, Some(&space)).expect("background child");

    let title = ContentControl::create();
    cx.register_name("Title", &title).expect("Title");
    cx.template_bind(&title, PropertyIndex(PROP_CONTENTCONTROL_CONTENT), PropertyIndex(PROP_CONTENTDIALOG_TITLE));
    support::append_child(&space, &title);

    let content = ContentPresenter::create();
    cx.register_name("Content", &content).expect("Content");
    cx.template_bind(&content, PropertyIndex(PROP_CONTENTPRESENTER_CONTENT), PropertyIndex(PROP_CONTENTCONTROL_CONTENT));
    support::append_child(&space, &content);

    let command_space = Grid::create();
    cx.register_name("CommandSpace", &command_space).expect("CommandSpace");
    support::append_child(&space, &command_space);
    let buttons = StackPanel::create();
    support::append_child(&command_space, &buttons);
    for (name, text, enabled) in [
        ("PrimaryButton", PROP_CONTENTDIALOG_PRIMARYBUTTONTEXT, Some(PROP_CONTENTDIALOG_ISPRIMARYBUTTONENABLED)),
        ("SecondaryButton", PROP_CONTENTDIALOG_SECONDARYBUTTONTEXT, Some(PROP_CONTENTDIALOG_ISSECONDARYBUTTONENABLED)),
        ("CloseButton", PROP_CONTENTDIALOG_CLOSEBUTTONTEXT, None),
    ] {
        let button = Button::create();
        support::set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, 80.0);
        support::set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
        cx.register_name(name, &button).expect(name);
        cx.template_bind(&button, PropertyIndex(PROP_CONTENTCONTROL_CONTENT), PropertyIndex(text));
        if let Some(enabled) = enabled {
            cx.template_bind(&button, PropertyIndex(PROP_CONTROL_ISENABLED), PropertyIndex(enabled));
        }
        support::append_child(&buttons, &button);
    }

    add_state_group(&container, "DialogShowingStates", &["DialogHidden", "DialogShowing", "DialogShowingWithoutSmokeLayer"]);
    add_state_group(&container, "DialogSizingStates", &["DefaultDialogSizing", "FullDialogSizing"]);
    add_state_group(
        &container,
        "ButtonsVisibilityStates",
        &[
            "AllVisible", "NoneVisible", "PrimaryVisible", "SecondaryVisible", "CloseVisible",
            "PrimaryAndSecondaryVisible", "PrimaryAndCloseVisible", "SecondaryAndCloseVisible",
        ],
    );
    add_state_group(
        &container,
        "DefaultButtonStates",
        &["NoDefaultButton", "PrimaryAsDefaultButton", "SecondaryAsDefaultButton", "CloseAsDefaultButton"],
    );
    add_state_group(&container, "DialogBorderStates", &["NoBorder", "AccentColorBorder"]);
    container
}

fn dialog_with(title: Option<&str>, content: Value, primary: &str, secondary: &str, close: &str) -> Strong<DependencyObject> {
    let dialog = ContentDialog::create();
    apply_template(&dialog, TypeIndex(TYPE_CONTENTDIALOG), dialog_template_recipe);
    if let Some(title) = title {
        ContentDialog::set_title(&dialog, Value::Str(title.into())).expect("Title");
    }
    ContentControl::set_content(&dialog, content).expect("Content");
    ContentDialog::set_primary_button_text(&dialog, primary).expect("primary");
    ContentDialog::set_secondary_button_text(&dialog, secondary).expect("secondary");
    ContentDialog::set_close_button_text(&dialog, close).expect("close");
    dialog
}

/// An 800x600 window holding a page with one focusable button.
fn dialog_window() -> (TestRoot, Strong<DependencyObject>) {
    let root = TestRoot::new(SizeF { width: 800.0, height: 600.0 }, 1.0);
    let page = StackPanel::create();
    let background_button = Button::create();
    support::set_f64(&background_button, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&background_button, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    support::append_child(&page, &background_button);
    root.set_content(&page);
    root.layout().expect("layout");
    root.pump();
    (root, background_button)
}

/// `ShowDialog` (Given_ContentDialog.cs): ShowAsync, then the deferred popup open, Loaded and
/// layout.
fn show(root: &TestRoot, dialog: &Strong<DependencyObject>) -> uno_element::dialogs::content_dialog::ContentDialogShowAsyncOperation {
    let operation = ContentDialog::show_async(dialog).expect("ShowAsync");
    settle(root);
    operation
}

fn settle(root: &TestRoot) {
    for _ in 0..3 {
        root.pump();
        root.layout().expect("layout");
    }
}

fn dialog_part(dialog: &Strong<DependencyObject>, name: &str) -> Strong<DependencyObject> {
    Control::get_template_child(dialog, name).unwrap_or_else(|| panic!("{name} part"))
}

fn current_state(dialog: &Strong<DependencyObject>, group: &str) -> Option<String> {
    let root = Control::template_root(dialog)?;
    VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|g| VisualStateGroup::name(g).as_deref() == Some(group))
        .and_then(|g| VisualStateGroup::current_state(&g))
        .and_then(|state| VisualState::name(&state))
}

thread_local! {
    static DIALOG_LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static PENDING_DEFERRAL: RefCell<Option<ContentDialogClosingDeferral>> = const { RefCell::new(None) };
}

fn log(entry: impl Into<String>) {
    DIALOG_LOG.with(|l| l.borrow_mut().push(entry.into()));
}

fn take_log() -> Vec<String> {
    DIALOG_LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

extern "C" fn log_closing(_ctx: *mut c_void, _s: &DependencyObject, args: &mut RoutedEventArgs) {
    let result = args.payload::<ContentDialogClosingEventArgs>().map(|a| a.result());
    log(format!("closing:{result:?}"));
}

extern "C" fn log_closed(_ctx: *mut c_void, _s: &DependencyObject, args: &mut RoutedEventArgs) {
    let result = args.payload::<ContentDialogClosedEventArgs>().map(|a| a.result());
    log(format!("closed:{result:?}"));
}

extern "C" fn log_opened(_ctx: *mut c_void, _s: &DependencyObject, _args: &mut RoutedEventArgs) {
    log("opened");
}

fn watch(dialog: &Strong<DependencyObject>) {
    ContentDialog::add_opened_handler(dialog, log_opened, std::ptr::null_mut(), None);
    ContentDialog::add_closing_handler(dialog, log_closing, std::ptr::null_mut(), None);
    ContentDialog::add_closed_handler(dialog, log_closed, std::ptr::null_mut(), None);
}

fn press_at(root: &TestRoot, x: f64, y: f64) {
    let flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON | UNO_INPUT_FLAG_PRIMARY;
    let down = support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, x, y, TS).with_flags(flags);
    window_input(&root.content_root(), &down).expect("press");
    let up = support::pointer_event(InputKind::PointerUp, 1, PointerDeviceKind::Mouse, x, y, TS)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY);
    window_input(&root.content_root(), &up).expect("release");
}

fn send_key_mod(root: &TestRoot, key: u32, modifiers: u32) -> bool {
    let event = InputEvent::new(InputKind::KeyDown, TS).with_key(key, 0x01, 1).with_modifiers(modifiers);
    window_input(&root.content_root(), &event).expect("key").handled
}

fn send_key_up(root: &TestRoot, key: u32) {
    let event = InputEvent::new(InputKind::KeyUp, TS).with_key(key, 0x01, 1).with_modifiers(0);
    window_input(&root.content_root(), &event).expect("key up");
}

fn button_content(element: &Strong<DependencyObject>) -> String {
    match element.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT)) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    }
}

#[test]
fn content_dialog_shows_in_window_with_smoke_layer_and_dialog_popup() {
    let (root, _) = dialog_window();
    let dialog = dialog_with(Some("Title"), Value::Str("Body".into()), "OK", "", "Cancel");
    watch(&dialog);
    let operation = ContentDialog::show_async(&dialog).expect("ShowAsync");
    assert!(ContentDialog::is_showing(&dialog));
    assert!(open_popups(&root).is_empty(), "the popups open on the next tick (DeferredOpenPopup)");
    settle(&root);
    let popups = open_popups(&root);
    // GetOpenPopups lists the most recent first: the dialog above its smoke layer.
    assert_eq!(popups.len(), 2, "the dialog popup and the smoke layer popup");
    let popup = ContentDialog::popup(&dialog).expect("dialog popup");
    assert!(popups[0].ptr_eq(&popup));
    assert!(popups[1].ptr_eq(&ContentDialog::smoke_layer_popup(&dialog).expect("smoke popup")));
    assert!(Popup::child(&popup).is_some_and(|child| child.ptr_eq(&dialog)), "EntireControlInPopup");
    assert!(!Popup::is_light_dismiss_enabled(&popup), "a ContentDialog never light-dismisses");
    assert_eq!(take_log(), vec!["opened"]);
    // The dialog fills the window and the smoke layer (the template part) covers it.
    assert_eq!(UIElement::render_size(&dialog), SizeF { width: 800.0, height: 600.0 });
    let smoke = Popup::child(&popups[1]).expect("smoke layer");
    assert!(smoke.ptr_eq(&dialog_part(&dialog, "SmokeLayerBackground")));
    assert_eq!(UIElement::render_size(&smoke), SizeF { width: 800.0, height: 600.0 });
    assert_eq!(current_state(&dialog, "DialogShowingStates").as_deref(), Some("DialogShowingWithoutSmokeLayer"));
    assert_eq!(current_state(&dialog, "ButtonsVisibilityStates").as_deref(), Some("PrimaryAndCloseVisible"));
    assert_eq!(operation.status(), AsyncStatus::Started);
    assert_eq!(
        ContentDialog::show_async(&dialog).err(),
        Some(ContentDialogError::MultipleOpen),
        "ERROR_CONTENTDIALOG_MULTIPLE_OPEN"
    );
    ContentDialog::hide(&dialog);
    assert!(open_popups(&root).is_empty());
    assert_eq!(take_log(), vec!["closing:Some(None)", "closed:Some(None)"]);
    assert_eq!(operation.status(), AsyncStatus::Completed);
    assert_eq!(operation.get_results(), Some(ContentDialogResult::None));
}

#[test]
fn content_dialog_without_title_or_content_still_shows_buttons_and_returns_result() {
    let (root, _) = dialog_window();
    let dialog = dialog_with(None, Value::Null, "Yes", "No", "");
    let operation = show(&root, &dialog);
    assert_eq!(dialog_part(&dialog, "Title").get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY)), Value::Enum(1));
    ButtonBase::programmatic_click(&dialog_part(&dialog, "SecondaryButton"));
    assert_eq!(operation.get_results(), Some(ContentDialogResult::Secondary));
    assert!(!ContentDialog::is_showing(&dialog));
}

#[test]
fn when_not_full_size_desired() {
    let (root, _) = dialog_window();
    let dialog = dialog_with(Some("Dialog title"), Value::Str("Dialog content".into()), "Accept", "Nope", "");
    show(&root, &dialog);
    let background = dialog_part(&dialog, "BackgroundElement");
    let height = UIElement::render_size(&background).height;
    assert!(height > 0.0, "is displayed");
    assert!(height < 300.0, "is not stretched");
    assert_eq!(current_state(&dialog, "DialogSizingStates").as_deref(), Some("DefaultDialogSizing"));
    ContentDialog::set_full_size_desired(&dialog, true).expect("FullSizeDesired");
    assert_eq!(current_state(&dialog, "DialogSizingStates").as_deref(), Some("FullDialogSizing"));
    ContentDialog::hide(&dialog);
}

#[test]
fn when_initial_focus_with_focusable_content() {
    let (root, _) = dialog_window();
    let target = Button::create();
    let _ = ContentControl::set_content(&target, Value::Str("Target".into()));
    let dialog = dialog_with(Some("Dialog title"), Value::Object(target.clone()), "Target", "Secondary", "");
    ContentDialog::set_default_button(&dialog, ContentDialogButton::None).expect("DefaultButton");
    show(&root, &dialog);
    assert!(focused(&root).is_some_and(|f| f.ptr_eq(&target)));
    ContentDialog::hide(&dialog);
}

#[test]
fn when_initial_focus_with_default_button_not_set() {
    let (root, _) = dialog_window();
    let dialog = dialog_with(Some("Dialog title"), Value::Str("Dialog content".into()), "Target", "Secondary", "");
    show(&root, &dialog);
    let focused = focused(&root).expect("focus in the dialog");
    assert_eq!(button_content(&focused), "Target", "the first focusable command button");
    ContentDialog::hide(&dialog);
}

#[test]
fn when_initial_focus_with_default_button_set() {
    let (root, _) = dialog_window();
    let dialog = dialog_with(Some("Dialog title"), Value::Str("Dialog content".into()), "Accept", "Target", "");
    ContentDialog::set_default_button(&dialog, ContentDialogButton::Secondary).expect("DefaultButton");
    show(&root, &dialog);
    let focused = focused(&root).expect("focus in the dialog");
    assert_eq!(button_content(&focused), "Target");
    assert_eq!(current_state(&dialog, "DefaultButtonStates").as_deref(), Some("SecondaryAsDefaultButton"));
    ContentDialog::hide(&dialog);
}

extern "C" fn defer_closing(_ctx: *mut c_void, _s: &DependencyObject, args: &mut RoutedEventArgs) {
    log("closing");
    let deferral = args.payload::<ContentDialogClosingEventArgs>().expect("closing args").get_deferral();
    PENDING_DEFERRAL.with(|slot| *slot.borrow_mut() = Some(deferral));
}

#[test]
fn when_close_deferred() {
    let (root, _) = dialog_window();
    let dialog = dialog_with(Some("Dialog title"), Value::Str("Dialog content".into()), "Accept", "Nope", "");
    ContentDialog::add_closing_handler(&dialog, defer_closing, std::ptr::null_mut(), None);
    show(&root, &dialog);
    take_log();
    ContentDialog::hide(&dialog);
    assert!(ContentDialog::is_showing(&dialog), "the deferral holds the dialog open");
    ContentDialog::hide(&dialog);
    let deferral = PENDING_DEFERRAL.with(|slot| slot.borrow_mut().take()).expect("deferral");
    deferral.complete();
    deferral.complete();
    assert!(!ContentDialog::is_showing(&dialog));
    assert_eq!(take_log(), vec!["closing"], "Closing is raised only once");
}

extern "C" fn cancel_and_hide(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    args.payload::<ContentDialogButtonClickEventArgs>().expect("click args").set_cancel(true);
    let dialog = uno_base::Weak::from_ref(sender).upgrade().expect("dialog");
    ContentDialog::hide(&dialog);
}

fn closing_count(log: &[String]) -> usize {
    log.iter().filter(|entry| entry.starts_with("closing")).count()
}

/// Invokes a template button through its `ButtonAutomationPeer`, as the Uno test does.
fn invoke_button(dialog: &Strong<DependencyObject>, name: &str) {
    let button = dialog_part(dialog, name);
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&button).expect("button peer");
    let pattern = AutomationPeer::get_pattern(&peer, PATTERN_INVOKE).expect("GetPattern").expect("Invoke");
    invoke::invoke(&pattern).expect("Invoke");
}

#[test]
fn when_hide_in_click() {
    for (button, name) in [
        (ContentDialogButton::Primary, "PrimaryButton"),
        (ContentDialogButton::Secondary, "SecondaryButton"),
        (ContentDialogButton::Close, "CloseButton"),
    ] {
        let (root, _) = dialog_window();
        let dialog = dialog_with(None, Value::Str("Test".into()), "Primary", "Secondary", "Close");
        match button {
            ContentDialogButton::Primary => ContentDialog::add_primary_button_click_handler(&dialog, cancel_and_hide, std::ptr::null_mut(), None),
            ContentDialogButton::Secondary => ContentDialog::add_secondary_button_click_handler(&dialog, cancel_and_hide, std::ptr::null_mut(), None),
            _ => ContentDialog::add_close_button_click_handler(&dialog, cancel_and_hide, std::ptr::null_mut(), None),
        };
        watch(&dialog);
        let operation = show(&root, &dialog);
        take_log();
        invoke_button(&dialog, name);
        let log = take_log();
        assert!(log.iter().any(|e| e.starts_with("closed")), "{name}: closed");
        assert_eq!(closing_count(&log), 1, "{name}: one Closing");
        assert_eq!(operation.get_results(), Some(ContentDialogResult::None), "{name}: Hide's result");
    }
}

#[test]
fn when_button_click() {
    for (name, expected) in [
        ("PrimaryButton", ContentDialogResult::Primary),
        ("SecondaryButton", ContentDialogResult::Secondary),
        ("CloseButton", ContentDialogResult::None),
    ] {
        let (root, _) = dialog_window();
        let dialog = dialog_with(None, Value::Str("Test".into()), "Primary", "Secondary", "Close");
        watch(&dialog);
        let operation = show(&root, &dialog);
        take_log();
        invoke_button(&dialog, name);
        let log = take_log();
        assert_eq!(closing_count(&log), 1, "{name}: one Closing");
        assert_eq!(log.last().map(String::as_str), Some(format!("closed:Some({expected:?})").as_str()));
        assert_eq!(operation.get_results(), Some(expected));
    }
}

extern "C" fn cancel_closing(_ctx: *mut c_void, _s: &DependencyObject, args: &mut RoutedEventArgs) {
    args.payload::<ContentDialogClosingEventArgs>().expect("closing args").set_cancel(true);
}

#[test]
fn content_dialog_closing_cancel_keeps_the_dialog_open() {
    let (root, _) = dialog_window();
    let dialog = dialog_with(None, Value::Str("Test".into()), "OK", "", "");
    let token = ContentDialog::add_closing_handler(&dialog, cancel_closing, std::ptr::null_mut(), None);
    let operation = show(&root, &dialog);
    ButtonBase::programmatic_click(&dialog_part(&dialog, "PrimaryButton"));
    assert!(ContentDialog::is_showing(&dialog));
    assert_eq!(open_popups(&root).len(), 2);
    assert_eq!(operation.get_results(), None);
    ContentDialog::remove_handler(&dialog, token);
    ButtonBase::programmatic_click(&dialog_part(&dialog, "PrimaryButton"));
    assert_eq!(operation.get_results(), Some(ContentDialogResult::Primary));
}

#[test]
fn when_popup_closed() {
    let (root, _) = dialog_window();
    let dialog = dialog_with(Some("Dialog title"), Value::Str("Dialog content".into()), "", "", "Close");
    ContentDialog::add_closing_handler(&dialog, cancel_closing, std::ptr::null_mut(), None);
    watch(&dialog);
    let operation = show(&root, &dialog);
    take_log();
    let popup = ContentDialog::popup(&dialog).expect("popup");
    Popup::set_is_open(&popup, false).expect("close the popup");
    assert!(!Popup::is_open(&popup));
    let log = take_log();
    assert_eq!(log, vec!["closed:Some(None)"], "Closing is skipped, so Cancel has no effect");
    assert_eq!(operation.get_results(), Some(ContentDialogResult::None));
}

#[test]
fn when_press_should_not_lose_focus() {
    let (root, _) = dialog_window();
    let dialog = dialog_with(None, Value::Str("Hello World".into()), "OK", "", "");
    show(&root, &dialog);
    let ok = || focused(&root).map(|f| button_content(&f));
    assert_eq!(ok().as_deref(), Some("OK"));
    let (x, y, w, h) = root_rect(&dialog_part(&dialog, "Content"));
    let (bottom_right_x, bottom_right_y) = (f64::from(x + w), f64::from(y + h));
    press_at(&root, bottom_right_x - 5.0, bottom_right_y - 5.0);
    assert_eq!(ok().as_deref(), Some("OK"), "a press inside the dialog keeps focus");
    let (_, by, _, bh) = root_rect(&dialog_part(&dialog, "BackgroundElement"));
    press_at(&root, 50.0, f64::from(by + bh) + 5.0);
    assert_eq!(ok().as_deref(), Some("OK"), "a press on the smoke layer keeps focus");
    ContentDialog::hide(&dialog);
}

#[test]
fn content_dialog_escape_clicks_close_and_enter_clicks_the_default_button() {
    let (root, _) = dialog_window();
    let dialog = dialog_with(None, Value::Str("Body".into()), "OK", "", "Cancel");
    watch(&dialog);
    ContentDialog::set_default_button(&dialog, ContentDialogButton::Primary).expect("DefaultButton");
    let operation = show(&root, &dialog);
    take_log();
    // The focused default button presses on Enter down and clicks on Enter up.
    assert!(send_key(&root, VK_ENTER), "Enter is handled");
    send_key_up(&root, VK_ENTER);
    assert_eq!(operation.get_results(), Some(ContentDialogResult::Primary));

    let operation = show(&root, &dialog);
    assert!(send_key(&root, VK_ESCAPE), "Escape is handled");
    assert_eq!(operation.get_results(), Some(ContentDialogResult::None));

    // A disabled default button ignores Enter; Escape without a close button hides.
    ContentDialog::set_close_button_text(&dialog, "").expect("close text");
    ContentDialog::set_is_primary_button_enabled(&dialog, false).expect("IsPrimaryButtonEnabled");
    let operation = show(&root, &dialog);
    send_key(&root, VK_ENTER);
    assert!(ContentDialog::is_showing(&dialog));
    send_key(&root, VK_ESCAPE);
    assert_eq!(operation.get_results(), Some(ContentDialogResult::None));
    assert!(!ContentDialog::is_showing(&dialog));
}

#[test]
fn content_dialog_traps_tab_and_restores_focus_on_close() {
    let (root, background_button) = dialog_window();
    assert!(UIElement::focus(&background_button, FocusState::Programmatic));
    let dialog = dialog_with(None, Value::Str("Body".into()), "One", "Two", "Three");
    show(&root, &dialog);
    let mut seen = Vec::new();
    for _ in 0..6 {
        send_key(&root, VK_TAB);
        let focus = focused(&root).expect("focus stays in the dialog");
        assert!(!focus.ptr_eq(&background_button), "Tab never leaves the modal dialog");
        seen.push(button_content(&focus));
    }
    assert_eq!(seen, vec!["Two", "Three", "One", "Two", "Three", "One"]);
    ContentDialog::hide(&dialog);
    assert!(focused(&root).is_some_and(|f| f.ptr_eq(&background_button)), "focus restored");
}

thread_local! {
    static EXECUTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn command_execute(_command: &Strong<DependencyObject>, parameter: &Value) {
    EXECUTED.with(|e| e.borrow_mut().push(format!("{parameter:?}")));
}

fn command_can_execute(_command: &Strong<DependencyObject>, _parameter: &Value) -> bool {
    false
}

static TEST_COMMAND_FNS: uno_element::button::ICommandFns = uno_element::button::ICommandFns {
    can_execute: command_can_execute,
    execute: command_execute,
};

static TEST_COMMAND_VTABLE: uno_props::ClassVTable = uno_props::ClassVTable {
    type_index: TypeIndex(uno_meta::tables::TYPE_DEPENDENCYOBJECT),
    overrides: Some(&TEST_COMMAND_FNS),
    ..uno_props::ClassVTable::EMPTY
};

#[test]
fn content_dialog_button_command_executes_with_its_parameter() {
    let (root, _) = dialog_window();
    let dialog = dialog_with(None, Value::Str("Body".into()), "OK", "Other", "");
    let command = DependencyObject::with_type(TypeIndex(uno_meta::tables::TYPE_DEPENDENCYOBJECT), &TEST_COMMAND_VTABLE);
    ContentDialog::set_button_command(&dialog, ContentDialogButton::Secondary, Some(&command)).expect("command");
    ContentDialog::set_button_command_parameter(&dialog, ContentDialogButton::Secondary, Value::Str("p".into()))
        .expect("parameter");
    let operation = show(&root, &dialog);
    ButtonBase::programmatic_click(&dialog_part(&dialog, "SecondaryButton"));
    assert_eq!(EXECUTED.with(|e| e.borrow().clone()), vec!["Str(\"p\")"], "Execute runs without CanExecute");
    assert_eq!(operation.get_results(), Some(ContentDialogResult::Secondary));
}

#[test]
fn content_dialog_popup_peer_is_a_modal_dialog_window_and_buttons_invoke() {
    let (root, _) = dialog_window();
    let dialog = dialog_with(Some("Save changes?"), Value::Str("Body".into()), "Save", "", "Cancel");
    let operation = show(&root, &dialog);
    let popup = ContentDialog::popup(&dialog).expect("popup");
    assert!(uno_element::automation::automation_properties::get_is_dialog(&popup));
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&popup).expect("popup peer");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer).expect("control type"), 32, "Window");
    assert_eq!(AutomationPeer::get_name(&peer).expect("name"), "Save changes?");
    let pattern = AutomationPeer::get_pattern(&peer, PATTERN_WINDOW).expect("GetPattern").expect("Window pattern");
    assert!(window::is_modal(&pattern).expect("IsModal"));
    let save = dialog_part(&dialog, "PrimaryButton");
    let save_peer = FrameworkElementAutomationPeer::create_peer_for_element(&save).expect("button peer");
    assert_eq!(AutomationPeer::get_automation_control_type(&save_peer).expect("control type"), 0, "Button");
    invoke_button(&dialog, "PrimaryButton");
    assert_eq!(operation.get_results(), Some(ContentDialogResult::Primary));
}

#[test]
fn content_dialog_in_live_tree_transplants_its_layout_root_and_shows_in_place() {
    let root = TestRoot::new(SizeF { width: 800.0, height: 600.0 }, 1.0);
    let page = StackPanel::create();
    let dialog = dialog_with(None, Value::Str("Body".into()), "OK", "", "");
    support::append_child(&page, &dialog);
    root.set_content(&page);
    settle(&root);
    assert_eq!(UIElement::render_size(&dialog), SizeF::default(), "a hidden dialog arranges to zero");

    let operation = show(&root, &dialog);
    let popup = ContentDialog::popup(&dialog).expect("popup");
    let layout_root = dialog_part(&dialog, "LayoutRoot");
    assert!(Popup::child(&popup).is_some_and(|c| c.ptr_eq(&layout_root)), "TransplantedRootInPopup");
    assert!(Border::child(&dialog_part(&dialog, "Container")).is_some_and(|c| c.ptr_eq(&popup)));
    assert_eq!(UIElement::render_size(&layout_root), SizeF { width: 800.0, height: 600.0 });
    let (x, y, _, _) = root_rect(&layout_root);
    assert_eq!((x, y), (0.0, 0.0), "the transplanted root overlays the window");
    ButtonBase::programmatic_click(&dialog_part(&dialog, "PrimaryButton"));
    assert_eq!(operation.get_results(), Some(ContentDialogResult::Primary));

    // In place: DialogShowing/DialogHidden.
    let operation = ContentDialog::show_async_with_placement(&dialog, ContentDialogPlacement::InPlace).expect("InPlace");
    assert_eq!(current_state(&dialog, "DialogShowingStates").as_deref(), Some("DialogShowing"));
    assert!(Border::child(&dialog_part(&dialog, "Container")).is_some_and(|c| c.ptr_eq(&layout_root)), "layout root restored");
    ContentDialog::hide(&dialog);
    assert_eq!(current_state(&dialog, "DialogShowingStates").as_deref(), Some("DialogHidden"));
    assert_eq!(operation.status(), AsyncStatus::Completed);
}

extern "C" fn fail_on_invoke(_ctx: *mut c_void, _s: &DependencyObject, _args: &mut RoutedEventArgs) {
    log("background accelerator invoked");
}

#[test]
fn validate_content_dialog_prevents_background_accelerator_invoke() {
    let root = TestRoot::new(SizeF { width: 800.0, height: 600.0 }, 1.0);
    let page = StackPanel::create();
    let button = Button::create();
    let accelerator = KeyboardAccelerator::create();
    KeyboardAccelerator::set_key(&accelerator, VK_A).expect("key");
    KeyboardAccelerator::set_modifiers(&accelerator, CTRL).expect("modifiers");
    KeyboardAcceleratorCollection::add(&UIElement::keyboard_accelerators(&button), &accelerator).expect("add");
    KeyboardAccelerator::add_invoked_handler(&accelerator, fail_on_invoke, std::ptr::null_mut(), None);
    support::append_child(&page, &button);
    let dialog_button = Button::create();
    let dialog = dialog_with(None, Value::Object(dialog_button.clone()), "", "", "");
    support::append_child(&page, &dialog);
    root.set_content(&page);
    settle(&root);
    take_log();

    // Sanity: without the dialog the accelerator fires.
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    send_key_mod(&root, VK_A, CTRL);
    assert!(!take_log().is_empty(), "without a dialog the accelerator fires");

    show(&root, &dialog);
    assert!(UIElement::focus(&dialog_button, FocusState::Keyboard));
    send_key_mod(&root, VK_A, CTRL);
    assert!(take_log().is_empty(), "the modal dialog blocks the background accelerator");
    ContentDialog::hide(&dialog);
}

fn text_box_template_recipe(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    let content = ContentPresenter::create();
    cx.register_name("ContentElement", &content).expect("ContentElement");
    support::append_child(&root, &content);
    let placeholder = TextBlock::create();
    cx.register_name("PlaceholderTextContentPresenter", &placeholder).expect("placeholder");
    support::append_child(&root, &placeholder);
    add_state_group(&root, "CommonStates", &["Normal", "PointerOver", "Focused", "Disabled"]);
    root
}

extern "C" fn accelerator_a_invoked(_ctx: *mut c_void, _s: &DependencyObject, args: &mut RoutedEventArgs) {
    if let Some(payload) = args.payload_mut::<uno_element::KeyboardAcceleratorInvokedEventArgs>() {
        log(format!("invoked handled={}", payload.handled()));
        payload.set_handled(true);
    }
}

extern "C" fn text_changed(_ctx: *mut c_void, _s: &DependencyObject, _args: &mut RoutedEventArgs) {
    log("text_changed");
}

#[test]
fn validate_text_box_in_content_dialog_receives_input() {
    support::install_committed_fonts();
    let root = TestRoot::new(SizeF { width: 800.0, height: 600.0 }, 1.0);
    let page = StackPanel::create();
    let text_box = TextBox::create();
    apply_template(&text_box, TypeIndex(uno_meta::tables::TYPE_TEXTBOX), text_box_template_recipe);
    let accelerator = KeyboardAccelerator::create();
    KeyboardAccelerator::set_key(&accelerator, VK_A).expect("key");
    KeyboardAcceleratorCollection::add(&UIElement::keyboard_accelerators(&text_box), &accelerator).expect("add");
    KeyboardAccelerator::add_invoked_handler(&accelerator, accelerator_a_invoked, std::ptr::null_mut(), None);
    UIElement::add_handler(
        &text_box,
        EventIndex(uno_meta::tables::EVENT_TEXTBOX_TEXTCHANGED),
        text_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    let dialog = dialog_with(None, Value::Object(text_box.clone()), "", "", "");
    support::append_child(&page, &dialog);
    root.set_content(&page);
    settle(&root);
    show(&root, &dialog);
    assert!(UIElement::focus(&text_box, FocusState::Keyboard));
    take_log();
    // `PressKeySequence("aTester")`: each key down, then its character.
    for ch in "aTester".chars() {
        let key = ch.to_ascii_uppercase() as u32;
        send_key_mod(&root, key, 0);
        let text = ch.to_string();
        let event = InputEvent::new(InputKind::Character, TS).with_text(&text);
        window_input(&root.content_root(), &event).expect("character");
        settle(&root);
    }
    let log = take_log();
    assert!(log.iter().any(|e| e.starts_with("invoked")), "the dialog's accelerator fires: {log:?}");
    assert!(log.iter().any(|e| e == "text_changed"), "the dialog blocks no text input: {log:?}");
    assert!(!TextBox::text(&text_box).is_empty());
    ContentDialog::hide(&dialog);
}

extern "C" fn log_dialog_accelerator(_ctx: *mut c_void, _s: &DependencyObject, args: &mut RoutedEventArgs) {
    log("dialog accelerator");
    if let Some(payload) = args.payload_mut::<uno_element::KeyboardAcceleratorInvokedEventArgs>() {
        payload.set_handled(true);
    }
}

#[test]
fn content_dialog_is_not_light_dismissed_and_its_own_accelerators_fire() {
    let (root, background_button) = dialog_window();
    let dialog = dialog_with(None, Value::Str("Body".into()), "OK", "", "");
    let accelerator = KeyboardAccelerator::create();
    KeyboardAccelerator::set_key(&accelerator, VK_A).expect("key");
    KeyboardAccelerator::set_modifiers(&accelerator, CTRL).expect("modifiers");
    Control::apply_template(&dialog).expect("ApplyTemplate");
    let primary = dialog_part(&dialog, "PrimaryButton");
    KeyboardAcceleratorCollection::add(&UIElement::keyboard_accelerators(&primary), &accelerator).expect("add");
    KeyboardAccelerator::add_invoked_handler(&accelerator, log_dialog_accelerator, std::ptr::null_mut(), None);
    show(&root, &dialog);
    take_log();
    // A press on the smoke layer over the background neither dismisses nor reaches the page.
    let (bx, by, _, _) = root_rect(&background_button);
    press_at(&root, f64::from(bx) + 5.0, f64::from(by) + 5.0);
    assert!(ContentDialog::is_showing(&dialog), "no light dismiss");
    assert!(!focused(&root).is_some_and(|f| f.ptr_eq(&background_button)));
    // Accelerators inside the dialog run while it is modal.
    send_key_mod(&root, VK_A, CTRL);
    assert_eq!(take_log(), vec!["dialog accelerator"]);
    ContentDialog::hide(&dialog);
}

/// 14-07: a text box that has the focus looks for an accelerator itself. In a modal dialog it finds
/// only one inside the dialog, as ValidateContentDialogPreventsBackgroundAcceleratorInvoke wants.
#[test]
fn a_text_box_in_a_content_dialog_runs_only_accelerators_of_the_dialog() {
    support::install_committed_fonts();
    let accelerator = |owner: &Strong<DependencyObject>, key, handler| {
        let accelerator = KeyboardAccelerator::create();
        KeyboardAccelerator::set_key(&accelerator, key).expect("key");
        KeyboardAccelerator::set_modifiers(&accelerator, CTRL).expect("modifiers");
        KeyboardAcceleratorCollection::add(&UIElement::keyboard_accelerators(owner), &accelerator).expect("add");
        KeyboardAccelerator::add_invoked_handler(&accelerator, handler, std::ptr::null_mut(), None);
        accelerator
    };
    let (root, background_button) = dialog_window();
    let page = background_button.parent().expect("page");
    let text_box = TextBox::create();
    apply_template(&text_box, TypeIndex(uno_meta::tables::TYPE_TEXTBOX), text_box_template_recipe);
    let dialog = dialog_with(None, Value::Object(text_box.clone()), "OK", "", "");
    support::append_child(&page, &dialog);
    for owner in [&background_button, &page] {
        accelerator(owner, VK_LEFT, fail_on_invoke);
        accelerator(owner, VK_ENTER, fail_on_invoke);
    }
    show(&root, &dialog);
    assert!(UIElement::focus(&text_box, FocusState::Keyboard));
    TextBox::set_text(&text_box, "one two").expect("Text");
    TextBox::select(&text_box, 7, 0).expect("Select");
    take_log();
    assert!(send_key_mod(&root, VK_LEFT, CTRL));
    assert!(send_key_mod(&root, VK_ENTER, CTRL));
    assert!(take_log().is_empty(), "the modal dialog blocks the accelerators behind it");
    assert_eq!(TextBox::selection_start(&text_box), 4, "the box has the key");

    accelerator(&dialog_part(&dialog, "PrimaryButton"), VK_LEFT, log_dialog_accelerator);
    assert!(send_key_mod(&root, VK_LEFT, CTRL));
    assert_eq!(take_log(), ["dialog accelerator"]);
    assert_eq!(TextBox::selection_start(&text_box), 4);
    ContentDialog::hide(&dialog);
}
