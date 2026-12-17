//! Shape and geometry tests (LAYT-07, plan 03-21): Shape stretch/stroke layout against the Uno
//! oracle at four scales, stroke styles and painting, the Geometry family, and the translated Uno
//! shape tests.
//!
//! Ported upstream tests cite their Uno source; trees built from XAML in Uno are built in Rust
//! code with the same asserts (D-12).

mod support;

use std::collections::HashMap;

use uno_base::Strong;
use uno_element::{Rectangle, composition_target};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_RECTANGLE_RADIUSX,
    PROP_RECTANGLE_RADIUSY, PROP_SHAPE_FILL, PROP_SHAPE_STRETCH, PROP_SHAPE_STROKE,
    PROP_SHAPE_STROKETHICKNESS,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, RectF, SizeF};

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

fn assert_row_matches_oracle(row: usize, kind: &str, create: fn() -> Strong<DependencyObject>) {
    for scale in SCALES {
        let oracle = support::oracle("shapes-stretch", scale);
        let (root, nodes) = build_row(scale, row, kind, create);
        root.layout().expect("layout pass");
        for (name, shape) in &nodes {
            support::assert_node(shape, &oracle, name, scale);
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
