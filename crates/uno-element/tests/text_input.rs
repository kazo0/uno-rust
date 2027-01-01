//! Text-input client seam tests (TREE-09, D-06): code-built trees driven through `window_input`
//! and a recording `HostServices` table (D-02, D-17).
//!
//! Written from Uno's `Win32ImeTextBoxExtension.cs` (composition start/update/end, the Korean
//! path where a result arrives after the composition ended, cancel) and `Win32ImeCaretManager.cs`
//! (IME on/off, caret rectangle, input scope).

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    CharacterReceivedRoutedEventArgs, ContentControl, EventIndex, FocusManager, FocusState, Grid,
    INPUT_SCOPE_PASSWORD, RoutedEventArgs, TextInputClient, UIElement, notify_caret_changed, prepare_frame,
    register_client, unregister_client, window_input,
};
use uno_host::input_event::{CompositionClause, InputEvent, InputKind};
use uno_meta::tables::EVENT_UIELEMENT_CHARACTERRECEIVED;
use uno_props::DependencyObject;
use uno_types::{RectF, SizeF};

const CHARACTER_RECEIVED: EventIndex = EventIndex(EVENT_UIELEMENT_CHARACTERRECEIVED);
const TS: u64 = 1_000_000;

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

#[derive(Clone, Debug, PartialEq)]
enum ClientCall {
    Started,
    Updated(String, u32, u32, Vec<CompositionClause>),
    Committed(String),
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ImeCall {
    window: u64,
    enabled: bool,
    caret_x: f64,
    caret_y: f64,
    caret_width: f64,
    caret_height: f64,
    input_scope: u32,
}

thread_local! {
    static CLIENT_LOG: RefCell<Vec<ClientCall>> = const { RefCell::new(Vec::new()) };
    static IME_CALLS: RefCell<Vec<ImeCall>> = const { RefCell::new(Vec::new()) };
    static CHAR_LOG: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
    static ORDER: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static CLIENT_SCOPE: RefCell<u32> = const { RefCell::new(0) };
    static CLIENT_RECT: RefCell<RectF> =
        const { RefCell::new(RectF { x: 10.0_f32, y: 20.0, width: 1.0, height: 16.0 }) };
    static REENTRANT_TARGETS: RefCell<Option<(Strong<DependencyObject>, Strong<DependencyObject>)>> =
        const { RefCell::new(None) };
}

fn take_client_log() -> Vec<ClientCall> {
    CLIENT_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn take_ime_calls() -> Vec<ImeCall> {
    IME_CALLS.with(|calls| std::mem::take(&mut *calls.borrow_mut()))
}

fn take_char_log() -> Vec<u16> {
    CHAR_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn take_order() -> Vec<&'static str> {
    ORDER.with(|order| std::mem::take(&mut *order.borrow_mut()))
}

fn set_rect(rect: RectF) {
    CLIENT_RECT.with(|slot| *slot.borrow_mut() = rect);
}

fn on_started(_ctx: *mut c_void) {
    CLIENT_LOG.with(|log| log.borrow_mut().push(ClientCall::Started));
}

fn on_updated(
    _ctx: *mut c_void,
    text: &str,
    caret_start: u32,
    caret_len: u32,
    clauses: &[CompositionClause],
) {
    CLIENT_LOG.with(|log| {
        log.borrow_mut().push(ClientCall::Updated(
            text.to_owned(),
            caret_start,
            caret_len,
            clauses.to_vec(),
        ))
    });
}

fn on_committed(_ctx: *mut c_void, text: &str) {
    CLIENT_LOG.with(|log| log.borrow_mut().push(ClientCall::Committed(text.to_owned())));
}

fn on_cancelled(_ctx: *mut c_void) {
    CLIENT_LOG.with(|log| log.borrow_mut().push(ClientCall::Cancelled));
    ORDER.with(|order| order.borrow_mut().push("cancelled"));
}

fn on_caret_rect(_ctx: *mut c_void) -> RectF {
    CLIENT_RECT.with(|rect| *rect.borrow())
}

fn on_input_scope(_ctx: *mut c_void) -> u32 {
    CLIENT_SCOPE.with(|scope| *scope.borrow())
}

fn recording_client() -> TextInputClient {
    TextInputClient {
        ctx: label(1),
        release: None,
        composition_started: on_started,
        composition_updated: on_updated,
        composition_committed: on_committed,
        composition_cancelled: on_cancelled,
        caret_rect: on_caret_rect,
        input_scope: on_input_scope,
    }
}

/// A client whose update callback registers a new client on the element and moves focus to the
/// second target re-entrantly (no borrow may be held across the callback).
fn on_updated_reentrant(
    _ctx: *mut c_void,
    _text: &str,
    _caret_start: u32,
    _caret_len: u32,
    _clauses: &[CompositionClause],
) {
    let targets = REENTRANT_TARGETS.with(|slot| slot.borrow().clone());
    if let Some((element, other)) = targets {
        register_client(&element, recording_client());
        let _ = UIElement::focus(&other, FocusState::Programmatic);
    }
}

extern "C" fn on_character_received(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if let Some(character) = args.payload::<CharacterReceivedRoutedEventArgs>() {
        CHAR_LOG.with(|log| log.borrow_mut().push(character.character()));
    }
}

#[allow(clippy::too_many_arguments)]
extern "C" fn rec_ime(
    _ctx: *mut c_void,
    window: u64,
    enabled: u32,
    caret_x: f64,
    caret_y: f64,
    caret_width: f64,
    caret_height: f64,
    input_scope: u32,
) {
    IME_CALLS.with(|calls| {
        calls.borrow_mut().push(ImeCall {
            window,
            enabled: enabled != 0,
            caret_x,
            caret_y,
            caret_width,
            caret_height,
            input_scope,
        })
    });
    ORDER.with(|order| order.borrow_mut().push(if enabled != 0 { "ime:on" } else { "ime:off" }));
}

extern "C" fn rec_noop(_ctx: *mut c_void, _window: u64) {}

fn install_recording_services() {
    IME_CALLS.with(|calls| calls.borrow_mut().clear());
    uno_host::services::install(uno_host::services::HostServices {
        size: uno_host::services::HOST_SERVICES_V1_SIZE,
        abi_version: uno_host::services::HOST_SERVICES_ABI_VERSION,
        ctx: std::ptr::null_mut(),
        request_frame: Some(rec_noop),
        set_cursor: None,
        set_pointer_capture: None,
        set_ime_state: Some(rec_ime),
        get_hover_time_ms: None,
        ..uno_host::services::HostServices::EMPTY
    })
    .expect("install recording HostServices");
}

fn reset_state() {
    let _ = take_client_log();
    let _ = take_char_log();
    let _ = take_order();
    CLIENT_SCOPE.with(|scope| *scope.borrow_mut() = 0);
    set_rect(RectF {
        x: 10.0_f32,
        y: 20.0,
        width: 1.0,
        height: 16.0,
    });
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) -> uno_element::InputResult {
    window_input(&root.content_root(), event).expect("valid input event")
}

fn composition<'a>(
    kind: InputKind,
    text: &'a str,
    caret_start: u32,
    caret_len: u32,
) -> InputEvent<'a> {
    InputEvent::new(kind, TS)
        .with_text(text)
        .with_caret(caret_start, caret_len)
}

fn test_root() -> support::TestRoot {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.content_root().set_host_window(7);
    root
}

/// Root Grid 200x200 > ContentControl with a CharacterReceived recorder.
fn control_with_recorder(root: &support::TestRoot) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let grid = Grid::create();
    let control = ContentControl::create();
    support::append_child(&grid, &control);
    root.set_content(&grid);
    UIElement::add_handler(
        &control,
        CHARACTER_RECEIVED,
        on_character_received,
        label(2),
        None,
        false,
    );
    (grid, control)
}

/// Root Grid > focused ContentControl carrying the recording client at `scope`.
fn focused_client_tree_with_scope(scope: u32) -> (support::TestRoot, Strong<DependencyObject>) {
    install_recording_services();
    reset_state();
    CLIENT_SCOPE.with(|slot| *slot.borrow_mut() = scope);
    let root = test_root();
    let (_grid, control) = control_with_recorder(&root);
    register_client(&control, recording_client());
    assert!(UIElement::focus(&control, FocusState::Programmatic));
    (root, control)
}

/// Root Grid 200x200 > focused ContentControl carrying the recording client.
fn client_tree() -> (support::TestRoot, Strong<DependencyObject>) {
    focused_client_tree_with_scope(0)
}

// ---- Task 1 tracer ----

#[test]
fn tracer_focus_turns_ime_on_and_composition_events_reach_the_focused_client() {
    let (root, control) = client_tree();

    let calls = take_ime_calls();
    assert_eq!(
        calls,
        vec![ImeCall {
            window: 7,
            enabled: true,
            caret_x: 10.0,
            caret_y: 20.0,
            caret_width: 1.0,
            caret_height: 16.0,
            input_scope: 0,
        }],
        "focusing an element with a client sends one IME-enabled call with its caret rect and scope"
    );

    send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
    send(&root, &composition(InputKind::CompositionUpdate, "ka", 2, 0));
    send(&root, &composition(InputKind::CompositionCommit, "か", 0, 0));

    assert_eq!(
        take_client_log(),
        vec![
            ClientCall::Started,
            ClientCall::Updated("ka".to_owned(), 2, 0, Vec::new()),
            ClientCall::Committed("か".to_owned()),
        ],
        "start, update and commit reach the focused client in order"
    );
    assert!(
        take_char_log().is_empty(),
        "no CharacterReceived runs for text the client consumed"
    );
    unregister_client(&control);
    uno_host::services::uninstall();
}

// ---- Task 2: seam edge behaviour ----

#[test]
fn update_with_empty_text_keeps_composition_open() {
    let (root, control) = client_tree();
    let _ = take_client_log();

    send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
    send(&root, &composition(InputKind::CompositionUpdate, "", 0, 0));
    send(&root, &composition(InputKind::CompositionUpdate, "a", 1, 0));

    assert_eq!(
        take_client_log(),
        vec![
            ClientCall::Started,
            ClientCall::Updated(String::new(), 0, 0, Vec::new()),
            ClientCall::Updated("a".to_owned(), 1, 0, Vec::new()),
        ],
        "an empty update is delivered and the composition stays open (no second start)"
    );
    unregister_client(&control);
    uno_host::services::uninstall();
}

#[test]
fn commit_with_empty_text_closes_composition_and_inserts_nothing() {
    let (root, control) = client_tree();
    let _ = take_client_log();

    send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
    send(&root, &composition(InputKind::CompositionUpdate, "x", 1, 0));
    send(&root, &composition(InputKind::CompositionCommit, "", 0, 0));
    // The composition is closed: a following update starts a fresh composition.
    send(&root, &composition(InputKind::CompositionUpdate, "y", 1, 0));

    assert_eq!(
        take_client_log(),
        vec![
            ClientCall::Started,
            ClientCall::Updated("x".to_owned(), 1, 0, Vec::new()),
            ClientCall::Committed(String::new()),
            ClientCall::Started,
            ClientCall::Updated("y".to_owned(), 1, 0, Vec::new()),
        ],
        "an empty commit tells the client the composition ended and closes it"
    );
    unregister_client(&control);
    uno_host::services::uninstall();
}

#[test]
fn hangul_commit_without_open_composition_is_delivered_once() {
    let (root, control) = client_tree();
    let _ = take_client_log();

    send(&root, &composition(InputKind::CompositionCommit, "한", 0, 0));

    assert_eq!(
        take_client_log(),
        vec![ClientCall::Committed("한".to_owned())],
        "a commit with no open composition (Korean order) inserts its text once"
    );
    assert!(
        take_char_log().is_empty(),
        "the commit goes to the client, not CharacterReceived"
    );
    unregister_client(&control);
    uno_host::services::uninstall();
}

#[test]
fn update_without_start_is_treated_as_start_then_update() {
    let (root, control) = client_tree();
    let _ = take_client_log();

    send(&root, &composition(InputKind::CompositionUpdate, "ka", 2, 0));

    assert_eq!(
        take_client_log(),
        vec![
            ClientCall::Started,
            ClientCall::Updated("ka".to_owned(), 2, 0, Vec::new()),
        ],
        "an update with no preceding start is a start followed by the update"
    );
    unregister_client(&control);
    uno_host::services::uninstall();
}

#[test]
fn cancel_notifies_once_and_second_cancel_is_ignored() {
    let (root, control) = client_tree();
    let _ = take_client_log();

    send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
    send(&root, &composition(InputKind::CompositionUpdate, "ka", 2, 0));
    send(&root, &InputEvent::new(InputKind::CompositionCancel, TS));
    send(&root, &InputEvent::new(InputKind::CompositionCancel, TS));

    assert_eq!(
        take_client_log(),
        vec![
            ClientCall::Started,
            ClientCall::Updated("ka".to_owned(), 2, 0, Vec::new()),
            ClientCall::Cancelled,
        ],
        "cancel notifies the client once and a second cancel is ignored"
    );
    unregister_client(&control);
    uno_host::services::uninstall();
}

#[test]
fn surrogate_offset_inside_a_pair_is_moved_to_the_pair_start() {
    let (root, control) = client_tree();
    let _ = take_client_log();

    send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
    send(&root, &composition(InputKind::CompositionUpdate, "😀", 1, 0));
    send(&root, &composition(InputKind::CompositionUpdate, "a😀", 2, 0));

    assert_eq!(
        take_client_log(),
        vec![
            ClientCall::Started,
            ClientCall::Updated("😀".to_owned(), 0, 0, Vec::new()),
            ClientCall::Updated("a😀".to_owned(), 1, 0, Vec::new()),
        ],
        "a caret offset inside a surrogate pair is moved to the pair's start"
    );
    unregister_client(&control);
    uno_host::services::uninstall();
}

#[test]
fn clauses_and_text_are_delivered_unchanged_without_normalisation() {
    let (root, control) = client_tree();
    let _ = take_client_log();

    let text = "e\u{0301}"; // e + combining acute: not NFC "é"
    let clause = CompositionClause {
        start: 0,
        len: 2,
        attribute: 5,
    };
    send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
    send(
        &root,
        &composition(InputKind::CompositionUpdate, text, 2, 0).with_clauses(&[clause]),
    );

    let log = take_client_log();
    let ClientCall::Updated(delivered, caret_start, caret_len, clauses) = &log[1] else {
        panic!("expected an update, got {:?}", log[1]);
    };
    assert_eq!(
        delivered.as_bytes(),
        text.as_bytes(),
        "text crosses the seam byte for byte, with no normalisation"
    );
    assert_ne!(delivered.as_str(), "é");
    assert_eq!((*caret_start, *caret_len), (2, 0));
    assert_eq!(clauses, &vec![clause], "clauses in UTF-16 units are unchanged");
    unregister_client(&control);
    uno_host::services::uninstall();
}

#[test]
fn focus_loss_during_composition_cancels_before_ime_disabled() {
    install_recording_services();
    reset_state();
    let root = test_root();
    let (grid, control_a) = control_with_recorder(&root);
    let control_b = ContentControl::create();
    support::append_child(&grid, &control_b);
    register_client(&control_a, recording_client());
    assert!(UIElement::focus(&control_a, FocusState::Programmatic));
    send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
    send(&root, &composition(InputKind::CompositionUpdate, "ka", 2, 0));

    let _ = take_client_log();
    let _ = take_order();
    let _ = take_ime_calls();
    assert!(UIElement::focus(&control_b, FocusState::Programmatic));

    assert_eq!(
        take_order(),
        vec!["cancelled", "ime:off"],
        "the open composition is cancelled before the IME is disabled for the new element"
    );
    assert_eq!(take_client_log(), vec![ClientCall::Cancelled]);
    let ime = take_ime_calls();
    assert_eq!(ime.len(), 1);
    assert!(!ime[0].enabled);
    unregister_client(&control_a);
    uno_host::services::uninstall();
}

/// A host passes only a change on to the input method (`uno-host-win32`, `ime::apply_state`), so the
/// composition would go on in the next box without the "off".
#[test]
fn a_composition_does_not_go_on_in_the_next_text_box() {
    for (scope, composing, expected) in [
        (0, true, &["cancelled", "ime:off", "ime:on"][..]),
        (INPUT_SCOPE_PASSWORD, true, &["cancelled", "ime:off"]),
        (0, false, &["ime:on"]),
        (INPUT_SCOPE_PASSWORD, false, &["ime:off"]),
    ] {
        let (root, first) = client_tree();
        let second = ContentControl::create();
        support::append_child(&root.content_root().root_visual().expect("the page"), &second);
        register_client(&second, recording_client());
        if composing {
            send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
            send(&root, &composition(InputKind::CompositionUpdate, "ka", 2, 0));
        }
        CLIENT_SCOPE.with(|slot| *slot.borrow_mut() = scope);
        let _ = take_order();

        assert!(UIElement::focus(&second, FocusState::Programmatic));

        assert_eq!(take_order(), expected, "scope {scope}, composing: {composing}");
        unregister_client(&first);
        unregister_client(&second);
        uno_host::services::uninstall();
    }
}

#[test]
fn unregister_during_composition_clears_state_and_disables_ime() {
    let (root, control) = client_tree();
    send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
    send(&root, &composition(InputKind::CompositionUpdate, "ka", 2, 0));
    let _ = take_client_log();
    let _ = take_order();
    let _ = take_ime_calls();

    unregister_client(&control);

    assert_eq!(take_order(), vec!["ime:off"], "unregistering the focused client disables the IME");
    // The composition state is cleared: a cancel is ignored and an update reaches no client.
    send(&root, &InputEvent::new(InputKind::CompositionCancel, TS));
    send(&root, &composition(InputKind::CompositionUpdate, "z", 1, 0));
    assert!(take_client_log().is_empty());
    // With no client, a commit is delivered as CharacterReceived per UTF-16 code unit.
    send(&root, &composition(InputKind::CompositionCommit, "ab", 0, 0));
    assert_eq!(take_char_log(), vec![u16::from(b'a'), u16::from(b'b')]);
    uno_host::services::uninstall();
}

#[test]
fn no_client_commit_delivers_character_received_per_code_unit() {
    install_recording_services();
    reset_state();
    let root = test_root();
    let (_grid, control) = control_with_recorder(&root);
    assert!(UIElement::focus(&control, FocusState::Programmatic));
    let _ = take_ime_calls();
    let _ = take_char_log();

    send(&root, &composition(InputKind::CompositionUpdate, "x", 1, 0));
    assert!(
        take_char_log().is_empty(),
        "updates are ignored when the focused element has no client"
    );
    send(&root, &composition(InputKind::CompositionCommit, "ab", 0, 0));

    assert_eq!(
        take_char_log(),
        vec![u16::from(b'a'), u16::from(b'b')],
        "a commit with no client raises one CharacterReceived per UTF-16 code unit"
    );
    assert!(take_client_log().is_empty(), "no client callback runs");
    uno_host::services::uninstall();
}

#[test]
fn password_input_scope_sends_ime_disabled() {
    let (root, control) = focused_client_tree_with_scope(INPUT_SCOPE_PASSWORD);

    assert_eq!(
        take_ime_calls(),
        vec![ImeCall {
            window: 7,
            enabled: false,
            caret_x: 0.0,
            caret_y: 0.0,
            caret_width: 0.0,
            caret_height: 0.0,
            input_scope: INPUT_SCOPE_PASSWORD,
        }],
        "a password input scope turns the IME off on focus"
    );

    set_rect(RectF {
        x: 30.0_f32,
        y: 20.0,
        width: 1.0,
        height: 16.0,
    });
    notify_caret_changed(&control);
    prepare_frame(&root.content_root(), 0).expect("frame");
    assert!(take_ime_calls().iter().all(|call| !call.enabled), "a password client never enables the IME");
    unregister_client(&control);
    uno_host::services::uninstall();
}

#[test]
fn notify_caret_changed_sends_ime_state_only_for_focused_client() {
    let (root, control) = client_tree();
    let _ = take_ime_calls();

    set_rect(RectF {
        x: 30.0_f32,
        y: 25.0,
        width: 1.0,
        height: 18.0,
    });
    notify_caret_changed(&control);
    prepare_frame(&root.content_root(), 0).expect("frame");
    assert_eq!(
        take_ime_calls(),
        vec![ImeCall {
            window: 7,
            enabled: true,
            caret_x: 30.0,
            caret_y: 25.0,
            caret_width: 1.0,
            caret_height: 18.0,
            input_scope: 0,
        }],
        "a caret move on the focused client re-sends the rectangle"
    );

    let grid = root.content_root().root_visual().expect("root visual");
    let other = ContentControl::create();
    support::append_child(&grid, &other);
    register_client(&other, recording_client());
    notify_caret_changed(&other);
    prepare_frame(&root.content_root(), 0).expect("frame");
    assert!(
        take_ime_calls().is_empty(),
        "a caret change on a non-focused element sends no IME state"
    );
    unregister_client(&control);
    unregister_client(&other);
    uno_host::services::uninstall();
}

#[test]
fn reentrant_client_calls_register_and_moves_focus_without_borrow_panic() {
    install_recording_services();
    reset_state();
    let root = test_root();
    let (grid, control_a) = control_with_recorder(&root);
    let control_b = ContentControl::create();
    support::append_child(&grid, &control_b);
    let mut reentrant = recording_client();
    reentrant.composition_updated = on_updated_reentrant;
    register_client(&control_a, reentrant);
    REENTRANT_TARGETS.with(|slot| {
        *slot.borrow_mut() = Some((control_a.clone(), control_b.clone()));
    });
    assert!(UIElement::focus(&control_a, FocusState::Programmatic));
    let _ = take_order();

    send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
    send(&root, &composition(InputKind::CompositionUpdate, "ka", 2, 0));

    let focused = FocusManager::get_focused_element(&root.content_root().xaml_root())
        .expect("an element is focused");
    assert!(focused.ptr_eq(&control_b), "the re-entrant focus move took effect");
    assert_eq!(
        take_order(),
        vec!["cancelled", "ime:off"],
        "the open composition is cancelled and the IME is disabled for the new focus"
    );
    REENTRANT_TARGETS.with(|slot| *slot.borrow_mut() = None);
    unregister_client(&control_a);
    unregister_client(&control_b);
    uno_host::services::uninstall();
}

// =============================================================================================
// 08-04: TextBox and the shared TextEditModel (CTRL-02, CTRL-04)
// =============================================================================================

use uno_appmodel::clipboard::Clipboard;
use uno_appmodel::data_package::DataPackage;
use uno_element::automation::automation_properties;
use uno_element::automation::uia_pattern_provider::{self as patterns, PATTERN_VALUE};
use uno_element::automation::{AutomationError, AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::keyboard::{
    VIRTUAL_KEY_MODIFIER_CONTROL, VIRTUAL_KEY_MODIFIER_SHIFT,
};
use uno_element::text_editing::text_box::{
    TextCommand, TextControlCopyingToClipboardEventArgs, TextControlCuttingToClipboardEventArgs,
    TextControlPasteEventArgs, TextBoxBeforeTextChangingEventArgs,
};
use uno_element::text_editing::{TextBox, TextEditModel};
use uno_element::{
    Button, ContentPresenter, Control, ControlTemplate, FindNextElementOptions,
    FocusNavigationDirection, KeyboardAccelerator, KeyboardAcceleratorCollection, Panel, StackPanel,
    TemplateContext, TemplateFactory, TextBlock, UIElementCollection, VisualState, VisualStateGroup,
    VisualStateManager,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_TEXTBOX_BEFORETEXTCHANGING, EVENT_TEXTBOX_COPYINGTOCLIPBOARD,
    EVENT_TEXTBOX_CUTTINGTOCLIPBOARD, EVENT_TEXTBOX_PASTE,
};
use uno_props::Value as TbValue;

const TB_VK_BACK: u32 = 8;
const TB_VK_RETURN: u32 = 13;
const TB_VK_SHIFT: u32 = 16;
const TB_VK_END: u32 = 35;
const TB_VK_HOME: u32 = 36;
const TB_VK_LEFT: u32 = 37;
const TB_VK_UP: u32 = 38;
const TB_VK_RIGHT: u32 = 39;
const TB_VK_INSERT: u32 = 45;
const TB_VK_DELETE: u32 = 46;
const TB_VK_A: u32 = 65;
const TB_VK_C: u32 = 67;
const TB_VK_S: u32 = 83;
const TB_VK_V: u32 = 86;
const TB_VK_X: u32 = 88;
const TB_VK_F3: u32 = 114;

thread_local! {
    static TB_BEFORE_TEXT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static TB_KEY_DOWNS: RefCell<u32> = const { RefCell::new(0) };
    static TB_ACCELERATORS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static TB_RECURSIVE: RefCell<(u32, bool)> = const { RefCell::new((0, false)) };
    static TB_RECURSIVE_TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn tb_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    let content = ContentPresenter::create();
    cx.register_name("ContentElement", &content).expect("ContentElement");
    let placeholder = TextBlock::create();
    cx.register_name("PlaceholderTextContentPresenter", &placeholder)
        .expect("PlaceholderTextContentPresenter");
    let delete = Button::create();
    cx.register_name("DeleteButton", &delete).expect("DeleteButton");
    let children = Panel::children(&root).expect("grid children");
    UIElementCollection::append(&children, TbValue::Object(content)).expect("append ContentElement");
    UIElementCollection::append(&children, TbValue::Object(placeholder)).expect("append placeholder");
    UIElementCollection::append(&children, TbValue::Object(delete)).expect("append DeleteButton");
    let common = VisualStateGroup::create_named("CommonStates");
    for name in ["Normal", "PointerOver", "Focused", "Disabled"] {
        VisualStateGroup::add_state(&common, &VisualState::create_named(name)).expect("state");
    }
    let buttons = VisualStateGroup::create_named("ButtonStates");
    for name in ["ButtonVisible", "ButtonCollapsed"] {
        VisualStateGroup::add_state(&buttons, &VisualState::create_named(name)).expect("state");
    }
    VisualStateManager::set_visual_state_groups(&root, &[common, buttons]).expect("groups");
    root
}

fn tb_create() -> Strong<DependencyObject> {
    let text_box = TextBox::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(uno_meta::tables::TYPE_TEXTBOX), TemplateFactory::new(tb_template));
    Control::set_template(&text_box, Some(&template)).expect("Template");
    text_box
}

fn tb_tree_with(children: &[&Strong<DependencyObject>]) -> support::TestRoot {
    support::install_committed_fonts();
    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    for child in children {
        support::append_child(&panel, child);
    }
    root.set_content(&panel);
    root.layout().expect("layout");
    root
}

fn tb_tree() -> (support::TestRoot, Strong<DependencyObject>) {
    let text_box = tb_create();
    let root = tb_tree_with(&[&text_box]);
    (root, text_box)
}

fn tb_focus(text_box: &Strong<DependencyObject>) {
    assert!(UIElement::focus(text_box, FocusState::Programmatic));
    // The queued GotFocus (OnGotFocus: visual states, caret) runs on the next dispatcher pass.
    support::drain_posted_work();
}

fn tb_set_bool(text_box: &DependencyObject, property: u32, value: bool) {
    text_box
        .set_value(PropertyIndex(property), TbValue::Bool(value))
        .expect("bool property");
}

fn tb_type(root: &support::TestRoot, text: &str) {
    send(root, &InputEvent::new(InputKind::Character, TS).with_text(text));
}

fn tb_key(root: &support::TestRoot, key: u32, modifiers: u32) {
    let event = InputEvent::new(InputKind::KeyDown, TS)
        .with_key(key, 0, 1)
        .with_modifiers(modifiers);
    send(root, &event);
}

extern "C" fn tb_on_before_text_changing(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    TB_BEFORE_TEXT.with(|log| log.borrow_mut().push(TextBox::text(sender)));
}

extern "C" fn tb_on_key_down_count(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    TB_KEY_DOWNS.with(|count| *count.borrow_mut() += 1);
}

fn tb_take_key_downs() -> u32 {
    TB_KEY_DOWNS.with(|count| std::mem::replace(&mut *count.borrow_mut(), 0))
}

fn tb_watch_key_down(text_box: &Strong<DependencyObject>) {
    UIElement::add_handler(
        text_box,
        EventIndex(uno_meta::tables::EVENT_UIELEMENT_KEYDOWN),
        tb_on_key_down_count,
        std::ptr::null_mut(),
        None,
        false,
    );
}

thread_local! {
    static TB_KEY_HANDLED: RefCell<bool> = const { RefCell::new(false) };
}

extern "C" fn tb_on_key_down_handled(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    TB_KEY_HANDLED.with(|handled| *handled.borrow_mut() = args.handled());
}

fn tb_watch_key_handled(text_box: &Strong<DependencyObject>) {
    UIElement::add_handler(
        text_box,
        EventIndex(uno_meta::tables::EVENT_UIELEMENT_KEYDOWN),
        tb_on_key_down_handled,
        std::ptr::null_mut(),
        None,
        true,
    );
}

fn tb_take_key_handled() -> bool {
    TB_KEY_HANDLED.with(|handled| std::mem::replace(&mut *handled.borrow_mut(), false))
}

fn tb_current_state(text_box: &DependencyObject, group_name: &str) -> Option<String> {
    let root = Control::template_root(text_box)?;
    let group = VisualStateManager::visual_state_groups(&root)
        .into_iter()
        .find(|group| VisualStateGroup::name(group).as_deref() == Some(group_name))?;
    VisualStateGroup::current_state(&group).and_then(|state| VisualState::name(&state))
}

// ---- Given_TextBox.cs rows ----

#[test]
fn when_before_text_changing() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "Test");
    TB_BEFORE_TEXT.with(|log| log.borrow_mut().clear());
    UIElement::add_handler(
        &text_box,
        EventIndex(EVENT_TEXTBOX_BEFORETEXTCHANGING),
        tb_on_before_text_changing,
        std::ptr::null_mut(),
        None,
        false,
    );
    let _ = TextBox::set_text(&text_box, "Something");
    let seen = TB_BEFORE_TEXT.with(|log| std::mem::take(&mut *log.borrow_mut()));
    assert_eq!(seen, vec!["Test".to_owned()], "the handler sees the old text");
    assert_eq!(TextBox::text(&text_box), "Something");
}

#[test]
fn when_calling_select_with_negative_values() {
    let (_root, text_box) = tb_tree();
    assert!(TextBox::select(&text_box, 0, -1).is_err());
    assert!(TextBox::select(&text_box, -1, 0).is_err());
}

#[test]
fn when_calling_select_with_in_range_values() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "0123456789");
    tb_focus(&text_box);
    assert_eq!(TextBox::selection_start(&text_box), 0);
    assert_eq!(TextBox::selection_length(&text_box), 0);
    TextBox::select(&text_box, 1, 7).expect("Select");
    assert_eq!(TextBox::selection_start(&text_box), 1);
    assert_eq!(TextBox::selection_length(&text_box), 7);
}

#[test]
fn when_calling_select_with_out_of_range_length() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "0123456789");
    tb_focus(&text_box);
    TextBox::select(&text_box, 1, 20).expect("Select");
    assert_eq!(TextBox::selection_start(&text_box), 1);
    assert_eq!(TextBox::selection_length(&text_box), 9);
}

#[test]
fn when_calling_select_with_out_of_range_start() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "0123456789");
    tb_focus(&text_box);
    TextBox::select(&text_box, 20, 5).expect("Select");
    assert_eq!(TextBox::selection_start(&text_box), 10);
    assert_eq!(TextBox::selection_length(&text_box), 0);
}

#[test]
fn when_selection_start_set() {
    let text_box = tb_create();
    let button = Button::create();
    let _root = tb_tree_with(&[&text_box, &button]);
    let _ = TextBox::set_text(&text_box, "0123456789");
    assert!(UIElement::focus(&button, FocusState::Programmatic));
    TextBox::set_selection_start(&text_box, 3).expect("SelectionStart");
    tb_focus(&text_box);
    assert_eq!(TextBox::selection_start(&text_box), 3);
}

#[test]
fn when_focus_changes_selection_start_preserved() {
    let text_box = tb_create();
    let button = Button::create();
    let _root = tb_tree_with(&[&text_box, &button]);
    let _ = TextBox::set_text(&text_box, "0123456789");
    tb_focus(&text_box);
    TextBox::set_selection_start(&text_box, 3).expect("SelectionStart");
    assert!(UIElement::focus(&button, FocusState::Programmatic));
    assert_eq!(TextBox::selection_start(&text_box), 3);
    tb_focus(&text_box);
    assert_eq!(TextBox::selection_start(&text_box), 3);
}

#[test]
fn when_selected_text_start_zero() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    tb_focus(&text_box);
    TextBox::select(&text_box, 0, 0).expect("Select");
    TextBox::set_selected_text(&text_box, "1234").expect("SelectedText");
    assert_eq!(TextBox::text(&text_box), "1234ABCDEFGHIJKLMNOPQRSTUVWXYZ");
}

#[test]
fn when_selected_text_end_of_text() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    tb_focus(&text_box);
    TextBox::select(&text_box, 26, 0).expect("Select");
    TextBox::set_selected_text(&text_box, "1234").expect("SelectedText");
    assert_eq!(TextBox::text(&text_box), "ABCDEFGHIJKLMNOPQRSTUVWXYZ1234");
}

#[test]
fn when_selected_text_middle_of_text() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    tb_focus(&text_box);
    TextBox::select(&text_box, 2, 22).expect("Select");
    TextBox::set_selected_text(&text_box, "1234").expect("SelectedText");
    assert_eq!(TextBox::text(&text_box), "AB1234YZ");
}

#[test]
fn when_selected_text_all_text_to_empty() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    tb_focus(&text_box);
    TextBox::select(&text_box, 0, 26).expect("Select");
    TextBox::set_selected_text(&text_box, "").expect("SelectedText");
    assert_eq!(TextBox::text(&text_box), "");
    assert_eq!(TextBox::selection_start(&text_box), 0);
    assert_eq!(TextBox::selection_length(&text_box), 0);
}

#[test]
fn when_text_set_on_initial_load() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    assert_eq!(
        TextBox::editor_text(&text_box).as_deref(),
        Some("ABCDEFGHIJKLMNOPQRSTUVWXYZ")
    );
}

extern "C" fn tb_on_text_changed_recursive(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let text = TextBox::text(sender);
    TB_RECURSIVE.with(|state| {
        let mut state = state.borrow_mut();
        state.0 += 1;
        let current = state.0;
        if text != format!("Text{current}") {
            state.1 = true;
        } else if current < 5 {
            drop(state);
            if let Some(target) = TB_RECURSIVE_TARGET.with(|slot| slot.borrow().clone()) {
                let _ = TextBox::set_text(&target, &format!("Text{}", current + 1));
            }
        }
    });
}

#[test]
fn when_changes_in_text_changed() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "Waiting");
    TB_RECURSIVE.with(|state| *state.borrow_mut() = (0, false));
    TB_RECURSIVE_TARGET.with(|slot| *slot.borrow_mut() = Some(text_box.clone()));
    UIElement::add_handler(
        &text_box,
        EventIndex(uno_meta::tables::EVENT_TEXTBOX_TEXTCHANGED),
        tb_on_text_changed_recursive,
        std::ptr::null_mut(),
        None,
        false,
    );
    let _ = TextBox::set_text(&text_box, "Text1");
    let (count, failed) = TB_RECURSIVE.with(|state| *state.borrow());
    TB_RECURSIVE_TARGET.with(|slot| *slot.borrow_mut() = None);
    assert!(!failed, "Text changed to an incorrect value");
    assert_eq!(count, 5);
    assert_eq!(TextBox::text(&text_box), "Text5");
}

#[test]
fn when_read_only_update_text() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "Text");
    tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ISREADONLY, true);
    let _ = TextBox::set_text(&text_box, "Something");
    assert_eq!(TextBox::text(&text_box), "Something");
}

// ---- Given_TextBox.skia.cs rows ----

#[test]
fn when_basic_input() {
    let (root, text_box) = tb_tree();
    tb_focus(&text_box);
    tb_type(&root, "Hello world");
    assert_eq!(TextBox::text(&text_box), "Hello world");
    assert_eq!(TextBox::selection_start(&text_box), 11);
    assert_eq!(TextBox::selection_length(&text_box), 0);
}

#[test]
fn when_basic_input_with_arrow_keys() {
    let (root, text_box) = tb_tree();
    tb_focus(&text_box);
    tb_type(&root, "world");
    assert_eq!(TextBox::selection_start(&text_box), 5);
    for i in 1..=5 {
        tb_key(&root, TB_VK_LEFT, 0);
        assert_eq!(TextBox::selection_start(&text_box), 5 - i);
        assert_eq!(TextBox::selection_length(&text_box), 0);
    }
    tb_type(&root, "Hello ");
    assert_eq!(TextBox::text(&text_box), "Hello world");
    assert_eq!(TextBox::selection_start(&text_box), 6);
    assert_eq!(TextBox::selection_length(&text_box), 0);
}

#[test]
fn when_basic_input_with_home_end() {
    let (root, text_box) = tb_tree();
    tb_focus(&text_box);
    tb_type(&root, "world");
    tb_key(&root, TB_VK_HOME, 0);
    assert_eq!(TextBox::selection_start(&text_box), 0);
    tb_type(&root, "Hello ");
    assert_eq!(TextBox::text(&text_box), "Hello world");
    assert_eq!(TextBox::selection_start(&text_box), 6);
    tb_key(&root, TB_VK_END, 0);
    assert_eq!(TextBox::selection_start(&text_box), 11);
    assert_eq!(TextBox::selection_length(&text_box), 0);
}

#[test]
fn when_end_and_shift_end_at_position_zero() {
    let (root, text_box) = tb_tree();
    tb_focus(&text_box);
    tb_type(&root, "hello world");
    tb_key(&root, TB_VK_HOME, 0);
    assert_eq!(TextBox::selection_start(&text_box), 0);
    tb_key(&root, TB_VK_END, 0);
    assert_eq!(TextBox::selection_start(&text_box), 11);
    tb_key(&root, TB_VK_HOME, 0);
    assert_eq!(TextBox::selection_start(&text_box), 0);
    tb_key(&root, TB_VK_END, VIRTUAL_KEY_MODIFIER_SHIFT);
    assert_eq!(TextBox::selection_start(&text_box), 0);
    assert_eq!(TextBox::selection_length(&text_box), 11);
}

#[test]
fn when_home_empty_text_box() {
    let (root, text_box) = tb_tree();
    tb_focus(&text_box);
    tb_key(&root, TB_VK_HOME, 0);
    assert_eq!(TextBox::text(&text_box), "");
    assert_eq!(TextBox::selection_start(&text_box), 0);
    assert_eq!(TextBox::selection_length(&text_box), 0);
}

#[test]
fn when_selection_with_keyboard_no_mod_and_shift() {
    let (root, text_box) = tb_tree();
    tb_focus(&text_box);
    tb_type(&root, "Hello world");
    for i in 1..=11 {
        tb_key(&root, TB_VK_LEFT, VIRTUAL_KEY_MODIFIER_SHIFT);
        assert_eq!(TextBox::selection_start(&text_box), 11 - i);
        assert_eq!(TextBox::selection_length(&text_box), i);
    }
    for i in 1..=5 {
        tb_key(&root, TB_VK_RIGHT, VIRTUAL_KEY_MODIFIER_SHIFT);
        assert_eq!(TextBox::selection_start(&text_box), i);
        assert_eq!(TextBox::selection_length(&text_box), 11 - i);
    }
    tb_key(&root, TB_VK_LEFT, 0);
    assert_eq!((TextBox::selection_start(&text_box), TextBox::selection_length(&text_box)), (5, 0));
    tb_key(&root, TB_VK_END, VIRTUAL_KEY_MODIFIER_SHIFT);
    assert_eq!((TextBox::selection_start(&text_box), TextBox::selection_length(&text_box)), (5, 6));
    tb_key(&root, TB_VK_RIGHT, 0);
    assert_eq!((TextBox::selection_start(&text_box), TextBox::selection_length(&text_box)), (11, 0));
    tb_key(&root, TB_VK_HOME, VIRTUAL_KEY_MODIFIER_SHIFT);
    assert_eq!((TextBox::selection_start(&text_box), TextBox::selection_length(&text_box)), (0, 11));
    tb_key(&root, TB_VK_RIGHT, 0);
    assert_eq!((TextBox::selection_start(&text_box), TextBox::selection_length(&text_box)), (11, 0));
}

#[test]
fn when_ctrl_a() {
    let (root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "hello world");
    tb_watch_key_down(&text_box);
    tb_focus(&text_box);
    let _ = tb_take_key_downs();
    tb_key(&root, TB_VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(TextBox::selection_start(&text_box), 0);
    assert_eq!(tb_take_key_downs(), 0);
    assert_eq!(TextBox::selection_length(&text_box), 11);
    tb_key(&root, TB_VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(TextBox::selection_start(&text_box), 0);
    assert_eq!(tb_take_key_downs(), 0);
    assert_eq!(TextBox::selection_length(&text_box), 11);
}

#[test]
fn when_shift() {
    let (root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "hello world");
    tb_watch_key_down(&text_box);
    tb_focus(&text_box);
    let _ = tb_take_key_downs();
    tb_key(&root, TB_VK_SHIFT, 0);
    assert_eq!(TextBox::text(&text_box), "hello world");
    assert_eq!(tb_take_key_downs(), 1);
}

#[test]
fn when_alt_or_win_key_alone() {
    let (root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "hello world");
    tb_watch_key_down(&text_box);
    tb_focus(&text_box);
    let _ = tb_take_key_downs();
    for key in [18u32, 164, 165, 91, 92] {
        tb_key(&root, key, 0);
        assert_eq!(TextBox::text(&text_box), "hello world");
        assert_eq!(tb_take_key_downs(), 1);
    }
}

#[test]
fn when_ctrl_home_end() {
    let (root, text_box) = tb_tree();
    tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ACCEPTSRETURN, true);
    let _ = TextBox::set_text(&text_box, "lorem\nipsum\r\ndolor");
    assert_eq!(TextBox::text(&text_box), "lorem\ripsum\rdolor");
    tb_focus(&text_box);
    tb_key(&root, TB_VK_END, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(
        TextBox::selection_start(&text_box) as usize,
        TextBox::text(&text_box).encode_utf16().count()
    );
    assert_eq!(TextBox::selection_length(&text_box), 0);
    tb_key(&root, TB_VK_HOME, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(TextBox::selection_start(&text_box), 0);
    assert_eq!(TextBox::selection_length(&text_box), 0);
}

#[test]
fn when_ctrl_delete() {
    let (root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "lorem ipsum dolor");
    tb_focus(&text_box);
    assert_eq!(TextBox::selection_start(&text_box), 0);
    tb_key(&root, TB_VK_DELETE, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(TextBox::text(&text_box), "ipsum dolor");
    assert_eq!(TextBox::selection_start(&text_box), 0);
    assert_eq!(TextBox::selection_length(&text_box), 0);
    tb_key(&root, TB_VK_DELETE, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(TextBox::text(&text_box), "dolor");
    assert_eq!(TextBox::selection_start(&text_box), 0);
}

#[test]
fn when_ctrl_backspace() {
    let (root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "lorem ipsum dolor");
    tb_focus(&text_box);
    TextBox::select(&text_box, 17, 0).expect("Select");
    tb_key(&root, TB_VK_BACK, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(TextBox::text(&text_box), "lorem ipsum ");
    assert_eq!(TextBox::selection_start(&text_box), 12);
    tb_key(&root, TB_VK_BACK, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(TextBox::text(&text_box), "lorem ");
    assert_eq!(TextBox::selection_start(&text_box), 6);
    assert_eq!(TextBox::selection_length(&text_box), 0);
}

#[test]
fn when_enter_but_not_multiline() {
    let (root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "hello world");
    tb_focus(&text_box);
    TextBox::select(&text_box, 2, 0).expect("Select");
    let before = UIElement::desired_size(&text_box);
    tb_key(&root, TB_VK_RETURN, 0);
    assert_eq!(TextBox::text(&text_box), "hello world");
    assert_eq!(TextBox::selection_start(&text_box), 2);
    assert_eq!(TextBox::selection_length(&text_box), 0);
    assert_eq!(UIElement::desired_size(&text_box), before);
}

#[test]
fn when_selection_with_keyboard_no_mod_ctrl_and_shift() {
    let (root, text_box) = tb_tree();
    tb_focus(&text_box);
    tb_type(&root, "Hello &(%&^( w0.rld");
    tb_key(&root, TB_VK_HOME, 0);
    for expected in [6, 13, 15, 16, 19] {
        tb_key(&root, TB_VK_RIGHT, VIRTUAL_KEY_MODIFIER_CONTROL);
        assert_eq!(TextBox::selection_start(&text_box), expected);
        assert_eq!(TextBox::selection_length(&text_box), 0);
    }
}

#[test]
fn when_read_only() {
    let (root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "Initial");
    tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ISREADONLY, true);
    tb_watch_key_down(&text_box);
    tb_focus(&text_box);
    let _ = tb_take_key_downs();
    tb_key(&root, TB_VK_A, 0);
    assert_eq!(TextBox::text(&text_box), "Initial");
    assert_eq!(TextBox::selection_start(&text_box), 0);
    assert_eq!(tb_take_key_downs(), 1);
    tb_key(&root, TB_VK_LEFT, 0);
    assert_eq!(TextBox::selection_start(&text_box), 0);
    assert_eq!(tb_take_key_downs(), 1);
    tb_key(&root, TB_VK_RIGHT, 0);
    assert_eq!(TextBox::selection_start(&text_box), 1);
    assert_eq!(tb_take_key_downs(), 0);
}

#[test]
fn when_non_ascii_characters() {
    let (root, text_box) = tb_tree();
    tb_focus(&text_box);
    tb_type(&root, "صباح الخير");
    assert_eq!(TextBox::text(&text_box), "صباح الخير");
}

#[test]
fn when_copy_paste() {
    // `useInsert` of the upstream test.
    for use_insert in [false, true] {
        let (paste, copy) = if use_insert {
            ((TB_VK_INSERT, VIRTUAL_KEY_MODIFIER_SHIFT), (TB_VK_INSERT, VIRTUAL_KEY_MODIFIER_CONTROL))
        } else {
            ((TB_VK_V, VIRTUAL_KEY_MODIFIER_CONTROL), (TB_VK_C, VIRTUAL_KEY_MODIFIER_CONTROL))
        };
        let (root, text_box) = tb_tree();
        tb_watch_key_handled(&text_box);
        tb_focus(&text_box);
        let mut package = DataPackage::new();
        let text = "copied content";
        package.set_text(text);
        Clipboard::set_content(&package);
        tb_key(&root, paste.0, paste.1);
        assert!(!tb_take_key_handled(), "KeyDown args stay unhandled");
        assert_eq!(TextBox::text(&text_box), text);
        TextBox::select(&text_box, 2, 4).expect("Select");
        tb_key(&root, copy.0, copy.1);
        assert!(!tb_take_key_handled());
        assert_eq!(
            Clipboard::get_content().get_text().expect("clipboard text"),
            &text[2..6]
        );
        assert_eq!(TextBox::selection_start(&text_box), 2);
        assert_eq!(TextBox::selection_length(&text_box), 4);
        TextBox::select(&text_box, text.len() as i32 - 1, 0).expect("Select");
        tb_key(&root, paste.0, paste.1);
        assert_eq!(TextBox::text(&text_box), "copied contenpiedt");
        assert_eq!(TextBox::selection_start(&text_box), 17);
        assert_eq!(TextBox::selection_length(&text_box), 0);
        TextBox::select(&text_box, 6, 3).expect("Select");
        tb_key(&root, paste.0, paste.1);
        assert_eq!(TextBox::text(&text_box), "copiedpiedntenpiedt");
        assert_eq!(TextBox::selection_start(&text_box), 10);
        assert_eq!(TextBox::selection_length(&text_box), 0);
    }
}

#[test]
fn when_cut_paste() {
    let (root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "Hello world");
    tb_watch_key_handled(&text_box);
    tb_focus(&text_box);
    TextBox::select(&text_box, 2, 4).expect("Select");
    tb_key(&root, TB_VK_X, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert!(!tb_take_key_handled());
    assert_eq!(Clipboard::get_content().get_text().expect("clipboard text"), "llo ");
    assert_eq!(TextBox::text(&text_box), "Heworld");
    assert_eq!(TextBox::selection_start(&text_box), 2);
    assert_eq!(TextBox::selection_length(&text_box), 0);
    TextBox::select(&text_box, 6, 0).expect("Select");
    tb_key(&root, TB_VK_V, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(TextBox::text(&text_box), "Heworlllo d");
    assert_eq!(TextBox::selection_start(&text_box), 10);
    TextBox::select(&text_box, 6, 3).expect("Select");
    tb_key(&root, TB_VK_V, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(TextBox::text(&text_box), "Heworlllo  d");
    assert_eq!(TextBox::selection_start(&text_box), 10);
}

#[test]
fn when_multiline_line_feed() {
    let (_root, text_box) = tb_tree();
    tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ACCEPTSRETURN, true);
    let _ = TextBox::set_text(&text_box, "lorem\nipsum\r\ndolor");
    assert_eq!(TextBox::text(&text_box), "lorem\ripsum\rdolor");
}

#[test]
fn when_multiline_return_selected() {
    let (root, text_box) = tb_tree();
    tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ACCEPTSRETURN, true);
    let _ = TextBox::set_text(&text_box, "hello\rworld");
    TextBox::select(&text_box, 4, 0).expect("Select");
    tb_focus(&text_box);
    tb_key(&root, TB_VK_RIGHT, VIRTUAL_KEY_MODIFIER_SHIFT);
    tb_key(&root, TB_VK_RIGHT, VIRTUAL_KEY_MODIFIER_SHIFT);
    assert_eq!(TextBox::selected_text(&text_box), "o\r");
    tb_key(&root, TB_VK_RIGHT, VIRTUAL_KEY_MODIFIER_SHIFT);
    assert_eq!(TextBox::selected_text(&text_box), "o\rw");
}

#[test]
fn when_up_with_without_shift() {
    let (root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "Lorem ipsum");
    tb_watch_key_down(&text_box);
    tb_focus(&text_box);
    TextBox::select(&text_box, 4, 0).expect("Select");
    let _ = tb_take_key_downs();
    tb_key(&root, TB_VK_UP, 0);
    assert_eq!(TextBox::selection_start(&text_box), 4);
    assert_eq!(TextBox::selection_length(&text_box), 0);
    assert_eq!(tb_take_key_downs(), 1);
    tb_key(&root, TB_VK_UP, VIRTUAL_KEY_MODIFIER_SHIFT);
    assert_eq!(TextBox::selection_start(&text_box), 0);
    assert_eq!(TextBox::selection_length(&text_box), 4);
    assert_eq!(tb_take_key_downs(), 0);
}

#[test]
fn when_multiline_new_line_left_right() {
    let (root, text_box) = tb_tree();
    tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ACCEPTSRETURN, true);
    let _ = TextBox::set_text(&text_box, "Lorem ipsum\rdolor sit\ramet consectetur\radipiscing");
    tb_focus(&text_box);
    TextBox::select(&text_box, 11, 0).expect("Select");
    tb_key(&root, TB_VK_RIGHT, 0);
    assert_eq!(TextBox::selection_start(&text_box), 12);
    assert_eq!(TextBox::selection_length(&text_box), 0);
}

#[test]
fn when_selection_initial_then_text_changed() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "Initial");
    tb_focus(&text_box);
    assert_eq!(TextBox::selection_start(&text_box), 0);
    TextBox::select(&text_box, 7, 0).expect("Select");
    assert_eq!(TextBox::selection_start(&text_box), 7);
    let _ = TextBox::set_text(&text_box, "Changed");
    assert_eq!(TextBox::selection_start(&text_box), 0);
    assert_eq!(TextBox::selection_length(&text_box), 0);
}

// ---- Given_TextBox_TextCopies.skia.cs rows ----

fn tb_expected_text(accepts_return: bool, inserted: &str) -> String {
    let full = format!("a{inserted}b");
    if accepts_return {
        full.replace("\r\n", "\r").replace('\n', "\r")
    } else {
        let end = full.find(['\r', '\n']).unwrap_or(full.len());
        full[..end].to_owned()
    }
}

#[test]
fn when_text_with_line_endings_enters_then_it_is_normalized_as_before() {
    for accepts_return in [true, false] {
        for line_ending in ["\r", "\n", "\r\n"] {
            let inserted = format!("x{line_ending}y");
            // Without AcceptsReturn Uno also cuts the text behind the inserted line; the port keeps
            // it, as RichEdit does (tracking/deviations/14-04-inserted-text.md).
            let entered = if accepts_return { "ax\ryb" } else { "axb" };
            // Paste.
            {
                let (_root, text_box) = tb_tree();
                tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ACCEPTSRETURN, accepts_return);
                let _ = TextBox::set_text(&text_box, "ab");
                TextBox::select(&text_box, 1, 0).expect("Select");
                let mut package = DataPackage::new();
                package.set_text(&inserted);
                Clipboard::set_content(&package);
                TextBox::paste_from_clipboard(&text_box);
                assert_eq!(TextBox::text(&text_box), entered);
            }
            // Programmatic Text set.
            {
                let (_root, text_box) = tb_tree();
                tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ACCEPTSRETURN, accepts_return);
                let _ = TextBox::set_text(&text_box, &format!("a{inserted}b"));
                assert_eq!(TextBox::text(&text_box), tb_expected_text(accepts_return, &inserted));
            }
            // SelectedText set.
            {
                let (_root, text_box) = tb_tree();
                tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ACCEPTSRETURN, accepts_return);
                let _ = TextBox::set_text(&text_box, "ab");
                TextBox::select(&text_box, 1, 0).expect("Select");
                TextBox::set_selected_text(&text_box, &inserted).expect("SelectedText");
                assert_eq!(TextBox::text(&text_box), entered);
            }
            // CharacterReceived: control characters (line endings) do not enter.
            {
                let (root, text_box) = tb_tree();
                tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ACCEPTSRETURN, accepts_return);
                let _ = TextBox::set_text(&text_box, "ab");
                tb_focus(&text_box);
                TextBox::select(&text_box, 1, 0).expect("Select");
                tb_type(&root, &inserted);
                assert_eq!(TextBox::text(&text_box), "axyb");
            }
            // IME commit (the CRLF composition case is the upstream inconclusive bug).
            if !(accepts_return && line_ending == "\r\n") {
                let (root, text_box) = tb_tree();
                tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ACCEPTSRETURN, accepts_return);
                let _ = TextBox::set_text(&text_box, "ab");
                tb_focus(&text_box);
                TextBox::select(&text_box, 1, 0).expect("Select");
                send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
                send(
                    &root,
                    &composition(
                        InputKind::CompositionUpdate,
                        &inserted,
                        inserted.encode_utf16().count() as u32,
                        0,
                    ),
                );
                send(&root, &composition(InputKind::CompositionCommit, &inserted, 0, 0));
                assert_eq!(TextBox::text(&text_box), entered);
            }
        }
    }
}

// ---- Given_TextBox.ContextFlyout.cs rows ----

#[test]
fn when_can_paste_clipboard_content_with_text() {
    let (_root, text_box) = tb_tree();
    let mut package = DataPackage::new();
    package.set_text("Hello");
    Clipboard::set_content(&package);
    tb_focus(&text_box);
    assert!(TextBox::can_paste_clipboard_content(&text_box));
}

#[test]
fn when_can_paste_clipboard_content_empty_clipboard() {
    let (_root, text_box) = tb_tree();
    Clipboard::clear();
    tb_focus(&text_box);
    assert!(!TextBox::can_paste_clipboard_content(&text_box));
}

#[test]
fn when_can_paste_clipboard_content_read_only() {
    let (_root, text_box) = tb_tree();
    tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ISREADONLY, true);
    let mut package = DataPackage::new();
    package.set_text("Hello");
    Clipboard::set_content(&package);
    tb_focus(&text_box);
    assert!(!TextBox::can_paste_clipboard_content(&text_box));
}

// ---- Given_AccessibleTextBox.cs rows ----

fn tb_peer(text_box: &Strong<DependencyObject>) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(text_box).expect("peer");
    let provider = AutomationPeer::get_pattern(&peer, PATTERN_VALUE)
        .expect("GetPattern")
        .expect("Value pattern");
    (peer, provider)
}

#[test]
fn when_text_box_focused_then_value_exposed() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "Hello world");
    let (_peer, provider) = tb_peer(&text_box);
    assert_eq!(patterns::value::value(&provider), Ok("Hello world".to_owned()));
}

#[test]
fn when_text_entered_then_value_syncs() {
    let (_root, text_box) = tb_tree();
    let (_peer, provider) = tb_peer(&text_box);
    patterns::value::set_value(&provider, "New text").expect("SetValue");
    assert_eq!(TextBox::text(&text_box), "New text");
    assert_eq!(patterns::value::value(&provider), Ok("New text".to_owned()));
}

#[test]
fn when_text_box_created_then_has_edit_control_type() {
    let (_root, text_box) = tb_tree();
    let (peer, _provider) = tb_peer(&text_box);
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(4));
    assert_eq!(AutomationPeer::get_class_name(&peer), Ok("TextBox".to_owned()));
}

#[test]
fn when_text_box_has_automation_name_then_name_is_exposed() {
    let (_root, text_box) = tb_tree();
    automation_properties::set_name(&text_box, "Enter your name").expect("Name");
    let (peer, _provider) = tb_peer(&text_box);
    assert_eq!(AutomationPeer::get_name(&peer), Ok("Enter your name".to_owned()));
}

#[test]
fn when_text_box_is_read_only_then_value_provider_is_read_only() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "Read only text");
    tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ISREADONLY, true);
    let (_peer, provider) = tb_peer(&text_box);
    assert_eq!(patterns::value::is_read_only(&provider), Ok(true));
    assert_eq!(
        patterns::value::set_value(&provider, "x"),
        Err(AutomationError::InvalidOperation)
    );
    assert_eq!(TextBox::text(&text_box), "Read only text");
}

#[test]
fn when_header_is_text_block_then_name_is_header_text() {
    let (_root, text_box) = tb_tree();
    let header = TextBlock::create();
    let _ = TextBlock::set_text(&header, TbValue::Str("Email".into()));
    text_box
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_TEXTBOX_HEADER),
            TbValue::Object(header),
        )
        .expect("Header");
    let (peer, _provider) = tb_peer(&text_box);
    assert_eq!(AutomationPeer::get_name(&peer), Ok("Email".to_owned()));
}

// ---- Edge cases and model tests ----

#[test]
fn text_edit_model_debug_omits_committed_and_composing_text() {
    let mut model = TextEditModel::new();
    assert!(model.set_text("DUMMY_COMMITTED", false, 0));
    model.set_selection(2, 3);
    model.composition_updated("DUMMY_COMPOSING");
    assert_eq!(model.composition(), "DUMMY_COMPOSING");
    for debug in [format!("{model:?}"), format!("{model:#?}")] {
        assert!(!debug.contains("DUMMY_COMMITTED"));
        assert!(!debug.contains("DUMMY_COMPOSING"));
        assert!(debug.contains("selection_start: 2"));
        assert!(debug.contains("selection_length: 3"));
    }
}

#[test]
fn text_edit_model_empty_text_and_select_all() {
    let mut model = TextEditModel::new();
    assert_eq!(model.text(), "");
    assert_eq!(model.selection_start(), 0);
    assert_eq!(model.selection_length(), 0);
    assert_eq!(model.selected_text(), "");
    model.select_all();
    assert_eq!((model.selection_start(), model.selection_length()), (0, 0));
}

#[test]
fn text_edit_model_emoji_surrogate_pairs() {
    let mut model = TextEditModel::new();
    assert!(model.set_text("a😀b", false, 0));
    assert_eq!(model.len_utf16(), 4);
    // An offset inside the surrogate pair floors to the pair's start (1).
    model.set_selection(2, 0);
    assert_eq!(model.selection_start(), 1);
    model.set_selection(1, 2);
    assert_eq!(model.selected_text(), "😀");
    // Deleting the previous code point removes the whole pair, never half.
    model.set_selection(3, 0);
    assert!(model.delete_previous_code_point());
    assert_eq!(model.text(), "ab");
}

#[test]
fn text_edit_model_offsets_beyond_end_clamp() {
    let mut model = TextEditModel::new();
    assert!(model.set_text("abc", false, 0));
    assert_eq!(model.floor(99), 3);
    model.set_selection(50, 10);
    assert_eq!((model.selection_start(), model.selection_length()), (3, 0));
    assert!(model.select(10, 0).is_ok());
    assert_eq!(model.selection_start(), 3);
}

#[test]
fn text_edit_model_paste_at_max_length_truncates_without_splitting_pairs() {
    let mut model = TextEditModel::new();
    assert!(model.set_text("ab", false, 5));
    model.set_selection(2, 0);
    assert!(model.insert_str("😀c", false, 5));
    assert_eq!(model.text(), "ab😀c");
    assert_eq!(model.len_utf16(), 5);
    assert!(!model.insert_str("x", false, 5));
    let mut model = TextEditModel::new();
    assert!(model.set_text("abcd", false, 5));
    model.set_selection(4, 0);
    assert!(!model.insert_str("😀", false, 5));
    assert_eq!(model.text(), "abcd");
}

#[test]
fn text_box_emoji_surrogate_selection_and_copy() {
    let (root, text_box) = tb_tree();
    tb_focus(&text_box);
    tb_type(&root, "a😀b");
    assert_eq!(TextBox::text(&text_box), "a😀b");
    assert_eq!(TextBox::selection_start(&text_box), 4);
    // Offset 2 is inside the emoji pair: floor to 1.
    TextBox::select(&text_box, 2, 0).expect("Select");
    assert_eq!(TextBox::selection_start(&text_box), 1);
    TextBox::select(&text_box, 1, 2).expect("Select");
    assert_eq!(TextBox::selected_text(&text_box), "😀");
    let copied = TextBox::copy_selection_to_clipboard(&text_box).expect("copy");
    assert_eq!(copied, "😀");
    assert_eq!(Clipboard::get_content().get_text().expect("clipboard"), "😀");
    // Backspace over the emoji deletes the whole pair.
    TextBox::select(&text_box, 3, 0).expect("Select");
    tb_key(&root, TB_VK_BACK, 0);
    assert_eq!(TextBox::text(&text_box), "ab");
}

#[test]
fn text_box_ime_composition_over_selection_and_cancel() {
    let (root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "abc");
    tb_focus(&text_box);
    TextBox::select(&text_box, 1, 1).expect("Select");
    send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
    send(&root, &composition(InputKind::CompositionUpdate, "XY", 2, 0));
    assert_eq!(TextBox::composition_text(&text_box), "XY");
    assert_eq!(TextBox::editor_text(&text_box).as_deref(), Some("aXYc"));
    send(&root, &composition(InputKind::CompositionCommit, "XY", 0, 0));
    assert_eq!(TextBox::text(&text_box), "aXYc");
    assert_eq!(TextBox::composition_text(&text_box), "");
    assert_eq!(TextBox::selection_start(&text_box), 3);
    // Cancelling a composition restores the pre-composition text.
    TextBox::select(&text_box, 1, 2).expect("Select");
    send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
    send(&root, &composition(InputKind::CompositionUpdate, "Z", 1, 0));
    send(&root, &InputEvent::new(InputKind::CompositionCancel, TS));
    assert_eq!(TextBox::text(&text_box), "aXYc");
    assert_eq!(TextBox::composition_text(&text_box), "");
}

/// Other changes of the text end the composition, so the host's IME session starts again (Uno
/// `ImeSessionCoordinator.RestartSession`).
#[test]
fn text_box_set_text_during_a_composition_restarts_the_ime() {
    install_recording_services();
    let (root, text_box) = tb_tree();
    tb_focus(&text_box);
    send(&root, &composition(InputKind::CompositionUpdate, "ni", 2, 0));
    let _ = take_ime_calls();
    TextBox::set_text(&text_box, "set").expect("Text");
    let states: Vec<bool> = take_ime_calls().iter().map(|call| call.enabled).collect();
    assert_eq!(states[..2], [false, true]);
    assert!(states[1..].iter().all(|enabled| *enabled));
    TextBox::set_text(&text_box, "again").expect("Text");
    assert!(take_ime_calls().iter().all(|call| call.enabled));
    uno_host::services::uninstall();
}

#[test]
fn text_box_before_text_changing_cancel_refuses_the_write() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "keep");
    thread_local! {
        static CANCELLED: RefCell<Option<TextBoxBeforeTextChangingEventArgs>> = const { RefCell::new(None) };
    }
    extern "C" fn cancel_write(
        _ctx: *mut c_void,
        _sender: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        if let Some(payload) = args.payload_mut::<TextBoxBeforeTextChangingEventArgs>() {
            payload.set_cancel(true);
            CANCELLED.set(Some(payload.clone()));
        }
    }
    UIElement::add_handler(
        &text_box,
        EventIndex(EVENT_TEXTBOX_BEFORETEXTCHANGING),
        cancel_write,
        std::ptr::null_mut(),
        None,
        false,
    );
    let result = TextBox::set_text(&text_box, "DUMMY_PROPOSED");
    assert!(result.is_err(), "the cancelled write returns a typed error");
    assert_eq!(TextBox::text(&text_box), "keep");
    let payload = CANCELLED.take().expect("BeforeTextChanging payload");
    assert_eq!(payload.new_text(), "DUMMY_PROPOSED");
    for debug in [format!("{payload:?}"), format!("{payload:#?}")] {
        assert!(!debug.contains("DUMMY_PROPOSED"));
        assert!(debug.contains("cancel: true"));
    }
}

#[test]
fn text_box_placeholder_and_delete_button_follow_the_text() {
    let (root, text_box) = tb_tree();
    let placeholder = Control::get_template_child(&text_box, "PlaceholderTextContentPresenter")
        .expect("placeholder part");
    assert!(matches!(
        placeholder.get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY)),
        TbValue::Enum(0)
    ));
    tb_focus(&text_box);
    tb_type(&root, "x");
    assert!(matches!(
        placeholder.get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY)),
        TbValue::Enum(1)
    ));
    let delete_button = Control::get_template_child(&text_box, "DeleteButton").expect("delete part");
    assert!(matches!(
        delete_button.get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY)),
        TbValue::Enum(0)
    ));
    let mut args = RoutedEventArgs::new();
    uno_element::raise_direct_event(
        &delete_button,
        EventIndex(EVENT_BUTTONBASE_CLICK),
        &mut args,
    );
    assert_eq!(TextBox::text(&text_box), "");
}

#[test]
fn text_box_visual_states_follow_focus_and_pointer() {
    let (_root, text_box) = tb_tree();
    assert_eq!(tb_current_state(&text_box, "CommonStates").as_deref(), Some("Normal"));
    tb_focus(&text_box);
    assert_eq!(tb_current_state(&text_box, "CommonStates").as_deref(), Some("Focused"));
    tb_set_bool(&text_box, uno_meta::tables::PROP_CONTROL_ISENABLED, false);
    assert_eq!(tb_current_state(&text_box, "CommonStates").as_deref(), Some("Disabled"));
    tb_set_bool(&text_box, uno_meta::tables::PROP_CONTROL_ISENABLED, true);
    // The delete button needs text and focus (Uno `TextBoxCore.CanShowButton`).
    let _ = TextBox::set_text(&text_box, "text");
    tb_focus(&text_box);
    assert_eq!(tb_current_state(&text_box, "ButtonStates").as_deref(), Some("ButtonVisible"));
    let _ = TextBox::set_text(&text_box, "");
    assert_eq!(tb_current_state(&text_box, "ButtonStates").as_deref(), Some("ButtonCollapsed"));
}

#[test]
fn text_box_selection_highlight_range_is_drawn() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "hello");
    TextBox::select(&text_box, 1, 3).expect("Select");
    assert_eq!(TextBox::selection_highlight_range(&text_box), Some((1, 3)));
    TextBox::select(&text_box, 2, 0).expect("Select");
    assert_eq!(TextBox::selection_highlight_range(&text_box), None);
}

#[test]
fn text_box_caret_blinks_on_the_dispatcher_clock() {
    let (root, text_box) = tb_tree();
    tb_focus(&text_box);
    assert!(TextBox::caret_visible(&text_box));
    root.pump_at(0);
    root.pump_at(530_000_000);
    assert!(!TextBox::caret_visible(&text_box), "the caret blinks off after 530 ms");
    root.pump_at(1_060_000_000);
    assert!(TextBox::caret_visible(&text_box), "the caret blinks back on");
}

#[test]
fn text_box_context_commands_follow_selection_and_clipboard() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "Test content");
    let mut package = DataPackage::new();
    package.set_text("CLIPBOARD CONTENT");
    Clipboard::set_content(&package);
    TextBox::select(&text_box, 0, 4).expect("Select");
    let state = TextBox::command_bar_state(&text_box);
    assert!(state.cut && state.copy && state.paste && state.select_all);
    TextBox::select(&text_box, 0, 0).expect("Select");
    let state = TextBox::command_bar_state(&text_box);
    assert!(!state.cut && !state.copy && state.paste && state.select_all);
    tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ISREADONLY, true);
    TextBox::select(&text_box, 0, 4).expect("Select");
    let state = TextBox::command_bar_state(&text_box);
    assert!(!state.cut && state.copy && !state.paste && state.select_all);
    TextBox::execute_command(&text_box, TextCommand::Copy);
    assert_eq!(Clipboard::get_content().get_text().expect("clipboard"), "Test");
}

#[test]
fn text_box_clipboard_events_can_handle_the_default() {
    let (_root, text_box) = tb_tree();
    let _ = TextBox::set_text(&text_box, "abc");
    TextBox::select(&text_box, 0, 2).expect("Select");
    extern "C" fn handle_paste(
        _ctx: *mut c_void,
        _sender: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        if let Some(payload) = args.payload_mut::<TextControlPasteEventArgs>() {
            payload.set_handled(true);
        }
    }
    extern "C" fn handle_cut(
        _ctx: *mut c_void,
        _sender: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        if let Some(payload) = args.payload_mut::<TextControlCuttingToClipboardEventArgs>() {
            payload.set_handled(true);
        }
    }
    extern "C" fn handle_copy(
        _ctx: *mut c_void,
        _sender: &DependencyObject,
        args: &mut RoutedEventArgs,
    ) {
        if let Some(payload) = args.payload_mut::<TextControlCopyingToClipboardEventArgs>() {
            payload.set_handled(true);
        }
    }
    UIElement::add_handler(
        &text_box,
        EventIndex(EVENT_TEXTBOX_PASTE),
        handle_paste,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        &text_box,
        EventIndex(EVENT_TEXTBOX_CUTTINGTOCLIPBOARD),
        handle_cut,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        &text_box,
        EventIndex(EVENT_TEXTBOX_COPYINGTOCLIPBOARD),
        handle_copy,
        std::ptr::null_mut(),
        None,
        false,
    );
    let mut package = DataPackage::new();
    package.set_text("ZZ");
    Clipboard::set_content(&package);
    assert!(!TextBox::paste_from_clipboard(&text_box));
    assert_eq!(TextBox::text(&text_box), "abc");
    assert!(TextBox::cut_selection_to_clipboard(&text_box).is_none());
    assert_eq!(TextBox::text(&text_box), "abc");
    assert!(TextBox::copy_selection_to_clipboard(&text_box).is_none());
}

// ---- Task 2 tracker rows ----

extern "C" fn tb_on_accelerator(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let label = match ctx as usize {
        1 => "a",
        2 => "left",
        3 => "f3",
        4 => "ctrl+s",
        _ => "other",
    };
    TB_ACCELERATORS.with(|log| log.borrow_mut().push(label));
    if let Some(payload) = args.payload_mut::<uno_element::KeyboardAcceleratorInvokedEventArgs>() {
        payload.set_handled(true);
    }
}

#[test]
fn validate_text_input_and_keyboard_accelerator() {
    let text_box = tb_create();
    let button = Button::create();
    let collection = UIElement::keyboard_accelerators(&button);
    for (index, (key, modifiers)) in [
        (TB_VK_A, 0),
        (TB_VK_LEFT, 0),
        (TB_VK_F3, 0),
        (TB_VK_S, VIRTUAL_KEY_MODIFIER_CONTROL),
    ]
    .into_iter()
    .enumerate()
    {
        let accelerator = KeyboardAccelerator::create();
        KeyboardAccelerator::set_key(&accelerator, key).expect("key");
        KeyboardAccelerator::set_modifiers(&accelerator, modifiers).expect("modifiers");
        KeyboardAcceleratorCollection::add(&collection, &accelerator).expect("add");
        KeyboardAccelerator::add_invoked_handler(
            &accelerator,
            tb_on_accelerator,
            (index + 1) as *mut c_void,
            None,
        );
    }
    let root = tb_tree_with(&[&button, &text_box]);
    tb_focus(&text_box);
    TB_ACCELERATORS.with(|log| log.borrow_mut().clear());
    // Typing 'a' generates text input and does not fire the A accelerator.
    tb_key(&root, TB_VK_A, 0);
    tb_type(&root, "a");
    assert!(TB_ACCELERATORS.with(|log| log.borrow().is_empty()));
    assert_eq!(TextBox::text(&text_box), "a");
    // Left moves the caret and does not fire the Left accelerator.
    tb_key(&root, TB_VK_LEFT, 0);
    tb_key(&root, TB_VK_LEFT, 0);
    assert!(TB_ACCELERATORS.with(|log| log.borrow().is_empty()));
    // F3 and Ctrl+S fire their accelerators.
    tb_key(&root, TB_VK_F3, 0);
    assert_eq!(TB_ACCELERATORS.with(|log| log.borrow().clone()), vec!["f3"]);
    tb_key(&root, TB_VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(
        TB_ACCELERATORS.with(|log| log.borrow().clone()),
        vec!["f3", "ctrl+s"]
    );
}

#[test]
fn verify_keyboard_accelerator_can_override_control_accelerator() {
    let text_box = tb_create();
    let _ = TextBox::set_text(&text_box, "Lorem Ipsum");
    let collection = UIElement::keyboard_accelerators(&text_box);
    let accelerator = KeyboardAccelerator::create();
    KeyboardAccelerator::set_key(&accelerator, TB_VK_A).expect("key");
    KeyboardAccelerator::set_modifiers(&accelerator, VIRTUAL_KEY_MODIFIER_CONTROL).expect("modifiers");
    KeyboardAcceleratorCollection::add(&collection, &accelerator).expect("add");
    KeyboardAccelerator::add_invoked_handler(&accelerator, tb_on_accelerator, std::ptr::dangling_mut::<c_void>(), None);
    let root = tb_tree_with(&[&text_box]);
    tb_focus(&text_box);
    TB_ACCELERATORS.with(|log| log.borrow_mut().clear());
    extern "C" fn count_selection_changed(
        ctx: *mut c_void,
        _sender: &DependencyObject,
        _args: &mut RoutedEventArgs,
    ) {
        TB_ACCELERATORS.with(|log| log.borrow_mut().push(if ctx.is_null() { "x" } else { "selection_changed" }));
    }
    UIElement::add_handler(
        &text_box,
        EventIndex(uno_meta::tables::EVENT_TEXTBOX_SELECTIONCHANGED),
        count_selection_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    tb_key(&root, TB_VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(TB_ACCELERATORS.with(|log| log.borrow().clone()), vec!["a"]);
    assert_eq!(TextBox::selected_text(&text_box), "");
}

#[test]
fn when_scroll_viewer_try_move_focus() {
    let text_box1 = tb_create();
    let text_box2 = tb_create();
    let button = Button::create();
    let scroll_viewer = uno_element::scrolling::ScrollViewer::create();
    let stack = StackPanel::create();
    support::append_child(&stack, &text_box1);
    support::append_child(&stack, &text_box2);
    let _ = ContentControl::set_content(&scroll_viewer, TbValue::Object(stack));
    let grid = Grid::create();
    support::append_child(&grid, &scroll_viewer);
    support::append_child(&grid, &button);
    support::install_committed_fonts();
    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&grid);
    root.layout().expect("layout");
    assert!(UIElement::focus(&text_box1, FocusState::Programmatic));
    let options = FindNextElementOptions::with_search_root(grid.clone());
    let moved = FocusManager::try_move_focus_with_options(
        FocusNavigationDirection::Next,
        FocusState::Programmatic,
        &options,
    );
    assert!(moved);
    let focused = FocusManager::get_focused_element(&root.content_root().xaml_root()).expect("focused");
    assert!(focused.ptr_eq(&text_box2));
    let moved = FocusManager::try_move_focus_with_options(
        FocusNavigationDirection::Next,
        FocusState::Programmatic,
        &options,
    );
    assert!(moved);
    let focused = FocusManager::get_focused_element(&root.content_root().xaml_root()).expect("focused");
    assert!(focused.ptr_eq(&button));
}

#[test]
fn when_paste() {
    let (_root, text_box) = tb_tree();
    let paste_count = std::rc::Rc::new(std::cell::Cell::new(0u32));
    let count = std::rc::Rc::clone(&paste_count);
    PASTE_COUNT.with(|slot| *slot.borrow_mut() = Some(count));
    UIElement::add_handler(
        &text_box,
        EventIndex(EVENT_TEXTBOX_PASTE),
        tb_on_paste_count,
        std::ptr::null_mut(),
        None,
        false,
    );
    let mut package = DataPackage::new();
    package.set_text("a");
    Clipboard::set_content(&package);
    TextBox::paste_from_clipboard(&text_box);
    assert_eq!(paste_count.get(), 1);
    assert_eq!(TextBox::text(&text_box), "a");
    PASTE_COUNT.with(|slot| *slot.borrow_mut() = None);
}

thread_local! {
    static PASTE_COUNT: RefCell<Option<std::rc::Rc<std::cell::Cell<u32>>>> = const { RefCell::new(None) };
}

extern "C" fn tb_on_paste_count(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    PASTE_COUNT.with(|slot| {
        if let Some(count) = slot.borrow().as_ref() {
            count.set(count.get() + 1);
        }
    });
}

#[test]
fn when_style_set_from_code_behind_theme_resource_foreground_resolves_correctly() {
    let text_box = tb_create();
    let _ = TextBox::set_text(&text_box, "Hello");
    let container = uno_element::Border::create();
    support::set_f64(&container, uno_meta::tables::PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&container, uno_meta::tables::PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    let _ = uno_element::Border::set_child(&container, Some(&text_box));
    let _root = tb_tree_with(&[&container]);
    let style = uno_styling::Style::create_for_target(TypeIndex(uno_meta::tables::TYPE_TEXTBOX));
    let red = TbValue::Object(uno_props::SolidColorBrush::from_string("#FFFF0000").expect("red"));
    let setter = uno_styling::Setter::create_with(
        PropertyIndex(uno_meta::tables::PROP_CONTROL_FOREGROUND),
        red,
    );
    let setters = uno_styling::Style::setters(&style);
    uno_styling::SetterBaseCollection::add(&setters, &setter).expect("setter");
    text_box
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_STYLE),
            TbValue::Object(style),
        )
        .expect("Style");
    let foreground = text_box.get_value(PropertyIndex(uno_meta::tables::PROP_CONTROL_FOREGROUND));
    let brush = match &foreground {
        TbValue::Object(brush) => brush,
        other => panic!("Foreground should be a SolidColorBrush, got {other:?}"),
    };
    let color = uno_props::SolidColorBrush::color(brush).expect("brush colour");
    assert_eq!((color.r, color.g, color.b, color.a), (255, 0, 0, 255));
}

// ---- PasswordBox (08-05): Given_PasswordBox.cs, Given_PasswordBox.skia.cs and the PasswordBox
// rows of Given_TextBox.skia.cs / Given_AccessibleTextBox.cs. Fixed dummy passwords only
// (T-08-07). ----

use uno_element::buttons::ToggleButton;
use uno_element::text_editing::password_box::{
    DEFAULT_PASSWORD_CHAR, PASSWORD_REVEAL_MODE_HIDDEN, PASSWORD_REVEAL_MODE_PEEK, PASSWORD_REVEAL_MODE_VISIBLE,
};
use uno_element::text_editing::PasswordBox;
use uno_meta::metadata_api::{is_assignable_from, property_by_name, type_info};
use uno_meta::tables::{
    EVENT_PASSWORDBOX_PASSWORDCHANGED, EVENT_PASSWORDBOX_PASTE, EVENT_UIELEMENT_POINTEREXITED,
    EVENT_UIELEMENT_POINTERPRESSED, EVENT_UIELEMENT_POINTERRELEASED, PROP_PASSWORDBOX_ISPASSWORDREVEALBUTTONENABLED,
    PROP_PASSWORDBOX_MAXLENGTH, TYPE_CONTROL, TYPE_PASSWORDBOX, TYPE_TEXTBOX,
};

const SECRET: &str = "hunter2";

thread_local! {
    static PB_CHANGED: RefCell<u32> = const { RefCell::new(0) };
}

fn pb_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    let content = ContentPresenter::create();
    cx.register_name("ContentElement", &content).expect("ContentElement");
    let placeholder = TextBlock::create();
    cx.register_name("PlaceholderTextContentPresenter", &placeholder)
        .expect("PlaceholderTextContentPresenter");
    let reveal = ToggleButton::create();
    cx.register_name("RevealButton", &reveal).expect("RevealButton");
    let children = Panel::children(&root).expect("grid children");
    for part in [content, placeholder, reveal] {
        UIElementCollection::append(&children, TbValue::Object(part)).expect("append part");
    }
    let common = VisualStateGroup::create_named("CommonStates");
    for name in ["Normal", "PointerOver", "Focused", "Disabled"] {
        VisualStateGroup::add_state(&common, &VisualState::create_named(name)).expect("state");
    }
    let buttons = VisualStateGroup::create_named("ButtonStates");
    for name in ["ButtonVisible", "ButtonCollapsed"] {
        VisualStateGroup::add_state(&buttons, &VisualState::create_named(name)).expect("state");
    }
    VisualStateManager::set_visual_state_groups(&root, &[common, buttons]).expect("groups");
    root
}

fn pb_create() -> Strong<DependencyObject> {
    let password_box = PasswordBox::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_PASSWORDBOX), TemplateFactory::new(pb_template));
    Control::set_template(&password_box, Some(&template)).expect("Template");
    password_box
}

fn pb_tree() -> (support::TestRoot, Strong<DependencyObject>) {
    let password_box = pb_create();
    let root = tb_tree_with(&[&password_box]);
    (root, password_box)
}

fn pb_reveal_button(password_box: &DependencyObject) -> Strong<DependencyObject> {
    Control::get_template_child(password_box, "RevealButton").expect("RevealButton")
}

fn pb_raise(element: &Strong<DependencyObject>, event: u32) {
    let mut args = RoutedEventArgs::new();
    uno_element::raise_routed_event(element, EventIndex(event), &mut args);
}

extern "C" fn pb_on_password_changed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    PB_CHANGED.with(|count| *count.borrow_mut() += 1);
}

fn pb_value_provider(password_box: &Strong<DependencyObject>) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    tb_peer(password_box)
}

/// Uno `When_PasswordChar_Set`: the default mask is U+25CF on Skia desktop; a custom one sticks.
#[test]
fn when_password_char_set() {
    let password_box = PasswordBox::create();
    assert_eq!(PasswordBox::password_char(&password_box), DEFAULT_PASSWORD_CHAR);
    assert_eq!(DEFAULT_PASSWORD_CHAR, "\u{25CF}");
    PasswordBox::set_password_char(&password_box, "*").expect("PasswordChar");
    assert_eq!(PasswordBox::password_char(&password_box), "*");
}

/// Uno `When_PasswordChar_Set_To_Invalid`: empty, null, two-character and long values are refused.
#[test]
fn when_password_char_set_to_invalid() {
    for invalid in [Some(""), None, Some("AB"), Some("LongString")] {
        let password_box = PasswordBox::create();
        let value = invalid.map_or(TbValue::Null, |text| TbValue::Str(text.into()));
        assert_eq!(
            password_box.set_value(PropertyIndex(uno_meta::tables::PROP_PASSWORDBOX_PASSWORDCHAR), value),
            Err(uno_props::PropertyError::InvalidValue),
            "{invalid:?} must be refused"
        );
        assert_eq!(PasswordBox::password_char(&password_box), DEFAULT_PASSWORD_CHAR);
    }
}

/// Uno `When_PasswordChar_Visual_Comparison`: the PasswordBox displays the mask through the same
/// TextBlock layout a TextBox would use for the same characters, and a new mask redraws it.
#[test]
fn when_password_char_visual_comparison() {
    let password_box = pb_create();
    PasswordBox::set_password_char(&password_box, "A").expect("PasswordChar");
    PasswordBox::set_password(&password_box, "test").expect("Password");
    let text_box = tb_create();
    TextBox::set_text(&text_box, "AAAA").expect("Text");
    let _root = tb_tree_with(&[&password_box, &text_box]);
    assert_eq!(PasswordBox::display_text(&password_box).as_deref(), Some("AAAA"));
    assert_eq!(PasswordBox::display_text(&password_box), TextBox::editor_text(&text_box));
    PasswordBox::set_password_char(&password_box, "B").expect("PasswordChar");
    TextBox::set_text(&text_box, "BBBB").expect("Text");
    assert_eq!(PasswordBox::display_text(&password_box).as_deref(), Some("BBBB"));
    assert_eq!(PasswordBox::display_text(&password_box), TextBox::editor_text(&text_box));
}

/// Uno `When_PasswordChar_Special_Characters`: `*`, `?`, `|` and `$` mask like the same text.
#[test]
fn when_password_char_special_characters() {
    for special in ["*", "?", "|", "$"] {
        let password_box = pb_create();
        PasswordBox::set_password_char(&password_box, special).expect("PasswordChar");
        PasswordBox::set_password(&password_box, "test").expect("Password");
        let text_box = tb_create();
        TextBox::set_text(&text_box, &special.repeat(4)).expect("Text");
        let _root = tb_tree_with(&[&password_box, &text_box]);
        assert_eq!(PasswordBox::display_text(&password_box), TextBox::editor_text(&text_box), "{special}");
    }
}

/// Uno `When_Copy_Cut_Does_Not_Leak_Password`: Ctrl+C and Ctrl+X leave the clipboard and the
/// password untouched.
#[test]
fn when_copy_cut_does_not_leak_password() {
    let (root, password_box) = pb_tree();
    let mut seed = DataPackage::new();
    seed.set_text("clipboard-sentinel");
    Clipboard::set_content(&seed);
    PasswordBox::set_password(&password_box, SECRET).expect("Password");
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    PasswordBox::select_all(&password_box);
    tb_key(&root, TB_VK_C, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(Clipboard::get_content().get_text().expect("text"), "clipboard-sentinel");
    tb_key(&root, TB_VK_X, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(Clipboard::get_content().get_text().expect("text"), "clipboard-sentinel");
    assert_eq!(PasswordBox::password(&password_box), SECRET, "Ctrl+X must not remove the password");
    tb_key(&root, TB_VK_INSERT, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(Clipboard::get_content().get_text().expect("text"), "clipboard-sentinel");
    tb_key(&root, TB_VK_DELETE, VIRTUAL_KEY_MODIFIER_SHIFT);
    assert_eq!(Clipboard::get_content().get_text().expect("text"), "clipboard-sentinel");
    assert_eq!(PasswordBox::password(&password_box), SECRET, "Shift+Delete must not remove the password");
}

/// Uno `When_Derives_From_Control_Not_TextBox`.
#[test]
fn when_derives_from_control_not_text_box() {
    let password_box = PasswordBox::create();
    assert_eq!(type_info(TypeIndex(TYPE_PASSWORDBOX)).and_then(|info| info.base()), Some(TypeIndex(TYPE_CONTROL)));
    assert!(!is_assignable_from(TypeIndex(TYPE_TEXTBOX), password_box.type_index()));
}

/// Uno `When_TextBox_Only_Api_Is_Not_Reachable`: no TextBox-only property is declared on
/// PasswordBox (`Text` in particular, which used to mirror the password).
#[test]
fn when_text_box_only_api_is_not_reachable() {
    for name in [
        "Text", "SelectedText", "SelectionStart", "SelectionLength", "IsReadOnly", "AcceptsReturn", "TextWrapping",
        "CharacterCasing", "IsSpellCheckEnabled", "IsTextPredictionEnabled", "TextAlignment", "PlaceholderForeground",
        "CanUndo", "CanRedo", "ProofingMenuFlyout",
    ] {
        assert!(property_by_name(TypeIndex(TYPE_PASSWORDBOX), name).is_none(), "PasswordBox must not expose {name}");
    }
}

/// Uno `When_WinUI_Surface_Is_Declared`: the WinUI properties, methods and events exist.
#[test]
fn when_win_ui_surface_is_declared() {
    for name in [
        "Password", "PasswordChar", "PasswordRevealMode", "IsPasswordRevealButtonEnabled", "MaxLength", "Header",
        "HeaderTemplate", "PlaceholderText", "SelectionHighlightColor", "InputScope", "CanPasteClipboardContent",
        "SelectionFlyout", "Description",
    ] {
        assert!(property_by_name(TypeIndex(TYPE_PASSWORDBOX), name).is_some(), "PasswordBox must expose {name}");
    }
    // `SelectAll()` and `PasteFromClipboard()` exist; `PasswordChanged`/`Paste` are the events.
    let password_box = PasswordBox::create();
    PasswordBox::select_all(&password_box);
    let _ = PasswordBox::paste_from_clipboard(&password_box);
    assert_eq!(PasswordBox::selection(&password_box).1, PasswordBox::password(&password_box).encode_utf16().count() as u32);
    let _ = (EVENT_PASSWORDBOX_PASSWORDCHANGED, EVENT_PASSWORDBOX_PASTE);
}

/// Uno `When_Password_Is_Not_Reachable_As_Text`: no string-valued property but `Password` holds
/// the cleartext.
#[test]
fn when_password_is_not_reachable_as_text() {
    let (_root, password_box) = pb_tree();
    PasswordBox::set_password(&password_box, SECRET).expect("Password");
    let mut ty = Some(TypeIndex(TYPE_PASSWORDBOX));
    let mut checked = 0;
    while let Some(index) = ty {
        let info = type_info(index).expect("type");
        for property in info.properties() {
            if property.name() == "Password" {
                continue;
            }
            if let TbValue::Str(text) = password_box.get_value(property.id()) {
                checked += 1;
                assert_ne!(&*text, SECRET, "{} leaks the password", property.name());
            }
        }
        ty = info.base();
    }
    assert!(checked > 0);
    assert_ne!(PasswordBox::display_text(&password_box).as_deref(), Some(SECRET));
    assert_eq!(PasswordBox::password(&password_box), SECRET, "Password itself still round-trips");
}

/// Uno `When_Password_Changes_PasswordChanged_Is_Raised`.
#[test]
fn when_password_changes_password_changed_is_raised() {
    let (_root, password_box) = pb_tree();
    PB_CHANGED.with(|count| *count.borrow_mut() = 0);
    UIElement::add_handler(
        &password_box,
        EventIndex(EVENT_PASSWORDBOX_PASSWORDCHANGED),
        pb_on_password_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    PasswordBox::set_password(&password_box, "one").expect("Password");
    assert_eq!(PB_CHANGED.with(|count| *count.borrow()), 1);
    PasswordBox::set_password(&password_box, "two").expect("Password");
    assert_eq!(PB_CHANGED.with(|count| *count.borrow()), 2);
}

/// Uno `When_MaxLength_Matches_TextBox`: an over-long programmatic value is handled as TextBox
/// handles it, and a value within `MaxLength` is accepted.
#[test]
fn when_max_length_matches_text_box() {
    let reference = tb_create();
    reference.set_value(PropertyIndex(uno_meta::tables::PROP_TEXTBOX_MAXLENGTH), TbValue::I32(4)).expect("MaxLength");
    let password_box = pb_create();
    password_box.set_value(PropertyIndex(PROP_PASSWORDBOX_MAXLENGTH), TbValue::I32(4)).expect("MaxLength");
    let _root = tb_tree_with(&[&reference, &password_box]);
    TextBox::set_text(&reference, "0123456789").expect("Text");
    PasswordBox::set_password(&password_box, "0123456789").expect("Password");
    assert_eq!(TextBox::text(&reference), PasswordBox::password(&password_box));
    TextBox::set_text(&reference, "012").expect("Text");
    PasswordBox::set_password(&password_box, "012").expect("Password");
    assert_eq!(PasswordBox::password(&password_box), "012");
}

/// Uno `When_Automation_Does_Not_Expose_Password`: the peer reports IsPassword and a masked
/// value of the password's length.
#[test]
fn when_automation_does_not_expose_password() {
    let (_root, password_box) = pb_tree();
    PasswordBox::set_password(&password_box, SECRET).expect("Password");
    let (peer, provider) = pb_value_provider(&password_box);
    assert_eq!(AutomationPeer::is_password(&peer), Ok(true));
    let value = patterns::value::value(&provider).expect("Value");
    assert_ne!(value, SECRET);
    assert_eq!(value.chars().count(), SECRET.len());
    assert_eq!(AutomationPeer::get_class_name(&peer), Ok("PasswordBox".to_owned()));
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(4));
    assert_eq!(patterns::value::is_read_only(&provider), Ok(false));
}

/// Uno `When_Display_Text_Changes_Selection_Survives`: the engine's selection is drawn on the
/// display block and survives a mask change.
#[test]
fn when_display_text_changes_selection_survives() {
    let (_root, password_box) = pb_tree();
    PasswordBox::set_password(&password_box, "0123456789").expect("Password");
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    PasswordBox::select(&password_box, 2, 5).expect("Select");
    assert_eq!(PasswordBox::selection_highlight_range(&password_box), Some((2, 5)));
    PasswordBox::set_password_char(&password_box, "#").expect("PasswordChar");
    assert_eq!(PasswordBox::display_text(&password_box).as_deref(), Some("##########"));
    assert_eq!(PasswordBox::selection_highlight_range(&password_box), Some((2, 5)));
    assert_eq!(PasswordBox::selection(&password_box), (2, 5));
}

/// Uno `When_CharacterReceived_On_KeyRelease_PasswordBox`: a CharacterReceived (Alt+numpad)
/// enters the password without an IME session.
#[test]
fn when_character_received_on_key_release_password_box() {
    let (root, password_box) = pb_tree();
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    tb_type(&root, "\u{161}");
    assert_eq!(PasswordBox::password(&password_box), "\u{161}");
}

/// Uno `When_PasswordBox_TextRevealed`: typed text is masked; pressing the reveal button shows
/// the cleartext and releasing it masks it again.
#[test]
fn when_password_box_text_revealed() {
    let (root, password_box) = pb_tree();
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    tb_type(&root, "test");
    assert_eq!(PasswordBox::display_text(&password_box), Some(DEFAULT_PASSWORD_CHAR.repeat(4)));
    assert!(PasswordBox::is_reveal_button_visible(&password_box), "typed into an empty Peek box");
    assert_eq!(tb_current_state(&password_box, "ButtonStates").as_deref(), Some("ButtonVisible"));
    let reveal = pb_reveal_button(&password_box);
    pb_raise(&reveal, EVENT_UIELEMENT_POINTERPRESSED);
    assert_eq!(PasswordBox::display_text(&password_box).as_deref(), Some("test"));
    pb_raise(&reveal, EVENT_UIELEMENT_POINTERRELEASED);
    assert_eq!(PasswordBox::display_text(&password_box), Some(DEFAULT_PASSWORD_CHAR.repeat(4)));
    pb_raise(&reveal, EVENT_UIELEMENT_POINTERPRESSED);
    pb_raise(&reveal, EVENT_UIELEMENT_POINTEREXITED);
    assert!(!PasswordBox::is_password_revealed(&password_box));
}

/// Uno `When_PasswordBox_Focus_Changes`: filling the box changes its display, and losing then
/// regaining focus redraws the same masked text with the reveal button off.
#[test]
fn when_password_box_focus_changes() {
    let password_box = pb_create();
    tb_set_bool(&password_box, PROP_PASSWORDBOX_ISPASSWORDREVEALBUTTONENABLED, false);
    let button = Button::create();
    let _root = tb_tree_with(&[&password_box, &button]);
    assert!(UIElement::focus(&password_box, FocusState::Pointer));
    support::drain_posted_work();
    let empty = PasswordBox::display_text(&password_box);
    PasswordBox::set_password(&password_box, "1234567890").expect("Password");
    let filled = PasswordBox::display_text(&password_box);
    assert_ne!(empty, filled);
    assert!(UIElement::focus(&button, FocusState::Pointer));
    support::drain_posted_work();
    assert!(UIElement::focus(&password_box, FocusState::Pointer));
    support::drain_posted_work();
    assert_eq!(PasswordBox::display_text(&password_box), filled);
    assert!(!PasswordBox::is_reveal_button_visible(&password_box));
    assert_eq!(tb_current_state(&password_box, "ButtonStates").as_deref(), Some("ButtonCollapsed"));
}

/// Uno `When_PasswordBox_Then_Input_Type_Is_Password`: the peer reports IsPassword.
#[test]
fn when_password_box_then_input_type_is_password() {
    let (_root, password_box) = pb_tree();
    PasswordBox::set_password(&password_box, "secret").expect("Password");
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&password_box).expect("peer");
    assert_eq!(AutomationPeer::is_password(&peer), Ok(true));
}

/// The password input scope keeps the IME off while a PasswordBox is focused (T-05-33).
#[test]
fn password_box_focus_turns_the_ime_off_with_the_password_scope() {
    install_recording_services();
    let password_box = pb_create();
    let root = tb_tree_with(&[&password_box]);
    root.content_root().set_host_window(7);
    let _ = take_ime_calls();
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    let calls = take_ime_calls();
    assert!(!calls.is_empty());
    assert!(calls.iter().all(|call| !call.enabled && call.input_scope == INPUT_SCOPE_PASSWORD));
    uno_host::services::uninstall();
}

/// Reveal modes: `Visible` shows the cleartext without the button, `Hidden` never reveals, and a
/// pre-filled password in `Peek` gets no reveal button on focus.
#[test]
fn password_box_reveal_modes_and_prefilled_password() {
    let (_root, password_box) = pb_tree();
    PasswordBox::set_password(&password_box, SECRET).expect("Password");
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    support::drain_posted_work();
    assert_eq!(PasswordBox::password_reveal_mode(&password_box), PASSWORD_REVEAL_MODE_PEEK);
    assert!(!PasswordBox::is_reveal_button_visible(&password_box), "a pre-filled password cannot be peeked");
    PasswordBox::set_password_reveal_mode(&password_box, PASSWORD_REVEAL_MODE_VISIBLE).expect("mode");
    assert_eq!(PasswordBox::display_text(&password_box).as_deref(), Some(SECRET));
    PasswordBox::set_password_reveal_mode(&password_box, PASSWORD_REVEAL_MODE_HIDDEN).expect("mode");
    assert_eq!(PasswordBox::display_text(&password_box), Some(DEFAULT_PASSWORD_CHAR.repeat(SECRET.len())));
    // Clearing the password in Peek re-enables the button for the next entry.
    PasswordBox::set_password_reveal_mode(&password_box, PASSWORD_REVEAL_MODE_PEEK).expect("mode");
    PasswordBox::set_password(&password_box, "").expect("Password");
    PasswordBox::set_password(&password_box, "x").expect("Password");
    assert!(PasswordBox::is_reveal_button_visible(&password_box));
}

/// Masking counts UTF-16 code units (Uno `new string(passwordChar, text.Length)`): an emoji
/// password shows two masks and editing never splits the pair.
#[test]
fn password_box_masks_surrogate_pairs_per_utf16_unit() {
    let (root, password_box) = pb_tree();
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    tb_type(&root, "a\u{1F600}");
    assert_eq!(PasswordBox::password(&password_box), "a\u{1F600}");
    assert_eq!(PasswordBox::display_text(&password_box), Some(DEFAULT_PASSWORD_CHAR.repeat(3)));
    tb_key(&root, TB_VK_BACK, 0);
    assert_eq!(PasswordBox::password(&password_box), "a");
    let (_peer, provider) = pb_value_provider(&password_box);
    assert_eq!(patterns::value::value(&provider), Ok("\u{2022}".to_owned()));
}

/// An empty PasswordBox has an empty password and raises no PasswordChanged on load.
#[test]
fn password_box_empty_on_load_raises_nothing() {
    PB_CHANGED.with(|count| *count.borrow_mut() = 0);
    let password_box = pb_create();
    UIElement::add_handler(
        &password_box,
        EventIndex(EVENT_PASSWORDBOX_PASSWORDCHANGED),
        pb_on_password_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    let _root = tb_tree_with(&[&password_box]);
    assert_eq!(PasswordBox::password(&password_box), "");
    assert_eq!(PB_CHANGED.with(|count| *count.borrow()), 0);
    assert_eq!(PasswordBox::display_text(&password_box).as_deref(), Some(""));
}

/// Paste goes through the `Paste` event and is allowed; the context commands never offer Cut or
/// Copy (`When_PasswordBox_ContextFlyout_Commands_Available`'s availability, without the 08-06
/// flyout).
#[test]
fn password_box_paste_and_command_availability() {
    let (root, password_box) = pb_tree();
    let mut seed = DataPackage::new();
    seed.set_text("pasted");
    Clipboard::set_content(&seed);
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    tb_key(&root, TB_VK_V, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(PasswordBox::password(&password_box), "pasted");
    PasswordBox::select(&password_box, 0, 3).expect("Select");
    let state = PasswordBox::command_bar_state(&password_box);
    assert!(state.paste && state.select_all);
}

// ---- NumberBox (08-05): Given_NumberBox.cs, Given_NumberBox_UITest.cs ----

use uno_element::scrolling::RepeatButton;
use uno_element::text_editing::number_box::{
    NumberBoxInputState, NumberBoxValueChangedEventArgs, SPIN_BUTTON_PLACEMENT_COMPACT, SPIN_BUTTON_PLACEMENT_INLINE,
    VALIDATION_MODE_DISABLED, VALIDATION_MODE_INVALID_INPUT_OVERWRITTEN,
};
use uno_element::text_editing::number_box_parser::{NumberBoxFormatter, NumberParseError};
use uno_element::text_editing::NumberBox;
use uno_element::ButtonBase;
use uno_element::automation::uia_pattern_provider::PATTERN_RANGE_VALUE;
use uno_meta::tables::{
    EVENT_NUMBERBOX_VALUECHANGED, PROP_CONTROL_ISENABLED, PROP_NUMBERBOX_ACCEPTSEXPRESSION,
    PROP_NUMBERBOX_ISWRAPENABLED, PROP_NUMBERBOX_SMALLCHANGE, PROP_NUMBERBOX_SPINBUTTONPLACEMENTMODE,
    PROP_NUMBERBOX_VALIDATIONMODE, TYPE_NUMBERBOX,
};

const NB_VK_ESCAPE: u32 = 27;
const NB_VK_PAGE_UP: u32 = 33;
const NB_VK_DOWN: u32 = 40;

thread_local! {
    static NB_CHANGES: RefCell<Vec<(f64, f64)>> = const { RefCell::new(Vec::new()) };
    static NB_REENTRANT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn nb_setter(target: &str, value: TbValue) -> Strong<DependencyObject> {
    let setter = uno_styling::Setter::create();
    uno_styling::Setter::set_target(&setter, Some(TbValue::Str(target.into()))).expect("Target");
    uno_styling::Setter::set_value(&setter, value).expect("Value");
    setter
}

fn nb_group(name: &str, states: &[(&str, Vec<Strong<DependencyObject>>)]) -> Strong<DependencyObject> {
    let group = VisualStateGroup::create_named(name);
    for (state_name, setters) in states {
        let state = VisualState::create_named(state_name);
        for setter in setters {
            VisualState::add_setter(&state, setter).expect("state setter");
        }
        VisualStateGroup::add_state(&group, &state).expect("state");
    }
    group
}

/// A code-built copy of the Fluent NumberBox template's parts and state groups
/// (PriorityDefault/NumberBox.xaml:19-60, 115-176).
fn nb_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Grid::create();
    let input = tb_create();
    cx.register_name("InputBox", &input).expect("InputBox");
    let up = RepeatButton::create();
    cx.register_name("UpSpinButton", &up).expect("UpSpinButton");
    let down = RepeatButton::create();
    cx.register_name("DownSpinButton", &down).expect("DownSpinButton");
    let children = Panel::children(&root).expect("grid children");
    for part in [input, up.clone(), down.clone()] {
        UIElementCollection::append(&children, TbValue::Object(part)).expect("append part");
    }
    support::set_visibility(&up, false);
    support::set_visibility(&down, false);
    let visible = || TbValue::Enum(0);
    let groups = [
        nb_group("CommonStates", &[("Normal", vec![]), ("Disabled", vec![])]),
        nb_group(
            "SpinButtonStates",
            &[
                ("SpinButtonsCollapsed", vec![]),
                (
                    "SpinButtonsVisible",
                    vec![nb_setter("DownSpinButton.Visibility", visible()), nb_setter("UpSpinButton.Visibility", visible())],
                ),
                ("SpinButtonsPopup", vec![]),
            ],
        ),
        nb_group(
            "UpSpinButtonEnabledStates",
            &[
                ("UpSpinButtonEnabled", vec![]),
                ("UpSpinButtonDisabled", vec![nb_setter("UpSpinButton.IsEnabled", TbValue::Bool(false))]),
            ],
        ),
        nb_group(
            "DownSpinButtonEnabledStates",
            &[
                ("DownSpinButtonEnabled", vec![]),
                ("DownSpinButtonDisabled", vec![nb_setter("DownSpinButton.IsEnabled", TbValue::Bool(false))]),
            ],
        ),
    ];
    VisualStateManager::set_visual_state_groups(&root, &groups).expect("groups");
    root
}

fn nb_create() -> Strong<DependencyObject> {
    let number_box = NumberBox::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_NUMBERBOX), TemplateFactory::new(nb_template));
    Control::set_template(&number_box, Some(&template)).expect("Template");
    number_box
}

fn nb_load(number_box: &Strong<DependencyObject>) -> support::TestRoot {
    tb_tree_with(&[number_box])
}

fn nb_part(number_box: &DependencyObject, name: &str) -> Strong<DependencyObject> {
    Control::get_template_child(number_box, name).unwrap_or_else(|| panic!("{name}"))
}

fn nb_enabled(element: &DependencyObject) -> bool {
    !matches!(element.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), TbValue::Bool(false))
}

fn nb_set(number_box: &DependencyObject, property: u32, value: TbValue) {
    number_box.set_value(PropertyIndex(property), value).expect("property");
}

fn nb_inline(minimum: f64, maximum: f64) -> Strong<DependencyObject> {
    let number_box = nb_create();
    nb_set(&number_box, PROP_NUMBERBOX_SPINBUTTONPLACEMENTMODE, TbValue::Enum(SPIN_BUTTON_PLACEMENT_INLINE));
    NumberBox::set_minimum(&number_box, minimum).expect("Minimum");
    NumberBox::set_maximum(&number_box, maximum).expect("Maximum");
    number_box
}

extern "C" fn nb_on_value_changed(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    if let Some(change) = args.payload::<NumberBoxValueChangedEventArgs>() {
        NB_CHANGES.with(|log| log.borrow_mut().push((change.old_value(), change.new_value())));
    }
}

extern "C" fn nb_on_value_changed_reentrant(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(number_box) = NB_REENTRANT.with(|slot| slot.borrow_mut().take()) {
        NumberBox::set_value(&number_box, 7.0).expect("re-entrant Value");
    }
}

fn nb_watch(number_box: &Strong<DependencyObject>) {
    NB_CHANGES.with(|log| log.borrow_mut().clear());
    UIElement::add_handler(
        number_box,
        EventIndex(EVENT_NUMBERBOX_VALUECHANGED),
        nb_on_value_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
}

/// Uno `When_SpinButtons_Clicked_Changes_Value_By_SmallChange`.
#[test]
fn when_spin_buttons_clicked_changes_value_by_small_change() {
    let number_box = nb_inline(f64::MIN, f64::MAX);
    NumberBox::set_value(&number_box, 0.0).expect("Value");
    let _root = nb_load(&number_box);
    let up = nb_part(&number_box, "UpSpinButton");
    let down = nb_part(&number_box, "DownSpinButton");
    assert!(matches!(up.get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY)), TbValue::Enum(0)));
    ButtonBase::programmatic_click(&up);
    assert_eq!(NumberBox::value(&number_box), 1.0);
    ButtonBase::programmatic_click(&down);
    assert_eq!(NumberBox::value(&number_box), 0.0);
    nb_set(&number_box, PROP_NUMBERBOX_SMALLCHANGE, TbValue::F64(5.0));
    ButtonBase::programmatic_click(&up);
    assert_eq!(NumberBox::value(&number_box), 5.0);
}

/// Uno `When_Wrap_Enabled_SpinButtons_Wrap_At_Bounds`.
#[test]
fn when_wrap_enabled_spin_buttons_wrap_at_bounds() {
    let number_box = nb_inline(0.0, 100.0);
    nb_set(&number_box, PROP_NUMBERBOX_ISWRAPENABLED, TbValue::Bool(true));
    NumberBox::set_value(&number_box, 100.0).expect("Value");
    let _root = nb_load(&number_box);
    ButtonBase::programmatic_click(&nb_part(&number_box, "UpSpinButton"));
    assert_eq!(NumberBox::value(&number_box), 0.0, "Up wraps from Maximum to Minimum");
    ButtonBase::programmatic_click(&nb_part(&number_box, "DownSpinButton"));
    assert_eq!(NumberBox::value(&number_box), 100.0, "Down wraps from Minimum to Maximum");
}

/// Uno `When_SpinButton_Clicked_Validates_Pending_Text_First`.
#[test]
fn when_spin_button_clicked_validates_pending_text_first() {
    let number_box = nb_inline(0.0, 100.0);
    nb_set(&number_box, PROP_NUMBERBOX_SMALLCHANGE, TbValue::F64(5.0));
    NumberBox::set_value(&number_box, 0.0).expect("Value");
    let _root = nb_load(&number_box);
    NumberBox::set_text(&number_box, "50").expect("Text");
    ButtonBase::programmatic_click(&nb_part(&number_box, "UpSpinButton"));
    assert_eq!(NumberBox::value(&number_box), 55.0);
    // Typed but uncommitted text in the TextBox is validated before stepping, too.
    let text_box = NumberBox::text_box(&number_box).expect("InputBox");
    TextBox::set_text(&text_box, "20").expect("Text");
    ButtonBase::programmatic_click(&nb_part(&number_box, "UpSpinButton"));
    assert_eq!(NumberBox::value(&number_box), 25.0);
}

/// Uno `When_SpinButtons_IsEnabled_Reflects_Value_State`.
#[test]
fn when_spin_buttons_is_enabled_reflects_value_state() {
    let number_box = nb_inline(0.0, 100.0);
    let _root = nb_load(&number_box);
    let up = nb_part(&number_box, "UpSpinButton");
    let down = nb_part(&number_box, "DownSpinButton");
    assert!(!nb_enabled(&up) && !nb_enabled(&down), "NaN disables both");
    NumberBox::set_value(&number_box, 0.0).expect("Value");
    assert!(nb_enabled(&up) && !nb_enabled(&down));
    NumberBox::set_value(&number_box, 100.0).expect("Value");
    assert!(!nb_enabled(&up) && nb_enabled(&down));
    nb_set(&number_box, PROP_NUMBERBOX_ISWRAPENABLED, TbValue::Bool(true));
    assert!(nb_enabled(&up) && nb_enabled(&down), "wrapping enables both");
    nb_set(&number_box, PROP_NUMBERBOX_ISWRAPENABLED, TbValue::Bool(false));
    NumberBox::set_maximum(&number_box, 200.0).expect("Maximum");
    assert!(nb_enabled(&up) && nb_enabled(&down), "re-evaluated on Maximum");
    nb_set(&number_box, PROP_NUMBERBOX_VALIDATIONMODE, TbValue::Enum(VALIDATION_MODE_DISABLED));
    NumberBox::set_value(&number_box, 0.0).expect("Value");
    assert!(nb_enabled(&up) && nb_enabled(&down), "validation disabled enables both");
    NumberBox::set_value(&number_box, f64::NAN).expect("Value");
    assert!(!nb_enabled(&up) && !nb_enabled(&down), "NaN still disables both");
}

/// Uno `When_Minimum_Maximum_Value_Are_Coerced`.
#[test]
fn when_minimum_maximum_value_are_coerced() {
    let number_box = nb_create();
    let _root = nb_load(&number_box);
    NumberBox::set_minimum(&number_box, 0.0).expect("Minimum");
    NumberBox::set_maximum(&number_box, 100.0).expect("Maximum");
    assert_eq!((NumberBox::minimum(&number_box), NumberBox::maximum(&number_box)), (0.0, 100.0));
    NumberBox::set_value(&number_box, 10.0).expect("Value");
    NumberBox::set_value(&number_box, -1.0).expect("Value");
    assert_eq!(NumberBox::value(&number_box), 0.0, "below Minimum clamps");
    NumberBox::set_text(&number_box, "123").expect("Text");
    assert_eq!(NumberBox::value(&number_box), 100.0, "typed above Maximum clamps");
    NumberBox::set_maximum(&number_box, 90.0).expect("Maximum");
    assert_eq!(NumberBox::value(&number_box), 90.0);
    NumberBox::set_minimum(&number_box, 200.0).expect("Minimum");
    assert_eq!((NumberBox::minimum(&number_box), NumberBox::maximum(&number_box)), (200.0, 200.0));
    assert_eq!(NumberBox::value(&number_box), 200.0);
    NumberBox::set_maximum(&number_box, 150.0).expect("Maximum");
    assert_eq!((NumberBox::minimum(&number_box), NumberBox::maximum(&number_box)), (150.0, 150.0));
    assert_eq!(NumberBox::value(&number_box), 150.0);
}

/// Uno `When_AcceptsExpression_Evaluates` (every DataRow).
#[test]
fn when_accepts_expression_evaluates() {
    let rows: &[(&str, f64)] = &[
        ("5", 5.0), ("-358", -358.0), ("12.34", 12.34), ("5 + 3", 8.0), ("12345 + 67 + 890", 13302.0),
        ("000 + 0011", 11.0), ("5 - 3 + 2", 4.0), ("3 + 2 - 5", 0.0), ("9 - 2 * 6 / 4", 6.0), ("9 - -7", 16.0),
        ("9-3*2", 3.0), (" 10  *   6  ", 60.0), ("10 /( 2 + 3 )", 2.0), ("5 * -40", -200.0),
        ("(1 - 4) / (2 + 1)", -1.0), ("3 * ((4 + 8) / 2)", 18.0), ("23 * ((0 - 48) / 8)", -138.0),
        ("((74-71)*2)^3", 216.0), ("2 - 2 ^ 3", -6.0), ("2 ^ 2 ^ 2 / 2 + 9", 17.0), ("5 ^ -2", 0.04),
        ("5.09 + 14.333", 19.423), ("2.5 * 0.35", 0.875), ("-2 - 5", -7.0), ("(10)", 10.0), ("(-9)", -9.0),
        ("0^0", 1.0), ("5x + 3y", f64::NAN), ("5 + (3", f64::NAN), ("9 + (2 + 3))", f64::NAN),
        ("(2 + 3)(1 + 5)", f64::NAN), ("9 + + 7", f64::NAN), ("9 - * 7", f64::NAN), ("9 - - 7", f64::NAN),
        ("+9", f64::NAN), ("-(3 + 5)", f64::NAN),
    ];
    for &(expression, expected) in rows {
        let number_box = nb_create();
        nb_set(&number_box, PROP_NUMBERBOX_ACCEPTSEXPRESSION, TbValue::Bool(true));
        let _root = nb_load(&number_box);
        NumberBox::set_text(&number_box, "").expect("Text");
        NumberBox::set_text(&number_box, expression).expect("Text");
        if expected.is_nan() {
            assert_eq!(NumberBox::text(&number_box), "", "'{expression}' resets the text");
            assert!(NumberBox::value(&number_box).is_nan());
        } else {
            assert!((NumberBox::value(&number_box) - expected).abs() < 0.0001, "'{expression}' = {expected}");
        }
    }
}

fn nb_units_format(value: f64) -> String {
    format!("{value:.2} units")
}

fn nb_units_parse(_text: &str) -> Option<f64> {
    None
}

static NB_UNITS: NumberBoxFormatter = NumberBoxFormatter {
    format_double: nb_units_format,
    parse_double: nb_units_parse,
};

/// Uno `NumberBox_Should_Apply_CustomFormatter`.
#[test]
fn number_box_should_apply_custom_formatter() {
    let number_box = nb_create();
    let _root = nb_load(&number_box);
    NumberBox::set_number_formatter(&number_box, &NB_UNITS);
    NumberBox::set_value(&number_box, 123.456).expect("Value");
    assert_eq!(NumberBox::text(&number_box), "123.46 units");
}

/// ValueChanged carries old/new values, NaN to NaN raises nothing, and the default text format
/// rounds to ten significant digits.
#[test]
fn number_box_value_changed_args_and_formatting() {
    let number_box = nb_create();
    nb_watch(&number_box);
    let _root = nb_load(&number_box);
    NumberBox::set_value(&number_box, f64::NAN).expect("Value");
    assert!(NB_CHANGES.with(|log| log.borrow().is_empty()), "NaN to NaN is not a change");
    NumberBox::set_value(&number_box, 0.1 + 0.2).expect("Value");
    let changes = NB_CHANGES.with(|log| log.borrow().clone());
    assert_eq!(changes.len(), 1);
    assert!(changes[0].0.is_nan());
    assert_eq!(changes[0].1, 0.1 + 0.2);
    assert_eq!(NumberBox::text(&number_box), "0.3");
    let text_box = NumberBox::text_box(&number_box).expect("InputBox");
    assert_eq!(TextBox::text(&text_box), "0.3");
}

/// Hostile input (T-08-08): NaN/inf spellings, overflow and division by zero are rejected with a
/// typed state; InvalidInputOverwritten restores the text, Disabled keeps it; nothing panics.
#[test]
fn number_box_rejects_non_finite_and_unparseable_text() {
    let number_box = nb_create();
    let _root = nb_load(&number_box);
    NumberBox::set_value(&number_box, 4.0).expect("Value");
    let text_box = NumberBox::text_box(&number_box).expect("InputBox");
    let huge = format!("1{}", "0".repeat(400));
    for (text, error) in [
        ("NaN", NumberParseError::Unparseable),
        ("inf", NumberParseError::Unparseable),
        ("-Infinity", NumberParseError::Unparseable),
        ("abc", NumberParseError::Unparseable),
        (huge.as_str(), NumberParseError::NonFinite),
    ] {
        TextBox::set_text(&text_box, text).expect("Text");
        NumberBox::validate(&number_box);
        assert_eq!(NumberBox::input_state(&number_box), NumberBoxInputState::Invalid(error), "{text}");
        assert_eq!(NumberBox::value(&number_box), 4.0, "{text} leaves Value");
        assert_eq!(TextBox::text(&text_box), "4", "{text} is overwritten");
    }
    nb_set(&number_box, PROP_NUMBERBOX_ACCEPTSEXPRESSION, TbValue::Bool(true));
    TextBox::set_text(&text_box, "1 / 0").expect("Text");
    NumberBox::validate(&number_box);
    assert_eq!(NumberBox::input_state(&number_box), NumberBoxInputState::Invalid(NumberParseError::NonFinite));
    assert_eq!(NumberBox::value(&number_box), 4.0);
    nb_set(&number_box, PROP_NUMBERBOX_VALIDATIONMODE, TbValue::Enum(VALIDATION_MODE_DISABLED));
    TextBox::set_text(&text_box, "nope").expect("Text");
    NumberBox::validate(&number_box);
    assert_eq!(TextBox::text(&text_box), "nope", "Disabled keeps the text");
    assert_eq!(NumberBox::value(&number_box), 4.0);
    // Programmatic infinities clamp into range under InvalidInputOverwritten.
    nb_set(&number_box, PROP_NUMBERBOX_VALIDATIONMODE, TbValue::Enum(0));
    NumberBox::set_value(&number_box, f64::INFINITY).expect("Value");
    assert_eq!(NumberBox::value(&number_box), f64::MAX);
}

#[test]
fn number_box_rejects_non_finite_denominators_in_both_validation_modes() {
    let huge = format!("1 / 1{}", "0".repeat(400));
    for mode in [VALIDATION_MODE_INVALID_INPUT_OVERWRITTEN, VALIDATION_MODE_DISABLED] {
        let number_box = nb_create();
        nb_set(&number_box, PROP_NUMBERBOX_ACCEPTSEXPRESSION, TbValue::Bool(true));
        nb_set(&number_box, PROP_NUMBERBOX_VALIDATIONMODE, TbValue::Enum(mode));
        let _root = nb_load(&number_box);
        NumberBox::set_value(&number_box, 4.0).expect("Value");
        let text_box = NumberBox::text_box(&number_box).expect("InputBox");
        for expression in ["1 / (10 ^ 400)", huge.as_str()] {
            TextBox::set_text(&text_box, expression).expect("Text");
            NumberBox::validate(&number_box);
            assert_eq!(NumberBox::input_state(&number_box), NumberBoxInputState::Invalid(NumberParseError::NonFinite));
            assert_eq!(NumberBox::value(&number_box), 4.0);
            let expected = if mode == VALIDATION_MODE_DISABLED { expression } else { "4" };
            assert_eq!(TextBox::text(&text_box), expected);
        }
    }
}

/// Empty input: an empty (or whitespace) text makes Value NaN and the state Empty.
#[test]
fn number_box_empty_text_is_nan() {
    let number_box = nb_create();
    let _root = nb_load(&number_box);
    assert!(NumberBox::value(&number_box).is_nan());
    assert_eq!(NumberBox::text(&number_box), "");
    NumberBox::set_value(&number_box, 3.0).expect("Value");
    NumberBox::set_text(&number_box, "  ").expect("Text");
    assert!(NumberBox::value(&number_box).is_nan());
    assert_eq!(NumberBox::input_state(&number_box), NumberBoxInputState::Empty);
}

/// A ValueChanged handler that writes Value again holds no borrow; the nested write is stored
/// and the text follows it.
#[test]
fn number_box_value_changed_reentrancy() {
    let number_box = nb_create();
    let _root = nb_load(&number_box);
    NB_REENTRANT.with(|slot| *slot.borrow_mut() = Some(number_box.clone()));
    UIElement::add_handler(
        &number_box,
        EventIndex(EVENT_NUMBERBOX_VALUECHANGED),
        nb_on_value_changed_reentrant,
        std::ptr::null_mut(),
        None,
        false,
    );
    NumberBox::set_value(&number_box, 1.0).expect("Value");
    assert_eq!(NumberBox::value(&number_box), 7.0);
    assert_eq!(NumberBox::text(&number_box), "7");
}

/// Keyboard: Up/Down and PageUp/PageDown on the focused TextBox step by SmallChange/LargeChange;
/// Enter (KeyUp) validates typed text; Escape restores it.
#[test]
fn number_box_keyboard_steps_and_commits() {
    let number_box = nb_create();
    let root = nb_load(&number_box);
    NumberBox::set_value(&number_box, 10.0).expect("Value");
    let text_box = NumberBox::text_box(&number_box).expect("InputBox");
    assert!(UIElement::focus(&text_box, FocusState::Programmatic));
    tb_key(&root, TB_VK_UP, 0);
    assert_eq!(NumberBox::value(&number_box), 11.0);
    tb_key(&root, NB_VK_DOWN, 0);
    assert_eq!(NumberBox::value(&number_box), 10.0);
    tb_key(&root, NB_VK_PAGE_UP, 0);
    assert_eq!(NumberBox::value(&number_box), 20.0);
    assert_eq!(TextBox::selection_start(&text_box), 2, "the caret moves to the text end");
    TextBox::set_text(&text_box, "42").expect("Text");
    let key_up = |key: u32| send(&root, &InputEvent::new(InputKind::KeyUp, TS).with_key(key, 0, 1));
    key_up(TB_VK_RETURN);
    assert_eq!(NumberBox::value(&number_box), 42.0);
    TextBox::set_text(&text_box, "99").expect("Text");
    key_up(NB_VK_ESCAPE);
    assert_eq!(TextBox::text(&text_box), "42");
    assert_eq!(NumberBox::value(&number_box), 42.0);
}

/// NumberBoxAutomationPeer: a Spinner whose RangeValue pattern reports and sets the value.
#[test]
fn number_box_peer_reports_range_value() {
    let number_box = nb_create();
    let _root = nb_load(&number_box);
    NumberBox::set_minimum(&number_box, -5.0).expect("Minimum");
    NumberBox::set_maximum(&number_box, 50.0).expect("Maximum");
    NumberBox::set_value(&number_box, 12.0).expect("Value");
    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&number_box).expect("peer");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer), Ok(16));
    assert_eq!(AutomationPeer::get_class_name(&peer), Ok("Microsoft.UI.Xaml.Controls.NumberBox".to_owned()));
    let provider = AutomationPeer::get_pattern(&peer, PATTERN_RANGE_VALUE).expect("GetPattern").expect("RangeValue");
    assert_eq!(patterns::range_value::value(&provider), Ok(12.0));
    assert_eq!(patterns::range_value::minimum(&provider), Ok(-5.0));
    assert_eq!(patterns::range_value::maximum(&provider), Ok(50.0));
    assert_eq!(patterns::range_value::small_change(&provider), Ok(1.0));
    assert_eq!(patterns::range_value::large_change(&provider), Ok(10.0));
    assert_eq!(patterns::range_value::is_read_only(&provider), Ok(false));
    patterns::range_value::set_value(&provider, 30.0).expect("SetValue");
    assert_eq!(NumberBox::value(&number_box), 30.0);
    assert!(AutomationPeer::get_pattern(&peer, PATTERN_VALUE).expect("GetPattern").is_none());
}

// ---- 08-05 Task 3: remaining PasswordBox/NumberBox behaviour, peers and edge cases ----

/// Typing past `MaxLength` drops the extra characters and never splits a surrogate pair.
#[test]
fn password_box_typing_stops_at_max_length() {
    let (root, password_box) = pb_tree();
    password_box.set_value(PropertyIndex(PROP_PASSWORDBOX_MAXLENGTH), TbValue::I32(3)).expect("MaxLength");
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    tb_type(&root, "ab\u{1F600}cd");
    // The pair does not fit in the one unit left, so it is dropped whole; `c` fits; `d` does not.
    assert_eq!(PasswordBox::password(&password_box), "abc");
    assert_eq!(PasswordBox::display_text(&password_box), Some(DEFAULT_PASSWORD_CHAR.repeat(3)));
}

/// PasswordBoxAutomationPeer: SetValue writes the password (raising PasswordChanged), the name
/// falls back to the header then the placeholder, and the peer is a leaf.
#[test]
fn password_box_peer_set_value_name_and_children() {
    let (_root, password_box) = pb_tree();
    PB_CHANGED.with(|count| *count.borrow_mut() = 0);
    UIElement::add_handler(
        &password_box,
        EventIndex(EVENT_PASSWORDBOX_PASSWORDCHANGED),
        pb_on_password_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    let (peer, provider) = pb_value_provider(&password_box);
    patterns::value::set_value(&provider, "abc").expect("SetValue");
    assert_eq!(PasswordBox::password(&password_box), "abc");
    assert_eq!(PB_CHANGED.with(|count| *count.borrow()), 1);
    assert_eq!(patterns::value::value(&provider), Ok("\u{2022}\u{2022}\u{2022}".to_owned()));
    password_box
        .set_value(PropertyIndex(uno_meta::tables::PROP_PASSWORDBOX_PLACEHOLDERTEXT), TbValue::Str("PIN".into()))
        .expect("PlaceholderText");
    assert_eq!(AutomationPeer::get_name(&peer), Ok("PIN".to_owned()));
    password_box
        .set_value(PropertyIndex(uno_meta::tables::PROP_PASSWORDBOX_HEADER), TbValue::Str("Password".into()))
        .expect("Header");
    assert_eq!(AutomationPeer::get_name(&peer), Ok("Password".to_owned()));
    assert_eq!(AutomationPeer::get_children(&peer).map(|children| children.len()), Ok(0));
}

/// `IsPasswordRevealButtonEnabled` alone (no `PasswordRevealMode`) decides the reveal button on
/// focus, even for a pre-filled password; with `PasswordRevealMode` set it is ignored.
#[test]
fn password_box_is_password_reveal_button_enabled_without_reveal_mode() {
    let password_box = pb_create();
    tb_set_bool(&password_box, PROP_PASSWORDBOX_ISPASSWORDREVEALBUTTONENABLED, true);
    PasswordBox::set_password(&password_box, SECRET).expect("Password");
    let other = Button::create();
    let _root = tb_tree_with(&[&password_box, &other]);
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    support::drain_posted_work();
    assert!(PasswordBox::is_reveal_button_visible(&password_box));
    assert!(UIElement::focus(&other, FocusState::Programmatic));
    support::drain_posted_work();
    PasswordBox::set_password_reveal_mode(&password_box, PASSWORD_REVEAL_MODE_PEEK).expect("mode");
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    support::drain_posted_work();
    assert!(!PasswordBox::is_reveal_button_visible(&password_box), "Peek with a pre-filled password");
}

/// Left/Right/Home/End and Shift-selection move through the masked text; Backspace deletes the
/// selection.
#[test]
fn password_box_keyboard_navigation_and_delete() {
    let (root, password_box) = pb_tree();
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    tb_type(&root, "abcd");
    tb_key(&root, TB_VK_HOME, 0);
    assert_eq!(PasswordBox::selection(&password_box), (0, 0));
    tb_key(&root, TB_VK_RIGHT, VIRTUAL_KEY_MODIFIER_SHIFT);
    tb_key(&root, TB_VK_RIGHT, VIRTUAL_KEY_MODIFIER_SHIFT);
    assert_eq!(PasswordBox::selection(&password_box), (0, 2));
    assert_eq!(PasswordBox::selection_highlight_range(&password_box), Some((0, 2)));
    tb_key(&root, TB_VK_BACK, 0);
    assert_eq!(PasswordBox::password(&password_box), "cd");
    tb_key(&root, TB_VK_END, 0);
    tb_key(&root, TB_VK_LEFT, 0);
    tb_key(&root, TB_VK_DELETE, 0);
    assert_eq!(PasswordBox::password(&password_box), "c");
    tb_key(&root, TB_VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(PasswordBox::selection(&password_box), (0, 1));
}

/// `SpinButtonPlacementMode` drives `SpinButtonStates` on the NumberBox and its TextBox.
#[test]
fn number_box_spin_button_placement_states() {
    let number_box = nb_create();
    let _root = nb_load(&number_box);
    assert_eq!(tb_current_state(&number_box, "SpinButtonStates").as_deref(), Some("SpinButtonsCollapsed"));
    nb_set(&number_box, PROP_NUMBERBOX_SPINBUTTONPLACEMENTMODE, TbValue::Enum(SPIN_BUTTON_PLACEMENT_INLINE));
    assert_eq!(tb_current_state(&number_box, "SpinButtonStates").as_deref(), Some("SpinButtonsVisible"));
    let up = nb_part(&number_box, "UpSpinButton");
    assert!(matches!(up.get_value(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY)), TbValue::Enum(0)));
    nb_set(&number_box, PROP_NUMBERBOX_SPINBUTTONPLACEMENTMODE, TbValue::Enum(SPIN_BUTTON_PLACEMENT_COMPACT));
    assert_eq!(tb_current_state(&number_box, "SpinButtonStates").as_deref(), Some("SpinButtonsPopup"));
}

/// `ValidationMode.Disabled`: an out-of-range value is kept, and stepping past a bound is
/// allowed.
#[test]
fn number_box_validation_disabled_keeps_out_of_range_values() {
    let number_box = nb_inline(0.0, 10.0);
    nb_set(&number_box, PROP_NUMBERBOX_VALIDATIONMODE, TbValue::Enum(VALIDATION_MODE_DISABLED));
    let _root = nb_load(&number_box);
    NumberBox::set_value(&number_box, 50.0).expect("Value");
    assert_eq!(NumberBox::value(&number_box), 50.0);
    NumberBox::set_value(&number_box, 10.0).expect("Value");
    ButtonBase::programmatic_click(&nb_part(&number_box, "UpSpinButton"));
    assert_eq!(NumberBox::value(&number_box), 11.0);
}

/// Minimum above Maximum set before load, and a non-finite Minimum/Maximum pair, coerce without
/// panicking.
#[test]
fn number_box_minimum_above_maximum_and_infinite_bounds() {
    let number_box = nb_create();
    NumberBox::set_maximum(&number_box, 5.0).expect("Maximum");
    NumberBox::set_minimum(&number_box, 9.0).expect("Minimum");
    assert_eq!((NumberBox::minimum(&number_box), NumberBox::maximum(&number_box)), (9.0, 9.0));
    let _root = nb_load(&number_box);
    NumberBox::set_value(&number_box, 1.0).expect("Value");
    assert_eq!(NumberBox::value(&number_box), 9.0);
    NumberBox::set_minimum(&number_box, f64::NEG_INFINITY).expect("Minimum");
    NumberBox::set_maximum(&number_box, f64::INFINITY).expect("Maximum");
    NumberBox::set_value(&number_box, -1e300).expect("Value");
    assert_eq!(NumberBox::value(&number_box), -1e300);
}

/// Without a template the NumberBox still holds and coerces its Value (no TextBox to validate).
#[test]
fn number_box_without_template_holds_value() {
    let number_box = NumberBox::create();
    NumberBox::set_maximum(&number_box, 3.0).expect("Maximum");
    NumberBox::set_value(&number_box, 7.0).expect("Value");
    assert_eq!(NumberBox::value(&number_box), 3.0);
    assert!(NumberBox::text_box(&number_box).is_none());
    NumberBox::validate(&number_box);
    assert_eq!(NumberBox::input_state(&number_box), NumberBoxInputState::Unvalidated);
}

// =============================================================================================
// 08-06: TextBlock selection (CTRL-02, SC3) — Given_TextBlock.cs selection rows
// =============================================================================================

use uno_element::Border;
use uno_element::text_editing::text_selection;
use uno_gfx::DrawingFactory as TsDrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory as TsSkiaFactory;
use uno_host::input_event::{
    PointerDeviceKind as TsDevice, UNO_INPUT_FLAG_IN_CONTACT as TS_IN_CONTACT,
    UNO_INPUT_FLAG_IN_RANGE as TS_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON as TS_LEFT,
    UNO_INPUT_FLAG_PRIMARY as TS_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON as TS_RIGHT,
};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT as TS_HALIGN, PROP_FRAMEWORKELEMENT_WIDTH as TS_WIDTH,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT as TS_VALIGN, PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED,
    PROP_TEXTBLOCK_LINEHEIGHT, PROP_TEXTBLOCK_LINESTACKINGSTRATEGY, PROP_TEXTBLOCK_MAXLINES,
    PROP_TEXTBLOCK_TEXTTRIMMING, PROP_TEXTBLOCK_TEXTWRAPPING as TS_TEXTWRAPPING,
};

const TS_MS: u64 = 1_000_000;
/// `DefaultBrushes.SelectionHighlightColor`.
const TS_HIGHLIGHT: u32 = 0xFF00_78D4;

fn ts_mouse(kind: InputKind, x: f64, y: f64, ts: u64) -> InputEvent<'static> {
    let mut flags = TS_IN_RANGE | TS_PRIMARY;
    if kind == InputKind::PointerDown || kind == InputKind::PointerMove {
        flags |= TS_IN_CONTACT | TS_LEFT;
    }
    InputEvent::new(kind, ts).with_pointer(1, TsDevice::Mouse, x, y).with_flags(flags)
}

fn ts_hover(root: &support::TestRoot, x: f64, y: f64, ts: u64) {
    let event = InputEvent::new(InputKind::PointerMove, ts)
        .with_pointer(1, TsDevice::Mouse, x, y)
        .with_flags(TS_IN_RANGE | TS_PRIMARY);
    send(root, &event);
}

fn ts_mouse_right(kind: InputKind, x: f64, y: f64, ts: u64) -> InputEvent<'static> {
    let mut flags = TS_IN_RANGE | TS_PRIMARY;
    if kind == InputKind::PointerDown {
        flags |= TS_IN_CONTACT | TS_RIGHT;
    }
    InputEvent::new(kind, ts).with_pointer(1, TsDevice::Mouse, x, y).with_flags(flags)
}

/// A mouse click (press + release) at `(x, y)` starting at host time `ts`.
fn ts_click(root: &support::TestRoot, x: f64, y: f64, ts: u64) {
    ts_hover(root, x, y, ts);
    send(root, &ts_mouse(InputKind::PointerDown, x, y, ts + TS_MS));
    send(root, &ts_mouse(InputKind::PointerUp, x, y, ts + 2 * TS_MS));
}

/// Uno's "double tap": press, release, press, release at one point.
fn ts_double_click(root: &support::TestRoot, x: f64, y: f64, ts: u64) {
    ts_click(root, x, y, ts);
    send(root, &ts_mouse(InputKind::PointerDown, x, y, ts + 3 * TS_MS));
    send(root, &ts_mouse(InputKind::PointerUp, x, y, ts + 4 * TS_MS));
}

/// A selectable TextBlock sized to its text (`HorizontalAlignment = Left`, `VerticalAlignment =
/// Top`) and loaded as the window content at the origin.
fn ts_selectable(text: &str) -> Strong<DependencyObject> {
    ts_text_block(text, true)
}

fn ts_text_block(text: &str, selection_enabled: bool) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    TextBlock::set_text(&block, TbValue::Str(text.into())).expect("Text");
    block
        .set_value(PropertyIndex(PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED), TbValue::Bool(selection_enabled))
        .expect("IsTextSelectionEnabled");
    support::set_enum(&block, TS_HALIGN, 0);
    support::set_enum(&block, TS_VALIGN, 0);
    block
}

fn ts_load(content: &Strong<DependencyObject>) -> support::TestRoot {
    support::install_committed_fonts();
    let root = support::TestRoot::new(SizeF { width: 800.0, height: 300.0 }, 1.0);
    root.set_content(content);
    root.layout().expect("layout");
    root.pump();
    root
}

fn ts_clipboard_text() -> String {
    Clipboard::get_content().get_text().unwrap_or_default()
}

fn ts_seed_clipboard(text: &str) {
    let mut package = DataPackage::new();
    package.set_text(text);
    Clipboard::set_content(&package);
}

/// Renders a frame and returns the pixels of `element`'s arranged box as `(width, height, rgba)`.
fn ts_shot(root: &support::TestRoot, element: &DependencyObject) -> (u32, u32, Vec<u8>) {
    root.layout().expect("layout");
    let factory = TsSkiaFactory::load_default().expect("load skia");
    let snapshot =
        uno_element::composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    let (full_width, full_height) = snapshot.size_px;
    let mut target = factory
        .create_software_target(full_width, full_height)
        .expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let full = target.read_pixels();
    let rect = support::arranged_rect(element);
    let (x0, y0) = (rect.x.max(0.0) as u32, rect.y.max(0.0) as u32);
    let width = (rect.width.round() as u32).min(full_width - x0);
    let height = (rect.height.round() as u32).min(full_height - y0);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in y0..y0 + height {
        let start = ((y * full_width + x0) * 4) as usize;
        rgba.extend_from_slice(&full[start..start + (width * 4) as usize]);
    }
    (width, height, rgba)
}

/// `ImageAssert.HasColorInRectangle` over `[x0, x1)` of the shot, exact within `tolerance`.
fn ts_has_color(shot: &(u32, u32, Vec<u8>), x0: u32, x1: u32, argb: u32, tolerance: i32) -> bool {
    ts_has_color_in_rect(shot, x0..x1, 0..shot.1, argb, tolerance)
}

fn ts_has_color_in_rect(
    shot: &(u32, u32, Vec<u8>),
    columns: std::ops::Range<u32>,
    rows: std::ops::Range<u32>,
    argb: u32,
    tolerance: i32,
) -> bool {
    let (width, height, rgba) = shot;
    let expected = [(argb >> 16) as u8, (argb >> 8) as u8, argb as u8];
    (rows.start..rows.end.min(*height)).any(|y| {
        (columns.start..columns.end.min(*width)).any(|x| {
            let index = ((y * width + x) * 4) as usize;
            rgba[index..index + 3]
                .iter()
                .zip(expected)
                .all(|(a, e)| (i32::from(*a) - i32::from(e)).abs() <= tolerance)
        })
    })
}

/// Given_TextBlock uses integer tenths and skips slice 5 for the two half selections.
fn ts_assert_slices(shot: &(u32, u32, Vec<u8>), slices: std::ops::Range<u32>, highlighted: bool) {
    assert!(shot.0 >= 10 && shot.1 > 0);
    for i in slices {
        let x = shot.0 * i / 10;
        assert_eq!(
            ts_has_color(shot, x, x + shot.0 / 10, TS_HIGHLIGHT, 0),
            highlighted,
            "highlight in slice {i}"
        );
    }
}

#[test]
fn when_is_text_selection_enabled_pointer_drag() {
    let block = ts_selectable("Hello world");
    let root = ts_load(&block);
    let size = UIElement::render_size(&block);
    let (right, cy) = (f64::from(size.width), f64::from(size.height) / 2.0);
    ts_hover(&root, right / 2.0, cy, TS);
    root.pump();
    send(&root, &ts_mouse(InputKind::PointerDown, right / 2.0, cy, TS + TS_MS));
    send(&root, &ts_mouse(InputKind::PointerMove, right, cy, TS + 2 * TS_MS));
    send(&root, &ts_mouse(InputKind::PointerUp, right, cy, TS + 3 * TS_MS));
    root.pump();
    assert_eq!(text_selection::selected_text(&block), "world");
    let shot = ts_shot(&root, &block);
    ts_assert_slices(&shot, 0..5, false);
    ts_assert_slices(&shot, 6..10, true);
}

#[test]
fn when_is_text_selection_enabled_tapped_mouse_then_clear_selection() {
    let block = ts_selectable("hello uno");
    let root = ts_load(&block);
    let size = UIElement::render_size(&block);
    text_selection::select_all(&block);
    assert_eq!(text_selection::selected_text(&block), "hello uno");
    ts_click(&root, f64::from(size.width / 2.0), f64::from(size.height / 2.0), TS);
    assert_eq!(text_selection::selected_text(&block), "");
}

use uno_element::scrolling::ScrollViewer;
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_HEIGHT, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, TYPE_SCROLLVIEWER};

/// One contact through window_input. A tap has no moves. Each drag step takes 20 ms.
fn ts_finger(
    root: &support::TestRoot,
    (x, y): (f64, f64),
    (dx, dy): (f64, f64),
    ts: u64,
    gripper: Option<&DependencyObject>,
) {
    let steps: u32 = if dx == 0.0 && dy == 0.0 { 0 } else { 15 };
    for i in 0..=steps + 1 {
        let kind = if i == 0 {
            InputKind::PointerDown
        } else if i > steps {
            InputKind::PointerUp
        } else {
            InputKind::PointerMove
        };
        let t = f64::from(i.min(steps)) / f64::from(steps.max(1));
        let event = InputEvent::new(kind, ts + u64::from(i) * 20 * TS_MS)
            .with_pointer(7, TsDevice::Touch, x + t * dx, y + t * dy);
        let event = if kind == InputKind::PointerUp {
            event.with_flags(TS_IN_RANGE | TS_PRIMARY)
        } else {
            event.with_flags(TS_IN_RANGE | TS_PRIMARY | TS_IN_CONTACT).with_pressure(1.0)
        };
        send(root, &event);
        if let Some(popup) = gripper {
            let grid = Popup::child(popup).expect("gripper");
            let captured = UIElement::pointer_captures(&grid);
            assert_eq!(captured.iter().any(|p| p.pointer_id() == 7), kind != InputKind::PointerUp);
        }
    }
    root.pump();
    root.layout().expect("touch layout");
}

fn ts_scroll_viewer(content: &Strong<DependencyObject>, width: f64, height: f64) -> Strong<DependencyObject> {
    fn template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Border::create();
        cx.register_name("Root", &root).expect("Root");
        let presenter = uno_element::ScrollContentPresenter::create();
        cx.register_name("ScrollContentPresenter", &presenter).expect("presenter");
        Border::set_child(&root, Some(&presenter)).expect("child");
        root
    }
    let viewer = ScrollViewer::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(template));
    Control::set_template(&viewer, Some(&template)).expect("template");
    ContentControl::set_content(&viewer, TbValue::Object(content.clone())).expect("content");
    support::set_f64(&viewer, TS_WIDTH, width);
    support::set_f64(&viewer, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    support::set_enum(&viewer, TS_HALIGN, 0);
    support::set_enum(&viewer, TS_VALIGN, 0);
    viewer
}

fn ts_pan_wrapped_text(select_first: bool) -> (String, String) {
    let text = (0..4096).map(|i| format!("Hello uno #{i:04}!")).collect::<Vec<_>>().join(" ");
    let block = ts_selectable(&text);
    support::set_enum(&block, TS_TEXTWRAPPING, 3); // WrapWholeWords
    let viewer = ts_scroll_viewer(&block, 150.0, 300.0);
    viewer.set_value(PropertyIndex(PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED), TbValue::Bool(false)).expect("inertia");
    let root = ts_load(&viewer);
    let size = UIElement::render_size(&viewer);
    assert_eq!((size.width, size.height), (150.0, 300.0));
    let (cx, cy) = (f64::from(size.width / 2.0), f64::from(size.height / 2.0));
    if select_first {
        let right = f64::from(size.width) - 5.0;
        ts_hover(&root, 5.0, cy, TS);
        send(&root, &ts_mouse(InputKind::PointerDown, 5.0, cy, TS + TS_MS));
        send(&root, &ts_mouse(InputKind::PointerMove, right, cy, TS + 2 * TS_MS));
        send(&root, &ts_mouse(InputKind::PointerUp, right, cy, TS + 3 * TS_MS));
        root.pump();
    }
    let selected = text_selection::selected_text(&block);
    let range = text_selection::selection_range(&block);
    assert_eq!(!selected.is_empty(), select_first);
    assert_eq!(range.0 < range.1, select_first);
    assert_eq!(ScrollViewer::vertical_offset(&viewer), 0.0);
    ts_finger(&root, (cx, cy), (0.0, -300.0), TS + 500 * TS_MS, None);
    assert!(ScrollViewer::vertical_offset(&viewer) > 250.0);
    assert_eq!(text_selection::selection_range(&block), range);
    (selected, text_selection::selected_text(&block))
}

#[test]
fn when_is_text_selection_enabled_touch_scroll_then_does_not_select_text() {
    let (_, after) = ts_pan_wrapped_text(false);
    assert_eq!(after, "");
}

#[test]
fn when_is_text_selection_enabled_touch_scroll_then_does_not_alter_selection() {
    let (before, after) = ts_pan_wrapped_text(true);
    assert!(!before.is_empty());
    assert_eq!(after, before);
}

fn ts_grippers(root: &support::TestRoot) -> [Strong<DependencyObject>; 2] {
    let mut popups = VisualTreeHelper::get_open_popups_for_xaml_root(&root.content_root().xaml_root());
    assert_eq!(popups.len(), 2);
    popups.sort_by(|a, b| ts_handle_bounds(a).x.total_cmp(&ts_handle_bounds(b).x));
    let pair = [popups.remove(0), popups.remove(0)];
    assert!(pair.iter().all(|p| Popup::is_open(p)));
    pair
}

fn ts_handle_bounds(popup: &DependencyObject) -> RectF {
    let child = Popup::child(popup).expect("gripper");
    let matrix = UIElement::transform_to_visual(&child, None);
    let size = UIElement::render_size(&child);
    assert_eq!(size.width, 16.0);
    assert!(size.height > 16.0);
    RectF { x: matrix.offset_x as f32, y: matrix.offset_y as f32, width: size.width, height: size.height }
}

fn ts_tap_first(root: &support::TestRoot, block: &Strong<DependencyObject>) -> [Strong<DependencyObject>; 2] {
    let m = UIElement::transform_to_visual(block, None);
    let size = UIElement::render_size(block);
    let point = (m.offset_x + f64::from(size.width / 4.0), m.offset_y + f64::from(size.height / 2.0));
    ts_finger(root, point, (0.0, 0.0), TS, None);
    assert_eq!(text_selection::selected_text(block), "hello ");
    assert_eq!(text_selection::selection_range(block), (0, 6));
    assert!(text_selection::is_selection_rendered(block), "focus {:?}", UIElement::focus_state(block));
    ts_grippers(root)
}

#[test]
fn when_is_text_selection_enabled_tapped_finger_then_selects_word() {
    let block = ts_selectable("hello uno");
    let root = ts_load(&block);
    let [start, end] = ts_tap_first(&root, &block);
    assert!(ts_handle_bounds(&start).x < ts_handle_bounds(&end).x);
    let shot = ts_shot(&root, &block);
    ts_assert_slices(&shot, 0..5, true);
    ts_assert_slices(&shot, 6..10, false);
}

#[test]
fn when_is_text_selection_enabled_finger_drag_gripper_extends_selection() {
    let block = ts_selectable("hello uno");
    let root = ts_load(&block);
    let [_, end] = ts_tap_first(&root, &block);
    let r = ts_handle_bounds(&end);
    let centre = (f64::from(r.x + r.width / 2.0), f64::from(r.y + r.height / 2.0));
    ts_finger(&root, centre, (f64::from(UIElement::render_size(&block).width), 0.0), TS + 500 * TS_MS, Some(&end));
    assert_eq!(text_selection::selected_text(&block), "hello uno");
    assert_eq!(text_selection::selection_range(&block), (0, 9));
    ts_assert_slices(&ts_shot(&root, &block), 0..10, true);
}

#[test]
fn when_is_text_selection_enabled_tap_gripper_keeps_selection() {
    let block = ts_selectable("hello uno");
    let root = ts_load(&block);
    let [start, end] = ts_tap_first(&root, &block);
    let r = ts_handle_bounds(&end);
    let bottom = (f64::from(r.x + r.width / 2.0), f64::from(r.y + r.height - 2.0));
    ts_finger(&root, bottom, (0.0, 0.0), TS + 500 * TS_MS, Some(&end));
    assert_eq!(text_selection::selected_text(&block), "hello ");
    assert_eq!(text_selection::selection_range(&block), (0, 6));
    assert!(Popup::is_open(&start) && Popup::is_open(&end));
}

#[test]
fn mouse_click_after_touch_dismisses_both_selection_grippers() {
    let block = ts_selectable("hello uno");
    let root = ts_load(&block);
    let pair = ts_tap_first(&root, &block);
    let size = UIElement::render_size(&block);
    ts_click(&root, f64::from(size.width * 0.8), f64::from(size.height / 2.0), TS + 500 * TS_MS);
    root.pump();
    assert_eq!(text_selection::selected_text(&block), "");
    assert!(pair.iter().all(|p| !Popup::is_open(p)));
}

#[test]
fn dragged_start_gripper_tracks_the_finger_past_the_other_endpoint() {
    let block = ts_selectable("hello uno");
    let root = ts_load(&block);
    let [start, end] = ts_tap_first(&root, &block);
    let r = ts_handle_bounds(&start);
    let centre = (f64::from(r.x + r.width / 2.0), f64::from(r.y + r.height / 2.0));
    ts_finger(&root, centre, (f64::from(UIElement::render_size(&block).width), 0.0), TS + 500 * TS_MS, Some(&start));
    assert_eq!(text_selection::selection_range(&block), (6, 9));
    assert_eq!(text_selection::selected_text(&block), "uno");
    assert!(ts_handle_bounds(&start).x > ts_handle_bounds(&end).x);
}

#[test]
fn when_is_text_selection_enabled_disabled_hides_grippers() {
    let block = ts_selectable("hello uno");
    let root = ts_load(&block);
    let pair = ts_tap_first(&root, &block);
    block.set_value(PropertyIndex(PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED), TbValue::Bool(false)).expect("disable");
    root.pump();
    assert!(pair.iter().all(|p| !Popup::is_open(p)));
    assert!(VisualTreeHelper::get_open_popups_for_xaml_root(&root.content_root().xaml_root()).is_empty());
    ts_assert_slices(&ts_shot(&root, &block), 0..10, false);
}

#[test]
fn when_is_text_selection_enabled_scrolled_out_of_view_then_hides_grippers() {
    let block = ts_selectable("hello uno");
    let stack = StackPanel::create();
    let spacer = Border::create();
    support::set_f64(&spacer, PROP_FRAMEWORKELEMENT_HEIGHT, 800.0);
    support::append_child(&stack, &block);
    support::append_child(&stack, &spacer);
    let viewer = ts_scroll_viewer(&stack, 320.0, 150.0);
    let root = ts_load(&viewer);
    let pair = ts_tap_first(&root, &block);
    let bounds = pair.each_ref().map(|popup| ts_handle_bounds(popup));
    let check = |visible| {
        let shot = ts_shot(&root, &viewer);
        for (popup, r) in pair.iter().zip(bounds) {
            assert_eq!(Popup::is_open(popup), visible);
            assert_eq!(ts_has_color_in_rect(&shot, r.x.max(0.0) as u32..(r.x + r.width) as u32,
                (r.y + r.height - 16.0) as u32..(r.y + r.height) as u32, 0xFF00_78D7, 0), visible);
        }
        assert_eq!(text_selection::selection_range(&block), (0, 6));
    };
    check(true);
    for offset in [400.0, 0.0] {
        ScrollViewer::change_view_with_animation(&viewer, None, Some(offset), None, true).expect("ChangeView");
        root.layout().expect("scroll layout");
        root.pump();
        assert_eq!(ScrollViewer::vertical_offset(&viewer), offset);
        check(offset == 0.0);
    }
}

#[test]
fn when_is_text_selection_enabled_double_tapped() {
    let block = ts_selectable("hello uno");
    let root = ts_load(&block);
    let size = UIElement::render_size(&block);
    ts_double_click(&root, f64::from(size.width / 2.0), f64::from(size.height / 2.0), TS);
    root.pump();
    assert_eq!(text_selection::selected_text(&block), "hello ");
    let shot = ts_shot(&root, &block);
    ts_assert_slices(&shot, 0..5, true);
    ts_assert_slices(&shot, 6..10, false);
}

#[test]
fn when_is_text_selection_enabled_chunking_double_tapped() {
    let block = ts_selectable("Hello_world");
    let root = ts_load(&block);
    let size = UIElement::render_size(&block);
    ts_double_click(&root, f64::from(size.width / 4.0), f64::from(size.height / 2.0), TS);
    root.pump();
    assert_eq!(text_selection::selected_text(&block), "Hello_world");
    ts_assert_slices(&ts_shot(&root, &block), 0..10, true);
}

#[test]
fn when_is_text_selection_enabled_wrapping_double_tapped() {
    let word = "Awordthatislongerthananentireline";
    let block = ts_selectable(word);
    support::set_f64(&block, TS_WIDTH, 50.0);
    support::set_enum(&block, TS_TEXTWRAPPING, 2); // Wrap
    let root = ts_load(&block);
    let before = ts_shot(&root, &block);
    assert!(!ts_has_color(&before, 0, before.0, TS_HIGHLIGHT, 0));

    let size = UIElement::render_size(&block);
    ts_double_click(&root, f64::from(size.width / 2.0), f64::from(size.height / 2.0), TS);
    root.pump();
    assert_eq!(text_selection::selected_text(&block), word);
    let shot = ts_shot(&root, &block);
    let (width, height) = (shot.0, shot.1);
    for y in [0, height * 5 / 6] {
        assert!(
            ts_has_color_in_rect(&shot, 0..width, y..y + height / 6, TS_HIGHLIGHT, 0),
            "highlight in the sixth starting at y={y}"
        );
    }
}

/// Given_TextBlock.When_IsTextSelectionEnabled_SurrogatePair_Copy: a double tap at the centre of
/// "🚫 Hello world" selects the word "Hello " (with its trailing space) in UTF-16 units past the
/// surrogate pair, and copying puts exactly that on the clipboard.
#[test]
fn when_is_text_selection_enabled_surrogate_pair_copy() {
    let block = ts_selectable("\u{1F6AB} Hello world");
    let root = ts_load(&block);
    let size = UIElement::render_size(&block);
    ts_seed_clipboard("dummy");
    ts_double_click(&root, f64::from(size.width / 2.0), f64::from(size.height / 2.0), TS);
    text_selection::copy_selection_to_clipboard(&block);
    assert_eq!(ts_clipboard_text(), "Hello ");
    assert_eq!(text_selection::selection_range(&block), (3, 9));
}

/// Given_TextBlock.When_IsTextSelectionEnabled_CRLF: double taps on each line of
/// "FirstLine\r\n Second" select "FirstLine", "Second", and the leading space of line two; the
/// CRLF is never part of a word.
#[test]
fn when_is_text_selection_enabled_crlf() {
    let block = ts_selectable("FirstLine\r\n Second");
    let root = ts_load(&block);
    let width = f64::from(UIElement::render_size(&block).width);
    let second_line_y = f64::from(UIElement::render_size(&block).height) * 0.75;
    ts_double_click(&root, width / 2.0, 5.0, TS);
    text_selection::copy_selection_to_clipboard(&block);
    assert_eq!(ts_clipboard_text(), "FirstLine");

    // 600ms apart, like the upstream `delayToAvoidDoubleTap`.
    ts_double_click(&root, width / 2.0, second_line_y, TS + 600 * TS_MS);
    text_selection::copy_selection_to_clipboard(&block);
    assert_eq!(ts_clipboard_text(), "Second");

    ts_double_click(&root, 0.0, second_line_y, TS + 1200 * TS_MS);
    text_selection::copy_selection_to_clipboard(&block);
    assert_eq!(ts_clipboard_text(), " ");
}

/// Given_TextBlock.When_IsTextSelectionEnabled_Keyboard_SelectAll_Copy: a click focuses the
/// block, Ctrl+A highlights every tenth of it in the selection color, Ctrl+C copies the text.
#[test]
fn when_is_text_selection_enabled_keyboard_select_all_copy() {
    let block = ts_selectable("Hello world");
    let root = ts_load(&block);
    let size = UIElement::render_size(&block);
    ts_click(&root, f64::from(size.width / 2.0), f64::from(size.height / 2.0), TS);
    support::drain_posted_work();
    assert_ne!(UIElement::focus_state(&block), FocusState::Unfocused, "the click focuses the block");
    tb_key(&root, TB_VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(text_selection::selected_text(&block), "Hello world");

    let shot = ts_shot(&root, &block);
    for i in 0..10 {
        let x0 = shot.0 * i / 10;
        assert!(
            ts_has_color(&shot, x0, x0 + shot.0 / 10, TS_HIGHLIGHT, 2),
            "slice {i} is highlighted"
        );
    }

    ts_seed_clipboard("dummy");
    tb_key(&root, TB_VK_C, VIRTUAL_KEY_MODIFIER_CONTROL);
    assert_eq!(ts_clipboard_text(), "Hello world");
}

/// Given_TextBlock.When_Focus_Changes_Selection_Is_Not_Shown: the selection is drawn while the
/// block has focus and hidden once a button takes it.
#[test]
fn when_focus_changes_selection_is_not_shown() {
    let block = ts_selectable("Some text");
    let button = Button::create();
    let panel = StackPanel::create();
    support::set_enum(&panel, TS_HALIGN, 0);
    support::set_enum(&panel, TS_VALIGN, 0);
    support::append_child(&panel, &block);
    support::append_child(&panel, &button);
    let root = ts_load(&panel);

    assert!(UIElement::focus(&block, FocusState::Programmatic));
    support::drain_posted_work();
    text_selection::select_all(&block);
    let shot = ts_shot(&root, &block);
    assert!(ts_has_color(&shot, 0, shot.0, TS_HIGHLIGHT, 2), "selection shown while focused");

    assert!(UIElement::focus(&button, FocusState::Programmatic));
    support::drain_posted_work();
    let shot = ts_shot(&root, &block);
    assert!(!ts_has_color(&shot, 0, shot.0, TS_HIGHLIGHT, 2), "selection hidden after focus moved");
    assert_eq!(text_selection::selected_text(&block), "Some text", "the selection itself is kept");
}

const TS_LOREM: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit. Donec dignissim interdum sodales. Aliquam diam eros, malesuada a malesuada vel, congue semper enim. Donec justo magna, consectetur eget facilisis tincidunt, luctus sit amet mauris. Suspendisse sed suscipit velit. Donec egestas, lorem a accumsan faucibus, lectus nibh rutrum nisl, in convallis nulla elit nec velit. Maecenas sollicitudin lacus est, in ultrices leo auctor ut. Phasellus eget leo volutpat ante fermentum porttitor at non enim. Donec convallis sem at scelerisque porttitor. Curabitur ac eleifend libero, et blandit turpis. Aliquam erat volutpat. Phasellus eu rhoncus sapien. Nullam non tortor a turpis luctus pulvinar.";

/// Given_TextBlock.When_Pointer_Selection_Lines_Trimmed (every DataRow): a one-line trimmed
/// block selects to the end of the whole text when the drag leaves it past its bottom-right.
#[test]
fn when_pointer_selection_lines_trimmed() {
    // (TextTrimming, MaxLines, TextWrapping): CharacterEllipsis = 1, WordEllipsis = 2,
    // None = 0; NoWrap = 1, Wrap = 2.
    for (trimming, max_lines, wrapping) in [(1, 0, 1), (2, 0, 1), (1, 1, 2), (2, 1, 2), (0, 1, 2)] {
        let block = ts_selectable(TS_LOREM);
        support::set_f64(&block, TS_WIDTH, 600.0);
        support::set_enum(&block, PROP_TEXTBLOCK_TEXTTRIMMING, trimming);
        support::set_enum(&block, TS_TEXTWRAPPING, wrapping);
        block
            .set_value(PropertyIndex(PROP_TEXTBLOCK_MAXLINES), TbValue::I32(max_lines))
            .expect("MaxLines");
        support::set_f64(&block, PROP_TEXTBLOCK_LINEHEIGHT, 20.0);
        support::set_enum(&block, PROP_TEXTBLOCK_LINESTACKINGSTRATEGY, 1);
        let border = Border::create();
        support::set_enum(&border, TS_HALIGN, 0);
        support::set_enum(&border, TS_VALIGN, 0);
        Border::set_child(&border, Some(&block)).expect("Border.Child");
        let root = ts_load(&border);
        let bounds = support::arranged_rect(&border);
        assert_eq!(bounds.height, 20.0, "one line ({trimming}, {max_lines}, {wrapping})");
        assert!(UIElement::desired_size(&block).width > 100.0);

        let (cx, cy) = (f64::from(bounds.width / 2.0), f64::from(bounds.height / 2.0));
        send(&root, &ts_mouse(InputKind::PointerMove, cx, cy, TS));
        send(&root, &ts_mouse(InputKind::PointerDown, cx, cy, TS + TS_MS));
        let (far_x, far_y) = (f64::from(bounds.width) + 10.0, f64::from(bounds.height) + 10.0);
        send(&root, &ts_mouse(InputKind::PointerMove, far_x, far_y, TS + 2 * TS_MS));
        send(&root, &ts_mouse(InputKind::PointerUp, far_x, far_y, TS + 3 * TS_MS));
        let tail: String = TS_LOREM.chars().rev().take(20).collect::<Vec<_>>().into_iter().rev().collect();
        assert!(
            text_selection::selected_text(&block).contains(&tail),
            "selection reaches the end of the text ({trimming}, {max_lines}, {wrapping})"
        );
    }
}

/// Flagged edge (CTRL-02 / empty): an empty selectable TextBlock selects nothing.
#[test]
fn text_block_empty_selection_is_empty() {
    let block = ts_selectable("");
    let _root = ts_load(&block);
    text_selection::select_all(&block);
    assert_eq!(text_selection::selection_range(&block), (0, 0));
    assert_eq!(text_selection::selected_text(&block), "");
    assert_eq!(text_selection::copy_selection_to_clipboard(&block), None);
}

/// Flagged edge (CTRL-02 / encoding): offsets are UTF-16 units; one inside a surrogate pair is
/// moved to the pair's start and out-of-range offsets clamp, never panic (T-08-09).
#[test]
fn text_block_selection_offsets_are_utf16_and_clamped() {
    let block = ts_selectable("a\u{1F600}b");
    let root = ts_load(&block);
    text_selection::select(&block, 2, 99);
    assert_eq!(text_selection::selection_range(&block), (1, 4));
    assert_eq!(text_selection::selected_text(&block), "\u{1F600}b");
    // Shift+Left from the end moves one code point (two units over the emoji end).
    assert!(UIElement::focus(&block, FocusState::Programmatic));
    text_selection::select(&block, 4, 4);
    tb_key(&root, TB_VK_LEFT, VIRTUAL_KEY_MODIFIER_SHIFT);
    tb_key(&root, TB_VK_LEFT, VIRTUAL_KEY_MODIFIER_SHIFT);
    assert_eq!(text_selection::selected_text(&block), "\u{1F600}b");
    tb_key(&root, TB_VK_HOME, VIRTUAL_KEY_MODIFIER_SHIFT);
    assert_eq!(text_selection::selected_text(&block), "a\u{1F600}b");
    let _ = ts_mouse_right;
}

// =============================================================================================
// 08-06: ParsedText hit-testing and inline Hyperlink (CTRL-02)
// =============================================================================================

use std::cell::Cell;

use uno_element::automation::uia_pattern_provider::PATTERN_INVOKE;
use uno_element::text_editing::{Hyperlink, parsed_text};
use uno_element::{
    FocusManagerGotFocusEventArgs, FocusManagerLostFocusEventArgs, InlineCollection, Run,
};
use uno_meta::tables::{
    EVENT_FOCUSMANAGER_GOTFOCUS, EVENT_FOCUSMANAGER_LOSTFOCUS, EVENT_HYPERLINK_CLICK,
    EVENT_HYPERLINK_GOTFOCUS, EVENT_HYPERLINK_LOSTFOCUS, PROP_TEXTBLOCK_TEXTALIGNMENT as HL_ALIGN,
    PROP_UIELEMENT_VISIBILITY as HL_VISIBILITY,
};

const HL_VK_TAB: u32 = 9;

thread_local! {
    static HL_COUNTS: RefCell<Vec<(usize, &'static str)>> = const { RefCell::new(Vec::new()) };
    static HL_ORDER: RefCell<String> = const { RefCell::new(String::new()) };
    static HL_CIDS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static HL_LAST_CID: Cell<u64> = const { Cell::new(u64::MAX) };
    static HL_NAMES: RefCell<Vec<(usize, &'static str)>> = const { RefCell::new(Vec::new()) };
}

fn hl_run(text: &str) -> Strong<DependencyObject> {
    let run = Run::create();
    Run::set_text(&run, text).expect("Run.Text");
    run
}

fn hl_hyperlink(text: &str) -> Strong<DependencyObject> {
    let hyperlink = Hyperlink::create();
    InlineCollection::append(&Hyperlink::inlines(&hyperlink), TbValue::Object(hl_run(text)))
        .expect("Hyperlink.Inlines");
    hyperlink
}

fn hl_block(inlines: &[&Strong<DependencyObject>]) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    for inline in inlines {
        InlineCollection::append(&TextBlock::inlines(&block), TbValue::Object((*inline).clone()))
            .expect("TextBlock.Inlines");
    }
    block
}

fn hl_focused(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    let xaml_root = UIElement::xaml_root(element)?;
    FocusManager::get_focused_element(&xaml_root)
}

fn hl_is_focused(root_element: &Strong<DependencyObject>, element: &DependencyObject) -> bool {
    hl_focused(root_element).is_some_and(|focused| std::ptr::eq(&*focused, element))
}

extern "C" fn hl_count(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let name: &'static str = match ctx as usize {
        1 => "got",
        2 => "lost",
        3 => "click",
        _ => "other",
    };
    HL_COUNTS.with(|counts| counts.borrow_mut().push((0, name)));
}

fn hl_take_counts() -> Vec<&'static str> {
    HL_COUNTS.with(|counts| counts.borrow_mut().drain(..).map(|(_, name)| name).collect())
}

fn hl_watch(element: &Strong<DependencyObject>, event: u32, tag: usize) {
    UIElement::add_handler(element, EventIndex(event), hl_count, label(tag), None, false);
}

/// Given_TextBlock_ShapingCache.When_Arrange_Reuses_Layout_Hit_Testing_Matches_A_Fresh_Layout
/// (Center and Right): a wrapped block measured at 400 and arranged at its desired width hit-
/// tests every point exactly like a block built at that width, and some points hit the
/// hyperlink.
#[test]
fn when_arrange_reuses_layout_hit_testing_matches_a_fresh_layout() {
    support::install_committed_fonts();
    // TextAlignment: Center = 0, Right = 2.
    for alignment in [0_i64, 2] {
        let create = || {
            let hyperlink = hl_hyperlink("documentation");
            let block = hl_block(&[
                &hl_run("Read the "),
                &hyperlink,
                &hl_run(" for more about wrapping, trimming and alignment of text."),
            ]);
            support::set_enum(&block, TS_TEXTWRAPPING, 2);
            support::set_enum(&block, HL_ALIGN, alignment);
            support::set_enum(&block, TS_HALIGN, 0);
            support::set_enum(&block, TS_VALIGN, 0);
            block
        };
        let sut = create();
        let sut_root = support::TestRoot::new(SizeF { width: 400.0, height: 600.0 }, 1.0);
        sut_root.set_content(&sut);
        sut_root.layout().expect("layout");
        let desired = UIElement::desired_size(&sut);

        let fresh = create();
        support::set_f64(&fresh, TS_WIDTH, f64::from(desired.width));
        let fresh_root = support::TestRoot::new(SizeF { width: 400.0, height: 600.0 }, 1.0);
        fresh_root.set_content(&fresh);
        fresh_root.layout().expect("layout");

        let mut hyperlink_hits = 0;
        let mut y = 1.0;
        while y < f64::from(desired.height) {
            let mut x = -5.0;
            while x < f64::from(desired.width) + 5.0 {
                assert_eq!(
                    parsed_text::get_index_at(&fresh, x, y, false),
                    parsed_text::get_index_at(&sut, x, y, false),
                    "GetIndexAt ({x}, {y})"
                );
                assert_eq!(
                    parsed_text::get_index_at(&fresh, x, y, true),
                    parsed_text::get_index_at(&sut, x, y, true),
                    "GetIndexAt (extended) ({x}, {y})"
                );
                let hit = parsed_text::get_hyperlink_at(&sut, x, y).is_some();
                assert_eq!(parsed_text::get_hyperlink_at(&fresh, x, y).is_some(), hit, "GetHyperlinkAt ({x}, {y})");
                hyperlink_hits += usize::from(hit);
                x += 3.0;
            }
            y += 4.0;
        }
        assert!(hyperlink_hits > 0, "no point hit the hyperlink (alignment {alignment})");
    }
}

/// Given_FocusManager_DetachedElements.When_Focus_Detached_Hyperlink_Should_Fail: a focused
/// hyperlink whose TextBlock leaves the tree loses focus and can no longer take it.
#[test]
fn when_focus_detached_hyperlink_should_fail() {
    let attached_button = Button::create();
    let hyperlink = hl_hyperlink("Removed link");
    let block = hl_block(&[&hyperlink]);
    let panel = StackPanel::create();
    support::append_child(&panel, &attached_button);
    support::append_child(&panel, &block);
    let root = ts_load(&panel);

    assert!(Hyperlink::focus(&hyperlink, FocusState::Programmatic));
    assert!(hl_is_focused(&panel, &hyperlink));

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(&children, &TbValue::Object(block.clone())));
    root.pump();

    assert!(!hl_is_focused(&panel, &hyperlink));
    assert!(UIElement::focus(&attached_button, FocusState::Programmatic));
    assert!(!Hyperlink::focus(&hyperlink, FocusState::Programmatic));
    assert!(hl_is_focused(&panel, &attached_button));
}

/// Given_FocusManager_DetachedElements.When_Focused_Hyperlink_Is_Removed_From_InlineCollection_Should_Not_Remain_Focused
/// (Remove, Clear, Replace).
#[test]
fn when_focused_hyperlink_is_removed_from_inline_collection_should_not_remain_focused() {
    for operation in ["Remove", "Clear", "Replace"] {
        let hyperlink = hl_hyperlink("Removed link");
        let block = hl_block(&[&hyperlink]);
        let root = ts_load(&block);
        assert!(Hyperlink::focus(&hyperlink, FocusState::Programmatic), "{operation}");
        assert!(hl_is_focused(&block, &hyperlink), "{operation}");

        let inlines = TextBlock::inlines(&block);
        match operation {
            "Remove" => assert!(InlineCollection::remove(&inlines, &TbValue::Object(hyperlink.clone()))),
            "Clear" => InlineCollection::clear(&inlines),
            _ => InlineCollection::set_at(&inlines, 0, TbValue::Object(hl_run("Replacement"))).expect("replace"),
        }
        root.pump();

        assert!(!hl_is_focused(&block, &hyperlink), "{operation}: focus left the hyperlink");
        assert!(!Hyperlink::focus(&hyperlink, FocusState::Programmatic), "{operation}: detached");
    }
}

/// `<StackPanel><Button/><TextBlock><Hyperlink>Hyperlink</Hyperlink></TextBlock></StackPanel>`.
fn hl_button_and_link() -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>, Strong<DependencyObject>) {
    let button = Button::create();
    support::set_f64(&button, TS_WIDTH, 50.0);
    let hyperlink = hl_hyperlink("Hyperlink");
    let block = hl_block(&[&hyperlink]);
    let panel = StackPanel::create();
    support::append_child(&panel, &button);
    support::append_child(&panel, &block);
    let root = ts_load(&panel);
    (root, button, block, hyperlink)
}

/// FocusTests.VerifyHyperlinkFocusState: focusing a hyperlink with the keyboard raises its
/// GotFocus and reports `FocusState.Keyboard`.
#[test]
fn verify_hyperlink_focus_state() {
    let (root, button, _block, hyperlink) = hl_button_and_link();
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    hl_watch(&hyperlink, EVENT_HYPERLINK_GOTFOCUS, 1);
    assert!(Hyperlink::focus(&hyperlink, FocusState::Keyboard));
    // GotFocus is raised asynchronously (focusmgr.cpp:2353).
    root.pump();
    assert_eq!(hl_take_counts(), vec!["got"]);
    assert_eq!(Hyperlink::focus_state(&hyperlink), FocusState::Keyboard);
}

/// FocusTests.VerifyHyperlinkFocusStateChangesEvenAfterFocusingSameHyperlink: focusing the
/// focused hyperlink with another state raises GotFocus again and updates `FocusState`.
#[test]
fn verify_hyperlink_focus_state_changes_even_after_focusing_same_hyperlink() {
    let (root, button, _block, hyperlink) = hl_button_and_link();
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    hl_watch(&hyperlink, EVENT_HYPERLINK_GOTFOCUS, 1);
    assert!(Hyperlink::focus(&hyperlink, FocusState::Keyboard));
    root.pump();
    assert_eq!(hl_take_counts(), vec!["got"]);
    assert_eq!(Hyperlink::focus_state(&hyperlink), FocusState::Keyboard);

    assert!(Hyperlink::focus(&hyperlink, FocusState::Pointer));
    root.pump();
    assert_eq!(hl_take_counts(), vec!["got"]);
    assert_eq!(Hyperlink::focus_state(&hyperlink), FocusState::Pointer);
}

/// FocusTests.FocusShouldBeMovedWhenParentOfFocusedHyperlinkCollapsed: collapsing the TextBlock
/// of a keyboard-focused hyperlink moves keyboard focus to the button.
#[test]
fn focus_should_be_moved_when_parent_of_focused_hyperlink_collapsed() {
    let (root, button, block, hyperlink) = hl_button_and_link();
    assert!(Hyperlink::focus(&hyperlink, FocusState::Keyboard));
    hl_watch(&button, uno_meta::tables::EVENT_UIELEMENT_GOTFOCUS, 1);
    support::set_enum(&block, HL_VISIBILITY, 1);
    root.pump();
    assert!(hl_take_counts().contains(&"got"), "the button got focus");
    assert_eq!(UIElement::focus_state(&button), FocusState::Keyboard);
    assert_eq!(Hyperlink::focus_state(&hyperlink), FocusState::Unfocused);
}

fn hl_order_append(text: &str) {
    HL_ORDER.with(|order| order.borrow_mut().push_str(text));
}

/// `FocusEventOrderingTester.CorrelationIDToLoggedString`.
fn hl_cid_suffix(cid: u64) -> String {
    HL_CIDS.with(|cids| {
        let mut cids = cids.borrow_mut();
        if let Some(index) = cids.iter().position(|known| *known == cid) {
            if HL_LAST_CID.with(Cell::get) == cid {
                return String::new();
            }
            HL_LAST_CID.with(|last| last.set(cid));
            format!(":{}", index + 1)
        } else {
            cids.push(cid);
            HL_LAST_CID.with(|last| last.set(cid));
            format!(":{}", cids.len())
        }
    })
}

fn hl_name(ctx: *mut c_void) -> &'static str {
    HL_NAMES.with(|names| {
        names
            .borrow()
            .iter()
            .find(|(id, _)| *id == ctx as usize)
            .map_or("?", |(_, name)| name)
    })
}

extern "C" fn hl_order_got(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    hl_order_append(&format!("[{}GotFocus]", hl_name(ctx)));
}

extern "C" fn hl_order_lost(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    hl_order_append(&format!("[{}LostFocus]", hl_name(ctx)));
}

extern "C" fn hl_order_fm_lost(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let cid = args.payload::<FocusManagerLostFocusEventArgs>().expect("payload").correlation_id();
    hl_order_append(&format!("[FocusManagerLostFocus{}]", hl_cid_suffix(cid)));
}

extern "C" fn hl_order_fm_got(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let cid = args.payload::<FocusManagerGotFocusEventArgs>().expect("payload").correlation_id();
    hl_order_append(&format!("[FocusManagerGotFocus{}]", hl_cid_suffix(cid)));
}

/// FocusTests.VerifyHyperlinkTabIndex: hyperlink TabIndex orders FindNextElement and Tab inside
/// one TextBlock (0, then 1, then 2).
///
/// The last Tab wraps straight back to hyperlink1: this port's tab navigation wraps inside the
/// content root, where WinUI's hosted island first tabs out of the window (a
/// `[FocusManagerGotFocus][FocusManagerLostFocus:4]` round trip through no focus) before coming
/// back.
#[test]
fn verify_hyperlink_tab_index() {
    let hyperlink1 = hl_hyperlink("Navigate1!");
    let hyperlink2 = hl_hyperlink("Navigate2!");
    let hyperlink3 = hl_hyperlink("Navigate3!");
    Hyperlink::set_tab_index(&hyperlink1, 0).expect("TabIndex");
    Hyperlink::set_tab_index(&hyperlink2, 2).expect("TabIndex");
    Hyperlink::set_tab_index(&hyperlink3, 1).expect("TabIndex");
    let block = hl_block(&[&hyperlink1, &hl_run(" \\n\\r "), &hyperlink2, &hl_run(" \\n\\r "), &hyperlink3]);
    support::set_f64(&block, TS_WIDTH, 200.0);
    support::set_f64(&block, uno_meta::tables::PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let panel = StackPanel::create();
    support::append_child(&panel, &block);
    let root = ts_load(&panel);

    hl_watch(&hyperlink1, EVENT_HYPERLINK_GOTFOCUS, 1);
    assert!(Hyperlink::focus(&hyperlink1, FocusState::Keyboard));
    root.pump();
    assert_eq!(hl_take_counts(), vec!["got"]);

    let options = FindNextElementOptions::with_search_root(panel.clone());
    let next = FocusManager::find_next_element(FocusNavigationDirection::Next, Some(&options));
    assert!(next.is_some_and(|next| next.ptr_eq(&hyperlink3)), "Next is hyperlink3");
    let previous = FocusManager::find_next_element(FocusNavigationDirection::Previous, Some(&options));
    assert!(previous.is_some_and(|previous| previous.ptr_eq(&hyperlink2)), "Previous is hyperlink2");

    HL_NAMES.with(|names| {
        *names.borrow_mut() = vec![(11, "hyperlink1"), (12, "hyperlink2"), (13, "hyperlink3")];
    });
    for (hyperlink, id) in [(&hyperlink1, 11), (&hyperlink2, 12), (&hyperlink3, 13)] {
        UIElement::add_handler(hyperlink, EventIndex(EVENT_HYPERLINK_GOTFOCUS), hl_order_got, label(id), None, false);
        UIElement::add_handler(hyperlink, EventIndex(EVENT_HYPERLINK_LOSTFOCUS), hl_order_lost, label(id), None, false);
    }
    let lost = FocusManager::add_handler(EventIndex(EVENT_FOCUSMANAGER_LOSTFOCUS), hl_order_fm_lost, std::ptr::null_mut(), None);
    let got = FocusManager::add_handler(EventIndex(EVENT_FOCUSMANAGER_GOTFOCUS), hl_order_fm_got, std::ptr::null_mut(), None);
    for _ in 0..3 {
        tb_key(&root, HL_VK_TAB, 0);
        root.pump();
    }
    FocusManager::remove_handler(lost);
    FocusManager::remove_handler(got);
    assert_eq!(
        HL_ORDER.with(|order| order.borrow().clone()),
        "[hyperlink1LostFocus][FocusManagerLostFocus:1][hyperlink3GotFocus][FocusManagerGotFocus]\
         [hyperlink3LostFocus][FocusManagerLostFocus:2][hyperlink2GotFocus][FocusManagerGotFocus]\
         [hyperlink2LostFocus][FocusManagerLostFocus:3][hyperlink1GotFocus][FocusManagerGotFocus]"
    );
}

/// A press and release on the hyperlink's text clicks it; Enter on the focused hyperlink clicks
/// it; the peer is a Hyperlink control whose Invoke clicks it; NavigateUri round-trips.
#[test]
fn hyperlink_click_keyboard_and_automation_peer() {
    let hyperlink = hl_hyperlink("Link");
    let block = hl_block(&[&hl_run("See "), &hyperlink]);
    support::set_enum(&block, TS_HALIGN, 0);
    support::set_enum(&block, TS_VALIGN, 0);
    let root = ts_load(&block);
    hl_watch(&hyperlink, EVENT_HYPERLINK_CLICK, 3);

    let size = UIElement::render_size(&block);
    let (x, y) = (f64::from(size.width) - 3.0, f64::from(size.height / 2.0));
    assert!(parsed_text::get_hyperlink_at(&block, x, y).is_some_and(|hit| hit.ptr_eq(&hyperlink)));
    assert!(parsed_text::get_hyperlink_at(&block, 2.0, y).is_none(), "\"See \" is not the link");
    assert!(parsed_text::get_hyperlink_at(&block, f64::NAN, y).is_none());
    ts_click(&root, x, y, TS);
    assert_eq!(hl_take_counts(), vec!["click"], "pointer click");

    assert!(Hyperlink::focus(&hyperlink, FocusState::Keyboard));
    tb_key(&root, TB_VK_RETURN, 0);
    assert_eq!(hl_take_counts(), vec!["click"], "Enter");

    let peer = FrameworkElementAutomationPeer::create_peer_for_element(&hyperlink).expect("peer");
    assert_eq!(AutomationPeer::get_class_name(&peer).expect("class"), "Hyperlink");
    assert_eq!(AutomationPeer::get_automation_control_type(&peer).expect("type"), 5);
    assert_eq!(AutomationPeer::get_name(&peer).expect("name"), "Link");
    let provider = AutomationPeer::get_pattern(&peer, PATTERN_INVOKE).expect("pattern").expect("invoke");
    patterns::invoke::invoke(&provider).expect("Invoke");
    assert_eq!(hl_take_counts(), vec!["click"], "Invoke");

    let uri = uno_types::Uri::parse("https://platform.uno/").expect("uri");
    Hyperlink::set_navigate_uri(&hyperlink, Some(uri.clone()));
    assert_eq!(Hyperlink::navigate_uri(&hyperlink), Some(uri));
}

// =============================================================================================
// 08-06: TextCommandBarFlyout and CommandBarFlyout (CTRL-02)
// =============================================================================================

use uno_element::text_editing::text_command_bar_flyout::TextControlButton;
use uno_element::text_editing::{CommandBarFlyout, TextCommandBarFlyout};
use uno_element::commands::AppBarButton;
use uno_element::{FlyoutBase, Popup, VisualTreeHelper};
use uno_meta::tables::{
    PROP_PASSWORDBOX_SELECTIONFLYOUT, PROP_TEXTBLOCK_SELECTIONFLYOUT, PROP_TEXTBOX_SELECTIONFLYOUT,
    PROP_UIELEMENT_CONTEXTFLYOUT,
};

/// The flyout a property holds, asserted to be a `TextCommandBarFlyout`.
fn cf_flyout(owner: &DependencyObject, property: u32) -> Strong<DependencyObject> {
    match owner.get_value(PropertyIndex(property)) {
        TbValue::Object(flyout) => {
            assert!(
                TextCommandBarFlyout::is_text_command_bar_flyout(&flyout),
                "the flyout is a TextCommandBarFlyout"
            );
            flyout
        }
        other => panic!("expected a TextCommandBarFlyout, got {other:?}"),
    }
}

/// Upstream `GetAvailableCommands`/`GetAvailableTextBlockCommands`: (SelectAll, Cut, Copy,
/// Paste) by the buttons' Ctrl+A/X/C/V accelerators.
fn cf_commands(flyout: &DependencyObject) -> (bool, bool, bool, bool) {
    (
        TextCommandBarFlyout::has_command(flyout, TB_VK_A),
        TextCommandBarFlyout::has_command(flyout, TB_VK_X),
        TextCommandBarFlyout::has_command(flyout, TB_VK_C),
        TextCommandBarFlyout::has_command(flyout, TB_VK_V),
    )
}

/// `ShowAt(owner)` the owner's ContextFlyout and read its commands, then `Hide()`.
fn cf_show_and_read(owner: &Strong<DependencyObject>) -> (bool, bool, bool, bool) {
    let flyout = cf_flyout(owner, PROP_UIELEMENT_CONTEXTFLYOUT);
    FlyoutBase::show_at(&flyout, owner).expect("ShowAt");
    assert!(FlyoutBase::is_open(&flyout));
    let commands = cf_commands(&flyout);
    FlyoutBase::hide(&flyout);
    commands
}

fn cf_text_block(text: &str, selection_enabled: bool) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    TextBlock::set_text(&block, TbValue::Str(text.into())).expect("Text");
    support::set_f64(&block, TS_WIDTH, 200.0);
    block
        .set_value(PropertyIndex(PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED), TbValue::Bool(selection_enabled))
        .expect("IsTextSelectionEnabled");
    block
}

fn cf_text_box(text: &str) -> (support::TestRoot, Strong<DependencyObject>) {
    let (root, text_box) = tb_tree();
    TextBox::set_text(&text_box, text).expect("Text");
    support::set_f64(&text_box, TS_WIDTH, 200.0);
    root.layout().expect("layout");
    (root, text_box)
}

/// Given_TextBlock.When_TextBlock_ContextFlyout_IsTextCommandBarFlyout.
#[test]
fn when_text_block_context_flyout_is_text_command_bar_flyout() {
    let block = cf_text_block("Hello world", true);
    let _root = ts_load(&block);
    let flyout = cf_flyout(&block, PROP_UIELEMENT_CONTEXTFLYOUT);
    // The default is created once per owner.
    assert!(cf_flyout(&block, PROP_UIELEMENT_CONTEXTFLYOUT).ptr_eq(&flyout));
}

/// Given_TextBlock.When_TextBlock_SelectionFlyout_IsTextCommandBarFlyout.
#[test]
fn when_text_block_selection_flyout_is_text_command_bar_flyout() {
    let block = cf_text_block("Hello world", true);
    let _root = ts_load(&block);
    let selection = cf_flyout(&block, PROP_TEXTBLOCK_SELECTIONFLYOUT);
    assert!(!selection.ptr_eq(&cf_flyout(&block, PROP_UIELEMENT_CONTEXTFLYOUT)));
}

/// Given_TextBlock.When_TextBlock_FullText_Selected_Commands_Available.
#[test]
fn when_text_block_full_text_selected_commands_available() {
    let block = cf_text_block("Test content", true);
    let _root = ts_load(&block);
    assert!(UIElement::focus(&block, FocusState::Programmatic));
    text_selection::select_all(&block);
    let (select_all, cut, copy, paste) = cf_show_and_read(&block);
    assert!(!cut, "Cut should NOT be available for TextBlock (read-only)");
    assert!(copy, "Copy should be available when text is selected");
    assert!(select_all, "Select All should be available");
    assert!(!paste, "Paste should NOT be available for TextBlock (read-only)");
}

/// Given_TextBlock.When_TextBlock_IsTextSelectionDisabled_NoContextFlyout: the default
/// ContextFlyout always exists, but a right tap on a non-selectable block does not open it.
#[test]
fn when_text_block_is_text_selection_disabled_no_context_flyout() {
    let block = cf_text_block("Test content", false);
    support::set_enum(&block, TS_HALIGN, 0);
    support::set_enum(&block, TS_VALIGN, 0);
    let root = ts_load(&block);
    let flyout = cf_flyout(&block, PROP_UIELEMENT_CONTEXTFLYOUT);
    send(&root, &ts_mouse_right(InputKind::PointerDown, 20.0, 5.0, TS));
    send(&root, &ts_mouse_right(InputKind::PointerUp, 20.0, 5.0, TS + TS_MS));
    assert!(!FlyoutBase::is_open(&flyout), "not shown while IsTextSelectionEnabled is false");
}

/// Given_TextBlock.When_TextBlock_HasSelection_Commands_Available.
#[test]
fn when_text_block_has_selection_commands_available() {
    let block = cf_text_block("Test content", true);
    let _root = ts_load(&block);
    assert!(UIElement::focus(&block, FocusState::Programmatic));
    text_selection::select(&block, 0, 4);
    let (select_all, cut, copy, paste) = cf_show_and_read(&block);
    assert!(!cut);
    assert!(copy, "Copy is available with a selection");
    assert!(select_all);
    assert!(!paste);
}

/// Given_TextBlock.When_TextBlock_NoSelection_Commands_Available.
#[test]
fn when_text_block_no_selection_commands_available() {
    let block = cf_text_block("Test content", true);
    let _root = ts_load(&block);
    assert!(UIElement::focus(&block, FocusState::Programmatic));
    text_selection::select(&block, 0, 0);
    let (select_all, cut, copy, paste) = cf_show_and_read(&block);
    assert!(!cut);
    assert!(!copy, "Copy is not available without a selection");
    assert!(select_all);
    assert!(!paste);
}

fn ts_right_click(root: &support::TestRoot, block: &DependencyObject, ts: u64) {
    let size = UIElement::render_size(block);
    let (cx, cy) = (f64::from(size.width / 2.0), f64::from(size.height / 2.0));
    ts_hover(root, cx, cy, ts);
    root.pump();
    send(root, &ts_mouse_right(InputKind::PointerDown, cx, cy, ts + TS_MS));
    send(root, &ts_mouse_right(InputKind::PointerUp, cx, cy, ts + 2 * TS_MS));
    root.pump();
}

/// TextContextMenuHelper.WaitForCommandPoint searches the open popup trees by accelerator.
fn ts_command_point(root: &support::TestRoot, key: u32) -> (f64, f64) {
    let xaml_root = root.content_root().xaml_root();
    for _ in 0..30 {
        root.pump();
        root.layout().expect("menu layout");
        let mut pending: Vec<_> = VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root)
            .iter()
            .filter_map(|popup| Popup::child(popup))
            .collect();
        while let Some(node) = pending.pop() {
            if AppBarButton::is_app_bar_button(&node)
                && KeyboardAcceleratorCollection::items(&UIElement::keyboard_accelerators(&node))
                    .iter()
                    .any(|ka| KeyboardAccelerator::key(ka) == key)
            {
                let size = UIElement::render_size(&node);
                if size.width > 0.0 && size.height > 0.0 {
                    let m = UIElement::transform_to_visual(&node, None);
                    let (x, y) = (f64::from(size.width / 2.0), f64::from(size.height / 2.0));
                    return (m.m11 * x + m.m21 * y + m.offset_x, m.m12 * x + m.m22 * y + m.offset_y);
                }
            }
            pending.extend((0..VisualTreeHelper::get_children_count(&node))
                .filter_map(|i| VisualTreeHelper::get_child(&node, i as i32)));
        }
        let factory = TsSkiaFactory::load_default().expect("load skia");
        uno_element::composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    }
    panic!("no visible text command for key {key}");
}

#[test]
fn when_text_block_right_tapped() {
    for enabled in [false, true] {
        let block = ts_text_block("Hello world", enabled);
        let root = ts_load(&block);
        assert_eq!(text_selection::selected_text(&block), "");
        ts_right_click(&root, &block, TS);
        let xaml_root = root.content_root().xaml_root();
        let popups = VisualTreeHelper::get_open_popups_for_xaml_root(&xaml_root);
        assert_eq!(!popups.is_empty(), enabled);
        let flyout = cf_flyout(&block, PROP_UIELEMENT_CONTEXTFLYOUT);
        assert_eq!(FlyoutBase::is_open(&flyout), enabled);
        if enabled {
            FlyoutBase::hide(&flyout);
        }
    }
}

#[test]
fn when_is_text_selection_enabled_context_menu_select_all() {
    let block = ts_selectable("Hello world");
    let root = ts_load(&block);
    assert_eq!(text_selection::selected_text(&block), "");
    ts_right_click(&root, &block, TS);
    let (x, y) = ts_command_point(&root, TB_VK_A);
    ts_click(&root, x, y, TS + 600 * TS_MS);
    support::drain_posted_work();
    assert_eq!(text_selection::selected_text(&block), "Hello world");
    assert!(!FlyoutBase::is_open(&cf_flyout(&block, PROP_UIELEMENT_CONTEXTFLYOUT)));
    ts_assert_slices(&ts_shot(&root, &block), 0..10, true);
}

#[test]
fn text_block_menu_reopens_with_copy_and_restores_focus_to_right_clicked_block() {
    let block = ts_selectable("Hello world");
    let other = Button::create();
    let panel = StackPanel::create();
    support::append_child(&panel, &block);
    support::append_child(&panel, &other);
    let root = ts_load(&panel);
    assert!(UIElement::focus(&other, FocusState::Programmatic));
    let flyout = cf_flyout(&block, PROP_UIELEMENT_CONTEXTFLYOUT);
    let commands = CommandBarFlyout::secondary_commands(&flyout);

    ts_right_click(&root, &block, TS);
    assert_eq!(uno_element::DependencyObjectCollection::size(&commands), 1);
    let (x, y) = ts_command_point(&root, TB_VK_A);
    ts_click(&root, x, y, TS + 600 * TS_MS);
    root.pump();
    assert!(!FlyoutBase::is_open(&flyout));
    assert_eq!(text_selection::selected_text(&block), "Hello world");
    assert_ne!(UIElement::focus_state(&block), FocusState::Unfocused);
    ts_assert_slices(&ts_shot(&root, &block), 0..10, true);

    ts_seed_clipboard("dummy");
    ts_right_click(&root, &block, TS + 1200 * TS_MS);
    assert_eq!(uno_element::DependencyObjectCollection::size(&commands), 2);
    let (x, y) = ts_command_point(&root, TB_VK_C);
    ts_click(&root, x, y, TS + 1800 * TS_MS);
    root.pump();
    assert_eq!(ts_clipboard_text(), "Hello world");
    assert!(!FlyoutBase::is_open(&flyout));
}

#[test]
fn text_block_menu_respects_focus_moved_by_selection_changed() {
    extern "C" fn focus_sibling(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        if let Some(panel) = sender.parent()
            && let Some(other) = VisualTreeHelper::get_child(&panel, 1)
        {
            UIElement::focus(&other, FocusState::Programmatic);
        }
    }

    let block = ts_selectable("Hello world");
    let other = Button::create();
    let panel = StackPanel::create();
    support::append_child(&panel, &block);
    support::append_child(&panel, &other);
    let root = ts_load(&panel);
    UIElement::add_handler(
        &block,
        EventIndex(uno_meta::tables::EVENT_TEXTBLOCK_SELECTIONCHANGED),
        focus_sibling,
        std::ptr::null_mut(),
        None,
        false,
    );
    ts_right_click(&root, &block, TS);
    let (x, y) = ts_command_point(&root, TB_VK_A);
    ts_click(&root, x, y, TS + 600 * TS_MS);
    root.pump();
    assert_eq!(text_selection::selected_text(&block), "Hello world");
    let focused = FocusManager::get_focused_element(&root.content_root().xaml_root()).expect("focused");
    assert!(focused.ptr_eq(&other), "SelectionChanged moved focus to the sibling");
    // The mouse click makes the Programmatic request display as Pointer
    // (winui@14364e6c focusmgr.cpp:2043,3246 and uno@2644c82a6f FocusManager.mux.cs:1876,2990).
    assert_eq!(UIElement::focus_state(&other), FocusState::Pointer);
    assert_eq!(UIElement::focus_state(&block), FocusState::Unfocused);
    ts_assert_slices(&ts_shot(&root, &block), 0..10, false);
}

/// Given_TextBlock.When_IsTextSelectionEnabled_ContextMenu_Copy: drag-select from the centre to
/// the right edge, right-click to open the context menu, run Copy: the clipboard holds "world".
#[test]
fn when_is_text_selection_enabled_context_menu_copy() {
    let block = ts_selectable("Hello world");
    let root = ts_load(&block);
    ts_seed_clipboard("dummy");
    let size = UIElement::render_size(&block);
    let (cx, cy) = (f64::from(size.width / 2.0), f64::from(size.height / 2.0));
    send(&root, &ts_mouse(InputKind::PointerMove, cx, cy, TS));
    send(&root, &ts_mouse(InputKind::PointerDown, cx, cy, TS + TS_MS));
    send(&root, &ts_mouse(InputKind::PointerMove, f64::from(size.width), cy, TS + 2 * TS_MS));
    send(&root, &ts_mouse(InputKind::PointerUp, f64::from(size.width), cy, TS + 3 * TS_MS));
    assert_eq!(text_selection::selected_text(&block), "world");

    ts_right_click(&root, &block, TS + 600 * TS_MS);
    let flyout = cf_flyout(&block, PROP_UIELEMENT_CONTEXTFLYOUT);
    assert!(FlyoutBase::is_open(&flyout), "the right tap opens the context menu");
    assert!(TextCommandBarFlyout::has_command(&flyout, TB_VK_C), "Copy is offered");
    assert_eq!(text_selection::selected_text(&block), "world", "the right tap keeps the selection");

    let (x, y) = ts_command_point(&root, TB_VK_C);
    ts_click(&root, x, y, TS + 1200 * TS_MS);
    support::drain_posted_work();
    assert_eq!(ts_clipboard_text(), "world");
    assert!(!FlyoutBase::is_open(&flyout), "running a command closes the flyout");
}

/// Given_TextBox.When_TextBox_ContextFlyout_IsTextCommandBarFlyout.
#[test]
fn when_text_box_context_flyout_is_text_command_bar_flyout() {
    let (_root, text_box) = tb_tree();
    let flyout = cf_flyout(&text_box, PROP_UIELEMENT_CONTEXTFLYOUT);
    assert!(TextCommandBarFlyout::is_text_command_bar_flyout(&flyout));
}

/// Given_TextBox.When_TextBox_SelectionFlyout_IsTextCommandBarFlyout.
#[test]
fn when_text_box_selection_flyout_is_text_command_bar_flyout() {
    let (_root, text_box) = tb_tree();
    let flyout = cf_flyout(&text_box, PROP_TEXTBOX_SELECTIONFLYOUT);
    assert!(TextCommandBarFlyout::is_text_command_bar_flyout(&flyout));
}

/// Given_TextBox.When_TextBox_HasSelection_Commands_Available.
#[test]
fn when_text_box_has_selection_commands_available() {
    ts_seed_clipboard("CLIPBOARD CONTENT");
    let (_root, text_box) = cf_text_box("Test content");
    tb_focus(&text_box);
    TextBox::select(&text_box, 0, 4).expect("Select");
    assert_eq!(cf_show_and_read(&text_box), (true, true, true, true));
    Clipboard::clear();
}

/// Given_TextBox.When_TextBox_NoSelection_Commands_Available.
#[test]
fn when_text_box_no_selection_commands_available() {
    ts_seed_clipboard("CLIPBOARD CONTENT");
    let (_root, text_box) = cf_text_box("Test content");
    tb_focus(&text_box);
    TextBox::select(&text_box, 0, 0).expect("Select");
    let (select_all, cut, copy, paste) = cf_show_and_read(&text_box);
    assert!(!cut && !copy, "no Cut/Copy without a selection");
    assert!(select_all && paste);
    Clipboard::clear();
}

/// Given_TextBox.When_TextBox_Clipboard_Empty.
#[test]
fn when_text_box_clipboard_empty() {
    Clipboard::clear();
    let (_root, text_box) = cf_text_box("Test content");
    tb_focus(&text_box);
    TextBox::select(&text_box, 0, 0).expect("Select");
    let (_, _, _, paste) = cf_show_and_read(&text_box);
    assert!(!paste, "Paste should not be available if clipboard is empty");
}

/// Given_TextBox.When_TextBox_IsReadOnly_CutPaste_NotAvailable.
#[test]
fn when_text_box_is_read_only_cut_paste_not_available() {
    ts_seed_clipboard("CLIPBOARD CONTENT");
    let (_root, text_box) = cf_text_box("Test Me");
    tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ISREADONLY, true);
    tb_focus(&text_box);
    TextBox::select(&text_box, 0, 4).expect("Select");
    let (select_all, cut, copy, paste) = cf_show_and_read(&text_box);
    assert!(!cut, "Cut should NOT be available for ReadOnly TextBox");
    assert!(!paste, "Paste should NOT be available for ReadOnly TextBox");
    assert!(copy, "Copy should be available for ReadOnly TextBox with selection");
    assert!(select_all, "Select All should be available for ReadOnly TextBox");
    Clipboard::clear();
}

/// Given_TextBox.When_TextBox_Full_Text_Selected_Commands_Available.
#[test]
fn when_text_box_full_text_selected_commands_available() {
    ts_seed_clipboard("CLIPBOARD CONTENT");
    let (_root, text_box) = cf_text_box("Test content");
    tb_focus(&text_box);
    TextBox::select_all(&text_box);
    assert_eq!(cf_show_and_read(&text_box), (true, true, true, true));
    Clipboard::clear();
}

/// Given_TextBox.skia.When_PasswordBox_ContextFlyout_Commands_Available: never Cut or Copy.
#[test]
fn when_password_box_context_flyout_commands_available() {
    let (_root, password_box) = pb_tree();
    PasswordBox::set_password(&password_box, "secret pass").expect("Password");
    ts_seed_clipboard("CLIPBOARD CONTENT");
    assert!(UIElement::focus(&password_box, FocusState::Programmatic));
    PasswordBox::select(&password_box, 0, 4).expect("Select");
    let selection = cf_flyout(&password_box, PROP_PASSWORDBOX_SELECTIONFLYOUT);
    assert!(!selection.ptr_eq(&cf_flyout(&password_box, PROP_UIELEMENT_CONTEXTFLYOUT)));
    let (select_all, cut, copy, paste) = cf_show_and_read(&password_box);
    assert!(!cut, "Cut should NOT be available for PasswordBox (security)");
    assert!(!copy, "Copy should NOT be available for PasswordBox (security)");
    assert!(paste, "Paste should be available for PasswordBox");
    assert!(select_all, "Select All should be available for PasswordBox");
    Clipboard::clear();
}

/// The command layout: Cut/Copy/Paste primary, Select All secondary; a command the target does
/// not offer does nothing; a TextBox Cut runs through the TextBox; a bare CommandBarFlyout
/// owns its two command collections.
#[test]
fn text_command_bar_flyout_layout_and_execution() {
    assert!(TextControlButton::Cut.is_primary() && TextControlButton::Paste.is_primary());
    assert!(!TextControlButton::SelectAll.is_primary());
    Clipboard::clear();
    let (_root, text_box) = cf_text_box("Cut me");
    tb_focus(&text_box);
    TextBox::select(&text_box, 0, 3).expect("Select");
    let flyout = cf_flyout(&text_box, PROP_UIELEMENT_CONTEXTFLYOUT);
    FlyoutBase::show_at(&flyout, &text_box).expect("ShowAt");
    assert_eq!(
        TextCommandBarFlyout::buttons(&flyout),
        vec![TextControlButton::Cut, TextControlButton::Copy, TextControlButton::SelectAll]
    );
    TextCommandBarFlyout::execute(&flyout, TextControlButton::Paste);
    assert_eq!(TextBox::text(&text_box), "Cut me", "Paste is not offered with an empty clipboard");
    TextCommandBarFlyout::execute(&flyout, TextControlButton::Cut);
    assert_eq!(TextBox::text(&text_box), " me");
    assert_eq!(ts_clipboard_text(), "Cut");

    let bare = CommandBarFlyout::create();
    assert!(CommandBarFlyout::is_command_bar_flyout(&bare));
    assert_eq!(uno_element::DependencyObjectCollection::size(&CommandBarFlyout::primary_commands(&bare)), 0);
    assert_eq!(uno_element::DependencyObjectCollection::size(&CommandBarFlyout::secondary_commands(&bare)), 0);
}

// Uno Given_TextBox.skia.cs. Use the committed fonts' IME caret rectangles instead
// of Arial-specific pixel deltas. Restore the original selection before any input.
mod editor_pointer {
    use super::*;
    use uno_meta::tables::*;

    type Point = (f64, f64);

    fn scroll_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let viewer = ts_scroll_viewer(&Grid::create(), 150.0, 48.0);
        cx.register_name("ContentElement", &viewer).unwrap();
        support::set_enum(&viewer, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, 2); // Hidden
        support::set_enum(&viewer, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, 1);
        viewer
    }

    fn wrap_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let viewer = scroll_template(cx);
        support::set_enum(&viewer, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, 0);
        support::set_enum(&viewer, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, 0);
        viewer
    }

    pub(super) fn load(text: &str, wrap: bool) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
        let field = TextBox::create();
        let template = ControlTemplate::create_for_target(
            TypeIndex(TYPE_TEXTBOX),
            TemplateFactory::new(if wrap { wrap_template } else { scroll_template }),
        );
        Control::set_template(&field, Some(&template)).unwrap();
        tb_set_bool(&field, PROP_TEXTBOX_ACCEPTSRETURN, true);
        support::set_enum(&field, PROP_TEXTBOX_TEXTWRAPPING, if wrap { 2 } else { 1 });
        TextBox::set_text(&field, text).unwrap();
        let root = tb_tree_with(&[&field]);
        root.pump();
        root.layout().unwrap();
        let viewer = Control::get_template_child(&field, "ContentElement").unwrap();
        (root, field, viewer)
    }

    fn caret(field: &DependencyObject) -> Point {
        let client = uno_element::client_of(field).unwrap();
        let r = (client.caret_rect)(client.ctx);
        assert!(r.height > 1.0);
        (r.x.into(), (r.y + r.height / 2.0).into())
    }

    fn selection(field: &DependencyObject) -> (i32, i32) {
        (TextBox::selection_start(field), TextBox::selection_length(field))
    }

    fn stop(field: &Strong<DependencyObject>, index: i32) -> Point {
        let (start, len) = selection(field);
        TextBox::select(field, index, 0).unwrap();
        let point = caret(field);
        TextBox::select(field, start, len).unwrap();
        point
    }

    pub(super) fn mouse(root: &support::TestRoot, kind: InputKind, (x, y): Point, step: u64) {
        send(root, &ts_mouse(kind, x, y, TS + step * TS_MS));
        root.pump();
        root.layout().unwrap();
    }

    #[test]
    fn when_pointer_hold_drag() {
        let (root, field, _) = load("Hello world", false);
        let (a, b) = (stop(&field, 10), stop(&field, 1));
        mouse(&root, InputKind::PointerDown, a, 1);
        assert_eq!(selection(&field), (10, 0));
        mouse(&root, InputKind::PointerMove, b, 2);
        assert_eq!(selection(&field), (1, 9));
        assert_eq!(TextBox::selection_highlight_range(&field), Some((1, 9)));
        mouse(&root, InputKind::PointerUp, a, 3);
        assert_eq!(selection(&field), (10, 0));
        assert!(UIElement::pointer_captures(&field).is_empty());
        mouse(&root, InputKind::PointerMove, b, 4);
        assert_eq!(selection(&field), (10, 0));
    }

    fn outside(text: &str, long: bool) -> String {
        let (root, field, viewer) = load(text, false);
        let (x, y) = stop(&field, 10);
        let first = stop(&field, 1);
        let size = UIElement::render_size(&viewer);
        let below = y + f64::from(size.height);
        mouse(&root, InputKind::PointerDown, (x, y), 1);
        assert_eq!(selection(&field), (10, 0));
        mouse(&root, InputKind::PointerMove, (x, below), 2);
        mouse(&root, InputKind::PointerMove, (x - f64::from(size.width), below), 3);
        assert_eq!(selection(&field), (0, 10));
        assert_eq!(UIElement::pointer_captures(&field).len(), 1);
        mouse(&root, InputKind::PointerMove, first, 4);
        assert_eq!(selection(&field), (1, 9));
        let right = (x + 4.0 * f64::from(size.width), below);
        mouse(&root, InputKind::PointerMove, right, 5);
        assert_eq!(selection(&field), (10, text.len() as i32 - 10));
        if long {
            assert!(ScrollViewer::horizontal_offset(&viewer) > 0.0);
        }
        mouse(&root, InputKind::PointerUp, right, 6);
        TextBox::selected_text(&field)
    }

    #[test]
    fn when_pointer_hold_drag_out_of_bounds() {
        assert_eq!(outside("Hello world", false), "d");
    }

    #[test]
    fn when_long_text_pointer_hold_drag_out_of_bounds() {
        let text = "This should be a lot longer than the width of the TextBox.";
        assert_eq!(outside(text, true), &text[10..]);
    }

    #[test]
    fn when_multiline_pointer_tap() {
        let (root, field, viewer) = load("Lorem\ripsum dolor sit\ramet consectetur\radipiscing", false);
        support::set_f64(&viewer, TS_WIDTH, 250.0);
        support::set_f64(&viewer, PROP_FRAMEWORKELEMENT_HEIGHT, 150.0);
        root.layout().unwrap();
        for (step, index) in [(1, 38), (3, 17)] {
            let point = stop(&field, index);
            mouse(&root, InputKind::PointerDown, point, step);
            mouse(&root, InputKind::PointerUp, point, step + 1);
            assert_eq!(selection(&field), (index, 0));
        }
    }

    #[test]
    fn drag_emoji_in_both_directions() {
        for (from, to) in [(1, 3), (3, 1)] {
            let (root, field, _) = load("A😀B", false);
            let (a, b) = (stop(&field, from), stop(&field, to));
            mouse(&root, InputKind::PointerDown, a, 1);
            mouse(&root, InputKind::PointerMove, b, 2);
            mouse(&root, InputKind::PointerUp, b, 3);
            assert_eq!(selection(&field), (1, 2));
            tb_type(&root, "X");
            assert_eq!(TextBox::text(&field), "AXB");
        }
    }

    #[test]
    fn drag_cancellation_and_capture_loss() {
        extern "C" fn cancel(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
            let change = args.payload_mut::<uno_element::text_editing::text_box::TextBoxSelectionChangingEventArgs>().unwrap();
            change.set_cancel(change.selection_length() == 3);
        }
        for end in [InputKind::PointerCancel, InputKind::PointerCaptureLost] {
            let (root, field, _) = load("Hello world", false);
            tb_set_bool(&field, PROP_TEXTBOX_ISREADONLY, true);
            let (a, b, c) = (stop(&field, 1), stop(&field, 4), stop(&field, 8));
            UIElement::add_handler(&field, EventIndex(EVENT_TEXTBOX_SELECTIONCHANGING), cancel, std::ptr::null_mut(), None, false);
            mouse(&root, InputKind::PointerDown, a, 1);
            mouse(&root, InputKind::PointerMove, b, 2);
            assert_eq!(selection(&field), (1, 0));
            send(&root, &ts_mouse(InputKind::PointerMove, c.0, c.1, TS + 3 * TS_MS).with_pointer(2, TsDevice::Mouse, c.0, c.1));
            assert_eq!(selection(&field), (1, 0));
            mouse(&root, InputKind::PointerMove, c, 4);
            assert_eq!(selection(&field), (1, 7));
            mouse(&root, end, c, 5);
            assert!(UIElement::pointer_captures(&field).is_empty());
            mouse(&root, InputKind::PointerMove, a, 6);
            assert_eq!(selection(&field), (1, 7));
        }
    }

    #[test]
    fn drag_ends_on_disable_or_detach() {
        for detach in [false, true] {
            let (root, field, _) = load("Hello world", false);
            let (a, b) = (stop(&field, 1), stop(&field, 4));
            mouse(&root, InputKind::PointerDown, a, 1);
            assert_eq!(UIElement::pointer_captures(&field).len(), 1);
            if detach {
                root.set_content(&Grid::create());
                root.pump();
                root.set_content(&field);
                root.layout().unwrap();
            } else {
                tb_set_bool(&field, PROP_CONTROL_ISENABLED, false);
                tb_set_bool(&field, PROP_CONTROL_ISENABLED, true);
            }
            assert!(UIElement::pointer_captures(&field).is_empty());
            mouse(&root, InputKind::PointerMove, b, 2);
            assert_eq!(selection(&field), (1, 0));
        }
    }

    #[test]
    fn drag_after_scroll_and_across_wrap() {
        for wrap in [false, true] {
            let text = "one two three four five six seven eight nine ten ".repeat(4);
            let (root, field, viewer) = load(&text, wrap);
            let anchor = 50;
            let (x, y) = stop(&field, anchor);
            let origin = UIElement::transform_to_visual(&viewer, None);
            ScrollViewer::change_view_with_animation(&viewer, Some(x - origin.offset_x - 15.0), Some(y - origin.offset_y - 12.0), None, true).unwrap();
            root.layout().unwrap();
            let a = stop(&field, anchor);
            let end = if wrap {
                assert!(ScrollViewer::vertical_offset(&viewer) > 0.0);
                (anchor + 1..100).find(|&n| stop(&field, n).1 > a.1).unwrap() + 2
            } else {
                assert!(ScrollViewer::horizontal_offset(&viewer) > 0.0);
                anchor + 5
            };
            let b = stop(&field, end);
            mouse(&root, InputKind::PointerDown, a, 1);
            assert_eq!(selection(&field), (anchor, 0));
            mouse(&root, InputKind::PointerMove, b, 2);
            mouse(&root, InputKind::PointerUp, b, 3);
            assert_eq!(selection(&field), (anchor, end - anchor));
            tb_type(&root, "X");
            assert_eq!(TextBox::text(&field), format!("{}X{}", &text[..anchor as usize], &text[end as usize..]));
        }
    }

    fn password_field() -> Strong<DependencyObject> {
        let field = PasswordBox::create();
        let template = ControlTemplate::create_for_target(
            TypeIndex(TYPE_PASSWORDBOX), TemplateFactory::new(scroll_template),
        );
        Control::set_template(&field, Some(&template)).unwrap();
        PasswordBox::set_password(&field, "A😀B").unwrap();
        field
    }

    /// A PasswordBox 150 wide whose text scrolls.
    pub(super) fn load_password() -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
        let field = password_field();
        PasswordBox::set_password(&field, "").unwrap();
        let root = tb_tree_with(&[&field]);
        let viewer = Control::get_template_child(&field, "ContentElement").unwrap();
        (root, field, viewer)
    }

    #[test]
    fn pointer_at_line_edge_keeps_home_and_end_in_editor() {
        for password in [false, true] {
            let (root, field) = if password {
                let field = password_field();
                (tb_tree_with(&[&field]), field)
            } else {
                let (root, field, _) = load("A😀B", false);
                (root, field)
            };
            tb_watch_key_handled(&field);
            let start = caret(&field);
            let end = (start.0 + f64::from(UIElement::render_size(&field).width) / 3.0, start.1);
            for (step, point, key) in [(1, end, TB_VK_END), (3, start, TB_VK_HOME)] {
                mouse(&root, InputKind::PointerDown, point, step);
                mouse(&root, InputKind::PointerUp, point, step + 1);
                let before = caret(&field);
                tb_key(&root, key, 0);
                assert_eq!(caret(&field), before);
                assert!(tb_take_key_handled(), "line-edge key would scroll an ancestor");
            }
        }
    }

    #[test]
    fn password_pointer_masked_and_revealed() {
        for revealed in [false, true] {
            for reverse in [false, true] {
                let field = password_field();
                let root = tb_tree_with(&[&field]);
                root.pump();
                root.layout().unwrap();
                let masked = || PasswordBox::display_text(&field) == Some(DEFAULT_PASSWORD_CHAR.repeat(4));
                assert!(masked());
                let at = |index| {
                    PasswordBox::select(&field, index, 0).unwrap();
                    let point = caret(&field);
                    PasswordBox::select(&field, 0, 0).unwrap();
                    point
                };
                let (first, last) = (at(1), at(3));
                if revealed {
                    PasswordBox::set_password_reveal_mode(&field, PASSWORD_REVEAL_MODE_VISIBLE).unwrap();
                    root.layout().unwrap();
                    assert!(PasswordBox::display_text(&field).as_deref() == Some("A😀B"));
                    assert_ne!(last, at(3));
                } else {
                    // The middle stop of two equal mask cells is inside the surrogate pair.
                    let mid = ((first.0 + last.0) / 2.0, first.1);
                    mouse(&root, InputKind::PointerDown, mid, 1);
                    mouse(&root, InputKind::PointerUp, mid, 2);
                    assert_eq!(PasswordBox::selection(&field), (1, 0));
                }
                let (a, b) = if reverse { (at(3), at(1)) } else { (at(1), at(3)) };
                mouse(&root, InputKind::PointerDown, a, 3);
                assert_eq!(UIElement::pointer_captures(&field).len(), 1);
                mouse(&root, InputKind::PointerMove, b, 4);
                mouse(&root, InputKind::PointerUp, b, 5);
                assert!(UIElement::pointer_captures(&field).is_empty());
                assert_eq!(PasswordBox::selection(&field), (1, 2));
                assert_eq!(PasswordBox::selection_highlight_range(&field), Some((1, 2)));
                PasswordBox::set_password_reveal_mode(&field, PASSWORD_REVEAL_MODE_HIDDEN).unwrap();
                assert!(masked());
                tb_type(&root, "X");
                assert!(PasswordBox::password(&field) == "AXB");
                assert!(PasswordBox::display_text(&field) == Some(DEFAULT_PASSWORD_CHAR.repeat(3)));
            }
        }
    }
}

// ---- undo and redo (261228-g44) ----

/// Ported from Uno Given_TextBox.skia.cs:3142-3232, 4437-5505. A key of the upstream tests is a
/// KeyDown and the character that it types here.
mod undo_history {
    use super::*;
    use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_MENU;
    use uno_meta::tables::{
        EVENT_TEXTBOX_SELECTIONCHANGED, EVENT_TEXTBOX_TEXTCHANGED, EVENT_TEXTBOX_TEXTCHANGING,
        EVENT_TEXTBOX_TEXTCOMPOSITIONENDED, PROP_TEXTBOX_ACCEPTSRETURN, PROP_TEXTBOX_CANREDO, PROP_TEXTBOX_CANUNDO,
        PROP_TEXTBOX_ISREADONLY, PROP_TEXTBOX_MAXLENGTH, PROP_TEXTBOX_TEXT,
    };

    type Element = Strong<DependencyObject>;
    type Action = std::rc::Rc<dyn Fn(&Element, &str, &mut RoutedEventArgs)>;

    const VK_Y: u32 = 89;
    const VK_Z: u32 = 90;
    const CTRL: u32 = VIRTUAL_KEY_MODIFIER_CONTROL;

    thread_local! {
        static EVENTS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
        static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
    }

    const NAMES: [&str; 4] = ["before", "changing", "changed", "selection"];

    extern "C" fn record(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
        let name = NAMES[ctx.addr()];
        EVENTS.with(|log| log.borrow_mut().push(name));
        if let Some(action) = ACTION.with(|slot| slot.borrow().clone()) {
            action(&uno_base::Weak::from_ref(sender).upgrade().expect("sender"), name, args);
        }
    }

    /// Records the events of an edit and runs `action` in each of them.
    fn watch(text_box: &Element, action: impl Fn(&Element, &str, &mut RoutedEventArgs) + 'static) {
        ACTION.with(|slot| *slot.borrow_mut() = Some(std::rc::Rc::new(action)));
        for (index, event) in [
            EVENT_TEXTBOX_BEFORETEXTCHANGING,
            EVENT_TEXTBOX_TEXTCHANGING,
            EVENT_TEXTBOX_TEXTCHANGED,
            EVENT_TEXTBOX_SELECTIONCHANGED,
        ]
        .into_iter()
        .enumerate()
        {
            let ctx = std::ptr::without_provenance_mut(index);
            UIElement::add_handler(text_box, EventIndex(event), record, ctx, None, false);
        }
        take_events();
    }

    fn take_events() -> Vec<&'static str> {
        EVENTS.take()
    }

    /// Presses the key of each character.
    fn type_keys(root: &support::TestRoot, text: &str) {
        for character in text.chars() {
            tb_key(root, character.to_ascii_uppercase() as u32, 0);
            tb_type(root, character.encode_utf8(&mut [0; 4]));
        }
        root.layout().expect("layout"); // the next press hits this text
    }

    /// A focused TextBox with `text`.
    fn focused(text: &str) -> (support::TestRoot, Element) {
        let (root, text_box) = tb_tree();
        TextBox::set_text(&text_box, text).expect("Text");
        tb_focus(&text_box);
        (root, text_box)
    }

    fn selection(text_box: &DependencyObject) -> (i32, i32) {
        (TextBox::selection_start(text_box), TextBox::selection_length(text_box))
    }

    #[track_caller]
    fn undo(text_box: &Element, expected: &str) {
        TextBox::undo(text_box);
        assert_eq!(TextBox::text(text_box), expected, "after Undo");
        assert_eq!(TextBox::editor_text(text_box).as_deref(), Some(expected), "the display after Undo");
    }

    #[track_caller]
    fn redo(text_box: &Element, expected: &str) {
        TextBox::redo(text_box);
        assert_eq!(TextBox::text(text_box), expected, "after Redo");
        assert_eq!(TextBox::editor_text(text_box).as_deref(), Some(expected), "the display after Redo");
    }

    /// `CanUndo` and `CanRedo`, also as properties.
    #[track_caller]
    fn can(text_box: &DependencyObject) -> (bool, bool) {
        let can = (TextBox::can_undo(text_box), TextBox::can_redo(text_box));
        assert_eq!(text_box.get_value(PropertyIndex(PROP_TEXTBOX_CANUNDO)), TbValue::Bool(can.0));
        assert_eq!(text_box.get_value(PropertyIndex(PROP_TEXTBOX_CANREDO)), TbValue::Bool(can.1));
        can
    }

    /// UT 4437.
    #[test]
    fn when_undo_redo_basic() {
        let (root, text_box) = focused("");
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hello");
        undo(&text_box, "");
        redo(&text_box, "hello");
    }

    /// UT 4476.
    #[test]
    fn when_undo_redo_keyboard_basic() {
        let (root, text_box) = focused("");
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hello");
        tb_key(&root, VK_Z, CTRL);
        assert_eq!(TextBox::text(&text_box), "");
        tb_key(&root, VK_Y, CTRL);
        assert_eq!(TextBox::text(&text_box), "hello");
    }

    /// UT 4605.
    #[test]
    fn when_undo_redo_context_menu_basic() {
        Clipboard::clear();
        let (root, text_box) = focused("");
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hello");
        let flyout = cf_flyout(&text_box, PROP_UIELEMENT_CONTEXTFLYOUT);
        for (step, key, expected) in [(0, VK_Z, ""), (1, VK_Y, "hello")] {
            let ts = TS + step * 1200 * TS_MS;
            ts_right_click(&root, &text_box, ts);
            assert!(FlyoutBase::is_open(&flyout));
            let (x, y) = ts_command_point(&root, key);
            ts_click(&root, x, y, ts + 600 * TS_MS);
            root.pump();
            assert!(!FlyoutBase::is_open(&flyout));
            assert_eq!(TextBox::text(&text_box), expected);
        }
    }

    /// UT 4747.
    #[test]
    fn when_text_changed_history_cleared() {
        let (root, text_box) = focused("");
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hello");
        TextBox::set_text(&text_box, "Changed").expect("Text");
        assert_eq!(TextBox::text(&text_box), "Changed");
        undo(&text_box, "Changed");
        redo(&text_box, "Changed");
    }

    /// UT 4790.
    #[test]
    fn when_clear_undo_redo_history() {
        let (root, text_box) = focused("");
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hello");
        TextBox::clear_undo_redo_history(&text_box);
        assert_eq!(TextBox::text(&text_box), "hello");
        undo(&text_box, "hello");
        redo(&text_box, "hello");
        // It also ends the run.
        type_keys(&root, "s");
        undo(&text_box, "hello");
    }

    /// UT 4989.
    #[test]
    fn when_can_redo_can_undo() {
        let (root, text_box) = focused("");
        assert_eq!(can(&text_box), (false, false));
        type_keys(&root, "hello");
        tb_key(&root, TB_VK_RIGHT, 0); // break typing run
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hellohello");
        assert_eq!(can(&text_box), (true, false));
        undo(&text_box, "hello");
        assert_eq!(can(&text_box), (true, true));
        undo(&text_box, "");
        assert_eq!(can(&text_box), (false, true));
        TextBox::redo(&text_box);
        assert_eq!(can(&text_box), (true, true));
    }

    /// D1: the step exists from the first character. Uno adds it when the run ends.
    #[test]
    fn undo_and_redo_restore_the_text_and_the_selection() {
        let (root, text_box) = focused("one two");
        TextBox::select(&text_box, 4, 3).expect("Select");
        type_keys(&root, "s");
        assert_eq!(can(&text_box), (true, false), "while the run is open");
        type_keys(&root, "ix");
        assert_eq!(TextBox::text(&text_box), "one six");
        undo(&text_box, "one two");
        assert_eq!(selection(&text_box), (4, 3));
        assert_eq!(can(&text_box), (false, true));
        redo(&text_box, "one six");
        assert_eq!(selection(&text_box), (7, 0));
        assert_eq!(can(&text_box), (true, false));
    }

    #[test]
    fn a_new_edit_after_undo_removes_the_steps_to_redo() {
        let (root, text_box) = focused("");
        type_keys(&root, "one");
        undo(&text_box, "");
        type_keys(&root, "two");
        assert_eq!(can(&text_box), (true, false));
        redo(&text_box, "two");
        undo(&text_box, "");
    }

    /// D7: Ctrl alone (KeyboardUtility.cpp:85-120). AltGr is Ctrl+Alt.
    #[test]
    fn only_ctrl_alone_undoes_and_redoes() {
        let (root, text_box) = focused("");
        tb_watch_key_handled(&text_box);
        for key in [VK_Z, VK_Y] {
            tb_key(&root, key, CTRL);
            assert!(tb_take_key_handled(), "handled with an empty history");
        }
        type_keys(&root, "one");
        tb_key(&root, TB_VK_HOME, 0);
        type_keys(&root, "two");
        undo(&text_box, "one");
        for (key, modifiers) in [
            (VK_Z, CTRL | VIRTUAL_KEY_MODIFIER_MENU),
            (VK_Z, CTRL | VIRTUAL_KEY_MODIFIER_SHIFT),
            (VK_Y, CTRL | VIRTUAL_KEY_MODIFIER_MENU),
            (VK_Y, CTRL | VIRTUAL_KEY_MODIFIER_SHIFT),
        ] {
            tb_key(&root, key, modifiers);
            assert!(!tb_take_key_handled(), "{key} with {modifiers}");
            assert_eq!(TextBox::text(&text_box), "one", "{key} with {modifiers}");
        }
        tb_key(&root, VK_Y, CTRL);
        assert!(tb_take_key_handled());
        assert_eq!(TextBox::text(&text_box), "twoone");
        tb_key(&root, VK_Z, CTRL);
        assert!(tb_take_key_handled());
        assert_eq!(TextBox::text(&text_box), "one");
    }

    /// D8.
    #[test]
    fn a_read_only_box_does_not_undo_or_redo() {
        let (root, text_box) = focused("");
        type_keys(&root, "one");
        tb_key(&root, TB_VK_HOME, 0);
        type_keys(&root, "two");
        undo(&text_box, "one");
        tb_set_bool(&text_box, PROP_TEXTBOX_ISREADONLY, true);
        assert_eq!(can(&text_box), (true, true));
        tb_watch_key_handled(&text_box);
        for key in [VK_Z, VK_Y] {
            tb_key(&root, key, CTRL);
            assert!(tb_take_key_handled());
        }
        for command in [TextCommand::Undo, TextCommand::Redo] {
            TextBox::execute_command(&text_box, command);
        }
        undo(&text_box, "one");
        redo(&text_box, "one");
        let state = TextBox::command_bar_state(&text_box);
        assert!(!state.undo && !state.redo);
        tb_set_bool(&text_box, PROP_TEXTBOX_ISREADONLY, false);
        let state = TextBox::command_bar_state(&text_box);
        assert!(state.undo && state.redo);
        TextBox::execute_command(&text_box, TextCommand::Undo);
        assert_eq!(TextBox::text(&text_box), "");
        TextBox::execute_command(&text_box, TextCommand::Redo);
        assert_eq!(TextBox::text(&text_box), "one");
    }

    #[test]
    fn undo_and_redo_raise_the_events_of_an_edit_once() {
        let (root, text_box) = focused("");
        type_keys(&root, "one");
        watch(&text_box, |_, _, _| {});
        undo(&text_box, "");
        assert_eq!(take_events(), NAMES);
        redo(&text_box, "one");
        assert_eq!(take_events(), NAMES);
        redo(&text_box, "one");
        assert!(take_events().is_empty(), "nothing to redo");
    }

    #[test]
    fn a_handler_of_undo_can_set_the_text() {
        let (root, text_box) = focused("");
        type_keys(&root, "one");
        tb_key(&root, TB_VK_HOME, 0);
        type_keys(&root, "two");
        watch(&text_box, |text_box, name, _| {
            if name == "changed" && TextBox::text(text_box) != "mine" {
                TextBox::set_text(text_box, "mine").expect("Text");
            }
        });
        undo(&text_box, "mine");
        assert_eq!(can(&text_box), (false, false));
    }

    /// D9.
    #[test]
    fn the_history_keeps_100_steps() {
        let (root, text_box) = focused(&"a".repeat(101));
        for _ in 0..101 {
            tb_key(&root, TB_VK_DELETE, 0);
        }
        assert_eq!(TextBox::text(&text_box), "");
        for count in 1..=100 {
            assert!(TextBox::can_undo(&text_box));
            undo(&text_box, &"a".repeat(count));
        }
        assert_eq!(can(&text_box), (false, true));
        for count in (0..100).rev() {
            redo(&text_box, &"a".repeat(count));
        }
        assert_eq!(can(&text_box), (true, false));
    }

    // ---- a run of typing ----

    /// UT 4515.
    #[test]
    fn when_typing_with_backspace_undo_redo() {
        let (root, text_box) = focused("");
        type_keys(&root, "helo");
        tb_key(&root, TB_VK_BACK, 0);
        type_keys(&root, "lo");
        assert_eq!(TextBox::text(&text_box), "hello");
        undo(&text_box, "");
        redo(&text_box, "hello");
    }

    /// UT 4558.
    #[test]
    fn when_typing_over_selection_undo_redo() {
        let (root, text_box) = focused("hello world");
        TextBox::select(&text_box, 6, 5).expect("Select");
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hello hello");
        undo(&text_box, "hello world");
        assert_eq!(selection(&text_box), (6, 5));
        redo(&text_box, "hello hello");
        assert_eq!(selection(&text_box), (11, 0));
    }

    /// UT 4833.
    #[test]
    fn when_typing_nothing() {
        let (root, text_box) = focused("");
        type_keys(&root, "he");
        tb_key(&root, TB_VK_RIGHT, 0); // break typing run
        type_keys(&root, "llo");
        for _ in 0..3 {
            tb_key(&root, TB_VK_BACK, 0);
        }
        assert_eq!(TextBox::text(&text_box), "he");
        undo(&text_box, "he");
        undo(&text_box, "");
    }

    /// UT 5321.
    #[test]
    fn when_caret_moves_typing_ends() {
        let (root, text_box) = focused("");
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hello");
        tb_key(&root, TB_VK_LEFT, 0);
        type_keys(&root, "ll");
        assert_eq!(TextBox::text(&text_box), "hellllo");
        undo(&text_box, "hello");
        undo(&text_box, "");
        redo(&text_box, "hello");
        redo(&text_box, "hellllo");
    }

    /// The other ways to move the caret, also where it does not move.
    #[test]
    fn every_way_to_move_the_caret_ends_the_run() {
        type Way = fn(&support::TestRoot, &Element);
        let ways: [(&str, Way); 6] = [
            ("End", |root, _| tb_key(root, TB_VK_END, 0)),
            ("Up", |root, _| tb_key(root, TB_VK_UP, 0)),
            ("Down", |root, _| tb_key(root, 40, 0)),
            ("Ctrl+A", |root, _| {
                tb_key(root, TB_VK_A, CTRL);
                tb_key(root, TB_VK_RIGHT, 0);
            }),
            ("Select", |_, text_box| {
                TextBox::select(text_box, 0, 0).expect("Select");
                TextBox::select(text_box, 3, 0).expect("Select");
            }),
            ("Undo and Redo", |_, text_box| {
                TextBox::undo(text_box);
                TextBox::redo(text_box);
            }),
        ];
        for (name, way) in ways {
            let (root, text_box) = focused("");
            type_keys(&root, "one");
            way(&root, &text_box);
            type_keys(&root, "two");
            assert_eq!(TextBox::text(&text_box), "onetwo", "{name}");
            undo(&text_box, "one");
            undo(&text_box, "");
        }
    }

    /// An empty TextBox with the focus that the pointer can press everywhere.
    fn pressable() -> (support::TestRoot, Element) {
        let (root, text_box, viewer) = editor_pointer::load("", false);
        let border = Control::template_root(&viewer).expect("the border of the viewer");
        let transparent = TbValue::Object(uno_props::SolidColorBrush::create());
        border.set_value(PropertyIndex(uno_meta::tables::PROP_BORDER_BACKGROUND), transparent).expect("Background");
        tb_focus(&text_box);
        (root, text_box)
    }

    /// The point in the middle of the box, which is after a short text.
    fn center(text_box: &DependencyObject) -> (f64, f64) {
        let size = UIElement::render_size(text_box);
        (f64::from(size.width) / 2.0, f64::from(size.height) / 2.0)
    }

    /// UT 5058.
    #[test]
    fn when_pointer_clicked_typing_ends() {
        let (root, text_box) = pressable();
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hello");
        assert_eq!(selection(&text_box), (5, 0));
        editor_pointer::mouse(&root, InputKind::PointerDown, center(&text_box), 1);
        editor_pointer::mouse(&root, InputKind::PointerUp, center(&text_box), 2);
        assert_eq!(selection(&text_box), (5, 0), "the caret stays");
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hellohello");
        undo(&text_box, "hello");
        undo(&text_box, "");
        redo(&text_box, "hello");
        redo(&text_box, "hellohello");
    }

    #[test]
    fn a_tap_ends_the_run() {
        let (root, text_box) = pressable();
        type_keys(&root, "one");
        ts_finger(&root, center(&text_box), (0.0, 0.0), TS, None);
        assert_eq!(selection(&text_box), (3, 0), "the caret stays");
        type_keys(&root, "two");
        undo(&text_box, "one");
    }

    /// UT 5253. The upstream test waits five seconds; nothing here depends on the time.
    #[test]
    fn when_unfocused_typing_ends() {
        let (text_box, other) = (tb_create(), tb_create());
        TextBox::set_text(&other, "focus dummy").expect("Text");
        let root = tb_tree_with(&[&text_box, &other]);
        tb_focus(&text_box);
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hello");
        tb_focus(&other);
        tb_focus(&text_box);
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hellohello");
        undo(&text_box, "hello");
        undo(&text_box, "");
        redo(&text_box, "hello");
        redo(&text_box, "hellohello");
    }

    /// UT 4881, each data row.
    #[test]
    fn when_redo_copy_does_not_break_typing() {
        for key in [VK_Y, TB_VK_C] {
            let (root, text_box) = focused("");
            type_keys(&root, "he");
            tb_key(&root, key, CTRL);
            type_keys(&root, "llo");
            assert_eq!(TextBox::text(&text_box), "hello");
            undo(&text_box, "");
        }
    }

    /// UT 4920, each data row: the run ends even with nothing to cut or to paste.
    #[test]
    fn when_cut_paste_breaks_typing() {
        for key in [TB_VK_X, TB_VK_V] {
            ts_seed_clipboard("");
            let (root, text_box) = focused("");
            type_keys(&root, "he");
            tb_key(&root, key, CTRL);
            type_keys(&root, "llo");
            assert_eq!(TextBox::text(&text_box), "hello");
            undo(&text_box, "he");
            undo(&text_box, "");
            redo(&text_box, "he");
            redo(&text_box, "hello");
        }
    }

    #[test]
    fn enter_is_part_of_the_run() {
        let (root, text_box) = focused("");
        tb_set_bool(&text_box, PROP_TEXTBOX_ACCEPTSRETURN, true);
        type_keys(&root, "one");
        tb_key(&root, TB_VK_RETURN, 0);
        type_keys(&root, "two");
        assert_eq!(TextBox::text(&text_box), "one\rtwo");
        undo(&text_box, "");
        redo(&text_box, "one\rtwo");
    }

    #[test]
    fn a_surrogate_pair_is_undone_as_a_whole() {
        let (root, text_box) = focused("");
        type_keys(&root, "a");
        tb_key(&root, TB_VK_RIGHT, 0);
        tb_type(&root, "\u{1F600}");
        assert_eq!(TextBox::text(&text_box), "a\u{1F600}");
        undo(&text_box, "a");
        redo(&text_box, "a\u{1F600}");
        assert_eq!(selection(&text_box), (3, 0));
    }

    /// The character moves the caret, so its key is handled, but there is nothing to undo.
    #[test]
    fn a_character_over_the_same_character_makes_no_step() {
        let (root, text_box) = focused("a");
        TextBox::select(&text_box, 0, 1).expect("Select");
        watch(&text_box, |_, _, _| {});
        let typed = send(&root, &InputEvent::new(InputKind::Character, TS).with_text("a"));
        assert!(typed.handled);
        assert_eq!(TextBox::text(&text_box), "a");
        assert_eq!(selection(&text_box), (1, 0));
        assert_eq!(take_events(), ["selection"]);
        assert_eq!(can(&text_box), (false, false));
    }

    // ---- the pointer is pressed ----

    /// UT 5127.
    #[test]
    fn when_pointer_pressed_undo() {
        let (root, text_box) = pressable();
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hello");
        editor_pointer::mouse(&root, InputKind::PointerDown, center(&text_box), 1);
        // Shouldn't be able to undo
        undo(&text_box, "hello");
        tb_watch_key_handled(&text_box);
        tb_key(&root, VK_Z, CTRL);
        assert!(!tb_take_key_handled());
        assert_eq!(TextBox::text(&text_box), "hello");
        editor_pointer::mouse(&root, InputKind::PointerUp, center(&text_box), 2);
        undo(&text_box, "");
        redo(&text_box, "hello");
    }

    /// UT 5185.
    #[test]
    fn when_pointer_pressed_redo() {
        let (root, text_box) = pressable();
        type_keys(&root, "hello");
        assert_eq!(TextBox::text(&text_box), "hello");
        undo(&text_box, "");
        editor_pointer::mouse(&root, InputKind::PointerDown, center(&text_box), 1);
        // Shouldn't be able to redo
        redo(&text_box, "");
        editor_pointer::mouse(&root, InputKind::PointerUp, center(&text_box), 2);
        redo(&text_box, "hello");
        undo(&text_box, "");
    }

    // ---- deleting ----

    /// UT 5379.
    #[test]
    fn when_repeated_delete_undo_redo() {
        let (root, text_box) = focused("hello");
        for _ in 0..4 {
            tb_key(&root, TB_VK_DELETE, 0);
        }
        assert_eq!(TextBox::text(&text_box), "o");
        for text in ["lo", "llo", "ello", "hello"] {
            undo(&text_box, text);
        }
        for text in ["ello", "llo", "lo", "o"] {
            redo(&text_box, text);
        }
    }

    /// UT 5433.
    #[test]
    fn when_ctrl_delete_undo_redo() {
        let (root, text_box) = focused("hello world");
        tb_key(&root, TB_VK_DELETE, CTRL);
        undo(&text_box, "hello world");
        assert_eq!(selection(&text_box), (0, 6), "When Ctrl-delete is undone, we select what was (un)deleted!!!");
        redo(&text_box, "world");
    }

    #[test]
    fn ctrl_backspace_is_a_step_of_its_own() {
        let (root, text_box) = focused("");
        type_keys(&root, "one two");
        tb_key(&root, TB_VK_BACK, CTRL);
        type_keys(&root, "six");
        assert_eq!(TextBox::text(&text_box), "one six");
        undo(&text_box, "one ");
        undo(&text_box, "one two");
        assert_eq!(selection(&text_box), (7, 0));
        undo(&text_box, "");
    }

    // ---- the clipboard ----

    /// UT 3142.
    #[test]
    fn when_paste_history_remains_intact() {
        let (_root, text_box) = focused("initial");
        ts_seed_clipboard("copied content");
        TextBox::paste_from_clipboard(&text_box);
        assert_eq!(TextBox::text(&text_box), "copied contentinitial");
        ts_seed_clipboard("copied content 2");
        TextBox::paste_from_clipboard(&text_box);
        assert_eq!(TextBox::text(&text_box), "copied contentcopied content 2initial");
        undo(&text_box, "copied contentinitial");
        undo(&text_box, "initial");
    }

    /// UT 3198.
    #[test]
    fn when_paste_the_same_text() {
        let (_root, text_box) = tb_tree();
        tb_set_bool(&text_box, PROP_TEXTBOX_ACCEPTSRETURN, true);
        TextBox::set_text(&text_box, "copied\r\ncontent").expect("Text");
        tb_focus(&text_box);
        ts_seed_clipboard("copied\r\ncontent");
        TextBox::select_all(&text_box);
        TextBox::paste_from_clipboard(&text_box);
        assert_eq!(selection(&text_box), ("copied\rcontent".len() as i32, 0));
    }

    /// UT 5467.
    #[test]
    fn when_paste_does_not_change_text() {
        let (root, text_box) = focused("t");
        tb_key(&root, TB_VK_END, 0);
        tb_key(&root, TB_VK_LEFT, VIRTUAL_KEY_MODIFIER_SHIFT);
        assert_eq!(selection(&text_box), (0, 1));
        ts_seed_clipboard("t");
        TextBox::paste_from_clipboard(&text_box);
        assert_eq!(selection(&text_box), (1, 0));
    }

    type Cut = fn(&support::TestRoot, &Element);
    const CUTS: [(&str, Cut); 3] = [
        ("key", |root, _| tb_key(root, TB_VK_X, CTRL)),
        ("menu", |_, text_box| TextBox::execute_command(text_box, TextCommand::Cut)),
        ("CutSelectionToClipboard", |_, text_box| {
            TextBox::cut_selection_to_clipboard(text_box);
        }),
    ];

    /// D2: Uno clears the history.
    #[test]
    fn a_cut_is_a_step() {
        for (name, cut) in CUTS {
            let (root, text_box) = focused("");
            type_keys(&root, "one two");
            TextBox::select(&text_box, 1, 3).expect("Select");
            watch(&text_box, |_, _, _| {});
            cut(&root, &text_box);
            assert_eq!(ts_clipboard_text(), "ne ", "{name}");
            assert_eq!(TextBox::text(&text_box), "otwo", "{name}");
            assert_eq!(TextBox::editor_text(&text_box).as_deref(), Some("otwo"), "{name}");
            assert_eq!(take_events(), NAMES, "{name}");
            undo(&text_box, "one two");
            assert_eq!(selection(&text_box), (1, 3), "{name}");
            undo(&text_box, "");
            redo(&text_box, "one two");
            redo(&text_box, "otwo");
        }
    }

    #[test]
    fn a_cut_that_is_not_allowed_keeps_the_text() {
        extern "C" fn handle(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
            args.payload_mut::<TextControlCuttingToClipboardEventArgs>().expect("payload").set_handled(true);
        }
        let read_only: fn(&Element) = |text_box| tb_set_bool(text_box, PROP_TEXTBOX_ISREADONLY, true);
        let handled: fn(&Element) = |text_box| {
            let event = EventIndex(EVENT_TEXTBOX_CUTTINGTOCLIPBOARD);
            UIElement::add_handler(text_box, event, handle, std::ptr::null_mut(), None, false);
        };
        for refuse in [read_only, handled] {
            for (name, cut) in CUTS {
                ts_seed_clipboard("clip");
                let (root, text_box) = focused("one");
                TextBox::select_all(&text_box);
                refuse(&text_box);
                cut(&root, &text_box);
                assert_eq!(TextBox::text(&text_box), "one", "{name}");
                assert_eq!(selection(&text_box), (0, 3), "{name}");
                assert_eq!(can(&text_box), (false, false), "{name}");
                assert_eq!(ts_clipboard_text(), "clip", "{name}");
            }
        }
    }

    #[test]
    fn cut_selection_to_clipboard_returns_the_text_only_when_it_was_cut() {
        let (_root, text_box) = focused("one");
        assert_eq!(TextBox::cut_selection_to_clipboard(&text_box), None);
        TextBox::select(&text_box, 0, 2).expect("Select");
        assert_eq!(TextBox::cut_selection_to_clipboard(&text_box).as_deref(), Some("on"));
        TextBox::select_all(&text_box);
        watch(&text_box, refuse);
        assert_eq!(TextBox::cut_selection_to_clipboard(&text_box), None);
        assert_eq!(TextBox::text(&text_box), "e");
    }

    // ---- text from code, and the delete button ----

    /// D4: Uno clears the history.
    #[test]
    fn selected_text_from_code_is_a_step() {
        let (root, text_box) = focused("");
        type_keys(&root, "one two");
        TextBox::select(&text_box, 4, 3).expect("Select");
        TextBox::set_selected_text(&text_box, "three").expect("SelectedText");
        assert_eq!(TextBox::text(&text_box), "one three");
        let after = selection(&text_box);
        undo(&text_box, "one two");
        assert_eq!(selection(&text_box), (4, 3));
        undo(&text_box, "");
        redo(&text_box, "one two");
        redo(&text_box, "one three");
        assert_eq!(selection(&text_box), after);
    }

    /// D3, T-g44-02.
    #[test]
    fn the_delete_button_clears_the_history() {
        let (root, text_box) = focused("");
        type_keys(&root, "one");
        let delete = Control::get_template_child(&text_box, "DeleteButton").expect("DeleteButton");
        uno_element::raise_direct_event(&delete, EventIndex(EVENT_BUTTONBASE_CLICK), &mut RoutedEventArgs::new());
        assert_eq!(TextBox::text(&text_box), "");
        assert_eq!(can(&text_box), (false, false));
        undo(&text_box, "");
    }

    /// D6, T-g44-02.
    #[test]
    fn text_from_code_clears_the_history_when_it_differs() {
        use uno_binding::Binding;
        let (root, text_box) = focused("");
        type_keys(&root, "one");
        TextBox::set_text(&text_box, "one").expect("Text");
        assert_eq!(can(&text_box), (true, false), "the same text");
        let (_peer, provider) = tb_peer(&text_box);
        patterns::value::set_value(&provider, "two").expect("SetValue");
        undo(&text_box, "two");
        assert_eq!(can(&text_box), (false, false), "SetValue of the peer");

        let source = TextBox::create();
        TextBox::set_text(&source, "three").expect("Text");
        let binding = Binding::with_path("Text");
        Binding::set_source(&binding, TbValue::Object(source.clone())).expect("Source");
        uno_binding::set_binding(&text_box, PropertyIndex(PROP_TEXTBOX_TEXT), &binding);
        assert_eq!(TextBox::text(&text_box), "three");
        TextBox::set_selected_text(&text_box, "s").expect("SelectedText");
        assert_eq!(can(&text_box), (true, false));
        TextBox::set_text(&source, "four").expect("Text");
        undo(&text_box, "four");
        assert_eq!(can(&text_box), (false, false), "a binding");
    }

    /// A handler that refuses every edit.
    fn refuse(_: &Element, name: &str, args: &mut RoutedEventArgs) {
        if name == "before" {
            args.payload_mut::<TextBoxBeforeTextChangingEventArgs>().expect("payload").set_cancel(true);
        }
    }

    /// D5: Uno keeps the history.
    #[test]
    fn a_refused_edit_clears_the_history() {
        type Edit = fn(&support::TestRoot, &Element);
        let edits: [(&str, Edit); 4] = [
            ("a character", |root, _| type_keys(root, "x")),
            ("Undo", |_, text_box| TextBox::undo(text_box)),
            ("Redo", |_, text_box| TextBox::redo(text_box)),
            ("Text", |_, text_box| assert!(TextBox::set_text(text_box, "x").is_err())),
        ];
        for (name, edit) in edits {
            let (root, text_box) = focused("");
            type_keys(&root, "one");
            tb_key(&root, TB_VK_HOME, 0);
            type_keys(&root, "two");
            undo(&text_box, "one");
            TextBox::select(&text_box, 1, 2).expect("Select");
            assert_eq!(can(&text_box), (true, true));
            watch(&text_box, refuse);
            edit(&root, &text_box);
            assert_eq!(take_events(), ["before"], "{name}");
            assert_eq!(TextBox::text(&text_box), "one", "{name}");
            assert_eq!(selection(&text_box), (1, 2), "{name}");
            assert_eq!(can(&text_box), (false, false), "{name}");
        }
    }

    /// T-g44-04.
    #[test]
    fn a_handler_can_clear_the_history_or_set_the_text_before_an_undo() {
        let clear: fn(&Element) = |text_box| TextBox::clear_undo_redo_history(text_box);
        let set: fn(&Element) = |text_box| TextBox::set_text(text_box, "a longer text").expect("Text");
        for change in [clear, set] {
            for delete_word in [false, true] {
                let (root, text_box) = focused("one two");
                tb_key(&root, TB_VK_DELETE, 0);
                let done = std::cell::Cell::new(false);
                watch(&text_box, move |text_box, name, _| {
                    if name == "before" && !done.replace(true) {
                        change(text_box);
                    }
                });
                if delete_word {
                    tb_key(&root, TB_VK_DELETE, CTRL);
                    assert_eq!(TextBox::text(&text_box), "two");
                } else {
                    undo(&text_box, "one two");
                    assert_eq!(can(&text_box), (false, false));
                }
                TextBox::undo(&text_box);
                TextBox::redo(&text_box);
            }
        }
    }

    #[test]
    fn max_length_limits_the_history_too() {
        let set_max = |text_box: &Element, max: i32| {
            text_box.set_value(PropertyIndex(PROP_TEXTBOX_MAXLENGTH), TbValue::I32(max)).expect("MaxLength");
        };
        let (root, text_box) = focused("");
        set_max(&text_box, 3);
        type_keys(&root, "one");
        tb_key(&root, TB_VK_RIGHT, 0);
        type_keys(&root, "x");
        assert_eq!(TextBox::text(&text_box), "one");
        undo(&text_box, "");
        assert_eq!(can(&text_box), (false, true), "a character that does not fit makes no step");

        set_max(&text_box, 0);
        type_keys(&root, "one two");
        TextBox::select_all(&text_box);
        tb_key(&root, TB_VK_DELETE, 0);
        set_max(&text_box, 3);
        undo(&text_box, "one");
        assert_eq!(selection(&text_box), (0, 3));
    }

    // ---- input method ----

    thread_local! {
        static ENDED: RefCell<Vec<(i32, i32)>> = const { RefCell::new(Vec::new()) };
    }

    fn watch_composition_ended(text_box: &Element) {
        extern "C" fn ended(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
            let args = args
                .payload::<uno_element::text_editing::text_event_args::TextCompositionEndedEventArgs>()
                .expect("payload");
            ENDED.with(|log| log.borrow_mut().push((args.start_index(), args.length())));
        }
        ENDED.take();
        let event = EventIndex(EVENT_TEXTBOX_TEXTCOMPOSITIONENDED);
        UIElement::add_handler(text_box, event, ended, std::ptr::null_mut(), None, false);
    }

    fn compose(root: &support::TestRoot, text: &str) {
        send(root, &InputEvent::new(InputKind::CompositionStart, TS));
        send(root, &composition(InputKind::CompositionUpdate, text, 0, 0));
    }

    fn commit(root: &support::TestRoot, text: &str) {
        compose(root, "ni");
        send(root, &composition(InputKind::CompositionCommit, text, 0, 0));
    }

    #[test]
    fn a_commit_is_typing() {
        let (root, text_box) = focused("");
        type_keys(&root, "a");
        commit(&root, "\u{4F60}");
        type_keys(&root, "b");
        assert_eq!(TextBox::text(&text_box), "a\u{4F60}b");
        undo(&text_box, "");
        redo(&text_box, "a\u{4F60}b");
        TextBox::select(&text_box, 1, 1).expect("Select");
        commit(&root, "c");
        assert_eq!(TextBox::text(&text_box), "acb");
        undo(&text_box, "a\u{4F60}b");
        assert_eq!(selection(&text_box), (1, 1));
    }

    #[test]
    fn a_cancelled_composition_makes_no_step() {
        let (root, text_box) = focused("");
        compose(&root, "ni");
        send(&root, &InputEvent::new(InputKind::CompositionCancel, TS));
        assert_eq!(can(&text_box), (false, false));
        type_keys(&root, "one");
        undo(&text_box, "");
        compose(&root, "ni");
        send(&root, &InputEvent::new(InputKind::CompositionCancel, TS));
        assert_eq!(can(&text_box), (false, true));
        redo(&text_box, "one");
    }

    #[test]
    fn undo_ends_an_open_composition_and_undoes_the_step_before_it() {
        for typed in ["one", ""] {
            let (root, text_box) = focused("");
            type_keys(&root, if typed.is_empty() { "x" } else { typed });
            if typed.is_empty() {
                // A run that is typed and deleted again: the step changes nothing.
                tb_key(&root, TB_VK_BACK, 0);
            }
            compose(&root, "ni");
            watch_composition_ended(&text_box);
            undo(&text_box, "");
            assert_eq!(ENDED.take(), [(typed.len() as i32, 0)], "{typed:?}");
            assert_eq!(TextBox::composition_text(&text_box), "");
            assert_eq!(can(&text_box), (false, true));
            redo(&text_box, typed);
        }
    }

    #[test]
    fn undo_with_an_empty_history_leaves_the_composition_open() {
        let (root, text_box) = focused("");
        compose(&root, "ni");
        watch_composition_ended(&text_box);
        TextBox::undo(&text_box);
        assert_eq!(TextBox::composition_text(&text_box), "ni");
        assert!(ENDED.take().is_empty());
    }
}

// ---- the keys with Ctrl, Alt and Shift (261228-k81) ----

/// `TranslateEditKey` (winui@14364e6c KeyboardUtility.cpp:85-207) in the three text controls. No
/// upstream test covers these combinations.
mod edit_keys {
    use super::*;
    use uno_element::dropdowns::auto_suggest_box::AutoSuggestBox;
    use uno_element::dropdowns::combo_box::ComboBox;
    use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_MENU;
    use uno_host::input_event::UNO_INPUT_FLAG_KEY_MENU;
    use uno_meta::tables::{
        PROP_TEXTBOX_ACCEPTSRETURN, PROP_TEXTBOX_ISREADONLY, PROP_UIELEMENT_ACCESSKEY, TYPE_AUTOSUGGESTBOX, TYPE_COMBOBOX,
    };

    type Element = Strong<DependencyObject>;

    const CTRL: u32 = VIRTUAL_KEY_MODIFIER_CONTROL;
    const ALT: u32 = VIRTUAL_KEY_MODIFIER_MENU;
    const SHIFT: u32 = VIRTUAL_KEY_MODIFIER_SHIFT;
    const VK_DOWN: u32 = 40;
    const LETTERS: [u32; 4] = [TB_VK_A, TB_VK_C, TB_VK_X, TB_VK_V];

    /// A key down as the Win32 host sends it, with the menu flag while Alt is down. Returns
    /// whether it was handled.
    fn press(root: &support::TestRoot, key: u32, modifiers: u32) -> bool {
        let _ = tb_take_key_handled();
        let flags = if modifiers & ALT != 0 { UNO_INPUT_FLAG_KEY_MENU } else { 0 };
        let event = InputEvent::new(InputKind::KeyDown, TS).with_key(key, 0, 1).with_flags(flags);
        send(root, &event.with_modifiers(modifiers));
        tb_take_key_handled()
    }

    /// The character of a key, with the modifiers of the key.
    fn character(root: &support::TestRoot, text: &str, modifiers: u32) {
        send(root, &InputEvent::new(InputKind::Character, TS).with_text(text).with_modifiers(modifiers));
    }

    /// A focused TextBox with `text`, beside a button with the access key "ą".
    fn focused(text: &str) -> (support::TestRoot, Element) {
        let text_box = tb_create();
        let button = Button::create();
        button.set_value(PropertyIndex(PROP_UIELEMENT_ACCESSKEY), TbValue::Str("ą".into())).expect("AccessKey");
        let root = tb_tree_with(&[&button, &text_box]);
        TextBox::set_text(&text_box, text).expect("Text");
        tb_watch_key_handled(&text_box);
        tb_focus(&text_box);
        (root, text_box)
    }

    fn selection(text_box: &DependencyObject) -> (i32, i32) {
        (TextBox::selection_start(text_box), TextBox::selection_length(text_box))
    }

    /// AltGr is Ctrl+Alt. The Win32 host sends the right Alt of a layout with AltGr without a
    /// modifier, the left Alt and the browser with both.
    #[test]
    fn ctrl_with_alt_is_no_edit_key() {
        for modifiers in [CTRL | ALT, 0] {
            for key in LETTERS {
                for ((start, length), expected) in [((1, 0), "aąbc"), ((1, 2), "aą")] {
                    let name = format!("{key} with {modifiers}, {length} selected");
                    let (root, text_box) = focused("abc");
                    ts_seed_clipboard("clip");
                    TextBox::select(&text_box, start, length).expect("Select");
                    assert!(!press(&root, key, modifiers), "{name}");
                    assert_eq!(TextBox::text(&text_box), "abc", "{name}");
                    assert_eq!(selection(&text_box), (start, length), "{name}");
                    character(&root, "ą", modifiers);
                    assert_eq!(TextBox::text(&text_box), expected, "{name}");
                    assert_eq!(selection(&text_box), (2, 0), "{name}");
                    assert_eq!(ts_clipboard_text(), "clip", "{name}");
                }
            }
        }
    }

    #[test]
    fn ctrl_with_alt_does_not_move_the_caret_or_delete() {
        let keys = [
            TB_VK_LEFT, TB_VK_RIGHT, TB_VK_UP, VK_DOWN, TB_VK_HOME, TB_VK_END, TB_VK_BACK, TB_VK_DELETE, TB_VK_INSERT,
        ];
        for modifiers in [CTRL | ALT, CTRL | ALT | SHIFT] {
            for key in keys {
                let name = format!("{key} with {modifiers}");
                // A ScrollViewer around the box must not scroll (08-04).
                let handled = matches!(key, TB_VK_HOME | TB_VK_END);
                let (root, text_box) = focused("");
                tb_set_bool(&text_box, PROP_TEXTBOX_ACCEPTSRETURN, true);
                ts_seed_clipboard("clip");
                TextBox::set_text(&text_box, "one two\rthree four\rfive").expect("Text");
                for range in [(13, 0), (9, 3)] {
                    TextBox::select(&text_box, range.0, range.1).expect("Select");
                    assert_eq!(press(&root, key, modifiers), handled, "{name}");
                    assert_eq!(TextBox::text(&text_box), "one two\rthree four\rfive", "{name}");
                    assert_eq!(selection(&text_box), range, "{name}");
                    assert_eq!(ts_clipboard_text(), "clip", "{name}");
                }

                let (root, text_box) = focused("");
                tb_type(&root, "one");
                press(&root, key, modifiers);
                tb_type(&root, "two");
                assert_eq!(TextBox::text(&text_box), "onetwo", "{name}");
                TextBox::undo(&text_box);
                assert_eq!(TextBox::text(&text_box), "", "{name}: one undo step");
            }
        }
    }

    #[test]
    fn ctrl_with_shift_is_an_edit_key_only_for_paste_and_the_caret() {
        for key in [TB_VK_A, TB_VK_C, TB_VK_X, TB_VK_INSERT, TB_VK_BACK, TB_VK_DELETE] {
            let (root, text_box) = focused("one two three");
            ts_seed_clipboard("clip");
            for range in [(5, 0), (4, 3)] {
                TextBox::select(&text_box, range.0, range.1).expect("Select");
                assert!(!press(&root, key, CTRL | SHIFT), "{key}");
                assert_eq!(TextBox::text(&text_box), "one two three", "{key}");
                assert_eq!(selection(&text_box), range, "{key}");
                assert_eq!(ts_clipboard_text(), "clip", "{key}");
            }
        }
        let (root, text_box) = focused("one two three");
        TextBox::select(&text_box, 4, 3).expect("Select");
        press(&root, TB_VK_V, CTRL | SHIFT);
        assert_eq!(TextBox::text(&text_box), "one clip three");
        for (key, range) in [(TB_VK_LEFT, (4, 1)), (TB_VK_RIGHT, (5, 4)), (TB_VK_HOME, (0, 5)), (TB_VK_END, (5, 9))] {
            TextBox::select(&text_box, 5, 0).expect("Select");
            assert!(press(&root, key, CTRL | SHIFT), "{key}");
            assert_eq!(selection(&text_box), range, "{key}");
        }
    }

    #[test]
    fn shift_delete_cuts() {
        thread_local! {
            static CUTTING: Cell<u32> = const { Cell::new(0) };
        }
        extern "C" fn cutting(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
            CUTTING.with(|count| count.set(count.get() + 1));
        }
        let (root, text_box) = focused("");
        tb_type(&root, "one two");
        let event = EventIndex(EVENT_TEXTBOX_CUTTINGTOCLIPBOARD);
        UIElement::add_handler(&text_box, event, cutting, std::ptr::null_mut(), None, false);
        ts_seed_clipboard("clip");

        TextBox::select(&text_box, 1, 0).expect("Select");
        assert!(!press(&root, TB_VK_DELETE, SHIFT));
        assert_eq!(TextBox::text(&text_box), "one two", "nothing selected");
        assert_eq!(ts_clipboard_text(), "clip");

        CUTTING.set(0);
        TextBox::select(&text_box, 1, 3).expect("Select");
        assert!(!press(&root, TB_VK_DELETE, SHIFT), "not handled, like Ctrl+X");
        assert_eq!(TextBox::text(&text_box), "otwo");
        assert_eq!(ts_clipboard_text(), "ne ");
        assert_eq!(CUTTING.get(), 1);
        TextBox::undo(&text_box);
        assert_eq!(TextBox::text(&text_box), "one two");
        assert_eq!(selection(&text_box), (1, 3));

        tb_set_bool(&text_box, PROP_TEXTBOX_ISREADONLY, true);
        ts_seed_clipboard("clip");
        press(&root, TB_VK_DELETE, SHIFT);
        assert_eq!(TextBox::text(&text_box), "one two");
        assert_eq!(ts_clipboard_text(), "clip");
    }

    /// WinUI's table has no key with Alt; the port keeps them, like Uno.
    #[test]
    fn alt_without_ctrl_is_as_before() {
        let (root, text_box) = focused("one two");
        TextBox::select(&text_box, 7, 0).expect("Select");
        assert!(press(&root, TB_VK_LEFT, ALT));
        assert_eq!(selection(&text_box), (6, 0));
        assert!(press(&root, TB_VK_BACK, ALT));
        assert_eq!(TextBox::text(&text_box), "one to");
        for key in [18, 164, 165] {
            assert!(!press(&root, key, ALT), "{key}");
            assert_eq!(TextBox::text(&text_box), "one to", "{key}");
            assert_eq!(selection(&text_box), (5, 0), "{key}");
        }
    }

    /// Neither key is in WinUI's table; the port keeps them, like Uno.
    #[test]
    fn enter_up_and_down_work_with_ctrl() {
        let (root, text_box) = focused("");
        tb_set_bool(&text_box, PROP_TEXTBOX_ACCEPTSRETURN, true);
        for modifiers in [0, CTRL, SHIFT, CTRL | SHIFT, CTRL | ALT] {
            TextBox::set_text(&text_box, "ab").expect("Text");
            TextBox::select(&text_box, 1, 0).expect("Select");
            assert!(press(&root, TB_VK_RETURN, modifiers), "{modifiers}");
            assert_eq!(TextBox::text(&text_box), "a\rb", "{modifiers}");
        }
        TextBox::set_text(&text_box, "abc\rdef").expect("Text");
        root.layout().expect("layout");
        for modifiers in [0, CTRL] {
            TextBox::select(&text_box, 1, 0).expect("Select");
            assert!(press(&root, VK_DOWN, modifiers), "{modifiers}");
            assert_eq!(selection(&text_box), (5, 0), "{modifiers}");
            assert!(press(&root, TB_VK_UP, modifiers), "{modifiers}");
            assert_eq!(selection(&text_box), (1, 0), "{modifiers}");
        }
    }

    #[test]
    fn an_accelerator_on_ctrl_alt_a_fires_and_one_on_ctrl_a_does_not() {
        let text_box = tb_create();
        let button = Button::create();
        let accelerators = UIElement::keyboard_accelerators(&button);
        // The labels of `tb_on_accelerator`: "a" for Ctrl+A, "left" for Ctrl+Alt+A.
        for (label, modifiers) in [(1, CTRL), (2, CTRL | ALT)] {
            let accelerator = KeyboardAccelerator::create();
            KeyboardAccelerator::set_key(&accelerator, TB_VK_A).expect("key");
            KeyboardAccelerator::set_modifiers(&accelerator, modifiers).expect("modifiers");
            KeyboardAcceleratorCollection::add(&accelerators, &accelerator).expect("add");
            KeyboardAccelerator::add_invoked_handler(
                &accelerator,
                tb_on_accelerator,
                std::ptr::without_provenance_mut(label),
                None,
            );
        }
        let root = tb_tree_with(&[&button, &text_box]);
        TextBox::set_text(&text_box, "abc").expect("Text");
        tb_focus(&text_box);
        TB_ACCELERATORS.take();
        press(&root, TB_VK_A, CTRL | ALT);
        assert_eq!(TB_ACCELERATORS.take(), ["left"]);
        assert_eq!(selection(&text_box), (0, 0));
    }

    #[test]
    fn a_password_box_takes_the_same_keys() {
        for (modifiers, keys) in [
            (CTRL | ALT, &[TB_VK_A, TB_VK_C, TB_VK_X, TB_VK_V, TB_VK_LEFT, TB_VK_HOME, TB_VK_BACK, TB_VK_INSERT][..]),
            (CTRL | SHIFT, &[TB_VK_A, TB_VK_C, TB_VK_X, TB_VK_INSERT, TB_VK_BACK, TB_VK_DELETE][..]),
        ] {
            for &key in keys {
                let (root, password_box) = pb_tree();
                PasswordBox::set_password(&password_box, SECRET).expect("Password");
                tb_watch_key_handled(&password_box);
                assert!(UIElement::focus(&password_box, FocusState::Programmatic));
                ts_seed_clipboard("clip");
                for (range, expected) in [((7, 0), "hunter2ą"), ((6, 1), "hunterą")] {
                    PasswordBox::set_password(&password_box, SECRET).expect("Password");
                    PasswordBox::select(&password_box, range.0, range.1).expect("Select");
                    assert_eq!(press(&root, key, modifiers), key == TB_VK_HOME, "{key} with {modifiers}");
                    assert_eq!(PasswordBox::password(&password_box), SECRET, "{key} with {modifiers}");
                    character(&root, "ą", modifiers);
                    assert_eq!(PasswordBox::password(&password_box), expected, "{key} with {modifiers}");
                }
                assert_eq!(ts_clipboard_text(), "clip", "{key} with {modifiers}");
            }
        }
        let (root, password_box) = pb_tree();
        assert!(UIElement::focus(&password_box, FocusState::Programmatic));
        press(&root, TB_VK_V, CTRL | SHIFT);
        assert_eq!(PasswordBox::password(&password_box), "clip");
    }

    #[test]
    fn a_text_block_takes_the_same_keys() {
        let block = ts_selectable("Hello world");
        let root = ts_load(&block);
        let size = UIElement::render_size(&block);
        tb_watch_key_handled(&block);
        ts_click(&root, f64::from(size.width / 2.0), f64::from(size.height / 2.0), TS);
        support::drain_posted_work();
        ts_seed_clipboard("clip");
        for modifiers in [CTRL | ALT, CTRL | SHIFT] {
            text_selection::select(&block, 0, 0);
            assert!(!press(&root, TB_VK_A, modifiers), "{modifiers}");
            assert_eq!(text_selection::selected_text(&block), "", "{modifiers}");
            text_selection::select(&block, 0, 5);
            for key in [TB_VK_C, TB_VK_INSERT] {
                assert!(!press(&root, key, modifiers), "{key} with {modifiers}");
                assert_eq!(ts_clipboard_text(), "clip", "{key} with {modifiers}");
            }
        }
        assert!(press(&root, TB_VK_INSERT, CTRL));
        assert_eq!(ts_clipboard_text(), "Hello");
    }

    /// The text box inside a NumberBox, an AutoSuggestBox and an editable ComboBox.
    #[test]
    fn ctrl_with_alt_is_no_edit_key_inside_other_controls() {
        fn part_template(name: &'static str) -> TemplateFactory {
            let template: fn(&mut TemplateContext) -> Element = match name {
                "TextBox" => |cx| part(cx, "TextBox"),
                _ => |cx| part(cx, "EditableText"),
            };
            TemplateFactory::new(template)
        }
        fn part(cx: &mut TemplateContext, name: &str) -> Element {
            let root = Grid::create();
            let text_box = tb_create();
            cx.register_name(name, &text_box).expect("part");
            support::append_child(&root, &text_box);
            root
        }
        let suggest = AutoSuggestBox::create();
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_AUTOSUGGESTBOX), part_template("TextBox"));
        Control::set_template(&suggest, Some(&template)).expect("Template");
        let combo = ComboBox::create();
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_COMBOBOX), part_template("EditableText"));
        Control::set_template(&combo, Some(&template)).expect("Template");
        ComboBox::set_is_editable(&combo, true).expect("IsEditable");

        for (control, name) in [(nb_create(), "InputBox"), (suggest, "TextBox"), (combo, "EditableText")] {
            let root = tb_tree_with(&[&control]);
            let text_box = nb_part(&control, name);
            tb_watch_key_handled(&text_box);
            tb_focus(&text_box);
            TextBox::set_text(&text_box, "123").expect("Text");
            TextBox::select(&text_box, 1, 0).expect("Select");
            assert!(!press(&root, TB_VK_A, CTRL | ALT), "{name}");
            assert_eq!(selection(&text_box), (1, 0), "{name}");
            character(&root, "ą", CTRL | ALT);
            assert_eq!(TextBox::text(&text_box), "1ą23", "{name}");
        }
    }
}

// =============================================================================================
// 14-01: the caret for the input method, and the drawn one, after the layout of a frame
// =============================================================================================

/// The step of `prepare_frame` (`text_input::update_caret`). Every test compares what the host got
/// after ONE frame with no dispatcher pass between the edit and the frame.
mod frame_caret {
    use super::*;
    use uno_meta::tables::{
        EVENT_FRAMEWORKELEMENT_SIZECHANGED, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH,
    };

    const TB_VK_DOWN: u32 = 40;

    fn frame(root: &support::TestRoot) {
        prepare_frame(&root.content_root(), 0).expect("frame");
    }

    /// The only call since the last look.
    fn sent() -> ImeCall {
        let calls = take_ime_calls();
        assert_eq!(calls.len(), 1, "one call for the frame: {calls:?}");
        calls[0]
    }

    /// The state that the host has after a frame. A place that did not change is not sent again, for
    /// example the one of a caret at the edge of a view that scrolls under it.
    fn update(host: &mut ImeCall) -> ImeCall {
        *host = take_ime_calls().last().copied().unwrap_or(*host);
        *host
    }

    fn client_rect(element: &DependencyObject) -> RectF {
        let client = uno_element::client_of(element).expect("client");
        (client.caret_rect)(client.ctx)
    }

    fn assert_is(call: ImeCall, rect: RectF) {
        assert!(call.enabled && call.window == 7, "{call:?}");
        assert_eq!(
            (call.caret_x, call.caret_y, call.caret_width, call.caret_height),
            (rect.x.into(), rect.y.into(), rect.width.into(), rect.height.into())
        );
    }

    /// Whether the call lies inside the arranged `element`.
    fn inside(call: ImeCall, element: &Strong<DependencyObject>) -> bool {
        let origin = UIElement::transform_to_visual(element, None);
        let size = UIElement::render_size(element);
        // Layout rounding moves a scrolled text by up to half a pixel.
        let (x, y) = (call.caret_x - origin.offset_x, call.caret_y - origin.offset_y);
        x >= -0.5
            && y >= -0.5
            && x + call.caret_width <= f64::from(size.width) + 0.5
            && y + call.caret_height <= f64::from(size.height) + 0.5
    }

    /// A focused empty TextBox 40 below the top of the window, after its first frame.
    fn focused_box() -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
        install_recording_services();
        let spacer = Grid::create();
        support::set_f64(&spacer, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
        let text_box = tb_create();
        let root = tb_tree_with(&[&spacer, &text_box]);
        root.content_root().set_host_window(7);
        tb_focus(&text_box);
        frame(&root);
        (root, text_box, spacer)
    }

    #[test]
    fn an_empty_box_has_a_caret() {
        let (_root, text_box, _) = focused_box();
        let call = *take_ime_calls().last().expect("focus turns the IME on");
        assert!(call.caret_height > 10.0 && inside(call, &text_box), "{call:?}");
        assert_is(call, client_rect(&text_box));
        uno_host::services::uninstall();
    }

    #[test]
    fn the_first_letter_sends_the_place_behind_it() {
        let (root, text_box, _) = focused_box();
        let empty = client_rect(&text_box);
        let _ = take_ime_calls();
        tb_type(&root, "a");
        frame(&root);
        let call = *take_ime_calls().last().expect("the caret moved");
        assert_is(call, client_rect(&text_box));
        assert!(call.caret_x > f64::from(empty.x) + 4.0, "behind the letter: {call:?}, empty {empty:?}");
        assert!(inside(call, &text_box), "{call:?}");
        uno_host::services::uninstall();
    }

    #[test]
    fn a_frame_sends_a_changed_place_once() {
        let (root, text_box, _) = focused_box();
        frame(&root);
        let _ = take_ime_calls();
        frame(&root);
        assert_eq!(take_ime_calls(), [], "nothing changed");
        tb_type(&root, "a");
        tb_type(&root, "b");
        assert_eq!(take_ime_calls(), [], "an edit alone sends nothing");
        frame(&root);
        assert_is(sent(), client_rect(&text_box));
        // The step asks for no frame of its own: the page is at rest.
        frame(&root);
        let status = uno_element::frame_status(&root.content_root(), 0);
        assert_eq!((status.again, take_ime_calls().len()), (false, 0));
        uno_host::services::uninstall();
    }

    #[test]
    fn a_moved_or_scrolled_box_sends_its_new_place() {
        let (root, text_box, spacer) = focused_box();
        let before = client_rect(&text_box);
        let _ = take_ime_calls();
        support::set_f64(&spacer, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
        frame(&root);
        let call = sent();
        assert_eq!(call.caret_y, f64::from(before.y) + 20.0);
        assert_is(call, client_rect(&text_box));

        // An outer ScrollViewer scrolls.
        let page = StackPanel::create();
        let text_box = tb_create();
        let tall = Grid::create();
        support::set_f64(&tall, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
        support::append_child(&page, &text_box);
        support::append_child(&page, &tall);
        let viewer = ts_scroll_viewer(&page, 200.0, 100.0);
        let root = tb_tree_with(&[&viewer]);
        root.content_root().set_host_window(7);
        tb_focus(&text_box);
        frame(&root);
        let before = client_rect(&text_box);
        let _ = take_ime_calls();
        ScrollViewer::change_view_with_animation(&viewer, None, Some(8.0), None, true).expect("scroll");
        frame(&root);
        assert_eq!(sent().caret_y, f64::from(before.y) - 8.0);
        uno_host::services::uninstall();
    }

    #[test]
    fn the_arrow_keys_send_the_new_place() {
        let (root, text_box, _) = focused_box();
        tb_type(&root, "abc");
        frame(&root);
        let end = take_ime_calls().last().expect("typed").caret_x;
        tb_key(&root, TB_VK_LEFT, 0);
        frame(&root);
        let left = sent();
        assert!(left.caret_x < end);
        assert_is(left, client_rect(&text_box));
        tb_key(&root, TB_VK_HOME, 0);
        frame(&root);
        assert!(sent().caret_x < left.caret_x);
        uno_host::services::uninstall();
    }

    /// D-10: the caret of the core stays at the start of the composition while it goes on.
    #[test]
    fn a_composition_keeps_the_place_where_it_began() {
        let (root, text_box, _) = focused_box();
        tb_type(&root, "ab");
        frame(&root);
        let start = *take_ime_calls().last().expect("typed");
        send(&root, &InputEvent::new(InputKind::CompositionStart, TS));
        for text in ["k", "ka", "kana"] {
            send(&root, &composition(InputKind::CompositionUpdate, text, text.len() as u32, 0));
            frame(&root);
            assert_eq!(TextBox::editor_text(&text_box), Some(format!("ab{text}")));
            assert_eq!(take_ime_calls(), [], "the place did not move with {text}");
        }
        assert_is(start, client_rect(&text_box));
        send(&root, &composition(InputKind::CompositionCommit, "kana", 0, 0));
        frame(&root);
        assert!(sent().caret_x > start.caret_x + 10.0, "behind the committed text");
        uno_host::services::uninstall();
    }

    /// Windows turns the place into pixels when it gets it, so another scale is another state.
    #[test]
    fn another_scale_sends_the_same_place_again() {
        let (root, text_box, _) = focused_box();
        frame(&root);
        let _ = take_ime_calls();
        root.content_root().set_rasterization_scale(1.5);
        frame(&root);
        assert_is(sent(), client_rect(&text_box));
        uno_host::services::uninstall();
    }

    /// A box 150 wide and 48 high whose text scrolls.
    fn narrow_box() -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>, ImeCall) {
        install_recording_services();
        let (root, field, viewer) = editor_pointer::load("", false);
        root.content_root().set_host_window(7);
        tb_focus(&field);
        frame(&root);
        let host = *take_ime_calls().last().expect("focus turns the IME on");
        (root, field, viewer, host)
    }

    #[test]
    fn the_caret_stays_in_view_while_a_person_types() {
        let (root, field, viewer, mut host) = narrow_box();
        for n in 0..60 {
            tb_type(&root, ["m", "i", "w"][n % 3]);
            frame(&root);
            let call = update(&mut host);
            assert_is(call, client_rect(&field));
            assert!(inside(call, &viewer), "letter {n}: {call:?}");
        }
        assert!(ScrollViewer::horizontal_offset(&viewer) > 0.0);
        // The caret is still in view after it blinked off and on.
        for now in [530_000_000, 1_060_000_000] {
            root.pump_at(now);
            frame(&root);
        }
        assert!(TextBox::caret_visible(&field));
        assert_eq!(take_ime_calls(), [], "a blink moves nothing");
        tb_key(&root, TB_VK_HOME, 0);
        frame(&root);
        assert_eq!(ScrollViewer::horizontal_offset(&viewer), 0.0);
        assert!(inside(sent(), &viewer));
        uno_host::services::uninstall();
    }

    #[test]
    fn the_caret_stays_in_view_while_a_person_types_lines() {
        let (root, field, viewer, mut host) = narrow_box();
        for n in 0..10 {
            tb_type(&root, "a");
            frame(&root);
            let letter = update(&mut host);
            tb_key(&root, TB_VK_RETURN, 0);
            frame(&root);
            let line = update(&mut host);
            assert_is(line, client_rect(&field));
            assert!(inside(letter, &viewer) && inside(line, &viewer), "line {n}: {letter:?} {line:?}");
            assert!(line.caret_x < letter.caret_x, "a new line begins at its left edge");
        }
        assert!(ScrollViewer::vertical_offset(&viewer) > 0.0);
        tb_key(&root, TB_VK_HOME, VIRTUAL_KEY_MODIFIER_CONTROL);
        frame(&root);
        assert_eq!(ScrollViewer::vertical_offset(&viewer), 0.0);
        uno_host::services::uninstall();
    }

    /// The caret of a right-aligned text stands at the edge of the box. It must not push the edge
    /// away, frame after frame.
    #[test]
    fn a_right_aligned_caret_stays_inside_and_at_rest() {
        let (root, field, viewer, mut host) = narrow_box();
        support::set_enum(&field, uno_meta::tables::PROP_TEXTBOX_TEXTALIGNMENT, 2);
        for text in ["", "a"] {
            if !text.is_empty() {
                tb_type(&root, text);
            }
            frame(&root);
            let call = update(&mut host);
            assert!(inside(call, &viewer) && call.caret_x > 140.0, "{text:?}: {call:?}");
            for _ in 0..3 {
                frame(&root);
            }
            assert_eq!(take_ime_calls(), [], "{text:?}");
            assert_eq!(ScrollViewer::horizontal_offset(&viewer), 0.0);
        }
        // A narrower box takes the caret with it.
        support::set_f64(&viewer, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
        frame(&root);
        frame(&root);
        let call = update(&mut host);
        assert!(inside(call, &viewer), "{call:?}");
        uno_host::services::uninstall();
    }

    #[test]
    fn a_view_that_a_person_scrolled_stays() {
        let (root, field, viewer, _) = narrow_box();
        TextBox::set_text(&field, &"line\r".repeat(12)).expect("Text");
        TextBox::select(&field, 60, 0).expect("Select");
        frame(&root);
        let end = *take_ime_calls().last().expect("the caret moved");
        assert!(inside(end, &viewer), "{end:?}");
        let offset = ScrollViewer::vertical_offset(&viewer);
        assert!(offset > 100.0);
        let wheel = InputEvent::new(InputKind::PointerWheel, TS)
            .with_pointer(1, TsDevice::Mouse, 20.0, 20.0)
            .with_wheel_delta(120);
        send(&root, &wheel);
        for step in 1..60 {
            root.pump_at(step * 16_000_000);
            prepare_frame(&root.content_root(), step * 16_000_000).expect("frame");
        }
        let scrolled = ScrollViewer::vertical_offset(&viewer);
        assert!(scrolled < offset - 5.0, "{offset} -> {scrolled}");
        let call = *take_ime_calls().last().expect("the caret moved with the view");
        assert_is(call, client_rect(&field));
        assert!((call.caret_y - (end.caret_y + offset - scrolled)).abs() < 1.0, "{end:?} {call:?}");
        uno_host::services::uninstall();
    }

    /// The pointer keeps its own end of the selection in view (`PointerEditor::follow`).
    #[test]
    fn a_drag_past_the_edge_does_not_jump_back() {
        let (root, field, viewer, _) = narrow_box();
        TextBox::set_text(&field, &"abcdef ".repeat(12)).expect("Text");
        frame(&root);
        let y = f64::from(client_rect(&field).y) + 8.0;
        send(&root, &ts_mouse(InputKind::PointerDown, 10.0, y, TS));
        frame(&root);
        for step in 1..4 {
            send(&root, &ts_mouse(InputKind::PointerMove, 400.0, y, TS + step * TS_MS));
            frame(&root);
            assert!(ScrollViewer::horizontal_offset(&viewer) > 100.0, "step {step}");
        }
        send(&root, &ts_mouse(InputKind::PointerUp, 400.0, y, TS + 9 * TS_MS));
        frame(&root);
        assert!(ScrollViewer::horizontal_offset(&viewer) > 100.0);
        uno_host::services::uninstall();
    }

    /// The arrow keys and the pointer reach the empty line behind a last line break.
    #[test]
    fn the_empty_last_line_is_a_line() {
        let (root, field, ..) = narrow_box();
        tb_type(&root, "ab");
        tb_key(&root, TB_VK_RETURN, 0);
        frame(&root);
        let caret = || TextBox::selection_start(&field);
        assert_eq!(caret(), 3);
        let last = client_rect(&field);
        tb_key(&root, TB_VK_UP, 0);
        assert_eq!(caret(), 0);
        frame(&root);
        tb_key(&root, TB_VK_DOWN, 0);
        assert_eq!(caret(), 3);
        TextBox::select(&field, 0, 0).expect("Select");
        frame(&root);
        ts_click(&root, 60.0, f64::from(last.y + last.height / 2.0), TS);
        assert_eq!(caret(), 3);
        uno_host::services::uninstall();
    }

    thread_local! {
        static NEXT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    }

    /// The layout for the caret runs handlers of the app. One of them moves the focus: the host
    /// gets the place of the element that has the focus then.
    #[test]
    fn a_handler_of_the_caret_layout_can_move_the_focus() {
        extern "C" fn focus_next(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
            if let Some(next) = NEXT.take() {
                assert!(UIElement::focus(&next, FocusState::Programmatic));
            }
        }
        install_recording_services();
        let (first, second) = (tb_create(), tb_create());
        let root = tb_tree_with(&[&first, &second]);
        root.content_root().set_host_window(7);
        tb_focus(&first);
        frame(&root);
        UIElement::add_handler(
            &caret_of(&first),
            EventIndex(EVENT_FRAMEWORKELEMENT_SIZECHANGED),
            focus_next,
            std::ptr::null_mut(),
            None,
            false,
        );
        NEXT.set(Some(second.clone()));
        let _ = take_ime_calls();
        let before = uno_text::text_scale_factor();
        uno_text::set_text_scale_factor(1.5);
        frame(&root);
        uno_text::set_text_scale_factor(before);
        assert!(NEXT.take().is_none(), "the caret grew in the layout of the step");
        assert_is(*take_ime_calls().last().expect("focus"), client_rect(&second));
        uno_host::services::uninstall();
    }

    /// The caret element: the second child of the panel in `ContentElement`.
    fn caret_of(field: &DependencyObject) -> Strong<DependencyObject> {
        part_of(field, 1)
    }

    fn part_of(field: &DependencyObject, index: u32) -> Strong<DependencyObject> {
        let content = Control::get_template_child(field, "ContentElement").expect("ContentElement");
        let content_property = if content.type_index() == TypeIndex(uno_meta::tables::TYPE_SCROLLVIEWER) {
            uno_meta::tables::PROP_CONTENTCONTROL_CONTENT
        } else {
            uno_meta::tables::PROP_CONTENTPRESENTER_CONTENT
        };
        let TbValue::Object(panel) = content.get_value(PropertyIndex(content_property)) else {
            panic!("no text view");
        };
        match UIElementCollection::get_at(&Panel::children(&panel).expect("children"), index) {
            Ok(TbValue::Object(part)) => part,
            other => panic!("no part {index}: {other:?}"),
        }
    }
    /// The TextBlock that shows the text: the first child of the panel in `ContentElement`.
    fn display_of(field: &DependencyObject) -> Strong<DependencyObject> {
        part_of(field, 0)
    }

    /// Restores the text scale of the thread when a test ends.
    struct ScaleGuard(f32);

    impl Drop for ScaleGuard {
        fn drop(&mut self) {
            uno_text::set_text_scale_factor(self.0);
        }
    }

    fn top(element: &Strong<DependencyObject>) -> f64 {
        UIElement::transform_to_visual(element, None).offset_y
    }

    /// D-02. The expected height is the hundredth part of a TextBlock with a hundred lines, so that the
    /// rounding of its size does not matter.
    #[test]
    fn the_caret_is_as_tall_as_the_text_at_each_text_scale() {
        install_recording_services();
        let _guard = ScaleGuard(uno_text::text_scale_factor());
        let (text_box, password_box, twin) = (tb_create(), pb_create(), TextBlock::create());
        // The default font of the tests has no U+25CF: its line would have the height of another font.
        PasswordBox::set_password_char(&password_box, "*").expect("PasswordChar");
        TextBlock::set_text(&twin, TbValue::Str("a\n".repeat(99).into())).expect("Text");
        let root = tb_tree_with(&[&text_box, &password_box, &twin]);
        for scale in [1.0, 1.5, 2.25] {
            uno_text::set_text_scale_factor(scale);
            for field in [&text_box, &password_box] {
                tb_focus(field);
                frame(&root);
                for text in ["", "a"] {
                    if !text.is_empty() {
                        tb_type(&root, text);
                        frame(&root);
                    }
                    let caret = caret_of(field);
                    let line = f64::from(UIElement::render_size(&twin).height) / 100.0;
                    let TbValue::F64(height) = caret.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT)) else {
                        panic!("no height");
                    };
                    let what = format!("{:?} with {text:?} at {scale}", field.type_index());
                    assert!((height - line).abs() < 0.02, "{what}: {height} for a line of {line}");
                    assert_eq!(top(&caret), top(&display_of(field)), "{what}: on the line of the text");
                }
                tb_key(&root, TB_VK_BACK, 0);
            }
        }
        uno_host::services::uninstall();
    }

    #[test]
    fn enter_takes_the_caret_to_the_next_line_in_one_frame() {
        let (root, text_box, _) = focused_box();
        tb_set_bool(&text_box, uno_meta::tables::PROP_TEXTBOX_ACCEPTSRETURN, true);
        tb_type(&root, "a");
        frame(&root);
        let (caret, first) = (caret_of(&text_box), top(&caret_of(&text_box)));
        let line = f64::from(UIElement::render_size(&caret).height);
        tb_key(&root, TB_VK_RETURN, 0);
        frame(&root);
        assert!((top(&caret) - first - line).abs() < 0.01, "{first} -> {}, a line is {line}", top(&caret));
        uno_host::services::uninstall();
    }

    /// T-05-33: the host hears neither "on" nor where the caret of a password is.
    #[test]
    fn a_password_box_only_ever_sends_off() {
        install_recording_services();
        let _guard = ScaleGuard(uno_text::text_scale_factor());
        let (root, field, viewer) = editor_pointer::load_password();
        root.content_root().set_host_window(7);
        tb_focus(&field);
        frame(&root);
        for n in 0..60 {
            tb_type(&root, "m");
            frame(&root);
            let (caret, view) = (UIElement::transform_to_visual(&caret_of(&field), Some(&viewer)).offset_x, 150.0);
            assert!((0.0..=view - 1.0).contains(&caret), "letter {n}: the caret is at {caret}");
        }
        assert!(ScrollViewer::horizontal_offset(&viewer) > 0.0);
        tb_key(&root, TB_VK_HOME, 0);
        frame(&root);
        assert_eq!(ScrollViewer::horizontal_offset(&viewer), 0.0);
        uno_text::set_text_scale_factor(2.25);
        frame(&root);
        root.content_root().set_rasterization_scale(1.5);
        frame(&root);
        let calls = take_ime_calls();
        assert!(!calls.is_empty(), "the focus turned the IME off");
        for call in calls {
            assert!(!call.enabled, "{call:?}");
            assert_eq!((call.caret_x, call.caret_y, call.caret_width, call.caret_height), (0.0, 0.0, 0.0, 0.0));
        }
        uno_host::services::uninstall();
    }

    /// Uno Given_TextBox.skia.cs:10847. The port gives a host the rectangle of the caret and not the
    /// text and the selection: that contract belongs to phase 17 (D-06). The text is
    /// right-aligned here, so that each of the three changes moves the caret.
    #[test]
    fn when_ime_text_selection_and_layout_changes_update_session() {
        install_recording_services();
        let sut = tb_create();
        support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
        support::set_enum(&sut, uno_meta::tables::PROP_TEXTBOX_TEXTALIGNMENT, 2);
        let root = tb_tree_with(&[&sut]);
        root.content_root().set_host_window(7);
        tb_focus(&sut);
        frame(&root);
        let _ = take_ime_calls();

        TextBox::set_text(&sut, "abcd").expect("Text");
        frame(&root);
        assert_is(sent(), client_rect(&sut));
        TextBox::select(&sut, 1, 2).expect("Select");
        frame(&root);
        assert_is(sent(), client_rect(&sut));
        support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 220.0);
        frame(&root);
        assert_is(sent(), client_rect(&sut));
        uno_host::services::uninstall();
    }
}

// ---- line breaks and MaxLength of inserted text (14-04, CO-03 and CO-04) ----

mod inserted_text {
    use super::*;
    use uno_element::text_editing::MAX_PASTE_UTF16;
    use uno_element::text_editing::text_box::TextBoxBeforeTextChangingEventArgs;
    use uno_meta::tables::{
        EVENT_TEXTBOX_SELECTIONCHANGED, EVENT_TEXTBOX_TEXTCHANGED, PROP_TEXTBOX_ACCEPTSRETURN, PROP_TEXTBOX_MAXLENGTH,
        PROP_TEXTBOX_SELECTEDTEXT, PROP_TEXTBOX_SELECTIONLENGTH, PROP_TEXTBOX_SELECTIONSTART,
    };

    type Element = Strong<DependencyObject>;

    /// A focused TextBox with `text` and the selection `(start, length)`.
    fn focused(accepts_return: bool, text: &str, (start, length): (i32, i32)) -> (support::TestRoot, Element) {
        let (root, text_box) = tb_tree();
        tb_set_bool(&text_box, PROP_TEXTBOX_ACCEPTSRETURN, accepts_return);
        TextBox::set_text(&text_box, text).expect("Text");
        tb_focus(&text_box);
        TextBox::select(&text_box, start, length).expect("Select");
        (root, text_box)
    }

    fn set_max_length(text_box: &Element, max: i32) {
        text_box.set_value(PropertyIndex(PROP_TEXTBOX_MAXLENGTH), TbValue::I32(max)).expect("MaxLength");
    }

    /// The text and the start and length of the selection. The display shows the same text.
    #[track_caller]
    fn state(text_box: &Element) -> (String, i32, i32) {
        let text = TextBox::text(text_box);
        assert_eq!(TextBox::editor_text(text_box).as_deref(), Some(text.as_str()), "the display");
        (text, TextBox::selection_start(text_box), TextBox::selection_length(text_box))
    }

    #[track_caller]
    fn assert_state(text_box: &Element, text: &str, start: i32, length: i32) {
        assert_eq!(state(text_box), (text.to_owned(), start, length));
    }

    fn paste(text_box: &Element, text: &str) {
        ts_seed_clipboard(text);
        TextBox::paste_from_clipboard(text_box);
    }

    #[test]
    fn the_caret_stands_behind_pasted_lines() {
        for lines in ["a\r\nb\r\nc", "a\nb\nc", "a\rb\rc"] {
            let (root, text_box) = focused(true, "tail", (0, 0));
            paste(&text_box, lines);
            assert_state(&text_box, "a\rb\rctail", 5, 0);
            tb_type(&root, "x");
            assert_state(&text_box, "a\rb\rcxtail", 6, 0);

            let (_root, text_box) = focused(true, "one two", (0, 3));
            paste(&text_box, lines);
            assert_state(&text_box, "a\rb\rc two", 5, 0);
        }
    }

    #[test]
    fn undo_and_redo_keep_the_place_of_pasted_lines() {
        let (_root, text_box) = focused(true, "one tail", (0, 4));
        paste(&text_box, "a\r\nb\r\nc");
        TextBox::undo(&text_box);
        assert_state(&text_box, "one tail", 0, 4);
        TextBox::redo(&text_box);
        assert_state(&text_box, "a\rb\rctail", 5, 0);
    }

    /// Windows' RichEdit control does the same (tracking/deviations/14-04-inserted-text.md).
    #[test]
    fn pasted_lines_keep_the_text_behind_the_caret_of_a_single_line_box() {
        for (lines, text, caret) in [("a\nb", "atail", 1), ("a\r\nb", "atail", 1), ("\nb", "tail", 0)] {
            let (_root, text_box) = focused(false, "tail", (0, 0));
            paste(&text_box, lines);
            assert_state(&text_box, text, caret, 0);
        }
        let password_box = pb_create();
        let _root = tb_tree_with(&[&password_box]);
        PasswordBox::set_password(&password_box, "tail").expect("Password");
        ts_seed_clipboard("a\nb");
        PasswordBox::paste_from_clipboard(&password_box);
        assert_eq!(PasswordBox::password(&password_box), "atail");
    }

    #[test]
    fn max_length_counts_the_characters_that_stay() {
        let (_root, text_box) = focused(true, "tail", (0, 0));
        set_max_length(&text_box, 8);
        paste(&text_box, "a\r\nb\r\nc");
        assert_state(&text_box, "a\rb\rtail", 4, 0);

        // An emoji does not fit into the one place that is left.
        let (_root, text_box) = focused(true, "tail", (0, 0));
        set_max_length(&text_box, 7);
        paste(&text_box, "a\r\n\u{1F600}b");
        assert_state(&text_box, "a\rtail", 2, 0);
    }

    /// Uno cuts the text when `AcceptsReturn` goes off (TextBoxCore.cs:856-868), so no paste meets
    /// a second line in such a box.
    #[test]
    fn a_box_that_no_longer_accepts_return_keeps_its_first_line() {
        let (root, text_box) = focused(true, "one\rtwo", (0, 0));
        tb_set_bool(&text_box, PROP_TEXTBOX_ACCEPTSRETURN, false);
        assert_state(&text_box, "one", 0, 0);
        paste(&text_box, "a\nb");
        assert_state(&text_box, "aone", 1, 0);
        tb_type(&root, "x");
        assert_state(&text_box, "axone", 2, 0);
    }

    #[test]
    fn text_in_the_box_is_not_normalized_again() {
        let mut model = TextEditModel::new();
        model.set_text("one\rtwo", true, 0);
        assert!(model.insert_str("a\nb", false, 0));
        assert_eq!((model.text(), model.selection_start()), ("aone\rtwo", 1));
    }

    #[test]
    fn a_very_long_paste_is_cut_at_a_whole_character_and_line_break() {
        let cap = MAX_PASTE_UTF16;
        // The cut falls behind a line break, between CR and LF, and inside an emoji.
        for (first, repeated, inserted) in [
            ("", "\r\n", cap / 2),
            ("a", "\r\n", cap / 2),
            ("a", "\u{1F600}", cap - 1),
        ] {
            let mut model = TextEditModel::new();
            model.set_text("tail", true, 0);
            let text = first.to_owned() + &repeated.repeat(600_000);
            assert!(text.encode_utf16().count() >= 1_200_000);
            assert!(model.insert_str(&text, true, 0));
            assert_eq!(model.selection_start() as usize, inserted, "{first:?} {repeated:?}");
            assert_eq!(model.len_utf16() as usize, inserted + 4);
            assert!(model.text().ends_with("tail") && !model.text().contains(['\n', '\u{FFFD}']));
        }
    }

    /// Uno Given_TextBox.skia.cs:10081.
    #[test]
    fn when_max_line_paste() {
        let (_root, text_box) = focused(false, "0123456789", (4, 2));
        set_max_length(&text_box, 10);
        paste(&text_box, "abcdefgh");
        assert_state(&text_box, "0123ab6789", 6, 0);
    }

    // ---- SelectedText (CO-04) ----

    fn set_selected_text(text_box: &Element, text: &str) {
        TextBox::set_selected_text(text_box, text).expect("SelectedText");
    }

    /// `SelectedText`, `SelectionStart` and `SelectionLength` as an app reads them.
    fn properties(text_box: &DependencyObject) -> Selection {
        let read = |property| text_box.get_value(PropertyIndex(property));
        match (read(PROP_TEXTBOX_SELECTEDTEXT), read(PROP_TEXTBOX_SELECTIONSTART), read(PROP_TEXTBOX_SELECTIONLENGTH)) {
            (TbValue::Str(text), TbValue::I32(start), TbValue::I32(length)) => (text.to_string(), start, length),
            other => panic!("{other:?}"),
        }
    }

    #[track_caller]
    fn assert_selected(text_box: &Element, text: &str, start: i32, selected: &str) {
        assert_state(text_box, text, start, selected.encode_utf16().count() as i32);
        assert_eq!(TextBox::selected_text(text_box), selected);
        assert_eq!(properties(text_box), (selected.to_owned(), start, selected.encode_utf16().count() as i32));
    }

    #[test]
    fn selected_text_leaves_the_new_text_selected() {
        let (root, text_box) = focused(false, "one two", (4, 3));
        set_selected_text(&text_box, "three");
        assert_selected(&text_box, "one three", 4, "three");
        TextBox::undo(&text_box);
        assert_selected(&text_box, "one two", 4, "two");
        TextBox::redo(&text_box);
        assert_selected(&text_box, "one three", 4, "three");
        tb_type(&root, "x");
        assert_selected(&text_box, "one x", 5, "");

        TextBox::select(&text_box, 0, 3).expect("Select");
        set_selected_text(&text_box, "");
        assert_selected(&text_box, " x", 0, "");
    }

    #[test]
    fn selected_text_selects_what_is_in_the_box() {
        let (_root, text_box) = focused(true, "one two", (0, 3));
        set_selected_text(&text_box, "a\r\nb\n");
        assert_selected(&text_box, "a\rb\r two", 0, "a\rb\r");

        let (_root, text_box) = focused(false, "one two", (0, 3));
        set_selected_text(&text_box, "a\nb");
        assert_selected(&text_box, "a two", 0, "a");

        let (_root, text_box) = focused(false, "one two", (4, 3));
        set_max_length(&text_box, 7);
        set_selected_text(&text_box, "12\u{1F600}");
        assert_selected(&text_box, "one 12", 4, "12");

        // A MaxLength that was set later cuts the text in front of the selection.
        let (_root, text_box) = focused(false, "one two", (5, 1));
        set_max_length(&text_box, 3);
        set_selected_text(&text_box, "x");
        assert_selected(&text_box, "one", 3, "");
    }

    /// The property shows the selection of the box, also when nothing or the same text went in.
    #[test]
    fn selected_text_that_changes_nothing_reads_the_selection() {
        let (_root, text_box) = focused(false, "one two", (4, 3));
        set_selected_text(&text_box, "two");
        assert_selected(&text_box, "one two", 4, "two");
        assert!(!TextBox::can_undo(&text_box), "the same text makes no step");
        set_selected_text(&text_box, "two\nthree");
        assert_selected(&text_box, "one two", 4, "two");
        assert!(!TextBox::can_undo(&text_box), "the same text makes no step");

        TextBox::select(&text_box, 3, 0).expect("Select");
        set_selected_text(&text_box, "\n");
        assert_selected(&text_box, "one two", 3, "");
        set_max_length(&text_box, 7);
        set_selected_text(&text_box, "x");
        assert_selected(&text_box, "one two", 3, "");

        extern "C" fn refuse(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
            args.payload_mut::<TextBoxBeforeTextChangingEventArgs>().expect("payload").set_cancel(true);
        }
        let event = EventIndex(EVENT_TEXTBOX_BEFORETEXTCHANGING);
        TextBox::select(&text_box, 4, 3).expect("Select");
        UIElement::add_handler(&text_box, event, refuse, std::ptr::null_mut(), None, false);
        set_selected_text(&text_box, "x");
        assert_selected(&text_box, "one two", 4, "two");
    }

    type Selection = (String, i32, i32);

    thread_local! {
        static SEEN: RefCell<Vec<(String, Selection)>> = const { RefCell::new(Vec::new()) };
    }

    #[test]
    fn handlers_see_the_selection_of_selected_text() {
        extern "C" fn see(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
            SEEN.with(|seen| seen.borrow_mut().push((TextBox::text(sender), properties(sender))));
        }
        let (_root, text_box) = focused(false, "one two", (4, 3));
        for event in [EVENT_TEXTBOX_TEXTCHANGED, EVENT_TEXTBOX_SELECTIONCHANGED] {
            UIElement::add_handler(&text_box, EventIndex(event), see, std::ptr::null_mut(), None, false);
        }
        SEEN.take();
        set_selected_text(&text_box, "three");
        let expected = ("one three".to_owned(), ("three".to_owned(), 4, 5));
        assert_eq!(SEEN.take(), [expected.clone(), expected]);
    }
}

// =============================================================================================
// 14-07: an accelerator of the app on Ctrl with a key of the text box runs before the box (D-11)
// =============================================================================================

mod accelerator_first {
    use super::*;
    use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_MENU;
    use uno_meta::tables::{PROP_CONTROL_ISENABLED, PROP_TEXTBOX_ACCEPTSRETURN};

    type Element = Strong<DependencyObject>;
    type Handler = extern "C" fn(*mut c_void, &DependencyObject, &mut RoutedEventArgs);

    const CTRL: u32 = VIRTUAL_KEY_MODIFIER_CONTROL;
    const SHIFT: u32 = VIRTUAL_KEY_MODIFIER_SHIFT;
    const VK_ESCAPE: u32 = 27;
    const VK_PAGE_DOWN: u32 = 34;
    const VK_DOWN: u32 = 40;
    const VK_Y: u32 = 89;
    const VK_Z: u32 = 90;
    /// The keys that a text box gives up.
    const KEYS: [u32; 9] = [
        TB_VK_LEFT, TB_VK_RIGHT, TB_VK_HOME, TB_VK_END, TB_VK_UP, VK_DOWN, TB_VK_BACK, TB_VK_DELETE, TB_VK_RETURN,
    ];
    const TEXT: &str = "one two";

    thread_local! {
        static INVOKED: Cell<u32> = const { Cell::new(0) };
        static OTHER: RefCell<Option<Element>> = const { RefCell::new(None) };
    }

    /// Counts, and leaves `Handled` false.
    extern "C" fn count(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        INVOKED.set(INVOKED.get() + 1);
    }

    extern "C" fn count_and_handle(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
        INVOKED.set(INVOKED.get() + 1);
        args.payload_mut::<uno_element::KeyboardAcceleratorInvokedEventArgs>().expect("args").set_handled(true);
    }

    /// Takes the element of the accelerator out of its panel.
    extern "C" fn take_owner_out(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
        INVOKED.set(INVOKED.get() + 1);
        let args = args.payload::<uno_element::KeyboardAcceleratorInvokedEventArgs>().expect("args");
        remove(args.element().expect("element"));
    }

    /// Takes the element in `OTHER` out of its panel.
    extern "C" fn take_other_out(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        INVOKED.set(INVOKED.get() + 1);
        remove(&OTHER.with_borrow(Clone::clone).expect("other"));
    }

    extern "C" fn focus_other(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        INVOKED.set(INVOKED.get() + 1);
        assert!(UIElement::focus(&OTHER.with_borrow(Clone::clone).expect("other"), FocusState::Programmatic));
    }

    extern "C" fn remove_accelerator(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
        INVOKED.set(INVOKED.get() + 1);
        let args = args.payload::<uno_element::KeyboardAcceleratorInvokedEventArgs>().expect("args");
        let collection = UIElement::keyboard_accelerators(args.element().expect("element"));
        assert!(KeyboardAcceleratorCollection::remove(&collection, sender));
    }

    fn remove(element: &Element) {
        let children = Panel::children(&element.parent().expect("parent")).expect("children");
        assert!(UIElementCollection::remove(&children, &TbValue::Object(element.clone())));
    }

    fn accelerator(owner: &Element, key: u32, modifiers: u32, handler: Handler) -> Element {
        let accelerator = KeyboardAccelerator::create();
        KeyboardAccelerator::set_key(&accelerator, key).expect("key");
        KeyboardAccelerator::set_modifiers(&accelerator, modifiers).expect("modifiers");
        KeyboardAcceleratorCollection::add(&UIElement::keyboard_accelerators(owner), &accelerator).expect("add");
        KeyboardAccelerator::add_invoked_handler(&accelerator, handler, std::ptr::null_mut(), None);
        accelerator
    }

    /// Sends the key and returns whether it was handled, with how often an accelerator ran.
    fn press(root: &support::TestRoot, key: u32, modifiers: u32) -> (bool, u32) {
        INVOKED.set(0);
        let event = InputEvent::new(InputKind::KeyDown, TS).with_key(key, 0, 1).with_modifiers(modifiers);
        let handled = send(root, &event).handled;
        (handled, INVOKED.get())
    }

    /// What the tests need from a control with text.
    struct Field {
        name: &'static str,
        create: fn() -> Element,
        set_text: fn(&Element, &str),
        text: fn(&DependencyObject) -> String,
        select: fn(&Element, i32),
        caret: fn(&DependencyObject) -> i32,
    }

    const TEXT_BOX: Field = Field {
        name: "TextBox",
        create: tb_create,
        set_text: |field, text| TextBox::set_text(field, text).expect("Text"),
        text: |field| TextBox::text(field),
        select: |field, start| TextBox::select(field, start, 0).expect("Select"),
        caret: |field| {
            assert_eq!(TextBox::selection_length(field), 0);
            TextBox::selection_start(field)
        },
    };

    const PASSWORD_BOX: Field = Field {
        name: "PasswordBox",
        create: pb_create,
        set_text: |field, text| PasswordBox::set_password(field, text).expect("Password"),
        text: |field| PasswordBox::password(field),
        select: |field, start| PasswordBox::select(field, start, 0).expect("Select"),
        caret: |field| {
            let (start, length) = PasswordBox::selection(field);
            assert_eq!(length, 0);
            start as i32
        },
    };

    const FIELDS: [Field; 2] = [TEXT_BOX, PASSWORD_BOX];

    impl Field {
        /// A panel with `others` and the control, which has the focus.
        fn beside(&self, others: &[&Element]) -> (support::TestRoot, Element) {
            let field = (self.create)();
            let mut children = others.to_vec();
            children.push(&field);
            let root = tb_tree_with(&children);
            tb_focus(&field);
            (root, field)
        }

        fn put(&self, field: &Element, text: &str, caret: i32) {
            (self.set_text)(field, text);
            (self.select)(field, caret);
        }

        /// The message has no text, because it can be a password.
        #[track_caller]
        fn assert_is(&self, field: &Element, text: &str, caret: i32, name: &str) {
            assert!((self.text)(field) == text, "{name}: the text of the {} is another one", self.name);
            assert_eq!((self.caret)(field), caret, "{name}: the caret of the {}", self.name);
        }
    }

    /// Success criterion 3: with text, empty, and with the caret at either end.
    #[test]
    fn an_accelerator_of_the_app_runs_in_place_of_the_box() {
        for field in FIELDS {
            for place in ["beside", "above", "scoped to a panel above"] {
                for (handler, says) in [(count as Handler, "not handled"), (count_and_handle, "handled")] {
                    let beside = StackPanel::create();
                    let (root, element) = field.beside(&[&beside]);
                    let panel = element.parent().expect("panel");
                    let owner = if place == "above" { &panel } else { &beside };
                    for key in KEYS {
                        let accelerator = accelerator(owner, key, CTRL, handler);
                        if place.starts_with("scoped") {
                            KeyboardAccelerator::set_scope_owner(&accelerator, Some(&panel)).expect("ScopeOwner");
                        }
                    }
                    for key in KEYS {
                        for (text, caret) in [("", 0), (TEXT, 0), (TEXT, 5), (TEXT, 7)] {
                            let name = format!("Ctrl+{key}, {place}, {says}, caret {caret} of {}", text.len());
                            field.put(&element, text, caret);
                            assert_eq!(press(&root, key, CTRL), (true, 1), "{name}");
                            field.assert_is(&element, text, caret, &name);
                        }
                    }
                }
            }
        }
    }

    /// T-14-20: the box gives up a key only for an accelerator that would run.
    #[test]
    fn an_accelerator_that_does_not_apply_leaves_the_key_to_the_box() {
        for field in FIELDS {
            for case in ["disabled", "collapsed", "disabled owner", "disabled parent", "other scope", "more modifiers"] {
                let owner = Button::create();
                let outer = ContentControl::create();
                ContentControl::set_content(&outer, TbValue::Object(owner.clone())).expect("Content");
                let (root, element) = field.beside(&[&outer]);
                for key in [TB_VK_LEFT, TB_VK_BACK] {
                    let accelerator = accelerator(&owner, key, CTRL, count);
                    match case {
                        "disabled" => KeyboardAccelerator::set_is_enabled(&accelerator, false).expect("IsEnabled"),
                        "collapsed" => support::set_visibility(&owner, false),
                        "disabled owner" => tb_set_bool(&owner, PROP_CONTROL_ISENABLED, false),
                        "disabled parent" => tb_set_bool(&outer, PROP_CONTROL_ISENABLED, false),
                        "other scope" => {
                            KeyboardAccelerator::set_scope_owner(&accelerator, Some(&outer)).expect("ScopeOwner");
                        }
                        _ => {}
                    }
                }
                field.put(&element, TEXT, 7);
                if case == "more modifiers" {
                    assert_eq!(press(&root, TB_VK_LEFT, CTRL | SHIFT), (true, 0), "{case}");
                    (field.select)(&element, 7);
                }
                if case != "more modifiers" {
                    assert_eq!(press(&root, TB_VK_LEFT, CTRL), (true, 0), "{case}");
                    field.assert_is(&element, TEXT, 4, case);
                    assert_eq!(press(&root, TB_VK_BACK, CTRL), (true, 0), "{case}");
                    field.assert_is(&element, "two", 0, case);
                }
            }
        }
    }

    /// The ScrollViewer around the box takes Ctrl+Home and Ctrl+End before a global accelerator is
    /// looked at, so the box has to run the accelerator.
    #[test]
    fn a_scroll_viewer_around_the_box_does_not_take_the_key() {
        for field in FIELDS {
            let element = (field.create)();
            let content = StackPanel::create();
            support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
            support::append_child(&content, &element);
            let viewer = ts_scroll_viewer(&content, 200.0, 100.0);
            let beside = StackPanel::create();
            for key in [TB_VK_HOME, TB_VK_END] {
                accelerator(&beside, key, CTRL, count);
            }
            let root = tb_tree_with(&[&beside, &viewer]);
            tb_focus(&element);
            field.put(&element, TEXT, 3);
            ScrollViewer::change_view_with_animation(&viewer, None, Some(50.0), None, true).expect("ChangeView");
            root.layout().expect("layout");
            assert_eq!(ScrollViewer::vertical_offset(&viewer), 50.0);
            for key in [TB_VK_HOME, TB_VK_END] {
                assert_eq!(press(&root, key, CTRL), (true, 1), "Ctrl+{key}");
                root.pump();
                root.layout().expect("layout");
                assert_eq!(ScrollViewer::vertical_offset(&viewer), 50.0, "Ctrl+{key}");
                field.assert_is(&element, TEXT, 3, "in a ScrollViewer");
            }
        }
    }

    /// The key route has run it before the box gets the key. Without a scope it is a global one as well.
    #[test]
    fn an_accelerator_of_the_box_runs_once() {
        for field in FIELDS {
            for scoped in [false, true] {
                for handler in [count as Handler, count_and_handle, remove_accelerator] {
                    for key in KEYS {
                        let beside = StackPanel::create();
                        let (root, element) = field.beside(&[&beside]);
                        let accelerator = accelerator(if scoped { &beside } else { &element }, key, CTRL, handler);
                        if scoped {
                            KeyboardAccelerator::set_scope_owner(&accelerator, Some(&element)).expect("ScopeOwner");
                        }
                        let name = format!("Ctrl+{key}, scoped: {scoped}");
                        field.put(&element, TEXT, 5);
                        assert_eq!(press(&root, key, CTRL), (true, 1), "{name}");
                        field.assert_is(&element, TEXT, 5, &name);
                    }
                }
            }
        }
    }

    #[test]
    fn ctrl_enter_adds_a_line_only_without_an_accelerator() {
        let beside = StackPanel::create();
        let (root, text_box) = TEXT_BOX.beside(&[&beside]);
        tb_set_bool(&text_box, PROP_TEXTBOX_ACCEPTSRETURN, true);
        TEXT_BOX.put(&text_box, "ab", 1);
        assert_eq!(press(&root, TB_VK_RETURN, CTRL), (true, 0));
        TEXT_BOX.assert_is(&text_box, "a\rb", 2, "without");

        accelerator(&beside, TB_VK_RETURN, CTRL, count);
        TEXT_BOX.put(&text_box, "ab", 1);
        assert_eq!(press(&root, TB_VK_RETURN, CTRL), (true, 1));
        // The character that Windows sends for Ctrl+Enter.
        send(&root, &InputEvent::new(InputKind::Character, TS).with_text("\n").with_modifiers(CTRL));
        TEXT_BOX.assert_is(&text_box, "ab", 1, "with");
        // Enter alone is no key of the accelerator.
        assert_eq!(press(&root, TB_VK_RETURN, 0), (true, 0));
        TEXT_BOX.assert_is(&text_box, "a\rb", 2, "Enter alone");
    }

    /// The exception to D-11 (the owner, 2026-12-31): Ctrl with A, C, X, V, Y, Z and Insert stay
    /// with the box. This is what the box did before plan 14-07.
    #[test]
    fn the_letters_stay_with_the_box() {
        let fresh = |keys: &[u32]| {
            let beside = StackPanel::create();
            let (root, text_box) = TEXT_BOX.beside(&[&beside]);
            for &key in keys {
                accelerator(&beside, key, CTRL, count);
            }
            ts_seed_clipboard("clip");
            tb_type(&root, "one");
            (root, text_box)
        };
        // Both act.
        for (key, text, clipboard) in
            [(TB_VK_C, "one", "ne"), (TB_VK_INSERT, "one", "ne"), (TB_VK_X, "o", "ne"), (TB_VK_V, "oclip", "clip")]
        {
            let (root, text_box) = fresh(&[key]);
            TextBox::select(&text_box, 1, 2).expect("Select");
            assert_eq!(press(&root, key, CTRL), (false, 1), "Ctrl+{key}");
            assert_eq!(TextBox::text(&text_box), text, "Ctrl+{key}");
            assert_eq!(ts_clipboard_text(), clipboard, "Ctrl+{key}");
        }
        // Only the box.
        let (root, text_box) = fresh(&[VK_Y, VK_Z, TB_VK_A]);
        assert_eq!(press(&root, VK_Z, CTRL), (true, 0));
        assert_eq!(TextBox::text(&text_box), "");
        assert_eq!(press(&root, VK_Y, CTRL), (true, 0));
        assert_eq!(TextBox::text(&text_box), "one");
        assert_eq!(press(&root, TB_VK_A, CTRL), (true, 0));
        assert_eq!(TextBox::selected_text(&text_box), "one");

        // An accelerator on the box itself runs in place of Ctrl+A.
        let (root, text_box) = fresh(&[]);
        accelerator(&text_box, TB_VK_A, CTRL, count_and_handle);
        assert_eq!(press(&root, TB_VK_A, CTRL), (true, 1));
        assert_eq!(TextBox::selected_text(&text_box), "");
    }

    /// Without Ctrl: the text goes first, except for function keys and Escape.
    #[test]
    fn keys_without_ctrl_keep_their_order() {
        for field in FIELDS {
            let beside = StackPanel::create();
            let (root, element) = field.beside(&[&beside]);
            let keys = [TB_VK_LEFT, TB_VK_HOME, TB_VK_BACK, TB_VK_DELETE, VK_PAGE_DOWN, TB_VK_INSERT, TB_VK_A, 0x31, 0x61];
            for key in keys.into_iter().chain([TB_VK_F3, VK_ESCAPE]) {
                accelerator(&beside, key, 0, count);
            }
            for text in ["", TEXT] {
                for key in keys {
                    field.put(&element, text, 0);
                    assert_eq!(press(&root, key, 0).1, 0, "{}: key {key}", field.name);
                }
            }
            for key in [TB_VK_F3, VK_ESCAPE] {
                assert_eq!(press(&root, key, 0).1, 1, "{}: key {key}", field.name);
            }
            // With Alt the text input has no priority either.
            accelerator(&beside, TB_VK_S, VIRTUAL_KEY_MODIFIER_MENU, count);
            assert_eq!(press(&root, TB_VK_S, VIRTUAL_KEY_MODIFIER_MENU).1, 1, "{}: Alt+S", field.name);
        }
    }

    /// T-14-22.
    #[test]
    fn a_handler_can_change_the_tree_the_focus_or_the_collection() {
        for field in FIELDS {
            for key in KEYS {
                for handler in [take_owner_out as Handler, take_other_out, focus_other, remove_accelerator] {
                    let beside = StackPanel::create();
                    let other = Button::create();
                    let (root, element) = field.beside(&[&beside, &other]);
                    let is = |wanted: Handler| std::ptr::fn_addr_eq(handler, wanted);
                    OTHER.set(Some(if is(take_other_out) { element.clone() } else { other }));
                    accelerator(&beside, key, CTRL, handler);
                    field.put(&element, TEXT, 5);
                    assert_eq!(press(&root, key, CTRL), (true, 1), "{}: Ctrl+{key}", field.name);
                    field.assert_is(&element, TEXT, 5, "after the handler");
                    support::drain_posted_work();
                    if is(take_owner_out) || is(remove_accelerator) {
                        press(&root, key, CTRL);
                        assert_eq!(INVOKED.get(), 0, "{}: Ctrl+{key} again", field.name);
                    }
                    OTHER.take();
                }
            }
        }
    }
    /// T-14-21: an accelerator beside the box, without Ctrl or Alt. One on an element above the box does
    /// run, see `an_accelerator_above_a_password_box_runs_for_a_letter`.
    #[test]
    fn letters_and_digits_of_a_password_run_no_accelerator() {
        let beside = StackPanel::create();
        let (root, password_box) = PASSWORD_BOX.beside(&[&beside]);
        let keys = || (0x30..=0x39).chain(0x41..=0x5A).chain(0x60..=0x69).chain([0x20, 0xBA, 0xBD]);
        for key in keys() {
            for modifiers in [0, SHIFT] {
                accelerator(&beside, key, modifiers, count);
            }
        }
        for key in keys() {
            for modifiers in [0, SHIFT] {
                assert_eq!(press(&root, key, modifiers), (false, 0), "key {key} with {modifiers}");
            }
        }
        // The character of the key still arrives.
        tb_type(&root, "x");
        PASSWORD_BOX.assert_is(&password_box, "x", 1, "typed");
    }

    /// T-14-21: the accelerators of an element above the box come with the key on its way up, and there
    /// neither WinUI nor Uno asks whether the key is text: `CUIElement::OnKeyDown`
    /// (uielement.cpp:11926-11970), `Control::ProcessAcceleratorsIfApplicable` (Control_Partial.cpp:481-516) and
    /// UIElement.mux.cs:642-696. Only the search in the whole window does
    /// (KeyboardInputProcessor.cpp:181-186). So an app that puts such an accelerator there sees which
    /// key was typed, as it can with a `KeyDown` handler.
    #[test]
    fn an_accelerator_above_a_password_box_runs_for_a_letter() {
        for field in FIELDS {
            for handler in [count as Handler, count_and_handle] {
                let (root, element) = field.beside(&[]);
                let above = element.parent().expect("the panel");
                accelerator(&above, TB_VK_A, 0, handler);
                let handled = std::ptr::fn_addr_eq(handler, count_and_handle as Handler);
                assert_eq!(press(&root, TB_VK_A, 0), (handled, 1), "{}", field.name);
                assert_eq!(press(&root, TB_VK_S, 0), (false, 0), "{}: another letter", field.name);
                tb_type(&root, "a");
                field.assert_is(&element, "a", 1, "typed");
            }
        }
    }

    /// The other keys of a PasswordBox stay as they are, also next to an accelerator.
    #[test]
    fn the_letters_with_ctrl_stay_with_the_password_box() {
        let beside = StackPanel::create();
        let (root, password_box) = PASSWORD_BOX.beside(&[&beside]);
        for key in [TB_VK_A, TB_VK_C, TB_VK_X, TB_VK_V, TB_VK_INSERT] {
            accelerator(&beside, key, CTRL, count);
        }
        ts_seed_clipboard("clip");
        PASSWORD_BOX.put(&password_box, "ab", 1);
        assert_eq!(press(&root, TB_VK_A, CTRL), (true, 0));
        assert_eq!(PasswordBox::selection(&password_box), (0, 2));
        for key in [TB_VK_C, TB_VK_X, TB_VK_INSERT] {
            assert_eq!(press(&root, key, CTRL), (false, 1), "Ctrl+{key}");
            assert!(PasswordBox::password(&password_box) == "ab" && ts_clipboard_text() == "clip", "Ctrl+{key}");
        }
        assert_eq!(press(&root, TB_VK_V, CTRL), (false, 1));
        PASSWORD_BOX.assert_is(&password_box, "clip", 4, "pasted");
    }
}
