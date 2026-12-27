//! `PasswordBox.PasswordChanging` and the `TextBox.TextComposition*` events (CTRL-01, CTRL-02):
//! order, arguments, and handlers that change the text, the focus or the tree.
//!
//! No assertion here prints a password: values are compared with `assert!`.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use uno_appmodel::clipboard::Clipboard;
use uno_appmodel::data_package::DataPackage;
use uno_base::{Strong, Weak};
use uno_element::text_editing::text_event_args::{
    PasswordBoxPasswordChangingEventArgs, TextCompositionChangedEventArgs, TextCompositionEndedEventArgs,
    TextCompositionStartedEventArgs,
};
use uno_element::text_editing::text_box::TextBoxBeforeTextChangingEventArgs;
use uno_element::text_editing::{PasswordBox, TextBox};
use uno_element::{
    Button, Control, ControlTemplate, EventIndex, FocusState, Grid, Panel, RoutedEventArgs, StackPanel,
    TemplateContext, TemplateFactory, UIElement, UIElementCollection, window_input,
};
use uno_host::input_event::{InputEvent, InputKind};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::*;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const TS: u64 = 1_000_000;
const VK_BACK: u32 = 8;
const VK_DELETE: u32 = 46;
const VK_END: u32 = 35;
const VK_X: u32 = 88;

type Element = Strong<DependencyObject>;
type Action = Rc<dyn Fn(&Element, &str)>;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
}

fn log(entry: String) {
    LOG.with(|log| log.borrow_mut().push(entry));
}

fn take_log() -> Vec<String> {
    LOG.with(RefCell::take)
}

/// Runs in every watched handler, after the event is logged, with the sender and the entry.
fn on_event(action: impl Fn(&Element, &str) + 'static) {
    ACTION.with(|slot| *slot.borrow_mut() = Some(Rc::new(action)));
}

extern "C" fn record(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let sender = Weak::from_ref(sender).upgrade().expect("sender");
    let entry = match ctx as usize as u32 {
        EVENT_PASSWORDBOX_PASSWORDCHANGING => {
            let args = args.payload_mut::<PasswordBoxPasswordChangingEventArgs>().expect("payload");
            assert!(args.is_content_changing());
            "changing".to_owned()
        }
        EVENT_PASSWORDBOX_PASSWORDCHANGED => "changed".to_owned(),
        EVENT_TEXTBOX_TEXTCOMPOSITIONSTARTED => {
            let args = args.payload_mut::<TextCompositionStartedEventArgs>().expect("payload");
            format!("started {} {}", args.start_index(), args.length())
        }
        EVENT_TEXTBOX_TEXTCOMPOSITIONCHANGED => {
            let args = args.payload_mut::<TextCompositionChangedEventArgs>().expect("payload");
            format!("composed {} {}", args.start_index(), args.length())
        }
        EVENT_TEXTBOX_TEXTCOMPOSITIONENDED => {
            let args = args.payload_mut::<TextCompositionEndedEventArgs>().expect("payload");
            format!("ended {} {}", args.start_index(), args.length())
        }
        EVENT_TEXTBOX_BEFORETEXTCHANGING => "before".to_owned(),
        EVENT_TEXTBOX_TEXTCHANGED => format!("text {}", TextBox::text(&sender)),
        event => panic!("event {event}"),
    };
    log(entry.clone());
    let action = ACTION.with(|slot| slot.borrow().clone());
    if let Some(action) = action {
        action(&sender, &entry);
    }
}

fn watch(element: &Element, events: &[u32]) {
    for event in events {
        UIElement::add_handler(element, EventIndex(*event), record, *event as usize as *mut c_void, None, true);
    }
}

const COMPOSITION: [u32; 3] = [
    EVENT_TEXTBOX_TEXTCOMPOSITIONSTARTED,
    EVENT_TEXTBOX_TEXTCOMPOSITIONCHANGED,
    EVENT_TEXTBOX_TEXTCOMPOSITIONENDED,
];

