//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/xstring/StringConversions.cpp
//!   winui@14364e6c src/dxaml/xcp/components/xstring/inc/StringConversions.h
//!   winui@14364e6c src/dxaml/xcp/components/xstring/trimwhitespace.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/EnumValueTable.h
//!   winui@14364e6c src/dxaml/xcp/components/Collection/PointCollection.cpp
//!   winui@14364e6c src/dxaml/xcp/components/Collection/DoubleCollection.cpp
//! Implements: Microsoft.UI.Xaml.Thickness, Windows.Foundation.Point, Windows.Foundation.Size, Windows.Foundation.Rect, Windows.UI.Text.FontWeight

use crate::grid_length::grid_length_from_string;
use crate::types::{ConvertError, ConvertErrorKind, FontWeight, GridLength, Point, Rect, Size, Thickness};

/// C-locale `isspace`: the six ASCII whitespace bytes WinUI's `xisspace` accepts.
pub(crate) fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// `TrimWhitespace`: skips leading ASCII whitespace.
pub(crate) fn skip_ws(s: &[u8], mut i: usize) -> usize {
    while i < s.len() && is_space(s[i]) {
        i += 1;
    }
    i
}

/// `TrimTrailingWhitespace`: shrinks the slice end past trailing ASCII whitespace.
pub(crate) fn trim_trailing_ws(s: &[u8], mut end: usize) -> usize {
    while end > 0 && is_space(s[end - 1]) {
        end -= 1;
    }
    end
}

/// `s_pow10` from StringConversions.cpp (1E-30 .. 1E+30).
const POW10: [f64; 61] = [
    1e-30, 1e-29, 1e-28, 1e-27, 1e-26, 1e-25, 1e-24, 1e-23, 1e-22, 1e-21, 1e-20, 1e-19, 1e-18,
    1e-17, 1e-16, 1e-15, 1e-14, 1e-13, 1e-12, 1e-11, 1e-10, 1e-9, 1e-8, 1e-7, 1e-6, 1e-5, 1e-4,
    1e-3, 1e-2, 1e-1, 1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13,
    1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22, 1e23, 1e24, 1e25, 1e26, 1e27, 1e28, 1e29,
    1e30,
];

/// WinUI `Power10` (clamped outside -30..=30).
fn power10(n: i32) -> f64 {
    if n < -30 {
        0.0
    } else if n > 30 {
        1e30
    } else {
        POW10[(n + 30) as usize]
    }
}

