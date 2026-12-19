//! `Microsoft.UI.Xaml.Automation.Peers.RangeBaseAutomationPeer`: the peer `RangeBase.
//! OnCreateAutomationPeer` returns, with the RangeValue pattern (CTRL-04, A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RangeBaseAutomationPeer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/Peers/RangeBaseAutomationPeer.cs
//! Implements: Microsoft.UI.Xaml.Automation.Peers.RangeBaseAutomationPeer
//!
//! - `GetPatternCore` (:65-81): the peer itself for `PatternInterface.RangeValue`; otherwise the
//!   base chain, which provides no pattern (`None`).
//! - `IRangeValueProvider` ([`RangeValueProviderFns`]): `Value`/`Minimum`/`Maximum`/
//!   `SmallChange`/`LargeChange` read the owner (:114-193); `IsReadOnly` is `!IsEnabledCore`
//!   (:128-137); `SetValue` (:83-112) fails with `ElementNotEnabled` on a disabled peer and with
//!   `InvalidArgument` outside `[Minimum, Maximum]` (and for NaN, which `put_Value` rejects),
//!   then writes `Value` through the owner's coercion (T-07-22).
//! - `RaiseMinimumPropertyChangedEvent`/`RaiseMaximumPropertyChangedEvent`/
//!   `RaiseValuePropertyChangedEvent` (:195-305) raise `PropertyChanged` for the RangeValue
//!   properties when a listener exists; `RangeBase`'s property-changed hook calls them.
//!
//! Not ported: the value-event throttling (`EnableValueChangedEventThrottling`/
//! `ForceRaiseValuePropertyChangedEvent`, :247-270), which only MediaTransportControls turns on
//! and which times itself with a wall clock. The constructor needs an owner, so the type is not
//! registered for activation by name (07-10 rule).

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::TYPE_RANGEBASEAUTOMATIONPEER;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::automation::automation_event_sink::{AutomationPropertyId, EVENT_PROPERTY_CHANGED, automation_property};
use crate::automation::uia_pattern_provider::{PATTERN_RANGE_VALUE, PatternProviders, RangeValueProviderFns};
use crate::automation::{
    AutomationError, AutomationPeer, AutomationPeerOverrides, AutomationResult, FrameworkElementAutomationPeer,
};
use crate::scrolling::range_base::RangeBase;

/// `AutomationPropertiesEnum::MaximumProperty` (winui@14364e6c
/// src/dxaml/xcp/components/metadata/inc/EnumDefs.g.h, RangeValue `MaximumProperty` = 40).
const MAXIMUM_PROPERTY: AutomationPropertyId = 40;
/// `AutomationPropertiesEnum::MinimumProperty` (= 41).
const MINIMUM_PROPERTY: AutomationPropertyId = 41;

static RANGE_VALUE: RangeValueProviderFns = RangeValueProviderFns {
    is_read_only,
    large_change: |peer| owner_value(peer, RangeBase::large_change),
    maximum: |peer| owner_value(peer, RangeBase::maximum),
    minimum: |peer| owner_value(peer, RangeBase::minimum),
    set_value,
    small_change: |peer| owner_value(peer, RangeBase::small_change),
    value: |peer| owner_value(peer, RangeBase::value),
};

static PATTERNS: PatternProviders = PatternProviders { range_value: Some(&RANGE_VALUE), ..PatternProviders::NONE };

static RANGE_BASE_AUTOMATION_PEER_OVERRIDES: AutomationPeerOverrides = AutomationPeerOverrides {
    get_pattern_core: Some(get_pattern_core),
    patterns: Some(&PATTERNS),
    ..AutomationPeerOverrides::NONE
};

