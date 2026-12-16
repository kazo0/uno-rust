//! `IPathBuilder` and `IPrimitiveGeometryBuilder`: imperative and whole-primitive geometry builders.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IPathBuilder.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IPrimitiveGeometryBuilder.cs

use std::sync::Arc;

use uno_types::{PointF, RectF};

use crate::drawing_enums::GeometryFillRule;
use crate::geometry::Geometry;

/// Imperative "pen" builder: a single contour advanced by move/line/curve/arc verbs.
pub trait PathBuilder {
    fn move_to(&mut self, point: PointF);
    fn line_to(&mut self, point: PointF);
    fn cubic_to(&mut self, control1: PointF, control2: PointF, end: PointF);
    fn quadratic_to(&mut self, control: PointF, end: PointF);
    /// Adds an elliptical arc to `end` (SVG/D2D-style: radii, x-axis rotation in degrees,
    /// large-arc and clockwise flags).
    fn arc_to(
        &mut self,
        radius: PointF,
        rotation_angle: f32,
        is_large_arc: bool,
        clockwise: bool,
        end: PointF,
    );
    fn close(&mut self);
    fn fill_rule(&self) -> GeometryFillRule;
    fn set_fill_rule(&mut self, rule: GeometryFillRule);
    /// Produces the geometry and resets the builder (contours cleared, fill rule back to NonZero).
    fn build(&mut self) -> Arc<dyn Geometry>;
}

/// Whole-primitive builder: each `Add*` appends an independent, self-closed sub-contour.
pub trait PrimitiveGeometryBuilder {
    fn add_rectangle(&mut self, rect: RectF);
    fn add_rounded_rectangle(&mut self, rect: RectF, radius_x: f32, radius_y: f32);
    fn add_rounded_rectangle_corners(
        &mut self,
        rect: RectF,
        top_left: PointF,
        top_right: PointF,
        bottom_right: PointF,
        bottom_left: PointF,
    );
    fn add_ellipse(&mut self, center: PointF, radius_x: f32, radius_y: f32);
    fn add_geometry(&mut self, geometry: &dyn Geometry);
    fn fill_rule(&self) -> GeometryFillRule;
    fn set_fill_rule(&mut self, rule: GeometryFillRule);
    fn build(&mut self) -> Arc<dyn Geometry>;
}
