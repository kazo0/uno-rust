//! Record-then-replay over the Skia C API: a recorded draw list replays deterministically into
//! raster pixels, with Skia invisible above the `uno-gfx` trait (REND-02, D-18).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ICommandRecorder.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IRenderRecord.cs

use uno_gfx::{DrawingFactory, GfxError, RectF, RenderRecord};
use uno_gfx_skia::SkiaDrawingFactory;

fn factory() -> SkiaDrawingFactory {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    SkiaDrawingFactory::load(&path).expect("libSkiaSharp loads")
}

fn pixel(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * width + x) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

fn assert_send_sync<T: Send + Sync + ?Sized>() {}

#[test]
fn recorded_rect_replays_into_a_software_target() {
    assert_send_sync::<dyn RenderRecord>();

    let factory = factory();
    let mut recorder = factory
        .create_recording(&RectF {
            x: 0.0,
            y: 0.0,
            width: 8.0,
            height: 8.0,
        })
        .expect("recording starts");
    recorder.draw_rect_color(
        &RectF {
            x: 2.0,
            y: 2.0,
            width: 4.0,
            height: 4.0,
        },
        0xFF00_FF00,
    );
    let record = recorder.finish();
    assert_eq!(record.bounds().width, 8.0);

    let mut target = factory.create_software_target(8, 8).expect("target");
    record.replay(target.session());
    let pixels = target.read_pixels();
    assert_eq!(pixels.len(), 8 * 8 * 4);
    assert_eq!(pixel(&pixels, 8, 3, 3), [0, 255, 0, 255], "inside the rect is green");
    assert_eq!(pixel(&pixels, 8, 0, 0), [0, 0, 0, 0], "outside the rect is transparent");
}

#[test]
fn identical_record_replays_identically_into_two_targets() {
    let factory = factory();
    let mut recorder = factory
        .create_recording(&RectF {
            x: 0.0,
            y: 0.0,
            width: 16.0,
            height: 16.0,
        })
        .expect("recording starts");
    recorder.draw_rect_color(
        &RectF {
            x: 2.0,
            y: 2.0,
            width: 12.0,
            height: 12.0,
        },
        0xFF00_78D4,
    );
    let record = recorder.finish();

    let mut first = factory.create_software_target(16, 16).expect("target");
    let mut second = factory.create_software_target(16, 16).expect("target");
    record.replay(first.session());
    record.replay(second.session());

    assert_eq!(first.read_pixels(), second.read_pixels());
    assert_eq!(
        first.encode_png().expect("png"),
        second.encode_png().expect("png")
    );
}

#[test]
fn software_target_rejects_zero_and_oversized_dimensions() {
    let factory = factory();
    assert_eq_invalid(factory.create_software_target(0, 8).err(), 0, 8);
    assert_eq_invalid(factory.create_software_target(8, 0).err(), 8, 0);
    assert_eq_invalid(factory.create_software_target(16385, 8).err(), 16385, 8);
    assert_eq_invalid(factory.create_software_target(8, 16385).err(), 8, 16385);
    assert!(factory.create_software_target(16384, 1).is_ok());
}

fn assert_eq_invalid(error: Option<GfxError>, width: u32, height: u32) {
    assert_eq!(error, Some(GfxError::InvalidTargetSize { width, height }));
}
