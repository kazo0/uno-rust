//! `Microsoft.UI.Xaml.Controls.Primitives.CornerRadiusFilterConverter`: a `CornerRadius` to
//! `CornerRadius` (or `double`) value converter the Fluent templates bind through (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Common/CornerRadiusFilterConverter.cpp
//!   winui@14364e6c src/controls/dev/Generated/CornerRadiusFilterConverter.properties.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/CornerRadiusFilterConverter.cs
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.CornerRadiusFilterConverter
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/CommonStyles/CommonStylesTests.mux.cs
//!
//! `Filter` (default `None`) and `Scale` (default 1.0) are generated dependency properties. The
//! object's class data is the `Rc<dyn ValueConverter>` that `uno_binding::ValueConverterObject`
//! reads, so the converter object itself is usable as `Binding.Converter` (WinUI's
//! `IValueConverter` query on the stored object). The converter holds a weak link back to its
//! object and reads `Filter`/`Scale` at each conversion.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_binding::ValueConverter;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_CORNERRADIUSFILTERCONVERTER_FILTER, PROP_CORNERRADIUSFILTERCONVERTER_SCALE,
    TYPE_CORNERRADIUSFILTERCONVERTER,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::CornerRadius;

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

static CORNER_RADIUS_FILTER_CONVERTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CORNERRADIUSFILTERCONVERTER),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_converter),
    ..ClassVTable::EMPTY
};

static VTABLES: &[&ClassVTable] = &[&CORNER_RADIUS_FILTER_CONVERTER_VTABLE];

/// The class vtables of this module, sorted by `TypeIndex` (activation search).
pub(crate) fn vtables() -> &'static [&'static ClassVTable] {
    VTABLES
}

/// `Microsoft.UI.Xaml.Controls.Primitives.CornerRadiusFilterKind` (IDL values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CornerRadiusFilterKind {
    None = 0,
    Top = 1,
    Right = 2,
    Bottom = 3,
    Left = 4,
    TopLeftValue = 5,
    BottomRightValue = 6,
}

impl CornerRadiusFilterKind {
    fn from_i64(value: i64) -> Self {
        match value {
            1 => Self::Top,
            2 => Self::Right,
            3 => Self::Bottom,
            4 => Self::Left,
            5 => Self::TopLeftValue,
            6 => Self::BottomRightValue,
            _ => Self::None,
        }
    }
}

/// The `IValueConverter` half: reads the owning object's `Filter` and `Scale`.
struct FilterConverter {
    owner: Weak<DependencyObject>,
}

fn create_converter(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &CORNER_RADIUS_FILTER_CONVERTER_VTABLE);
    let converter: Rc<dyn ValueConverter> = Rc::new(FilterConverter { owner: object.downgrade() });
    object.set_class_data(converter);
    object
}

/// `CornerRadiusFilterConverter::Convert(CornerRadius, CornerRadiusFilterKind)` (.cpp:8-33): keeps
/// the filtered side's two corners and zeroes the others; `None` and the `*Value` kinds return the
/// radius unchanged.
pub fn filter(radius: CornerRadius, kind: CornerRadiusFilterKind) -> CornerRadius {
    let mut result = radius;
    match kind {
        CornerRadiusFilterKind::Top => {
            result.bottom_left = 0.0;
            result.bottom_right = 0.0;
        }
        CornerRadiusFilterKind::Right => {
            result.top_left = 0.0;
            result.bottom_left = 0.0;
        }
        CornerRadiusFilterKind::Bottom => {
            result.top_left = 0.0;
            result.top_right = 0.0;
        }
        CornerRadiusFilterKind::Left => {
            result.top_right = 0.0;
            result.bottom_right = 0.0;
        }
        _ => {}
    }
    result
}

