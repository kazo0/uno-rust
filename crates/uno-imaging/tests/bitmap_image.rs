//! `BitmapImage` loading through the host loader and the Skia decode seam (LAYT-09).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.UnitTests/BitmapImageTests/Given_BitmapImage.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Imaging/Given_BitmapImage.cs

mod support;

use uno_imaging::BitmapImage;
use uno_types::Uri;

#[test]
fn ms_appx_png_opens() {
    support::install_skia_decoder();
    support::reset();
    support::auto_serve(None);
    let image = BitmapImage::create();
    support::attach_handlers(&image);

    BitmapImage::set_uri_source(
        &image,
        Some(Uri::parse("ms-appx:///Assets/uno-overalls.png").expect("valid uri")),
    );

    let requests = support::requests();
    assert!(!requests.is_empty(), "the loader was asked for candidates");
    assert_eq!(requests[0].1, "Assets/uno-overalls.scale-100.png", "first scale probe");
    // At 100% the matching scale-100 probe misses, then Uno's non-matching fallback finds the
    // 150% asset (FindApplicableScale(false) probes larger known scales largest-first).
    assert_eq!(
        requests.last().map(|(_, path)| path.as_str()),
        Some("Assets/uno-overalls.scale-150.png"),
        "the fallback picks the first qualified asset that exists"
    );

    assert_eq!(support::opened(), 1, "ImageOpened fires once");
    assert!(support::failed().is_empty(), "no ImageFailed");
    assert_eq!(BitmapImage::pixel_width(&image), 48, "PixelWidth from the decoded scale-150 PNG");
    assert_eq!(BitmapImage::pixel_height(&image), 36, "PixelHeight from the decoded scale-150 PNG");
    assert!(BitmapImage::image_frames(&image).is_some(), "decoded frames are held");
}

#[test]
fn ms_appx_missing_file_raises_image_failed() {
    support::install_skia_decoder();
    support::reset();
    support::auto_serve(None);
    let image = BitmapImage::create();
    support::attach_handlers(&image);

    BitmapImage::set_uri_source(
        &image,
        Some(Uri::parse("ms-appx:///Assets/missing.png").expect("valid uri")),
    );

    let requests = support::requests();
    assert!(!requests.is_empty(), "candidates were tried");
    assert_eq!(
        requests.last().map(|(_, path)| path.as_str()),
        Some("Assets/missing.png"),
        "the unqualified path is the final candidate"
    );

    assert_eq!(support::opened(), 0, "ImageOpened does not fire");
    let failed = support::failed();
    assert_eq!(failed.len(), 1, "ImageFailed fires once");
    assert!(failed[0].contains("not found"), "message names the failure: {failed:?}");
    assert_eq!(BitmapImage::pixel_width(&image), 0, "no pixel size on failure");
}
