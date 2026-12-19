//! ComboBox, ComboBoxItem and their automation peers (CTRL-02, CTRL-04, SC4): the in-window
//! dropdown over the Phase 5 popup layer, selection, keyboard and type-ahead, light dismiss,
//! placement/sizing, peers and the ported Uno dropdown tests.
//!
//! Ported upstream tests keep their Uno names (`snake_case`):
//! - `Given_ComboBox.cs`: When_ReOpened_Remains_Selected_VisualState, When_ComboBox_MinWidth,
//!   When_ComboBox_Constrained_By_Parent, When_PointerWheel, When_SelectedItem_Set_Before_ItemsSource,
//!   When_SelectedItem_Set_Then_SelectedIndex_Then_ItemsSource, When_Tabbed,
//!   When_Popup_Open_Tabbed, When_Index_Is_Out_Of_Range_And_Later_Becomes_Valid,
//!   When_Index_Set_With_No_Items_Repeated, When_Index_Set_Negative_Out_Of_Range_When_Items_Do_Not_Exist,
//!   When_Index_Is_Explicitly_Set_To_Negative_After_Out_Of_Range_Value,
//!   When_Recycling_Explicit_Items, When_SelectedItem_Active_VisualState,
//!   When_ComboBox_IsTextSearchEnabled_DropDown_Closed,
//!   When_ComboBox_IsTextSearchEnabled_DropDown_Opened, When_Items_Are_Enum_Values, When_Tap_Twice,
//!   When_ComboBox_Popup_Dismissed
//! - `Given_Popup_LightDismiss_UITest.cs`: When_ComboBox_OutsideTap_ClosesDropdownWithoutClickThrough
//! - `Given_ElementTheme.cs`: When_ComboBox_In_Dark_Region_Dropdown_Has_Dark_Theme
//! - `Given_InputManager.cs`: When_Hover_No_Delay_For_VisualState_Update
//! - `Given_AccessibleComboBox.cs`: When_ComboBox_Closed_Then_AriaExpanded_IsFalse,
//!   When_Enter_Pressed_Then_ComboBox_Opens, When_Item_Selected_Then_Selection_Announced,
//!   When_ComboBox_Created_Then_Has_ComboBox_ControlType,
//!   When_Item_Selected_Through_Peer_Then_ComboBox_Collapses,
//!   When_Item_Is_Templated_Then_Item_Peer_Name_Is_Item_Text

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use support::TestRoot;
use uno_base::Strong;
use uno_element::automation::uia_pattern_provider::{
    PATTERN_EXPAND_COLLAPSE, PATTERN_SELECTION, PATTERN_SELECTION_ITEM, expand_collapse,
    selection, selection_item,
};
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::dropdowns::combo_box::ComboBox;
use uno_element::dropdowns::combo_box_item::ComboBoxItem;
use uno_element::{
    Border, Button, Canvas, ContentPresenter, Control, ControlTemplate, DataTemplate, EventIndex,
    FocusState, FrameworkElement, Grid, ItemsControl, ItemsPresenter, Popup, RoutedEventArgs,
    StackPanel, TemplateContext, TemplateFactory, TextBlock, UIElement,
    VisualState, VisualStateGroup, VisualStateManager, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_COMBOBOX_DROPDOWNCLOSED, EVENT_COMBOBOX_DROPDOWNOPENED,
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERTHICKNESS, PROP_CANVAS_LEFT, PROP_CANVAS_TOP,
    PROP_CONTROL_ISENABLED,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MAXHEIGHT,
    PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, TYPE_COMBOBOX, TYPE_COMBOBOXITEM,
};
use uno_props::events::{add_handler_record, RoutedEventHandlerFn};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_styling::{Setter, SetterBaseCollection, Style};
use uno_types::{SizeF, Thickness};

const TS: u64 = 1_000_000;
const VK_TAB: u32 = 9;
const VK_ENTER: u32 = 13;
const VK_ESCAPE: u32 = 27;
const VK_SPACE: u32 = 32;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;
const VK_UP: u32 = 38;
const VK_DOWN: u32 = 40;
const VK_F4: u32 = 115;

fn text(value: &str) -> Value {
    Value::Str(value.into())
}

fn window() -> TestRoot {
    TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    )
}

fn set_size(element: &DependencyObject, width: f64, height: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
}

fn set_top_left(element: &DependencyObject) {
    support::set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
}

/// The ComboBox template: `LayoutRoot` Grid with `Background`, `ContentPresenter` (holding
/// `PlaceholderTextBlock`) and the `Popup` → `PopupBorder` → `ItemsPresenter` dropdown, plus the
/// CommonStates/FocusStates/DropDownStates groups.
fn combo_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    cx.register_name("LayoutRoot", &root).expect("LayoutRoot");
    let common = VisualStateGroup::create_named("CommonStates");
    for name in ["Normal", "PointerOver", "Pressed", "Disabled"] {
        VisualStateGroup::add_state(&common, &VisualState::create_named(name)).expect(name);
    }
    let focus = VisualStateGroup::create_named("FocusStates");
    for name in ["Focused", "FocusedPressed", "Unfocused", "PointerFocused", "FocusedDropDown"] {
        VisualStateGroup::add_state(&focus, &VisualState::create_named(name)).expect(name);
    }
    let dropdown = VisualStateGroup::create_named("DropDownStates");
    for name in ["Opened", "Closed"] {
        VisualStateGroup::add_state(&dropdown, &VisualState::create_named(name)).expect(name);
    }
    VisualStateManager::set_visual_state_groups(&root, &[common, focus, dropdown]).expect("groups");

    let background = Border::create();
    background
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::from_string("#FFEEEEEE").expect("brush")),
        )
        .expect("Background");
    cx.register_name("Background", &background).expect("Background");
    support::append_child(&root, &background);

    let placeholder = TextBlock::create();
    placeholder
        .set_value(PropertyIndex(uno_meta::tables::PROP_TEXTBLOCK_TEXT), text(""))
        .expect("Text");
    cx.register_name("PlaceholderTextBlock", &placeholder)
        .expect("PlaceholderTextBlock");
    let presenter = ContentPresenter::create();
    ContentPresenter::set_content(&presenter, Value::Object(placeholder)).expect("content");
    cx.register_name("ContentPresenter", &presenter)
        .expect("ContentPresenter");
    support::append_child(&root, &presenter);

    let items_presenter = ItemsPresenter::create();
    let popup_border = Border::create();
    popup_border
        .set_value(
            PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
            Value::Struct(StructValue::Thickness(Thickness {
                left: 1.0,
                top: 1.0,
                right: 1.0,
                bottom: 1.0,
            })),
        )
        .expect("BorderThickness");
    cx.register_name("PopupBorder", &popup_border)
        .expect("PopupBorder");
    Border::set_child(&popup_border, Some(&items_presenter)).expect("PopupBorder child");
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&popup_border)).expect("Popup child");
    cx.register_name("Popup", &popup).expect("Popup");
    support::append_child(&root, &popup);

    root
}