/// `ConvertString`: the `wcstod` fallback used when the integer fast path overflows.
/// Returns the value and the byte index just past the token.
fn convert_string(s: &[u8]) -> Result<(f64, usize), ConvertErrorKind> {
    let mut i = skip_ws(s, 0);
    let start = i;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        i += 1;
    }
    let mut digits = 0usize;
    while i < s.len() && s[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < s.len() && s[i] == b'.' {
        i += 1;
        while i < s.len() && s[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return Err(ConvertErrorKind::InvalidNumber);
    }
    let mut end = i;
    if i < s.len() && matches!(s[i], b'e' | b'E' | b'd' | b'D') {
        let mut j = i + 1;
        if j < s.len() && (s[j] == b'+' || s[j] == b'-') {
            j += 1;
        }
        let exp_start = j;
        while j < s.len() && s[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            end = j;
        }
    }
    let token = String::from_utf8_lossy(&s[start..end]).replace(['d', 'D'], "e");
    let value: f64 = token.parse().map_err(|_| ConvertErrorKind::InvalidNumber)?;
    // ERANGE in the C++ (`wcstod` overflow) surfaces as a non-finite result here.
    if value.is_infinite() {
        return Err(ConvertErrorKind::InvalidNumber);
    }
    Ok((value, end))
}

/// WinUI `FloatFromString`: invariant ASCII parse of a float prefix.
///
/// Returns `(value, bytes consumed)` exactly like the C++: leading whitespace and a
/// sign are consumed even when no digits follow (callers treat zero consumption as a
/// parse failure). `allow_special` enables the case-sensitive `Infinity`/`NaN` forms.
pub(crate) fn float_from_string_prefix(
    s: &[u8],
    allow_special: bool,
) -> Result<(f64, usize), ConvertErrorKind> {
    let mut i = skip_ws(s, 0);
    let mut sign = 1.0f64;
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        if s[i] == b'-' {
            sign = -1.0;
        }
        i += 1;
    }
    let after_sign = i;

    let mut n_leading: i64 = 0;
    while i < s.len() && s[i].is_ascii_digit() {
        if n_leading > 107_374_181 {
            return convert_string(s);
        }
        n_leading = n_leading * 10 + i64::from(s[i] - b'0');
        i += 1;
    }

    let mut n_trailing: i64 = 0;
    let mut c_trailing: i32 = 0;
    if i < s.len() && s[i] == b'.' {
        i += 1;
        while i < s.len() && s[i].is_ascii_digit() {
            if n_trailing > 107_374_181 {
                return convert_string(s);
            }
            n_trailing = n_trailing * 10 + i64::from(s[i] - b'0');
            i += 1;
            c_trailing += 1;
        }
    }

    let mut n_exponent: i32 = 0;
    if i < s.len() && matches!(s[i], b'd' | b'D' | b'e' | b'E') {
        i += 1;
        let mut exp_sign = 1i32;
        if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
            if s[i] == b'-' {
                exp_sign = -1;
            }
            i += 1;
        }
        while i < s.len() && s[i].is_ascii_digit() {
            if n_exponent > 2 {
                return convert_string(s);
            }
            n_exponent = n_exponent * 10 + i32::from(s[i] - b'0');
            i += 1;
        }
        n_exponent *= exp_sign;
    }

    if allow_special && after_sign == i {
        let rest = &s[i..];
        let (value, consumed) = if rest.starts_with(b"Infinity") {
            (sign * f64::INFINITY, 8)
        } else if rest.starts_with(b"NaN") {
            if sign < 0.0 {
                return Err(ConvertErrorKind::InvalidNumber);
            }
            (f64::NAN, 3)
        } else {
            return Err(ConvertErrorKind::InvalidNumber);
        };
        let end = skip_ws(s, i + consumed);
        if end != s.len() {
            return Err(ConvertErrorKind::UnexpectedTrailing);
        }
        return Ok((value, end));
    }

    let mut value = n_leading as f64;
    if c_trailing > 0 {
        value += (n_trailing as f64) / power10(c_trailing);
    }
    if n_exponent != 0 {
        value *= power10(n_exponent);
    }
    value *= sign;
    Ok((value, i))
}

/// WinUI `NonSignedFromString`: `FloatFromString` without a sign prefix (used for
/// arc radii in the geometry mini-language).
pub(crate) fn non_signed_from_string_prefix(s: &[u8]) -> Result<(f64, usize), ConvertErrorKind> {
    let mut i = skip_ws(s, 0);
    let mut n_leading: i64 = 0;
    while i < s.len() && s[i].is_ascii_digit() {
        if n_leading > 107_374_181 {
            return convert_string(s);
        }
        n_leading = n_leading * 10 + i64::from(s[i] - b'0');
        i += 1;
    }
    let mut n_trailing: i64 = 0;
    let mut c_trailing: i32 = 0;
    if i < s.len() && s[i] == b'.' {
        i += 1;
        while i < s.len() && s[i].is_ascii_digit() {
            if n_trailing > 107_374_181 {
                return convert_string(s);
            }
            n_trailing = n_trailing * 10 + i64::from(s[i] - b'0');
            i += 1;
            c_trailing += 1;
        }
    }
    let mut n_exponent: i32 = 0;
    if i < s.len() && matches!(s[i], b'd' | b'D' | b'e' | b'E') {
        i += 1;
        let mut exp_sign = 1i32;
        if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
            if s[i] == b'-' {
                exp_sign = -1;
            }
            i += 1;
        }
        while i < s.len() && s[i].is_ascii_digit() {
            if n_exponent > 2 {
                return convert_string(s);
            }
            n_exponent = n_exponent * 10 + i32::from(s[i] - b'0');
            i += 1;
        }
        n_exponent *= exp_sign;
    }
    let mut value = n_leading as f64;
    if c_trailing > 0 {
        value += (n_trailing as f64) / power10(c_trailing);
    }
    if n_exponent != 0 {
        value *= power10(n_exponent);
    }
    Ok((value, i))
}

