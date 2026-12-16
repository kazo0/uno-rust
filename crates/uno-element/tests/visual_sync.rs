//! Visual sync, selective re-record and `ElementCompositionPreview.GetElementVisual` tests
//! (APP-04, REND-01, D-13), including the ported Uno `When_CornerRadius_AntiAliasing`
//! (`Given_Border.cs`).

mod support;

use uno_base::Strong;
use uno_element::{
    Border, Canvas, ElementCompositionPreview, UIElement, composition_target,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS,
    PROP_BORDER_CORNERRADIUS, PROP_BORDER_PADDING, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_SOLIDCOLORBRUSH_COLOR,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, CornerRadius, RectF, SizeF, Thickness};

fn thickness(all: f64) -> Thickness {
    Thickness {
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

fn damage_contains(damage: &[RectF], x: f32, y: f32) -> bool {
    damage
        .iter()
        .any(|rect| x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height)
}

/// A 200x120 Border with background, border, corner radius and padding (border-basic's root).
fn build_root_border() -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border, 0xFF2E_7D32);
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
            Value::Struct(StructValue::Thickness(thickness(3.5))),
        )
        .expect("BorderThickness");
    border
        .set_value(
            PropertyIndex(PROP_BORDER_CORNERRADIUS),
            Value::Struct(StructValue::CornerRadius(CornerRadius {
                top_left: 8.0,
                top_right: 4.0,
                bottom_right: 12.0,
                bottom_left: 0.0,
            })),
        )
        .expect("CornerRadius");
    border
        .set_value(
            PropertyIndex(PROP_BORDER_PADDING),
            Value::Struct(StructValue::Thickness(thickness(4.0))),
        )
        .expect("Padding");
    border
}

#[test]
fn no_change_second_frame_records_zero_elements_and_visuals() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 120.0,
        },
        1.0,
    );
    let border = build_root_border();
    root.set_content(&border);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");

    let first = composition_target::frame(&root.content_root(), &factory, 0).expect("first frame");
    assert_eq!(
        root.content_root().recorded_element_count(),
        1,
        "the first frame records the border's content"
    );
    assert_eq!(root.content_root().recorded_visual_count(), 0);
    assert!(!first.damage.is_empty(), "the first frame damages the border");

    let second =
        composition_target::frame(&root.content_root(), &factory, 16_666_667).expect("second frame");
    assert_eq!(
        root.content_root().recorded_element_count(),
        0,
        "an unchanged frame re-records no elements"
    );
    assert_eq!(
        root.content_root().recorded_visual_count(),
        0,
        "an unchanged frame commits no re-recorded visuals"
    );
    assert!(second.damage.is_empty(), "an unchanged frame damages nothing");
}

#[test]
fn background_change_records_exactly_one_element() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 120.0,
        },
        1.0,
    );
    let border = build_root_border();
    root.set_content(&border);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    composition_target::frame(&root.content_root(), &factory, 0).expect("first frame");

    set_background(&border, 0xFF1565C0);
    let snapshot = composition_target::frame(&root.content_root(), &factory, 16_666_667)
        .expect("second frame");
    assert_eq!(
        root.content_root().recorded_element_count(),
        1,
        "changing Border.Background re-records exactly the border"
    );
    assert!(!snapshot.damage.is_empty(), "the changed border is damaged");
}

#[test]
fn margin_change_re_records_nothing_and_damages_old_and_new_bounds() {
    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 50.0,
        },
        1.0,
    );
    let border = Border::create();
    set_background(&border, 0xFF2E_7D32);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    root.set_content(&border);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    composition_target::frame(&root.content_root(), &factory, 0).expect("first frame");

    support::set_thickness(&border, PROP_FRAMEWORKELEMENT_MARGIN, thickness(10.0));
    let snapshot = composition_target::frame(&root.content_root(), &factory, 16_666_667)
        .expect("second frame");

    let offset = UIElement::layout_offset(&border);
    assert_eq!((offset.x, offset.y), (10.0, 10.0), "the margin moved the border");
    assert_eq!(
        UIElement::render_size(&border),
        SizeF {
            width: 40.0,
            height: 20.0
        },
        "the size is unchanged"
    );
    assert_eq!(
        root.content_root().recorded_element_count(),
        0,
        "moving the border re-records nothing"
    );
    assert!(
        damage_contains(&snapshot.damage, 20.0, 10.0),
        "the vacated bounds are damaged: {:?}",
        snapshot.damage
    );
    assert!(
        damage_contains(&snapshot.damage, 30.0, 20.0),
        "the new bounds are damaged: {:?}",
        snapshot.damage
    );
    assert!(
        !damage_contains(&snapshot.damage, 80.0, 45.0),
        "the damage stays near the moved border: {:?}",
        snapshot.damage
    );
}

