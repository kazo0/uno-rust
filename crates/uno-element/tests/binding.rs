//! `{Binding}` on real elements (BIND-01): DataContext propagation through panels and borders,
//! DataContext bindings that feed the inherited value, activation on live Enter, and the
//! LostFocus update trigger with real focus, typing and removal.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BindingExpression_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Binder.cs
//!
//! Ported rows (these inventories are cited by `border.rs` and `tests/inheritance.rs`):
//! `Given_Border.Check_DataContext_Propagation` and
//! `Given_DependencyProperty.DataContext.When_DataContext_Binding{,_Two_Levels}`. Uno's
//! `MyObject.InnerObject` chain is a `Border.Child` chain (the tree link that carries
//! inheritance here); the anonymous `new { a = 42 }` objects are Rust view-models.

mod support;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr;
use std::rc::Rc;

use uno_base::Strong;
use uno_binding::{
    BindableObject, Binding, BindingMode, ExternalObjectReference, PropertyChangeFn,
    RelativeSource, RelativeSourceMode, SourceError, UpdateSourceTrigger, get_binding_expression,
    set_binding,
};
use uno_dispatch::DispatcherQueue;
use uno_element::text_editing::{PasswordBox, TextBox};
use uno_element::{
    Border, ContentControl, ContentRoot, FocusState, Grid, Panel, StackPanel, TextBlock, UIElement,
    UIElementCollection, window_input,
};
use uno_host::HostCallbacks;
use uno_host::input_event::{InputEvent, InputKind};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_PASSWORDBOX_PASSWORD,
    PROP_TEXTBLOCK_TEXT, PROP_TEXTBOX_PLACEHOLDERTEXT, PROP_TEXTBOX_TEXT,
};
use uno_props::diagnostics::{DiagnosticKind, take_records};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

extern "C" fn noop(_: *mut c_void) {}

fn queue() -> DispatcherQueue {
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    })
}

fn data_context() -> PropertyIndex {
    PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)
}

/// A read-only CLR-style object (`new { a = 42 }`, `MyContext`): fixed fields, no
/// notifications.
struct Anonymous {
    fields: RefCell<BTreeMap<&'static str, Value>>,
}

impl Anonymous {
    fn value(fields: &[(&'static str, Value)]) -> Value {
        let object = Rc::new(Anonymous {
            fields: RefCell::new(fields.iter().cloned().collect()),
        });
        Value::Object(ExternalObjectReference::wrap(object))
    }
}

impl BindableObject for Anonymous {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        Ok(self.fields.borrow().get(name).cloned())
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}
}

fn chain(levels: usize) -> Vec<Strong<DependencyObject>> {
    let nodes: Vec<Strong<DependencyObject>> = (0..levels).map(|_| Border::create()).collect();
    for pair in nodes.windows(2) {
        Border::set_child(&pair[0], Some(&pair[1])).unwrap();
    }
    nodes
}

#[test]
fn check_data_context_propagation() {
    let _queue = queue();
    let tb = TextBlock::create();
    let text = PropertyIndex(PROP_TEXTBLOCK_TEXT);
    set_binding(&tb, text, &Binding::with_path("TestText"));
    let sut = Border::create();
    Border::set_child(&sut, Some(&tb)).unwrap();

    let root = Grid::create();
    root.set_value(data_context(), Anonymous::value(&[("TestText", Value::Str(Rc::from("Vampire squid")))]))
        .unwrap();
    let children = Panel::children(&root).expect("grid children");
    UIElementCollection::append(&children, Value::Object(sut.clone())).unwrap();

    let content_root = ContentRoot::new();
    content_root.set_root_visual(Some(root.clone())).unwrap();
    assert_eq!(tb.get_value(text), Value::Str(Rc::from("Vampire squid")));
}

#[test]
fn when_data_context_binding() {
    let nodes = chain(3);
    let (sut, level1, level2) = (&nodes[0], &nodes[1], &nodes[2]);
    let dc = Anonymous::value(&[("a", Value::I32(42))]);
    sut.set_value(data_context(), dc.clone()).unwrap();
    assert_eq!(level1.get_value(data_context()), dc);
    assert_eq!(level2.get_value(data_context()), dc);

    set_binding(level1, data_context(), &Binding::with_path("a"));
    assert_eq!(level1.get_value(data_context()), Value::I32(42));
    assert_eq!(level2.get_value(data_context()), Value::I32(42));

    sut.set_value(data_context(), Value::Null).unwrap();
    assert_eq!(level1.get_value(data_context()), Value::Null);
    assert_eq!(level2.get_value(data_context()), Value::Null);
}

#[test]
fn when_data_context_binding_two_levels() {
    let nodes = chain(4);
    let (sut, level1, level2, level3) = (&nodes[0], &nodes[1], &nodes[2], &nodes[3]);
    let dca = Anonymous::value(&[("b", Value::I32(42))]);
    let dc = Anonymous::value(&[("a", dca.clone())]);
    sut.set_value(data_context(), dc.clone()).unwrap();
    for level in [level1, level2, level3] {
        assert_eq!(level.get_value(data_context()), dc);
    }

    set_binding(level1, data_context(), &Binding::with_path("a"));
    for level in [level1, level2, level3] {
        assert_eq!(level.get_value(data_context()), dca);
    }

    set_binding(level2, data_context(), &Binding::with_path("b"));
    assert_eq!(level1.get_value(data_context()), dca);
    assert_eq!(level2.get_value(data_context()), Value::I32(42));
    assert_eq!(level3.get_value(data_context()), Value::I32(42));

    sut.set_value(data_context(), Value::Null).unwrap();
    for level in [level1, level2, level3] {
        assert_eq!(level.get_value(data_context()), Value::Null);
    }
}

// ---- The LostFocus update trigger (BindingExpression_Partial.cpp:355-374, 1567-1643) ----

const TEXT: PropertyIndex = PropertyIndex(PROP_TEXTBOX_TEXT);

fn str(value: &str) -> Value {
    Value::Str(Rc::from(value))
}

/// A source with one property, "Name", that counts its sets.
struct Source {
    name: RefCell<Value>,
    sets: Cell<u32>,
    on_set: RefCell<Option<Box<dyn Fn()>>>,
}

impl Source {
    fn new() -> Rc<Self> {
        Rc::new(Source {
            name: RefCell::new(str("")),
            sets: Cell::new(0),
            on_set: RefCell::new(None),
        })
    }

