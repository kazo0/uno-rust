//! The one non-generic property value type (OBJM-03, ABI-03, ARCHITECTURE §7.3/§7.7 rule 3).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/ValueBuffer.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Store.cs
//!
//! WinUI's `CValue` is a tagged union carrying every value kind a dependency property can
//! hold, including object references and host ("foreign") values. This is its Rust shape: one
//! enum, no per-type generic. Equality follows WinUI's change suppression: objects compare by
//! identity, foreign values share one reference-counted handle, and two NaNs compare equal so
//! a NaN value does not re-fire a property change (`UpdateValueHelper<float>` in
//! `PropertySystem.cpp`).

use std::fmt;
use std::rc::Rc;

use uno_base::{ForeignRef, Strong};
use uno_meta::tables::{
    DefaultValue, PropInfo, TYPE_COLOR, TYPE_CORNERRADIUS, TYPE_DURATION, TYPE_FONTWEIGHT,
    TYPE_GRIDLENGTH, TYPE_KEYTIME, TYPE_MATRIX, TYPE_POINT, TYPE_RECT, TYPE_REPEATBEHAVIOR,
    TYPE_SIZE, TYPE_THICKNESS, TYPE_TIMESPAN, VALUE_KIND_BOOL, VALUE_KIND_ENUM, VALUE_KIND_F64,
    VALUE_KIND_FOREIGN, VALUE_KIND_I32, VALUE_KIND_I64, VALUE_KIND_OBJECT, VALUE_KIND_STRING,
    VALUE_KIND_STRUCT,
};
use uno_types::{
    Color, CornerRadius, Duration, FontWeight, GridLength, GridUnitType, KeyTime, Matrix, Point,
    Rect, RepeatBehavior, Size, Thickness,
};

use crate::dependency_object::DependencyObject;

/// Kind tag of [`Value::Null`]. The API model has no constant for null because no property is
/// declared with a null value kind; zero is free and never collides with a `VALUE_KIND_*`.
pub const VALUE_KIND_NULL: i32 = 0;

/// The inline WinUI value structs a dependency property can hold (ARCHITECTURE §7.3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StructValue {
    Point(Point),
    Size(Size),
    Rect(Rect),
    Thickness(Thickness),
    CornerRadius(CornerRadius),
    Color(Color),
    GridLength(GridLength),
    Duration(Duration),
    KeyTime(KeyTime),
    Matrix(Matrix),
    FontWeight(FontWeight),
    /// `Windows.Foundation.TimeSpan` (100 ns ticks).
    TimeSpan(i64),
    RepeatBehavior(RepeatBehavior),
}

impl StructValue {
    /// The API-model type id of the struct, used to check a `Value::Struct` against a
    /// property's declared `value_type`.
    pub fn type_id(&self) -> u32 {
        match self {
            StructValue::Point(_) => TYPE_POINT,
            StructValue::Size(_) => TYPE_SIZE,
            StructValue::Rect(_) => TYPE_RECT,
            StructValue::Thickness(_) => TYPE_THICKNESS,
            StructValue::CornerRadius(_) => TYPE_CORNERRADIUS,
            StructValue::Color(_) => TYPE_COLOR,
            StructValue::GridLength(_) => TYPE_GRIDLENGTH,
            StructValue::Duration(_) => TYPE_DURATION,
            StructValue::KeyTime(_) => TYPE_KEYTIME,
            StructValue::Matrix(_) => TYPE_MATRIX,
            StructValue::FontWeight(_) => TYPE_FONTWEIGHT,
            StructValue::TimeSpan(_) => TYPE_TIMESPAN,
            StructValue::RepeatBehavior(_) => TYPE_REPEATBEHAVIOR,
        }
    }
}

