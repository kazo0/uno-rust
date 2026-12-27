//! `Microsoft.UI.Xaml.Automation.Peers.FlyoutPresenterAutomationPeer`: the peer
//! `FlyoutPresenter.OnCreateAutomationPeer` returns (CTRL-04, A11Y-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FlyoutPresenterAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/FlyoutPresenterAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.FlyoutPresenterAutomationPeer
//!
//! WinUI returns the peer for `PatternInterface.Invoke`, but its class does not implement
//! `IInvokeProvider`, so a client's `Invoke` fails there. Uno implements it: `Invoke` hides the
//! flyout. The port follows Uno, and reports `ElementNotAvailable` once the flyout is closed.
//! The constructor needs an owner, so the type is not registered for activation by name (07-10).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_FLYOUTPRESENTERAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::uia_pattern_provider::{InvokeProviderFns, PATTERN_INVOKE, PatternProviders};
use crate::automation::{
    AutomationError, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::flyout_base;
use crate::flyout_presenter::{FlyoutPresenter, owner_flyout};

/// `AutomationControlType.Pane`.
const CONTROL_TYPE_PANE: i64 = 33;

static INVOKE: InvokeProviderFns = InvokeProviderFns { invoke };

static PATTERNS: PatternProviders = PatternProviders { invoke: Some(&INVOKE), ..PatternProviders::NONE };

static FLYOUT_PRESENTER_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_id_core: Some(get_automation_id_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static FLYOUT_PRESENTER_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FLYOUTPRESENTERAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&FLYOUT_PRESENTER_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (FlyoutPresenterAutomationPeer_Partial.cpp:54-72).
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_INVOKE).then(|| peer.clone()))
}

/// `GetClassNameCore` (:74-82).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("Flyout".to_owned())
}

/// `GetAutomationIdCore` (:84-106): the base id, else the name of the flyout
/// (`FlyoutPresenter::GetOwnerName`, FlyoutPresenter_partial.cpp:165-184).
fn get_automation_id_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let id = FrameworkElementAutomationPeer::get_automation_id_core(peer)?;
    if !id.is_empty() {
        return Ok(id);
    }
    let presenter = FrameworkElementAutomationPeer::owner(peer)?;
    Ok(owner_flyout(&presenter)
        .and_then(|flyout| uno_props::namescope::name_of(&flyout))
        .unwrap_or_default())
}

/// `GetAutomationControlTypeCore` (:108-116).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_PANE)
}

/// Uno's `Invoke` (FlyoutPresenterAutomationPeer.cs:52-55).
fn invoke(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    let presenter = FrameworkElementAutomationPeer::owner(peer)?;
    let flyout = owner_flyout(&presenter)
        .filter(|flyout| flyout_base::is_open(flyout))
        .ok_or(AutomationError::ElementNotAvailable)?;
    flyout_base::hide(&flyout);
    Ok(())
}

/// `FlyoutPresenter::OnCreateAutomationPeer` (FlyoutPresenter_partial.cpp:35-57).
pub(crate) fn on_create_automation_peer(
    presenter: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    FlyoutPresenterAutomationPeer::create(presenter).ok()
}

/// Entry points for `Microsoft.UI.Xaml.Automation.Peers.FlyoutPresenterAutomationPeer`.
pub struct FlyoutPresenterAutomationPeer;

impl FlyoutPresenterAutomationPeer {
    /// `CreateInstanceWithOwner` (FlyoutPresenterAutomationPeer_Partial.cpp:11-52): the peer for
    /// `owner`, or `InvalidArgument` when it is not a `FlyoutPresenter`.
    pub fn create(owner: &Strong<DependencyObject>) -> AutomationResult<Strong<DependencyObject>> {
        if !FlyoutPresenter::is_flyout_presenter(owner) {
            return Err(AutomationError::InvalidArgument);
        }
        Ok(FrameworkElementAutomationPeer::create_with_vtable(
            owner,
            &FLYOUT_PRESENTER_AUTOMATION_PEER_VTABLE,
        ))
    }
}
