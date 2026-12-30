//! Pixel checks for the geometric half of the Skia drawing seam: clips, layers, gradients, paths
//! and stroke styles (REND-02, SPIKE-01 scene cells).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/IDrawingSession.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Drawing/StrokeStyle.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/SkiaGeometrySource2D.Stroke.cs

use uno_gfx::{
    ClipOp, Color, DrawingFactory, GeometryFillRule, GfxError, PointF, RectF, RoundRect, StrokeCap,
    StrokeJoin, StrokeStyle, IDENTITY_3X2,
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

fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}

fn point(x: f32, y: f32) -> PointF {
    PointF { x, y }
}

fn round_rect(rect: RectF, radius: f32) -> RoundRect {
    let r = point(radius, radius);
    RoundRect {
        rect,
        top_left: r,
        top_right: r,
        bottom_right: r,
        bottom_left: r,
    }
}

#[test]
fn clip_rect_keeps_pixels_inside_the_clip() {
    let factory = factory();
    let mut target = factory.create_software_target(16, 16).expect("target");
    {
        let session = target.session();
        session.clip_rect(&rect(4.0, 4.0, 8.0, 8.0), ClipOp::Intersect);
        session.draw_rect_color(&rect(0.0, 0.0, 16.0, 16.0), 0xFFFF_0000);
    }
    let pixels = target.read_pixels();
    assert_eq!(pixel(&pixels, 16, 8, 8), [255, 0, 0, 255], "inside the clip");
    assert_eq!(pixel(&pixels, 16, 2, 2), [0, 0, 0, 0], "outside the clip");
    assert_eq!(pixel(&pixels, 16, 14, 14), [0, 0, 0, 0], "outside the clip");
}

#[test]
fn clip_round_rect_clears_corner_pixels() {
    let factory = factory();
    let mut target = factory.create_software_target(16, 16).expect("target");
    {
        let session = target.session();
        session.clip_round_rect(&round_rect(rect(0.0, 0.0, 16.0, 16.0), 4.0), ClipOp::Intersect);
        session.draw_rect_color(&rect(0.0, 0.0, 16.0, 16.0), 0xFF00_00FF);
    }
    let pixels = target.read_pixels();
    assert_eq!(pixel(&pixels, 16, 0, 0), [0, 0, 0, 0], "corner is clipped away");
    assert_eq!(pixel(&pixels, 16, 8, 8), [0, 0, 255, 255], "center is opaque");
}

#[test]
fn clip_path_keeps_only_the_path_interior() {
    let factory = factory();
    let mut builder = factory
        .geometry_factory()
        .create_path_builder()
        .expect("path builder");
    builder.move_to(point(4.0, 4.0));
    builder.line_to(point(12.0, 4.0));
    builder.line_to(point(12.0, 12.0));
    builder.line_to(point(4.0, 12.0));
    builder.close();
    let clip = builder.build();

    let mut target = factory.create_software_target(16, 16).expect("target");
    {
        let session = target.session();
        session.clip_path(clip.as_ref(), ClipOp::Intersect);
        session.draw_rect_color(&rect(0.0, 0.0, 16.0, 16.0), 0xFF00_FF00);
    }
    let pixels = target.read_pixels();
    assert_eq!(pixel(&pixels, 16, 8, 8), [0, 255, 0, 255], "inside the path");
    assert_eq!(pixel(&pixels, 16, 1, 1), [0, 0, 0, 0], "outside the path");
}

#[test]
fn save_layer_alpha_halves_pixel_alpha() {
    let factory = factory();
    let mut target = factory.create_software_target(8, 8).expect("target");
    {
        let session = target.session();
        session.save_layer_alpha(0.5);
        session.draw_rect_color(&rect(0.0, 0.0, 8.0, 8.0), 0xFFFF_0000);
        session.restore();
    }
    let pixels = target.read_pixels();
    let [_, _, _, alpha] = pixel(&pixels, 8, 4, 4);
    assert!(
        (127..=129).contains(&alpha),
        "layer alpha 0.5 gives alpha 128 +/- 1, got {alpha}"
    );
}

