//! The editable ComboBox: commit and revert of typed text, custom values and `TextSubmitted`
//! (CTRL-02).
//!
//! The upstream-named tests keep the steps of `ComboBoxIntegrationTests.cs` (uno@2644c82a6f
//! src/Uno.UI.RuntimeTests/IntegrationTests/dxaml/controls/combobox).

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use support::TestRoot;
use uno_base::Strong;
use uno_binding::{Binding, BindingMode, RelativeSource, RelativeSourceMode, UpdateSourceTrigger};
use uno_element::automation::automation_event_sink::{
    AutomationEventSinkFns, AutomationPropertyId, EVENT_PROPERTY_CHANGED, automation_property,
    register_automation_event_sink, unregister_automation_event_sink,
};
use uno_element::dropdowns::combo_box::ComboBox;
use uno_element::dropdowns::combo_box_event_args::ComboBoxTextSubmittedEventArgs;
use uno_element::dropdowns::combo_box_item::ComboBoxItem;
use uno_element::selectors::list_box::ListBox;
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::selector;
use uno_element::text_editing::TextBox;
use uno_element::{
    Border, Button, ContentControl, ContentPresenter, Control, ControlTemplate, EventIndex,
    FocusManager, FocusState, Grid, ItemCollection, ItemsControl, ItemsPresenter,
    Popup, RoutedEventArgs, StackPanel, TemplateContext, TemplateFactory, TextBlock, UIElement,
    VisualState, VisualStateGroup, VisualStateManager, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_COMBOBOX_DROPDOWNCLOSED, EVENT_COMBOBOX_DROPDOWNOPENED, EVENT_COMBOBOX_TEXTSUBMITTED, EVENT_SELECTOR_SELECTIONCHANGED,
    PROP_BORDER_BACKGROUND, PROP_COMBOBOX_SELECTIONCHANGEDTRIGGER, PROP_CONTROL_ISENABLED,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_UIELEMENT_VISIBILITY,
    PROP_TEXTBOX_TEXT, TYPE_COMBOBOX, TYPE_COMBOBOXITEM,
};
use uno_props::events::add_handler_record;
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::{Setter, SetterBaseCollection, Style};
use uno_types::SizeF;

const TS: u64 = 1_000_000;
const VK_BACK: u32 = 8;
const VK_TAB: u32 = 9;
const VK_ENTER: u32 = 13;
const VK_ESCAPE: u32 = 27;
const VK_SPACE: u32 = 32;
const VK_HOME: u32 = 36;
const VK_DOWN: u32 = 40;
const VK_DELETE: u32 = 46;
const VK_F10: u32 = 121;
const VK_GAMEPAD_A: u32 = 195;
/// A key that the IME uses, such as the Enter that ends a composition.
const VK_PROCESSKEY: u32 = 229;
const VK_GAMEPAD_B: u32 = 196;
const VK_GAMEPAD_DPAD_UP: u32 = 203;
const VK_GAMEPAD_DPAD_DOWN: u32 = 204;

type Element = Strong<DependencyObject>;

const EDITABLE_MODE_STATES: [&str; 6] = [
    "TextBoxUnfocused",
    "TextBoxFocused",
    "TextBoxOverlayPointerOver",
    "TextBoxFocusedOverlayPointerOver",
    "TextBoxOverlayPressed",
    "TextBoxFocusedOverlayPressed",
];
/// The middle of `DropDownOverlay`.
const ARROW: (f64, f64) = (185.0, 20.0);

fn str_value(value: &str) -> Value {
    Value::Str(value.into())
}

/// A Border without a visible background that the hit test finds.
fn transparent_border() -> Element {
    let border = Border::create();
    let transparent = Value::Object(SolidColorBrush::create());
    border.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), transparent).expect("Background");
    border
}

/// The parts of the Fluent template that the editable mode uses, with its `Text` binding
/// (`ComboBox_themeresources.xaml`, `EditableText`).
fn combo_template(cx: &mut TemplateContext) -> Element {
    let root = Grid::create();
    let placeholder = TextBlock::create();
    cx.register_name("PlaceholderTextBlock", &placeholder).expect("PlaceholderTextBlock");
    let presenter = ContentPresenter::create();
    ContentPresenter::set_content(&presenter, Value::Object(placeholder)).expect("content");
    cx.register_name("ContentPresenter", &presenter).expect("ContentPresenter");
    support::append_child(&root, &presenter);

    let border = Border::create();
    cx.register_name("PopupBorder", &border).expect("PopupBorder");
    Border::set_child(&border, Some(&ItemsPresenter::create())).expect("PopupBorder child");
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&border)).expect("Popup child");
    cx.register_name("Popup", &popup).expect("Popup");
    support::append_child(&root, &popup);

    let editable = TextBox::create();
    support::set_visibility(&editable, false);
    // Without a template the hit test finds no text box.
    let template = ControlTemplate::create_for_target(
        TypeIndex(uno_meta::tables::TYPE_TEXTBOX),
        TemplateFactory::new(|_| transparent_border()),
    );
    Control::set_template(&editable, Some(&template)).expect("template");
    let binding = Binding::with_path("Text");
    Binding::set_mode(&binding, BindingMode::TwoWay).expect("Mode");
    Binding::set_update_source_trigger(&binding, UpdateSourceTrigger::PropertyChanged).expect("Trigger");
    Binding::set_relative_source(&binding, &RelativeSource::create(RelativeSourceMode::TemplatedParent))
        .expect("RelativeSource");
    uno_binding::set_binding(&editable, PropertyIndex(PROP_TEXTBOX_TEXT), &binding);
    cx.register_name("EditableText", &editable).expect("EditableText");
    support::append_child(&root, &editable);

    // The arrow: 30 wide at the right, over the text box.
    let overlay = transparent_border();
    support::set_visibility(&overlay, false);
    support::set_f64(&overlay, PROP_FRAMEWORKELEMENT_WIDTH, 30.0);
    support::set_enum(&overlay, uno_meta::tables::PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 2);
    cx.register_name("DropDownOverlay", &overlay).expect("DropDownOverlay");
    support::append_child(&root, &overlay);
    let group = VisualStateGroup::create_named("EditableModeStates");
    for state in EDITABLE_MODE_STATES {
        VisualStateGroup::add_state(&group, &VisualState::create_named(state)).expect("state");
    }
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

fn item_template(cx: &mut TemplateContext) -> Element {
    let root = Border::create();
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    let presenter = ContentPresenter::create();
    cx.register_name("ContentPresenter", &presenter).expect("ContentPresenter");
    Border::set_child(&root, Some(&presenter)).expect("child");
    root
}

/// A page with a ComboBox at the top left (200 x 40) and a button below it.
struct Page {
    root: TestRoot,
    panel: Element,
    combo: Element,
    button: Element,
}

fn page(items: &[Value], editable: bool) -> Page {
    page_with(items, editable, |_| {})
}

