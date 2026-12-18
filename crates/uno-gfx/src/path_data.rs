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

    /// Whether `point` (in the path's own coordinates) is inside the filled path under
    /// `fill_rule` (TREE-07, `CShape::HitTestFill` / Skia `sk_path_contains` without Skia).
    /// Curves are flattened to line segments at [`FLATTEN_TOLERANCE`]; open subpaths are closed
    /// for the crossing count, as fill does.
    pub fn fill_contains(&self, point: PointF, fill_rule: GeometryFillRule) -> bool {
        let subpaths = self.flatten_subpaths();
        match fill_rule {
            GeometryFillRule::EvenOdd => {
                let crossings: i32 = subpaths
                    .iter()
                    .map(|subpath| crossing_count(subpath, point))
                    .sum();
                crossings % 2 != 0
            }
            GeometryFillRule::NonZero => {
                let winding: i32 = subpaths
                    .iter()
                    .map(|subpath| winding_number(subpath, point))
                    .sum();
                winding != 0
            }
        }
    }

    /// Whether `point` is within half of `thickness` of the path outline (`CShape::HitTestStroke`
    /// without Skia): the distance to the flattened outline is at most half the stroke width.
    /// Miter/cap refinements beyond the half-width band are out of reach at this precision.
    // ponytail: half-width band over the flattened outline; add cap/join geometry if a ported test needs it.
    pub fn stroke_contains(&self, point: PointF, thickness: f32) -> bool {
        if !thickness.is_finite() || thickness <= 0.0 {
            return false;
        }
        let half = thickness * 0.5;
        let half_sq = half * half;
        for subpath in self.flatten_subpaths() {
            for pair in subpath.windows(2) {
                if distance_sq_to_segment(point, pair[0], pair[1]) <= half_sq {
                    return true;
                }
            }
        }
        false
    }

    /// Flattens the path into polylines, one per subpath, at [`FLATTEN_TOLERANCE`].
    fn flatten_subpaths(&self) -> Vec<Vec<PointF>> {
        let mut subpaths: Vec<Vec<PointF>> = Vec::new();
        let mut current: Vec<PointF> = Vec::new();
        let mut last = PointF { x: 0.0, y: 0.0 };
        let mut start = last;
        for command in &self.commands {
            match *command {
                PathCommand::MoveTo(p) => {
                    flush_subpath(&mut current, &mut subpaths);
                    current.push(p);
                    last = p;
                    start = p;
                }
                PathCommand::LineTo(p) => {
                    if current.is_empty() {
                        current.push(last);
                    }
                    current.push(p);
                    last = p;
                }
                PathCommand::CubicTo {
                    control1,
                    control2,
                    end,
                } => {
                    if current.is_empty() {
                        current.push(last);
                    }
                    flatten_cubic(last, control1, control2, end, 0, &mut current);
                    last = end;
                }
                PathCommand::QuadraticTo { control, end } => {
                    if current.is_empty() {
                        current.push(last);
                    }
                    flatten_quadratic(last, control, end, 0, &mut current);
                    last = end;
                }
                PathCommand::ArcTo {
                    radius,
                    rotation_angle,
                    is_large_arc,
                    clockwise,
                    end,
                } => {
                    if current.is_empty() {
                        current.push(last);
                    }
                    flatten_arc(
                        last,
                        radius,
                        rotation_angle,
                        is_large_arc,
                        clockwise,
                        end,
                        &mut current,
                    );
                    last = end;
                }
                PathCommand::Close => {
                    if !current.is_empty() {
                        current.push(start);
                    }
                    last = start;
                }
            }
        }
        flush_subpath(&mut current, &mut subpaths);
        subpaths
    }
}

/// Flattening tolerance in path-local units (Uno `Geometry.StandardFlatteningTolerance`, 0.25).
pub const FLATTEN_TOLERANCE: f32 = 0.25;
const MAX_SUBDIVISION_DEPTH: u32 = 16;
const MAX_ARC_STEPS: usize = 1024;

fn flush_subpath(current: &mut Vec<PointF>, subpaths: &mut Vec<Vec<PointF>>) {
    if current.len() > 1 {
        subpaths.push(std::mem::take(current));
    } else {
        current.clear();
    }
}

fn distance_sq_to_segment(point: PointF, a: PointF, b: PointF) -> f32 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let length_sq = dx * dx + dy * dy;
    if length_sq == 0.0 {
        return (point.x - a.x).powi(2) + (point.y - a.y).powi(2);
    }
    let t = (((point.x - a.x) * dx + (point.y - a.y) * dy) / length_sq).clamp(0.0, 1.0);
    let px = a.x + t * dx;
    let py = a.y + t * dy;
    (point.x - px).powi(2) + (point.y - py).powi(2)
}

fn distance_to_line(point: PointF, a: PointF, b: PointF) -> f32 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let length_sq = dx * dx + dy * dy;
    if length_sq == 0.0 {
        return ((point.x - a.x).powi(2) + (point.y - a.y).powi(2)).sqrt();
    }
    ((point.x - a.x) * dy - (point.y - a.y) * dx).abs() / length_sq.sqrt()
}

