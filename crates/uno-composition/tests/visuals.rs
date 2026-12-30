//! Transforms, clips, opacity, shapes, gradient brushes and `VisualCollection`, with Uno's
//! composition tests translated to Rust-built trees (D-12).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/Visual.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/ShapeVisual.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionGradientBrush.skia.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_VisualCollection.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_ContainerVisual.cs
//!   uno@2644c82a6f src/Uno.UI.UnitTests/CompositionTests/Given_CompositionGradientBrush.cs

use uno_composition::frame_snapshot::replay;
use uno_composition::{
    CompositionMappingMode, CompositionStrokeCap, CompositionStrokeLineJoin, Compositor,
    ContainerVisual, Visual, VisualCollectionError,
};
use uno_gfx::{DrawingFactory, GeometryFillRule, PathCommand, PathData, PointF};
use uno_gfx_skia::SkiaDrawingFactory;

fn factory() -> SkiaDrawingFactory {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    SkiaDrawingFactory::load(&path).expect("libSkiaSharp loads")
}

fn pixel(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * width + x) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

fn render(
    compositor: &Compositor,
    root: &Visual,
    factory: &SkiaDrawingFactory,
    width: u32,
    height: u32,
    scale: f32,
) -> Vec<u8> {
    let snapshot = compositor.commit(root, factory, (width, height), scale);
    let mut target = factory.create_software_target(width, height).expect("target");
    replay(&snapshot, target.session());
    target.read_pixels()
}

#[test]
fn transform_order_rotates_around_center_then_offset() {
    let factory = factory();
    let compositor = Compositor::new();

    // Uno Visual.LocalMatrix = TransformMatrix * Scale(center) * Rotate(center) * Offset.
    // A 90 degree rotation about the origin maps the 8x8 sprite at offset (4,4) to
    // x in [-4, 4], y in [4, 12].
    let root = compositor.create_container_visual();
    root.set_size(32.0, 32.0);
    let sprite = compositor.create_sprite_visual();
    sprite.set_offset(4.0, 4.0, 0.0);
    sprite.set_size(8.0, 8.0);
    sprite.set_rotation_angle(std::f32::consts::FRAC_PI_2);
    let brush = compositor.create_color_brush_with_color(0xFF00_00FF);
    sprite.set_brush(Some(&brush.as_brush()));
    root.children().insert_at_top(&sprite).expect("insert");
    let pixels = render(&compositor, &root, &factory, 32, 32, 1.0);
    assert_eq!(pixel(&pixels, 32, 2, 6), [0, 0, 255, 255], "rotated sprite covers (2,6)");
    assert_eq!(pixel(&pixels, 32, 6, 6), [0, 0, 0, 0], "rotated sprite leaves (6,6) clear");

    // With CenterPoint (4,4) the rotation spins in place, then the offset applies.
    let sprite2 = compositor.create_sprite_visual();
    sprite2.set_offset(4.0, 4.0, 0.0);
    sprite2.set_size(8.0, 8.0);
    sprite2.set_center_point(4.0, 4.0, 0.0);
    sprite2.set_rotation_angle(std::f32::consts::FRAC_PI_2);
    sprite2.set_brush(Some(&brush.as_brush()));
    let root2 = compositor.create_container_visual();
    root2.set_size(32.0, 32.0);
    root2.children().insert_at_top(&sprite2).expect("insert");
    let pixels2 = render(&compositor, &root2, &factory, 32, 32, 1.0);
    assert_eq!(pixel(&pixels2, 32, 8, 8), [0, 0, 255, 255], "center-rotated sprite covers (8,8)");
    assert_eq!(pixel(&pixels2, 32, 2, 2), [0, 0, 0, 0], "center-rotated sprite leaves (2,2) clear");
}

