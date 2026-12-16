//! `Microsoft.UI.Xaml.Media.Geometry`: the base of every XAML geometry (LAYT-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/inc/geometry.h
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/geometry.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Geometry.cs
//! Implements: Microsoft.UI.Xaml.Media.Geometry
//!
//! The base carries the `Transform` property, the read-only `Bounds` (the path bounds with the
//! transform applied, `RectangleGeometry.ComputeBounds` in Uno), the static `Empty` geometry and
//! `StandardFlatteningTolerance` (0.25). `Geometry::path` turns a geometry into plain
//! `uno-gfx` `PathData` (the shared representation shapes and clips consume); plan 03-21 adds
//! the rest of the geometry family and reuses this module.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_GEOMETRY_BOUNDS, PROP_GEOMETRY_EMPTY, PROP_GEOMETRY_STANDARDFLATTENINGTOLERANCE,
    PROP_GEOMETRY_TRANSFORM, TYPE_GEOMETRY, TYPE_RECTANGLEGEOMETRY,
};
use uno_gfx::PathData;
use uno_props::{ClassVTable, DependencyObject, StructValue, Value};
use uno_types::{Point, Rect, RectF};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::rectangle_geometry::RectangleGeometry;
use crate::transform::{IDENTITY_3X2, Transform};

pub(crate) static GEOMETRY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GEOMETRY),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    default_value: Some(geometry_default_value),
    ..ClassVTable::EMPTY
};

/// `Geometry.Bounds` is read-only and computed on read (`ComputeBounds`).
fn geometry_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    if property == PropertyIndex(PROP_GEOMETRY_BOUNDS) {
        let bounds = Geometry::bounds(object);
        return Some(Value::Struct(StructValue::Rect(Rect {
            x: f64::from(bounds.x),
            y: f64::from(bounds.y),
            width: f64::from(bounds.width),
            height: f64::from(bounds.height),
        })));
    }
    GEOMETRY_VTABLE
        .base
        .and_then(|base| base.default_value)
        .and_then(|hook| hook(object, property))
}

/// Entry points for `Microsoft.UI.Xaml.Media.Geometry`.
pub struct Geometry;

impl Geometry {
    /// The class vtable, for base chaining (Geometry is abstract; activation refuses it).
    pub const fn class_vtable() -> &'static ClassVTable {
        &GEOMETRY_VTABLE
    }

    /// Whether `object` is a `Geometry` or a subclass.
    pub fn is_geometry(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_GEOMETRY), object.type_index())
    }

    /// The geometry's `Transform` property, when set to a `Transform`.
    pub fn transform(geometry: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match geometry.get_value(PropertyIndex(PROP_GEOMETRY_TRANSFORM)) {
            Value::Object(transform) if Transform::is_transform(&transform) => Some(transform),
            _ => None,
        }
    }

    /// The geometry's `Transform` matrix in `f32`, or `None` when unset/identity.
    pub fn transform_matrix(geometry: &DependencyObject) -> Option<[f32; 6]> {
        let transform = Self::transform(geometry)?;
        let matrix = Transform::matrix(&transform);
        (matrix != IDENTITY_3X2).then_some(matrix)
    }

    /// The geometry's path in its own coordinates with `Transform` applied, as plain
    /// `uno-gfx` path data (`GetTransformedGeometry`). `None` for a geometry type not yet
    /// ported (plan 03-21 adds the rest).
    pub fn path(geometry: &DependencyObject) -> Option<PathData> {
        let mut path = raw_path(geometry)?;
        if let Some(matrix) = Self::transform_matrix(geometry) {
            path = path.transform(&matrix);
        }
        Some(path)
    }

    /// `Geometry.Bounds` (`ComputeBounds`): the path bounds with the transform applied.
    pub fn bounds(geometry: &DependencyObject) -> RectF {
        Self::path(geometry)
            .map(|path| path.bounds())
            .unwrap_or_default()
    }

    /// `Geometry.StandardFlatteningTolerance` (static, 0.25).
    pub fn standard_flattening_tolerance() -> f64 {
        let _ = PROP_GEOMETRY_STANDARDFLATTENINGTOLERANCE;
        0.25
    }

    /// `Geometry.Empty` (static): an empty geometry (WinUI returns an empty `PathGeometry`; the
    /// PathGeometry port is plan 03-21, and an empty `RectangleGeometry` has the same empty
    /// path and zero bounds).
    pub fn empty() -> Strong<DependencyObject> {
        let _ = PROP_GEOMETRY_EMPTY;
        RectangleGeometry::create()
    }
}

/// The geometry's own path without its `Transform` applied.
pub(crate) fn raw_path(geometry: &DependencyObject) -> Option<PathData> {
    if is_assignable_from(TypeIndex(TYPE_RECTANGLEGEOMETRY), geometry.type_index()) {
        return Some(crate::rectangle_geometry::path(geometry));
    }
    None
}

