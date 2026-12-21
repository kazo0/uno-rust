//! `Microsoft.UI.Xaml.Controls.Primitives.RangeBase`: the value-in-a-range base of `ScrollBar`,
//! `Slider` and `ProgressBar` (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/RangeBase_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/RangeBase.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/RangeBase.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.RangeBase
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/RangeBase/RangeBaseTests.cs
//!
//! - `EnsureValidDoubleValue` (RangeBase_Partial.cpp:212-224): NaN and infinities are rejected
//!   for `Minimum`, `Maximum`, `Value`, `SmallChange` and `LargeChange` (`validate_set`,
//!   `InvalidValue`), before anything is stored (T-07-22).
//! - `GetDefaultValue2` (:66-88): `Maximum` and `LargeChange` default to 1, `SmallChange` to 0.1.
//! - `CRangeBase::SetValue` (RangeBase.cpp:77-184) runs in the `coerce_value` hook, which
//!   replaces the stored value: a `Value` write records the uncoerced value and stores it
//!   clamped to `[Minimum, Maximum]`; a `Minimum` that contracts the range first raises
//!   `Maximum` to it when needed and re-coerces `Value`, then stores; a `Maximum` that contracts
//!   is kept at least `Minimum`, re-coerces `Value` first, then stores. An expanding change is
//!   stored first and `Value` is re-coerced from the uncoerced value afterwards (in the
//!   property-changed hook). The dependent writes go straight to the store at the property's
//!   current base source (`SetDoubleValueHelper`). Reapplying the original request against
//!   pending bounds keeps public writes from callbacks on the normal coercion path.
//! - `OnPropertyChanged2`/`HandlePropertyChanged` (:90-158) first raise the peer's RangeValue
//!   `PropertyChanged` event when a listener exists (getting or creating the peer), then call
//!   the overridables
//!   `OnMinimumChanged`/`OnMaximumChanged`/`OnValueChanged` ([`RangeBaseOverrides`]); the base
//!   `OnValueChanged` (:161-182) raises `ValueChanged` with [`RangeBaseValueChangedEventArgs`].
//!
//! The control has no template parts or visual states of its own. Automation:
//! `OnCreateAutomationPeer` (:185-208) returns a `RangeBaseAutomationPeer`
//! (`range_base_automation_peer.rs`).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_RANGEBASE_VALUECHANGED, PROP_RANGEBASE_LARGECHANGE, PROP_RANGEBASE_MAXIMUM, PROP_RANGEBASE_MINIMUM,
    PROP_RANGEBASE_SMALLCHANGE, PROP_RANGEBASE_VALUE, TYPE_RANGEBASE,
};
use uno_props::events::raise_direct_event;
use uno_props::{
    BaseSource, ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Value,
};

use crate::automation::automation_event_sink::EVENT_PROPERTY_CHANGED;
use crate::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use crate::control::{CONTROL_VTABLE, ControlData, control_drain_class_data, create_control_with};
use crate::routed_event::EventIndex;
use crate::scrolling::range_base_automation_peer::RangeBaseAutomationPeer;

pub(crate) static RANGE_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RANGEBASE),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_range_base),
    validate_set: Some(range_base_validate_set),
    coerce_value: Some(range_base_coerce_value),
    on_property_changed: Some(range_base_property_changed),
    default_value: Some(range_base_default_value),
    for_each_child: CONTROL_VTABLE.for_each_child,
    drain_class_data: Some(control_drain_class_data),
    on_create_automation_peer: Some(super::range_base_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// `RangeBaseValueChangedEventArgs`, carried in the `RoutedEventArgs` payload of
/// `ValueChanged`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct RangeBaseValueChangedEventArgs {
    /// `OldValue`.
    pub old_value: f64,
    /// `NewValue`.
    pub new_value: f64,
}

/// `OnMinimumChanged(old, new)` / `OnMaximumChanged` / `OnValueChanged`.
pub type RangeChangedFn = fn(&Strong<DependencyObject>, f64, f64);

/// The `RangeBase` overridables, on a subclass's `overrides` slot. A `None` slot inherits:
/// the base `OnMinimumChanged`/`OnMaximumChanged` do nothing and the base `OnValueChanged`
/// raises `ValueChanged` ([`RangeBase::on_value_changed_base`]).
pub struct RangeBaseOverrides {
    pub on_minimum_changed: Option<RangeChangedFn>,
    pub on_maximum_changed: Option<RangeChangedFn>,
    pub on_value_changed: Option<RangeChangedFn>,
}