fn template(cx: &mut TemplateContext) -> Element {
    let root = Grid::create();
    let content = uno_element::ContentPresenter::create();
    cx.register_name("ContentElement", &content).expect("ContentElement");
    support::append_child(&root, &content);
    root
}

/// `box` above a button.
struct Page {
    root: support::TestRoot,
    panel: Element,
    editor: Element,
    button: Element,
}

fn page(editor: Element) -> Page {
    let template = ControlTemplate::create_for_target(editor.type_index(), TemplateFactory::new(template));
    Control::set_template(&editor, Some(&template)).expect("Template");
    support::install_committed_fonts();
    let root = support::TestRoot::new(SizeF { width: 300.0, height: 200.0 }, 1.0);
    let panel = StackPanel::create();
    let button = Button::create();
    support::append_child(&panel, &editor);
    support::append_child(&panel, &button);
    root.set_content(&panel);
    root.layout().expect("layout");
    let page = Page { root, panel, editor, button };
    page.focus(&page.editor);
    page
}

impl Page {
    fn focus(&self, element: &Element) {
        assert!(UIElement::focus(element, FocusState::Programmatic));
        support::drain_posted_work();
    }

    fn send(&self, event: &InputEvent<'_>) {
        window_input(&self.root.content_root(), event).expect("input");
    }

    fn key(&self, key: u32) {
        self.send(&InputEvent::new(InputKind::KeyDown, TS).with_key(key, 0, 1));
    }

    fn type_text(&self, text: &str) {
        self.send(&InputEvent::new(InputKind::Character, TS).with_text(text));
    }

    fn start(&self) {
        self.send(&InputEvent::new(InputKind::CompositionStart, TS));
    }

    fn update(&self, text: &str) {
        let caret = text.encode_utf16().count() as u32;
        self.send(&InputEvent::new(InputKind::CompositionUpdate, TS).with_text(text).with_caret(caret, 0));
    }

    fn commit(&self, text: &str) {
        self.send(&InputEvent::new(InputKind::CompositionCommit, TS).with_text(text));
    }

    fn cancel(&self) {
        self.send(&InputEvent::new(InputKind::CompositionCancel, TS));
    }

    fn text(&self) -> String {
        TextBox::text(&self.editor)
    }
}

fn remove(element: &Element) {
    if let Some(panel) = element.parent() {
        let children = Panel::children(&panel).expect("children");
        assert!(UIElementCollection::remove(&children, &Value::Object(element.clone())));
    }
}

// ---- PasswordChanging ----

fn password_page() -> Page {
    let page = page(PasswordBox::create());
    watch(&page.editor, &[EVENT_PASSWORDBOX_PASSWORDCHANGING, EVENT_PASSWORDBOX_PASSWORDCHANGED]);
    page
}

fn password_is(element: &DependencyObject, expected: &str) -> bool {
    PasswordBox::password(element) == expected
}

/// PasswordBox.cpp:403-417: PasswordChanging, then PasswordChanged, both with the new password.
#[test]
fn every_way_to_change_the_password_raises_changing_then_changed() {
    let page = password_page();
    let mut package = DataPackage::new();
    package.set_text("cd");
    Clipboard::set_content(&package);

    type Step<'a> = (&'a str, &'a dyn Fn(&Page), &'a str);
    let steps: [Step<'_>; 7] = [
        ("typing", &|page| page.type_text("a"), "a"),
        ("PasteFromClipboard", &|page| assert!(PasswordBox::paste_from_clipboard(&page.editor)), "acd"),
        ("Backspace", &|page| page.key(VK_BACK), "ac"),
        (
            "Delete",
            &|page| {
                PasswordBox::select(&page.editor, 0, 0).expect("Select");
                page.key(VK_DELETE);
            },
            "c",
        ),
        ("Password", &|page| PasswordBox::set_password(&page.editor, "xyz").expect("Password"), "xyz"),
        (
            "SetValue",
            &|page| {
                page.editor
                    .set_value(PropertyIndex(PROP_PASSWORDBOX_PASSWORD), Value::Str("uv".into()))
                    .expect("Password")
            },
            "uv",
        ),
        (
            "ClearValue",
            &|page| page.editor.clear_value(PropertyIndex(PROP_PASSWORDBOX_PASSWORD)).expect("ClearValue"),
            "",
        ),
    ];
    for (name, step, expected) in steps {
        on_event(move |sender, entry| assert!(password_is(sender, expected), "{name}: {entry} has the new password"));
        step(&page);
        assert_eq!(take_log(), ["changing", "changed"], "{name}");
        assert!(password_is(&page.editor, expected), "{name}");
    }
}

