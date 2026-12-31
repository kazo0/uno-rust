//! RenderTransform, transforms, clips, opacity, FlowDirection mirroring, CornerRadius child
//! clipping and `TransformToVisual` tests (LAYT-06, LAYT-10), including the ported Uno
//! `Given_CompositeTransform`, `Given_Transform`, `Given_FrameworkElement_Opacity`,
//! `Given_UIElement.TransformToVisual` and `Given_FlowDirection` suites (D-12).

mod support;

use std::rc::Rc;

use uno_base::Strong;
use uno_element::{
    Border, Canvas, ColumnDefinition, ColumnDefinitionCollection, CompositeTransform, Grid,
    MatrixTransform, RectangleGeometry, RotateTransform, RowDefinition, RowDefinitionCollection,
    ScaleTransform, TextBlock, Transform, TransformCollection, TransformGroup, TranslateTransform,
    UIElement, composition_target, layout_is_clean,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS,
    PROP_BORDER_CORNERRADIUS,
    PROP_BORDER_PADDING, PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_COLUMNDEFINITION_WIDTH,
    PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_GEOMETRY_TRANSFORM,
    PROP_GRID_COLUMN, PROP_GRID_ROW, PROP_ROWDEFINITION_HEIGHT,
    PROP_SOLIDCOLORBRUSH_COLOR, PROP_TRANSFORMGROUP_VALUE, PROP_UIELEMENT_CLIP,
    PROP_UIELEMENT_OPACITY, PROP_UIELEMENT_RENDERTRANSFORM, PROP_UIELEMENT_RENDERTRANSFORMORIGIN,
    PROP_UIELEMENT_USELAYOUTROUNDING, PROP_UIELEMENT_VISIBILITY,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, CornerRadius, GridLength, GridUnitType, Matrix, Point, Rect, SizeF, Thickness};

fn thickness(all: f64) -> Thickness {
    Thickness {
        left: all,
        top: all,
        right: all,
        bottom: all,
    }
}

fn margin(l: f64, t: f64, r: f64, b: f64) -> Thickness {
    Thickness {
        left: l,
        top: t,
        right: r,
        bottom: b,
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

fn set_clip(element: &DependencyObject, geometry: &Strong<DependencyObject>) {
    element
        .set_value(
            PropertyIndex(PROP_UIELEMENT_CLIP),
            Value::Object(geometry.clone()),
        )
        .expect("Clip");
}

fn set_opacity(element: &DependencyObject, value: f64) {
    support::set_f64(element, PROP_UIELEMENT_OPACITY, value);
}

fn set_flow_direction(element: &DependencyObject, right_to_left: bool) {
    support::set_enum(
        element,
        PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
        if right_to_left { 1 } else { 0 },
    );
}

fn set_alignment(element: &DependencyObject, ha: i64, va: i64) {
    support::set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, ha);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, va);
}

fn set_corner_radius(element: &DependencyObject, radius: f64) {
    element
        .set_value(
            PropertyIndex(PROP_BORDER_CORNERRADIUS),
            Value::Struct(StructValue::CornerRadius(CornerRadius {
                top_left: radius,
                top_right: radius,
                bottom_right: radius,
                bottom_left: radius,
            })),
        )
        .expect("CornerRadius");
}

fn fixed_border(argb: u32, width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border, argb);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

fn rect_geometry(x: f64, y: f64, width: f64, height: f64) -> Strong<DependencyObject> {
    let geometry = RectangleGeometry::create();
    RectangleGeometry::set_rect(&geometry, Rect {
        x,
        y,
        width,
        height,
    })
    .expect("Rect");
    geometry
}

fn append(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    support::append_child(parent, child);
}

/// A 2x2 star grid with the given size (the Uno tests' `CreateRTLGrid200x200WithTwoRowsAndTwoColumns`).
fn two_by_two_grid(width: f64, height: f64, right_to_left: bool) -> Strong<DependencyObject> {
    let grid = Grid::create();
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    grid.set_value(PropertyIndex(PROP_UIELEMENT_USELAYOUTROUNDING), Value::Bool(false))
        .expect("UseLayoutRounding");
    set_flow_direction(&grid, right_to_left);
    let rows = Grid::row_definitions(&grid);
    for _ in 0..2 {
        let row = RowDefinition::create();
        row.set_value(
            PropertyIndex(PROP_ROWDEFINITION_HEIGHT),
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Star,
            })),
        )
        .expect("RowDefinition.Height");
        RowDefinitionCollection::append(&rows, Value::Object(row)).expect("append row");
    }
    let columns = Grid::column_definitions(&grid);
    for _ in 0..2 {
        let column = ColumnDefinition::create();
        column
            .set_value(
                PropertyIndex(PROP_COLUMNDEFINITION_WIDTH),
                Value::Struct(StructValue::GridLength(GridLength {
                    value: 1.0,
                    unit: GridUnitType::Star,
                })),
            )
            .expect("ColumnDefinition.Width");
        ColumnDefinitionCollection::append(&columns, Value::Object(column)).expect("append col");
    }
    grid
}

/// Renders `element` as the root of a `width` x `height` window at `scale` and returns its RGBA
/// pixels (unpremultiplied, tightly packed).
fn render_root(element: Strong<DependencyObject>, width: f32, height: f32, scale: f32) -> Vec<u8> {
    let root = support::TestRoot::new(SizeF { width, height }, scale);
    root.set_content(&element);
    render_test_root(&root, width, height, scale)
}