    fn wrap(self: &Rc<Self>) -> Value {
        Value::Object(ExternalObjectReference::wrap(self.clone()))
    }

    /// The number of sets and the current value.
    fn state(&self) -> (u32, String) {
        let Value::Str(name) = &*self.name.borrow() else {
            panic!("Name is a string");
        };
        (self.sets.get(), name.to_string())
    }
}

impl BindableObject for Source {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        Ok((name == "Name").then(|| self.name.borrow().clone()))
    }

    fn set(&self, _name: &str, value: Value) -> Result<(), SourceError> {
        *self.name.borrow_mut() = value;
        self.sets.set(self.sets.get() + 1);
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

fn two_way(path: &str, trigger: UpdateSourceTrigger) -> Strong<DependencyObject> {
    let binding = Binding::with_path(path);
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    Binding::set_update_source_trigger(&binding, trigger).unwrap();
    binding
}

/// `editor` and a second focusable control in a laid-out window.
struct Form {
    root: support::TestRoot,
    panel: Strong<DependencyObject>,
    other: Strong<DependencyObject>,
}

impl Form {
    fn new(editor: &Strong<DependencyObject>) -> Form {
        support::install_committed_fonts();
        let root = support::TestRoot::new(SizeF { width: 300.0, height: 200.0 }, 1.0);
        let panel = StackPanel::create();
        let other = ContentControl::create();
        support::append_child(&panel, editor);
        support::append_child(&panel, &other);
        root.set_content(&panel);
        root.layout().unwrap();
        root.pump();
        Form { root, panel, other }
    }

    fn send(&self, event: InputEvent<'_>) {
        window_input(&self.root.content_root(), &event).unwrap();
    }

    fn type_text(&self, text: &str) {
        for character in text.chars() {
            self.send(InputEvent::new(InputKind::Character, 1).with_text(&character.to_string()));
        }
    }

    fn focus(&self, element: &Strong<DependencyObject>) {
        assert!(UIElement::focus(element, FocusState::Programmatic));
        self.root.pump();
    }

    /// Removes the first child, the editor or the subtree around it. Runs no dispatcher pass.
    fn remove_first(&self) {
        let children = Panel::children(&self.panel).unwrap();
        UIElementCollection::remove_at(&children, 0).unwrap();
    }
}

fn text_box_form(trigger: UpdateSourceTrigger) -> (Form, Strong<DependencyObject>, Rc<Source>) {
    let source = Source::new();
    let text_box = TextBox::create();
    text_box.set_value(data_context(), source.wrap()).unwrap();
    set_binding(&text_box, TEXT, &two_way("Name", trigger));
    let form = Form::new(&text_box);
    form.focus(&text_box);
    (form, text_box, source)
}

#[test]
fn typed_text_reaches_the_source_once_after_the_focus_is_lost() {
    let (form, text_box, source) = text_box_form(UpdateSourceTrigger::Default);
    form.type_text("ab");
    assert_eq!(TextBox::text(&text_box), "ab");
    assert_eq!(source.state(), (0, "".into()));
    assert!(UIElement::focus(&form.other, FocusState::Programmatic));
    assert_eq!(source.state(), (0, "".into()), "LostFocus is raised by the dispatcher");
    form.root.pump();
    assert_eq!(source.state(), (1, "ab".into()));

    form.focus(&text_box);
    form.focus(&form.other);
    assert_eq!(source.state(), (1, "ab".into()), "a visit without a change writes nothing");

    // Text set by code while the TextBox has no focus is written at once.
    TextBox::set_text(&text_box, "code").unwrap();
    assert_eq!(source.state(), (2, "code".into()));
}

#[test]
fn property_changed_writes_every_typed_character() {
    let (form, _text_box, source) = text_box_form(UpdateSourceTrigger::PropertyChanged);
    form.type_text("ab");
    assert_eq!(source.state(), (2, "ab".into()));
    form.focus(&form.other);
    assert_eq!(source.state(), (2, "ab".into()));
}

#[test]
fn a_visit_without_a_change_writes_nothing() {
    let (form, _text_box, source) = text_box_form(UpdateSourceTrigger::Default);
    form.focus(&form.other);
    assert_eq!(source.state(), (0, "".into()));
}

#[test]
fn window_deactivation_writes_the_edit_and_typing_waits_again() {
    let (form, text_box, source) = text_box_form(UpdateSourceTrigger::Default);
    form.type_text("a");
    form.send(InputEvent::new(InputKind::Deactivated, 1));
    form.root.pump();
    assert_eq!(source.state(), (1, "a".into()));
    assert_ne!(UIElement::focus_state(&text_box), FocusState::Unfocused);

    form.send(InputEvent::new(InputKind::Activated, 1));
    form.root.pump();
    form.type_text("b");
    assert_eq!(TextBox::text(&text_box), "ab");
    assert_eq!(source.state(), (1, "a".into()));
    form.focus(&form.other);
    assert_eq!(source.state(), (2, "ab".into()));
}

#[test]
fn update_source_writes_the_edit_and_leaves_nothing_for_lost_focus() {
    let (form, text_box, source) = text_box_form(UpdateSourceTrigger::Default);
    form.type_text("a");
    get_binding_expression(&text_box, TEXT).unwrap().update_source();
    assert_eq!(source.state(), (1, "a".into()));
    form.focus(&form.other);
    assert_eq!(source.state(), (1, "a".into()));
}

#[test]
fn text_that_does_not_convert_is_reported_once() {
    let number = Border::create();
    let width = PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH);
    number.set_value(width, Value::F64(5.0)).unwrap();
    let text_box = TextBox::create();
    let binding = two_way("Width", UpdateSourceTrigger::Default);
    Binding::set_source(&binding, Value::Object(number.clone())).unwrap();
    set_binding(&text_box, TEXT, &binding);
    let form = Form::new(&text_box);
    form.focus(&text_box);
    let _ = take_records();

    form.type_text("x");
    assert!(take_records().is_empty(), "nothing is converted while typing");
    form.focus(&form.other);
    let records = take_records();
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].kind, DiagnosticKind::BindingConvertFailed);
    assert_eq!(number.get_value(width), Value::F64(5.0));

    form.focus(&text_box);
    form.focus(&form.other);
    assert!(take_records().is_empty(), "the failed attempt cleared the dirty mark");
}

