//! An edit that is not committed yet is not lost when its page leaves the live tree (CTRL-02,
//! TREE-03): the number typed into a NumberBox and the text typed into an editable ComboBox.
//!
//! WinUI commits both in the LostFocus of the control that leaves (Control.cpp:372-396,
//! eventmgr.cpp:1083-1107, NumberBox.cpp `OnNumberBoxLostFocus`, ComboBox_Partial.cpp:2384-2395).
//! The port drops that event for an element outside the live tree and commits while it leaves
//! (`tracking/deviations/09-26-binding-lost-focus.md`).

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_binding::{
    BindableObject, Binding, BindingMode, ExternalObjectReference, PropertyChangeFn,
    RelativeSource, RelativeSourceMode, SourceError, UpdateSourceTrigger, set_binding,
};
use uno_dispatch::DispatcherQueue;
use uno_element::dropdowns::combo_box::ComboBox;
use uno_element::dropdowns::combo_box_event_args::ComboBoxTextSubmittedEventArgs;
use uno_element::layout_controls::split_view::SplitView;
use uno_element::repeater::{ItemsRepeater, ItemsRepeaterElementClearingEventArgs, ItemsSourceView, StackLayout};
use uno_element::selectors::selector;
use uno_element::text_editing::number_box::{
    NumberBoxValueChangedEventArgs, VALIDATION_MODE_DISABLED,
};
use uno_element::text_editing::number_box_parser::NumberBoxFormatter;
use uno_element::text_editing::{NumberBox, TextBox};
use uno_element::{
    AddDeleteThemeTransition, Border, Button, CollectionError, ContentControl, ContentPresenter, ContentRoot, Control, ControlTemplate, DataTemplate,
    EventIndex, Flyout, FlyoutBase, FlyoutBaseClosingEventArgs, FlyoutShowOptions, FocusState,
    Frame, Grid, ItemCollection, ItemsControl, ItemsPanelTemplate, ItemsPresenter, Page, Panel, Popup, RoutedEventArgs,
    StackPanel, TemplateContext, TemplateFactory, TransitionCollection, TransitionTarget, UIElement, UIElementCollection,
    UserControl, Viewbox, VisualTreeHelper, is_live,
    window_input,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_host::input_event::{InputEvent, InputKind};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_COMBOBOX_TEXTSUBMITTED, EVENT_ITEMSREPEATER_ELEMENTCLEARING, EVENT_NUMBERBOX_VALUECHANGED, EVENT_POPUP_CLOSED, EVENT_POPUP_OPENED,
    PROP_BORDER_CHILD, PROP_COMBOBOX_TEXT, PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTPRESENTER_CONTENT, PROP_FLYOUT_CONTENT,
    PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_NUMBERBOX_VALIDATIONMODE, PROP_NUMBERBOX_VALUE, PROP_PANEL_BACKGROUND,
    PROP_PANEL_CHILDRENTRANSITIONS, PROP_POPUP_CHILD, PROP_SPLITVIEW_CONTENT, PROP_SPLITVIEW_PANE,
    PROP_USERCONTROL_CONTENT, PROP_VIEWBOX_CHILD,
    PROP_SELECTOR_SELECTEDITEM, PROP_SOLIDCOLORBRUSH_COLOR, PROP_TEXTBOX_TEXT, TYPE_COMBOBOX, TYPE_NUMBERBOX, TYPE_PAGE,
};
use uno_props::events::add_handler_record;
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, PointF, SizeF};

type Element = Strong<DependencyObject>;

const VK_ENTER: u32 = 13;
const VK_ESCAPE: u32 = 27;
const VK_DOWN: u32 = 40;

extern "C" fn noop(_: *mut c_void) {}

// ---- A window with a page -----------------------------------------------------------------------

/// A window of `[first, page [before, editor], other]`.
struct Window {
    root: Option<Rc<ContentRoot>>,
    queue: DispatcherQueue,
    panel: Element,
    page: Element,
    before: Element,
    editor: Element,
    other: Element,
}

fn window(editor: &Element) -> Window {
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    support::install_committed_fonts();
    let (panel, page) = (StackPanel::create(), StackPanel::create());
    let (first, before, other) = (Button::create(), Button::create(), Button::create());
    for child in [&first, &page, &other] {
        support::append_child(&panel, child);
    }
    for child in [&before, editor] {
        support::append_child(&page, child);
    }
    let root = ContentRoot::new();
    root.set_size(SizeF { width: 400.0, height: 400.0 });
    root.set_root_visual(Some(panel.clone())).expect("root visual");
    let window = Window { root: Some(Rc::new(root)), queue, panel, page, before, editor: editor.clone(), other };
    window.idle();
    window
}

impl Drop for Window {
    /// Raises what the closing window queued. The next window of the thread has another queue.
    fn drop(&mut self) {
        self.root = None;
        let _ = self.queue.pump(0);
    }
}

/// How the page goes away.
#[derive(Clone, Copy, Debug)]
enum Leave {
    PageRemoved,
    EditorRemoved,
    PanelCleared,
    RootRemoved,
    RootReplaced,
    RootDropped,
}

const EVERY_WAY: [Leave; 6] = [
    Leave::PageRemoved,
    Leave::EditorRemoved,
    Leave::PanelCleared,
    Leave::RootRemoved,
    Leave::RootReplaced,
    Leave::RootDropped,
];

fn remove(panel: &DependencyObject, child: &Element) {
    let children = Panel::children(panel).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(child.clone())), "a child");
}

fn has_child(panel: &DependencyObject, child: &Element) -> bool {
    let children = Panel::children(panel).expect("children");
    UIElementCollection::index_of(&children, &Value::Object(child.clone())) >= 0
}

impl Window {
    fn root(&self) -> &ContentRoot {
        self.root.as_ref().expect("the window is open")
    }

    fn pass(&self) {
        self.queue.pump(0).expect("a dispatcher pass");
    }

    fn idle(&self) {
        for _ in 0..3 {
            if let Some(root) = &self.root {
                uno_element::update_layout(root).expect("layout");
            }
            self.pass();
        }
    }

    /// Runs no dispatcher pass.
    fn leave(&mut self, way: Leave) {
        match way {
            Leave::PageRemoved => remove(&self.panel, &self.page),
            Leave::EditorRemoved => remove(&self.page, &self.editor),
            Leave::PanelCleared => {
                UIElementCollection::clear(&Panel::children(&self.panel).expect("children")).expect("clear");
            }
            Leave::RootRemoved => self.root().set_root_visual(None).expect("root visual"),
            Leave::RootReplaced => {
                self.root().set_root_visual(Some(Button::create())).expect("root visual");
            }
            Leave::RootDropped => self.root = None,
        }
    }

    fn focus(&self, element: &Element) {
        assert!(UIElement::focus(element, FocusState::Keyboard), "the element takes the focus");
    }

    fn type_text(&self, text: &str) {
        for character in text.chars() {
            let character = character.to_string();
            let event = InputEvent::new(InputKind::Character, 1).with_text(&character);
            window_input(self.root(), &event).expect("character");
        }
    }

    fn key(&self, key: u32) {
        for kind in [InputKind::KeyDown, InputKind::KeyUp] {
            window_input(self.root(), &InputEvent::new(kind, 1).with_key(key, 0, 1)).expect("key");
        }
    }

    /// Types `text` over the whole text of `text_box`, which has the focus afterwards.
    fn edit(&self, text_box: &Element, text: &str) {
        self.focus(text_box);
        self.idle();
        TextBox::select_all(text_box);
        self.type_text(text);
        self.idle();
    }
}

// ---- A source that records its writes -----------------------------------------------------------

struct Source {
    value: RefCell<Value>,
    writes: RefCell<Vec<Value>>,
    on_set: RefCell<Option<Box<dyn Fn()>>>,
}

impl Source {
    fn new(value: Value) -> Rc<Source> {
        Rc::new(Source {
            value: RefCell::new(value),
            writes: RefCell::default(),
            on_set: RefCell::default(),
        })
    }

    fn writes(&self) -> Vec<Value> {
        self.writes.borrow().clone()
    }

    fn wrap(self: &Rc<Self>) -> Value {
        Value::Object(ExternalObjectReference::wrap(self.clone()))
    }

    /// Binds `property` of `target` two-way to this source.
    fn bind(self: &Rc<Self>, target: &Element, property: u32) {
        let binding = two_way();
        Binding::set_source(&binding, self.wrap()).expect("Source");
        set_binding(target, PropertyIndex(property), &binding);
        self.writes.borrow_mut().clear();
    }

    /// The same through the DataContext of `owner`.
    fn bind_through(self: &Rc<Self>, target: &Element, property: u32, owner: &DependencyObject) {
        set_binding(target, PropertyIndex(property), &two_way());
        owner
            .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), self.wrap())
            .expect("DataContext");
        self.writes.borrow_mut().clear();
    }
}

fn two_way() -> Element {
    let binding = Binding::with_path("Item");
    Binding::set_mode(&binding, BindingMode::TwoWay).expect("Mode");
    binding
}

impl BindableObject for Source {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        Ok((name == "Item").then(|| self.value.borrow().clone()))
    }

    fn set(&self, _name: &str, value: Value) -> Result<(), SourceError> {
        *self.value.borrow_mut() = value.clone();
        self.writes.borrow_mut().push(value);
        let on_set = self.on_set.borrow_mut().take();
        if let Some(on_set) = on_set {
            on_set();
        }
        Ok(())
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}
}

// ---- NumberBox ----------------------------------------------------------------------------------

type Action = Rc<dyn Fn(&Element)>;

thread_local! {
    static CHANGES: RefCell<Vec<(f64, f64)>> = const { RefCell::new(Vec::new()) };
    /// Runs once, in the next event handler.
    static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
}

fn run_action(sender: &DependencyObject) {
    let sender = Weak::from_ref(sender).upgrade().expect("sender");
    if let Some(action) = ACTION.take() {
        action(&sender);
    }
}

fn once(action: impl Fn(&Element) + 'static) {
    ACTION.set(Some(Rc::new(action)));
}

extern "C" fn on_value_changed(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let change = args.payload::<NumberBoxValueChangedEventArgs>().expect("payload");
    CHANGES.with_borrow_mut(|log| log.push((change.old_value(), change.new_value())));
    run_action(sender);
}

fn number_template(cx: &mut TemplateContext) -> Element {
    let root = Grid::create();
    let input = TextBox::create();
    cx.register_name("InputBox", &input).expect("InputBox");
    support::append_child(&root, &input);
    root
}

fn number_box(value: f64) -> Element {
    let number_box = NumberBox::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_NUMBERBOX), TemplateFactory::new(number_template));
    Control::set_template(&number_box, Some(&template)).expect("Template");
    NumberBox::set_value(&number_box, value).expect("Value");
    add_handler_record(
        &number_box,
        EventIndex(EVENT_NUMBERBOX_VALUECHANGED),
        on_value_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    number_box
}

fn input_of(number_box: &Element) -> Element {
    NumberBox::text_box(number_box).expect("InputBox")
}

/// A page with a NumberBox of 1 that is bound to a source, and nothing raised or written yet.
fn number_window() -> (Window, Element, Rc<Source>) {
    let number = number_box(1.0);
    let window = window(&number);
    let source = Source::new(Value::F64(1.0));
    source.bind(&number, PROP_NUMBERBOX_VALUE);
    CHANGES.take();
    (window, number, source)
}

#[track_caller]
fn assert_committed_once(window: &Window, number: &Element, source: &Source, case: &str) {
    for _ in 0..2 {
        assert_eq!(source.writes(), [Value::F64(7.0)], "{case}: the writes");
        assert_eq!(CHANGES.with_borrow(Clone::clone), [(1.0, 7.0)], "{case}: ValueChanged");
        assert_eq!(NumberBox::value(number), 7.0, "{case}: Value");
        window.idle();
    }
}

#[test]
fn a_typed_number_is_written_once_however_the_page_leaves() {
    for way in EVERY_WAY {
        let (mut window, number, source) = number_window();
        window.edit(&input_of(&number), "7");
        assert!(source.writes().is_empty(), "typing writes nothing");
        window.leave(way);
        assert_committed_once(&window, &number, &source, &format!("{way:?}"));
    }
}