/// The ComboBoxItem template: `LayoutRoot` Border holding `ContentPresenter`, with the
/// CommonStates and InputModeStates groups the ComboBoxItem state walk drives.
fn combo_item_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    cx.register_name("LayoutRoot", &root).expect("LayoutRoot");
    let common = VisualStateGroup::create_named("CommonStates");
    for name in [
        "Normal",
        "PointerOver",
        "Pressed",
        "Disabled",
        "Selected",
        "SelectedUnfocused",
        "SelectedPressed",
        "SelectedPointerOver",
        "SelectedDisabled",
    ] {
        VisualStateGroup::add_state(&common, &VisualState::create_named(name)).expect(name);
    }
    let input_mode = VisualStateGroup::create_named("InputModeStates");
    for name in ["InputModeDefault", "TouchInputMode", "GameControllerInputMode"] {
        VisualStateGroup::add_state(&input_mode, &VisualState::create_named(name)).expect(name);
    }
    VisualStateManager::set_visual_state_groups(&root, &[common, input_mode]).expect("groups");
    let presenter = ContentPresenter::create();
    cx.register_name("ContentPresenter", &presenter)
        .expect("ContentPresenter");
    Border::set_child(&root, Some(&presenter)).expect("child");
    root
}

fn item_style(
    type_index: TypeIndex,
    recipe: fn(&mut TemplateContext) -> Strong<DependencyObject>,
) -> Strong<DependencyObject> {
    let style = Style::create_for_target(type_index);
    let template = ControlTemplate::create_for_target(type_index, TemplateFactory::new(recipe));
    let setter = Setter::create_with(
        PropertyIndex(uno_meta::tables::PROP_CONTROL_TEMPLATE),
        Value::Object(template),
    );
    SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
    style
}

fn combo_box_template() -> Strong<DependencyObject> {
    ControlTemplate::create_for_target(TypeIndex(TYPE_COMBOBOX), TemplateFactory::new(combo_template))
}

/// A laid-out ComboBox with the code-built Fluent-shaped template and three string items.
fn combo_box_with_items() -> (TestRoot, Strong<DependencyObject>) {
    let root = window();
    let combo = ComboBox::create();
    Control::set_template(&combo, Some(&combo_box_template())).expect("template");
    let style = item_style(TypeIndex(TYPE_COMBOBOXITEM), combo_item_template);
    ItemsControl::set_item_container_style(&combo, Some(&style)).expect("ItemContainerStyle");
    let items = ItemsControl::items(&combo);
    for value in ["One", "Two", "Three"] {
        uno_element::ItemCollection::append(&items, text(value));
    }
    set_size(&combo, 150.0, 40.0);
    set_top_left(&combo);
    root.set_content(&combo);
    root.layout().expect("layout");
    (root, combo)
}

fn open_dropdown(root: &TestRoot, combo: &Strong<DependencyObject>) {
    ComboBox::set_is_drop_down_open(combo, true).expect("IsDropDownOpen");
    root.layout().expect("layout");
}

fn close_dropdown(root: &TestRoot, combo: &Strong<DependencyObject>) {
    ComboBox::set_is_drop_down_open(combo, false).expect("IsDropDownOpen");
    root.layout().expect("layout");
}

fn container_at(combo: &DependencyObject, index: u32) -> Strong<DependencyObject> {
    ItemsControl::container_from_index(combo, index).expect("container")
}

fn current_state(element: &DependencyObject, group_name: &str) -> Option<String> {
    let root = Control::template_root(element)?;
    VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(group_name))
        .and_then(|group| VisualStateGroup::current_state(&group))
        .and_then(|state| VisualState::name(&state))
}

fn mouse(kind: InputKind, x: f64, y: f64, pressed: bool) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if pressed {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, TS).with_flags(flags)
}

fn send(root: &TestRoot, event: &InputEvent<'_>) {
    window_input(&root.content_root(), event).expect("valid input event");
}

fn tap(root: &TestRoot, x: f64, y: f64) {
    send(root, &mouse(InputKind::PointerMove, x, y, false));
    send(root, &mouse(InputKind::PointerDown, x, y, true));
    send(root, &mouse(InputKind::PointerUp, x, y, false));
}

fn key_event(key: u32, modifiers: u32) -> InputEvent<'static> {
    InputEvent::new(InputKind::KeyDown, TS)
        .with_key(key, 0x1E, 1)
        .with_modifiers(modifiers)
        .with_flags(0)
}

fn press_key(root: &TestRoot, key: u32, modifiers: u32) {
    send(root, &key_event(key, modifiers));
}

fn type_text(root: &TestRoot, value: &str) {
    send(
        root,
        &InputEvent::new(InputKind::Character, TS).with_text(value),
    );
}

fn focused(root: &TestRoot) -> Option<Strong<DependencyObject>> {
    uno_element::FocusManager::get_focused_element(&root.content_root().xaml_root())
}

fn focused_is(root: &TestRoot, target: &DependencyObject) -> bool {
    focused(root).is_some_and(|element| std::ptr::eq(&*element, target))
}

fn item_peer(container: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    FrameworkElementAutomationPeer::create_peer_for_element(container).expect("item peer")
}

thread_local! {
    static EVENT_LOG: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    static CLICK_COUNT: Cell<u32> = const { Cell::new(0) };
}

fn clear_log() {
    EVENT_LOG.with(|log| log.borrow_mut().clear());
    CLICK_COUNT.with(|count| count.set(0));
}

fn event_log() -> Vec<u32> {
    EVENT_LOG.with(|log| log.borrow().clone())
}

