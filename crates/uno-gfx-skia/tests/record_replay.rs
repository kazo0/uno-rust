//! Record-then-replay over the Skia C API: a recorded draw list replays deterministically into
//! raster pixels, with Skia invisible above the `uno-gfx` trait (REND-02, D-18).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/ICommandRecorder.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IRenderRecord.cs

use uno_gfx::{
    ClipOp, DrawingFactory, GeometryFillRule, GradientTileMode, GfxError, PointF, RectF,
    RenderRecord, StrokeCap, StrokeJoin, StrokeStyle, IDENTITY_3X2,
};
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

#[test]
fn scene_render_is_deterministic() {
    let factory = factory();
    let geometry = factory.geometry_factory();

    let mut line_builder = geometry.create_path_builder().expect("path builder");
    line_builder.move_to(PointF { x: 6.0, y: 56.0 });
    line_builder.line_to(PointF { x: 58.0, y: 56.0 });
    let line = line_builder.build();

    let mut donut_builder = geometry.create_path_builder().expect("path builder");
    donut_builder.move_to(PointF { x: 4.0, y: 4.0 });
    donut_builder.line_to(PointF { x: 30.0, y: 4.0 });
    donut_builder.line_to(PointF { x: 30.0, y: 30.0 });
    donut_builder.line_to(PointF { x: 4.0, y: 30.0 });
    donut_builder.close();
    donut_builder.move_to(PointF { x: 10.0, y: 10.0 });
    donut_builder.line_to(PointF { x: 24.0, y: 10.0 });
    donut_builder.line_to(PointF { x: 24.0, y: 24.0 });
    donut_builder.line_to(PointF { x: 10.0, y: 24.0 });
    donut_builder.close();
    donut_builder.set_fill_rule(GeometryFillRule::EvenOdd);
    let donut = donut_builder.build();

    let linear = factory
        .create_linear_gradient_shader(
            PointF { x: 32.0, y: 4.0 },
            PointF { x: 60.0, y: 4.0 },
            &[0xFFE8_1123, 0xFF00_78D4],
            &[0.0, 1.0],
            GradientTileMode::Clamp,
            &IDENTITY_3X2,
        )
        .expect("linear gradient shader");

    let style = StrokeStyle {
        thickness: 2.0,
        start_cap: StrokeCap::Square,
        end_cap: StrokeCap::Square,
        dash_cap: StrokeCap::Butt,
        line_join: StrokeJoin::Miter,
        miter_limit: 4.0,
        dash_array: vec![4.0, 3.0],
        dash_offset: 0.0,
        trim_start: 0.0,
        trim_end: 0.0,
    };
    let dashed = line.get_stroke_fill_geometry(&style);

    let bounds = RectF {
        x: 0.0,
        y: 0.0,
        width: 64.0,
        height: 64.0,
    };
    let mut recorder = factory.create_recording(&bounds).expect("recording starts");
    recorder.clip_rect(
        &RectF {
            x: 2.0,
            y: 2.0,
            width: 60.0,
            height: 60.0,
        },
        ClipOp::Intersect,
    );
    recorder.save_layer_alpha(0.75);
    recorder.draw_rect_color(
        &RectF {
            x: 4.0,
            y: 4.0,
            width: 26.0,
            height: 26.0,
        },
        0xFF00_78D4,
    );
    recorder.restore();
    recorder.draw_rect_shader(
        &RectF {
            x: 34.0,
            y: 6.0,
            width: 24.0,
            height: 24.0,
        },
        linear.as_ref(),
    );
    recorder.draw_path(donut.as_ref(), 0xFF10_7C10);
    recorder.draw_path(dashed.as_ref(), 0xFF00_0000);
    recorder.translate(8.0, 8.0);
    recorder.scale(1.0, 1.0);
    recorder.save();
    recorder.restore();
    let record = recorder.finish();

    let mut first = factory.create_software_target(64, 64).expect("target");
    let mut second = factory.create_software_target(64, 64).expect("target");
    record.replay(first.session());
    record.replay(second.session());

    let first_pixels = first.read_pixels();
    let second_pixels = second.read_pixels();
    assert_eq!(first_pixels.len(), 64 * 64 * 4);
    assert_eq!(first_pixels, second_pixels);
    assert_eq!(
        first.encode_png().expect("png"),
        second.encode_png().expect("png")
    );
}

#[test]
fn public_api_has_no_skia_types() {
    let source = include_str!("../src/lib.rs");
    assert!(
        source.contains("SkiaDrawingFactory"),
        "lib.rs should be the uno-gfx-skia crate root"
    );
    for (index, line) in source.lines().enumerate() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("pub ") {
            continue;
        }
        for forbidden in ["sk_", "gr_", "uno_skia_sys"] {
            assert!(
                !trimmed.contains(forbidden),
                "public API line {} mentions `{forbidden}`: {trimmed}",
                index + 1
            );
        }
    }
}
