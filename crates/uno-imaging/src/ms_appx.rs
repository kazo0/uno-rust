//! `ms-appx:///` asset URI resolution and DPI scale-qualifier candidates, shared by images and
//! fonts (LAYT-09, D-10, T-03-21).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Imaging/BitmapImage.cs
//!   uno@2644c82a6f src/Uno.WinRT/Helpers/PlatformImageHelpers.skia.cs
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/imagesource.cpp
//!
//! Resolution is confined to the app package root: a URI becomes a [`PackagePath`] (a normalized
//! forward-slash relative path with no leading slash) that the host loader joins to its package
//! directory. Anything that could address outside the root is refused with a [`ResolveError`]:
//! the path is percent-decoded first, then any `..` segment, backslash, drive-letter or UNC
//! shape, non-empty host or non-`ms-appx` scheme is rejected. `..` is rejected even when it
//! would stay inside the package (the simplest safe rule).
//!
//! Scale qualifiers follow Uno `BitmapImage.cs` `KnownScales` (`GetScaledPath` /
//! `FindApplicableScale`, plus Uno's `scale-NNN/name.ext` folder layout from MRT resource
//! candidates): matching known scales are probed largest-first, then non-matching larger scales
//! as a fallback, then the unqualified path. The core cannot check file existence (D-18), so
//! [`scale_candidates`] returns the ordered list and the host loader's `NotFound` completion
//! advances the walk.

use std::fmt;

/// Uno `BitmapImage.KnownScales` (`ResolutionScale` percent values, ascending).
pub const KNOWN_SCALES: [i32; 16] = [
    100, 120, 125, 140, 150, 160, 175, 180, 200, 225, 250, 300, 350, 400, 450, 500,
];

/// A normalized, package-root-relative asset path (`Assets/logo.png`).
///
/// Only [`resolve`] and [`scale_candidates`] construct one, so every `PackagePath` handed to a
/// host loader is root-confined and uses forward slashes with no leading slash and no `.`/`..`
/// segments.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PackagePath(String);

impl PackagePath {
    /// The relative path, forward-slash separated.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consumes the path, returning its string.
    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Display for PackagePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Why an `ms-appx:///` URI was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// The URI does not use the `ms-appx` scheme (or is not `scheme://…`).
    UnsupportedScheme,
    /// The URI names an authority/host (`ms-appx://host/path`); only `ms-appx:///` is a package path.
    NonEmptyHost,
    /// The path has a `..` segment (raw or percent-encoded), anywhere.
    Traversal,
    /// The path contains a backslash (raw or percent-encoded), a Windows separator.
    Backslash,
    /// A path segment contains `:` (a drive letter such as `C:` or an alternate data stream).
    DriveLetter,
    /// The path starts with `//` (`ms-appx:////server/x`), a UNC-style shape.
    UncPath,
    /// A `%` escape is truncated or not two hex digits.
    InvalidPercentEncoding,
    /// The percent-decoded path is not valid UTF-8.
    InvalidUtf8,
    /// The path contains an ASCII control character (including NUL).
    ControlCharacter,
    /// The path is empty after normalization.
    EmptyPath,
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResolveError::UnsupportedScheme => f.write_str("URI scheme is not ms-appx"),
            ResolveError::NonEmptyHost => f.write_str("ms-appx URI must have an empty host"),
            ResolveError::Traversal => f.write_str("ms-appx URI contains a '..' path segment"),
            ResolveError::Backslash => f.write_str("ms-appx URI contains a backslash"),
            ResolveError::DriveLetter => f.write_str("ms-appx URI contains a drive-letter path"),
            ResolveError::UncPath => f.write_str("ms-appx URI has a UNC-style path"),
            ResolveError::InvalidPercentEncoding => {
                f.write_str("ms-appx URI has an invalid percent-encoding")
            }
            ResolveError::InvalidUtf8 => f.write_str("ms-appx URI path is not valid UTF-8"),
            ResolveError::ControlCharacter => {
                f.write_str("ms-appx URI path contains a control character")
            }
            ResolveError::EmptyPath => f.write_str("ms-appx URI has an empty path"),
        }
    }
}

impl std::error::Error for ResolveError {}

/// Resolves an `ms-appx:///…` URI string to a package-relative path.
///
/// A query or fragment (`#Open Sans` for a font family) is ignored: only the path is resolved.
pub fn resolve(input: &str) -> Result<PackagePath, ResolveError> {
    let (scheme, rest) = input
        .split_once(':')
        .ok_or(ResolveError::UnsupportedScheme)?;
    if !scheme.eq_ignore_ascii_case("ms-appx") {
        return Err(ResolveError::UnsupportedScheme);
    }
    let rest = rest.strip_prefix("//").ok_or(ResolveError::UnsupportedScheme)?;
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    if authority_end != 0 {
        return Err(ResolveError::NonEmptyHost);
    }
    let mut raw_path = &rest[authority_end..];
    if let Some(index) = raw_path.find(['?', '#']) {
        raw_path = &raw_path[..index];
    }
    if raw_path.starts_with("//") {
        return Err(ResolveError::UncPath);
    }

    // Percent-decode first so an encoded traversal or separator cannot slip past the checks.
    let decoded = percent_decode(raw_path)?;
    if decoded.contains('\\') {
        return Err(ResolveError::Backslash);
    }
    if decoded.chars().any(char::is_control) {
        return Err(ResolveError::ControlCharacter);
    }

    let mut segments: Vec<&str> = Vec::new();
    for segment in decoded.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(ResolveError::Traversal);
        }
        if segment.contains(':') {
            return Err(ResolveError::DriveLetter);
        }
        segments.push(segment);
    }
    if segments.is_empty() {
        return Err(ResolveError::EmptyPath);
    }
    Ok(PackagePath(segments.join("/")))
}