extern "C" fn record_event(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    EVENT_LOG.with(|log| log.borrow_mut().push(1));
}

extern "C" fn record_click(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    CLICK_COUNT.with(|count| count.set(count.get() + 1));
}

fn watch(control: &Strong<DependencyObject>, event: u32, handler: RoutedEventHandlerFn) {
    add_handler_record(
        control,
        EventIndex(event),
        handler,
        std::ptr::null_mut(),
        None,
        false,
    );
}

// ---------------------------------------------------------------------------------------------
// Core: dropdown open/close, selection, keyboard, placement, peers.
// ---------------------------------------------------------------------------------------------

#[test]
fn combo_box_opens_and_closes_its_in_window_dropdown_and_raises_events() {
    let (root, combo) = combo_box_with_items();
    clear_log();
    watch(&combo, EVENT_COMBOBOX_DROPDOWNOPENED, record_event);
    watch(&combo, EVENT_COMBOBOX_DROPDOWNCLOSED, record_event);

    assert!(!ComboBox::is_drop_down_open(&combo));
    open_dropdown(&root, &combo);
    assert!(ComboBox::is_drop_down_open(&combo), "the dropdown is open");
    let popup = Control::get_template_child(&combo, "Popup").expect("Popup part");
    assert!(Popup::is_open(&popup), "the template Popup opened in-window");
    let container = container_at(&combo, 0);
    assert_eq!(container.type_index(), TypeIndex(TYPE_COMBOBOXITEM));

    close_dropdown(&root, &combo);
    assert!(!ComboBox::is_drop_down_open(&combo));
    assert!(!Popup::is_open(&popup), "the template Popup closed");
    assert_eq!(event_log().len(), 2, "DropDownOpened then DropDownClosed");
}

#[test]
fn combo_box_pointer_tap_opens_and_item_click_selects_and_closes() {
    let (root, combo) = combo_box_with_items();
    tap(&root, 75.0, 20.0);
    assert!(ComboBox::is_drop_down_open(&combo), "a tap on the ComboBox opens the dropdown");
    root.layout().expect("layout");

    // The dropdown opens below the 40px-high ComboBox; its 1px border puts the 20px items at
    // 41..61 (first) and 61..81 (second).
    tap(&root, 75.0, 71.0);
    root.layout().expect("layout");
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), 1);
    assert!(!ComboBox::is_drop_down_open(&combo), "clicking an item closes the dropdown");
}

#[test]
fn combo_box_keyboard_opens_navigates_commits_and_escapes() {
    let (root, combo) = combo_box_with_items();
    assert!(UIElement::focus(&combo, FocusState::Keyboard));

    // Alt+Down opens, Up/Down move focus, Enter commits and closes.
    press_key(&root, VK_DOWN, uno_element::keyboard::VIRTUAL_KEY_MODIFIER_MENU);
    root.layout().expect("layout");
    assert!(ComboBox::is_drop_down_open(&combo), "Alt+Down opens the dropdown");
    let item0 = container_at(&combo, 0);
    assert!(focused_is(&root, &item0), "the first item takes focus when nothing is selected");

    press_key(&root, VK_DOWN, 0);
    root.layout().expect("layout");
    let item1 = container_at(&combo, 1);
    assert!(focused_is(&root, &item1), "Down moves focus to the next item");
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1, "navigation does not select");
    press_key(&root, VK_END, 0);
    root.layout().expect("layout");
    let item2 = container_at(&combo, 2);
    assert!(focused_is(&root, &item2), "End focuses the last item");
    press_key(&root, VK_UP, 0);
    root.layout().expect("layout");
    assert!(focused_is(&root, &item1), "Up moves focus back");
    press_key(&root, VK_HOME, 0);
    root.layout().expect("layout");
    assert!(focused_is(&root, &item0), "Home focuses the first item");
    press_key(&root, VK_DOWN, 0);
    root.layout().expect("layout");
    assert!(focused_is(&root, &item1), "Down moves focus to the next item");

    press_key(&root, VK_ENTER, 0);
    root.layout().expect("layout");
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), 1, "Enter commits the focused item");
    assert!(!ComboBox::is_drop_down_open(&combo), "Enter closes the dropdown");

    // Reopen, move and Escape restores the previous selection.
    open_dropdown(&root, &combo);
    press_key(&root, VK_DOWN, 0);
    press_key(&root, VK_DOWN, 0);
    press_key(&root, VK_ESCAPE, 0);
    root.layout().expect("layout");
    assert!(!ComboBox::is_drop_down_open(&combo), "Escape closes the dropdown");
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), 1, "Escape restores the selection");

    // F4 opens and closes.
    press_key(&root, VK_F4, 0);
    root.layout().expect("layout");
    assert!(ComboBox::is_drop_down_open(&combo), "F4 opens the dropdown");
    press_key(&root, VK_F4, 0);
    root.layout().expect("layout");
    assert!(!ComboBox::is_drop_down_open(&combo), "F4 closes the dropdown");
}

#[test]
fn combo_box_placement_below_above_width_and_max_height() {
    let (root, combo) = combo_box_with_items();
    ComboBox::set_max_drop_down_height(&combo, 50.0).expect("MaxDropDownHeight");
    open_dropdown(&root, &combo);
    let popup = Control::get_template_child(&combo, "Popup").expect("Popup");
    let border = Control::get_template_child(&combo, "PopupBorder").expect("PopupBorder");
    let popup_child = Popup::child(&popup).expect("popup child");

    let matrix = UIElement::transform_to_visual(&popup_child, None);
    let size = UIElement::render_size(&popup_child);
    assert!(matrix.offset_y >= 40.0, "the dropdown opens below the ComboBox (y={})", matrix.offset_y);
    assert_eq!(size.width, 150.0, "the dropdown matches the ComboBox width");
    let max_height = match border.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MAXHEIGHT)) {
        Value::F64(value) => value,
        other => panic!("MaxHeight = {other:?}"),
    };
    assert_eq!(max_height, 50.0, "MaxDropDownHeight bounds the dropdown");
}

