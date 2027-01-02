//! Port of uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ListViewBaseItem.cs
//! WinUI @14364e6c ListViewBaseItem_Partial.cpp and VisualStatesHelper.cpp.

mod support;

use std::cell::RefCell;

use support::TestRoot;
use uno_base::Strong;
use uno_element::selectors::grid_view::GridView;
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::list_view_base::{
    ListViewBase, LIST_VIEW_SELECTION_MODE_EXTENDED, LIST_VIEW_SELECTION_MODE_MULTIPLE,
    LIST_VIEW_SELECTION_MODE_NONE, LIST_VIEW_SELECTION_MODE_SINGLE,
};
use uno_element::selectors::selector::Selector;
use uno_element::{FocusState, UIElement};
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
    let multi = VisualStateGroup::create_named("MultiSelectStates");
    let indicator = VisualStateGroup::create_named("SelectionIndicatorStates");
    for (target, prefix) in [(&multi, "MultiSelect"), (&indicator, "SelectionIndicator")] {
        for suffix in ["Enabled", "Disabled"] {
            VisualStateGroup::add_state(target, &VisualState::create_named(&format!("{prefix}{suffix}"))).unwrap();
        }
    }
    VisualStateManager::set_visual_state_groups(&root, &[group, multi, indicator]).unwrap();
    root
}

struct Page {
    root: TestRoot,
    list: Object,
    item: Object,
}

impl Page {
    fn new(grid: bool) -> Self {
        Self::with_scroll_viewer(grid, false)
    }

    fn with_scroll_viewer(grid: bool, scroll: bool) -> Self {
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
        if scroll {
            let recipe = TemplateFactory::new(|cx| {
                let viewer = uno_element::scrolling::ScrollViewer::create();
                let template = ControlTemplate::create(TemplateFactory::new(|cx| {
                    let presenter = uno_element::ScrollContentPresenter::create();
                    cx.register_name("ScrollContentPresenter", &presenter).unwrap();
                    let border = Border::create();
                    Border::set_child(&border, Some(&presenter)).unwrap();
                    border
                }));
                Control::set_template(&viewer, Some(&template)).unwrap();
                uno_element::ContentControl::set_content(&viewer, Value::Object(uno_element::ItemsPresenter::create())).unwrap();
                support::set_enum(&viewer, PROP_SCROLLVIEWER_ZOOMMODE, 0);
                support::set_enum(&viewer, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 3);
                support::set_enum(&viewer, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 3);
                cx.register_name("ScrollViewer", &viewer).unwrap();
                viewer
            });
            support::set_f64(&list, PROP_FRAMEWORKELEMENT_HEIGHT, 45.0);
            support::set_enum(&list, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
            Control::set_template(&list, Some(&ControlTemplate::create(recipe))).unwrap();
        }
        root.set_content(&list);
        root.layout().unwrap();
        root.pump();
        root.layout().unwrap();
        let item = ItemsControl::container_from_index(&list, 0).unwrap();
        let recorder = DependencyObject::new(&RECORDER);
        VisualStateManager::set_custom_visual_state_manager(&Control::template_root(&item).unwrap(), Some(&recorder)).unwrap();
        STATES.with_borrow_mut(Vec::clear);
        Self { root, list, item }
    }

    fn assert_common(&self, expected: &str) {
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
        page.assert_common("Normal");
        page.mouse(InputKind::PointerMove, 0);
        page.assert_common("PointerOver");
        page.mouse(InputKind::PointerDown, UNO_INPUT_FLAG_LEFT_BUTTON);
        page.assert_common("Pressed");
        page.mouse(InputKind::PointerUp, 0);
        page.assert_common("PointerOverSelected");
        page.exit();
        page.assert_common("Selected");
        page.mouse(InputKind::PointerMove, 0);
        page.mouse(InputKind::PointerDown, UNO_INPUT_FLAG_LEFT_BUTTON);
        page.assert_common("PressedSelected");
        page.enabled(false);
        page.assert_common("Selected");
        SelectorItem::set_is_selected(&page.item, false).unwrap();
        page.assert_common("Normal");
    }
}

#[test]
fn when_mouse_hover_pointer_over() {
    let page = Page::new(false);
    page.mouse(InputKind::PointerMove, 0);
    page.assert_common("PointerOver");
    page.exit();
    page.assert_common("Normal");
}

#[test]
fn when_right_button_pressed() {
    let page = Page::new(false);
    page.mouse(InputKind::PointerDown, UNO_INPUT_FLAG_RIGHT_BUTTON);
    page.assert_common("Pressed");
    page.mouse(InputKind::PointerUp, 0);
    page.assert_common("PointerOver");
    assert_eq!(Selector::selected_index(&page.list), -1);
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
    let item_brush = theme_brush("BaseHigh");
    page.item.set_value(PropertyIndex(PROP_CONTROL_FOREGROUND), item_brush.clone()).unwrap();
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
    assert_eq!(page.item.get_value(PropertyIndex(PROP_CONTROL_FOREGROUND)), item_brush);
}

impl Page {
    fn click_only() -> Self {
        let page = Self::new(false);
        ListViewBase::set_selection_mode(&page.list, LIST_VIEW_SELECTION_MODE_NONE).unwrap();
        ListViewBase::set_is_item_click_enabled(&page.list, true).unwrap();
        page
    }

