//! Shape and geometry tests (LAYT-07, plan 03-21): Shape stretch/stroke layout against the Uno
//! oracle at four scales, stroke styles and painting, the Geometry family, and the translated Uno
//! shape tests.
//!
//! Ported upstream tests cite their Uno source; trees built from XAML in Uno are built in Rust
//! code with the same asserts (D-12).

mod support;

use std::collections::HashMap;

use uno_base::Strong;
use uno_element::automation::{FrameworkElementAutomationPeer, window_root_children};
use uno_element::{
    Border, Canvas, DoubleCollection, Ellipse, EllipseGeometry, Geometry, GeometryCollections,
    GeometryGroup, Grid, Line, MatrixTransform, Panel, Path, PathFigure, PathGeometry,
    PathSegments, Polygon, Polyline, Rectangle, RectangleGeometry, RotateTransform,
    TranslateTransform, UIElement, UIElementCollection, Viewbox, composition_target,
    tight_bounds,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_CORNERRADIUS, PROP_CANVAS_LEFT, PROP_CANVAS_TOP,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_GEOMETRYGROUP_FILLRULE, PROP_GEOMETRY_TRANSFORM, PROP_GRID_PADDING,
    PROP_LINESEGMENT_POINT, PROP_LINE_X1, PROP_LINE_X2, PROP_LINE_Y1, PROP_LINE_Y2,
    PROP_PANEL_BACKGROUND, PROP_PATHGEOMETRY_FILLRULE, PROP_PATH_DATA, PROP_POLYGON_FILLRULE,
    PROP_RECTANGLE_RADIUSX, PROP_RECTANGLE_RADIUSY, PROP_SHAPE_FILL, PROP_SHAPE_STRETCH,
    PROP_SHAPE_STROKE, PROP_SHAPE_STROKEDASHARRAY, PROP_SHAPE_STROKEDASHCAP,
    PROP_SHAPE_STROKETHICKNESS, PROP_UIELEMENT_RENDERTRANSFORM,
    TYPE_POLYBEZIERSEGMENT, TYPE_POLYLINESEGMENT, TYPE_POLYQUADRATICBEZIERSEGMENT,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, CornerRadius, Matrix, Point, Rect, RectF, Size, SizeF, Thickness};

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 1.75];

/// `shapes-stretch` (tools/oracles/layout-oracle/Scenes/ShapeScenes.cs): the stretch modes and
/// fixed/auto measure modes, in scene order.
const STRETCHES: [(&str, i64); 4] = [("none", 0), ("fill", 1), ("uniform", 2), ("uniformtofill", 3)];

fn color(argb: u32) -> Color {
    Color {
        a: (argb >> 24) as u8,
        r: (argb >> 16) as u8,
        g: (argb >> 8) as u8,
        b: argb as u8,
    }
}

fn solid(argb: u32) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color(argb))),
        )
        .expect("SolidColorBrush.Color");
    brush
}

fn set_brush(element: &DependencyObject, property: u32, brush: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(property), Value::Object(brush.clone()))
        .expect("brush property");
}

/// Fill gray, Stroke black, StrokeThickness 3.5 and `stretch` (the scene's common setup).
fn style_shape(shape: &DependencyObject, stretch: i64) {
    shape
        .set_value(PropertyIndex(PROP_SHAPE_STRETCH), Value::Enum(stretch))
        .expect("Stretch");
    set_brush(shape, PROP_SHAPE_FILL, &solid(0xFF80_8080));
    set_brush(shape, PROP_SHAPE_STROKE, &solid(0xFF00_0000));
    support::set_f64(shape, PROP_SHAPE_STROKETHICKNESS, 3.5);
}

/// Builds one scene row (`kind`) the way `ShapesStretchScene.Build` does.
fn build_row(
    scale: f32,
    row: usize,
    kind: &str,
    create: fn() -> Strong<DependencyObject>,
) -> (support::TestRoot, HashMap<String, Strong<DependencyObject>>) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 240.0,
        },
        scale,
    );
    let panel = support::slot_panel::create();
    let mut nodes = HashMap::new();
    for (s, (stretch_name, stretch)) in STRETCHES.iter().enumerate() {
        for mode in 0..2 {
            let auto = mode == 1;
            let shape = create();
            style_shape(&shape, *stretch);
            let available = if auto {
                SizeF {
                    width: f32::INFINITY,
                    height: f32::INFINITY,
                }
            } else {
                SizeF {
                    width: 40.0,
                    height: 30.0,
                }
            };
            let slot = RectF {
                x: ((s * 2 + mode) * 50) as f32,
                y: (row * 40) as f32,
                width: 40.0,
                height: 30.0,
            };
            let name = format!("{kind}_{stretch_name}_{}", if auto { "auto" } else { "fixed" });
            nodes.insert(name, shape.clone());
            support::slot_panel::add(&panel, shape, available, slot);
        }
    }
    root.set_content(&panel);
    (root, nodes)
}

/// A WinUI-value override of a node's desired size and/or offset.
type Override = (Option<(f32, f32)>, Option<(f32, f32)>);

/// D-02 (tracking/deviations/03-21-shapes.md): where the WinUI `f32` chain and Uno's `f64`
/// layout disagree by a device pixel, the test asserts the WinUI value.
///
/// - Desired sizes at 125%/175% for absolute shapes measured in the fixed 40x30 slot: WinUI's
///   `CFrameworkElement::MeasureCore` floors the available size to device pixels before
///   `MeasureOverride` (framework.cpp:1544-1567: `30 * 1.25 = 37.5 -> 37 -> 29.6`); Uno's
///   `FrameworkElement.MeasureCore` (FrameworkElement.Layout.cs:301-315) does not, so Uno's
///   Fill/Uniform/UniformToFill shapes size to the unfloored 30 and round up to 30.4.
/// - Offsets at 150%/175% for two Uniform shapes: the centring offset lands exactly on a
///   half device pixel; `f32` (WinUI `XFLOAT`) rounds it up, Uno's `f64` lands just below.
fn winui_override(scale: f32, name: &str) -> Override {
    match (scale, name) {
        (1.25, "polygon_fill_fixed" | "polyline_fill_fixed" | "line_fill_fixed" | "path_fill_fixed")
        | (1.25, "line_uniformtofill_fixed" | "path_uniformtofill_fixed") => (Some((40.0, 29.6)), None),
        (1.25, "polygon_uniform_fixed") => (Some((36.8, 29.6)), Some((200.8, 160.0))),
        (1.25, "polyline_uniform_fixed") => (Some((35.2, 29.6)), None),
        (1.75, "polygon_fill_fixed" | "polyline_fill_fixed" | "line_fill_fixed" | "path_fill_fixed")
        | (1.75, "line_uniformtofill_fixed" | "path_uniformtofill_fixed") => (Some((40.0, 29.714_285)), None),
        (1.75, "polygon_uniform_fixed") => (Some((37.142_857, 29.714_285)), None),
        (1.75, "polyline_uniform_fixed") => (Some((35.428_57, 29.714_285)), None),
        (1.5, "line_uniform_auto") => (None, Some((250.0, 82.666_664))),
        (1.5, "line_uniform_fixed") => (None, Some((200.0, 82.666_664))),
        (1.75, "path_uniform_auto") => (None, Some((250.285_72, 202.857_15))),
        (1.75, "path_uniform_fixed") => (None, Some((200.0, 202.857_15))),
        _ => (None, None),
    }
}

fn assert_row_matches_oracle(row: usize, kind: &str, create: fn() -> Strong<DependencyObject>) {
    for scale in SCALES {
        let oracle = support::oracle("shapes-stretch", scale);
        let (root, nodes) = build_row(scale, row, kind, create);
        root.layout().expect("layout pass");
        for (name, shape) in &nodes {
            let (desired, offset) = winui_override(scale, name);
            support::assert_node_override(shape, &oracle, name, scale, desired, None, offset);
        }
    }
}

fn rounded_rectangle() -> Strong<DependencyObject> {
    let rectangle = Rectangle::create();
    support::set_f64(&rectangle, PROP_RECTANGLE_RADIUSX, 4.0);
    support::set_f64(&rectangle, PROP_RECTANGLE_RADIUSY, 4.0);
    rectangle
}

/// Rectangle with Stretch None/Fill/Uniform/UniformToFill, fixed and auto, matches Uno's layout
/// at 100/125/150/175% (`MeasureRelativeShape`/`ArrangeRelativeShape`).
#[test]
fn rectangle_matches_oracle() {
    assert_row_matches_oracle(0, "rect", rounded_rectangle);
}

fn ellipse() -> Strong<DependencyObject> {
    Ellipse::create()
}

fn line() -> Strong<DependencyObject> {
    let line = Line::create();
    support::set_f64(&line, PROP_LINE_X1, 2.0);
    support::set_f64(&line, PROP_LINE_Y1, 3.0);
    support::set_f64(&line, PROP_LINE_X2, 30.0);
    support::set_f64(&line, PROP_LINE_Y2, 20.0);
    line
}

fn add_points(collection: &DependencyObject, points: &[(f64, f64)]) {
    for &(x, y) in points {
        GeometryCollections::append(collection, Value::Struct(StructValue::Point(Point { x, y })))
            .expect("append point");
    }
}