#[test]
fn inset_clip_leaves_inner_square() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(16.0, 16.0);
    let sprite = compositor.create_sprite_visual();
    sprite.set_offset(4.0, 4.0, 0.0);
    sprite.set_size(8.0, 8.0);
    let brush = compositor.create_color_brush_with_color(0xFF00_00FF);
    sprite.set_brush(Some(&brush.as_brush()));

    let clip = compositor.create_inset_clip();
    clip.set_left_inset(2.0);
    clip.set_top_inset(2.0);
    clip.set_right_inset(2.0);
    clip.set_bottom_inset(2.0);
    sprite.set_clip(Some(&clip.as_clip()));
    root.children().insert_at_top(&sprite).expect("insert");

    let pixels = render(&compositor, &root, &factory, 16, 16, 1.0);
    assert_eq!(pixel(&pixels, 16, 7, 7), [0, 0, 255, 255], "the inner 4x4 square is visible");
    assert_eq!(pixel(&pixels, 16, 5, 5), [0, 0, 0, 0], "the inset strip is clipped away");
    assert_eq!(pixel(&pixels, 16, 10, 10), [0, 0, 0, 0], "the right/bottom inset is clipped away");
}

#[test]
fn rectangle_clip_corner_radius_clips_corners() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(16.0, 16.0);
    let sprite = compositor.create_sprite_visual();
    sprite.set_size(16.0, 16.0);
    let brush = compositor.create_color_brush_with_color(0xFF00_00FF);
    sprite.set_brush(Some(&brush.as_brush()));

    let clip = compositor.create_rectangle_clip();
    clip.set_left(0.0);
    clip.set_top(0.0);
    clip.set_right(16.0);
    clip.set_bottom(16.0);
    clip.set_top_left_radius(8.0, 8.0);
    clip.set_top_right_radius(8.0, 8.0);
    clip.set_bottom_right_radius(8.0, 8.0);
    clip.set_bottom_left_radius(8.0, 8.0);
    sprite.set_clip(Some(&clip.as_clip()));
    root.children().insert_at_top(&sprite).expect("insert");

    let pixels = render(&compositor, &root, &factory, 16, 16, 1.0);
    assert_eq!(pixel(&pixels, 16, 0, 0), [0, 0, 0, 0], "the rounded corner is clipped");
    assert_eq!(pixel(&pixels, 16, 8, 8), [0, 0, 255, 255], "the center is opaque");
}

#[test]
fn container_opacity_applies_one_layer() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(16.0, 16.0);
    root.set_opacity(0.5);

    let red = compositor.create_sprite_visual();
    red.set_size(8.0, 8.0);
    let red_brush = compositor.create_color_brush_with_color(0xFFFF_0000);
    red.set_brush(Some(&red_brush.as_brush()));
    root.children().insert_at_top(&red).expect("insert");

    let blue = compositor.create_sprite_visual();
    blue.set_size(8.0, 8.0);
    blue.set_offset(4.0, 0.0, 0.0);
    let blue_brush = compositor.create_color_brush_with_color(0xFF00_00FF);
    blue.set_brush(Some(&blue_brush.as_brush()));
    root.children().insert_at_top(&blue).expect("insert");

    let pixels = render(&compositor, &root, &factory, 16, 16, 1.0);
    let red_px = pixel(&pixels, 16, 2, 2);
    assert!((126..=130).contains(&red_px[3]), "red alpha is 0.5 of 255, got {red_px:?}");
    assert_eq!((red_px[0], red_px[2]), (255, 0));

    // If each child got its own layer the overlap would blend red and blue; one container layer
    // composites blue over red first, then applies 0.5 once.
    let overlap = pixel(&pixels, 16, 6, 2);
    assert_eq!(
        (overlap[0], overlap[1], overlap[2]),
        (0, 0, 255),
        "overlap is opaque blue inside the container layer, got {overlap:?}"
    );
    assert!(
        (126..=130).contains(&overlap[3]),
        "overlap alpha is 0.5 of 255, got {overlap:?}"
    );
}

