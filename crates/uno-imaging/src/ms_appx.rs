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
//! directory. Anything that could address outside the root is refused with a [`ResolveError`].

use std::fmt;

/// A normalized, package-root-relative asset path (`Assets/logo.png`).
///
/// Only [`resolve`] and the scale-candidate walk construct one, so every `PackagePath` handed to
/// a host loader is root-confined and uses forward slashes with no leading slash and no `.`/`..`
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
    /// The path is empty after normalization.
    InvalidPath,
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResolveError::UnsupportedScheme => f.write_str("URI scheme is not ms-appx"),
            ResolveError::NonEmptyHost => f.write_str("ms-appx URI must have an empty host"),
            ResolveError::InvalidPath => f.write_str("ms-appx URI has an empty path"),
        }
    }
}

impl std::error::Error for ResolveError {}

/// Resolves an `ms-appx:///…` URI string to a package-relative path.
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
    let mut path = &rest[authority_end..];
    if let Some(index) = path.find(['?', '#']) {
        path = &path[..index];
    }
    let segments: Vec<&str> = path
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect();
    if segments.is_empty() {
        return Err(ResolveError::InvalidPath);
    }
    Ok(PackagePath(segments.join("/")))
}