/// `page`, with `setup` run on the ComboBox before it loads.
fn page_with(items: &[Value], editable: bool, setup: impl FnOnce(&Element)) -> Page {
    let combo = ComboBox::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_COMBOBOX), TemplateFactory::new(combo_template));
    Control::set_template(&combo, Some(&template)).expect("template");
    let style = Style::create_for_target(TypeIndex(TYPE_COMBOBOXITEM));
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_COMBOBOXITEM), TemplateFactory::new(item_template));
    let setter = Setter::create_with(
        PropertyIndex(uno_meta::tables::PROP_CONTROL_TEMPLATE),
        Value::Object(template),
    );
    SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
    ItemsControl::set_item_container_style(&combo, Some(&style)).expect("ItemContainerStyle");
    for item in items {
        ItemCollection::append(&ItemsControl::items(&combo), item.clone());
    }
    ComboBox::set_is_editable(&combo, editable).expect("IsEditable");
    support::set_f64(&combo, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&combo, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    support::set_enum(&combo, uno_meta::tables::PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    setup(&combo);

    let button = Button::create();
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    let panel = StackPanel::create();
    support::append_child(&panel, &combo);
    support::append_child(&panel, &button);
    let root = TestRoot::new(SizeF { width: 400.0, height: 400.0 }, 1.0);
    root.set_content(&panel);
    root.layout().expect("layout");
    support::drain_posted_work();
    Page { root, panel, combo, button }
}

fn combo_item(content: &str) -> Value {
    let item = ComboBoxItem::create();
    ContentControl::set_content(&item, str_value(content)).expect("Content");
    Value::Object(item)
}

/// `SetupBasicComboBoxTest(5, true, true)`.
fn basic_page() -> Page {
    let items: Vec<Value> = (0..5).map(|index| combo_item(&format!("ComboBox Item {index}"))).collect();
    page(&items, true)
}

fn one_to_four() -> Page {
    page(&["One", "Two", "Three", "Four"].map(combo_item), true)
}

impl Page {
    /// `WaitForIdle`.
    fn idle(&self) {
        for _ in 0..3 {
            self.root.layout().expect("layout");
            support::drain_posted_work();
        }
    }

    fn text_box(&self) -> Element {
        Control::get_template_child(&self.combo, "EditableText").expect("EditableText")
    }

    fn box_text(&self) -> String {
        TextBox::text(&self.text_box())
    }

    /// `EnsureEditableTextBoxHasFocus`.
    fn focus_text_box(&self) {
        assert!(UIElement::focus(&self.text_box(), FocusState::Keyboard), "the text box takes focus");
        self.idle();
    }

    fn open(&self) {
        ComboBox::set_is_drop_down_open(&self.combo, true).expect("IsDropDownOpen");
        self.idle();
        assert!(ComboBox::is_drop_down_open(&self.combo));
    }

    fn mouse(&self, kind: InputKind, (x, y): (f64, f64)) {
        let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
        if kind == InputKind::PointerDown {
            flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
        }
        let event = support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, TS).with_flags(flags);
        window_input(&self.root.content_root(), &event).expect("pointer");
    }

    fn tap(&self, x: f64, y: f64) {
        self.mouse(InputKind::PointerMove, (x, y));
        self.click((x, y));
    }

    /// A click of a mouse that has not moved.
    fn click(&self, at: (f64, f64)) {
        self.mouse(InputKind::PointerDown, at);
        self.idle();
        self.mouse(InputKind::PointerUp, at);
        self.idle();
    }

    fn is_open(&self) -> bool {
        ComboBox::is_drop_down_open(&self.combo)
    }

    /// The current state of `EditableModeStates`.
    fn mode_state(&self) -> String {
        let root = Control::template_root(&self.combo).expect("template root");
        let groups = VisualStateManager::visual_state_groups(&root);
        VisualStateGroup::current_state(&groups[0]).and_then(|state| VisualState::name(&state)).unwrap_or_default()
    }

    fn focus_button(&self) {
        assert!(UIElement::focus(&self.button, FocusState::Keyboard), "the button takes focus");
        self.idle();
    }

    fn focused_is(&self, target: &DependencyObject) -> bool {
        FocusManager::get_focused_element(&self.root.content_root().xaml_root())
            .is_some_and(|element| std::ptr::eq(&*element, target))
    }

    fn key_with(&self, key: u32, modifiers: u32) {
        for kind in [InputKind::KeyDown, InputKind::KeyUp] {
            let event = InputEvent::new(kind, TS)
                .with_key(key, 0x1E, 1)
                .with_modifiers(modifiers)
                .with_flags(0);
            window_input(&self.root.content_root(), &event).expect("key");
        }
        self.idle();
    }

    fn key(&self, key: u32) {
        self.key_with(key, 0);
    }

    /// `PressKeySequence`: one key and character at a time.
    fn type_text(&self, value: &str) {
        for character in value.chars() {
            let mut buffer = [0; 4];
            let event = InputEvent::new(InputKind::Character, TS)
                .with_text(character.encode_utf8(&mut buffer));
            window_input(&self.root.content_root(), &event).expect("character");
            self.idle();
        }
    }

    /// Types over the whole text. A commit that finds its text unchanged does not select it
    /// (`UpdateEditableTextBox`, ComboBox_Partial.cpp:1522).
    fn retype(&self, value: &str) {
        TextBox::select_all(&self.text_box());
        self.type_text(value);
    }

    fn index(&self) -> i32 {
        selector::selected_index(&self.combo)
    }

    fn item(&self) -> Value {
        selector::selected_item(&self.combo)
    }

    fn value(&self) -> Value {
        selector::selected_value(&self.combo)
    }

    fn item_at(&self, index: usize) -> Value {
        selector::item_values(&self.combo)[index].clone()
    }

    fn select(&self, index: i32) {
        selector::set_selected_index(&self.combo, index).expect("SelectedIndex");
        self.idle();
    }

    /// The content the closed box shows.
    fn shown(&self) -> Value {
        let presenter = Control::get_template_child(&self.combo, "ContentPresenter").expect("ContentPresenter");
        ContentPresenter::content(&presenter)
    }

    #[track_caller]
    fn assert_custom(&self, value: &str) {
        assert_eq!(self.item(), str_value(value), "SelectedItem");
        assert_eq!(self.value(), str_value(value), "SelectedValue");
        assert_eq!(self.index(), -1, "SelectedIndex");
    }

    #[track_caller]
    fn assert_selected(&self, index: usize) {
        assert_eq!(self.index(), index as i32, "SelectedIndex");
        assert_eq!(self.item(), self.item_at(index), "SelectedItem");
        assert_eq!(self.value(), self.item_at(index), "SelectedValue");
    }
}

type Action = Rc<dyn Fn(&Element, &mut ComboBoxTextSubmittedEventArgs)>;

thread_local! {
    static SUBMITTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
    static SELECTION_CHANGES: Cell<u32> = const { Cell::new(0) };
    static CLOSES: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn on_text_submitted(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let sender = uno_base::Weak::from_ref(sender).upgrade().expect("sender");
    let payload = args.payload_mut::<ComboBoxTextSubmittedEventArgs>().expect("payload");
    SUBMITTED.with(|log| log.borrow_mut().push(payload.text().to_string()));
    if let Some(action) = ACTION.with(|action| action.borrow().clone()) {
        action(&sender, payload);
    }
}

extern "C" fn on_selection_changed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    SELECTION_CHANGES.with(|count| count.set(count.get() + 1));
}

extern "C" fn on_drop_down_closed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    CLOSES.with(|count| count.set(count.get() + 1));
}

