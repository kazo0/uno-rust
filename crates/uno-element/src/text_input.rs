//! Internal text-input client seam (TREE-09, D-06): the focused element that takes text input
//! registers a callback table; composition events from `window_input` reach its client and IME
//! state goes out through `HostServices::set_ime_state`.
//!
//! Behavioural guide (not a port of a WinUI public type — this is an internal Rust seam, D-06):
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Controls/TextBox/Win32ImeTextBoxExtension.cs
//!     (composition start/update/end handling, result text, caret, the Korean path where a result
//!     arrives after the composition ended, cancel handling)
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Controls/TextBox/Win32ImeCaretManager.cs
//!     (IME on/off, caret rectangle and input scope)
//!
//! The seam is not public WinUI API and is not `TextBox`: `TextBox`, `PasswordBox` and
//! `RichEditBox` implement the same seam in Phase 8, and every host IME mapping (IMM32 on Win32,
//! plan 05-16) feeds it through the platform-neutral `InputEvent` composition kinds.
//!
//! **Text.** Text crosses the seam as UTF-8 (`&str`); every caret and clause position is a
//! UTF-16 code-unit offset into that text, matching IMM32 and WinUI text positions. No
//! normalisation is applied and text is compared code unit by code unit; an offset that falls
//! inside a surrogate pair is moved to the pair's start ([`utf16_floor`]). No text is ever
//! logged or persisted (T-05-33).
//!
//! **Delivery.** Committed text is delivered exactly once: to the focused element's client when
//! one is registered, otherwise as `CharacterReceived` per UTF-16 code unit (the `Character`
//! path), never both. A commit with no open composition is still delivered once (the Korean
//! order, where the result arrives after the composition ended).

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_host::input_event::{CompositionClause, InputEvent, InputKind};
use uno_props::DependencyObject;
use uno_props::events::ReleaseFn;
use uno_types::RectF;

use crate::content_root::{ContentRoot, ContentRootState};
use crate::focus_manager::FocusManager;
use crate::input_manager::InputResult;
use crate::keyboard;
use crate::layout_manager::{LayoutError, layout_pass};
use crate::live_tree::is_live;

/// `InputScopeNameValue::Default`.
pub const INPUT_SCOPE_DEFAULT: u32 = 0;
/// `InputScopeNameValue::Password`.
pub const INPUT_SCOPE_PASSWORD: u32 = 31;
/// `InputScopeNameValue::NumericPassword`.
pub const INPUT_SCOPE_NUMERIC_PASSWORD: u32 = 63;

/// A focused element's text-input client: a callback table plus its context pointer (the
/// function-pointer-plus-context pattern of `uno_props::events`, never a stored closure).
#[derive(Clone, Copy)]
pub struct TextInputClient {
    /// The client's context pointer, passed to every callback.
    pub ctx: *mut c_void,
    /// Frees `ctx`; called once on unregister or when the element is dropped.
    pub release: Option<ReleaseFn>,
    /// `WM_IME_STARTCOMPOSITION`: a composition began.
    pub composition_started: fn(ctx: *mut c_void),
    /// Composition text, caret range and clause attributes changed.
    pub composition_updated: fn(
        ctx: *mut c_void,
        text: &str,
        caret_start: u32,
        caret_len: u32,
        clauses: &[CompositionClause],
    ),
    /// The composition was committed as `text`.
    pub composition_committed: fn(ctx: *mut c_void, text: &str),
    /// The composition was cancelled (focus left, IME ended without a result).
    pub composition_cancelled: fn(ctx: *mut c_void),
    /// The caret rectangle in window DIPs for the host's IME candidate window.
    pub caret_rect: fn(ctx: *mut c_void) -> RectF,
    /// The `InputScopeNameValue` value the host's IME should use.
    pub input_scope: fn(ctx: *mut c_void) -> u32,
}

/// Per-root composition state: whether a composition is open and which element owns it.
#[derive(Default)]
pub(crate) struct CompositionState {
    /// A composition is open.
    pub(crate) open: bool,
    /// The element whose client owns the open composition.
    pub(crate) owner: Option<Weak<DependencyObject>>,
}

