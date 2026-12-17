//! WinUI value structs (OBJM-06). Plain data types only; each type's string
//! converter and behaviour live in the module named after its upstream file.

use std::fmt;

/// `Windows.Foundation.Point`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// `Windows.Foundation.Size`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// `Windows.Foundation.Rect`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// `Microsoft.UI.Xaml.Thickness` (left, top, right, bottom).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Thickness {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// `Microsoft.UI.Xaml.CornerRadius` (top-left, top-right, bottom-right, bottom-left).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct CornerRadius {
    pub top_left: f64,
    pub top_right: f64,
    pub bottom_right: f64,
    pub bottom_left: f64,
}

/// `Windows.UI.Color` (ARGB bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Color {
    pub a: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// `Microsoft.UI.Xaml.Media.Matrix`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Matrix {
    pub m11: f64,
    pub m12: f64,
    pub m21: f64,
    pub m22: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

/// `Windows.UI.Text.FontWeight`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct FontWeight {
    pub weight: u16,
}

/// `Microsoft.UI.Xaml.GridUnitType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GridUnitType {
    #[default]
    Auto,
    Pixel,
    Star,
}

/// `Microsoft.UI.Xaml.GridLength`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct GridLength {
    pub value: f64,
    pub unit: GridUnitType,
}

/// `Microsoft.UI.Xaml.Duration` (WinRT `TimeSpan` is 100 ns ticks).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Duration {
    #[default]
    Automatic,
    Forever,
    TimeSpan(i64),
}

/// `Microsoft.UI.Xaml.Media.Animation.KeyTime` (100 ns ticks).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct KeyTime {
    pub time_span_ticks: i64,
}

/// `Microsoft.UI.Xaml.Media.Animation.RepeatBehavior` (WinRT `TimeSpan` is 100 ns ticks).
///
/// WinUI stores a type tag plus count/duration fields (`RepeatBehaviorVO`); here the tag and
/// its payload are one enum. The default is `Count(1.0)` (`RepeatBehaviorVO::s_defaultCount`
/// is `1.0f` with `RepeatBehaviorType::Count`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RepeatBehavior {
    Count(f64),
    Duration(i64),
    Forever,
}

impl Default for RepeatBehavior {
    fn default() -> Self {
        RepeatBehavior::Count(1.0)
    }
}

/// Failure of a string converter, with the byte offset where parsing stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConvertError {
    pub offset: usize,
    pub kind: ConvertErrorKind,
}

/// Why a converter rejected its input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConvertErrorKind {
    Empty,
    InvalidNumber,
    InvalidFormat,
    InvalidColor,
    InvalidGeometry,
    InvalidUri,
    UnexpectedTrailing,
}

impl fmt::Display for ConvertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} at byte {}", self.kind, self.offset)
    }
}

impl std::error::Error for ConvertError {}
