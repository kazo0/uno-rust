//! `Microsoft.UI.Xaml.Automation.Peers.ProgressRingAutomationPeer`: the peer
//! `ProgressRing.OnCreateAutomationPeer` returns, with the RangeValue pattern (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/ProgressRing/ProgressRingAutomationPeer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ProgressRing/ProgressRingAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ProgressRingAutomationPeer
//!
//! Derives from `FrameworkElementAutomationPeer` and implements `IRangeValueProvider`
//! (ProgressRing.idl:72). `GetPatternCore` (:18-33) returns the peer for RangeValue unless the
//! ring is indeterminate; `GetClassNameCore` (:35-38) is the fully qualified
//! `hstring_name_of<ProgressRing>`; `GetNameCore` (:40-60) prefixes the en-US
//! `ProgressRingIndeterminateStatus` resource ("Busy", Strings/en-us/Resources.resw) and a space
//! to the name of an active indeterminate ring; the control type is `ProgressBar` (:62-65) and
//! the localized control type the `ProgressRingName` resource ("ProgressRing", :67-70). The
//! provider (:72-101, ProgressRingAutomationPeer.h:23) reports `IsReadOnly` true and NaN
//! `SmallChange`/`LargeChange`; `SetValue` writes `Value` through the ring's coercion. The
//! constructor needs an owner, so the type is not registered for activation by name.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_PROGRESSRINGAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::uia_pattern_provider::{PATTERN_RANGE_VALUE, PatternProviders, RangeValueProviderFns};
use crate::automation::{AutomationError, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer};
use crate::range::progress_ring::ProgressRing;

/// `AutomationControlType.ProgressBar`.
const CONTROL_TYPE_PROGRESS_BAR: i64 = 12;

static RANGE_VALUE: RangeValueProviderFns = RangeValueProviderFns {
    is_read_only: |_| Ok(true),
    large_change: |_| Ok(f64::NAN),
    maximum: |peer| owner_value(peer, ProgressRing::maximum),
    minimum: |peer| owner_value(peer, ProgressRing::minimum),
    set_value,
    small_change: |_| Ok(f64::NAN),
    value: |peer| owner_value(peer, ProgressRing::value),
};

static PATTERNS: PatternProviders = PatternProviders { range_value: Some(&RANGE_VALUE), ..PatternProviders::NONE };

static PROGRESS_RING_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(|_| Ok("Microsoft.UI.Xaml.Controls.ProgressRing".to_owned())),
    get_name_core: Some(get_name_core),
    get_automation_control_type_core: Some(|_| Ok(CONTROL_TYPE_PROGRESS_BAR)),
    get_localized_control_type_core: Some(|_| Ok("ProgressRing".to_owned())),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static PROGRESS_RING_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PROGRESSRINGAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&PROGRESS_RING_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn owner_value(peer: &Strong<DependencyObject>, read: fn(&DependencyObject) -> f64) -> AutomationResult<f64> {
    Ok(read(&*FrameworkElementAutomationPeer::owner(peer)?))
}

/// `GetPatternCore` (:18-33).
fn get_pattern_core(peer: &Strong<DependencyObject>, pattern: i64) -> AutomationResult<Option<Strong<DependencyObject>>> {
    if pattern != PATTERN_RANGE_VALUE {
        return Ok(None);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok((!ProgressRing::is_indeterminate(&owner)).then(|| peer.clone()))
}

/// `GetNameCore` (:40-60).
fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    if ProgressRing::is_active(&owner) && ProgressRing::is_indeterminate(&owner) {
        return Ok(format!("Busy {name}"));
    }
    Ok(name)
}

/// `SetValue` (:98-101).
fn set_value(peer: &Strong<DependencyObject>, value: f64) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    ProgressRing::set_value(&owner, value).map_err(|_| AutomationError::InvalidArgument)
}

/// `ProgressRing::OnCreateAutomationPeer` (ProgressRing.cpp:37-40).
pub(super) fn on_create_automation_peer(ring: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(ring, &PROGRESS_RING_AUTOMATION_PEER_VTABLE))
}

/// `new ProgressRingAutomationPeer(owner)` (:13-16).
pub fn create(owner: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    FrameworkElementAutomationPeer::create_with_vtable(owner, &PROGRESS_RING_AUTOMATION_PEER_VTABLE)
}
