//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/xstring/StringConversions.cpp
//!   winui@14364e6c src/dxaml/xcp/components/math/cmatrix.cpp
//! Implements: Microsoft.UI.Xaml.Media.Matrix
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml_Media/Given_Matrix.cs

use std::fmt;

use crate::string_conversions::{float_from_string_prefix, skip_ws};
use crate::types::{ConvertError, ConvertErrorKind, Matrix};

impl Matrix {
    pub const IDENTITY: Matrix = Matrix {
        m11: 1.0,
        m12: 0.0,
        m21: 0.0,
        m22: 1.0,
        offset_x: 0.0,
        offset_y: 0.0,
    };

    pub fn is_identity(&self) -> bool {
        *self == Matrix::IDENTITY
    }
}

/// Uno's `Matrix.ToString()`: `Identity`, or the six invariant-formatted numbers
/// separated by commas.
impl fmt::Display for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_identity() {
            return f.write_str("Identity");
        }
        write!(
            f,
            "{},{},{},{},{},{}",
            self.m11, self.m12, self.m21, self.m22, self.offset_x, self.offset_y
        )
    }
}

/// WinUI `MatrixFromString`: leading whitespace, then either the exact `Identity`
/// token or six floats separated by optional commas/whitespace. As in the C++, the
/// loop stops after the sixth number and ignores any trailing suffix.
pub fn matrix_from_string(input: &str) -> Result<Matrix, ConvertError> {
    let bytes = input.as_bytes();
    let mut i = skip_ws(bytes, 0);
    if bytes[i..].eq(b"Identity") {
        return Ok(Matrix::IDENTITY);
    }
    let mut values = [0.0f64; 6];
    for slot in &mut values {
        i = skip_ws(bytes, i);
        if i < bytes.len() && bytes[i] == b',' {
            i += 1;
            i = skip_ws(bytes, i);
        }
        let previous = i;
        let (value, consumed) = float_from_string_prefix(&bytes[i..], false)
            .map_err(|kind| ConvertError { offset: i, kind })?;
        i += consumed;
        if i == previous {
            return Err(ConvertError {
                offset: i,
                kind: ConvertErrorKind::InvalidNumber,
            });
        }
        *slot = value;
    }
    Ok(Matrix {
        m11: values[0],
        m12: values[1],
        m21: values[2],
        m22: values[3],
        offset_x: values[4],
        offset_y: values[5],
    })
}
