//! `BitmapImage` loading through the host loader and the Skia decode seam (LAYT-09).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.UnitTests/BitmapImageTests/Given_BitmapImage.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Imaging/Given_BitmapImage.cs

#[path = "support/animated_files.rs"]
mod animated_files;
mod support;

use animated_files::{DISPOSE_NONE, GifFrame, Random};
use uno_imaging::{AnimatedFrames, BitmapImage, FrameClock, ImageSource, set_enable_bitmap_image_cache};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BITMAPIMAGE_DECODEPIXELTYPE, PROP_BITMAPIMAGE_DECODEPIXELWIDTH,
};
use uno_props::Value;
use uno_types::Uri;

const MS: u64 = 1_000_000;

fn open_from_images_dir(uri: &str) -> (uno_base::Strong<uno_props::DependencyObject>, String) {
    support::install_skia_decoder();
    support::reset();
    support::auto_serve(Some(support::images_root()));
    let image = BitmapImage::create();
    support::attach_handlers(&image);
    BitmapImage::set_uri_source(&image, Some(Uri::parse(uri).expect("valid uri")));
    (image, uri.trim_start_matches("ms-appx:///").to_string())
}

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

// ---- formats and failures (LAYT-09) ----

fn assert_opens_with_sk_codec_size(uri: &str) {
    let (image, relative) = open_from_images_dir(uri);
    let bytes = std::fs::read(support::images_root().join(&relative)).expect("fixture exists");
    let (width, height) = support::sk_codec_size(&bytes);
    assert_eq!(support::opened(), 1, "{uri}: ImageOpened fires once");
    assert!(support::failed().is_empty(), "{uri}: no ImageFailed");
    assert_eq!(BitmapImage::pixel_width(&image), width as i32, "{uri}: width");
    assert_eq!(BitmapImage::pixel_height(&image), height as i32, "{uri}: height");
}

#[test]
fn jpeg_opens_with_sk_codec_size() {
    assert_opens_with_sk_codec_size("ms-appx:///uno-overalls.jpg");
}

#[test]
fn webp_opens_with_sk_codec_size() {
    assert_opens_with_sk_codec_size("ms-appx:///uno-overalls.webp");
}

#[test]
fn gif_opens_with_sk_codec_size() {
    assert_opens_with_sk_codec_size("ms-appx:///uno-overalls.gif");
}

#[test]
fn invalid_image_raises_image_failed() {
    let (image, _) = open_from_images_dir("ms-appx:///InvalidImage.jpg");
    assert_eq!(support::opened(), 0, "ImageOpened does not fire");
    let failed = support::failed();
    assert_eq!(failed.len(), 1, "ImageFailed fires once");
    assert!(failed[0].contains("decod"), "decode error is reported: {failed:?}");
    assert_eq!(BitmapImage::pixel_width(&image), 0);
}

/// A minimal GIF89a header claiming a 30000x30000 screen (900 Mpx, over MAX_IMAGE_PIXELS).
fn synthetic_gif_header(width: u16, height: u16) -> Vec<u8> {
    let mut gif = Vec::new();
    gif.extend_from_slice(b"GIF89a");
    gif.extend_from_slice(&width.to_le_bytes());
    gif.extend_from_slice(&height.to_le_bytes());
    gif.extend_from_slice(&[0x00, 0x00, 0x00]);
    gif.push(0x2C);
    gif.extend_from_slice(&[0, 0, 0, 0]);
    gif.extend_from_slice(&1u16.to_le_bytes());
    gif.extend_from_slice(&1u16.to_le_bytes());
    gif.push(0x00);
    gif.extend_from_slice(&[0x02, 0x02, 0x44, 0x01, 0x00, 0x3B]);
    gif
}

#[test]
fn too_large_header_raises_image_failed_without_decoding() {
    support::install_skia_decoder();
    support::reset();
    support::serve_bytes("Assets/huge.gif", synthetic_gif_header(30_000, 30_000));
    let image = BitmapImage::create();
    support::attach_handlers(&image);
    BitmapImage::set_uri_source(
        &image,
        Some(Uri::parse("ms-appx:///Assets/huge.gif").expect("valid uri")),
    );
    assert_eq!(support::opened(), 0, "ImageOpened does not fire");
    let failed = support::failed();
    assert_eq!(failed.len(), 1, "ImageFailed fires once");
    assert!(failed[0].contains("caps"), "too-large header is reported: {failed:?}");
    assert_eq!(BitmapImage::pixel_width(&image), 0);
}

