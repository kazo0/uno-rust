//! Selector, ListBox, ListViewBase, ListView, GridView and their items/peers (CTRL-02, CTRL-04,
//! SC4): selection modes, pointer/keyboard selection, container generation through the Phase 7
//! item generator and virtualising panels, re-entrancy safety and the ported Uno selector tests.
//!
//! Ported upstream tests keep their Uno names (`snake_case`):
//! - `Given_ListBox.cs`: When_Touch_Hold_Item_Then_Selected,
//!   When_SelectedIndex_Changed_Then_Container_IsSelected_Follows
//! - `Given_ListViewBase_Items.cs`: When_Items_Added_Count_Updated,
//!   When_ItemsSource_Used_Items_NotNull, When_ItemsSource_Set_To_Empty_Items_Cleared,
//!   When_ItemsSource_Unset_Items_Not_Cleared
//! - `Given_ListViewBaseItem.cs`: When_SelectionMode_None_Masks_Selected
//! - `Given_VisualStateManager.cs`: SelectorItem_SelectedState, SelectorItem_MultiSelectState_GV,
//!   SelectorItem_MultiSelectState_LV
//! - `Given_UIElement.TransformToVisual.cs`: When_TransformToVisual_ThroughListView
//! - `Given_AutomationPeerProviderTargets.cs`:
//!   When_ListViewChildren_Are_Resolved_Then_ProviderOwners_Are_DistinctContainers
//! - `Given_ListViewBaseAutomationPeer.cs`: When_GetChildrenCore_Overridden_With_WinUI_Signature
//! - `Given_AccessibleListView.cs`: When_ListView_Created_Then_Has_List_ControlType,
//!   When_Space_Pressed_Then_Item_Selected, When_Item_Is_Selected_Then_Item_Peer_Reports_IsSelected
//! - `Given_FlipView.cs` (08-08): When_Observable_ItemsSource_And_Added,
//!   When_Inline_Items_SelectedIndex, When_Decimal_Size, When_Navigate_Skips_An_Item,
//!   When_ScrollWheel, When_TouchMoveLessThanHalfItem_Then_DoNotFlip,
//!   When_TouchMoveMoreThanHalfItem_Then_FlipOneItem, When_TouchFlick_Then_FlipOneItem
//! - `Given_ItemsControl.cs` (08-08): When_CollectionViewSource, When_GroupedCollectionViewSource
//! - `Given_ListViewBase.cs` (261228-g46): When_Horizontal_Keyboard_Navigation, When_Focus_Tab,
//!   When_Focus_Shift_Tab
//!
//! 08-08 also covers FlipView navigation/peer, the ModernCollectionBasePanel ListViewBase
//! carry-over (reorder, navigation targets, sticky headers, ContainerContentChanging) and
//! grouping over a `CollectionViewSource`.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use support::TestRoot;
use uno_base::Strong;
use uno_element::automation::uia_pattern_provider::{
    PATTERN_ITEM_CONTAINER, PATTERN_SELECTION, PATTERN_SELECTION_ITEM, item_container, selection,
    selection_item,
};
use uno_element::automation::{
    AutomationPeer, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use uno_element::keyboard::{VIRTUAL_KEY_MODIFIER_CONTROL, VIRTUAL_KEY_MODIFIER_SHIFT};
use uno_element::selectors::grid_view::GridView;
use uno_element::selectors::grid_view_item::GridViewItem;
use uno_element::selectors::list_box::{
    ListBox, SELECTION_MODE_EXTENDED, SELECTION_MODE_MULTIPLE, SELECTION_MODE_SINGLE,
};
use uno_element::selectors::list_box_item::ListBoxItem;
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::list_view_base::{
    ItemClickEventArgs, LIST_VIEW_SELECTION_MODE_EXTENDED, LIST_VIEW_SELECTION_MODE_MULTIPLE,
    LIST_VIEW_SELECTION_MODE_NONE, ListViewBase,
};
use uno_element::selectors::list_view_automation_peer::ListViewAutomationPeer;
use uno_element::selectors::list_view_item::ListViewItem;
use uno_element::selectors::selector::{self, SelectionChangedEventArgs, Selector};
use uno_element::selectors::selector_item::SelectorItem;
use uno_element::{
    Border, ContentControl, ContentPresenter, Control, ControlTemplate, EventIndex, FocusState,
    ItemCollection, ItemsControl, ItemsPanelTemplate, RoutedEventArgs, StackPanel,
    TemplateContext, TemplateFactory, UIElement, VisualState, VisualStateGroup,
    VisualStateManager, activate, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_LISTVIEWBASE_ITEMCLICK, EVENT_SELECTOR_SELECTIONCHANGED, PROP_BORDER_BACKGROUND,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, TYPE_GRIDVIEW, TYPE_GRIDVIEWITEM, TYPE_ITEMSSTACKPANEL,
    TYPE_ITEMSWRAPGRID, TYPE_LISTBOX, TYPE_LISTBOXITEM, TYPE_LISTVIEW, TYPE_LISTVIEWITEM,
};
use uno_props::{
    ClassVTable, DependencyObject, SolidColorBrush, StructValue, Value,
};
use uno_styling::{Setter, SetterBaseCollection, Style};
use uno_types::{SizeF, Thickness};

const TS: u64 = 1_000_000;
const VK_SPACE: u32 = 32;
const VK_END: u32 = 35;
const VK_HOME: u32 = 36;
const VK_DOWN: u32 = 40;
const VK_A: u32 = 65;

fn text(value: &str) -> Value {
    Value::Str(Rc::from(value))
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

/// `<ControlTemplate TargetType="..."><Border x:Name="LayoutRoot" Width="200" Height="30"
/// Background="..."><VisualStateGroup x:Name="CommonStates">…` — the item template with the
/// Fluent ListBoxItem state names, a hit-testable root and a ContentPresenter part.
fn item_border_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    root.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(SolidColorBrush::from_string("#FF0000FF").expect("brush")),
    )
    .expect("Background");
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    cx.register_name("LayoutRoot", &root).expect("LayoutRoot");
    let group = VisualStateGroup::create_named("CommonStates");
    for name in [
        "Normal",
        "Disabled",
        "PointerOver",
        "Pressed",
        "Selected",
        "SelectedUnfocused",
        "SelectedPointerOver",
        "SelectedPressed",
        "PointerOverSelected",
        "PressedSelected",
    ] {
        VisualStateGroup::add_state(&group, &VisualState::create_named(name)).expect(name);
    }
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    let presenter = ContentPresenter::create();
    cx.register_name("ContentPresenter", &presenter).expect("ContentPresenter");
    Border::set_child(&root, Some(&presenter)).expect("child");
    root
}

/// The `VisualStateGridViewItemStyle` template from Uno's `Given_VisualStateManager.cs`: the
/// CommonStates and MultiSelectStates groups the `SelectorItem_MultiSelectState_*` rows inspect.
fn state_item_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    cx.register_name("Root", &root).expect("Root");
    let common = VisualStateGroup::create_named("CommonStates");
    for name in [
        "Normal",
        "PointerOver",
        "Pressed",
        "Selected",
        "PointerOverSelected",
        "PressedSelected",
    ] {
        VisualStateGroup::add_state(&common, &VisualState::create_named(name)).expect(name);
    }
    let multi = VisualStateGroup::create_named("MultiSelectStates");
    for name in ["MultiSelectDisabled", "MultiSelectEnabled"] {
        VisualStateGroup::add_state(&multi, &VisualState::create_named(name)).expect(name);
    }
    VisualStateManager::set_visual_state_groups(&root, &[common, multi]).expect("groups");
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

fn current_states(item: &DependencyObject) -> Vec<String> {
    let Some(root) = Control::template_root(item) else {
        return Vec::new();
    };
    VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .filter_map(|group| VisualStateGroup::current_state(&group))
        .filter_map(|state| VisualState::name(&state))
        .collect()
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
    // A host runs the dispatcher between input events: the queued GotFocus of a keyboard move
    // (which updates the focused item) runs before the next key.
    support::drain_posted_work();
}

fn key_event(key: u32, modifiers: u32) -> InputEvent<'static> {
    InputEvent::new(InputKind::KeyDown, TS)
        .with_key(key, 0x1E, 1)
        .with_modifiers(modifiers)
        .with_flags(0)
}

fn click_at(root: &TestRoot, x: f64, y: f64) {
    send(root, &mouse(InputKind::PointerMove, x, y, false));
    send(root, &mouse(InputKind::PointerDown, x, y, true));
    send(root, &mouse(InputKind::PointerUp, x, y, false));
}