/// What the host knows: `None` when the IME is off, else the caret rectangle in window DIPs, the
/// input scope and the scale of the root. A host turns the rectangle into pixels when it gets it, so
/// another scale is another state.
pub(crate) type ImeState = Option<(RectF, u32, f32)>;

struct ClientEntry {
    element: Weak<DependencyObject>,
    client: TextInputClient,
}

thread_local! {
    static CLIENTS: RefCell<Vec<ClientEntry>> = const { RefCell::new(Vec::new()) };
}

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn release_client(client: TextInputClient) {
    if let Some(release) = client.release {
        release(client.ctx);
    }
}

/// Whether `scope` is a password input scope: the IME must stay disabled for it (T-05-33).
fn is_password_scope(scope: u32) -> bool {
    scope == INPUT_SCOPE_PASSWORD || scope == INPUT_SCOPE_NUMERIC_PASSWORD
}

/// Releases entries whose element has been freed (the table holds only weak element references).
fn prune_stale() {
    let mut stale = Vec::new();
    // At thread exit the table may already be destroyed: nothing is left to remove then.
    let _ = CLIENTS.try_with(|clients| {
        let mut clients = clients.borrow_mut();
        let mut index = 0;
        while index < clients.len() {
            if clients[index].element.upgrade().is_none() {
                stale.push(clients.remove(index).client);
            } else {
                index += 1;
            }
        }
    });
    for client in stale {
        release_client(client);
    }
}

/// Registers `client` for `element` (replacing any previous client, whose `release` runs once).
pub fn register_client(element: &Strong<DependencyObject>, client: TextInputClient) {
    prune_stale();
    let key = address(element);
    let mut previous = Vec::new();
    CLIENTS.with(|clients| {
        let mut clients = clients.borrow_mut();
        if let Some(index) = clients
            .iter()
            .position(|entry| entry.element.upgrade().is_some_and(|live| address(&live) == key))
        {
            previous.push(clients.remove(index).client);
        }
        clients.push(ClientEntry {
            element: Strong::downgrade(element),
            client,
        });
    });
    for old in previous {
        release_client(old);
    }
}

/// Removes `element`'s client, running its `release` once. If a composition is open for the
/// element its state is cleared, and when the element was focused the IME is disabled.
pub fn unregister_client(element: &DependencyObject) {
    prune_stale();
    let key = address(element);
    let removed = CLIENTS
        .try_with(|clients| {
            let mut clients = clients.borrow_mut();
            let index = clients
                .iter()
                .position(|entry| entry.element.upgrade().is_some_and(|live| address(&live) == key))?;
            Some(clients.remove(index).client)
        })
        .ok()
        .flatten();
    if let Some(client) = removed {
        release_client(client);
    }
    let Some(root_state) = crate::content_root::root_state_for_element(element) else {
        return;
    };
    let composition_owned = take_composition(&root_state, element);
    if composition_owned || is_focused(&root_state, element) {
        send_ime_state(&root_state, None);
    }
}

/// A copy of `element`'s registered client, if any.
pub fn client_of(element: &DependencyObject) -> Option<TextInputClient> {
    prune_stale();
    CLIENTS.with(|clients| {
        clients.borrow().iter().find_map(|entry| {
            entry
                .element
                .upgrade()
                .filter(|live| address(live) == address(element))
                .map(|_| entry.client)
        })
    })
}

/// Moves a UTF-16 offset to a code-point boundary: clamps it to the text's UTF-16 length and,
/// when it falls inside a surrogate pair, moves it to the pair's start.
pub(crate) fn utf16_floor(text: &str, offset: u32) -> u32 {
    let mut units = 0u32;
    for ch in text.chars() {
        let len = ch.len_utf16() as u32;
        if offset < units + len {
            return units;
        }
        units += len;
        if offset == units {
            return units;
        }
    }
    units
}

fn normalize_caret(text: &str, start: u32, len: u32, text_len: u32) -> (u32, u32) {
    let start = utf16_floor(text, start).min(text_len);
    let end = utf16_floor(text, start.saturating_add(len))
        .min(text_len)
        .max(start);
    (start, end - start)
}

