//! `SplitViewLightDismissAutomationPeer`: the internal peer of `SplitView`'s light-dismiss layer
//! with the `Invoke` pattern (CTRL-02, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SplitViewLightDismissAutomationPeer_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/SplitView_Partial.cpp (OnApplyTemplate factory index)
//!
//! XamlOM declares the class `internal` at the pin (08-01 note), so the vtable borrows the
//! `FrameworkElementAutomationPeer` TypeIndex and is never registered, like `ToolTipAutomationPeer`.
//! WinUI assigns the peer to the `LightDismissLayer` template part by its automation-peer factory
//! index (`SplitView_Partial.cpp:103-107`); the per-element factory index is not in the Phase 7
//! peer cache, so [`SplitViewLightDismissAutomationPeer::create`] builds the peer for the layer
//! part directly and the SplitView's `OnApplyTemplate` exposes that part (`LightDismissLayer`).
//!
//! `GetPatternCore` returns the peer for `PatternInterface.Invoke` when the owning SplitView's
//! pane `CanLightDismiss` (SplitViewLightDismissAutomationPeer_Partial.cpp:15-31); `InvokeImpl`
//! closes the pane (`TryCloseLightDismissiblePane`, :69-90). The peer reports class name
//! `"SplitViewLightDismiss"`, control type `Button`, name `"Light dismiss"` and automation id
//! `"LightDismiss"` (:33-67).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_FRAMEWORKELEMENTAUTOMATIONPEER;
use uno_props::namescope;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::uia_pattern_provider::{InvokeProviderFns, PATTERN_INVOKE, PatternProviders};
use crate::automation::{
    AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::layout_controls::split_view;

/// `AutomationControlType.Button`.
const CONTROL_TYPE_BUTTON: i64 = 0;

/// `UIA_LIGHTDISMISS_NAME` (localized resource string).
const LIGHT_DISMISS_NAME: &str = "Light dismiss";

static INVOKE: InvokeProviderFns = InvokeProviderFns { invoke };

static PATTERNS: PatternProviders = PatternProviders {
    invoke: Some(&INVOKE),
    ..PatternProviders::NONE
};

static SPLIT_VIEW_LIGHT_DISMISS_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(get_class_name_core),
    get_automation_control_type_core: Some(get_automation_control_type_core),
    get_name_core: Some(get_name_core),
    get_automation_id_core: Some(get_automation_id_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static SPLIT_VIEW_LIGHT_DISMISS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENTAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&SPLIT_VIEW_LIGHT_DISMISS_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// The `SplitView` whose `LightDismissLayer` the peer's owner is a template member of.
fn split_view_for(peer: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    let owner = FrameworkElementAutomationPeer::owner(peer).ok()?;
    let templated_parent = namescope::templated_parent(&owner)?;
    split_view::is_split_view(&templated_parent).then_some(templated_parent)
}

/// `SplitViewLightDismissAutomationPeer::IsLightDismissEnabled` (:92-111).
fn is_light_dismiss_enabled(peer: &Strong<DependencyObject>) -> bool {
    split_view_for(peer).is_some_and(|split_view| split_view::can_light_dismiss(&split_view))
}

/// `GetPatternCore` (SplitViewLightDismissAutomationPeer_Partial.cpp:15-31): the peer for
/// `Invoke` while the pane can light dismiss; otherwise the base (no pattern).
fn get_pattern_core(
    peer: &Strong<DependencyObject>,
    pattern: i64,
) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_INVOKE && is_light_dismiss_enabled(peer)).then(|| peer.clone()))
}

/// `GetClassNameCore` (:33-39).
fn get_class_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("SplitViewLightDismiss".to_owned())
}

/// `GetAutomationControlTypeCore` (:41-47).
fn get_automation_control_type_core(_peer: &Strong<DependencyObject>) -> AutomationResult<i64> {
    Ok(CONTROL_TYPE_BUTTON)
}

/// `GetNameCore` (:49-55): `UIA_LIGHTDISMISS_NAME`.
fn get_name_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok(LIGHT_DISMISS_NAME.to_owned())
}

/// `GetAutomationIdCore` (:57-67).
fn get_automation_id_core(_peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    Ok("LightDismiss".to_owned())
}

/// `InvokeImpl` (:69-90): a light dismiss closes the SplitView's pane.
fn invoke(peer: &Strong<DependencyObject>) -> AutomationResult<()> {
    if let Some(split_view) = split_view_for(peer)
        && split_view::can_light_dismiss(&split_view)
    {
        split_view::try_close_light_dismissible_pane(&split_view);
    }
    Ok(())
}

/// Entry points for the internal `SplitViewLightDismissAutomationPeer`.
pub struct SplitViewLightDismissAutomationPeer;

impl SplitViewLightDismissAutomationPeer {
    /// Creates the peer for `light_dismiss_layer` (the SplitView template's `LightDismissLayer`
    /// part, whose templated parent is the SplitView).
    pub fn create(light_dismiss_layer: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        FrameworkElementAutomationPeer::create_with_vtable(light_dismiss_layer, &SPLIT_VIEW_LIGHT_DISMISS_VTABLE)
    }
}
