//! Brush painting and live brush invalidation tests (LAYT-08, plan 03-20): a shared brush's
//! change repaints its owners by re-recording only them (success criterion 3), gradients,
//! brush opacity and transforms, and `XamlCompositionBrushBase`.
//!
//! Ported upstream tests cite their Uno source; trees built from XAML in Uno are built in Rust
//! code with the same asserts (D-12).

mod support;

use std::cell::Cell;

use uno_base::Strong;
use uno_composition::Compositor;
use uno_element::{
    AcrylicBrush, Border, Canvas, ContentControl, GradientBrush, GradientStop, GradientStopCollection, Grid, LinearGradientBrush,
    Page, Panel, RadialGradientBrush, RotateTransform, StackPanel, TranslateTransform, UIElement,
    UIElementCollection, UserControl, XamlCompositionBrushBase, composition_target, hit_test_point,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS,
    PROP_BORDER_CORNERRADIUS, PROP_BRUSH_OPACITY, PROP_BRUSH_RELATIVETRANSFORM, PROP_CANVAS_LEFT,
    PROP_CONTROL_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND,
    PROP_SOLIDCOLORBRUSH_COLOR, TYPE_XAMLCOMPOSITIONBRUSHBASE,
};
use uno_props::{ClassVTable, DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, CornerRadius, Point, SizeF, Thickness};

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

// --- helpers for the gradient tests ----------------------------------------------------------

fn set_brush(element: &DependencyObject, property: u32, brush: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(property), Value::Object(brush.clone()))
        .expect("brush property");
}

fn add_stop(stops: &DependencyObject, offset: f64, argb: u32) -> Strong<DependencyObject> {
    let stop = GradientStop::with(offset, color(argb));
    GradientStopCollection::append(stops, Value::Object(stop.clone())).expect("append stop");
    stop
}

/// A LinearGradientBrush from `start` to `end` with `(offset, argb)` stops.
fn linear(start: (f64, f64), end: (f64, f64), stops: &[(f64, u32)]) -> Strong<DependencyObject> {
    let brush = LinearGradientBrush::create();
    LinearGradientBrush::set_start_point(&brush, Point { x: start.0, y: start.1 }).expect("start");
    LinearGradientBrush::set_end_point(&brush, Point { x: end.0, y: end.1 }).expect("end");
    let collection = GradientBrush::gradient_stops(&brush).expect("stops");
    for &(offset, argb) in stops {
        add_stop(&collection, offset, argb);
    }
    brush
}

/// Renders `element` as the root of a `width` x `height` window at `scale`.
fn render_root(element: &Strong<DependencyObject>, width: f32, height: f32, scale: f32) -> Vec<u8> {
    let root = support::TestRoot::new(SizeF { width, height }, scale);
    root.set_content(element);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    render(
        &root,
        &factory,
        0,
        (width * scale).round() as u32,
        (height * scale).round() as u32,
    )
}

/// `red -> blue` interpolated at `t` (sRGB, Skia's default gradient interpolation).
fn red_blue(t: f32) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    [(255.0 * (1.0 - t)).round() as u8, 0, (255.0 * t).round() as u8, 255]
}

const RED: u32 = 0xFFFF_0000;
const BLUE: u32 = 0xFF00_00FF;

// --- LinearGradientBrush: mapping, spread, opacity, transform --------------------------------

/// A relative-mapped horizontal gradient on a 100x20 Border: the pixel at x=50 is the midpoint
/// colour (LAYT-08 behaviour; WinUI `ApplyWUCBrushProperties` relative points).
#[test]
fn linear_relative_mapping_midpoint_is_mid_colour() {
    let border = sized_border(100.0, 20.0);
    set_background(&border, &linear((0.0, 0.0), (1.0, 0.0), &[(0.0, RED), (1.0, BLUE)]));
    let pixels = render_root(&border, 100.0, 20.0, 1.0);
    assert_rgba(pixel(&pixels, 100, 50, 10), red_blue(50.5 / 100.0), 2, "midpoint");
    assert_rgba(pixel(&pixels, 100, 0, 10), red_blue(0.5 / 100.0), 2, "start");
    assert_rgba(pixel(&pixels, 100, 99, 10), red_blue(99.5 / 100.0), 2, "end");
}

/// Absolute mapping uses element-space points: (0,0)->(50,0) on a 100-wide Border reaches blue
/// at x=50 and clamps (Pad) beyond.
#[test]
fn linear_absolute_mapping_uses_element_points() {
    let border = sized_border(100.0, 20.0);
    let brush = linear((0.0, 0.0), (50.0, 0.0), &[(0.0, RED), (1.0, BLUE)]);
    GradientBrush::set_mapping_mode(&brush, 0).expect("Absolute");
    set_background(&border, &brush);
    let pixels = render_root(&border, 100.0, 20.0, 1.0);
    assert_rgba(pixel(&pixels, 100, 25, 10), red_blue(25.5 / 50.0), 2, "inside the vector");
    assert_rgba(pixel(&pixels, 100, 75, 10), [0, 0, 255, 255], 1, "padded past the end");
}

/// SpreadMethod Repeat and Reflect outside the gradient vector (0 -> 0.25 of a 100-wide Border):
/// Repeat wraps the parameter (Skia Repeat), Reflect mirrors it (Skia Mirror), as Uno's
/// `ConvertGradientExtendMode` maps them.
#[test]
fn spread_repeat_and_reflect_extend_past_the_vector() {
    for (method, expected_t) in [(2_i64, 30.5 / 25.0 - 1.0), (1, 2.0 - 30.5 / 25.0)] {
        let border = sized_border(100.0, 20.0);
        let brush = linear((0.0, 0.0), (0.25, 0.0), &[(0.0, RED), (1.0, BLUE)]);
        GradientBrush::set_spread_method(&brush, method).expect("SpreadMethod");
        set_background(&border, &brush);
        let pixels = render_root(&border, 100.0, 20.0, 1.0);
        assert_rgba(
            pixel(&pixels, 100, 30, 10),
            red_blue(expected_t as f32),
            3,
            &format!("spread method {method} at x=30"),
        );
    }
}

