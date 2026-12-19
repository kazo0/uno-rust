//! `Microsoft.UI.Xaml.Controls.ProgressRing`: the circular busy/progress indicator (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/ProgressRing/ProgressRing.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ProgressRing/ProgressRing.cs
//! Implements: Microsoft.UI.Xaml.Controls.ProgressRing
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ProgressRing.cs
//!
//! `ProgressRing` is a `Control` with its own `Value`/`Minimum`/`Maximum` (ProgressRing.idl:17-64),
//! not a `RangeBase`.
//! - The constructor (:22-35) stores a fresh `ProgressRingTemplateSettings` and listens to its
//!   own `SizeChanged` and `Loaded`.
//! - `OnApplyTemplate` (:42-52) runs `UpdateStates` (its `LayoutRoot` and `LottiePlayer`
//!   lookups only feed the Lottie player, below);
//!   `OnIsActivePropertyChanged`/`OnIsIndeterminatePropertyChanged` (:142-150) and `OnLoaded`
//!   (:69-72) update the states too.
//! - `OnValuePropertyChanged`/`OnMaximumPropertyChanged`/`OnMinimumPropertyChanged` (:153-210)
//!   coerce through `CoerceMinimum`/`CoerceMaximum`/`CoerceValue` (:402-442) under the
//!   `m_rangeBasePropertyUpdating` guard: an out-of-range value is moved to the nearest bound
//!   (a NaN value is left as is, as in WinUI), so no write recurses or panics.
//! - `UpdateStates` (:327-364): `Active`/`DeterminateActive` and `AccessibilityView=Content` while
//!   active, else `Inactive` and `AccessibilityView=Raw`.
//! - `ApplyTemplateSettings` (:366-400) on `SizeChanged`: `EllipseDiameter` 10% of the width (+1
//!   at 40 px or less), `EllipseOffset` (0, width/2 - diameter, 0, 0), `MaxSideLength` the width,
//!   in single precision as WinUI computes them.
//! - `OnCreateAutomationPeer` (:37-40) returns a `ProgressRingAutomationPeer`
//!   (`progress_ring_automation_peer.rs`).
//!
//! Not ported (`tracking/deviations/08-03-progress-ring-lottie.md`): the Lottie player. WinUI
//! draws the ring with the `LottiePlayer` `AnimatedVisualPlayer` part and its generated
//! `ProgressRingDeterminate`/`ProgressRingIndeterminate` visuals (`SetAnimatedVisualPlayerSource`,
//! `UpdateLottieProgress`, the Foreground/Background colour hooks, :54-140 and :212-325, and the
//! `DeterminateSource`/`IndeterminateSource` preview properties). `AnimatedVisualPlayer` is
//! REND-05 (v2) and not in the API model, so the template's player is not created and the ring
//! paints only what the rest of its template paints.

use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_PROGRESSRING_ISACTIVE, PROP_PROGRESSRING_ISINDETERMINATE,
    PROP_PROGRESSRING_MAXIMUM, PROP_PROGRESSRING_MINIMUM, PROP_PROGRESSRING_TEMPLATESETTINGS,
    PROP_PROGRESSRING_VALUE, TYPE_PROGRESSRING,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, RoutedEventArgs, Value};
use uno_types::Thickness;

use crate::automation::automation_properties;
use crate::control::{CONTROL_VTABLE, ControlData, control_drain_class_data, create_control_with};
use crate::event_manager::add_handler_record;
use crate::framework_element::FrameworkElement;
use crate::range::progress_ring_template_settings::ProgressRingTemplateSettings;
use crate::visual_state_manager::VisualStateManager;

