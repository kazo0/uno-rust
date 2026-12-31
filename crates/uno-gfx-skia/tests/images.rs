//! Image decoding (PNG/JPEG/WebP/GIF), the PNG encode round-trip, the decompression-bomb cap and
//! image drawing ops through the Skia C API (LAYT-09, REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IImageEncoderDecoder.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ImageFrames.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaImageDecoder.cs

use std::sync::Arc;

use uno_gfx::{
    check_image_caps, DrawingFactory, EdgeExtend, FrameDecoder, FrameRule, GfxError, Image,
    ImageFrames, ImageSampling, RectF, MAX_IMAGE_PIXELS,
};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_skia_sys as sys;

#[path = "../../uno-imaging/tests/support/animated_files.rs"]
mod animated_files;

const JPG: &[u8] = include_bytes!("../../../tests/assets/images/uno-overalls.jpg");
const WEBP: &[u8] = include_bytes!("../../../tests/assets/images/uno-overalls.webp");
const GIF: &[u8] = include_bytes!("../../../tests/assets/images/uno-overalls.gif");
const ANIMATED_GIF: &[u8] = include_bytes!("../../../tests/assets/images/animated.gif");
const INVALID_JPG: &[u8] = include_bytes!("../../../tests/assets/images/InvalidImage.jpg");

fn factory() -> SkiaDrawingFactory {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    SkiaDrawingFactory::load(&path).expect("libSkiaSharp loads")
}

fn pixel(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * width + x) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}

/// The header size `sk_codec_get_info` reports for `bytes`, queried directly through the C API.
fn sk_codec_info_size(bytes: &[u8]) -> (u32, u32) {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp");
    let sk = sys::load(&path).expect("libSkiaSharp loads");
    // SAFETY: data/codec handles are created and released in this block.
    unsafe {
        let data = sk.sk_data_new_with_copy(bytes.as_ptr().cast(), bytes.len());
        assert!(!data.is_null());
        let codec = sk.sk_codec_new_from_data(data);
        assert!(!codec.is_null(), "fixture decodes");
        let mut info: sys::sk_imageinfo_t = std::mem::zeroed();
        sk.sk_codec_get_info(codec, &mut info);
        sk.sk_codec_destroy(codec);
        sk.sk_data_unref(data);
        (info.width as u32, info.height as u32)
    }
}

fn assert_decodes_with_header_size(bytes: &[u8]) {
    let decoder = factory().create_image_decoder();
    let frames = decoder.decode(bytes).expect("fixture decodes");
    assert_eq!(frames.len(), 1, "still image has one frame");
    let (expected_w, expected_h) = sk_codec_info_size(bytes);
    let frame = frames.first_picture().expect("first picture");
    assert_eq!(frame.width(), expected_w, "width equals sk_codec_get_info");
    assert_eq!(frame.height(), expected_h, "height equals sk_codec_get_info");
    let mut pixels = vec![0u8; (expected_w * expected_h * 4) as usize];
    frame.copy_pixels(&mut pixels);
    assert_eq!(pixels.len(), (expected_w * expected_h * 4) as usize);
    assert!(pixels.iter().any(|&b| b != 0), "decoded pixels are not all zero");
}

#[test]
fn jpeg_decodes_to_sk_codec_info_size() {
    assert_decodes_with_header_size(JPG);
}

#[test]
fn webp_decodes_to_sk_codec_info_size() {
    assert_decodes_with_header_size(WEBP);
}

#[test]
fn gif_decodes_to_sk_codec_info_size() {
    assert_decodes_with_header_size(GIF);
}