/// Records `TextSubmitted` (running `action` in the handler) and counts `SelectionChanged`
/// and `DropDownClosed`.
fn watch(page: &Page, action: impl Fn(&Element, &mut ComboBoxTextSubmittedEventArgs) + 'static) {
    ACTION.with(|slot| *slot.borrow_mut() = Some(Rc::new(action)));
    for (event, handler) in [
        (EVENT_COMBOBOX_TEXTSUBMITTED, on_text_submitted as uno_props::events::RoutedEventHandlerFn),
        (EVENT_SELECTOR_SELECTIONCHANGED, on_selection_changed),
        (EVENT_COMBOBOX_DROPDOWNCLOSED, on_drop_down_closed),
    ] {
        add_handler_record(&page.combo, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
}

fn submitted() -> Vec<String> {
    SUBMITTED.with(|log| log.borrow().clone())
}

fn selection_changes() -> u32 {
    SELECTION_CHANGES.with(Cell::get)
}

fn closes() -> u32 {
    CLOSES.with(Cell::get)
}

// ---- ComboBoxIntegrationTests.cs: the closed box ----------------------------------------------

/// `CanRaiseTextSubmittedEventComboBox(open, addToItemSource, setHandled)`.
fn can_raise_text_submitted_event_combo_box(open: bool, add_to_item_source: bool, set_handled: bool) {
    let page = basic_page();
    watch(&page, move |combo, args| {
        assert_eq!(args.text(), "Custom Value");
        if add_to_item_source {
            ItemCollection::append(&ItemsControl::items(combo), combo_item("Custom Value"));
        }
        if set_handled {
            args.set_handled(true);
        }
    });
    if set_handled {
        // Set selection to something different than -1 so we can compare it stays the same.
        selector::set_selected_index(&page.combo, 1).expect("SelectedIndex");
    }
    if open {
        ComboBox::set_is_drop_down_open(&page.combo, true).expect("IsDropDownOpen");
    }
    page.idle();
    page.focus_text_box();
    page.type_text("Custom Value");
    page.key(VK_ENTER);

    assert_eq!(submitted(), ["Custom Value"], "TextSubmitted is raised once");
    if add_to_item_source {
        page.assert_selected(5);
    } else if set_handled {
        page.assert_selected(1);
    } else {
        page.assert_custom("Custom Value");
    }
}

#[test]
fn can_raise_text_submitted_event_combo_box_closed() {
    can_raise_text_submitted_event_combo_box(false, false, false);
}

#[test]
fn validate_item_auto_match_on_text_submitted() {
    can_raise_text_submitted_event_combo_box(false, true, false);
}

#[test]
fn validate_text_submitted_handled_property() {
    can_raise_text_submitted_event_combo_box(false, false, true);
}

#[test]
fn validate_editable_mode_selected_item_and_value_are_set_to_null() {
    let page = basic_page();
    assert!(UIElement::focus(&page.combo, FocusState::Keyboard));
    page.idle();
    ComboBox::set_text(&page.combo, "Custom Value").expect("Text");
    page.idle();
    page.key(VK_ENTER);
    page.assert_custom("Custom Value");

    ComboBox::set_is_editable(&page.combo, false).expect("IsEditable");
    page.idle();
    assert_eq!(page.item(), Value::Null);
    assert_eq!(page.value(), Value::Null);
    assert_eq!(page.index(), -1);
}

#[test]
fn validate_setting_selected_index_updates_text_box_text() {
    let page = basic_page();
    page.focus_text_box();
    page.type_text("C");
    assert_eq!(page.box_text(), "ComboBox Item 0");
    page.select(2);
    assert_eq!(page.box_text(), "ComboBox Item 2");
}

#[test]
fn validate_selection_trigger_always_can_set_custom_value_again() {
    let page = one_to_four();
    support::set_enum(&page.combo, PROP_COMBOBOX_SELECTIONCHANGEDTRIGGER, 1);
    page.focus_text_box();
    page.type_text("Hello");
    // Set Hello as the active custom value.
    page.key(VK_ENTER);
    assert_eq!(page.item(), str_value("Hello"));
    assert_eq!(page.index(), -1);

    ComboBox::set_is_drop_down_open(&page.combo, true).expect("IsDropDownOpen");
    page.idle();
    // Arrow down through the ComboBox values, this will cause the SelectedIndex to change.
    page.key(VK_DOWN);
    page.key(VK_DOWN);
    assert_eq!(page.index(), 1);

    page.type_text("Hello");
    page.key(VK_ENTER);
    assert_eq!(page.item(), str_value("Hello"));
    assert_eq!(page.index(), -1);
}

// ---- Commit and revert in the closed box ------------------------------------------------------

#[test]
fn enter_submits_a_text_outside_the_list_once() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.focus_text_box();
    page.type_text("  sEVen up ");
    page.key(VK_ENTER);
    assert_eq!(submitted(), ["  sEVen up "], "the text as typed");
    page.assert_custom("  sEVen up ");
    assert_eq!(selection_changes(), 1);
    assert_eq!(page.box_text(), "  sEVen up ");
    assert_eq!(ComboBox::text(&page.combo), "  sEVen up ");
    assert_eq!(ComboBox::selection_box_item(&page.combo), str_value("  sEVen up "));
    assert_eq!(page.shown(), str_value("  sEVen up "));

    // The same text again changes nothing, and neither does leaving the box.
    page.key(VK_ENTER);
    page.focus_button();
    assert_eq!(submitted().len(), 1);
    assert_eq!(selection_changes(), 1);
    page.assert_custom("  sEVen up ");
}

#[test]
fn blank_text_is_not_submitted() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.focus_text_box();
    page.type_text("  ");
    page.key(VK_ENTER);
    assert!(submitted().is_empty());
    assert_eq!(page.item(), Value::Null);
    assert_eq!(page.box_text(), "", "the commit clears the box when nothing is selected");
}

#[test]
fn a_handled_text_does_not_stay_in_the_box() {
    let page = one_to_four();
    watch(&page, |_, args| args.set_handled(true));
    page.focus_text_box();
    page.type_text("Six");
    page.key(VK_ENTER);
    assert_eq!(submitted(), ["Six"]);
    assert_eq!(page.item(), Value::Null);
    assert_eq!(page.box_text(), "", "nothing is selected, so the box is empty");

    page.select(1);
    let changes = selection_changes();
    page.type_text("Six");
    page.key(VK_ENTER);
    assert_eq!(submitted(), ["Six", "Six"]);
    page.assert_selected(1);
    assert_eq!(selection_changes(), changes);
    assert_eq!(page.box_text(), "Two", "the box shows the selected item again");
    let text_box = page.text_box();
    assert_eq!(TextBox::selected_text(&text_box), "Two", "with all of it selected");
}

/// Submits "Six" with `action` in the handler.
fn submit_with(action: impl Fn(&Element, &mut ComboBoxTextSubmittedEventArgs) + 'static) -> Page {
    let page = one_to_four();
    page.focus_text_box();
    watch(&page, action);
    page.type_text("Six");
    page.key(VK_ENTER);
    assert_eq!(submitted(), ["Six"]);
    page
}

#[test]
fn a_handler_may_set_the_selected_item() {
    let page = submit_with(|combo, args| {
        let item = selector::item_values(combo)[2].clone();
        selector::set_selected_item(combo, item).expect("SelectedItem");
        args.set_handled(true);
    });
    page.assert_selected(2);
    assert_eq!(page.box_text(), "Three");
}

#[test]
fn a_handler_may_set_the_selected_index() {
    let page = submit_with(|combo, args| {
        selector::set_selected_index(combo, 3).expect("SelectedIndex");
        args.set_handled(true);
    });
    page.assert_selected(3);
    assert_eq!(page.box_text(), "Four");

    // Not handled: the text of the box is searched again, and it is the new item's now
    // (`SearchItemSourceIndex` reads `m_tpEditableTextPart`, ComboBox_Partial.cpp:4032-4038).
    SUBMITTED.with(|log| log.borrow_mut().clear());
    let page = submit_with(|combo, _| {
        selector::set_selected_index(combo, 3).expect("SelectedIndex");
    });
    page.assert_selected(3);
}