#[test]
fn an_unchanged_password_raises_nothing() {
    let page = password_page();
    PasswordBox::set_password(&page.editor, "abc").expect("Password");
    take_log();
    PasswordBox::set_password(&page.editor, "abc").expect("Password");
    // Coerced to the same value: the text ends at the first line break.
    PasswordBox::set_password(&page.editor, "abc\r\nd").expect("Password");
    // The caret is at the start, so there is nothing to delete.
    page.key(VK_BACK);
    assert_eq!(take_log(), [""; 0]);
}

/// WinUI raises both events from one branch (PasswordBox.cpp:403), which it skips while the parser
/// owns the element: a `Password` in markup raises neither there. The port keeps no such flag, so
/// a box outside the tree raises both, as one that code creates does in WinUI
/// (`tracking/deviations/11-10-text-composition-events.md`).
#[test]
fn a_password_set_before_the_box_is_loaded_raises_both() {
    let password_box = PasswordBox::create();
    watch(&password_box, &[EVENT_PASSWORDBOX_PASSWORDCHANGING, EVENT_PASSWORDBOX_PASSWORDCHANGED]);
    PasswordBox::set_password(&password_box, "abc").expect("Password");
    assert_eq!(take_log(), ["changing", "changed"]);
}

#[test]
fn a_changing_handler_may_set_the_password_again() {
    let page = password_page();
    on_event(|sender, entry| {
        if entry == "changing" && !password_is(sender, "handler") {
            PasswordBox::set_password(sender, "handler").expect("Password");
        }
    });
    page.type_text("a");
    // The change of the handler is complete before the first one goes on.
    assert_eq!(take_log(), ["changing", "changing", "changed", "changed"]);
    assert!(password_is(&page.editor, "handler"));
    let shown = PasswordBox::display_text(&page.editor).expect("display");
    assert_eq!(shown.chars().count(), "handler".len());
    assert!(PasswordBox::is_reveal_button_visible(&page.editor));
    page.type_text("b");
    assert!(password_is(&page.editor, "handler"));
}

#[test]
fn a_changing_handler_may_empty_the_password() {
    let page = password_page();
    on_event(|sender, entry| {
        if entry == "changing" {
            PasswordBox::set_password(sender, "").expect("Password");
        }
    });
    page.type_text("a");
    assert!(password_is(&page.editor, ""));
    assert!(!PasswordBox::is_reveal_button_visible(&page.editor));
    assert_eq!(PasswordBox::display_text(&page.editor).as_deref(), Some(""));
}

#[test]
fn a_changing_handler_may_remove_the_box_or_move_the_focus() {
    let page = password_page();
    let button = page.button.clone();
    on_event(move |_, _| {
        UIElement::focus(&button, FocusState::Programmatic);
    });
    page.type_text("a");
    support::drain_posted_work();
    assert_eq!(UIElement::focus_state(&page.editor), FocusState::Unfocused);
    assert_eq!(take_log(), ["changing", "changed"]);

    page.focus(&page.editor);
    on_event(|sender, _| remove(sender));
    page.type_text("b");
    support::drain_posted_work();
    assert_eq!(take_log(), ["changing", "changed"]);
    assert_eq!(UIElementCollection::size(&Panel::children(&page.panel).expect("children")), 1);
}