/// Zero-of-type for a WinUI struct type id, or `None` for a type this crate does not model.
///
/// WinUI's `StaticStore` supplies zero for every struct except `GridLength`, whose default is
/// `CDependencyObject::DefaultValueGridLength = { Star, 1 }` (`core/inc/CDependencyObject.h:1711`).
fn zero_of_struct(type_id: u32) -> Option<StructValue> {
    match type_id {
        TYPE_POINT => Some(StructValue::Point(Point::default())),
        TYPE_SIZE => Some(StructValue::Size(Size::default())),
        TYPE_RECT => Some(StructValue::Rect(Rect::default())),
        TYPE_THICKNESS => Some(StructValue::Thickness(Thickness::default())),
        TYPE_CORNERRADIUS => Some(StructValue::CornerRadius(CornerRadius::default())),
        TYPE_COLOR => Some(StructValue::Color(Color::default())),
        TYPE_GRIDLENGTH => Some(StructValue::GridLength(GridLength {
            value: 1.0,
            unit: GridUnitType::Star,
        })),
        TYPE_DURATION => Some(StructValue::Duration(Duration::default())),
        TYPE_KEYTIME => Some(StructValue::KeyTime(KeyTime::default())),
        TYPE_MATRIX => Some(StructValue::Matrix(Matrix::default())),
        TYPE_FONTWEIGHT => Some(StructValue::FontWeight(FontWeight::default())),
        TYPE_TIMESPAN => Some(StructValue::TimeSpan(0)),
        // WinUI `RepeatBehaviorVO`: default type Count with count 1.0.
        TYPE_REPEATBEHAVIOR => Some(StructValue::RepeatBehavior(RepeatBehavior::default())),
        _ => None,
    }
}

/// Builds a struct from the generated `DefaultValue::Struct` array. The array follows the
/// API model's field order (alphabetical: e.g. Thickness is Bottom, Left, Right, Top).
fn struct_from_fields(type_id: u32, v: &[f64]) -> Option<StructValue> {
    let f = |i: usize| v.get(i).copied();
    match type_id {
        TYPE_POINT if v.len() == 2 => Some(StructValue::Point(Point {
            x: f(0)?,
            y: f(1)?,
        })),
        // Fields: Height, Width.
        TYPE_SIZE if v.len() == 2 => Some(StructValue::Size(Size {
            height: f(0)?,
            width: f(1)?,
        })),
        // Fields: Height, Width, X, Y.
        TYPE_RECT if v.len() == 4 => Some(StructValue::Rect(Rect {
            height: f(0)?,
            width: f(1)?,
            x: f(2)?,
            y: f(3)?,
        })),
        // Fields: Bottom, Left, Right, Top.
        TYPE_THICKNESS if v.len() == 4 => Some(StructValue::Thickness(Thickness {
            bottom: f(0)?,
            left: f(1)?,
            right: f(2)?,
            top: f(3)?,
        })),
        // Fields: BottomLeft, BottomRight, TopLeft, TopRight.
        TYPE_CORNERRADIUS if v.len() == 4 => Some(StructValue::CornerRadius(CornerRadius {
            bottom_left: f(0)?,
            bottom_right: f(1)?,
            top_left: f(2)?,
            top_right: f(3)?,
        })),
        // Fields: A, B, G, R (bytes).
        TYPE_COLOR if v.len() == 4 => Some(StructValue::Color(Color {
            a: f(0)? as u8,
            b: f(1)? as u8,
            g: f(2)? as u8,
            r: f(3)? as u8,
        })),
        // Field: TimeSpan.
        TYPE_KEYTIME if v.len() == 1 => Some(StructValue::KeyTime(KeyTime {
            time_span_ticks: f(0)? as i64,
        })),
        // Fields: M11, M12, M21, M22, OffsetX, OffsetY.
        TYPE_MATRIX if v.len() == 6 => Some(StructValue::Matrix(Matrix {
            m11: f(0)?,
            m12: f(1)?,
            m21: f(2)?,
            m22: f(3)?,
            offset_x: f(4)?,
            offset_y: f(5)?,
        })),
        // Field: Weight.
        TYPE_FONTWEIGHT if v.len() == 1 => Some(StructValue::FontWeight(FontWeight {
            weight: f(0)? as u16,
        })),
        // Field: TimeSpan (100 ns ticks, matching the Duration struct's TimeSpan field).
        TYPE_TIMESPAN if v.len() == 1 => Some(StructValue::TimeSpan(f(0)? as i64)),
        // Fields: Count, Duration (TimeSpan ticks), Type (RepeatBehaviorType 0/1/2).
        TYPE_REPEATBEHAVIOR if v.len() == 3 => {
            let behavior = match f(2)? as i64 {
                0 => RepeatBehavior::Count(f(0)?),
                1 => RepeatBehavior::Duration(f(1)? as i64),
                _ => RepeatBehavior::Forever,
            };
            Some(StructValue::RepeatBehavior(behavior))
        }
        _ => None,
    }
}

