//! Dash patterns as an app can hand them over: tiny, huge and not finite numbers must neither hang
//! the drawing nor change what an ordinary pattern draws (CO-47).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/SkiaGeometrySource2D.Stroke.cs

use std::sync::mpsc;
use std::time::Duration;

use uno_gfx::{DrawingFactory, PointF, StrokeCap, StrokeJoin, StrokeStyle};
use uno_gfx_skia::SkiaDrawingFactory;

/// The length of the line in every test.
const LENGTH: f32 = 1000.0;
/// A pattern that needs more time than this counts as hanging.
const LIMIT: Duration = Duration::from_secs(5);

/// The pixels of a horizontal line with round caps at its ends and on its dashes.
fn draw(dash_array: Vec<f32>, dash_offset: f32, end_cap: StrokeCap) -> Vec<u8> {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    let factory = SkiaDrawingFactory::load(&path).expect("libSkiaSharp loads");
    let mut builder = factory.geometry_factory().create_path_builder().expect("path builder");
    builder.move_to(PointF { x: 8.0, y: 8.0 });
    builder.line_to(PointF { x: 8.0 + LENGTH, y: 8.0 });
    let stroke = builder.build().get_stroke_fill_geometry(&StrokeStyle {
        thickness: 4.0,
        start_cap: StrokeCap::Round,
        end_cap,
        dash_cap: StrokeCap::Round,
        line_join: StrokeJoin::Miter,
        miter_limit: 4.0,
        dash_array,
        dash_offset,
        trim_start: 0.0,
        trim_end: 0.0,
    });
    let mut target = factory.create_software_target(1016, 16).expect("target");
    target.session().draw_path(stroke.as_ref(), 0xFF00_0000);
    target.read_pixels()
}

/// `draw` with a time limit. A pattern that hangs must fail the test, not stop the test run.
fn draw_in_time(dash_array: &[f32], dash_offset: f32, end_cap: StrokeCap) -> Result<Vec<u8>, String> {
    let (sender, receiver) = mpsc::channel();
    let values = dash_array.to_vec();
    std::thread::spawn(move || {
        let _ = sender.send(draw(values, dash_offset, end_cap));
    });
    receiver
        .recv_timeout(LIMIT)
        .map_err(|_| format!("{dash_array:?} with offset {dash_offset} did not end within {LIMIT:?}"))
}

fn is_painted(pixels: &[u8], x: usize) -> bool {
    pixels[(8 * 1016 + x) * 4 + 3] > 200
}

#[test]
fn tiny_and_huge_dashes_end_and_paint_the_line() {
    const TINY: f32 = f32::MIN_POSITIVE;
    let patterns: [(&[f32], f32); 10] = [
        (&[1e-30, 1e-30], 0.0),
        (&[1e-12, 0.0], 0.0),
        (&[TINY, TINY], 0.0),
        (&[1e30, 1e-30], 0.0),
        (&[f32::MAX, f32::MAX], 0.0),
        // The sum is infinite, so a negative offset would start the walk at minus infinity.
        (&[f32::MAX, f32::MAX], -1.0),
        (&[0.0, 0.0], 0.0),
        // The position moves at the start of the line, but no longer when it is large enough.
        (&[1e-6, 1e-6], 0.0),
        // 1,250,000 dashes: more than Skia makes, although the position moves with each.
        (&[4e-4, 4e-4], 0.0),
        (&[4.0, 2.0], f32::MAX),
    ];
    let failures: Vec<String> = patterns
        .iter()
        .flat_map(|(pattern, offset)| {
            // The same cap as the dashes, and another one, which is put in place of it.
            [StrokeCap::Round, StrokeCap::Square].map(|cap| match draw_in_time(pattern, *offset, cap) {
                Ok(pixels) if (8..1008).all(|x| is_painted(&pixels, x)) => None,
                Ok(_) => Some(format!("{pattern:?} with offset {offset} left a hole in the line")),
                Err(message) => Some(message),
            })
        })
        .flatten()
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_pattern_that_is_not_finite_draws_the_line_without_dashes() {
    let solid = draw(Vec::new(), 0.0, StrokeCap::Square);
    assert!((8..1008).all(|x| is_painted(&solid, x)), "an empty pattern is a solid line");
    const INF: f32 = f32::INFINITY;
    let patterns: [(&[f32], f32); 8] = [
        (&[f32::NAN, 2.0], 0.0),
        (&[2.0, INF], 0.0),
        (&[INF, INF], 0.0),
        (&[-INF, 2.0], 0.0),
        (&[4.0, 2.0], f32::NAN),
        (&[4.0, 2.0], INF),
        (&[4.0, 2.0], -INF),
        (&[], f32::NAN),
    ];
    let failures: Vec<String> = patterns
        .iter()
        .filter_map(|(pattern, offset)| match draw_in_time(pattern, *offset, StrokeCap::Square) {
            Ok(pixels) if pixels == solid => None,
            Ok(_) => Some(format!("{pattern:?} with offset {offset} is not the solid line")),
            Err(message) => Some(message),
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