#[test]
fn png_roundtrip_matches_pixels() {
    let factory = factory();
    let mut target = factory.create_software_target(4, 4).expect("target");
    {
        let session = target.session();
        session.draw_rect_color(&rect(0.0, 0.0, 2.0, 2.0), 0xFFFF_0000);
        session.draw_rect_color(&rect(2.0, 0.0, 2.0, 2.0), 0xFF00_FF00);
        session.draw_rect_color(&rect(0.0, 2.0, 2.0, 2.0), 0xFF00_00FF);
        session.draw_rect_color(&rect(2.0, 2.0, 2.0, 2.0), 0xFFFF_FFFF);
    }
    let png = target.encode_png().expect("target encodes to PNG");

    let decoder = factory.create_image_decoder();
    let frames = decoder.decode(&png).expect("encoded PNG decodes");
    assert_eq!(frames.len(), 1);
    let frame = frames.first_picture().expect("first picture");
    assert_eq!((frame.width(), frame.height()), (4, 4));
    let mut pixels = vec![0u8; 4 * 4 * 4];
    frame.copy_pixels(&mut pixels);

    // Decoded pixels are BGRA8888 premultiplied (Uno IImage.CopyPixels); the colours are opaque, so
    // each quadrant compares as [B, G, R, A].
    assert_eq!(pixel(&pixels, 4, 0, 0), [0, 0, 255, 255], "top-left red");
    assert_eq!(pixel(&pixels, 4, 3, 0), [0, 255, 0, 255], "top-right green");
    assert_eq!(pixel(&pixels, 4, 0, 3), [255, 0, 0, 255], "bottom-left blue");
    assert_eq!(pixel(&pixels, 4, 3, 3), [255, 255, 255, 255], "bottom-right white");
}

#[test]
fn animated_frames_decode_with_sk_codec_durations() {
    let decoder = factory().create_image_decoder();
    let frames = decoder.decode(ANIMATED_GIF).expect("animated.gif decodes");
    assert!(frames.len() > 1, "animated.gif has multiple frames");
    assert_eq!(frames.durations_ms().len(), frames.len());

    // Compare durations against what sk_codec reports per frame (Uno clamps zero durations to 100 ms).
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp");
    let sk = sys::load(&path).expect("libSkiaSharp loads");
    let reported: Vec<u32> = unsafe {
        let data = sk.sk_data_new_with_copy(ANIMATED_GIF.as_ptr().cast(), ANIMATED_GIF.len());
        let codec = sk.sk_codec_new_from_data(data);
        let count = sk.sk_codec_get_frame_count(codec) as usize;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let mut info: sys::sk_codec_frameinfo_t = std::mem::zeroed();
            let ok = sk.sk_codec_get_frame_info_for_index(codec, i as i32, &mut info);
            assert!(ok, "frame info {i}");
            out.push(if info.fDuration > 0 {
                info.fDuration as u32
            } else {
                100
            });
        }
        sk.sk_codec_destroy(codec);
        sk.sk_data_unref(data);
        out
    };
    assert_eq!(frames.durations_ms(), reported.as_slice());
}

/// Frames 1 to 32 of animated.gif each need the one before. A call without a usable base is refused:
/// Skia would decode all earlier frames inside this one call, and nobody would see it.
#[test]
fn one_frame_is_decoded_onto_its_base_only() {
    let factory = factory();
    let frames = factory.create_image_decoder().decode(ANIMATED_GIF).expect("animated.gif decodes");
    assert_eq!(frames.len(), 33);
    let mut pictures: Vec<Arc<dyn Image>> = vec![frames.decode_frame(0, None).expect("frame 0")];
    for index in 1..33 {
        let rule = FrameRule { required: Some(index - 1), restore_previous: false };
        assert_eq!(frames.rule(index), Some(rule), "frame {index}");
        let base = pictures[index as usize - 1].as_ref();
        pictures.push(frames.decode_frame(index, Some((index - 1, base))).expect("a frame on its base"));
    }

    let decode = |index: u32, base: Option<u32>| {
        let base = base.map(|base| (base, pictures[base as usize].as_ref()));
        let expected = pictures.get(index as usize).map(|picture| picture.read_pixels());
        frames.decode_frame(index, base).map(|picture| Some(picture.read_pixels()) == expected)
    };
    assert_eq!(decode(5, Some(4)), Ok(true));
    assert_eq!(decode(0, Some(4)), Ok(true), "frame 0 ignores a base");
    assert_eq!(decode(5, None), Err(GfxError::Decode), "no base");
    assert_eq!(decode(5, Some(3)), Err(GfxError::Decode), "older than the needed frame");
    assert_eq!(decode(5, Some(5)), Err(GfxError::Decode), "the frame itself");
    assert_eq!(decode(5, Some(6)), Err(GfxError::Decode), "a later frame");
    assert_eq!(decode(33, None), Err(GfxError::Decode), "past the last frame");
    assert_eq!(decode(33, Some(32)), Err(GfxError::Decode), "past the last frame");
    assert_eq!(decode(u32::MAX, None), Err(GfxError::Decode), "past the last frame");
    assert_eq!(frames.rule(33), None);

    let (_, small) = nine_slice_source();
    let small = small.first_picture().expect("a still picture");
    assert_eq!(
        frames.decode_frame(5, Some((4, small.as_ref()))).err(),
        Some(GfxError::Decode),
        "another size"
    );
}

