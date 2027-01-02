//! Automation set properties (A11Y-04), winui@14364e6c ItemAutomationPeer_Partial.cpp:869-965
//! and ItemsControlAutomationPeer_Partial.cpp:1011-1110.

mod support;

use support::TestRoot;
use uno_base::Strong;
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer, automation_properties as ap};
use uno_element::scrolling::ScrollViewer;
use uno_element::selectors::collection_view_source::CollectionViewSource;
use uno_element::selectors::grid_view::GridView;
use uno_element::selectors::list_box::ListBox;
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::list_view_item::ListViewItem;
use uno_element::selectors::selector::Selector;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, DependencyObjectCollection, GroupStyle,
    ItemCollection, ItemsControl, ItemsPanelTemplate, ItemsStackPanel, ModernCollectionBasePanel,
    ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_HEIGHT, TYPE_LISTVIEWITEM};
use uno_props::{DependencyObject, Value};
use uno_styling::{Setter, SetterBaseCollection, Style};
use uno_types::SizeF;

type Element = Strong<DependencyObject>;

fn show(element: &Element) -> TestRoot {
    let root = TestRoot::new(SizeF { width: 600.0, height: 300.0 }, 1.0);
    root.set_content(element);
    settle(&root);
    root
}

fn settle(root: &TestRoot) {
    for _ in 0..8 {
        root.layout().expect("layout");
        root.pump();
    }
    root.layout().expect("layout");
}

fn template(control: &Element, recipe: fn(&mut TemplateContext) -> Element) {
    let template = ControlTemplate::create_for_target(control.type_index(), TemplateFactory::new(recipe));
    Control::set_template(control, Some(&template)).expect("template");
}

fn peer(element: &Element) -> Element {
    FrameworkElementAutomationPeer::create_peer_for_element(element).expect("peer")
}

fn set_numbers(peer: &Element) -> (i32, i32) {
    (
        AutomationPeer::get_position_in_set(peer).expect("position"),
        AutomationPeer::get_size_of_set(peer).expect("size"),
    )
}

fn container(list: &Element, index: u32) -> Element {
    ItemsControl::container_from_index(list, index).expect("realized container")
}

fn check_overrides(item: &Element, position: i32, size: i32) {
    let peer = peer(item);
    assert_eq!(set_numbers(&peer), (position, size));
    ap::set_position_in_set(item, 11).unwrap();
    assert_eq!(set_numbers(&peer), (11, size));
    ap::set_position_in_set(item, -1).unwrap();
    ap::set_size_of_set(item, 12).unwrap();
    assert_eq!(set_numbers(&peer), (position, 12));
    ap::set_size_of_set(item, -1).unwrap();
    ap::set_level(item, 4).unwrap();
    assert_eq!(AutomationPeer::get_level(&peer).unwrap(), 4);
}

fn source(values: impl IntoIterator<Item = Value>) -> Value {
    let items = ItemCollection::create();
    for value in values {
        ItemCollection::append(&items, value);
    }
    Value::Object(items)
}

fn stack(list: &Element) {
    let panel = ItemsPanelTemplate::create(TemplateFactory::new(|_| StackPanel::create()));
    ItemsControl::set_items_panel(list, Some(&panel)).unwrap();
}

fn three_items(list: &Element) -> TestRoot {
    stack(list);
    let items = ["Alpha", "Beta", "Gamma"].map(|s| Value::Str(s.into()));
    ItemsControl::set_items_source(list, source(items)).unwrap();
    show(list)
}

/// uno@2644c82a6f Given_AccessibleListView.cs, T067.
#[test]
fn when_list_focused_then_item_count_announced() {
    let list = ListView::create();
    let _root = three_items(&list);
    assert_eq!(AutomationPeer::get_automation_control_type(&peer(&list)).unwrap(), 8);
    assert_eq!(set_numbers(&peer(&container(&list, 0))), (1, 3));
}

/// uno@2644c82a6f Given_AccessibleListView.cs, T068.
#[test]
fn when_arrow_pressed_then_position_announced() {
    let list = ListView::create();
    let root = three_items(&list);
    Selector::set_selected_index(&list, 1).unwrap();
    settle(&root);
    assert_eq!(Selector::selected_index(&list), 1);
    assert_eq!(Selector::selected_item(&list), Value::Str("Beta".into()));
    assert_eq!(set_numbers(&peer(&container(&list, 1))), (2, 3));
}

#[test]
fn list_items_count_from_one_and_attached_values_win_independently() {
    for list in [ListView::create(), GridView::create(), ListBox::create()] {
        let _root = three_items(&list);
        for i in 0..3 {
            let item = container(&list, i);
            assert_eq!(AutomationPeer::get_level(&peer(&item)).unwrap(), -1);
            check_overrides(&item, i as i32 + 1, 3);
        }
    }
}

