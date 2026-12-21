//! `DefaultValueConverter` (BIND-01): the built-in conversions a binding applies when the
//! value is not an instance of the destination type.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DefaultValueConverter.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DefaultValueConverter.h
//!
//! `CreateConverter` picks one converter per (source, destination) pair, in WinUI's order:
//! string -> number (`NumberStringValueConverter`), string -> anything else
//! (`CoreValueConverter`, the XAML string-to-typed-value path), number -> string, any value ->
//! string (`StringValueConverter`), number -> number (`NumberTypeValueConverter`), and
//! bool -> Visibility (`BoolToVisibilityValueConverter`). No converter means the transfer
//! fails (the binding uses its fallback, BIND-04).
//!
//! Each converter is symmetric: `ConvertBack` of a pair is the forward conversion of the
//! swapped pair, so [`convert`] serves both directions. The XAML string parsers come from
//! `uno-types` (`ConvertStringToTypedCValue`); nothing is re-implemented here. URI and GUID
//! converters have no value kind in this port (`Value` has no Uri/Guid) and are absent.

use std::rc::Rc;

use uno_meta::metadata_api::{TypeIndex, TypeRef, is_assignable_from, type_info};
use uno_meta::tables::{
    TYPE_BRUSH, TYPE_COLOR, TYPE_CORNERRADIUS, TYPE_DURATION, TYPE_FONTWEIGHT, TYPE_GRIDLENGTH,
    TYPE_KEYTIME, TYPE_MATRIX, TYPE_POINT, TYPE_RECT, TYPE_REPEATBEHAVIOR, TYPE_SIZE,
    TYPE_THICKNESS, TYPE_VISIBILITY, VALUE_KIND_BOOL, VALUE_KIND_ENUM, VALUE_KIND_F32,
    VALUE_KIND_F64, VALUE_KIND_I32, VALUE_KIND_I64, VALUE_KIND_OBJECT, VALUE_KIND_STRING,
    VALUE_KIND_STRUCT,
};
use uno_props::{SolidColorBrush, StructValue, Value};
use uno_types::{
    color_from_string, corner_radius_from_string, duration_from_string, font_weight_from_string,
    grid_length_from_string, key_time_from_string, matrix_from_string, point_from_string,
    rect_from_string, repeat_behavior_from_string, size_from_string, thickness_from_string,
};

/// The conversion could not be performed (WinUI `E_FAIL` from the converter).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConversionFailed;

/// `Visibility.Visible` / `Visibility.Collapsed` (API-model values).
const VISIBILITY_VISIBLE: i64 = 0;
const VISIBILITY_COLLAPSED: i64 = 1;

fn is_numeric_kind(kind: i32) -> bool {
    matches!(kind, VALUE_KIND_I32 | VALUE_KIND_I64 | VALUE_KIND_F64 | VALUE_KIND_F32)
}

fn numeric_value(value: &Value) -> Option<f64> {
    match value {
        Value::I32(v) => Some(f64::from(*v)),
        Value::I64(v) => Some(*v as f64),
        Value::F64(v) => Some(*v),
        _ => None,
    }
}

/// `ConvertHelper` numeric branch: the source goes through a double and is truncated to the
/// destination (`static_cast`).
fn number_to_number(value: f64, kind: i32) -> Result<Value, ConversionFailed> {
    match kind {
        VALUE_KIND_I32 => Ok(Value::I32(value as i32)),
        VALUE_KIND_I64 => Ok(Value::I64(value as i64)),
        VALUE_KIND_F64 => Ok(Value::F64(value)),
        VALUE_KIND_F32 => Ok(Value::F64(f64::from(value as f32))),
        _ => Err(ConversionFailed),
    }
}

/// `ValueConversionHelpers::ConvertStringToValue` for the numeric property types.
fn string_to_number(text: &str, kind: i32) -> Result<Value, ConversionFailed> {
    let text = text.trim();
    match kind {
        VALUE_KIND_I32 => text.parse::<i32>().map(Value::I32).map_err(|_| ConversionFailed),
        VALUE_KIND_I64 => text.parse::<i64>().map(Value::I64).map_err(|_| ConversionFailed),
        VALUE_KIND_F64 | VALUE_KIND_F32 => {
            text.parse::<f64>().map(Value::F64).map_err(|_| ConversionFailed)
        }
        _ => Err(ConversionFailed),
    }
}

