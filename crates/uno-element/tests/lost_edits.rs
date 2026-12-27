//! An edit that is not committed yet is not lost when its page leaves the live tree (CTRL-02,
//! TREE-03): the number typed into a NumberBox and the text typed into an editable ComboBox.
//!
//! WinUI commits both in the LostFocus of the control that leaves (Control.cpp:372-396,
//! eventmgr.cpp:1083-1107, NumberBox.cpp `OnNumberBoxLostFocus`, ComboBox_Partial.cpp:2384-2395).
//! The port drops that event for an element outside the live tree and commits while it leaves
//! (`tracking/deviations/09-26-binding-lost-focus.md`).

mod support;

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_binding::{
    BindableObject, Binding, BindingMode, ExternalObjectReference, PropertyChangeFn, SourceError,
    set_binding,
};
use uno_dispatch::DispatcherQueue;
use uno_element::text_editing::number_box::{
    NumberBoxValueChangedEventArgs, VALIDATION_MODE_DISABLED,
};
use uno_element::text_editing::number_box_parser::NumberBoxFormatter;
use uno_element::text_editing::{NumberBox, TextBox};
use uno_element::{
    Button, ContentRoot, Control, ControlTemplate, EventIndex, FocusState, Frame, Grid, Page,
    Panel, RoutedEventArgs, StackPanel, TemplateContext, TemplateFactory, UIElement,
    UIElementCollection, window_input,
};
use uno_host::HostCallbacks;
use uno_host::input_event::{InputEvent, InputKind};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_NUMBERBOX_VALUECHANGED, PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_NUMBERBOX_VALIDATIONMODE,
    PROP_NUMBERBOX_VALUE, TYPE_NUMBERBOX, TYPE_PAGE,
};
use uno_props::events::add_handler_record;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

type Element = Strong<DependencyObject>;

const VK_ENTER: u32 = 13;

extern "C" fn noop(_: *mut c_void) {}

// ---- A window with a page -----------------------------------------------------------------------

/// A window of `[first, page [before, editor], other]`.
struct Window {
    root: Option<ContentRoot>,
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
    let window = Window { root: Some(root), queue, panel, page, before, editor: editor.clone(), other };
    window.idle();
    window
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
            assert!(uno_element::live_tree::is_live(element), "elsewhere: {elsewhere}");
        }
        window.edit(&input_of(&number), "8");
        window.focus(&after);
        window.idle();
        assert_eq!(source.writes(), [Value::F64(7.0), Value::F64(8.0)], "the page still works");
    }
}

#[test]
fn a_handler_may_put_the_root_visual_back() {
    let (window, number, source) = number_window();
    let Window { root, queue, panel, page, before, editor, other } = window;
    let root = Rc::new(root.unwrap());
    let input = input_of(&number);
    UIElement::focus(&input, FocusState::Keyboard);
    TextBox::set_text(&input, "7").unwrap();
    let (weak, old) = (Rc::downgrade(&root), panel.clone());
    once(move |_| weak.upgrade().unwrap().set_root_visual(Some(old.clone())).unwrap());
    let replacement = Button::create();
    root.set_root_visual(Some(replacement.clone())).unwrap();
    queue.pump(0).unwrap();
    assert_eq!(source.writes(), [Value::F64(7.0)]);
    for element in [&panel, &page, &before, &editor, &input, &other] {
        assert!(uno_element::live_tree::is_live(element));
    }
    assert!(!uno_element::live_tree::is_live(&replacement), "the handler's root visual stays");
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
