//! Backend-neutral plain-data path description, small enough to cross the render-thread boundary
//! in a frame snapshot (D-06).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IPathBuilder.cs
//!
//! `PathBuilder` builds backend geometry for recording; `PathData` carries the same verbs as plain
//! values so a clip recorded on the UI thread can be rebuilt and applied by a session on another
//! thread.

use crate::drawing_enums::GeometryFillRule;
use crate::{PointF, RectF};

/// One path verb, in `PathBuilder` order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathCommand {
    MoveTo(PointF),
    LineTo(PointF),
    CubicTo {
        control1: PointF,
        control2: PointF,
        end: PointF,
    },
    QuadraticTo {
        control: PointF,
        end: PointF,
    },
    ArcTo {
        radius: PointF,
        rotation_angle: f32,
        is_large_arc: bool,
        clockwise: bool,
        end: PointF,
    },
    Close,
}

/// A path as plain data: verbs plus fill rule. No backend handles.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PathData {
    pub commands: Vec<PathCommand>,
    pub fill_rule: GeometryFillRule,
}

impl PathData {
    pub fn new(fill_rule: GeometryFillRule) -> Self {
        Self {
            commands: Vec::new(),
            fill_rule,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Conservative bounds: the bounding box of every control point (Bezier curves stay inside
    /// their control polygon, so this never under-reports).
    pub fn bounds(&self) -> RectF {
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut include = |point: PointF| {
            min_x = min_x.min(point.x);
            min_y = min_y.min(point.y);
            max_x = max_x.max(point.x);
            max_y = max_y.max(point.y);
        };
        for command in &self.commands {
            match *command {
                PathCommand::MoveTo(p) | PathCommand::LineTo(p) => include(p),
                PathCommand::CubicTo {
                    control1,
                    control2,
                    end,
                } => {
                    include(control1);
                    include(control2);
                    include(end);
                }
                PathCommand::QuadraticTo { control, end } => {
                    include(control);
                    include(end);
                }
                PathCommand::ArcTo { end, .. } => include(end),
                PathCommand::Close => {}
            }
        }
        if min_x > max_x || min_y > max_y {
            RectF::default()
        } else {
            RectF {
                x: min_x,
                y: min_y,
                width: max_x - min_x,
                height: max_y - min_y,
            }
        }
    }

    /// Applies a row-vector `Matrix3x2` to every point in the path.
    pub fn transform(&self, matrix: &[f32; 6]) -> PathData {
        let map = |p: PointF| PointF {
            x: p.x * matrix[0] + p.y * matrix[2] + matrix[4],
            y: p.x * matrix[1] + p.y * matrix[3] + matrix[5],
        };
        let commands = self
            .commands
            .iter()
            .map(|command| match *command {
                PathCommand::MoveTo(p) => PathCommand::MoveTo(map(p)),
                PathCommand::LineTo(p) => PathCommand::LineTo(map(p)),
                PathCommand::CubicTo {
                    control1,
                    control2,
                    end,
                } => PathCommand::CubicTo {
                    control1: map(control1),
                    control2: map(control2),
                    end: map(end),
                },
                PathCommand::QuadraticTo { control, end } => PathCommand::QuadraticTo {
                    control: map(control),
                    end: map(end),
                },
                PathCommand::ArcTo {
                    radius,
                    rotation_angle,
                    is_large_arc,
                    clockwise,
                    end,
                } => PathCommand::ArcTo {
                    radius,
                    rotation_angle,
                    is_large_arc,
                    clockwise,
                    end: map(end),
                },
                PathCommand::Close => PathCommand::Close,
            })
            .collect();
        PathData {
            commands,
            fill_rule: self.fill_rule,
        }
    }
}