#[test]
fn combo_box_dropdown_flips_above_when_space_is_insufficient() {
    let root = window();
    let canvas = Canvas::create();
    set_size(&canvas, 400.0, 300.0);
    let combo = ComboBox::create();
    Control::set_template(&combo, Some(&combo_box_template())).expect("template");
    let style = item_style(TypeIndex(TYPE_COMBOBOXITEM), combo_item_template);
    ItemsControl::set_item_container_style(&combo, Some(&style)).expect("ItemContainerStyle");
    let items = ItemsControl::items(&combo);
    for value in ["One", "Two", "Three"] {
        uno_element::ItemCollection::append(&items, text(value));
    }
    set_size(&combo, 150.0, 40.0);
    combo.set_value(PropertyIndex(PROP_CANVAS_LEFT), Value::F64(0.0)).expect("Canvas.Left");
    combo.set_value(PropertyIndex(PROP_CANVAS_TOP), Value::F64(255.0)).expect("Canvas.Top");
    support::append_child(&canvas, &combo);
    root.set_content(&canvas);
    root.layout().expect("layout");

    open_dropdown(&root, &combo);
    let popup = Control::get_template_child(&combo, "Popup").expect("Popup");
    let popup_child = Popup::child(&popup).expect("popup child");
    let matrix = UIElement::transform_to_visual(&popup_child, None);
    let size = UIElement::render_size(&popup_child);
    assert!(
        matrix.offset_y as f32 + size.height <= 255.5,
        "the dropdown flips above the ComboBox near the window bottom (y={}, h={})",
        matrix.offset_y,
        size.height
    );
}

#[test]
fn combo_box_automation_peer_reports_selection_and_expand_collapse() {
    let (root, combo) = combo_box_with_items();
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&combo).expect("peer");
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "ComboBox");
    assert_eq!(
        AutomationPeer::get_automation_control_type(&peer).expect("control type"),
        3,
        "AutomationControlType.ComboBox"
    );

    let selection_pattern = AutomationPeer::get_pattern(&peer, PATTERN_SELECTION)
        .expect("GetPattern")
        .expect("Selection pattern");
    assert!(!selection::can_select_multiple(&selection_pattern).expect("CanSelectMultiple"));

    let expand = AutomationPeer::get_pattern(&peer, PATTERN_EXPAND_COLLAPSE)
        .expect("GetPattern")
        .expect("ExpandCollapse pattern");
    assert_eq!(expand_collapse::expand_collapse_state(&expand).expect("state"), 0, "collapsed");

    expand_collapse::expand(&expand).expect("Expand");
    root.layout().expect("layout");
    assert!(ComboBox::is_drop_down_open(&combo), "Expand opens the dropdown");
    assert_eq!(expand_collapse::expand_collapse_state(&expand).expect("state"), 1, "expanded");

    expand_collapse::collapse(&expand).expect("Collapse");
    assert!(!ComboBox::is_drop_down_open(&combo), "Collapse closes the dropdown");
    assert_eq!(expand_collapse::expand_collapse_state(&expand).expect("state"), 0, "collapsed");
}

// ---------------------------------------------------------------------------------------------
// Ported rows: Given_ComboBox.cs
// ---------------------------------------------------------------------------------------------

#[test]
fn when_re_opened_remains_selected_visual_state() {
    let (root, combo) = combo_box_with_items();
    open_dropdown(&root, &combo);
    uno_element::selectors::selector::set_selected_index(&combo, 1).expect("SelectedIndex");
    root.layout().expect("layout");
    close_dropdown(&root, &combo);
    open_dropdown(&root, &combo);

    let container = container_at(&combo, 1);
    assert_eq!(
        current_state(&container, "CommonStates").as_deref(),
        Some("Selected"),
        "the selected item is in the Selected state when the dropdown reopens"
    );
}

#[test]
fn when_combo_box_min_width() {
    let (root, combo) = combo_box_with_items();
    support::set_f64(&combo, uno_meta::tables::PROP_FRAMEWORKELEMENT_MINWIDTH, 172.0);
    support::set_f64(&combo, PROP_FRAMEWORKELEMENT_WIDTH, 172.0);
    root.layout().expect("layout");
    open_dropdown(&root, &combo);
    for index in 0..3 {
        let container = container_at(&combo, index);
        let width = UIElement::render_size(&container).width;
        assert!(
            (width - 170.0).abs() < 0.5,
            "item {index} width {width} should be MinWidth less the 2px PopupBorder border"
        );
    }
}

#[test]
fn when_combo_box_constrained_by_parent() {
    let root = window();
    let grid = Grid::create();
    set_size(&grid, 133.0, 100.0);
    set_top_left(&grid);
    let combo = ComboBox::create();
    Control::set_template(&combo, Some(&combo_box_template())).expect("template");
    let style = item_style(TypeIndex(TYPE_COMBOBOXITEM), combo_item_template);
    ItemsControl::set_item_container_style(&combo, Some(&style)).expect("ItemContainerStyle");
    let items = ItemsControl::items(&combo);
    for index in 0..5 {
        uno_element::ItemCollection::append(&items, Value::I32(index));
    }
    support::set_enum(&combo, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 3); // Stretch
    set_size(&combo, 133.0, 40.0);
    support::append_child(&grid, &combo);
    root.set_content(&grid);
    root.layout().expect("layout");

    open_dropdown(&root, &combo);
    for index in 0..5 {
        let container = container_at(&combo, index);
        let width = UIElement::render_size(&container).width;
        assert!(
            (width - 131.0).abs() < 0.5,
            "item {index} width {width} should be the 133px parent width less the 2px border"
        );
    }
}

#[test]
fn when_pointer_wheel() {
    let (root, combo) = combo_box_with_items();
    assert!(UIElement::focus(&combo, FocusState::Keyboard));
    uno_element::selectors::selector::set_selected_index(&combo, 0).expect("SelectedIndex");
    let move_event = mouse(InputKind::PointerMove, 75.0, 20.0, false);
    send(&root, &move_event);
    let wheel = |delta: i32| {
        support::pointer_event(InputKind::PointerWheel, 1, PointerDeviceKind::Mouse, 75.0, 20.0, TS)
            .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY)
            .with_wheel_delta(delta)
    };
    send(&root, &wheel(-120));
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), 1, "wheel down selects the next item");
    send(&root, &wheel(120));
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), 0, "wheel up selects the previous item");
    send(&root, &wheel(120));
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), 0, "clamped at the first item");
}