/// Brush.Opacity 0.5 halves the painted alpha, for a solid and a gradient brush.
#[test]
fn brush_opacity_halves_alpha() {
    let border = sized_border(40.0, 20.0);
    let brush = solid(RED);
    support::set_f64(&brush, PROP_BRUSH_OPACITY, 0.5);
    set_background(&border, &brush);
    let pixels = render_root(&border, 40.0, 20.0, 1.0);
    assert_rgba(pixel(&pixels, 40, 20, 10), [255, 0, 0, 127], 1, "solid at opacity 0.5");

    let border = sized_border(40.0, 20.0);
    let brush = linear((0.0, 0.0), (1.0, 0.0), &[(0.0, RED), (1.0, RED)]);
    support::set_f64(&brush, PROP_BRUSH_OPACITY, 0.5);
    set_background(&border, &brush);
    let pixels = render_root(&border, 40.0, 20.0, 1.0);
    assert_rgba(pixel(&pixels, 40, 20, 10), [255, 0, 0, 127], 1, "gradient at opacity 0.5");
}

/// A RelativeTransform RotateTransform 90 about the centre turns a horizontal gradient vertical
/// (`CBrushTypeUtils::ConvertRelativeTransformToAbsolute`).
#[test]
fn relative_transform_rotate_90_turns_gradient_vertical() {
    let border = sized_border(40.0, 40.0);
    let brush = linear((0.0, 0.0), (1.0, 0.0), &[(0.0, RED), (1.0, BLUE)]);
    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 90.0).expect("Angle");
    RotateTransform::set_center_x(&rotate, 0.5).expect("CenterX");
    RotateTransform::set_center_y(&rotate, 0.5).expect("CenterY");
    set_brush(&brush, PROP_BRUSH_RELATIVETRANSFORM, &rotate);
    set_background(&border, &brush);
    let pixels = render_root(&border, 40.0, 40.0, 1.0);
    let top = pixel(&pixels, 40, 20, 2);
    let bottom = pixel(&pixels, 40, 20, 37);
    assert_rgba(top, red_blue(2.5 / 40.0), 3, "top is the gradient start");
    assert_rgba(bottom, red_blue(37.5 / 40.0), 3, "bottom is the gradient end");
    assert_rgba(pixel(&pixels, 40, 2, 20), pixel(&pixels, 40, 37, 20), 1, "rows are uniform");
}

// --- RadialGradientBrush ---------------------------------------------------------------------

/// RadialGradientBrush with GradientOrigin off-centre: the origin paints the first stop, the
/// ellipse edge the last, and the centre pixel is one third along the ray from the origin
/// (origin (25,50), circle centre (50,50) radius 50: the ray through the centre hits the circle
/// at x=100, so t = 25/75).
#[test]
fn radial_origin_off_center_matches_the_focal_formula() {
    let border = sized_border(100.0, 100.0);
    let brush = RadialGradientBrush::create();
    RadialGradientBrush::set_gradient_origin(&brush, Point { x: 0.25, y: 0.5 }).expect("origin");
    let stops = RadialGradientBrush::gradient_stops(&brush);
    add_stop(&stops, 0.0, RED);
    add_stop(&stops, 1.0, BLUE);
    set_background(&border, &brush);
    let pixels = render_root(&border, 100.0, 100.0, 1.0);
    assert_rgba(pixel(&pixels, 100, 25, 50), red_blue(0.0), 6, "origin is the first stop");
    assert_rgba(pixel(&pixels, 100, 50, 50), red_blue(25.5 / 74.5), 4, "centre pixel");
    assert_rgba(pixel(&pixels, 100, 99, 50), red_blue(1.0), 6, "edge is the last stop");
}

// --- live stops ------------------------------------------------------------------------------

/// Changing, adding and removing a GradientStop repaints the owner by re-recording it alone, with
/// no layout pass (Uno `GradientBrush.OnAdded`/`OnRemoved`/stop `InvalidateRender`).
#[test]
fn gradient_stop_live_changes_repaint_without_relayout() {
    let root = support::TestRoot::new(SizeF { width: 100.0, height: 20.0 }, 1.0);
    let border = sized_border(100.0, 20.0);
    let brush = linear((0.0, 0.0), (1.0, 0.0), &[(0.0, RED)]);
    let stops = GradientBrush::gradient_stops(&brush).expect("stops");
    let first = GradientStop::with(1.0, color(RED));
    GradientStopCollection::append(&stops, Value::Object(first.clone())).expect("append");
    set_background(&border, &brush);
    root.set_content(&border);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let before = render(&root, &factory, 0, 100, 20);
    assert_rgba(pixel(&before, 100, 90, 10), [255, 0, 0, 255], 0, "all red");

    GradientStop::set_color(&first, color(BLUE)).expect("stop colour");
    assert!(composition_target::layout_is_clean(&root.content_root()));
    let changed = render(&root, &factory, 1, 100, 20);
    assert_eq!(root.content_root().recorded_element_count(), 1, "stop colour re-records");
    assert_rgba(pixel(&changed, 100, 99, 10), red_blue(99.5 / 100.0), 2, "stop colour applied");

    let green = GradientStop::with(0.5, color(0xFF00_FF00));
    GradientStopCollection::insert_at(&stops, 1, Value::Object(green)).expect("insert");
    assert!(composition_target::layout_is_clean(&root.content_root()));
    let added = render(&root, &factory, 2, 100, 20);
    assert_eq!(root.content_root().recorded_element_count(), 1, "added stop re-records");
    assert!(pixel(&added, 100, 50, 10)[1] > 240, "the added green stop shows at x=50");

    GradientStopCollection::remove_at(&stops, 1).expect("remove");
    let removed = render(&root, &factory, 3, 100, 20);
    assert_eq!(root.content_root().recorded_element_count(), 1, "removed stop re-records");
    assert_rgba(pixel(&removed, 100, 50, 10), red_blue(50.5 / 100.0), 2, "back to red->blue");
}