#[test]
fn a_handler_may_set_the_text() {
    let page = submit_with(|combo, _| ComboBox::set_text(combo, "two").expect("Text"));
    page.assert_selected(1);
    assert_eq!(page.item(), page.item_at(1));

    SUBMITTED.with(|log| log.borrow_mut().clear());
    let page = submit_with(|combo, _| ComboBox::set_text(combo, "Seven").expect("Text"));
    // The submitted text becomes the value (ComboBox_Partial.cpp:2525).
    page.assert_custom("Six");
    assert_eq!(page.box_text(), "Six");
}

#[test]
fn a_handler_may_replace_the_items() {
    let source = |values: &[&str]| {
        let items = ItemCollection::create();
        for value in values {
            ItemCollection::append(&items, str_value(value));
        }
        Value::Object(items)
    };
    let page = submit_with(move |combo, _| {
        ItemsControl::set_items_source(combo, source(&["Five", "Six"])).expect("ItemsSource");
    });
    page.assert_selected(1);

    SUBMITTED.with(|log| log.borrow_mut().clear());
    let page = submit_with(move |combo, _| {
        ItemsControl::set_items_source(combo, source(&["Five"])).expect("ItemsSource");
    });
    page.assert_custom("Six");

    // A new source drops the custom value (`OnItemsSourceChanged`).
    ItemsControl::set_items_source(&page.combo, source(&["Nine"])).expect("ItemsSource");
    page.idle();
    assert_eq!(page.item(), Value::Null);
}

#[test]
fn a_handler_may_remove_the_control() {
    let page = submit_with(|combo, _| {
        let panel = combo.parent().expect("panel");
        uno_element::Panel::children(&panel)
            .and_then(|children| {
                uno_element::UIElementCollection::remove_at(&children, 0).ok()
            })
            .expect("removed");
    });
    assert!(page.combo.parent().is_none());
    page.assert_custom("Six");
    page.focus_button();
    support::append_child(&page.panel, &page.combo);
    page.idle();
    page.assert_custom("Six");
    assert_eq!(submitted().len(), 1);
}

#[test]
fn a_handler_may_turn_the_editable_mode_off() {
    let page = submit_with(|combo, _| ComboBox::set_is_editable(combo, false).expect("IsEditable"));
    assert_eq!(page.item(), Value::Null);
    assert_eq!(page.index(), -1);
}

#[test]
fn a_matching_text_selects_the_item_without_an_event() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.focus_text_box();
    page.type_text("tw");
    assert_eq!(page.box_text(), "Two", "the search completes the text");
    assert_eq!(TextBox::selected_text(&page.text_box()), "o", "and selects what it added");
    assert_eq!(page.index(), -1, "typing does not select");
    page.key(VK_ENTER);
    page.assert_selected(1);
    assert_eq!(selection_changes(), 1);

    // Unchanged text raises nothing, on Enter and on leaving.
    page.key(VK_ENTER);
    page.key(VK_TAB);
    page.focus_button();
    page.focus_text_box();
    page.focus_button();
    page.assert_selected(1);
    assert_eq!(selection_changes(), 1);
    assert!(submitted().is_empty(), "{:?}", submitted());
}

#[test]
fn a_matching_text_ignores_the_case_of_all_letters() {
    let page = page(&["Zoo", "École"].map(combo_item), true);
    watch(&page, |_, _| {});
    page.focus_text_box();
    page.type_text("éc");
    page.key(VK_ENTER);
    page.assert_selected(1);
    assert!(submitted().is_empty());
}

#[test]
fn losing_focus_commits() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.focus_text_box();
    page.type_text("Six");
    page.focus_button();
    assert_eq!(submitted(), ["Six"]);
    page.assert_custom("Six");
    assert!(page.focused_is(&page.button), "the commit takes no focus");

    page.focus_text_box();
    page.type_text("Fo");
    page.focus_button();
    page.assert_selected(3);
    assert_eq!(submitted().len(), 1);
}

#[test]
fn tab_commits() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.focus_text_box();
    page.type_text("Six");
    page.key(VK_TAB);
    assert_eq!(submitted(), ["Six"]);
    page.assert_custom("Six");
    assert!(page.focused_is(&page.button), "Tab still moves the focus");
}

/// The IME's text reaches the ComboBox only as a whole: nothing between the start and the commit
/// submits a part of it.
#[test]
fn a_composition_does_not_submit_half_a_word() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    let compose = |kind, text| {
        let event = InputEvent::new(kind, TS).with_text(text);
        window_input(&page.root.content_root(), &event).expect("composition");
        page.idle();
    };
    page.focus_text_box();
    compose(InputKind::CompositionStart, "");
    compose(InputKind::CompositionUpdate, "Si");
    page.key(VK_PROCESSKEY);
    assert_eq!(TextBox::composition_text(&page.text_box()), "Si");
    assert_eq!(page.box_text(), "");
    page.focus_button();
    assert!(submitted().is_empty());
    assert_eq!(page.index(), -1);
    assert_eq!(page.item(), Value::Null);

    page.focus_text_box();
    compose(InputKind::CompositionUpdate, "Si");
    compose(InputKind::CompositionCommit, "Six");
    assert!(submitted().is_empty());
    page.key(VK_ENTER);
    assert_eq!(submitted(), ["Six"]);
    page.assert_custom("Six");
}

#[test]
fn escape_goes_back_to_the_last_value() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.focus_text_box();
    page.type_text("tw");
    page.key(VK_ENTER);

    page.retype("Six");
    page.key(VK_ESCAPE);
    page.assert_selected(1);
    assert_eq!(page.box_text(), "Two");
    assert!(submitted().is_empty());

    page.retype("Six");
    page.key(VK_ENTER);
    page.retype("Seven");
    page.key(VK_ESCAPE);
    page.assert_custom("Six");
    assert_eq!(page.box_text(), "Six");
    assert_eq!(submitted(), ["Six"]);

    // With the trigger Always the search already selected an item; Escape undoes that too.
    page.retype("Tw");
    page.key(VK_ENTER);
    support::set_enum(&page.combo, PROP_COMBOBOX_SELECTIONCHANGEDTRIGGER, 1);
    page.retype("Fo");
    page.assert_selected(3);
    page.key(VK_ESCAPE);
    page.assert_selected(1);
    assert_eq!(page.box_text(), "Two");
}

#[test]
fn a_deleted_completion_stays_deleted() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.focus_text_box();
    page.type_text("Th");
    assert_eq!(page.box_text(), "Three");
    page.key(VK_DELETE);
    assert_eq!(page.box_text(), "Th");
    page.key(VK_ENTER);
    assert_eq!(submitted(), ["Th"]);
    page.assert_custom("Th");

    page.retype("Th");
    page.key(VK_BACK);
    assert_eq!(page.box_text(), "Th", "Backspace is not completed again");
    page.key(VK_BACK);
    page.key(VK_ENTER);
    assert_eq!(submitted(), ["Th", "T"]);
}

#[test]
fn a_custom_value_survives_changes_of_the_items() {
    let page = one_to_four();
    page.focus_text_box();
    page.type_text("Six");
    page.key(VK_ENTER);
    let items = ItemsControl::items(&page.combo);
    ItemCollection::append(&items, combo_item("Five"));
    page.idle();
    page.assert_custom("Six");
    page.select(4);
    page.assert_selected(4);
}

#[test]
fn turning_the_editable_mode_off_keeps_a_selected_item() {
    let page = one_to_four();
    page.focus_text_box();
    page.type_text("Tw");
    page.key(VK_ENTER);
    ComboBox::set_is_editable(&page.combo, false).expect("IsEditable");
    page.idle();
    page.assert_selected(1);
}

