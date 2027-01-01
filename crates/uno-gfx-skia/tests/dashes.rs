//! Dash patterns as an app can hand them over: tiny, huge and not finite numbers must neither hang
//! the drawing nor change what an ordinary pattern draws (CO-47).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/SkiaGeometrySource2D.Stroke.cs

use std::sync::mpsc;
use std::time::{Duration, Instant};

use uno_gfx::{DrawingFactory, GeometryCombineMode, PointF, StrokeCap, StrokeJoin, StrokeStyle};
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

/// Figures of straight lines, and dashes whose cap is not the cap at the end of each figure.
struct Overlap {
    name: &'static str,
    figures: Vec<Vec<PointF>>,
    dash: f32,
    thickness: f32,
    dash_cap: StrokeCap,
    end_cap: StrokeCap,
}

/// Strokes the figures. With `unite` the result is the union of two strokes, which a trim that goes
/// over the end of a figure asks for. Returns the time and the share of the line that is painted.
fn stroke(case: &Overlap, unite: bool) -> (Duration, f32) {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    let factory = SkiaDrawingFactory::load(&path).expect("libSkiaSharp loads");
    let mut builder = factory.geometry_factory().create_path_builder().expect("path builder");
    for figure in &case.figures {
        builder.move_to(figure[0]);
        for point in &figure[1..] {
            builder.line_to(*point);
        }
    }
    let geometry = builder.build();
    // For the union the strokes have the cap of the dashes at their ends, so that only it is slow.
    let end_cap = if unite { case.dash_cap } else { case.end_cap };
    let style = |trim_start, trim_end| StrokeStyle {
        thickness: case.thickness,
        start_cap: end_cap,
        end_cap,
        dash_cap: case.dash_cap,
        line_join: StrokeJoin::Miter,
        miter_limit: 4.0,
        dash_array: vec![case.dash, case.dash],
        dash_offset: 0.0,
        trim_start,
        trim_end,
    };
    let start = Instant::now();
    let stroke = if unite {
        let tail = geometry.get_stroke_fill_geometry(&style(0.5, 1.0));
        let head = geometry.get_stroke_fill_geometry(&style(0.0, 0.6));
        tail.combine(head.as_ref(), GeometryCombineMode::Union)
    } else {
        geometry.get_stroke_fill_geometry(&style(0.0, 0.0))
    };
    let time = start.elapsed();
    let mut target = factory.create_software_target(1016, 16).expect("target");
    target.session().draw_path(stroke.as_ref(), 0xFF00_0000);
    let pixels = target.read_pixels();
    (time, (8..1008).filter(|x| is_painted(&pixels, *x)).count() as f32 / 1000.0)
}

/// Lines beside each other, 20 px apart.
fn rows(count: usize, length: f32) -> Vec<Vec<PointF>> {
    (0..count)
        .map(|row| {
            let y = 8.0 + 20.0 * row as f32;
            vec![PointF { x: 8.0, y }, PointF { x: 8.0 + length, y }]
        })
        .collect()
}

fn slow_cases() -> Vec<Overlap> {
    use StrokeCap::{Butt, Round, Square, Triangle};
    let case = |name, figures, dash, thickness, dash_cap, end_cap| Overlap {
        name,
        figures,
        dash,
        thickness,
        dash_cap,
        end_cap,
    };
    let scribble = vec![
        (0..5000)
            .map(|i| {
                let (sin, cos) = (i as f32 * 2.5).sin_cos();
                PointF { x: 100.0 + 90.0 * cos, y: 100.0 + 90.0 * sin }
            })
            .collect(),
    ];
    vec![
        case("5,000 dashes on 200 px", rows(1, 200.0), 0.02, 4.0, Round, Square),
        case("12,500 dashes on 5,000 px", rows(1, 5000.0), 0.2, 4.0, Round, Square),
        case("16,667 dashes on 1,000 px", rows(1, 1000.0), 0.03, 4.0, Round, Square),
        // Few dashes, but each lies over most of the others.
        case("80 dashes of a thick line", rows(1, 8.0), 0.05, 40.0, Square, Butt),
        case("50,000 triangles", rows(1, 1000.0), 0.01, 4.0, Triangle, Butt),
        // Ordinary dashes, but a great many of them.
        case("62,500 dashes on a very long line", rows(1, 1_000_000.0), 8.0, 2.0, Round, Square),
        // Each figure is small, but the path of all dashes is cut twice for each of them.
        case("2,000 figures", rows(2_000, 200.0), 4.0, 2.0, Round, Square),
        case("one dash that crosses itself", scribble, 1e9, 2.0, Round, Square),
        // Skia refuses so many dashes, but the walk to the end is made for each figure.
        case("tiny dashes on 20,000 figures", rows(20_000, 10.0), 2e-6, 0.001, Round, Square),
    ]
}

