//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/animation/RepeatBehavior.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/RepeatBehavior.h
//!   winui@14364e6c src/dxaml/xcp/core/inc/RepeatBehaviorVO.h
//!   winui@14364e6c src/dxaml/xcp/components/xstring/StringConversions.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/RepeatBehavior.cs
//! Implements: Microsoft.UI.Xaml.Media.Animation.RepeatBehavior
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Animations/Given_RepeatBehavior.cs

use std::fmt;

use crate::string_conversions::{skip_ws, time_span_from_string, trim_trailing_ws};
use crate::types::{ConvertError, ConvertErrorKind, RepeatBehavior};

impl RepeatBehavior {
    /// `new RepeatBehavior(double count)`: count must be finite, non-negative.
    pub fn count(count: f64) -> Result<Self, ConvertError> {
        if count.is_nan() || count.is_infinite() || count < 0.0 {
            return Err(ConvertError {
                offset: 0,
                kind: ConvertErrorKind::InvalidNumber,
            });
        }
        Ok(RepeatBehavior::Count(count))
    }

    /// `new RepeatBehavior(TimeSpan duration)`: duration must be non-negative (100 ns ticks).
    pub fn duration(ticks: i64) -> Result<Self, ConvertError> {
        if ticks < 0 {
            return Err(ConvertError {
                offset: 0,
                kind: ConvertErrorKind::InvalidNumber,
            });
        }
        Ok(RepeatBehavior::Duration(ticks))
    }

    /// `RepeatBehavior.HasCount`.
    pub fn has_count(&self) -> bool {
        matches!(self, RepeatBehavior::Count(_))
    }

    /// `RepeatBehavior.HasDuration`.
    pub fn has_duration(&self) -> bool {
        matches!(self, RepeatBehavior::Duration(_))
    }

    /// `RepeatBehavior.ToString(format, formatProvider)` (Uno `ConvertToString`): the optional
    /// format is a .NET numeric format string (`"F2"`) and `decimal_separator` stands in for the
    /// culture's `NumberFormatInfo.NumberDecimalSeparator` (the core reads no culture).
    pub fn format_with(&self, format: Option<&str>, decimal_separator: char) -> String {
        match self {
            RepeatBehavior::Count(count) => {
                let digits = format.and_then(|f| {
                    let f = f.trim();
                    f.strip_prefix('F').or_else(|| f.strip_prefix('f'))
                });
                let mut count_text = match digits.and_then(|d| d.parse::<usize>().ok()) {
                    Some(precision) => format!("{count:.precision$}"),
                    None => format!("{count}"),
                };
                if decimal_separator != '.' {
                    count_text = count_text.replace('.', &decimal_separator.to_string());
                }
                format!("{count_text}x")
            }
            RepeatBehavior::Duration(ticks) => format_time_span(*ticks),
            RepeatBehavior::Forever => "Forever".to_string(),
        }
    }
}

impl fmt::Display for RepeatBehavior {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_with(None, '.'))
    }
}

/// Uno `TimeSpan.ToString()` (the default "c" format): `[-][d.]hh:mm:ss[.fffffff]` — days and
/// the seven-digit fraction appear only when non-zero.
fn format_time_span(ticks: i64) -> String {
    let negative = ticks < 0;
    let total = ticks.unsigned_abs();
    let days = total / 864_000_000_000;
    let hours = (total / 36_000_000_000) % 24;
    let minutes = (total / 600_000_000) % 60;
    let seconds = (total / 10_000_000) % 60;
    let fraction = total % 10_000_000;
    let sign = if negative { "-" } else { "" };
    let day_part = if days > 0 {
        format!("{days}.")
    } else {
        String::new()
    };
    let fraction_part = if fraction > 0 {
        format!(".{fraction:07}")
    } else {
        String::new()
    };
    format!("{sign}{day_part}{hours:02}:{minutes:02}:{seconds:02}{fraction_part}")
}

/// `RepeatBehaviorFromString` (StringConversions.cpp:1599): trims whitespace, then
/// `Forever` (case-insensitive), `<count>x` (case-insensitive suffix), or a `TimeSpan`.
pub fn repeat_behavior_from_string(input: &str) -> Result<RepeatBehavior, ConvertError> {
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
    if token.eq_ignore_ascii_case(b"Forever") {
        return Ok(RepeatBehavior::Forever);
    }
    if let Some(&last) = token.last()
        && (last == b'x' || last == b'X')
    {
        let number_end = trim_trailing_ws(token, token.len() - 1);
        let number = &token[..number_end];
        if number.is_empty() {
            return Err(ConvertError {
                offset: start,
                kind: ConvertErrorKind::InvalidNumber,
            });
        }
        let text = std::str::from_utf8(number).map_err(|_| ConvertError {
            offset: start,
            kind: ConvertErrorKind::InvalidNumber,
        })?;
        let count: f64 = text.parse().map_err(|_| ConvertError {
            offset: start,
            kind: ConvertErrorKind::InvalidNumber,
        })?;
        if count.is_nan() || count.is_infinite() || count < 0.0 {
            return Err(ConvertError {
                offset: start,
                kind: ConvertErrorKind::InvalidNumber,
            });
        }
        return Ok(RepeatBehavior::Count(count));
    }
    let ticks = time_span_from_string(token).map_err(|kind| ConvertError {
        offset: start,
        kind,
    })?;
    if ticks <= 0 {
        return Err(ConvertError {
            offset: start,
            kind: ConvertErrorKind::InvalidFormat,
        });
    }
    Ok(RepeatBehavior::Duration(ticks))
}