thread_local! {
    static EVENTS: RefCell<Vec<(Vec<Value>, Vec<Value>)>> = const { RefCell::new(Vec::new()) };
    static ITEM_CLICKS: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_selection(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if let Some(args) = args.payload::<SelectionChangedEventArgs>() {
        EVENTS.with(|log| {
            log.borrow_mut()
                .push((args.added_items().to_vec(), args.removed_items().to_vec()))
        });
    }
}

extern "C" fn record_item_click(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if let Some(args) = args.payload::<ItemClickEventArgs>() {
        ITEM_CLICKS.with(|log| log.borrow_mut().push(args.clicked_item()));
    }
}

fn take_events() -> Vec<(Vec<Value>, Vec<Value>)> {
    EVENTS.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn take_item_clicks() -> Vec<Value> {
    ITEM_CLICKS.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn list_box_with(item_count: usize) -> (TestRoot, Strong<DependencyObject>) {
    let root = window();
    let list = ListBox::create();
    let items = ItemsControl::items(&list);
    for index in 0..item_count {
        ItemCollection::append(&items, text(&format!("item {index}")));
    }
    let style = item_style(TypeIndex(TYPE_LISTBOXITEM), item_border_template);
    ItemsControl::set_item_container_style(&list, Some(&style)).expect("ItemContainerStyle");
    set_size(&list, 200.0, 200.0);
    set_top_left(&list);
    root.set_content(&list);
    root.layout().expect("layout");
    (root, list)
}

fn list_view_like_with(
    kind: &str,
    item_count: usize,
    panel: fn(&mut TemplateContext) -> Strong<DependencyObject>,
    item_type: TypeIndex,
) -> (TestRoot, Strong<DependencyObject>) {
    let root = window();
    let list = if kind == "grid" {
        GridView::create()
    } else {
        ListView::create()
    };
    let items = ItemsControl::items(&list);
    for index in 0..item_count {
        ItemCollection::append(&items, text(&format!("item {index}")));
    }
    ItemsControl::set_items_panel(
        &list,
        Some(&ItemsPanelTemplate::create(TemplateFactory::new(panel))),
    )
    .expect("ItemsPanel");
    let style = item_style(item_type, item_border_template);
    ItemsControl::set_item_container_style(&list, Some(&style)).expect("ItemContainerStyle");
    set_size(&list, 200.0, 200.0);
    set_top_left(&list);
    root.set_content(&list);
    root.layout().expect("layout");
    (root, list)
}

fn stack_panel_recipe(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    StackPanel::create()
}

fn container_at(control: &DependencyObject, index: u32) -> Strong<DependencyObject> {
    ItemsControl::container_from_index(control, index).expect("container")
}

// ---------------------------------------------------------------------------------------------
// Tracer: Selector/ListBox selection model, SelectionChanged args, peer and contract.
// ---------------------------------------------------------------------------------------------

#[test]
fn tracer_list_box_selects_by_index_and_raises_selection_changed() {
    let list = activate("Microsoft.UI.Xaml.Controls.ListBox").expect("ListBox activates");
    assert_eq!(list.type_index(), TypeIndex(TYPE_LISTBOX));
    let items = ItemsControl::items(&list);
    for index in 0..3 {
        ItemCollection::append(&items, text(&format!("item {index}")));
    }
    UIElement::add_handler(
        &list,
        EventIndex(EVENT_SELECTOR_SELECTIONCHANGED),
        record_selection,
        std::ptr::null_mut(),
        None,
        false,
    );
    take_events();

    Selector::set_selected_index(&list, 1).expect("SelectedIndex");
    assert_eq!(Selector::selected_index(&list), 1);
    assert_eq!(Selector::selected_item(&list), text("item 1"));
    assert_eq!(Selector::selected_value(&list), text("item 1"));
    assert_eq!(
        ItemCollection::size(&ListBox::selected_items(&list)),
        1,
        "SelectedItems holds the selected item"
    );
    assert_eq!(
        take_events(),
        vec![(vec![text("item 1")], vec![])],
        "SelectionChanged added the item"
    );

    Selector::set_selected_index(&list, 2).expect("SelectedIndex");
    assert_eq!(Selector::selected_index(&list), 2);
    assert_eq!(
        take_events(),
        vec![(vec![text("item 2")], vec![text("item 1")])],
        "SelectionChanged removed the old item and added the new one"
    );

    Selector::set_selected_index(&list, 5).expect("out-of-range write is accepted then reverted");
    assert_eq!(Selector::selected_index(&list), 2, "out-of-range index is reverted");
    assert!(take_events().is_empty(), "a reverted write raises nothing");

    Selector::set_selected_index(&list, -1).expect("clear");
    assert_eq!(Selector::selected_index(&list), -1);
    assert_eq!(Selector::selected_item(&list), Value::Null);
    assert_eq!(
        take_events(),
        vec![(vec![], vec![text("item 2")])],
        "clearing removes the selected item"
    );
}

#[test]
fn when_selected_index_changed_then_container_is_selected_follows() {
    // Given_ListBox.cs: When_SelectedIndex_Changed_Then_Container_IsSelected_Follows
    let items: Vec<Strong<DependencyObject>> = (0..3)
        .map(|index| {
            let item = ListBoxItem::create();
            ContentControl::set_content(&item, text(&format!("{index}"))).expect("Content");
            item
        })
        .collect();
    let root = window();
    let list = ListBox::create();
    let collection = ItemsControl::items(&list);
    for item in &items {
        ItemCollection::append(&collection, Value::Object(item.clone()));
    }
    set_size(&list, 200.0, 200.0);
    set_top_left(&list);
    root.set_content(&list);
    list.set_value(PropertyIndex(uno_meta::tables::PROP_SELECTOR_SELECTEDINDEX), Value::I32(1))
        .expect("SelectedIndex");
    root.layout().expect("layout");

    assert!(SelectorItem::is_selected(&items[1]), "the selected container is selected");
    assert!(!SelectorItem::is_selected(&items[0]));
    assert!(!SelectorItem::is_selected(&items[2]));

    Selector::set_selected_index(&list, 2).expect("SelectedIndex");
    assert!(
        !SelectorItem::is_selected(&items[1]),
        "the previously selected container must be deselected"
    );
    assert!(
        SelectorItem::is_selected(&items[2]),
        "the newly selected container must be selected"
    );
}

#[test]
fn when_touch_hold_item_then_selected() {
    // Given_ListBox.cs: When_Touch_Hold_Item_Then_Selected — WinUI's ListBoxItem selects on the
    // unhandled RightTapped that follows a touch hold.
    let items: Vec<Strong<DependencyObject>> = (0..3)
        .map(|index| {
            let item = ListBoxItem::create();
            ContentControl::set_content(&item, text(&format!("{index}"))).expect("Content");
            item
        })
        .collect();
    let root = window();
    let list = ListBox::create();
    let collection = ItemsControl::items(&list);
    for item in &items {
        ItemCollection::append(&collection, Value::Object(item.clone()));
    }
    set_size(&list, 200.0, 200.0);
    set_top_left(&list);
    root.set_content(&list);
    root.layout().expect("layout");

    let mut args = RoutedEventArgs::new();
    Control::invoke_right_tapped_unhandled(&items[1], &mut args);
    assert_eq!(Selector::selected_index(&list), 1);
    assert!(SelectorItem::is_selected(&items[1]));
}

#[test]
fn list_box_pointer_click_selects_item() {
    let (root, list) = list_box_with(3);
    click_at(&root, 50.0, 45.0);
    assert_eq!(Selector::selected_index(&list), 1, "the click selects item 1");
    assert!(SelectorItem::is_selected(&container_at(&list, 1)));
    assert!(!SelectorItem::is_selected(&container_at(&list, 0)));
}

#[test]
fn list_box_keyboard_arrows_move_focus_and_space_selects() {
    let (root, list) = list_box_with(3);
    ListBox::set_single_selection_follows_focus(&list, false).expect("SingleSelectionFollowsFocus");
    let first = container_at(&list, 0);
    assert!(UIElement::focus(&first, FocusState::Keyboard));
    send(&root, &key_event(VK_SPACE, 0));
    assert_eq!(Selector::selected_index(&list), 0, "Space selects the focused item");
    send(&root, &key_event(VK_DOWN, 0));
    assert_eq!(
        Selector::selected_index(&list),
        0,
        "with SingleSelectionFollowsFocus false the arrow only moves focus"
    );
    assert_ne!(UIElement::focus_state(&container_at(&list, 1)), FocusState::Unfocused);
    send(&root, &key_event(VK_SPACE, 0));
    assert_eq!(Selector::selected_index(&list), 1, "Space selects the newly focused item");
    send(&root, &key_event(VK_END, 0));
    send(&root, &key_event(VK_SPACE, 0));
    assert_eq!(Selector::selected_index(&list), 2);
    send(&root, &key_event(VK_HOME, 0));
    send(&root, &key_event(VK_SPACE, 0));
    assert_eq!(Selector::selected_index(&list), 0);
}

#[test]
fn list_box_single_selection_follows_focus() {
    let (root, list) = list_box_with(3);
    assert!(UIElement::focus(&container_at(&list, 0), FocusState::Keyboard));
    send(&root, &key_event(VK_DOWN, 0));
    assert_eq!(Selector::selected_index(&list), 1);
}

#[test]
fn list_box_multiple_and_extended_selection_modes() {
    let (root, list) = list_box_with(3);
    ListBox::set_selection_mode(&list, SELECTION_MODE_MULTIPLE).expect("SelectionMode");
    assert!(UIElement::focus(&container_at(&list, 0), FocusState::Keyboard));
    support::drain_posted_work();
    send(&root, &key_event(VK_SPACE, 0));
    send(&root, &key_event(VK_DOWN, 0));
    send(&root, &key_event(VK_SPACE, 0));
    assert_eq!(selector::selected_indices(&list), vec![0, 1]);
    assert_eq!(ItemCollection::size(&ListBox::selected_items(&list)), 2);

    send(&root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert_eq!(selector::selected_indices(&list), vec![0, 1, 2], "Ctrl+A selects all");
    send(&root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(selector::selected_indices(&list).is_empty(), "Ctrl+A again deselects all");

    ListBox::set_selection_mode(&list, SELECTION_MODE_EXTENDED).expect("SelectionMode");
    assert!(UIElement::focus(&container_at(&list, 0), FocusState::Keyboard));
    support::drain_posted_work();
    send(&root, &key_event(VK_SPACE, 0));
    assert_eq!(selector::selected_indices(&list), vec![0]);
    send(&root, &key_event(VK_DOWN, VIRTUAL_KEY_MODIFIER_SHIFT));
    assert_eq!(selector::selected_indices(&list), vec![0, 1], "Shift+Down extends the range");
    send(&root, &key_event(VK_DOWN, VIRTUAL_KEY_MODIFIER_CONTROL));
    send(&root, &key_event(VK_SPACE, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert_eq!(selector::selected_indices(&list), vec![0, 1, 2], "Ctrl+Space toggles into the selection");

    ListBox::set_selection_mode(&list, SELECTION_MODE_SINGLE).expect("SelectionMode");
    assert_eq!(
        selector::selected_indices(&list).len(),
        1,
        "switching to Single keeps only the current selection"
    );
}

#[test]
fn list_box_selected_value_path_resolves_member() {
    struct Model {
        name: &'static str,
    }
    impl uno_binding::BindableObject for Model {
        fn get(&self, name: &str) -> Result<Option<Value>, uno_binding::SourceError> {
            Ok((name == "Name").then(|| text(self.name)))
        }
        fn set(&self, _name: &str, _value: Value) -> Result<(), uno_binding::SourceError> {
            Ok(())
        }
        fn subscribe(&self, _name: &str, _cb: uno_binding::PropertyChangeFn, _ctx: *mut c_void) -> u64 {
            0
        }
        fn unsubscribe(&self, _name: &str, _token: u64) {}
    }
    let list = ListBox::create();
    let items = ItemsControl::items(&list);
    ItemCollection::append(
        &items,
        Value::Object(uno_binding::ExternalObjectReference::wrap(Rc::new(Model { name: "Alpha" }))),
    );
    ItemCollection::append(
        &items,
        Value::Object(uno_binding::ExternalObjectReference::wrap(Rc::new(Model { name: "Beta" }))),
    );
    Selector::set_selected_value_path(&list, "Name").expect("SelectedValuePath");
    Selector::set_selected_index(&list, 1).expect("SelectedIndex");
    assert_eq!(Selector::selected_value(&list), text("Beta"));
    Selector::set_selected_value(&list, text("Alpha")).expect("SelectedValue");
    assert_eq!(Selector::selected_index(&list), 0);
    assert_eq!(Selector::selected_value(&list), text("Alpha"));
}

#[test]
fn list_box_selected_item_pending_until_items_source() {
    let list = ListBox::create();
    Selector::set_selected_item(&list, text("later")).expect("SelectedItem");
    assert_eq!(Selector::selected_item(&list), Value::Null, "pending while there is no source");
    let source = ItemCollection::create();
    ItemCollection::append(&source, text("first"));
    ItemCollection::append(&source, text("later"));
    ItemsControl::set_items_source(&list, Value::Object(source)).expect("ItemsSource");
    assert_eq!(Selector::selected_index(&list), 1, "the pending item is applied when items arrive");
}

#[test]
fn list_box_item_visual_states_follow_pointer_and_selection() {
    let (root, list) = list_box_with(2);
    let second = container_at(&list, 1);
    assert!(current_states(&second).contains(&"Normal".to_string()));

    send(&root, &mouse(InputKind::PointerMove, 50.0, 45.0, false));
    assert!(current_states(&second).contains(&"PointerOver".to_string()));

    send(&root, &mouse(InputKind::PointerDown, 50.0, 45.0, true));
    assert!(current_states(&second).contains(&"Pressed".to_string()));

    send(&root, &mouse(InputKind::PointerUp, 50.0, 45.0, false));
    assert_eq!(Selector::selected_index(&list), 1);
    assert!(
        current_states(&second).contains(&"SelectedPointerOver".to_string()),
        "the selected item under the pointer goes to SelectedPointerOver: {:?}",
        current_states(&second)
    );
    send(&root, &mouse(InputKind::PointerMove, 180.0, 180.0, false));
    assert!(
        current_states(&second).contains(&"Selected".to_string()),
        "the focused selected item goes to Selected: {:?}",
        current_states(&second)
    );

    second.set_value(PropertyIndex(uno_meta::tables::PROP_CONTROL_ISENABLED), Value::Bool(false))
        .expect("IsEnabled");
    assert!(current_states(&second).contains(&"Disabled".to_string()));
}

#[test]
fn list_box_automation_peer_reports_selection_pattern() {
    let (root, list) = list_box_with(3);
    Selector::set_selected_index(&list, 1).expect("SelectedIndex");
    root.layout().expect("layout");

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&list).expect("ListBox peer");
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "ListBox");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer).expect("type"), 8, "List");
    let selection_pattern = AutomationPeer::get_pattern(&peer, PATTERN_SELECTION)
        .expect("GetPattern")
        .expect("Selection pattern");
    assert!(!selection::can_select_multiple(&selection_pattern).expect("CanSelectMultiple"));
    assert!(!selection::is_selection_required(&selection_pattern).expect("IsSelectionRequired"));
    let selected = selection::get_selection(&selection_pattern).expect("GetSelection");
    assert_eq!(selected.len(), 1);
    assert!(FrameworkElementAutomationPeer::owner(&selected[0]).expect("owner").ptr_eq(&container_at(&list, 1)));

    let item_peer = FrameworkElementAutomationPeer::create_peer_for_element(&container_at(&list, 1))
        .expect("ListBoxItem peer");
    assert_eq!(AutomationPeer::get_class_name(&item_peer).expect("class"), "ListBoxItem");
    let item_pattern = AutomationPeer::get_pattern(&item_peer, PATTERN_SELECTION_ITEM)
        .expect("GetPattern")
        .expect("SelectionItem pattern");
    assert!(selection_item::is_selected(&item_pattern).expect("IsSelected"));
    let container_peer = selection_item::selection_container(&item_pattern)
        .expect("SelectionContainer")
        .expect("container peer");
    assert!(container_peer.ptr_eq(&peer));

    selection_item::select(&item_pattern).expect("Select");
    assert_eq!(Selector::selected_index(&list), 1);
}

// ---------------------------------------------------------------------------------------------
// Re-entrancy (T-08-10, ADR 0003): selection callbacks never run under a held borrow.
// ---------------------------------------------------------------------------------------------

extern "C" fn reselect_on_first_event(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(args) = args.payload::<SelectionChangedEventArgs>() else {
        return;
    };
    if args.added_items() == [text("item 0")] {
        let selector = uno_base::Weak::from_ref(sender).upgrade().expect("sender");
        Selector::set_selected_index(&selector, 2).expect("re-entrant SelectedIndex");
    }
}

#[test]
fn list_box_reentrant_selection_changed_queues_mutation() {
    let (_root, list) = list_box_with(3);
    UIElement::add_handler(
        &list,
        EventIndex(EVENT_SELECTOR_SELECTIONCHANGED),
        reselect_on_first_event,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        &list,
        EventIndex(EVENT_SELECTOR_SELECTIONCHANGED),
        record_selection,
        std::ptr::null_mut(),
        None,
        false,
    );
    take_events();

    Selector::set_selected_index(&list, 0).expect("SelectedIndex");
    assert_eq!(
        selector::selected_indices(&list),
        vec![2],
        "the queued re-entrant selection is applied after the raise"
    );
    assert_eq!(Selector::selected_index(&list), 2);
    assert!(SelectorItem::is_selected(&container_at(&list, 2)));
    assert!(!SelectorItem::is_selected(&container_at(&list, 0)));
    let events = take_events();
    assert_eq!(events.len(), 2, "one raise per applied selection: {events:?}");
}

extern "C" fn mutate_items_on_first_event(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let Some(args) = args.payload::<SelectionChangedEventArgs>() else {
        return;
    };
    if args.added_items() == [text("item 0")] {
        let selector = uno_base::Weak::from_ref(sender).upgrade().expect("sender");
        let items = ItemsControl::items(&selector);
        ItemCollection::remove_at(&items, 2).expect("remove last item");
    }
}

#[test]
fn list_box_reentrant_items_mutation_in_handler_is_consistent() {
    let (_root, list) = list_box_with(3);
    UIElement::add_handler(
        &list,
        EventIndex(EVENT_SELECTOR_SELECTIONCHANGED),
        mutate_items_on_first_event,
        std::ptr::null_mut(),
        None,
        false,
    );
    Selector::set_selected_index(&list, 0).expect("SelectedIndex");
    assert_eq!(ItemCollection::size(&ItemsControl::items(&list)), 2);
    assert_eq!(Selector::selected_index(&list), 0);
    assert_eq!(Selector::selected_item(&list), text("item 0"));
    assert_eq!(selector::selected_indices(&list), vec![0]);
}

// ---------------------------------------------------------------------------------------------
// ItemsControl/ListViewBase Items rows (Given_ListViewBase_Items.cs).
// ---------------------------------------------------------------------------------------------

#[test]
fn when_items_added_count_updated() {
    let list = ListView::create();
    let items = ItemsControl::items(&list);
    assert_eq!(ItemCollection::size(&items), 0);
    ItemCollection::append(&items, text("a"));
    ItemCollection::append(&items, text("b"));
    assert_eq!(ItemCollection::size(&items), 2);
    assert_eq!(ItemCollection::size(&ItemsControl::items(&list)), 2);
}

#[test]
fn when_items_source_used_items_not_null() {
    let list = ListView::create();
    let source = ItemCollection::create();
    ItemCollection::append(&source, text("a"));
    ItemsControl::set_items_source(&list, Value::Object(source)).expect("ItemsSource");
    let items = ItemsControl::items(&list);
    assert_eq!(ItemCollection::size(&items), 1);
    assert_eq!(ItemCollection::get_at(&items, 0).expect("item"), text("a"));
}

#[test]
fn when_items_source_set_to_empty_items_cleared() {
    let list = ListView::create();
    let source = ItemCollection::create();
    ItemCollection::append(&source, text("a"));
    ItemsControl::set_items_source(&list, Value::Object(source)).expect("ItemsSource");
    let empty = ItemCollection::create();
    ItemsControl::set_items_source(&list, Value::Object(empty)).expect("ItemsSource");
    assert_eq!(ItemCollection::size(&ItemsControl::items(&list)), 0);
}

#[test]
fn list_view_and_grid_view_default_panels() {
    let root = window();
    let list_view = ListView::create();
    ItemCollection::append(&ItemsControl::items(&list_view), text("a"));
    set_size(&list_view, 200.0, 100.0);
    let grid_view = GridView::create();
    ItemCollection::append(&ItemsControl::items(&grid_view), text("a"));
    set_size(&grid_view, 200.0, 100.0);
    let panel = StackPanel::create();
    support::append_child(&panel, &list_view);
    support::append_child(&panel, &grid_view);
    root.set_content(&panel);
    root.layout().expect("layout");
    assert_eq!(
        ItemsControl::items_panel_root(&list_view).expect("panel").type_index(),
        TypeIndex(TYPE_ITEMSSTACKPANEL)
    );
    assert_eq!(
        ItemsControl::items_panel_root(&grid_view).expect("panel").type_index(),
        TypeIndex(TYPE_ITEMSWRAPGRID)
    );
}

#[test]
fn list_view_base_generates_containers_through_item_container_generator() {
    let root = window();
    let list_view = ListView::create();
    let items = ItemsControl::items(&list_view);
    for index in 0..4 {
        ItemCollection::append(&items, text(&format!("item {index}")));
    }
    let style = item_style(TypeIndex(TYPE_LISTVIEWITEM), item_border_template);
    ItemsControl::set_item_container_style(&list_view, Some(&style)).expect("ItemContainerStyle");
    set_size(&list_view, 200.0, 120.0);
    set_top_left(&list_view);
    root.set_content(&list_view);
    root.layout().expect("layout");

    let generator = ItemsControl::item_container_generator(&list_view);
    let first = container_at(&list_view, 0);
    assert_eq!(first.type_index(), TypeIndex(TYPE_LISTVIEWITEM));
    assert_eq!(
        ContentControl::content(&first),
        text("item 0"),
        "the generated container is prepared with its item"
    );
    assert_eq!(
        ItemsControl::index_from_container(&list_view, &first),
        0,
        "the container maps back to its index through the control's container mapping"
    );
    let panel = ItemsControl::items_panel_root(&list_view).expect("panel");
    assert!(
        uno_element::ModernCollectionBasePanel::is_modern_collection_base_panel(&panel),
        "the ItemsStackPanel host maps the containers over the IGeneratorHost"
    );
    let _ = generator;

    Selector::set_selected_index(&list_view, 1).expect("SelectedIndex");
    assert!(SelectorItem::is_selected(&container_at(&list_view, 1)));
    assert!(!SelectorItem::is_selected(&first));
}

#[test]
fn list_view_base_recycles_containers_when_items_change() {
    let root = window();
    let list_view = ListView::create();
    let source = ItemCollection::create();
    for index in 0..3 {
        ItemCollection::append(&source, text(&format!("item {index}")));
    }
    ItemsControl::set_items_source(&list_view, Value::Object(source)).expect("ItemsSource");
    let style = item_style(TypeIndex(TYPE_LISTVIEWITEM), item_border_template);
    ItemsControl::set_item_container_style(&list_view, Some(&style)).expect("ItemContainerStyle");
    set_size(&list_view, 200.0, 200.0);
    set_top_left(&list_view);
    root.set_content(&list_view);
    root.layout().expect("layout");
    assert_eq!(ContentControl::content(&container_at(&list_view, 0)), text("item 0"));

    let replacement = ItemCollection::create();
    ItemCollection::append(&replacement, text("fresh 0"));
    ItemCollection::append(&replacement, text("fresh 1"));
    ItemsControl::set_items_source(&list_view, Value::Object(replacement)).expect("ItemsSource");
    root.layout().expect("layout");
    let fresh = container_at(&list_view, 0);
    assert_eq!(fresh.type_index(), TypeIndex(TYPE_LISTVIEWITEM));
    assert_eq!(
        ContentControl::content(&fresh),
        text("fresh 0"),
        "the recycled container is re-prepared for the new item"
    );
    assert!(ItemsControl::container_from_index(&list_view, 2).is_none());
}

#[test]
fn list_view_base_selection_modes_and_item_click() {
    let (root, list_view) = list_view_like_with("list", 3, stack_panel_recipe, TypeIndex(TYPE_LISTVIEWITEM));
    ListViewBase::set_is_item_click_enabled(&list_view, true).expect("IsItemClickEnabled");
    UIElement::add_handler(
        &list_view,
        EventIndex(EVENT_LISTVIEWBASE_ITEMCLICK),
        record_item_click,
        std::ptr::null_mut(),
        None,
        false,
    );
    take_item_clicks();

    click_at(&root, 50.0, 15.0);
    assert_eq!(take_item_clicks(), vec![text("item 0")], "ItemClick reports the clicked item");
    assert_eq!(Selector::selected_index(&list_view), 0);

    ListViewBase::set_selection_mode(&list_view, LIST_VIEW_SELECTION_MODE_MULTIPLE)
        .expect("SelectionMode");
    click_at(&root, 50.0, 45.0);
    assert_eq!(take_item_clicks(), vec![text("item 1")]);
    assert_eq!(selector::selected_indices(&list_view), vec![0, 1]);

    ListViewBase::set_selection_mode(&list_view, LIST_VIEW_SELECTION_MODE_NONE)
        .expect("SelectionMode");
    click_at(&root, 50.0, 75.0);
    assert_eq!(take_item_clicks(), vec![text("item 2")], "ItemClick still fires with None");
    assert_eq!(
        selector::selected_indices(&list_view),
        vec![0, 1],
        "SelectionMode.None does not change the selection"
    );
}

#[test]
fn list_view_keyboard_space_and_ctrl_space() {
    let (root, list_view) = list_view_like_with("list", 3, stack_panel_recipe, TypeIndex(TYPE_LISTVIEWITEM));
    ListViewBase::set_selection_mode(&list_view, LIST_VIEW_SELECTION_MODE_EXTENDED)
        .expect("SelectionMode");
    assert!(UIElement::focus(&container_at(&list_view, 0), FocusState::Keyboard));
    send(&root, &key_event(VK_SPACE, 0));
    assert_eq!(selector::selected_indices(&list_view), vec![0]);
    send(&root, &key_event(VK_DOWN, VIRTUAL_KEY_MODIFIER_SHIFT));
    assert_eq!(selector::selected_indices(&list_view), vec![0, 1], "Shift+Down extends the range");
    send(&root, &key_event(VK_SPACE, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert_eq!(selector::selected_indices(&list_view), vec![0], "Ctrl+Space removes the focused item");
    send(&root, &key_event(VK_SPACE, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert_eq!(selector::selected_indices(&list_view), vec![0, 1], "Ctrl+Space adds it back");
}

#[test]
fn when_selection_mode_none_masks_selected() {
    // Given_ListViewBaseItem.cs: When_SelectionMode_None_Masks_Selected
    let (root, list_view) = list_view_like_with("list", 3, stack_panel_recipe, TypeIndex(TYPE_LISTVIEWITEM));
    ListViewBase::set_selection_mode(&list_view, LIST_VIEW_SELECTION_MODE_NONE)
        .expect("SelectionMode");
    click_at(&root, 50.0, 15.0);
    assert_eq!(Selector::selected_index(&list_view), -1);
    assert!(!SelectorItem::is_selected(&container_at(&list_view, 0)));
    assert!(selector::selected_indices(&list_view).is_empty());
    root.layout().expect("layout");
}

// ---------------------------------------------------------------------------------------------
// Visual states (Given_VisualStateManager.cs).
// ---------------------------------------------------------------------------------------------

fn visual_state_list(kind: &str) -> (TestRoot, Strong<DependencyObject>) {
    let root = window();
    let list = if kind == "grid" {
        GridView::create()
    } else {
        ListView::create()
    };
    let item_type = if kind == "grid" {
        TypeIndex(TYPE_GRIDVIEWITEM)
    } else {
        TypeIndex(TYPE_LISTVIEWITEM)
    };
    let source = ItemCollection::create();
    for index in 0..3 {
        ItemCollection::append(&source, text(&format!("{index}")));
    }
    ItemsControl::set_items_source(&list, Value::Object(source)).expect("ItemsSource");
    ItemsControl::set_items_panel(
        &list,
        Some(&ItemsPanelTemplate::create(TemplateFactory::new(stack_panel_recipe))),
    )
    .expect("ItemsPanel");
    let style = item_style(item_type, state_item_template);
    ItemsControl::set_item_container_style(&list, Some(&style)).expect("ItemContainerStyle");
    set_size(&list, 200.0, 200.0);
    set_top_left(&list);
    root.set_content(&list);
    root.layout().expect("layout");
    (root, list)
}

#[test]
fn selector_item_selected_state() {
    let (_root, grid) = visual_state_list("grid");
    let source_items = selector::item_values(&grid);
    Selector::set_selected_item(&grid, source_items[2].clone()).expect("SelectedItem");
    let container2 = container_at(&grid, 2);
    assert_eq!(container2.type_index(), TypeIndex(TYPE_GRIDVIEWITEM));
    assert!(
        current_states(&container2).contains(&"Selected".to_string()),
        "container2 is not in Selected state: {:?}",
        current_states(&container2)
    );
}

#[test]
fn selector_item_multi_select_state_gv() {
    let (_root, grid) = visual_state_list("grid");
    ListViewBase::set_selection_mode(&grid, LIST_VIEW_SELECTION_MODE_MULTIPLE)
        .expect("SelectionMode");
    let container2 = container_at(&grid, 2);
    assert!(
        current_states(&container2).contains(&"MultiSelectEnabled".to_string()),
        "container2 is not in MultiSelectEnabled state: {:?}",
        current_states(&container2)
    );
}

#[test]
fn selector_item_multi_select_state_lv() {
    let (_root, list_view) = visual_state_list("list");
    ListViewBase::set_selection_mode(&list_view, LIST_VIEW_SELECTION_MODE_MULTIPLE)
        .expect("SelectionMode");
    let container2 = container_at(&list_view, 2);
    assert!(
        current_states(&container2).contains(&"MultiSelectEnabled".to_string()),
        "container2 is not in MultiSelectEnabled state: {:?}",
        current_states(&container2)
    );
}

// ---------------------------------------------------------------------------------------------
// TransformToVisual through ListView items (Given_UIElement.TransformToVisual.cs).
// ---------------------------------------------------------------------------------------------

#[test]
fn when_transform_to_visual_through_list_view() {
    let root = window();
    let list_view = ListView::create();
    ListViewBase::set_selection_mode(&list_view, LIST_VIEW_SELECTION_MODE_NONE)
        .expect("SelectionMode");
    ItemsControl::set_items_panel(
        &list_view,
        Some(&ItemsPanelTemplate::create(TemplateFactory::new(stack_panel_recipe))),
    )
    .expect("ItemsPanel");
    let style = item_style(TypeIndex(TYPE_LISTVIEWITEM), item_border_template);
    ItemsControl::set_item_container_style(&list_view, Some(&style)).expect("ItemContainerStyle");
    let source = ItemCollection::create();
    for index in 0..10 {
        ItemCollection::append(&source, text(&format!("{}", index + 1)));
    }
    ItemsControl::set_items_source(&list_view, Value::Object(source)).expect("ItemsSource");
    set_size(&list_view, 200.0, 300.0);
    list_view
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN),
            Value::Struct(StructValue::Thickness(Thickness {
                left: 15.0,
                top: 15.0,
                right: 0.0,
                bottom: 0.0,
            })),
        )
        .expect("Margin");
    set_top_left(&list_view);
    root.set_content(&list_view);
    root.layout().expect("layout");

    for index in [0u32, 2] {
        let container = container_at(&list_view, index);
        let to_list = UIElement::transform_to_visual(&container, Some(&list_view));
        assert!((to_list.offset_x - 0.0).abs() < 1.5, "x: {}", to_list.offset_x);
        assert!(
            (to_list.offset_y - 30.0 * index as f64).abs() < 1.5,
            "y for item {index}: {}",
            to_list.offset_y
        );
        let to_root = UIElement::transform_to_visual(&container, None);
        assert!((to_root.offset_x - 15.0).abs() < 1.5, "root x: {}", to_root.offset_x);
        assert!(
            (to_root.offset_y - (15.0 + 30.0 * index as f64)).abs() < 1.5,
            "root y for item {index}: {}",
            to_root.offset_y
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Automation peers (Given_AccessibleListView.cs, Given_AutomationPeerProviderTargets.cs,
// Given_ListViewBaseAutomationPeer.cs).
// ---------------------------------------------------------------------------------------------

#[test]
fn when_list_view_created_then_has_list_control_type() {
    let (_root, list_view) = list_view_like_with("list", 3, stack_panel_recipe, TypeIndex(TYPE_LISTVIEWITEM));
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&list_view).expect("peer");
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "ListView");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer).expect("type"), 8, "List");
    assert!(AutomationPeer::get_pattern(&peer, PATTERN_SELECTION)
        .expect("GetPattern")
        .is_some());
    assert!(AutomationPeer::get_pattern(&peer, PATTERN_ITEM_CONTAINER)
        .expect("GetPattern")
        .is_some());
}

#[test]
fn when_space_pressed_then_item_selected() {
    let (root, list_view) = list_view_like_with("list", 3, stack_panel_recipe, TypeIndex(TYPE_LISTVIEWITEM));
    assert!(UIElement::focus(&container_at(&list_view, 0), FocusState::Keyboard));
    send(&root, &key_event(VK_SPACE, 0));
    assert_eq!(Selector::selected_index(&list_view), 0);
    assert!(SelectorItem::is_selected(&container_at(&list_view, 0)));
}

#[test]
fn when_item_is_selected_then_item_peer_reports_is_selected() {
    let (_root, list_view) = list_view_like_with("list", 3, stack_panel_recipe, TypeIndex(TYPE_LISTVIEWITEM));
    Selector::set_selected_index(&list_view, 1).expect("SelectedIndex");
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&list_view).expect("peer");
    let selected = selection::get_selection(
        &AutomationPeer::get_pattern(&peer, PATTERN_SELECTION)
            .expect("GetPattern")
            .expect("Selection"),
    )
    .expect("GetSelection");
    assert_eq!(selected.len(), 1);
    let item_pattern = AutomationPeer::get_pattern(&selected[0], PATTERN_SELECTION_ITEM)
        .expect("GetPattern")
        .expect("SelectionItem");
    assert!(selection_item::is_selected(&item_pattern).expect("IsSelected"));
}

#[test]
fn when_list_view_children_are_resolved_then_provider_owners_are_distinct_containers() {
    let (_root, list_view) = list_view_like_with("list", 2, stack_panel_recipe, TypeIndex(TYPE_LISTVIEWITEM));
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&list_view).expect("peer");
    let children = AutomationPeer::get_children(&peer).expect("children");
    assert_eq!(children.len(), 2, "ListView exposes one peer per realised container");
    let first = FrameworkElementAutomationPeer::owner(&children[0]).expect("owner");
    let second = FrameworkElementAutomationPeer::owner(&children[1]).expect("owner");
    assert!(first.ptr_eq(&container_at(&list_view, 0)));
    assert!(second.ptr_eq(&container_at(&list_view, 1)));
    assert!(!first.ptr_eq(&second), "distinct item peers resolve to distinct containers");
}

#[test]
fn list_view_peer_item_container_find_item_by_property() {
    let (_root, list_view) = list_view_like_with("list", 3, stack_panel_recipe, TypeIndex(TYPE_LISTVIEWITEM));
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&list_view).expect("peer");
    let container_pattern = AutomationPeer::get_pattern(&peer, PATTERN_ITEM_CONTAINER)
        .expect("GetPattern")
        .expect("ItemContainer");
    let found = item_container::find_item_by_property(&container_pattern, None, 30005, "item 2")
        .expect("FindItemByProperty")
        .expect("item 2 peer");
    assert!(peer_owner(&found).ptr_eq(&container_at(&list_view, 2)));
    let next = item_container::find_item_by_property(&container_pattern, Some(&found), 30005, "item 0")
        .expect("FindItemByProperty");
    assert!(next.is_none(), "the search starts after startAfter");
}

fn peer_owner(peer: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    FrameworkElementAutomationPeer::owner(peer).expect("owner")
}

thread_local! {
    static CUSTOM_PEER_CHILDREN_CALLED: Cell<bool> = const { Cell::new(false) };
}

static CUSTOM_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_children_core: Some(custom_get_children_core),
    ..AutomationPeerOverrides::NONE
};

static CUSTOM_LIST_VIEW_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(uno_meta::tables::TYPE_LISTVIEWAUTOMATIONPEER),
    base: Some(ListViewAutomationPeer::class_vtable()),
    overrides: Some(&CUSTOM_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn custom_get_children_core(
    peer: &Strong<DependencyObject>,
) -> AutomationResult<Vec<Strong<DependencyObject>>> {
    CUSTOM_PEER_CHILDREN_CALLED.with(|called| called.set(true));
    // Uno calls base.GetChildrenCore(). Resolve the ListView peer override so the
    // template's ScrollViewer does not replace the item peers in the result.
    let base = ListViewAutomationPeer::class_vtable()
        .overrides_chain::<AutomationPeerOverrides>()
        .find_map(|overrides| overrides.get_children_core)
        .expect("ListViewAutomationPeer.GetChildrenCore");
    base(peer)
}

#[test]
fn when_get_children_core_overridden_with_win_ui_signature() {
    let (_root, list_view) = list_view_like_with("list", 3, stack_panel_recipe, TypeIndex(TYPE_LISTVIEWITEM));
    let peer = FrameworkElementAutomationPeer::create_with_vtable(&list_view, &CUSTOM_LIST_VIEW_PEER_VTABLE);
    CUSTOM_PEER_CHILDREN_CALLED.with(|called| called.set(false));
    let children = AutomationPeer::get_children(&peer).expect("children");
    assert!(CUSTOM_PEER_CHILDREN_CALLED.with(Cell::get), "the override ran");
    assert_eq!(children.len(), 3);
}

#[test]
fn selector_item_activates_by_name_and_is_selected_defaults_false() {
    let item = activate("Microsoft.UI.Xaml.Controls.ListBoxItem").expect("ListBoxItem activates");
    assert_eq!(item.type_index(), TypeIndex(TYPE_LISTBOXITEM));
    assert!(!SelectorItem::is_selected(&item));
    SelectorItem::set_is_selected(&item, true).expect("IsSelected");
    assert!(SelectorItem::is_selected(&item));
    let selector_item = activate("Microsoft.UI.Xaml.Controls.Primitives.SelectorItem");
    assert_eq!(selector_item.err(), Some(uno_element::ActivationError::NotActivatable));
    let list_view_item = activate("Microsoft.UI.Xaml.Controls.ListViewItem").expect("ListViewItem activates");
    assert_eq!(list_view_item.type_index(), TypeIndex(TYPE_LISTVIEWITEM));
    let grid_view_item = activate("Microsoft.UI.Xaml.Controls.GridViewItem").expect("GridViewItem activates");
    assert_eq!(grid_view_item.type_index(), TypeIndex(TYPE_GRIDVIEWITEM));
    let lv = activate("Microsoft.UI.Xaml.Controls.ListView").expect("ListView activates");
    assert_eq!(lv.type_index(), TypeIndex(TYPE_LISTVIEW));
    let gv = activate("Microsoft.UI.Xaml.Controls.GridView").expect("GridView activates");
    assert_eq!(gv.type_index(), TypeIndex(TYPE_GRIDVIEW));
    let base = activate("Microsoft.UI.Xaml.Controls.ListViewBase");
    assert_eq!(base.err(), Some(uno_element::ActivationError::NotActivatable));
    assert!(ListViewItem::template_settings(&list_view_item).is_some());
    assert!(GridViewItem::template_settings(&grid_view_item).is_some());
}

// ---------------------------------------------------------------------------------------------
// FlipView (08-08): selection, navigation buttons, keyboard, wheel, touch swipe, peer.
// ---------------------------------------------------------------------------------------------

mod flip_view {
    use super::*;
    use uno_element::scrolling::ScrollViewer;
    use uno_element::selectors::flip_view::FlipView;
    use uno_element::selectors::flip_view_item::FlipViewItem;
    use uno_element::{Grid, ItemsPresenter, prepare_frame};
    use uno_meta::tables::{
        PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY,
        PROP_STACKPANEL_ORIENTATION, PROP_UIELEMENT_VISIBILITY, TYPE_BUTTON, TYPE_FLIPVIEW,
        TYPE_SCROLLVIEWER,
    };

    const FRAME_NS: u64 = 16_666_667;
    const VK_LEFT: u32 = 37;
    const VK_RIGHT: u32 = 39;

    fn brush(color: &str) -> Value {
        Value::Object(SolidColorBrush::from_string(color).expect("brush"))
    }

    /// `<Border Background="..."/>`: a clickable button template.
    fn button_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let border = Border::create();
        border.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), brush("#FFCCCCCC")).expect("Background");
        border
    }

    pub(super) fn scroll_viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let grid = Grid::create();
        let presenter = uno_element::ScrollContentPresenter::create();
        cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
        support::append_child(&grid, &presenter);
        grid
    }

    fn nav_button(cx: &mut TemplateContext, name: &str, width: f64, height: f64, h: i64, v: i64) -> Strong<DependencyObject> {
        let button = uno_element::Button::create();
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(button_template));
        Control::set_template(&button, Some(&template)).expect("button template");
        set_size(&button, width, height);
        support::set_enum(&button, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, h);
        support::set_enum(&button, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, v);
        cx.register_name(name, &button).expect(name);
        button
    }

    /// The Fluent `DefaultFlipViewStyle` template shape (FlipView_themeresources.xaml:101-305):
    /// a Grid holding the `ScrollingHost` ScrollViewer around the ItemsPresenter and the four
    /// navigation buttons.
    fn flip_view_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let grid = Grid::create();
        let sv = ScrollViewer::create();
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(scroll_viewer_template));
        Control::set_template(&sv, Some(&template)).expect("sv template");
        support::set_enum(&sv, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, 2);
        support::set_enum(&sv, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, 2);
        // `HorizontalSnapPointsType="MandatorySingle"` / `VerticalSnapPointsType="MandatorySingle"`.
        support::set_enum(&sv, uno_meta::tables::PROP_SCROLLVIEWER_HORIZONTALSNAPPOINTSTYPE, 4);
        support::set_enum(&sv, uno_meta::tables::PROP_SCROLLVIEWER_VERTICALSNAPPOINTSTYPE, 4);
        ContentControl::set_content(&sv, Value::Object(ItemsPresenter::create())).expect("content");
        cx.register_name("ScrollingHost", &sv).expect("ScrollingHost");
        support::append_child(&grid, &sv);
        for button in [
            nav_button(cx, "PreviousButtonHorizontal", 16.0, 38.0, 0, 1),
            nav_button(cx, "NextButtonHorizontal", 16.0, 38.0, 2, 1),
            nav_button(cx, "PreviousButtonVertical", 38.0, 16.0, 1, 0),
            nav_button(cx, "NextButtonVertical", 38.0, 16.0, 1, 2),
        ] {
            support::append_child(&grid, &button);
        }
        grid
    }

    fn horizontal_panel(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let panel = StackPanel::create();
        support::set_enum(&panel, PROP_STACKPANEL_ORIENTATION, 1);
        panel
    }

    fn colored(color: &str) -> Value {
        let border = Border::create();
        set_size(&border, 100.0, 100.0);
        border.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), brush(color)).expect("Background");
        Value::Object(border)
    }

    /// A templated 100x100 FlipView at the window origin (the Uno tests' `Width = 100,
    /// Height = 100` FlipView) with `items`, laid out and with its deferred offset fix run.
    fn load(flip: &Strong<DependencyObject>, items: Vec<Value>) -> (TestRoot, u64) {
        let root = window();
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_FLIPVIEW), TemplateFactory::new(flip_view_template));
        Control::set_template(flip, Some(&template)).expect("template");
        ItemsControl::set_items_panel(flip, Some(&ItemsPanelTemplate::create(TemplateFactory::new(horizontal_panel))))
            .expect("ItemsPanel");
        let collection = ItemsControl::items(flip);
        for item in items {
            ItemCollection::append(&collection, item);
        }
        set_size(flip, 100.0, 100.0);
        set_top_left(flip);
        root.set_content(flip);
        root.layout().expect("layout");
        let mut now = 0;
        settle(&root, &mut now);
        (root, now)
    }

    fn three_colors() -> Vec<Value> {
        vec![colored("#FFFF0000"), colored("#FF00FF00"), colored("#FF0000FF")]
    }

    fn settle(root: &TestRoot, now: &mut u64) {
        for _ in 0..240 {
            *now += FRAME_NS;
            prepare_frame(&root.content_root(), *now).expect("frame");
            root.pump_at(*now);
            root.layout().expect("layout");
        }
    }

    fn scrolling_host(flip: &DependencyObject) -> Strong<DependencyObject> {
        Control::get_template_child(flip, "ScrollingHost").expect("ScrollingHost")
    }

    fn visible(element: &DependencyObject) -> bool {
        element.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)) == Value::Enum(0)
    }

    fn touch(kind: InputKind, x: f64, y: f64, ts_ms: f64) -> InputEvent<'static> {
        let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
        if kind != InputKind::PointerUp {
            flags |= UNO_INPUT_FLAG_IN_CONTACT;
        }
        let event = InputEvent::new(kind, (ts_ms * 1_000_000.0) as u64)
            .with_pointer(1, PointerDeviceKind::Touch, x, y)
            .with_flags(flags);
        if kind == InputKind::PointerUp { event } else { event.with_pressure(1.0) }
    }

    /// `finger.Drag(from, to, steps, stepOffsetInMilliseconds)` along y = 50.
    fn finger_drag(root: &TestRoot, from_x: f64, to_x: f64, steps: u32, step_ms: f64, start_ms: f64) {
        send(root, &touch(InputKind::PointerDown, from_x, 50.0, start_ms));
        for i in 1..=steps {
            let x = from_x + (to_x - from_x) * f64::from(i) / f64::from(steps);
            send(root, &touch(InputKind::PointerMove, x, 50.0, start_ms + step_ms * f64::from(i)));
        }
        send(root, &touch(InputKind::PointerUp, to_x, 50.0, start_ms + step_ms * f64::from(steps)));
    }

    fn wheel(root: &TestRoot, delta: i32, ts_ms: u64) {
        let event = support::pointer_event(InputKind::PointerWheel, 1, PointerDeviceKind::Mouse, 50.0, 50.0, ts_ms * 1_000_000)
            .with_flags(UNO_INPUT_FLAG_IN_RANGE)
            .with_wheel_delta(delta);
        send(root, &event);
    }

    /// Tracer (Task 1): FlipView end to end — activation, first-item selection, the buttons,
    /// the keyboard, a touch swipe through the ScrollViewer seam, and the peer.
    #[test]
    fn tracer_flip_view_navigates_by_buttons_keyboard_swipe_and_reports_selection() {
        let flip = activate("Microsoft.UI.Xaml.Controls.FlipView").expect("FlipView activates");
        assert!(FlipView::use_touch_animations_for_all_navigation(&flip), "default true");
        FlipView::set_use_touch_animations_for_all_navigation(&flip, false).expect("UseTouchAnimations");
        let (root, mut now) = load(&flip, three_colors());
        assert_eq!(Selector::selected_index(&flip), 0, "the first item selects itself");
        assert!(!FlipView::is_vertical(&flip));
        let first = container_at(&flip, 0);
        assert_eq!(first.type_index(), TypeIndex(uno_meta::tables::TYPE_FLIPVIEWITEM));
        assert_eq!(UIElement::render_size(&first), SizeF { width: 100.0, height: 100.0 }, "items take the whole FlipView");

        // A mouse over the FlipView shows the buttons that can navigate.
        send(&root, &mouse(InputKind::PointerMove, 50.0, 50.0, false));
        assert!(FlipView::are_navigation_buttons_shown(&flip));
        let next = Control::get_template_child(&flip, "NextButtonHorizontal").expect("next");
        let previous = Control::get_template_child(&flip, "PreviousButtonHorizontal").expect("previous");
        let next_vertical = Control::get_template_child(&flip, "NextButtonVertical").expect("next v");
        assert!(visible(&next), "Next is shown");
        assert!(!visible(&previous), "nothing before the first item");
        assert!(!visible(&next_vertical), "the vertical buttons stay collapsed on a horizontal host");

        // Next button.
        root.layout().expect("layout");
        click_at(&root, 92.0, 50.0);
        assert_eq!(Selector::selected_index(&flip), 1, "Next selects the second item");
        settle(&root, &mut now);
        assert_eq!(ScrollViewer::horizontal_offset(&scrolling_host(&flip)), 100.0, "the view follows the selection");
        assert!(visible(&previous) && visible(&next));

        // Keyboard on the focused item.
        assert!(UIElement::focus(&container_at(&flip, 1), FocusState::Keyboard));
        send(&root, &key_event(VK_RIGHT, 0));
        assert_eq!(Selector::selected_index(&flip), 2);
        root.layout().expect("layout");
        assert!(!visible(&next), "nothing after the last item");
        send(&root, &key_event(VK_RIGHT, 0));
        assert_eq!(Selector::selected_index(&flip), 2, "clamped at the last item");
        send(&root, &key_event(VK_HOME, 0));
        assert_eq!(Selector::selected_index(&flip), 0);
        send(&root, &key_event(VK_END, 0));
        assert_eq!(Selector::selected_index(&flip), 2);
        send(&root, &key_event(VK_LEFT, 0));
        assert_eq!(Selector::selected_index(&flip), 1);
        settle(&root, &mut now);
        assert_eq!(ScrollViewer::horizontal_offset(&scrolling_host(&flip)), 100.0);

        // A touch swipe of more than half an item flips one item (started off the Next button,
        // which the mouse made visible).
        finger_drag(&root, 75.0, 5.0, 10, 50.0, 10_000.0);
        settle(&root, &mut now);
        assert_eq!(Selector::selected_index(&flip), 2, "the swipe flipped to the next item");
        assert_eq!(ScrollViewer::horizontal_offset(&scrolling_host(&flip)), 200.0, "the view snapped to the item");

        // The peer: Selection pattern, FlipView control type, only the visible item as a child.
        let peer = FrameworkElementAutomationPeer::create_peer_for_element(&flip).expect("peer");
        assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "FlipView");
        assert_eq!(AutomationPeer::get_automation_control_type(&peer).expect("type"), 41, "FlipView");
        let pattern = AutomationPeer::get_pattern(&peer, PATTERN_SELECTION).expect("GetPattern").expect("Selection");
        let selection_peers = selection::get_selection(&pattern).expect("GetSelection");
        assert_eq!(selection_peers.len(), 1);
        assert!(peer_owner(&selection_peers[0]).ptr_eq(&container_at(&flip, 2)));
        let children = AutomationPeer::get_children(&peer).expect("children");
        assert!(
            children.iter().any(|child| peer_owner(child).ptr_eq(&container_at(&flip, 2))),
            "the selected item is a child"
        );
        assert!(
            !children.iter().any(|child| peer_owner(child).ptr_eq(&container_at(&flip, 0))),
            "off-screen items are not children"
        );
        let item_peer = FrameworkElementAutomationPeer::create_peer_for_element(&container_at(&flip, 2)).expect("item peer");
        assert_eq!(AutomationPeer::get_class_name(&item_peer).expect("class"), "FlipViewItem");
        let item_pattern = AutomationPeer::get_pattern(&item_peer, PATTERN_SELECTION_ITEM)
            .expect("GetPattern")
            .expect("SelectionItem");
        assert!(selection_item::is_selected(&item_pattern).expect("IsSelected"));
        let first_peer = FrameworkElementAutomationPeer::create_peer_for_element(&container_at(&flip, 0)).expect("peer 0");
        let first_pattern = AutomationPeer::get_pattern(&first_peer, PATTERN_SELECTION_ITEM).expect("GetPattern").expect("SelectionItem");
        selection_item::select(&first_pattern).expect("Select");
        assert_eq!(Selector::selected_index(&flip), 0, "SelectionItem.Select selects through the FlipView");
    }

    #[test]
    fn flip_view_with_no_items_has_no_selection_and_no_buttons() {
        let flip = FlipView::create();
        let (root, _) = load(&flip, Vec::new());
        assert_eq!(Selector::selected_index(&flip), -1);
        send(&root, &mouse(InputKind::PointerMove, 50.0, 50.0, false));
        for part in ["PreviousButtonHorizontal", "NextButtonHorizontal", "PreviousButtonVertical", "NextButtonVertical"] {
            assert!(!visible(&Control::get_template_child(&flip, part).expect(part)), "{part} collapsed");
        }
        assert!(!FlipView::move_next(&flip));
        assert_eq!(Selector::selected_index(&flip), -1);
    }

    #[test]
    fn when_observable_items_source_and_added() {
        // Given_FlipView.cs: When_Observable_ItemsSource_And_Added
        let flip = FlipView::create();
        let source = ItemCollection::create();
        for index in 1..=3 {
            ItemCollection::append(&source, text(&format!("Item {index}")));
        }
        ItemsControl::set_items_source(&flip, Value::Object(source.clone())).expect("ItemsSource");
        let (_root, _) = load(&flip, Vec::new());
        assert_eq!(Selector::selected_index(&flip), 0);
        Selector::set_selected_index(&flip, 1).expect("SelectedIndex");
        assert_eq!(Selector::selected_index(&flip), 1);
        ItemCollection::append(&source, text("Item 4"));
        assert_eq!(Selector::selected_index(&flip), 1, "adding an item keeps the selection");
    }

    #[test]
    fn when_inline_items_selected_index() {
        // Given_FlipView.cs: When_Inline_Items_SelectedIndex
        let flip = FlipView::create();
        let items: Vec<Value> = ["Inline item 1", "Inline item 2"]
            .iter()
            .map(|content| {
                let item = FlipViewItem::create();
                ContentControl::set_content(&item, text(content)).expect("Content");
                Value::Object(item)
            })
            .collect();
        let (_root, _) = load(&flip, items.clone());
        assert_eq!(Selector::selected_index(&flip), 0);
        let Value::Object(first) = &items[0] else { unreachable!() };
        assert!(container_at(&flip, 0).ptr_eq(first), "a FlipViewItem is its own container");
        Selector::set_selected_index(&flip, 1).expect("SelectedIndex");
        assert_eq!(Selector::selected_index(&flip), 1);
    }

    #[test]
    fn flip_view_items_modified_keeps_previous_index_clamped() {
        // Given_FlipView.cs: When_Flipview_Items_Modified runs only off WinUI (Uno's selector
        // deselects before FlipView.OnItemsChanged); WinUI's OnItemsChanged
        // (FlipView_Partial.cpp:837-905) keeps the previous index clamped to the new count.
        let flip = FlipView::create();
        let source = ItemCollection::create();
        for index in 1..=3 {
            ItemCollection::append(&source, text(&format!("Item {index}")));
        }
        ItemsControl::set_items_source(&flip, Value::Object(source.clone())).expect("ItemsSource");
        let (_root, _) = load(&flip, Vec::new());
        assert_eq!(Selector::selected_index(&flip), 0);
        Selector::set_selected_item(&flip, text("Item 3")).expect("SelectedItem");
        assert_eq!(Selector::selected_index(&flip), 2);
        ItemCollection::remove_at(&source, 2).expect("RemoveAt");
        assert_eq!(Selector::selected_index(&flip), 1, "the removed last item's index is clamped");
        ItemCollection::remove_at(&source, 0).expect("RemoveAt");
        assert_eq!(Selector::selected_index(&flip), 0, "a removal before the selection follows it");
        assert_eq!(Selector::selected_item(&flip), text("Item 2"));
        ItemCollection::clear(&source);
        assert_eq!(Selector::selected_index(&flip), -1);
    }

    #[test]
    fn when_scroll_wheel() {
        // Given_FlipView.cs: When_ScrollWheel
        let flip = FlipView::create();
        let (root, mut now) = load(&flip, three_colors());
        assert_eq!(Selector::selected_index(&flip), 0);
        let mut ts = 1_000;
        for (delta, expected) in [(-120, 1), (-120, 2), (-120, 2), (120, 1), (120, 0), (120, 0)] {
            ts += 250;
            wheel(&root, delta, ts);
            settle(&root, &mut now);
            assert_eq!(Selector::selected_index(&flip), expected, "wheel {delta}");
        }
        // Wheel deltas closer than 200 ms in the same direction flip once.
        wheel(&root, -120, ts + 250);
        wheel(&root, -120, ts + 300);
        settle(&root, &mut now);
        assert_eq!(Selector::selected_index(&flip), 1, "a burst of same-direction deltas flips once");
    }

    #[test]
    fn when_touch_move_less_than_half_item_then_do_not_flip() {
        // Given_FlipView.cs: When_TouchMoveLessThanHalfItem_Then_DoNotFlip
        let flip = FlipView::create();
        let (root, mut now) = load(&flip, three_colors());
        assert_eq!(Selector::selected_index(&flip), 0);
        finger_drag(&root, 90.0, 70.0, 5, 500.0, 10_000.0);
        settle(&root, &mut now);
        assert_eq!(Selector::selected_index(&flip), 0);
        assert_eq!(ScrollViewer::horizontal_offset(&scrolling_host(&flip)), 0.0, "the view snaps back");
    }

    #[test]
    fn when_touch_move_more_than_half_item_then_flip_one_item() {
        // Given_FlipView.cs: When_TouchMoveMoreThanHalfItem_Then_FlipOneItem
        let flip = FlipView::create();
        let (root, mut now) = load(&flip, three_colors());
        finger_drag(&root, 90.0, 20.0, 5, 500.0, 10_000.0);
        settle(&root, &mut now);
        assert_eq!(Selector::selected_index(&flip), 1);
        assert_eq!(ScrollViewer::horizontal_offset(&scrolling_host(&flip)), 100.0);
    }

    #[test]
    fn when_touch_flick_then_flip_one_item() {
        // Given_FlipView.cs: When_TouchFlick_Then_FlipOneItem
        let flip = FlipView::create();
        let (root, mut now) = load(&flip, three_colors());
        assert_eq!(Selector::selected_index(&flip), 0);
        finger_drag(&root, 90.0, 70.0, 5, 1.0, 10_000.0);
        settle(&root, &mut now);
        assert_eq!(Selector::selected_index(&flip), 1);
    }

    #[test]
    fn when_decimal_size() {
        // Given_FlipView.cs: When_Decimal_Size
        let flip = FlipView::create();
        let items: Vec<Value> = ["First item", "Second item", "Third item"]
            .iter()
            .map(|content| {
                let item = FlipViewItem::create();
                ContentControl::set_content(&item, text(content)).expect("Content");
                Value::Object(item)
            })
            .collect();
        let (root, mut now) = load(&flip, items);
        support::set_f64(&flip, PROP_FRAMEWORKELEMENT_WIDTH, 301.333);
        root.layout().expect("layout");
        settle(&root, &mut now);
        Selector::set_selected_index(&flip, 2).expect("SelectedIndex");
        settle(&root, &mut now);
        assert_eq!(Selector::selected_index(&flip), 2, "the offset->index mapping lands on the requested page");
    }

    #[test]
    fn when_navigate_skips_an_item() {
        // Given_FlipView.cs: When_Navigate_Skips_An_Item (the radio buttons set SelectedIndex
        // and follow SelectionChanged; the FlipView must not settle back on an in-between item).
        let flip = FlipView::create();
        UIElement::add_handler(&flip, EventIndex(EVENT_SELECTOR_SELECTIONCHANGED), record_selection, std::ptr::null_mut(), None, false);
        let (root, mut now) = load(&flip, vec![colored("#FFF0FFFF"), colored("#FF0000FF"), colored("#FFFFFF00"), colored("#FFFF00FF")]);
        support::set_f64(&flip, PROP_FRAMEWORKELEMENT_WIDTH, 500.0);
        support::set_f64(&flip, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
        root.layout().expect("layout");
        settle(&root, &mut now);
        assert_eq!(Selector::selected_index(&flip), 0);
        take_events();
        Selector::set_selected_index(&flip, 2).expect("SelectedIndex");
        settle(&root, &mut now);
        assert_eq!(Selector::selected_index(&flip), 2);
        assert_eq!(take_events().last().map(|(added, _)| added.len()), Some(1), "the last SelectionChanged selected the target");
    }

    #[test]
    fn flip_view_animated_navigation_reaches_the_new_item() {
        // UseTouchAnimationsForAllNavigation (default true): an adjacent index animates the view.
        let flip = FlipView::create();
        let (root, mut now) = load(&flip, three_colors());
        Selector::set_selected_index(&flip, 1).expect("SelectedIndex");
        settle(&root, &mut now);
        assert_eq!(Selector::selected_index(&flip), 1);
        assert_eq!(ScrollViewer::horizontal_offset(&scrolling_host(&flip)), 100.0);
        Selector::set_selected_index(&flip, 0).expect("SelectedIndex");
        settle(&root, &mut now);
        assert_eq!(ScrollViewer::horizontal_offset(&scrolling_host(&flip)), 0.0);
    }
}

