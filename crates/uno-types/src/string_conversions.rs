//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/xstring/StringConversions.cpp
//!   winui@14364e6c src/dxaml/xcp/components/xstring/inc/StringConversions.h
//!   winui@14364e6c src/dxaml/xcp/components/xstring/trimwhitespace.cpp
//! Implements: Microsoft.UI.Xaml.Thickness

use crate::types::{ConvertError, ConvertErrorKind, Thickness};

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
    1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22, 1e23, 1e24, 1e25, 1e26, 1e27, 1e28,
    1e29, 1e30,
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
    let value: f64 = token
        .parse()
        .map_err(|_| ConvertErrorKind::InvalidNumber)?;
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
pub(crate) fn non_signed_from_string_prefix(
    s: &[u8],
) -> Result<(f64, usize), ConvertErrorKind> {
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

/// WinUI `ArrayFromString`: parses exactly `elements` floats separated by whitespace
/// and/or a single comma, and requires the whole string to be consumed.
pub(crate) fn array_from_string(s: &[u8], elements: usize) -> Result<Vec<f64>, ConvertError> {
    let mut out = Vec::with_capacity(elements);
    let mut i = 0usize;
    let mut b_comma = false;
    while i < s.len() && out.len() < elements {
        i = skip_ws(s, i);
        if b_comma && i < s.len() && s[i] == b',' {
            i += 1;
            i = skip_ws(s, i);
        }
        let previous = i;
        let (value, consumed) =
            float_from_string_prefix(&s[i..], false).map_err(|kind| ConvertError {
                offset: i,
                kind,
            })?;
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
    i = skip_ws(s, i);
    if i < s.len() {
        return Err(ConvertError {
            offset: i,
            kind: ConvertErrorKind::UnexpectedTrailing,
        });
    }
    Ok(out)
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