/// Frames 3 to 5 of the file are "restore previous" and stand on frame 2, and so does frame 6.
#[test]
fn a_restore_previous_frame_is_no_base() {
    let bytes = animated_files::gif_with_rows_of_restore_previous();
    let frames = factory().create_image_decoder().decode(&bytes).expect("the GIF decodes");
    assert_eq!(frames.rule(5), Some(FrameRule { required: Some(2), restore_previous: true }));
    assert_eq!(frames.rule(6), Some(FrameRule { required: Some(2), restore_previous: false }));
    let second = frames.decode_frame(2, None).expect("frame 2");
    let fifth = frames.decode_frame(5, Some((2, second.as_ref()))).expect("frame 5");
    assert!(frames.decode_frame(6, Some((2, second.as_ref()))).is_ok());
    assert_eq!(frames.decode_frame(6, Some((5, fifth.as_ref()))).err(), Some(GfxError::Decode));
}

/// An animated image holds frame 0 from the load until somebody takes it; then it is decoded again for
/// each caller. A still image keeps its picture.
#[test]
fn the_first_picture_is_held_until_it_is_taken() {
    let frames = factory().create_image_decoder().decode(ANIMATED_GIF).expect("animated.gif decodes");
    let first = frames.first_picture().expect("frame 0");
    let pixels = first.read_pixels();
    assert!(Arc::ptr_eq(&first, &frames.first_picture().expect("frame 0")));
    assert!(Arc::ptr_eq(&first, &frames.take_first_picture().expect("frame 0")));
    assert_eq!(Arc::strong_count(&first), 1, "the image does not hold it any longer");
    for again in [frames.first_picture(), frames.take_first_picture()] {
        let again = again.expect("frame 0 again");
        assert!(!Arc::ptr_eq(&first, &again) && again.read_pixels() == pixels);
        assert_eq!(Arc::strong_count(&again), 1, "nor the one that was decoded again");
    }

    let (_, still) = nine_slice_source();
    let picture = still.take_first_picture().expect("a still picture");
    assert!(Arc::ptr_eq(&picture, &still.take_first_picture().expect("a still picture")));
}

/// The rules come from a file: a frame that needs itself, a later frame or one that is taken away
/// again would never end or have no base.
#[test]
fn an_animated_image_refuses_rules_that_cannot_be_followed() {
    struct NoFrames;
    impl FrameDecoder for NoFrames {
        fn decode_frame(&self, _: u32, _: Option<(u32, &dyn Image)>) -> Result<Arc<dyn Image>, GfxError> {
            Err(GfxError::Decode)
        }
    }
    let (_, still) = nine_slice_source();
    let picture = still.first_picture().expect("a still picture");
    let with_rules = |rules: &[(Option<u32>, bool)]| {
        let rules = rules
            .iter()
            .map(|&(required, restore_previous)| FrameRule { required, restore_previous })
            .collect();
        ImageFrames::animated(picture.clone(), vec![100; 3], None, rules, Box::new(NoFrames)).map(|frames| frames.len())
    };
    assert_eq!(with_rules(&[(None, false), (Some(0), true), (Some(0), false)]), Ok(3));
    let refused = Err(GfxError::Decode);
    assert_eq!(with_rules(&[(Some(0), false), (None, false), (None, false)]), refused, "itself");
    assert_eq!(with_rules(&[(None, false), (Some(2), false), (None, false)]), refused, "a later one");
    assert_eq!(with_rules(&[(None, false), (None, true), (Some(1), false)]), refused, "restore previous");
    assert_eq!(with_rules(&[(None, false), (None, false)]), refused, "too few rules");
    assert_eq!(with_rules(&[(None, false); 4]), refused, "too many rules");
}