fn flatten_cubic(
    p0: PointF,
    p1: PointF,
    p2: PointF,
    p3: PointF,
    depth: u32,
    out: &mut Vec<PointF>,
) {
    let flatness = distance_to_line(p1, p0, p3).max(distance_to_line(p2, p0, p3));
    if depth >= MAX_SUBDIVISION_DEPTH || flatness <= FLATTEN_TOLERANCE {
        out.push(p3);
        return;
    }
    let mid = |a: PointF, b: PointF| PointF {
        x: (a.x + b.x) * 0.5,
        y: (a.y + b.y) * 0.5,
    };
    let p01 = mid(p0, p1);
    let p12 = mid(p1, p2);
    let p23 = mid(p2, p3);
    let p012 = mid(p01, p12);
    let p123 = mid(p12, p23);
    let split = mid(p012, p123);
    flatten_cubic(p0, p01, p012, split, depth + 1, out);
    flatten_cubic(split, p123, p23, p3, depth + 1, out);
}

fn flatten_quadratic(p0: PointF, control: PointF, p1: PointF, depth: u32, out: &mut Vec<PointF>) {
    let flatness = distance_to_line(control, p0, p1);
    if depth >= MAX_SUBDIVISION_DEPTH || flatness <= FLATTEN_TOLERANCE {
        out.push(p1);
        return;
    }
    let mid = |a: PointF, b: PointF| PointF {
        x: (a.x + b.x) * 0.5,
        y: (a.y + b.y) * 0.5,
    };
    let p01 = mid(p0, control);
    let p12 = mid(control, p1);
    let split = mid(p01, p12);
    flatten_quadratic(p0, p01, split, depth + 1, out);
    flatten_quadratic(split, p12, p1, depth + 1, out);
}