/// Renders the content already attached to `root` (an element belongs to one live tree at a
/// time, so a second `TestRoot` cannot take an element that is already live).
fn render_test_root(root: &support::TestRoot, width: f32, height: f32, scale: f32) -> Vec<u8> {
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

fn is_color(p: [u8; 4], rgb: [u8; 3], tolerance: i32) -> bool {
    (i32::from(p[0]) - i32::from(rgb[0])).abs() <= tolerance
        && (i32::from(p[1]) - i32::from(rgb[1])).abs() <= tolerance
        && (i32::from(p[2]) - i32::from(rgb[2])).abs() <= tolerance
}

fn assert_pixel(
    pixels: &[u8],
    width: u32,
    x: u32,
    y: u32,
    rgb: [u8; 3],
    tolerance: i32,
    message: &str,
) {
    let p = pixel(pixels, width, x, y);
    assert!(
        is_color(p, rgb, tolerance),
        "{message}: pixel ({x}, {y}) is {p:?}, expected {rgb:?} +/- {tolerance}"
    );
}

fn is_transparent(p: [u8; 4]) -> bool {
    p[3] == 0
}

fn map_point(m: &Matrix, x: f64, y: f64) -> (f64, f64) {
    (
        x * m.m11 + y * m.m21 + m.offset_x,
        x * m.m12 + y * m.m22 + m.offset_y,
    )
}

fn assert_mapped(m: &Matrix, input: (f64, f64), expected: (f64, f64)) {
    let actual = map_point(m, input.0, input.1);
    assert!(
        (actual.0 - expected.0).abs() <= 0.5 && (actual.1 - expected.1).abs() <= 0.5,
        "point {input:?} mapped to {actual:?}, expected {expected:?} (matrix {m})"
    );
}

fn matrix_string(m: &Matrix) -> String {
    if m.is_identity() {
        "Identity".to_string()
    } else {
        format!(
            "{},{},{},{},{},{}",
            m.m11, m.m12, m.m21, m.m22, m.offset_x, m.offset_y
        )
    }
}

fn assert_matrix_string(m: &Matrix, expected: &str) {
    assert_eq!(matrix_string(m), expected, "matrix {m} vs {expected}");
}

// --- Task 1: tracer — a RotateTransform about the center reaches the visual and the pixels ---

/// WinUI `CTransform::BuildRotateMatrix` (`Transform.cpp:91-137`) and the
/// `RenderTransformOrigin` wrap (`XamlLocalTransformBuilder.cpp:172-204`): exact matrices for the
/// 90/180-degree special cases and the origin composition.
#[test]
fn rotate_about_center_matrix() {
    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 90.0).expect("Angle");
    RotateTransform::set_center_x(&rotate, 50.0).expect("CenterX");
    RotateTransform::set_center_y(&rotate, 25.0).expect("CenterY");
    assert_eq!(
        Transform::matrix(&rotate),
        [0.0, 1.0, -1.0, 0.0, 75.0, -25.0],
        "90 degrees about (50, 25)"
    );

    let half_turn = RotateTransform::create();
    RotateTransform::set_angle(&half_turn, 180.0).expect("Angle");
    RotateTransform::set_center_x(&half_turn, 10.0).expect("CenterX");
    RotateTransform::set_center_y(&half_turn, 20.0).expect("CenterY");
    assert_eq!(
        Transform::matrix(&half_turn),
        [-1.0, 0.0, 0.0, -1.0, 20.0, 40.0],
        "180 degrees about (10, 20)"
    );

    let thirty = RotateTransform::create();
    RotateTransform::set_angle(&thirty, 30.0).expect("Angle");
    let cos = (30.0_f32 * 0.017_453_292).cos();
    let sin = (30.0_f32 * 0.017_453_292).sin();
    let m = Transform::matrix(&thirty);
    assert_eq!(m[0], cos);
    assert_eq!(m[1], sin);
    assert_eq!(m[2], -sin);
    assert_eq!(m[3], cos);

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
    append(&canvas, &border);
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

// --- Task 2: transforms, clips, opacity, flow direction, CornerRadius clip, TransformToVisual ---

/// `CCompositeTransform::GetTransform` (`CompositeTransform.cpp:570-643`): shift to the center,
/// scale, skew, rotate, undo the shift and translate.
#[test]
fn composite_transform_matrix_matches_winui() {
    let transform = CompositeTransform::create();
    CompositeTransform::set_center_x(&transform, 10.0).expect("CenterX");
    CompositeTransform::set_center_y(&transform, 20.0).expect("CenterY");
    CompositeTransform::set_scale_x(&transform, 2.0).expect("ScaleX");
    CompositeTransform::set_scale_y(&transform, 0.5).expect("ScaleY");
    CompositeTransform::set_skew_x(&transform, 30.0).expect("SkewX");
    CompositeTransform::set_rotation(&transform, 90.0).expect("Rotation");
    CompositeTransform::set_translate_x(&transform, 5.0).expect("TranslateX");
    CompositeTransform::set_translate_y(&transform, 7.0).expect("TranslateY");

    // T(-10,-20) * S(2,0.5) * Skew(30,0) * R(90) * T(15,27) in f32.
    let tan = (30.0_f32 * 0.017_453_292).tan();
    let m = Transform::matrix(&transform);
    let expected = [0.0, 2.0, -0.5, 0.5 * tan, 25.0, 7.0 - 10.0 * tan];
    for (index, (actual, expected)) in m.iter().zip(expected.iter()).enumerate() {
        assert!(
            (actual - expected).abs() <= 1e-4,
            "component {index}: {actual} vs {expected} (matrix {m:?})"
        );
    }

    // A transform with no center/skew/rotation is a pure scale+translate matrix.
    let simple = CompositeTransform::create();
    CompositeTransform::set_scale_x(&simple, 0.5).expect("ScaleX");
    CompositeTransform::set_scale_y(&simple, 0.25).expect("ScaleY");
    CompositeTransform::set_translate_x(&simple, 4.0).expect("TranslateX");
    CompositeTransform::set_translate_y(&simple, 6.0).expect("TranslateY");
    assert_eq!(Transform::matrix(&simple), [0.5, 0.0, 0.0, 0.25, 4.0, 6.0]);

    // Identity when nothing is set.
    let identity = CompositeTransform::create();
    assert_eq!(Transform::matrix(&identity), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
}

/// `MatrixTransform` passes its `Matrix` through (identity when unset); `TransformGroup`
/// multiplies its children in order and exposes the compounded matrix through `Value`.
#[test]
fn matrix_transform_and_transform_group() {
    let matrix = MatrixTransform::create();
    assert_eq!(
        Transform::matrix(&matrix),
        [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        "an unset MatrixTransform is identity"
    );
    MatrixTransform::set_matrix(
        &matrix,
        Matrix {
            m11: 0.0,
            m12: 1.0,
            m21: -1.0,
            m22: 0.0,
            offset_x: 5.0,
            offset_y: 6.0,
        },
    )
    .expect("Matrix");
    assert_eq!(Transform::matrix(&matrix), [0.0, 1.0, -1.0, 0.0, 5.0, 6.0]);

    let group = TransformGroup::create();
    let children = TransformGroup::children(&group).expect("Children");
    let translate = TranslateTransform::create();
    TranslateTransform::set_x(&translate, 10.0).expect("X");
    TransformCollection::append(&children, Value::Object(translate.clone())).expect("append");
    let scale = ScaleTransform::create();
    ScaleTransform::set_scale_x(&scale, 2.0).expect("ScaleX");
    ScaleTransform::set_scale_y(&scale, 2.0).expect("ScaleY");
    TransformCollection::append(&children, Value::Object(scale.clone())).expect("append");

    // T(10, 0) * S(2, 2) = scale then translate (row-vector): [2,0,0,2,20,0].
    assert_eq!(Transform::matrix(&group), [2.0, 0.0, 0.0, 2.0, 20.0, 0.0]);
    match group.get_value(PropertyIndex(PROP_TRANSFORMGROUP_VALUE)) {
        Value::Struct(StructValue::Matrix(value)) => {
            assert_eq!(value.m11, 2.0);
            assert_eq!(value.offset_x, 20.0);
        }
        other => panic!("TransformGroup.Value is a Matrix, got {other:?}"),
    }

    // Reversed order multiplies the other way round.
    let reversed = TransformGroup::create();
    let reversed_children = TransformGroup::children(&reversed).expect("Children");
    TransformCollection::append(&reversed_children, Value::Object(scale)).expect("append");
    TransformCollection::append(&reversed_children, Value::Object(translate)).expect("append");
    assert_eq!(Transform::matrix(&reversed), [2.0, 0.0, 0.0, 2.0, 10.0, 0.0]);
}

/// A `TransformGroup` cycle (a group containing itself or an ancestor) is refused at insertion.
#[test]
fn transform_group_rejects_cycles() {
    let outer = TransformGroup::create();
    let outer_children = TransformGroup::children(&outer).expect("Children");
    let inner = TransformGroup::create();
    TransformCollection::append(&outer_children, Value::Object(inner.clone())).expect("append");
    let inner_children = TransformGroup::children(&inner).expect("Children");
    assert!(
        TransformCollection::append(&inner_children, Value::Object(outer.clone())).is_err(),
        "a group cannot contain its ancestor"
    );
    assert!(
        TransformCollection::append(&inner_children, Value::Object(inner.clone())).is_err(),
        "a group cannot contain itself"
    );
}

/// `UIElement.Clip` with a `RectangleGeometry` clips the element and its content in element
/// space; the geometry's own `Transform` applies to the clip path.
#[test]
fn clip_rectangle_clips_content() {
    let root = support::TestRoot::new(
        SizeF {
            width: 60.0,
            height: 60.0,
        },
        1.0,
    );
    let border = fixed_border(0xFFFF_0000, 60.0, 60.0);
    let clip = rect_geometry(10.0, 10.0, 30.0, 20.0);
    set_clip(&border, &clip);
    root.set_content(&border);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    let mut target = factory.create_software_target(60, 60).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();

    assert!(is_transparent(pixel(&pixels, 60, 5, 5)), "outside the clip");
    assert!(is_red(pixel(&pixels, 60, 15, 15)), "inside the clip");
    assert!(is_red(pixel(&pixels, 60, 35, 25)), "inside the clip");
    assert!(is_transparent(pixel(&pixels, 60, 45, 15)), "right of the clip");
    assert!(is_transparent(pixel(&pixels, 60, 20, 35)), "below the clip");

    // Geometry.Transform moves the clip path: Translate(20, 0) moves it to x 30..60.
    let translate = TranslateTransform::create();
    TranslateTransform::set_x(&translate, 20.0).expect("X");
    clip.set_value(
        PropertyIndex(PROP_GEOMETRY_TRANSFORM),
        Value::Object(translate),
    )
    .expect("Geometry.Transform");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 16_666_667)
        .expect("frame after transform");
    let mut target = factory.create_software_target(60, 60).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    assert!(
        is_transparent(pixel(&pixels, 60, 15, 15)),
        "the clip moved away from x 10..40"
    );
    assert!(is_red(pixel(&pixels, 60, 35, 15)), "the moved clip is at x 30..60");
}

/// Opacity 0 skips drawing the subtree; Visibility Collapsed removes it from drawing; a
/// fractional Opacity applies to the subtree as one layer (overlapping children keep their
/// internal composite, then the whole layer is blended).
#[test]
fn opacity_zero_skips_drawing_subtree() {
    let root = support::TestRoot::new(
        SizeF {
            width: 40.0,
            height: 40.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let parent = Canvas::create();
    support::set_f64(&parent, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&parent, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    set_opacity(&parent, 0.0);
    let child = fixed_border(0xFFFF_0000, 20.0, 20.0);
    append(&parent, &child);
    append(&canvas, &parent);
    root.set_content(&canvas);

    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    let mut target = factory.create_software_target(40, 40).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    assert!(
        is_transparent(pixel(&pixels, 40, 10, 10)),
        "Opacity 0 draws nothing from the subtree"
    );

    // Visibility Collapsed hides an element.
    let hidden = fixed_border(0xFFFF_0000, 20.0, 20.0);
    support::set_enum(&hidden, PROP_UIELEMENT_VISIBILITY, 1);
    let pixels = render_root(hidden, 40.0, 40.0, 1.0);
    assert!(
        is_transparent(pixel(&pixels, 40, 10, 10)),
        "a Collapsed element draws nothing"
    );

    // Opacity 0.5 over a white root with overlapping opaque children: the subtree is one layer.
    let white = fixed_border(0xFFFF_FFFF, 60.0, 40.0);
    let inner = Canvas::create();
    support::set_f64(&inner, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    support::set_f64(&inner, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    set_opacity(&inner, 0.5);
    let red = fixed_border(0xFFFF_0000, 30.0, 30.0);
    support::set_f64(&red, PROP_CANVAS_LEFT, 0.0);
    let blue = fixed_border(0xFF00_00FF, 30.0, 30.0);
    support::set_f64(&blue, PROP_CANVAS_LEFT, 15.0);
    append(&inner, &red);
    append(&inner, &blue);
    Border::set_child(&white, Some(&inner)).expect("Child");
    let pixels = render_root(white, 60.0, 40.0, 1.0);
    assert_pixel(
        &pixels,
        60,
        5,
        5,
        [255, 128, 128],
        2,
        "red at 0.5 over white",
    );
    // Overlap: the blue child is opaque over red inside the layer, then the whole layer blends
    // at 0.5 over white (blue 0..255: r=(0+255)/2, g=128, b=255).
    assert_pixel(
        &pixels,
        60,
        20,
        5,
        [128, 128, 255],
        2,
        "the overlapping subtree is composited as one 0.5 layer",
    );
}

/// FlowDirection RightToLeft mirrors the element's subtree horizontally about its arrange rect
/// width (`GetFlowDirectionTransform`), and a child that flips back to LeftToRight mirrors its
/// own subtree in turn.
#[test]
fn flow_direction_mirror_mirrors_subtree_about_arrange_rect() {
    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 40.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let panel = Canvas::create();
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    support::set_f64(&panel, PROP_CANVAS_LEFT, 20.0);
    set_flow_direction(&panel, true);
    let child = fixed_border(0xFFFF_0000, 20.0, 20.0);
    support::set_f64(&child, PROP_CANVAS_LEFT, 0.0);
    support::set_f64(&child, PROP_CANVAS_TOP, 0.0);
    append(&panel, &child);
    append(&canvas, &panel);
    root.set_content(&canvas);

    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    let mut target = factory.create_software_target(100, 40).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    // Panel occupies x 20..80 and mirrors: child local x 0..20 lands at x 60..80.
    assert!(is_red(pixel(&pixels, 100, 70, 10)), "child mirrored to the right");
    assert!(
        is_transparent(pixel(&pixels, 100, 25, 10)),
        "the unmirrored child position is empty"
    );

    // A LeftToRight child inside the RightToLeft panel mirrors back: its own local x 0..20 is
    // flipped about its width, cancelling the panel's flip for the box (still at x 60..80).
    let ltr_child = fixed_border(0xFF00_FF00, 20.0, 20.0);
    support::set_f64(&ltr_child, PROP_CANVAS_LEFT, 0.0);
    support::set_f64(&ltr_child, PROP_CANVAS_TOP, 0.0);
    set_flow_direction(&ltr_child, false);
    append(&panel, &ltr_child);
    let snapshot = composition_target::frame(&root.content_root(), &factory, 16_666_667)
        .expect("frame with nested LTR");
    let mut target = factory.create_software_target(100, 40).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    assert!(
        is_color(pixel(&pixels, 100, 70, 10), [0, 255, 0], 2),
        "the LTR child mirrors back to x 60..80: {:?}",
        pixel(&pixels, 100, 70, 10)
    );
}

#[test]
fn rounded_panels_clip_children_even_without_a_background() {
    use uno_element::{RelativePanel, StackPanel};
    use uno_meta::tables::{PROP_GRID_CORNERRADIUS, PROP_RELATIVEPANEL_CORNERRADIUS, PROP_STACKPANEL_CORNERRADIUS};

    for (panel, property) in [
        (Grid::create(), PROP_GRID_CORNERRADIUS),
        (StackPanel::create(), PROP_STACKPANEL_CORNERRADIUS),
        (RelativePanel::create(), PROP_RELATIVEPANEL_CORNERRADIUS),
    ] {
        let radius = CornerRadius { top_left: 16.0, ..CornerRadius::default() };
        panel.set_value(PropertyIndex(property), Value::Struct(StructValue::CornerRadius(radius))).unwrap();
        append(&panel, &fixed_border(0xFFFF_C107, 60.0, 60.0));
        let pixels = render_root(panel, 60.0, 60.0, 1.0);
        assert!(is_transparent(pixel(&pixels, 60, 1, 1)), "rounded corner of property {property}");
        assert_pixel(&pixels, 60, 58, 1, [255, 193, 7], 2, "square corner");
        assert_pixel(&pixels, 60, 30, 30, [255, 193, 7], 2, "center");
    }
}

/// A Border with a non-zero `CornerRadius` clips its child to the inner rounded rect; with
/// CornerRadius 0 the child is not clipped and may overflow the border.
#[test]
fn corner_radius_clip_clips_child_to_inner_rounded_rect() {
    let build = |radius: f64| {
        let border = fixed_border(0xFF37_474F, 60.0, 60.0);
        if radius > 0.0 {
            set_corner_radius(&border, radius);
        }
        let child = fixed_border(0xFFFF_C107, 80.0, 64.0);
        set_alignment(&child, 0, 0);
        Border::set_child(&border, Some(&child)).expect("Child");
        border
    };

    let pixels = render_root(build(16.0), 60.0, 60.0, 1.0);
    assert_pixel(&pixels, 60, 30, 30, [255, 193, 7], 2, "center is the child");
    assert_pixel(&pixels, 60, 2, 30, [255, 193, 7], 2, "middle-left is inside the clip");
    assert_pixel(&pixels, 60, 58, 30, [255, 193, 7], 2, "middle-right is inside the clip");
    assert!(
        !is_color(pixel(&pixels, 60, 2, 2), [255, 193, 7], 20),
        "the rounded top-left corner cuts the child: {:?}",
        pixel(&pixels, 60, 2, 2)
    );
    assert!(
        !is_color(pixel(&pixels, 60, 2, 58), [255, 193, 7], 20),
        "the rounded bottom-left corner cuts the child"
    );

    // With CornerRadius 0 the WinUI layout clip still confines the oversized child to its
    // 60x60 layout slot (CUIElement::UpdateLayoutClip); only the rounded corners differ.
    let unclipped = render_root(build(0.0), 80.0, 64.0, 1.0);
    assert_pixel(
        &unclipped,
        80,
        30,
        30,
        [255, 193, 7],
        2,
        "center is the child",
    );
    assert!(
        is_transparent(pixel(&unclipped, 80, 70, 30)),
        "layout clip keeps the overflowing child inside its slot: {:?}",
        pixel(&unclipped, 80, 70, 30)
    );
}

// --- TransformToVisual core test ------------------------------------------------------------

/// `transform_to_visual` includes layout offsets, render transforms and mirroring, and maps
/// ancestors, descendants and siblings.
#[test]
fn transform_to_visual_includes_offsets_transforms_and_mirroring() {
    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 50.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let border = fixed_border(0xFFFF_0000, 20.0, 10.0);
    support::set_f64(&border, PROP_CANVAS_LEFT, 10.0);
    support::set_f64(&border, PROP_CANVAS_TOP, 15.0);
    append(&canvas, &border);
    root.set_content(&canvas);
    root.layout().expect("layout");

    let to_canvas = UIElement::transform_to_visual(&border, Some(&canvas));
    assert_eq!((to_canvas.offset_x, to_canvas.offset_y), (10.0, 15.0));
    let to_border = UIElement::transform_to_visual(&canvas, Some(&border));
    assert_eq!((to_border.offset_x, to_border.offset_y), (-10.0, -15.0));
    let to_root = UIElement::transform_to_visual(&border, None);
    assert_eq!((to_root.offset_x, to_root.offset_y), (10.0, 15.0));
    let self_matrix = UIElement::transform_to_visual(&border, Some(&border));
    assert!(self_matrix.is_identity());
}

// --- Ported Given_CompositeTransform (Uno RuntimeTests) -------------------------------------

struct HostedTransform {
    _root: support::TestRoot,
    host: Strong<DependencyObject>,
    sut: Strong<DependencyObject>,
}

impl HostedTransform {
    fn matrix(&self) -> Matrix {
        UIElement::transform_to_visual(&self.sut, Some(&self.host))
    }
}

/// Hosts a 100x100 Border with the given RenderTransform and RenderTransformOrigin in a 300x300
/// Grid (`HostAndGetTransform` in Given_CompositeTransform.cs).
fn host_and_get_transform(
    render_transform: Strong<DependencyObject>,
    origin: (f64, f64),
) -> HostedTransform {
    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    );
    let host = Grid::create();
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    set_alignment(&sut, 0, 0);
    set_origin(&sut, origin.0, origin.1);
    set_render_transform(&sut, &render_transform);
    append(&host, &sut);
    root.set_content(&host);
    root.layout().expect("layout");
    HostedTransform {
        _root: root,
        host,
        sut,
    }
}

#[test]
fn when_only_local_center_no_origin_matches_rotate_transform() {
    let composite = CompositeTransform::create();
    CompositeTransform::set_center_x(&composite, 50.0).expect("CenterX");
    CompositeTransform::set_center_y(&composite, 50.0).expect("CenterY");
    CompositeTransform::set_rotation(&composite, 90.0).expect("Rotation");
    let composite = host_and_get_transform(composite, (0.0, 0.0));

    let rotate = RotateTransform::create();
    RotateTransform::set_center_x(&rotate, 50.0).expect("CenterX");
    RotateTransform::set_center_y(&rotate, 50.0).expect("CenterY");
    RotateTransform::set_angle(&rotate, 90.0).expect("Angle");
    let rotate = host_and_get_transform(rotate, (0.0, 0.0));

    for point in [(0.0, 0.0), (50.0, 50.0), (100.0, 100.0)] {
        let a = map_point(&composite.matrix(), point.0, point.1);
        let b = map_point(&rotate.matrix(), point.0, point.1);
        assert!(
            (a.0 - b.0).abs() <= 0.5 && (a.1 - b.1).abs() <= 0.5,
            "point {point:?}: composite {a:?} vs rotate {b:?}"
        );
    }
}

#[test]
fn when_rotation_and_origin_pivots_around_origin() {
    let transform = CompositeTransform::create();
    CompositeTransform::set_rotation(&transform, 90.0).expect("Rotation");
    let hosted = host_and_get_transform(transform, (0.5, 0.5));
    let matrix = hosted.matrix();
    assert_mapped(&matrix, (50.0, 50.0), (50.0, 50.0));
    assert_mapped(&matrix, (0.0, 0.0), (100.0, 0.0));
}

#[test]
fn when_skew_and_origin_pivots_around_origin() {
    let transform = CompositeTransform::create();
    CompositeTransform::set_skew_x(&transform, 30.0).expect("SkewX");
    let hosted = host_and_get_transform(transform, (0.5, 1.0));
    assert_mapped(&hosted.matrix(), (50.0, 100.0), (50.0, 100.0));
}

#[test]
fn when_scale_and_origin_pivots_around_origin() {
    let transform = CompositeTransform::create();
    CompositeTransform::set_scale_x(&transform, 0.5).expect("ScaleX");
    CompositeTransform::set_scale_y(&transform, 0.5).expect("ScaleY");
    let hosted = host_and_get_transform(transform, (1.0, 1.0));
    assert_mapped(&hosted.matrix(), (100.0, 100.0), (100.0, 100.0));
}

#[test]
fn when_origin_and_local_center_stack() {
    let transform = CompositeTransform::create();
    CompositeTransform::set_center_x(&transform, 10.0).expect("CenterX");
    CompositeTransform::set_center_y(&transform, 10.0).expect("CenterY");
    CompositeTransform::set_rotation(&transform, 90.0).expect("Rotation");
    let hosted = host_and_get_transform(transform, (0.5, 0.5));
    let matrix = hosted.matrix();
    assert_mapped(&matrix, (60.0, 60.0), (60.0, 60.0));
    assert_mapped(&matrix, (0.0, 0.0), (120.0, 0.0));
}

#[test]
fn when_only_translate_origin_is_irrelevant() {
    let at_zero = CompositeTransform::create();
    CompositeTransform::set_translate_x(&at_zero, 15.0).expect("TranslateX");
    CompositeTransform::set_translate_y(&at_zero, 20.0).expect("TranslateY");
    let at_zero = host_and_get_transform(at_zero, (0.0, 0.0));

    let at_arbitrary = CompositeTransform::create();
    CompositeTransform::set_translate_x(&at_arbitrary, 15.0).expect("TranslateX");
    CompositeTransform::set_translate_y(&at_arbitrary, 20.0).expect("TranslateY");
    let at_arbitrary = host_and_get_transform(at_arbitrary, (0.73, 0.41));

    for point in [(0.0, 0.0), (40.0, 60.0), (100.0, 100.0)] {
        let a = map_point(&at_zero.matrix(), point.0, point.1);
        let b = map_point(&at_arbitrary.matrix(), point.0, point.1);
        assert!(
            (a.0 - b.0).abs() <= 0.5 && (a.1 - b.1).abs() <= 0.5,
            "point {point:?}: {a:?} vs {b:?}"
        );
    }
}

#[test]
fn when_clock_hand_rotates_from_base() {
    // A 14x200 element with RenderTransformOrigin (0.5, 1) and a 180-degree CompositeTransform.
    // The upstream test uses a Rectangle shape; a Border has the same box and transform math.
    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 500.0,
        },
        1.0,
    );
    let host = Grid::create();
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&host, PROP_FRAMEWORKELEMENT_HEIGHT, 500.0);
    let sut = Border::create();
    set_background(&sut, 0xFFFF_FFFF);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 14.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    set_alignment(&sut, 0, 0);
    set_origin(&sut, 0.5, 1.0);
    let transform = CompositeTransform::create();
    CompositeTransform::set_rotation(&transform, 180.0).expect("Rotation");
    set_render_transform(&sut, &transform);
    append(&host, &sut);
    root.set_content(&host);
    root.layout().expect("layout");

    let matrix = UIElement::transform_to_visual(&sut, Some(&host));
    assert_mapped(&matrix, (7.0, 200.0), (7.0, 200.0));
    assert_mapped(&matrix, (7.0, 0.0), (7.0, 400.0));
}

#[test]
fn when_all_sub_transforms_honour_origin() {
    let transform = CompositeTransform::create();
    CompositeTransform::set_center_x(&transform, 10.0).expect("CenterX");
    CompositeTransform::set_center_y(&transform, 10.0).expect("CenterY");
    CompositeTransform::set_scale_x(&transform, 0.8).expect("ScaleX");
    CompositeTransform::set_scale_y(&transform, 0.8).expect("ScaleY");
    CompositeTransform::set_skew_x(&transform, 30.0).expect("SkewX");
    CompositeTransform::set_skew_y(&transform, 30.0).expect("SkewY");
    CompositeTransform::set_rotation(&transform, 30.0).expect("Rotation");
    CompositeTransform::set_translate_x(&transform, 15.0).expect("TranslateX");
    CompositeTransform::set_translate_y(&transform, 20.0).expect("TranslateY");
    let hosted = host_and_get_transform(transform, (0.5, 0.5));
    assert_mapped(&hosted.matrix(), (60.0, 60.0), (75.0, 80.0));
}

// --- Ported Given_Transform (Uno RuntimeTests) ----------------------------------------------

#[test]
fn when_transform_group_children_cleared_then_removed_child_collected() {
    let group = TransformGroup::create();
    let children = TransformGroup::children(&group).expect("Children");
    let child = ScaleTransform::create();
    ScaleTransform::set_scale_x(&child, 2.0).expect("ScaleX");
    let weak = child.downgrade();
    TransformCollection::append(&children, Value::Object(child)).expect("append");
    TransformCollection::clear(&children).expect("clear");
    assert!(
        weak.upgrade().is_none(),
        "a transform cleared from a TransformGroup is released"
    );

    let new_child = ScaleTransform::create();
    ScaleTransform::set_scale_x(&new_child, 3.0).expect("ScaleX");
    TransformCollection::append(&children, Value::Object(new_child.clone())).expect("append");
    ScaleTransform::set_scale_x(&new_child, 4.0).expect("ScaleX");
    match group.get_value(PropertyIndex(PROP_TRANSFORMGROUP_VALUE)) {
        Value::Struct(StructValue::Matrix(value)) => {
            assert_eq!(value.m11, 4.0, "the group follows a child added after Clear()");
        }
        other => panic!("TransformGroup.Value is a Matrix, got {other:?}"),
    }
}

#[test]
fn when_transform_shared_by_geometries_then_discarded_elements_collected() {
    let transform = TranslateTransform::create();
    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 100.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let mut element_refs = Vec::new();
    {
        let children = uno_element::Panel::children(&canvas).expect("canvas children");
        for index in 0..5 {
            let element = Border::create();
            set_background(&element, 0xFFFF_0000);
            support::set_f64(&element, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
            support::set_f64(&element, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
            support::set_f64(&element, PROP_CANVAS_LEFT, 0.0);
            support::set_f64(&element, PROP_CANVAS_TOP, f64::from(index) * 12.0);
            let geometry = rect_geometry(0.0, 0.0, 10.0, 10.0);
            geometry
                .set_value(
                    PropertyIndex(PROP_GEOMETRY_TRANSFORM),
                    Value::Object(transform.clone()),
                )
                .expect("Geometry.Transform");
            set_clip(&element, &geometry);
            element_refs.push(element.downgrade());
            uno_element::UIElementCollection::append(&children, Value::Object(element))
                .expect("append");
        }
    }
    root.set_content(&canvas);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    composition_target::frame(&root.content_root(), &factory, 0).expect("frame");

    uno_element::UIElementCollection::clear(&uno_element::Panel::children(&canvas).expect("children"))
        .expect("clear");
    for weak in &element_refs {
        assert!(
            weak.upgrade().is_none(),
            "a discarded element clipped by a geometry using a shared transform is released"
        );
    }

    // The clip shows the first 10 pixels of the element; moving the transform by 20 shows the
    // 20-30 range instead.
    let survivor = fixed_border(0xFFFF_0000, 40.0, 10.0);
    let geometry = rect_geometry(0.0, 0.0, 10.0, 10.0);
    geometry
        .set_value(
            PropertyIndex(PROP_GEOMETRY_TRANSFORM),
            Value::Object(transform.clone()),
        )
        .expect("Geometry.Transform");
    set_clip(&survivor, &geometry);
    append(&canvas, &survivor);

    let snapshot = composition_target::frame(&root.content_root(), &factory, 16_666_667)
        .expect("frame survivor");
    let mut target = factory.create_software_target(100, 100).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    assert!(is_red(pixel(&pixels, 100, 5, 5)), "clip shows the first 10 pixels");
    assert!(
        is_transparent(pixel(&pixels, 100, 25, 5)),
        "the clip hides x 10..40"
    );

    TranslateTransform::set_x(&transform, 20.0).expect("X");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 33_333_334)
        .expect("frame after transform change");
    let mut target = factory.create_software_target(100, 100).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    assert!(
        is_red(pixel(&pixels, 100, 25, 5)),
        "the moved clip shows x 20..30"
    );
    assert!(
        is_transparent(pixel(&pixels, 100, 5, 5)),
        "the moved clip hides x 0..20"
    );
}

#[test]
fn when_transform_shared_by_transform_groups_then_discarded_groups_collected() {
    let transform = ScaleTransform::create();
    ScaleTransform::set_scale_x(&transform, 2.0).expect("ScaleX");
    ScaleTransform::set_scale_y(&transform, 2.0).expect("ScaleY");

    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 100.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let mut group_refs = Vec::new();
    {
        let children = uno_element::Panel::children(&canvas).expect("children");
        for _ in 0..5 {
            let group = TransformGroup::create();
            let group_children = TransformGroup::children(&group).expect("group children");
            TransformCollection::append(&group_children, Value::Object(transform.clone()))
                .expect("append");
            group_refs.push(group.downgrade());
            let border = Border::create();
            set_background(&border, 0xFFFF_0000);
            support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
            support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
            set_render_transform(&border, &group);
            uno_element::UIElementCollection::append(&children, Value::Object(border))
                .expect("append");
        }
    }
    root.set_content(&canvas);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    uno_element::UIElementCollection::clear(&uno_element::Panel::children(&canvas).expect("children"))
        .expect("clear");
    for weak in &group_refs {
        assert!(
            weak.upgrade().is_none(),
            "a discarded TransformGroup holding a shared transform is released"
        );
    }

    let group = TransformGroup::create();
    let group_children = TransformGroup::children(&group).expect("group children");
    TransformCollection::append(&group_children, Value::Object(transform.clone())).expect("append");
    let survivor = Border::create();
    set_background(&survivor, 0xFFFF_0000);
    support::set_f64(&survivor, PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
    support::set_f64(&survivor, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    set_render_transform(&survivor, &group);
    append(&canvas, &survivor);

    let snapshot = composition_target::frame(&root.content_root(), &factory, 16_666_667)
        .expect("frame survivor");
    let mut target = factory.create_software_target(100, 100).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    assert!(is_red(pixel(&pixels, 100, 15, 5)), "scale 2 covers x 0..20");
    assert!(
        is_transparent(pixel(&pixels, 100, 25, 5)),
        "scale 2 does not reach x 25"
    );

    ScaleTransform::set_scale_x(&transform, 3.0).expect("ScaleX");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 33_333_334)
        .expect("frame after scale change");
    let mut target = factory.create_software_target(100, 100).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    assert!(
        is_red(pixel(&pixels, 100, 25, 5)),
        "the shared transform drives the surviving group after a change"
    );
}

// --- Ported Given_FrameworkElement_Opacity (Uno RuntimeTests) ------------------------------

#[test]
fn when_opacity() {
    // The upstream test screenshots a XAML control with text, a Border and an Image. The
    // translated tree (D-12) checks the same opacity blends with solid Borders over white.
    let white = fixed_border(0xFFFF_FFFF, 120.0, 40.0);
    let canvas = Canvas::create();
    support::set_f64(&canvas, PROP_FRAMEWORKELEMENT_WIDTH, 120.0);
    support::set_f64(&canvas, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);

    let full = fixed_border(0xFFFF_0000, 30.0, 20.0);
    let half = fixed_border(0xFFFF_0000, 30.0, 20.0);
    support::set_f64(&half, PROP_CANVAS_LEFT, 40.0);
    set_opacity(&half, 0.5);
    let faint = fixed_border(0xFFFF_0000, 30.0, 20.0);
    support::set_f64(&faint, PROP_CANVAS_LEFT, 80.0);
    set_opacity(&faint, 0.1);
    append(&canvas, &full);
    append(&canvas, &half);
    append(&canvas, &faint);
    Border::set_child(&white, Some(&canvas)).expect("Child");

    let pixels = render_root(white, 120.0, 40.0, 1.0);
    assert_pixel(&pixels, 120, 10, 10, [255, 0, 0], 1, "opacity 1.0 is pure red");
    assert_pixel(
        &pixels,
        120,
        50,
        10,
        [255, 128, 128],
        1,
        "opacity 0.5 red over white is #FFFF8080",
    );
    assert_pixel(
        &pixels,
        120,
        90,
        10,
        [255, 230, 230],
        1,
        "opacity 0.1 red over white is #FFFFE6E6",
    );
}

#[test]
fn when_opacity_inner() {
    // Nested opacities multiply: 0.5 * 0.5 = 0.25 red over white is #FFFFBFBF.
    let white = fixed_border(0xFFFF_FFFF, 80.0, 40.0);
    let parent = Canvas::create();
    support::set_f64(&parent, PROP_FRAMEWORKELEMENT_WIDTH, 80.0);
    support::set_f64(&parent, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    set_opacity(&parent, 0.5);
    let child = fixed_border(0xFFFF_0000, 30.0, 20.0);
    set_opacity(&child, 0.5);
    append(&parent, &child);
    let half = fixed_border(0xFFFF_0000, 30.0, 20.0);
    support::set_f64(&half, PROP_CANVAS_LEFT, 40.0);
    append(&parent, &half);
    Border::set_child(&white, Some(&parent)).expect("Child");

    let pixels = render_root(white, 80.0, 40.0, 1.0);
    assert_pixel(
        &pixels,
        80,
        10,
        10,
        [255, 191, 191],
        2,
        "nested 0.5 * 0.5 red over white is #FFFFBFBF",
    );
    assert_pixel(
        &pixels,
        80,
        50,
        10,
        [255, 128, 128],
        1,
        "an opaque child under a 0.5 parent layer blends once at 0.5",
    );
}

// --- Ported Given_UIElement.TransformToVisual (Uno RuntimeTests) ----------------------------

#[test]
fn when_transform_to_visual_with_margin() {
    let outer = Border::create();
    set_background(&outer, 0xFF3C_B371);
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    support::set_thickness(&outer, PROP_BORDER_PADDING, thickness(8.0));
    support::set_thickness(&outer, PROP_BORDER_BORDERTHICKNESS, thickness(2.0));

    let container = Border::create();
    set_background(&container, 0xFFE9_963A);
    container
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN),
            Value::Struct(StructValue::Thickness(margin(1.0, 3.0, 5.0, 7.0))),
        )
        .expect("Margin");
    support::set_thickness(&container, PROP_BORDER_BORDERTHICKNESS, thickness(23.0));
    support::set_thickness(&container, PROP_BORDER_PADDING, margin(11.0, 13.0, 17.0, 19.0));
    set_alignment(&container, 2, 2);

    let inner = Border::create();
    set_background(&inner, 0xFF00_006B);
    support::set_f64(&inner, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&inner, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    Border::set_child(&container, Some(&inner)).expect("container child");
    Border::set_child(&outer, Some(&container)).expect("outer child");

    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    );
    root.set_content(&outer);
    root.layout().expect("layout");

    let container_matrix = UIElement::transform_to_visual(&container, Some(&outer));
    let inner_matrix = UIElement::transform_to_visual(&inner, Some(&outer));
    let container_size = UIElement::render_size(&container);
    let inner_size = UIElement::render_size(&inner);
    let actual = format!(
        "{};{};{};{}|{};{};{};{}",
        container_matrix.offset_x,
        container_matrix.offset_y,
        container_size.width,
        container_size.height,
        inner_matrix.offset_x,
        inner_matrix.offset_y,
        inner_size.width,
        inner_size.height
    );
    assert_eq!(actual, "111;105;174;178|145;141;100;100");
}

#[test]
fn when_transform_to_visual_with_transform_origin() {
    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    );
    let test_root = Grid::create();
    support::set_f64(&test_root, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&test_root, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    set_alignment(&sut, 1, 1);
    set_origin(&sut, 0.5, 0.5);
    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 90.0).expect("Angle");
    set_render_transform(&sut, &rotate);
    append(&test_root, &sut);
    root.set_content(&test_root);
    root.layout().expect("layout");

    let matrix = UIElement::transform_to_visual(&sut, Some(&test_root));
    let (x, y) = map_point(&matrix, 1.0, 1.0);
    assert!((x - 154.0).abs() <= 0.01, "x is {x}, expected 154");
    assert!((y - 101.0).abs() <= 0.01, "y is {y}, expected 101");
}

#[test]
fn when_padded_element_then_transform_to_visual() {
    for (ha, va, expected_x, expected_y) in [(0i64, 0i64, 10.0, 10.0), (2, 2, 90.0, 90.0), (1, 1, 50.0, 50.0)] {
        let root = support::TestRoot::new(
            SizeF {
                width: 200.0,
                height: 200.0,
            },
            1.0,
        );
        let outer = Border::create();
        support::set_f64(&outer, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
        support::set_f64(&outer, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
        let sut = Border::create();
        support::set_thickness(&sut, PROP_FRAMEWORKELEMENT_MARGIN, thickness(10.0));
        support::set_thickness(&sut, PROP_BORDER_BORDERTHICKNESS, thickness(10.0));
        support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
        support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
        set_alignment(&sut, ha, va);
        Border::set_child(&outer, Some(&sut)).expect("child");
        root.set_content(&outer);
        root.layout().expect("layout");

        let matrix = UIElement::transform_to_visual(&sut, Some(&outer));
        let (x, y) = map_point(&matrix, 0.0, 0.0);
        assert!(
            (x - expected_x).abs() <= 1.0 && (y - expected_y).abs() <= 1.0,
            "alignment ({ha}, {va}): mapped ({x}, {y}), expected ({expected_x}, {expected_y})"
        );
    }
}

#[test]
fn when_not_in_live_visual_tree() {
    let inner = Border::create();
    support::set_thickness(&inner, PROP_FRAMEWORKELEMENT_MARGIN, thickness(10.0));
    support::set_f64(&inner, PROP_FRAMEWORKELEMENT_WIDTH, 150.0);
    support::set_f64(&inner, PROP_FRAMEWORKELEMENT_HEIGHT, 150.0);
    let outer = Border::create();
    set_alignment(&outer, 2, 3);
    Border::set_child(&outer, Some(&inner)).expect("outer child");
    let root = Grid::create();
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    support::set_thickness(&root, PROP_FRAMEWORKELEMENT_MARGIN, thickness(10.0));
    append(&root, &outer);

    let test_root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    );
    test_root.set_content(&root);
    test_root.layout().expect("layout");

    assert!(
        !UIElement::transform_to_visual(&inner, None).is_identity(),
        "inner to root is not identity while live"
    );
    assert!(
        !UIElement::transform_to_visual(&outer, None).is_identity(),
        "outer to root is not identity while live"
    );
    assert!(
        !UIElement::transform_to_visual(&root, None).is_identity(),
        "root to root is not identity while live"
    );
    assert!(
        !UIElement::transform_to_visual(&inner, Some(&outer)).is_identity(),
        "inner to outer is not identity while live"
    );
    assert!(
        !UIElement::transform_to_visual(&outer, Some(&root)).is_identity(),
        "outer to root is not identity while live"
    );

    test_root
        .content_root()
        .set_root_visual(None)
        .expect("detach content");
    assert!(UIElement::transform_to_visual(&inner, None).is_identity());
    assert!(UIElement::transform_to_visual(&outer, None).is_identity());
    assert!(UIElement::transform_to_visual(&root, None).is_identity());
    assert!(UIElement::transform_to_visual(&inner, Some(&outer)).is_identity());
    assert!(UIElement::transform_to_visual(&outer, Some(&root)).is_identity());
}

#[test]
fn when_render_transform_rearrange() {
    support::install_committed_fonts();
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let sut = TextBlock::create();
    TextBlock::set_text(&sut, Value::Str(Rc::from("AsdAsd"))).expect("Text");
    let transform = CompositeTransform::create();
    CompositeTransform::set_scale_x(&transform, 2.0).expect("ScaleX");
    CompositeTransform::set_scale_y(&transform, 2.0).expect("ScaleY");
    set_render_transform(&sut, &transform);
    root.set_content(&sut);
    root.layout().expect("layout");
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    composition_target::frame(&root.content_root(), &factory, 0).expect("frame");

    let before = UIElement::visual(&sut).transform_matrix();
    UIElement::invalidate_arrange(&sut);
    composition_target::frame(&root.content_root(), &factory, 16_666_667).expect("re-arrange");
    let after = UIElement::visual(&sut).transform_matrix();
    assert_eq!(
        before, after,
        "Visual.TransformMatrix should remain unchanged after re-arrange"
    );
}

// --- Ported Given_FlowDirection (Uno RuntimeTests) ------------------------------------------

struct RtlQuadrants {
    root_grid: Strong<DependencyObject>,
    grid: Strong<DependencyObject>,
    red: Strong<DependencyObject>,
    green: Strong<DependencyObject>,
    blue: Strong<DependencyObject>,
    yellow: Strong<DependencyObject>,
}

fn rtl_quadrants(grid_transform: Option<Strong<DependencyObject>>) -> RtlQuadrants {
    let root_grid = Grid::create();
    support::set_f64(&root_grid, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&root_grid, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let grid = two_by_two_grid(200.0, 200.0, true);
    if let Some(transform) = grid_transform {
        set_render_transform(&grid, &transform);
    }
    append(&root_grid, &grid);

    let make = |row: i32, column: i32, argb: u32| {
        let border = Border::create();
        set_background(&border, argb);
        border
            .set_value(PropertyIndex(PROP_UIELEMENT_USELAYOUTROUNDING), Value::Bool(false))
            .expect("UseLayoutRounding");
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
        border
            .set_value(PropertyIndex(PROP_GRID_ROW), Value::I32(row))
            .expect("Grid.Row");
        border
            .set_value(PropertyIndex(PROP_GRID_COLUMN), Value::I32(column))
            .expect("Grid.Column");
        border
    };
    let red = make(0, 0, 0xFFFF_0000);
    let green = make(0, 1, 0xFF00_FF00);
    let blue = make(1, 0, 0xFF00_00FF);
    let yellow = make(1, 1, 0xFFFF_FF00);
    append(&grid, &red);
    append(&grid, &green);
    append(&grid, &blue);
    append(&grid, &yellow);
    RtlQuadrants {
        root_grid,
        grid,
        red,
        green,
        blue,
        yellow,
    }
}

#[test]
fn when_rtl() {
    let RtlQuadrants {
        root_grid,
        grid,
        red,
        green,
        blue,
        yellow,
    } = rtl_quadrants(None);
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&root_grid);
    root.layout().expect("layout");

    // Children inherit the grid's RightToLeft, so they do not mirror individually.
    for child in [&red, &green, &blue, &yellow] {
        assert!(matches!(
            child.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION)),
            Value::Enum(1)
        ));
    }

    let pixels = render_test_root(&root, 200.0, 200.0, 1.0);
    assert_pixel(&pixels, 200, 150, 50, [255, 0, 0], 2, "red mirrored to top-right");
    assert_pixel(&pixels, 200, 50, 50, [0, 255, 0], 2, "green mirrored to top-left");
    assert_pixel(&pixels, 200, 150, 150, [0, 0, 255], 2, "blue mirrored to bottom-right");
    assert_pixel(&pixels, 200, 50, 150, [255, 255, 0], 2, "yellow mirrored to bottom-left");

    assert_matrix_string(
        &UIElement::transform_to_visual(&red, Some(&green)),
        "1,0,0,1,-100,0",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&red, Some(&yellow)),
        "1,0,0,1,-100,-100",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&red, Some(&blue)),
        "1,0,0,1,0,-100",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&green, Some(&red)),
        "1,0,0,1,100,0",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&green, Some(&yellow)),
        "1,0,0,1,0,-100",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&blue, Some(&red)),
        "1,0,0,1,0,100",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&yellow, Some(&green)),
        "1,0,0,1,0,100",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&red, Some(&grid)),
        "Identity",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&green, Some(&grid)),
        "1,0,0,1,100,0",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&yellow, Some(&grid)),
        "1,0,0,1,100,100",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&blue, Some(&grid)),
        "1,0,0,1,0,100",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&grid, None),
        "-1,0,0,1,200,0",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&red, None),
        "-1,0,0,1,200,0",
    );
}