#[test]
fn shape_visual_ellipse_fills_center_and_strokes_edge() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(32.0, 32.0);

    let shape_visual = compositor.create_shape_visual();
    shape_visual.set_size(32.0, 32.0);

    let ellipse = compositor.create_ellipse_geometry();
    ellipse.set_center(16.0, 16.0);
    ellipse.set_radius(10.0, 10.0);

    let shape = compositor.create_sprite_shape();
    shape.set_geometry(Some(&ellipse.as_geometry()));
    let fill = compositor.create_color_brush_with_color(0xFF00_00FF);
    shape.set_fill_brush(Some(&fill.as_brush()));
    let stroke = compositor.create_color_brush_with_color(0xFFFF_0000);
    shape.set_stroke_brush(Some(&stroke.as_brush()));
    shape.set_stroke_thickness(2.0);
    shape.set_stroke_start_cap(CompositionStrokeCap::Flat);
    shape.set_stroke_end_cap(CompositionStrokeCap::Flat);
    shape.set_stroke_line_join(CompositionStrokeLineJoin::Miter);
    shape_visual.shapes().add(&shape);
    root.children().insert_at_top(&shape_visual).expect("insert");

    let pixels = render(&compositor, &root, &factory, 32, 32, 1.0);
    assert_eq!(pixel(&pixels, 32, 16, 16), [0, 0, 255, 255], "ellipse center is filled blue");
    let edge = pixel(&pixels, 32, 6, 16);
    assert!(
        edge[0] > 200 && edge[2] < 50 && edge[3] > 200,
        "ellipse edge is stroked red, got {edge:?}"
    );
    assert_eq!(pixel(&pixels, 32, 2, 2), [0, 0, 0, 0], "outside the ellipse is transparent");
}

#[test]
fn geometric_clip_path_clips_to_path() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(16.0, 16.0);
    let sprite = compositor.create_sprite_visual();
    sprite.set_size(16.0, 16.0);
    let brush = compositor.create_color_brush_with_color(0xFF00_00FF);
    sprite.set_brush(Some(&brush.as_brush()));

    let path_geometry = compositor.create_path_geometry();
    let path = PathData {
        commands: vec![
            PathCommand::MoveTo(PointF { x: 4.0, y: 4.0 }),
            PathCommand::LineTo(PointF { x: 12.0, y: 4.0 }),
            PathCommand::LineTo(PointF { x: 12.0, y: 12.0 }),
            PathCommand::LineTo(PointF { x: 4.0, y: 12.0 }),
            PathCommand::Close,
        ],
        fill_rule: GeometryFillRule::NonZero,
    };
    path_geometry.set_path(path);
    let clip = compositor.create_geometric_clip();
    clip.set_geometry(Some(&path_geometry.as_geometry()));
    sprite.set_clip(Some(&clip.as_clip()));
    root.children().insert_at_top(&sprite).expect("insert");

    let pixels = render(&compositor, &root, &factory, 16, 16, 1.0);
    assert_eq!(pixel(&pixels, 16, 8, 8), [0, 0, 255, 255], "inside the path clip is visible");
    assert_eq!(pixel(&pixels, 16, 1, 1), [0, 0, 0, 0], "outside the path clip is clipped away");
}