// ---- DecodePixelWidth/Height/Type sizing (Uno rules) ----

#[test]
fn decode_pixel_width_scales_height_by_aspect_ratio() {
    support::install_skia_decoder();
    support::reset();
    support::auto_serve(Some(support::images_root()));
    let image = BitmapImage::create();
    image
        .set_value(PropertyIndex(PROP_BITMAPIMAGE_DECODEPIXELWIDTH), Value::I32(100))
        .expect("DecodePixelWidth is writable");
    support::attach_handlers(&image);
    BitmapImage::set_uri_source(
        &image,
        Some(Uri::parse("ms-appx:///uno-overalls.jpg").expect("valid uri")),
    );

    let bytes = std::fs::read(support::images_root().join("uno-overalls.jpg")).expect("fixture");
    let (native_w, native_h) = support::sk_codec_size(&bytes);
    assert_eq!(support::opened(), 1, "ImageOpened fires once");
    assert_eq!(BitmapImage::pixel_width(&image), 100, "DecodePixelWidth sets PixelWidth");
    // Uno SkiaImageDecoder.ComputeTargetDimensions: integer truncation, minimum 1.
    let expected_h = ((i64::from(native_h) * 100) / i64::from(native_w)).max(1) as i32;
    assert_eq!(BitmapImage::pixel_height(&image), expected_h, "aspect-ratio height");
    let frames = BitmapImage::image_frames(&image).expect("frames held");
    let first = frames.first_picture().expect("first picture");
    assert_eq!(first.width(), 100, "decoded frame is scaled");
    assert_eq!(first.height(), expected_h as u32);
}

/// An animated image counts one picture and the file, however many frames it has. With `DecodePixelWidth`
/// it still holds the picture of the load at the size of the file (480 x 480), until somebody shows it.
/// So the larger one of the two pictures counts.
#[test]
fn an_animated_image_counts_one_picture_and_the_file() {
    let file = std::fs::read(support::images_root().join("animated.gif")).expect("fixture").len() as u64;
    support::install_skia_decoder();
    support::reset();
    support::auto_serve(Some(support::images_root()));
    for (decode_width, side, largest) in [(None, 480, 480), (Some(60), 60, 480), (Some(600), 600, 600)] {
        let image = BitmapImage::create();
        if let Some(width) = decode_width {
            image
                .set_value(PropertyIndex(PROP_BITMAPIMAGE_DECODEPIXELWIDTH), Value::I32(width))
                .expect("DecodePixelWidth is writable");
        }
        support::attach_handlers(&image);
        BitmapImage::set_uri_source(&image, Some(Uri::parse("ms-appx:///animated.gif").expect("valid uri")));
        assert_eq!((BitmapImage::pixel_width(&image), BitmapImage::pixel_height(&image)), (side, side));
        let data = BitmapImage::image_data(&image);
        let surface = data.surface().expect("a surface");
        assert_eq!(surface.size(), (side as u32, side as u32));
        let held = surface.frames().and_then(|frames| frames.first_picture().ok()).expect("the picture of the load");
        assert_eq!((held.width(), held.height()), (480, 480));
        assert_eq!(surface.decoded_byte_count(), largest * largest * 4 + file, "{side} pixels wide");
    }
}

