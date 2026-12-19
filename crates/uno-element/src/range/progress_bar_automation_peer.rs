//! `Microsoft.UI.Xaml.Automation.Peers.ProgressBarAutomationPeer`: the peer
//! `ProgressBar.OnCreateAutomationPeer` returns, with the RangeValue pattern (CTRL-02, CTRL-04).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/ProgressBar/ProgressBarAutomationPeer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ProgressBar/ProgressBarAutomationPeer.mux.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.ProgressBarAutomationPeer
//!
//! Derives from `RangeBaseAutomationPeer` (ProgressBar.idl:54). `GetPatternCore` (:19-35)
//! returns the peer for RangeValue unless the bar is indeterminate; `GetClassNameCore` (:37-40)
//! is the fully qualified `hstring_name_of<ProgressBar>`; `GetNameCore` (:42-63) prefixes the
//! en-US `ProgressBarErrorStatus`/`ProgressBarPausedStatus`/`ProgressBarIndeterminateStatus`
//! resource ("Error"/"Paused"/"Busy", Strings/en-us/Resources.resw) to the element name; the
//! control type is `ProgressBar` (:65-68). The `IRangeValueProvider` (:82-111 and
//! ProgressBarAutomationPeer.h:22-23) reports `IsReadOnly` true and NaN `SmallChange`/
//! `LargeChange`, and `SetValue` writes `Value` through RangeBase's validation and coercion.
//! The constructor needs an owner, so the type is not registered for activation by name.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_PROGRESSBARAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject};

use crate::automation::uia_pattern_provider::{PATTERN_RANGE_VALUE, PatternProviders, RangeValueProviderFns};
use crate::automation::{AutomationError, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer};
use crate::range::progress_bar::ProgressBar;
use crate::scrolling::{RangeBase, RangeBaseAutomationPeer};

/// `AutomationControlType.ProgressBar`.
const CONTROL_TYPE_PROGRESS_BAR: i64 = 12;

static RANGE_VALUE: RangeValueProviderFns = RangeValueProviderFns {
    is_read_only: |_| Ok(true),
    large_change: |_| Ok(f64::NAN),
    maximum: |peer| owner_value(peer, RangeBase::maximum),
    minimum: |peer| owner_value(peer, RangeBase::minimum),
    set_value,
    small_change: |_| Ok(f64::NAN),
    value: |peer| owner_value(peer, RangeBase::value),
};

static PATTERNS: PatternProviders = PatternProviders { range_value: Some(&RANGE_VALUE), ..PatternProviders::NONE };

static PROGRESS_BAR_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    get_class_name_core: Some(|_| Ok("Microsoft.UI.Xaml.Controls.ProgressBar".to_owned())),
    get_name_core: Some(get_name_core),
    get_automation_control_type_core: Some(|_| Ok(CONTROL_TYPE_PROGRESS_BAR)),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

static PROGRESS_BAR_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PROGRESSBARAUTOMATIONPEER),
    base: Some(RangeBaseAutomationPeer::class_vtable()),
    overrides: Some(&PROGRESS_BAR_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn owner_value(peer: &Strong<DependencyObject>, read: fn(&DependencyObject) -> f64) -> AutomationResult<f64> {
    Ok(read(&*FrameworkElementAutomationPeer::owner(peer)?))
}

/// `GetPatternCore` (:19-35).
fn get_pattern_core(peer: &Strong<DependencyObject>, pattern: i64) -> AutomationResult<Option<Strong<DependencyObject>>> {
    if pattern != PATTERN_RANGE_VALUE {
        return Ok(None);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    Ok((!ProgressBar::is_indeterminate(&owner)).then(|| peer.clone()))
}

/// `GetNameCore` (:42-63).
fn get_name_core(peer: &Strong<DependencyObject>) -> AutomationResult<String> {
    let name = FrameworkElementAutomationPeer::get_name_core(peer)?;
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    let status = if ProgressBar::show_error(&owner) {
        "Error"
    } else if ProgressBar::show_paused(&owner) {
        "Paused"
    } else if ProgressBar::is_indeterminate(&owner) {
        "Busy"
    } else {
        return Ok(name);
    };
    Ok(format!("{status}{name}"))
}

/// `SetValue` (:108-111): `put_Value`, which rejects a non-finite value.
fn set_value(peer: &Strong<DependencyObject>, value: f64) -> AutomationResult<()> {
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    RangeBase::set_value(&owner, value).map_err(|_| AutomationError::InvalidArgument)
}

/// `ProgressBar::OnCreateAutomationPeer` (ProgressBar.cpp:30-33).
pub(super) fn on_create_automation_peer(bar: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(bar, &PROGRESS_BAR_AUTOMATION_PEER_VTABLE))
}