    fn touch(&self, id: u32, kind: InputKind) {
        let down = if kind == InputKind::PointerDown { UNO_INPUT_FLAG_LEFT_BUTTON } else { 0 };
        self.pointer(PointerDeviceKind::Touch, id, kind, 15.0, down);
    }

    fn key(&self, kind: InputKind, key: u32) {
        let event = InputEvent::new(kind, 1_000_000).with_key(key, 0, 1);
        window_input(&self.root.content_root(), &event).unwrap();
        support::drain_posted_work();
    }

    fn assert_group(&self, index: u32, group: usize, expected: &str) {
        let item = ItemsControl::container_from_index(&self.list, index).unwrap();
        let root = Control::template_root(&item).unwrap();
        let groups = VisualStateManager::visual_state_groups(&root);
        let state = VisualStateGroup::current_state(&groups[group]).expect("current state");
        assert_eq!(VisualState::name(&state).unwrap(), expected);
    }

    fn prepare(&self) {
        ItemsControl::prepare_item_container(&self.list, &self.item, &Value::Str("A".into()));
    }

    fn clear(&self) {
        ItemsControl::clear_container_for_item(&self.list, &self.item, &Value::Str("A".into()));
    }
}

#[test]
fn when_touch_press_pressed_after_delay() {
    let page = Page::click_only();
    page.touch(1, InputKind::PointerDown);
    page.assert_common("Normal");
    page.root.pump_at(99_000_000);
    page.assert_common("Normal");
    STATES.with_borrow(|states| assert!(!states.iter().any(|name| name == "PointerOver")));
    page.root.pump_at(100_000_000);
    page.assert_common("Pressed");
    page.touch(1, InputKind::PointerUp);
    page.assert_common("Normal");
}

#[test]
fn when_touch_tap_holds_pressed() {
    let page = Page::click_only();
    page.touch(1, InputKind::PointerDown);
    page.touch(1, InputKind::PointerUp);
    page.assert_common("Pressed");
    page.root.pump_at(124_000_000);
    page.assert_common("Pressed");
    page.root.pump_at(125_000_000);
    page.assert_common("Normal");
}

#[test]
fn when_gamepad_a_pressed_but_not_enter() {
    let page = Page::click_only();
    assert!(UIElement::focus(&page.item, FocusState::Keyboard));
    page.key(InputKind::KeyDown, 195);
    page.assert_common("Pressed");
    page.key(InputKind::KeyUp, 195);
    page.assert_common("Normal");
    page.key(InputKind::KeyDown, 13);
    page.assert_common("Normal");
    page.key(InputKind::KeyUp, 13);
}

#[test]
fn when_read_only_masks_pointer_over() {
    let page = Page::new(false);
    ListViewBase::set_selection_mode(&page.list, LIST_VIEW_SELECTION_MODE_NONE).unwrap();
    page.mouse(InputKind::PointerMove, 0);
    page.assert_common("Normal");
    page.mouse(InputKind::PointerDown, UNO_INPUT_FLAG_LEFT_BUTTON);
    page.assert_common("Normal");
    page.mouse(InputKind::PointerUp, 0);
    ListViewBase::set_is_item_click_enabled(&page.list, true).unwrap();
    page.assert_common("PointerOver");
    page.exit();
    page.mouse(InputKind::PointerMove, 0);
    page.assert_common("PointerOver");
}

#[test]
fn when_disabled_clears_touch_flags() {
    let page = Page::click_only();
    page.touch(1, InputKind::PointerDown);
    page.enabled(false);
    STATES.with_borrow(|states| assert!(states.iter().any(|name| name == "Disabled")));
    page.enabled(true);
    page.root.pump_at(300_000_000);
    page.assert_common("Normal");
    page.touch(1, InputKind::PointerUp);
    page.assert_common("Normal");
}

#[test]
fn when_selection_mode_and_check_box_change_refresh_multi_select_states() {
    let page = Page::new(false);
    ListViewBase::set_selection_mode(&page.list, LIST_VIEW_SELECTION_MODE_MULTIPLE).unwrap();
    page.assert_group(0, 1, "MultiSelectEnabled");
    page.assert_group(2, 1, "MultiSelectEnabled");
    ListViewBase::set_is_multi_select_check_box_enabled(&page.list, false).unwrap();
    page.assert_group(0, 1, "MultiSelectDisabled");
    ListViewBase::set_is_multi_select_check_box_enabled(&page.list, true).unwrap();
    page.assert_group(0, 1, "MultiSelectEnabled");
    ListViewBase::set_selection_mode(&page.list, LIST_VIEW_SELECTION_MODE_SINGLE).unwrap();
    page.assert_group(0, 1, "MultiSelectDisabled");
}

#[test]
fn when_selection_mode_changes_refresh_selection_indicator_states() {
    let page = Page::new(false);
    SelectorItem::set_is_selected(&page.item, true).unwrap();
    page.assert_group(0, 2, "SelectionIndicatorEnabled");
    ListViewBase::set_selection_mode(&page.list, LIST_VIEW_SELECTION_MODE_MULTIPLE).unwrap();
    page.assert_group(0, 2, "SelectionIndicatorDisabled");
    ListViewBase::set_selection_mode(&page.list, LIST_VIEW_SELECTION_MODE_EXTENDED).unwrap();
    page.assert_group(0, 2, "SelectionIndicatorEnabled");
    page.assert_group(0, 1, "MultiSelectDisabled");
}

#[test]
fn when_rounded_chrome_single_mode_indicator_enabled() {
    let page = Page::new(false);
    SelectorItem::set_is_selected(&page.item, true).unwrap();
    page.assert_group(0, 2, "SelectionIndicatorEnabled");
    ListViewBase::set_selection_mode(&page.list, LIST_VIEW_SELECTION_MODE_MULTIPLE).unwrap();
    SelectorItem::set_is_selected(&page.item, false).unwrap();
    page.assert_group(0, 2, "SelectionIndicatorDisabled");
    page.assert_group(0, 1, "MultiSelectEnabled");
}

#[test]
fn when_recycled_clears_interaction_state() {
    let page = Page::new(false);
    page.mouse(InputKind::PointerDown, UNO_INPUT_FLAG_RIGHT_BUTTON);
    page.assert_common("Pressed");
    page.clear();
    page.assert_common("Normal");
    page.mouse(InputKind::PointerUp, 0);
    page.exit();
    uno_element::selectors::selector_item::change_visual_state(&page.item, false);
    page.assert_common("Normal");
}

#[test]
fn when_container_prepared_clears_interaction_state() {
    let page = Page::new(false);
    page.mouse(InputKind::PointerMove, 0);
    page.assert_common("PointerOver");
    page.prepare();
    page.assert_common("Normal");
}

thread_local! {
    static CLICKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

extern "C" fn clicked(_: *mut std::ffi::c_void, _: &DependencyObject, _: &mut uno_element::RoutedEventArgs) {
    CLICKS.set(CLICKS.get() + 1);
}

#[test]
fn a_tap_shorter_than_the_delay_chooses_at_once() {
    let page = Page::new(false);
    ListViewBase::set_is_item_click_enabled(&page.list, true).unwrap();
    UIElement::add_handler(&page.list, uno_element::EventIndex(EVENT_LISTVIEWBASE_ITEMCLICK),
        clicked, std::ptr::null_mut(), None, false);
    page.touch(1, InputKind::PointerDown);
    page.root.pump_at(50_000_000);
    page.touch(1, InputKind::PointerUp);
    assert_eq!(CLICKS.get(), 1);
    assert_eq!(Selector::selected_index(&page.list), 0);
    page.root.pump_at(200_000_000);
    assert_eq!(CLICKS.get(), 1);
}

#[test]
fn the_release_of_the_right_button_does_not_choose() {
    for device in [PointerDeviceKind::Mouse, PointerDeviceKind::Pen] {
        let page = Page::new(false);
        page.pointer(device, 1, InputKind::PointerDown, 15.0, UNO_INPUT_FLAG_RIGHT_BUTTON);
        page.assert_common("Pressed");
        page.pointer(device, 1, InputKind::PointerUp, 15.0, 0);
        assert_eq!(Selector::selected_index(&page.list), -1);
    }
}

#[test]
fn a_tap_that_ended_elsewhere_does_not_choose() {
    for action in ["exit", "cancel", "reuse", "hidden", "move", "two fingers"] {
        let page = Page::new(true);
        page.touch(1, InputKind::PointerDown);
        match action {
            "exit" => page.pointer(PointerDeviceKind::Touch, 1, InputKind::PointerMove, 60.0, UNO_INPUT_FLAG_LEFT_BUTTON),
            "cancel" => page.touch(1, InputKind::PointerCancel),
            "reuse" => {
                page.clear();
                page.prepare();
            }
            "hidden" => {
                support::set_visibility(&page.item, false);
                support::set_visibility(&page.item, true);
            }
            "move" => page.pointer(PointerDeviceKind::Touch, 1, InputKind::PointerMove, 27.0, UNO_INPUT_FLAG_LEFT_BUTTON),
            _ => {
                page.touch(2, InputKind::PointerDown);
                page.touch(2, InputKind::PointerCancel);
            }
        }
        page.touch(1, InputKind::PointerUp);
        let expected = if action == "two fingers" { 0 } else { -1 };
        assert_eq!(Selector::selected_index(&page.list), expected, "{action}");
    }
}

#[test]
fn a_pen_shows_over_and_pressed() {
    let page = Page::new(true);
    page.pointer(PointerDeviceKind::Pen, 1, InputKind::PointerMove, 15.0, 0);
    page.assert_common("PointerOver");
    page.pointer(PointerDeviceKind::Pen, 1, InputKind::PointerDown, 15.0, UNO_INPUT_FLAG_LEFT_BUTTON);
    page.assert_common("Pressed");
    page.pointer(PointerDeviceKind::Pen, 1, InputKind::PointerUp, 15.0, 0);
    assert_eq!(Selector::selected_index(&page.list), 0);
}

#[test]
fn a_move_after_a_touch_brings_the_look_of_the_mouse_back() {
    let page = Page::click_only();
    page.mouse(InputKind::PointerMove, 0);
    page.assert_common("PointerOver");
    page.touch(2, InputKind::PointerDown);
    page.assert_common("Normal");
    page.touch(2, InputKind::PointerUp);
    page.root.pump_at(125_000_000);
    page.assert_common("Normal");
    page.mouse(InputKind::PointerMove, 0);
    page.assert_common("PointerOver");
}

#[test]
fn the_timer_of_a_reused_or_dropped_item_does_nothing() {
    let page = Page::new(false);
    page.touch(1, InputKind::PointerDown);
    page.clear();
    page.prepare();
    page.root.pump_at(150_000_000);
    page.assert_common("Normal");
    page.touch(1, InputKind::PointerUp);
    assert_eq!(Selector::selected_index(&page.list), -1);
    page.touch(2, InputKind::PointerDown);
    let weak = uno_base::Weak::from_ref(&*page.item);
    let root = page.root;
    root.set_content(&Border::create());
    root.pump_at(160_000_000);
    drop(page.item);
    drop(page.list);
    root.pump_at(400_000_000);
    assert!(weak.upgrade().is_none());
}

#[test]
fn a_pan_with_a_finger_shows_no_press() {
    let page = Page::with_scroll_viewer(false, true);
    let viewer = Control::template_root(&page.list).unwrap();
    assert!(uno_element::scrolling::ScrollViewer::scrollable_height(&viewer) > 0.0);
    page.pointer(PointerDeviceKind::Touch, 1, InputKind::PointerDown, 25.0, UNO_INPUT_FLAG_LEFT_BUTTON);
    page.pointer(PointerDeviceKind::Touch, 1, InputKind::PointerMove, 12.0, UNO_INPUT_FLAG_LEFT_BUTTON);
    page.pointer(PointerDeviceKind::Touch, 1, InputKind::PointerMove, 5.0, UNO_INPUT_FLAG_LEFT_BUTTON);
    page.root.pump_at(150_000_000);
    page.root.layout().unwrap();
    page.assert_common("Normal");
    assert!(uno_element::scrolling::ScrollViewer::vertical_offset(&viewer) > 0.0);
    page.touch(1, InputKind::PointerUp);
    assert_eq!(Selector::selected_index(&page.list), -1);
    STATES.with_borrow(|states| assert!(!states.iter().any(|name| name == "Pressed")));
}

#[test]
fn a_quick_touch_exit_shows_feedback_without_choosing() {
    let page = Page::new(false);
    page.touch(1, InputKind::PointerDown);
    page.pointer(PointerDeviceKind::Touch, 1, InputKind::PointerMove, 60.0, UNO_INPUT_FLAG_LEFT_BUTTON);
    page.assert_common("Pressed");
    page.root.pump_at(125_000_000);
    page.assert_common("Normal");
    page.touch(1, InputKind::PointerUp);
    assert_eq!(Selector::selected_index(&page.list), -1);
}

#[test]
fn a_hold_does_not_turn_into_a_tap() {
    let page = Page::new(false);
    page.touch(1, InputKind::PointerDown);
    page.root.pump_at(900_000_000);
    page.assert_common("Pressed");
    let up = InputEvent::new(InputKind::PointerUp, 900_000_000)
        .with_pointer(1, PointerDeviceKind::Touch, 50.0, 15.0)
        .with_flags(UNO_INPUT_FLAG_PRIMARY);
    window_input(&page.root.content_root(), &up).unwrap();
    page.assert_common("Normal");
    assert_eq!(Selector::selected_index(&page.list), -1);
}