// ---- TextComposition* ----

fn text_page(text: &str) -> Page {
    let text_box = TextBox::create();
    TextBox::set_text(&text_box, text).expect("Text");
    let page = page(text_box);
    watch(&page.editor, &COMPOSITION);
    watch(&page.editor, &[EVENT_TEXTBOX_TEXTCHANGED]);
    page
}

/// Uno `When_IME_Composition_Committed`.
#[test]
fn when_ime_composition_committed() {
    let page = text_page("");
    page.start();
    page.update("ni");
    page.update("你");
    page.commit("你好");
    assert_eq!(page.text(), "你好");
    assert_eq!(TextBox::composition_text(&page.editor), "");
    assert_eq!(take_log(), ["started 0 0", "composed 0 2", "composed 0 1", "text 你好", "ended 0 2"]);
}

/// Uno `When_IME_Composition_Cancelled`.
#[test]
fn when_ime_composition_cancelled() {
    let page = text_page("");
    page.start();
    page.update("ni");
    page.cancel();
    assert_eq!(page.text(), "");
    assert_eq!(TextBox::composition_text(&page.editor), "");
    assert_eq!(take_log(), ["started 0 0", "composed 0 2", "ended 0 0"]);
    page.cancel();
    assert_eq!(take_log(), [""; 0]);
}

/// Uno `When_IME_Composition_Events_Fired`.
#[test]
fn when_ime_composition_events_fired() {
    let page = text_page("");
    page.start();
    page.update("ni");
    assert_eq!(take_log(), ["started 0 0", "composed 0 2"]);
    page.commit("你");
    assert_eq!(take_log(), ["text 你", "ended 0 1"]);
}

/// Uno `When_IME_Composition_StartIndex_Correct`.
#[test]
fn when_ime_composition_start_index_correct() {
    let page = text_page("");
    page.type_text("Hello");
    assert_eq!(page.text(), "Hello");
    take_log();
    page.start();
    page.update("ni");
    assert_eq!(take_log(), ["started 5 0", "composed 5 2"]);
}

/// Uno `When_IME_Composition_In_Middle_Of_Text`.
#[test]
fn when_ime_composition_in_middle_of_text() {
    let page = text_page("Hello World");
    TextBox::set_selection_start(&page.editor, 5).expect("SelectionStart");
    TextBox::set_selection_length(&page.editor, 0).expect("SelectionLength");
    page.start();
    page.update(" beautiful");
    page.commit(" beautiful");
    assert_eq!(page.text(), "Hello beautiful World");
    assert_eq!(take_log(), ["started 5 0", "composed 5 10", "text Hello beautiful World", "ended 5 10"]);
}

/// Uno `When_IME_ReadOnly_TextBox_Ignores_Composition`.
#[test]
fn when_ime_read_only_text_box_ignores_composition() {
    let page = text_page("Original");
    page.editor.set_value(PropertyIndex(PROP_TEXTBOX_ISREADONLY), Value::Bool(true)).expect("IsReadOnly");
    page.start();
    page.update("ni");
    assert_eq!(page.text(), "Original");
    assert_eq!(TextBox::composition_text(&page.editor), "");
    assert_eq!(TextBox::editor_text(&page.editor).as_deref(), Some("Original"));
    page.commit("你");
    page.start();
    page.cancel();
    assert_eq!(page.text(), "Original");
    assert_eq!(take_log(), [""; 0]);
}

/// Uno `When_IME_Direct_Commit_ReadOnly`.
#[test]
fn when_ime_direct_commit_read_only() {
    let page = text_page("ab");
    page.editor.set_value(PropertyIndex(PROP_TEXTBOX_ISREADONLY), Value::Bool(true)).expect("IsReadOnly");
    page.commit("š");
    assert_eq!(page.text(), "ab");
    assert_eq!(TextBox::composition_text(&page.editor), "");
    assert_eq!(take_log(), [""; 0]);
}

