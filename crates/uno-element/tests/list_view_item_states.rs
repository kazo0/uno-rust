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

fn theme_brush(name: &str) -> Value {
    uno_styling::framework_theming::built_in_system_resource(
        &format!("SystemControlForeground{name}Brush"), uno_props::Theme::Light, false,
    ).unwrap()
}

fn rgba(value: &Value) -> [u8; 4] {
    let Value::Object(brush) = value else { panic!("brush") };
    let c = SolidColorBrush::color(brush).unwrap();
    [c.r, c.g, c.b, c.a]
}

impl Page {
    fn chrome(grid: bool) -> (Self, Object) {
        let page = Page::new(grid);
        let template = ControlTemplate::create(TemplateFactory::new(|_| {
            let presenter = uno_element::selectors::list_view_item_presenter::ListViewItemPresenter::create();
            support::set_f64(&presenter, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
            support::set_f64(&presenter, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
            presenter.set_value(PropertyIndex(PROP_CONTENTPRESENTER_BACKGROUND), Value::Object(SolidColorBrush::create())).unwrap();
            presenter
        }));
        Control::set_template(&page.item, Some(&template)).unwrap();
        page.root.layout().unwrap();
        let presenter = Control::template_root(&page.item).unwrap();
        (page, presenter)
    }

    fn pixels(&self) -> Vec<u8> {
        use uno_gfx::DrawingFactory;
        let factory = uno_gfx_skia::SkiaDrawingFactory::load_default().unwrap();
        let snapshot = uno_element::composition_target::frame(&self.root.content_root(), &factory, 0).unwrap();
        let mut target = factory.create_software_target(200, 300).unwrap();
        uno_composition::frame_snapshot::replay(&snapshot, target.session());
        target.read_pixels()
    }
}

fn pixel(frame: &[u8], x: usize, y: usize) -> &[u8] {
    let start = (y * 200 + x) * 4;
    &frame[start..start + 4]
}

#[test]
fn a_grid_item_has_a_border_while_the_pointer_is_over_it() {
    let (page, presenter) = Page::chrome(true);
    let brush = theme_brush("ChromeHigh");
    presenter.set_value(PropertyIndex(PROP_LISTVIEWITEMPRESENTER_POINTEROVERBORDERBRUSH), brush.clone()).unwrap();
    let rest = page.pixels();
    page.mouse(InputKind::PointerMove, 0);
    let over = page.pixels();
    assert_eq!(pixel(&over, 0, 15), rgba(&brush));
    assert_eq!(pixel(&over, 1, 15), pixel(&rest, 1, 15));
    assert_eq!(page.pixels(), over);
    assert_eq!(page.root.content_root().recorded_element_count(), 0);
    page.exit();
    assert_eq!(pixel(&page.pixels(), 0, 15), pixel(&rest, 0, 15));
    page.mouse(InputKind::PointerMove, 0);
    page.enabled(false);
    assert_eq!(pixel(&page.pixels(), 0, 15), pixel(&rest, 0, 15));
}

const BRUSHES: [&str; 4] = ["ChromeHigh", "ChromeWhite", "ChromeMedium", "BaseHigh"];

fn check_selected_chrome(grid: bool, properties: [u32; 4]) {
    let (page, presenter) = Page::chrome(grid);
    for (property, name) in properties.into_iter().zip(BRUSHES) {
        presenter.set_value(PropertyIndex(property), theme_brush(name)).unwrap();
    }
    let inner = theme_brush("ChromeWhite");
    presenter.set_value(PropertyIndex(PROP_LISTVIEWITEMPRESENTER_SELECTEDINNERBORDERBRUSH), inner.clone()).unwrap();
    presenter.set_value(PropertyIndex(PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORVISUALENABLED), Value::Bool(true)).unwrap();
    let thickness = uno_types::Thickness { left: 2.0, top: 2.0, right: 2.0, bottom: 2.0 };
    presenter.set_value(PropertyIndex(PROP_LISTVIEWITEMPRESENTER_SELECTEDBORDERTHICKNESS),
        Value::Struct(uno_props::StructValue::Thickness(thickness))).unwrap();
    SelectorItem::set_is_selected(&page.item, true).unwrap();
    for (step, name) in BRUSHES.into_iter().enumerate() {
        match step {
            1 => page.mouse(InputKind::PointerMove, 0),
            2 => page.mouse(InputKind::PointerDown, UNO_INPUT_FLAG_LEFT_BUTTON),
            3 => page.enabled(false),
            _ => {}
        }
        let frame = page.pixels();
        let color = rgba(&theme_brush(name));
        if grid {
            assert_eq!(pixel(&frame, 0, 15), color);
            assert_eq!(pixel(&frame, 1, 15), color);
            assert_eq!(pixel(&frame, 2, 15), rgba(&inner));
        } else {
            assert_eq!(pixel(&frame, 5, 15), color);
            let height = (0..30).filter(|&y| pixel(&frame, 5, y)[3] > 0).count();
            assert_eq!(height, 16, "D-10 keeps the entire mark");
        }
    }
}

#[test]
fn the_border_of_a_selected_grid_item_follows_the_state() {
    check_selected_chrome(true, [
        PROP_LISTVIEWITEMPRESENTER_SELECTEDBORDERBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTEDPOINTEROVERBORDERBRUSH,
        PROP_LISTVIEWITEMPRESENTER_SELECTEDPRESSEDBORDERBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTEDDISABLEDBORDERBRUSH,
    ]);
}

#[test]
fn the_mark_of_a_list_item_follows_the_state() {
    check_selected_chrome(false, [
        PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORPOINTEROVERBRUSH,
        PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORPRESSEDBRUSH, PROP_LISTVIEWITEMPRESENTER_SELECTIONINDICATORDISABLEDBRUSH,
    ]);
}

#[test]
fn the_text_of_an_item_follows_the_state() {
    let (page, presenter) = Page::chrome(false);
    let foreground = PropertyIndex(PROP_CONTENTPRESENTER_FOREGROUND);
    let local = theme_brush("ChromeMedium");
    presenter.set_value(foreground, local.clone()).unwrap();
    page.mouse(InputKind::PointerMove, 0);
    assert_eq!(presenter.get_value(foreground), local);
    let over = theme_brush("ChromeWhite");
    let selected = theme_brush("ChromeHigh");
    presenter.set_value(PropertyIndex(PROP_LISTVIEWITEMPRESENTER_POINTEROVERFOREGROUND), over.clone()).unwrap();
    presenter.set_value(PropertyIndex(PROP_LISTVIEWITEMPRESENTER_SELECTEDFOREGROUND), selected.clone()).unwrap();
    assert_eq!(presenter.get_value(foreground), over);
    page.mouse(InputKind::PointerDown, UNO_INPUT_FLAG_LEFT_BUTTON);
    assert_eq!(presenter.get_value(foreground), over);
    page.mouse(InputKind::PointerUp, 0);
    assert_eq!(presenter.get_value(foreground), selected);
    page.exit();
    assert_eq!(presenter.get_value(foreground), selected);
    SelectorItem::set_is_selected(&page.item, false).unwrap();
    assert_eq!(presenter.get_value(foreground), local);
}
