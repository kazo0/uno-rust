//! Standalone Node smoke for the production graphics adapter (10-01-2).
//!
//! Built only with `--features adapter-smoke` and run once by `tools/wasm/build.ps1 -Mode Adapter`
//! under Node (`-sENVIRONMENT=node -sEXIT_RUNTIME=1`). No libtest and no subprocesses: each group
//! calls the production library (`uno-host-wasm` over `uno-gfx-skia` and the one linked
//! libSkiaSharp.a), prints one `ADAPTER_PASS <group>` record, and the run ends with exactly one
//! `ADAPTER_OK 5`. Any failed check prints `ADAPTER_FAIL <group>: <reason>` and exits 1.
//!
//! The fixture bytes live here only; no browser package contains them. The same binary also runs
//! natively on Desktop, where the expected values below were cross-checked.

use std::sync::Arc;

use uno_gfx::{
    ByteArrayFontFile, DrawingFactory, Font, FontFile, FontStretch, FontStyle, FontWeight,
    GfxError, ImageEncoderDecoder, PointF, RectF,
};
use uno_gfx_skia::SkiaFontProvider;
use uno_host_wasm::BrowserHost;

const OPEN_SANS: &[u8] = include_bytes!("../../../../spikes/s01-skia-capi/assets/OpenSans-Regular.ttf");
const SQUARE_PNG: &[u8] = include_bytes!("../../../../tests/assets/package/Assets/square100.png");
const OVERALLS_JPG: &[u8] = include_bytes!("../../../../tests/assets/package/Assets/Formats/uno-overalls.jpg");
const INVALID_JPG: &[u8] = include_bytes!("../../../../tests/assets/images/InvalidImage.jpg");

/// Set by `build.ps1` per build so the runner can reject a stale module.
const BUILD_ID: &str = match option_env!("UNO_WASM_BUILD_ID") {
    Some(id) => id,
    None => "unset",
};

const RED: u32 = 0xFFFF_0000;
const GREEN: u32 = 0xFF00_FF00;
const BLUE: u32 = 0xFF00_00FF;

type Check = Result<String, String>;
type Group = fn(&mut BrowserHost) -> Check;

fn ensure(condition: bool, what: impl FnOnce() -> String) -> Result<(), String> {
    if condition { Ok(()) } else { Err(what()) }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
    RectF { x, y, width, height }
}

/// The 4-byte pixel at `(x, y)` of a tightly packed `width`-wide buffer.
fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * width + x) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

/// Draws an asymmetric pattern (blue field, red top-left, green bottom-right) into a 4 x 3 raster
/// target and reads straight RGBA back, so a flipped or swizzled readback fails. Also presents
/// one empty frame through the host's raster frame function.
fn draw(host: &mut BrowserHost) -> Check {
    let mut target = host
        .drawing_factory()
        .create_software_target(4, 3)
        .map_err(|e| format!("software target: {e}"))?;
    {
        let session = target.session();
        session.clear(BLUE);
        session.draw_rect_color(&rect(0.0, 0.0, 1.0, 1.0), RED);
        session.draw_rect_color(&rect(3.0, 2.0, 1.0, 1.0), GREEN);
    }
    let pixels = target.read_pixels();
    ensure(pixels.len() == 4 * 3 * 4, || format!("read {} bytes", pixels.len()))?;
    let expected = [
        ((0, 0), [255, 0, 0, 255]),
        ((3, 2), [0, 255, 0, 255]),
        ((3, 0), [0, 0, 255, 255]),
        ((0, 2), [0, 0, 255, 255]),
        ((1, 1), [0, 0, 255, 255]),
    ];
    for ((x, y), rgba) in expected {
        let got = pixel(&pixels, 4, x, y);
        ensure(got == rgba, || format!("pixel ({x},{y}) = {got:?}, expected {rgba:?}"))?;
    }
    let frame = host.frame(16.0).map_err(|e| format!("host frame: {e}"))?;
    ensure(frame == 1 && host.frame_size() == (32, 16), || {
        format!("host frame {frame} size {:?}", host.frame_size())
    })?;
    Ok("rgba=asymmetric-4x3 host_frame=32x16".to_string())
}

/// Loads Open Sans through the linked font provider, maps "Uno" to known glyph IDs, checks the
/// advances and draws the run with visible ink.
fn glyphs(host: &mut BrowserHost) -> Check {
    let provider = Arc::new(SkiaFontProvider::load_default().map_err(|e| format!("font provider: {e}"))?);
    let file = ByteArrayFontFile::new(provider, Arc::from(OPEN_SANS));
    let font: Arc<dyn Font> = file
        .create_font(None, FontWeight::NORMAL, FontStretch::Normal, FontStyle::Normal, 32.0)
        .ok_or_else(|| "Open Sans did not build a font".to_string())?;
    let ids: Vec<u16> = "Uno".chars().map(|c| font.glyph_id(c as u32)).collect();
    // Open Sans Regular's cmap: U+0055 'U' -> 56, U+006E 'n' -> 81, U+006F 'o' -> 82.
    ensure(ids == [56, 81, 82], || format!("glyph ids {ids:?}"))?;
    let advances = font.glyph_advances(&ids);
    ensure(advances.len() == 3 && advances.iter().all(|a| a.is_finite() && *a > 0.0), || {
        format!("advances {advances:?}")
    })?;
    let mut x = 4.0;
    let positions: Vec<PointF> = advances
        .iter()
        .map(|advance| {
            let at = PointF { x, y: 0.0 };
            x += advance;
            at
        })
        .collect();
    let mut target = host
        .drawing_factory()
        .create_software_target(96, 48)
        .map_err(|e| format!("software target: {e}"))?;
    target.session().draw_glyph_run(font.as_ref(), &ids, &positions, 36.0, 0xFF00_0000);
    let pixels = target.read_pixels();
    let ink = pixels.as_chunks::<4>().0.iter().filter(|px| px[3] != 0).count();
    ensure(ink > 50, || format!("glyph run drew {ink} pixels"))?;
    Ok(format!("ids={ids:?} advances={advances:?} ink={ink}"))
}

