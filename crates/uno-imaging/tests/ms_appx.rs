//! `ms-appx:///` root confinement and DPI scale-qualifier resolution (LAYT-09, T-03-21).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Imaging/BitmapImage.cs
//!   uno@2644c82a6f src/Uno.WinRT/Helpers/PlatformImageHelpers.skia.cs
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/imagesource.cpp

mod support;

use uno_imaging::ms_appx::{self, ResolveError};
use uno_imaging::{BitmapImage, set_display_scale};
use uno_types::Uri;

fn resolved(uri: &str) -> String {
    ms_appx::resolve(uri)
        .unwrap_or_else(|error| panic!("{uri}: {error}"))
        .into_string()
}

// ---- rejection cases (T-03-21) ----

#[test]
fn rejects_parent_segment_at_root() {
    assert_eq!(ms_appx::resolve("ms-appx:///../secret"), Err(ResolveError::Traversal));
}

#[test]
fn rejects_parent_segment_inside_path() {
    assert_eq!(ms_appx::resolve("ms-appx:///Assets/../../x"), Err(ResolveError::Traversal));
}

#[test]
fn rejects_percent_encoded_lowercase_parent() {
    assert_eq!(ms_appx::resolve("ms-appx:///%2e%2e/x"), Err(ResolveError::Traversal));
}

#[test]
fn rejects_percent_encoded_uppercase_parent() {
    assert_eq!(ms_appx::resolve("ms-appx:///%2E%2e/x"), Err(ResolveError::Traversal));
}

#[test]
fn rejects_backslash_separators() {
    assert_eq!(ms_appx::resolve("ms-appx:///Assets\\..\\x"), Err(ResolveError::Backslash));
}

#[test]
fn rejects_percent_encoded_backslash() {
    assert_eq!(ms_appx::resolve("ms-appx:///Assets%5c..%5cx"), Err(ResolveError::Backslash));
}

#[test]
fn rejects_drive_letter() {
    assert_eq!(ms_appx::resolve("ms-appx:///C:/x"), Err(ResolveError::DriveLetter));
}

#[test]
fn rejects_unc_path() {
    assert_eq!(ms_appx::resolve("ms-appx:////server/x"), Err(ResolveError::UncPath));
}

#[test]
fn rejects_other_host() {
    assert_eq!(ms_appx::resolve("ms-appx://otherhost/x"), Err(ResolveError::NonEmptyHost));
}

#[test]
fn rejects_file_scheme() {
    assert_eq!(ms_appx::resolve("file:///x"), Err(ResolveError::UnsupportedScheme));
}

#[test]
fn rejects_http_scheme() {
    assert_eq!(ms_appx::resolve("http://x/y.png"), Err(ResolveError::UnsupportedScheme));
}

#[test]
fn rejects_inner_parent_segment() {
    // No `..` at all, even one that stays inside the package: the simplest safe rule.
    assert_eq!(ms_appx::resolve("ms-appx:///Assets/sub/../a.png"), Err(ResolveError::Traversal));
}

#[test]
fn rejects_percent_encoded_inner_parent() {
    assert_eq!(ms_appx::resolve("ms-appx:///Assets/%2e%2e/a.png"), Err(ResolveError::Traversal));
}

#[test]
fn rejects_invalid_percent_encoding() {
    assert_eq!(
        ms_appx::resolve("ms-appx:///Assets/%zz"),
        Err(ResolveError::InvalidPercentEncoding)
    );
}

#[test]
fn rejects_empty_path() {
    assert_eq!(ms_appx::resolve("ms-appx:///"), Err(ResolveError::EmptyPath));
}

// ---- accepted and normalized forms ----

#[test]
fn normalizes_single_dot_segment() {
    assert_eq!(resolved("ms-appx:///Assets/./a.png"), "Assets/a.png");
}

#[test]
fn resolves_plain_asset_path() {
    assert_eq!(resolved("ms-appx:///Assets/uno-overalls.png"), "Assets/uno-overalls.png");
}

#[test]
fn ignores_font_family_fragment() {
    assert_eq!(
        resolved("ms-appx:///Fonts/OpenSans-Regular.ttf#Open Sans"),
        "Fonts/OpenSans-Regular.ttf"
    );
}

// ---- scale candidates (Uno BitmapImage.cs KnownScales order and fallback) ----

fn candidates(uri: &str, scale: f64) -> Vec<String> {
    let path = ms_appx::resolve(uri).expect("valid ms-appx uri");
    ms_appx::scale_candidates(&path, scale)
        .into_iter()
        .map(|candidate| candidate.into_string())
        .collect()
}