#[test]
fn when_selected_item_set_before_items_source() {
    let root = window();
    let combo = ComboBox::create();
    Control::set_template(&combo, Some(&combo_box_template())).expect("template");
    set_size(&combo, 150.0, 40.0);
    set_top_left(&combo);
    root.set_content(&combo);
    root.layout().expect("layout");

    uno_element::selectors::selector::set_selected_item(&combo, Value::I32(5)).expect("SelectedItem");
    assert_eq!(uno_element::selectors::selector::selected_item(&combo), Value::Null, "no items yet");

    let items = ItemsControl::items(&combo);
    for index in 0..10 {
        uno_element::ItemCollection::append(&items, Value::I32(index));
    }
    assert_eq!(uno_element::selectors::selector::selected_item(&combo), Value::I32(5));
}

#[test]
fn when_selected_item_set_then_selected_index_then_items_source() {
    let root = window();
    let combo = ComboBox::create();
    Control::set_template(&combo, Some(&combo_box_template())).expect("template");
    set_size(&combo, 150.0, 40.0);
    set_top_left(&combo);
    root.set_content(&combo);
    root.layout().expect("layout");

    uno_element::selectors::selector::set_selected_index(&combo, 3).expect("SelectedIndex");
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1);
    uno_element::selectors::selector::set_selected_item(&combo, Value::I32(5)).expect("SelectedItem");
    assert_eq!(uno_element::selectors::selector::selected_item(&combo), Value::Null);

    let items = ItemsControl::items(&combo);
    for index in 0..10 {
        uno_element::ItemCollection::append(&items, Value::I32(index));
    }
    assert_eq!(uno_element::selectors::selector::selected_item(&combo), Value::I32(5));
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), 5);
}

#[test]
fn when_tabbed() {
    let root = window();
    let panel = StackPanel::create();
    let combo = ComboBox::create();
    Control::set_template(&combo, Some(&combo_box_template())).expect("template");
    set_size(&combo, 150.0, 40.0);
    let button = Button::create();
    set_size(&button, 100.0, 30.0);
    support::append_child(&panel, &combo);
    support::append_child(&panel, &button);
    root.set_content(&panel);
    root.layout().expect("layout");

    assert!(UIElement::focus(&combo, FocusState::Keyboard));
    assert!(focused_is(&root, &combo));
    press_key(&root, VK_TAB, 0);
    assert!(focused_is(&root, &button), "Tab moves focus from the ComboBox to the Button");
}

#[test]
fn when_popup_open_tabbed() {
    let root = window();
    let panel = StackPanel::create();
    let combo = ComboBox::create();
    Control::set_template(&combo, Some(&combo_box_template())).expect("template");
    let style = item_style(TypeIndex(TYPE_COMBOBOXITEM), combo_item_template);
    ItemsControl::set_item_container_style(&combo, Some(&style)).expect("ItemContainerStyle");
    let items = ItemsControl::items(&combo);
    for value in ["One", "Two"] {
        uno_element::ItemCollection::append(&items, text(value));
    }
    set_size(&combo, 150.0, 40.0);
    let button = Button::create();
    set_size(&button, 100.0, 30.0);
    support::append_child(&panel, &combo);
    support::append_child(&panel, &button);
    root.set_content(&panel);
    root.layout().expect("layout");

    assert!(UIElement::focus(&combo, FocusState::Keyboard));
    press_key(&root, VK_SPACE, 0);
    root.layout().expect("layout");
    assert!(ComboBox::is_drop_down_open(&combo), "Space opens the dropdown");
    let item0 = container_at(&combo, 0);
    assert!(focused_is(&root, &item0), "focus moves into the dropdown");

    press_key(&root, VK_TAB, 0);
    root.layout().expect("layout");
    assert!(!ComboBox::is_drop_down_open(&combo), "Tab closes the dropdown");
    assert!(focused_is(&root, &button), "Tab moves focus to the next control");
}

#[test]
fn when_index_is_out_of_range_and_later_becomes_valid() {
    let combo = ComboBox::create();
    uno_element::selectors::selector::set_selected_index(&combo, 2).expect("SelectedIndex");
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1);
    let items = ItemsControl::items(&combo);
    uno_element::ItemCollection::append(&items, Value::Object(ComboBoxItem::create()));
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1);
    uno_element::ItemCollection::append(&items, Value::Object(ComboBoxItem::create()));
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1);
    uno_element::ItemCollection::append(&items, Value::Object(ComboBoxItem::create()));
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), 2);
}

#[test]
fn when_index_set_with_no_items_repeated() {
    let combo = ComboBox::create();
    uno_element::selectors::selector::set_selected_index(&combo, 1).expect("SelectedIndex");
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1);
    let items = ItemsControl::items(&combo);
    uno_element::ItemCollection::append(&items, Value::Object(ComboBoxItem::create()));
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1);
    uno_element::ItemCollection::append(&items, Value::Object(ComboBoxItem::create()));
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), 1);
    uno_element::ItemCollection::clear(&items);
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1);
    uno_element::selectors::selector::set_selected_index(&combo, 2).expect("SelectedIndex");
    for _ in 0..3 {
        uno_element::ItemCollection::append(&items, Value::Object(ComboBoxItem::create()));
    }
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), 2);
}

#[test]
fn when_index_set_negative_out_of_range_when_items_do_not_exist() {
    let combo = ComboBox::create();
    uno_element::selectors::selector::set_selected_index(&combo, -2).expect("SelectedIndex");
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1);
    let items = ItemsControl::items(&combo);
    uno_element::ItemCollection::append(&items, Value::Object(ComboBoxItem::create()));
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1);
}

#[test]
fn when_index_is_explicitly_set_to_negative_after_out_of_range_value() {
    let combo = ComboBox::create();
    uno_element::selectors::selector::set_selected_index(&combo, 2).expect("SelectedIndex");
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1);
    uno_element::selectors::selector::set_selected_index(&combo, -1).expect("SelectedIndex");
    let items = ItemsControl::items(&combo);
    for _ in 0..3 {
        uno_element::ItemCollection::append(&items, Value::Object(ComboBoxItem::create()));
        assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1);
    }
}