fn polyline() -> Strong<DependencyObject> {
    let shape = Polyline::create();
    add_points(&Polyline::points(&shape).expect("points"), &[(2.0, 2.0), (15.0, 25.0), (30.0, 5.0)]);
    shape
}

fn polygon() -> Strong<DependencyObject> {
    let shape = Polygon::create();
    add_points(&Polygon::points(&shape).expect("points"), &[(2.0, 2.0), (30.0, 4.0), (16.0, 24.0)]);
    shape
}

/// `ShapesStretchScene.PathMarkupText`.
const SCENE_PATH_MARKUP: &str = "M2,2 L30,2 A8,8 0 0 1 30,18 Q16,26 2,18 Z";

fn markup_path() -> Strong<DependencyObject> {
    let shape = Path::create();
    Path::set_data_markup(&shape, SCENE_PATH_MARKUP).expect("markup");
    shape
}

#[test]
fn ellipse_matches_oracle() {
    assert_row_matches_oracle(1, "ellipse", ellipse);
}

#[test]
fn line_matches_oracle() {
    assert_row_matches_oracle(2, "line", line);
}

#[test]
fn polyline_matches_oracle() {
    assert_row_matches_oracle(3, "polyline", polyline);
}

#[test]
fn polygon_matches_oracle() {
    assert_row_matches_oracle(4, "polygon", polygon);
}

/// The Path row: Data from markup (arc and quadratic, tight bounds without control points).
#[test]
fn path_markup_matches_oracle() {
    assert_row_matches_oracle(5, "path", markup_path);
}

/// Renders the root's current frame into a fresh software target and returns RGBA pixels.
fn render(root: &support::TestRoot, factory: &SkiaDrawingFactory, width: u32, height: u32) -> Vec<u8> {
    let snapshot = composition_target::frame(&root.content_root(), factory, 0).expect("frame");
    let mut target = factory
        .create_software_target(width, height)
        .expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    target.read_pixels()
}

fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