/// Builds a rounded-rectangle `PathData` with separate x/y corner radii (`rx`, `ry`), each
/// clamped to half the rect side (Skia's `addRoundRect` rule). Cubic arcs use the circle
/// kappa `0.5522848`, matching Uno's `CompositionGeometry.BuildRoundedRectangleGeometry`.
pub(crate) fn rounded_rectangle_path(
    rect: RectF,
    radius_x: f32,
    radius_y: f32,
) -> PathData {
    use uno_gfx::{GeometryFillRule, PathCommand, PointF};

    let rx = radius_x.abs().min(rect.width * 0.5);
    let ry = radius_y.abs().min(rect.height * 0.5);
    if rx == 0.0 || ry == 0.0 {
        return rectangle_path(rect);
    }
    const KAPPA: f32 = 0.552_284_8;
    let bx = (1.0 - KAPPA) * rx;
    let by = (1.0 - KAPPA) * ry;

    let mut commands = Vec::new();
    let mut last = PointF {
        x: rect.x + rx,
        y: rect.y,
    };
    commands.push(PathCommand::MoveTo(last));

    // Top line.
    last.x += rect.width - 2.0 * rx;
    commands.push(PathCommand::LineTo(last));
    // Top-right arc.
    commands.push(PathCommand::CubicTo {
        control1: PointF {
            x: last.x + bx,
            y: last.y,
        },
        control2: PointF {
            x: last.x + rx,
            y: last.y + by,
        },
        end: PointF {
            x: last.x + rx,
            y: last.y + ry,
        },
    });
    last.x += rx;
    last.y += ry;
    // Right line.
    last.y += rect.height - 2.0 * ry;
    commands.push(PathCommand::LineTo(last));
    // Bottom-right arc.
    commands.push(PathCommand::CubicTo {
        control1: PointF {
            x: last.x,
            y: last.y + by,
        },
        control2: PointF {
            x: last.x - bx,
            y: last.y + ry,
        },
        end: PointF {
            x: last.x - rx,
            y: last.y + ry,
        },
    });
    last.x -= rx;
    last.y += ry;
    // Bottom line.
    last.x -= rect.width - 2.0 * rx;
    commands.push(PathCommand::LineTo(last));
    // Bottom-left arc.
    commands.push(PathCommand::CubicTo {
        control1: PointF {
            x: last.x - bx,
            y: last.y,
        },
        control2: PointF {
            x: last.x - rx,
            y: last.y - by,
        },
        end: PointF {
            x: last.x - rx,
            y: last.y - ry,
        },
    });
    last.x -= rx;
    last.y -= ry;
    // Left line.
    last.y -= rect.height - 2.0 * ry;
    commands.push(PathCommand::LineTo(last));
    // Top-left arc.
    commands.push(PathCommand::CubicTo {
        control1: PointF {
            x: last.x,
            y: last.y - by,
        },
        control2: PointF {
            x: last.x + bx,
            y: last.y - ry,
        },
        end: PointF {
            x: last.x + rx,
            y: last.y - ry,
        },
    });
    commands.push(PathCommand::Close);

    PathData {
        commands,
        fill_rule: GeometryFillRule::NonZero,
    }
}

/// A plain rectangle path (`CompositionGeometry.BuildRectangleGeometry`).
pub(crate) fn rectangle_path(rect: RectF) -> PathData {
    use uno_gfx::{GeometryFillRule, PathCommand, PointF};

    PathData {
        commands: vec![
            PathCommand::MoveTo(PointF {
                x: rect.x,
                y: rect.y,
            }),
            PathCommand::LineTo(PointF {
                x: rect.x + rect.width,
                y: rect.y,
            }),
            PathCommand::LineTo(PointF {
                x: rect.x + rect.width,
                y: rect.y + rect.height,
            }),
            PathCommand::LineTo(PointF {
                x: rect.x,
                y: rect.y + rect.height,
            }),
            PathCommand::Close,
        ],
        fill_rule: GeometryFillRule::NonZero,
    }
}

/// Reads a `Rect` dependency property as `RectF` in `f32` (D-01).
pub(crate) fn rect_property(element: &DependencyObject, property: u32) -> RectF {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Rect(rect)) => RectF {
            x: rect.x as f32,
            y: rect.y as f32,
            width: rect.width as f32,
            height: rect.height as f32,
        },
        _ => RectF::default(),
    }
}

/// Reads a `Point` dependency property as `PointF`.
#[allow(dead_code)]
pub(crate) fn point_property(element: &DependencyObject, property: u32) -> Point {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Point(point)) => point,
        _ => Point::default(),
    }
}
