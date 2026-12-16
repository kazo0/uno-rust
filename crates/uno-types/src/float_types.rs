//! `f32` layout value types at the DXaml-to-core boundary (D-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/inc/minxcptypes.h (XPOINTF, XSIZEF, XRECTF)
//!
//! The public property types (`Point`, `Size`, `Rect`) stay `f64`; the layout engine computes
//! in `f32`, matching WinUI's core. Conversions use plain `as` casts, as WinUI's boundary does.

use crate::types::{Rect, Size};

/// `XPOINTF` — an `f32` point in layout space.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PointF {
    pub x: f32,
    pub y: f32,
}

/// `XSIZEF` — an `f32` size in layout space.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SizeF {
    pub width: f32,
    pub height: f32,
}

/// `XRECTF` — an `f32` rect in layout space.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Size {
    /// DXaml-to-core boundary conversion (D-01).
    pub fn to_f32(self) -> SizeF {
        SizeF { width: self.width as f32, height: self.height as f32 }
    }
}

impl SizeF {
    /// Core-to-DXaml boundary conversion (D-01).
    pub fn to_f64(self) -> Size {
        Size { width: self.width as f64, height: self.height as f64 }
    }
}

impl Rect {
    /// DXaml-to-core boundary conversion (D-01).
    pub fn to_f32(self) -> RectF {
        RectF {
            x: self.x as f32,
            y: self.y as f32,
            width: self.width as f32,
            height: self.height as f32,
        }
    }
}

impl RectF {
    /// Core-to-DXaml boundary conversion (D-01).
    pub fn to_f64(self) -> Rect {
        Rect {
            x: self.x as f64,
            y: self.y as f64,
            width: self.width as f64,
            height: self.height as f64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_round_trips_exactly_representable_values() {
        for (width, height) in [(0.0, 0.0), (10.5, 20.25), (1.25, 4096.75)] {
            let size = Size { width, height };
            assert_eq!(size.to_f32().to_f64(), size);
        }
    }

    #[test]
    fn rect_round_trips_exactly_representable_values() {
        let rect = Rect { x: 1.5, y: -2.25, width: 100.5, height: 0.75 };
        assert_eq!(rect.to_f32().to_f64(), rect);
    }
}