impl RangeBaseOverrides {
    /// A table that overrides nothing.
    pub const NONE: RangeBaseOverrides =
        RangeBaseOverrides { on_minimum_changed: None, on_maximum_changed: None, on_value_changed: None };
}

/// Per-RangeBase state (`CRangeBase` members), stored in `ControlData::extra`.
pub(crate) struct RangeBaseData {
    /// `m_uncoercedValue`: the last requested `Value` before clamping.
    uncoerced_value: f64,
    /// Bounds being contracted before their store commits, including enclosing writes.
    pending: (f64, f64),
    /// A subclass's own state (`ScrollBar`'s template parts), since `ControlData::extra`
    /// holds this struct.
    pub(crate) subclass: Option<Box<dyn std::any::Any>>,
}

/// Runs `f` on the subclass state of type `T` stored in a RangeBase's [`RangeBaseData`].
pub(crate) fn with_subclass_data<T: 'static, R>(object: &DependencyObject, f: impl FnOnce(&mut T) -> R) -> Option<R> {
    with_range_data(object, |data| data.subclass.as_mut()?.downcast_mut::<T>().map(f)).flatten()
}

fn create_range_base(type_index: TypeIndex) -> Strong<DependencyObject> {
    RangeBase::create_with_vtable(type_index, &RANGE_BASE_VTABLE)
}

fn get(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn with_range_data<R>(object: &DependencyObject, f: impl FnOnce(&mut RangeBaseData) -> R) -> Option<R> {
    object
        .class_data_mut::<ControlData, _>(|data| data.extra.as_mut()?.downcast_mut::<RangeBaseData>().map(f))
        .flatten()
}

const UNBOUNDED: (f64, f64) = (f64::MIN, f64::MAX);

fn pending_bounds(object: &DependencyObject) -> (f64, f64) {
    with_range_data(object, |data| data.pending).unwrap_or(UNBOUNDED)
}

/// While a contraction dispatches dependent changes, callbacks see the old stored bound.
/// Their writes must satisfy both it and the pending bound. A raised Minimum wins over
/// a pending Maximum, just as it does over an already stored Maximum.
struct Contraction<'a> {
    object: &'a DependencyObject,
    previous: (f64, f64),
}

impl<'a> Contraction<'a> {
    fn enter(object: &'a DependencyObject, min: f64, max: f64) -> Self {
        let previous = with_range_data(object, |data| std::mem::replace(&mut data.pending, (min, max))).unwrap_or(UNBOUNDED);
        Self { object, previous }
    }
}

impl Drop for Contraction<'_> {
    fn drop(&mut self) {
        with_range_data(self.object, |data| data.pending = self.previous);
    }
}

/// `SetDoubleValueHelper(nullptr, ...)` (RangeBase.cpp:18-48): keep the current base source.
fn set_dependent(object: &DependencyObject, property: u32, value: f64) {
    let property = PropertyIndex(property);
    let _ = match object.base_value_source(property) {
        source @ (BaseSource::Style | BaseSource::BuiltInStyle) => {
            object.set_value_with_source(property, Value::F64(value), source)
        }
        // A coercion keeps a TemplateBinding (the Fluent ScrollBar's `Value="{TemplateBinding
        // VerticalOffset}"`, ScrollViewer_themeresources.xaml:211): the coerced value is written at
        // the template-bound level, as Uno's coercion leaves the binding in place.
        _ if object.read_local_value(property) == uno_props::LocalValue::TemplateBound => {
            object.set_template_bound(property, Value::F64(value))
        }
        _ => object.set_value(property, Value::F64(value)),
    };
}

/// Reapply the original request, so clamping never replaces the remembered Value.
fn coerce_and_set_value(object: &DependencyObject) {
    let requested = with_range_data(object, |data| data.uncoerced_value).unwrap_or(0.0);
    set_dependent(object, PROP_RANGEBASE_VALUE, requested);
}

/// `EnsureValidDoubleValue` on the five double properties (RangeBase_Partial.cpp:11-64).
fn range_base_validate_set(object: &DependencyObject, property: PropertyIndex, value: &Value) -> Result<(), PropertyError> {
    if matches!(
        property.0,
        PROP_RANGEBASE_MINIMUM | PROP_RANGEBASE_MAXIMUM | PROP_RANGEBASE_VALUE | PROP_RANGEBASE_SMALLCHANGE | PROP_RANGEBASE_LARGECHANGE
    ) && matches!(value, Value::F64(v) if !v.is_finite())
    {
        return Err(PropertyError::InvalidValue);
    }
    // The base chain's validation (the nearest hook, as `validate_class` finds it).
    let mut class = Some(&CONTROL_VTABLE);
    while let Some(current) = class {
        if let Some(validate) = current.validate_set {
            return validate(object, property, value);
        }
        class = current.base;
    }
    Ok(())
}

