//! Internal text-input client seam (TREE-09, D-06): the focused element that takes text input
//! registers a callback table; composition events from `window_input` reach its client and IME
//! state goes out through `HostServices::set_ime_state`.
//!
//! Behavioural guide (not a port of a WinUI public type — this is an internal Rust seam, D-06):
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Controls/TextBox/Win32ImeTextBoxExtension.cs
//!     (composition start/update/end handling, result text, caret, cancel handling)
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

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_host::input_event::{CompositionClause, InputEvent, InputKind};
use uno_props::DependencyObject;
use uno_props::events::ReleaseFn;
use uno_types::RectF;

use crate::content_root::ContentRootState;
use crate::focus_manager::FocusManager;
use crate::input_manager::InputResult;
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
    pub composition_updated:
        fn(ctx: *mut c_void, text: &str, caret_start: u32, caret_len: u32, clauses: &[CompositionClause]),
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

/// Releases entries whose element has been freed (the table holds only weak element references).
fn prune_stale() {
    let mut stale = Vec::new();
    CLIENTS.with(|clients| {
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
        let mut_clients = &mut *clients;
        if let Some(index) = mut_clients
            .iter()
            .position(|entry| entry.element.upgrade().is_some_and(|live| address(&live) == key))
        {
            previous.push(mut_clients.remove(index).client);
        }
        mut_clients.push(ClientEntry {
            element: Strong::downgrade(element),
            client,
        });
    });
    for old in previous {
        release_client(old);
    }
}

/// Removes `element`'s client, running its `release` once.
pub fn unregister_client(element: &DependencyObject) {
    prune_stale();
    let key = address(element);
    let removed = CLIENTS.with(|clients| {
        let mut clients = clients.borrow_mut();
        let index = clients
            .iter()
            .position(|entry| entry.element.upgrade().is_some_and(|live| address(&live) == key))?;
        Some(clients.remove(index).client)
    });
    if let Some(client) = removed {
        release_client(client);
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

fn set_composition_open(root: &crate::content_root::ContentRoot, owner: Option<Weak<DependencyObject>>) {
    let mut state = root.input_state().borrow_mut();
    state.composition.open = true;
    state.composition.owner = owner;
}

/// Routes one composition event from `window_input` to the focused element's client.
pub(crate) fn dispatch_composition(
    root: &crate::content_root::ContentRoot,
    event: &InputEvent<'_>,
) -> InputResult {
    let focused = FocusManager::get_focused_element(&root.xaml_root()).filter(is_live);
    let Some(client) = focused.as_ref().and_then(|element| client_of(element)) else {
        return InputResult::default();
    };
    let owner = focused.as_ref().map(Strong::downgrade);
    match event.kind {
        InputKind::CompositionStart => {
            set_composition_open(root, owner);
            (client.composition_started)(client.ctx);
        }
        InputKind::CompositionUpdate => {
            set_composition_open(root, owner);
            (client.composition_updated)(
                client.ctx,
                event.text,
                event.caret_start,
                event.caret_len,
                event.clauses,
            );
        }
        InputKind::CompositionCommit => {
            let mut state = root.input_state().borrow_mut();
            state.composition.open = false;
            state.composition.owner = None;
            drop(state);
            (client.composition_committed)(client.ctx, event.text);
        }
        InputKind::CompositionCancel => {}
        _ => {}
    }
    InputResult::default()
}

/// Called after a completed focus change: turns the IME on for the new element's client with
/// its caret rectangle and input scope, or off when the new element has no client.
pub(crate) fn on_focus_changed(
    root_state: &Rc<ContentRootState>,
    _old: Option<&Strong<DependencyObject>>,
    new: Option<&Strong<DependencyObject>>,
) {
    let window = root_state.host_window();
    match new.and_then(|element| client_of(element)) {
        Some(client) => {
            let scope = (client.input_scope)(client.ctx);
            let rect = (client.caret_rect)(client.ctx);
            uno_host::services::set_ime_state(
                window,
                true,
                f64::from(rect.x),
                f64::from(rect.y),
                f64::from(rect.width),
                f64::from(rect.height),
                scope,
            );
        }
        None => {
            uno_host::services::set_ime_state(window, false, 0.0, 0.0, 0.0, 0.0, 0);
        }
    }
}
