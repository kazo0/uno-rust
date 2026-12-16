//! A rectangle with (possibly non-uniform) per-corner radii, ordered TL, TR, BR, BL.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/RoundRectangle.cs

use uno_types::{PointF, RectF};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct RoundRect {
    pub rect: RectF,
    pub top_left: PointF,
    pub top_right: PointF,
    pub bottom_right: PointF,
    pub bottom_left: PointF,
}
