//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/geometry.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/geometry.h
//!   winui@14364e6c src/dxaml/xcp/components/xstring/StringConversions.cpp
//!   winui@14364e6c src/dxaml/xcp/components/xstring/inc/StringConversions.h
//! Implements: Microsoft.UI.Xaml.Media.PathGeometry

use crate::string_conversions::{float_from_string_prefix, non_signed_from_string_prefix, skip_ws};
use crate::types::{ConvertError, ConvertErrorKind, Point, Size};

/// `FillRule`: `EvenOdd` is WinUI's `XcpFillModeAlternate`, `Nonzero` its winding mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FillRule {
    #[default]
    EvenOdd,
    Nonzero,
}

/// The value produced by `CPathGeometry::ParseGeometry`.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PathData {
    pub fill_rule: FillRule,
    pub figures: Vec<PathFigure>,
}

/// One `PathFigure`: start point, absolute segments, closed/filled flags.
#[derive(Clone, Debug, PartialEq)]
pub struct PathFigure {
    pub start: Point,
    pub segments: Vec<PathSegment>,
    pub is_closed: bool,
    pub is_filled: bool,
}

/// One path segment with absolute coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathSegment {
    Line {
        to: Point,
    },
    Bezier {
        control1: Point,
        control2: Point,
        to: Point,
    },
    QuadraticBezier {
        control1: Point,
        to: Point,
    },
    Arc {
        to: Point,
        size: Size,
        rotation_angle: f64,
        is_large_arc: bool,
        sweep_clockwise: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrevType {
    None,
    Line,
    Bezier,
    Quadratic,
}

/// The part of `CGeometryBuilder` the mini-language parser drives.
struct Builder {
    fill_rule: FillRule,
    figures: Vec<PathFigure>,
    curr: Point,
    figure_start: Point,
    open: bool,
    valid: bool,
    prev_type: PrevType,
    reflect: Point,
}

impl Builder {
    fn new() -> Self {
        Builder {
            fill_rule: FillRule::EvenOdd,
            figures: Vec::new(),
            curr: Point { x: 0.0, y: 0.0 },
            figure_start: Point { x: 0.0, y: 0.0 },
            open: false,
            valid: false,
            prev_type: PrevType::None,
            reflect: Point { x: 0.0, y: 0.0 },
        }
    }

    fn open_figure(&mut self, relative: bool, pt: Point) {
        let start = if relative {
            Point {
                x: self.curr.x + pt.x,
                y: self.curr.y + pt.y,
            }
        } else {
            pt
        };
        self.figure_start = start;
        self.curr = start;
        self.prev_type = PrevType::None;
        self.open = true;
        self.valid = true;
        self.figures.push(PathFigure {
            start,
            segments: Vec::new(),
            is_closed: false,
            is_filled: true,
        });
    }

    fn close_figure(&mut self) {
        if self.open
            && let Some(figure) = self.figures.last_mut()
        {
            figure.is_closed = true;
        }
        self.open = false;
        self.prev_type = PrevType::None;
    }

    fn compute_reflection(
        &self,
        relative: bool,
        wanted: PrevType,
        pt: &mut Point,
    ) -> Result<(), ConvertErrorKind> {
        if !self.valid {
            return Err(ConvertErrorKind::InvalidGeometry);
        }
        if wanted != self.prev_type {
            if relative {
                *pt = Point { x: 0.0, y: 0.0 };
            } else {
                *pt = self.curr;
            }
        } else if relative {
            *pt = Point {
                x: self.curr.x - self.reflect.x,
                y: self.curr.y - self.reflect.y,
            };
        } else {
            *pt = Point {
                x: 2.0 * self.curr.x - self.reflect.x,
                y: 2.0 * self.curr.y - self.reflect.y,
            };
        }
        Ok(())
    }

    fn make_absolute(relative: bool, base: Point, pts: &mut [Point]) {
        if relative {
            for p in pts.iter_mut() {
                p.x += base.x;
                p.y += base.y;
            }
        }
    }

    fn add_line(
        &mut self,
        relative: bool,
        valid_x: bool,
        valid_y: bool,
        mut pt: Point,
    ) -> Result<(), ConvertErrorKind> {
        if !self.valid {
            return Err(ConvertErrorKind::InvalidGeometry);
        }
        if !valid_x {
            pt.y = pt.x;
            pt.x = if relative { 0.0 } else { self.curr.x };
        } else if !valid_y {
            pt.y = if relative { 0.0 } else { self.curr.y };
        }
        if !self.open {
            self.open_figure(false, self.figure_start);
        }
        let mut pts = [pt];
        Self::make_absolute(relative, self.curr, &mut pts);
        let abs = pts[0];
        if let Some(figure) = self.figures.last_mut() {
            figure.segments.push(PathSegment::Line { to: abs });
        }
        self.curr = abs;
        self.prev_type = PrevType::Line;
        Ok(())
    }

    fn add_bezier(&mut self, relative: bool, mut pts: [Point; 3]) -> Result<(), ConvertErrorKind> {
        if !self.valid {
            return Err(ConvertErrorKind::InvalidGeometry);
        }
        if !self.open {
            self.open_figure(false, self.figure_start);
        }
        Self::make_absolute(relative, self.curr, &mut pts);
        let segment = PathSegment::Bezier {
            control1: pts[0],
            control2: pts[1],
            to: pts[2],
        };
        if let Some(figure) = self.figures.last_mut() {
            figure.segments.push(segment);
        }
        self.curr = pts[2];
        self.reflect = pts[1];
        self.prev_type = PrevType::Bezier;
        Ok(())
    }

    fn add_quadratic(
        &mut self,
        relative: bool,
        mut pts: [Point; 2],
    ) -> Result<(), ConvertErrorKind> {
        if !self.valid {
            return Err(ConvertErrorKind::InvalidGeometry);
        }
        if !self.open {
            self.open_figure(false, self.figure_start);
        }
        Self::make_absolute(relative, self.curr, &mut pts);
        let segment = PathSegment::QuadraticBezier {
            control1: pts[0],
            to: pts[1],
        };
        if let Some(figure) = self.figures.last_mut() {
            figure.segments.push(segment);
        }
        self.curr = pts[1];
        self.reflect = pts[0];
        self.prev_type = PrevType::Quadratic;
        Ok(())
    }

    fn add_arc(
        &mut self,
        relative: bool,
        to: Point,
        size: Size,
        rotation_angle: f64,
        is_large_arc: bool,
        sweep_clockwise: bool,
    ) -> Result<(), ConvertErrorKind> {
        if !self.valid {
            return Err(ConvertErrorKind::InvalidGeometry);
        }
        if !self.open {
            self.open_figure(false, self.figure_start);
        }
        let mut pts = [to];
        Self::make_absolute(relative, self.curr, &mut pts);
        let abs = pts[0];
        if let Some(figure) = self.figures.last_mut() {
            figure.segments.push(PathSegment::Arc {
                to: abs,
                size,
                rotation_angle,
                is_large_arc,
                sweep_clockwise,
            });
        }
        self.curr = abs;
        // WinUI coerces the previous-segment type so a smooth curve does not
        // continue onto an arc.
        self.prev_type = PrevType::Line;
        Ok(())
    }
}

fn is_leading(b: u8) -> bool {
    b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.')
}

/// WinUI `CPathGeometry::ParseGeometry`: the path mini-language.
///
/// Iterative (no recursion on input length); every failure carries the byte offset
/// where parsing stopped. An empty or whitespace-only string yields an empty path
/// with `FillRule::EvenOdd`, as WinUI's parser accepts it.
pub fn parse_geometry(input: &str) -> Result<PathData, ConvertError> {
    let s = input.as_bytes();
    let mut b = Builder::new();
    let mut b_comma = false;
    let mut cmd: u8 = 0;
    let mut c_numeric: usize = 0;
    let mut i_numeric: usize = 0;
    let mut a_numeric = [0.0f64; 8];
    let mut b_boolean: u32 = 0;
    let mut c_unsigned: usize = 0;
    let mut allow_fill = true;
    let mut i = 0usize;

    while i < s.len() {
        i = skip_ws(s, i);
        if b_comma && i < s.len() && s[i] == b',' {
            b_comma = false;
            i += 1;
            i = skip_ws(s, i);
        }

        if c_numeric > 0 {
            if i_numeric >= 8 {
                return Err(ConvertError {
                    offset: i,
                    kind: ConvertErrorKind::InvalidGeometry,
                });
            }
            let previous = i;
            if b_boolean & 1 != 0 {
                if i < s.len() && (s[i] == b'0' || s[i] == b'1') {
                    a_numeric[i_numeric] = f64::from(s[i] - b'0');
                    i_numeric += 1;
                    i += 1;
                }
            } else if c_unsigned > 0 {
                c_unsigned -= 1;
                let (value, consumed) = non_signed_from_string_prefix(&s[i..])
                    .map_err(|kind| ConvertError { offset: i, kind })?;
                i += consumed;
                a_numeric[i_numeric] = value;
                i_numeric += 1;
            } else {
                let (value, consumed) = float_from_string_prefix(&s[i..], false)
                    .map_err(|kind| ConvertError { offset: i, kind })?;
                i += consumed;
                a_numeric[i_numeric] = value;
                i_numeric += 1;
            }
            if i == previous {
                return Err(ConvertError {
                    offset: i,
                    kind: ConvertErrorKind::InvalidGeometry,
                });
            }
            b_boolean >>= 1;
            c_numeric -= 1;
            if c_numeric > 0 {
                b_comma = true;
            } else {
                b_comma = false;
                let relative = cmd.is_ascii_lowercase();
                let result: Result<(), ConvertErrorKind> = match cmd & 0xdf {
                    b'A' => b.add_arc(
                        relative,
                        Point {
                            x: a_numeric[5],
                            y: a_numeric[6],
                        },
                        Size {
                            width: a_numeric[0],
                            height: a_numeric[1],
                        },
                        a_numeric[2],
                        a_numeric[3] != 0.0,
                        a_numeric[4] != 0.0,
                    ),
                    b'S' => {
                        let mut pts = [
                            Point {
                                x: a_numeric[0],
                                y: a_numeric[1],
                            },
                            Point {
                                x: a_numeric[2],
                                y: a_numeric[3],
                            },
                            Point {
                                x: a_numeric[4],
                                y: a_numeric[5],
                            },
                        ];
                        b.compute_reflection(relative, PrevType::Bezier, &mut pts[0])
                            .and_then(|()| b.add_bezier(relative, pts))
                    }
                    b'C' => b.add_bezier(
                        relative,
                        [
                            Point {
                                x: a_numeric[0],
                                y: a_numeric[1],
                            },
                            Point {
                                x: a_numeric[2],
                                y: a_numeric[3],
                            },
                            Point {
                                x: a_numeric[4],
                                y: a_numeric[5],
                            },
                        ],
                    ),
                    b'F' => {
                        b.fill_rule = if a_numeric[0] != 0.0 {
                            FillRule::Nonzero
                        } else {
                            FillRule::EvenOdd
                        };
                        Ok(())
                    }
                    b'H' => b.add_line(
                        relative,
                        true,
                        false,
                        Point {
                            x: a_numeric[0],
                            y: 0.0,
                        },
                    ),
                    b'L' => b.add_line(
                        relative,
                        true,
                        true,
                        Point {
                            x: a_numeric[0],
                            y: a_numeric[1],
                        },
                    ),
                    b'V' => b.add_line(
                        relative,
                        false,
                        true,
                        Point {
                            x: a_numeric[0],
                            y: 0.0,
                        },
                    ),
                    b'M' => {
                        b.open_figure(
                            relative,
                            Point {
                                x: a_numeric[0],
                                y: a_numeric[1],
                            },
                        );
                        // Any points after the 'M' are implicitly a lineto.
                        cmd -= 1;
                        Ok(())
                    }
                    b'T' => {
                        let mut pts = [
                            Point {
                                x: a_numeric[0],
                                y: a_numeric[1],
                            },
                            Point {
                                x: a_numeric[2],
                                y: a_numeric[3],
                            },
                        ];
                        b.compute_reflection(relative, PrevType::Quadratic, &mut pts[0])
                            .and_then(|()| b.add_quadratic(relative, pts))
                    }
                    b'Q' => b.add_quadratic(
                        relative,
                        [
                            Point {
                                x: a_numeric[0],
                                y: a_numeric[1],
                            },
                            Point {
                                x: a_numeric[2],
                                y: a_numeric[3],
                            },
                        ],
                    ),
                    _ => Err(ConvertErrorKind::InvalidGeometry),
                };
                result.map_err(|kind| ConvertError { offset: i, kind })?;
            }
        } else if i < s.len() {
            let c = s[i];
            let token_start = i;
            if is_leading(c) {
                if cmd == 0 {
                    return Err(ConvertError {
                        offset: i,
                        kind: ConvertErrorKind::InvalidGeometry,
                    });
                }
            } else if c == b',' {
                if cmd == 0 {
                    return Err(ConvertError {
                        offset: i,
                        kind: ConvertErrorKind::InvalidGeometry,
                    });
                }
                i += 1;
            } else {
                cmd = c;
                i += 1;
            }
            // A numeric token repeats the previous command; otherwise this sets up
            // the newly read command letter.
            i_numeric = 0;
            b_boolean = 0;
            c_unsigned = 0;
            match cmd & 0xdf {
                b'A' => {
                    c_numeric = 7;
                    c_unsigned = 2;
                    b_boolean = 0x0018;
                }
                b'C' => c_numeric = 6,
                b'F' => {
                    if !allow_fill {
                        return Err(ConvertError {
                            offset: token_start,
                            kind: ConvertErrorKind::InvalidGeometry,
                        });
                    }
                    c_numeric = 1;
                    b_boolean = 0x0001;
                }
                b'H' => c_numeric = 1,
                b'L' => c_numeric = 2,
                b'M' => c_numeric = 2,
                b'Q' => c_numeric = 4,
                b'S' => {
                    i_numeric = 2;
                    c_numeric = 4;
                }
                b'T' => {
                    i_numeric = 2;
                    c_numeric = 2;
                }
                b'V' => c_numeric = 1,
                b'Z' => {
                    b.close_figure();
                    cmd = 0;
                }
                _ => {
                    return Err(ConvertError {
                        offset: token_start,
                        kind: ConvertErrorKind::InvalidGeometry,
                    });
                }
            }
        }
        // After the first token F{0|1} is no longer accepted.
        allow_fill = false;
    }

    if c_numeric != 0 {
        return Err(ConvertError {
            offset: s.len(),
            kind: ConvertErrorKind::InvalidGeometry,
        });
    }
    Ok(PathData {
        fill_rule: b.fill_rule,
        figures: b.figures,
    })
}