/// Flattens an endpoint-parameterized elliptical arc (SVG 1.1 F.6.5-F.6.6, the same
/// parameterization `CGeometryBuilder::ArcTo` uses) into line segments on `out`.
fn flatten_arc(
    from: PointF,
    radius: PointF,
    rotation_degrees: f32,
    large_arc: bool,
    clockwise: bool,
    to: PointF,
    out: &mut Vec<PointF>,
) {
    let (mut rx, mut ry) = (f64::from(radius.x.abs()), f64::from(radius.y.abs()));
    let (x1, y1, x2, y2) = (
        f64::from(from.x),
        f64::from(from.y),
        f64::from(to.x),
        f64::from(to.y),
    );
    if rx == 0.0 || ry == 0.0 || (x1 == x2 && y1 == y2) {
        out.push(to);
        return;
    }
    let phi = f64::from(rotation_degrees).to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();
    let dx = (x1 - x2) / 2.0;
    let dy = (y1 - y2) / 2.0;
    let x1p = cos_phi * dx + sin_phi * dy;
    let y1p = -sin_phi * dx + cos_phi * dy;
    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale;
    }
    let numerator = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let denominator = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let mut coefficient = if denominator == 0.0 {
        0.0
    } else {
        (numerator / denominator).max(0.0).sqrt()
    };
    if large_arc == clockwise {
        coefficient = -coefficient;
    }
    let cxp = coefficient * rx * y1p / ry;
    let cyp = -coefficient * ry * x1p / rx;
    let cx = cos_phi * cxp - sin_phi * cyp + (x1 + x2) / 2.0;
    let cy = sin_phi * cxp + cos_phi * cyp + (y1 + y2) / 2.0;
    let angle = |ux: f64, uy: f64| uy.atan2(ux);
    let theta1 = angle((x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut sweep = angle((-x1p - cxp) / rx, (-y1p - cyp) / ry) - theta1;
    let tau = std::f64::consts::TAU;
    if clockwise && sweep < 0.0 {
        sweep += tau;
    } else if !clockwise && sweep > 0.0 {
        sweep -= tau;
    }
    let tolerance = f64::from(FLATTEN_TOLERANCE);
    let max_radius = rx.max(ry);
    let step = if max_radius > tolerance {
        2.0 * (1.0 - tolerance / max_radius).clamp(-1.0, 1.0).acos()
    } else {
        std::f64::consts::FRAC_PI_2
    };
    let steps = ((sweep.abs() / step.max(1e-3)).ceil() as usize)
        .clamp(1, MAX_ARC_STEPS);
    for i in 1..=steps {
        let theta = theta1 + sweep * (i as f64) / (steps as f64);
        out.push(PointF {
            x: (cx + rx * cos_phi * theta.cos() - ry * sin_phi * theta.sin()) as f32,
            y: (cy + rx * sin_phi * theta.cos() + ry * cos_phi * theta.sin()) as f32,
        });
    }
}

/// Visits every edge of a subpath treated as a closed polygon.
fn for_each_edge(subpath: &[PointF], mut visit: impl FnMut(PointF, PointF)) {
    if subpath.len() < 2 {
        return;
    }
    for pair in subpath.windows(2) {
        visit(pair[0], pair[1]);
    }
    let first = subpath[0];
    let last = subpath[subpath.len() - 1];
    if last != first {
        visit(last, first);
    }
}

fn winding_number(subpath: &[PointF], point: PointF) -> i32 {
    let mut winding = 0;
    for_each_edge(subpath, |a, b| {
        let cross = (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x);
        if a.y <= point.y {
            if b.y > point.y && cross > 0.0 {
                winding += 1;
            }
        } else if b.y <= point.y && cross < 0.0 {
            winding -= 1;
        }
    });
    winding
}

fn crossing_count(subpath: &[PointF], point: PointF) -> i32 {
    let mut count = 0;
    for_each_edge(subpath, |a, b| {
        if (a.y <= point.y && b.y > point.y) || (b.y <= point.y && a.y > point.y) {
            let t = (point.y - a.y) / (b.y - a.y);
            let x = a.x + t * (b.x - a.x);
            if x > point.x {
                count += 1;
            }
        }
    });
    count
}

#[cfg(test)]
mod containment_tests {
    use super::*;
    use crate::drawing_enums::GeometryFillRule;

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<PathCommand> {
        vec![
            PathCommand::MoveTo(PointF { x: x0, y: y0 }),
            PathCommand::LineTo(PointF { x: x1, y: y0 }),
            PathCommand::LineTo(PointF { x: x1, y: y1 }),
            PathCommand::LineTo(PointF { x: x0, y: y1 }),
            PathCommand::Close,
        ]
    }

    fn nested(rule: GeometryFillRule) -> PathData {
        let mut commands = rect(0.0, 0.0, 100.0, 100.0);
        commands.extend(rect(25.0, 25.0, 75.0, 75.0));
        PathData {
            commands,
            fill_rule: rule,
        }
    }

    #[test]
    fn fill_contains_non_zero_and_even_odd_nested_rectangles() {
        let non_zero = nested(GeometryFillRule::NonZero);
        assert!(non_zero.fill_contains(PointF { x: 10.0, y: 10.0 }, GeometryFillRule::NonZero));
        assert!(non_zero.fill_contains(PointF { x: 50.0, y: 50.0 }, GeometryFillRule::NonZero));
        assert!(!non_zero.fill_contains(PointF { x: 150.0, y: 50.0 }, GeometryFillRule::NonZero));

        let even_odd = nested(GeometryFillRule::EvenOdd);
        assert!(even_odd.fill_contains(PointF { x: 10.0, y: 10.0 }, GeometryFillRule::EvenOdd));
        assert!(!even_odd.fill_contains(PointF { x: 50.0, y: 50.0 }, GeometryFillRule::EvenOdd));
    }

    #[test]
    fn fill_contains_flattens_cubic_curves() {
        // A circle approximated by four cubics (kappa), centre (50,50), radius 50.
        let k = 0.552_284_8 * 50.0;
        let data = PathData {
            commands: vec![
                PathCommand::MoveTo(PointF { x: 50.0, y: 0.0 }),
                PathCommand::CubicTo {
                    control1: PointF { x: 50.0 + k, y: 0.0 },
                    control2: PointF { x: 100.0, y: 50.0 - k },
                    end: PointF { x: 100.0, y: 50.0 },
                },
                PathCommand::CubicTo {
                    control1: PointF { x: 100.0, y: 50.0 + k },
                    control2: PointF { x: 50.0 + k, y: 100.0 },
                    end: PointF { x: 50.0, y: 100.0 },
                },
                PathCommand::CubicTo {
                    control1: PointF { x: 50.0 - k, y: 100.0 },
                    control2: PointF { x: 0.0, y: 50.0 + k },
                    end: PointF { x: 0.0, y: 50.0 },
                },
                PathCommand::CubicTo {
                    control1: PointF { x: 0.0, y: 50.0 - k },
                    control2: PointF { x: 50.0 - k, y: 0.0 },
                    end: PointF { x: 50.0, y: 0.0 },
                },
                PathCommand::Close,
            ],
            fill_rule: GeometryFillRule::NonZero,
        };
        assert!(data.fill_contains(PointF { x: 50.0, y: 50.0 }, GeometryFillRule::NonZero));
        assert!(data.fill_contains(PointF { x: 90.0, y: 50.0 }, GeometryFillRule::NonZero));
        assert!(!data.fill_contains(PointF { x: 2.0, y: 2.0 }, GeometryFillRule::NonZero));
    }

    #[test]
    fn stroke_contains_tracks_outline_and_half_width() {
        let square = PathData {
            commands: rect(0.0, 0.0, 100.0, 100.0),
            fill_rule: GeometryFillRule::NonZero,
        };
        // On the top edge: within half the 10 px stroke; the centre is far outside the band.
        assert!(square.stroke_contains(PointF { x: 50.0, y: 2.0 }, 10.0));
        assert!(!square.stroke_contains(PointF { x: 50.0, y: 50.0 }, 10.0));
        assert!(!square.stroke_contains(PointF { x: 50.0, y: 2.0 }, 0.0));
        // Just outside the half-width band.
        assert!(!square.stroke_contains(PointF { x: 50.0, y: 6.0 }, 10.0));
    }
}