/// A filled, stroked Rectangle paints its fill inside and its stroke on the edge: the stroke
/// (StrokeThickness 4) is centred on the outline inset by half the stroke, so it covers the
/// outer 4 pixels (`ArrangeRelativeShape` + `CompositionSpriteShape.Paint`).
#[test]
fn rectangle_fill_and_stroke_pixels() {
    let root = support::TestRoot::new(
        SizeF {
            width: 40.0,
            height: 30.0,
        },
        1.0,
    );
    let rectangle = Rectangle::create();
    support::set_f64(&rectangle, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&rectangle, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    set_brush(&rectangle, PROP_SHAPE_FILL, &solid(0xFF00_8000));
    set_brush(&rectangle, PROP_SHAPE_STROKE, &solid(0xFFFF_0000));
    support::set_f64(&rectangle, PROP_SHAPE_STROKETHICKNESS, 4.0);
    root.set_content(&rectangle);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let pixels = render(&root, &factory, 40, 30);
    assert_eq!(pixel(&pixels, 40, 20, 15), [0, 128, 0, 255], "fill inside");
    assert_eq!(pixel(&pixels, 40, 1, 15), [255, 0, 0, 255], "stroke on the left edge");
    assert_eq!(pixel(&pixels, 40, 20, 2), [255, 0, 0, 255], "stroke on the top edge");
    assert_eq!(pixel(&pixels, 40, 38, 28), [255, 0, 0, 255], "stroke at the bottom-right corner");
    assert_eq!(pixel(&pixels, 40, 5, 5), [0, 128, 0, 255], "fill just inside the stroke");
}

/// With no Stroke the fill covers the whole rectangle (the stroke thickness counts only when
/// `Stroke` is set, WinUI `CShape::GetStrokeThickness`).
#[test]
fn rectangle_without_stroke_fills_to_the_edge() {
    let root = support::TestRoot::new(
        SizeF {
            width: 20.0,
            height: 20.0,
        },
        1.0,
    );
    let rectangle = Rectangle::create();
    set_brush(&rectangle, PROP_SHAPE_FILL, &solid(0xFF00_00FF));
    support::set_f64(&rectangle, PROP_SHAPE_STROKETHICKNESS, 6.0);
    root.set_content(&rectangle);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let pixels = render(&root, &factory, 20, 20);
    assert_eq!(pixel(&pixels, 20, 0, 0), [0, 0, 255, 255]);
    assert_eq!(pixel(&pixels, 20, 19, 19), [0, 0, 255, 255]);
}

/// Settings Dark RadioButton ring (08-42 T6). Check the reference equator and isolate
/// the white stroke's contribution at every pixel, including the off-equator edges where
/// the catalog still differs from the Uno capture.
#[test]
fn ellipse_stroke_edge_does_not_bleed_fill() {
    support::slot_panel::clear();
    let root = window(44.0, 44.0, 1.0);
    let panel = support::slot_panel::create();
    let ellipse = Ellipse::create();
    set_enum(&ellipse, PROP_SHAPE_STRETCH, 1); // Fill
    set_brush(&ellipse, PROP_SHAPE_FILL, &solid(0x1900_0000));
    set_brush(&ellipse, PROP_SHAPE_STROKE, &solid(0x8BFF_FFFF));
    support::set_f64(&ellipse, PROP_SHAPE_STROKETHICKNESS, 1.0);
    support::slot_panel::add(
        &panel,
        ellipse.clone(),
        SizeF { width: 20.0, height: 20.0 },
        RectF { x: 10.5, y: 10.5, width: 20.0, height: 20.0 },
    );
    root.set_content(&panel);

    // The frame renders (and lays out) the tree first: the half-pixel slot rounds to the device
    // grid, and the ring's phase is part of the fixture.
    let pixels = render(&root, &factory(), 44, 44);
    let arranged = support::arranged_rect(&ellipse);
    assert_eq!((arranged.x, arranged.y, arranged.width, arranged.height), (11.0, 11.0, 20.0, 20.0));

    // The equator row (the oval centre sits at y=21): measured reference values.
    assert_eq!(pixel(&pixels, 44, 10, 21), [0, 0, 0, 0], "outside the ring");
    assert_eq!(pixel(&pixels, 44, 11, 21), [245, 245, 245, 130], "outer band pixel");
    assert_eq!(pixel(&pixels, 44, 12, 21), [92, 92, 92, 36], "stroke-over-fill blend");
    for x in 13..=28 {
        assert_eq!(pixel(&pixels, 44, x, 21), [0, 0, 0, 25], "pure fill at x={x}");
    }
    assert_eq!(pixel(&pixels, 44, 29, 21), [92, 92, 92, 36], "blend on the right");
    assert_eq!(pixel(&pixels, 44, 30, 21), [245, 245, 245, 130], "outer band on the right");
    assert_eq!(pixel(&pixels, 44, 31, 21), [0, 0, 0, 0], "outside the ring on the right");

    // With a black fill, each premultiplied colour channel comes entirely from the white
    // stroke. Compare with the same stroke on transparent so the check works even where
    // Skia gives the stroke just one unit of coverage (e.g. catalog (30,64) here at (17,13)).
    set_brush(&ellipse, PROP_SHAPE_FILL, &solid(0));
    let stroke = render(&root, &factory(), 44, 44);
    assert_eq!(pixel(&stroke, 44, 21, 21), [0; 4], "the second frame has no fill");
    for y in 11..=30 {
        for x in 11..=30 {
            let [r, g, b, a] = pixel(&pixels, 44, x, y);
            let rgb = [r, g, b].map(|c| (u16::from(c) * u16::from(a) + 127) / 255);
            let alpha = pixel(&stroke, 44, x, y)[3];
            assert_eq!(rgb, [u16::from(alpha); 3], "stroke contribution at ({x},{y})");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Helpers for the pixel tests.
// ---------------------------------------------------------------------------------------------

const RED: u32 = 0xFFFF_0000;
const WHITE: u32 = 0xFFFF_FFFF;
const BLACK: u32 = 0xFF00_0000;
const BLUE: u32 = 0xFF00_00FF;
const GREEN: u32 = 0xFF00_8000;

fn rgba(argb: u32) -> [u8; 4] {
    [(argb >> 16) as u8, (argb >> 8) as u8, argb as u8, (argb >> 24) as u8]
}

fn is_color(actual: [u8; 4], argb: u32, tolerance: i32) -> bool {
    actual
        .iter()
        .zip(rgba(argb))
        .all(|(a, e)| (i32::from(*a) - i32::from(e)).abs() <= tolerance)
}

/// A rendered frame (RGBA, row-major) with Uno `ImageAssert`-style queries.
struct Shot {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
}

impl Shot {
    fn take(root: &support::TestRoot, factory: &SkiaDrawingFactory, width: u32, height: u32) -> Shot {
        Shot {
            pixels: render(root, factory, width, height),
            width,
            height,
        }
    }

    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        pixel(&self.pixels, self.width, x, y)
    }

    /// `ImageAssert.HasColorAt`.
    fn has(&self, x: u32, y: u32, argb: u32, tolerance: i32) -> bool {
        is_color(self.at(x, y), argb, tolerance)
    }

    /// `ImageAssert.GetColorBounds`: `(left, top, right - left, bottom - top)` of the pixels within
    /// `tolerance` of `argb`.
    fn color_bounds(&self, argb: u32, tolerance: i32) -> Option<(u32, u32, u32, u32)> {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (u32::MAX, u32::MAX, 0, 0);
        for y in 0..self.height {
            for x in 0..self.width {
                if is_color(self.at(x, y), argb, tolerance) {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }
        (min_x != u32::MAX).then(|| (min_x, min_y, max_x - min_x, max_y - min_y))
    }
}

fn factory() -> SkiaDrawingFactory {
    SkiaDrawingFactory::load_default().expect("load skia")
}

fn window(width: f32, height: f32, scale: f32) -> support::TestRoot {
    support::TestRoot::new(SizeF { width, height }, scale)
}

fn append_child(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

fn set_size(element: &DependencyObject, width: f64, height: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    element
        .set_value(PropertyIndex(property), Value::Enum(value))
        .expect("enum property");
}

fn set_thickness(element: &DependencyObject, property: u32, left: f64, top: f64, right: f64, bottom: f64) {
    element
        .set_value(
            PropertyIndex(property),
            Value::Struct(StructValue::Thickness(Thickness {
                left,
                top,
                right,
                bottom,
            })),
        )
        .expect("thickness property");
}

fn grid_with_background(width: f64, height: f64, argb: u32) -> Strong<DependencyObject> {
    let grid = Grid::create();
    set_size(&grid, width, height);
    set_brush(&grid, PROP_PANEL_BACKGROUND, &solid(argb));
    grid
}

fn point(x: f64, y: f64) -> Value {
    Value::Struct(StructValue::Point(Point { x, y }))
}

fn set_object(element: &DependencyObject, property: u32, value: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(property), Value::Object(value.clone()))
        .expect("object property");
}

fn rectangle_geometry(rect: Rect) -> Strong<DependencyObject> {
    let geometry = RectangleGeometry::create();
    RectangleGeometry::set_rect(&geometry, rect).expect("Rect");
    geometry
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn translate(x: f64, y: f64) -> Strong<DependencyObject> {
    let transform = TranslateTransform::create();
    TranslateTransform::set_x(&transform, x).expect("X");
    TranslateTransform::set_y(&transform, y).expect("Y");
    transform
}

fn append_segment(figure: &DependencyObject, segment: Strong<DependencyObject>) {
    let segments = PathFigure::segments(figure).expect("segments");
    GeometryCollections::append(&segments, Value::Object(segment)).expect("append segment");
}

/// A `PathFigure` from `start` through `LineSegment`s to `points`.
fn line_figure(start: (f64, f64), points: &[(f64, f64)], is_filled: bool) -> Strong<DependencyObject> {
    let figure = PathFigure::with(Point { x: start.0, y: start.1 }, false, is_filled).expect("figure");
    for &(x, y) in points {
        append_segment(&figure, PathSegments::line(Point { x, y }).expect("line segment"));
    }
    figure
}

fn path_geometry(figures: &[Strong<DependencyObject>]) -> Strong<DependencyObject> {
    let geometry = PathGeometry::create();
    let collection = PathGeometry::figures(&geometry).expect("figures");
    for figure in figures {
        GeometryCollections::append(&collection, Value::Object(figure.clone())).expect("append figure");
    }
    geometry
}

fn parse(markup: &str) -> Strong<DependencyObject> {
    PathGeometry::parse(markup).expect("valid path markup")
}

fn measure(element: &Strong<DependencyObject>, width: f32, height: f32) -> SizeF {
    UIElement::measure(element, SizeF { width, height });
    UIElement::desired_size(element)
}

// ---------------------------------------------------------------------------------------------
// Plan behaviours (03-21 Task 2).
// ---------------------------------------------------------------------------------------------

/// Path markup "M0,0 L10,0 A5,5 0 0 1 10,10 Z" and the same PathGeometry built from objects have
/// the same path and (tight) bounds: the arc bulges to x = 15.
#[test]
fn path_markup_and_object_geometry_have_equal_bounds() {
    let markup = parse("M0,0 L10,0 A5,5 0 0 1 10,10 Z");
    let figure = PathFigure::with(Point { x: 0.0, y: 0.0 }, true, true).expect("figure");
    append_segment(&figure, PathSegments::line(Point { x: 10.0, y: 0.0 }).expect("line"));
    append_segment(
        &figure,
        PathSegments::arc(
            Point { x: 10.0, y: 10.0 },
            Size {
                width: 5.0,
                height: 5.0,
            },
            0.0,
            false,
            true,
        )
        .expect("arc"),
    );
    let objects = path_geometry(&[figure]);
    let expected = RectF {
        x: 0.0,
        y: 0.0,
        width: 15.0,
        height: 10.0,
    };
    assert_eq!(Geometry::bounds(&markup), expected);
    assert_eq!(Geometry::bounds(&objects), expected);
    assert_eq!(Geometry::path(&markup), Geometry::path(&objects));
}

/// A five-point star: EvenOdd leaves the inner pentagon unfilled, Nonzero fills it (WinUI
/// `CPolygon` passes `FillRule` to its geometry).
#[test]
fn polygon_even_odd_leaves_hole_and_nonzero_fills_it() {
    for (rule, centre_filled) in [(0, false), (1, true)] {
        let root = window(40.0, 40.0, 1.0);
        let polygon = Polygon::create();
        add_points(
            &Polygon::points(&polygon).expect("points"),
            &[(20.0, 0.0), (32.0, 38.0), (0.0, 14.0), (40.0, 14.0), (8.0, 38.0)],
        );
        set_brush(&polygon, PROP_SHAPE_FILL, &solid(RED));
        set_enum(&polygon, PROP_POLYGON_FILLRULE, rule);
        root.set_content(&polygon);
        let shot = Shot::take(&root, &factory(), 40, 40);
        assert_eq!(shot.has(20, 20, RED, 0), centre_filled, "centre with FillRule {rule}");
        assert!(shot.has(20, 6, RED, 0), "star point filled with FillRule {rule}");
    }
}

fn dashed_line(dashes: &[f64], dash_cap: i64) -> (support::TestRoot, Strong<DependencyObject>) {
    let root = window(40.0, 10.0, 1.0);
    let line = Line::create();
    support::set_f64(&line, PROP_LINE_X1, 0.0);
    support::set_f64(&line, PROP_LINE_Y1, 5.0);
    support::set_f64(&line, PROP_LINE_X2, 40.0);
    support::set_f64(&line, PROP_LINE_Y2, 5.0);
    set_brush(&line, PROP_SHAPE_STROKE, &solid(BLACK));
    support::set_f64(&line, PROP_SHAPE_STROKETHICKNESS, 4.0);
    set_object(&line, PROP_SHAPE_STROKEDASHARRAY, &DoubleCollection::from_values(dashes));
    set_enum(&line, PROP_SHAPE_STROKEDASHCAP, dash_cap);
    root.set_content(&line);
    (root, line)
}

/// `StrokeDashArray` [2, 1] is in multiples of `StrokeThickness` (4): 8 px dashes, 4 px gaps
/// (Uno `UpdateStrokeDashArray`). Round dash caps extend each dash by half the thickness at both
/// ends, closing the 4 px gaps.
#[test]
fn line_dash_array_is_in_stroke_thickness_units() {
    let (root, _line) = dashed_line(&[2.0, 1.0], 0);
    let shot = Shot::take(&root, &factory(), 40, 10);
    assert!(shot.has(4, 5, BLACK, 0), "first dash");
    assert!(!shot.has(10, 5, BLACK, 60), "first gap (8..12)");
    assert!(shot.has(14, 5, BLACK, 0), "second dash (12..20)");
    assert!(!shot.has(22, 5, BLACK, 60), "second gap (20..24)");

    assert!(!shot.has(9, 5, BLACK, 60), "flat caps end the dash at 8");

    // Round caps: the dash 0..8 gets a half-disc of radius 2 reaching x = 10.
    let (root, _line) = dashed_line(&[2.0, 1.0], 2);
    let shot = Shot::take(&root, &factory(), 40, 10);
    assert!(shot.has(9, 5, BLACK, 60), "round dash cap covers x = 9 (antialiased rim)");
}

/// T-03-47: an all-zero dash array strokes solid (no zero-length dash loop).
#[test]
fn line_dash_all_zero_array_strokes_solid() {
    let (root, _line) = dashed_line(&[0.0, 0.0], 0);
    let shot = Shot::take(&root, &factory(), 40, 10);
    for x in [2, 10, 22, 37] {
        assert!(shot.has(x, 5, BLACK, 0), "solid stroke at x = {x}");
    }
}

/// A GeometryGroup of two concentric circles fills with the group's FillRule: EvenOdd leaves a
/// hole in the middle, Nonzero fills it.
#[test]
fn geometry_group_combines_children_with_its_fill_rule() {
    for (rule, centre_filled) in [(0, false), (1, true)] {
        let root = window(40.0, 40.0, 1.0);
        let group = GeometryGroup::create();
        let children = GeometryGroup::children(&group).expect("children");
        for radius in [18.0, 8.0] {
            let circle = EllipseGeometry::with(Point { x: 20.0, y: 20.0 }, radius, radius).expect("circle");
            GeometryCollections::append(&children, Value::Object(circle)).expect("append child");
        }
        set_enum(&group, PROP_GEOMETRYGROUP_FILLRULE, rule);
        let path = Path::create();
        Path::set_data(&path, &group).expect("Data");
        set_brush(&path, PROP_SHAPE_FILL, &solid(BLUE));
        root.set_content(&path);
        let shot = Shot::take(&root, &factory(), 40, 40);
        assert_eq!(shot.has(20, 20, BLUE, 0), centre_filled, "centre with FillRule {rule}");
        assert!(shot.has(20, 6, BLUE, 0), "ring with FillRule {rule}");
    }
}

/// Changing a segment inside `Path.Data`, then `Data` itself, re-measures the Path (Uno
/// `Path.OnDataGeometryChanged` -> `InvalidateMeasure`); a replaced geometry no longer reaches it.
#[test]
fn data_change_remeasure() {
    let root = window(200.0, 200.0, 1.0);
    let figure = line_figure((0.0, 0.0), &[(20.0, 0.0), (20.0, 10.0)], true);
    let geometry = path_geometry(std::slice::from_ref(&figure));
    let path = Path::create();
    Path::set_data(&path, &geometry).expect("Data");
    set_enum(&path, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_enum(&path, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    root.set_content(&path);
    root.layout().expect("layout");
    assert_eq!(
        UIElement::desired_size(&path),
        SizeF {
            width: 20.0,
            height: 10.0
        }
    );

    let segments = PathFigure::segments(&figure).expect("segments");
    let Value::Object(last) = GeometryCollections::get_at(&segments, 1).expect("segment") else {
        panic!("segment object");
    };
    last.set_value(PropertyIndex(PROP_LINESEGMENT_POINT), point(50.0, 30.0))
        .expect("Point");
    root.layout().expect("layout");
    assert_eq!(
        UIElement::desired_size(&path),
        SizeF {
            width: 50.0,
            height: 30.0
        }
    );

    Path::set_data(&path, &rectangle_geometry(rect(0.0, 0.0, 70.0, 5.0))).expect("Data");
    root.layout().expect("layout");
    let replaced = SizeF {
        width: 70.0,
        height: 5.0,
    };
    assert_eq!(UIElement::desired_size(&path), replaced);

    last.set_value(PropertyIndex(PROP_LINESEGMENT_POINT), point(150.0, 130.0))
        .expect("Point");
    root.layout().expect("layout");
    assert_eq!(UIElement::desired_size(&path), replaced);
}

/// Adding a point to `Polyline.Points` re-measures the polyline.
#[test]
fn polyline_points_change_remeasures() {
    let root = window(200.0, 200.0, 1.0);
    let shape = polyline();
    set_enum(&shape, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_enum(&shape, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    root.set_content(&shape);
    root.layout().expect("layout");
    assert_eq!(
        UIElement::desired_size(&shape),
        SizeF {
            width: 30.0,
            height: 25.0
        }
    );
    add_points(&Polyline::points(&shape).expect("points"), &[(90.0, 40.0)]);
    root.layout().expect("layout");
    assert_eq!(
        UIElement::desired_size(&shape),
        SizeF {
            width: 90.0,
            height: 40.0
        }
    );
}

/// `EllipseGeometry` starts its figure at 3 o'clock (where WinUI starts dashes) and its tight
/// bounds are the ellipse box.
#[test]
fn ellipse_geometry_path_starts_at_three_oclock() {
    let geometry = EllipseGeometry::with(Point { x: 30.0, y: 20.0 }, 30.0, 20.0).expect("ellipse");
    let path = Geometry::path(&geometry).expect("path");
    assert_eq!(
        path.commands.first(),
        Some(&uno_gfx::PathCommand::MoveTo(uno_gfx::PointF { x: 60.0, y: 20.0 }))
    );
    assert_eq!(
        tight_bounds(&path),
        RectF {
            x: 0.0,
            y: 0.0,
            width: 60.0,
            height: 40.0
        }
    );
}

/// T-03-46: non-finite coordinates are refused before they reach a path; malformed markup is an
/// error, not a panic.
#[test]
fn geometry_rejects_non_finite_coordinates() {
    let geometry = EllipseGeometry::with(Point { x: 1.0, y: 1.0 }, 1.0, 1.0).expect("ellipse");
    assert!(
        geometry
            .set_value(
                PropertyIndex(uno_meta::tables::PROP_ELLIPSEGEOMETRY_CENTER),
                point(f64::NAN, 0.0),
            )
            .is_err()
    );
    let points = uno_element::PointCollection::create();
    assert!(GeometryCollections::append(&points, point(f64::INFINITY, 0.0)).is_err());
    assert!(PathGeometry::parse("M 0,0 L").is_err());
}

// ---------------------------------------------------------------------------------------------
// Uno Given_PathMarkupParser (src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_PathMarkupParser.cs).
// ---------------------------------------------------------------------------------------------

fn bounds_of(markup: &str) -> RectF {
    Geometry::bounds(&parse(markup))
}

fn assert_close(actual: f32, expected: f32, tolerance: f32, what: &str) {
    assert!((actual - expected).abs() <= tolerance, "{what}: {actual} vs {expected}");
}

/// Given_PathMarkupParser.cs:15-31 (all six DataRows).
#[test]
fn when_path_linear_command_bounds() {
    for (data, width, height) in [
        ("M 0,0 H 10", 10.0, 0.0),
        ("M 0,0 h 10", 10.0, 0.0),
        ("M 0,0 V 10", 0.0, 10.0),
        ("M 0,0 v 10", 0.0, 10.0),
        ("M 0,0 L 10,10", 10.0, 10.0),
        ("M 0,0 l 10,10", 10.0, 10.0),
    ] {
        let bounds = bounds_of(data);
        assert_close(bounds.width, width, 0.01, data);
        assert_close(bounds.height, height, 0.01, data);
    }
}

/// Given_PathMarkupParser.cs:33-42.
#[test]
fn when_path_implicit_repeat_after_move() {
    let bounds = bounds_of("M 0,0 10,0 10,10 0,10 Z");
    assert_close(bounds.width, 10.0, 0.01, "width");
    assert_close(bounds.height, 10.0, 0.01, "height");
}

/// Given_PathMarkupParser.cs:44-53.
#[test]
fn when_path_z_then_command_without_m_reuses_figure_start() {
    let bounds = bounds_of("M 0,0 L 10,0 10,10 0,10 Z L 5,5");
    assert_close(bounds.width, 10.0, 0.01, "width");
    assert_close(bounds.height, 10.0, 0.01, "height");
}

fn assert_bounds_close(actual: RectF, expected: RectF) {
    assert_close(actual.x, expected.x, 0.01, "x");
    assert_close(actual.y, expected.y, 0.01, "y");
    assert_close(actual.width, expected.width, 0.01, "width");
    assert_close(actual.height, expected.height, 0.01, "height");
}

/// Given_PathMarkupParser.cs:55-63.
#[test]
fn when_path_s_after_non_cubic_uses_current_point() {
    assert_bounds_close(
        bounds_of("M 0,0 Q 5,5 10,0 S 20,10 30,0"),
        bounds_of("M 0,0 Q 5,5 10,0 C 10,0 20,10 30,0"),
    );
}

/// Given_PathMarkupParser.cs:65-73.
#[test]
fn when_path_t_after_non_quadratic_uses_current_point() {
    assert_bounds_close(
        bounds_of("M 0,0 C 2,2 8,2 10,0 T 20,0"),
        bounds_of("M 0,0 C 2,2 8,2 10,0 Q 10,0 20,0"),
    );
}

/// Given_PathMarkupParser.cs:75-83.
#[test]
fn when_path_s_after_cubic_reflects_control_point() {
    assert_bounds_close(
        bounds_of("M 0,0 C 0,5 5,5 10,0 S 20,10 20,0"),
        bounds_of("M 0,0 C 0,5 5,5 10,0 C 15,-5 20,10 20,0"),
    );
}

fn fill_rule_of(geometry: &DependencyObject) -> Value {
    geometry.get_value(PropertyIndex(PROP_PATHGEOMETRY_FILLRULE))
}

/// Given_PathMarkupParser.cs:86-91 (Uno returns its internal `StreamGeometry`; the markup becomes
/// a `PathGeometry` here, as in WinUI, and the rule is its `FillRule`).
#[test]
fn when_path_fill_rule_f0_is_even_odd() {
    assert_eq!(fill_rule_of(&parse("F0 M 0,0 L 10,0 10,10 0,10 Z")), Value::Enum(0));
}

/// Given_PathMarkupParser.cs:93-98.
#[test]
fn when_path_fill_rule_f1_is_nonzero() {
    assert_eq!(fill_rule_of(&parse("F1 M 0,0 L 10,0 10,10 0,10 Z")), Value::Enum(1));
}

// ---------------------------------------------------------------------------------------------
// Uno Given_Path (src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_Path.cs).
// ---------------------------------------------------------------------------------------------

/// Given_Path.cs:24-33.
#[test]
fn should_not_throw_if_path_data_is_set_to_null() {
    let path = Path::create();
    Path::set_data(&path, &RectangleGeometry::create()).expect("Data");
    path.set_value(PropertyIndex(PROP_PATH_DATA), Value::Null)
        .expect("Data = null");
    assert_eq!(path.get_value(PropertyIndex(PROP_PATH_DATA)), Value::Null);
    assert_eq!(measure(&path, 100.0, 100.0), SizeF::default());
}

/// Given_Path.cs:35-50: the desired size uses the tight bounds, not the control points.
#[test]
fn should_not_include_control_points_bounds() {
    let path = Path::create();
    Path::set_data(&path, &parse("M 0 0 C 0 0 25 25 0 50")).expect("Data");
    let desired = measure(&path, 300.0, 300.0);
    assert!((11.0 - desired.width).abs() <= 1.0, "width {desired:?}");
    assert!((50.0 - desired.height).abs() <= 1.0, "height {desired:?}");
}

/// Given_Path.cs:52-118: figures with `IsFilled = false` are not filled.
#[test]
fn when_path_geometry_figures_not_filled_color_brush() {
    let root = window(120.0, 320.0, 1.0);
    let geometry = path_geometry(&[
        line_figure((0.0, 0.0), &[(100.0, 0.0), (100.0, 100.0), (0.0, 100.0)], true),
        line_figure((0.0, 0.0), &[(50.0, 0.0), (50.0, 50.0), (0.0, 50.0)], false),
        line_figure((0.0, 100.0), &[(100.0, 100.0), (100.0, 200.0), (0.0, 200.0)], false),
        line_figure((0.0, 200.0), &[(100.0, 200.0), (100.0, 300.0), (0.0, 300.0)], true),
    ]);
    let path = Path::create();
    set_brush(&path, PROP_SHAPE_FILL, &solid(RED));
    Path::set_data(&path, &geometry).expect("Data");
    root.set_content(&path);
    let shot = Shot::take(&root, &factory(), 120, 320);
    assert!(shot.has(25, 25, RED, 0));
    assert!(shot.has(50, 50, RED, 0));
    assert!(!shot.has(50, 150, RED, 0));
    assert!(shot.has(50, 250, RED, 0));
}

fn sized_path(data: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let path = Path::create();
    Path::set_data(&path, data).expect("Data");
    set_brush(&path, PROP_SHAPE_FILL, &solid(RED));
    set_size(&path, 150.0, 150.0);
    path
}

/// Given_Path.cs:171-195.
#[test]
fn when_geometry_transform_translates_rendering() {
    let root = window(150.0, 150.0, 1.0);
    let geometry = rectangle_geometry(rect(0.0, 0.0, 50.0, 50.0));
    set_object(&geometry, PROP_GEOMETRY_TRANSFORM, &translate(60.0, 60.0));
    root.set_content(&sized_path(&geometry));
    let shot = Shot::take(&root, &factory(), 150, 150);
    assert!(!shot.has(10, 10, RED, 0), "origin is not red");
    assert!(shot.has(85, 85, RED, 0), "translated rect is red");
}

/// Given_Path.cs:197-235: a transform change re-renders the path.
#[test]
fn when_geometry_transform_changed_at_runtime() {
    let root = window(150.0, 150.0, 1.0);
    let transform = translate(0.0, 0.0);
    let geometry = rectangle_geometry(rect(0.0, 0.0, 50.0, 50.0));
    set_object(&geometry, PROP_GEOMETRY_TRANSFORM, &transform);
    root.set_content(&sized_path(&geometry));
    let factory = factory();
    let before = Shot::take(&root, &factory, 150, 150);
    assert!(before.has(25, 25, RED, 0));
    assert!(!before.has(125, 125, RED, 0));

    TranslateTransform::set_x(&transform, 80.0).expect("X");
    TranslateTransform::set_y(&transform, 80.0).expect("Y");
    let after = Shot::take(&root, &factory, 150, 150);
    assert!(after.has(105, 105, RED, 0));
    assert!(!after.has(10, 10, RED, 0));
}

/// Given_Path.cs:237-276: each child's own transform applies inside a GeometryGroup.
#[test]
fn when_geometry_group_children_have_transforms() {
    let root = window(150.0, 150.0, 1.0);
    let group = GeometryGroup::create();
    let children = GeometryGroup::children(&group).expect("children");
    let first = rectangle_geometry(rect(0.0, 0.0, 40.0, 40.0));
    let second = rectangle_geometry(rect(0.0, 0.0, 40.0, 40.0));
    set_object(&second, PROP_GEOMETRY_TRANSFORM, &translate(80.0, 80.0));
    GeometryCollections::append(&children, Value::Object(first)).expect("append");
    GeometryCollections::append(&children, Value::Object(second)).expect("append");
    root.set_content(&sized_path(&group));
    let shot = Shot::take(&root, &factory(), 150, 150);
    assert!(shot.has(20, 20, RED, 0));
    assert!(shot.has(100, 100, RED, 0));
    assert!(!shot.has(60, 60, RED, 0));
}

/// Given_Path.cs:278-330: a stroked PolyLineSegment draws all its points.
#[test]
fn when_poly_line_segment_is_stroked_renders_all_points() {
    let root = window(200.0, 100.0, 1.0);
    let figure = PathFigure::with(Point { x: 0.0, y: 50.0 }, false, true).expect("figure");
    append_segment(&figure, PathSegments::line(Point { x: 60.0, y: 50.0 }).expect("line"));
    append_segment(
        &figure,
        PathSegments::poly(TYPE_POLYLINESEGMENT, &[(120.0, 50.0), (200.0, 50.0)]),
    );
    let path = Path::create();
    set_size(&path, 200.0, 100.0);
    set_brush(&path, PROP_SHAPE_STROKE, &solid(BLACK));
    support::set_f64(&path, PROP_SHAPE_STROKETHICKNESS, 4.0);
    Path::set_data(&path, &path_geometry(&[figure])).expect("Data");
    root.set_content(&path);
    let shot = Shot::take(&root, &factory(), 200, 100);
    assert!(shot.has(30, 50, BLACK, 0));
    assert!(shot.has(160, 50, BLACK, 0));
    assert!(!shot.has(30, 10, BLACK, 0));
    assert!(!shot.has(160, 10, BLACK, 0));
}

/// Given_Path.cs:335-349: several relative arcs in one figure lay out and draw.
#[test]
fn when_path_arc_to_multiple_arcs_does_not_throw() {
    let root = window(900.0, 60.0, 1.0);
    let path = Path::create();
    Path::set_data_markup(
        &path,
        "m 822.6875,43.4375 a 1.375,1.3125 0 0 1 -1.375,1.3125 1.375,1.3125 0 0 1 -1.375,-1.3125 1.375,1.3125 0 0 1 1.375,-1.3125 1.375,1.3125 0 0 1 1.375,1.3125 z",
    )
    .expect("markup");
    set_brush(&path, PROP_SHAPE_FILL, &solid(RED));
    root.set_content(&path);
    let shot = Shot::take(&root, &factory(), 900, 60);
    assert!(shot.has(821, 43, RED, 0), "the circle is drawn");
}

/// Given_Path.cs:351-374.
#[test]
fn when_svg_path_string_with_elliptical_arc_parses() {
    let data = parse("M 10,10 A 5,3 0 0 1 20,15 A 7,2 30 1 0 30,30 Z");
    let path = Path::create();
    Path::set_data(&path, &data).expect("Data");
    set_brush(&path, PROP_SHAPE_STROKE, &solid(BLACK));
    support::set_f64(&path, PROP_SHAPE_STROKETHICKNESS, 1.0);
    let desired = measure(&path, 100.0, 100.0);
    assert!(desired.width > 0.0 && desired.height > 0.0, "{desired:?}");
}

fn stroked_path_measure(segment: Strong<DependencyObject>) -> SizeF {
    let figure = PathFigure::with(Point { x: 0.0, y: 0.0 }, false, true).expect("figure");
    append_segment(&figure, segment);
    let path = Path::create();
    Path::set_data(&path, &path_geometry(&[figure])).expect("Data");
    set_brush(&path, PROP_SHAPE_STROKE, &solid(BLACK));
    support::set_f64(&path, PROP_SHAPE_STROKETHICKNESS, 1.0);
    measure(&path, 100.0, 100.0)
}

/// Given_Path.cs:376-399 (Uno builds its internal `StreamGeometry` with `PolyBezierTo`; the WinUI
/// object model expresses the same figure with a `PolyBezierSegment`).
#[test]
fn when_stream_geometry_poly_bezier_to_renders() {
    let desired = stroked_path_measure(PathSegments::poly(
        TYPE_POLYBEZIERSEGMENT,
        &[(10.0, 0.0), (10.0, 10.0), (20.0, 10.0), (30.0, 10.0), (30.0, 20.0), (40.0, 20.0)],
    ));
    assert!(desired.width > 0.0 && desired.height > 0.0, "{desired:?}");
}

/// Given_Path.cs:401-424 (`PolyQuadraticBezierTo` -> `PolyQuadraticBezierSegment`).
#[test]
fn when_stream_geometry_poly_quadratic_bezier_to_renders() {
    let desired = stroked_path_measure(PathSegments::poly(
        TYPE_POLYQUADRATICBEZIERSEGMENT,
        &[(10.0, 0.0), (10.0, 10.0), (20.0, 10.0), (20.0, 20.0)],
    ));
    assert!(desired.width > 0.0 && desired.height > 0.0, "{desired:?}");
}

/// Given_Path.cs:426-451 (the EllipseGeometry is the Data directly; Uno's round trip through its
/// internal `StreamGeometry` has no WinUI counterpart).
#[test]
fn when_ellipse_geometry_to_stream_geometry_round_trips() {
    let path = Path::create();
    let ellipse = EllipseGeometry::with(Point { x: 30.0, y: 20.0 }, 30.0, 20.0).expect("ellipse");
    Path::set_data(&path, &ellipse).expect("Data");
    set_brush(&path, PROP_SHAPE_FILL, &solid(BLACK));
    let desired = measure(&path, 200.0, 200.0);
    assert!((60.0 - desired.width).abs() <= 1.0, "width {desired:?}");
    assert!((40.0 - desired.height).abs() <= 1.0, "height {desired:?}");
}

fn matrix_transform(m: [f64; 6]) -> Strong<DependencyObject> {
    let transform = MatrixTransform::create();
    MatrixTransform::set_matrix(
        &transform,
        Matrix {
            m11: m[0],
            m12: m[1],
            m21: m[2],
            m22: m[3],
            offset_x: m[4],
            offset_y: m[5],
        },
    )
    .expect("Matrix");
    transform
}

/// Given_Path.cs:453-494 (the XAML tree built in code, D-12).
#[test]
fn when_path_in_nested_canvas_with_matrix_transform_renders_transformed() {
    let root = window(200.0, 200.0, 1.0);
    let grid = grid_with_background(200.0, 200.0, BLACK);
    let viewbox = Viewbox::create();
    let layer1 = Canvas::create();
    set_size(&layer1, 53.0, 53.0);
    let g958 = Canvas::create();
    set_object(
        &g958,
        PROP_UIELEMENT_RENDERTRANSFORM,
        &matrix_transform([1.1048446, 0.0, 0.0, 1.1959561, -67.035883, -96.098854]),
    );
    let g920 = Canvas::create();
    set_object(&g920, PROP_UIELEMENT_RENDERTRANSFORM, &translate(3.6170566, 26.121871));
    let path882 = Path::create();
    set_brush(&path882, PROP_SHAPE_FILL, &solid(WHITE));
    Path::set_data_markup(
        &path882,
        "m 89.844925 86.908932 -5.484915 -9.50015 -5.484913 -9.500149 10.969828 -10e-7 10.969825 0 -5.484911 9.50015 z",
    )
    .expect("markup");
    set_object(
        &path882,
        PROP_UIELEMENT_RENDERTRANSFORM,
        &matrix_transform([0.99974084, 0.0, 0.0, 1.0590767, 0.02096173, -5.1400261]),
    );
    let rect9016 = Rectangle::create();
    support::set_f64(&rect9016, PROP_CANVAS_LEFT, 68.170586);
    support::set_f64(&rect9016, PROP_CANVAS_TOP, 85.901428);
    set_size(&rect9016, 38.119644, 2.9399648);
    set_brush(&rect9016, PROP_SHAPE_FILL, &solid(WHITE));
    append_child(&g920, &path882);
    append_child(&g958, &g920);
    append_child(&g958, &rect9016);
    append_child(&layer1, &g958);
    Viewbox::set_child(&viewbox, Some(&layer1)).expect("Viewbox.Child");
    append_child(&grid, &viewbox);
    root.set_content(&grid);
    let shot = Shot::take(&root, &factory(), 200, 200);
    assert!(shot.has(137, 87, WHITE, 0), "triangle centroid");
    assert!(shot.has(110, 31, WHITE, 0), "bar centre");
    assert!(shot.has(137, 47, BLACK, 0), "gap between bar and triangle");
    assert!(shot.has(40, 120, BLACK, 0), "empty canvas area");
}

// ---------------------------------------------------------------------------------------------
// Uno Given_Path_FillRule (src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_Path_FillRule.cs).
// ---------------------------------------------------------------------------------------------

/// Given_Path_FillRule.cs:21-43: two nested clockwise rectangles drawn with PolyLineSegments.
fn nested_rectangles(rule: i64) -> support::TestRoot {
    fn rect_figure(x0: f64, y0: f64, x1: f64, y1: f64) -> Strong<DependencyObject> {
        let figure = PathFigure::with(Point { x: x0, y: y0 }, true, true).expect("figure");
        append_segment(
            &figure,
            PathSegments::poly(TYPE_POLYLINESEGMENT, &[(x1, y0), (x1, y1), (x0, y1)]),
        );
        figure
    }
    let root = window(100.0, 100.0, 1.0);
    let geometry = path_geometry(&[
        rect_figure(0.0, 0.0, 100.0, 100.0),
        rect_figure(25.0, 25.0, 75.0, 75.0),
    ]);
    set_enum(&geometry, PROP_PATHGEOMETRY_FILLRULE, rule);
    let container = grid_with_background(100.0, 100.0, WHITE);
    let path = Path::create();
    set_brush(&path, PROP_SHAPE_FILL, &solid(RED));
    Path::set_data(&path, &geometry).expect("Data");
    append_child(&container, &path);
    root.set_content(&container);
    root
}

/// Given_Path_FillRule.cs:45-57.
#[test]
fn when_non_zero_fills_nested_region() {
    let root = nested_rectangles(1);
    let shot = Shot::take(&root, &factory(), 100, 100);
    assert!(shot.has(50, 50, RED, 30));
    assert!(shot.has(10, 10, RED, 30));
}

/// Given_Path_FillRule.cs:59-73.
#[test]
fn when_even_odd_holes_nested_region() {
    let root = nested_rectangles(0);
    let shot = Shot::take(&root, &factory(), 100, 100);
    assert!(shot.has(50, 50, WHITE, 30));
    assert!(shot.has(10, 10, RED, 30));
}

// ---------------------------------------------------------------------------------------------
// Uno Given_Rectangle (src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_Rectangle.cs).
// ---------------------------------------------------------------------------------------------

/// Given_Rectangle.cs:26-69 (all seven DataRows).
#[test]
fn when_rectangle_measure() {
    let nan = f64::NAN;
    let inf = f32::INFINITY;
    type Row = (i64, f64, f64, f64, f64, f32, f32, f32, f32);
    let rows: [Row; 7] = [
        (1, nan, nan, 0.0, 0.0, 50.0, 50.0, 0.0, 0.0),
        (1, nan, nan, 10.0, 20.0, 50.0, 50.0, 10.0, 20.0),
        (1, 30.0, nan, 10.0, 20.0, 50.0, 50.0, 30.0, 20.0),
        (1, nan, 30.0, 10.0, 20.0, 50.0, 50.0, 10.0, 30.0),
        (3, nan, nan, 0.0, 0.0, inf, inf, 0.0, 0.0),
        (3, nan, nan, 10.0, 20.0, inf, inf, 10.0, 20.0),
        (3, 120.0, 80.0, 0.0, 0.0, 500.0, 500.0, 120.0, 80.0),
    ];
    for (stretch, width, height, min_width, min_height, available_width, available_height, ew, eh) in rows {
        let root = window(600.0, 600.0, 1.0);
        let rectangle = Rectangle::create();
        root.set_content(&rectangle);
        root.layout().expect("layout");
        set_size(&rectangle, width, height);
        support::set_f64(&rectangle, PROP_FRAMEWORKELEMENT_MINWIDTH, min_width);
        support::set_f64(&rectangle, PROP_FRAMEWORKELEMENT_MINHEIGHT, min_height);
        set_enum(&rectangle, PROP_SHAPE_STRETCH, stretch);
        let desired = measure(&rectangle, available_width, available_height);
        assert_eq!(
            desired,
            SizeF {
                width: ew,
                height: eh
            },
            "row {stretch} {width} {height} {min_width} {min_height}"
        );
    }
}

/// Given_Rectangle.cs:72-110 (all ten DataRows): a stroke as thick as the rectangle overflows it
/// by half the stroke on every side.
#[test]
fn when_stroke_thickness_is_greater_than_or_equals_width() {
    for (width, height, stroke, ew, eh) in [
        (50.0, 5.0, 50.0, 99, 54),
        (70.0, 5.0, 50.0, 119, 54),
        (20.0, 5.0, 50.0, 69, 54),
        (5.0, 5.0, 50.0, 54, 54),
        (10.0, 10.0, 10.0, 19, 19),
        (50.0, 10.0, 10.0, 59, 19),
        (10.0, 50.0, 50.0, 59, 99),
        (10.0, 50.0, 10.0, 19, 59),
        (60.0, 70.0, 10.0, 59, 69),
        (10.0, 80.0, 30.0, 39, 109),
    ] {
        let root = window(300.0, 300.0, 1.0);
        let rectangle = Rectangle::create();
        set_size(&rectangle, width, height);
        support::set_f64(&rectangle, PROP_SHAPE_STROKETHICKNESS, stroke);
        set_brush(&rectangle, PROP_SHAPE_STROKE, &solid(RED));
        let grid = Grid::create();
        append_child(&grid, &rectangle);
        root.set_content(&grid);
        let shot = Shot::take(&root, &factory(), 300, 300);
        let (_, _, w, h) = shot.color_bounds(RED, 15).expect("red pixels");
        assert_eq!((w, h), (ew, eh), "{width}x{height} stroke {stroke}");
    }
}

/// Given_Rectangle.cs:112-166 (both DataRows).
#[test]
fn when_stroke_thickness_should_arrange_correctly() {
    for (stroke, green_width, green_height) in [(19.0, 19, 199), (20.0, 39, 219)] {
        let root = window(300.0, 300.0, 1.0);
        let rectangle = Rectangle::create();
        set_size(&rectangle, 20.0, 200.0);
        support::set_f64(&rectangle, PROP_SHAPE_STROKETHICKNESS, stroke);
        set_brush(&rectangle, PROP_SHAPE_STROKE, &solid(GREEN));
        let grid = Grid::create();
        set_enum(&grid, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 1);
        set_enum(&grid, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 1);
        support::set_f64(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
        set_brush(&grid, PROP_PANEL_BACKGROUND, &solid(RED));
        append_child(&grid, &rectangle);
        let outer = Grid::create();
        append_child(&outer, &grid);
        root.set_content(&outer);
        let shot = Shot::take(&root, &factory(), 300, 300);
        let red = shot.color_bounds(RED, 15).expect("red pixels");
        assert_eq!((red.2, red.3), (19, 299), "red bounds for stroke {stroke}");
        let green = shot.color_bounds(GREEN, 15).expect("green pixels");
        assert_eq!(
            (green.2, green.3),
            (green_width, green_height),
            "green bounds for stroke {stroke}"
        );
        let (red_bottom, green_bottom) = (red.1 + red.3, green.1 + green.3);
        assert_eq!(
            i64::from(green.1) - i64::from(red.1),
            i64::from(red_bottom) - i64::from(green_bottom),
            "green is vertically centred in red"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Uno Given_Ellipse (src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_Ellipse.cs).
// ---------------------------------------------------------------------------------------------

fn uniform_to_fill_ellipse(vertical_alignment: i64) -> Shot {
    let root = window(150.0, 150.0, 1.0);
    let ellipse = Ellipse::create();
    support::set_f64(&ellipse, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    set_enum(&ellipse, PROP_SHAPE_STRETCH, 3);
    set_enum(&ellipse, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_enum(&ellipse, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, vertical_alignment);
    set_brush(&ellipse, PROP_SHAPE_FILL, &solid(RED));
    let grid = grid_with_background(150.0, 150.0, WHITE);
    append_child(&grid, &ellipse);
    root.set_content(&grid);
    Shot::take(&root, &factory(), 150, 150)
}

/// Given_Ellipse.cs:22-50: the 300 px circle overflows the 150 px grid; bottom-aligned, its lower
/// hemisphere is visible.
#[test]
fn when_uniform_to_fill_wider_than_container_bottom_aligned() {
    let shot = uniform_to_fill_ellipse(2);
    assert!(shot.has(20, 20, RED, 5));
    assert!(shot.has(20, 130, WHITE, 5));
}

/// Given_Ellipse.cs:52-80.
#[test]
fn when_uniform_to_fill_wider_than_container_top_aligned() {
    let shot = uniform_to_fill_ellipse(0);
    assert!(shot.has(20, 20, WHITE, 5));
    assert!(shot.has(20, 130, RED, 5));
}

/// Given_Ellipse.cs:82-110: at 4x the fill's antialiased edge is one device pixel wide.
#[test]
fn when_fill_edge_is_one_device_pixel_at_4x() {
    let root = window(200.0, 200.0, 4.0);
    let grid = grid_with_background(200.0, 200.0, WHITE);
    let ellipse = Ellipse::create();
    set_size(&ellipse, 200.0, 200.0);
    set_brush(&ellipse, PROP_SHAPE_FILL, &solid(0xFF32_CD32));
    append_child(&grid, &ellipse);
    root.set_content(&grid);
    let shot = Shot::take(&root, &factory(), 800, 800);
    let row = shot.height / 2;
    let mut partial = 0;
    for x in 0..shot.width / 2 {
        let r = shot.at(x, row)[0];
        if r > 60 && r < 245 {
            partial += 1;
        } else if r <= 60 {
            break;
        }
    }
    assert!(partial <= 1, "{partial} partially covered pixels across the edge at 4x");
}

// ---------------------------------------------------------------------------------------------
// Shape-dependent tests from other Uno suites that were waiting for this plan.
// ---------------------------------------------------------------------------------------------

/// Uno Given_Grid.cs:543-617 (When_Negative_Margin_Should_Not_Clip): an ellipse in a grid with a
/// negative margin draws outside its parent.
#[test]
fn when_negative_margin_should_not_clip() {
    let root = window(120.0, 120.0, 1.0);
    let ellipse = Ellipse::create();
    set_size(&ellipse, 30.0, 30.0);
    set_brush(&ellipse, PROP_SHAPE_FILL, &solid(RED));
    let yellow = Grid::create();
    set_thickness(&yellow, PROP_FRAMEWORKELEMENT_MARGIN, 0.0, -4.0, -4.0, 0.0);
    set_brush(&yellow, PROP_PANEL_BACKGROUND, &solid(0xFFFF_FF00));
    set_enum(&yellow, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    set_enum(&yellow, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 2);
    append_child(&yellow, &ellipse);
    let purple = grid_with_background(100.0, 100.0, 0xFF80_0080);
    append_child(&purple, &yellow);
    let parent = Grid::create();
    set_thickness(&parent, PROP_GRID_PADDING, 10.0, 10.0, 10.0, 10.0);
    append_child(&parent, &purple);
    root.set_content(&parent);
    let shot = Shot::take(&root, &factory(), 120, 120);
    assert_eq!(shot.color_bounds(0xFF80_0080, 5), Some((10, 10, 99, 99)), "purple");
    assert_eq!(shot.color_bounds(0xFFFF_FF00, 5), Some((84, 6, 29, 29)), "yellow");
    let red = shot.color_bounds(RED, 5).expect("red");
    let close = |a: u32, b: u32| a.abs_diff(b) <= 3;
    assert!(
        close(red.0, 84) && close(red.1, 6) && close(red.2, 29) && close(red.3, 29),
        "red bounds ~(84, 6, 29, 29) +/- 3, got {red:?}"
    );
}

/// Uno Given_Grid.cs:619-668 (When_RenderTransform_Ensure_Correct_Clipping): a rotated ellipse
/// larger than its grid is not clipped to it. The upstream red bounds stop at y = 239 while the
/// rotated circle reaches y = 244, so the upstream render target is 240 px tall; the window here is
/// 300x240 to match.
#[test]
fn when_render_transform_ensure_correct_clipping() {
    // The root Grid has 100px padding on every side: the 300x300 window gives its 100x100
    // child the exact 100x100 slot WinUI gives it, while the screenshot stays 300x240.
    let root = window(300.0, 300.0, 1.0);
    let ellipse = Ellipse::create();
    set_size(&ellipse, 120.0, 120.0);
    set_brush(&ellipse, PROP_SHAPE_FILL, &solid(RED));
    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 45.0).expect("Angle");
    set_object(&ellipse, PROP_UIELEMENT_RENDERTRANSFORM, &rotate);
    let blue = grid_with_background(100.0, 100.0, BLUE);
    append_child(&blue, &ellipse);
    let grid = Grid::create();
    set_thickness(&grid, PROP_GRID_PADDING, 100.0, 100.0, 100.0, 100.0);
    append_child(&grid, &blue);
    root.set_content(&grid);
    let shot = Shot::take(&root, &factory(), 300, 240);
    assert_eq!(shot.color_bounds(BLUE, 5), Some((100, 100, 99, 99)), "blue");
    assert_eq!(shot.color_bounds(RED, 5), Some((41, 125, 117, 114)), "red");
}

fn border_with_radius(radius: CornerRadius, argb: u32) -> Strong<DependencyObject> {
    let border = Border::create();
    set_size(&border, 200.0, 100.0);
    border
        .set_value(
            PropertyIndex(PROP_BORDER_CORNERRADIUS),
            Value::Struct(StructValue::CornerRadius(radius)),
        )
        .expect("CornerRadius");
    set_brush(&border, PROP_BORDER_BACKGROUND, &solid(argb));
    border
}

fn shot_of(element: &Strong<DependencyObject>) -> Shot {
    let root = window(200.0, 100.0, 1.0);
    root.set_content(element);
    Shot::take(&root, &factory(), 200, 100)
}

/// `ImageAssert.AreSimilarAsync(.., imperceptibilityThreshold: 0.7)`, approximated: at most 1% of
/// the pixels differ by more than 30% of a channel (the antialiased edges of a rounded-rect border
/// and of an ellipse land on slightly different pixels).
fn assert_similar(actual: &Shot, expected: &Shot, what: &str) {
    let differing = actual
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.pixels.as_chunks::<4>().0)
        .filter(|(a, e)| {
            a.iter()
                .zip(e.iter())
                .any(|(x, y)| (i32::from(*x) - i32::from(*y)).abs() > 77)
        })
        .count();
    let total = (actual.width * actual.height) as usize;
    assert!(differing * 100 <= total, "{what}: {differing} of {total} pixels differ");
}

/// Uno Given_Border.cs:1062-1147 (When_CornerRadius): a Border whose corner radius exceeds its
/// size paints like the Ellipse (or quarter ellipse) WinUI's corner-radius scaling makes of it.
#[test]
fn when_corner_radius() {
    let uniform = |r: f64| CornerRadius {
        top_left: r,
        top_right: r,
        bottom_right: r,
        bottom_left: r,
    };
    let case1a = shot_of(&border_with_radius(uniform(200.0), RED));
    let case1b = shot_of(&border_with_radius(uniform(100.0), RED));
    let ellipse = Ellipse::create();
    set_size(&ellipse, 200.0, 100.0);
    set_brush(&ellipse, PROP_SHAPE_FILL, &solid(RED));
    let case1_expected = shot_of(&ellipse);
    assert_similar(&case1a, &case1_expected, "case 1A");
    assert_similar(&case1b, &case1_expected, "case 1B");

    let case2 = shot_of(&border_with_radius(
        CornerRadius {
            top_left: 200.0,
            top_right: 0.0,
            bottom_right: 0.0,
            bottom_left: 0.0,
        },
        BLUE,
    ));
    let big = Ellipse::create();
    set_size(&big, 400.0, 200.0);
    set_brush(&big, PROP_SHAPE_FILL, &solid(BLUE));
    let grid = Grid::create();
    set_size(&grid, 200.0, 100.0);
    append_child(&grid, &big);
    let case2_expected = shot_of(&grid);
    assert_similar(&case2, &case2_expected, "case 2");
}

/// A collapsed shape is not measured and takes no space (the layout half of Uno
/// `Given_ShapesMeasure_UITest.When_Collapsed_Shape_In_Small_ScrollViewer`; its ScrollViewer
/// asserts await Phase 7).
#[test]
fn collapsed_shape_measures_to_zero() {
    let root = window(100.0, 100.0, 1.0);
    let ellipse = Ellipse::create();
    set_brush(&ellipse, PROP_SHAPE_FILL, &solid(RED));
    support::set_visibility(&ellipse, false);
    root.set_content(&ellipse);
    root.layout().expect("layout");
    assert_eq!(UIElement::desired_size(&ellipse), SizeF::default());
}


/// `StrokeStartLineCap` Round with `StrokeEndLineCap` Flat: Skia has one cap per paint, so the
/// start cap is added as geometry (Uno `AddCustomCaps`). The round cap reaches 2 px before the
/// start; the flat end stops at the end point.
#[test]
fn line_start_and_end_caps_can_differ() {
    let root = window(40.0, 10.0, 1.0);
    let line = Line::create();
    support::set_f64(&line, PROP_LINE_X1, 4.0);
    support::set_f64(&line, PROP_LINE_Y1, 5.0);
    support::set_f64(&line, PROP_LINE_X2, 36.0);
    support::set_f64(&line, PROP_LINE_Y2, 5.0);
    set_brush(&line, PROP_SHAPE_STROKE, &solid(BLACK));
    support::set_f64(&line, PROP_SHAPE_STROKETHICKNESS, 4.0);
    set_enum(&line, uno_meta::tables::PROP_SHAPE_STROKESTARTLINECAP, 2);
    set_enum(&line, uno_meta::tables::PROP_SHAPE_STROKEENDLINECAP, 0);
    root.set_content(&line);
    let shot = Shot::take(&root, &factory(), 40, 10);
    assert!(shot.has(3, 5, BLACK, 60), "round start cap before x = 4");
    assert!(!shot.has(36, 5, BLACK, 60), "flat end cap stops at x = 36");
}

/// WinUI gives shapes no automation peer: no Shape subclass overrides `OnCreateAutomationPeer`
/// (Shape_Partial.cpp has only `GetAlphaMask`), so `UIElement::OnCreateAutomationPeerImpl`
/// returns `S_FALSE` (UIElement_Partial.cpp:1641-1644) and the peer walk passes over them.
#[test]
fn shapes_have_no_automation_peer() {
    let shapes = [
        Rectangle::create(),
        Ellipse::create(),
        Line::create(),
        Path::create(),
        Polygon::create(),
        Polyline::create(),
    ];
    for shape in &shapes {
        assert!(FrameworkElementAutomationPeer::from_element(shape).is_none());
    }

    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 100.0,
        },
        1.0,
    );
    let grid = Grid::create();
    for shape in &shapes {
        support::append_child(&grid, shape);
    }
    root.set_content(&grid);
    root.layout().expect("layout");
    assert!(window_root_children(&root.content_root()).is_empty());
}

/// uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_ShapesMeasure_UITest.cs:18-46:
/// a Collapsed Ellipse is not measured, so it does not inflate a small ScrollViewer's extent.
/// The ScrollViewer carries a code-built copy of the Fluent template's presenter layout.
#[test]
fn when_collapsed_shape_in_small_scroll_viewer() {
    use uno_element::scrolling::ScrollViewer;
    use uno_element::{ContentControl, Control, ControlTemplate, ScrollContentPresenter, TemplateContext, TemplateFactory, TextBlock};

    fn template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let grid = Grid::create();
        let presenter = ScrollContentPresenter::create();
        cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
        support::append_child(&grid, &presenter);
        grid
    }

    support::install_committed_fonts();
    let content = Grid::create();
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    let ellipse = Ellipse::create();
    ellipse.set_value(PropertyIndex(PROP_SHAPE_FILL), Value::Object(solid(0xFFFF1493))).expect("Fill");
    support::set_visibility(&ellipse, false);
    let text = TextBlock::create();
    text.set_value(PropertyIndex(uno_meta::tables::PROP_TEXTBLOCK_TEXT), Value::Str("This must not be scrollable".into()))
        .expect("Text");
    support::append_child(&content, &ellipse);
    support::append_child(&content, &text);

    let sut = ScrollViewer::create();
    let template = ControlTemplate::create_for_target(
        uno_meta::metadata_api::TypeIndex(uno_meta::tables::TYPE_SCROLLVIEWER),
        TemplateFactory::new(template),
    );
    Control::set_template(&sut, Some(&template)).expect("template");
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    sut.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT), Value::Enum(0)).expect("alignment");
    sut.set_value(PropertyIndex(uno_meta::tables::PROP_CONTROL_BACKGROUND), Value::Object(solid(0xFF00BFFF)))
        .expect("Background");
    ContentControl::set_content(&sut, Value::Object(content)).expect("Content");

    let root = support::TestRoot::new(SizeF { width: 400.0, height: 400.0 }, 1.0);
    root.set_content(&sut);
    root.layout().expect("layout");

    assert_eq!(ScrollViewer::scrollable_width(&sut), 0.0, "ScrollViewer should not be horizontally scrollable");
    assert_eq!(ScrollViewer::scrollable_height(&sut), 0.0, "ScrollViewer should not be vertically scrollable");
}

/// The empty collection of a new shape is a default value: WinUI makes it on demand
/// (winui@14364e6c src/dxaml/xcp/tools/XCPTypesAutoGen/XamlOM/Model/Microsoft.UI.Xaml.Shapes.cs:238
/// and 269).
#[test]
fn a_style_sets_the_points_of_a_polygon_and_a_polyline() {
    use uno_element::PointCollection;
    use uno_meta::tables::{
        PROP_FRAMEWORKELEMENT_STYLE, PROP_POLYGON_POINTS, PROP_POLYLINE_POINTS, TYPE_POLYGON, TYPE_POLYLINE,
    };
    use uno_styling::{Setter, SetterBaseCollection, Style};
    let points = |shape: &DependencyObject, property| match shape.get_value(PropertyIndex(property)) {
        Value::Object(collection) => GeometryCollections::points(&collection).len(),
        other => panic!("Points: {other:?}"),
    };
    type Create = fn() -> Strong<DependencyObject>;
    let shapes: [(Create, u32, u32); 2] = [
        (Polygon::create, TYPE_POLYGON, PROP_POLYGON_POINTS),
        (Polyline::create, TYPE_POLYLINE, PROP_POLYLINE_POINTS),
    ];
    for (create, ty, property) in shapes {
        let style = Style::create_for_target(uno_meta::metadata_api::TypeIndex(ty));
        let three = PointCollection::from_points(&[(0.0, 0.0), (10.0, 0.0), (0.0, 10.0)]);
        let setter = Setter::create_with(PropertyIndex(property), Value::Object(three));
        SetterBaseCollection::add(&Style::setters(&style), &setter).expect("add setter");

        let styled = create();
        set_object(&styled, PROP_FRAMEWORKELEMENT_STYLE, &style);
        let root = window(100.0, 100.0, 1.0);
        root.set_content(&styled);
        root.pump();
        assert_eq!(points(&styled, property), 3, "the Setter");
        set_object(&styled, property, &PointCollection::from_points(&[(1.0, 1.0)]));
        assert_eq!(points(&styled, property), 1, "a local value");

        let [plain, other] = [create(), create()];
        let Value::Object(own) = plain.get_value(PropertyIndex(property)) else { panic!("no collection") };
        add_points(&own, &[(1.0, 2.0), (3.0, 4.0)]);
        assert_eq!((points(&plain, property), points(&other, property)), (2, 0), "its own collection");
    }
}