#[test]
fn invalid_image_returns_decode_error() {
    let decoder = factory().create_image_decoder();
    assert!(matches!(decoder.decode(INVALID_JPG), Err(GfxError::Decode)));
    assert_eq!(decoder.decode_header(INVALID_JPG), Err(GfxError::Decode));
    // Edge-probe assumption (LAYT-09): zero-byte input is Decode, never a panic.
    assert!(matches!(decoder.decode(&[]), Err(GfxError::Decode)));
}

#[test]
fn too_large_header_is_rejected_before_allocation() {
    assert_eq!(MAX_IMAGE_PIXELS, 64 * 1024 * 1024);
    assert_eq!(check_image_caps(70_000, 70_000, false), Err(GfxError::TooLarge));
    assert_eq!(check_image_caps(8192, 8192, false), Ok(()));
    assert_eq!(check_image_caps(8192, 8193, false), Err(GfxError::TooLarge));
    assert_eq!(check_image_caps(u32::MAX, u32::MAX, false), Err(GfxError::TooLarge), "no overflow");
    assert_eq!(check_image_caps(4096, 4096, true), Ok(()));
    assert_eq!(check_image_caps(4096, 4097, true), Err(GfxError::TooLarge));
    assert_eq!(check_image_caps(0, 16, false), Err(GfxError::Decode));
    assert_eq!(check_image_caps(16, 0, false), Err(GfxError::Decode));

    // A synthetic image header claiming a 30000x30000 screen (900 Mpx, over MAX_IMAGE_PIXELS) is
    // rejected by decode_header from the header alone, before any pixel allocation (T-03-09).
    let decoder = factory().create_image_decoder();
    let header = synthetic_gif_header(30_000, 30_000, 1);
    assert_eq!(decoder.decode_header(&header), Err(GfxError::TooLarge));
}

/// LAYT-14: an animated image has no limit on its length, as in WinUI, nor on all its frames together.
/// The limit is for one picture.
#[test]
fn a_long_animation_is_accepted() {
    let decoder = factory().create_image_decoder();
    for (width, height, frames) in [(16, 16, 2_000), (1024, 1024, 129), (800, 600, 2_000)] {
        let file = synthetic_gif_header(width, height, frames);
        assert_eq!(decoder.decode_header(&file), Ok((width.into(), height.into(), frames as u32)));
        let decoded = decoder.decode(&file).unwrap_or_else(|error| panic!("{width} x {height}, {frames}: {error}"));
        assert_eq!(decoded.len(), frames);
    }
}

/// A playing image needs several pictures at a time, so the limit for one of them is lower than for a
/// still image. It does not depend on the number of frames.
#[test]
fn a_picture_of_an_animation_has_a_lower_limit() {
    let decoder = factory().create_image_decoder();
    for frames in [2, 2_000] {
        let at_the_limit = synthetic_gif_header(4096, 4096, frames);
        assert_eq!(decoder.decode_header(&at_the_limit), Ok((4096, 4096, frames as u32)));
        let above = synthetic_gif_header(4096, 4097, frames);
        assert_eq!(decoder.decode_header(&above), Err(GfxError::TooLarge), "{frames} frames");
        assert_eq!(decoder.decode(&above).err(), Some(GfxError::TooLarge), "{frames} frames");
    }
    let still = synthetic_gif_header(8192, 8192, 1);
    assert_eq!(decoder.decode_header(&still), Ok((8192, 8192, 1)));
}

/// A minimal GIF89a header claiming a `width` x `height` logical screen with `frames` 1x1 frame
/// descriptors and no real pixel data — enough for sk_codec to read the header.
fn synthetic_gif_header(width: u16, height: u16, frames: usize) -> Vec<u8> {
    let mut gif = Vec::new();
    gif.extend_from_slice(b"GIF89a");
    gif.extend_from_slice(&width.to_le_bytes());
    gif.extend_from_slice(&height.to_le_bytes());
    gif.extend_from_slice(&[0x00, 0x00, 0x00]); // no global colour table, bg 0, aspect 0
    for _ in 0..frames {
        // Image descriptor: 1x1 frame at (0,0), no local colour table.
        gif.push(0x2C);
        gif.extend_from_slice(&[0, 0, 0, 0]);
        gif.extend_from_slice(&1u16.to_le_bytes());
        gif.extend_from_slice(&1u16.to_le_bytes());
        gif.push(0x00);
        // LZW min code size 2, one sub-block of 2 bytes, block terminator.
        gif.extend_from_slice(&[0x02, 0x02, 0x44, 0x01, 0x00]);
    }
    gif.push(0x3B); // trailer
    gif
}

