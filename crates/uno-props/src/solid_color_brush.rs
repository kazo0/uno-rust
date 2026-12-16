//! `Microsoft.UI.Xaml.Media.SolidColorBrush`: the first concrete `DependencyObject`
//! (OBJM-06 brush-from-string, OBJM-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/SolidColorBrush.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/SolidColorBrush.cs
//! Implements: Microsoft.UI.Xaml.Media.SolidColorBrush, Microsoft.UI.Xaml.Media.Brush
//!
//! `CSolidColorBrush::Create` (:19-38) builds a brush from a string or color through
//! `FromStringOrColor` (:48-79), which parses the color and stores it on the content property
//! (`SolidColorBrush.Color`). `Opacity` is inherited from `Brush` (`Brush.cpp`). The class
//! chain is declared here as static vtables: SolidColorBrush -> Brush -> DependencyObject.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BRUSH_OPACITY, PROP_SOLIDCOLORBRUSH_COLOR, TYPE_BRUSH, TYPE_DEPENDENCYOBJECT,
    TYPE_SOLIDCOLORBRUSH,
};
use uno_types::{Color, ConvertError, color_from_string};

use crate::class_vtable::ClassVTable;
use crate::dependency_object::DependencyObject;
use crate::value::{StructValue, Value};

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

static BRUSH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BRUSH),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

static SOLID_COLOR_BRUSH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SOLIDCOLORBRUSH),
    base: Some(&BRUSH_VTABLE),
    create: Some(create_solid_color_brush),
    ..ClassVTable::EMPTY
};

fn create_solid_color_brush(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &SOLID_COLOR_BRUSH_VTABLE)
}

/// Entry points for the abstract `Microsoft.UI.Xaml.Media.Brush` base: the vtable every brush
/// class chains to and the shared `Opacity` read (`Brush.cpp`, Uno `Brush.cs`).
pub struct Brush;

impl Brush {
    /// The `Brush` class vtable, the base of every brush class (gradient and composition brushes
    /// chain to it from `uno-element`, plan 03-20).
    pub const fn class_vtable() -> &'static ClassVTable {
        &BRUSH_VTABLE
    }

    /// Whether `object` is a `Brush` or a subclass.
    pub fn is_brush(object: &DependencyObject) -> bool {
        uno_meta::metadata_api::is_assignable_from(TypeIndex(TYPE_BRUSH), object.type_index())
    }

    /// `Brush.Opacity` (default 1.0).
    pub fn opacity(brush: &DependencyObject) -> f64 {
        match brush.get_value(PropertyIndex(PROP_BRUSH_OPACITY)) {
            Value::F64(value) => value,
            _ => 1.0,
        }
    }
}

/// Entry points for `Microsoft.UI.Xaml.Media.SolidColorBrush`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct SolidColorBrush;

impl SolidColorBrush {
    /// The class vtable, for activation by name (plan 02-12).
    pub const fn class_vtable() -> &'static ClassVTable {
        &SOLID_COLOR_BRUSH_VTABLE
    }

    /// Creates an empty brush (Color defaults to transparent black, Opacity to 1.0).
    pub fn create() -> Strong<DependencyObject> {
        create_solid_color_brush(TypeIndex(TYPE_SOLIDCOLORBRUSH))
    }

    /// Brush-from-string (`CSolidColorBrush::FromStringOrColor`): parses a color name or
    /// `#AARRGGBB` and sets it as the brush's Color.
    pub fn from_string(input: &str) -> Result<Strong<DependencyObject>, ConvertError> {
        let color = color_from_string(input)?;
        let brush = Self::create();
        // Property, value kind and struct type are fixed for a fresh SolidColorBrush.
        let result = brush.set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color)),
        );
        debug_assert!(result.is_ok(), "SolidColorBrush.Color rejects a Color: {result:?}");
        Ok(brush)
    }

    /// The brush's Color, if it holds one.
    pub fn color(brush: &DependencyObject) -> Option<Color> {
        match brush.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)) {
            Value::Struct(StructValue::Color(color)) => Some(color),
            _ => None,
        }
    }

    /// The brush's Opacity (default 1.0 from the generated `Brush.Opacity` default).
    pub fn opacity(brush: &DependencyObject) -> Option<f64> {
        match brush.get_value(PropertyIndex(PROP_BRUSH_OPACITY)) {
            Value::F64(value) => Some(value),
            _ => None,
        }
    }
}
