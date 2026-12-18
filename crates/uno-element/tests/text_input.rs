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
    CharacterReceivedRoutedEventArgs, ContentControl, EventIndex, FocusState, Grid, RoutedEventArgs,
    TextInputClient, UIElement, register_client, unregister_client, window_input,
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
    static CLIENT_SCOPE: RefCell<u32> = const { RefCell::new(0) };
    static CLIENT_RECT: RefCell<RectF> = const { RefCell::new(RectF { x: 10.0_f32, y: 20.0, width: 1.0, height: 16.0 }) };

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

extern "C" fn on_character_received(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    if let Some(character) = args.payload::<CharacterReceivedRoutedEventArgs>() {
        CHAR_LOG.with(|log| log.borrow_mut().push(character.character()));
    }
}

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
    })
    .expect("install recording HostServices");
}

fn reset_state() {
    let _ = take_client_log();
    let _ = take_char_log();
    CLIENT_SCOPE.with(|scope| *scope.borrow_mut() = 0);
    CLIENT_RECT.with(|rect| {
        *rect.borrow_mut() = RectF {
            x: 10.0,
            y: 20.0,
            width: 1.0,
            height: 16.0,
        }
    });
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) -> uno_element::InputResult {
    window_input(&root.content_root(), event).expect("valid input event")
}

fn composition<'a>(kind: InputKind, text: &'a str, caret_start: u32, caret_len: u32) -> InputEvent<'a> {
    InputEvent::new(kind, TS)
        .with_text(text)
        .with_caret(caret_start, caret_len)
}

/// Root Grid 200x200 > focused ContentControl carrying the recording client.
fn client_tree() -> (support::TestRoot, Strong<DependencyObject>) {
    install_recording_services();
    reset_state();
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.content_root().set_host_window(7);
    let grid = Grid::create();
    let control = ContentControl::create();
    support::append_child(&grid, &control);
    root.set_content(&grid);
    register_client(&control, recording_client());
    UIElement::add_handler(
        &control,
        CHARACTER_RECEIVED,
        on_character_received,
        label(2),
        None,
        false,
    );
    assert!(UIElement::focus(&control, FocusState::Programmatic));
    (root, control)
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
