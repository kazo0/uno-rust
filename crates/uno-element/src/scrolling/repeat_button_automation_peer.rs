//! `Microsoft.UI.Xaml.Automation.Peers.RepeatButtonAutomationPeer`: the peer
//! `RepeatButton.OnCreateAutomationPeer` returns, with the Invoke pattern (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RepeatButtonAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/RepeatButtonAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.RepeatButtonAutomationPeer
//!
//! Derives from `ButtonBaseAutomationPeer` (its `GetNameCore` falls back to the content).
//! `GetPatternCore` (:59-75) returns the peer itself for `PatternInterface.Invoke` and defers to
//! the base otherwise (no base peer on this chain provides a pattern, so that is `None`);
//! `GetClassNameCore` is `"RepeatButton"` (:77-85) and `GetAutomationControlTypeCore` is
//! `AutomationControlType.Button` (:87-91). `Invoke` (:93-113) fails with `ElementNotEnabled` on
//! a disabled owner and otherwise runs `ButtonBase::ProgrammaticClick` (the virtual `OnClick`,
//! so the `InvokePatternOnInvoked` event and `Click` follow). The constructor needs an owner, so
//! the type is not registered for activation by name (07-10 rule).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_REPEATBUTTONAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::uia_pattern_provider::{InvokeProviderFns, PATTERN_INVOKE, PatternProviders};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, ButtonBaseAutomationPeer,
    FrameworkElementAutomationPeer,
};
use crate::button::ButtonBase;

/// `AutomationControlType.Button`.
const CONTROL_TYPE_BUTTON: i64 = 0;

static INVOKE: InvokeProviderFns = InvokeProviderFns { invoke };

static PATTERNS: PatternProviders = PatternProviders { invoke: Some(&INVOKE), ..PatternProviders::NONE };

static REPEAT_BUTTON_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static REPEAT_BUTTON_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_REPEATBUTTONAUTOMATIONPEER),
    base: Some(ButtonBaseAutomationPeer::class_vtable()),
    overrides: Some(&REPEAT_BUTTON_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (RepeatButtonAutomationPeer_Partial.cpp:59-75).
fn get_pattern_core(peer: &Strong<DependencyObject>, pattern: i64) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_INVOKE).then(|| peer.clone()))
}

/// `GetClassNameCore` (RepeatButtonAutomationPeer_Partial.cpp:77-85).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("RepeatButton".to_owned())
}

/// `GetAutomationControlTypeCore` (RepeatButtonAutomationPeer_Partial.cpp:87-91).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_BUTTON)
}

/// `InvokeImpl` (RepeatButtonAutomationPeer_Partial.cpp:93-113).
fn invoke(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    if !AutomationPeer::is_enabled(peer)? {
        return Err(AutomationError::ElementNotEnabled);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    ButtonBase::on_click(&owner);
    Ok(())
}

/// `RepeatButton::OnCreateAutomationPeer` (RepeatButton_Partial.cpp:472-491).
pub(super) fn on_create_automation_peer(button: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(button, &REPEAT_BUTTON_AUTOMATION_PEER_VTABLE))
}
