//! `Microsoft.UI.Xaml.Controls.ProgressRingTemplateSettings`: the read-only sizes `ProgressRing`
//! computes from its width (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/ProgressRing/ProgressRingTemplateSettings.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ProgressRing/ProgressRingTemplateSettings.cs
//! Implements: Microsoft.UI.Xaml.Controls.ProgressRingTemplateSettings
//!
//! `EllipseDiameter`, `EllipseOffset` (a `Thickness`) and `MaxSideLength` are `{ get; }`
//! (ProgressRing.idl:7-13): app code gets `PropertyError::ReadOnly` and `ProgressRing` writes them
//! through `set_value_internal`. The type has no public constructor, so it is not registered for
//! activation by name.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_PROGRESSRINGTEMPLATESETTINGS_ELLIPSEDIAMETER, PROP_PROGRESSRINGTEMPLATESETTINGS_ELLIPSEOFFSET,
    PROP_PROGRESSRINGTEMPLATESETTINGS_MAXSIDELENGTH, TYPE_PROGRESSRINGTEMPLATESETTINGS,
};
use uno_props::{ClassVTable, DependencyObject, StructValue, Value};
use uno_types::Thickness;

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

static PROGRESS_RING_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PROGRESSRINGTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

fn f64_value(settings: &DependencyObject, property: u32) -> f64 {
    match settings.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

/// Entry points for `ProgressRingTemplateSettings`; instances are `Strong<DependencyObject>`.
pub struct ProgressRingTemplateSettings;

impl ProgressRingTemplateSettings {
    /// The class vtable.
    pub const fn class_vtable() -> &'static ClassVTable {
        &PROGRESS_RING_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object with every value at its default (created by the owning ProgressRing).
    pub(crate) fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&PROGRESS_RING_TEMPLATE_SETTINGS_VTABLE)
    }

    /// `EllipseDiameter`.
    pub fn ellipse_diameter(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_PROGRESSRINGTEMPLATESETTINGS_ELLIPSEDIAMETER)
    }

    /// `EllipseOffset`.
    pub fn ellipse_offset(settings: &DependencyObject) -> Thickness {
        match settings.get_value(PropertyIndex(PROP_PROGRESSRINGTEMPLATESETTINGS_ELLIPSEOFFSET)) {
            Value::Struct(StructValue::Thickness(thickness)) => thickness,
            _ => Thickness::default(),
        }
    }

    /// `MaxSideLength`.
    pub fn max_side_length(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_PROGRESSRINGTEMPLATESETTINGS_MAXSIDELENGTH)
    }

    /// The owning ProgressRing's writes (read-only for app code).
    pub(crate) fn set(settings: &DependencyObject, diameter: f64, offset: Thickness, max_side_length: f64) {
        // Finite owner-computed values: the internal writes cannot fail validation.
        for (property, value) in [
            (PROP_PROGRESSRINGTEMPLATESETTINGS_ELLIPSEDIAMETER, Value::F64(diameter)),
            (PROP_PROGRESSRINGTEMPLATESETTINGS_ELLIPSEOFFSET, Value::Struct(StructValue::Thickness(offset))),
            (PROP_PROGRESSRINGTEMPLATESETTINGS_MAXSIDELENGTH, Value::F64(max_side_length)),
        ] {
            let _ = settings.set_value_internal(PropertyIndex(property), value);
        }
    }
}