/// The number is written again in its format, from code (D6 of 261228-g44).
#[test]
fn a_reformatted_number_clears_the_undo_history() {
    let (window, number, _source) = number_window();
    let input = input_of(&number);
    window.edit(&input, "7.00");
    assert!(TextBox::can_undo(&input));
    window.key(VK_ENTER);
    assert_eq!(TextBox::text(&input), "7");
    assert!(!TextBox::can_undo(&input));
}

/// The binding loses its source, and with it the value, when the element is out of the panel. The
/// edit is written before that.
#[test]
fn a_typed_number_reaches_the_data_context_of_an_ancestor() {
    for way in EVERY_WAY {
        let number = number_box(1.0);
        let mut window = window(&number);
        let source = Source::new(Value::F64(1.0));
        source.bind_through(&number, PROP_NUMBERBOX_VALUE, &window.panel);
        CHANGES.take();
        window.edit(&input_of(&number), "7");
        window.leave(way);
        window.idle();
        assert_eq!(source.writes(), [Value::F64(7.0)], "{way:?}");
        assert_eq!(CHANGES.take()[0], (1.0, 7.0), "{way:?}");
    }
}

#[test]
fn a_typed_number_is_written_when_a_frame_navigates_away() {
    let frame = Frame::create();
    let window = window(&frame);
    assert_eq!(Frame::navigate(&frame, TypeIndex(TYPE_PAGE), None), Ok(true));
    let Value::Object(page) = Frame::content(&frame) else { panic!("a page") };
    let number = number_box(1.0);
    page.set_value(PropertyIndex(uno_meta::tables::PROP_USERCONTROL_CONTENT), Value::Object(number.clone()))
        .expect("Content");
    window.idle();
    let source = Source::new(Value::F64(1.0));
    source.bind_through(&number, PROP_NUMBERBOX_VALUE, &page);
    CHANGES.take();
    window.edit(&input_of(&number), "7");
    assert!(Page::frame(&page).is_some());
    assert_eq!(Frame::navigate(&frame, TypeIndex(TYPE_PAGE), None), Ok(true));
    assert_committed_once(&window, &number, &source, "Frame");
}

#[test]
fn a_new_focus_and_the_removal_in_one_pass_write_the_number() {
    for way in EVERY_WAY {
        let (mut window, number, source) = number_window();
        window.edit(&input_of(&number), "7");
        window.focus(&window.other);
        window.leave(way);
        assert_committed_once(&window, &number, &source, &format!("{way:?}"));
    }
    // The first focus, too.
    let (mut window, number, source) = number_window();
    window.focus(&input_of(&number));
    TextBox::select_all(&input_of(&number));
    window.type_text("7");
    window.leave(Leave::PageRemoved);
    assert_committed_once(&window, &number, &source, "one pass");
}

/// The LostFocus that is still queued finds the number written.
#[test]
fn a_page_that_moves_in_one_pass_writes_the_number_once() {
    let (mut window, number, source) = number_window();
    window.edit(&input_of(&number), "7");
    window.leave(Leave::PageRemoved);
    support::append_child(&window.panel, &window.page);
    assert_committed_once(&window, &number, &source, "moved");
    window.edit(&input_of(&number), "8");
    window.focus(&window.other);
    window.idle();
    assert_eq!(source.writes(), [Value::F64(7.0), Value::F64(8.0)], "the page still works");
}

static TWO_DIGITS: NumberBoxFormatter = NumberBoxFormatter {
    format_double: |value| format!("{value:.2}"),
    parse_double: |text| text.parse().ok(),
};

/// The shown text is rounded, so to commit it without an edit would change the value.
#[test]
fn a_number_that_was_not_edited_is_not_written() {
    for focused in [false, true] {
        for way in EVERY_WAY {
            let number = number_box(1.23456);
            NumberBox::set_number_formatter(&number, &TWO_DIGITS);
            let mut window = window(&number);
            let source = Source::new(Value::F64(1.23456));
            source.bind(&number, PROP_NUMBERBOX_VALUE);
            CHANGES.take();
            assert_eq!(TextBox::text(&input_of(&number)), "1.23");
            if focused {
                window.focus(&input_of(&number));
                window.idle();
            }
            window.leave(way);
            window.idle();
            assert_eq!(NumberBox::value(&number), 1.23456, "{way:?}, focused: {focused}");
            assert!(source.writes().is_empty(), "{way:?}, focused: {focused}: {:?}", source.writes());
            assert!(CHANGES.take().is_empty());
        }
    }
}

#[test]
fn an_invalid_text_follows_the_validation_mode() {
    for (mode, text) in [(0, "1"), (VALIDATION_MODE_DISABLED, "x")] {
        let (mut window, number, source) = number_window();
        support::set_enum(&number, PROP_NUMBERBOX_VALIDATIONMODE, mode);
        window.edit(&input_of(&number), "x");
        window.leave(Leave::PageRemoved);
        window.idle();
        assert_eq!(TextBox::text(&input_of(&number)), text, "mode {mode}");
        assert_eq!(NumberBox::value(&number), 1.0);
        assert!(source.writes().is_empty() && CHANGES.take().is_empty());
    }
}

/// An empty text is NaN, and a number outside the range is moved into it.
#[test]
fn an_edit_is_validated_like_after_a_lost_focus() {
    let (mut window, number, source) = number_window();
    window.focus(&input_of(&number));
    window.idle();
    window.key(8);
    assert_eq!(TextBox::text(&input_of(&number)), "");
    window.leave(Leave::PageRemoved);
    window.idle();
    assert!(NumberBox::value(&number).is_nan());
    assert_eq!(source.writes(), [Value::F64(f64::NAN)]);

    let (mut window, number, source) = number_window();
    NumberBox::set_maximum(&number, 5.0).expect("Maximum");
    window.edit(&input_of(&number), "7");
    window.leave(Leave::PageRemoved);
    window.idle();
    assert_eq!(NumberBox::value(&number), 5.0);
    assert_eq!(source.writes().last(), Some(&Value::F64(5.0)));
    let written = source.writes().len();
    window.edit_is_done(&number);
    assert_eq!(source.writes().len(), written);
}

impl Window {
    /// Puts the page back and takes it away again, without an edit.
    fn edit_is_done(&mut self, editor: &Element) {
        support::append_child(&self.panel, &self.page);
        self.idle();
        assert!(has_child(&self.page, editor));
        self.leave(Leave::PageRemoved);
        self.idle();
    }
}

#[test]
fn an_edit_that_is_committed_already_is_not_written_again() {
    for enter in [true, false] {
        let (mut window, number, source) = number_window();
        window.edit(&input_of(&number), "7");
        if enter {
            window.key(VK_ENTER);
        } else {
            window.focus(&window.other);
            window.idle();
        }
        assert_eq!(source.writes(), [Value::F64(7.0)]);
        window.leave(Leave::PageRemoved);
        assert_committed_once(&window, &number, &source, &format!("Enter: {enter}"));
        window.edit_is_done(&number);
        assert_committed_once(&window, &number, &source, "a second time");
    }
}

// ---- Handlers that change the tree while it leaves ----------------------------------------------

/// The handler removes a sibling in front of the element that is being removed.
#[test]
fn a_value_changed_handler_may_remove_other_elements() {
    let (mut window, number, source) = number_window();
    let after = Button::create();
    support::append_child(&window.page, &after);
    let (page, before) = (window.page.clone(), window.before.clone());
    once(move |_| remove(&page, &before));
    window.edit(&input_of(&number), "7");
    window.leave(Leave::EditorRemoved);
    assert_committed_once(&window, &number, &source, "a sibling");
    assert!(!has_child(&window.page, &number), "the NumberBox is removed");
    assert!(!has_child(&window.page, &window.before));
    assert!(has_child(&window.page, &after), "the other sibling stays");

    // Every element of the page that is leaving, and the page itself.
    for way in [Leave::PageRemoved, Leave::PanelCleared, Leave::RootRemoved] {
        let (mut window, number, source) = number_window();
        let (panel, page) = (window.panel.clone(), window.page.clone());
        once(move |_| {
            UIElementCollection::clear(&Panel::children(&page).unwrap()).unwrap();
            remove(&panel, &page);
        });
        window.edit(&input_of(&number), "7");
        window.leave(way);
        assert_committed_once(&window, &number, &source, &format!("{way:?}"));
        assert!(!has_child(&window.panel, &window.page));
        assert!(number.parent().is_none());
    }
}

#[test]
fn a_value_changed_handler_may_set_the_value() {
    let (mut window, number, source) = number_window();
    once(|number| NumberBox::set_value(number, 9.0).unwrap());
    window.edit(&input_of(&number), "7");
    window.leave(Leave::PageRemoved);
    window.idle();
    assert_eq!(NumberBox::value(&number), 9.0);
    assert_eq!(TextBox::text(&input_of(&number)), "9");
    assert_eq!(source.value.borrow().clone(), Value::F64(9.0));
    assert_eq!(CHANGES.take(), [(1.0, 7.0)]);
    let written = source.writes().len();
    window.edit_is_done(&number);
    assert_eq!(source.writes().len(), written);
}

/// The text is being committed already when the handler takes the control out.
#[test]
fn a_value_changed_handler_may_remove_the_control_after_enter() {
    for replaced in [false, true] {
        let (window, number, source) = number_window();
        NumberBox::set_maximum(&number, 5.0).unwrap();
        let page = window.page.clone();
        once(move |number| {
            if replaced {
                NumberBox::set_value(number, 3.0).unwrap();
            }
            remove(&page, number);
        });
        window.edit(&input_of(&number), "7");
        window.key(VK_ENTER);
        window.idle();
        let value = if replaced { 3.0 } else { 5.0 };
        assert_eq!(NumberBox::value(&number), value);
        assert_eq!(source.writes().last(), Some(&Value::F64(value)));
        assert_eq!(CHANGES.take(), [(1.0, 5.0)]);
    }
}

#[test]
fn a_value_changed_handler_may_drop_the_page() {
    let (mut window, number, source) = number_window();
    let input = input_of(&number);
    window.edit(&input, "7");
    let freed = [number.downgrade(), window.page.downgrade()];
    let held = RefCell::new(Some((number, std::mem::replace(&mut window.page, Button::create()))));
    window.editor = Button::create();
    once(move |_| drop(held.take()));
    let children = Panel::children(&window.panel).unwrap();
    UIElementCollection::remove_at(&children, 1).unwrap();
    assert_eq!(source.writes(), [Value::F64(7.0)]);
    window.idle();
    assert_eq!(source.writes(), [Value::F64(7.0)]);
    assert!(freed.iter().all(|weak| weak.upgrade().is_none()), "the page is freed");
}

/// The page is in the tree again when the walk that takes it out goes on.
#[test]
fn a_handler_may_put_the_page_back() {
    for elsewhere in [false, true] {
        let (mut window, number, source) = number_window();
        let after = Button::create();
        support::append_child(&window.page, &after);
        let (panel, page) = (window.panel.clone(), window.page.clone());
        let target = if elsewhere { StackPanel::create() } else { panel.clone() };
        if elsewhere {
            support::append_child(&panel, &target);
        }
        let new_parent = target.clone();
        once(move |_| {
            remove(&panel, &page);
            support::append_child(&target, &page);
        });
        window.edit(&input_of(&number), "7");
        window.leave(Leave::PageRemoved);
        assert_committed_once(&window, &number, &source, "put back");
        assert!(has_child(&new_parent, &window.page));
        assert!(window.page.parent().is_some_and(|parent| parent.ptr_eq(&new_parent)));
        for element in [&window.page, &window.before, &number, &input_of(&number), &after] {
            assert!(is_live(element), "elsewhere: {elsewhere}");
        }
        window.edit(&input_of(&number), "8");
        window.focus(&after);
        window.idle();
        assert_eq!(source.writes(), [Value::F64(7.0), Value::F64(8.0)], "the page still works");
    }
}

