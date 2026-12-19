//! `OrientationBasedMeasures`: reads and writes sizes and rects along the scrolling ("major")
//! and the opposite ("minor") axis, so the flow layouts are written once for both orientations
//! (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/OrientationBasedMeasures.cpp
//!   winui@14364e6c src/controls/dev/Repeater/OrientationBasedMeasures.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/OrientationBasedMeasures.mux.cs
//!
//! WinUI returns `float&` into the size or rect so callers can assign through
//! `MajorStart(rect) = x`; the port splits each accessor into a getter and a `set_*` that takes
//! the value by `&mut`.

use uno_types::{PointF, RectF, SizeF};

/// `ScrollOrientation` (OrientationBasedMeasures.h:6-10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollOrientation {
    #[default]
    Vertical,
    Horizontal,
}

/// `OrientationBasedMeasures` (OrientationBasedMeasures.h:12-37). The orientation defaults to
/// `Vertical`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OrientationBasedMeasures {
    orientation: ScrollOrientation,
}

impl OrientationBasedMeasures {
    pub const fn new(orientation: ScrollOrientation) -> Self {
        OrientationBasedMeasures { orientation }
    }

    /// `GetScrollOrientation`.
    pub fn scroll_orientation(&self) -> ScrollOrientation {
        self.orientation
    }

    /// `SetScrollOrientation`.
    pub fn set_scroll_orientation(&mut self, orientation: ScrollOrientation) {
        self.orientation = orientation;
    }

    fn vertical(&self) -> bool {
        self.orientation == ScrollOrientation::Vertical
    }

    /// `Major(size)`.
    pub fn major(&self, size: SizeF) -> f32 {
        if self.vertical() { size.height } else { size.width }
    }

    pub fn set_major(&self, size: &mut SizeF, value: f32) {
        if self.vertical() {
            size.height = value;
        } else {
            size.width = value;
        }
    }

    /// `Minor(size)`.
    pub fn minor(&self, size: SizeF) -> f32 {
        if self.vertical() { size.width } else { size.height }
    }

    pub fn set_minor(&self, size: &mut SizeF, value: f32) {
        if self.vertical() {
            size.width = value;
        } else {
            size.height = value;
        }
    }

    /// `MajorSize(rect)`.
    pub fn major_size(&self, rect: RectF) -> f32 {
        if self.vertical() { rect.height } else { rect.width }
    }

    pub fn set_major_size(&self, rect: &mut RectF, value: f32) {
        if self.vertical() {
            rect.height = value;
        } else {
            rect.width = value;
        }
    }

    /// `MinorSize(rect)`.
    pub fn minor_size(&self, rect: RectF) -> f32 {
        if self.vertical() { rect.width } else { rect.height }
    }

    pub fn set_minor_size(&self, rect: &mut RectF, value: f32) {
        if self.vertical() {
            rect.width = value;
        } else {
            rect.height = value;
        }
    }

    /// `MajorStart(rect)`.
    pub fn major_start(&self, rect: RectF) -> f32 {
        if self.vertical() { rect.y } else { rect.x }
    }

    pub fn set_major_start(&self, rect: &mut RectF, value: f32) {
        if self.vertical() {
            rect.y = value;
        } else {
            rect.x = value;
        }
    }

    /// `MajorEnd(rect)`.
    pub fn major_end(&self, rect: RectF) -> f32 {
        if self.vertical() {
            rect.y + rect.height
        } else {
            rect.x + rect.width
        }
    }

    /// `MinorStart(rect)`.
    pub fn minor_start(&self, rect: RectF) -> f32 {
        if self.vertical() { rect.x } else { rect.y }
    }

    pub fn set_minor_start(&self, rect: &mut RectF, value: f32) {
        if self.vertical() {
            rect.x = value;
        } else {
            rect.y = value;
        }
    }

    /// `MinorEnd(rect)`.
    pub fn minor_end(&self, rect: RectF) -> f32 {
        if self.vertical() {
            rect.x + rect.width
        } else {
            rect.y + rect.height
        }
    }

    /// `MinorMajorRect(minor, major, minorSize, majorSize)`.
    pub fn minor_major_rect(&self, minor: f32, major: f32, minor_size: f32, major_size: f32) -> RectF {
        if self.vertical() {
            RectF { x: minor, y: major, width: minor_size, height: major_size }
        } else {
            RectF { x: major, y: minor, width: major_size, height: minor_size }
        }
    }

    /// `MinorMajorPoint(minor, major)`.
    pub fn minor_major_point(&self, minor: f32, major: f32) -> PointF {
        if self.vertical() {
            PointF { x: minor, y: major }
        } else {
            PointF { x: major, y: minor }
        }
    }

    /// `MinorMajorSize(minor, major)`.
    pub fn minor_major_size(&self, minor: f32, major: f32) -> SizeF {
        if self.vertical() {
            SizeF { width: minor, height: major }
        } else {
            SizeF { width: major, height: minor }
        }
    }
}
