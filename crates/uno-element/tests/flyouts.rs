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
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_MENUFLYOUTITEM,
    TYPE_MENUFLYOUTSUBITEM, TYPE_RADIOMENUFLYOUTITEM, TYPE_TOGGLEMENUFLYOUTITEM,
};
use uno_props::events::{add_handler_record, EventIndex};
use uno_props::{DependencyObject, Value};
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