#[test]
fn linear_gradient_ramps_across_a_row() {
    let factory = factory();
    let shader = factory
        .create_linear_gradient_shader(
            point(0.0, 0.0),
            point(256.0, 0.0),
            &[0xFF00_0000, 0xFFFF_FFFF],
            &[0.0, 1.0],
            uno_gfx::GradientTileMode::Clamp,
            &IDENTITY_3X2,
        )
        .expect("linear gradient shader");

    let mut target = factory.create_software_target(256, 1).expect("target");
    {
        let session = target.session();
        session.draw_rect_shader(&rect(0.0, 0.0, 256.0, 1.0), shader.as_ref());
    }
    let pixels = target.read_pixels();
    let [r, g, b, a] = pixel(&pixels, 256, 128, 0);
    assert_eq!((g, b, a), (r, r, 255), "grayscale opaque ramp");
    assert!(
        (126..=130).contains(&r),
        "midpoint channel is 128 +/- 2, got {r}"
    );
    assert_eq!(pixel(&pixels, 256, 0, 0)[0], 0, "left stop is black");
    assert_eq!(pixel(&pixels, 256, 255, 0)[0], 255, "right stop is white");
}

#[test]
fn radial_gradient_fills_center_and_edge() {
    let factory = factory();
    let shader = factory
        .create_radial_gradient_shader(
            point(32.0, 32.0),
            point(32.0, 32.0),
            30.0,
            30.0,
            &[0xFFFF_FFFF, 0xFF00_00FF],
            &[0.0, 1.0],
            uno_gfx::GradientTileMode::Clamp,
            &IDENTITY_3X2,
        )
        .expect("radial gradient shader");

    let mut target = factory.create_software_target(64, 64).expect("target");
    {
        let session = target.session();
        session.draw_rect_shader(&rect(0.0, 0.0, 64.0, 64.0), shader.as_ref());
    }
    let pixels = target.read_pixels();
    let center = pixel(&pixels, 64, 32, 32);
    assert!(center[0] > 220, "center is near the white stop, got {center:?}");
    assert_eq!(pixel(&pixels, 64, 0, 0), [0, 0, 255, 255], "corner is the blue stop");
}

/// The error of each gradient kind for the same lists: linear, radial, radial with a moved origin,
/// and radial with a zero radius (which paints the last colour only).
fn gradient_errors(colors: &[Color], positions: &[f32]) -> [Option<GfxError>; 4] {
    let factory = factory();
    let clamp = uno_gfx::GradientTileMode::Clamp;
    let radial = |origin: PointF, radius: f32| {
        factory
            .create_radial_gradient_shader(
                point(32.0, 32.0),
                origin,
                radius,
                radius,
                colors,
                positions,
                clamp,
                &IDENTITY_3X2,
            )
            .err()
    };
    [
        factory
            .create_linear_gradient_shader(
                point(0.0, 0.0),
                point(64.0, 0.0),
                colors,
                positions,
                clamp,
                &IDENTITY_3X2,
            )
            .err(),
        radial(point(32.0, 32.0), 30.0),
        radial(point(40.0, 32.0), 30.0),
        radial(point(32.0, 32.0), 0.0),
    ]
}

const INVALID: [Option<GfxError>; 4] = [const { Some(GfxError::InvalidGradient) }; 4];

/// CO-77: Skia reads as many positions as there are colours, so a shorter list is foreign memory.
#[test]
fn gradient_with_too_few_positions_is_an_error() {
    // The slice is cut from a longer array: without the check the read past it stays in this test.
    let positions = [0.0, 1.0];
    assert_eq!(gradient_errors(&[0xFF00_0000, 0xFFFF_FFFF], &positions[..1]), INVALID);
}

#[test]
fn gradient_with_too_many_positions_is_an_error() {
    assert_eq!(gradient_errors(&[0xFF00_0000, 0xFFFF_FFFF], &[0.0, 0.5, 1.0]), INVALID);
}

#[test]
fn gradient_without_colors_is_an_error() {
    assert_eq!(gradient_errors(&[], &[]), INVALID, "no positions");
    assert_eq!(gradient_errors(&[], &[0.0, 1.0]), INVALID, "two positions");
}

#[test]
fn gradient_with_matching_or_no_positions_is_accepted() {
    let colors = [0xFF00_0000, 0xFFFF_FFFF];
    assert_eq!(gradient_errors(&colors, &[0.0, 1.0]), [const { None }; 4]);
    assert_eq!(gradient_errors(&colors, &[]), [const { None }; 4]);
}

