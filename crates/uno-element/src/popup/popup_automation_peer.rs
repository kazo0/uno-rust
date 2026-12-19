//! `PopupAutomationPeer`: the peer `Popup.OnCreateAutomationPeer` returns, with the UIA Window
//! pattern (A11Y-01, SC5).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PopupAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Popup_Partial.cpp
//!
//! XamlOM declares the class `internal` (tracking/deviations/07-10-internal-automation-peers.md):
//! the vtable borrows the `FrameworkElementAutomationPeer` TypeIndex and is never registered.
//!
//! - `GetPatternCore` (:23-55) returns the peer itself for `PatternInterface.Window` when
//!   `Popup::GetShouldUIAPeerExposeWindowPattern` (Popup_Partial.cpp:916-931) holds:
//!   `IsLightDismissEnabled || IsContentDialog || IsSubMenu`. The port has no sub-menu popup
//!   flag, so `IsLightDismissEnabled` and `IsContentDialog` decide.
//! - `GetClassNameCore` is `"Popup"`, `GetNameCore` falls back to the `UIA_POPUP_NAME` resource
//!   ("Popup"), and the control type is `Window` (:57-92).
//! - Window pattern (:94-230): `IsModal`, `IsTopmost` and `InteractionState` read `IsOpen`
//!   (Running when open, Closing otherwise) and fail with `ElementNotEnabled` on a disabled
//!   peer; `Maximizable`/`Minimizable` are false; `VisualState` is Normal; `SetVisualState` and
//!   `WaitForInputIdle` do nothing. `Close` is `Popup::LightDismiss(FocusState.Pointer)`
//!   (Popup_Partial.cpp:601-619). The peer holds the popup weakly, so a dropped popup fails with
//!   `ElementNotAvailable`; `Close` on a popup that is already closed fails the same way (T-07-13)
//!   where WinUI's `Close` would be a no-op.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_FRAMEWORKELEMENTAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::uia_pattern_provider::{PATTERN_WINDOW, PatternProviders, WindowProviderFns};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult,
    FrameworkElementAutomationPeer,
};
use crate::focus_events::FocusState;
use crate::popup;

/// `AutomationControlType.Window`.
const CONTROL_TYPE_WINDOW: i64 = 32;
/// `WindowInteractionState.Running` / `Closing`.
const INTERACTION_RUNNING: i64 = 0;
const INTERACTION_CLOSING: i64 = 1;
/// `WindowVisualState.Normal`.
const VISUAL_STATE_NORMAL: i64 = 0;

type Peer = Strong<DependencyObject>;

static WINDOW_PROVIDER: WindowProviderFns = WindowProviderFns {
    close,
    interaction_state,
    is_modal: is_open_checked,
    is_topmost: is_open_checked,
    maximizable: no,
    minimizable: no,
    set_visual_state,
    visual_state,
    wait_for_input_idle,
};

static PATTERNS: PatternProviders = PatternProviders {
    window: Some(&WINDOW_PROVIDER),
    ..PatternProviders::NONE
};

static POPUP_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_name_core: Some(get_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static POPUP_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENTAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&POPUP_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (:23-55).
fn get_pattern_core(peer: &Peer, pattern: i64) -> AutomationResult<Option<Peer>> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    if pattern == PATTERN_WINDOW
        && (popup::is_light_dismiss_enabled(&owner) || popup::is_content_dialog(&owner))
    {
        return Ok(Some(peer.clone()));
    }
    Ok(None)
}

/// `GetClassNameCore` (:57-66).
fn get_class_name_core(_peer: &Peer) -> AutomationResult<String> {
    Ok("Popup".to_owned())
}

/// `GetNameCore` (:68-84): the element name, else `UIA_POPUP_NAME`.
fn get_name_core(peer: &Peer) -> AutomationResult<String> {
    let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
    Ok(if name.is_empty() { "Popup".to_owned() } else { name })
}

/// `GetAutomationControlTypeCore` (:86-94).
fn get_automation_control_type_core(_peer: &Peer) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_WINDOW)
}

/// The enabled check every Window member but the constant ones starts with.
fn enabled_owner(peer: &Peer) -> AutomationResult<Peer> {
    if !AutomationPeer::is_enabled(peer)? {
        return Err(AutomationError::ElementNotEnabled);
    }
    FrameworkElementAutomationPeer::owner(peer)
}

/// `get_IsModalImpl` / `get_IsTopmostImpl` (:96-140): `IsOpen`.
fn is_open_checked(peer: &Peer) -> AutomationResult<bool> {
    Ok(popup::is_open(&*enabled_owner(peer)?))
}

/// `get_MaximizableImpl` / `get_MinimizableImpl` (:142-158).
fn no(_peer: &Peer) -> AutomationResult<bool> {
    Ok(false)
}

/// `get_InteractionStateImpl` (:160-190).
fn interaction_state(peer: &Peer) -> AutomationResult<i64> {
    Ok(if popup::is_open(&*enabled_owner(peer)?) {
        INTERACTION_RUNNING
    } else {
        INTERACTION_CLOSING
    })
}

/// `get_VisualStateImpl` (:192-200).
fn visual_state(_peer: &Peer) -> AutomationResult<i64> {
    Ok(VISUAL_STATE_NORMAL)
}

/// `CloseImpl` (:202-219): `Popup::LightDismiss(FocusState_Pointer)`.
fn close(peer: &Peer) -> AutomationResult<()> {
    let owner = enabled_owner(peer)?;
    if !popup::is_open(&owner) {
        return Err(AutomationError::ElementNotAvailable);
    }
    popup::set_focus_state_after_closing(&owner, FocusState::Pointer);
    popup::set_open(&owner, false);
    Ok(())
}

/// `SetVisualStateImpl` (:221-224): `S_FALSE`, nothing changes.
fn set_visual_state(_peer: &Peer, _state: i64) -> AutomationResult<()> {
    Ok(())
}

/// `WaitForInputIdleImpl` (:226-229): returns without setting the result (false).
fn wait_for_input_idle(_peer: &Peer, _milliseconds: i32) -> AutomationResult<bool> {
    Ok(false)
}

/// `Popup::OnCreateAutomationPeer` (Popup_Partial.cpp:361-374).
pub(super) fn on_create_automation_peer(popup: &Peer) -> Option<Peer> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(
        popup,
        &POPUP_AUTOMATION_PEER_VTABLE,
    ))
}
