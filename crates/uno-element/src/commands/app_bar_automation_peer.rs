//! `Microsoft.UI.Xaml.Automation.Peers.AppBarAutomationPeer`: the peer `AppBar` and
//! `CommandBar` report, with the Toggle, ExpandCollapse and (while open) Window patterns
//! (CTRL-02, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/AppBarAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/AppBar/AppBarAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.AppBarAutomationPeer
//!
//! WinUI has no `CommandBarAutomationPeer`: `CommandBar` inherits `AppBar::OnCreateAutomationPeer`
//! (AppBar_Partial.cpp:1099-1117), so a CommandBar reports this peer. `GetPatternCore` (:62-92)
//! returns the peer for ExpandCollapse and Toggle, and for Window while the bar is open;
//! `GetClassNameCore` is `"ApplicationBar"` and the control type `AppBar`. `Toggle` flips
//! `IsOpen`; `ToggleState` is On while open; `Expand`/`Collapse` set `IsOpen`;
//! `ExpandCollapseState` follows `IsOpen`; the Window members report a modal, top-most,
//! non-resizable running window and `Close`/`SetVisualState`/`WaitForInputIdle` do nothing.
//! `RaiseToggleStatePropertyChangedEvent` and `RaiseExpandCollapseAutomationEvent` are raised by
//! `AppBar::OnIsOpenChangedForAutomation` (AppBar_Partial.cpp:1055-1097).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_APPBARAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject, Value};

use super::app_bar::{is_open, put_is_open};
use crate::automation::automation_event_sink::{EVENT_PROPERTY_CHANGED, automation_property};
use crate::automation::uia_pattern_provider::{
    ExpandCollapseProviderFns, PATTERN_EXPAND_COLLAPSE, PATTERN_TOGGLE, PATTERN_WINDOW, PatternProviders,
    ToggleProviderFns, WindowProviderFns,
};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::buttons::toggle_button_automation_peer::{TOGGLE_STATE_OFF, TOGGLE_STATE_ON, convert_to_toggle_state};

/// `AutomationControlType.AppBar`.
const CONTROL_TYPE_APP_BAR: i64 = 40;
/// `ExpandCollapseState` values.
const EXPAND_COLLAPSE_COLLAPSED: i64 = 0;
const EXPAND_COLLAPSE_EXPANDED: i64 = 1;
/// `WindowInteractionState.Running` and `WindowVisualState.Normal`.
const WINDOW_INTERACTION_RUNNING: i64 = 0;
const WINDOW_VISUAL_STATE_NORMAL: i64 = 0;

static TOGGLE: ToggleProviderFns = ToggleProviderFns { toggle, toggle_state };
static EXPAND_COLLAPSE: ExpandCollapseProviderFns = ExpandCollapseProviderFns { collapse, expand, expand_collapse_state };
static WINDOW: WindowProviderFns = WindowProviderFns {
    close: |_| Ok(()),
    interaction_state: |_| Ok(WINDOW_INTERACTION_RUNNING),
    is_modal: |_| Ok(true),
    is_topmost: |_| Ok(true),
    maximizable: |_| Ok(false),
    minimizable: |_| Ok(false),
    set_visual_state: |_, _| Ok(()),
    visual_state: |_| Ok(WINDOW_VISUAL_STATE_NORMAL),
    wait_for_input_idle: |_, _| Ok(false),
};

static PATTERNS: PatternProviders = PatternProviders {
    toggle: Some(&TOGGLE),
    expand_collapse: Some(&EXPAND_COLLAPSE),
    window: Some(&WINDOW),
    ..PatternProviders::NONE
};

static APP_BAR_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static APP_BAR_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPBARAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&APP_BAR_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (AppBarAutomationPeer_Partial.cpp:62-92).
fn get_pattern_core(peer: &Strong<DependencyObject>, pattern: i64) -> AutomationResult<Option<Strong<DependencyObject>>> {
    let window = pattern == PATTERN_WINDOW && is_open(&*FrameworkElementAutomationPeer::owner(peer)?);
    if pattern == PATTERN_EXPAND_COLLAPSE || pattern == PATTERN_TOGGLE || window {
        Ok(Some(peer.clone()))
    } else {
        // `FrameworkElementAutomationPeer` implements no pattern itself.
        Ok(None)
    }
}

fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("ApplicationBar".to_owned())
}

fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_APP_BAR)
}

fn enabled_owner(peer: &Strong<DependencyObject>) -> AutomationResult<Strong<DependencyObject>> {
    if !AutomationPeer::is_enabled(peer)? {
        return Err(AutomationError::ElementNotEnabled);
    }
    FrameworkElementAutomationPeer::owner(peer)
}

/// `ToggleImpl`.
fn toggle(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let owner = enabled_owner(peer)?;
    put_is_open(&owner, !is_open(&owner));
    Ok(())
}

/// `get_ToggleStateImpl`.
fn toggle_state(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(if is_open(&owner) { TOGGLE_STATE_ON } else { TOGGLE_STATE_OFF })
}

/// `ExpandImpl`.
fn expand(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    put_is_open(&*enabled_owner(peer)?, true);
    Ok(())
}

/// `CollapseImpl`.
fn collapse(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    put_is_open(&*enabled_owner(peer)?, false);
    Ok(())
}

/// `get_ExpandCollapseStateImpl`.
fn expand_collapse_state(peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(if is_open(&owner) { EXPAND_COLLAPSE_EXPANDED } else { EXPAND_COLLAPSE_COLLAPSED })
}

/// `AppBar::OnIsOpenChangedForAutomation` (AppBar_Partial.cpp:1055-1097): with a
/// `PropertyChanged` listener, the peer raises the `ToggleState` change
/// (`RaiseToggleStatePropertyChangedEvent`) and the `ExpandCollapseState` change
/// (`RaiseExpandCollapseAutomationEvent`).
pub(crate) fn on_is_open_changed_for_automation(owner: &Strong<DependencyObject>, old: &Value, new: &Value) {
    if !AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED) {
        return;
    }
    let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(owner) else { return };
    if peer.type_index() != TypeIndex(TYPE_APPBARAUTOMATIONPEER) {
        return;
    }
    let (old_toggle, new_toggle) = (convert_to_toggle_state(old), convert_to_toggle_state(new));
    if old_toggle != new_toggle {
        AutomationPeer::raise_property_changed_event(
            &peer,
            automation_property::TOGGLE_STATE,
            &Value::Enum(old_toggle),
            &Value::Enum(new_toggle),
        );
    }
    let open = matches!(new, Value::Bool(true));
    let (old_state, new_state) = if open {
        (EXPAND_COLLAPSE_COLLAPSED, EXPAND_COLLAPSE_EXPANDED)
    } else {
        (EXPAND_COLLAPSE_EXPANDED, EXPAND_COLLAPSE_COLLAPSED)
    };
    AutomationPeer::raise_property_changed_event(
        &peer,
        automation_property::EXPAND_COLLAPSE_STATE,
        &Value::Enum(old_state),
        &Value::Enum(new_state),
    );
}

/// `AppBar::OnCreateAutomationPeer` (AppBar_Partial.cpp:1099-1117).
pub(crate) fn on_create_automation_peer(bar: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(bar, &APP_BAR_AUTOMATION_PEER_VTABLE))
}