#[test]
fn gradient_without_positions_spaces_the_colors_evenly() {
    let factory = factory();
    let shader = factory
        .create_linear_gradient_shader(
            point(0.0, 0.0),
            point(256.0, 0.0),
            &[0xFF00_0000, 0xFFFF_FFFF, 0xFF00_0000],
            &[],
            uno_gfx::GradientTileMode::Clamp,
            &IDENTITY_3X2,
        )
        .expect("linear gradient shader");
    let mut target = factory.create_software_target(256, 1).expect("target");
    target
        .session()
        .draw_rect_shader(&rect(0.0, 0.0, 256.0, 1.0), shader.as_ref());
    let pixels = target.read_pixels();
    let red = |x| pixel(&pixels, 256, x, 0)[0];
    assert!((126..=130).contains(&red(64)), "halfway to the second colour, got {}", red(64));
    assert!(red(128) >= 253, "the second colour is in the middle, got {}", red(128));
    assert!((126..=130).contains(&red(192)), "halfway to the third colour, got {}", red(192));
}

#[test]
fn dash_stroke_alternates_every_two_pixels() {
    let factory = factory();
    let mut builder = factory
        .geometry_factory()
        .create_path_builder()
        .expect("path builder");
    builder.move_to(point(2.0, 4.0));
    builder.line_to(point(62.0, 4.0));
    let line = builder.build();

    let style = StrokeStyle {
        thickness: 2.0,
        start_cap: StrokeCap::Square,
        end_cap: StrokeCap::Square,
        // Square dash caps at thickness 2 close a 2 px gap in Skia (Uno uses the dash cap for
        // every dash), so the alternation uses butt dash caps; the end caps stay square.
        dash_cap: StrokeCap::Butt,
        line_join: StrokeJoin::Miter,
        miter_limit: 4.0,
        dash_array: vec![2.0, 2.0],
        dash_offset: 0.0,
        trim_start: 0.0,
        trim_end: 0.0,
    };
    let stroked = line.get_stroke_fill_geometry(&style);

    let mut target = factory.create_software_target(64, 8).expect("target");
    {
        let session = target.session();
        session.draw_path(stroked.as_ref(), 0xFF00_0000);
    }
    let pixels = target.read_pixels();
    for k in 0..14 {
        let on = 2 + 4 * k;
        assert!(
            pixel(&pixels, 64, on, 4)[3] > 200,
            "dash pixel x={on} should be painted"
        );
        assert!(
            pixel(&pixels, 64, on + 1, 4)[3] > 200,
            "dash pixel x={} should be painted",
            on + 1
        );
        assert!(
            pixel(&pixels, 64, on + 2, 4)[3] < 50,
            "gap pixel x={} should be clear",
            on + 2
        );
        assert!(
            pixel(&pixels, 64, on + 3, 4)[3] < 50,
            "gap pixel x={} should be clear",
            on + 3
        );
    }
    assert_eq!(pixel(&pixels, 64, 10, 2), [0, 0, 0, 0], "stroke stays on the path row");
}

#[test]
fn even_odd_path_leaves_the_hole_transparent() {
    let factory = factory();
    let mut builder = factory
        .geometry_factory()
        .create_path_builder()
        .expect("path builder");
    // Outer contour: move, line, cubic (straight bottom edge), close.
    builder.move_to(point(2.0, 2.0));
    builder.line_to(point(14.0, 2.0));
    builder.line_to(point(14.0, 14.0));
    builder.cubic_to(point(14.0, 14.0), point(2.0, 14.0), point(2.0, 14.0));
    builder.close();
    // Inner contour (the hole): move, line, line, close.
    builder.move_to(point(5.0, 5.0));
    builder.line_to(point(11.0, 5.0));
    builder.line_to(point(11.0, 11.0));
    builder.line_to(point(5.0, 11.0));
    builder.close();
    builder.set_fill_rule(GeometryFillRule::EvenOdd);
    let donut = builder.build();
    assert_eq!(donut.fill_rule(), GeometryFillRule::EvenOdd);

    let mut target = factory.create_software_target(16, 16).expect("target");
    {
        let session = target.session();
        session.draw_path(donut.as_ref(), 0xFF00_78D4);
    }
    let pixels = target.read_pixels();
    assert_eq!(
        pixel(&pixels, 16, 3, 3),
        [0, 120, 212, 255],
        "interior of the outer contour is filled"
    );
    assert_eq!(
        pixel(&pixels, 16, 8, 8),
        [0, 0, 0, 0],
        "the hole is transparent under even-odd"
    );
    assert_eq!(pixel(&pixels, 16, 0, 0), [0, 0, 0, 0], "outside is transparent");
}