#[test]
fn gradient_linear_and_radial_map_stops() {
    let factory = factory();
    let compositor = Compositor::new();

    // Linear: relative mapping stretches (0,0)-(1,0) across the 64 px sprite.
    let root = compositor.create_container_visual();
    root.set_size(64.0, 8.0);
    let sprite = compositor.create_sprite_visual();
    sprite.set_size(64.0, 8.0);
    let linear = compositor.create_linear_gradient_brush();
    linear.add_color_stop(0.0, 0xFF00_0000);
    linear.add_color_stop(1.0, 0xFFFF_FFFF);
    sprite.set_brush(Some(&linear.as_brush()));
    root.children().insert_at_top(&sprite).expect("insert");
    let pixels = render(&compositor, &root, &factory, 64, 8, 1.0);
    assert!(pixel(&pixels, 64, 0, 4)[0] < 10, "left stop is black");
    assert!(pixel(&pixels, 64, 63, 4)[0] > 245, "right stop is white");
    let mid = pixel(&pixels, 64, 32, 4)[0];
    assert!((120..=135).contains(&mid), "midpoint is gray 128 +/- 7, got {mid}");

    // Absolute mapping: (0,0)-(32,0) in pixels.
    let absolute = compositor.create_linear_gradient_brush();
    absolute.set_mapping_mode(CompositionMappingMode::Absolute);
    absolute.set_start_point(0.0, 0.0);
    absolute.set_end_point(32.0, 0.0);
    absolute.add_color_stop(0.0, 0xFF00_0000);
    absolute.add_color_stop(1.0, 0xFFFF_FFFF);
    let sprite_abs = compositor.create_sprite_visual();
    sprite_abs.set_size(64.0, 8.0);
    sprite_abs.set_brush(Some(&absolute.as_brush()));
    let root_abs = compositor.create_container_visual();
    root_abs.set_size(64.0, 8.0);
    root_abs.children().insert_at_top(&sprite_abs).expect("insert");
    let pixels_abs = render(&compositor, &root_abs, &factory, 64, 8, 1.0);
    assert!(pixel(&pixels_abs, 64, 32, 4)[0] > 245, "absolute gradient reaches white at x=32");
    assert!(pixel(&pixels_abs, 64, 63, 4)[0] > 245, "absolute gradient clamps past the end");

    // Radial: relative ellipse centered in the sprite.
    let radial = compositor.create_radial_gradient_brush();
    // WinUI's default GradientOriginOffset is (0,0); center the focal point for a symmetric radial.
    radial.set_gradient_origin_offset(0.5, 0.5);
    radial.add_color_stop(0.0, 0xFFFF_FFFF);
    radial.add_color_stop(1.0, 0xFF00_00FF);
    let sprite_radial = compositor.create_sprite_visual();
    sprite_radial.set_size(32.0, 32.0);
    sprite_radial.set_brush(Some(&radial.as_brush()));
    let root_radial = compositor.create_container_visual();
    root_radial.set_size(32.0, 32.0);
    root_radial.children().insert_at_top(&sprite_radial).expect("insert");
    let pixels_radial = render(&compositor, &root_radial, &factory, 32, 32, 1.0);
    let center = pixel(&pixels_radial, 32, 16, 16);
    assert!(center[0] > 220, "radial center is near white, got {center:?}");
    assert_eq!(pixel(&pixels_radial, 32, 0, 0), [0, 0, 255, 255], "radial corner is blue");
}

