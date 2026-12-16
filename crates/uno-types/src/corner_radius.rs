//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/primitiveDependencyObjects/CornerRadius.cpp
//! Implements: Microsoft.UI.Xaml.CornerRadius

use crate::string_conversions::array_from_string;
use crate::types::{ConvertError, CornerRadius};

impl CornerRadius {
    /// `CCornerRadius::Validate`: no component may be a negative non-NaN value.
    pub fn is_valid(&self) -> bool {
        let bad = |v: f64| !v.is_nan() && v < 0.0;
        !(bad(self.top_left)
            || bad(self.top_right)
            || bad(self.bottom_right)
            || bad(self.bottom_left))
    }
}

/// WinUI `CornerRadiusFromString`: four values (top-left, top-right, bottom-right,
/// bottom-left) or one value used all around.
pub fn corner_radius_from_string(input: &str) -> Result<CornerRadius, ConvertError> {
    let bytes = input.as_bytes();
    if let Ok(v) = array_from_string(bytes, 4) {
        return Ok(CornerRadius {
            top_left: v[0],
            top_right: v[1],
            bottom_right: v[2],
            bottom_left: v[3],
        });
    }
    let v = array_from_string(bytes, 1)?;
    Ok(CornerRadius {
        top_left: v[0],
        top_right: v[0],
        bottom_right: v[0],
        bottom_left: v[0],
    })
}
