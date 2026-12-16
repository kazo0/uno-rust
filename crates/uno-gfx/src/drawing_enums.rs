//! Drawing enums: clip operations, gradient tile modes, stroke caps and joins, fill rules and
//! geometry combine modes.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/DrawingEnums.cs

/// How a clip combines with the current clip region.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ClipOp {
    #[default]
    Intersect,
    Difference,
}

/// How a gradient extends past its defined stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GradientTileMode {
    #[default]
    Clamp,
    Repeat,
    Mirror,
}

/// Stroke end-cap style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StrokeCap {
    #[default]
    Butt,
    Round,
    Square,
    Triangle,
}

/// Stroke line-join style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StrokeJoin {
    #[default]
    Miter,
    Round,
    Bevel,
    MiterOrBevel,
}

/// Winding rule used to fill a geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GeometryFillRule {
    #[default]
    NonZero,
    EvenOdd,
}

/// Boolean combination modes for `Geometry::combine`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GeometryCombineMode {
    #[default]
    Union,
    Intersect,
    Difference,
    Xor,
}
