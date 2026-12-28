//! WinUI value structs and string converters (OBJM-06): Thickness, GridLength,
//! CornerRadius, Duration, KeyTime, Matrix, Color, geometry/URI parsing.
//!
//! No dependencies so `uno-props` stays free of string parsing.

#![forbid(unsafe_code)]

pub mod color_conversions;
pub mod corner_radius;
pub mod duration;
pub mod float_types;
pub mod geometry;
pub mod grid_length;
pub mod key_time;
pub mod known_colors;
pub mod matrix;
pub mod repeat_behavior;
pub mod string_conversions;
pub mod types;
pub mod uri;

pub use color_conversions::color_from_string;
pub use corner_radius::corner_radius_from_string;
pub use duration::duration_from_string;
pub use float_types::{PointF, RectF, SizeF};
pub use geometry::{FillRule, PathData, PathFigure, PathSegment, parse_geometry};
pub use grid_length::grid_length_from_string;
pub use key_time::key_time_from_string;
pub use matrix::matrix_from_string;
pub use repeat_behavior::repeat_behavior_from_string;
pub use string_conversions::{
    array_from_string, doubles_from_string, font_weight_from_string, grid_lengths_from_string, point_from_string,
    points_from_string, rect_from_string, size_from_string, thickness_from_string,
};
pub use types::{
    Color, ConvertError, ConvertErrorKind, CornerRadius, Duration, FontWeight, GridLength,
    GridUnitType, KeyTime, Matrix, Point, Rect, RepeatBehavior, Size, Thickness,
};
pub use uri::Uri;