/// How long the frames of a GIF with two frames of 1 x 1 pixel are shown.
fn shown_for(canvas: (u16, u16), decode_width: Option<i32>, delays: [u16; 2]) -> Vec<u64> {
    support::reset();
    let frame = |delay| GifFrame {
        rect: [0, 0, 1, 1],
        disposal: DISPOSE_NONE,
        delay,
        transparent: None,
        pixels: vec![1],
    };
    support::serve_bytes("Assets/canvas.gif", animated_files::gif(canvas.0, canvas.1, &delays.map(frame)));
    let image = BitmapImage::create();
    if let Some(width) = decode_width {
        image
            .set_value(PropertyIndex(PROP_BITMAPIMAGE_DECODEPIXELWIDTH), Value::I32(width))
            .expect("DecodePixelWidth is writable");
    }
    support::attach_handlers(&image);
    BitmapImage::set_uri_source(&image, Some(Uri::parse("ms-appx:///Assets/canvas.gif").expect("valid uri")));
    assert_eq!((support::opened(), support::failed().len()), (1, 0));
    let data = BitmapImage::image_data(&image);
    data.surface().and_then(|surface| surface.timing()).expect("a timing").durations_ns().to_vec()
}

/// A small file can have a huge canvas, and a small width can make a tall picture. Each change of the
/// frame then costs the time for all pixels, so the frames stay for 4 ns for each pixel of the larger
/// picture. The times of usual files stay as they are.
#[test]
fn a_frame_is_shown_for_4_ns_a_pixel_at_least() {
    support::install_skia_decoder();
    set_enable_bitmap_image_cache(false); // each case has the same URI
    let shown = |canvas, decode_width| shown_for(canvas, decode_width, [1, 2]);
    assert_eq!(shown((1_920, 1_080), None), [10 * MS, 20 * MS], "8.3 ms");
    assert_eq!(shown((1_920, 1_080), Some(960)), [10 * MS, 20 * MS], "the file is the larger one");
    assert_eq!(shown((4_096, 4_096), None), [67_108_864; 2]);
    assert_eq!(shown((4_096, 4_096), Some(100)), [67_108_864; 2], "the file is the larger one");
    assert_eq!(shown((1, 1_600), None), [10 * MS, 20 * MS]);
    assert_eq!(shown((1, 1_600), Some(100)), [64 * MS; 2], "drawn at 100 x 160000");
    assert_eq!(shown_for((4_096, 4_096), None, [7, 6]), [70 * MS, 67_108_864], "a longer frame keeps its time");
}

/// WR-04 regression: one decode dimension scaled by an extreme (untrusted) aspect ratio is held
/// to the decoder's caps and raises ImageFailed instead of allocating a multi-terabyte buffer.
#[test]
fn decode_pixel_width_with_extreme_aspect_ratio_raises_image_failed() {
    support::install_skia_decoder();
    support::reset();
    // A 1x30000 image: inside the native caps, but DecodePixelWidth=10000 scales the height to
    // 300 million pixels.
    support::serve_bytes("Assets/tall.gif", synthetic_gif_header(1, 30_000));
    let image = BitmapImage::create();
    image
        .set_value(PropertyIndex(PROP_BITMAPIMAGE_DECODEPIXELWIDTH), Value::I32(10_000))
        .expect("DecodePixelWidth is writable");
    support::attach_handlers(&image);
    BitmapImage::set_uri_source(
        &image,
        Some(Uri::parse("ms-appx:///Assets/tall.gif").expect("valid uri")),
    );
    assert_eq!(support::opened(), 0, "ImageOpened does not fire");
    let failed = support::failed();
    assert_eq!(failed.len(), 1, "ImageFailed fires once");
    assert!(failed[0].contains("caps"), "the scaled size is reported as too large: {failed:?}");
    assert_eq!(BitmapImage::pixel_width(&image), 0);
}

/// LAYT-14: the scaled size is limited for one picture too, not for all frames together. All 33 frames of
/// `animated.gif` together have more than 128 Mi pixels at a width of 2017, and 4096 x 4096 is the largest picture of an animation.
#[test]
fn decode_pixel_width_of_an_animated_image_is_limited_for_one_picture() {
    support::install_skia_decoder();
    for (side, opens) in [(2_017, true), (4_096, true), (4_097, false)] {
        support::reset();
        support::auto_serve(Some(support::images_root()));
        let image = BitmapImage::create();
        image
            .set_value(PropertyIndex(PROP_BITMAPIMAGE_DECODEPIXELWIDTH), Value::I32(side))
            .expect("DecodePixelWidth is writable");
        support::attach_handlers(&image);
        BitmapImage::set_uri_source(&image, Some(Uri::parse("ms-appx:///animated.gif").expect("valid uri")));
        let failed = support::failed();
        if opens {
            assert_eq!((support::opened(), failed.len()), (1, 0), "{side} pixels wide: {failed:?}");
            assert_eq!((BitmapImage::pixel_width(&image), BitmapImage::pixel_height(&image)), (side, side));
        } else {
            assert_eq!((support::opened(), failed.len()), (0, 1), "{side} pixels wide");
            assert!(failed[0].contains("caps"), "the scaled size is reported as too large: {failed:?}");
            assert_eq!(BitmapImage::pixel_width(&image), 0);
        }
    }
}