#[test]
fn when_rtl_render_transform_translation() {
    let translate = TranslateTransform::create();
    TranslateTransform::set_x(&translate, 30.0).expect("X");
    TranslateTransform::set_y(&translate, 30.0).expect("Y");
    let RtlQuadrants {
        root_grid,
        grid,
        red,
        green,
        blue,
        yellow,
    } = rtl_quadrants(Some(translate));
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&root_grid);
    root.layout().expect("layout");

    // The RTL mirror negates the x translation.
    let pixels = render_test_root(&root, 200.0, 200.0, 1.0);
    assert_pixel(&pixels, 200, 60, 60, [0, 255, 0], 2, "green at x 30..130, y 30..130");
    assert_pixel(&pixels, 200, 160, 60, [255, 0, 0], 2, "red at x 130..200, y 30..130");
    assert_pixel(&pixels, 200, 160, 160, [0, 0, 255], 2, "blue at x 130..200, y 130..200");
    assert_pixel(&pixels, 200, 60, 160, [255, 255, 0], 2, "yellow at x 30..130, y 130..200");

    assert_matrix_string(
        &UIElement::transform_to_visual(&red, Some(&grid)),
        "Identity",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&green, Some(&grid)),
        "1,0,0,1,100,0",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&grid, None),
        "-1,0,0,1,170,30",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&red, None),
        "-1,0,0,1,170,30",
    );
    let _ = (blue, yellow);
}