#[test]
fn a_new_template_drops_the_custom_value() {
    // `OnApplyTemplate` runs `DisableEditableMode` for the old parts (ComboBox_Partial.cpp:177-183).
    let page = one_to_four();
    page.focus_text_box();
    page.type_text("Six");
    page.key(VK_ENTER);
    page.assert_custom("Six");
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_COMBOBOX), TemplateFactory::new(combo_template));
    Control::set_template(&page.combo, Some(&template)).expect("template");
    page.idle();
    assert_eq!(page.item(), Value::Null);
}

#[test]
fn the_context_menu_of_the_text_box_commits_like_any_loss_of_focus() {
    // `HasFocus` does not find the ComboBox from inside a flyout (ComboBox_Partial.cpp:2203,
    // 4551-4631), so `OnLostFocus` commits (:2393-2396).
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.focus_text_box();
    page.type_text("Six");
    page.key_with(VK_F10, uno_element::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT);
    assert!(!page.focused_is(&page.text_box()), "the menu has the focus");
    assert_eq!(page.box_text(), "Six", "the typed text is not lost");
    assert_eq!(submitted(), ["Six"]);
    page.assert_custom("Six");
    page.key(VK_ESCAPE);
    assert!(page.focused_is(&page.text_box()), "the focus is back");
    page.assert_custom("Six");
    assert_eq!(submitted().len(), 1);
}

#[test]
fn only_an_editable_combo_box_takes_a_value_outside_its_items() {
    let combo = page(&["One", "Two"].map(str_value), false).combo;
    let list_view = ListView::create();
    let list_box = ListBox::create();
    for list in [&list_view, &list_box] {
        ItemCollection::append(&ItemsControl::items(list), str_value("One"));
        ItemCollection::append(&ItemsControl::items(list), str_value("Two"));
    }
    for control in [&combo, &list_view, &list_box] {
        selector::set_selected_index(control, 1).expect("SelectedIndex");
        selector::set_selected_item(control, str_value("Six")).expect("SelectedItem");
        assert_eq!(selector::selected_item(control), str_value("Two"));
        assert_eq!(selector::selected_index(control), 1);
    }
}


// ---- ComboBoxIntegrationTests.cs: the open list -----------------------------------------------

#[test]
fn can_raise_text_submitted_event_combo_box_opened() {
    can_raise_text_submitted_event_combo_box(true, false, false);
}

/// `ValidateEditableModeSearchAndSelection(open)`.
fn validate_editable_mode_search_and_selection(open: bool) {
    let page = one_to_four();
    page.focus_text_box();
    if open {
        page.open();
    }
    page.type_text("Th");
    page.key(VK_ENTER);
    page.assert_selected(2);
}

#[test]
fn validate_editable_mode_search_and_selection_combo_box_closed() {
    validate_editable_mode_search_and_selection(false);
}

#[test]
fn validate_editable_mode_search_and_selection_combo_box_opened() {
    validate_editable_mode_search_and_selection(true);
}

#[test]
fn validate_editable_mode_game_pad_interaction() {
    let page = one_to_four();
    let text_box = page.text_box();
    // Focus in an editable ComboBox moves to the text box. GamepadB returns it to the ComboBox.
    assert!(UIElement::focus(&page.combo, FocusState::Programmatic));
    page.idle();
    page.key(VK_GAMEPAD_B);
    assert!(page.focused_is(&page.combo));
    page.key(VK_GAMEPAD_A);
    assert!(ComboBox::is_drop_down_open(&page.combo));
    let container = |index| ItemsControl::container_from_index(&page.combo, index).expect("container");

    page.key(VK_GAMEPAD_DPAD_DOWN);
    assert_eq!(UIElement::focus_state(&container(0)), FocusState::Keyboard);
    page.key(VK_GAMEPAD_DPAD_UP);
    // The focus returns to the text box after moving up beyond the first item.
    assert_eq!(UIElement::focus_state(&text_box), FocusState::Keyboard);
    page.key(VK_GAMEPAD_DPAD_DOWN);
    assert_eq!(UIElement::focus_state(&container(1)), FocusState::Keyboard);
    page.key(VK_GAMEPAD_A);
    assert_eq!(page.index(), 1);
}

#[test]
fn validate_restore_on_cancel_index_reset_on_close() {
    let items: Vec<Value> = (0..5).map(|index| combo_item(&format!("ComboBox Item {index}"))).collect();
    let page = page(&items, false);
    page.select(0);
    assert!(UIElement::focus(&page.combo, FocusState::Keyboard));
    page.idle();
    page.key(VK_SPACE);
    assert!(ComboBox::is_drop_down_open(&page.combo));
    page.key(VK_DOWN);
    page.key(VK_SPACE);
    assert!(!ComboBox::is_drop_down_open(&page.combo));
    page.assert_selected(1);

    page.key(VK_SPACE);
    assert!(ComboBox::is_drop_down_open(&page.combo));
    page.key(VK_ESCAPE);
    assert!(!ComboBox::is_drop_down_open(&page.combo));
    page.assert_selected(1);
}

#[test]
fn can_set_combo_box_text_on_non_editable_mode() {
    let page = page_with(&["item one", "item two"].map(combo_item), false, |combo| {
        ComboBox::set_text(combo, "Test").expect("Text");
    });
    page.idle();
    ComboBox::set_is_editable(&page.combo, true).expect("IsEditable");
    page.idle();
    assert_eq!(page.box_text(), "Test");
}

// ---- Commit and revert with the open list -----------------------------------------------------

/// A page whose list is open, with "Six" typed over the selected "Two".
fn six_typed_in_the_open_list() -> Page {
    let page = one_to_four();
    page.focus_text_box();
    page.type_text("Tw");
    page.key(VK_ENTER);
    page.assert_selected(1);
    watch(&page, |_, _| {});
    page.open();
    page.retype("Six");
    page
}

#[test]
fn enter_in_the_open_list_commits_once_and_closes() {
    let page = six_typed_in_the_open_list();
    page.key(VK_ENTER);
    assert!(!ComboBox::is_drop_down_open(&page.combo));
    assert_eq!((submitted().len(), selection_changes(), closes()), (1, 1, 1));
    page.assert_custom("Six");
    assert_eq!(page.shown(), str_value("Six"));
    page.focus_button();
    assert_eq!((submitted().len(), selection_changes(), closes()), (1, 1, 1));
}

#[test]
fn escape_in_the_open_list_closes_and_reverts() {
    let page = six_typed_in_the_open_list();
    page.key(VK_ESCAPE);
    assert!(!ComboBox::is_drop_down_open(&page.combo));
    assert_eq!((submitted().len(), selection_changes(), closes()), (0, 0, 1));
    page.assert_selected(1);
    assert_eq!(page.box_text(), "Two");

    // A custom value comes back too, also after the arrow keys selected an item.
    page.retype("Six");
    page.key(VK_ENTER);
    support::set_enum(&page.combo, PROP_COMBOBOX_SELECTIONCHANGEDTRIGGER, 1);
    page.open();
    page.key(VK_DOWN);
    page.assert_selected(0);
    page.key(VK_ESCAPE);
    page.assert_custom("Six");
    assert_eq!(page.box_text(), "Six");
}

#[test]
fn tab_in_the_open_list_commits_and_closes() {
    let page = six_typed_in_the_open_list();
    page.key(VK_TAB);
    assert!(!ComboBox::is_drop_down_open(&page.combo));
    assert_eq!((submitted().len(), closes()), (1, 1));
    page.assert_custom("Six");
}