#[test]
fn a_handler_may_put_the_root_visual_back() {
    let (mut window, number, source) = number_window();
    let root = Rc::new(window.root.take().unwrap());
    let input = input_of(&number);
    UIElement::focus(&input, FocusState::Keyboard);
    TextBox::set_text(&input, "7").unwrap();
    let (weak, old) = (Rc::downgrade(&root), window.panel.clone());
    once(move |_| weak.upgrade().unwrap().set_root_visual(Some(old.clone())).unwrap());
    let replacement = Button::create();
    root.set_root_visual(Some(replacement.clone())).unwrap();
    window.pass();
    assert_eq!(source.writes(), [Value::F64(7.0)]);
    for element in [&window.panel, &window.page, &window.before, &number, &input, &window.other] {
        assert!(is_live(element));
    }
    assert!(!is_live(&replacement), "the handler's root visual stays");
    uno_element::update_layout(&root).unwrap();
}

/// The setter of the source runs in the same place.
#[test]
fn a_source_may_change_the_subtree_that_is_leaving() {
    let (mut window, number, source) = number_window();
    let page = window.page.clone();
    *source.on_set.borrow_mut() =
        Some(Box::new(move || UIElementCollection::clear(&Panel::children(&page).unwrap()).unwrap()));
    window.edit(&input_of(&number), "7");
    window.leave(Leave::PageRemoved);
    assert_committed_once(&window, &number, &source, "the source");
}

// ---- The editable ComboBox ----------------------------------------------------------------------

thread_local! {
    static SUBMITTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static HANDLE: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn on_text_submitted(_ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let payload = args.payload_mut::<ComboBoxTextSubmittedEventArgs>().expect("payload");
    SUBMITTED.with_borrow_mut(|log| log.push(payload.text().to_string()));
    payload.set_handled(HANDLE.take());
    run_action(sender);
}

fn str(value: &str) -> Value {
    Value::Str(value.into())
}

/// The parts of the Fluent template that the editable mode uses, with its `Text` binding.
fn combo_template(cx: &mut TemplateContext) -> Element {
    let root = Grid::create();
    let presenter = ContentPresenter::create();
    cx.register_name("ContentPresenter", &presenter).expect("ContentPresenter");
    let border = Border::create();
    Border::set_child(&border, Some(&ItemsPresenter::create())).expect("child");
    cx.register_name("PopupBorder", &border).expect("PopupBorder");
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&border)).expect("child");
    cx.register_name("Popup", &popup).expect("Popup");
    let editable = TextBox::create();
    support::set_visibility(&editable, false);
    let binding = Binding::with_path("Text");
    Binding::set_mode(&binding, BindingMode::TwoWay).expect("Mode");
    Binding::set_update_source_trigger(&binding, UpdateSourceTrigger::PropertyChanged).expect("Trigger");
    Binding::set_relative_source(&binding, &RelativeSource::create(RelativeSourceMode::TemplatedParent))
        .expect("RelativeSource");
    set_binding(&editable, PropertyIndex(PROP_TEXTBOX_TEXT), &binding);
    cx.register_name("EditableText", &editable).expect("EditableText");
    for part in [&presenter, &popup, &editable] {
        support::append_child(&root, part);
    }
    root
}

/// An editable ComboBox of "One", "Two" and "Three" with "One" selected.
fn combo_box() -> Element {
    let combo = ComboBox::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_COMBOBOX), TemplateFactory::new(combo_template));
    Control::set_template(&combo, Some(&template)).expect("Template");
    for item in ["One", "Two", "Three"] {
        ItemCollection::append(&ItemsControl::items(&combo), str(item));
    }
    ComboBox::set_is_editable(&combo, true).expect("IsEditable");
    selector::set_selected_index(&combo, 0).expect("SelectedIndex");
    add_handler_record(
        &combo,
        EventIndex(EVENT_COMBOBOX_TEXTSUBMITTED),
        on_text_submitted,
        std::ptr::null_mut(),
        None,
        false,
    );
    combo
}

fn editable_text(combo: &Element) -> Element {
    Control::get_template_child(combo, "EditableText").expect("EditableText")
}

fn combo_window() -> (Window, Element, Rc<Source>) {
    let combo = combo_box();
    let window = window(&combo);
    let source = Source::new(str("One"));
    source.bind(&combo, PROP_SELECTOR_SELECTEDITEM);
    SUBMITTED.take();
    (window, combo, source)
}

#[track_caller]
fn assert_selected_once(window: &Window, combo: &Element, source: &Source, text: &str, events: usize, case: &str) {
    for _ in 0..2 {
        assert_eq!(selector::selected_item(combo), str(text), "{case}: SelectedItem");
        assert_eq!(source.writes(), [str(text)], "{case}: the writes");
        assert_eq!(SUBMITTED.with_borrow(Vec::len), events, "{case}: TextSubmitted");
        assert_eq!(TextBox::text(&editable_text(combo)), text, "{case}: the text");
        window.idle();
    }
}

/// "Six" is not in the list, "tw" is completed to an item.
const TYPED: [(&str, &str, usize); 2] = [("Six", "Six", 1), ("Tw", "Two", 0)];

#[test]
fn a_typed_text_is_committed_once_however_the_page_leaves() {
    for way in EVERY_WAY {
        for open in [false, true] {
            for (typed, text, events) in TYPED {
                let case = format!("{way:?}, open: {open}, {typed}");
                let (mut window, combo, source) = combo_window();
                window.focus(&editable_text(&combo));
                window.idle();
                if open {
                    ComboBox::set_is_drop_down_open(&combo, true).expect("IsDropDownOpen");
                    window.idle();
                }
                window.edit(&editable_text(&combo), typed);
                assert_eq!(TextBox::text(&editable_text(&combo)), text, "{case}");
                assert!(source.writes().is_empty() && SUBMITTED.with_borrow(Vec::is_empty), "{case}");
                window.leave(way);
                assert_selected_once(&window, &combo, &source, text, events, &case);
                assert!(!ComboBox::is_drop_down_open(&combo), "{case}: the list");
            }
        }
    }
}

#[test]
fn a_new_focus_and_the_removal_in_one_pass_commit_the_text() {
    let (mut window, combo, source) = combo_window();
    window.edit(&editable_text(&combo), "Six");
    window.focus(&window.other);
    window.leave(Leave::PageRemoved);
    assert_selected_once(&window, &combo, &source, "Six", 1, "one pass");
}

/// The arrow keys in the open list show an item that is not selected yet.
#[test]
fn an_item_chosen_with_the_arrow_keys_is_committed() {
    let (mut window, combo, source) = combo_window();
    window.focus(&editable_text(&combo));
    window.idle();
    ComboBox::set_is_drop_down_open(&combo, true).expect("IsDropDownOpen");
    window.idle();
    window.key(VK_DOWN);
    assert!(source.writes().is_empty());
    window.leave(Leave::PageRemoved);
    assert_selected_once(&window, &combo, &source, "Two", 0, "arrow");
}

#[test]
fn a_text_that_was_not_edited_is_not_committed() {
    type Prepare = fn(&Window, &Element);
    let cases: [(&str, Prepare); 7] = [
        ("untouched", |_, _| {}),
        ("focus", |window, combo| window.focus(&editable_text(combo))),
        ("open", |_, combo| ComboBox::set_is_drop_down_open(combo, true).unwrap()),
        ("Escape", |window, combo| {
            window.edit(&editable_text(combo), "Six");
            window.key(VK_ESCAPE);
        }),
        // WinUI leaves the text in the box.
        ("no selection", |_, combo| selector::set_selected_item(combo, Value::Null).unwrap()),
        ("Text from code", |_, combo| ComboBox::set_text(combo, "Six").unwrap()),
        ("not editable", |_, combo| ComboBox::set_is_editable(combo, false).unwrap()),
    ];
    for (case, prepare) in cases {
        for way in EVERY_WAY {
            let (mut window, combo, source) = combo_window();
            prepare(&window, &combo);
            window.idle();
            let item = selector::selected_item(&combo);
            source.writes.take();
            window.leave(way);
            window.idle();
            assert_eq!(selector::selected_item(&combo), item, "{case}, {way:?}");
            assert!(source.writes().is_empty(), "{case}, {way:?}: {:?}", source.writes());
            assert!(SUBMITTED.take().is_empty(), "{case}, {way:?}");
        }
    }
}

/// `Text` that is set before the template, as a page with a bound `Text` does.
#[test]
fn a_text_from_before_the_template_is_not_an_edit() {
    let combo = combo_box();
    selector::set_selected_index(&combo, -1).expect("SelectedIndex");
    let source = Source::new(str("Six"));
    source.bind(&combo, PROP_COMBOBOX_TEXT);
    let mut window = window(&combo);
    assert_eq!(TextBox::text(&editable_text(&combo)), "Six");
    window.leave(Leave::PageRemoved);
    window.idle();
    assert_eq!(SUBMITTED.take(), [""; 0]);
    assert_eq!(selector::selected_item(&combo), Value::Null);
    assert!(source.writes().is_empty());
}

#[test]
fn a_text_that_is_committed_already_is_not_submitted_again() {
    for enter in [true, false] {
        let (mut window, combo, source) = combo_window();
        window.edit(&editable_text(&combo), "Six");
        if enter {
            window.key(VK_ENTER);
        } else {
            window.focus(&window.other);
        }
        window.idle();
        window.leave(Leave::PageRemoved);
        assert_selected_once(&window, &combo, &source, "Six", 1, &format!("Enter: {enter}"));
        window.edit_is_done(&combo);
        assert_selected_once(&window, &combo, &source, "Six", 1, "a second time");
    }
}

#[test]
fn a_page_that_moves_in_one_pass_submits_the_text_once() {
    let (mut window, combo, source) = combo_window();
    window.edit(&editable_text(&combo), "Six");
    window.leave(Leave::PageRemoved);
    support::append_child(&window.panel, &window.page);
    assert_selected_once(&window, &combo, &source, "Six", 1, "moved");
}

#[test]
fn a_handled_text_leaves_the_selection_when_the_page_leaves() {
    let (mut window, combo, source) = combo_window();
    window.edit(&editable_text(&combo), "Six");
    HANDLE.set(true);
    window.leave(Leave::PageRemoved);
    window.idle();
    assert_eq!(SUBMITTED.take(), ["Six"]);
    assert_eq!(selector::selected_item(&combo), str("One"));
    assert_eq!(TextBox::text(&editable_text(&combo)), "One");
    assert!(source.writes().is_empty());
    window.edit_is_done(&combo);
    assert!(SUBMITTED.take().is_empty() && source.writes().is_empty());
}

#[test]
fn a_text_submitted_handler_may_change_the_tree() {
    // It clears the page and takes it out.
    let (mut window, combo, source) = combo_window();
    let (panel, page) = (window.panel.clone(), window.page.clone());
    once(move |_| {
        UIElementCollection::clear(&Panel::children(&page).unwrap()).unwrap();
        remove(&panel, &page);
    });
    window.edit(&editable_text(&combo), "Six");
    window.leave(Leave::PageRemoved);
    assert_selected_once(&window, &combo, &source, "Six", 1, "cleared");
    assert!(combo.parent().is_none());

    // It puts the page back.
    let (mut window, combo, source) = combo_window();
    let (panel, page) = (window.panel.clone(), window.page.clone());
    once(move |_| {
        remove(&panel, &page);
        support::append_child(&panel, &page);
    });
    window.edit(&editable_text(&combo), "Six");
    window.leave(Leave::PageRemoved);
    assert_selected_once(&window, &combo, &source, "Six", 1, "put back");
    for element in [&window.page, &window.before, &combo, &editable_text(&combo)] {
        assert!(is_live(element));
    }

    // It drops the last references to the page.
    let (mut window, combo, source) = combo_window();
    window.edit(&editable_text(&combo), "Six");
    let held = RefCell::new(Some((combo, std::mem::replace(&mut window.page, Button::create()))));
    window.editor = Button::create();
    once(move |_| drop(held.take()));
    UIElementCollection::remove_at(&Panel::children(&window.panel).unwrap(), 1).unwrap();
    window.idle();
    assert_eq!(source.writes(), [str("Six")]);
    assert_eq!(SUBMITTED.take(), ["Six"]);
}

/// `OnUnloaded` closes the list (ComboBox_Partial.cpp:2145). Without it, the next loss of the focus
/// would take the list for open and revert the text.
#[test]
fn an_edit_after_the_page_left_with_the_open_list_is_kept() {
    let (mut window, combo, source) = combo_window();
    ComboBox::set_is_drop_down_open(&combo, true).expect("IsDropDownOpen");
    window.idle();
    window.leave(Leave::PageRemoved);
    window.idle();
    support::append_child(&window.panel, &window.page);
    window.idle();
    window.edit(&editable_text(&combo), "Six");
    window.focus(&window.other);
    window.idle();
    assert_selected_once(&window, &combo, &source, "Six", 1, "after the return");
}