// ---------------------------------------------------------------------------------------------
// ModernCollectionBasePanel ListViewBase carry-over (08-08, Phase 7 D-23): reorder, keyboard
// navigation targets, sticky group headers, ContainerContentChanging.
// ---------------------------------------------------------------------------------------------

mod mcbp_list_view_base {
    use super::*;
    use uno_element::virtualization::modern_collection_base_panel_container_content_changing::{
        ContainerContentChangingEventArgs, container_content_changing_order, process_pending_phases,
    };
    use uno_element::virtualization::modern_collection_base_panel_interaction::{
        KeyNavigationAction, KeyboardReorderDirection, ReorderError, TransitionContext,
        child_transition_context, get_target_index_from_navigation_action, on_keyboard_reorder,
        reorder_items_to, supports_key_navigation_action,
    };
    use uno_element::virtualization::modern_collection_base_panel_sticky_headers::{
        configure_sticky_header, get_sticky_header_position_y, remove_sticky_header, sticky_offset,
        update_sticky_headers, uses_sticky_headers,
    };
    use uno_element::ItemsStackPanel;
    use uno_meta::tables::{
        EVENT_LISTVIEWBASE_CONTAINERCONTENTCHANGING, PROP_ITEMSSTACKPANEL_ARESTICKYGROUPHEADERSENABLED,
        PROP_TRANSLATETRANSFORM_Y, PROP_UIELEMENT_RENDERTRANSFORM,
    };
    use uno_types::RectF;