#[test]
fn get_element_visual_is_stable_and_tracks_render_size() {
    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 50.0,
        },
        1.0,
    );
    let border = Border::create();
    set_background(&border, 0xFF2E_7D32);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    root.set_content(&border);
    root.layout().expect("layout pass");

    let first = ElementCompositionPreview::get_element_visual(&border);
    let second = ElementCompositionPreview::get_element_visual(&border);
    assert!(
        first.same_object(&second),
        "GetElementVisual returns the element's one visual"
    );
    let render_size = UIElement::render_size(&border);
    assert_eq!(
        first.size(),
        [render_size.width, render_size.height],
        "the visual size equals the render size after layout"
    );
    assert_eq!(first.size(), [40.0, 20.0]);
}

/// Ported from Uno `Given_Border.cs` `When_CornerRadius_AntiAliasing`: the rounded red border
/// over the green border must blend at the circle's edge (not pure red/green only). The Grid in
/// the original scene is replaced by a Canvas placing both 60x60 borders at (0, 0) (D-12; Grid
/// is plan 03-15).
#[test]
fn when_corner_radius_anti_aliasing() {
    let root = support::TestRoot::new(
        SizeF {
            width: 60.0,
            height: 60.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let background = Border::create();
    set_background(&background, 0xFF008000);
    support::set_f64(&background, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    support::set_f64(&background, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
    let rounded_corner = Border::create();
    set_background(&rounded_corner, 0xFFFF0000);
    support::set_f64(&rounded_corner, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    support::set_f64(&rounded_corner, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
    rounded_corner
        .set_value(
            PropertyIndex(PROP_BORDER_CORNERRADIUS),
            Value::Struct(StructValue::CornerRadius(CornerRadius {
                top_left: 30.0,
                top_right: 30.0,
                bottom_right: 30.0,
                bottom_left: 30.0,
            })),
        )
        .expect("CornerRadius");
    support::append_child(&canvas, &background);
    support::append_child(&canvas, &rounded_corner);
    root.set_content(&canvas);

    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    let mut target = factory.create_software_target(60, 60).expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    assert_eq!(pixels.len(), 60 * 60 * 4);

    let mut edge = 0u32;
    let mut blended = 0u32;
    for y in 0..60u32 {
        for x in 0..60u32 {
            let dx = x as f64 + 0.5 - 30.0;
            let dy = y as f64 + 0.5 - 30.0;
            if ((dx * dx + dy * dy).sqrt() - 30.0).abs() <= 1.5 {
                edge += 1;
                let i = ((y * 60 + x) * 4) as usize;
                let (r, g) = (pixels[i], pixels[i + 1]);
                let is_red = r > 250 && g < 5;
                let is_green = r < 5 && g > 100;
                if !is_red && !is_green {
                    blended += 1;
                }
            }
        }
    }
    assert!(
        blended >= edge / 5,
        "expected anti-aliased (blended) pixels along the rounded edge, found {blended}/{edge}"
    );
}

/// Renders `element` as the root of a `width` x `height` window and returns its RGBA pixels.
fn render_root(element: Strong<DependencyObject>, width: f32, height: f32) -> Vec<u8> {
    let root = support::TestRoot::new(SizeF { width, height }, 1.0);
    root.set_content(&element);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    let mut target = factory
        .create_software_target(width as u32, height as u32)
        .expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    target.read_pixels()
}

fn fixed_border(argb: u32) -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border, argb);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    border
}

fn child_border(border_brush: Value, border_thickness: f64) -> Strong<DependencyObject> {
    let parent = fixed_border(0xFF008000);
    let child = fixed_border(0xFFFF0000);
    child
        .set_value(PropertyIndex(PROP_BORDER_BORDERBRUSH), border_brush)
        .expect("BorderBrush");
    child
        .set_value(
            PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
            Value::Struct(StructValue::Thickness(thickness(border_thickness))),
        )
        .expect("BorderThickness");
    Border::set_child(&parent, Some(&child)).expect("Child");
    parent
}

/// Ported from Uno `Given_Border.cs` `When_Non_Empty_Null_Border`: a transparent border brush
/// renders the same as a null one, and both differ from a zero-thickness border.
#[test]
fn when_non_empty_null_border() {
    let transparent = render_root(
        child_border(Value::Object(solid(0x0000_0000)), 4.0),
        40.0,
        40.0,
    );
    let null_brush = render_root(child_border(Value::Null, 4.0), 40.0, 40.0);
    let zero_thickness = render_root(child_border(Value::Null, 0.0), 40.0, 40.0);
    assert_eq!(
        transparent, null_brush,
        "a transparent BorderBrush renders like a null one"
    );
    assert_ne!(
        null_brush, zero_thickness,
        "a zero-thickness border renders differently"
    );
}