/// Uno `When_IME_Direct_Commit_Without_Composition`. A commit without a composition starts one
/// first (uno@2644c82a6f X11ImeTextBoxExtension.cs:127-138, MacOSImeTextBoxExtension.cs:179), so
/// each Ended has its Started.
#[test]
fn when_ime_direct_commit_without_composition() {
    let page = text_page("ab");
    TextBox::set_selection_start(&page.editor, 1).expect("SelectionStart");
    page.commit("š");
    assert_eq!(page.text(), "ašb");
    assert_eq!(TextBox::selection_start(&page.editor), 2);
    assert_eq!(take_log(), ["started 1 0", "text ašb", "ended 1 1"]);
    TextBox::select_all(&page.editor);
    page.commit("é");
    assert_eq!(page.text(), "é");
    assert_eq!(TextBox::selection_start(&page.editor), 1);
    assert_eq!(take_log(), ["started 0 3", "text é", "ended 0 1"]);
}

/// Uno `When_IME_Direct_Commit_Without_Focused_TextBox`.
#[test]
fn when_ime_direct_commit_without_focused_text_box() {
    let page = text_page("ab");
    page.focus(&page.button);
    page.commit("š");
    assert_eq!(page.text(), "ab");
    assert_eq!(TextBox::composition_text(&page.editor), "");
    assert_eq!(take_log(), [""; 0]);
}

/// Uno `When_IME_External_Text_Change_Cancels_Composition`
/// (`CancelCompositionOnExternalChange`, TextBoxCore.IME.cs:381-413).
#[test]
fn when_ime_external_text_change_cancels_composition() {
    let page = text_page("");
    page.start();
    page.update("ni");
    TextBox::set_text(&page.editor, "Replaced").expect("Text");
    assert_eq!(TextBox::composition_text(&page.editor), "");
    assert_eq!(page.text(), "Replaced");
    assert_eq!(TextBox::editor_text(&page.editor).as_deref(), Some("Replaced"));
    assert_eq!(take_log(), ["started 0 0", "composed 0 2", "ended 0 0", "text Replaced"]);
    // The host's late cancel is not a second end, and the next update is a new composition.
    page.cancel();
    assert_eq!(take_log(), [""; 0]);
    page.update("n");
    assert_eq!(take_log(), ["started 0 0", "composed 0 1"]);
}

/// Uno `When_IME_External_Text_Change_From_Binding_Cancels_Composition`: a TextChanged handler
/// replaces the committed text.
#[test]
fn when_ime_external_text_change_from_binding_cancels_composition() {
    let page = text_page("");
    page.start();
    page.update("ni");
    on_event(|sender, entry| {
        if entry == "text ni" {
            TextBox::set_text(sender, "override").expect("Text");
        }
    });
    page.commit("ni");
    assert_eq!(TextBox::composition_text(&page.editor), "");
    assert_eq!(page.text(), "override");
    assert_eq!(take_log(), ["started 0 0", "composed 0 2", "text ni", "text override", "ended 0 2"]);
}

/// The indexes are UTF-16 code units, and Started has the length of the replaced selection.
#[test]
fn composition_indexes_are_utf16_units_and_the_selection_is_replaced() {
    let page = text_page("😀abc");
    TextBox::select(&page.editor, 2, 2).expect("Select");
    page.start();
    page.update("😀");
    page.commit("😀d");
    assert_eq!(page.text(), "😀😀dc");
    assert_eq!(TextBox::selection_start(&page.editor), 5);
    assert_eq!(take_log(), ["started 2 2", "composed 2 2", "text 😀😀dc", "ended 2 3"]);
}