fn normalize_clauses(
    text: &str,
    clauses: &[CompositionClause],
    text_len: u32,
) -> Vec<CompositionClause> {
    clauses
        .iter()
        .map(|clause| {
            let start = utf16_floor(text, clause.start).min(text_len);
            let end = utf16_floor(text, clause.start.saturating_add(clause.len))
                .min(text_len)
                .max(start);
            CompositionClause {
                start,
                len: end - start,
                attribute: clause.attribute,
            }
        })
        .collect()
}

fn set_composition_open(root: &ContentRoot, owner: Option<Weak<DependencyObject>>) {
    let mut state = root.input_state().borrow_mut();
    state.composition.open = true;
    state.composition.owner = owner;
}

/// Closes the composition, returning whether it was open.
fn close_composition(root: &ContentRoot) -> bool {
    let mut state = root.input_state().borrow_mut();
    let was_open = state.composition.open;
    state.composition.open = false;
    state.composition.owner = None;
    was_open
}

fn composition_open_for(root: &ContentRoot, element: &DependencyObject) -> bool {
    let state = root.input_state().borrow();
    state.composition.open
        && state
            .composition
            .owner
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some_and(|owner| std::ptr::eq(&*owner, element))
}

/// Closes the composition if `element` owns it, returning whether it did.
fn take_composition(root_state: &ContentRootState, element: &DependencyObject) -> bool {
    let mut state = root_state.input_state().borrow_mut();
    let owned = state.composition.open
        && state
            .composition
            .owner
            .as_ref()
            .and_then(Weak::upgrade)
            .is_some_and(|owner| std::ptr::eq(&*owner, element));
    if owned {
        state.composition = CompositionState::default();
    }
    owned
}

/// Routes one composition event from `window_input` to the focused element's client.
///
/// No borrow of the root's input state or the client table is held while a client callback runs
/// (ADR 0003): a client may register or unregister a client or move focus re-entrantly.
pub(crate) fn dispatch_composition(root: &ContentRoot, event: &InputEvent<'_>) -> InputResult {
    let Some(focused) = FocusManager::get_focused_element(&root.xaml_root()).filter(is_live) else {
        return InputResult::default();
    };
    let Some(client) = client_of(&focused) else {
        // No client on the focused element: a commit is delivered as CharacterReceived per
        // UTF-16 code unit (the plain-character path); updates are ignored.
        if event.kind == InputKind::CompositionCommit {
            return InputResult {
                handled: keyboard::process_character(root, event),
            };
        }
        return InputResult::default();
    };
    match event.kind {
        InputKind::CompositionStart => {
            set_composition_open(root, Some(Strong::downgrade(&focused)));
            (client.composition_started)(client.ctx);
        }
        InputKind::CompositionUpdate => {
            // An update with no preceding start (or after a commit/cancel) starts a composition.
            if !composition_open_for(root, &focused) {
                set_composition_open(root, Some(Strong::downgrade(&focused)));
                (client.composition_started)(client.ctx);
                // An app handler may have ended the composition (moved the focus, set the text).
                if !composition_open_for(root, &focused) {
                    return InputResult::default();
                }
            }
            let text = event.text;
            let text_len = text.encode_utf16().count() as u32;
            let (caret_start, caret_len) =
                normalize_caret(text, event.caret_start, event.caret_len, text_len);
            let clauses = normalize_clauses(text, event.clauses, text_len);
            (client.composition_updated)(client.ctx, text, caret_start, caret_len, &clauses);
        }
        InputKind::CompositionCommit => {
            // A commit closes any open composition and is delivered once; a commit with no open
            // composition (the Korean order) is delivered the same way.
            close_composition(root);
            (client.composition_committed)(client.ctx, event.text);
        }
        InputKind::CompositionCancel if close_composition(root) => {
            (client.composition_cancelled)(client.ctx);
        }
        _ => {}
    }
    InputResult::default()
}

/// The input scope of `client` and the state it wants: off without a client and for a password scope,
/// whose caret rectangle is not even asked for (T-05-33).
fn wanted_state(root: &ContentRootState, client: Option<&TextInputClient>) -> (u32, ImeState) {
    let Some(client) = client else { return (INPUT_SCOPE_DEFAULT, None) };
    let scope = (client.input_scope)(client.ctx);
    let state = (!is_password_scope(scope))
        .then(|| ((client.caret_rect)(client.ctx), scope, root.rasterization_scale()));
    (scope, state)
}

