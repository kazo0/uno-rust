//! RenderTransform, transforms, clips, opacity, FlowDirection mirroring, CornerRadius child
//! clipping and `TransformToVisual` tests (LAYT-06, LAYT-10), including the ported Uno
//! `Given_CompositeTransform`, `Given_Transform`, `Given_FrameworkElement_Opacity`,
//! `Given_UIElement.TransformToVisual` and `Given_FlowDirection` suites (D-12).

mod support;

use uno_base::Strong;
use uno_element::{
    Border, Canvas, RotateTransform, Transform, UIElement, composition_target, layout_is_clean,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_SOLIDCOLORBRUSH_COLOR, PROP_UIELEMENT_RENDERTRANSFORM,
    PROP_UIELEMENT_RENDERTRANSFORMORIGIN,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, Point, SizeF};

#[allow(dead_code)]
fn thickness(all: f64) -> uno_types::Thickness {
    uno_types::Thickness {
        left: all,
        top: all,
        right: all,
        bottom: all,
    }
}

fn solid(argb: u32) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    let color = Color {
        a: (argb >> 24) as u8,
        r: (argb >> 16) as u8,
        g: (argb >> 8) as u8,
        b: argb as u8,
    };
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color)),
        )
        .expect("SolidColorBrush.Color");
    brush
}

fn set_background(border: &DependencyObject, argb: u32) {
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(solid(argb)),
        )
        .expect("Background");
}

fn set_render_transform(element: &DependencyObject, transform: &Strong<DependencyObject>) {
    element
        .set_value(
            PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM),
            Value::Object(transform.clone()),
        )
        .expect("RenderTransform");
}

fn set_origin(element: &DependencyObject, x: f64, y: f64) {
    element
        .set_value(
            PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
            Value::Struct(StructValue::Point(Point { x, y })),
        )
        .expect("RenderTransformOrigin");
}

fn fixed_border(argb: u32, width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border, argb);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

/// Renders `element` as the root of a `width` x `height` window at `scale` and returns its RGBA
/// pixels (unpremultiplied, tightly packed).
#[allow(dead_code)]
fn render_root(element: Strong<DependencyObject>, width: f32, height: f32, scale: f32) -> Vec<u8> {
    let root = support::TestRoot::new(SizeF { width, height }, scale);
    root.set_content(&element);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    let mut target = factory
        .create_software_target(
            (width * scale).round() as u32,
            (height * scale).round() as u32,
        )
        .expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    target.read_pixels()
}

fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

fn is_red(p: [u8; 4]) -> bool {
    p[0] > 240 && p[1] < 15 && p[2] < 15 && p[3] > 240
}

// --- Task 1: tracer — a RotateTransform about the center reaches the visual and the pixels ---

/// WinUI `CTransform::BuildRotateMatrix` (`Transform.cpp:91-137`) and the
/// `RenderTransformOrigin` wrap (`XamlLocalTransformBuilder.cpp:172-204`): exact matrices for the
/// 90/180-degree special cases and the origin composition.
#[test]
fn rotate_about_center_matrix() {
    // 90 degrees about (50, 25): cos 0, sin 1.
    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 90.0).expect("Angle");
    RotateTransform::set_center_x(&rotate, 50.0).expect("CenterX");
    RotateTransform::set_center_y(&rotate, 25.0).expect("CenterY");
    assert_eq!(
        Transform::matrix(&rotate),
        [0.0, 1.0, -1.0, 0.0, 75.0, -25.0],
        "90 degrees about (50, 25)"
    );

    // 180 degrees about (10, 20): cos -1, sin 0.
    let half_turn = RotateTransform::create();
    RotateTransform::set_angle(&half_turn, 180.0).expect("Angle");
    RotateTransform::set_center_x(&half_turn, 10.0).expect("CenterX");
    RotateTransform::set_center_y(&half_turn, 20.0).expect("CenterY");
    assert_eq!(
        Transform::matrix(&half_turn),
        [-1.0, 0.0, 0.0, -1.0, 20.0, 40.0],
        "180 degrees about (10, 20)"
    );

    // A non-special angle uses MathCosDegrees/MathSinDegrees in f32.
    let thirty = RotateTransform::create();
    RotateTransform::set_angle(&thirty, 30.0).expect("Angle");
    let cos = (30.0_f32 * 0.017_453_292).cos();
    let sin = (30.0_f32 * 0.017_453_292).sin();
    let m = Transform::matrix(&thirty);
    assert_eq!(m[0], cos);
    assert_eq!(m[1], sin);
    assert_eq!(m[2], -sin);
    assert_eq!(m[3], cos);

    // RenderTransformOrigin (0.5, 0.5) on a 100x40 element is (50, 20) in element pixels:
    // rotating 90 degrees about the origin lands the top-left corner at (70, -30).
    let border = fixed_border(0xFFFF_0000, 100.0, 40.0);
    let transform = RotateTransform::create();
    RotateTransform::set_angle(&transform, 90.0).expect("Angle");
    set_render_transform(&border, &transform);
    set_origin(&border, 0.5, 0.5);
    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 40.0,
        },
        1.0,
    );
    root.set_content(&border);
    root.layout().expect("layout");
    assert_eq!(
        Transform::matrix_with_origin(&transform, 50.0, 20.0),
        [0.0, 1.0, -1.0, 0.0, 70.0, -30.0],
        "90 degrees about the RenderTransformOrigin (50, 20)"
    );

    // Origin plus the transform's own center stack: (0.5, 0.5) on 100x100 is (50, 50) and the
    // transform's CenterX/Y = 50, 50 gives an effective pivot of (100, 100).
    let stacked = RotateTransform::create();
    RotateTransform::set_angle(&stacked, 90.0).expect("Angle");
    RotateTransform::set_center_x(&stacked, 50.0).expect("CenterX");
    RotateTransform::set_center_y(&stacked, 50.0).expect("CenterY");
    assert_eq!(
        Transform::matrix_with_origin(&stacked, 50.0, 50.0),
        [0.0, 1.0, -1.0, 0.0, 200.0, 0.0],
        "origin stacks on the transform's own center"
    );
}