/// Decodes `bytes` to one frame and returns `(width, height, BGRA pixels)`.
fn decode_one(decoder: &dyn ImageEncoderDecoder, bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let frames = decoder.decode(bytes).map_err(|e| format!("decode: {e}"))?;
    ensure(frames.len() == 1, || format!("{} frames", frames.len()))?;
    let frame = frames.first_picture().map_err(|e| format!("first picture: {e}"))?;
    let (width, height) = (frame.width(), frame.height());
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    frame.copy_pixels(&mut pixels);
    Ok((width, height, pixels))
}

fn png(host: &mut BrowserHost) -> Check {
    let decoder = host.drawing_factory().create_image_decoder();
    let (width, height, pixels) = decode_one(decoder.as_ref(), SQUARE_PNG)?;
    ensure((width, height) == (100, 100), || format!("size {width}x{height}"))?;
    let corner = pixel(&pixels, width, 0, 0);
    let center = pixel(&pixels, width, 50, 50);
    ensure(corner == SQUARE_CORNER_BGRA && center == SQUARE_CENTER_BGRA, || {
        format!("corner {corner:?} center {center:?}")
    })?;
    Ok(format!("100x100 corner={corner:?} center={center:?}"))
}

fn jpeg(host: &mut BrowserHost) -> Check {
    let decoder = host.drawing_factory().create_image_decoder();
    let (width, height, pixels) = decode_one(decoder.as_ref(), OVERALLS_JPG)?;
    ensure((width, height) == OVERALLS_SIZE, || format!("size {width}x{height}"))?;
    let center = pixel(&pixels, width, width / 2, height / 2);
    ensure(center == OVERALLS_CENTER_BGRA, || format!("center {center:?}"))?;
    let distinct = pixels.as_chunks::<4>().0.iter().any(|px| px[..] != pixels[..4]);
    ensure(distinct, || "uniform image".to_string())?;
    Ok(format!("{width}x{height} center={center:?}"))
}

/// Corrupt bytes must be rejected by the decoder itself, not by a crash or a later check.
fn invalid(host: &mut BrowserHost) -> Check {
    let decoder = host.drawing_factory().create_image_decoder();
    match decoder.decode(INVALID_JPG) {
        Err(GfxError::Decode) => {}
        Err(other) => return Err(format!("InvalidImage.jpg: unexpected error {other}")),
        Ok(_) => return Err("InvalidImage.jpg decoded".to_string()),
    }
    // A valid PNG with its signature broken. (A truncated PNG still decodes: Skia returns the
    // rows it read, as WinUI/Uno's Skia path does.)
    let mut broken = SQUARE_PNG.to_vec();
    broken[1] ^= 0xFF;
    match decoder.decode(&broken) {
        Err(GfxError::Decode) => {}
        Err(other) => return Err(format!("broken-signature PNG: unexpected error {other}")),
        Ok(_) => return Err("broken-signature PNG decoded".to_string()),
    }
    Ok("InvalidImage.jpg=Decode broken-signature-png=Decode".to_string())
}

// Expected decode results (measured natively on Desktop, required identical under Node).
const SQUARE_CORNER_BGRA: [u8; 4] = [255, 0, 0, 255];
const SQUARE_CENTER_BGRA: [u8; 4] = [255, 0, 0, 255];
const OVERALLS_SIZE: (u32, u32) = (800, 600);
const OVERALLS_CENTER_BGRA: [u8; 4] = [187, 124, 43, 255];

fn main() {
    println!("ADAPTER_BUILD {BUILD_ID}");
    let mut host = match BrowserHost::new(32.0, 16.0, 1.0) {
        Ok(host) => host,
        Err(error) => {
            println!("ADAPTER_FAIL host: {error}");
            std::process::exit(1);
        }
    };
    let groups: [(&str, Group); 5] = [
        ("draw", draw),
        ("glyphs", glyphs),
        ("png", png),
        ("jpeg", jpeg),
        ("invalid", invalid),
    ];
    let mut passed = 0;
    for (name, group) in groups {
        match group(&mut host) {
            Ok(detail) => {
                passed += 1;
                println!("ADAPTER_PASS {name} {detail}");
            }
            Err(reason) => {
                println!("ADAPTER_FAIL {name}: {reason}");
                std::process::exit(1);
            }
        }
    }
    println!("ADAPTER_OK {passed}");
}