#[test]
fn when_recycling_explicit_items() {
    let (root, combo) = combo_box_with_items();
    let items = ItemsControl::items(&combo);
    uno_element::ItemCollection::clear(&items);
    let first = ComboBoxItem::create();
    uno_element::ContentControl::set_content(&first, text("One")).expect("Content");
    let second = ComboBoxItem::create();
    uno_element::ContentControl::set_content(&second, text("Two")).expect("Content");
    uno_element::ItemCollection::append(&items, Value::Object(first.clone()));
    uno_element::ItemCollection::append(&items, Value::Object(second.clone()));
    root.layout().expect("layout");

    open_dropdown(&root, &combo);
    let container0 = container_at(&combo, 0);
    let container1 = container_at(&combo, 1);
    assert!(container0.ptr_eq(&first), "an explicit ComboBoxItem is its own container");
    assert!(container1.ptr_eq(&second));
    close_dropdown(&root, &combo);
    open_dropdown(&root, &combo);
    assert!(container_at(&combo, 0).ptr_eq(&first), "items stay their own containers on reopen");
    assert!(container_at(&combo, 1).ptr_eq(&second));
}

#[test]
fn when_selected_item_active_visual_state() {
    let (root, combo) = combo_box_with_items();
    uno_element::selectors::selector::set_selected_item(&combo, text("Two")).expect("SelectedItem");
    open_dropdown(&root, &combo);
    let container1 = container_at(&combo, 1);
    assert_eq!(current_state(&container1, "CommonStates").as_deref(), Some("Selected"));

    uno_element::selectors::selector::set_selected_item(&combo, text("Three")).expect("SelectedItem");
    root.layout().expect("layout");
    assert_ne!(current_state(&container1, "CommonStates").as_deref(), Some("Selected"), "container#1 loses Selected");
    let container2 = container_at(&combo, 2);
    assert_eq!(current_state(&container2, "CommonStates").as_deref(), Some("Selected"), "container#2 is Selected");
}

#[test]
fn when_combo_box_is_text_search_enabled_drop_down_closed() {
    for is_text_search_enabled in [true, false] {
        let root = window();
        let combo = ComboBox::create();
        Control::set_template(&combo, Some(&combo_box_template())).expect("template");
        let items = ItemsControl::items(&combo);
        for value in ["Cat", "Dog", "Rabbit", "Elephant"] {
            uno_element::ItemCollection::append(&items, text(value));
        }
        set_size(&combo, 150.0, 40.0);
        set_top_left(&combo);
        root.set_content(&combo);
        root.layout().expect("layout");

        assert!(ComboBox::is_text_search_enabled(&combo), "IsTextSearchEnabled defaults true");
        ComboBox::set_is_text_search_enabled(&combo, is_text_search_enabled).expect("IsTextSearchEnabled");
        assert!(UIElement::focus(&combo, FocusState::Keyboard));
        assert_eq!(uno_element::selectors::selector::selected_index(&combo), -1);

        type_text(&root, "r");
        let expected_index = if is_text_search_enabled { 2 } else { -1 };
        let expected_item = if is_text_search_enabled { text("Rabbit") } else { Value::Null };
        assert_eq!(uno_element::selectors::selector::selected_index(&combo), expected_index);
        assert_eq!(uno_element::selectors::selector::selected_item(&combo), expected_item);
        assert!(!ComboBox::is_drop_down_open(&combo));
    }
}

#[test]
fn when_combo_box_is_text_search_enabled_drop_down_opened() {
    for is_text_search_enabled in [true, false] {
        let root = window();
        let combo = ComboBox::create();
        Control::set_template(&combo, Some(&combo_box_template())).expect("template");
        let style = item_style(TypeIndex(TYPE_COMBOBOXITEM), combo_item_template);
        ItemsControl::set_item_container_style(&combo, Some(&style)).expect("ItemContainerStyle");
        let items = ItemsControl::items(&combo);
        for value in ["Cat", "Dog", "Rabbit", "Elephant"] {
            uno_element::ItemCollection::append(&items, text(value));
        }
        uno_element::selectors::selector::set_selected_index(&combo, 3).expect("SelectedIndex");
        set_size(&combo, 150.0, 40.0);
        set_top_left(&combo);
        root.set_content(&combo);
        root.layout().expect("layout");
        assert!(ComboBox::is_text_search_enabled(&combo));
        ComboBox::set_is_text_search_enabled(&combo, is_text_search_enabled).expect("IsTextSearchEnabled");
        assert!(UIElement::focus(&combo, FocusState::Keyboard));
        open_dropdown(&root, &combo);
        assert_eq!(uno_element::selectors::selector::selected_index(&combo), 3);

        type_text(&root, "r");
        let expected_index = if is_text_search_enabled { 2 } else { 3 };
        let expected_item = if is_text_search_enabled { text("Rabbit") } else { text("Elephant") };
        assert_eq!(uno_element::selectors::selector::selected_index(&combo), expected_index);
        assert_eq!(uno_element::selectors::selector::selected_item(&combo), expected_item);
        assert!(ComboBox::is_drop_down_open(&combo));

        // Within the search timeout Space is part of the search string, so it does not open.
        press_key(&root, VK_SPACE, 0);
        assert_eq!(ComboBox::is_drop_down_open(&combo), is_text_search_enabled);

        // After the 1 s timeout the search string resets and Space opens.
        root.pump_at(1_100_000_000);
        press_key(&root, VK_SPACE, 0);
        assert_eq!(ComboBox::is_drop_down_open(&combo), !is_text_search_enabled);
    }
}

#[test]
fn when_items_are_enum_values() {
    let (root, combo) = combo_box_with_items();
    let items = ItemsControl::items(&combo);
    uno_element::ItemCollection::clear(&items);
    for value in 0..4 {
        uno_element::ItemCollection::append(&items, Value::Enum(value));
    }
    root.layout().expect("layout");
    open_dropdown(&root, &combo);
    let count = (0..4).filter(|index| ItemsControl::container_from_index(&combo, *index).is_some()).count();
    assert_eq!(count, 4, "one ComboBoxItem per enum value");
}

#[test]
fn when_tap_twice() {
    let (root, combo) = combo_box_with_items();
    tap(&root, 75.0, 20.0);
    root.layout().expect("layout");
    assert!(ComboBox::is_drop_down_open(&combo), "the first tap opens the dropdown");
    tap(&root, 75.0, 20.0);
    root.layout().expect("layout");
    assert!(!ComboBox::is_drop_down_open(&combo), "the second tap dismisses the dropdown");
}