/// WinUI `ArrayFromString` without `bConsumeString`: `elements` floats from byte `i` on, and the
/// index after the white space that follows them.
fn array_prefix_from_string(s: &[u8], mut i: usize, elements: usize) -> Result<(Vec<f64>, usize), ConvertError> {
    let mut out = Vec::with_capacity(elements);
    let mut b_comma = false;
    while i < s.len() && out.len() < elements {
        i = skip_ws(s, i);
        if b_comma && i < s.len() && s[i] == b',' {
            i += 1;
            i = skip_ws(s, i);
        }
        let previous = i;
        let (value, consumed) = float_from_string_prefix(&s[i..], false)
            .map_err(|kind| ConvertError { offset: i, kind })?;
        i += consumed;
        if i == previous {
            return Err(ConvertError {
                offset: i,
                kind: ConvertErrorKind::InvalidNumber,
            });
        }
        out.push(value);
        b_comma = true;
    }
    if out.len() < elements {
        return Err(ConvertError {
            offset: i,
            kind: ConvertErrorKind::InvalidFormat,
        });
    }
    Ok((out, skip_ws(s, i)))
}

/// WinUI `ArrayFromString`: parses exactly `elements` floats separated by whitespace
/// and/or a single comma, and requires the whole string to be consumed.
pub fn array_from_string(s: &[u8], elements: usize) -> Result<Vec<f64>, ConvertError> {
    let (out, i) = array_prefix_from_string(s, 0, elements)?;
    if i < s.len() {
        return Err(ConvertError {
            offset: i,
            kind: ConvertErrorKind::UnexpectedTrailing,
        });
    }
    Ok(out)
}

/// Skips white space with at most one comma in it.
fn skip_separator(s: &[u8], i: usize) -> usize {
    let i = skip_ws(s, i);
    if s.get(i) == Some(&b',') { skip_ws(s, i + 1) } else { i }
}

/// The points of a `PointCollection` (`CPointCollection::Create`,
/// components/Collection/PointCollection.cpp:36-85): pairs of floats. The empty string has none.
pub fn points_from_string(input: &str) -> Result<Vec<Point>, ConvertError> {
    let s = input.as_bytes();
    let (mut points, mut i) = (Vec::new(), 0);
    while i < s.len() {
        let (pair, end) = array_prefix_from_string(s, i, 2)?;
        points.push(Point { x: pair[0], y: pair[1] });
        i = skip_separator(s, end);
    }
    Ok(points)
}

/// The values of a `DoubleCollection` (`CDoubleCollection::InitFromString`,
/// components/Collection/DoubleCollection.cpp:237-285). Unlike points, white space alone has none.
pub fn doubles_from_string(input: &str) -> Result<Vec<f64>, ConvertError> {
    let s = input.as_bytes();
    let (mut values, mut i) = (Vec::new(), skip_ws(s, 0));
    while i < s.len() {
        let (value, end) = array_prefix_from_string(s, i, 1)?;
        values.extend(value);
        i = skip_separator(s, end);
    }
    Ok(values)
}

/// The lengths in the text of a `RowDefinitionCollection` or `ColumnDefinitionCollection`
/// (`ParseGridDefinitionCollectionInitializationString`, StringConversions.cpp:1757-1812, and
/// `CGridLength::Validate` for each length): one between each two commas, and at least one.
pub fn grid_lengths_from_string(input: &str) -> Result<Vec<GridLength>, ConvertError> {
    let mut offset = 0;
    input
        .split(',')
        .map(|piece| {
            let start = offset;
            offset += piece.len() + 1;
            let length = grid_length_from_string(piece)
                .map_err(|error| ConvertError { offset: start + error.offset, ..error })?;
            if !length.is_valid() {
                return Err(ConvertError { offset: start, kind: ConvertErrorKind::InvalidNumber });
            }
            Ok(length)
        })
        .collect()
}

/// WinUI `ThicknessFromString`: four values (left, top, right, bottom), two values
/// (left/right, top/bottom) or one value (all sides).
pub fn thickness_from_string(input: &str) -> Result<Thickness, ConvertError> {
    let bytes = input.as_bytes();
    if let Ok(v) = array_from_string(bytes, 4) {
        return Ok(Thickness {
            left: v[0],
            top: v[1],
            right: v[2],
            bottom: v[3],
        });
    }
    if let Ok(v) = array_from_string(bytes, 2) {
        return Ok(Thickness {
            left: v[0],
            top: v[1],
            right: v[0],
            bottom: v[1],
        });
    }
    let v = array_from_string(bytes, 1)?;
    Ok(Thickness {
        left: v[0],
        top: v[0],
        right: v[0],
        bottom: v[0],
    })
}