#[test]
fn scale_candidates_at_150_order_scale_150_file_first() {
    let list = candidates("ms-appx:///Assets/uno-overalls.png", 1.5);
    assert_eq!(list[0], "Assets/uno-overalls.scale-150.png");
    assert_eq!(list[1], "Assets/scale-150/uno-overalls.png");
    assert_eq!(list[2], "Assets/uno-overalls.scale-140.png");
    assert_eq!(list[list.len() - 1], "Assets/uno-overalls.png");
}

#[test]
fn scale_candidates_at_200_tries_scale_200_file_then_folder() {
    let list = candidates("ms-appx:///Assets/logo.png", 2.0);
    assert_eq!(list[0], "Assets/logo.scale-200.png");
    assert_eq!(list[1], "Assets/scale-200/logo.png");
    assert_eq!(list[list.len() - 1], "Assets/logo.png");
}

#[test]
fn scale_candidates_at_100_tries_scale_100_then_larger_fallback_then_unqualified() {
    let list = candidates("ms-appx:///Assets/logo.png", 1.0);
    assert_eq!(list[0], "Assets/logo.scale-100.png");
    assert_eq!(list[1], "Assets/scale-100/logo.png");
    // Non-matching fallback probes larger known scales first (Uno FindApplicableScale(false)).
    assert_eq!(list[2], "Assets/logo.scale-500.png");
    assert_eq!(list[list.len() - 1], "Assets/logo.png");
}

// ---- scale selection through BitmapImage and the package loader ----

fn load(uri: &str, scale: f64) -> (uno_base::Strong<uno_props::DependencyObject>, Vec<String>) {
    support::install_skia_decoder();
    support::reset();
    set_display_scale(scale);
    support::auto_serve(None);
    let image = BitmapImage::create();
    support::attach_handlers(&image);
    BitmapImage::set_uri_source(&image, Some(Uri::parse(uri).expect("valid uri")));
    let paths = support::requests().into_iter().map(|(_, path)| path).collect();
    (image, paths)
}

#[test]
fn scale_150_prefers_scale_150_file() {
    let (image, paths) = load("ms-appx:///Assets/uno-overalls.png", 1.5);
    assert_eq!(paths, vec!["Assets/uno-overalls.scale-150.png"]);
    assert_eq!(support::opened(), 1, "ImageOpened fires once");
    assert_eq!(BitmapImage::pixel_width(&image), 48, "scale-150 fixture width");
    assert_eq!(BitmapImage::pixel_height(&image), 36, "scale-150 fixture height");
}

#[test]
fn scale_200_resolves_scale_200_folder() {
    let (image, paths) = load("ms-appx:///Assets/logo.png", 2.0);
    assert_eq!(
        paths,
        vec!["Assets/logo.scale-200.png", "Assets/scale-200/logo.png"]
    );
    assert_eq!(support::opened(), 1, "ImageOpened fires once");
    assert_eq!(BitmapImage::pixel_width(&image), 16, "scale-200 fixture width");
    assert_eq!(BitmapImage::pixel_height(&image), 16, "scale-200 fixture height");
}

#[test]
fn scale_100_requests_unqualified_file() {
    // A path with no qualified variants anywhere: at 100% every probe misses and the unqualified
    // file is the candidate that loads.
    let (image, paths) = load("ms-appx:///Assets/scale-200/logo.png", 1.0);
    assert_eq!(
        paths.last().map(String::as_str),
        Some("Assets/scale-200/logo.png"),
        "unqualified path is the last candidate"
    );
    assert_eq!(support::opened(), 1, "ImageOpened fires once");
    assert_eq!(BitmapImage::pixel_width(&image), 16, "unqualified fixture width");
    assert_eq!(BitmapImage::pixel_height(&image), 16, "unqualified fixture height");
}

#[test]
fn scale_150_falls_back_to_next_larger_known_scale() {
    // logo.png has only a scale-200 folder: at 150% Uno's non-matching fallback picks 200%.
    let (image, paths) = load("ms-appx:///Assets/logo.png", 1.5);
    assert_eq!(
        paths.last().map(String::as_str),
        Some("Assets/scale-200/logo.png"),
        "next larger known scale is the fallback"
    );
    assert_eq!(support::opened(), 1, "ImageOpened fires once");
    assert_eq!(BitmapImage::pixel_width(&image), 16, "scale-200 fixture width");
}