// --- XamlCompositionBrushBase ----------------------------------------------------------------

thread_local! {
    static CONNECTED: Cell<u32> = const { Cell::new(0) };
    static DISCONNECTED: Cell<u32> = const { Cell::new(0) };
}

/// A test subclass's `OnConnected`: supplies a green CompositionColorBrush and, re-entrantly,
/// changes a property of the brush being connected (T-03-43).
fn test_on_connected(brush: &DependencyObject) {
    CONNECTED.with(|count| count.set(count.get() + 1));
    let composition = Compositor::new().create_color_brush_with_color(0xFF00_FF00);
    XamlCompositionBrushBase::set_composition_brush(brush, Some(&composition.as_brush()));
    XamlCompositionBrushBase::set_fallback_color(brush, color(0xFF12_3456)).expect("fallback");
}

fn test_on_disconnected(_brush: &DependencyObject) {
    DISCONNECTED.with(|count| count.set(count.get() + 1));
}

static TEST_COMPOSITION_BRUSH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_XAMLCOMPOSITIONBRUSHBASE),
    base: Some(XamlCompositionBrushBase::class_vtable()),
    on_connected: Some(test_on_connected),
    on_disconnected: Some(test_on_disconnected),
    ..ClassVTable::EMPTY
};

static FALLBACK_ONLY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_XAMLCOMPOSITIONBRUSHBASE),
    base: Some(XamlCompositionBrushBase::class_vtable()),
    ..ClassVTable::EMPTY
};

/// A XamlCompositionBrushBase subclass whose OnConnected supplies a CompositionColorBrush paints
/// that colour; OnDisconnected runs when its last owner leaves the tree (Uno
/// `Given_XamlCompositionBrushBase.TestBrush`: `OnConnected() => CompositionBrush = Brush`).
#[test]
fn composition_brush_from_on_connected_paints_and_disconnects() {
    CONNECTED.with(|count| count.set(0));
    DISCONNECTED.with(|count| count.set(0));
    let root = support::TestRoot::new(SizeF { width: 40.0, height: 20.0 }, 1.0);
    let canvas = Canvas::create();
    let brush = XamlCompositionBrushBase::create_with_class(&TEST_COMPOSITION_BRUSH_VTABLE);
    let first = sized_border(20.0, 20.0);
    let second = sized_border(20.0, 20.0);
    support::set_f64(&second, PROP_CANVAS_LEFT, 20.0);
    set_background(&first, &brush);
    set_background(&second, &brush);
    append_child(&canvas, &first);
    append_child(&canvas, &second);
    root.set_content(&canvas);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");

    let pixels = render(&root, &factory, 0, 40, 20);
    assert_eq!(CONNECTED.with(Cell::get), 1, "connected once for two owners");
    assert_rgba(pixel(&pixels, 40, 10, 10), [0, 255, 0, 255], 0, "composition brush colour");
    assert_rgba(pixel(&pixels, 40, 30, 10), [0, 255, 0, 255], 0, "second owner");

    let children = Panel::children(&canvas).expect("children");
    UIElementCollection::remove_at(&children, 0).expect("remove first");
    assert_eq!(DISCONNECTED.with(Cell::get), 0, "one owner remains");
    UIElementCollection::remove_at(&children, 0).expect("remove second");
    assert_eq!(DISCONNECTED.with(Cell::get), 1, "disconnected when the last owner leaves");
    assert_eq!(uno_element::owner_link_count(), 0, "no owner links remain");
}

/// With no CompositionBrush, a XamlCompositionBrushBase paints FallbackColor (with opacity).
#[test]
fn fallback_color_paints_without_composition_brush() {
    let border = sized_border(20.0, 20.0);
    let brush = XamlCompositionBrushBase::create_with_class(&FALLBACK_ONLY_VTABLE);
    XamlCompositionBrushBase::set_fallback_color(&brush, color(BLUE)).expect("FallbackColor");
    set_background(&border, &brush);
    let pixels = render_root(&border, 20.0, 20.0, 1.0);
    assert_rgba(pixel(&pixels, 20, 10, 10), [0, 0, 255, 255], 0, "fallback colour");
}

/// Owners hold brushes, never the reverse: a removed owner is released and its link dropped
/// (T-03-44).
#[test]
fn removed_owner_is_released_and_unlinked() {
    let root = support::TestRoot::new(SizeF { width: 40.0, height: 20.0 }, 1.0);
    let canvas = Canvas::create();
    let shared = solid(RED);
    let owner = sized_border(20.0, 20.0);
    set_background(&owner, &shared);
    append_child(&canvas, &owner);
    root.set_content(&canvas);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    render(&root, &factory, 0, 40, 20);
    let weak = owner.downgrade();
    drop(owner);
    UIElementCollection::clear(&Panel::children(&canvas).expect("children")).expect("clear");
    assert!(weak.upgrade().is_none(), "the shared brush does not keep its owner alive");
    assert_eq!(uno_element::owner_link_count(), 0);
}

// --- ported Uno tests: Given_LinearGradientBrush (unit) ---------------------------------------
// uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml_Media/Given_LinearGradientBrush.cs

const DELTA: f64 = 0.001;

fn assert_points_almost_equal(expected: (f64, f64), actual: Point) {
    assert!((expected.0 - actual.x).abs() <= DELTA, "x: {} vs {}", expected.0, actual.x);
    assert!((expected.1 - actual.y).abs() <= DELTA, "y: {} vs {}", expected.1, actual.y);
}

fn angle_brush(angle: f64) -> Strong<DependencyObject> {
    LinearGradientBrush::with_stops_and_angle(&GradientStopCollection::create(), angle)
}