#[test]
fn detaching_the_binding_drops_the_pending_edit() {
    let (form, text_box, source) = text_box_form(UpdateSourceTrigger::Default);
    form.type_text("a");
    text_box.clear_value(TEXT).unwrap();
    form.focus(&form.other);
    assert_eq!(source.state(), (0, "".into()));

    let (form, text_box, old) = text_box_form(UpdateSourceTrigger::Default);
    form.type_text("a");
    let new = Source::new();
    let binding = two_way("Name", UpdateSourceTrigger::Default);
    Binding::set_source(&binding, new.wrap()).unwrap();
    set_binding(&text_box, TEXT, &binding);
    form.focus(&form.other);
    assert_eq!(old.state(), (0, "".into()));
    assert_eq!(new.state(), (0, "".into()));
}

/// Only `TextBox.Text` has a LostFocus default (355-364). Uno also gives it to
/// `PasswordBox.Password` (PasswordBox.Host.cs:122-145).
#[test]
fn password_box_writes_on_every_change() {
    let source = Source::new();
    let password_box = PasswordBox::create();
    password_box.set_value(data_context(), source.wrap()).unwrap();
    let password = PropertyIndex(PROP_PASSWORDBOX_PASSWORD);
    set_binding(&password_box, password, &two_way("Name", UpdateSourceTrigger::Default));
    let form = Form::new(&password_box);
    form.focus(&password_box);
    form.type_text("ab");
    assert_eq!(source.state(), (2, "ab".into()));
}

