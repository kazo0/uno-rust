//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/colors/lib/ColorConversions.cpp
//!   winui@14364e6c src/dxaml/xcp/components/xstring/StringConversions.cpp
//! Implements: Windows.UI.Color
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI/Given_Color.cs

use std::fmt;

use crate::known_colors::lookup_known_color;
use crate::string_conversions::{skip_ws, trim_trailing_ws};
use crate::types::{Color, ConvertError, ConvertErrorKind};

impl Color {
    pub fn from_argb(a: u8, r: u8, g: u8, b: u8) -> Color {
        Color { a, r, g, b }
    }

    /// `#AARRGGBB` (uppercase), matching Uno's `Color.ToString()`.
    pub fn to_hex_string(&self) -> String {
        format!("#{:02X}{:02X}{:02X}{:02X}", self.a, self.r, self.g, self.b)
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex_string())
    }
}

fn hex_digit(b: u8) -> Option<u32> {
    match b {
        b'0'..=b'9' => Some(u32::from(b - b'0')),
        b'a'..=b'f' => Some(u32::from(b - b'a') + 10),
        b'A'..=b'F' => Some(u32::from(b - b'A') + 10),
        _ => None,
    }
}

fn parse_hex_color(token: &[u8], offset: usize) -> Result<Color, ConvertError> {
    let digits = &token[1..];
    let mut count = 0usize;
    let mut value: u32 = 0;
    for &b in digits {
        let Some(d) = hex_digit(b) else { break };
        if count >= 8 {
            return Err(ConvertError {
                offset: offset + 1 + count,
                kind: ConvertErrorKind::InvalidColor,
            });
        }
        value = (value << 4) | d;
        count += 1;
    }
    if count != digits.len() {
        return Err(ConvertError {
            offset: offset + 1 + count,
            kind: ConvertErrorKind::InvalidColor,
        });
    }
    let rgb = match count {
        3 => {
            let r = ((value >> 8) & 0xF) * 0x11;
            let g = ((value >> 4) & 0xF) * 0x11;
            let b = (value & 0xF) * 0x11;
            0xFF00_0000 | (r << 16) | (g << 8) | b
        }
        4 => {
            let a = ((value >> 12) & 0xF) * 0x11;
            let r = ((value >> 8) & 0xF) * 0x11;
            let g = ((value >> 4) & 0xF) * 0x11;
            let b = (value & 0xF) * 0x11;
            (a << 24) | (r << 16) | (g << 8) | b
        }
        6 => 0xFF00_0000 | value,
        8 => value,
        _ => {
            return Err(ConvertError {
                offset: offset + 1,
                kind: ConvertErrorKind::InvalidColor,
            });
        }
    };
    Ok(Color {
        a: (rgb >> 24) as u8,
        r: (rgb >> 16) as u8,
        g: (rgb >> 8) as u8,
        b: rgb as u8,
    })
}

/// WinUI `CColor::ColorFromString`: `#RGB`, `#ARGB`, `#RRGGBB`, `#AARRGGBB` or a
/// `KnownColors.h` name (ASCII case-insensitive).
///
/// The scRGB (`sc#...`), `ContextColor` and straight-integer forms are not part of
/// OBJM-06 and are rejected here.
pub fn color_from_string(input: &str) -> Result<Color, ConvertError> {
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
    if token[0] == b'#' {
        return parse_hex_color(token, start);
    }
    let text = std::str::from_utf8(token).map_err(|_| ConvertError {
        offset: start,
        kind: ConvertErrorKind::InvalidColor,
    })?;
    lookup_known_color(text).ok_or(ConvertError {
        offset: start,
        kind: ConvertErrorKind::InvalidColor,
    })
}
