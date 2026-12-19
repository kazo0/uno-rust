//! `Microsoft.UI.Xaml.Automation.Peers.ButtonAutomationPeer`: the peer `Button.
//! OnCreateAutomationPeer` returns, with the Invoke pattern (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ButtonAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/ButtonAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ButtonAutomationPeer
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleButton.cs
//!
//! Derives from `ButtonBaseAutomationPeer` (the name falls back to the string content).
//! `GetPatternCore` (:59-75) returns the peer for `PatternInterface.Invoke`; `GetClassNameCore`
//! is `"Button"` (:77-85) and the control type `Button` (:87-91). `Invoke` (:93-112) fails with
//! `ElementNotEnabled` on a disabled owner and otherwise runs `ProgrammaticClick` (the virtual
//! `OnClick`: invoke event, `Click`, command, flyout). The peer holds its owner weakly; the
//! constructor needs an owner, so the type is not registered for activation by name (07-10).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_BUTTONAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::uia_pattern_provider::{InvokeProviderFns, PATTERN_INVOKE, PatternProviders};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, ButtonBaseAutomationPeer,
    FrameworkElementAutomationPeer,
};
use crate::button::{ButtonBase, is_enabled};

/// `AutomationControlType.Button`.
const CONTROL_TYPE_BUTTON: i64 = 0;

static INVOKE: InvokeProviderFns = InvokeProviderFns { invoke };

static PATTERNS: PatternProviders = PatternProviders { invoke: Some(&INVOKE), ..PatternProviders::NONE };

static BUTTON_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static BUTTON_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BUTTONAUTOMATIONPEER),
    base: Some(ButtonBaseAutomationPeer::class_vtable()),
    overrides: Some(&BUTTON_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (ButtonAutomationPeer_Partial.cpp:59-75).
fn get_pattern_core(peer: &Strong<DependencyObject>, pattern: i64) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_INVOKE).then(|| peer.clone()))
}

/// `GetClassNameCore` (ButtonAutomationPeer_Partial.cpp:77-85).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("Button".to_owned())
}

/// `GetAutomationControlTypeCore` (ButtonAutomationPeer_Partial.cpp:87-91).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_BUTTON)
}

/// `InvokeImpl` (ButtonAutomationPeer_Partial.cpp:93-112).
fn invoke(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    // `IsEnabled` here is the coerced value, so a command that cannot execute disables too.
    if !AutomationPeer::is_enabled(peer)? || !is_enabled(&owner) {
        return Err(AutomationError::ElementNotEnabled);
    }
    ButtonBase::programmatic_click(&owner);
    Ok(())
}

/// `Button::OnCreateAutomationPeer` (Button_Partial.cpp:93-112).
pub(crate) fn on_create_automation_peer(button: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(button, &BUTTON_AUTOMATION_PEER_VTABLE))
}