#[test]
fn a_press_outside_the_open_list_reverts() {
    // `OnElementOutsidePopupPointerPressed` cancels (ComboBox_Partial.cpp:3738-3742).
    let page = six_typed_in_the_open_list();
    page.tap(300.0, 300.0);
    assert!(!ComboBox::is_drop_down_open(&page.combo));
    assert_eq!((submitted().len(), selection_changes(), closes()), (0, 0, 1));
    page.assert_selected(1);
    assert_eq!(page.box_text(), "Two");
}

#[test]
fn a_press_outside_a_list_that_is_not_editable_restores_the_selection() {
    let page = page(&["One", "Two", "Three"].map(combo_item), false);
    support::set_enum(&page.combo, PROP_COMBOBOX_SELECTIONCHANGEDTRIGGER, 1);
    page.select(1);
    assert!(UIElement::focus(&page.combo, FocusState::Keyboard));
    page.open();
    page.key(VK_DOWN);
    page.assert_selected(2);
    page.tap(300.0, 300.0);
    assert!(!ComboBox::is_drop_down_open(&page.combo));
    page.assert_selected(1);
}

#[test]
fn a_list_closed_by_the_app_or_the_window_commits() {
    // `OnPopupClosed` and `put_IsDropDownOpen(false)` do not cancel (ComboBox_Partial.cpp:3748-3764).
    let page = six_typed_in_the_open_list();
    ComboBox::set_is_drop_down_open(&page.combo, false).expect("IsDropDownOpen");
    page.idle();
    assert_eq!((submitted().len(), selection_changes(), closes()), (1, 1, 1));
    page.assert_custom("Six");

    page.open();
    page.retype("Seven");
    let resize = InputEvent::new(InputKind::Resize, TS).with_size(500.0, 400.0);
    window_input(&page.root.content_root(), &resize).expect("resize");
    page.idle();
    assert!(!ComboBox::is_drop_down_open(&page.combo));
    assert_eq!((submitted().len(), closes()), (2, 2));
    page.assert_custom("Seven");
}

#[test]
fn losing_focus_with_the_open_list_reverts() {
    // `FocusChanged` cancels (ComboBox_Partial.cpp:2192-2196).
    let page = six_typed_in_the_open_list();
    page.focus_button();
    assert!(!ComboBox::is_drop_down_open(&page.combo));
    assert_eq!((submitted().len(), selection_changes(), closes()), (0, 0, 1));
    page.assert_selected(1);
    assert_eq!(page.box_text(), "Two");
    assert!(page.focused_is(&page.button));
}

#[test]
fn a_press_in_the_text_box_keeps_the_typed_text() {
    // WinUI lets the press through and the list stays open. Here the list closes, but the edit
    // goes on.
    let page = six_typed_in_the_open_list();
    page.tap(50.0, 20.0);
    assert!(!page.is_open());
    assert!(submitted().is_empty());
    assert_eq!(page.box_text(), "Six");
    page.assert_selected(1);
    page.key(VK_ENTER);
    assert_eq!(submitted(), ["Six"]);
    page.assert_custom("Six");
}

#[test]
fn a_click_on_an_item_raises_no_text_submitted() {
    let page = six_typed_in_the_open_list();
    page.tap(50.0, 90.0);
    assert!(!ComboBox::is_drop_down_open(&page.combo));
    page.assert_selected(2);
    assert_eq!(page.box_text(), "Three");
    assert_eq!((submitted().len(), selection_changes(), closes()), (0, 1, 1));

    // The item that is selected already.
    page.open();
    page.retype("Six");
    page.tap(50.0, 90.0);
    page.assert_selected(2);
    assert_eq!(page.box_text(), "Three");
    assert_eq!((submitted().len(), selection_changes(), closes()), (0, 1, 2));
}

#[test]
fn the_arrow_keys_put_the_item_in_the_text_box() {
    let page = six_typed_in_the_open_list();
    page.key(VK_DOWN);
    assert_eq!(page.box_text(), "One", "nothing matched, so Down starts at the first item");
    page.key(VK_DOWN);
    page.key(VK_DOWN);
    assert_eq!(page.box_text(), "Three");
    assert_eq!(TextBox::selected_text(&page.text_box()), "Three");
    page.assert_selected(1);
    page.key(VK_ENTER);
    page.assert_selected(2);
    assert_eq!((submitted().len(), selection_changes(), closes()), (0, 1, 1));
}

#[test]
fn a_handler_may_open_the_list_again() {
    let page = six_typed_in_the_open_list();
    ACTION.with(|slot| {
        *slot.borrow_mut() = Some(Rc::new(|combo, _| {
            ComboBox::set_is_drop_down_open(combo, true).expect("IsDropDownOpen");
        }));
    });
    page.key(VK_ENTER);
    assert_eq!(submitted(), ["Six"]);
    page.assert_custom("Six");
    let popup = Control::get_template_child(&page.combo, "Popup").expect("Popup");
    assert_eq!(ComboBox::is_drop_down_open(&page.combo), Popup::is_open(&popup), "one state");
    page.key(VK_ESCAPE);
    assert!(!ComboBox::is_drop_down_open(&page.combo));
    assert!(!Popup::is_open(&popup));
}

/// The handlers stop here, because a loop that has no end hangs the test run.
const TOO_MANY: usize = 20;

thread_local! {
    /// "Opened" and "Closed", in order.
    static LIST_EVENTS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    /// Whether `DropDownOpened` closes the list.
    static CLOSES_IT: Cell<bool> = const { Cell::new(false) };
    /// The last ExpandCollapseState that the automation clients heard.
    static HEARD_STATE: RefCell<Value> = const { RefCell::new(Value::Null) };
}

extern "C" fn close_the_list(_ctx: *mut c_void, combo: &DependencyObject, _args: &mut RoutedEventArgs) {
    LIST_EVENTS.with_borrow_mut(|log| log.push("Opened"));
    if CLOSES_IT.get() && LIST_EVENTS.with_borrow(Vec::len) < TOO_MANY {
        ComboBox::set_is_drop_down_open(combo, false).expect("IsDropDownOpen");
    }
}

extern "C" fn open_the_list(_ctx: *mut c_void, combo: &DependencyObject, _args: &mut RoutedEventArgs) {
    LIST_EVENTS.with_borrow_mut(|log| log.push("Closed"));
    if LIST_EVENTS.with_borrow(Vec::len) < TOO_MANY {
        ComboBox::set_is_drop_down_open(combo, true).expect("IsDropDownOpen");
    }
}

fn hear_state(_ctx: usize, _peer: &Element, property: AutomationPropertyId, _old: &Value, new: &Value) {
    if property == automation_property::EXPAND_COLLAPSE_STATE {
        HEARD_STATE.replace(new.clone());
    }
}

static STATE_SINK: AutomationEventSinkFns = AutomationEventSinkFns {
    listener_exists: |_, event| event == EVENT_PROPERTY_CHANGED,
    on_event: |_, _, _| {},
    on_property_changed: hear_state,
    on_structure_changed: |_, _, _, _| {},
    on_invalidate_peer: |_, _| {},
};

/// How the list is closed.
#[derive(Clone, Copy, Debug)]
enum Close {
    Property,
    Escape,
    PressOutside,
    Popup,
}

const EVERY_CLOSE: [Close; 4] = [Close::Property, Close::Escape, Close::PressOutside, Close::Popup];

impl Page {
    fn popup(&self) -> Element {
        Control::get_template_child(&self.combo, "Popup").expect("Popup")
    }

