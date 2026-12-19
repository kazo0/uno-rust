//! `Microsoft.UI.Xaml.Automation.Peers.HyperlinkButtonAutomationPeer`: the peer
//! `HyperlinkButton.OnCreateAutomationPeer` returns, with the Invoke pattern (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/HyperlinkButtonAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/HyperlinkButtonAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.HyperlinkButtonAutomationPeer
//!
//! Derives from `ButtonBaseAutomationPeer`. `GetPatternCore` returns the peer for
//! `PatternInterface.Invoke`; `GetClassNameCore` is `"Hyperlink"` and the control type
//! `Hyperlink`; `Invoke` fails with `ElementNotEnabled` on a disabled owner and otherwise runs
//! `ProgrammaticClick` (the virtual `OnClick`, which launches `NavigateUri`). The peer holds its
//! owner weakly; the constructor needs an owner, so the type is not registered for activation.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_HYPERLINKBUTTONAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::uia_pattern_provider::{InvokeProviderFns, PATTERN_INVOKE, PatternProviders};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, ButtonBaseAutomationPeer,
    FrameworkElementAutomationPeer,
};
use crate::button::{ButtonBase, is_enabled};

/// `AutomationControlType.Hyperlink`.
const CONTROL_TYPE_HYPERLINK: i64 = 5;

static INVOKE: InvokeProviderFns = InvokeProviderFns { invoke };

static PATTERNS: PatternProviders = PatternProviders { invoke: Some(&INVOKE), ..PatternProviders::NONE };

static HYPERLINK_BUTTON_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static HYPERLINK_BUTTON_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_HYPERLINKBUTTONAUTOMATIONPEER),
    base: Some(ButtonBaseAutomationPeer::class_vtable()),
    overrides: Some(&HYPERLINK_BUTTON_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore`.
fn get_pattern_core(peer: &Strong<DependencyObject>, pattern: i64) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_INVOKE).then(|| peer.clone()))
}

/// `GetClassNameCore`.
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("Hyperlink".to_owned())
}

/// `GetAutomationControlTypeCore`.
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_HYPERLINK)
}

/// `InvokeImpl`.
fn invoke(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    if !AutomationPeer::is_enabled(peer)? || !is_enabled(&owner) {
        return Err(AutomationError::ElementNotEnabled);
    }
    ButtonBase::programmatic_click(&owner);
    Ok(())
}

/// `HyperlinkButton::OnCreateAutomationPeer` (HyperLinkButton_Partial.cpp:114-133).
pub(super) fn on_create_automation_peer(button: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(button, &HYPERLINK_BUTTON_AUTOMATION_PEER_VTABLE))
}