/// The zero-of-type value for a property kind (and struct type id when the kind is STRUCT).
///
/// WinUI's `CDependencyProperty::GetDefaultValue` comment: "Native objects almost always have
/// default values of 0". String and class/interface kinds default to null (`StaticStore::
/// GetDefaultValue(String)` sets `nullptr`), and an unknown struct or enum type (a dynamic
/// property registered with `value_type == 0`) has no WinUI zero, so it stays null.
pub fn zero_of_type(kind: i32, value_type: u32) -> Value {
    match kind {
        VALUE_KIND_BOOL => Value::Bool(false),
        VALUE_KIND_I32 => Value::I32(0),
        VALUE_KIND_I64 => Value::I64(0),
        VALUE_KIND_F64 => Value::F64(0.0),
        VALUE_KIND_ENUM => {
            if value_type == 0 {
                Value::Null
            } else {
                Value::Enum(0)
            }
        }
        VALUE_KIND_STRUCT => zero_of_struct(value_type).map_or(Value::Null, Value::Struct),
        _ => Value::Null,
    }
}

/// One property value. Clones share object and foreign handles; the last clone of a
/// [`Value::Foreign`] releases it exactly once.
#[derive(Clone)]
pub enum Value {
    Null,
    Bool(bool),
    I32(i32),
    I64(i64),
    F64(f64),
    Str(Rc<str>),
    Enum(i64),
    Struct(StructValue),
    Object(Strong<DependencyObject>),
    Foreign(Rc<ForeignRef>),
}

impl Value {
    /// The `VALUE_KIND_*` tag of this value (`VALUE_KIND_NULL` for [`Value::Null`]).
    pub fn kind(&self) -> i32 {
        match self {
            Value::Null => VALUE_KIND_NULL,
            Value::Bool(_) => VALUE_KIND_BOOL,
            Value::I32(_) => VALUE_KIND_I32,
            Value::I64(_) => VALUE_KIND_I64,
            Value::F64(_) => VALUE_KIND_F64,
            Value::Str(_) => VALUE_KIND_STRING,
            Value::Enum(_) => VALUE_KIND_ENUM,
            Value::Struct(_) => VALUE_KIND_STRUCT,
            Value::Object(_) => VALUE_KIND_OBJECT,
            Value::Foreign(_) => VALUE_KIND_FOREIGN,
        }
    }

    /// Converts a generated `PropInfo::default` into a `Value`. `Computed` and `Zero` resolve
    /// to the zero-of-type value (a class hook supplies computed defaults; see
    /// `property_system.rs`).
    pub fn from_default(default: &DefaultValue, prop: &PropInfo) -> Value {
        match default {
            DefaultValue::Zero | DefaultValue::Computed => {
                zero_of_type(prop.value_kind, prop.value_type)
            }
            DefaultValue::Null => Value::Null,
            DefaultValue::Bool(b) => Value::Bool(*b),
            DefaultValue::I32(v) => Value::I32(*v),
            DefaultValue::I64(v) => Value::I64(*v),
            DefaultValue::F64(v) => Value::F64(*v),
            DefaultValue::Str(s) => Value::Str(Rc::from(*s)),
            DefaultValue::Enum(v) => Value::Enum(*v),
            DefaultValue::Struct(values) => struct_from_fields(prop.value_type, values)
                .map_or_else(|| zero_of_type(prop.value_kind, prop.value_type), Value::Struct),
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::I32(a), Value::I32(b)) => a == b,
            (Value::I64(a), Value::I64(b)) => a == b,
            // WinUI's UpdateValueHelper<float>: both NaN compares equal, otherwise ==.
            (Value::F64(a), Value::F64(b)) => a == b || (a.is_nan() && b.is_nan()),
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Enum(a), Value::Enum(b)) => a == b,
            (Value::Struct(a), Value::Struct(b)) => a == b,
            (Value::Object(a), Value::Object(b)) => a.ptr_eq(b),
            (Value::Foreign(a), Value::Foreign(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Null => f.write_str("Null"),
            Value::Bool(v) => write!(f, "Bool({v})"),
            Value::I32(v) => write!(f, "I32({v})"),
            Value::I64(v) => write!(f, "I64({v})"),
            Value::F64(v) => write!(f, "F64({v})"),
            Value::Str(v) => write!(f, "Str({v:?})"),
            Value::Enum(v) => write!(f, "Enum({v})"),
            Value::Struct(v) => write!(f, "Struct({v:?})"),
            Value::Object(_) => f.write_str("Object(..)"),
            Value::Foreign(_) => f.write_str("Foreign(..)"),
        }
    }
}