/// `PointFromString` (WinUI `Vector2FromString`): two values, x then y.
pub fn point_from_string(input: &str) -> Result<Point, ConvertError> {
    let v = array_from_string(input.as_bytes(), 2)?;
    Ok(Point { x: v[0], y: v[1] })
}

/// `SizeFromString`: width then height.
pub fn size_from_string(input: &str) -> Result<Size, ConvertError> {
    let v = array_from_string(input.as_bytes(), 2)?;
    Ok(Size {
        width: v[0],
        height: v[1],
    })
}

/// `RectFromString`: x, y, width, height.
pub fn rect_from_string(input: &str) -> Result<Rect, ConvertError> {
    let v = array_from_string(input.as_bytes(), 4)?;
    Ok(Rect {
        x: v[0],
        y: v[1],
        width: v[2],
        height: v[3],
    })
}

/// `satFontWeight` from EnumValueTable.h: the named font weights.
const FONT_WEIGHT_NAMES: &[(&str, u16)] = &[
    ("thin", 100),
    ("extralight", 200),
    ("light", 300),
    ("semilight", 350),
    ("normal", 400),
    ("medium", 500),
    ("semibold", 600),
    ("bold", 700),
    ("extrabold", 800),
    ("black", 900),
    ("extrablack", 950),
];

/// `FontWeightFromString`: a named weight (`Bold` = 700, ASCII case-insensitive) or a
/// numeric weight (the XAML parser also accepts numbers, e.g. `800`).
pub fn font_weight_from_string(input: &str) -> Result<FontWeight, ConvertError> {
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
    if token.iter().all(u8::is_ascii_digit) {
        let text = std::str::from_utf8(token).map_err(|_| ConvertError {
            offset: start,
            kind: ConvertErrorKind::InvalidNumber,
        })?;
        let weight: u16 = text.parse().map_err(|_| ConvertError {
            offset: start,
            kind: ConvertErrorKind::InvalidNumber,
        })?;
        return Ok(FontWeight { weight });
    }
    for &(name, weight) in FONT_WEIGHT_NAMES {
        if token.eq_ignore_ascii_case(name.as_bytes()) {
            return Ok(FontWeight { weight });
        }
    }
    Err(ConvertError {
        offset: start,
        kind: ConvertErrorKind::InvalidFormat,
    })
}

/// `ParseTimeSegment`: up to 7 unsigned digits, each checked against `limit` before
/// appending (StringConversions.cpp).
fn parse_time_segment(s: &[u8], i: &mut usize, limit: i64) -> Result<i64, ConvertErrorKind> {
    let mut value: i64 = 0;
    let mut digits = 0u32;
    while *i < s.len() && s[*i].is_ascii_digit() {
        if value >= limit {
            return Err(ConvertErrorKind::InvalidNumber);
        }
        value = value * 10 + i64::from(s[*i] - b'0');
        *i += 1;
        digits += 1;
        if digits > 7 {
            return Err(ConvertErrorKind::InvalidNumber);
        }
    }
    Ok(value)
}