#[test]
fn visual_collection_keeps_uno_order_semantics() {
    let compositor = Compositor::new();
    let container = compositor.create_container_visual();
    let a = compositor.create_sprite_visual();
    let b = compositor.create_sprite_visual();
    let c = compositor.create_sprite_visual();
    container.children().insert_at_top(&a).expect("insert");
    container.children().insert_at_top(&b).expect("insert");
    container.children().insert_at_top(&c).expect("insert");
    let order = |container: &uno_composition::ContainerVisual| -> Vec<Visual> {
        container.children().to_vec()
    };
    let position = |v: &[Visual], target: &Visual| -> Option<usize> {
        v.iter().position(|child| child.same_object(target))
    };
    let list = order(&container);
    assert_eq!(list.len(), 3);
    assert_eq!(position(&list, a.as_visual()), Some(0), "a is bottom");
    assert_eq!(position(&list, b.as_visual()), Some(1));
    assert_eq!(position(&list, c.as_visual()), Some(2), "insert_at_top is rendered last");

    let bottom = compositor.create_sprite_visual();
    container.children().insert_at_bottom(&bottom).expect("insert");
    let list = order(&container);
    assert_eq!(list.len(), 4);
    assert_eq!(position(&list, bottom.as_visual()), Some(0), "insert_at_bottom puts the new child at index 0");

    let above = compositor.create_sprite_visual();
    container.children().insert_above(&above, b.as_visual()).expect("b is a sibling");
    let list = order(&container);
    let b_index = position(&list, b.as_visual()).expect("b is in the collection");
    assert_eq!(
        position(&list, above.as_visual()),
        Some(b_index + 1),
        "insert_above inserts right after the sibling"
    );
    let below = compositor.create_sprite_visual();
    container.children().insert_below(&below, b.as_visual()).expect("b is a sibling");
    let list = order(&container);
    let b_index = position(&list, b.as_visual()).expect("b is in the collection");
    assert_eq!(
        position(&list, below.as_visual()),
        Some(b_index - 1),
        "insert_below inserts right before the sibling"
    );

    assert!(container.children().remove(above.as_visual()));
    assert!(!container.children().remove(above.as_visual()));
    container.children().remove_all();
    assert_eq!(container.children().count(), 0);
}

// --- Ported Uno tests (D-12: same asserts, tree built in Rust) ---

/// uno Given_VisualCollection.When_InsertAbove_Then_Directly_Above_Sibling (DataRow 0,1,2).
#[test]
fn when_insert_above_then_directly_above_sibling() {
    let compositor = Compositor::new();
    for sibling_index in 0..3 {
        let container = compositor.create_container_visual();
        let children: Vec<_> = (0..3).map(|_| compositor.create_sprite_visual()).collect();
        for child in &children {
            container.children().insert_at_top(child).expect("insert");
        }
        let new_child = compositor.create_sprite_visual();
        container
            .children()
            .insert_above(&new_child, children[sibling_index].as_visual())
            .expect("sibling is in the collection");

        let mut expected: Vec<&Visual> = children.iter().map(|c| c.as_visual()).collect();
        expected.insert(sibling_index + 1, new_child.as_visual());
        let actual = container.children().to_vec();
        assert_eq!(expected.len(), actual.len());
        for (want, got) in expected.iter().zip(actual.iter()) {
            assert!(want.same_object(got), "order mismatch at sibling_index={sibling_index}");
        }
        assert_eq!(
            new_child.parent().map(|p| p.as_visual().same_object(container.as_visual())),
            Some(true),
            "the new child's parent is the container"
        );
    }
}

/// uno Given_VisualCollection.When_InsertBelow_Then_Directly_Below_Sibling (DataRow 0,1,2).
#[test]
fn when_insert_below_then_directly_below_sibling() {
    let compositor = Compositor::new();
    for sibling_index in 0..3 {
        let container = compositor.create_container_visual();
        let children: Vec<_> = (0..3).map(|_| compositor.create_sprite_visual()).collect();
        for child in &children {
            container.children().insert_at_top(child).expect("insert");
        }
        let new_child = compositor.create_sprite_visual();
        container
            .children()
            .insert_below(&new_child, children[sibling_index].as_visual())
            .expect("sibling is in the collection");

        let mut expected: Vec<&Visual> = children.iter().map(|c| c.as_visual()).collect();
        expected.insert(sibling_index, new_child.as_visual());
        let actual = container.children().to_vec();
        assert_eq!(expected.len(), actual.len());
        for (want, got) in expected.iter().zip(actual.iter()) {
            assert!(want.same_object(got), "order mismatch at sibling_index={sibling_index}");
        }
        assert_eq!(
            new_child.parent().map(|p| p.as_visual().same_object(container.as_visual())),
            Some(true),
            "the new child's parent is the container"
        );
    }
}