/// `ValueConversionHelpers::ConvertValueToString` (`CanConvertValueToString`: numbers,
/// booleans and strings).
fn value_to_string(value: &Value) -> Result<Value, ConversionFailed> {
    let text = match value {
        Value::I32(v) => v.to_string(),
        Value::I64(v) => v.to_string(),
        Value::F64(v) => v.to_string(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::Str(s) => return Ok(Value::Str(s.clone())),
        _ => return Err(ConversionFailed),
    };
    Ok(Value::Str(Rc::from(text)))
}

/// WinUI's flags enumerations (`CreateEnumerateHelper(..., /* IsFlagsEnumeration */ true)`,
/// winui@14364e6c src/dxaml/xcp/core/core/elements/Enums.g.cpp): their string form is a
/// comma-separated member list combined with OR.
const FLAGS_ENUMS: [u32; 8] = [
    uno_meta::tables::TYPE_APPLICATIONHIGHCONTRASTADJUSTMENT,
    uno_meta::tables::TYPE_BITMAPCREATEOPTIONS,
    uno_meta::tables::TYPE_DISABLEDFORMATTINGACCELERATORS,
    uno_meta::tables::TYPE_ELEMENTHIGHCONTRASTADJUSTMENT,
    uno_meta::tables::TYPE_MANIPULATIONMODES,
    uno_meta::tables::TYPE_TEXTDECORATIONS,
    uno_meta::tables::TYPE_VECTOR3TRANSITIONCOMPONENTS,
    uno_meta::tables::TYPE_VIRTUALKEYMODIFIERS,
];

/// Uno BindingPropertyHelper.ConvertToEnum resolves an integral value through
/// Enum.GetName. Undefined members take the binding fallback.
fn enum_from_number(number: i64, value_type: u32) -> Result<Value, ConversionFailed> {
    match type_info(TypeIndex(value_type)) {
        Some(TypeRef::Static(info)) if info.enum_values.iter().any(|v| v.value == number) => {
            Ok(Value::Enum(number))
        }
        _ => Err(ConversionFailed),
    }
}

/// An enum value by member name (case-insensitive) or by its integer text. A flags enum takes
/// a comma-separated list (`FlagsEnumerateFromString`, winui@14364e6c
/// src/dxaml/xcp/components/xstring/StringConversions.cpp:1010-1095).
fn enum_from_string(text: &str, value_type: u32) -> Result<Value, ConversionFailed> {
    let text = text.trim();
    if let Ok(number) = text.parse::<i64>() {
        return Ok(Value::Enum(number));
    }
    if FLAGS_ENUMS.contains(&value_type) && text.contains(',') {
        let mut combined = 0;
        for member in text.split(',') {
            match enum_from_string(member, value_type)? {
                Value::Enum(value) if !member.trim().is_empty() => combined |= value,
                _ => return Err(ConversionFailed),
            }
        }
        return Ok(Value::Enum(combined));
    }
    match type_info(TypeIndex(value_type)) {
        Some(TypeRef::Static(info)) => info
            .enum_values
            .iter()
            .find(|member| member.name.eq_ignore_ascii_case(text))
            .map(|member| Value::Enum(member.value))
            .ok_or(ConversionFailed),
        _ => Err(ConversionFailed),
    }
}

fn struct_from_string(text: &str, value_type: u32) -> Result<Value, ConversionFailed> {
    // `Windows.Foundation.TimeSpan` (`BrushTransition.Duration`): WinUI `TimeSpanFromString`,
    // which is the TimeSpan form of a Duration (no `Automatic`/`Forever`).
    if value_type == uno_meta::tables::TYPE_TIMESPAN {
        return match duration_from_string(text) {
            Ok(uno_types::Duration::TimeSpan(ticks)) => Ok(Value::Struct(StructValue::TimeSpan(ticks))),
            _ => Err(ConversionFailed),
        };
    }
    let parsed = match value_type {
        TYPE_THICKNESS => thickness_from_string(text).map(StructValue::Thickness),
        TYPE_POINT => point_from_string(text).map(StructValue::Point),
        TYPE_SIZE => size_from_string(text).map(StructValue::Size),
        TYPE_RECT => rect_from_string(text).map(StructValue::Rect),
        TYPE_CORNERRADIUS => corner_radius_from_string(text).map(StructValue::CornerRadius),
        TYPE_COLOR => color_from_string(text).map(StructValue::Color),
        TYPE_GRIDLENGTH => grid_length_from_string(text).map(StructValue::GridLength),
        TYPE_DURATION => duration_from_string(text).map(StructValue::Duration),
        TYPE_KEYTIME => key_time_from_string(text).map(StructValue::KeyTime),
        TYPE_MATRIX => matrix_from_string(text).map(StructValue::Matrix),
        TYPE_FONTWEIGHT => font_weight_from_string(text).map(StructValue::FontWeight),
        TYPE_REPEATBEHAVIOR => repeat_behavior_from_string(text).map(StructValue::RepeatBehavior),
        _ => return Err(ConversionFailed),
    };
    parsed.map(Value::Struct).map_err(|_| ConversionFailed)
}

/// `CoreValueConverter::ConvertStringToCoreValue`: the XAML string-to-typed-value conversion
/// for every non-numeric destination.
fn string_to_core_value(text: &str, kind: i32, value_type: u32) -> Result<Value, ConversionFailed> {
    match kind {
        VALUE_KIND_BOOL => match text.trim() {
            t if t.eq_ignore_ascii_case("true") => Ok(Value::Bool(true)),
            t if t.eq_ignore_ascii_case("false") => Ok(Value::Bool(false)),
            _ => Err(ConversionFailed),
        },
        VALUE_KIND_ENUM => enum_from_string(text, value_type),
        VALUE_KIND_STRUCT => struct_from_string(text, value_type),
        VALUE_KIND_OBJECT
            if value_type != 0
                && is_assignable_from(TypeIndex(TYPE_BRUSH), TypeIndex(value_type)) =>
        {
            SolidColorBrush::from_string(text).map(Value::Object).map_err(|_| ConversionFailed)
        }
        _ => Err(ConversionFailed),
    }
}

/// Converts `value` to a property of `(kind, value_type)` with the converter
/// `DefaultValueConverter::CreateConverter` selects for the pair. Used for both directions.
pub fn convert(value: &Value, kind: i32, value_type: u32) -> Result<Value, ConversionFailed> {
    match value {
        Value::Str(text) if is_numeric_kind(kind) => string_to_number(text, kind),
        Value::Str(text) => string_to_core_value(text, kind, value_type),
        _ if kind == VALUE_KIND_STRING => value_to_string(value),
        _ if is_numeric_kind(kind) => {
            numeric_value(value).ok_or(ConversionFailed).and_then(|n| number_to_number(n, kind))
        }
        Value::I32(n) if kind == VALUE_KIND_ENUM => enum_from_number(i64::from(*n), value_type),
        Value::I64(n) if kind == VALUE_KIND_ENUM => enum_from_number(*n, value_type),
        // BoolToVisibilityValueConverter::Convert.
        Value::Bool(flag) if kind == VALUE_KIND_ENUM && value_type == TYPE_VISIBILITY => Ok(
            Value::Enum(if *flag { VISIBILITY_VISIBLE } else { VISIBILITY_COLLAPSED }),
        ),
        // BoolToVisibilityValueConverter::ConvertBack (the only converter producing an enum ->
        // bool pair).
        Value::Enum(visibility) if kind == VALUE_KIND_BOOL => match *visibility {
            VISIBILITY_VISIBLE => Ok(Value::Bool(true)),
            VISIBILITY_COLLAPSED => Ok(Value::Bool(false)),
            _ => Err(ConversionFailed),
        },
        _ => Err(ConversionFailed),
    }
}
