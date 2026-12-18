//! `DynamicValueConverter` (BIND-01): the binding's built-in conversion between a source value
//! and the target property's type, choosing a `DefaultValueConverter` per (source, target) type
//! pair.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DynamicValueConverter.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DynamicValueConverter.h
//!
//! A type here is the `(value_kind, value_type)` pair of a dependency property (`CClassInfo`).
//! `value_type == 0` with the object kind is WinUI's `Object`: every value is an instance.

use uno_meta::metadata_api::{TypeIndex, is_assignable_from, type_info};
use uno_meta::tables::{
    VALUE_KIND_BOOL, VALUE_KIND_ENUM, VALUE_KIND_F32, VALUE_KIND_F64, VALUE_KIND_I32,
    VALUE_KIND_I64, VALUE_KIND_OBJECT, VALUE_KIND_STRING, VALUE_KIND_STRUCT,
};
use std::cell::Cell;

use uno_props::Value;

use crate::default_value_converter::{self, ConversionFailed};

/// Creates an object of type `value_type` from its XAML string form (`ImageSource`, `Brush`,
/// ...), or `None` when the type has no string form.
pub type StringObjectConverterFn = fn(text: &str, value_type: u32) -> Option<Value>;

thread_local! {
    static STRING_OBJECT_CONVERTER: Cell<Option<StringObjectConverterFn>> = const { Cell::new(None) };
}

/// Installs the string-to-object conversion a string source falls back to for an object-typed
/// target. Uno's binding converts through the target type's `TypeConverter` (a string bound to
/// `Image.Source` becomes a `BitmapImage`, `Given_Image.TargetNullValue_Is_Correctly_Applied`);
/// the XAML loader owns those converters, so it installs this.
pub fn install_string_object_converter(converter: StringObjectConverterFn) {
    STRING_OBJECT_CONVERTER.with(|c| c.set(Some(converter)));
}

/// `MetadataAPI::IsInstanceOfType`: whether `value` can be stored in a property of
/// `(kind, value_type)` as is. Null is handled by the callers (`IsNullOrEmpty`).
pub fn is_instance_of(value: &Value, kind: i32, value_type: u32) -> bool {
    if kind == VALUE_KIND_OBJECT && value_type == 0 {
        return true;
    }
    match value {
        Value::Null => !is_value_type(kind),
        Value::Bool(_) => kind == VALUE_KIND_BOOL,
        Value::I32(_) => kind == VALUE_KIND_I32,
        Value::I64(_) => kind == VALUE_KIND_I64,
        Value::F64(_) => kind == VALUE_KIND_F64 || kind == VALUE_KIND_F32,
        Value::Str(_) => kind == VALUE_KIND_STRING,
        Value::Enum(_) => kind == VALUE_KIND_ENUM,
        Value::Struct(s) => kind == VALUE_KIND_STRUCT && (value_type == 0 || s.type_id() == value_type),
        Value::Object(object) => {
            kind == VALUE_KIND_OBJECT
                && (type_info(TypeIndex(value_type)).is_none()
                    || is_assignable_from(TypeIndex(value_type), object.type_index()))
        }
        Value::Foreign(_) => kind == VALUE_KIND_OBJECT,
    }
}

/// `CClassInfo::IsValueType`: numbers, booleans, enums and structs cannot hold null.
pub fn is_value_type(kind: i32) -> bool {
    matches!(
        kind,
        VALUE_KIND_BOOL
            | VALUE_KIND_I32
            | VALUE_KIND_I64
            | VALUE_KIND_F64
            | VALUE_KIND_F32
            | VALUE_KIND_ENUM
            | VALUE_KIND_STRUCT
    )
}

/// `DynamicValueConverter::Convert`: a value that is already an instance passes through; null
/// passes for reference types and fails for value types; anything else goes through the
/// `DefaultValueConverter` for the pair.
pub fn convert(value: &Value, kind: i32, value_type: u32) -> Result<Value, ConversionFailed> {
    if matches!(value, Value::Null) {
        return if is_value_type(kind) { Err(ConversionFailed) } else { Ok(Value::Null) };
    }
    if is_instance_of(value, kind, value_type) {
        return Ok(value.clone());
    }
    default_value_converter::convert(value, kind, value_type).or_else(|failed| match value {
        Value::Str(text) if kind == VALUE_KIND_OBJECT => STRING_OBJECT_CONVERTER
            .with(Cell::get)
            .and_then(|converter| converter(text, value_type))
            .ok_or(failed),
        _ => Err(failed),
    })
}

/// `DynamicValueConverter::ConvertBack`: converts a target value back to the source property's
/// type. The default converters are symmetric, so this is the forward conversion to the source
/// type.
pub fn convert_back(value: &Value, kind: i32, value_type: u32) -> Result<Value, ConversionFailed> {
    convert(value, kind, value_type)
}
