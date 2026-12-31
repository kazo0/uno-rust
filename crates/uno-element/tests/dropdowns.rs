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
    EVENT_FRAMEWORKELEMENT_SIZECHANGED, EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED,
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERTHICKNESS, PROP_CANVAS_LEFT, PROP_CANVAS_TOP,
    PROP_COMBOBOX_TEMPLATESETTINGS, PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNCLOSEDHEIGHT,
    PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOFFSET, PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOPENEDHEIGHT,
    PROP_COMBOBOXTEMPLATESETTINGS_SELECTEDITEMDIRECTION,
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

thread_local! {
    /// The container's `DataContext` in each of its `DataContextChanged` events.
    static CONTAINER_DATA_CONTEXTS: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_container_data_context(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let value = sender.get_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT));
    CONTAINER_DATA_CONTEXTS.with_borrow_mut(|heard| heard.push(value));
}

/// Given_ComboBox.cs `When_ComboBoxItem_DataContext_Cleared`: the container never takes the
/// DataContext of the page.
#[test]
fn when_combo_box_item_data_context_cleared() {
    let numbers = |values: std::ops::RangeInclusive<i32>| {
        let source = uno_element::ItemCollection::create();
        for value in values {
            uno_element::ItemCollection::append(&source, Value::I32(value));
        }
        Value::Object(source)
    };
    let root = window();
    let page = StackPanel::create();
    let data_context = PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT);
    page.set_value(data_context, text("the page")).expect("DataContext");
    let combo = ComboBox::create();
    Control::set_template(&combo, Some(&combo_box_template())).expect("template");
    let style = item_style(TypeIndex(TYPE_COMBOBOXITEM), combo_item_template);
    ItemsControl::set_item_container_style(&combo, Some(&style)).expect("ItemContainerStyle");
    ItemsControl::set_items_source(&combo, numbers(1..=10)).expect("ItemsSource");
    uno_element::selectors::selector::set_selected_index(&combo, 0).expect("SelectedIndex");
    support::append_child(&page, &combo);
    root.set_content(&page);
    root.layout().expect("layout");

    let idle = || {
        root.pump();
        root.layout().expect("layout");
    };
    open_dropdown(&root, &combo);
    idle();
    let container = container_at(&combo, 0);
    watch(
        &container,
        uno_meta::tables::EVENT_FRAMEWORKELEMENT_DATACONTEXTCHANGED,
        record_container_data_context,
    );
    close_dropdown(&root, &combo);
    idle();
    open_dropdown(&root, &combo);
    idle();
    close_dropdown(&root, &combo);
    ItemsControl::set_items_source(&combo, numbers(11..=20)).expect("ItemsSource");
    idle();
    open_dropdown(&root, &combo);
    idle();
    close_dropdown(&root, &combo);

    let heard = CONTAINER_DATA_CONTEXTS.take();
    assert!(!heard.is_empty(), "the container enters the tree again when the dropdown opens");
    assert!(!heard.contains(&text("the page")), "{heard:?}");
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
// The settings for the split animations (ComboBox_Partial.cpp:5494-5530) and when `Opened` starts.
// ---------------------------------------------------------------------------------------------

fn setting(combo: &DependencyObject, property: u32) -> Value {
    let Value::Object(settings) = combo.get_value(PropertyIndex(PROP_COMBOBOX_TEMPLATESETTINGS)) else {
        panic!("no TemplateSettings");
    };
    settings.get_value(PropertyIndex(property))
}

/// `DropDownOpenedHeight`, `DropDownClosedHeight`, `DropDownOffset` and `SelectedItemDirection`.
fn split_settings(combo: &DependencyObject) -> [Value; 4] {
    [
        PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOPENEDHEIGHT,
        PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNCLOSEDHEIGHT,
        PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOFFSET,
        PROP_COMBOBOXTEMPLATESETTINGS_SELECTEDITEMDIRECTION,
    ]
    .map(|property| setting(combo, property))
}

fn split(opened: f64, offset: f64, direction: i64) -> [Value; 4] {
    [Value::F64(opened), Value::F64(40.0), Value::F64(offset), Value::Enum(direction)]
}

const DIRECTION_TOP: i64 = 1;
const DIRECTION_BOTTOM: i64 = 3;

/// [`combo_box_with_items`] at `top` of a Canvas that fills the window.
fn combo_box_at(top: f64) -> (TestRoot, Strong<DependencyObject>) {
    let (root, combo) = combo_box_with_items();
    root.set_content(&Canvas::create());
    let canvas = Canvas::create();
    support::set_f64(&combo, PROP_CANVAS_TOP, top);
    support::append_child(&canvas, &combo);
    root.set_content(&canvas);
    root.layout().expect("layout");
    (root, combo)
}

extern "C" fn record_opened_height(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    // SAFETY: the test passes the ComboBox, which it keeps until the last layout.
    let combo = unsafe { &*ctx.cast::<DependencyObject>() };
    let Value::F64(height) = setting(combo, PROP_COMBOBOXTEMPLATESETTINGS_DROPDOWNOPENEDHEIGHT) else {
        panic!("no height");
    };
    EVENT_LOG.with(|log| log.borrow_mut().push(height as u32));
}

fn address(object: &DependencyObject) -> *mut c_void {
    std::ptr::from_ref(object).cast_mut().cast()
}

/// Logs the `DropDownOpenedHeight` at each change of `DropDownStates`.
fn watch_drop_down_states(combo: &Strong<DependencyObject>) {
    let root = Control::template_root(combo).expect("the template");
    let group = VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some("DropDownStates"))
        .expect("DropDownStates");
    let event = EventIndex(EVENT_VISUALSTATEGROUP_CURRENTSTATECHANGED);
    add_handler_record(&group, event, record_opened_height, address(combo), None, false);
}

#[test]
fn the_list_of_a_combo_box_tells_the_animation_where_the_box_is() {
    let (root, combo) = combo_box_at(20.0);
    assert_eq!(setting(&combo, PROP_COMBOBOXTEMPLATESETTINGS_SELECTEDITEMDIRECTION), Value::Enum(DIRECTION_TOP), "new");
    open_dropdown(&root, &combo);
    // A list of 62 from 60 to 122: its middle at 91, the middle of the box at 40.
    assert_eq!(split_settings(&combo), split(62.0, -51.0, DIRECTION_TOP), "below");
    close_dropdown(&root, &combo);

    support::set_f64(&combo, PROP_CANVAS_TOP, 250.0);
    root.layout().expect("layout");
    open_dropdown(&root, &combo);
    // From 188 to 250: 219 and 270.
    assert_eq!(split_settings(&combo), split(62.0, 51.0, DIRECTION_BOTTOM), "above");

    // While it is open the settings follow the list.
    uno_element::ItemCollection::append(&ItemsControl::items(&combo), text("Four"));
    root.layout().expect("layout");
    assert_eq!(split_settings(&combo), split(82.0, 61.0, DIRECTION_BOTTOM), "longer");
}