pub(crate) static RANGE_BASE_AUTOMATION_PEER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RANGEBASEAUTOMATIONPEER),
    base: Some(FrameworkElementAutomationPeer::class_vtable()),
    overrides: Some(&RANGE_BASE_AUTOMATION_PEER_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `GetPatternCore` (RangeBaseAutomationPeer_Partial.cpp:65-81).
fn get_pattern_core(peer: &Strong<DependencyObject>, pattern: i64) -> AutomationResult<Option<Strong<DependencyObject>>> {
    Ok((pattern == PATTERN_RANGE_VALUE).then(|| peer.clone()))
}

/// The `get_*Impl` getters (RangeBaseAutomationPeer_Partial.cpp:114-193): the owner's value.
fn owner_value(peer: &Strong<DependencyObject>, read: fn(&DependencyObject) -> f64) -> AutomationResult<f64> {
    Ok(read(&*FrameworkElementAutomationPeer::owner(peer)?))
}

/// `get_IsReadOnlyImpl` (RangeBaseAutomationPeer_Partial.cpp:128-137).
fn is_read_only(peer: &Strong<DependencyObject>) -> AutomationResult<bool> {
    Ok(!AutomationPeer::is_enabled_core(peer)?)
}

/// `SetValueImpl` (RangeBaseAutomationPeer_Partial.cpp:83-112).
fn set_value(peer: &Strong<DependencyObject>, value: f64) -> AutomationResult<()> {
    if !AutomationPeer::is_enabled(peer)? {
        return Err(AutomationError::ElementNotEnabled);
    }
    let owner = FrameworkElementAutomationPeer::owner(peer)?;
    if value < RangeBase::minimum(&owner) || value > RangeBase::maximum(&owner) {
        return Err(AutomationError::InvalidArgument);
    }
    RangeBase::set_value(&owner, value).map_err(|_| AutomationError::InvalidArgument)
}

fn raise(peer: &Strong<DependencyObject>, property: AutomationPropertyId, old: f64, new: f64) {
    if AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED) {
        AutomationPeer::raise_property_changed_event(peer, property, &Value::F64(old), &Value::F64(new));
    }
}

/// Entry points for `RangeBaseAutomationPeer`.
pub struct RangeBaseAutomationPeer;

impl RangeBaseAutomationPeer {
    /// The class vtable, the base of `ScrollBarAutomationPeer` and the other range peers.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RANGE_BASE_AUTOMATION_PEER_VTABLE
    }

    /// Whether `peer` is a `RangeBaseAutomationPeer` (or derived): `RangeBase`'s
    /// `HandlePropertyChanged` casts its peer to one (RangeBase_Partial.cpp:149-151).
    pub fn is_range_base_peer(peer: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_RANGEBASEAUTOMATIONPEER), peer.type_index())
    }

    /// `RaiseMinimumPropertyChangedEvent` (RangeBaseAutomationPeer_Partial.cpp:195-219).
    pub fn raise_minimum_property_changed_event(peer: &Strong<DependencyObject>, old: f64, new: f64) {
        raise(peer, MINIMUM_PROPERTY, old, new);
    }

    /// `RaiseMaximumPropertyChangedEvent` (RangeBaseAutomationPeer_Partial.cpp:221-245).
    pub fn raise_maximum_property_changed_event(peer: &Strong<DependencyObject>, old: f64, new: f64) {
        raise(peer, MAXIMUM_PROPERTY, old, new);
    }

    /// `RaiseValuePropertyChangedEvent`/`ReportValuePropertyChangedEvent`
    /// (RangeBaseAutomationPeer_Partial.cpp:272-324), without the MediaTransportControls
    /// throttling.
    pub fn raise_value_property_changed_event(peer: &Strong<DependencyObject>, old: f64, new: f64) {
        raise(peer, automation_property::RANGE_VALUE_VALUE, old, new);
    }
}

/// `RangeBase::OnCreateAutomationPeer` (RangeBase_Partial.cpp:185-208).
pub(super) fn on_create_automation_peer(range: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create_with_vtable(range, &RANGE_BASE_AUTOMATION_PEER_VTABLE))
}