/// Builds a 24x24 source image: 8 px purple border around an 8x8 yellow centre.
fn nine_slice_source() -> (SkiaDrawingFactory, uno_gfx::ImageFrames) {
    let factory = factory();
    let mut source = factory.create_software_target(24, 24).expect("source target");
    {
        let session = source.session();
        session.draw_rect_color(&rect(0.0, 0.0, 24.0, 24.0), 0xFF5C_2D91);
        session.draw_rect_color(&rect(8.0, 8.0, 8.0, 8.0), 0xFFFF_B900);
    }
    let png = source.encode_png().expect("source encodes");
    let frames = factory
        .create_image_decoder()
        .decode(&png)
        .expect("source decodes");
    (factory, frames)
}

#[test]
fn nine_slice_hollow_leaves_center_transparent() {
    let (factory, frames) = nine_slice_source();
    let image = frames.first_picture().expect("first picture");
    let image = image.as_ref();
    let center = rect(8.0, 8.0, 8.0, 8.0);
    let dst = rect(0.0, 0.0, 24.0, 24.0);

    // Uno clips the center slice rect (image pixels) in canvas space (Phase 1 Uno-as-written finding,
    // SCENE.md cells 11/40/30); with a 1:1 destination at the origin the center slice and destination
    // centre coincide, so the hollow leaves the centre transparent.
    let mut target = factory.create_software_target(24, 24).expect("target");
    target
        .session()
        .draw_image_nine_slice(image, center, dst, true);
    let pixels = target.read_pixels();
    assert_eq!(pixel(&pixels, 24, 12, 12), [0, 0, 0, 0], "hollow centre is transparent");
    assert_ne!(pixel(&pixels, 24, 2, 2)[3], 0, "border is drawn");
    assert_ne!(pixel(&pixels, 24, 21, 21)[3], 0, "border is drawn");

    let mut solid = factory.create_software_target(24, 24).expect("target");
    solid
        .session()
        .draw_image_nine_slice(image, center, dst, false);
    let solid_pixels = solid.read_pixels();
    let center_pixel = pixel(&solid_pixels, 24, 12, 12);
    assert_ne!(center_pixel, [0, 0, 0, 0], "non-hollow draws the centre slice");
    assert_eq!(center_pixel, [0xFF, 0xB9, 0x00, 255], "centre is the yellow source colour");
}

#[test]
fn draw_image_and_tiled_blit_pixels() {
    let (factory, frames) = nine_slice_source();
    let image = frames.first_picture().expect("first picture");
    let image = image.as_ref();

    let mut target = factory.create_software_target(48, 24).expect("target");
    {
        let session = target.session();
        session.draw_image(
            image,
            rect(0.0, 0.0, 24.0, 24.0),
            rect(0.0, 0.0, 24.0, 24.0),
            ImageSampling::Nearest,
            1.0,
        );
        session.draw_image_tiled(
            image,
            rect(24.0, 0.0, 24.0, 24.0),
            EdgeExtend::Wrap,
            EdgeExtend::Wrap,
            1.0,
        );
    }
    let pixels = target.read_pixels();
    // The software target reads back RGBA8 unpremultiplied: source purple 0xFF5C2D91 is [5C, 2D, 91].
    assert_eq!(pixel(&pixels, 48, 2, 2), [0x5C, 0x2D, 0x91, 255], "drawn source border");
    assert_eq!(pixel(&pixels, 48, 12, 12), [0xFF, 0xB9, 0x00, 255], "drawn source centre");
    assert_eq!(pixel(&pixels, 48, 26, 2), [0x5C, 0x2D, 0x91, 255], "tiled source border");
    assert_eq!(pixel(&pixels, 48, 36, 12), [0xFF, 0xB9, 0x00, 255], "tiled source centre");
}
