//! `BitmapImage` loading through the host loader and the Skia decode seam (LAYT-09).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.UnitTests/BitmapImageTests/Given_BitmapImage.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Imaging/Given_BitmapImage.cs

mod support;

use uno_imaging::{BitmapImage, LoadError, complete_load};
use uno_types::Uri;

#[test]
fn ms_appx_png_opens() {
    support::install_skia_decoder();
    support::reset();
    let image = BitmapImage::create();
    support::attach_handlers(&image);

    BitmapImage::set_uri_source(
        &image,
        Some(Uri::parse("ms-appx:///Assets/uno-overalls.png").expect("valid uri")),
    );

    let requests = support::requests();
    assert_eq!(requests.len(), 1, "one load request for the unqualified asset");
    let (request_id, path) = requests[0].clone();
    assert_eq!(path, "Assets/uno-overalls.png");
    assert_eq!(support::opened(), 0, "ImageOpened waits for completion");

    let bytes = std::fs::read(support::package_root().join("Assets/uno-overalls.png"))
        .expect("fixture exists");
    assert!(complete_load(request_id, Ok(bytes.into())), "request is pending");

    assert_eq!(support::opened(), 1, "ImageOpened fires once");
    assert!(support::failed().is_empty(), "no ImageFailed");
    assert_eq!(BitmapImage::pixel_width(&image), 32, "PixelWidth from the decoded PNG");
    assert_eq!(BitmapImage::pixel_height(&image), 24, "PixelHeight from the decoded PNG");
    assert!(BitmapImage::image_frames(&image).is_some(), "decoded frames are held");
}

#[test]
fn ms_appx_missing_file_raises_image_failed() {
    support::install_skia_decoder();
    support::reset();
    let image = BitmapImage::create();
    support::attach_handlers(&image);

    BitmapImage::set_uri_source(
        &image,
        Some(Uri::parse("ms-appx:///Assets/missing.png").expect("valid uri")),
    );

    let requests = support::requests();
    assert_eq!(requests.len(), 1, "one load request");
    let (request_id, path) = requests[0].clone();
    assert_eq!(path, "Assets/missing.png");

    assert!(complete_load(request_id, Err(LoadError::NotFound)), "request is pending");

    assert_eq!(support::opened(), 0, "ImageOpened does not fire");
    let failed = support::failed();
    assert_eq!(failed.len(), 1, "ImageFailed fires once");
    assert!(failed[0].contains("not found"), "message names the failure: {failed:?}");
    assert_eq!(BitmapImage::pixel_width(&image), 0, "no pixel size on failure");
}