/// WinUI still delivers the LostFocus of a control that leaves the tree (Control.cpp:372-396,
/// eventmgr.cpp:1083-1107), so its edit is written.
#[test]
fn an_edit_is_written_when_its_subtree_leaves_the_tree() {
    let source = Source::new();
    let subtree = StackPanel::create();
    subtree.set_value(data_context(), source.wrap()).unwrap();
    let text_box = TextBox::create();
    support::append_child(&subtree, &text_box);
    set_binding(&text_box, TEXT, &two_way("Name", UpdateSourceTrigger::Default));
    let form = Form::new(&subtree);
    form.focus(&text_box);
    form.type_text("ab");
    let freed = text_box.downgrade();
    drop((subtree, text_box));
    form.remove_first();
    assert_eq!(source.state(), (1, "ab".into()));
    form.root.pump();
    assert_eq!(source.state(), (1, "ab".into()), "the edit is written once");
    assert!(freed.upgrade().is_none(), "the binding keeps nothing alive");
}

/// The same for a TextBox removed on its own, with the DataContext of an ancestor that stays.
#[test]
fn an_edit_reaches_the_data_context_of_an_ancestor_that_stays() {
    let source = Source::new();
    let text_box = TextBox::create();
    set_binding(&text_box, TEXT, &two_way("Name", UpdateSourceTrigger::Default));
    let form = Form::new(&text_box);
    form.panel.set_value(data_context(), source.wrap()).unwrap();
    form.focus(&text_box);
    form.type_text("ab");
    form.remove_first();
    assert_eq!(source.state(), (1, "ab".into()));
}

#[test]
fn an_edit_to_a_self_source_is_written_when_the_target_leaves_the_tree() {
    let text_box = TextBox::create();
    let binding = two_way("PlaceholderText", UpdateSourceTrigger::Default);
    Binding::set_relative_source(&binding, &RelativeSource::create(RelativeSourceMode::Self_))
        .unwrap();
    set_binding(&text_box, TEXT, &binding);
    let form = Form::new(&text_box);
    form.focus(&text_box);
    form.type_text("ab");
    let placeholder = PropertyIndex(PROP_TEXTBOX_PLACEHOLDERTEXT);
    assert_eq!(text_box.get_value(placeholder), str(""));
    form.remove_first();
    assert_eq!(text_box.get_value(placeholder), str("ab"));
}

#[test]
fn a_setter_may_change_the_subtree_that_is_leaving() {
    let source = Source::new();
    let second_source = Source::new();
    let subtree = StackPanel::create();
    let text_box = TextBox::create();
    let second = TextBox::create();
    support::append_child(&subtree, &text_box);
    support::append_child(&subtree, &second);
    text_box.set_value(data_context(), source.wrap()).unwrap();
    second.set_value(data_context(), second_source.wrap()).unwrap();
    set_binding(&text_box, TEXT, &two_way("Name", UpdateSourceTrigger::Default));
    set_binding(&second, TEXT, &two_way("Name", UpdateSourceTrigger::Default));
    let form = Form::new(&subtree);
    form.focus(&text_box);
    form.type_text("ab");
    *source.on_set.borrow_mut() = Some(Box::new(move || {
        TextBox::set_text(&second, "changed").unwrap();
        let children = Panel::children(&subtree).unwrap();
        UIElementCollection::remove_at(&children, 1).unwrap();
        UIElementCollection::remove_at(&children, 0).unwrap();
    }));
    form.remove_first();
    form.root.pump();
    assert_eq!(source.state(), (1, "ab".into()));
    assert_eq!(second_source.state(), (1, "changed".into()));
}
