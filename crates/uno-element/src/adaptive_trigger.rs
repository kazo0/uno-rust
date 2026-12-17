//! `Microsoft.UI.Xaml.AdaptiveTrigger`: a trigger that is active while the window is at least
//! `MinWindowWidth` wide and `MinWindowHeight` tall (TMPL-04).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/AdaptiveTrigger.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/AdaptiveTrigger.h
//!   winui@14364e6c src/dxaml/xcp/components/qualifiers/QualifierFactory.cpp
//!   winui@14364e6c src/dxaml/xcp/components/qualifiers/MinWidthQualifier.cpp
//!   winui@14364e6c src/dxaml/xcp/components/qualifiers/MinHeightQualifier.cpp
//!   winui@14364e6c src/dxaml/xcp/components/qualifiers/MultiQualifier.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/AdaptiveTrigger.cs
//! Implements: Microsoft.UI.Xaml.AdaptiveTrigger
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_AdaptiveTrigger.cs
//!
//! WinUI stores both minimums in `float` fields that start at -1 ("not set"). The qualifier is
//! `QualifierFactory::Create(width, height)`: a width qualifier when `width >= 0`, a height
//! qualifier when `height >= 0`, both in a multi-qualifier when both are set, and an empty
//! multi-qualifier (never qualified) when neither is. A width qualifier holds while
//! `minWidth <= windowWidth` (same for height). The minimums are truncated to `int` like
//! WinUI's `static_cast<int>`.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ADAPTIVETRIGGER_MINWINDOWHEIGHT, PROP_ADAPTIVETRIGGER_MINWINDOWWIDTH, TYPE_ADAPTIVETRIGGER,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};
use uno_types::SizeF;

use crate::state_trigger_base::{STATE_TRIGGER_BASE_VTABLE, trigger_property_changed};

pub(crate) static ADAPTIVE_TRIGGER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ADAPTIVETRIGGER),
    base: Some(&STATE_TRIGGER_BASE_VTABLE),
    default_value: Some(adaptive_trigger_default),
    on_property_changed: Some(trigger_property_changed),
    ..ClassVTable::EMPTY
};

/// `m_minWindowWidth = -1.0f` / `m_minWindowHeight = -1.0f` (AdaptiveTrigger.h:21-22).
fn adaptive_trigger_default(_trigger: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    (property == PropertyIndex(PROP_ADAPTIVETRIGGER_MINWINDOWWIDTH)
        || property == PropertyIndex(PROP_ADAPTIVETRIGGER_MINWINDOWHEIGHT))
    .then_some(Value::F64(-1.0))
}

/// A trigger's qualifier in the variant map: `(extensible, width, height, qualified)`.
/// Scores are -1 for a dimension the qualifier does not carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Qualifier {
    pub(crate) extensible: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) qualified: bool,
}

fn minimum(trigger: &DependencyObject, property: u32) -> i32 {
    match trigger.get_value(PropertyIndex(property)) {
        // `static_cast<int>(XFLOAT)`: truncation toward zero.
        Value::F64(value) if value.is_finite() => value as f32 as i32,
        _ => -1,
    }
}

/// Entry points for `Microsoft.UI.Xaml.AdaptiveTrigger`.
pub struct AdaptiveTrigger;

impl AdaptiveTrigger {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ADAPTIVE_TRIGGER_VTABLE
    }

    /// `new AdaptiveTrigger()`: neither minimum set.
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::with_type(TypeIndex(TYPE_ADAPTIVETRIGGER), &ADAPTIVE_TRIGGER_VTABLE)
    }

    /// Whether `object` is an `AdaptiveTrigger`.
    pub fn is_adaptive_trigger(object: &DependencyObject) -> bool {
        object.type_index() == TypeIndex(TYPE_ADAPTIVETRIGGER)
    }

    /// `AdaptiveTrigger.MinWindowWidth` (-1 when not set).
    pub fn min_window_width(trigger: &DependencyObject) -> f64 {
        match trigger.get_value(PropertyIndex(PROP_ADAPTIVETRIGGER_MINWINDOWWIDTH)) {
            Value::F64(value) => value,
            _ => -1.0,
        }
    }

    /// Sets `AdaptiveTrigger.MinWindowWidth` (re-evaluates the owning triggers).
    pub fn set_min_window_width(trigger: &DependencyObject, width: f64) -> Result<(), PropertyError> {
        trigger.set_value(PropertyIndex(PROP_ADAPTIVETRIGGER_MINWINDOWWIDTH), Value::F64(width))
    }

    /// `AdaptiveTrigger.MinWindowHeight` (-1 when not set).
    pub fn min_window_height(trigger: &DependencyObject) -> f64 {
        match trigger.get_value(PropertyIndex(PROP_ADAPTIVETRIGGER_MINWINDOWHEIGHT)) {
            Value::F64(value) => value,
            _ => -1.0,
        }
    }

    /// Sets `AdaptiveTrigger.MinWindowHeight` (re-evaluates the owning triggers).
    pub fn set_min_window_height(trigger: &DependencyObject, height: f64) -> Result<(), PropertyError> {
        trigger.set_value(PropertyIndex(PROP_ADAPTIVETRIGGER_MINWINDOWHEIGHT), Value::F64(height))
    }

    /// `QualifierFactory::Create(width, height)` evaluated against `window`.
    pub(crate) fn qualifier(trigger: &DependencyObject, window: SizeF) -> Qualifier {
        let width = minimum(trigger, PROP_ADAPTIVETRIGGER_MINWINDOWWIDTH);
        let height = minimum(trigger, PROP_ADAPTIVETRIGGER_MINWINDOWHEIGHT);
        let width_set = width >= 0;
        let height_set = height >= 0;
        // An empty MultiQualifier (no minimum set) is never qualified.
        let qualified = (width_set || height_set)
            && (!width_set || width as f32 <= window.width)
            && (!height_set || height as f32 <= window.height);
        Qualifier {
            extensible: -1,
            width: if width_set { width } else { -1 },
            height: if height_set { height } else { -1 },
            qualified,
        }
    }
}