#[test]
fn when_rtl_render_transform_scaling() {
    let scale = ScaleTransform::create();
    ScaleTransform::set_scale_x(&scale, 0.5).expect("ScaleX");
    ScaleTransform::set_scale_y(&scale, 0.5).expect("ScaleY");
    let RtlQuadrants {
        root_grid,
        grid,
        red,
        green,
        blue,
        yellow,
    } = rtl_quadrants(Some(scale));
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&root_grid);
    root.layout().expect("layout");

    let pixels = render_test_root(&root, 200.0, 200.0, 1.0);
    assert_pixel(&pixels, 200, 175, 25, [255, 0, 0], 2, "red scaled to x 150..200");
    assert_pixel(&pixels, 200, 125, 25, [0, 255, 0], 2, "green scaled to x 100..150");
    assert_pixel(&pixels, 200, 175, 75, [0, 0, 255], 2, "blue scaled to x 150..200, y 50..100");
    assert_pixel(&pixels, 200, 125, 75, [255, 255, 0], 2, "yellow scaled to x 100..150, y 50..100");

    assert_matrix_string(
        &UIElement::transform_to_visual(&grid, None),
        "-0.5,0,0,0.5,200,0",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&red, None),
        "-0.5,0,0,0.5,200,0",
    );
    let _ = (green, blue, yellow);
}