/// uno Given_VisualCollection.When_InsertAbove_Then_Drawn_Over_Sibling.
#[test]
fn when_insert_above_then_drawn_over_sibling() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(100.0, 40.0);
    let red = compositor.create_sprite_visual();
    red.set_size(60.0, 40.0);
    let red_brush = compositor.create_color_brush_with_color(0xFFFF_0000);
    red.set_brush(Some(&red_brush.as_brush()));
    let blue = compositor.create_sprite_visual();
    blue.set_size(60.0, 40.0);
    blue.set_offset(40.0, 0.0, 0.0);
    let blue_brush = compositor.create_color_brush_with_color(0xFF00_00FF);
    blue.set_brush(Some(&blue_brush.as_brush()));

    root.children().insert_at_top(&red).expect("insert");
    root.children().insert_above(&blue, red.as_visual()).expect("red is a sibling");

    let pixels = render(&compositor, &root, &factory, 100, 40, 1.0);
    assert_eq!(pixel(&pixels, 100, 20, 20), [255, 0, 0, 255], "red covers 0-60");
    assert_eq!(pixel(&pixels, 100, 50, 20), [0, 0, 255, 255], "blue is drawn over red");
    assert_eq!(pixel(&pixels, 100, 80, 20), [0, 0, 255, 255], "blue covers 40-100");
}

/// uno Given_VisualCollection.When_InsertBelow_Then_Drawn_Under_Sibling.
#[test]
fn when_insert_below_then_drawn_under_sibling() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(100.0, 40.0);
    let red = compositor.create_sprite_visual();
    red.set_size(60.0, 40.0);
    let red_brush = compositor.create_color_brush_with_color(0xFFFF_0000);
    red.set_brush(Some(&red_brush.as_brush()));
    let blue = compositor.create_sprite_visual();
    blue.set_size(60.0, 40.0);
    blue.set_offset(40.0, 0.0, 0.0);
    let blue_brush = compositor.create_color_brush_with_color(0xFF00_00FF);
    blue.set_brush(Some(&blue_brush.as_brush()));

    root.children().insert_at_top(&red).expect("insert");
    root.children().insert_below(&blue, red.as_visual()).expect("red is a sibling");

    let pixels = render(&compositor, &root, &factory, 100, 40, 1.0);
    assert_eq!(pixel(&pixels, 100, 20, 20), [255, 0, 0, 255], "red covers 0-60");
    assert_eq!(pixel(&pixels, 100, 50, 20), [255, 0, 0, 255], "blue is drawn under red");
    assert_eq!(pixel(&pixels, 100, 80, 20), [0, 0, 255, 255], "blue covers 40-100");
}

/// uno Given_VisualCollection.When_Sibling_Not_In_Collection_Then_Throws.
#[test]
fn when_sibling_not_in_collection_then_throws() {
    let compositor = Compositor::new();
    for above in [true, false] {
        for sibling_in_other_container in [false, true] {
            let container = compositor.create_container_visual();
            let children: Vec<_> = (0..2).map(|_| compositor.create_sprite_visual()).collect();
            for child in &children {
                container.children().insert_at_top(child).expect("insert");
            }
            let sibling = compositor.create_sprite_visual();
            if sibling_in_other_container {
                compositor
                    .create_container_visual()
                    .children()
                    .insert_at_top(&sibling)
                    .expect("insert");
            }
            let new_child = compositor.create_sprite_visual();
            let result = if above {
                container.children().insert_above(&new_child, sibling.as_visual())
            } else {
                container.children().insert_below(&new_child, sibling.as_visual())
            };
            assert!(
                result.is_err(),
                "above={above}, other={sibling_in_other_container}: sibling is not in this collection"
            );
            assert_eq!(container.children().count(), 2, "the collection is unchanged");
            assert!(new_child.parent().is_none(), "the new child stays unattached");
        }
    }
}

type Insert = fn(&ContainerVisual, &Visual) -> Result<(), VisualCollectionError>;

