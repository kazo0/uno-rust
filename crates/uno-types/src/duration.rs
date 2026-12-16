//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/xstring/StringConversions.cpp
//!   winui@14364e6c src/dxaml/xcp/core/animation/Duration.cpp
//!   winui@14364e6c src/dxaml/xcp/components/flyweight/lib/DurationVO.cpp
//!   winui@14364e6c src/dxaml/xcp/components/base/Clock.cpp
//!   winui@14364e6c src/dxaml/xcp/components/xstring/trimwhitespace.cpp
//! Implements: Microsoft.UI.Xaml.Duration
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Animations/Given_Duration.cs

use std::cmp::Ordering;
use std::fmt;

use crate::string_conversions::{
    skip_ws, time_span_from_string, time_span_to_string, trim_trailing_ws,
};
use crate::types::{ConvertError, ConvertErrorKind, Duration};

impl Duration {
    pub fn has_time_span(&self) -> bool {
        matches!(self, Duration::TimeSpan(_))
    }

    /// `Duration.Compare` / `CompareTo`: `Automatic < TimeSpan < Forever`.
    pub fn compare_to(&self, other: &Duration) -> Ordering {
        match (self, other) {
            (Duration::TimeSpan(a), Duration::TimeSpan(b)) => a.cmp(b),
            (Duration::Automatic, Duration::Automatic) | (Duration::Forever, Duration::Forever) => {
                Ordering::Equal
            }
            (Duration::Forever, _) => Ordering::Greater,
            (Duration::Automatic, _) => Ordering::Less,
            (_, Duration::Automatic) => Ordering::Greater,
            (Duration::TimeSpan(_), Duration::Forever) => Ordering::Less,
        }
    }

    /// `Duration.Add`: two TimeSpans add; any Automatic yields Automatic; any Forever
    /// (with no Automatic) yields Forever.
    pub fn add(&self, other: &Duration) -> Duration {
        match (self, other) {
            (Duration::TimeSpan(a), Duration::TimeSpan(b)) => Duration::TimeSpan(a + b),
            (Duration::Automatic, _) | (_, Duration::Automatic) => Duration::Automatic,
            _ => Duration::Forever,
        }
    }

    /// `Duration.Subtract`: TimeSpan - TimeSpan subtracts, Forever - TimeSpan stays
    /// Forever, every other combination yields Automatic.
    pub fn subtract(&self, other: &Duration) -> Duration {
        match (self, other) {
            (Duration::TimeSpan(a), Duration::TimeSpan(b)) => Duration::TimeSpan(a - b),
            (Duration::Forever, Duration::TimeSpan(_)) => Duration::Forever,
            _ => Duration::Automatic,
        }
    }
}

/// `Duration`'s comparison operators (`>`, `>=`, `<`, `<=`), which differ from
/// `Compare` for `Automatic`: every comparison involving `Automatic` against a
/// different variant is false, hence `None`.
impl PartialOrd for Duration {
    fn partial_cmp(&self, other: &Duration) -> Option<Ordering> {
        match (self, other) {
            (Duration::TimeSpan(a), Duration::TimeSpan(b)) => a.partial_cmp(b),
            (Duration::Automatic, Duration::Automatic) | (Duration::Forever, Duration::Forever) => {
                Some(Ordering::Equal)
            }
            (Duration::TimeSpan(_), Duration::Forever) => Some(Ordering::Less),
            (Duration::Forever, Duration::TimeSpan(_)) => Some(Ordering::Greater),
            _ => None,
        }
    }
}

impl fmt::Display for Duration {
    /// WinUI `DurationToString` / `TimeSpanToString`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Duration::Automatic => f.write_str("Automatic"),
            Duration::Forever => f.write_str("Forever"),
            Duration::TimeSpan(ticks) => f.write_str(&time_span_to_string(*ticks)),
        }
    }
}

/// WinUI `DurationFromString`: trims whitespace, then `Automatic`, `Forever`
/// (case-insensitive) or a TimeSpan. WinUI's C++ leaves its out parameters untouched
/// for an empty string; the Rust converter rejects empty input instead.
pub fn duration_from_string(input: &str) -> Result<Duration, ConvertError> {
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
    if token.eq_ignore_ascii_case(b"Automatic") {
        return Ok(Duration::Automatic);
    }
    if token.eq_ignore_ascii_case(b"Forever") {
        return Ok(Duration::Forever);
    }
    let ticks = time_span_from_string(token).map_err(|kind| ConvertError {
        offset: start,
        kind,
    })?;
    Ok(Duration::TimeSpan(ticks))
}