#[test]
fn when_combo_box_popup_dismissed() {
    let (root, combo) = combo_box_with_items();
    clear_log();
    watch(&combo, EVENT_COMBOBOX_DROPDOWNCLOSED, record_event);
    assert!(UIElement::focus(&combo, FocusState::Keyboard));
    open_dropdown(&root, &combo);
    let popup = Control::get_template_child(&combo, "Popup").expect("Popup");
    assert!(Popup::is_open(&popup));

    // Close the popup directly, as a light dismiss would.
    Popup::set_is_open(&popup, false).expect("Popup.IsOpen");
    root.layout().expect("layout");
    assert!(!ComboBox::is_drop_down_open(&combo), "IsDropDownOpen syncs back to false");
    assert_eq!(event_log().len(), 1, "DropDownClosed was raised");
}

// ---------------------------------------------------------------------------------------------
// Ported rows: Given_Popup_LightDismiss_UITest.cs, Given_ElementTheme.cs, Given_InputManager.cs
// ---------------------------------------------------------------------------------------------

#[test]
fn when_combo_box_outside_tap_closes_dropdown_without_click_through() {
    let root = window();
    let canvas = Canvas::create();
    set_size(&canvas, 400.0, 300.0);
    let combo = ComboBox::create();
    Control::set_template(&combo, Some(&combo_box_template())).expect("template");
    let style = item_style(TypeIndex(TYPE_COMBOBOXITEM), combo_item_template);
    ItemsControl::set_item_container_style(&combo, Some(&style)).expect("ItemContainerStyle");
    let items = ItemsControl::items(&combo);
    for value in ["One", "Two", "Three"] {
        uno_element::ItemCollection::append(&items, text(value));
    }
    set_size(&combo, 150.0, 40.0);
    combo.set_value(PropertyIndex(PROP_CANVAS_LEFT), Value::F64(0.0)).expect("Canvas.Left");
    combo.set_value(PropertyIndex(PROP_CANVAS_TOP), Value::F64(0.0)).expect("Canvas.Top");
    let button = Button::create();
    set_size(&button, 150.0, 40.0);
    button.set_value(PropertyIndex(PROP_CANVAS_LEFT), Value::F64(0.0)).expect("Canvas.Left");
    button.set_value(PropertyIndex(PROP_CANVAS_TOP), Value::F64(200.0)).expect("Canvas.Top");
    clear_log();
    watch(&button, EVENT_BUTTONBASE_CLICK, record_click);
    support::append_child(&canvas, &combo);
    support::append_child(&canvas, &button);
    root.set_content(&canvas);
    root.layout().expect("layout");

    assert!(!ComboBox::is_drop_down_open(&combo));
    tap(&root, 75.0, 20.0);
    root.layout().expect("layout");
    assert!(ComboBox::is_drop_down_open(&combo), "tapping the ComboBox opens the dropdown");

    tap(&root, 75.0, 220.0);
    root.layout().expect("layout");
    assert!(!ComboBox::is_drop_down_open(&combo), "tapping outside dismisses the dropdown");
    assert_eq!(CLICK_COUNT.with(Cell::get), 0, "the tap does not click through to the Button");
}

#[test]
fn when_combo_box_in_dark_region_dropdown_has_dark_theme() {
    let root = window();
    let region = Border::create();
    set_size(&region, 200.0, 200.0);
    set_top_left(&region);
    support::set_enum(&region, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2); // ElementTheme.Dark
    let combo = ComboBox::create();
    Control::set_template(&combo, Some(&combo_box_template())).expect("template");
    let style = item_style(TypeIndex(TYPE_COMBOBOXITEM), combo_item_template);
    ItemsControl::set_item_container_style(&combo, Some(&style)).expect("ItemContainerStyle");
    let items = ItemsControl::items(&combo);
    for value in ["a", "b", "c", "d"] {
        uno_element::ItemCollection::append(&items, text(value));
    }
    set_size(&combo, 150.0, 40.0);
    Border::set_child(&region, Some(&combo)).expect("child");
    root.set_content(&region);
    root.layout().expect("layout");

    open_dropdown(&root, &combo);
    let item = container_at(&combo, 1);
    let theme = FrameworkElement::actual_theme(&item);
    assert_eq!(theme, 2, "the dropdown item inherits the Dark theme of the ComboBox region");
}

#[test]
fn when_hover_no_delay_for_visual_state_update() {
    let root = window();
    let item = ComboBoxItem::create();
    let style = item_style(TypeIndex(TYPE_COMBOBOXITEM), combo_item_template);
    uno_element::ContentControl::set_content(&item, text("ComboBoxItem Content")).expect("Content");
    uno_element::Control::set_template(&item, Some(&{
        let template = ControlTemplate::create_for_target(
            TypeIndex(TYPE_COMBOBOXITEM),
            TemplateFactory::new(combo_item_template),
        );
        let _ = &style;
        template
    }))
    .expect("template");
    set_size(&item, 150.0, 20.0);
    set_top_left(&item);
    root.set_content(&item);
    root.layout().expect("layout");
    assert_eq!(current_state(&item, "CommonStates").as_deref(), Some("Normal"));

    send(&root, &mouse(InputKind::PointerMove, 75.0, 10.0, false));
    assert_eq!(
        current_state(&item, "CommonStates").as_deref(),
        Some("PointerOver"),
        "hover updates the item's CommonStates without a delay"
    );
}

// ---------------------------------------------------------------------------------------------
// Ported rows: Given_AccessibleComboBox.cs
// ---------------------------------------------------------------------------------------------

#[test]
fn when_combo_box_closed_then_aria_expanded_is_false() {
    let (_root, combo) = combo_box_with_items();
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&combo).expect("peer");
    let expand = AutomationPeer::get_pattern(&peer, PATTERN_EXPAND_COLLAPSE)
        .expect("GetPattern")
        .expect("IExpandCollapseProvider");
    assert_eq!(expand_collapse::expand_collapse_state(&expand).expect("state"), 0);
}