/// The four inserts; the sibling of the last two is the first child of the collection.
const INSERTS: [(&str, Insert); 4] = [
    ("top", |to, child| to.children().insert_at_top(child)),
    ("bottom", |to, child| to.children().insert_at_bottom(child)),
    ("above", |to, child| to.children().insert_above(child, &to.children().at(0).expect("sibling"))),
    ("below", |to, child| to.children().insert_below(child, &to.children().at(0).expect("sibling"))),
];

/// `ROOT` > `PARENT` > `CHILD` > `GRANDCHILD` and `ROOT` > `OTHER` > `INNER`. Each of them has one
/// more child, below the named ones.
struct Family {
    compositor: Compositor,
    all: Vec<ContainerVisual>,
}

const ROOT: usize = 0;
const PARENT: usize = 1;
const CHILD: usize = 2;
const GRANDCHILD: usize = 3;
const OTHER: usize = 4;
const INNER: usize = 5;

impl Family {
    fn new() -> Family {
        let compositor = Compositor::new();
        let all: Vec<_> = (0..6).map(|_| compositor.create_container_visual()).collect();
        for visual in &all {
            let first = compositor.create_container_visual();
            visual.children().insert_at_top(&first).expect("first child");
        }
        for (to, child) in
            [(ROOT, PARENT), (PARENT, CHILD), (CHILD, GRANDCHILD), (ROOT, OTHER), (OTHER, INNER)]
        {
            all[to].children().insert_at_top(&all[child]).expect("insert");
        }
        Family { compositor, all }
    }

    /// The child lists in order and the parents, by address.
    fn shape(&self) -> Vec<(Option<usize>, Vec<usize>)> {
        let address = |visual: &Visual| &raw const *visual.composition_object() as usize;
        self.all
            .iter()
            .map(|visual| {
                let parent = visual.parent().map(|parent| address(&parent));
                (parent, visual.children().to_vec().iter().map(address).collect())
            })
            .collect()
    }

    /// Each insert of `child` into `to` answers `error` and changes nothing; a commit then ends.
    fn refuses(&self, to: usize, child: usize, error: VisualCollectionError) {
        let before = self.shape();
        for (name, insert) in INSERTS {
            let result = insert(&self.all[to], &self.all[child]);
            // Before the commit: a commit of a tree with a cycle does not end.
            assert_eq!(result, Err(error), "{name}: {child} into {to}");
            assert_eq!(self.shape(), before, "{name}: {child} into {to} changes nothing");
        }
        let snapshot = self.compositor.commit(&self.all[ROOT], &factory(), (8, 8), 1.0);
        assert!(!snapshot.items.is_empty());
    }
}

#[test]
fn insert_refuses_a_visual_into_itself() {
    let family = Family::new();
    family.refuses(ROOT, ROOT, VisualCollectionError::Cycle);
    family.refuses(CHILD, CHILD, VisualCollectionError::Cycle);
    // Without children and without a parent.
    let compositor = Compositor::new();
    let lone = compositor.create_sprite_visual();
    assert_eq!(lone.children().insert_at_top(&lone), Err(VisualCollectionError::Cycle));
    assert_eq!((lone.children().count(), lone.parent().is_none()), (0, true));
}

#[test]
fn insert_refuses_a_visual_into_its_descendants() {
    let family = Family::new();
    for (to, child) in [(PARENT, ROOT), (GRANDCHILD, ROOT), (CHILD, PARENT), (GRANDCHILD, PARENT)] {
        family.refuses(to, child, VisualCollectionError::Cycle);
    }
}

#[test]
fn insert_refuses_a_visual_with_a_parent() {
    let family = Family::new();
    for (to, child) in [(OTHER, CHILD), (CHILD, OTHER), (ROOT, INNER), (PARENT, CHILD), (ROOT, OTHER)] {
        family.refuses(to, child, VisualCollectionError::AlreadyParented);
    }
}

