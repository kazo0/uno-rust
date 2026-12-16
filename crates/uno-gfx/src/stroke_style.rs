//! Backend-neutral description of how a geometry is stroked.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/StrokeStyle.cs

use crate::drawing_enums::{StrokeCap, StrokeJoin};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct StrokeStyle {
    pub thickness: f32,
    pub start_cap: StrokeCap,
    pub end_cap: StrokeCap,
    pub dash_cap: StrokeCap,
    pub line_join: StrokeJoin,
    pub miter_limit: f32,
    /// Dash intervals in geometry units, or empty for a solid stroke.
    pub dash_array: Vec<f32>,
    pub dash_offset: f32,
    pub trim_start: f32,
    pub trim_end: f32,
}
