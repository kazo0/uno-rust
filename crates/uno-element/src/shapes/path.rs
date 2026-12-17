//! `Microsoft.UI.Xaml.Shapes.Path`: a shape drawing any `Geometry` (LAYT-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/path.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Shapes/Path.cs
//! Implements: Microsoft.UI.Xaml.Shapes.Path
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_Path.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_Path_FillRule.cs
//!
//! `Data` is drawn with its `Transform` (`GetTransformedGeometry`); the fill uses the fill-only
//! path (`GetTransformedFilledGeometry`, figures with `IsFilled = false` left out). Layout is
//! `MeasureAbsoluteShape`/`ArrangeAbsoluteShape`. A change anywhere inside `Data` (a figure, a
//! segment, a point, a transform) re-measures the path through the geometry links
//! (`Path.OnDataGeometryChanged` -> `InvalidateMeasure`). A markup string becomes a
//! `PathGeometry` through the one path mini-language parser (`uno_types::parse_geometry`).

use uno_base::Strong;
use uno_gfx::PathData;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_PATH_DATA, TYPE_PATH};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};
use uno_types::{RectF, SizeF};

use crate::geometry::{Geometry, object_property};
use crate::path_geometry::PathGeometry;
use crate::shapes::shape::{
    SHAPE_VTABLE, arrange_absolute, create_shape, measure_absolute, shape_default_value,
};

pub(crate) static PATH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PATH),
    base: Some(&SHAPE_VTABLE),
    create: Some(create_path),
    default_value: Some(shape_default_value),
    measure_override: Some(path_measure),
    arrange_override: Some(path_arrange),
    ..ClassVTable::EMPTY
};

fn create_path(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_shape(type_index, &PATH_VTABLE)
}

fn data(path: &DependencyObject) -> Option<Strong<DependencyObject>> {
    object_property(path, PROP_PATH_DATA).filter(|data| Geometry::is_geometry(data))
}

/// `Path.GetPath`: `Data.GetTransformedGeometry()`.
fn outline(path: &DependencyObject) -> Option<PathData> {
    data(path).and_then(|data| Geometry::path(&data))
}

fn path_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    measure_absolute(element, available, outline(element).as_ref())
}

fn path_arrange(element: &DependencyObject, final_rect: RectF) -> SizeF {
    let size = SizeF {
        width: final_rect.width,
        height: final_rect.height,
    };
    let fill = data(element).and_then(|data| Geometry::filled_path(&data));
    arrange_absolute(element, size, outline(element), fill)
}

/// Why `Path::set_data_markup` refused its input.
#[derive(Debug)]
pub enum PathDataError {
    /// The markup is not valid path mini-language.
    Parse(uno_types::ConvertError),
    /// The property system refused the value.
    Property(PropertyError),
}

/// Entry points for `Microsoft.UI.Xaml.Shapes.Path`.
pub struct Path;

impl Path {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &PATH_VTABLE
    }

    /// Creates a path with no `Data` (`Stretch` None).
    pub fn create() -> Strong<DependencyObject> {
        create_path(TypeIndex(TYPE_PATH))
    }

    /// Sets `Data` to a geometry.
    pub fn set_data(path: &DependencyObject, geometry: &Strong<DependencyObject>) -> Result<(), PropertyError> {
        path.set_value(PropertyIndex(PROP_PATH_DATA), Value::Object(geometry.clone()))
    }

    /// Sets `Data` from path markup (XAML `Data="M0,0 L10,0 Z"`), returning the new geometry.
    pub fn set_data_markup(path: &DependencyObject, markup: &str) -> Result<Strong<DependencyObject>, PathDataError> {
        let geometry = PathGeometry::parse(markup).map_err(PathDataError::Parse)?;
        Self::set_data(path, &geometry).map_err(PathDataError::Property)?;
        Ok(geometry)
    }
}