// ---- Popups whose handlers open them again ------------------------------------------------------

const RED: [u8; 4] = [0xFF, 0, 0, 0xFF];

thread_local! {
    static POPUP_EVENTS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    /// Runs in every `Popup.Opened`.
    static ON_OPENED: RefCell<Option<Action>> = const { RefCell::new(None) };
    /// Runs in every `Popup.Closed`.
    static ON_CLOSED: RefCell<Option<Action>> = const { RefCell::new(None) };
}

extern "C" fn on_popup_opened(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    POPUP_EVENTS.with_borrow_mut(|log| log.push("Opened"));
    if let Some(action) = ON_OPENED.with_borrow(Clone::clone) {
        action(&Weak::from_ref(sender).upgrade().expect("sender"));
    }
}

extern "C" fn on_popup_closed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    POPUP_EVENTS.with_borrow_mut(|log| log.push("Closed"));
    if let Some(action) = ON_CLOSED.with_borrow(Clone::clone) {
        action(&Weak::from_ref(sender).upgrade().expect("sender"));
    }
}

/// The page of [`window`] with an open popup whose child is a red square of 200 with `editor`.
fn popup_window(editor: &Element, light_dismiss: bool) -> (Window, Element, Element) {
    let window = window(&Button::create());
    let child = Grid::create();
    for property in [PROP_FRAMEWORKELEMENT_WIDTH, PROP_FRAMEWORKELEMENT_HEIGHT] {
        support::set_f64(&child, property, 200.0);
    }
    let red = SolidColorBrush::create();
    let color = Color { a: RED[3], r: RED[0], g: RED[1], b: RED[2] };
    red.set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), Value::Struct(StructValue::Color(color)))
        .expect("Color");
    child.set_value(PropertyIndex(PROP_PANEL_BACKGROUND), Value::Object(red)).expect("Background");
    support::append_child(&child, editor);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&child)).expect("Child");
    Popup::set_vertical_offset(&popup, 100.0).expect("VerticalOffset");
    Popup::set_is_light_dismiss_enabled(&popup, light_dismiss).expect("IsLightDismissEnabled");
    support::append_child(&window.page, &popup);
    for (event, handler) in [
        (EVENT_POPUP_OPENED, on_popup_opened as uno_element::RoutedEventHandlerFn),
        (EVENT_POPUP_CLOSED, on_popup_closed),
    ] {
        add_handler_record(&popup, EventIndex(event), handler, std::ptr::null_mut(), None, false);
    }
    Popup::set_is_open(&popup, true).expect("IsOpen");
    window.idle();
    POPUP_EVENTS.take();
    (window, popup, child)
}

impl Window {
    /// The red pixels of the next frame.
    fn red_pixels(&self) -> usize {
        self.idle();
        let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
        let snapshot = uno_element::composition_target::frame(self.root(), &factory, 0).expect("frame");
        let mut target = factory.create_software_target(400, 400).expect("software target");
        uno_composition::frame_snapshot::replay(&snapshot, target.session());
        target.read_pixels().as_chunks::<4>().0.iter().filter(|pixel| **pixel == RED).count()
    }

    #[track_caller]
    fn assert_popup(&self, popup: &Element, child: &Element, open: bool, case: &str) {
        let list = VisualTreeHelper::get_open_popups(self.root());
        assert_eq!(Popup::is_open(popup), open, "{case}: IsOpen");
        assert_eq!(list.iter().filter(|entry| entry.ptr_eq(popup)).count(), usize::from(open), "{case}: the list");
        assert_eq!(is_live(child), open, "{case}: the child is live");
        let pixels = self.red_pixels();
        assert!(if open { pixels > 30_000 } else { pixels == 0 }, "{case}: {pixels} red pixels");
    }
}

/// The handler of the edit that a popup commits while it closes opens the popup again.
#[test]
fn a_popup_that_a_commit_opens_again_can_be_closed() {
    for combo in [false, true] {
        for light_dismiss in [false, true] {
            for reopen in [false, true] {
                let case = format!("ComboBox: {combo}, light dismiss: {light_dismiss}, reopen: {reopen}");
                let editor = if combo { combo_box() } else { number_box(1.0) };
                let (window, popup, child) = popup_window(&editor, light_dismiss);
                window.assert_popup(&popup, &child, true, &case);
                let input = if combo { editable_text(&editor) } else { input_of(&editor) };
                window.edit(&input, if combo { "Six" } else { "7" });
                if reopen {
                    let popup = popup.clone();
                    once(move |_| Popup::set_is_open(&popup, true).unwrap());
                }
                Popup::set_is_open(&popup, false).unwrap();
                window.assert_popup(&popup, &child, reopen, &format!("{case}, after the close"));
                let events: &[&str] = if reopen { &["Closed", "Opened"] } else { &["Closed"] };
                assert_eq!(POPUP_EVENTS.take(), events, "{case}");
                if !reopen {
                    continue;
                }
                assert!(ACTION.with_borrow(Option::is_none), "{case}: the handler ran");
                if light_dismiss {
                    window.key(VK_ESCAPE);
                    window.assert_popup(&popup, &child, false, &format!("{case}, Escape"));
                    Popup::set_is_open(&popup, true).unwrap();
                    window.idle();
                    let press = support::pointer_event(
                        InputKind::PointerDown,
                        1,
                        uno_host::input_event::PointerDeviceKind::Mouse,
                        390.0,
                        390.0,
                        1,
                    );
                    window_input(window.root(), &press).expect("press");
                } else {
                    Popup::set_is_open(&popup, false).unwrap();
                }
                window.assert_popup(&popup, &child, false, &format!("{case}, closed again"));
            }
        }
    }
}

/// The last value that the handlers set counts, and each opening and closing raises one event.
#[test]
fn the_last_is_open_of_a_closing_popup_counts() {
    type Handler = fn(&Element);
    let cases: [(&str, Handler, bool, &[&str]); 3] = [
        ("closed again", |popup| {
            Popup::set_is_open(popup, true).unwrap();
            Popup::set_is_open(popup, false).unwrap();
        }, false, &["Closed"]),
        ("opened twice", |popup| {
            for open in [true, false, true] {
                Popup::set_is_open(popup, open).unwrap();
            }
        }, true, &["Closed", "Opened"]),
        ("out of the tree", |popup| {
            Popup::set_is_open(popup, true).unwrap();
            remove(&popup.parent().unwrap(), popup);
        }, false, &["Closed"]),
    ];
    for (case, handler, open, events) in cases {
        let number = number_box(1.0);
        let (window, popup, child) = popup_window(&number, false);
        window.edit(&input_of(&number), "7");
        let target = popup.clone();
        once(move |_| handler(&target));
        Popup::set_is_open(&popup, false).unwrap();
        assert_eq!(POPUP_EVENTS.take(), events, "{case}");
        window.assert_popup(&popup, &child, open, case);
    }
}

/// A popup that closes because its page leaves stays closed: it has nothing to open on.
#[test]
fn a_popup_that_leaves_with_its_page_is_not_opened_again() {
    for way in [Leave::PageRemoved, Leave::PanelCleared, Leave::RootReplaced, Leave::RootDropped] {
        let number = number_box(1.0);
        let (mut window, popup, child) = popup_window(&number, false);
        window.edit(&input_of(&number), "7");
        let target = popup.clone();
        once(move |_| Popup::set_is_open(&target, true).unwrap());
        window.leave(way);
        window.idle();
        assert!(ACTION.with_borrow(Option::is_none), "{way:?}: the handler ran");
        assert!(!Popup::is_open(&popup), "{way:?}");
        assert!(!is_live(&child), "{way:?}");
        assert_eq!(POPUP_EVENTS.take(), [""; 0], "{way:?}");
        if window.root.is_some() {
            window.assert_popup(&popup, &child, false, &format!("{way:?}"));
        }
        // The popup still works.
        if matches!(way, Leave::PageRemoved | Leave::PanelCleared) {
            support::append_child(&window.panel, &window.page);
            Popup::set_is_open(&popup, true).unwrap();
            window.assert_popup(&popup, &child, true, &format!("{way:?}, back"));
        }
    }
}

/// Another child that is set while the popup closes enters the tree with the popup.
#[test]
fn a_child_that_is_set_while_the_popup_closes_is_live_when_it_opens() {
    for reopen in [false, true] {
        let number = number_box(1.0);
        let (window, popup, old) = popup_window(&number, false);
        window.edit(&input_of(&number), "7");
        let (target, new) = (popup.clone(), Button::create());
        let (child, early) = (new.clone(), Rc::new(Cell::new(false)));
        let entered = Rc::clone(&early);
        once(move |_| {
            if reopen {
                Popup::set_is_open(&target, true).unwrap();
            }
            Popup::set_child(&target, Some(&child)).unwrap();
            entered.set(is_live(&child));
        });
        Popup::set_is_open(&popup, false).unwrap();
        assert!(!early.get(), "reopen: {reopen}: not live before the popup is open");
        window.idle();
        assert!(!is_live(&old), "reopen: {reopen}");
        assert_eq!(is_live(&new), reopen);
        Popup::set_is_open(&popup, false).unwrap();
        assert!(!is_live(&new), "reopen: {reopen}");
    }
}

/// The handlers stop here, because a panic in a handler ends the process.
const TOO_MANY: u32 = 20;

/// Runs `action` in every `ValueChanged` and counts the calls.
fn at_each_commit(calls: &Rc<Cell<u32>>, action: Rc<dyn Fn()>) {
    let calls = Rc::clone(calls);
    once(move |_| {
        calls.set(calls.get() + 1);
        if calls.get() < TOO_MANY {
            at_each_commit(&calls, Rc::clone(&action));
            action();
        }
    });
}

/// A handler that opens the popup at each close, alone and with one that closes it at each open.
/// Each close has an edit to commit.
#[test]
fn a_popup_that_opens_at_each_close_does_not_hang() {
    for closes in [false, true] {
        let number = number_box(1.0);
        let (window, popup, child) = popup_window(&number, false);
        let calls = Rc::new(Cell::new(0));
        let (target, input, edits) = (popup.clone(), input_of(&number), Cell::new(10));
        window.edit(&input, "7");
        at_each_commit(&calls, Rc::new(move || Popup::set_is_open(&target, true).unwrap()));
        if closes {
            ON_OPENED.set(Some(Rc::new(move |popup| {
                edits.set(edits.get() + 1);
                TextBox::set_text(&input, &edits.get().to_string()).unwrap();
                Popup::set_is_open(popup, false).unwrap();
            })));
        }
        for close in 1..=3 {
            Popup::set_is_open(&popup, false).unwrap();
            assert!(calls.get() < TOO_MANY, "closes: {closes}: the handlers call each other for ever");
            if closes {
                break;
            }
            assert_eq!(calls.get(), close, "one commit for each close");
            window.assert_popup(&popup, &child, true, "opened again");
            window.edit(&input_of(&number), &format!("2{close}"));
        }
        ON_OPENED.set(None);
        ACTION.set(None);
        Popup::set_is_open(&popup, false).unwrap();
        window.assert_popup(&popup, &child, false, "closed");
    }
}

