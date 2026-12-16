//! WinUI value structs and string converters (OBJM-06): Thickness, GridLength,
//! CornerRadius, Duration, KeyTime, Matrix, Color, geometry/URI parsing.
//!
//! No dependencies so `uno-props` stays free of string parsing.

#![forbid(unsafe_code)]

pub mod string_conversions;
pub mod types;

pub use string_conversions::thickness_from_string;
pub use types::{ConvertError, ConvertErrorKind, Thickness};
