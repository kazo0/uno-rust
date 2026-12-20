//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/ValueBuffer.cpp
//!
//! `ValueBuffer::RepackageValue` (:73-175) converts a value whose storage type differs from the
//! property's before the property system validates and stores it. Every set path (local, style,
//! theme/static resource, animation, coercion) runs it, so the conversions hold no matter where
//! the value comes from. Two branches are ported, the ones markup reaches:
//!
//! - `RepackageValue_Double` (:970-1028): a double into a `GridLength` property is a `Pixel`
//!   length, or `Auto` when NaN (a `RowDefinition.Height="{ThemeResource ...}"` naming an
//!   `x:Double`).
//! - `RepackageValue_DynamicToObject` (:850-868) for `valueColor`: a Color into an object property
//!   calls the property type's core constructor with the Color; `CBrush::Create` forwards it to
//!   `CSolidColorBrush::Create` (brush.cpp:31-47), so a `Brush`/`SolidColorBrush` property gets a new
//!   `SolidColorBrush` of that Color.
//!
//! Every other value passes through unchanged and is checked by `validate_for_set`, which still
//! rejects the mismatches WinUI rejects with `E_INVALIDARG`.

use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_SOLIDCOLORBRUSH_COLOR, TYPE_BRUSH, TYPE_GRIDLENGTH, TYPE_SOLIDCOLORBRUSH,
    VALUE_KIND_OBJECT, VALUE_KIND_STRUCT,
};
use uno_types::{GridLength, GridUnitType};

use crate::property_system::Resolved;
use crate::solid_color_brush::SolidColorBrush;
use crate::value::{StructValue, Value};

/// `ValueBuffer::RepackageValue` for the property described by `info`.
pub(crate) fn repackage(value: Value, info: &Resolved) -> Value {
    match value {
        Value::F64(v) if info.value_kind == VALUE_KIND_STRUCT && info.value_type == TYPE_GRIDLENGTH => {
            // WinUI keeps the NaN as the Auto length's value; `XGRIDLENGTH::Default()` (1) is the
            // value every other Auto length carries, and keeps the stored value comparable.
            let length = if v.is_nan() {
                GridLength::AUTO
            } else {
                GridLength {
                    value: v,
                    unit: GridUnitType::Pixel,
                }
            };
            Value::Struct(StructValue::GridLength(length))
        }
        Value::Struct(StructValue::Color(color))
            if info.value_kind == VALUE_KIND_OBJECT
                && matches!(info.value_type, TYPE_BRUSH | TYPE_SOLIDCOLORBRUSH) =>
        {
            // Only the Brush and SolidColorBrush constructors take a Color; a gradient or image
            // brush constructor fails (`E_INVALIDARG`), which validation reports.
            let brush = SolidColorBrush::create();
            let result = brush.set_value(
                PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
                Value::Struct(StructValue::Color(color)),
            );
            debug_assert!(result.is_ok(), "SolidColorBrush.Color rejects a Color: {result:?}");
            Value::Object(brush)
        }
        other => other,
    }
}