/// `Popup.Closed` opens the popup, alone and with a `Popup.Opened` that closes it.
#[test]
fn a_popup_that_popup_closed_opens_again() {
    for light_dismiss in [false, true] {
        let case = format!("light dismiss: {light_dismiss}");
        let (window, popup, child) = popup_window(&Button::create(), light_dismiss);
        let as_set = Rc::new(Cell::new(true));
        let set_open = |open: bool| -> Option<Action> {
            let as_set = Rc::clone(&as_set);
            Some(Rc::new(move |popup| {
                if POPUP_EVENTS.with_borrow(Vec::len) < TOO_MANY as usize {
                    Popup::set_is_open(popup, open).unwrap();
                    as_set.set(as_set.get() && Popup::is_open(popup) == open);
                }
            }))
        };
        ON_CLOSED.set(set_open(true));
        for close in 1..=3 {
            Popup::set_is_open(&popup, false).unwrap();
            assert_eq!(POPUP_EVENTS.take(), ["Closed", "Opened"], "{case}, close {close}");
            window.assert_popup(&popup, &child, true, &format!("{case}, close {close}"));
        }

        ON_OPENED.set(set_open(false));
        Popup::set_is_open(&popup, false).unwrap();
        assert_eq!(POPUP_EVENTS.take(), ["Closed", "Opened", "Closed"], "{case}");
        window.assert_popup(&popup, &child, false, &case);
        Popup::set_is_open(&popup, true).unwrap();
        assert_eq!(POPUP_EVENTS.take(), ["Opened", "Closed", "Opened", "Closed"], "{case}, opened");
        window.assert_popup(&popup, &child, false, &format!("{case}, opened"));
        assert!(as_set.get(), "{case}: IsOpen is what the handler has set");

        // Without the handlers it opens and closes as before.
        ON_OPENED.set(None);
        ON_CLOSED.set(None);
        for open in [true, false] {
            Popup::set_is_open(&popup, open).unwrap();
            window.assert_popup(&popup, &child, open, &format!("{case}, without handlers"));
        }
        assert_eq!(POPUP_EVENTS.take(), ["Opened", "Closed"], "{case}, without handlers");
    }
}

// ---- Collections whose handlers change them while the children leave ----------------------------

/// `panel` has exactly `expected`, and of `all` only these are live or have a parent.
#[track_caller]
fn assert_children(window: &Window, panel: &Element, expected: &[&Element], all: &[&Element], case: &str) {
    let children = Panel::children(panel).expect("children");
    let has: Vec<Value> = (0..UIElementCollection::size(&children))
        .map(|index| UIElementCollection::get_at(&children, index).expect("a child"))
        .collect();
    let expected: Vec<Value> = expected.iter().map(|child| Value::Object((*child).clone())).collect();
    assert!(has == expected, "{case}: {} children, or others than expected", has.len());
    for (index, child) in all.iter().enumerate() {
        let in_panel = expected.contains(&Value::Object((*child).clone()));
        assert_eq!(is_live(child), in_panel, "{case}: element {index} is live");
        let parent = child.parent();
        assert_eq!(parent.is_some(), in_panel, "{case}: element {index} has a parent");
        assert!(parent.is_none_or(|parent| parent.ptr_eq(panel)), "{case}: the parent of element {index}");
    }
    window.idle();
}

/// `[before, editor, after]`, cleared or replaced by `new` while the handler of the edit runs.
#[test]
fn a_handler_may_add_children_while_the_panel_is_cleared() {
    type Handler = fn(&Element, &[Element; 4]);
    const BEFORE: usize = 0;
    const EDITOR: usize = 1;
    const AFTER: usize = 2;
    const ADDED: usize = 3;
    let cases: [(&str, Handler, &[usize]); 6] = [
        ("no change", |_, _| {}, &[]),
        ("another child", |page, all| support::append_child(page, &all[ADDED]), &[ADDED]),
        ("itself", |page, all| {
            remove(page, &all[EDITOR]);
            support::append_child(page, &all[EDITOR]);
        }, &[EDITOR]),
        ("one that has left", |page, all| support::append_child(page, &all[BEFORE]), &[BEFORE]),
        ("removed, then added", |page, all| {
            remove(page, &all[BEFORE]);
            for child in [ADDED, BEFORE] {
                support::append_child(page, &all[child]);
            }
        }, &[ADDED, BEFORE]),
        ("one that leaves later is removed", |page, all| remove(page, &all[AFTER]), &[]),
    ];
    for replace in [false, true] {
        for (case, handler, stay) in cases {
            let case = format!("{case}, replace: {replace}");
            let (window, number, source) = number_window();
            let after = Button::create();
            support::append_child(&window.page, &after);
            let all = [window.before.clone(), number.clone(), after, Button::create()];
            let new = Button::create();
            window.edit(&input_of(&number), "7");
            let (page, handled) = (window.page.clone(), all.clone());
            once(move |_| handler(&page, &handled));
            let children = Panel::children(&window.page).unwrap();
            let mut expected = Vec::new();
            if replace {
                UIElementCollection::replace_all(&children, vec![Value::Object(new.clone())]).unwrap();
                expected.push(&new);
            } else {
                UIElementCollection::clear(&children).unwrap();
            }
            expected.extend(stay.iter().map(|index| &all[*index]));
            let everything = [&all[0], &all[1], &all[2], &all[3], &new];
            assert_children(&window, &window.page, &expected, &everything, &case);
            assert_eq!(source.writes(), [Value::F64(7.0)], "{case}");
            // Every element can be used again.
            UIElementCollection::clear(&children).unwrap();
            for child in everything {
                support::append_child(&window.page, child);
            }
            assert_children(&window, &window.page, &everything, &everything, &case);
        }
    }
}

/// A handler that adds a child for each edit that a clear commits does not keep the clear busy.
#[test]
fn a_handler_that_adds_an_edited_child_each_time_does_not_hang() {
    let (window, number, _source) = number_window();
    window.edit(&input_of(&number), "7");
    let calls = Rc::new(Cell::new(0));
    let page = window.page.clone();
    at_each_commit(&calls, Rc::new(move || support::append_child(&page, &Button::create())));
    let children = Panel::children(&window.page).unwrap();
    UIElementCollection::clear(&children).unwrap();
    ACTION.set(None);
    assert_eq!((calls.get(), UIElementCollection::size(&children)), (1, 1));
}

/// The handler takes a child that `replace_all` is about to add.
#[test]
fn a_handler_may_take_a_new_child_of_a_replacement() {
    for elsewhere in [false, true] {
        let (window, number, _source) = number_window();
        window.edit(&input_of(&number), "7");
        let [first, second] = [Button::create(), Button::create()];
        let target = if elsewhere { window.panel.clone() } else { window.page.clone() };
        let (taken, parent) = (first.clone(), target.clone());
        once(move |_| support::append_child(&parent, &taken));
        let new = vec![Value::Object(first.clone()), Value::Object(second.clone())];
        UIElementCollection::replace_all(&Panel::children(&window.page).unwrap(), new).unwrap();
        assert!(first.parent().is_some_and(|parent| parent.ptr_eq(&target)), "elsewhere: {elsewhere}");
        assert!(has_child(&target, &first) && is_live(&first));
        let expected: &[&Element] = if elsewhere { &[&second] } else { &[&first, &second] };
        assert_children(&window, &window.page, expected, &[&second, &number], &format!("elsewhere: {elsewhere}"));
    }
}

/// The handler of the child that is replaced takes the new child out again.
#[test]
fn a_handler_may_remove_the_child_that_replaces_its_own() {
    struct Replaced {
        panel: Element,
        page: Element,
        new: Element,
    }
    type Handler = fn(&Replaced);
    let cases: [(&str, Handler, bool); 3] = [
        ("cleared", |w| UIElementCollection::clear(&Panel::children(&w.page).unwrap()).unwrap(), false),
        ("moved", |w| {
            remove(&w.page, &w.new);
            support::append_child(&w.panel, &w.new);
        }, true),
        ("replaced again", |w| {
            let children = Panel::children(&w.page).unwrap();
            UIElementCollection::set_at(&children, 1, Value::Object(Button::create())).unwrap();
        }, false),
    ];
    for (case, handler, live) in cases {
        let (window, number, source) = number_window();
        window.edit(&input_of(&number), "7");
        let new = Button::create();
        let handled = Replaced { panel: window.panel.clone(), page: window.page.clone(), new: new.clone() };
        once(move |_| handler(&handled));
        let children = Panel::children(&window.page).unwrap();
        UIElementCollection::set_at(&children, 1, Value::Object(new.clone())).unwrap();
        assert_eq!(is_live(&new), live, "{case}: live");
        assert_eq!(has_child(&window.panel, &new), live, "{case}: in the other panel");
        assert_eq!(new.parent().is_some(), live, "{case}: a parent");
        assert!(!has_child(&window.page, &new), "{case}");
        assert!(!is_live(&number) && number.parent().is_none(), "{case}: the old child");
        assert_eq!(source.writes(), [Value::F64(7.0)], "{case}");
        window.idle();
    }
}

/// The new child is still fading out of the panel. `set_at` ends that first, and the edit that this
/// commits changes the panel.
#[test]
fn a_handler_may_change_the_panel_before_the_child_is_replaced() {
    for cleared in [false, true] {
        let (window, number, _source) = number_window();
        let transitions = TransitionCollection::create();
        TransitionCollection::add(&transitions, &AddDeleteThemeTransition::create()).unwrap();
        window.page.set_value(PropertyIndex(PROP_PANEL_CHILDRENTRANSITIONS), Value::Object(transitions)).unwrap();
        window.edit(&input_of(&number), "7");
        remove(&window.page, &number);
        assert!(is_live(&number), "it fades out");
        let (page, first) = (window.page.clone(), Button::create());
        let added = first.clone();
        once(move |_| {
            let children = Panel::children(&page).unwrap();
            if cleared {
                UIElementCollection::clear(&children).unwrap();
            } else {
                UIElementCollection::insert_at(&children, 0, Value::Object(added.clone())).unwrap();
            }
        });
        let children = Panel::children(&window.page).unwrap();
        let result = UIElementCollection::set_at(&children, 0, Value::Object(number.clone()));
        assert!(ACTION.with_borrow(Option::is_none), "the handler ran");
        if cleared {
            assert_eq!(result, Err(CollectionError::OutOfRange));
            assert_eq!(UIElementCollection::size(&children), 0);
            assert!(!is_live(&number) && number.parent().is_none());
        } else {
            result.unwrap();
            assert_children(&window, &window.page, &[&number, &window.before], &[&number, &window.before, &first], "");
        }
        TransitionTarget::release_all();
    }
}

// ---- Flyouts whose handlers show them again -----------------------------------------------------

thread_local! {
    static FLYOUT_EVENTS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    /// Runs in every flyout event. The result cancels a `Closing`.
    static ON_FLYOUT_EVENT: RefCell<Option<FlyoutAction>> = const { RefCell::new(None) };
}

