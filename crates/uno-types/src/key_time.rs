//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/xstring/StringConversions.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/KeyTime.cpp
//!   winui@14364e6c src/dxaml/xcp/components/flyweight/lib/KeyTimeVO.cpp
//! Implements: Microsoft.UI.Xaml.Media.Animation.KeyTime

use std::fmt;

use crate::string_conversions::{
    skip_ws, time_span_from_string, time_span_to_string, trim_trailing_ws,
};
use crate::types::{ConvertError, ConvertErrorKind, KeyTime};

impl fmt::Display for KeyTime {
    /// WinUI `KeyTimeToString` delegates to `TimeSpanToString`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&time_span_to_string(self.time_span_ticks))
    }
}

/// WinUI `KeyTimeFromString`: trims whitespace, then a TimeSpan. WinUI's C++ returns
/// `S_OK` with the out value untouched for an empty string (`CKeyTime::Create`
/// therefore yields 0); the Rust converter rejects empty input instead.
pub fn key_time_from_string(input: &str) -> Result<KeyTime, ConvertError> {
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
    let ticks = time_span_from_string(token).map_err(|kind| ConvertError {
        offset: start,
        kind,
    })?;
    Ok(KeyTime {
        time_span_ticks: ticks,
    })
}