#[test]
fn when_rtl_render_transform_composite() {
    let composite = CompositeTransform::create();
    CompositeTransform::set_scale_x(&composite, 0.5).expect("ScaleX");
    CompositeTransform::set_scale_y(&composite, 0.5).expect("ScaleY");
    CompositeTransform::set_translate_x(&composite, 30.0).expect("TranslateX");
    CompositeTransform::set_translate_y(&composite, 30.0).expect("TranslateY");
    let RtlQuadrants {
        root_grid,
        grid,
        red,
        green,
        blue,
        yellow,
    } = rtl_quadrants(Some(composite));
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&root_grid);
    root.layout().expect("layout");

    let pixels = render_test_root(&root, 200.0, 200.0, 1.0);
    assert_pixel(&pixels, 200, 95, 55, [0, 255, 0], 2, "green at x 70..120, y 30..80");
    assert_pixel(&pixels, 200, 145, 55, [255, 0, 0], 2, "red at x 120..170, y 30..80");
    assert_pixel(&pixels, 200, 145, 105, [0, 0, 255], 2, "blue at x 120..170, y 80..130");
    assert_pixel(&pixels, 200, 95, 105, [255, 255, 0], 2, "yellow at x 70..120, y 80..130");

    assert_matrix_string(
        &UIElement::transform_to_visual(&red, Some(&green)),
        "1,0,0,1,-100,0",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&green, Some(&red)),
        "1,0,0,1,100,0",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&yellow, Some(&blue)),
        "1,0,0,1,100,0",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&red, Some(&grid)),
        "Identity",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&grid, None),
        "-0.5,0,0,0.5,170,30",
    );
    assert_matrix_string(
        &UIElement::transform_to_visual(&red, None),
        "-0.5,0,0,0.5,170,30",
    );
    let _ = (blue, yellow);
}