#[test]
fn decode_pixel_type_logical_scales_by_display_scale() {
    support::install_skia_decoder();
    support::reset();
    support::auto_serve(Some(support::images_root()));
    uno_imaging::set_display_scale(2.0);
    let image = BitmapImage::create();
    image
        .set_value(PropertyIndex(PROP_BITMAPIMAGE_DECODEPIXELTYPE), Value::Enum(1))
        .expect("DecodePixelType is writable");
    image
        .set_value(PropertyIndex(PROP_BITMAPIMAGE_DECODEPIXELWIDTH), Value::I32(100))
        .expect("DecodePixelWidth is writable");
    support::attach_handlers(&image);
    BitmapImage::set_uri_source(
        &image,
        Some(Uri::parse("ms-appx:///uno-overalls.jpg").expect("valid uri")),
    );

    let bytes = std::fs::read(support::images_root().join("uno-overalls.jpg")).expect("fixture");
    let (native_w, native_h) = support::sk_codec_size(&bytes);
    assert_eq!(support::opened(), 1, "ImageOpened fires once");
    // Logical 100 at scale 2.0 is 200 physical pixels; height follows the aspect ratio.
    assert_eq!(BitmapImage::pixel_width(&image), 200);
    let expected_h = ((i64::from(native_h) * 200) / i64::from(native_w)).max(1) as i32;
    assert_eq!(BitmapImage::pixel_height(&image), expected_h);
}

// ---- animated GIF frame stepping from host time (D-18) ----

#[test]
fn frame_at_steps_and_loops() {
    let frames = AnimatedFrames::new(&[100, 200, 300], None);
    assert_eq!(frames.frame_at(0), 0, "t=0 is frame 0");
    assert_eq!(frames.frame_at(99 * MS), 0);
    assert_eq!(frames.frame_at(100 * MS), 1);
    assert_eq!(frames.frame_at(299 * MS), 1);
    assert_eq!(frames.frame_at(300 * MS), 2, "sum of the first two durations is frame 2");
    assert_eq!(frames.frame_at(599 * MS), 2);
    assert_eq!(frames.frame_at(600 * MS), 0, "an infinite animation loops to frame 0");

    // Some(1) repeats once: two plays, then the last frame stays.
    let finite = AnimatedFrames::new(&[100, 100], Some(1));
    assert_eq!(finite.frame_at(0), 0);
    assert_eq!(finite.frame_at(100 * MS), 1);
    assert_eq!(finite.frame_at(200 * MS), 0);
    assert_eq!(finite.frame_at(300 * MS), 1);
    assert_eq!(finite.frame_at(400 * MS), 1, "stays on the last frame after the loops");
    assert_eq!(finite.frame_at(10_000 * MS), 1);

    // Some(0) plays once.
    let once = AnimatedFrames::new(&[100, 100], Some(0));
    assert_eq!(once.frame_at(100 * MS), 1);
    assert_eq!(once.frame_at(200 * MS), 1, "stays on the last frame after one play");
}

#[test]
fn frame_at_zero_duration_uses_100ms_minimum() {
    // Uno SkiaImageDecoder.cs:94 clamps zero-duration frames to 100 ms.
    let frames = AnimatedFrames::new(&[0, 100], None);
    assert_eq!(frames.durations_ns(), &[100 * MS, 100 * MS]);
    // Only those: WinUI shows a frame of 10 ms for 100 ms too (12.1-03-short-frames.md).
    assert_eq!(AnimatedFrames::new(&[10, 100], None).durations_ns(), &[10 * MS, 100 * MS]);
    assert_eq!(frames.frame_at(99 * MS), 0);
    assert_eq!(frames.frame_at(100 * MS), 1);
}