static PROGRESS_RING_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PROGRESSRING),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_progress_ring),
    on_property_changed: Some(progress_ring_property_changed),
    default_value: Some(progress_ring_default_value),
    for_each_child: CONTROL_VTABLE.for_each_child,
    drain_class_data: Some(control_drain_class_data),
    on_apply_template: Some(progress_ring_on_apply_template),
    on_create_automation_peer: Some(super::progress_ring_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// `AccessibilityView.Raw` / `Content`.
const ACCESSIBILITY_VIEW_RAW: i64 = 0;
const ACCESSIBILITY_VIEW_CONTENT: i64 = 2;

/// Per-ring state (`ProgressRing` members, ProgressRing.h:56-63).
#[derive(Default)]
struct ProgressRingData {
    /// `m_rangeBasePropertyUpdating`.
    range_property_updating: bool,
}

fn with_data<R>(ring: &DependencyObject, f: impl FnOnce(&mut ProgressRingData) -> R) -> Option<R> {
    ring.class_data_mut::<ControlData, _>(|data| {
        data.extra.as_mut().and_then(|extra| extra.downcast_mut::<ProgressRingData>()).map(f)
    })
    .flatten()
}

fn create_progress_ring(type_index: TypeIndex) -> Strong<DependencyObject> {
    let ring = create_control_with(type_index, &PROGRESS_RING_VTABLE);
    ring.class_data_mut::<ControlData, _>(|data| data.extra = Some(Box::new(ProgressRingData::default())));
    let _ = ring.set_value_internal(
        PropertyIndex(PROP_PROGRESSRING_TEMPLATESETTINGS),
        Value::Object(ProgressRingTemplateSettings::create()),
    );
    add_handler_record(&ring, FrameworkElement::SIZE_CHANGED, on_size_changed, std::ptr::null_mut(), None, false);
    add_handler_record(&ring, FrameworkElement::LOADED, on_loaded, std::ptr::null_mut(), None, false);
    ring
}

/// The IDL defaults (ProgressRing.idl:21-61): `IsActive` and `IsIndeterminate` true, `Maximum`
/// 100.
fn progress_ring_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_PROGRESSRING_ISACTIVE | PROP_PROGRESSRING_ISINDETERMINATE => Some(Value::Bool(true)),
        PROP_PROGRESSRING_MAXIMUM => Some(Value::F64(100.0)),
        _ => None,
    }
}

fn get_f64(object: &DependencyObject, property: u32) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn set_f64(object: &DependencyObject, property: u32, value: f64) {
    // Re-setting a value the object already accepted cannot fail validation.
    let _ = object.set_value(PropertyIndex(property), Value::F64(value));
}

/// `OnApplyTemplate` (:42-52).
fn progress_ring_on_apply_template(ring: &Strong<DependencyObject>) {
    update_states(ring);
}

extern "C" fn on_size_changed(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    apply_template_settings(sender);
}

extern "C" fn on_loaded(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    update_states(sender);
}

/// The IDL property-changed callbacks (:142-210).
fn progress_ring_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTROL_VTABLE.find_property_changed() {
        base(object, change);
    }
    let coerce: fn(&DependencyObject) = match change.property.0 {
        PROP_PROGRESSRING_ISACTIVE | PROP_PROGRESSRING_ISINDETERMINATE => return update_states(object),
        PROP_PROGRESSRING_VALUE => |_| {},
        PROP_PROGRESSRING_MAXIMUM => coerce_minimum,
        PROP_PROGRESSRING_MINIMUM => coerce_maximum,
        _ => return,
    };
    if with_data(object, |data| std::mem::replace(&mut data.range_property_updating, true)).unwrap_or(true) {
        return;
    }
    coerce(object);
    coerce_value(object);
    with_data(object, |data| data.range_property_updating = false);
}

/// `CoerceMinimum` (:402-409).
fn coerce_minimum(ring: &DependencyObject) {
    let max = get_f64(ring, PROP_PROGRESSRING_MAXIMUM);
    if get_f64(ring, PROP_PROGRESSRING_MINIMUM) > max {
        set_f64(ring, PROP_PROGRESSRING_MINIMUM, max);
    }
}

/// `CoerceMaximum` (:411-418).
fn coerce_maximum(ring: &DependencyObject) {
    let min = get_f64(ring, PROP_PROGRESSRING_MINIMUM);
    if get_f64(ring, PROP_PROGRESSRING_MAXIMUM) < min {
        set_f64(ring, PROP_PROGRESSRING_MAXIMUM, min);
    }
}

/// `CoerceValue` (:420-442).
fn coerce_value(ring: &DependencyObject) {
    let value = get_f64(ring, PROP_PROGRESSRING_VALUE);
    let (min, max) = (get_f64(ring, PROP_PROGRESSRING_MINIMUM), get_f64(ring, PROP_PROGRESSRING_MAXIMUM));
    if !value.is_nan() && !(value >= min && value <= max) {
        set_f64(ring, PROP_PROGRESSRING_VALUE, if value > max { max } else { min });
    }
}