/// A `RenderTransform`/`RenderTransformOrigin` change updates the visual transform matrix only:
/// layout stays clean (no re-measure/re-arrange) and the next frame re-records nothing while
/// damaging the old and new bounds.
#[test]
fn render_transform_no_relayout() {
    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 50.0,
        },
        1.0,
    );
    let border = fixed_border(0xFFFF_0000, 40.0, 20.0);
    root.set_content(&border);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    composition_target::frame(&root.content_root(), &factory, 0).expect("first frame");
    assert!(layout_is_clean(&root.content_root()), "layout settles");

    let desired_before = UIElement::desired_size(&border);
    let render_before = UIElement::render_size(&border);
    let offset_before = UIElement::layout_offset(&border);

    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 45.0).expect("Angle");
    set_render_transform(&border, &rotate);
    set_origin(&border, 0.5, 0.5);

    assert!(
        layout_is_clean(&root.content_root()),
        "the tree needs no measure/arrange after a RenderTransform change"
    );
    assert_eq!(UIElement::desired_size(&border), desired_before);
    assert_eq!(UIElement::render_size(&border), render_before);
    assert_eq!(UIElement::layout_offset(&border), offset_before);

    let snapshot = composition_target::frame(&root.content_root(), &factory, 16_666_667)
        .expect("second frame");
    assert_eq!(
        root.content_root().recorded_element_count(),
        0,
        "a RenderTransform change re-records no element content"
    );
    assert_eq!(
        root.content_root().recorded_visual_count(),
        0,
        "a RenderTransform change records no visual"
    );
    assert!(!snapshot.damage.is_empty(), "the moved visual is damaged");

    // The visual carries the 45-degree rotation about the element's center (20, 10).
    let visual = UIElement::visual(&border);
    let matrix = visual.transform_matrix();
    let cos = 45.0_f32.to_radians().cos();
    let sin = 45.0_f32.to_radians().sin();
    let expected = [
        cos,
        sin,
        -sin,
        cos,
        20.0 * (1.0 - cos) + 10.0 * sin,
        10.0 * (1.0 - cos) - 20.0 * sin,
    ];
    assert_eq!(matrix[0], expected[0]);
    assert_eq!(matrix[1], expected[1]);
    assert_eq!(matrix[12], expected[4]);
    assert_eq!(matrix[13], expected[5]);
}

/// A 20x10 Border rotated 90 degrees about its center covers the rotated pixels (x 15..25,
/// y 10..30 around center (20, 20)) and leaves the unrotated footprint outside it untouched.
#[test]
fn rotate_90_pixels() {
    let root = support::TestRoot::new(
        SizeF {
            width: 40.0,
            height: 40.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let border = fixed_border(0xFFFF_0000, 20.0, 10.0);
    support::set_f64(&border, PROP_CANVAS_LEFT, 10.0);
    support::set_f64(&border, PROP_CANVAS_TOP, 15.0);
    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 90.0).expect("Angle");
    set_render_transform(&border, &rotate);
    set_origin(&border, 0.5, 0.5);
    support::append_child(&canvas, &border);
    root.set_content(&canvas);

    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    let mut target = factory.create_software_target(40, 40).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();

    assert!(is_red(pixel(&pixels, 40, 20, 20)), "center pixel is red");
    assert!(is_red(pixel(&pixels, 40, 16, 12)), "top-left of the rotated rect");
    assert!(is_red(pixel(&pixels, 40, 24, 28)), "bottom-right of the rotated rect");
    assert!(
        !is_red(pixel(&pixels, 40, 10, 20)),
        "the unrotated left edge is outside the rotated rect"
    );
    assert!(
        !is_red(pixel(&pixels, 40, 30, 20)),
        "the unrotated right edge is outside the rotated rect"
    );
    assert!(
        !is_red(pixel(&pixels, 40, 20, 5)),
        "the unrotated top edge is outside the rotated rect"
    );
}