#[test]
fn when_default_constructor() {
    let linear = LinearGradientBrush::create();
    assert_points_almost_equal((0.0, 0.0), LinearGradientBrush::start_point(&linear));
    assert_points_almost_equal((1.0, 1.0), LinearGradientBrush::end_point(&linear));
}

#[test]
fn when_zero_angle() {
    let linear = angle_brush(0.0);
    assert_points_almost_equal((0.0, 0.0), LinearGradientBrush::start_point(&linear));
    assert_points_almost_equal((1.0, 0.0), LinearGradientBrush::end_point(&linear));
}

#[test]
fn when_full_angle() {
    let linear = angle_brush(360.0);
    assert_points_almost_equal((0.0, 0.0), LinearGradientBrush::start_point(&linear));
    assert_points_almost_equal((1.0, 0.0), LinearGradientBrush::end_point(&linear));
}

#[test]
fn when_three_times_full_angle() {
    let linear = angle_brush(1080.0);
    assert_points_almost_equal((0.0, 0.0), LinearGradientBrush::start_point(&linear));
    assert_points_almost_equal((1.0, 0.0), LinearGradientBrush::end_point(&linear));
}

#[test]
fn when_negative_full_angle() {
    let linear = angle_brush(-360.0);
    assert_points_almost_equal((0.0, 0.0), LinearGradientBrush::start_point(&linear));
    assert_points_almost_equal((1.0, 0.0), LinearGradientBrush::end_point(&linear));
}

#[test]
fn when_half_angle() {
    let linear = angle_brush(180.0);
    assert_points_almost_equal((0.0, 0.0), LinearGradientBrush::start_point(&linear));
    assert_points_almost_equal((-1.0, 0.0), LinearGradientBrush::end_point(&linear));
}

#[test]
fn when_right_angle() {
    let linear = angle_brush(90.0);
    assert_points_almost_equal((0.0, 0.0), LinearGradientBrush::start_point(&linear));
    assert_points_almost_equal((0.0, 1.0), LinearGradientBrush::end_point(&linear));
}

#[test]
fn when_negative_right_angle() {
    let linear = angle_brush(-90.0);
    assert_points_almost_equal((0.0, 0.0), LinearGradientBrush::start_point(&linear));
    assert_points_almost_equal((0.0, -1.0), LinearGradientBrush::end_point(&linear));
}

#[test]
#[allow(clippy::approx_constant)] // Uno's literal expectation (-0.7071, 0.7071).
fn when_135_angle() {
    let linear = angle_brush(135.0);
    assert_points_almost_equal((0.0, 0.0), LinearGradientBrush::start_point(&linear));
    assert_points_almost_equal((-0.7071, 0.7071), LinearGradientBrush::end_point(&linear));
}

#[test]
fn when_arbitrary_angle() {
    let linear = angle_brush(78035.0);
    assert_points_almost_equal((0.0, 0.0), LinearGradientBrush::start_point(&linear));
    assert_points_almost_equal((0.0871, -0.9961), LinearGradientBrush::end_point(&linear));
}

// --- ported Uno tests: Given_LinearGradientBrush_UITest ---------------------------------------
// uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_LinearGradientBrush_UITest.cs
// (the Rectangle is a Border with the same size and fill, D-12)

#[test]
fn when_gradient_stops_changed() {
    let uno_green = 0xFF6C_E5AE;
    let uno_blue = 0xFF22_9DFC;
    let uno_purple = 0xFF7A_69F5;
    let uno_red = 0xFFF6_5678;
    let brush = linear(
        (0.0, 0.0),
        (1.0, 1.0),
        &[
            (0.0, uno_green),
            (0.1, uno_green),
            (0.40, uno_blue),
            (0.60, uno_purple),
            (0.9, uno_red),
            (1.0, uno_red),
        ],
    );
    let rectangle = sized_border(150.0, 100.0);
    set_background(&rectangle, &brush);
    let root = support::TestRoot::new(SizeF { width: 150.0, height: 100.0 }, 1.0);
    root.set_content(&rectangle);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let before = render(&root, &factory, 0, 150, 100);

    let stops = GradientBrush::gradient_stops(&brush).expect("stops");
    GradientStopCollection::remove_at(&stops, 2).expect("remove");
    GradientStopCollection::remove_at(&stops, 2).expect("remove");

    let after = render(&root, &factory, 1, 150, 100);
    assert_ne!(after, before, "dropping the two middle stops changes the pixels");
}

#[test]
fn when_opacity_is_specified() {
    let grid = Grid::create();
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let brush = linear((0.0, 0.0), (1.0, 1.0), &[(0.0, RED), (1.0, RED)]);
    support::set_f64(&brush, PROP_BRUSH_OPACITY, 0.5);
    set_brush(&grid, PROP_PANEL_BACKGROUND, &brush);
    // `ScreenShot(grid, opaque: true)` composites over an opaque white background.
    let page = Border::create();
    set_background(&page, &solid(0xFFFF_FFFF));
    Border::set_child(&page, Some(&grid)).expect("Child");
    let pixels = render_root(&page, 200.0, 200.0, 1.0);
    assert_rgba(pixel(&pixels, 200, 100, 100), [255, 128, 128, 255], 20, "red at opacity 0.5 over white");
}

// --- ported Uno tests: Given_Border (gradient cases) ------------------------------------------
// uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs

/// `Border_CornerRadius_GradientBrush` (Border_CornerRadius_Gradient.xaml built in code): a
/// gradient BorderBrush on a rounded child leaves the child's green background in the centre.
#[test]
fn border_corner_radius_gradient_brush() {
    let red_border = sized_border(500.0, 500.0);
    set_background(&red_border, &solid(RED));
    let green_border = sized_border(300.0, 300.0);
    set_background(&green_border, &solid(0xFF00_FF00));
    let purple_blue = linear((0.0, 0.0), (0.0, 1.0), &[(0.70, 0xFF80_0080), (0.50, BLUE)]);
    set_brush(&green_border, PROP_BORDER_BORDERBRUSH, &purple_blue);
    green_border
        .set_value(
            PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
            Value::Struct(StructValue::Thickness(Thickness {
                left: 2.0,
                top: 2.0,
                right: 2.0,
                bottom: 2.0,
            })),
        )
        .expect("BorderThickness");
    green_border
        .set_value(
            PropertyIndex(PROP_BORDER_CORNERRADIUS),
            Value::Struct(StructValue::CornerRadius(CornerRadius {
                top_left: 10.0,
                top_right: 10.0,
                bottom_right: 10.0,
                bottom_left: 10.0,
            })),
        )
        .expect("CornerRadius");
    Border::set_child(&red_border, Some(&green_border)).expect("Child");
    let grid = Grid::create();
    let children = Panel::children(&grid).expect("children");
    UIElementCollection::append(&children, Value::Object(red_border.clone())).expect("append");
    let pixels = render_root(&grid, 500.0, 500.0, 1.0);
    assert_rgba(pixel(&pixels, 500, 250, 250), [0, 255, 0, 255], 10, "RedBorder centre is green");
}

/// `When_Gradient_Rendered_At_Twice_The_Scale_Then_Edges_Stay_Opaque`: a gradient fill rendered
/// at scale 2 keeps fully opaque edge pixels.
#[test]
fn when_gradient_rendered_at_twice_the_scale_then_edges_stay_opaque() {
    let border = sized_border(300.0, 300.0);
    set_background(&border, &linear((0.0, 0.0), (1.0, 0.0), &[(0.0, RED), (1.0, BLUE)]));
    let pixels = render_root(&border, 300.0, 300.0, 2.0);
    assert_eq!(pixel(&pixels, 600, 300, 0)[3], 255, "top edge");
    assert_eq!(pixel(&pixels, 600, 0, 300)[3], 255, "left edge");
    assert_eq!(pixel(&pixels, 600, 300, 599)[3], 255, "bottom edge");
    assert_eq!(pixel(&pixels, 600, 599, 300)[3], 255, "right edge");
}

// --- ported Uno tests: Given_Canvas_Measurement ----------------------------------------------
// uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Canvas_Measurement.cs