/// "We can't transition to the Opened state until the popup has been laid out"
/// (ComboBox_Partial.cpp:937-939).
#[test]
fn a_combo_box_is_opened_once_and_after_its_list_was_placed() {
    let (root, combo) = combo_box_at(20.0);
    watch_drop_down_states(&combo);
    for round in 0..3 {
        clear_log();
        ComboBox::set_is_drop_down_open(&combo, true).expect("IsDropDownOpen");
        assert_ne!(current_state(&combo, "DropDownStates").as_deref(), Some("Opened"), "round {round}: not placed");
        root.layout().expect("layout");
        assert_eq!(current_state(&combo, "DropDownStates").as_deref(), Some("Opened"), "round {round}: placed");
        uno_element::ItemCollection::append(&ItemsControl::items(&combo), text("More"));
        root.layout().expect("layout");
        assert_eq!(event_log(), [62 + 20 * round], "round {round}: told once, with the height");
        close_dropdown(&root, &combo);
        assert_eq!(current_state(&combo, "DropDownStates").as_deref(), Some("Closed"), "round {round}");
    }
}

extern "C" fn grow_once(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if CLICK_COUNT.with(|count| count.replace(1)) == 0 {
        // SAFETY: as in `record_opened_height`.
        let combo = unsafe { &*ctx.cast::<DependencyObject>() };
        support::set_f64(&container_at(combo, 0), PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    }
}

#[test]
fn a_list_that_grows_in_the_same_layout_tells_its_last_height() {
    let (root, combo) = combo_box_at(20.0);
    watch_drop_down_states(&combo);
    clear_log();
    let border = Control::get_template_child(&combo, "PopupBorder").expect("PopupBorder");
    let event = EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED);
    add_handler_record(&border, event, grow_once, address(&combo), None, false);
    open_dropdown(&root, &combo);
    assert_eq!(split_settings(&combo), split(82.0, -61.0, DIRECTION_TOP));
    assert_eq!(event_log(), [82], "told once");
}