/// Tells the host the IME state for `client`, or off without one, and remembers it.
fn send_ime_state(root: &ContentRootState, client: Option<&TextInputClient>) {
    let (scope, state) = wanted_state(root, client);
    send_state(root, scope, state);
}

fn send_state(root: &ContentRootState, scope: u32, state: ImeState) {
    root.input_state().borrow_mut().ime_state = state;
    let rect = state.map_or(RectF::default(), |(rect, ..)| rect);
    uno_host::services::set_ime_state(
        root.host_window(),
        state.is_some(),
        f64::from(rect.x),
        f64::from(rect.y),
        f64::from(rect.width),
        f64::from(rect.height),
        scope,
    );
}

/// The step of `prepare_frame` after its last layout: brings the caret of the focused text box up to
/// date and tells the host the new IME state (Uno `TextBoxCore.OnImeLayoutUpdated`,
/// TextBoxCore.Input.cs:539-596). An edit, a scroll, a resize and a moved box all end here. Without a
/// focused client it does nothing, and it asks for no other frame.
pub(crate) fn update_caret(root: &ContentRootState) -> Result<(), LayoutError> {
    let focused = || {
        let element = root.focus_state().borrow().focused_element()?;
        client_of(&element).map(|client| (element, client))
    };
    let Some((element, _)) = focused() else { return Ok(()) };
    crate::text_editing::update_caret(&element);
    if !crate::composition_target::state_layout_is_clean(root) {
        layout_pass(root)?;
    }
    // A handler of that pass can have moved the focus.
    if let Some((_, client)) = focused() {
        let (scope, state) = wanted_state(root, Some(&client));
        let sent = root.input_state().borrow().ime_state;
        if state != sent {
            send_state(root, scope, state);
        }
    }
    Ok(())
}

/// Called after a completed focus change: an open composition on the element being left is
/// cancelled first (client notified once), then the IME state is sent for the new element's
/// client (or disabled when there is none). When that client takes text too, an "off" goes before its
/// "on": a host passes only a change on to the input method, and its composition would go on there.
pub(crate) fn on_focus_changed(
    root_state: &Rc<ContentRootState>,
    _old: Option<&Strong<DependencyObject>>,
    new: Option<&Strong<DependencyObject>>,
) {
    let (was_open, owner) = {
        let composition = &mut root_state.input_state().borrow_mut().composition;
        let was_open = std::mem::take(&mut composition.open);
        (was_open, composition.owner.take_if(|_| was_open).and_then(|owner| owner.upgrade()))
    };
    if let Some(owner) = owner
        && let Some(client) = client_of(&owner)
    {
        (client.composition_cancelled)(client.ctx);
    }
    let (scope, state) = wanted_state(root_state, new.and_then(|element| client_of(element)).as_ref());
    if was_open && state.is_some() {
        send_ime_state(root_state, None);
    }
    send_state(root_state, scope, state);
}

/// Ends the open composition of `element` in the host because something else changed its text: the
/// IME state goes off and on again (Uno `ImeSessionCoordinator.RestartSession`). The client is not
/// called; the next update starts a new composition.
pub(crate) fn abandon_composition(element: &Strong<DependencyObject>) {
    let Some(root_state) = crate::content_root::root_state_for_element(element) else {
        return;
    };
    if take_composition(&root_state, element) {
        send_ime_state(&root_state, None);
        if is_focused(&root_state, element) && let Some(client) = client_of(element) {
            send_ime_state(&root_state, Some(&client));
        }
    }
}

fn is_focused(root_state: &ContentRootState, element: &DependencyObject) -> bool {
    let focused = root_state.focus_state().borrow().focused_element();
    focused.is_some_and(|focused| std::ptr::eq(&*focused, element))
}

/// Asks for a frame after a caret move: [`prepare_frame`](crate::prepare_frame) reads the caret
/// rectangle of the focused element's client after its layout and sends it to the host. Does nothing
/// when `element` is not the focused element.
pub fn notify_caret_changed(element: &Strong<DependencyObject>) {
    if crate::content_root::root_state_for_element(element).is_some_and(|root| is_focused(&root, element)) {
        uno_props::visual_sync::request_frame();
    }
}