// --- Ported Given_Border clipping tests (the awaiting:03-19 sweep) --------------------------

#[test]
fn border_corner_radius_and_clip_clipping() {
    for use_null_background in [false, true] {
        let border = Border::create();
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 150.0);
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 150.0);
        set_corner_radius(&border, 50.0);
        border
            .set_value(
                PropertyIndex(PROP_BORDER_BORDERBRUSH),
                Value::Object(solid(0xFFFF_0000)),
            )
            .expect("BorderBrush");
        support::set_thickness(&border, PROP_BORDER_BORDERTHICKNESS, thickness(20.0));
        if !use_null_background {
            set_background(&border, 0xFF00_00FF);
        }
        let clip = rect_geometry(10.0, 10.0, 130.0, 130.0);
        set_clip(&border, &clip);
        let child = fixed_border(0xFF00_FF00, 150.0, 150.0);
        Border::set_child(&border, Some(&child)).expect("Child");

        let pixels = render_root(border, 150.0, 150.0, 1.0);
        for (x, y) in [(30u32, 30u32), (120, 30), (30, 120), (120, 120)] {
            assert_pixel(
                &pixels,
                150,
                x,
                y,
                [255, 0, 0],
                2,
                "the border ring shows at the content radius",
            );
        }
        for (x, y) in [(5u32, 75u32), (75, 5), (145, 75), (145, 145)] {
            assert!(
                is_transparent(pixel(&pixels, 150, x, y)),
                "the Clip rectangle cuts the border at ({x}, {y})"
            );
        }
    }
}