#[test]
fn retained_peer_tracks_insertion_and_removal() {
    let list = ListView::create();
    stack(&list);
    let items = ItemsControl::items(&list);
    let first = ListViewItem::create();
    ItemCollection::append(&items, Value::Object(first.clone()));
    ItemCollection::append(&items, Value::I32(2));
    ItemCollection::append(&items, Value::I32(3));
    let root = show(&list);
    let peer = peer(&first);
    assert_eq!(set_numbers(&peer), (1, 3));
    ItemCollection::insert_at(&items, 0, Value::I32(0)).unwrap();
    settle(&root);
    assert_eq!(set_numbers(&peer), (2, 4));
    ItemCollection::remove_at(&items, 1).unwrap();
    settle(&root);
    assert_eq!(set_numbers(&peer), (-1, -1));
}

#[test]
fn detached_item_has_no_set() {
    let item = ListViewItem::create();
    check_overrides(&item, -1, -1);
}

fn modern_list() -> Element {
    let list = ListView::create();
    let panel = ItemsPanelTemplate::create(TemplateFactory::new(|_| ItemsStackPanel::create()));
    ItemsControl::set_items_panel(&list, Some(&panel)).unwrap();
    let style = Style::create_for_target(TypeIndex(TYPE_LISTVIEWITEM));
    let height = Setter::create_with(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(30.0));
    SetterBaseCollection::add(&Style::setters(&style), &height).unwrap();
    ItemsControl::set_item_container_style(&list, Some(&style)).unwrap();
    list
}

#[test]
fn virtualized_rows_use_the_entire_source_without_realizing_more() {
    let list = modern_list();
    ItemsControl::set_items_source(&list, source((0..1000).map(Value::I32))).unwrap();
    let viewer = ScrollViewer::create();
    template(&viewer, |cx| {
        let root = Border::create();
        cx.register_name("Root", &root).unwrap();
        let presenter = ScrollContentPresenter::create();
        cx.register_name("ScrollContentPresenter", &presenter).unwrap();
        Border::set_child(&root, Some(&presenter)).unwrap();
        root
    });
    ContentControl::set_content(&viewer, Value::Object(list.clone())).unwrap();
    let root = show(&viewer);
    let panel = ItemsControl::items_panel_root(&list).unwrap();
    assert!(ItemsControl::container_from_index(&list, 999).is_none());
    ScrollViewer::change_view_with_animation(&viewer, None, Some(29_700.0), None, true).unwrap();
    settle(&root);
    let before = ModernCollectionBasePanel::realized_container_count(&panel);
    assert!((1..1000).contains(&before));
    assert_eq!(set_numbers(&peer(&container(&list, 999))), (1000, 1000));
    for i in 0..1000 {
        if let Some(row) = ItemsControl::container_from_index(&list, i) {
            assert_eq!(set_numbers(&peer(&row)), (i as i32 + 1, 1000));
        }
    }
    assert_eq!(ModernCollectionBasePanel::realized_container_count(&panel), before);
}

fn grouped(list: &Element) -> TestRoot {
    let groups = source([source([Value::I32(1), Value::I32(2)]), source([]), source((3..6).map(Value::I32))]);
    let cvs = CollectionViewSource::create();
    CollectionViewSource::set_is_source_grouped(&cvs, true).unwrap();
    CollectionViewSource::set_source(&cvs, groups).unwrap();
    DependencyObjectCollection::append(&ItemsControl::group_style(list), Value::Object(GroupStyle::create())).unwrap();
    ItemsControl::set_items_source(list, Value::Object(cvs)).unwrap();
    show(list)
}

#[test]
fn position_restarts_after_a_group_even_across_an_empty_group() {
    let list = modern_list();
    let _root = grouped(&list);
    for (i, expected) in [(1, 2), (2, 2), (1, 3), (2, 3), (3, 3)].into_iter().enumerate() {
        let item = container(&list, i as u32);
        assert_eq!(set_numbers(&peer(&item)), expected);
        assert_eq!(AutomationPeer::get_level(&peer(&item)).unwrap(), 2);
        check_overrides(&item, expected.0, expected.1);
    }
}

#[test]
fn legacy_panel_has_no_group_positions() {
    let list = ListView::create();
    stack(&list);
    let _root = grouped(&list);
    assert!(ItemsControl::is_grouping(&list));
    assert_eq!(set_numbers(&peer(&container(&list, 2))), (-1, -1));
}