/// `UpdateStates` (:327-364), without the Lottie player calls.
fn update_states(ring: &DependencyObject) {
    let Some(ring) = Weak::from_ref(ring).upgrade() else { return };
    let view = if ProgressRing::is_active(&ring) {
        let state = if ProgressRing::is_indeterminate(&ring) { "Active" } else { "DeterminateActive" };
        VisualStateManager::go_to_state(&ring, state, true);
        ACCESSIBILITY_VIEW_CONTENT
    } else {
        VisualStateManager::go_to_state(&ring, "Inactive", true);
        ACCESSIBILITY_VIEW_RAW
    };
    // An enum attached property: the write cannot fail validation.
    let _ = automation_properties::set_accessibility_view(&ring, view);
}

/// `ApplyTemplateSettings` (:366-400).
fn apply_template_settings(ring: &DependencyObject) {
    let Some(settings) = ProgressRing::template_settings(ring) else { return };
    let actual_width = get_f64(ring, PROP_FRAMEWORKELEMENT_ACTUALWIDTH);
    let (width, diameter, anchor) = if actual_width != 0.0 {
        let width = actual_width as f32;
        let additive = if width <= 40.0 { 1.0f32 } else { 0.0 };
        let diameter = width * 0.1 + additive;
        (width, diameter, width * 0.5 - diameter)
    } else {
        (0.0, 0.0, 0.0)
    };
    ProgressRingTemplateSettings::set(
        &settings,
        f64::from(diameter),
        Thickness { left: 0.0, top: f64::from(anchor), right: 0.0, bottom: 0.0 },
        f64::from(width),
    );
}

/// `Microsoft.UI.Xaml.Controls.ProgressRing`.
pub struct ProgressRing;

impl ProgressRing {
    /// The class vtable (`TYPE_PROGRESSRING`, base `Control`).
    pub const fn class_vtable() -> &'static ClassVTable {
        &PROGRESS_RING_VTABLE
    }

    /// `ProgressRing()`.
    pub fn create() -> Strong<DependencyObject> {
        create_progress_ring(TypeIndex(TYPE_PROGRESSRING))
    }

    /// `IsActive`.
    pub fn is_active(ring: &DependencyObject) -> bool {
        matches!(ring.get_value(PropertyIndex(PROP_PROGRESSRING_ISACTIVE)), Value::Bool(true))
    }

    /// `put_IsActive`.
    pub fn set_is_active(ring: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        ring.set_value(PropertyIndex(PROP_PROGRESSRING_ISACTIVE), Value::Bool(value))
    }

    /// `IsIndeterminate`.
    pub fn is_indeterminate(ring: &DependencyObject) -> bool {
        matches!(ring.get_value(PropertyIndex(PROP_PROGRESSRING_ISINDETERMINATE)), Value::Bool(true))
    }

    /// `put_IsIndeterminate`.
    pub fn set_is_indeterminate(ring: &DependencyObject, value: bool) -> Result<(), PropertyError> {
        ring.set_value(PropertyIndex(PROP_PROGRESSRING_ISINDETERMINATE), Value::Bool(value))
    }

    /// `Value`.
    pub fn value(ring: &DependencyObject) -> f64 {
        get_f64(ring, PROP_PROGRESSRING_VALUE)
    }

    /// `put_Value`.
    pub fn set_value(ring: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        ring.set_value(PropertyIndex(PROP_PROGRESSRING_VALUE), Value::F64(value))
    }

    /// `Minimum`.
    pub fn minimum(ring: &DependencyObject) -> f64 {
        get_f64(ring, PROP_PROGRESSRING_MINIMUM)
    }

    /// `put_Minimum`.
    pub fn set_minimum(ring: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        ring.set_value(PropertyIndex(PROP_PROGRESSRING_MINIMUM), Value::F64(value))
    }

    /// `Maximum`.
    pub fn maximum(ring: &DependencyObject) -> f64 {
        get_f64(ring, PROP_PROGRESSRING_MAXIMUM)
    }

    /// `put_Maximum`.
    pub fn set_maximum(ring: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        ring.set_value(PropertyIndex(PROP_PROGRESSRING_MAXIMUM), Value::F64(value))
    }

    /// `TemplateSettings` (a `ProgressRingTemplateSettings`).
    pub fn template_settings(ring: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match ring.get_value(PropertyIndex(PROP_PROGRESSRING_TEMPLATESETTINGS)) {
            Value::Object(settings) => Some(settings),
            _ => None,
        }
    }
}
