//! `IGeometry` and `IGeometryFactory`: backend-neutral handles to immutable 2D geometry.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IGeometry.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IGeometryFactory.cs

use std::any::Any;
use std::sync::Arc;

use uno_types::{PointF, RectF};

use crate::drawing_enums::{GeometryCombineMode, GeometryFillRule};
use crate::path_builder::{PathBuilder, PrimitiveGeometryBuilder};
use crate::stroke_style::StrokeStyle;

/// Backend-neutral handle to an immutable 2D geometry (path).
pub trait Geometry: Any {
    fn as_any(&self) -> &dyn Any;

    /// The tight (on-curve) bounds of the geometry.
    fn bounds(&self) -> RectF;
    /// The fill rule a backend renderer must use when filling this geometry.
    fn fill_rule(&self) -> GeometryFillRule;
    /// Whether the geometry contains no drawable area.
    fn is_empty(&self) -> bool;
    /// The number of path verbs making up the geometry.
    fn segment_count(&self) -> i32;
    /// Whether the filled interior of the geometry contains `point`.
    fn fill_contains(&self, point: PointF) -> bool;
    /// Returns a geometry with `matrix` baked in.
    fn transform(&self, matrix: &[f32; 6]) -> Arc<dyn Geometry>;
    /// Returns a new geometry combining this one and `other` per `mode`.
    fn combine(&self, other: &dyn Geometry, mode: GeometryCombineMode) -> Arc<dyn Geometry>;
    /// Returns the fill region of this geometry, optionally trimmed to `[trim_start, trim_end]`.
    fn get_filled_geometry(&self, trim_start: f32, trim_end: f32) -> Arc<dyn Geometry>;
    /// Returns the fill region produced by stroking this geometry with `style`.
    fn get_stroke_fill_geometry(&self, style: &StrokeStyle) -> Arc<dyn Geometry>;
}

/// Mints `Geometry` via the point-by-point and whole-primitive builders.
pub trait GeometryFactory {
    fn create_path_builder(&self) -> Result<Box<dyn PathBuilder>, crate::GfxError>;
    fn create_primitive_geometry_builder(
        &self,
    ) -> Result<Box<dyn PrimitiveGeometryBuilder>, crate::GfxError>;
}