/// `CRangeBase::SetValue` (RangeBase.cpp:77-184): the value to store, after the writes a
/// contracting range makes first.
fn range_base_coerce_value(object: &DependencyObject, property: PropertyIndex, value: Value) -> Value {
    let Value::F64(requested) = value else { return value };
    match property.0 {
        PROP_RANGEBASE_VALUE => {
            let (pending_min, pending_max) = with_range_data(object, |data| {
                data.uncoerced_value = requested;
                data.pending
            }).unwrap_or(UNBOUNDED);
            let min = get(object, PROP_RANGEBASE_MINIMUM).max(pending_min);
            let max = get(object, PROP_RANGEBASE_MAXIMUM).min(pending_max);
            Value::F64(requested.min(max).max(min))
        }
        PROP_RANGEBASE_MINIMUM => {
            if requested > get(object, PROP_RANGEBASE_MINIMUM) {
                let (pending_min, pending_max) = pending_bounds(object);
                let _contraction = Contraction::enter(object, requested.max(pending_min), pending_max);
                if requested > get(object, PROP_RANGEBASE_MAXIMUM) {
                    set_dependent(object, PROP_RANGEBASE_MAXIMUM, requested);
                }
                coerce_and_set_value(object);
            }
            value
        }
        PROP_RANGEBASE_MAXIMUM => {
            if requested >= get(object, PROP_RANGEBASE_MAXIMUM) {
                return value;
            }
            let (pending_min, pending_max) = pending_bounds(object);
            let max = requested.max(pending_min).max(get(object, PROP_RANGEBASE_MINIMUM));
            let _contraction = Contraction::enter(object, pending_min, max.min(pending_max));
            coerce_and_set_value(object);
            // A ValueChanged handler may have raised Minimum before this store commits.
            Value::F64(max.max(get(object, PROP_RANGEBASE_MINIMUM)))
        }
        _ => value,
    }
}

/// `GetDefaultValue2` (RangeBase_Partial.cpp:66-88).
fn range_base_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_RANGEBASE_LARGECHANGE | PROP_RANGEBASE_MAXIMUM => Some(Value::F64(1.0)),
        PROP_RANGEBASE_SMALLCHANGE => Some(Value::F64(0.1)),
        _ => None,
    }
}

fn as_f64(value: &Value) -> f64 {
    match value {
        Value::F64(value) => *value,
        _ => 0.0,
    }
}

fn overridable(object: &Strong<DependencyObject>, pick: fn(&RangeBaseOverrides) -> Option<RangeChangedFn>) -> Option<RangeChangedFn> {
    object.class().overrides_chain::<RangeBaseOverrides>().find_map(pick)
}

/// `OnPropertyChanged2`/`HandlePropertyChanged` (RangeBase_Partial.cpp:90-158), then the
/// expanding-range re-coercion of `CRangeBase::SetValue` (RangeBase.cpp:108-115, :146-155).
fn range_base_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let property = change.property.0;
    if !matches!(property, PROP_RANGEBASE_MINIMUM | PROP_RANGEBASE_MAXIMUM | PROP_RANGEBASE_VALUE) {
        return;
    }
    let Some(range) = Weak::from_ref(object).upgrade() else { return };
    let (old, new) = (as_f64(&change.old_value), as_f64(&change.new_value));
    // `HandlePropertyChanged`: the peer's event first, only when a client listens.
    if AutomationPeer::listener_exists(EVENT_PROPERTY_CHANGED)
        && let Some(peer) = FrameworkElementAutomationPeer::create_peer_for_element(&range)
        && RangeBaseAutomationPeer::is_range_base_peer(&peer)
    {
        let raise = match property {
            PROP_RANGEBASE_MINIMUM => RangeBaseAutomationPeer::raise_minimum_property_changed_event,
            PROP_RANGEBASE_MAXIMUM => RangeBaseAutomationPeer::raise_maximum_property_changed_event,
            _ => RangeBaseAutomationPeer::raise_value_property_changed_event,
        };
        raise(&peer, old, new);
    }
    match property {
        PROP_RANGEBASE_MINIMUM => {
            if let Some(hook) = overridable(&range, |table| table.on_minimum_changed) {
                hook(&range, old, new);
            }
        }
        PROP_RANGEBASE_MAXIMUM => {
            if let Some(hook) = overridable(&range, |table| table.on_maximum_changed) {
                hook(&range, old, new);
            }
        }
        _ => overridable(&range, |table| table.on_value_changed).unwrap_or(RangeBase::on_value_changed_base)(
            &range, old, new,
        ),
    }
    // A Minimum crossing the old Maximum sets Maximum first, then reapplies Value
    // itself after all Maximum notifications have returned (RangeBase.cpp:118-134).
    let dependent_maximum = property == PROP_RANGEBASE_MAXIMUM && old < pending_bounds(object).0;
    if property != PROP_RANGEBASE_VALUE && !dependent_maximum {
        coerce_and_set_value(object);
    }
}