/// The host times at which `timing` changes its frame, over at most `plays` plays, and then the end of
/// the last frame.
fn changes(timing: &AnimatedFrames, start: u64, plays: u32) -> Vec<u64> {
    let plays = timing.loop_count().map_or(plays, |repeats| repeats + 1);
    let mut time = start;
    (0..plays)
        .flat_map(|_| timing.durations_ns())
        .map(|duration| {
            time += duration;
            time
        })
        .collect()
}

/// Without a pause of more than four frames the clock gives the frame of `frame_at` and the time until
/// the next change, at any times.
#[test]
fn frame_clock_gives_frame_at_without_a_long_pause() {
    for seed in 0..500 {
        let mut random = Random::new(seed);
        let count = 2 + random.below(9);
        let durations: Vec<u32> = (0..count).map(|_| random.below(300)).collect();
        let loop_count = random.below(4).checked_sub(1);
        let timing = AnimatedFrames::new(&durations, loop_count);
        let start = u64::from(random.below(1_000)) * MS;
        let changes = changes(&timing, start, 8);
        let mut clock = FrameClock::new(timing.clone(), start);
        let mut now = start;
        loop {
            let passed = changes.iter().filter(|&&change| change <= now).count();
            let left = changes.get(passed).map(|change| change - now);
            assert_eq!(
                clock.advance(now),
                (timing.frame_at(now - start) as u32, left),
                "seed {seed}, {durations:?}, {loop_count:?}, {now} ns after a start at {start} ns"
            );
            if left.is_none() || (loop_count.is_none() && passed + 5 >= changes.len()) {
                break;
            }
            // At most four changes further: any time, a change itself, or just before one.
            let missed = random.below(5) as usize;
            let last = changes.get(passed + missed).map_or(changes[changes.len() - 1] + MS, |change| change - 1);
            now = match random.below(3) {
                0 if missed > 0 => changes[(passed + missed - 1).min(changes.len() - 1)],
                1 => last,
                _ => now + (last - now) * u64::from(random.below(1_000)) / 1_000,
            };
        }
    }
}

/// Five missed changes: the next frame begins now, and all that follow move with it.
#[test]
fn frame_clock_goes_on_with_the_next_frame_after_a_long_pause() {
    let timing = AnimatedFrames::new(&[100, 200, 300], None);
    let mut clock = FrameClock::new(timing.clone(), 0);
    // The changes are at 100, 300, 600, 700 and 900 ms.
    assert_eq!(clock.clone().advance(899 * MS), (1, Some(MS)), "four changes are caught up");
    assert_eq!(clock.advance(900 * MS), (1, Some(200 * MS)), "five are not, that would be frame 2");
    assert_eq!(clock.advance(1_099 * MS), (1, Some(MS)), "it is shown for its whole time");
    assert_eq!(clock.advance(1_100 * MS), (2, Some(300 * MS)));
    // From the last frame it is the first one.
    assert_eq!(clock.advance(1_000_000 * MS), (0, Some(100 * MS)));
}

/// 3 plays of 3 frames are 8 changes; the clock is paused with some of them left, far past the end.
#[test]
fn frame_clock_ends_after_a_long_pause() {
    let timing = AnimatedFrames::new(&[100, 200, 300], Some(2));
    let changes = changes(&timing, 0, 3);
    for left in (0..=8).rev() {
        let mut clock = FrameClock::new(timing.clone(), 0);
        for &change in &changes[..8 - left] {
            clock.advance(change);
        }
        let mut now = 1_000_000 * MS;
        if left > 4 {
            for frame in 9 - left..9 {
                let duration = timing.durations_ns()[frame % 3];
                assert_eq!(clock.advance(now), ((frame % 3) as u32, Some(duration)), "{left} changes left");
                now += duration;
            }
        }
        assert_eq!(clock.advance(now), (2, None), "{left} changes left");
        assert_eq!(clock.advance(u64::MAX), (2, None), "it stays");
    }
}

