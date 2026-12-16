//! Font metrics and glyph-run drawing through the Skia C API (REND-02, REND-03).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IFont.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaFont.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaFontFace.cs

use std::sync::Arc;

use uno_gfx::{
    ByteArrayFontFile, DrawingFactory, Font, FontFile, FontStretch, FontStyle, FontWeight, PointF,
};
use uno_gfx_skia::{SkiaDrawingFactory, SkiaFontProvider};
use uno_skia_sys as sys;

const OPEN_SANS: &[u8] = include_bytes!("../../../spikes/s01-skia-capi/assets/OpenSans-Regular.ttf");
const FONT_SIZE: f32 = 20.0;

fn provider() -> Arc<SkiaFontProvider> {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    Arc::new(SkiaFontProvider::load(&path).expect("libSkiaSharp loads"))
}

fn open_sans_font() -> (Arc<dyn Font>, Arc<dyn uno_gfx::FontFace>) {
    let provider = provider();
    let file = ByteArrayFontFile::new(provider, Arc::from(OPEN_SANS));
    let face = file
        .create_face(None, FontWeight::NORMAL, FontStretch::Normal, FontStyle::Normal)
        .expect("OpenSans-Regular.ttf parses");
    let font = file
        .create_font(None, FontWeight::NORMAL, FontStretch::Normal, FontStyle::Normal, FONT_SIZE)
        .expect("font builds from OpenSans-Regular.ttf");
    (font, face)
}

/// Reads the hhea ascender/descender (design units) from raw TTF bytes.
fn hhea_metrics(bytes: &[u8]) -> (i16, i16) {
    let num_tables = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    for i in 0..num_tables {
        let record = 12 + i * 16;
        if &bytes[record..record + 4] == b"hhea" {
            let offset = u32::from_be_bytes([
                bytes[record + 8],
                bytes[record + 9],
                bytes[record + 10],
                bytes[record + 11],
            ]) as usize;
            let ascender = i16::from_be_bytes([bytes[offset + 4], bytes[offset + 5]]);
            let descender = i16::from_be_bytes([bytes[offset + 6], bytes[offset + 7]]);
            return (ascender, descender);
        }
    }
    panic!("OpenSans-Regular.ttf has an hhea table");
}

fn pixel(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * width + x) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

#[test]
fn font_metrics_match_sk_font_get_metrics() {
    let (font, face) = open_sans_font();
    assert_eq!(face.units_per_em(), 2048, "OpenSans units per em");
    assert!(font.ascent() < 0.0, "ascent is negative (above the baseline)");
    assert!(font.descent() > 0.0, "descent is positive (below the baseline)");

    // The same typeface and size queried directly through the C API: the trait must report exactly
    // what sk_font_get_metrics reports (Uno SkiaFont.cs:35).
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp");
    let sk = sys::load(&path).expect("libSkiaSharp loads");
    let mut metrics: sys::sk_fontmetrics_t = unsafe { std::mem::zeroed() };
    // SAFETY: every handle is created and released in this block in dependency order.
    unsafe {
        let data = sk.sk_data_new_with_copy(OPEN_SANS.as_ptr().cast(), OPEN_SANS.len());
        assert!(!data.is_null());
        let mgr = sk.sk_fontmgr_create_default();
        assert!(!mgr.is_null());
        let typeface = sk.sk_fontmgr_create_from_data(mgr, data, 0);
        assert!(!typeface.is_null());
        let raw_font = sk.sk_font_new_with_values(typeface, FONT_SIZE, 1.0, 0.0);
        assert!(!raw_font.is_null());
        sk.sk_font_get_metrics(raw_font, &mut metrics);
        sk.sk_font_delete(raw_font);
        sk.sk_typeface_unref(typeface);
        sk.sk_fontmgr_unref(mgr);
        sk.sk_data_unref(data);
    }
    assert!((font.ascent() - metrics.fAscent).abs() <= 0.001, "ascent matches sk_font_get_metrics");
    assert!((font.descent() - metrics.fDescent).abs() <= 0.001, "descent matches sk_font_get_metrics");
    assert!((font.leading() - metrics.fLeading).abs() <= 0.001, "leading matches sk_font_get_metrics");
    assert!((font.cap_height() - metrics.fCapHeight).abs() <= 0.001, "cap height matches");
    assert!((font.x_height() - metrics.fXHeight).abs() <= 0.001, "x height matches");

    // Sanity: the font's hhea values scaled to the font size (within 0.01).
    // hhea stores ascender positive (above) and descender negative (below); Skia's ascent is
    // negative and descent positive, so the scaled values negate.
    let (ascender, descender) = hhea_metrics(OPEN_SANS);
    let scale = FONT_SIZE / face.units_per_em() as f32;
    let expected_ascent = -(ascender as f32 * scale);
    let expected_descent = -(descender as f32 * scale);
    assert!(
        (font.ascent() - expected_ascent).abs() <= 0.01,
        "ascent {} vs hhea-scaled {}",
        font.ascent(),
        expected_ascent
    );
    assert!(
        (font.descent() - expected_descent).abs() <= 0.01,
        "descent {} vs hhea-scaled {}",
        font.descent(),
        expected_descent
    );
}

#[test]
fn glyph_run_draws_ink_inside_the_glyph_box() {
    let (font, face) = open_sans_font();
    let glyphs = [face.glyph_id('H' as u32), face.glyph_id('i' as u32)];
    assert!(glyphs[0] != 0 && glyphs[1] != 0, "OpenSans covers H and i");
    let advances = font.glyph_advances(&glyphs);
    assert_eq!(advances.len(), 2);
    assert!(advances[0] > 0.0 && advances[1] > 0.0, "positive advances");

    let origin_x = 4.0;
    let baseline_y = 20.0;
    let positions = [
        PointF { x: origin_x, y: 0.0 },
        PointF {
            x: origin_x + advances[0],
            y: 0.0,
        },
    ];

    let path = uno_skia_sys::locate_library().expect("libSkiaSharp");
    let factory = SkiaDrawingFactory::load(&path).expect("libSkiaSharp loads");
    let mut target = factory.create_software_target(64, 32).expect("target");
    target
        .session()
        .draw_glyph_run(font.as_ref(), &glyphs, &positions, baseline_y, 0xFF00_0000);
    let pixels = target.read_pixels();
    assert_eq!(pixels.len(), 64 * 32 * 4);

    let left = origin_x.floor() as usize;
    let right = (origin_x + advances[0] + advances[1]).ceil() as usize;
    let top = (baseline_y + font.ascent()).floor() as usize;
    let bottom = (baseline_y + font.descent()).ceil() as usize;

    let mut ink_inside = 0usize;
    for y in 0..32 {
        for x in 0..64 {
            let alpha = pixel(&pixels, 64, x, y)[3];
            let inside = x >= left && x < right && y >= top && y < bottom;
            if inside {
                if alpha > 0 {
                    ink_inside += 1;
                }
            } else {
                assert_eq_transparent(&pixels, x, y);
            }
        }
    }
    assert!(ink_inside > 0, "glyph run draws ink inside the glyph box {left}..{right} x {top}..{bottom}");
}

fn assert_eq_transparent(pixels: &[u8], x: usize, y: usize) {
    let p = pixel(pixels, 64, x, y);
    assert_eq!(p, [0, 0, 0, 0], "pixel ({x}, {y}) outside the glyph box is transparent");
}