fn percent_decode(input: &str) -> Result<String, ResolveError> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return Err(ResolveError::InvalidPercentEncoding);
            }
            let high = hex_value(bytes[index + 1]).ok_or(ResolveError::InvalidPercentEncoding)?;
            let low = hex_value(bytes[index + 2]).ok_or(ResolveError::InvalidPercentEncoding)?;
            out.push((high << 4) | low);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).map_err(|_| ResolveError::InvalidUtf8)
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// The ordered candidate paths for `path` at display `scale` (e.g. `1.5` for 150%), porting
/// Uno `BitmapImage.GetScaledPath`/`FindApplicableScale`:
///
/// 1. matching known scales (`probe <= resolutionScale`), largest first, each trying
///    `name.scale-NNN.ext` then `scale-NNN/name.ext`;
/// 2. if none matched, non-matching larger known scales, largest first (Uno's fallback);
/// 3. the unqualified `path` itself.
///
/// The last element is always the unqualified `path`.
pub fn scale_candidates(path: &PackagePath, scale: f64) -> Vec<PackagePath> {
    let resolution_scale = (scale * 100.0).round() as i32;
    let (dir, file_name, extension) = split_file(path.as_str());
    let mut candidates = Vec::with_capacity(KNOWN_SCALES.len() * 2 + 1);
    for &probe in KNOWN_SCALES.iter().rev() {
        if resolution_scale >= probe {
            push_scale_candidates(&mut candidates, dir, file_name, extension, probe);
        }
    }
    for &probe in KNOWN_SCALES.iter().rev() {
        if resolution_scale < probe {
            push_scale_candidates(&mut candidates, dir, file_name, extension, probe);
        }
    }
    candidates.push(path.clone());
    candidates
}

fn split_file(path: &str) -> (&str, &str, Option<&str>) {
    let (dir, file) = match path.rfind('/') {
        Some(index) => (&path[..index], &path[index + 1..]),
        None => ("", path),
    };
    match file.rfind('.') {
        Some(index) if index > 0 => (dir, &file[..index], Some(&file[index + 1..])),
        _ => (dir, file, None),
    }
}

fn push_scale_candidates(
    candidates: &mut Vec<PackagePath>,
    dir: &str,
    file_name: &str,
    extension: Option<&str>,
    probe: i32,
) {
    let qualified_file = match extension {
        Some(extension) => format!("{file_name}.scale-{probe}.{extension}"),
        None => format!("{file_name}.scale-{probe}"),
    };
    candidates.push(PackagePath(join_dir(dir, &qualified_file)));

    let plain_file = match extension {
        Some(extension) => format!("{file_name}.{extension}"),
        None => file_name.to_string(),
    };
    let folder = format!("scale-{probe}");
    candidates.push(PackagePath(join_dir(dir, &format!("{folder}/{plain_file}"))));
}

fn join_dir(dir: &str, file: &str) -> String {
    if dir.is_empty() {
        file.to_string()
    } else {
        format!("{dir}/{file}")
    }
}

/// Why [`resolve_package_asset`] found no asset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssetError {
    /// The URI was refused by [`resolve`].
    Resolve(ResolveError),
    /// No package provider has the file (or any of its scale candidates).
    NotFound(PackagePath),
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssetError::Resolve(error) => error.fmt(f),
            AssetError::NotFound(path) => write!(f, "the package has no file '{path}'"),
        }
    }
}

impl std::error::Error for AssetError {}

/// Resolves an `ms-appx:///` URI and reads it from the package provider. With a display
/// `scale`, the [`scale_candidates`] are probed in order and the first hit wins; without one
/// (fonts) only the path itself is probed.
pub fn resolve_package_asset(
    uri: &str,
    scale: Option<f64>,
) -> Result<(PackagePath, &'static [u8]), AssetError> {
    let path = resolve(uri).map_err(AssetError::Resolve)?;
    let candidates = match scale {
        Some(scale) => scale_candidates(&path, scale),
        None => vec![path.clone()],
    };
    candidates
        .into_iter()
        .find_map(|candidate| crate::package_provider::lookup_bytes(&candidate).map(|bytes| (candidate, bytes)))
        .ok_or(AssetError::NotFound(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_percent_escape_at_the_very_end_of_the_path_decodes() {
        // Regression for the 06-04 deferred note: the last three bytes form a valid escape.
        assert_eq!(resolve("ms-appx:///a%41").map(PackagePath::into_string), Ok("aA".to_owned()));
        assert_eq!(resolve("ms-appx:///a%4"), Err(ResolveError::InvalidPercentEncoding));
        assert_eq!(resolve("ms-appx:///a%"), Err(ResolveError::InvalidPercentEncoding));
    }
}
