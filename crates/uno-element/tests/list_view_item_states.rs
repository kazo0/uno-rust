//! Port of uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBaseItem.cs
//! WinUI @14364e6c ListViewBaseItem_Partial.cpp and VisualStatesHelper.cpp.

mod support;

use std::cell::RefCell;

use support::TestRoot;
use uno_base::Strong;
use uno_element::selectors::grid_view::GridView;
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::selector_item::SelectorItem;
use uno_element::{
    Border, Control, ControlTemplate, ItemCollection, ItemsControl, ItemsPanelTemplate, StackPanel,
    TemplateContext, TemplateFactory, VisualState, VisualStateGroup, VisualStateManager, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{ClassVTable, DependencyObject, SolidColorBrush, Value};
use uno_styling::{Setter, SetterBaseCollection, Style};
use uno_types::SizeF;

type Object = Strong<DependencyObject>;

thread_local! {
    static STATES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn record(
    manager: &Object, item: &Object, root: &Object, name: &str,
    group: Option<&Object>, state: Option<&Object>, transitions: bool,
) -> bool {
    STATES.with_borrow_mut(|states| states.push(name.into()));
    VisualStateManager::go_to_state_core_default(manager, item, root, name, group, state, transitions)
}

static RECORDER: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VISUALSTATEMANAGER),
    base: Some(VisualStateManager::class_vtable()),
    go_to_state_core: Some(record),
    ..ClassVTable::EMPTY
};

fn template(cx: &mut TemplateContext) -> Object {
    let root = Border::create();
    cx.register_name("Root", &root).unwrap();
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    root.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(SolidColorBrush::create())).unwrap();
    let group = VisualStateGroup::create_named("CommonStates");
    for name in ["Normal", "PointerOver", "Pressed", "Selected", "PointerOverSelected", "PressedSelected"] {
        VisualStateGroup::add_state(&group, &VisualState::create_named(name)).unwrap();
    }
    VisualStateManager::set_visual_state_groups(&root, &[group]).unwrap();
    root
}

struct Page {
    root: TestRoot,
    list: Object,
    item: Object,
}

impl Page {
    fn new(grid: bool) -> Self {
        let root = TestRoot::new(SizeF { width: 200.0, height: 300.0 }, 1.0);
        let (list, kind) = if grid {
            (GridView::create(), TypeIndex(TYPE_GRIDVIEWITEM))
        } else {
            (ListView::create(), TypeIndex(TYPE_LISTVIEWITEM))
        };
        let style = Style::create_for_target(kind);
        let setter = Setter::create_with(
            PropertyIndex(PROP_CONTROL_TEMPLATE),
            Value::Object(ControlTemplate::create_for_target(kind, TemplateFactory::new(template))),
        );
        SetterBaseCollection::add(&Style::setters(&style), &setter).unwrap();
        ItemsControl::set_item_container_style(&list, Some(&style)).unwrap();
        let panel = ItemsPanelTemplate::create(TemplateFactory::new(|_| StackPanel::create()));
        ItemsControl::set_items_panel(&list, Some(&panel)).unwrap();
        for text in ["A", "B", "C"] {
            ItemCollection::append(&ItemsControl::items(&list), Value::Str(text.into()));
        }
        root.set_content(&list);
        root.layout().unwrap();
        let item = ItemsControl::container_from_index(&list, 0).unwrap();
        let recorder = DependencyObject::new(&RECORDER);
        VisualStateManager::set_custom_visual_state_manager(&Control::template_root(&item).unwrap(), Some(&recorder)).unwrap();
        STATES.with_borrow_mut(Vec::clear);
        Self { root, list, item }
    }

    fn common(&self, expected: &str) {
        let root = Control::template_root(&self.item).unwrap();
        let group = &VisualStateManager::visual_state_groups(&root)[0];
        let state = VisualStateGroup::current_state(group).expect("CommonStates");
        assert_eq!(VisualState::name(&state).unwrap(), expected);
    }

    fn enabled(&self, enabled: bool) {
        self.item.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(enabled)).unwrap();
    }

    fn pointer(&self, device: PointerDeviceKind, id: u32, kind: InputKind, y: f64, buttons: u32) {
        let mut flags = UNO_INPUT_FLAG_IN_RANGE | buttons;
        if id == 1 {
            flags |= UNO_INPUT_FLAG_PRIMARY;
        }
        if buttons != 0 {
            flags |= UNO_INPUT_FLAG_IN_CONTACT;
        }
        let event = InputEvent::new(kind, 1_000_000).with_pointer(id, device, 50.0, y).with_flags(flags);
        window_input(&self.root.content_root(), &event).unwrap();
        support::drain_posted_work();
    }

    fn mouse(&self, kind: InputKind, buttons: u32) {
        self.pointer(PointerDeviceKind::Mouse, 1, kind, 15.0, buttons);
    }

    fn exit(&self) {
        self.pointer(PointerDeviceKind::Mouse, 1, InputKind::PointerMove, 150.0, 0);
    }
}

#[test]
fn an_item_has_one_common_state() {
    for grid in [false, true] {
        let page = Page::new(grid);
        page.common("Normal");
        page.mouse(InputKind::PointerMove, 0);
        page.common("PointerOver");
        page.mouse(InputKind::PointerDown, UNO_INPUT_FLAG_LEFT_BUTTON);
        page.common("Pressed");
        page.mouse(InputKind::PointerUp, 0);
        page.common("PointerOverSelected");
        page.exit();
        page.common("Selected");
        page.mouse(InputKind::PointerMove, 0);
        page.mouse(InputKind::PointerDown, UNO_INPUT_FLAG_LEFT_BUTTON);
        page.common("PressedSelected");
        page.enabled(false);
        page.common("Selected");
        SelectorItem::set_is_selected(&page.item, false).unwrap();
        page.common("Normal");
    }
}

#[test]
fn when_mouse_hover_pointer_over() {
    let page = Page::new(false);
    page.mouse(InputKind::PointerMove, 0);
    page.common("PointerOver");
    page.exit();
    page.common("Normal");
}

#[test]
fn when_right_button_pressed() {
    let page = Page::new(false);
    page.mouse(InputKind::PointerDown, UNO_INPUT_FLAG_RIGHT_BUTTON);
    page.common("Pressed");
    page.mouse(InputKind::PointerUp, 0);
    page.common("PointerOver");
    assert_eq!(uno_element::selectors::selector::Selector::selected_index(&page.list), -1);
}

#[test]
fn when_change_visual_state_emits_win_ui_sequence() {
    let page = Page::new(false);
    SelectorItem::set_is_selected(&page.item, true).unwrap();
    // WinUI rounded chrome, including the idle drag state. DataAvailable precedes the
    // seven entries of VisualStatesHelper::GetValidVisualStatesListViewBaseItem.
    STATES.with_borrow(|states| assert_eq!(states, &[
        "DataAvailable", "Unfocused", "MultiSelectDisabled", "SelectionIndicatorEnabled",
        "Enabled", "Selected", "NoReorderHint", "NotDragging",
    ]));
}