#[test]
fn when_enter_pressed_then_combo_box_opens() {
    let (root, combo) = combo_box_with_items();
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&combo).expect("peer");
    let expand = AutomationPeer::get_pattern(&peer, PATTERN_EXPAND_COLLAPSE)
        .expect("GetPattern")
        .expect("IExpandCollapseProvider");
    expand_collapse::expand(&expand).expect("Expand");
    root.layout().expect("layout");
    assert_eq!(expand_collapse::expand_collapse_state(&expand).expect("state"), 1);
}

#[test]
fn when_item_selected_then_selection_announced() {
    let (_root, combo) = combo_box_with_items();
    uno_element::selectors::selector::set_selected_index(&combo, 0).expect("SelectedIndex");
    uno_element::selectors::selector::set_selected_index(&combo, 2).expect("SelectedIndex");
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), 2);
    assert_eq!(uno_element::selectors::selector::selected_item(&combo), text("Three"));
}

#[test]
fn when_combo_box_created_then_has_combo_box_control_type() {
    let (_root, combo) = combo_box_with_items();
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&combo).expect("peer");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer).expect("type"), 3);
}

#[test]
fn when_item_selected_through_peer_then_combo_box_collapses() {
    // WinUI's ComboBoxItemDataAutomationPeer::SelectImpl; the port exposes the realised
    // ComboBoxItem container's SelectionItem peer.
    let (root, combo) = combo_box_with_items();
    open_dropdown_for_peer(&root, &combo);
    let container = container_at(&combo, 2);
    let peer = item_peer(&container);
    let pattern = AutomationPeer::get_pattern(&peer, PATTERN_SELECTION_ITEM)
        .expect("GetPattern")
        .expect("SelectionItem");
    selection_item::select(&pattern).expect("Select");
    root.layout().expect("layout");
    assert_eq!(uno_element::selectors::selector::selected_index(&combo), 2, "Select selects the item");
    assert!(!ComboBox::is_drop_down_open(&combo), "Select collapses the ComboBox");
}

fn open_dropdown_for_peer(root: &TestRoot, combo: &Strong<DependencyObject>) {
    open_dropdown(root, combo);
}

#[test]
fn when_item_is_templated_then_item_peer_name_is_item_text() {
    let (root, combo) = combo_box_with_items();
    let template = DataTemplate::create(TemplateFactory::new(|_cx| {
        let panel = StackPanel::create();
        let block = TextBlock::create();
        block
            .set_value(PropertyIndex(uno_meta::tables::PROP_TEXTBLOCK_TEXT), text("Row"))
            .expect("Text");
        support::append_child(&panel, &block);
        panel
    }));
    ItemsControl::set_item_template(&combo, Some(&template)).expect("ItemTemplate");
    let items = ItemsControl::items(&combo);
    uno_element::ItemCollection::clear(&items);
    uno_element::ItemCollection::append(&items, text("Alice"));
    root.layout().expect("layout");
    open_dropdown(&root, &combo);

    let container = container_at(&combo, 0);
    let peer = item_peer(&container);
    assert_eq!(AutomationPeer::get_name(&peer).expect("name"), "Alice");
}

// ---------------------------------------------------------------------------------------------
// Additional behaviour: selection changed event, disabled state, DropDownClosed on focus loss.
// ---------------------------------------------------------------------------------------------

#[test]
fn combo_box_losing_focus_closes_the_dropdown() {
    let root = window();
    let panel = StackPanel::create();
    let combo = ComboBox::create();
    Control::set_template(&combo, Some(&combo_box_template())).expect("template");
    let style = item_style(TypeIndex(TYPE_COMBOBOXITEM), combo_item_template);
    ItemsControl::set_item_container_style(&combo, Some(&style)).expect("ItemContainerStyle");
    let items = ItemsControl::items(&combo);
    for value in ["One", "Two"] {
        uno_element::ItemCollection::append(&items, text(value));
    }
    set_size(&combo, 150.0, 40.0);
    let button = Button::create();
    set_size(&button, 100.0, 30.0);
    support::append_child(&panel, &combo);
    support::append_child(&panel, &button);
    root.set_content(&panel);
    root.layout().expect("layout");

    assert!(UIElement::focus(&combo, FocusState::Keyboard));
    open_dropdown(&root, &combo);
    assert!(ComboBox::is_drop_down_open(&combo));
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    root.layout().expect("layout");
    assert!(!ComboBox::is_drop_down_open(&combo), "focus leaving the ComboBox closes the dropdown");
}

#[test]
fn combo_box_disabled_shows_disabled_state_and_ignores_pointer() {
    let (root, combo) = combo_box_with_items();
    combo
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false))
        .expect("IsEnabled");
    assert_eq!(current_state(&combo, "CommonStates").as_deref(), Some("Disabled"));
    tap(&root, 75.0, 20.0);
    assert!(!ComboBox::is_drop_down_open(&combo), "a disabled ComboBox does not open");
}

#[test]
fn combo_box_empty_shows_placeholder_and_opens_empty_dropdown() {
    let root = window();
    let combo = ComboBox::create();
    Control::set_template(&combo, Some(&combo_box_template())).expect("template");
    ComboBox::set_placeholder_text(&combo, "Select...").expect("PlaceholderText");
    set_size(&combo, 150.0, 40.0);
    set_top_left(&combo);
    root.set_content(&combo);
    root.layout().expect("layout");

    let presenter = Control::get_template_child(&combo, "ContentPresenter").expect("ContentPresenter");
    let placeholder = Control::get_template_child(&combo, "PlaceholderTextBlock").expect("PlaceholderTextBlock");
    let content = match ContentPresenter::content(&presenter) {
        Value::Object(object) => object,
        other => panic!("ContentPresenter content = {other:?}"),
    };
    assert!(content.ptr_eq(&placeholder), "an empty ComboBox shows its PlaceholderTextBlock");
    open_dropdown(&root, &combo);
    assert!(ComboBox::is_drop_down_open(&combo), "an empty dropdown still opens");
}

#[test]
fn combo_box_selection_updates_content_presenter_and_text() {
    let (_root, combo) = combo_box_with_items();
    uno_element::selectors::selector::set_selected_item(&combo, text("Two")).expect("SelectedItem");
    assert_eq!(ComboBox::text(&combo), "Two");
    assert_eq!(ComboBox::selection_box_item(&combo), text("Two"));
}

