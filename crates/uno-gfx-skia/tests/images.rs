//! Image decoding (PNG/JPEG/WebP/GIF), the PNG encode round-trip, the decompression-bomb cap and
//! image drawing ops through the Skia C API (LAYT-09, REND-02).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IImageEncoderDecoder.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ImageFrames.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaImageDecoder.cs

use uno_gfx::{
    check_image_caps, DrawingFactory, EdgeExtend, GfxError, ImageEncoderDecoder, ImageSampling,
    RectF, MAX_GIF_FRAMES, MAX_IMAGE_PIXELS,
};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_skia_sys as sys;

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
    assert_eq!(frames.frames().len(), 1, "still image has one frame");
    let (expected_w, expected_h) = sk_codec_info_size(bytes);
    let frame = &frames.frames()[0];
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
    assert_eq!(frames.frames().len(), 1);
    let frame = &frames.frames()[0];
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
fn animated_gif_decodes_multiple_frames_with_durations() {
    let decoder = factory().create_image_decoder();
    let frames = decoder.decode(ANIMATED_GIF).expect("animated.gif decodes");
    assert!(frames.frames().len() > 1, "animated.gif has multiple frames");
    assert_eq!(frames.durations_ms().len(), frames.frames().len());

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

#[test]
fn invalid_image_returns_decode_error() {
    let decoder = factory().create_image_decoder();
    assert_eq!(decoder.decode(INVALID_JPG), Err(GfxError::Decode));
    assert_eq!(decoder.decode_header(INVALID_JPG), Err(GfxError::Decode));
    // Edge-probe assumption (LAYT-09): zero-byte input is Decode, never a panic.
    assert_eq!(decoder.decode(&[]), Err(GfxError::Decode));
}

#[test]
fn too_large_header_is_rejected_before_allocation() {
    assert_eq!(MAX_IMAGE_PIXELS, 64 * 1024 * 1024);
    assert_eq!(check_image_caps(70_000, 70_000, 1), Err(GfxError::TooLarge));
    assert_eq!(check_image_caps(8192, 8192, 1), Ok(()));
    assert_eq!(check_image_caps(8192, 8193, 1), Err(GfxError::TooLarge));
    assert_eq!(check_image_caps(16, 16, MAX_GIF_FRAMES), Ok(()));
    assert_eq!(
        check_image_caps(16, 16, MAX_GIF_FRAMES + 1),
        Err(GfxError::TooLarge)
    );
    assert_eq!(check_image_caps(0, 16, 1), Err(GfxError::Decode));
    assert_eq!(check_image_caps(16, 16, 0), Err(GfxError::Decode));

    // A synthetic PNG header claiming 70000x70000 is rejected by decode_header before any pixel
    // allocation (T-03-09).
    let decoder = factory().create_image_decoder();
    assert_eq!(decoder.decode_header(&synthetic_png_header(70_000, 70_000)), Err(GfxError::TooLarge));
}

/// A minimal PNG signature + IHDR chunk claiming `width` x `height` (no pixel data).
fn synthetic_png_header(width: u32, height: u32) -> Vec<u8> {
    let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA, deflate, no filter, no interlace
    png.extend_from_slice(&13u32.to_be_bytes());
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&ihdr);
    png.extend_from_slice(&crc32(&[b"IHDR".as_slice(), ihdr.as_slice()].concat()).to_be_bytes());
    png.extend_from_slice(&0u32.to_be_bytes());
    png.extend_from_slice(b"IEND");
    png.extend_from_slice(&crc32(b"IEND").to_be_bytes());
    png
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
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
    let image = frames.frames()[0].as_ref();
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
    let image = frames.frames()[0].as_ref();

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