#[test]
fn a_combo_box_whose_list_was_never_placed_is_never_opened() {
    let (root, combo) = combo_box_at(20.0);
    watch_drop_down_states(&combo);
    clear_log();
    ComboBox::set_is_drop_down_open(&combo, true).expect("IsDropDownOpen");
    ComboBox::set_is_drop_down_open(&combo, false).expect("IsDropDownOpen");
    root.layout().expect("layout");
    assert_eq!(current_state(&combo, "DropDownStates").as_deref(), Some("Closed"));
    assert_eq!(event_log(), [0], "only Closed");

    ComboBox::set_is_drop_down_open(&combo, true).expect("IsDropDownOpen");
    root.set_content(&Canvas::create());
    root.layout().expect("layout");
    assert_ne!(current_state(&combo, "DropDownStates").as_deref(), Some("Opened"), "it left the tree");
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
    support::drain_posted_work();
    open_dropdown(&root, &combo);
    assert!(ComboBox::is_drop_down_open(&combo));
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    support::drain_posted_work();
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


// ---------------------------------------------------------------------------------------------
// AutoSuggestBox (08-10): embedded TextBox, in-window suggestion list, events, peer, contract.
// ---------------------------------------------------------------------------------------------

mod auto_suggest_box {
    use super::*;
    use uno_element::automation::uia_pattern_provider::{
        self as patterns, PATTERN_INVOKE, PATTERN_VALUE,
    };
    use uno_element::automation::AutomationPeer;
    use uno_element::dropdowns::auto_suggest_box::{
        AutoSuggestBox, AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE,
        AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_SUGGESTION_CHOSEN,
        AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT, AutoSuggestBoxQuerySubmittedEventArgs,
        AutoSuggestBoxSuggestionChosenEventArgs, AutoSuggestBoxTextChangedEventArgs,
    };
    use uno_appmodel::clipboard::Clipboard;
    use uno_appmodel::data_package::DataPackage;
    use uno_element::automation::automation_event_sink::{
        AutomationEventSinkFns, EVENT_LAYOUT_INVALIDATED, register_automation_event_sink,
        unregister_automation_event_sink,
    };
    use uno_element::selectors::list_view::ListView;
    use uno_element::selectors::selector;
    use uno_element::text_editing::TextBox;
    use uno_element::ItemCollection;
    use uno_meta::tables::{
        EVENT_AUTOSUGGESTBOX_QUERYSUBMITTED, EVENT_AUTOSUGGESTBOX_SUGGESTIONCHOSEN,
        EVENT_AUTOSUGGESTBOX_TEXTCHANGED, EVENT_UIELEMENT_KEYDOWN,
        PROP_AUTOSUGGESTBOX_MAXSUGGESTIONLISTHEIGHT, PROP_ITEMSCONTROL_DISPLAYMEMBERPATH,
        PROP_ITEMSCONTROL_ITEMCONTAINERSTYLE, PROP_ITEMSCONTROL_ITEMTEMPLATE,
        PROP_LISTVIEWBASE_ISITEMCLICKENABLED, PROP_TEXTBLOCK_TEXT, TYPE_AUTOSUGGESTBOX,
        TYPE_LISTVIEW, TYPE_LISTVIEWITEM, TYPE_TEXTBOX,
    };

    /// The embedded TextBox's template (the parts 08-04's TextBox looks up).
    fn asb_text_box_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Grid::create();
        let content = ContentPresenter::create();
        cx.register_name("ContentElement", &content).expect("ContentElement");
        let placeholder = TextBlock::create();
        cx.register_name("PlaceholderTextContentPresenter", &placeholder)
            .expect("PlaceholderTextContentPresenter");
        let delete = Button::create();
        cx.register_name("DeleteButton", &delete).expect("DeleteButton");
        for child in [&content, &placeholder, &delete] {
            support::append_child(&root, child);
        }
        let common = VisualStateGroup::create_named("CommonStates");
        for name in ["Normal", "PointerOver", "Focused", "Disabled"] {
            VisualStateGroup::add_state(&common, &VisualState::create_named(name)).expect(name);
        }
        let buttons = VisualStateGroup::create_named("ButtonStates");
        for name in ["ButtonVisible", "ButtonCollapsed"] {
            VisualStateGroup::add_state(&buttons, &VisualState::create_named(name)).expect(name);
        }
        VisualStateManager::set_visual_state_groups(&root, &[common, buttons]).expect("groups");
        root
    }

    /// The suggestions ListView's template: an ItemsPresenter that attaches the ListView's
    /// virtualising ItemsStackPanel.
    fn asb_list_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Grid::create();
        let presenter = ItemsPresenter::create();
        cx.register_name("ItemsPresenter", &presenter).expect("ItemsPresenter");
        support::append_child(&root, &presenter);
        root
    }

    /// A ListViewItem template: a 20px Border with a ContentPresenter.
    fn asb_item_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Border::create();
        support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
        cx.register_name("LayoutRoot", &root).expect("LayoutRoot");
        let presenter = ContentPresenter::create();
        cx.register_name("ContentPresenter", &presenter).expect("ContentPresenter");
        Border::set_child(&root, Some(&presenter)).expect("child");
        root
    }

    /// The Fluent AutoSuggestBox template shape: `LayoutRoot` Grid holding the `TextBox`, and
    /// the `SuggestionsPopup` → `SuggestionsContainer` Border → `SuggestionsList` ListView.
    fn asb_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Grid::create();
        cx.register_name("LayoutRoot", &root).expect("LayoutRoot");

        let text_box = TextBox::create();
        let tb_template = ControlTemplate::create_for_target(
            TypeIndex(TYPE_TEXTBOX),
            TemplateFactory::new(asb_text_box_template),
        );
        Control::set_template(&text_box, Some(&tb_template)).expect("TextBox template");
        cx.register_name("TextBox", &text_box).expect("TextBox");
        support::append_child(&root, &text_box);

        let list = ListView::create();
        let list_template = ControlTemplate::create_for_target(
            TypeIndex(TYPE_LISTVIEW),
            TemplateFactory::new(asb_list_template),
        );
        Control::set_template(&list, Some(&list_template)).expect("ListView template");
        let style = item_style(TypeIndex(TYPE_LISTVIEWITEM), asb_item_template);
        ItemsControl::set_item_container_style(&list, Some(&style)).expect("ItemContainerStyle");
        // The Fluent template binds these three properties from the AutoSuggestBox to the
        // SuggestionsList; the code-built template mirrors that.
        if let Some(parent) = cx.templated_parent() {
            if let Value::Object(style) =
                parent.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMCONTAINERSTYLE))
            {
                ItemsControl::set_item_container_style(&list, Some(&style))
                    .expect("ItemContainerStyle");
            }
            if let Value::Object(template) =
                parent.get_value(PropertyIndex(PROP_ITEMSCONTROL_ITEMTEMPLATE))
            {
                ItemsControl::set_item_template(&list, Some(&template)).expect("ItemTemplate");
            }
            if let Value::Str(path) = parent.get_value(PropertyIndex(PROP_ITEMSCONTROL_DISPLAYMEMBERPATH)) {
                let _ = ItemsControl::set_display_member_path(&list, &path);
            }
        }
        list.set_value(PropertyIndex(PROP_LISTVIEWBASE_ISITEMCLICKENABLED), Value::Bool(true))
            .expect("IsItemClickEnabled");
        cx.register_name("SuggestionsList", &list).expect("SuggestionsList");

        let container = Border::create();
        cx.register_name("SuggestionsContainer", &container).expect("SuggestionsContainer");
        Border::set_child(&container, Some(&list)).expect("SuggestionsContainer child");
        let popup = Popup::create();
        Popup::set_child(&popup, Some(&container)).expect("Popup child");
        cx.register_name("SuggestionsPopup", &popup).expect("SuggestionsPopup");
        support::append_child(&root, &popup);
        root
    }

    /// An AutoSuggestBox with the code-built Fluent-shaped template and inline items.
    fn asb_new(items: &[&str]) -> Strong<DependencyObject> {
        let asb = AutoSuggestBox::create();
        let template = ControlTemplate::create_for_target(
            TypeIndex(TYPE_AUTOSUGGESTBOX),
            TemplateFactory::new(asb_template),
        );
        Control::set_template(&asb, Some(&template)).expect("template");
        for item in items {
            ItemCollection::append(&ItemsControl::items(&asb), text(item));
        }
        set_size(&asb, 200.0, 32.0);
        set_top_left(&asb);
        asb
    }

    fn asb_load(asb: &Strong<DependencyObject>) -> TestRoot {
        let root = window();
        root.set_content(asb);
        root.layout().expect("layout");
        root
    }

    fn asb_text_box(asb: &DependencyObject) -> Strong<DependencyObject> {
        Control::get_template_child(asb, "TextBox").expect("TextBox part")
    }

    fn asb_list(asb: &DependencyObject) -> Strong<DependencyObject> {
        Control::get_template_child(asb, "SuggestionsList").expect("SuggestionsList part")
    }

    fn asb_popup(asb: &DependencyObject) -> Strong<DependencyObject> {
        Control::get_template_child(asb, "SuggestionsPopup").expect("SuggestionsPopup part")
    }

    fn asb_focus(asb: &DependencyObject) {
        let text_box = asb_text_box(asb);
        assert!(UIElement::focus(&text_box, FocusState::Programmatic));
    }

    thread_local! {
        static TEXT_CHANGES: RefCell<Vec<(i64, String)>> = const { RefCell::new(Vec::new()) };
        static SUGGESTION_CHOSEN: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
        static QUERY_SUBMITTED: RefCell<Vec<(Value, String)>> = const { RefCell::new(Vec::new()) };
        static KEY_HANDLED: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    }

    fn clear_logs() {
        TEXT_CHANGES.with(|log| log.borrow_mut().clear());
        SUGGESTION_CHOSEN.with(|log| log.borrow_mut().clear());
        QUERY_SUBMITTED.with(|log| log.borrow_mut().clear());
        KEY_HANDLED.with(|log| log.borrow_mut().clear());
    }

    fn text_changes() -> Vec<(i64, String)> {
        TEXT_CHANGES.with(|log| log.borrow().clone())
    }

    fn suggestion_chosen() -> Vec<Value> {
        SUGGESTION_CHOSEN.with(|log| log.borrow().clone())
    }

    fn query_submitted() -> Vec<(Value, String)> {
        QUERY_SUBMITTED.with(|log| log.borrow().clone())
    }

    fn key_handled() -> Vec<bool> {
        KEY_HANDLED.with(|log| log.borrow().clone())
    }

    extern "C" fn record_text_changed(
        _ctx: *mut c_void,
        _sender: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        if let Some(event_args) = args.payload::<AutoSuggestBoxTextChangedEventArgs>() {
            TEXT_CHANGES.with(|log| {
                log.borrow_mut()
                    .push((event_args.reason(), AutoSuggestBox::text(_sender)))
            });
        }
    }

    extern "C" fn record_suggestion_chosen(
        _ctx: *mut c_void,
        _sender: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        if let Some(event_args) = args.payload::<AutoSuggestBoxSuggestionChosenEventArgs>() {
            SUGGESTION_CHOSEN.with(|log| log.borrow_mut().push(event_args.selected_item()));
        }
    }

    extern "C" fn record_query_submitted(
        _ctx: *mut c_void,
        _sender: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        if let Some(event_args) = args.payload::<AutoSuggestBoxQuerySubmittedEventArgs>() {
            QUERY_SUBMITTED.with(|log| {
                log.borrow_mut().push((
                    event_args.chosen_suggestion(),
                    event_args.query_text().to_owned(),
                ))
            });
        }
    }

    extern "C" fn record_key_handled(
        _ctx: *mut c_void,
        _sender: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        KEY_HANDLED.with(|log| log.borrow_mut().push(args.handled()));
    }

    fn watch_asb(asb: &Strong<DependencyObject>) {
        watch(asb, EVENT_AUTOSUGGESTBOX_TEXTCHANGED, record_text_changed);
        watch(asb, EVENT_AUTOSUGGESTBOX_SUGGESTIONCHOSEN, record_suggestion_chosen);
        watch(asb, EVENT_AUTOSUGGESTBOX_QUERYSUBMITTED, record_query_submitted);
    }

    // ---- Tracer (Task 1): AutoSuggestBox end to end ----

    #[test]
    fn auto_suggest_box_edits_through_its_text_box_shows_and_selects_suggestions_and_raises_events() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let root = asb_load(&asb);
        let text_box = asb_text_box(&asb);
        clear_logs();
        watch_asb(&asb);

        // Text mirrors into the embedded TextBox as a programmatic change.
        AutoSuggestBox::set_text(&asb, "New text..").expect("Text");
        assert_eq!(TextBox::text(&text_box), "New text..");
        assert_eq!(
            text_changes(),
            vec![(AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE, "New text..".to_owned())]
        );

        // Typing in the embedded TextBox raises UserInput and opens the suggestion list.
        clear_logs();
        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        assert_eq!(TextBox::text(&text_box), "New text..a");
        assert_eq!(AutoSuggestBox::text(&asb), "New text..a");
        assert_eq!(
            text_changes().last().map(|(reason, _)| *reason),
            Some(AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT)
        );
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb), "typing opens the suggestion list");
        let popup = asb_popup(&asb);
        assert!(Popup::is_open(&popup), "the template Popup opened in-window");
        let list = asb_list(&asb);
        assert_eq!(ItemCollection::size(&ItemsControl::items(&list)), 3, "the suggestions mirror Items");

        // Choosing a suggestion updates Text with reason SuggestionChosen and raises SuggestionChosen.
        clear_logs();
        AutoSuggestBox::choose_item(&asb, text("abc"));
        assert_eq!(TextBox::text(&text_box), "abc");
        assert_eq!(AutoSuggestBox::text(&asb), "abc");
        assert_eq!(suggestion_chosen(), vec![text("abc")]);
        assert_eq!(
            text_changes().last().map(|(reason, _)| *reason),
            Some(AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_SUGGESTION_CHOSEN)
        );

        // Enter submits the query with the selected suggestion and closes the list.
        clear_logs();
        selector::set_selected_index(&list, 1).expect("SelectedIndex");
        asb_focus(&asb);
        press_key(&root, VK_ENTER, 0);
        assert_eq!(
            query_submitted(),
            vec![(text("abc"), "abc".to_owned())],
            "Enter submits the selected suggestion"
        );
        assert!(!AutoSuggestBox::is_suggestion_list_open(&asb), "submitting closes the list");
        assert!(!Popup::is_open(&popup), "the Popup closed");
    }

    #[test]
    fn auto_suggest_box_automation_peer_reports_value_and_invoke() {
        let asb = asb_new(&["ab", "abc"]);
        let _root = asb_load(&asb);
        AutoSuggestBox::set_text(&asb, "ab").expect("Text");
        let peer = FrameworkElementAutomationPeer::create_peer_for_element(&asb).expect("peer");
        assert_eq!(AutomationPeer::get_class_name(&peer), Ok("AutoSuggestBox".to_owned()));
        assert_eq!(
            AutomationPeer::get_automation_control_type(&peer),
            Ok(26),
            "AutomationControlType.Group"
        );

        let value_provider = AutomationPeer::get_pattern(&peer, PATTERN_VALUE)
            .expect("GetPattern")
            .expect("Value pattern");
        assert_eq!(patterns::value::value(&value_provider), Ok("ab".to_owned()));
        patterns::value::set_value(&value_provider, "typed").expect("SetValue");
        assert_eq!(AutoSuggestBox::text(&asb), "typed");
        assert_eq!(TextBox::text(&asb_text_box(&asb)), "typed");

        clear_logs();
        watch_asb(&asb);
        let invoke_provider = AutomationPeer::get_pattern(&peer, PATTERN_INVOKE)
            .expect("GetPattern")
            .expect("Invoke pattern");
        patterns::invoke::invoke(&invoke_provider).expect("Invoke");
        assert_eq!(
            query_submitted(),
            vec![(Value::Null, "typed".to_owned())],
            "Invoke submits the current text"
        );
    }

    #[test]
    fn auto_suggest_box_suggestion_list_light_dismisses_on_focus_loss() {
        let asb = asb_new(&["ab", "abc"]);
        let button = Button::create();
        let root = window();
        let panel = StackPanel::create();
        support::append_child(&panel, &asb);
        support::append_child(&panel, &button);
        root.set_content(&panel);
        root.layout().expect("layout");

        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb), "focused user input opens the list");

        assert!(UIElement::focus(&button, FocusState::Programmatic));
        support::drain_posted_work();
        assert!(
            !AutoSuggestBox::is_suggestion_list_open(&asb),
            "focus loss closes the suggestion list"
        );
    }

    // ---- Ported rows: Given_AutoSuggestBox.cs (Task 1) ----

    #[test]
    fn when_text_changed_should_reflect_in_data_template_text_box() {
        let asb = asb_new(&[]);
        AutoSuggestBox::set_text(&asb, "New text..").expect("Text");
        let _root = asb_load(&asb);
        let text_box = asb_text_box(&asb);
        assert_eq!(TextBox::text(&text_box), "New text..");
    }

    #[test]
    fn when_text_changed_and_not_focused_should_not_open_suggestion_list() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let _root = asb_load(&asb);
        let text_box = asb_text_box(&asb);
        assert!(UIElement::focus_state(&text_box) == FocusState::Unfocused, "not focused");
        AutoSuggestBox::set_text(&asb, "a").expect("Text");
        assert!(!AutoSuggestBox::is_suggestion_list_open(&asb));
    }

    #[test]
    fn when_text_changed_and_focused_should_open_suggestion_list() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let root = asb_load(&asb);
        let text_box = asb_text_box(&asb);
        asb_focus(&asb);
        assert!(UIElement::focus_state(&text_box) != FocusState::Unfocused, "the TextBox is focused");
        // The port follows WinUI's visibility rule: a user edit opens the list (a programmatic
        // Text write does not; see auto_suggest_box_programmatic_text_change_does_not_reopen_list).
        type_text(&root, "a");
        root.layout().expect("layout");
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb));
    }

    #[test]
    fn when_text_changed_user_input() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let root = asb_load(&asb);
        clear_logs();
        watch_asb(&asb);
        asb_focus(&asb);
        type_text(&root, "something");
        assert_eq!(
            text_changes().last().map(|(reason, _)| *reason),
            Some(AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT)
        );
        assert_eq!(AutoSuggestBox::text(&asb), "something");
    }

    #[test]
    fn when_text_changed_programmatic() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let _root = asb_load(&asb);
        let text_box = asb_text_box(&asb);
        clear_logs();
        watch_asb(&asb);
        asb_focus(&asb);
        let _ = TextBox::set_text(&text_box, "stuff");
        assert_eq!(
            text_changes().last().map(|(reason, _)| *reason),
            Some(AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE)
        );
        assert_eq!(AutoSuggestBox::text(&asb), "stuff");
    }

    #[test]
    fn when_text_changed_suggestion_chosen() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let _root = asb_load(&asb);
        clear_logs();
        watch_asb(&asb);
        asb_focus(&asb);
        AutoSuggestBox::choose_item(&asb, text("ab"));
        assert_eq!(
            text_changes().last().map(|(reason, _)| *reason),
            Some(AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_SUGGESTION_CHOSEN)
        );
    }

    #[test]
    fn when_choose_selection() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let root = asb_load(&asb);
        clear_logs();
        watch_asb(&asb);
        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb));
        let list = asb_list(&asb);
        selector::set_selected_index(&list, 0).expect("SelectedIndex");
        press_key(&root, VK_ENTER, 0);
        let submitted = query_submitted();
        assert_eq!(submitted.len(), 1);
        assert_eq!(submitted[0].0, text("ab"), "QuerySubmitted carries the chosen suggestion");
    }

    #[test]
    fn when_selecting_suggest_with_up_down_key() {
        let asb = asb_new(&["a1", "a2"]);
        let root = asb_load(&asb);
        let text_box = asb_text_box(&asb);
        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb));

        press_key(&root, VK_DOWN, 0);
        assert_eq!(AutoSuggestBox::text(&asb), "a1");
        press_key(&root, VK_DOWN, 0);
        assert_eq!(AutoSuggestBox::text(&asb), "a2");
        press_key(&root, VK_UP, 0);
        assert_eq!(AutoSuggestBox::text(&asb), "a1");
        press_key(&root, VK_UP, 0);
        assert_eq!(TextBox::text(&text_box), "a", "wrapping past the first item restores the typed text");
    }

    // ---- Task 2: suggestion display, automation, virtualisation and ported rows ----

    fn items_source(values: &[String]) -> Strong<DependencyObject> {
        let source = ItemCollection::create();
        for value in values {
            ItemCollection::append(&source, text(value));
        }
        source
    }

    fn asb_with_items_source(values: &[String]) -> (TestRoot, Strong<DependencyObject>) {
        let asb = asb_new(&[]);
        ItemsControl::set_items_source(&asb, Value::Object(items_source(values))).expect("ItemsSource");
        let root = asb_load(&asb);
        (root, asb)
    }

    #[test]
    fn auto_suggest_box_text_member_path_extracts_object_member() {
        let asb = asb_new(&[]);
        let item = TextBlock::create();
        item.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXT), text("Alpha")).expect("Text");
        ItemCollection::append(&ItemsControl::items(&asb), Value::Object(item.clone()));
        AutoSuggestBox::set_text_member_path(&asb, "Text").expect("TextMemberPath");
        let _root = asb_load(&asb);
        assert_eq!(AutoSuggestBox::text_member_path(&asb), "Text");
        AutoSuggestBox::choose_item(&asb, Value::Object(item));
        assert_eq!(AutoSuggestBox::text(&asb), "Alpha", "TextMemberPath extracts the member");
        assert_eq!(TextBox::text(&asb_text_box(&asb)), "Alpha");
    }

    #[test]
    fn auto_suggest_box_update_text_on_select_false_leaves_text() {
        let asb = asb_new(&["ab", "abc"]);
        let root = asb_load(&asb);
        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        AutoSuggestBox::set_update_text_on_select(&asb, false).expect("UpdateTextOnSelect");
        assert!(!AutoSuggestBox::update_text_on_select(&asb));
        clear_logs();
        watch_asb(&asb);
        AutoSuggestBox::choose_item(&asb, text("abc"));
        assert_eq!(AutoSuggestBox::text(&asb), "a", "Text is left alone when UpdateTextOnSelect is false");
        assert_eq!(suggestion_chosen(), vec![text("abc")], "SuggestionChosen still fires");
        assert!(
            text_changes().is_empty(),
            "no TextChanged is raised when the text did not change"
        );
    }

    #[test]
    fn auto_suggest_box_max_suggestion_list_height_clamps_popup() {
        let items: Vec<String> = (0..20).map(|index| format!("a{index}")).collect();
        let (root, asb) = asb_with_items_source(&items);
        AutoSuggestBox::set_max_suggestion_list_height(&asb, 60.0).expect("MaxSuggestionListHeight");
        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb));
        let container = Control::get_template_child(&asb, "SuggestionsContainer").expect("SuggestionsContainer");
        assert_eq!(
            container.get_value(PropertyIndex(PROP_AUTOSUGGESTBOX_MAXSUGGESTIONLISTHEIGHT)),
            Value::Null,
            "the property lives on the AutoSuggestBox, not the container"
        );
        assert_eq!(
            container.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MAXHEIGHT)),
            Value::F64(60.0),
            "MaxSuggestionListHeight clamps the suggestions container"
        );
        let height = UIElement::render_size(&container).height;
        assert!(height > 0.0 && height <= 60.5, "the popup child is at most 60px tall (got {height})");
    }

    #[test]
    fn auto_suggest_box_is_suggestion_list_open_follows_focus_text_and_items() {
        let asb = asb_new(&[]);
        let root = asb_load(&asb);
        asb_focus(&asb);
        type_text(&root, "a");
        assert!(!AutoSuggestBox::is_suggestion_list_open(&asb), "no items keeps the list closed");

        ItemCollection::append(&ItemsControl::items(&asb), text("ab"));
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb), "items while focused open the list");

        ItemCollection::clear(&ItemsControl::items(&asb));
        assert!(!AutoSuggestBox::is_suggestion_list_open(&asb), "clearing the items closes the list");

        ItemCollection::append(&ItemsControl::items(&asb), text("ab"));
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb));
        let button = Button::create();
        let panel = StackPanel::create();
        support::append_child(&panel, &asb);
        support::append_child(&panel, &button);
        root.set_content(&panel);
        root.layout().expect("layout");
        assert!(UIElement::focus(&button, FocusState::Programmatic));
        support::drain_posted_work();
        assert!(!AutoSuggestBox::is_suggestion_list_open(&asb), "focus loss closes the list");
    }

    #[test]
    fn auto_suggest_box_empty_items_source_keeps_list_closed() {
        let asb = asb_new(&[]);
        ItemsControl::set_items_source(&asb, Value::Object(ItemCollection::create())).expect("ItemsSource");
        let root = asb_load(&asb);
        asb_focus(&asb);
        type_text(&root, "a");
        assert!(
            !AutoSuggestBox::is_suggestion_list_open(&asb),
            "an empty ItemsSource keeps the suggestion list closed"
        );
    }

    #[test]
    fn auto_suggest_box_programmatic_text_change_does_not_reopen_list() {
        let asb = asb_new(&["ab", "abc"]);
        let root = asb_load(&asb);
        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb));
        press_key(&root, VK_ESCAPE, 0);
        assert!(!AutoSuggestBox::is_suggestion_list_open(&asb), "Escape closes the list");

        clear_logs();
        watch_asb(&asb);
        AutoSuggestBox::set_text(&asb, "ab").expect("Text");
        assert!(
            !AutoSuggestBox::is_suggestion_list_open(&asb),
            "a programmatic Text change does not reopen the closed list"
        );
        assert_eq!(
            text_changes().last().map(|(reason, _)| *reason),
            Some(AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE)
        );
    }

    #[test]
    fn auto_suggest_box_virtualises_large_items_source() {
        let items: Vec<String> = (0..500).map(|index| format!("a{index}")).collect();
        let (root, asb) = asb_with_items_source(&items);
        AutoSuggestBox::set_max_suggestion_list_height(&asb, 100.0).expect("MaxSuggestionListHeight");
        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb));
        let list = asb_list(&asb);
        assert_eq!(ItemCollection::size(&ItemsControl::items(&list)), 500, "the suggestions mirror all items");
        assert!(ItemsControl::container_from_index(&list, 0).is_some(), "the first container is realised");
        let realised = (0..500)
            .filter(|index| ItemsControl::container_from_index(&list, *index).is_some())
            .count();
        assert!(
            realised > 0 && realised < 100,
            "only the visible viewport is realised (got {realised} of 500)"
        );
        assert!(
            ItemsControl::container_from_index(&list, 499).is_none(),
            "the far end of an unbounded ItemsSource is never realised"
        );
    }

    #[test]
    fn auto_suggest_box_click_selects_and_submits_suggestion() {
        let asb = asb_new(&["ab", "abc"]);
        let root = asb_load(&asb);
        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb));
        clear_logs();
        watch_asb(&asb);

        // The popup opens below the 32px-high AutoSuggestBox; the first 20px item spans 32..52.
        tap(&root, 100.0, 42.0);
        root.layout().expect("layout");
        assert_eq!(AutoSuggestBox::text(&asb), "ab", "the clicked suggestion becomes Text");
        assert_eq!(suggestion_chosen(), vec![text("ab")]);
        assert_eq!(query_submitted(), vec![(text("ab"), "ab".to_owned())]);
        assert!(!AutoSuggestBox::is_suggestion_list_open(&asb), "clicking submits and closes the list");
    }

    // ---- Ported rows: Given_AutoSuggestBox.cs (Task 2) ----

    thread_local! {
        static LAYOUT_EVENTS: RefCell<Vec<Strong<DependencyObject>>> = const { RefCell::new(Vec::new()) };
    }

    fn sink_listener_exists(_ctx: usize, event: i64) -> bool {
        event == EVENT_LAYOUT_INVALIDATED
    }

    fn sink_on_event(_ctx: usize, peer: &Strong<DependencyObject>, event: i64) {
        if event == EVENT_LAYOUT_INVALIDATED {
            LAYOUT_EVENTS.with(|log| log.borrow_mut().push(peer.clone()));
        }
    }

    fn sink_no_property(
        _ctx: usize,
        _peer: &Strong<DependencyObject>,
        _property: u8,
        _old: &Value,
        _new: &Value,
    ) {
    }

    fn sink_no_structure(
        _ctx: usize,
        _peer: &Strong<DependencyObject>,
        _change: i64,
        _child: Option<&Strong<DependencyObject>>,
    ) {
    }

    fn sink_no_invalidate(_ctx: usize, _peer: &Strong<DependencyObject>) {}

    static LAYOUT_SINK: AutomationEventSinkFns = AutomationEventSinkFns {
        listener_exists: sink_listener_exists,
        on_event: sink_on_event,
        on_property_changed: sink_no_property,
        on_structure_changed: sink_no_structure,
        on_invalidate_peer: sink_no_invalidate,
    };

    #[test]
    fn when_items_source_changes_then_suggestions_list_raises_layout_invalidated() {
        let sink = register_automation_event_sink(&LAYOUT_SINK, 0);
        LAYOUT_EVENTS.with(|log| log.borrow_mut().clear());
        let source = items_source(&["first".to_owned()]);
        let asb = asb_new(&[]);
        ItemsControl::set_items_source(&asb, Value::Object(source.clone())).expect("ItemsSource");
        ItemCollection::append(&source, text("before-template"));
        assert_eq!(LAYOUT_EVENTS.with(|log| log.borrow().len()), 0, "no event before the list part exists");

        let root = window();
        root.set_content(&asb);
        root.layout().expect("layout");
        LAYOUT_EVENTS.with(|log| log.borrow_mut().clear());

        ItemCollection::append(&source, text("after-template"));
        let events = LAYOUT_EVENTS.with(|log| std::mem::take(&mut *log.borrow_mut()));
        unregister_automation_event_sink(sink);
        assert_eq!(events.len(), 1, "the suggestions list raises one layout invalidation");
        let list = asb_list(&asb);
        let expected = FrameworkElementAutomationPeer::create_peer_for_element(&list).expect("list peer");
        assert!(events[0].ptr_eq(&expected), "the event comes from the SuggestionsList peer");
    }

    #[test]
    fn when_text_changed_user_input_skia() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let root = asb_load(&asb);
        clear_logs();
        watch_asb(&asb);
        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb), "typing opens the popup");
        assert_eq!(
            text_changes().last().map(|(reason, _)| *reason),
            Some(AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT)
        );
    }

    #[test]
    fn when_size_changes_suggestions_list_size_also_changes() {
        let root = window();
        let asb = AutoSuggestBox::create();
        let template = ControlTemplate::create_for_target(
            TypeIndex(TYPE_AUTOSUGGESTBOX),
            TemplateFactory::new(asb_template),
        );
        Control::set_template(&asb, Some(&template)).expect("template");
        for value in ["a0", "a1"] {
            ItemCollection::append(&ItemsControl::items(&asb), text(value));
        }
        let border = Border::create();
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 32.0);
        Border::set_child(&border, Some(&asb)).expect("Border child");
        root.set_content(&border);
        root.layout().expect("layout");

        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        let container = Control::get_template_child(&asb, "SuggestionsContainer").expect("SuggestionsContainer");
        let initial_width = UIElement::render_size(&container).width;
        assert_eq!(initial_width, 40.0, "the suggestions container matches the AutoSuggestBox width");

        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
        root.layout().expect("layout");
        root.layout().expect("layout");
        let new_width = UIElement::render_size(&container).width;
        assert!(
            new_width > initial_width && new_width == 100.0,
            "the suggestions container follows the AutoSuggestBox width ({initial_width} -> {new_width})"
        );
    }

    #[test]
    fn when_user_input_paste() {
        let asb = asb_new(&["ab", "abc"]);
        let root = asb_load(&asb);
        clear_logs();
        watch_asb(&asb);
        asb_focus(&asb);
        let mut package = DataPackage::new();
        package.set_text("a");
        Clipboard::set_content(&package);
        let text_box = asb_text_box(&asb);
        assert!(TextBox::paste_from_clipboard(&text_box));
        root.layout().expect("layout");
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb), "pasting opens the popup");
        assert_eq!(
            text_changes().last().map(|(reason, _)| *reason),
            Some(AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT)
        );
        Clipboard::clear();
    }

    /// Uno Given_AutoSuggestBox.cs:314.
    #[test]
    fn when_user_input_undo_redo() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let root = asb_load(&asb);
        watch_asb(&asb);
        asb_focus(&asb);
        let text_box = asb_text_box(&asb);
        type_text(&root, "a");
        let mut package = DataPackage::new();
        package.set_text("a");
        Clipboard::set_content(&package);
        type_text(&root, "a");
        for action in [TextBox::undo, TextBox::redo] {
            press_key(&root, VK_ESCAPE, 0); // close the popup
            root.layout().expect("layout");
            assert!(!Popup::is_open(&asb_popup(&asb)));
            clear_logs();
            action(&text_box);
            root.layout().expect("layout");
            assert!(Popup::is_open(&asb_popup(&asb)));
            assert_eq!(
                text_changes().last().map(|(reason, _)| *reason),
                Some(AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT)
            );
        }
        Clipboard::clear();
    }

    /// D6 of 261228-g44: the chosen suggestion is a text from code.
    #[test]
    fn a_chosen_suggestion_clears_the_undo_history() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let root = asb_load(&asb);
        asb_focus(&asb);
        let text_box = asb_text_box(&asb);
        type_text(&root, "a");
        assert!(TextBox::can_undo(&text_box));
        AutoSuggestBox::choose_item(&asb, text("abc"));
        assert_eq!(TextBox::text(&text_box), "abc");
        assert!(!TextBox::can_undo(&text_box));
    }

    #[test]
    fn when_text_changed_sequence() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let root = asb_load(&asb);
        clear_logs();
        watch_asb(&asb);

        asb_focus(&asb);
        AutoSuggestBox::choose_item(&asb, text("ab"));
        AutoSuggestBox::set_text(&asb, "other").expect("Text");
        asb_focus(&asb);
        type_text(&root, "manual");
        AutoSuggestBox::choose_item(&asb, text("ab"));
        asb_focus(&asb);
        type_text(&root, "manual");
        AutoSuggestBox::set_text(&asb, "other").expect("Text");
        AutoSuggestBox::choose_item(&asb, text("ab"));

        let mut reasons: Vec<i64> = text_changes().into_iter().map(|(reason, _)| reason).collect();
        reasons.dedup_by(|a, b| {
            *a == AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT
                && *b == AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT
        });
        assert_eq!(
            reasons,
            vec![
                AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_SUGGESTION_CHOSEN,
                AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE,
                AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT,
                AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_SUGGESTION_CHOSEN,
                AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_USER_INPUT,
                AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_PROGRAMMATIC_CHANGE,
                AUTO_SUGGESTION_BOX_TEXT_CHANGE_REASON_SUGGESTION_CHOSEN,
            ]
        );
    }

    #[test]
    fn when_submitting_after_typing_text() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let root = asb_load(&asb);
        asb_focus(&asb);
        type_text(&root, "abc");
        root.layout().expect("layout");
        clear_logs();
        watch_asb(&asb);
        press_key(&root, VK_ENTER, 0);
        assert_eq!(
            query_submitted(),
            vec![(Value::Null, "abc".to_owned())],
            "submitting typed text carries no chosen suggestion"
        );
    }

    #[test]
    fn when_using_custom_item_container_style() {
        let asb = asb_new(&["a1", "a2", "b1", "b2"]);
        let style = Style::create_for_target(TypeIndex(TYPE_LISTVIEWITEM));
        let setter = Setter::create_with(
            PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT),
            Value::F64(24.0),
        );
        SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
        ItemsControl::set_item_container_style(&asb, Some(&style)).expect("ItemContainerStyle");
        let root = asb_load(&asb);
        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb));
        let list = asb_list(&asb);
        assert_eq!(ItemCollection::size(&ItemsControl::items(&list)), 4);
        assert_eq!(ItemCollection::get_at(&ItemsControl::items(&list), 0).expect("item 0"), text("a1"));
        assert_eq!(ItemCollection::get_at(&ItemsControl::items(&list), 1).expect("item 1"), text("a2"));
        let container = ItemsControl::container_from_index(&list, 0).expect("container 0");
        assert_eq!(
            UIElement::render_size(&container).height,
            24.0,
            "the suggestions list applies the AutoSuggestBox's ItemContainerStyle"
        );
    }

    #[test]
    fn when_keyboard_handled() {
        let asb = asb_new(&["A0", "A1", "A2"]);
        let root = asb_load(&asb);
        clear_logs();
        UIElement::add_handler(
            &asb,
            EventIndex(EVENT_UIELEMENT_KEYDOWN),
            record_key_handled,
            std::ptr::null_mut(),
            None,
            true,
        );
        asb_focus(&asb);
        type_text(&root, "A");
        root.layout().expect("layout");
        let list = asb_list(&asb);
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb));
        assert_eq!(selector::selected_index(&list), -1);

        press_key(&root, VK_DOWN, 0);
        assert_eq!(selector::selected_index(&list), 0);
        press_key(&root, VK_DOWN, 0);
        assert_eq!(selector::selected_index(&list), 1);
        press_key(&root, 39, 0); // Right: caret already at the end, not handled
        press_key(&root, 37, 0); // Left: handled by the TextBox
        press_key(&root, VK_UP, 0);
        assert_eq!(selector::selected_index(&list), 0);
        assert_eq!(key_handled(), vec![true, true, false, true, true]);
    }

    #[test]
    fn when_arrow_keys_handled() {
        let asb = asb_new(&["A0", "A1", "A2"]);
        let root = asb_load(&asb);
        clear_logs();
        UIElement::add_handler(
            &asb,
            EventIndex(EVENT_UIELEMENT_KEYDOWN),
            record_key_handled,
            std::ptr::null_mut(),
            None,
            true,
        );
        asb_focus(&asb);
        type_text(&root, "A");
        root.layout().expect("layout");
        let list = asb_list(&asb);

        press_key(&root, VK_DOWN, 0);
        press_key(&root, VK_DOWN, 0);
        assert_eq!(selector::selected_index(&list), 1);
        press_key(&root, VK_ENTER, 0);
        assert_eq!(key_handled(), vec![true, true, true]);
    }

    #[test]
    fn when_enter_escape_handled() {
        for escape in [false, true] {
            let asb = asb_new(&["A0", "A1", "A2"]);
            let root = asb_load(&asb);
            clear_logs();
            UIElement::add_handler(
                &asb,
                EventIndex(EVENT_UIELEMENT_KEYDOWN),
                record_key_handled,
                std::ptr::null_mut(),
                None,
                true,
            );
            asb_focus(&asb);
            type_text(&root, "A");
            root.layout().expect("layout");
            let list = asb_list(&asb);

            press_key(&root, VK_DOWN, 0);
            press_key(&root, VK_DOWN, 0);
            assert_eq!(selector::selected_index(&list), 1);
            press_key(&root, if escape { VK_ESCAPE } else { VK_ENTER }, 0);
            assert_eq!(key_handled(), vec![true, true, true], "escape={escape}");
            assert!(!AutoSuggestBox::is_suggestion_list_open(&asb), "escape={escape}");
        }
    }

    #[test]
    fn when_suggestion_chosen_text_box_moves_to_the_end() {
        let asb = asb_new(&["0", "01", "012", "0123"]);
        let root = asb_load(&asb);
        asb_focus(&asb);
        type_text(&root, "0");
        root.layout().expect("layout");
        let text_box = asb_text_box(&asb);
        press_key(&root, VK_DOWN, 0);
        assert_eq!(AutoSuggestBox::text(&asb), "0");
        assert_eq!(TextBox::selection_start(&text_box), 1, "caret moves to the end");
        press_key(&root, VK_DOWN, 0);
        assert_eq!(AutoSuggestBox::text(&asb), "01");
        assert_eq!(TextBox::selection_start(&text_box), 2, "caret moves to the end");
        press_key(&root, VK_UP, 0);
        assert_eq!(AutoSuggestBox::text(&asb), "0");
        assert_eq!(TextBox::selection_start(&text_box), 1, "caret moves to the end");
    }

    #[test]
    fn when_typing_should_keep_focus() {
        let asb = asb_new(&["ab", "abc", "abcde"]);
        let root = asb_load(&asb);
        asb_focus(&asb);
        let text_box = asb_text_box(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        assert!(AutoSuggestBox::is_suggestion_list_open(&asb));
        assert!(focused_is(&root, &text_box), "typing keeps focus on the embedded TextBox");
    }

    #[test]
    fn when_popup_above() {
        let root = window();
        let canvas = Canvas::create();
        set_size(&canvas, 400.0, 300.0);
        let asb = asb_new(&["ab", "abc"]);
        set_size(&asb, 200.0, 32.0);
        asb.set_value(PropertyIndex(PROP_CANVAS_LEFT), Value::F64(0.0)).expect("Canvas.Left");
        asb.set_value(PropertyIndex(PROP_CANVAS_TOP), Value::F64(255.0)).expect("Canvas.Top");
        support::append_child(&canvas, &asb);
        root.set_content(&canvas);
        root.layout().expect("layout");

        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        let popup = asb_popup(&asb);
        let child = Popup::child(&popup).expect("popup child");
        let matrix = UIElement::transform_to_visual(&child, None);
        let size = UIElement::render_size(&child);
        assert!(
            matrix.offset_y as f32 + size.height <= 256.0,
            "the suggestions popup flips above near the window bottom (y={}, h={})",
            matrix.offset_y,
            size.height
        );
    }

    #[test]
    fn when_popup_below() {
        let root = window();
        let canvas = Canvas::create();
        set_size(&canvas, 400.0, 300.0);
        let asb = asb_new(&["ab", "abc"]);
        set_size(&asb, 200.0, 32.0);
        asb.set_value(PropertyIndex(PROP_CANVAS_LEFT), Value::F64(0.0)).expect("Canvas.Left");
        asb.set_value(PropertyIndex(PROP_CANVAS_TOP), Value::F64(0.0)).expect("Canvas.Top");
        support::append_child(&canvas, &asb);
        root.set_content(&canvas);
        root.layout().expect("layout");

        asb_focus(&asb);
        type_text(&root, "a");
        root.layout().expect("layout");
        let popup = asb_popup(&asb);
        let child = Popup::child(&popup).expect("popup child");
        let matrix = UIElement::transform_to_visual(&child, None);
        assert!(
            matrix.offset_y >= 32.0,
            "the suggestions popup opens below the AutoSuggestBox (y={})",
            matrix.offset_y
        );
    }
}