#[test]
fn insert_refuses_no_visual_that_lost_its_parent() {
    let compositor = Compositor::new();
    let (first, second) = (compositor.create_container_visual(), compositor.create_container_visual());
    let child = compositor.create_sprite_visual();
    first.children().insert_at_top(&child).expect("new");
    assert!(first.children().remove(&child));
    second.children().insert_at_top(&child).expect("after remove");
    second.children().remove_all();
    first.children().insert_at_bottom(&child).expect("after remove_all");
    drop(first);
    second.children().insert_at_top(&child).expect("after the drop of the parent");
    assert_eq!(second.children().count(), 1);
    assert!(child.parent().is_some_and(|parent| parent.same_object(&second)));
}

#[test]
fn insert_refuses_an_unknown_sibling_before_a_cycle() {
    let compositor = Compositor::new();
    let visual = compositor.create_container_visual();
    let stranger = compositor.create_container_visual();
    let error = Err(VisualCollectionError::SiblingNotInCollection);
    assert_eq!(visual.children().insert_above(&visual, &stranger), error);
    assert_eq!(visual.children().insert_below(&visual, &stranger), error);
}

/// uno Given_ContainerVisual.When_Children_Change.
#[test]
fn when_children_change() {
    let compositor = Compositor::new();
    let container = compositor.create_container_visual();
    assert!(!container.is_children_render_order_dirty());

    let shape = compositor.create_shape_visual();
    container.children().insert_at_top(&shape).expect("insert");
    assert!(container.is_children_render_order_dirty());
    let children = container.children_in_render_order();
    assert!(!container.is_children_render_order_dirty());
    assert_eq!(children.len(), 1);

    container.children().insert_at_top(&compositor.create_shape_visual()).expect("insert");
    assert!(container.is_children_render_order_dirty());
    let children = container.children_in_render_order();
    assert!(!container.is_children_render_order_dirty());
    assert_eq!(children.len(), 2);

    container.children().remove(shape.as_visual());
    assert!(container.is_children_render_order_dirty());
    let children = container.children_in_render_order();
    assert!(!container.is_children_render_order_dirty());
    assert_eq!(children.len(), 1);
}

/// uno Given_ContainerVisual.When_Child_Removed_TotalMatrix_Updated. Uno inserts the child into
/// the second parent while the first still has it; WinUI refuses that, so it is removed first.
#[test]
fn when_child_removed_total_matrix_updated() {
    let compositor = Compositor::new();
    let parent1 = compositor.create_container_visual();
    let parent2 = compositor.create_container_visual();
    let child = compositor.create_sprite_visual();
    parent2.set_offset(100.0, 0.0, 0.0);

    parent1.children().insert_at_top(&child).expect("insert");
    assert!(child.total_matrix() == uno_gfx::IDENTITY_4X4, "child of an identity parent is identity");

    assert!(parent1.children().remove(&child));
    parent2.children().insert_at_top(&child).expect("insert");
    let matrix = child.total_matrix();
    assert!(matrix != uno_gfx::IDENTITY_4X4, "re-parented child picks up the new parent offset");
    assert_eq!(matrix[12], 100.0, "world translation X follows parent2.Offset");
}

/// uno Given_CompositionGradientBrush.When_LinearGradientBrush_Created_MappingMode_Is_Relative.
#[test]
fn when_linear_gradient_brush_created_mapping_mode_is_relative() {
    let compositor = Compositor::new();
    let brush = compositor.create_linear_gradient_brush();
    assert_eq!(brush.mapping_mode(), CompositionMappingMode::Relative);
}

/// uno Given_CompositionGradientBrush.When_RadialGradientBrush_Created_MappingMode_Is_Relative.
#[test]
fn when_radial_gradient_brush_created_mapping_mode_is_relative() {
    let compositor = Compositor::new();
    let brush = compositor.create_radial_gradient_brush();
    assert_eq!(brush.mapping_mode(), CompositionMappingMode::Relative);
}
