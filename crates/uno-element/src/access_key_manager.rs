//! `Microsoft.UI.Xaml.Input.AccessKeyManager`: the static access-key display-mode surface.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AccessKeyManager_partial.cpp
//! Implements: Microsoft.UI.Xaml.Input.AccessKeyManager
//!
//! **Thread-wide display mode.** Internally any content root may be in or out of access-key
//! display mode, but `AccessKeyManager.IsDisplayModeEnabled` takes no parameters, so WinUI's
//! lifted behaviour (AccessKeyManager_partial.cpp:19-47) reports true when *any* Xaml content
//! on the thread is in display mode and raises `IsDisplayModeEnabledChanged` only when that
//! thread-wide value changes. `EnterDisplayModeForXamlRoot(xamlRoot)` enters on that one root;
//! `ExitDisplayMode()` exits every content root on the thread (:140-170). `UpdateIsDisplayModeEnabled`
//! is called through `AKOnIsActiveChanged` whenever a root's mode container toggles.
//!
//! **Key tips.** `AreKeyTipsEnabled` defaults to true and is stored on the thread's key-tip
//! manager (:173-195). The KeyTip visuals themselves are plan 05-23; this stores and reads the
//! flag only.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;

use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::events::{EventIndex, HandlerToken};
use uno_meta::tables::EVENT_ACCESSKEYMANAGER_ISDISPLAYMODEENABLEDCHANGED;

use crate::content_root::live_root_states;
use crate::xaml_root::XamlRoot;

/// `AccessKeyManager.IsDisplayModeEnabledChanged` (`KnownEventIndex::AccessKeyManager_IsDisplayModeEnabledChanged`).
pub const EVENT_IS_DISPLAY_MODE_ENABLED_CHANGED: EventIndex =
    EventIndex(EVENT_ACCESSKEYMANAGER_ISDISPLAYMODEENABLEDCHANGED);

/// Handler for `AccessKeyManager.IsDisplayModeEnabledChanged`: the event is static (no sender
/// or args in WinUI), so the handler receives only its context.
pub type DisplayModeChangedFn = extern "C" fn(ctx: *mut c_void);

struct DisplayModeHandlerRecord {
    token: HandlerToken,
    handler: DisplayModeChangedFn,
    ctx: *mut c_void,
}

struct ManagerState {
    /// `GetIsDisplayModeEnabledForCurrentThread`: any content root on this thread is in mode.
    display_mode_enabled: bool,
    /// `KeyTipManager.AreKeyTipsEnabled`, default true (`get_AreKeyTipsEnabledImpl`).
    are_key_tips_enabled: bool,
    handlers: Vec<DisplayModeHandlerRecord>,
}

impl Default for ManagerState {
    fn default() -> Self {
        ManagerState {
            display_mode_enabled: false,
            are_key_tips_enabled: true,
            handlers: Vec::new(),
        }
    }
}

thread_local! {
    static STATE: RefCell<ManagerState> = RefCell::new(ManagerState::default());
    static NEXT_TOKEN: Cell<u64> = const { Cell::new(1) };
}

/// `AccessKeyManager.IsDisplayModeEnabled` (:108-113): true when any content root on this
/// thread is in display mode.
pub fn is_display_mode_enabled() -> bool {
    STATE.with(|state| state.borrow().display_mode_enabled)
}

/// `AccessKeyManager.EnterDisplayMode(XamlRoot)` (:118-131): enters display mode on `xaml_root`.
pub fn enter_display_mode(xaml_root: &XamlRoot) {
    crate::access_keys::enter_access_key_mode(xaml_root.state());
}

/// `AccessKeyManager.ExitDisplayMode()` (:140-170): exits display mode for every content root
/// on this thread.
pub fn exit_display_mode() {
    for root_state in live_root_states() {
        crate::access_keys::exit_access_key_mode_state(&root_state);
    }
}

/// `AccessKeyManager.AreKeyTipsEnabled` (:173-188): defaults to true.
pub fn are_key_tips_enabled() -> bool {
    STATE.with(|state| state.borrow().are_key_tips_enabled)
}

/// `AccessKeyManager.AreKeyTipsEnabled = value` (:190-196). Turning KeyTips off clears every
/// shown KeyTip (`KeyTipManager::SetAreKeyTipsEnabled`, KeyTipManager.cpp:659-671).
pub fn set_are_key_tips_enabled(value: bool) {
    let changed = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let changed = state.are_key_tips_enabled != value;
        state.are_key_tips_enabled = value;
        changed
    });
    if changed && !value {
        crate::key_tip_manager::reset_all_live_roots();
    }
}

/// Back to the state of a new thread, for an app that ends: no handler, no display mode, KeyTips on.
pub(crate) fn reset() {
    STATE.take();
}

/// Adds a handler for `AccessKeyManager.IsDisplayModeEnabledChanged`; returns its token for
/// [`remove_is_display_mode_enabled_changed`].
pub fn add_is_display_mode_enabled_changed(
    handler: DisplayModeChangedFn,
    ctx: *mut c_void,
) -> HandlerToken {
    let token = HandlerToken(NEXT_TOKEN.with(|next| {
        let token = next.get();
        next.set(token + 1);
        token
    }));
    STATE.with(|state| {
        state.borrow_mut().handlers.push(DisplayModeHandlerRecord {
            token,
            handler,
            ctx,
        })
    });
    token
}

/// Removes the handler registered under `token`. Returns whether a handler was removed.
pub fn remove_is_display_mode_enabled_changed(token: HandlerToken) -> bool {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(index) = state.handlers.iter().position(|r| r.token == token) else {
            return false;
        };
        state.handlers.remove(index);
        true
    })
}

/// `AccessKeys::UpdateIsDisplayModeEnabled` + `AKOnIsActiveChanged`'s event raise
/// (AccessKeyManager_partial.cpp:19-89): recomputes the thread-wide value from every content
/// root and raises `IsDisplayModeEnabledChanged` only when it changed. Called after a root's
/// mode container toggles, with no borrow held.
pub(crate) fn on_root_active_changed() {
    let is_display_mode_enabled = live_root_states()
        .iter()
        .any(|root_state| root_state.ak_export().borrow().is_active());

    let handlers: Vec<(DisplayModeChangedFn, *mut c_void)> = STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.display_mode_enabled == is_display_mode_enabled {
            return Vec::new();
        }
        state.display_mode_enabled = is_display_mode_enabled;
        state
            .handlers
            .iter()
            .map(|record| (record.handler, record.ctx))
            .collect()
    });

    for (handler, ctx) in handlers {
        if let Some(_nested) = handler_nesting::enter(
            Raised::Text("The handlers of AccessKeyManager.IsDisplayModeEnabledChanged keep calling each other."),
            handler as usize,
            ctx.addr(),
            None,
            Listener::App,
        ) {
            handler(ctx);
        }
    }
}