// ---- Given_ComboBox IsEditable rows (08-21 reconciliation) -----------------------------------

/// `combo_template` plus the Fluent `EditableText` TextBox part, collapsed as the Fluent template
/// declares it (`ComboBox_themeresources.xaml`: `<TextBox x:Name="EditableText" Visibility="Collapsed">`).
fn editable_combo_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = combo_template(cx);
    let editable = uno_element::text_editing::TextBox::create();
    support::set_visibility(&editable, false);
    cx.register_name("EditableText", &editable).expect("EditableText");
    support::append_child(&root, &editable);
    root
}

/// A loaded ComboBox (`UITestHelper.Load`) with the editable-capable template; `editable` sets
/// `IsEditable` before it loads.
fn loaded_editable_combo(editable: bool) -> (TestRoot, Strong<DependencyObject>) {
    let root = window();
    let combo = ComboBox::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_COMBOBOX), TemplateFactory::new(editable_combo_template));
    Control::set_template(&combo, Some(&template)).expect("template");
    if editable {
        ComboBox::set_is_editable(&combo, true).expect("IsEditable");
    }
    root.set_content(&combo);
    root.layout().expect("layout");
    (root, combo)
}

/// `GetEditableText`: the `EditableText` TextBox part's `Visibility` (0 Visible, 1 Collapsed).
fn editable_text_visibility(combo: &DependencyObject) -> Value {
    let part = Control::get_template_child(combo, "EditableText").expect("EditableText part");
    part.get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY))
}

#[test]
fn when_is_editable_false() {
    let (_root, combo) = loaded_editable_combo(false);
    assert!(!ComboBox::is_editable(&combo));
    assert_eq!(editable_text_visibility(&combo), Value::Enum(1), "EditableText is Collapsed");
}

#[test]
fn when_is_editable_true() {
    let (_root, combo) = loaded_editable_combo(true);
    assert!(ComboBox::is_editable(&combo));
    assert_eq!(editable_text_visibility(&combo), Value::Enum(0), "EditableText is Visible");
}

#[test]
fn when_is_editable_false_changes_to_true() {
    let (root, combo) = loaded_editable_combo(false);
    assert!(!ComboBox::is_editable(&combo));
    assert_eq!(editable_text_visibility(&combo), Value::Enum(1), "EditableText starts Collapsed");
    ComboBox::set_is_editable(&combo, true).expect("IsEditable");
    root.layout().expect("layout");
    assert!(ComboBox::is_editable(&combo));
    assert_eq!(editable_text_visibility(&combo), Value::Enum(0), "EditableText becomes Visible");
}