#[test]
fn frame_clock_does_not_overflow() {
    let durations = vec![u32::MAX; 5_000];
    let longest = u64::from(u32::MAX) * MS;
    for loop_count in [None, Some(0), Some(u32::MAX)] {
        let timing = AnimatedFrames::new(&durations, loop_count);
        // Together the 5,000 frames last longer than the clock can count.
        let mut clock = FrameClock::new(timing.clone(), 0);
        for step in 1..4_000u64 {
            assert_eq!(clock.advance(step * longest), (step as u32, Some(longest)));
        }
        let start = u64::MAX - 3 * longest;
        let mut clock = FrameClock::new(timing, start);
        assert_eq!(clock.advance(start + longest), (1, Some(longest)));
        assert_eq!(clock.advance(u64::MAX - 1), (2, Some(1)));
        assert_eq!(clock.advance(u64::MAX), (3, Some(0)));
    }
}

#[test]
fn frame_at_animated_gif_matches_decoded_durations() {
    let bytes = std::fs::read(support::images_root().join("animated.gif")).expect("fixture");
    let decoded = support::decoded_frames(&bytes);
    let durations = decoded.durations_ms().to_vec();
    assert!(durations.len() >= 3, "animated.gif has at least three frames");
    let frames = AnimatedFrames::from_image_frames(&decoded);
    assert_eq!(frames.frame_at(0), 0);
    let first_two = (u64::from(durations[0]) + u64::from(durations[1])) * MS;
    assert_eq!(frames.frame_at(first_two), 2);
    let total: u64 = durations.iter().map(|&d| u64::from(d)).sum::<u64>() * MS;
    match decoded.loop_count() {
        None => assert_eq!(frames.frame_at(total), 0, "infinite loop wraps to frame 0"),
        Some(0) => assert_eq!(
            frames.frame_at(total),
            durations.len() - 1,
            "a single play holds the last frame"
        ),
        Some(repeats) => {
            assert_eq!(frames.frame_at(total), 0, "loops back to frame 0");
            let all_plays = total * (u64::from(repeats) + 1);
            assert_eq!(
                frames.frame_at(all_plays),
                durations.len() - 1,
                "holds the last frame once the loop count is exhausted"
            );
        }
    }
}

// ---- ported Uno UnitTests Given_BitmapImage (2644c82a6f) ----

const URI_ROWS: [(&str, &str); 9] = [
    ("http://example.com/image.png", "http://example.com/image.png"),
    ("ms-appx:///image.png", "ms-appx:///image.png"),
    ("ms-appx:///image.png", "image.png"),
    ("ms-appx:///folder/image.png", "folder/image.png"),
    ("ms-appx:///folder/image.png", "folder\\image.png"),
    ("ms-appx:///folder/folder2/image.png", "folder/folder2/image.png"),
    ("ms-appx:///folder/folder2/image.png", "folder\\folder2\\image.png"),
    ("ms-appx:///image.png", "/image.png"),
    ("ms-appx:///folder/image.png", "/folder/image.png"),
];

/// `Given_BitmapImage.When_Uri`: `new BitmapImage(new Uri(uri, UriKind.RelativeOrAbsolute))`
/// normalizes the source URI.
#[test]
fn when_uri() {
    support::reset();
    uno_imaging::uninstall_asset_loader();
    for (expected, uri) in URI_ROWS {
        let image = BitmapImage::create();
        BitmapImage::set_uri_source_from_string(&image, Some(uri));
        assert_eq!(
            BitmapImage::absolute_uri(&image).as_deref(),
            Some(expected),
            "uri {uri:?}"
        );
    }
}

/// `Given_BitmapImage.When_UriString`: `new BitmapImage(ImageSource.TryCreateUriFromString(uri))`.
#[test]
fn when_uri_string() {
    support::reset();
    uno_imaging::uninstall_asset_loader();
    for (expected, uri) in URI_ROWS {
        let image = BitmapImage::create();
        let parsed = ImageSource::try_create_uri_from_string(uri);
        BitmapImage::set_uri_source(&image, parsed);
        assert_eq!(
            BitmapImage::absolute_uri(&image).as_deref(),
            Some(expected),
            "uri {uri:?}"
        );
    }
}