    fn close(&self, way: Close) {
        match way {
            Close::Property => ComboBox::set_is_drop_down_open(&self.combo, false).expect("IsDropDownOpen"),
            Close::Escape => self.key(VK_ESCAPE),
            Close::PressOutside => self.click((390.0, 390.0)),
            Close::Popup => Popup::set_is_open(&self.popup(), false).expect("IsOpen"),
        }
    }

    /// The property, the popup and the automation event say the same.
    #[track_caller]
    fn assert_list(&self, open: bool, case: &str) {
        self.idle();
        assert_eq!(self.is_open(), open, "{case}: IsDropDownOpen");
        assert_eq!(Popup::is_open(&self.popup()), open, "{case}: the popup");
        assert_eq!(HEARD_STATE.with_borrow(Value::clone), Value::Enum(open.into()), "{case}: the automation event");
        let item = ItemsControl::container_from_index(&self.combo, 1);
        assert!(!open || item.is_some_and(|item| uno_element::is_live(&item)), "{case}: the items are live");
    }
}

/// A page with an open list whose handlers act from now on.
fn page_whose_list_opens_again(editable: bool, closes_it: bool) -> Page {
    let page = page(&["One", "Two", "Three", "Four"].map(combo_item), editable);
    page.select(1);
    page.open();
    for (event, handler) in [
        (EVENT_COMBOBOX_DROPDOWNOPENED, close_the_list as uno_props::events::RoutedEventHandlerFn),
        (EVENT_COMBOBOX_DROPDOWNCLOSED, open_the_list),
    ] {
        add_handler_record(&page.combo, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    CLOSES_IT.set(closes_it);
    LIST_EVENTS.take();
    page
}

/// `DropDownClosed` opens the list and `DropDownOpened` closes it. Such a pair would never end.
#[test]
fn handlers_that_open_and_close_the_list_in_turn_leave_it_closed() {
    let sink = register_automation_event_sink(&STATE_SINK, 0);
    for editable in [false, true] {
        for way in EVERY_CLOSE {
            let case = format!("editable: {editable}, {way:?}");
            let page = page_whose_list_opens_again(editable, true);
            page.close(way);
            assert_eq!(LIST_EVENTS.take(), ["Closed", "Opened", "Closed"], "{case}");
            page.assert_list(false, &case);

            // Opening it is a change of its own.
            ComboBox::set_is_drop_down_open(&page.combo, true).expect("IsDropDownOpen");
            assert_eq!(LIST_EVENTS.take(), ["Opened", "Closed", "Opened", "Closed"], "{case}, opened");
            page.assert_list(false, &format!("{case}, opened"));
        }
    }
    unregister_automation_event_sink(sink);
}

/// `DropDownClosed` alone opens the list each time, and the list can be used as before.
#[test]
fn a_handler_may_open_the_list_after_each_close() {
    let sink = register_automation_event_sink(&STATE_SINK, 0);
    for editable in [false, true] {
        for way in EVERY_CLOSE {
            let page = page_whose_list_opens_again(editable, false);
            for close in 1..=3 {
                let case = format!("editable: {editable}, {way:?}, close {close}");
                page.close(way);
                assert_eq!(LIST_EVENTS.take(), ["Closed", "Opened"], "{case}");
                page.assert_list(true, &case);
                let focused = if editable {
                    page.text_box()
                } else {
                    ItemsControl::container_from_index(&page.combo, 1).expect("the selected item")
                };
                assert!(page.focused_is(&focused), "{case}: the focus");
            }
            // Its Unloaded closes the list, and the handler opens it again. Later that would be in
            // the window of the next page.
            page.root.content_root().set_root_visual(None).expect("the page leaves");
            support::drain_posted_work();
        }
    }
    unregister_automation_event_sink(sink);
}

#[test]
fn an_edit_without_a_character_is_not_lost() {
    // Paste, Cut and an IME change the text without a character event.
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.focus_text_box();
    page.type_text("Tw");
    TextBox::set_text(&page.text_box(), "Six").expect("Text");
    page.key(VK_ENTER);
    assert_eq!(submitted(), ["Six"]);
    page.assert_custom("Six");

    TextBox::set_text(&page.text_box(), "four").expect("Text");
    page.key(VK_ENTER);
    page.assert_selected(3);
    assert_eq!(submitted().len(), 1);
}

#[test]
fn home_at_the_start_of_the_text_keeps_the_edit() {
    for open in [false, true] {
        let page = one_to_four();
        page.focus_text_box();
        if open {
            page.open();
        }
        page.type_text("Six");
        page.key(VK_HOME);
        page.key(VK_HOME);
        assert_eq!(page.box_text(), "Six");
        assert_eq!(page.index(), -1);
    }
}

extern "C" fn handle_event(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    args.set_handled(true);
}

#[test]
fn an_enter_that_the_app_handles_in_the_preview_commits_nothing() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    add_handler_record(
        &page.panel,
        EventIndex(uno_meta::tables::EVENT_UIELEMENT_PREVIEWKEYDOWN),
        handle_event,
        std::ptr::null_mut(),
        None,
        false,
    );
    page.focus_text_box();
    page.type_text("Six");
    page.key(VK_ENTER);
    assert!(submitted().is_empty());
    assert_eq!(page.item(), Value::Null);
}

#[test]
fn the_display_member_path_gives_the_text_of_an_item() {
    // `TryGetStringValue` reads the item through `DisplayMemberPath`.
    let items = ["Ann", "Bob"].map(|name| {
        let item = Border::create();
        item.set_value(PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_TAG), str_value(name)).expect("Tag");
        Value::Object(item)
    });
    let page = page_with(&items, true, |combo| {
        ItemsControl::set_display_member_path(combo, "Tag").expect("DisplayMemberPath");
    });
    watch(&page, |_, _| {});
    page.focus_text_box();
    page.type_text("bo");
    assert_eq!(page.box_text(), "Bob");
    page.key(VK_ENTER);
    page.assert_selected(1);
    page.focus_button();
    page.assert_selected(1);
    assert_eq!(page.box_text(), "Bob");
    assert_eq!(ComboBox::text(&page.combo), "Bob");
    assert!(submitted().is_empty());
}

#[test]
fn a_committed_item_shows_its_own_content() {
    let picture = Border::create();
    let item = ComboBoxItem::create();
    ContentControl::set_content(&item, Value::Object(picture.clone())).expect("Content");
    let page = page(&[combo_item("One"), Value::Object(item)], true);
    page.focus_text_box();
    page.type_text("On");
    page.key(VK_ENTER);
    assert_eq!(page.shown(), str_value("One"));
    page.select(1);
    assert_eq!(page.shown(), Value::Object(picture));
    assert_eq!(page.box_text(), "");
}

// ---- The arrow (DropDownOverlay) ----------------------------------------------------------------

/// `PerformPointerUpAction` (ComboBox_Partial.cpp:3524-3555). The press closes the open list
/// already, because the popup of the port is light dismiss.
#[test]
fn a_click_on_the_arrow_opens_and_closes_the_list() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.mouse(InputKind::PointerMove, ARROW);
    for open in [true, false, true, false] {
        page.click(ARROW);
        assert_eq!(page.is_open(), open);
    }
    assert_eq!((submitted().len(), selection_changes(), closes()), (0, 0, 2));
    assert!(page.focused_is(&page.text_box()), "the text box has the focus");
}

#[test]
fn a_mouse_alone_can_choose_an_item() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.tap(ARROW.0, ARROW.1);
    assert!(page.is_open());
    page.tap(50.0, 90.0);
    assert!(!page.is_open());
    page.assert_selected(2);
    assert_eq!(page.box_text(), "Three");
    assert!(submitted().is_empty());
}

