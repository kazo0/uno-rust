//! Brush painting and live brush invalidation tests (LAYT-08, plan 03-20): a shared brush's
//! change repaints its owners by re-recording only them (success criterion 3), gradients,
//! brush opacity and transforms, and `XamlCompositionBrushBase`.
//!
//! Ported upstream tests cite their Uno source; trees built from XAML in Uno are built in Rust
//! code with the same asserts (D-12).

mod support;

use uno_base::Strong;
use uno_element::{Border, Canvas, Panel, UIElement, UIElementCollection, composition_target};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_CANVAS_LEFT, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_SOLIDCOLORBRUSH_COLOR,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, SizeF};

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
    set_color(&brush, argb);
    brush
}

fn set_color(brush: &DependencyObject, argb: u32) {
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color(argb))),
        )
        .expect("SolidColorBrush.Color");
}

fn sized_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

fn set_background(element: &DependencyObject, brush: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(brush.clone()))
        .expect("Background");
}

fn append_child(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

/// Renders the root's current frame into a fresh software target and returns RGBA pixels.
fn render(
    root: &support::TestRoot,
    factory: &SkiaDrawingFactory,
    now_ns: u64,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let snapshot =
        composition_target::frame(&root.content_root(), factory, now_ns).expect("frame");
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

fn assert_rgba(actual: [u8; 4], expected: [u8; 4], tolerance: i32, what: &str) {
    let close = actual
        .iter()
        .zip(expected)
        .all(|(a, e)| (i32::from(*a) - i32::from(e)).abs() <= tolerance);
    assert!(close, "{what}: expected {expected:?} +/- {tolerance}, got {actual:?}");
}

/// Criterion 3 (LAYT-08): two Borders share one SolidColorBrush; changing its Color repaints
/// both by re-recording exactly those two elements, with no layout pass and no element or
/// visual recreated (Uno `Given_SolidColorBrush_UITest.When_SolidColorBrush_Color_Changed`:
/// "mutating an existing SolidColorBrush's Color must still invalidate the render of every owner
/// that references it").
#[test]
fn shared_brush_color_change_repaints_owners() {
    let root = support::TestRoot::new(
        SizeF {
            width: 120.0,
            height: 40.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let first = sized_border(40.0, 30.0);
    let second = sized_border(40.0, 30.0);
    support::set_f64(&second, PROP_CANVAS_LEFT, 60.0);
    let shared = solid(0xFF00_8000);
    set_background(&first, &shared);
    set_background(&second, &shared);
    append_child(&canvas, &first);
    append_child(&canvas, &second);
    root.set_content(&canvas);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");

    let before = render(&root, &factory, 0, 120, 40);
    assert_rgba(pixel(&before, 120, 20, 15), [0, 128, 0, 255], 0, "first border green");
    assert_rgba(pixel(&before, 120, 80, 15), [0, 128, 0, 255], 0, "second border green");
    let first_visual = UIElement::visual(&first);
    let second_visual = UIElement::visual(&second);
    let first_size = UIElement::render_size(&first);
    let canvas_visual = UIElement::visual(&canvas);
    // Settle: an unchanged frame re-records nothing.
    render(&root, &factory, 16_666_667, 120, 40);
    assert_eq!(root.content_root().recorded_element_count(), 0);

    set_color(&shared, 0xFF00_00FF);
    assert!(
        composition_target::layout_is_clean(&root.content_root()),
        "a brush colour change does not invalidate layout"
    );

    let after = render(&root, &factory, 33_333_334, 120, 40);
    assert_eq!(
        root.content_root().recorded_element_count(),
        2,
        "exactly the two owners are re-recorded"
    );
    assert!(UIElement::visual(&first).same_object(&first_visual), "first visual kept");
    assert!(UIElement::visual(&second).same_object(&second_visual), "second visual kept");
    assert!(UIElement::visual(&canvas).same_object(&canvas_visual), "canvas visual kept");
    assert_eq!(UIElement::render_size(&first), first_size, "no relayout");
    assert_rgba(pixel(&after, 120, 20, 15), [0, 0, 255, 255], 0, "first border repainted blue");
    assert_rgba(pixel(&after, 120, 80, 15), [0, 0, 255, 255], 0, "second border repainted blue");
}