/// The composition stays where it started, also when the selection moves (Uno keeps
/// `_compositionStartIndex`; `When_IME_SelectionStart_Change_During_Composition`).
#[test]
fn a_moved_selection_does_not_move_the_composition() {
    let page = text_page("Hello");
    TextBox::set_selection_start(&page.editor, 5).expect("SelectionStart");
    page.start();
    page.update("ni");
    TextBox::set_selection_start(&page.editor, 0).expect("SelectionStart");
    assert_eq!(TextBox::selection_start(&page.editor), 0);
    page.update("nih");
    assert_eq!(TextBox::editor_text(&page.editor).as_deref(), Some("Hellonih"));
    page.commit("你");
    assert_eq!(page.text(), "Hello你");
    assert_eq!(take_log(), ["started 5 0", "composed 5 2", "composed 5 3", "text Hello你", "ended 5 1"]);
}

/// A commit that BeforeTextChanging refuses, or whose handler sets the text, still ends once.
#[test]
fn a_refused_or_replaced_commit_ends_once() {
    let page = text_page("ab");
    watch(&page.editor, &[EVENT_TEXTBOX_BEFORETEXTCHANGING]);
    page.start();
    page.update("x");
    let done = std::cell::Cell::new(false);
    on_event(move |sender, entry| {
        if entry == "before" && !done.replace(true) {
            TextBox::set_text(sender, "cd").expect("Text");
        }
    });
    page.commit("x");
    let ended = take_log().iter().filter(|entry| entry.starts_with("ended")).count();
    assert_eq!(ended, 1);
    page.cancel();
    assert_eq!(take_log(), [""; 0]);
}

/// The end of a commit has the length of the committed text, also when less of it goes in (Uno
/// `OnImeCompositionCompleted`, TextBoxCore.IME.cs:283).
#[test]
fn a_refused_or_shortened_commit_reports_the_committed_length() {
    extern "C" fn refuse(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
        if let Some(args) = args.payload_mut::<TextBoxBeforeTextChangingEventArgs>() {
            args.set_cancel(true);
        }
    }
    for (refused, text) in [(true, "ab"), (false, "abx")] {
        let page = text_page("ab");
        if refused {
            let event = EventIndex(EVENT_TEXTBOX_BEFORETEXTCHANGING);
            UIElement::add_handler(&page.editor, event, refuse, std::ptr::null_mut(), None, true);
        } else {
            let value = Value::I32(3);
            page.editor.set_value(PropertyIndex(PROP_TEXTBOX_MAXLENGTH), value).expect("MaxLength");
        }
        page.key(VK_END);
        page.start();
        page.update("xyz");
        page.commit("xyz");
        assert_eq!(page.text(), text);
        assert_eq!(take_log().last().expect("an event"), "ended 2 3", "{text}");
    }
}

/// Every other change of the text ends the composition too (`OnTextChangedPartial`,
/// TextBoxCore.Input.cs:1588).
#[test]
fn a_paste_or_a_cut_during_a_composition_ends_it() {
    let page = text_page("abc");
    TextBox::select(&page.editor, 0, 1).expect("Select");
    page.start();
    page.update("x");
    page.send(&InputEvent::new(InputKind::KeyDown, TS).with_key(VK_X, 0, 1).with_modifiers(1));
    assert_eq!(page.text(), "bc");
    assert_eq!(take_log(), ["started 0 1", "composed 0 1", "ended 0 0", "text bc"]);
    page.start();
    page.update("y");
    assert!(TextBox::paste_from_clipboard(&page.editor));
    assert_eq!(page.text(), "abc");
    assert_eq!(take_log(), ["started 0 0", "composed 0 1", "ended 0 0", "text abc"]);
    assert_eq!(TextBox::composition_text(&page.editor), "");
}

/// The port drops the composition on a loss of focus, so nothing was committed.
#[test]
fn losing_the_focus_ends_the_composition_once() {
    let page = text_page("ab");
    page.start();
    page.update("x");
    page.focus(&page.button);
    assert_eq!(take_log(), ["started 0 0", "composed 0 1", "ended 0 0"]);
    page.cancel();
    page.focus(&page.editor);
    assert_eq!(take_log(), [""; 0]);
    assert_eq!(page.text(), "ab");
}