/// WinUI `TimeSpanFromString`: `[-]d.hh:mm:ss[.ff]`, `[-]d.hh:mm`, `[-]d.hh`, `[-]d`.
/// Returns 100 ns ticks (the WinRT `TimeSpan` unit).
pub(crate) fn time_span_from_string(s: &[u8]) -> Result<i64, ConvertErrorKind> {
    let mut i = skip_ws(s, 0);
    let mut sign: i64 = 1;
    if i < s.len() && s[i] == b'-' {
        sign = -1;
        i += 1;
    }
    let mut days: i64 = 0;
    let mut hours: i64 = 0;
    let mut minutes: i64 = 0;
    let mut seconds: i64 = 0;
    let mut hours_parsed = false;
    if i < s.len() && s[i].is_ascii_digit() {
        days = parse_time_segment(s, &mut i, i64::from(i32::MAX) / 864000)?;
        if i < s.len() && s[i] == b':' {
            hours = days;
            days = 0;
            hours_parsed = true;
        } else if i < s.len() && s[i] == b'.' {
            i += 1;
            hours = parse_time_segment(s, &mut i, i64::from(i32::MAX) / 36000)?;
            hours_parsed = true;
        }
        if hours_parsed {
            if i < s.len() && s[i] == b':' {
                i += 1;
                minutes = parse_time_segment(s, &mut i, i64::from(i32::MAX) / 600)?;
            } else {
                return Err(ConvertErrorKind::InvalidFormat);
            }
        }
    }
    let mut frac_num: i64 = 0;
    let mut frac_den: i64 = 1;
    if i < s.len() && s[i] == b':' {
        i += 1;
        seconds = parse_time_segment(s, &mut i, i64::from(i32::MAX) / 10)?;
        if i < s.len() && s[i] == b'.' {
            i += 1;
            while i < s.len() && s[i].is_ascii_digit() {
                if frac_den >= i64::from(i32::MAX / 10) {
                    return Err(ConvertErrorKind::InvalidNumber);
                }
                frac_num = 10 * frac_num + i64::from(s[i] - b'0');
                frac_den *= 10;
                i += 1;
            }
        }
    }
    i = skip_ws(s, i);
    if i < s.len() {
        return Err(ConvertErrorKind::UnexpectedTrailing);
    }
    if hours >= 24 || minutes >= 60 || seconds >= 60 {
        return Err(ConvertErrorKind::InvalidFormat);
    }
    let whole_seconds = days * 86400 + hours * 3600 + minutes * 60 + seconds;
    let ticks = whole_seconds * 10_000_000 + frac_num * 10_000_000 / frac_den;
    Ok(sign * ticks)
}

/// `TimeSpanToString`: `[-]d.hh:mm:ss.fffffff` (StringConversions.cpp).
pub(crate) fn time_span_to_string(ticks: i64) -> String {
    let negative = ticks < 0;
    let total = ticks.unsigned_abs();
    let days = total / 864_000_000_000;
    let hours = (total / 36_000_000_000) % 24;
    let minutes = (total / 600_000_000) % 60;
    let seconds = (total / 10_000_000) % 60;
    let fraction = total % 10_000_000;
    format!(
        "{}{}.{:02}:{:02}:{:02}.{:07}",
        if negative { "-" } else { "" },
        days,
        hours,
        minutes,
        seconds,
        fraction
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_from_string_accepts_exponent_forms() {
        let parse = |s: &str| float_from_string_prefix(s.as_bytes(), false).map(|(v, _)| v);
        assert_eq!(parse("1.5e2"), Ok(150.0));
        assert_eq!(parse("2.5E-1"), Ok(0.25));
        assert_eq!(parse("3d2"), Ok(300.0));
        assert_eq!(parse("3D+2"), Ok(300.0));
        assert_eq!(parse("-4.25"), Ok(-4.25));
        assert_eq!(parse("0.5"), Ok(0.5));
    }

    #[test]
    fn float_from_string_special_values_are_opt_in() {
        let special = |s: &str| float_from_string_prefix(s.as_bytes(), true).map(|(v, _)| v);
        assert_eq!(special("Infinity"), Ok(f64::INFINITY));
        assert_eq!(special("-Infinity"), Ok(f64::NEG_INFINITY));
        assert!(special("NaN").unwrap().is_nan());
        assert!(special("-NaN").is_err());
        assert!(special("Infinity x").is_err());
        // Without the flag, nothing numeric is consumed (callers treat that as failure).
        assert_eq!(float_from_string_prefix(b"Infinity", false), Ok((0.0, 0)));
    }

    #[test]
    fn float_from_string_falls_back_to_convert_string_for_long_digits() {
        let (value, consumed) = float_from_string_prefix(b"12345678901234567890", false).unwrap();
        assert_eq!(consumed, 20);
        assert_eq!(value, 12345678901234567890.0);
        // Huge exponent overflows wcstod (ERANGE) and is rejected.
        assert!(float_from_string_prefix(b"1e999999", false).is_err());
    }

    #[test]
    fn time_span_from_string_rejects_overlong_segments() {
        assert!(time_span_from_string(b"12345678").is_err());
        assert_eq!(time_span_from_string(b"1:02:03.25"), Ok(37_232_500_000));
    }
}