    fn items_stack_panel_recipe(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
        ItemsStackPanel::create()
    }

    fn list_view(count: usize) -> (TestRoot, Strong<DependencyObject>) {
        list_view_like_with("list", count, items_stack_panel_recipe, TypeIndex(TYPE_LISTVIEWITEM))
    }

    fn values(control: &DependencyObject) -> Vec<Value> {
        selector::item_values(control)
    }

    #[test]
    fn keyboard_reorder_moves_the_item_and_raises_the_reorder_notification() {
        let (root, list) = list_view(4);
        assert_eq!(
            on_keyboard_reorder(&list, 1, KeyboardReorderDirection::ToHigherIndex),
            Err(ReorderError::ReorderDisabled),
            "CanReorderItems gates the reorder"
        );
        ListViewBase::set_can_reorder_items(&list, true).expect("CanReorderItems");
        Selector::set_selected_index(&list, 1).expect("SelectedIndex");
        let host = ItemsControl::items_panel_root(&list).expect("panel");
        assert_eq!(child_transition_context(&host), TransitionContext::None);

        let new_index = on_keyboard_reorder(&list, 1, KeyboardReorderDirection::ToHigherIndex).expect("reorder");
        assert_eq!(new_index, 2, "the focused item moved one position up the list");
        assert_eq!(values(&list), vec![text("item 0"), text("item 2"), text("item 1"), text("item 3")]);
        assert_eq!(Selector::selected_index(&list), 2, "the moved item stays selected");
        assert_eq!(Selector::selected_item(&list), text("item 1"));
        assert_eq!(child_transition_context(&host), TransitionContext::SingleReorderList, "NotifyOfItemsReordered(1)");

        root.layout().expect("layout");
        assert_eq!(on_keyboard_reorder(&list, 2, KeyboardReorderDirection::ToLowerIndex), Ok(1));
        assert_eq!(values(&list), vec![text("item 0"), text("item 1"), text("item 2"), text("item 3")]);

        let mut tracked = 0;
        assert_eq!(reorder_items_to(&list, &[0, 1], 4, Some(&mut tracked)), Ok(2));
        assert_eq!(values(&list), vec![text("item 2"), text("item 3"), text("item 0"), text("item 1")]);
        assert_eq!(tracked, 2, "the tracked index follows its item");
        assert_eq!(child_transition_context(&host), TransitionContext::MultipleReorderList);
    }

