//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/xstring/StringConversions.cpp
//!   winui@14364e6c src/dxaml/xcp/components/primitiveDependencyObjects/GridLength.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/GridLength.cpp
//! Implements: Microsoft.UI.Xaml.GridLength
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_GridLength.cs

use crate::string_conversions::{float_from_string_prefix, skip_ws, trim_trailing_ws};
use crate::types::{ConvertError, ConvertErrorKind, GridLength, GridUnitType};

impl GridLength {
    /// `XGRIDLENGTH::Default()`: the weight an `Auto` or bare `*` length carries.
    pub const AUTO: GridLength = GridLength {
        value: 1.0,
        unit: GridUnitType::Auto,
    };

    pub fn is_absolute(&self) -> bool {
        self.unit == GridUnitType::Pixel
    }

    pub fn is_auto(&self) -> bool {
        self.unit == GridUnitType::Auto
    }

    pub fn is_star(&self) -> bool {
        self.unit == GridUnitType::Star
    }

    /// `GridLengthHelper.FromPixels` / `GridLength(double)`: negative, NaN and
    /// infinite values are rejected.
    pub fn from_pixels(pixels: f64) -> Option<GridLength> {
        GridLength::from_value_and_type(pixels, GridUnitType::Pixel)
    }

    /// `GridLengthHelper.FromValueAndType`: `Auto` carries the default value (1.0),
    /// every other unit keeps `value` at full `f64` precision.
    pub fn from_value_and_type(value: f64, unit: GridUnitType) -> Option<GridLength> {
        if !value.is_finite() || value < 0.0 {
            return None;
        }
        Some(GridLength {
            value: if unit == GridUnitType::Auto {
                1.0
            } else {
                value
            },
            unit,
        })
    }

    /// `CGridLength::Validate`: finite and non-negative. The value is a float there, so 1e300 is
    /// infinity.
    pub fn is_valid(&self) -> bool {
        let value = self.value as f32;
        value.is_finite() && value >= 0.0
    }
}

/// WinUI `GridLengthFromString`.
///
/// Note the WinUI quirks kept by the port: `Auto` and `*` carry `XGRIDLENGTH::Default()`
/// (1.0), a trailing suffix after the number is ignored (`FloatFromString` only reports
/// the consumed prefix), and validation (`CGridLength::Validate`) is a separate step
/// (`GridLength::is_valid`).
pub fn grid_length_from_string(input: &str) -> Result<GridLength, ConvertError> {
    let bytes = input.as_bytes();
    let start = skip_ws(bytes, 0);
    let end = trim_trailing_ws(bytes, bytes.len());
    if start >= end {
        return Err(ConvertError {
            offset: start,
            kind: ConvertErrorKind::Empty,
        });
    }
    let token = &bytes[start..end];
    if token.len() == 4 && token.eq_ignore_ascii_case(b"Auto") {
        return Ok(GridLength::AUTO);
    }
    if token[token.len() - 1] == b'*' {
        let prefix = &token[..token.len() - 1];
        if prefix.is_empty() {
            return Ok(GridLength {
                value: 1.0,
                unit: GridUnitType::Star,
            });
        }
        let (value, consumed) =
            float_from_string_prefix(prefix, false).map_err(|kind| ConvertError {
                offset: start,
                kind,
            })?;
        if consumed == 0 {
            return Err(ConvertError {
                offset: start,
                kind: ConvertErrorKind::InvalidNumber,
            });
        }
        return Ok(GridLength {
            value,
            unit: GridUnitType::Star,
        });
    }
    let (value, consumed) =
        float_from_string_prefix(token, false).map_err(|kind| ConvertError {
            offset: start,
            kind,
        })?;
    if consumed == 0 {
        return Err(ConvertError {
            offset: start,
            kind: ConvertErrorKind::InvalidNumber,
        });
    }
    Ok(GridLength {
        value,
        unit: GridUnitType::Pixel,
    })
}