/// `ImageAssert.GetColorBounds`: the bounding box of the pixels within `tolerance` of `rgb`, as
/// `(x, y, max_x - x, max_y - y)`.
fn color_bounds(pixels: &[u8], width: u32, rgb: [u8; 3], tolerance: i32) -> (u32, u32, u32, u32) {
    let height = pixels.len() as u32 / (width * 4);
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..height {
        for x in 0..width {
            let p = pixel(pixels, width, x, y);
            let close = (0..3).all(|i| (i32::from(p[i]) - i32::from(rgb[i])).abs() <= tolerance)
                && p[3] > 250;
            if close {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    (min_x, min_y, max_x - min_x, max_y - min_y)
}

#[test]
fn when_canvas_larger_than_parent_should_not_clip() {
    let outer = Grid::create();
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    let inner = Grid::create();
    support::set_f64(&inner, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    set_brush(&inner, PROP_PANEL_BACKGROUND, &solid(RED));
    support::set_enum(&inner, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 3);
    let canvas = Canvas::create();
    set_brush(&canvas, PROP_PANEL_BACKGROUND, &solid(BLUE));
    support::set_f64(&canvas, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&canvas, PROP_FRAMEWORKELEMENT_MINHEIGHT, 400.0);
    support::set_enum(&canvas, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    append_child(&inner, &canvas);
    append_child(&outer, &inner);
    let pixels = render_root(&outer, 300.0, 300.0, 1.0);
    assert_eq!(color_bounds(&pixels, 300, [255, 0, 0], 5), (200, 100, 99, 99), "red bounds");
    assert_eq!(color_bounds(&pixels, 300, [0, 0, 255], 5), (0, 100, 199, 199), "blue bounds");
}

// --- ported Uno tests: Given_Transform (brush relative transform) -----------------------------
// uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_Transform.cs

fn split_brush(relative_transform: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let brush = linear(
        (0.0, 0.0),
        (1.0, 0.0),
        &[(0.0, RED), (0.5, RED), (0.5, BLUE), (1.0, BLUE)],
    );
    set_brush(&brush, PROP_BRUSH_RELATIVETRANSFORM, relative_transform);
    brush
}

#[test]
fn when_transform_shared_by_brushes_then_discarded_brushes_collected() {
    let transform = TranslateTransform::create();
    let root_panel = StackPanel::create();
    support::set_f64(&root_panel, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&root_panel, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    set_brush(&root_panel, PROP_PANEL_BACKGROUND, &solid(0xFFFF_FFFF));
    let root = support::TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    root.set_content(&root_panel);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    render(&root, &factory, 0, 100, 100);

    let mut brush_refs = Vec::new();
    for _ in 0..5 {
        let brush = split_brush(&transform);
        let border = sized_border(40.0, 10.0);
        set_background(&border, &brush);
        append_child(&root_panel, &border);
        brush_refs.push(brush.downgrade());
    }
    render(&root, &factory, 1, 100, 100);
    UIElementCollection::clear(&Panel::children(&root_panel).expect("children")).expect("clear");
    render(&root, &factory, 2, 100, 100);
    for brush_ref in &brush_refs {
        assert!(
            brush_ref.upgrade().is_none(),
            "A discarded brush using the shared transform was not collected."
        );
    }

    // Red on the left half, blue on the right; moving the relative transform by half the width
    // turns it all red.
    let survivor = sized_border(40.0, 10.0);
    support::set_enum(&survivor, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_background(&survivor, &split_brush(&transform));
    append_child(&root_panel, &survivor);
    let before = render(&root, &factory, 3, 100, 100);
    assert_rgba(pixel(&before, 100, 30, 5), [0, 0, 255, 255], 5, "blue before");

    TranslateTransform::set_x(&transform, 0.5).expect("X");
    let after = render(&root, &factory, 4, 100, 100);
    assert_rgba(pixel(&after, 100, 30, 5), [255, 0, 0, 255], 5, "red after the transform moved");
}

// --- AcrylicBrush (CTRL-03, plan 08-25) ------------------------------------------------------

fn acrylic(tint: u32, tint_opacity: f64) -> Strong<DependencyObject> {
    let brush = AcrylicBrush::create();
    AcrylicBrush::set_tint_color(&brush, color(tint)).expect("TintColor");
    AcrylicBrush::set_tint_opacity(&brush, tint_opacity).expect("TintOpacity");
    brush
}

/// A Canvas of `width` x `height` with `backdrop` Borders (`left`, width, argb) behind an
/// acrylic Border covering the whole canvas.
fn acrylic_scene(
    width: f64,
    height: f64,
    backdrop: &[(f64, f64, u32)],
    brush: &Strong<DependencyObject>,
) -> Strong<DependencyObject> {
    let canvas = Canvas::create();
    support::set_f64(&canvas, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&canvas, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    for &(left, w, argb) in backdrop {
        let border = sized_border(w, height);
        support::set_f64(&border, PROP_CANVAS_LEFT, left);
        set_background(&border, &solid(argb));
        append_child(&canvas, &border);
    }
    let top = sized_border(width, height);
    set_background(&top, brush);
    append_child(&canvas, &top);
    canvas
}

/// Tracer: an AcrylicBrush loads as a real type and paints Uno's acrylic material headlessly —
/// the blurred backdrop (red and blue mix across their edge), tinted (not the bare backdrop),
/// opaque over an opaque backdrop (not transparent), with the noise grain making a backdrop of
/// one colour non-uniform (not a flat colour).
#[test]
fn acrylic_brush_loads_and_paints_tinted_noise() {
    let loaded = uno_element::activation::activate("Microsoft.UI.Xaml.Media.AcrylicBrush")
        .expect("AcrylicBrush is an activatable model type");
    assert!(XamlCompositionBrushBase::is_xaml_composition_brush(&loaded));

    // Two colours side by side: the blur mixes them across the edge.
    let brush = acrylic(0xFFFF_FFFF, 0.5);
    let scene = acrylic_scene(
        120.0,
        40.0,
        &[(0.0, 60.0, RED), (60.0, 60.0, BLUE)],
        &brush,
    );
    let pixels = render_root(&scene, 120.0, 40.0, 1.0);
    let edge = pixel(&pixels, 120, 60, 20);
    assert_eq!(edge[3], 255, "acrylic over an opaque backdrop is opaque: {edge:?}");
    assert!(
        edge[0] > 40 && edge[2] > 40,
        "the blurred backdrop mixes red and blue at their edge: {edge:?}"
    );
    let left = pixel(&pixels, 120, 5, 20);
    assert!(left[0] > left[2], "the left side keeps the red backdrop's hue: {left:?}");
    assert_ne!(left, [255, 0, 0, 255], "the backdrop is tinted, not shown bare");

    // One colour behind: without noise the result would be one flat colour.
    let brush = acrylic(0xFF20_2020, 0.5);
    let scene = acrylic_scene(64.0, 64.0, &[(0.0, 64.0, 0xFF80_8080)], &brush);
    let pixels = render_root(&scene, 64.0, 64.0, 1.0);
    let mut distinct = std::collections::BTreeSet::new();
    for y in 16..48 {
        for x in 16..48 {
            let p = pixel(&pixels, 64, x, y);
            assert_eq!(p[3], 255, "opaque at ({x},{y})");
            distinct.insert(p);
        }
    }
    assert!(
        distinct.len() > 1,
        "the noise grain makes a uniform backdrop non-uniform"
    );
    let center = pixel(&pixels, 64, 32, 32);
    assert!(
        center[..3].iter().all(|&c| (i32::from(c) - 0x80).abs() > 4),
        "the dark tint changes the grey backdrop: {center:?}"
    );
}

// --- Given_AcrylicBrush (uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/) ------

fn acrylic_with_luminosity(tint: u32, tint_opacity: f64, luminosity: f64) -> Strong<DependencyObject> {
    let brush = acrylic(tint, tint_opacity);
    AcrylicBrush::set_tint_luminosity_opacity(&brush, Some(luminosity)).expect("TintLuminosityOpacity");
    brush
}

/// Uno `When_Drawn`: an AcrylicBrush over content looks like that content blurred (sigma 30,
/// clamped edges) with the 2% noise tiled on top (`ImageAssert.AreSimilarAsync(..., 0.04)`). Uno
/// builds the brush with its own defaults (transparent `TintColor`, `TintOpacity` 0.5); the port's
/// defaults are WinUI's IDL ones, so the test sets Uno's values explicitly. The backdrop is two
/// solid halves instead of the `test_image_200_200.png` asset, the expected image is drawn with
/// the same seam verbs Uno's test uses (a blur image filter, then the noise at 0.02), and the
/// comparison is Uno's `AreSimilarAsync` RMSD at the test's 0.04 threshold.
#[test]
fn when_drawn() {
    const W: u32 = 120;
    const H: u32 = 60;
    let brush = acrylic(0x0000_0000, 0.5);
    let scene = acrylic_scene(
        f64::from(W),
        f64::from(H),
        &[(0.0, 60.0, RED), (60.0, 60.0, BLUE)],
        &brush,
    );
    let actual = render_root(&scene, W as f32, H as f32, 1.0);

    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let mut target = factory.create_software_target(W, H).expect("software target");
    let bounds = uno_gfx::RectF { x: 0.0, y: 0.0, width: W as f32, height: H as f32 };
    {
        let session = target.session();
        session.draw_rect_color(&uno_gfx::RectF { width: 60.0, ..bounds }, RED);
        session.draw_rect_color(&uno_gfx::RectF { x: 60.0, width: 60.0, ..bounds }, BLUE);
        let blur = uno_gfx::EffectNode::Blur {
            source: Box::new(uno_gfx::EffectNode::SourceInput),
            sigma: 30.0,
            clamp_edge: true,
        };
        let filter = factory.create_effect_filter(&blur, &bounds).expect("blur filter");
        session.draw_effect_backdrop(filter.as_ref(), 1.0);
        let noise = factory
            .create_image_decoder()
            .decode(include_bytes!("../assets/NoiseAsset256x256.png"))
            .expect("noise asset");
        session.draw_image_tiled(
            noise.first_picture().expect("noise picture").as_ref(),
            bounds,
            uno_gfx::EdgeExtend::Wrap,
            uno_gfx::EdgeExtend::Wrap,
            0.02,
        );
    }
    let expected = target.read_pixels();
    let rmsd = similarity_rmsd(&actual, &expected);
    assert!(
        rmsd < 0.04,
        "the actual image is not the same as the expected one. actual RSMD: {rmsd} threshold: 0.04"
    );
}

/// Uno `ImageAssert.AreSimilarAsync`'s error: the root-mean-square difference of the
/// alpha-premultiplied, 0..1-scaled RGBA channels (ImageMagick-style; 0.022 is "visible").
fn similarity_rmsd(actual: &[u8], expected: &[u8]) -> f64 {
    const SCALE: f64 = 1.0 / 255.0;
    let mut squares = 0.0;
    for (a, e) in actual.as_chunks::<4>().0.iter().zip(expected.as_chunks::<4>().0) {
        let (aa, ea) = (f64::from(a[3]) * SCALE, f64::from(e[3]) * SCALE);
        for c in 0..3 {
            let d = SCALE * (ea * f64::from(e[c]) - aa * f64::from(a[c]));
            squares += d * d;
        }
        squares += (ea - aa) * (ea - aa);
    }
    (squares / (actual.len() / 4) as f64 / 4.0).sqrt()
}

/// Uno `When_Backdrop_DoesNotSampleOutsideElementBounds` (uno#21231): a white-tinted acrylic
/// over a white 80x80 area inside a thick black border stays uniformly white — the blur clamps
/// to the element's own backdrop instead of bleeding the black border in.
#[test]
fn when_backdrop_does_not_sample_outside_element_bounds() {
    let acrylic_border = Border::create();
    let brush = AcrylicBrush::create();
    AcrylicBrush::set_tint_color(&brush, color(0xFFFF_FFFF)).expect("TintColor");
    set_background(&acrylic_border, &brush);

    let white = sized_border(80.0, 80.0);
    set_background(&white, &solid(0xFFFF_FFFF));
    set_brush(&white, uno_meta::tables::PROP_BORDER_CHILD, &acrylic_border);

    let outer = Border::create();
    support::set_enum(&outer, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&outer, uno_meta::tables::PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_thickness(
        &outer,
        PROP_BORDER_BORDERTHICKNESS,
        Thickness { left: 50.0, top: 50.0, right: 50.0, bottom: 50.0 },
    );
    set_brush(&outer, PROP_BORDER_BORDERBRUSH, &solid(0xFF00_0000));
    set_brush(&outer, uno_meta::tables::PROP_BORDER_CHILD, &white);

    let pixels = render_root(&outer, 180.0, 180.0, 1.0);
    let center = pixel(&pixels, 180, 90, 90);
    let corner = pixel(&pixels, 180, 52, 52);
    let max_diff = (0..3)
        .map(|i| (i32::from(center[i]) - i32::from(corner[i])).abs())
        .max()
        .unwrap_or(0);
    assert!(
        max_diff <= 10,
        "Corner pixel ({corner:?}) differs too much from center pixel ({center:?}). Max channel \
         diff: {max_diff}. This indicates blur is sampling outside the backdrop area."
    );
}

/// Uno `When_AcrylicBrush_Over_Black_Background_Light_Theme`: the Light
/// `AcrylicInAppFillColorDefaultBrush` (TintColor #FCFCFC, TintOpacity 0, TintLuminosityOpacity
/// 0.85 — the theme lookup itself is `when_tint_luminosity_opacity_is_set_by_theme_resources` in
/// uno-theme-fluent) over black lifts the result to a light pixel (WinUI ~#D4D4D4).
#[test]
fn when_acrylic_brush_over_black_background_light_theme() {
    let brush = acrylic_with_luminosity(0xFFFC_FCFC, 0.0, 0.85);
    let scene = acrylic_scene(100.0, 100.0, &[(0.0, 100.0, 0xFF00_0000)], &brush);
    let pixels = render_root(&scene, 100.0, 100.0, 1.0);
    let center = pixel(&pixels, 100, 50, 50);
    assert!(
        center[0] > 0x80,
        "Expected a light pixel (R > 0x80), but got {center:?}. The acrylic luminosity layer \
         should lift the brightness significantly."
    );
}

/// Uno `When_AcrylicBrush_Over_Saturated_Content_Keeps_Its_Hue`: the Dark
/// `AcrylicInAppFillColorDefaultBrush` (TintColor #2C2C2C, TintOpacity 0.15,
/// TintLuminosityOpacity 0.96) over red leaves a dark but clearly red result (about #871818),
/// not a flat grey: the backdrop keeps its hue and takes only the luminosity's brightness.
#[test]
fn when_acrylic_brush_over_saturated_content_keeps_its_hue() {
    let brush = acrylic_with_luminosity(0xFF2C_2C2C, 0.15, 0.96);
    let scene = acrylic_scene(100.0, 100.0, &[(0.0, 100.0, RED)], &brush);
    let pixels = render_root(&scene, 100.0, 100.0, 1.0);
    let center = pixel(&pixels, 100, 50, 50);
    assert!(
        i32::from(center[0]) - i32::from(center[1].max(center[2])) > 60,
        "Expected the red content to keep its hue through the acrylic, but got {center:?}."
    );
}

/// WinUI `AcrylicBrush::UpdateAcrylicBrush`: `AlwaysUseFallback` makes the brush a colour brush
/// of `FallbackColor` (Uno at the pin re-creates the acrylic regardless; the port follows WinUI).
#[test]
fn acrylic_always_use_fallback_paints_fallback_color() {
    let brush = acrylic(0xFFFF_FFFF, 0.5);
    XamlCompositionBrushBase::set_fallback_color(&brush, color(BLUE)).expect("FallbackColor");
    AcrylicBrush::set_always_use_fallback(&brush, true).expect("AlwaysUseFallback");
    let scene = acrylic_scene(40.0, 40.0, &[(0.0, 40.0, RED)], &brush);
    let pixels = render_root(&scene, 40.0, 40.0, 1.0);
    assert_rgba(pixel(&pixels, 40, 20, 20), [0, 0, 255, 255], 0, "fallback colour");
}

/// WinUI `GetEffectiveTintColor` / `GetEffectiveLuminosityColor` on the Fluent values: an
/// explicit `TintLuminosityOpacity` keeps the tint alpha at `A * TintOpacity` and the
/// luminosity colour is the tint at that opacity; without it the tint opacity modifier (0.45 at
/// white) applies and the luminosity opacity maps the tint opacity into [0.15, 1.03].
#[test]
fn acrylic_effective_tint_and_luminosity_colors() {
    let dark = acrylic_with_luminosity(0xFF2C_2C2C, 0.15, 0.96);
    assert_eq!(
        AcrylicBrush::effective_tint_color(&dark),
        Color { a: 38, r: 0x2C, g: 0x2C, b: 0x2C }
    );
    assert_eq!(
        AcrylicBrush::effective_luminosity_color(&dark),
        Color { a: 244, r: 0x2C, g: 0x2C, b: 0x2C }
    );

    // White at TintOpacity 1 without TintLuminosityOpacity: 255 * 0.45 = 114.75 -> 115.
    let white = acrylic(0xFFFF_FFFF, 1.0);
    assert_eq!(AcrylicBrush::effective_tint_color(&white).a, 115);
    let luminosity = AcrylicBrush::effective_luminosity_color(&white);
    // V clamps to 0.965 -> (byte)(0.965 * 255) = 246; opacity min(1.03, 1) -> 255.
    assert_eq!(luminosity, Color { a: 255, r: 246, g: 246, b: 246 });

    // The generated setter coerces to [0, 1] (CoerceToZeroOneRange).
    AcrylicBrush::set_tint_opacity(&white, 3.0).expect("TintOpacity");
    assert_eq!(AcrylicBrush::tint_opacity(&white), 1.0);
}

/// The IDL defaults (AcrylicBrush.h `sc_defaultTintColor` {204,255,255,255},
/// `sc_defaultTintOpacity` 1.0), `AlwaysUseFallback` false and a null `TintLuminosityOpacity`.
#[test]
fn acrylic_brush_defaults_match_the_idl() {
    let brush = AcrylicBrush::create();
    assert_eq!(
        AcrylicBrush::tint_color(&brush),
        Color { a: 204, r: 255, g: 255, b: 255 }
    );
    assert_eq!(AcrylicBrush::tint_opacity(&brush), 1.0);
    assert!(!AcrylicBrush::always_use_fallback(&brush));
    assert_eq!(AcrylicBrush::tint_luminosity_opacity(&brush), None);
}

/// `BaseContentRenderer.cpp:1232-1270`: a Page fills its own box with `Background`, without its
/// margin, and follows the brush. The pointer does not hit it there (`uielement.cpp:14326-14350`).
#[test]
fn a_page_paints_its_background() {
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 100.0 }, 1.0);
    let page = Page::create();
    let brush = solid(RED);
    set_brush(&page, PROP_CONTROL_BACKGROUND, &brush);
    let margin = Thickness { left: 20.0, top: 20.0, right: 20.0, bottom: 20.0 };
    support::set_thickness(&page, PROP_FRAMEWORKELEMENT_MARGIN, margin);
    root.set_content(&page);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let mut now_ns = 0;
    let mut check = |expected: [u8; 4], what: &str| {
        let frame = render(&root, &factory, now_ns, 200, 100);
        now_ns += 16_666_667;
        for (x, y) in [(20, 20), (179, 20), (20, 79), (179, 79)] {
            assert_rgba(pixel(&frame, 200, x, y), expected, 0, what);
        }
        for (x, y) in [(19, 50), (180, 50), (100, 19), (100, 80)] {
            assert_rgba(pixel(&frame, 200, x, y), [0; 4], 0, "the margin");
        }
    };

    check([255, 0, 0, 255], "the first frame");
    let hits = hit_test_point(&root.content_root(), Point { x: 100.0, y: 50.0 }, false);
    assert!(!hits.iter().any(|hit| hit.ptr_eq(&page)), "a Page is not hit through its Background");
    set_color(&brush, BLUE);
    check([0, 0, 255, 255], "a new colour of the brush");
    page.set_value(PropertyIndex(PROP_CONTROL_BACKGROUND), Value::Null).expect("no Background");
    check([0; 4], "no brush");
    set_brush(&page, PROP_CONTROL_BACKGROUND, &solid(0xFF00_8000));
    check([0, 128, 0, 255], "another brush");
}

/// `Page_Partial.cpp:532-533` turns the background on for a Page only.
#[test]
fn only_a_page_paints_its_background() {
    for control in [UserControl::create(), ContentControl::create()] {
        set_brush(&control, PROP_CONTROL_BACKGROUND, &solid(RED));
        let frame = render_root(&control, 40.0, 40.0, 1.0);
        assert_eq!(UIElement::render_size(&control).width, 40.0);
        assert!(frame.iter().all(|&channel| channel == 0), "nothing is painted");
    }
}
