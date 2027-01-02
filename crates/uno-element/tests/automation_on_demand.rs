//! Event-only peer creation (A11Y-04, D-02). Apply the no-client check from Uno
//! 2644c82a6f Given_AccessibilityOnDemand.skia.cs to WinUI 14364e6c TabViewItem.cpp
//! (OnIsSelectedPropertyChanged) and ComboBox_Partial.cpp (RaiseAutomationPeerExpandCollapse).

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use support::TestRoot;
use uno_base::Strong;
use uno_element::automation::FrameworkElementAutomationPeer as Peer;
use uno_element::automation::automation_event_sink::{
    AutomationEventSinkFns, EVENT_INVOKE_PATTERN_ON_INVOKED, EVENT_PROPERTY_CHANGED, SinkId,
    automation_property, register_automation_event_sink, unregister_automation_event_sink,
};
use uno_element::dropdowns::combo_box::ComboBox;
use uno_element::selectors::selector;
use uno_element::tabs::{TabView, TabViewItem, TabViewListView};
use uno_element::{
    Control, ControlTemplate, EventIndex, Grid, ItemCollection, ItemsControl, ItemsPresenter,
    Popup, RoutedEventArgs, TemplateFactory,
};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{EVENT_COMBOBOX_DROPDOWNOPENED, TYPE_COMBOBOX, TYPE_TABVIEW};
use uno_props::events::add_handler_record;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const ELEMENT_SELECTED: i64 = 8;

fn show(control: &Strong<DependencyObject>) -> TestRoot {
    let root = TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0);
    root.set_content(control);
    root.layout().unwrap();
    root
}

fn tabs() -> (TestRoot, Strong<DependencyObject>) {
    let view = TabView::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_TABVIEW),
        TemplateFactory::new(|cx| {
            let list = TabViewListView::create();
            cx.register_name("TabListView", &list).unwrap();
            list
        }),
    );
    Control::set_template(&view, Some(&template)).unwrap();
    let items = TabView::tab_items(&view);
    for index in 0..3 {
        let item = TabViewItem::create();
        TabViewItem::set_header(&item, Value::I32(index)).unwrap();
        ItemCollection::append(&items, Value::Object(item));
    }
    (show(&view), view)
}

fn combo_box() -> (TestRoot, Strong<DependencyObject>) {
    let combo = ComboBox::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_COMBOBOX),
        TemplateFactory::new(|cx| {
            let grid = Grid::create();
            let popup = Popup::create();
            Popup::set_child(&popup, Some(&ItemsPresenter::create())).unwrap();
            cx.register_name("Popup", &popup).unwrap();
            support::append_child(&grid, &popup);
            grid
        }),
    );
    Control::set_template(&combo, Some(&template)).unwrap();
    let items = ItemsControl::items(&combo);
    for text in ["One", "Two", "Three"] {
        ItemCollection::append(&items, Value::Str(text.into()));
    }
    (show(&combo), combo)
}

fn select_tabs(view: &DependencyObject) {
    assert_eq!(TabView::selected_index(view), 0);
    for index in [1, 2] {
        TabView::set_selected_index(view, index).unwrap();
        assert_eq!(TabView::selected_index(view), index);
        let Value::Object(tab) = TabView::selected_item(view) else { panic!("no selected tab") };
        assert!(TabViewItem::is_selected(&tab));
        assert_eq!(TabViewItem::header(&tab), Value::I32(index));
    }
}

fn choose_item(root: &TestRoot, combo: &Strong<DependencyObject>) {
    let popup = Control::get_template_child(combo, "Popup").unwrap();
    ComboBox::set_is_drop_down_open(combo, true).unwrap();
    root.layout().unwrap();
    assert!(Popup::is_open(&popup));
    selector::set_selected_index(combo, 1).unwrap();
    ComboBox::set_is_drop_down_open(combo, false).unwrap();
    root.layout().unwrap();
    assert!(!Popup::is_open(&popup));
    assert_eq!(selector::selected_index(combo), 1);
}

#[test]
fn tab_selection_without_a_listener_creates_no_peers() {
    let before = Peer::peer_count();
    let (_root, view) = tabs();
    select_tabs(&view);
    assert_eq!(Peer::peer_count(), before);
}

#[test]
fn combo_box_without_a_listener_creates_no_peers() {
    let before = Peer::peer_count();
    let (root, combo) = combo_box();
    choose_item(&root, &combo);
    assert_eq!(Peer::peer_count(), before);
}

thread_local! {
    static SELECTION: RefCell<Vec<(Value, bool)>> = const { RefCell::new(Vec::new()) };
    static CHANGES: RefCell<Vec<(Value, Value, Value)>> = const { RefCell::new(Vec::new()) };
    static OPENED_SINK: Cell<Option<SinkId>> = const { Cell::new(None) };
}

static SINK: AutomationEventSinkFns = AutomationEventSinkFns {
    listener_exists: |wanted, event| event == wanted as i64,
    on_event: |_, peer, event| {
        assert_eq!(event, ELEMENT_SELECTED);
        let tab = Peer::owner(peer).unwrap();
        SELECTION.with_borrow_mut(|log| log.push((TabViewItem::header(&tab), TabViewItem::is_selected(&tab))));
    },
    on_property_changed: |_, peer, property, old, new| {
        assert_eq!(property, automation_property::EXPAND_COLLAPSE_STATE);
        let owner = Value::Object(Peer::owner(peer).unwrap());
        CHANGES.with_borrow_mut(|log| log.push((owner, old.clone(), new.clone())));
    },
    on_structure_changed: |_, _, _, _| {},
    on_invalidate_peer: |_, _| {},
};

#[test]
fn unrelated_listener_creates_neither_peer() {
    let id = register_automation_event_sink(&SINK, EVENT_INVOKE_PATTERN_ON_INVOKED as usize);
    tab_selection_without_a_listener_creates_no_peers();
    combo_box_without_a_listener_creates_no_peers();
    unregister_automation_event_sink(id);
}

#[test]
fn selection_listener_hears_each_changed_tab_once_in_order() {
    let (_root, view) = tabs();
    let id = register_automation_event_sink(&SINK, ELEMENT_SELECTED as usize);
    select_tabs(&view);
    unregister_automation_event_sink(id);
    assert_eq!(SELECTION.take(), [
        (Value::I32(0), false), (Value::I32(1), true),
        (Value::I32(1), false), (Value::I32(2), true),
    ]);
}

#[test]
fn property_listener_added_during_drop_down_opened_hears_open_then_close() {
    extern "C" fn listen(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        OPENED_SINK.set(Some(register_automation_event_sink(&SINK, EVENT_PROPERTY_CHANGED as usize)));
    }
    let (root, combo) = combo_box();
    add_handler_record(
        &combo, EventIndex(EVENT_COMBOBOX_DROPDOWNOPENED), listen, std::ptr::null_mut(), None, false,
    );
    choose_item(&root, &combo);
    unregister_automation_event_sink(OPENED_SINK.take().unwrap());
    let owner = Value::Object(combo);
    assert_eq!(CHANGES.take(), [
        (owner.clone(), Value::Enum(0), Value::Enum(1)),
        (owner, Value::Enum(1), Value::Enum(0)),
    ]);
}