type FlyoutAction = Rc<dyn Fn(&'static str, &Element) -> bool>;

extern "C" fn on_flyout_event(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let name = ["Opened", "Closing", "Closed"][ctx.addr()];
    FLYOUT_EVENTS.with_borrow_mut(|log| log.push(name));
    if let Some(action) = ON_FLYOUT_EVENT.with_borrow(Clone::clone)
        && action(name, &Weak::from_ref(sender).upgrade().expect("sender"))
    {
        args.payload_mut::<FlyoutBaseClosingEventArgs>().expect("Closing").set_cancel(true);
    }
}

/// Runs `action` in every flyout event, until there are too many.
fn at_flyout_events(action: impl Fn(&'static str, &Element) -> bool + 'static) {
    ON_FLYOUT_EVENT.set(Some(Rc::new(move |name, flyout| {
        // Flyouts that hide each other end when a `Closing` is cancelled.
        if FLYOUT_EVENTS.with_borrow(Vec::len) >= TOO_MANY as usize {
            return name == "Closing";
        }
        action(name, flyout)
    })));
}

fn flyout_with(content: &Element) -> Element {
    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(content.clone())).expect("Content");
    FlyoutBase::add_opened_handler(&flyout, on_flyout_event, std::ptr::without_provenance_mut(0), None);
    FlyoutBase::add_closing_handler(&flyout, on_flyout_event, std::ptr::without_provenance_mut(1), None);
    FlyoutBase::add_closed_handler(&flyout, on_flyout_event, std::ptr::without_provenance_mut(2), None);
    flyout
}

/// The page of [`window`] with a flyout of a NumberBox that is shown at `before`.
fn flyout_window() -> (Window, Element, Element) {
    let window = window(&Button::create());
    let number = number_box(1.0);
    let flyout = flyout_with(&number);
    FlyoutBase::show_at(&flyout, &window.before).expect("ShowAt");
    window.idle();
    window.edit(&input_of(&number), "7");
    CHANGES.take();
    FLYOUT_EVENTS.take();
    (window, flyout, number)
}

impl Window {
    #[track_caller]
    fn assert_flyout(&self, flyout: &Element, number: &Element, target: Option<&Element>, case: &str) {
        self.idle();
        assert_eq!(FlyoutBase::is_open(flyout), target.is_some(), "{case}: IsOpen");
        assert_eq!(
            VisualTreeHelper::get_open_popups(self.root()).len(),
            usize::from(target.is_some()),
            "{case}: the open popups"
        );
        assert_eq!(is_live(number), target.is_some(), "{case}: the content is live");
        let shown_at = FlyoutBase::target(flyout);
        assert!(shown_at.is_some() == target.is_some(), "{case}: a target");
        assert!(target.is_none_or(|target| shown_at.unwrap().ptr_eq(target)), "{case}: the target");
    }
}

#[test]
fn a_flyout_that_a_commit_shows_again_opens_after_the_close() {
    type Handler = fn(&Element, &Element, &Element);
    // The flyout, its target and another target; which target it has then.
    let cases: [(&str, Handler, Option<usize>); 5] = [
        ("the same target", |flyout, target, _| FlyoutBase::show_at(flyout, target).unwrap(), Some(0)),
        ("another target", |flyout, _, other| FlyoutBase::show_at(flyout, other).unwrap(), Some(1)),
        ("the last one counts", |flyout, target, other| {
            FlyoutBase::show_at(flyout, target).unwrap();
            FlyoutBase::show_at(flyout, other).unwrap();
        }, Some(1)),
        ("shown and hidden", |flyout, target, _| {
            FlyoutBase::show_at(flyout, target).unwrap();
            FlyoutBase::hide(flyout);
        }, None),
        ("the target leaves", |flyout, target, _| {
            FlyoutBase::show_at(flyout, target).unwrap();
            remove(&target.parent().unwrap(), target);
        }, None),
    ];
    for (case, handler, shown) in cases {
        let (window, flyout, number) = flyout_window();
        let (this, target, other) = (flyout.clone(), window.before.clone(), window.other.clone());
        once(move |_| handler(&this, &target, &other));
        FlyoutBase::hide(&flyout);
        assert!(ACTION.with_borrow(Option::is_none), "{case}: the handler ran");
        let target = shown.map(|index| [&window.before, &window.other][index]);
        window.assert_flyout(&flyout, &number, target, case);
        assert_eq!(CHANGES.take(), [(1.0, 7.0)], "{case}");
        let events = FLYOUT_EVENTS.take();
        assert_eq!(events.iter().filter(|event| **event == "Closed").count(), 1, "{case}: {events:?}");
        assert_eq!(events.last(), Some(&if shown.is_some() { "Opened" } else { "Closed" }), "{case}: {events:?}");
        // It works as before.
        FlyoutBase::hide(&flyout);
        window.assert_flyout(&flyout, &number, None, &format!("{case}, hidden"));
        FlyoutBase::show_at(&flyout, &window.other).unwrap();
        window.assert_flyout(&flyout, &number, Some(&window.other), &format!("{case}, shown"));
    }
}

/// The options of the call count when the flyout opens, and a wrong call fails at once.
#[test]
fn a_flyout_that_is_shown_again_keeps_the_options() {
    let (window, flyout, number) = flyout_window();
    let options = FlyoutShowOptions::create();
    FlyoutShowOptions::set_position(&options, Some(PointF { x: 100.0, y: 150.0 })).unwrap();
    FlyoutShowOptions::set_placement(&options, 5).expect("TopEdgeAlignedLeft");
    let failed = Rc::new(Cell::new(false));
    let (this, target, result) = (flyout.clone(), window.panel.clone(), Rc::clone(&failed));
    once(move |_| {
        let wrong = FlyoutShowOptions::create();
        FlyoutShowOptions::set_position(&wrong, Some(PointF { x: f32::NAN, y: 0.0 })).unwrap();
        result.set(FlyoutBase::show_at_with_options(&this, Some(&target), Some(&wrong)).is_err());
        FlyoutBase::show_at_with_options(&this, Some(&target), Some(&options)).unwrap();
    });
    FlyoutBase::hide(&flyout);
    assert!(failed.get(), "a position that is not a number");
    window.assert_flyout(&flyout, &number, Some(&window.panel), "with options");
    let popup = &VisualTreeHelper::get_open_popups(window.root())[0];
    let presenter = Popup::child(popup).unwrap();
    let bottom = Popup::vertical_offset(popup) + f64::from(UIElement::render_size(&presenter).height);
    assert_eq!((Popup::horizontal_offset(popup), bottom), (100.0, 150.0), "above the point");
}

/// A commit handler that shows the flyout at each close, with an Opened handler that hides it.
#[test]
fn a_flyout_that_is_shown_at_each_close_does_not_hang() {
    extern "C" fn edit_and_hide(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        let flyout = Weak::from_ref(sender).upgrade().expect("sender");
        if let Value::Object(number) = Flyout::content(&flyout) {
            TextBox::set_text(&input_of(&number), &format!("{}", NumberBox::value(&number) + 1.0)).unwrap();
        }
        FlyoutBase::hide(&flyout);
    }
    let (window, flyout, number) = flyout_window();
    let calls = Rc::new(Cell::new(0));
    let (this, target) = (flyout.clone(), window.before.clone());
    at_each_commit(&calls, Rc::new(move || FlyoutBase::show_at(&this, &target).unwrap()));
    FlyoutBase::hide(&flyout);
    assert_eq!(calls.get(), 1);
    window.assert_flyout(&flyout, &number, Some(&window.before), "shown again");

    FlyoutBase::add_opened_handler(&flyout, edit_and_hide, std::ptr::null_mut(), None);
    window.edit(&input_of(&number), "20");
    FlyoutBase::hide(&flyout);
    assert!(calls.get() < TOO_MANY, "the handlers call each other for ever");
    ACTION.set(None);
    window.assert_flyout(&flyout, &number, None, "hidden");
}

/// `Popup.Closed` comes before `Flyout.Closed`, when the flyout still counts as open.
#[test]
fn a_flyout_that_popup_closed_shows_again_opens_after_the_close() {
    extern "C" fn show(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        run_action(sender);
    }
    let (window, flyout, number) = flyout_window();
    let popup = VisualTreeHelper::get_open_popups(window.root()).remove(0);
    add_handler_record(&popup, EventIndex(EVENT_POPUP_CLOSED), show, std::ptr::null_mut(), None, false);
    // The edit is committed first.
    window.key(VK_ENTER);
    let (this, target) = (flyout.clone(), window.before.clone());
    once(move |_| FlyoutBase::show_at(&this, &target).unwrap());
    FlyoutBase::hide(&flyout);
    window.assert_flyout(&flyout, &number, Some(&window.before), "Popup.Closed");
    assert_eq!(FLYOUT_EVENTS.take(), ["Closing", "Closed", "Opened"]);
}

/// `Flyout.Closed` shows the flyout, alone and with a `Flyout.Opened` that hides it.
#[test]
fn a_flyout_that_flyout_closed_shows_again() {
    let (window, flyout, number) = flyout_window();
    let show = |target: &Element, hides: bool| {
        let target = target.clone();
        at_flyout_events(move |name, flyout| {
            match name {
                "Closed" => FlyoutBase::show_at(flyout, &target).unwrap(),
                "Opened" if hides => FlyoutBase::hide(flyout),
                _ => {}
            }
            false
        });
    };
    for (close, target) in [&window.other, &window.before, &window.other].into_iter().enumerate() {
        show(target, false);
        FlyoutBase::hide(&flyout);
        assert_eq!(FLYOUT_EVENTS.take(), ["Closing", "Closed", "Opened"], "close {close}");
        window.assert_flyout(&flyout, &number, Some(target), &format!("close {close}"));
    }

    show(&window.before, true);
    FlyoutBase::hide(&flyout);
    let once_more = ["Closing", "Closed", "Opened", "Closing", "Closed"];
    assert_eq!(FLYOUT_EVENTS.take(), once_more);
    window.assert_flyout(&flyout, &number, None, "hidden");
    FlyoutBase::show_at(&flyout, &window.other).unwrap();
    assert_eq!(FLYOUT_EVENTS.take(), [&["Opened"], &once_more[..]].concat(), "shown");
    window.assert_flyout(&flyout, &number, None, "shown");

    // Without the handlers it opens and closes as before.
    ON_FLYOUT_EVENT.set(None);
    FlyoutBase::show_at(&flyout, &window.other).unwrap();
    window.assert_flyout(&flyout, &number, Some(&window.other), "without handlers");
    FlyoutBase::hide(&flyout);
    window.assert_flyout(&flyout, &number, None, "without handlers");
    assert_eq!(FLYOUT_EVENTS.take(), ["Opened", "Closing", "Closed"]);
}

/// Two flyouts, each shown at an element of the other. A cancelled `Closing` is what makes this
/// possible: the second one stays open while the first one moves to it.
#[test]
fn flyouts_that_are_shown_at_each_other_can_be_hidden() {
    for hide_second in [false, true] {
        let window = window(&Button::create());
        let targets = [Button::create(), Button::create()];
        let flyouts = targets.each_ref().map(|target| {
            let content = Grid::create();
            support::append_child(&content, target);
            flyout_with(&content)
        });
        FlyoutBase::show_at(&flyouts[0], &window.before).unwrap();
        window.idle();
        FlyoutBase::show_at(&flyouts[1], &targets[0]).unwrap();
        window.idle();
        let second = flyouts[1].clone();
        at_flyout_events(move |name, flyout| name == "Closing" && flyout.ptr_eq(&second));
        FlyoutBase::show_at(&flyouts[0], &targets[1]).unwrap();
        window.idle();
        for (flyout, target) in flyouts.iter().zip([&targets[1], &targets[0]]) {
            assert!(FlyoutBase::is_open(flyout) && is_live(target), "both are open");
            assert!(FlyoutBase::target(flyout).is_some_and(|shown_at| shown_at.ptr_eq(target)), "at each other");
        }

        FLYOUT_EVENTS.take();
        at_flyout_events(|_, _| false);
        FlyoutBase::hide(&flyouts[usize::from(hide_second)]);
        assert_eq!(FLYOUT_EVENTS.take(), ["Closing", "Closing", "Closed", "Closed"], "second: {hide_second}");
        window.idle();
        assert!(!flyouts.iter().any(|flyout| FlyoutBase::is_open(flyout)), "second: {hide_second}");
        assert_eq!(VisualTreeHelper::get_open_popups(window.root()).len(), 0);
        ON_FLYOUT_EVENT.set(None);
    }
}

/// A `Closing` that is cancelled keeps the flyout open, also when its handler hides it. The next `Hide`
/// closes it.
#[test]
fn a_flyout_can_be_hidden_after_a_cancelled_closing() {
    let (window, flyout, number) = flyout_window();
    for (hides, cancels) in [(false, true), (true, true), (true, false)] {
        let case = format!("the handler hides: {hides}, cancels: {cancels}");
        at_flyout_events(move |name, flyout| {
            if name == "Closing" && hides {
                FlyoutBase::hide(flyout);
            }
            name == "Closing" && cancels
        });
        FlyoutBase::hide(&flyout);
        let events: &[&str] = if cancels { &["Closing"] } else { &["Closing", "Closed"] };
        assert_eq!(FLYOUT_EVENTS.take(), events, "{case}");
        window.assert_flyout(&flyout, &number, cancels.then_some(&window.before), &case);
    }
    ON_FLYOUT_EVENT.set(None);
    FlyoutBase::show_at(&flyout, &window.before).unwrap();
    at_flyout_events(|name, _| name == "Closing");
    FlyoutBase::hide(&flyout);
    window.assert_flyout(&flyout, &number, Some(&window.before), "cancelled");
    ON_FLYOUT_EVENT.set(None);
    FlyoutBase::hide(&flyout);
    window.assert_flyout(&flyout, &number, None, "a later Hide");
}

// ---- Hosts of one child whose handlers set another child while the old one leaves ---------------

fn content_template(cx: &mut TemplateContext) -> Element {
    let root = Grid::create();
    let presenter = ContentPresenter::create();
    let content = PropertyIndex(PROP_CONTENTCONTROL_CONTENT);
    cx.template_bind(&presenter, PropertyIndex(PROP_CONTENTPRESENTER_CONTENT), content);
    support::append_child(&root, &presenter);
    root
}

/// The two parts that `SplitView`'s template has for its content.
fn split_view_template(cx: &mut TemplateContext) -> Element {
    let root = StackPanel::create();
    for property in [PROP_SPLITVIEW_PANE, PROP_SPLITVIEW_CONTENT] {
        let border = Border::create();
        cx.template_bind(&border, PropertyIndex(PROP_BORDER_CHILD), PropertyIndex(property));
        support::append_child(&root, &border);
    }
    root
}

fn templated(control: Element, template: fn(&mut TemplateContext) -> Element) -> Element {
    let template = ControlTemplate::create_for_target(control.type_index(), TemplateFactory::new(template));
    Control::set_template(&control, Some(&template)).expect("Template");
    control
}

/// The value that the handler sets last is the child, and no other child stays live or keeps a
/// parent.
#[test]
fn a_handler_may_set_another_child_while_the_old_one_leaves() {
    const OLD: Option<usize> = Some(0);
    const NEW: Option<usize> = Some(1);
    const OTHER: Option<usize> = Some(2);
    type Host = (&'static str, fn() -> Element, u32);
    let hosts: [Host; 12] = [
        ("Border", Border::create, PROP_BORDER_CHILD),
        ("Viewbox", Viewbox::create, PROP_VIEWBOX_CHILD),
        ("UserControl", UserControl::create, PROP_USERCONTROL_CONTENT),
        ("ContentControl", ContentControl::create, PROP_CONTENTCONTROL_CONTENT),
        ("ContentControl with a template", || templated(ContentControl::create(), content_template), PROP_CONTENTCONTROL_CONTENT),
        ("ContentPresenter", ContentPresenter::create, PROP_CONTENTPRESENTER_CONTENT),
        ("Frame", Frame::create, PROP_CONTENTCONTROL_CONTENT),
        ("SplitView.Pane", || templated(SplitView::create(), split_view_template), PROP_SPLITVIEW_PANE),
        ("SplitView.Content", || templated(SplitView::create(), split_view_template), PROP_SPLITVIEW_CONTENT),
        ("Popup", Popup::create, PROP_POPUP_CHILD),
        ("Flyout", Flyout::create, PROP_FLYOUT_CONTENT),
        ("a closed Popup", Popup::create, PROP_POPUP_CHILD),
    ];
    let handlers: [&[Option<usize>]; 6] =
        [&[], &[OTHER], &[OLD], &[None], &[OTHER, NEW], &[OTHER, OLD]];
    let mut failures = Vec::new();
    for (name, create, property) in hosts {
        for new in [NEW, None] {
            for handler in handlers {
                let case = format!("{name}: set {new:?}, the handler sets {handler:?}");
                let window = window(&Button::create());
                let host = create();
                if name != "Flyout" {
                    support::append_child(&window.page, &host);
                }
                let number = number_box(1.0);
                let all = [number.clone(), Button::create(), Button::create()];
                let set = {
                    let (host, all) = (host.clone(), all.clone());
                    move |child: Option<usize>| {
                        let value = child.map_or(Value::Null, |child| Value::Object(all[child].clone()));
                        host.set_value(PropertyIndex(property), value).is_ok()
                    }
                };
                let mut check = |child: Option<usize>, when: &str| {
                    window.idle();
                    let shown = child.is_some() && name != "a closed Popup";
                    let live = all.each_ref().map(is_live);
                    let parents = all.each_ref().map(|element| element.parent().is_some());
                    let expected = [0, 1, 2].map(|index| Some(index) == child);
                    if live != expected.map(|is_child| is_child && shown) || parents != expected {
                        failures.push(format!("{case}, {when}: live {live:?}, parents {parents:?}"));
                    }
                };
                assert!(set(OLD), "{case}");
                if name == "Popup" {
                    Popup::set_is_open(&host, true).expect("IsOpen");
                }
                if name == "Flyout" {
                    FlyoutBase::show_at(&host, &window.before).expect("ShowAt");
                }
                check(OLD, "before");
                if name != "a closed Popup" {
                    window.edit(&input_of(&number), "7");
                }
                let (nested, ok) = (set.clone(), Rc::new(Cell::new(true)));
                let result = Rc::clone(&ok);
                once(move |_| {
                    for child in handler {
                        result.set(nested(*child) && result.get());
                    }
                });
                assert!(set(new), "{case}");
                let ran = ACTION.take().is_none();
                assert_eq!(ran, name != "a closed Popup", "{case}: the handler ran");
                let last = if ran { handler.last().copied().unwrap_or(new) } else { new };
                check(last, if ok.get() { "after" } else { "after, refused" });
                // The host works as before.
                for child in [OTHER, OLD, NEW, None] {
                    let when = if set(child) { "later" } else { "later, refused" };
                    check(child, when);
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

/// A template with a NumberBox, or with a part that shows the content of the control.
fn number_part_template(cx: &mut TemplateContext) -> Element {
    let number = number_box(1.0);
    cx.register_name("Number", &number).expect("Number");
    number
}

fn content_part_template(cx: &mut TemplateContext) -> Element {
    let border = Border::create();
    cx.template_bind(&border, PropertyIndex(PROP_BORDER_CHILD), PropertyIndex(PROP_CONTENTCONTROL_CONTENT));
    cx.register_name("Part", &border).expect("Part");
    border
}

/// A template that a handler applies while the old one leaves keeps its parts and bindings.
#[test]
fn a_handler_may_apply_a_template_while_the_old_one_leaves() {
    for apply in [false, true] {
        let window = window(&Button::create());
        let control = templated(ContentControl::create(), number_part_template);
        support::append_child(&window.page, &control);
        window.idle();
        let number = Control::get_template_child(&control, "Number").expect("Number");
        window.edit(&input_of(&number), "7");
        let target = control.clone();
        once(move |_| {
            let target = templated(target.clone(), content_part_template);
            if apply {
                let _ = Control::apply_template(&target);
            }
        });
        Control::set_template(&control, None).expect("Template");
        assert!(ACTION.take().is_none(), "{apply}: the handler ran");
        window.idle();
        assert!(!is_live(&number) && number.parent().is_none(), "{apply}: the old part");
        let part = Control::get_template_child(&control, "Part");
        assert!(part.as_ref().is_some_and(is_live), "{apply}: the new part");
        let content = Button::create();
        ContentControl::set_content(&control, Value::Object(content.clone())).expect("Content");
        window.idle();
        assert!(content.parent().is_some_and(|parent| parent.ptr_eq(part.as_ref().unwrap())), "{apply}: bound");
        assert!(is_live(&content), "{apply}");
    }
}

fn wide_panel(_: &mut TemplateContext) -> Element {
    let panel = StackPanel::create();
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    panel
}

fn grid_panel(_: &mut TemplateContext) -> Element {
    Grid::create()
}

/// The items are in the panel that the handler sets last, once.
#[test]
fn a_handler_may_set_the_items_panel_while_the_old_one_leaves() {
    let window = window(&Button::create());
    let control = ItemsControl::create();
    let (number, other) = (number_box(1.0), Button::create());
    for item in [&other, &number] {
        ItemCollection::append(&ItemsControl::items(&control), Value::Object(item.clone()));
    }
    support::append_child(&window.page, &control);
    window.idle();
    window.edit(&input_of(&number), "7");
    let target = control.clone();
    once(move |_| {
        let template = ItemsPanelTemplate::create(TemplateFactory::new(grid_panel));
        let _ = ItemsControl::set_items_panel(&target, Some(&template));
    });
    let template = ItemsPanelTemplate::create(TemplateFactory::new(wide_panel));
    ItemsControl::set_items_panel(&control, Some(&template)).expect("ItemsPanel");
    assert!(ACTION.take().is_none(), "the handler ran");
    window.idle();
    let presenter = ItemsControl::items_presenter(&control).expect("ItemsPresenter");
    let panel = ItemsPresenter::items_panel(&presenter).expect("the panel");
    assert!(panel.type_index() == Grid::create().type_index() && is_live(&panel));
    for item in [&other, &number] {
        assert!(is_live(item) && has_child(&panel, item));
    }
    assert_eq!(UIElementCollection::size(&Panel::children(&panel).unwrap()), 2);
}

/// The repeater takes each property that a handler sets while the elements of the old source leave.
#[test]
fn a_handler_may_change_the_repeater_while_its_elements_leave() {
    let cases = [
        ("ItemsSource", [false, true, false]),
        ("Layout", [false, false, true]),
        ("ItemTemplate", [false; 3]),
        ("a layout pass", [false, false, true]),
    ];
    for (what, live) in cases {
        let window = window(&Button::create());
        let repeater = ItemsRepeater::create();
        let source = |items: &[&Element]| {
            let values = items.iter().map(|item| Value::Object((*item).clone())).collect();
            Value::Object(ItemsSourceView::from_values(values))
        };
        let number = number_box(1.0);
        let others = [Button::create(), Button::create(), Button::create()];
        ItemsRepeater::set_items_source(&repeater, source(&[&others[0], &number])).expect("ItemsSource");
        support::append_child(&window.page, &repeater);
        window.idle();
        window.edit(&input_of(&number), "7");
        let (target, next) = (repeater.clone(), source(&[&others[1]]));
        let layout = StackLayout::create();
        let (set_layout, root) = (layout.clone(), window.root.clone());
        once(move |_| {
            let _ = match what {
                "ItemsSource" => ItemsRepeater::set_items_source(&target, next.clone()),
                "Layout" => ItemsRepeater::set_layout(&target, Some(&set_layout)),
                "a layout pass" => {
                    let _ = uno_element::update_layout(root.as_ref().expect("the window is open"));
                    Ok(())
                }
                _ => {
                    let template = DataTemplate::create(TemplateFactory::new(grid_panel));
                    ItemsRepeater::set_item_template(&target, Some(&template))
                }
            };
        });
        ItemsRepeater::set_items_source(&repeater, source(&[&others[2]])).expect("ItemsSource");
        assert!(ACTION.take().is_none(), "{what}: the handler ran");
        window.idle();
        assert_eq!(others.each_ref().map(is_live), live, "{what}");
        assert!(!is_live(&number), "{what}");
        let shown = ItemsRepeater::try_get_element(&repeater, 0).expect("an element");
        assert!(is_live(&shown), "{what}");
        assert_eq!(shown.type_index() == Grid::create().type_index(), what == "ItemTemplate", "{what}");
        // The new layout is the one that hears of the next change.
        if what == "Layout" {
            StackLayout::set_spacing(&layout, 5.0).expect("Spacing");
        }
        ItemsRepeater::set_items_source(&repeater, source(&[&others[0], &others[1]])).expect("ItemsSource");
        window.idle();
        assert!(ItemsRepeater::try_get_element(&repeater, 1).is_some_and(|element| is_live(&element)), "{what}: later");
    }
}

thread_local! {
    /// The elements of `ItemsRepeater.ElementClearing`.
    static CLEARED: RefCell<Vec<Element>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn on_element_clearing(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let element = ItemsRepeaterElementClearingEventArgs::element(args.payload::<Element>().expect("args")).expect("element");
    CLEARED.with_borrow_mut(|log| log.push(element));
}

fn cleared(element: &Element) -> usize {
    CLEARED.with_borrow(|log| log.iter().filter(|entry| entry.ptr_eq(element)).count())
}

/// Runs `act` in a handler and gives the message of its panic. A panic that leaves the handler ends the
/// process.
fn panic_of(act: impl FnOnce()) -> Option<String> {
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(act));
    caught.err().map(|payload| match payload.downcast::<String>() {
        Ok(message) => *message,
        Err(payload) => payload.downcast::<&str>().map_or("a panic".into(), |message| message.to_string()),
    })
}

/// What the commit handler does with the repeater while its `Layout` changes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum InHandler {
    ItemsSource,
    Collection,
    LayoutPass,
    Layout,
    ItemTemplate,
}

/// Changes `Layout` from a `StackLayout`, or from the default one, to a `StackLayout`. The new one finds
/// the state of the old one, if app code comes in too early.
fn change_the_layout_while_a_handler_acts(action: InHandler, from_default: bool) {
    let case = format!("{action:?}, from the default layout: {from_default}");
    let window = window(&Button::create());
    let repeater = ItemsRepeater::create();
    let source = |items: &[&Element]| {
        let items_source = ItemCollection::create();
        for item in items {
            ItemCollection::append(&items_source, Value::Object((*item).clone()));
        }
        items_source
    };
    let number = number_box(1.0);
    let others = [Button::create(), Button::create(), Button::create()];
    let first = source(&[&others[0], &number]);
    if !from_default {
        ItemsRepeater::set_layout(&repeater, Some(&StackLayout::create())).expect("Layout");
    }
    ItemsRepeater::set_items_source(&repeater, Value::Object(first.clone())).expect("ItemsSource");
    add_handler_record(
        &repeater,
        EventIndex(EVENT_ITEMSREPEATER_ELEMENTCLEARING),
        on_element_clearing,
        std::ptr::null_mut(),
        None,
        false,
    );
    support::append_child(&window.page, &repeater);
    window.idle();
    // An element with the focus is pinned and stays, so the edit has none.
    TextBox::set_text(&input_of(&number), "7").expect("Text");
    CLEARED.take();

    let layouts = [StackLayout::create(), StackLayout::create()];
    let next = source(&[&others[1]]);
    let panic = Rc::new(RefCell::new(None));
    let (target, set_layout, root, result) =
        (repeater.clone(), layouts[1].clone(), window.root.clone(), Rc::clone(&panic));
    let (collection, added) = (first.clone(), others[1].clone());
    once(move |_| {
        result.replace(panic_of(|| match action {
            InHandler::ItemsSource => {
                ItemsRepeater::set_items_source(&target, Value::Object(next.clone())).expect("ItemsSource");
            }
            InHandler::Collection => {
                ItemCollection::append(&collection, Value::Object(added.clone()));
            }
            InHandler::LayoutPass => {
                let _ = uno_element::update_layout(root.as_ref().expect("the window is open"));
            }
            InHandler::Layout => ItemsRepeater::set_layout(&target, Some(&set_layout)).expect("Layout"),
            InHandler::ItemTemplate => {
                let template = DataTemplate::create(TemplateFactory::new(grid_panel));
                ItemsRepeater::set_item_template(&target, Some(&template)).expect("ItemTemplate");
            }
        }));
    });
    ItemsRepeater::set_layout(&repeater, Some(&layouts[0])).expect("Layout");
    assert!(ACTION.take().is_none(), "{case}: the handler ran");
    assert_eq!(panic.take(), None, "{case}: the panic in the handler");
    assert_eq!([&others[0], &number].map(cleared), [1, 1], "{case}: each element is cleared once");

    let assert_shown = |expected: &[&Element], when: &str| {
        window.idle();
        for index in 0..expected.len().max(3) {
            let shown = ItemsRepeater::try_get_element(&repeater, index as i32);
            let right = match (&shown, expected.get(index)) {
                (Some(shown), Some(expected)) => is_live(shown) && shown.ptr_eq(expected),
                (None, None) => true,
                _ => false,
            };
            assert!(right, "{case}, {when}: element {index}, shown: {}", shown.is_some());
        }
        for (index, element) in others.iter().chain([&number]).enumerate() {
            let expected = expected.iter().any(|shown| shown.ptr_eq(element));
            assert_eq!(is_live(element), expected, "{case}, {when}: {index} is live");
        }
    };
    match action {
        InHandler::ItemsSource => assert_shown(&[&others[1]], "after"),
        InHandler::Collection => assert_shown(&[&others[0], &number, &others[1]], "after"),
        InHandler::LayoutPass | InHandler::Layout => assert_shown(&[&others[0], &number], "after"),
        InHandler::ItemTemplate => {
            window.idle();
            for index in 0..2 {
                let shown = ItemsRepeater::try_get_element(&repeater, index).expect("an element");
                assert!(is_live(&shown) && shown.type_index() == Grid::create().type_index(), "{case}: {index}");
            }
            ItemsRepeater::set_item_template(&repeater, None).expect("ItemTemplate");
        }
    }

    // The repeater still hears of its properties, and of those of the layout that was set last.
    let later = source(&[&others[0], &others[2]]);
    ItemsRepeater::set_items_source(&repeater, Value::Object(later.clone())).expect("ItemsSource");
    assert_shown(&[&others[0], &others[2]], "another source");
    ItemCollection::append(&later, Value::Object(number.clone()));
    assert_shown(&[&others[0], &others[2], &number], "another item");
    let last = &layouts[usize::from(action == InHandler::Layout)];
    let top = || UIElement::transform_to_visual(&others[2], Some(&repeater)).offset_y;
    let before = top();
    StackLayout::set_spacing(last, 5.0).expect("Spacing");
    window.idle();
    assert_eq!(top() - before, 5.0, "{case}: the last layout has the elements");
}

/// Every action of an app that runs while the elements of the old layout are cleared.
#[test]
fn a_handler_may_change_the_repeater_while_its_layout_changes() {
    for from_default in [false, true] {
        for action in [InHandler::ItemsSource, InHandler::LayoutPass, InHandler::Layout, InHandler::ItemTemplate] {
            change_the_layout_while_a_handler_acts(action, from_default);
        }
    }
}

/// The event of a collection comes through `extern "C"` functions, which turn a panic into an abort. So
/// this test runs itself in a process of its own.
#[test]
fn a_handler_may_change_the_collection_while_the_layout_changes() {
    const CHILD: &str = "UNO_LOST_EDITS_CHILD";
    if std::env::var_os(CHILD).is_some() {
        for from_default in [false, true] {
            change_the_layout_while_a_handler_acts(InHandler::Collection, from_default);
        }
        return;
    }
    let mut child = std::process::Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--exact", "a_handler_may_change_the_collection_while_the_layout_changes", "--nocapture"])
        .env(CHILD, "1")
        // Its result lines do not belong in the log of this run. A panic goes to stderr.
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("the child process");
    for _ in 0..600 {
        if let Some(status) = child.try_wait().expect("its status") {
            assert!(status.success(), "the child ended with {status}");
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    child.kill().expect("the child ends");
    panic!("the child did not end within a minute");
}

/// An element with the focus is pinned. It is not cleared with the others, keeps the focus, and the new
/// layout takes it as it is.
#[test]
fn a_change_of_the_layout_keeps_the_pinned_element() {
    let window = window(&Button::create());
    let repeater = ItemsRepeater::create();
    let (focused, number) = (Button::create(), number_box(1.0));
    let values = [&number, &focused].map(|item| Value::Object(item.clone())).to_vec();
    ItemsRepeater::set_items_source(&repeater, Value::Object(ItemsSourceView::from_values(values))).expect("ItemsSource");
    add_handler_record(
        &repeater,
        EventIndex(EVENT_ITEMSREPEATER_ELEMENTCLEARING),
        on_element_clearing,
        std::ptr::null_mut(),
        None,
        false,
    );
    support::append_child(&window.page, &repeater);
    window.idle();
    TextBox::set_text(&input_of(&number), "7").expect("Text");
    window.focus(&focused);
    window.idle();
    let pinned = || ItemsRepeater::virtualization_info(&repeater, &focused).expect("an element").is_pinned();
    assert!(pinned(), "before");
    CLEARED.take();
    let panic = Rc::new(RefCell::new(None));
    let (target, result) = (repeater.clone(), Rc::clone(&panic));
    once(move |_| {
        let set = || ItemsRepeater::set_layout(&target, Some(&StackLayout::create())).expect("Layout");
        result.replace(panic_of(set));
    });
    ItemsRepeater::set_layout(&repeater, Some(&StackLayout::create())).expect("Layout");
    assert!(ACTION.take().is_none(), "the handler ran");
    assert_eq!(panic.take(), None, "the panic in the handler");
    assert_eq!([&number, &focused].map(cleared), [1, 0]);
    window.idle();
    assert_eq!(cleared(&focused), 0);
    assert!(pinned() && is_live(&focused) && is_live(&number), "after");
    assert_eq!(UIElement::focus_state(&focused), FocusState::Keyboard);
    let shown = ItemsRepeater::try_get_element(&repeater, 1).expect("an element");
    assert!(shown.ptr_eq(&focused));
}

// ---- Hosts with a state of their own that goes on after the old elements have left -------------

/// `NotifyNavigation` refuses a navigation inside another one (Frame_Partial.cpp:243-247), so a
/// handler of the page that leaves does not move the frame to a page that its history lacks.
#[test]
fn a_handler_may_navigate_while_the_old_page_leaves() {
    for back in [false, true] {
        let frame = Frame::create();
        let window = window(&frame);
        let page_type = TypeIndex(TYPE_PAGE);
        for _ in 0..2 {
            assert_eq!(Frame::navigate(&frame, page_type, None), Ok(true));
        }
        let Value::Object(page) = Frame::content(&frame) else { panic!("a page") };
        let number = number_box(1.0);
        page.set_value(PropertyIndex(PROP_USERCONTROL_CONTENT), Value::Object(number.clone())).expect("Content");
        window.idle();
        window.edit(&input_of(&number), "7");
        let (target, result) = (frame.clone(), Rc::new(Cell::new(None)));
        let seen = Rc::clone(&result);
        once(move |_| {
            seen.set(Some(if back {
                Frame::go_back(&target).is_ok()
            } else {
                Frame::navigate(&target, page_type, None).is_ok()
            }));
        });
        assert_eq!(Frame::navigate(&frame, page_type, None), Ok(true));
        assert!(result.get().is_some(), "{back}: the handler ran");
        window.idle();
        let Value::Object(shown) = Frame::content(&frame) else { panic!("a page") };
        assert!(is_live(&shown) && !shown.ptr_eq(&page) && !is_live(&page));
        assert_eq!(Frame::back_stack_depth(&frame), 2);
        for depth in [1, 0] {
            assert_eq!(Frame::go_back(&frame), Ok(()));
            window.idle();
            assert_eq!(Frame::back_stack_depth(&frame), depth);
        }
    }
}

/// The panel has the containers of the items, in order, whatever the handler does with `Items`.
#[test]
fn a_handler_may_change_the_items_while_a_container_leaves() {
    type Handler = fn(&Element, &[Element; 4]);
    let handlers: [(&str, Handler); 5] = [
        ("append", |items, all| { ItemCollection::append(items, Value::Object(all[3].clone())); }),
        ("remove the first", |items, all| { ItemCollection::remove(items, &Value::Object(all[0].clone())); }),
        ("remove the last", |items, all| { ItemCollection::remove(items, &Value::Object(all[2].clone())); }),
        ("put back", |items, all| { ItemCollection::append(items, Value::Object(all[1].clone())); }),
        ("clear", |items, _| ItemCollection::clear(items)),
    ];
    let mut failures = Vec::new();
    for clear in [false, true] {
        for (case, handler) in handlers {
            let window = window(&Button::create());
            let control = ItemsControl::create();
            let items = ItemsControl::items(&control);
            let number = number_box(1.0);
            let all = [Button::create(), number.clone(), Button::create(), Button::create()];
            for item in &all[..3] {
                ItemCollection::append(&items, Value::Object(item.clone()));
            }
            support::append_child(&window.page, &control);
            window.idle();
            window.edit(&input_of(&number), "7");
            let (target, handled) = (items.clone(), all.clone());
            once(move |_| handler(&target, &handled));
            if clear {
                ItemCollection::clear(&items);
            } else {
                ItemCollection::remove(&items, &Value::Object(number.clone()));
            }
            let ran = ACTION.take().is_none();
            window.idle();
            let presenter = ItemsControl::items_presenter(&control).expect("ItemsPresenter");
            let panel = ItemsPresenter::items_panel(&presenter).expect("the panel");
            let children = Panel::children(&panel).expect("children");
            let index = |value: &Value| all.iter().position(|item| Value::Object(item.clone()) == *value);
            let shown: Vec<_> = (0..UIElementCollection::size(&children))
                .map(|at| index(&UIElementCollection::get_at(&children, at).unwrap()))
                .collect();
            let expected: Vec<_> = (0..ItemCollection::size(&items))
                .map(|at| index(&ItemCollection::get_at(&items, at).unwrap()))
                .collect();
            let live: Vec<_> = (0..4).filter(|at| is_live(&all[*at])).collect();
            let mut sorted: Vec<_> = expected.iter().flatten().copied().collect();
            sorted.sort();
            if !ran || shown != expected || live != sorted {
                failures.push(format!("{case}, clear {clear}: ran {ran}, items {expected:?}, shown {shown:?}, live {live:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