#[test]
fn border_corner_radius_content_clipping() {
    let outer = Border::create();
    set_background(&outer, 0xFF00_00FF);
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_WIDTH, 80.0);
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_HEIGHT, 80.0);
    let inner = Border::create();
    support::set_f64(&inner, PROP_FRAMEWORKELEMENT_WIDTH, 80.0);
    support::set_f64(&inner, PROP_FRAMEWORKELEMENT_HEIGHT, 80.0);
    set_corner_radius(&inner, 40.0);
    let content = fixed_border(0xFFFF_0000, 80.0, 80.0);
    Border::set_child(&inner, Some(&content)).expect("inner child");
    Border::set_child(&outer, Some(&inner)).expect("outer child");

    let pixels = render_root(outer, 80.0, 80.0, 1.0);
    for (x, y) in [(4u32, 4u32), (76, 4), (4, 76), (76, 76)] {
        assert_pixel(
            &pixels,
            80,
            x,
            y,
            [0, 0, 255],
            2,
            "the rounded inner border clips its red child at the corners",
        );
    }
    assert_pixel(&pixels, 80, 40, 40, [255, 0, 0], 2, "the centre is the red child");
}

#[test]
fn when_clip_and_corner_radius() {
    let border = fixed_border(0xFFFF_0000, 300.0, 300.0);
    set_corner_radius(&border, 50.0);
    let clip = rect_geometry(0.0, 0.0, 150.0, 150.0);
    set_clip(&border, &clip);

    let pixels = render_root(border, 300.0, 300.0, 1.0);
    assert!(
        !is_red(pixel(&pixels, 300, 10, 10)),
        "the corner radius cuts (10, 10)"
    );
    assert!(is_red(pixel(&pixels, 300, 20, 20)), "(20, 20) is inside the circle");
    assert!(is_red(pixel(&pixels, 300, 10, 148)), "(10, 148) is inside the clip");
    assert!(is_red(pixel(&pixels, 300, 148, 148)), "(148, 148) is inside the clip");
    assert!(is_red(pixel(&pixels, 300, 5, 148)), "(5, 148) is inside the clip");
    assert!(
        !is_red(pixel(&pixels, 300, 155, 155)),
        "the Clip rectangle ends at 150"
    );

    let mut min_x = u32::MAX;
    let mut min_y = u32::MAX;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    for y in 0..300u32 {
        for x in 0..300u32 {
            if is_red(pixel(&pixels, 300, x, y)) {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    let width = max_x - min_x + 1;
    let height = max_y - min_y + 1;
    assert!(
        (148..=150).contains(&width) && (148..=150).contains(&height),
        "red bounds are {width}x{height}, expected about 149x149"
    );
}

#[test]
fn when_clipped_with_transform_matrix() {
    let border = fixed_border(0xFFFF_0000, 100.0, 100.0);
    let clip = rect_geometry(0.0, 0.0, 100.0, 100.0);
    let translate = TranslateTransform::create();
    TranslateTransform::set_y(&translate, -50.0).expect("Y");
    clip.set_value(
        PropertyIndex(PROP_GEOMETRY_TRANSFORM),
        Value::Object(translate),
    )
    .expect("Geometry.Transform");
    set_clip(&border, &clip);

    let pixels = render_root(border, 100.0, 100.0, 1.0);
    assert!(is_red(pixel(&pixels, 100, 50, 25)), "the shifted clip keeps the top half");
    for y in 50..100u32 {
        for x in 0..100u32 {
            assert!(
                !is_red(pixel(&pixels, 100, x, y)),
                "no red below y=50 (found at ({x}, {y}))"
            );
        }
    }
}

#[test]
fn when_identical_border_is_inserted_before_another_then_both_render() {
    let white = fixed_border(0xFFFF_FFFF, 200.0, 40.0);
    let canvas = Canvas::create();
    support::set_f64(&canvas, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&canvas, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    let card = |left: f64| {
        let card = fixed_border(0xFFFF_0000, 40.0, 40.0);
        set_corner_radius(&card, 4.0);
        support::set_f64(&card, PROP_CANVAS_LEFT, left);
        card
    };
    append(&canvas, &card(120.0));
    Border::set_child(&white, Some(&canvas)).expect("Child");
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 40.0,
        },
        1.0,
    );
    root.set_content(&white);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    composition_target::frame(&root.content_root(), &factory, 0).expect("first frame");

    let children = uno_element::Panel::children(&canvas).expect("canvas children");
    uno_element::UIElementCollection::insert_at(&children, 0, Value::Object(card(20.0)))
        .expect("insert card");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 16_666_667)
        .expect("second frame");
    let mut target = factory.create_software_target(200, 40).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    assert!(is_red(pixel(&pixels, 200, 40, 20)), "the inserted card renders at x=20");
    assert!(is_red(pixel(&pixels, 200, 140, 20)), "the existing card renders at x=120");
    assert_pixel(
        &pixels,
        200,
        90,
        20,
        [255, 255, 255],
        2,
        "the gap between the cards stays white",
    );
}

#[test]
fn when_nested_rounded_clips_exceed_four() {
    let mut current = fixed_border(0xFFFF_0000, 100.0, 100.0);
    for _ in 0..4 {
        let wrapper = Border::create();
        support::set_f64(&wrapper, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
        support::set_f64(&wrapper, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
        set_corner_radius(&wrapper, 1.0);
        Border::set_child(&wrapper, Some(&current)).expect("child");
        current = wrapper;
    }
    let outer = Border::create();
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    set_corner_radius(&outer, 40.0);
    Border::set_child(&outer, Some(&current)).expect("outer child");

    let pixels = render_root(outer, 100.0, 100.0, 1.0);
    assert_pixel(&pixels, 100, 50, 50, [255, 0, 0], 2, "the centre is red");
    assert_pixel(&pixels, 100, 50, 3, [255, 0, 0], 2, "the top edge inside the outer clip is red");
    assert!(
        !is_red(pixel(&pixels, 100, 5, 5)),
        "the outermost rounded clip cuts the top-left corner"
    );
    assert!(
        !is_red(pixel(&pixels, 100, 94, 94)),
        "the outermost rounded clip cuts the bottom-right corner"
    );
}

#[test]
fn when_opaque_background_covers_target_but_parent_clip_cuts_it() {
    let outer = fixed_border(0xFFFF_FFFF, 100.0, 100.0);
    let root_grid = Grid::create();
    support::set_f64(&root_grid, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&root_grid, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    let clipped_grid = Grid::create();
    let clip = rect_geometry(0.0, 0.0, 50.0, 50.0);
    set_clip(&clipped_grid, &clip);
    let red = fixed_border(0xFFFF_0000, 100.0, 100.0);
    append(&clipped_grid, &red);
    append(&root_grid, &clipped_grid);
    let blue = fixed_border(0xFF00_00FF, 20.0, 20.0);
    append(&root_grid, &blue);
    Border::set_child(&outer, Some(&root_grid)).expect("Child");

    let pixels = render_root(outer, 100.0, 100.0, 1.0);
    assert_pixel(&pixels, 100, 10, 10, [255, 0, 0], 5, "red inside the parent clip");
    assert_pixel(&pixels, 100, 50, 50, [0, 0, 255], 5, "blue above the red child");
    assert!(
        !is_color(pixel(&pixels, 100, 80, 80), [255, 0, 0], 50),
        "the parent clip cuts the red background"
    );
    assert!(
        !is_color(pixel(&pixels, 100, 80, 10), [255, 0, 0], 50),
        "the parent clip cuts the red background on the right"
    );
}

#[test]
fn when_rendered_at_twice_the_scale_then_clipped_edges_stay_sharp() {
    let border = fixed_border(0xFFFF_0000, 300.0, 300.0);
    set_corner_radius(&border, 50.0);
    let clip = rect_geometry(0.0, 0.0, 150.0, 150.0);
    set_clip(&border, &clip);

    let pixels = render_root(border, 300.0, 300.0, 2.0);
    assert_pixel(&pixels, 600, 0, 200, [255, 0, 0], 5, "left edge is sharp at 2x");
    assert_pixel(&pixels, 600, 200, 0, [255, 0, 0], 5, "top edge is sharp at 2x");
    assert_pixel(&pixels, 600, 299, 200, [255, 0, 0], 5, "clip's right edge inside");
    assert_pixel(&pixels, 600, 200, 299, [255, 0, 0], 5, "clip's bottom edge inside");
    assert!(
        !is_red(pixel(&pixels, 600, 300, 200)),
        "pixel past the clip's right edge is not red"
    );
    assert!(
        !is_red(pixel(&pixels, 600, 200, 300)),
        "pixel past the clip's bottom edge is not red"
    );
}

#[test]
fn when_rotated_rounded_clip() {
    let outer = fixed_border(0xFFFF_FFFF, 200.0, 200.0);
    let clipped = Border::create();
    support::set_f64(&clipped, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&clipped, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    set_corner_radius(&clipped, 50.0);
    set_origin(&clipped, 0.5, 0.5);
    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 45.0).expect("Angle");
    set_render_transform(&clipped, &rotate);
    let child = fixed_border(0xFFFF_0000, 100.0, 100.0);
    Border::set_child(&clipped, Some(&child)).expect("child");
    Border::set_child(&outer, Some(&clipped)).expect("outer child");

    let pixels = render_root(outer, 200.0, 200.0, 1.0);
    assert_pixel(&pixels, 200, 100, 100, [255, 0, 0], 10, "centre is red");
    assert_pixel(&pixels, 200, 100, 58, [255, 0, 0], 10, "inside the rotated circle");
    assert!(
        !is_color(pixel(&pixels, 200, 108, 42), [255, 0, 0], 10),
        "the rotated circular clip cuts the square's tip"
    );
    assert!(
        !is_color(pixel(&pixels, 200, 42, 108), [255, 0, 0], 10),
        "the rotated circular clip cuts the other tip"
    );
}

// ---- zoomed content of a ScrollViewer (13-06) ----

/// A button-sized border at (30, 50) in content of 400 px in a view of 300 px.
fn zoomable_area() -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    use uno_element::{ContentControl, Control, ControlTemplate, ScrollContentPresenter, TemplateContext, TemplateFactory};
    fn presenter(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let presenter = ScrollContentPresenter::create();
        cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
        presenter
    }
    let target = fixed_border(0xFF00_0000, 40.0, 20.0);
    support::set_enum(&target, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&target, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(&target, PROP_FRAMEWORKELEMENT_MARGIN, margin(30.0, 50.0, 0.0, 0.0));
    let content = Grid::create();
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 400.0);
    support::append_child(&content, &target);
    let viewer = uno_element::scrolling::ScrollViewer::create();
    let template = ControlTemplate::create_for_target(viewer.type_index(), TemplateFactory::new(presenter));
    Control::set_template(&viewer, Some(&template)).expect("Template");
    ContentControl::set_content(&viewer, Value::Object(content)).expect("Content");
    support::set_f64(&viewer, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&viewer, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    support::set_enum(&viewer, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&viewer, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(&viewer, PROP_FRAMEWORKELEMENT_MARGIN, margin(100.0, 200.0, 0.0, 0.0));
    support::set_enum(&viewer, uno_meta::tables::PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, 1);
    support::set_enum(&viewer, uno_meta::tables::PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, 1);
    support::set_enum(&viewer, uno_meta::tables::PROP_SCROLLVIEWER_ZOOMMODE, 1);
    let page = Grid::create();
    support::append_child(&page, &viewer);
    let root = support::TestRoot::new(SizeF { width: 600.0, height: 600.0 }, 1.0);
    root.set_content(&page);
    root.layout().expect("layout");
    root.pump();
    (root, viewer, target)
}

fn zoom_to(root: &support::TestRoot, viewer: &Strong<DependencyObject>, offset: f64, zoom: f32) {
    use uno_element::scrolling::ScrollViewer;
    ScrollViewer::change_view_with_animation(viewer, Some(offset), Some(offset), Some(zoom), true).expect("ChangeView");
    root.pump();
    root.layout().expect("layout");
}

#[test]
fn transform_to_visual_knows_the_zoom() {
    let (root, viewer, target) = zoomable_area();
    let page = uno_element::VisualTreeHelper::get_parent(&viewer).expect("page");
    zoom_to(&root, &viewer, 20.0, 2.0);
    let there = UIElement::transform_to_visual(&target, Some(&page));
    // 100 + 2 * 30 - 20 and 200 + 2 * 50 - 20, twice as large.
    let expected = Matrix { m11: 2.0, m12: 0.0, m21: 0.0, m22: 2.0, offset_x: 140.0, offset_y: 280.0 };
    assert_eq!(there, expected, "from the element to the page");
    let back = UIElement::transform_to_visual(&page, Some(&target));
    let (x, y) = (180.0, 320.0);
    let start = (x * back.m11 + back.offset_x, y * back.m22 + back.offset_y);
    assert_eq!(start, (20.0, 20.0), "from the page to the element");
}

/// At zoom 1 nothing is multiplied, so every matrix is what it was, to the last bit.
#[test]
fn zoom_one_leaves_the_matrices_alone() {
    let (root, viewer, target) = zoomable_area();
    let transform = ScaleTransform::create();
    ScaleTransform::set_scale_x(&transform, 1.1).expect("ScaleX");
    ScaleTransform::set_scale_y(&transform, 0.7).expect("ScaleY");
    set_render_transform(&target, &transform);
    root.layout().expect("layout");
    let before = UIElement::transform_to_visual(&target, None);
    assert_eq!((before.m11, before.m22), (f64::from(1.1_f32), f64::from(0.7_f32)));
    assert_eq!((before.offset_x, before.offset_y), (130.0, 250.0));
    zoom_to(&root, &viewer, 0.0, 2.0);
    assert_ne!(UIElement::transform_to_visual(&target, None), before);
    zoom_to(&root, &viewer, 0.0, 1.0);
    assert_eq!(UIElement::transform_to_visual(&target, None), before);
}