    #[test]
    fn reorder_rejects_indices_outside_the_collection() {
        let (_root, list) = list_view(3);
        let before = values(&list);
        assert_eq!(reorder_items_to(&list, &[5], 0, None), Err(ReorderError::SourceOutOfRange));
        assert_eq!(reorder_items_to(&list, &[0], 9, None), Err(ReorderError::InsertOutOfRange));
        assert_eq!(values(&list), before, "a refused reorder changes nothing");
    }

    #[test]
    fn reorder_moves_items_in_the_items_source() {
        let (_root, list) = list_view(0);
        let source = ItemCollection::create();
        for name in ["a", "b", "c"] {
            ItemCollection::append(&source, text(name));
        }
        ItemsControl::set_items_source(&list, Value::Object(source.clone())).expect("ItemsSource");
        assert_eq!(reorder_items_to(&list, &[2], 0, None), Ok(1));
        assert_eq!(ItemCollection::get_at(&source, 0).expect("0"), text("c"), "the source vector is reordered");
        assert_eq!(values(&list), vec![text("c"), text("a"), text("b")], "Items mirrors the source");
    }

    #[test]
    fn navigation_targets_follow_the_arranged_containers() {
        let (_root, list) = list_view(5);
        assert!(supports_key_navigation_action(KeyNavigationAction::Next));
        assert_eq!(get_target_index_from_navigation_action(&list, 1, KeyNavigationAction::Down, (0, 4)), (2, true));
        assert_eq!(get_target_index_from_navigation_action(&list, 1, KeyNavigationAction::Up, (0, 4)), (0, true));
        assert_eq!(
            get_target_index_from_navigation_action(&list, 0, KeyNavigationAction::Up, (0, 4)),
            (0, false),
            "no wrap above the first item"
        );
        assert_eq!(
            get_target_index_from_navigation_action(&list, 2, KeyNavigationAction::Right, (0, 4)),
            (2, false),
            "a vertical list has nothing to the right"
        );
        assert_eq!(get_target_index_from_navigation_action(&list, 2, KeyNavigationAction::First, (0, 4)), (0, true));
        assert_eq!(get_target_index_from_navigation_action(&list, 2, KeyNavigationAction::Last, (0, 4)), (4, true));
        assert_eq!(
            get_target_index_from_navigation_action(&list, 1, KeyNavigationAction::Next, (0, 2)),
            (2, true),
            "PageDown goes to the last visible item first"
        );
        assert_eq!(
            get_target_index_from_navigation_action(&list, 2, KeyNavigationAction::Next, (0, 2)),
            (4, true),
            "then one page further"
        );
        assert_eq!(get_target_index_from_navigation_action(&list, 2, KeyNavigationAction::Previous, (2, 4)), (0, true));
    }