#[test]
fn a_click_beside_the_arrow_does_not_open_the_list() {
    let page = one_to_four();
    page.tap(50.0, 20.0);
    assert!(!page.is_open());
    assert!(page.focused_is(&page.text_box()));
    page.tap(50.0, 20.0);
    assert!(!page.is_open(), "in the text box that shows now");
}

#[test]
fn a_click_anywhere_opens_a_list_that_is_not_editable() {
    for at in [(50.0, 20.0), ARROW] {
        let page = page(&["One", "Two"].map(combo_item), false);
        page.tap(at.0, at.1);
        assert!(page.is_open());
    }
}

/// `put_IsDropDownOpen(false)` of the arrow does not cancel (ComboBox_Partial.cpp:3551).
#[test]
fn closing_with_the_arrow_commits_the_typed_text() {
    for moved in [false, true] {
        SUBMITTED.with(|log| log.borrow_mut().clear());
        let page = one_to_four();
        watch(&page, |_, _| {});
        let closed = closes();
        page.mouse(InputKind::PointerMove, ARROW);
        page.click(ARROW);
        page.retype("Six");
        assert!(page.is_open());
        if moved {
            page.mouse(InputKind::PointerMove, (ARROW.0 + 1.0, ARROW.1));
        }
        page.click(ARROW);
        assert!(!page.is_open());
        assert_eq!((submitted().len(), closes() - closed), (1, 1));
        page.assert_custom("Six");
        assert_eq!(page.box_text(), "Six");
    }
}

#[test]
fn opening_with_the_arrow_keeps_the_typed_text() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.focus_text_box();
    page.type_text("Six");
    page.tap(ARROW.0, ARROW.1);
    assert!(page.is_open());
    assert_eq!(page.box_text(), "Six");
    assert!(submitted().is_empty());
    page.key(VK_ENTER);
    page.assert_custom("Six");
}

/// The press closed the list and the release is not on the arrow: the next click opens again.
#[test]
fn a_release_beside_the_arrow_does_not_change_the_next_click() {
    let page = one_to_four();
    page.tap(ARROW.0, ARROW.1);
    page.mouse(InputKind::PointerDown, ARROW);
    page.idle();
    assert!(!page.is_open());
    page.mouse(InputKind::PointerMove, (300.0, 300.0));
    page.mouse(InputKind::PointerUp, (300.0, 300.0));
    page.idle();
    page.tap(ARROW.0, ARROW.1);
    assert!(page.is_open());
}

/// The same with a release in the text box, which stays inside the control.
#[test]
fn a_release_in_the_text_box_does_not_change_the_next_click() {
    let page = one_to_four();
    page.tap(ARROW.0, ARROW.1);
    page.mouse(InputKind::PointerDown, ARROW);
    page.idle();
    assert!(!page.is_open());
    page.mouse(InputKind::PointerMove, (50.0, 20.0));
    page.mouse(InputKind::PointerUp, (50.0, 20.0));
    page.idle();
    page.tap(ARROW.0, ARROW.1);
    assert!(page.is_open());
}

#[test]
fn a_right_click_on_the_arrow_does_not_change_the_next_click() {
    let page = one_to_four();
    page.tap(ARROW.0, ARROW.1);
    let flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    for (kind, button) in [
        (InputKind::PointerDown, UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON),
        (InputKind::PointerUp, 0),
    ] {
        let event = support::pointer_event(kind, 1, PointerDeviceKind::Mouse, ARROW.0, ARROW.1, TS)
            .with_flags(flags | button);
        window_input(&page.root.content_root(), &event).expect("pointer");
        page.idle();
    }
    assert!(!page.is_open(), "the press dismissed the list");
    page.click(ARROW);
    assert!(page.is_open());
}

/// As `a_press_in_the_text_box_keeps_the_typed_text`, with the mouse at rest since the last close.
#[test]
fn a_press_in_the_text_box_without_a_move_keeps_the_typed_text() {
    let page = one_to_four();
    watch(&page, |_, _| {});
    page.tap(50.0, 20.0);
    page.open();
    page.key(VK_ESCAPE);
    page.open();
    page.retype("Six");
    page.click((50.0, 20.0));
    assert!(!page.is_open());
    assert_eq!(page.box_text(), "Six");
    assert!(submitted().is_empty());
}

/// `OnDropDownOverlayPointerEntered`/`Exited` and `ChangeVisualState` (ComboBox_Partial.cpp:3616-3632,
/// 832-850), and the reset when the list closes (:1801).
#[test]
fn the_pointer_over_the_arrow_shows_its_state() {
    let page = one_to_four();
    assert_eq!(page.mode_state(), "TextBoxUnfocused");
    page.mouse(InputKind::PointerMove, ARROW);
    assert_eq!(page.mode_state(), "TextBoxOverlayPointerOver");
    page.mouse(InputKind::PointerDown, ARROW);
    assert_eq!(page.mode_state(), "TextBoxOverlayPressed");
    page.mouse(InputKind::PointerUp, ARROW);
    page.idle();
    assert_eq!(page.mode_state(), "TextBoxFocusedOverlayPointerOver");
    page.mouse(InputKind::PointerMove, (50.0, 20.0));
    assert_eq!(page.mode_state(), "TextBoxFocused");
    page.mouse(InputKind::PointerMove, ARROW);
    page.click(ARROW);
    assert_eq!(page.mode_state(), "TextBoxFocused", "closing the list resets the state");
    page.mouse(InputKind::PointerMove, (50.0, 20.0));
    page.mouse(InputKind::PointerMove, ARROW);
    assert_eq!(page.mode_state(), "TextBoxFocusedOverlayPointerOver");

    // `ClearStateFlags` (:1600-1610).
    for (property, off, on) in [
        (PROP_CONTROL_ISENABLED, Value::Bool(false), Value::Bool(true)),
        (PROP_UIELEMENT_VISIBILITY, Value::Enum(1), Value::Enum(0)),
    ] {
        page.mouse(InputKind::PointerMove, ARROW);
        assert!(page.mode_state().contains("Overlay"));
        page.combo.set_value(PropertyIndex(property), off).expect("off");
        page.mouse(InputKind::PointerMove, (300.0, 300.0));
        page.combo.set_value(PropertyIndex(property), on).expect("on");
        page.idle();
        assert!(!page.mode_state().contains("Overlay"), "{}", page.mode_state());
    }
}

#[test]
fn a_combo_box_that_is_disabled_or_collapsed_with_the_open_list_commits() {
    for (property, off) in [
        (PROP_CONTROL_ISENABLED, Value::Bool(false)),
        (PROP_UIELEMENT_VISIBILITY, Value::Enum(1)),
    ] {
        let page = six_typed_in_the_open_list();
        page.combo.set_value(PropertyIndex(property), off).expect("off");
        page.idle();
        assert!(!page.is_open());
        page.assert_custom("Six");
    }
}

/// A completion writes the text from code, which clears the history (D6 of 261228-g44).
#[test]
fn typed_text_can_be_undone_until_a_completion() {
    let page = one_to_four();
    page.focus_text_box();
    page.type_text("Zebra");
    TextBox::undo(&page.text_box());
    page.idle();
    assert_eq!(page.box_text(), "");
    assert_eq!(ComboBox::text(&page.combo), "");
    TextBox::redo(&page.text_box());
    page.idle();
    assert_eq!(page.box_text(), "Zebra");
    page.retype("Tw");
    assert_eq!(page.box_text(), "Two");
    assert!(!TextBox::can_undo(&page.text_box()));
}