/// `GetDoubleValue` (.cpp:35-45).
fn double_value(radius: CornerRadius, kind: CornerRadiusFilterKind) -> f64 {
    match kind {
        CornerRadiusFilterKind::TopLeftValue => radius.top_left,
        CornerRadiusFilterKind::BottomRightValue => radius.bottom_right,
        _ => 0.0,
    }
}

/// `Convert(IInspectable, ...)` (.cpp:47-72) over the given `Filter` and `Scale`: a NaN scale
/// leaves the radius unscaled; the `*Value` kinds box a double.
pub fn convert_value(radius: CornerRadius, kind: CornerRadiusFilterKind, scale: f64) -> Value {
    let mut radius = radius;
    if !scale.is_nan() {
        radius.top_left *= scale;
        radius.top_right *= scale;
        radius.bottom_right *= scale;
        radius.bottom_left *= scale;
    }
    if matches!(kind, CornerRadiusFilterKind::TopLeftValue | CornerRadiusFilterKind::BottomRightValue) {
        return Value::F64(double_value(radius, kind));
    }
    Value::Struct(StructValue::CornerRadius(filter(radius, kind)))
}

impl ValueConverter for FilterConverter {
    fn convert(&self, value: &Value, _target: TypeIndex, _parameter: &Value, _language: &str) -> Result<Option<Value>, String> {
        // WinUI's `unbox_value<CornerRadius>` throws on a non-CornerRadius value; Uno returns null.
        let Value::Struct(StructValue::CornerRadius(radius)) = value else {
            return Err(format!("CornerRadiusFilterConverter: not a CornerRadius: {value:?}"));
        };
        let Some(owner) = self.owner.upgrade() else {
            return Ok(None);
        };
        Ok(Some(convert_value(
            *radius,
            CornerRadiusFilterConverter::filter(&owner),
            CornerRadiusFilterConverter::scale(&owner),
        )))
    }

    /// `ConvertBack` (.cpp:74-81): `E_NOTIMPL`.
    fn convert_back(&self, _value: &Value, _target: TypeIndex, _parameter: &Value, _language: &str) -> Result<Option<Value>, String> {
        Err("CornerRadiusFilterConverter::ConvertBack is not implemented".to_owned())
    }
}

/// Entry points for `CornerRadiusFilterConverter`; instances are `Strong<DependencyObject>`.
pub struct CornerRadiusFilterConverter;

impl CornerRadiusFilterConverter {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CORNER_RADIUS_FILTER_CONVERTER_VTABLE
    }

    /// Creates a converter (`Filter` None, `Scale` 1.0).
    pub fn create() -> Strong<DependencyObject> {
        create_converter(TypeIndex(TYPE_CORNERRADIUSFILTERCONVERTER))
    }

    /// `Filter`.
    pub fn filter(object: &DependencyObject) -> CornerRadiusFilterKind {
        match object.get_value(PropertyIndex(PROP_CORNERRADIUSFILTERCONVERTER_FILTER)) {
            Value::Enum(value) => CornerRadiusFilterKind::from_i64(value),
            _ => CornerRadiusFilterKind::None,
        }
    }

    /// Sets `Filter`.
    pub fn set_filter(object: &DependencyObject, kind: CornerRadiusFilterKind) -> Result<(), PropertyError> {
        object.set_value(PropertyIndex(PROP_CORNERRADIUSFILTERCONVERTER_FILTER), Value::Enum(kind as i64))
    }

    /// `Scale`.
    pub fn scale(object: &DependencyObject) -> f64 {
        match object.get_value(PropertyIndex(PROP_CORNERRADIUSFILTERCONVERTER_SCALE)) {
            Value::F64(value) => value,
            _ => 1.0,
        }
    }

    /// Sets `Scale`.
    pub fn set_scale(object: &DependencyObject, scale: f64) -> Result<(), PropertyError> {
        object.set_value(PropertyIndex(PROP_CORNERRADIUSFILTERCONVERTER_SCALE), Value::F64(scale))
    }
}