    #[test]
    fn grouped_headers_stick_and_unstick() {
        assert_eq!(get_sticky_header_position_y(0.0, 280.0, 100.0), 100.0, "stuck to the visible top");
        assert_eq!(get_sticky_header_position_y(0.0, 280.0, 290.0), 280.0, "pushed up by the next group");
        assert_eq!(get_sticky_header_position_y(300.0, 280.0, 100.0), 300.0, "a group below the top does not stick");

        let (_root, list) = list_view(3);
        let panel = ItemsControl::items_panel_root(&list).expect("panel");
        assert!(uses_sticky_headers(&panel), "vertical, Top placement, AreStickyGroupHeadersEnabled");
        let first = Border::create();
        let second = Border::create();
        // Group 0: header 0..20, items to 300 (bottom estimated until group 1's header is
        // configured). Group 1: header at 300.
        configure_sticky_header(&panel, &first, 0, RectF { x: 0.0, y: 0.0, width: 200.0, height: 20.0 }, None);
        configure_sticky_header(&panel, &second, 1, RectF { x: 0.0, y: 300.0, width: 200.0, height: 20.0 }, Some(600.0));

        update_sticky_headers(&panel, 100.0);
        assert_eq!(sticky_offset(&first), 100.0, "the first group's header sticks");
        assert_eq!(sticky_offset(&second), 0.0, "the next header stays with its group");
        let Value::Object(transform) = first.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)) else {
            panic!("the sticky header is translated");
        };
        assert_eq!(transform.get_value(PropertyIndex(PROP_TRANSLATETRANSFORM_Y)), Value::F64(100.0));

        update_sticky_headers(&panel, 290.0);
        assert_eq!(sticky_offset(&first), 280.0, "the next group pushes the header up");
        update_sticky_headers(&panel, 400.0);
        assert_eq!(sticky_offset(&second), 100.0, "the second header takes over");
        update_sticky_headers(&panel, 0.0);
        assert_eq!(sticky_offset(&first), 0.0, "scrolled back: unstuck");
        assert_eq!(sticky_offset(&second), 0.0);

        panel
            .set_value(PropertyIndex(PROP_ITEMSSTACKPANEL_ARESTICKYGROUPHEADERSENABLED), Value::Bool(false))
            .expect("AreStickyGroupHeadersEnabled");
        update_sticky_headers(&panel, 100.0);
        assert_eq!(sticky_offset(&first), 0.0, "disabled sticky headers stay in place");
        remove_sticky_header(&first);
        assert_eq!(sticky_offset(&first), 0.0);
    }

    thread_local! {
        static CCC: RefCell<Vec<(i32, u32, bool)>> = const { RefCell::new(Vec::new()) };
    }

    extern "C" fn record_phase(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut ContainerContentChangingEventArgs) {
        CCC.with(|log| log.borrow_mut().push((args.item_index(), args.phase(), args.in_recycle_queue())));
    }

    extern "C" fn record_ccc(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
        let Some(args) = args.payload_mut::<ContainerContentChangingEventArgs>() else {
            return;
        };
        CCC.with(|log| log.borrow_mut().push((args.item_index(), args.phase(), args.in_recycle_queue())));
        if !args.in_recycle_queue() {
            args.register_update_callback(record_phase, std::ptr::null_mut());
        }
    }

    fn take_ccc() -> Vec<(i32, u32, bool)> {
        CCC.with(|log| std::mem::take(&mut *log.borrow_mut()))
    }

    #[test]
    fn container_content_changing_fires_with_phase_and_index() {
        assert_eq!(
            container_content_changing_order([0, 3, 6, 9], true),
            vec![3, 4, 5, 6, 7, 8, 9, 2, 1, 0],
            "visible first, then the forward cache, then back toward the start"
        );
        assert_eq!(container_content_changing_order([0, 3, 6, 9], false), vec![6, 5, 4, 3, 2, 1, 0, 7, 8, 9]);
        assert!(container_content_changing_order([-1; 4], true).is_empty());

        let root = window();
        let list = ListView::create();
        UIElement::add_handler(
            &list,
            EventIndex(EVENT_LISTVIEWBASE_CONTAINERCONTENTCHANGING),
            record_ccc,
            std::ptr::null_mut(),
            None,
            false,
        );
        take_ccc();
        let items = ItemsControl::items(&list);
        for index in 0..3 {
            ItemCollection::append(&items, text(&format!("item {index}")));
        }
        let style = item_style(TypeIndex(TYPE_LISTVIEWITEM), item_border_template);
        ItemsControl::set_item_container_style(&list, Some(&style)).expect("ItemContainerStyle");
        set_size(&list, 200.0, 200.0);
        set_top_left(&list);
        root.set_content(&list);
        root.layout().expect("layout");

        let mut phase0 = take_ccc();
        phase0.sort_unstable();
        assert_eq!(phase0, vec![(0, 0, false), (1, 0, false), (2, 0, false)], "phase 0 for each prepared container");

        process_pending_phases();
        assert_eq!(
            take_ccc(),
            vec![(0, 1, false), (1, 1, false), (2, 1, false)],
            "the registered callbacks run with phase 1 in the panel's order"
        );

        ItemCollection::clear(&items);
        root.layout().expect("layout");
        let recycled = take_ccc();
        assert!(!recycled.is_empty() && recycled.iter().all(|(_, _, in_recycle)| *in_recycle), "{recycled:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// Grouping (08-08 Task 3): CollectionViewSource, grouped ListView data, GroupStyle.
// ---------------------------------------------------------------------------------------------

mod grouping {
    use super::*;
    use uno_element::selectors::collection_view_source::{CollectionViewGroup, CollectionViewSource};
    use uno_element::{DataTemplate, GroupStyle, ItemsStackPanel};
    use uno_types::RectF;

    thread_local! {
        static TEMPLATE_COUNT: Cell<u32> = const { Cell::new(0) };
    }

    fn counting_border(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
        TEMPLATE_COUNT.with(|count| count.set(count.get() + 1));
        Border::create()
    }

    /// `new ItemsControl { ItemsPanelRoot = new StackPanel(), ItemTemplate = <counting> }`.
    fn counting_items_control() -> Strong<DependencyObject> {
        TEMPLATE_COUNT.with(|count| count.set(0));
        let sut = ItemsControl::create();
        ItemsControl::set_item_template(&sut, Some(&DataTemplate::create(TemplateFactory::new(counting_border))))
            .expect("ItemTemplate");
        UIElement::measure(&sut, SizeF { width: 300.0, height: 300.0 });
        sut
    }

    fn count() -> u32 {
        TEMPLATE_COUNT.with(Cell::get)
    }

    fn collection(values: &[Value]) -> Strong<DependencyObject> {
        let collection = ItemCollection::create();
        for value in values {
            ItemCollection::append(&collection, value.clone());
        }
        collection
    }

    #[test]
    fn when_collection_view_source() {
        // Given_ItemsControl.cs: When_CollectionViewSource
        let sut = counting_items_control();
        let cvs = activate("Microsoft.UI.Xaml.Data.CollectionViewSource").expect("CollectionViewSource activates");
        ItemsControl::set_items_source(&sut, Value::Object(cvs.clone())).expect("ItemsSource = cvs");
        assert_eq!(count(), 0);
        CollectionViewSource::set_source(&cvs, Value::Object(collection(&[Value::I32(42)]))).expect("Source");
        assert_eq!(count(), 1, "setting Source generates the item");
    }

    #[test]
    fn when_grouped_collection_view_source() {
        // Given_ItemsControl.cs: When_GroupedCollectionViewSource
        let ungrouped = ["Arg", "Aought", "Crab", "Crump", "Dart", "Fish", "Flash", "Fork", "Lion", "Louse", "Lemur"];
        let mut groups: Vec<(char, Vec<Value>)> = Vec::new();
        for word in ungrouped {
            let key = word.chars().next().expect("first letter");
            match groups.iter_mut().find(|(group, _)| *group == key) {
                Some((_, items)) => items.push(text(word)),
                None => groups.push((key, vec![text(word)])),
            }
        }
        let source = collection(&groups.iter().map(|(_, items)| Value::Object(collection(items))).collect::<Vec<_>>());
        let cvs = CollectionViewSource::create();
        CollectionViewSource::set_source(&cvs, Value::Object(source)).expect("Source");
        CollectionViewSource::set_is_source_grouped(&cvs, true).expect("IsSourceGrouped");
        let view = CollectionViewSource::view(&cvs);
        let sut = counting_items_control();
        ItemsControl::set_items_source(&sut, Value::Object(view)).expect("ItemsSource = cvs.View");
        assert_eq!(count(), 11, "every group's items are generated");
        assert_eq!(CollectionViewSource::groups(&cvs).len(), 5);
    }

    /// A ListView over a grouped CVS: groups "A" (2 items), "B" (empty) and "C" (3 items).
    fn grouped_list_view() -> (TestRoot, Strong<DependencyObject>, Strong<DependencyObject>, Vec<Strong<DependencyObject>>) {
        let group_items = vec![
            collection(&[text("a1"), text("a2")]),
            collection(&[]),
            collection(&[text("c1"), text("c2"), text("c3")]),
        ];
        let source = collection(&group_items.iter().map(|items| Value::Object(items.clone())).collect::<Vec<_>>());
        let cvs = CollectionViewSource::create();
        CollectionViewSource::set_is_source_grouped(&cvs, true).expect("IsSourceGrouped");
        CollectionViewSource::set_source(&cvs, Value::Object(source)).expect("Source");
        let (root, list) = list_view_like_with("list", 0, |_| ItemsStackPanel::create(), TypeIndex(TYPE_LISTVIEWITEM));
        ItemsControl::set_items_source(&list, Value::Object(cvs.clone())).expect("ItemsSource");
        root.layout().expect("layout");
        (root, list, cvs, group_items)
    }

    #[test]
    fn list_view_groups_from_a_grouped_collection_view_source() {
        let (root, list, _cvs, group_items) = grouped_list_view();
        assert!(ItemsControl::is_grouping(&list), "a grouped source turns IsGrouping on");
        assert_eq!(
            selector::item_values(&list),
            vec![text("a1"), text("a2"), text("c1"), text("c2"), text("c3")],
            "the items are the groups' items in order"
        );
        let groups = ListViewBase::groups(&list);
        assert_eq!(groups.iter().map(|group| (group.start, group.count)).collect::<Vec<_>>(), vec![(0, 2), (2, 0), (2, 3)]);
        assert_eq!(ListViewBase::group_index_from_item_index(&list, 1), 0);
        assert_eq!(ListViewBase::group_index_from_item_index(&list, 2), 2, "the empty group holds nothing");
        assert_eq!(ListViewBase::group_index_from_item_index(&list, 9), -1);

        // Group-aware selection: indices run over every group.
        Selector::set_selected_index(&list, 3).expect("SelectedIndex");
        assert_eq!(Selector::selected_item(&list), text("c2"));
        assert!(UIElement::focus(&container_at(&list, 1), FocusState::Keyboard));
        support::drain_posted_work();
        ListViewBase::set_single_selection_follows_focus(&list, true).expect("SingleSelectionFollowsFocus");
        send(&root, &key_event(VK_DOWN, 0));
        assert_eq!(Selector::selected_item(&list), text("c1"), "the keyboard crosses into the next non-empty group");

        // A group's collection changing updates the view and the groups.
        ItemCollection::append(&group_items[1], text("b1"));
        assert_eq!(selector::item_values(&list)[2], text("b1"));
        assert_eq!(ListViewBase::groups(&list)[1], CollectionViewGroup {
            group: Value::Object(group_items[1].clone()),
            start: 2,
            count: 1,
        });
        assert_eq!(Selector::selected_item(&list), text("c1"), "the selection follows its item");

        ItemsControl::set_items_source(&list, Value::Null).expect("ItemsSource");
        assert!(!ItemsControl::is_grouping(&list), "no grouped source, no grouping");
    }

    #[test]
    fn group_style_hides_empty_group_headers_only_when_asked() {
        let (_root, list, _cvs, _) = grouped_list_view();
        assert!(ListViewBase::group_style_for_group(&list, 0).is_none(), "no GroupStyle yet");
        assert!(ListViewBase::is_group_header_visible(&list, 1), "an empty group keeps its header by default");
        let style = GroupStyle::create();
        GroupStyle::set_header_template(&style, Some(&DataTemplate::create(TemplateFactory::new(|_| Border::create()))))
            .expect("HeaderTemplate");
        uno_element::DependencyObjectCollection::append(&ItemsControl::group_style(&list), Value::Object(style.clone())).expect("GroupStyle");
        assert!(ListViewBase::group_style_for_group(&list, 0).is_some_and(|found| found.ptr_eq(&style)));
        assert!(GroupStyle::header_template(&style).is_some());
        assert!(ListViewBase::is_group_header_visible(&list, 1));
        GroupStyle::set_hides_if_empty(&style, true).expect("HidesIfEmpty");
        assert!(!ListViewBase::is_group_header_visible(&list, 1), "HidesIfEmpty hides the empty group's header");
        assert!(ListViewBase::is_group_header_visible(&list, 0));
        assert!(ListViewBase::group_style_for_group(&list, 7).is_none());
    }

    #[test]
    fn group_headers_configured_through_the_list_view_stick() {
        let (_root, list, _cvs, _) = grouped_list_view();
        let header = Border::create();
        assert!(ListViewBase::configure_group_header(
            &list,
            &header,
            0,
            RectF { x: 0.0, y: 0.0, width: 200.0, height: 20.0 },
            Some(100.0),
        ));
        let panel = ItemsControl::items_panel_root(&list).expect("panel");
        uno_element::virtualization::modern_collection_base_panel_sticky_headers::update_sticky_headers(&panel, 50.0);
        assert_eq!(
            uno_element::virtualization::modern_collection_base_panel_sticky_headers::sticky_offset(&header),
            50.0
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Keyboard: the selection follows the focus (`SingleSelectionFollowsFocus`, 261228-g46).
// ---------------------------------------------------------------------------------------------

mod selection_follows_focus {
    use super::*;
    use uno_element::{
        FindNextElementOptions, FocusManager, FocusNavigationDirection, ItemsStackPanel, ItemsWrapGrid,
        Panel, UIElementCollection,
    };
    use uno_meta::tables::{
        PROP_CONTROL_ISENABLED, PROP_CONTROL_TABNAVIGATION, PROP_ITEMSSTACKPANEL_ORIENTATION,
        PROP_ITEMSWRAPGRID_ITEMWIDTH, PROP_ITEMSWRAPGRID_MAXIMUMROWSORCOLUMNS,
        PROP_ITEMSWRAPGRID_ORIENTATION, PROP_LISTBOX_SINGLESELECTIONFOLLOWSFOCUS, PROP_LISTVIEWBASE_SINGLESELECTIONFOLLOWSFOCUS,
    };

    const VK_ENTER: u32 = 13;
    const VK_LEFT: u32 = 37;
    const VK_UP: u32 = 38;
    const VK_RIGHT: u32 = 39;
    const CTRL: u32 = VIRTUAL_KEY_MODIFIER_CONTROL;
    const LISTS: [&str; 3] = ["box", "list", "grid"];
    const LOCAL: i64 = 0;
    const ONCE: i64 = 2;

    fn set_tab_navigation(list: &DependencyObject, mode: i64) {
        support::set_enum(list, PROP_CONTROL_TABNAVIGATION, mode);
    }

    fn set_follows(kind: &str, list: &DependencyObject, value: bool) {
        list.set_value(PropertyIndex(follows_property(kind)), Value::Bool(value)).expect("SingleSelectionFollowsFocus");
    }

    fn follows_property(kind: &str) -> u32 {
        if kind == "box" {
            PROP_LISTBOX_SINGLESELECTIONFOLLOWSFOCUS
        } else {
            PROP_LISTVIEWBASE_SINGLESELECTIONFOLLOWSFOCUS
        }
    }

    /// A list of `count` items in a vertical stacking panel, with the `TabNavigation` of the
    /// default styles and a `SelectionChanged` recorder.
    fn vertical(kind: &str, count: usize) -> (TestRoot, Strong<DependencyObject>) {
        let (root, list) = match kind {
            "box" => list_box_with(count),
            "list" => list_view_like_with(kind, count, stack_panel_recipe, TypeIndex(TYPE_LISTVIEWITEM)),
            _ => list_view_like_with(kind, count, stack_panel_recipe, TypeIndex(TYPE_GRIDVIEWITEM)),
        };
        set_tab_navigation(&list, ONCE);
        UIElement::add_handler(
            &list,
            EventIndex(EVENT_SELECTOR_SELECTIONCHANGED),
            record_selection,
            std::ptr::null_mut(),
            None,
            false,
        );
        (root, list)
    }

    fn focus(list: &DependencyObject, index: u32) {
        assert!(UIElement::focus(&container_at(list, index), FocusState::Keyboard), "focus item {index}");
        support::drain_posted_work();
        take_events();
    }

    fn disable(list: &DependencyObject, index: u32) {
        container_at(list, index)
            .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false))
            .expect("IsEnabled");
    }

    /// `(SelectedIndex, focused index)`.
    fn state(root: &TestRoot, list: &DependencyObject) -> (i32, i32) {
        let focused = FocusManager::get_focused_element(&root.content_root().xaml_root());
        (Selector::selected_index(list), focused.map_or(-1, |item| ItemsControl::index_from_container(list, &item)))
    }

    /// Sends the key and returns whether it was handled.
    fn press(root: &TestRoot, key: u32, modifiers: u32) -> bool {
        let result = window_input(&root.content_root(), &key_event(key, modifiers)).expect("valid key");
        support::drain_posted_work();
        result.handled
    }

    #[test]
    fn single_selection_follows_focus_is_true_by_default() {
        for (kind, list) in [("box", ListBox::create()), ("list", ListView::create()), ("grid", GridView::create())] {
            assert_eq!(list.get_value(PropertyIndex(follows_property(kind))), Value::Bool(true), "{kind}");
        }
    }

    #[test]
    fn arrow_home_and_end_select_and_focus() {
        for kind in LISTS {
            let (root, list) = vertical(kind, 4);
            focus(&list, 0);
            assert!(press(&root, VK_DOWN, 0));
            assert_eq!(state(&root, &list), (1, 1), "{kind} Down");
            assert_eq!(take_events(), vec![(vec![text("item 1")], vec![])], "{kind}: one SelectionChanged");
            press(&root, VK_UP, 0);
            assert_eq!(state(&root, &list), (0, 0), "{kind} Up");
            press(&root, VK_END, 0);
            assert_eq!(state(&root, &list), (3, 3), "{kind} End");
            press(&root, VK_HOME, 0);
            assert_eq!(state(&root, &list), (0, 0), "{kind} Home");
        }
    }

    #[test]
    fn ctrl_moves_only_the_focus() {
        for kind in LISTS {
            let (root, list) = vertical(kind, 5);
            Selector::set_selected_index(&list, 0).expect("SelectedIndex");
            focus(&list, 0);
            press(&root, VK_DOWN, CTRL);
            assert_eq!(state(&root, &list), (0, 1), "{kind} Ctrl+Down");
            press(&root, VK_DOWN, 0);
            assert_eq!(state(&root, &list), (2, 2), "{kind} Down goes on from the focus");
            press(&root, VK_END, CTRL);
            assert_eq!(state(&root, &list), (2, 4), "{kind} Ctrl+End");
            press(&root, VK_HOME, CTRL);
            assert_eq!(state(&root, &list), (2, 0), "{kind} Ctrl+Home");
        }
    }

    #[test]
    fn follows_focus_false_moves_only_the_focus() {
        for kind in LISTS {
            let (root, list) = vertical(kind, 3);
            set_follows(kind, &list, false);
            focus(&list, 0);
            press(&root, VK_DOWN, 0);
            assert_eq!(state(&root, &list), (-1, 1), "{kind} Down");
            press(&root, VK_SPACE, 0);
            assert_eq!(state(&root, &list), (1, 1), "{kind} Space");
        }
    }

    #[test]
    fn focus_by_code_selects_only_without_tab_navigation_once() {
        // `ListViewBase::ItemFocused` (ListViewBase_Partial_Interaction.cpp:164-190); a ListBox
        // has no such rule.
        for (kind, mode, selected) in
            [("box", ONCE, -1), ("list", ONCE, -1), ("grid", ONCE, -1), ("box", LOCAL, -1), ("list", LOCAL, 2), ("grid", LOCAL, 2)]
        {
            let (root, list) = vertical(kind, 4);
            set_tab_navigation(&list, mode);
            focus(&list, 2);
            assert_eq!(state(&root, &list), (selected, 2), "{kind} TabNavigation {mode}");
        }
    }

    #[test]
    fn arrows_skip_disabled_items() {
        for kind in LISTS {
            let (root, list) = vertical(kind, 5);
            disable(&list, 1);
            focus(&list, 0);
            press(&root, VK_DOWN, 0);
            assert_eq!(state(&root, &list), (2, 2), "{kind} Down");
            press(&root, VK_UP, 0);
            assert_eq!(state(&root, &list), (0, 0), "{kind} Up");
            press(&root, VK_DOWN, 0);
            disable(&list, 3);
            disable(&list, 4);
            assert!(!press(&root, VK_DOWN, 0), "{kind}: nothing below takes the focus");
            assert_eq!(state(&root, &list), (2, 2), "{kind}");
        }
    }

    #[test]
    fn arrows_across_the_panel_are_not_handled() {
        for kind in ["box", "list"] {
            let (root, list) = vertical(kind, 3);
            focus(&list, 1);
            for key in [VK_LEFT, VK_RIGHT] {
                assert!(!press(&root, key, 0), "{kind} key {key}");
                assert_eq!(state(&root, &list), (-1, 1), "{kind} key {key}");
            }
        }
        let (root, list) = list_view_like_with("list", 3, horizontal_recipe, TypeIndex(TYPE_LISTVIEWITEM));
        set_tab_navigation(&list, ONCE);
        focus(&list, 1);
        for key in [VK_UP, VK_DOWN] {
            assert!(!press(&root, key, 0), "horizontal key {key}");
            assert_eq!(state(&root, &list), (-1, 1), "horizontal key {key}");
        }
    }

    fn horizontal_recipe(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let panel = ItemsStackPanel::create();
        support::set_enum(&panel, PROP_ITEMSSTACKPANEL_ORIENTATION, 1);
        panel
    }

    #[test]
    fn none_multiple_and_extended_modes() {
        for kind in LISTS {
            // (SelectionMode, SelectedIndex after Down and after Ctrl+Down)
            let modes: &[(i64, i32)] = if kind == "box" {
                &[(SELECTION_MODE_MULTIPLE, -1), (SELECTION_MODE_EXTENDED, 1)]
            } else {
                &[
                    (LIST_VIEW_SELECTION_MODE_NONE, -1),
                    (LIST_VIEW_SELECTION_MODE_MULTIPLE, -1),
                    (LIST_VIEW_SELECTION_MODE_EXTENDED, 1),
                ]
            };
            for &(mode, selected) in modes {
                let (root, list) = vertical(kind, 4);
                if kind == "box" {
                    ListBox::set_selection_mode(&list, mode).expect("SelectionMode");
                } else {
                    ListViewBase::set_selection_mode(&list, mode).expect("SelectionMode");
                }
                focus(&list, 0);
                press(&root, VK_DOWN, 0);
                assert_eq!(state(&root, &list), (selected, 1), "{kind} mode {mode} Down");
                press(&root, VK_DOWN, CTRL);
                assert_eq!(state(&root, &list), (selected, 2), "{kind} mode {mode} Ctrl+Down");
            }
        }
    }

    #[test]
    fn arrows_raise_no_item_click() {
        let (root, list) = vertical("list", 3);
        ListViewBase::set_is_item_click_enabled(&list, true).expect("IsItemClickEnabled");
        UIElement::add_handler(
            &list,
            EventIndex(EVENT_LISTVIEWBASE_ITEMCLICK),
            record_item_click,
            std::ptr::null_mut(),
            None,
            false,
        );
        focus(&list, 0);
        take_item_clicks();
        press(&root, VK_DOWN, 0);
        assert_eq!(state(&root, &list), (1, 1));
        assert!(take_item_clicks().is_empty(), "an arrow key is no click");
        press(&root, VK_ENTER, 0);
        assert_eq!(take_item_clicks(), vec![text("item 1")]);
    }

    #[test]
    fn selection_by_code_moves_the_focus_inside_the_list() {
        // `Selector::OnSelectionChanged` -> `SetFocusedItem` (Selector_Partial.cpp:976-995, 2369).
        for kind in LISTS {
            let (root, list) = vertical(kind, 5);
            focus(&list, 0);
            Selector::set_selected_index(&list, 3).expect("SelectedIndex");
            support::drain_posted_work();
            assert_eq!(state(&root, &list), (3, 3), "{kind}");
            press(&root, VK_DOWN, 0);
            assert_eq!(state(&root, &list), (4, 4), "{kind} Down");
        }
    }

    #[test]
    fn selection_by_code_takes_no_focus_from_outside() {
        for kind in LISTS {
            let (root, list) = vertical(kind, 5);
            Selector::set_selected_index(&list, 3).expect("SelectedIndex");
            support::drain_posted_work();
            assert_eq!(state(&root, &list), (3, -1), "{kind}");
            assert!(FocusManager::get_focused_element(&root.content_root().xaml_root()).is_none(), "{kind}");
        }
    }

    #[test]
    fn an_item_added_before_the_selection_moves_no_focus() {
        for kind in LISTS {
            let (root, list) = vertical(kind, 5);
            Selector::set_selected_index(&list, 1).expect("SelectedIndex");
            focus(&list, 1);
            press(&root, VK_DOWN, CTRL);
            press(&root, VK_DOWN, CTRL);
            assert_eq!(state(&root, &list), (1, 3), "{kind}");
            ItemCollection::insert_at(&ItemsControl::items(&list), 0, text("new")).expect("insert");
            root.layout().expect("layout");
            support::drain_posted_work();
            assert_eq!(state(&root, &list), (2, 4), "{kind}: the same items have the selection and the focus");
        }
    }

    /// A GridView with seven items in an ItemsWrapGrid of three columns.
    fn wrapping_grid() -> (TestRoot, Strong<DependencyObject>) {
        fn wrap_grid(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
            let panel = ItemsWrapGrid::create();
            support::set_enum(&panel, PROP_ITEMSWRAPGRID_ORIENTATION, 1);
            support::set_f64(&panel, PROP_ITEMSWRAPGRID_ITEMWIDTH, 50.0);
            panel
                .set_value(PropertyIndex(PROP_ITEMSWRAPGRID_MAXIMUMROWSORCOLUMNS), Value::I32(3))
                .expect("MaximumRowsOrColumns");
            panel
        }
        let (root, list) = list_view_like_with("grid", 7, wrap_grid, TypeIndex(TYPE_GRIDVIEWITEM));
        set_tab_navigation(&list, ONCE);
        (root, list)
    }

    #[test]
    fn grid_view_arrows_follow_the_rows() {
        let (root, list) = wrapping_grid();
        focus(&list, 1);
        press(&root, VK_DOWN, 0);
        assert_eq!(state(&root, &list), (4, 4), "the item below");
        press(&root, VK_UP, 0);
        assert_eq!(state(&root, &list), (1, 1), "the item above");
        press(&root, VK_RIGHT, 0);
        assert_eq!(state(&root, &list), (2, 2));
        assert!(!press(&root, VK_RIGHT, 0), "the end of a row");
        assert_eq!(state(&root, &list), (2, 2));
        press(&root, VK_END, 0);
        assert_eq!(state(&root, &list), (6, 6));
        assert!(!press(&root, VK_RIGHT, 0), "the last item, in a row that is not full");
        assert_eq!(state(&root, &list), (6, 6));
    }

    #[test]
    fn a_list_box_scrolls_over_items_taller_than_itself() {
        use uno_element::scrolling::ScrollViewer;
        use uno_element::{ItemsPresenter, VirtualizingStackPanel};
        use uno_meta::tables::{PROP_SCROLLVIEWER_EXTENTHEIGHT, TYPE_SCROLLVIEWER};

        fn list_box_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
            let viewer = ScrollViewer::create();
            let factory = TemplateFactory::new(super::flip_view::scroll_viewer_template);
            let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), factory);
            Control::set_template(&viewer, Some(&template)).expect("ScrollViewer template");
            ContentControl::set_content(&viewer, Value::Object(ItemsPresenter::create())).expect("Content");
            cx.register_name("ScrollViewer", &viewer).expect("ScrollViewer");
            viewer
        }
        fn virtualizing_recipe(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
            VirtualizingStackPanel::create()
        }

        let root = window();
        let list = ListBox::create();
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_LISTBOX), TemplateFactory::new(list_box_template));
        Control::set_template(&list, Some(&template)).expect("ListBox template");
        let panel = ItemsPanelTemplate::create(TemplateFactory::new(virtualizing_recipe));
        ItemsControl::set_items_panel(&list, Some(&panel)).expect("ItemsPanel");
        for index in 0..20 {
            let item = ListBoxItem::create();
            support::set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, if index % 2 == 0 { 100.0 } else { 420.0 });
            ItemCollection::append(&ItemsControl::items(&list), Value::Object(item));
        }
        let style = item_style(TypeIndex(TYPE_LISTBOXITEM), item_border_template);
        ItemsControl::set_item_container_style(&list, Some(&style)).expect("ItemContainerStyle");
        set_size(&list, 200.0, 300.0);
        set_top_left(&list);
        root.set_content(&list);
        root.layout().expect("layout");

        focus(&list, 0);
        press(&root, VK_END, 0);
        root.layout().expect("layout");
        assert_eq!(state(&root, &list), (19, 19));
        let viewer = Control::get_template_child(&list, "ScrollViewer").expect("ScrollViewer");
        assert_eq!(viewer.get_value(PropertyIndex(PROP_SCROLLVIEWER_EXTENTHEIGHT)), Value::F64(20.0), "one for each item");
        let bottom = UIElement::transform_to_visual(&container_at(&list, 19), None).offset_y + 420.0;
        assert!((bottom - 300.0).abs() < 1.0, "the end of the last item is shown, at {bottom}");
        press(&root, VK_HOME, 0);
        root.layout().expect("layout");
        assert_eq!(state(&root, &list), (0, 0));
        assert_eq!(viewer.get_value(PropertyIndex(PROP_SCROLLVIEWER_EXTENTHEIGHT)), Value::F64(20.0));
        assert_eq!(UIElement::transform_to_visual(&container_at(&list, 0), None).offset_y, 0.0);
    }

    #[test]
    fn grid_view_arrows_skip_disabled_items() {
        let (root, list) = wrapping_grid();
        disable(&list, 4);
        focus(&list, 1);
        press(&root, VK_DOWN, 0);
        assert_eq!(state(&root, &list), (6, 6), "past the disabled item, to the last row");
    }

    #[test]
    fn when_horizontal_keyboard_navigation() {
        // Given_ListViewBase.cs: When_Horizontal_Keyboard_Navigation
        let (root, sut) = list_view_like_with("list", 5, horizontal_recipe, TypeIndex(TYPE_LISTVIEWITEM));
        Selector::set_selected_index(&sut, 1).expect("SelectedIndex");
        assert!(UIElement::focus(&container_at(&sut, 1), FocusState::Pointer));
        support::drain_posted_work();
        assert_eq!(Selector::selected_index(&sut), 1);
        press(&root, VK_RIGHT, 0);
        press(&root, VK_RIGHT, 0);
        assert_eq!(Selector::selected_index(&sut), 3);
        press(&root, VK_LEFT, 0);
        assert_eq!(Selector::selected_index(&sut), 2);
    }

    /// The body of `When_Focus_Tab` and `When_Focus_Shift_Tab`: a ListView with TabNavigation
    /// Local and two items between two buttons. The upstream tests check only the focus; the
    /// selection goes with it (`ListViewBase::ItemFocused`). Gives the focused item and SelectedIndex.
    fn focus_tab(from: usize, direction: FocusNavigationDirection) -> (Option<usize>, i32) {
        let root = window();
        let stack = StackPanel::create();
        let button = |content: &str| {
            let button = uno_element::Button::create();
            ContentControl::set_content(&button, text(content)).expect("Content");
            button
        };
        let sut = ListView::create();
        set_tab_navigation(&sut, LOCAL);
        set_size(&sut, 200.0, 200.0);
        ItemsControl::set_item_container_style(
            &sut,
            Some(&item_style(TypeIndex(TYPE_LISTVIEWITEM), item_border_template)),
        )
        .expect("ItemContainerStyle");
        let items = ["item 1", "item 2"].map(|content| {
            let item = ListViewItem::create();
            ContentControl::set_content(&item, text(content)).expect("Content");
            ItemCollection::append(&ItemsControl::items(&sut), Value::Object(item.clone()));
            item
        });
        let children = Panel::children(&stack).expect("children");
        for child in [button("Before"), sut.clone(), button("After")] {
            UIElementCollection::append(&children, Value::Object(child)).expect("child");
        }
        root.set_content(&stack);
        root.layout().expect("layout");

        assert!(UIElement::focus(&items[from], FocusState::Keyboard));
        support::drain_posted_work();
        let options = FindNextElementOptions::with_search_root(stack);
        assert!(FocusManager::try_move_focus_with_options(direction, FocusState::Keyboard, &options));
        support::drain_posted_work();
        let focused = FocusManager::get_focused_element(&root.content_root().xaml_root()).expect("focus");
        (items.iter().position(|item| focused.ptr_eq(item)), Selector::selected_index(&sut))
    }

    #[test]
    fn when_focus_tab() {
        // Given_ListViewBase.cs: When_Focus_Tab
        assert_eq!(focus_tab(0, FocusNavigationDirection::Next), (Some(1), 1), "the selection goes with the focus");
    }

    #[test]
    fn when_focus_shift_tab() {
        // Given_ListViewBase.cs: When_Focus_Shift_Tab
        assert_eq!(focus_tab(1, FocusNavigationDirection::Previous), (Some(0), 0), "the selection goes with the focus");
    }
}
