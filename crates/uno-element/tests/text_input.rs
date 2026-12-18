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
    INPUT_SCOPE_PASSWORD, RoutedEventArgs, TextInputClient, UIElement, notify_caret_changed,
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
    let calls = take_ime_calls();
    assert_eq!(calls.len(), 1);
    assert!(!calls[0].enabled, "a password client never enables the IME");
    unregister_client(&control);
    uno_host::services::uninstall();
    let _ = root;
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