#[test]
fn removing_or_disabling_the_box_ends_the_composition_once() {
    let page = text_page("ab");
    page.start();
    page.update("x");
    page.editor.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).expect("IsEnabled");
    support::drain_posted_work();
    assert_eq!(take_log(), ["started 0 0", "composed 0 1", "ended 0 0"]);

    page.editor.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true)).expect("IsEnabled");
    page.focus(&page.editor);
    page.start();
    page.update("x");
    remove(&page.editor);
    support::drain_posted_work();
    assert_eq!(take_log(), ["started 0 0", "composed 0 1", "ended 0 0"]);
    page.cancel();
    assert_eq!(take_log(), [""; 0]);
}

/// A box that becomes read-only keeps its text, and its composition still ends.
#[test]
fn a_box_that_becomes_read_only_ends_its_composition_without_a_commit() {
    let page = text_page("ab");
    page.start();
    page.update("x");
    page.editor.set_value(PropertyIndex(PROP_TEXTBOX_ISREADONLY), Value::Bool(true)).expect("IsReadOnly");
    page.commit("y");
    assert_eq!(page.text(), "ab");
    assert_eq!(TextBox::composition_text(&page.editor), "");
    assert_eq!(take_log(), ["started 0 0", "composed 0 1", "ended 0 0"]);
}

/// PasswordBox has no composition events in the model, and its input scope keeps the IME off.
#[test]
fn a_password_box_raises_no_composition_event() {
    let page = password_page();
    watch(&page.editor, &COMPOSITION);
    page.start();
    page.update("ni");
    page.commit("你");
    page.start();
    page.cancel();
    assert_eq!(take_log(), [""; 0]);
    assert!(password_is(&page.editor, ""));
}

/// What a handler does to the page, in each of the three events (T-11-20). Each Started has one
/// Ended, no Changed comes after the end, and the box composes again afterwards.
#[test]
fn a_composition_handler_may_change_the_text_the_focus_or_the_tree() {
    type Change = fn(&Element, &Element);
    let changes: [(&str, Change); 3] = [
        ("Text", |sender, _| TextBox::set_text(sender, "set").expect("Text")),
        ("focus", |_, button| {
            UIElement::focus(button, FocusState::Programmatic);
        }),
        ("removal", |sender, _| remove(sender)),
    ];
    for (name, change) in changes {
        for event in ["started", "composed", "ended"] {
            // An update without a start raises Started and Changed from one input event.
            for with_start in [true, false] {
                let case = format!("{name} in {event}, start: {with_start}");
                let page = text_page("ab");
                let button = page.button.clone();
                let done = std::cell::Cell::new(false);
                on_event(move |sender, entry| {
                    if entry.starts_with(event) && !done.replace(true) {
                        change(sender, &button);
                    }
                });
                if with_start {
                    page.start();
                }
                page.update("x");
                page.update("xy");
                page.commit("z");
                support::drain_posted_work();

                let mut open = false;
                for entry in take_log() {
                    match entry.split(' ').next() {
                        Some("started") => assert!(!std::mem::replace(&mut open, true), "{case}: {entry}"),
                        Some("composed") => assert!(open, "{case}: {entry}"),
                        Some("ended") => assert!(std::mem::replace(&mut open, false), "{case}: {entry}"),
                        _ => {}
                    }
                }
                assert!(!open, "{case}: the composition ended");

                if page.editor.parent().is_none() {
                    support::append_child(&page.panel, &page.editor);
                    page.root.layout().expect("layout");
                }
                page.focus(&page.editor);
                TextBox::set_text(&page.editor, "").expect("Text");
                take_log();
                page.start();
                page.update("n");
                page.commit("你");
                assert_eq!(take_log(), ["started 0 0", "composed 0 1", "text 你", "ended 0 1"], "{case}");
            }
        }
    }
}