/// The names of the cases that are not back in time.
fn too_slow(unite: bool) -> Vec<&'static str> {
    let mut slow = Vec::new();
    for case in slow_cases() {
        let name = case.name;
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(stroke(&case, unite));
        });
        match receiver.recv_timeout(LIMIT) {
            Ok((time, painted)) => println!("{name}: {time:?}, {painted} painted"),
            Err(_) => slow.push(name),
        }
    }
    slow
}

#[test]
fn a_stroke_with_many_dashes_comes_back() {
    let slow = too_slow(false);
    assert!(slow.is_empty(), "not back within {LIMIT:?}: {slow:#?}");
}

#[test]
fn the_union_of_two_strokes_with_many_dashes_comes_back() {
    let slow = too_slow(true);
    assert!(slow.is_empty(), "not back within {LIMIT:?}: {slow:#?}");
}

#[test]
fn a_cap_over_the_dashes_leaves_no_hole() {
    // 1,000 dashes that lie over each other: too many to cut, so the square caps at the ends are
    // drawn over the round ones.
    let pixels = draw_in_time(&[0.5, 0.5], 0.0, StrokeCap::Square).expect("in time");
    let holes: Vec<usize> = (8..1010).filter(|x| !is_painted(&pixels, *x)).collect();
    assert!(holes.is_empty(), "no paint at {holes:?}");
}

#[test]
fn an_ordinary_line_keeps_the_cut_at_its_end() {
    // 84 dashes, and the line ends in the last one: its round cap must not show behind a flat end.
    let pixels = draw_in_time(&[8.0, 4.0], 0.0, StrokeCap::Butt).expect("in time");
    assert!(is_painted(&pixels, 1007), "the last dash is there");
    assert_eq!(pixels[(8 * 1016 + 1008) * 4 + 3], 0, "nothing is painted behind the end");
}

/// A thick slanted line on a target of 1016 x 400.
fn draw_thick(dash_array: Vec<f32>, thickness: f32, cap: StrokeCap) -> Vec<u8> {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    let factory = SkiaDrawingFactory::load(&path).expect("libSkiaSharp loads");
    let mut builder = factory.geometry_factory().create_path_builder().expect("path builder");
    builder.move_to(PointF { x: 8.0, y: 100.0 });
    builder.line_to(PointF { x: 1000.0, y: 300.0 });
    let stroke = builder.build().get_stroke_fill_geometry(&StrokeStyle {
        thickness,
        start_cap: cap,
        end_cap: cap,
        dash_cap: cap,
        line_join: StrokeJoin::Miter,
        miter_limit: 4.0,
        dash_array,
        dash_offset: 0.0,
        trim_start: 0.0,
        trim_end: 0.0,
    });
    let mut target = factory.create_software_target(1016, 400).expect("target");
    target.session().draw_path(stroke.as_ref(), 0xFF00_0000);
    target.read_pixels()
}

#[test]
fn dashes_too_fine_to_see_give_a_solid_line() {
    // Each pattern is below a thousandth of the thickness, and Skia needs many seconds to fill the
    // thick ones. For the last it makes no dashes at all, so a line with flat caps was gone.
    let mut failures = Vec::new();
    for (dash, thickness) in [(0.01, 200.0), (0.005, 40.0), (4e-4, 4.0)] {
        for cap in [StrokeCap::Butt, StrokeCap::Square, StrokeCap::Round] {
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = sender.send(draw_thick(vec![dash, dash], thickness, cap));
            });
            let name = format!("[{dash}, {dash}] with thickness {thickness} and {cap:?}");
            match receiver.recv_timeout(LIMIT) {
                Ok(pixels) if pixels == draw_thick(Vec::new(), thickness, cap) => {}
                Ok(_) => failures.push(format!("{name} is not the solid line")),
                Err(_) => failures.push(format!("{name} did not end within {LIMIT:?}")),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