/// Fraction of the usable track occupied by a determinate indicator or a Slider.
/// Finite opposite endpoints can overflow their difference. Halving all three
/// operands is exact at these magnitudes and keeps both differences finite.
pub(crate) fn layout_fraction(min: f64, max: f64, value: f64) -> f64 {
    if max <= min || value <= min {
        return 0.0;
    }
    if value >= max {
        return 1.0;
    }
    let span = max - min;
    if span.is_finite() {
        (value - min) / span
    } else {
        (value * 0.5 - min * 0.5) / (max * 0.5 - min * 0.5)
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.RangeBase` (abstract: created only
/// through a subclass).
pub struct RangeBase;

impl RangeBase {
    /// The class vtable, the base of `ScrollBar` and the other range controls.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RANGE_BASE_VTABLE
    }

    /// Allocates a RangeBase-shaped object with a subclass `vtable` whose chain reaches
    /// [`RangeBase::class_vtable`].
    pub fn create_with_vtable(type_index: TypeIndex, vtable: &'static ClassVTable) -> Strong<DependencyObject> {
        Self::create_with_subclass_data(type_index, vtable, None)
    }

    /// [`RangeBase::create_with_vtable`] with the subclass's own state, read back through
    /// `with_subclass_data`.
    pub(crate) fn create_with_subclass_data(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        subclass: Option<Box<dyn std::any::Any>>,
    ) -> Strong<DependencyObject> {
        let range = create_control_with(type_index, vtable);
        range.class_data_mut::<ControlData, _>(|data| {
            data.extra = Some(Box::new(RangeBaseData { uncoerced_value: 0.0, pending: UNBOUNDED, subclass }));
        });
        range
    }

    /// `Minimum`.
    pub fn minimum(range: &DependencyObject) -> f64 {
        get(range, PROP_RANGEBASE_MINIMUM)
    }

    /// `Maximum`.
    pub fn maximum(range: &DependencyObject) -> f64 {
        get(range, PROP_RANGEBASE_MAXIMUM)
    }

    /// `Value`.
    pub fn value(range: &DependencyObject) -> f64 {
        get(range, PROP_RANGEBASE_VALUE)
    }

    /// `SmallChange`.
    pub fn small_change(range: &DependencyObject) -> f64 {
        get(range, PROP_RANGEBASE_SMALLCHANGE)
    }

    /// `LargeChange`.
    pub fn large_change(range: &DependencyObject) -> f64 {
        get(range, PROP_RANGEBASE_LARGECHANGE)
    }

    /// `put_Minimum`.
    pub fn set_minimum(range: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        range.set_value(PropertyIndex(PROP_RANGEBASE_MINIMUM), Value::F64(value))
    }

    /// `put_Maximum`.
    pub fn set_maximum(range: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        range.set_value(PropertyIndex(PROP_RANGEBASE_MAXIMUM), Value::F64(value))
    }

    /// `put_Value`.
    pub fn set_value(range: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        range.set_value(PropertyIndex(PROP_RANGEBASE_VALUE), Value::F64(value))
    }

    /// `RangeBase::OnValueChangedImpl` (RangeBase_Partial.cpp:161-182): raises `ValueChanged`.
    pub fn on_value_changed_base(range: &Strong<DependencyObject>, old_value: f64, new_value: f64) {
        let mut args = RoutedEventArgs::new();
        args.set_payload(RangeBaseValueChangedEventArgs { old_value, new_value });
        raise_direct_event(range, EventIndex(EVENT_RANGEBASE_VALUECHANGED), &mut args);
    }
}
