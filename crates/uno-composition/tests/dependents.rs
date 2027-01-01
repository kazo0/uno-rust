//! The list of users that a shared brush, geometry, clip or view box keeps (CO-52): it must not grow
//! with users that are gone or that use another object now, and no living user may miss a change.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionObject.cs

use uno_base::Strong;
use uno_composition::frame_snapshot::replay;
use uno_composition::{CompositionObject, CompositionSpriteShape, Compositor, Visual};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;

const USERS: usize = 10_000;

fn factory() -> SkiaDrawingFactory {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    SkiaDrawingFactory::load(&path).expect("libSkiaSharp loads")
}

/// The RGBA value of the pixel (`x`, 4) after a commit. Only what is marked dirty is drawn again.
fn pixel(compositor: &Compositor, root: &Visual, factory: &SkiaDrawingFactory, x: usize) -> [u8; 4] {
    let snapshot = compositor.commit(root, factory, (32, 8), 1.0);
    let mut target = factory.create_software_target(32, 8).expect("target");
    replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    let i = (4 * 32 + x) * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

/// Makes `USERS` users of `shared`, one after the other, and drops each. Returns the length of the
/// longest list that was seen after a registration.
fn longest_list(shared: &Strong<CompositionObject>, mut use_and_drop: impl FnMut()) -> usize {
    (0..USERS)
        .map(|_| {
            use_and_drop();
            shared.dependents().len()
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn users_that_are_gone_leave_the_list() {
    let compositor = Compositor::new();
    let brush = compositor.create_color_brush_with_color(0xFF00_00FF).as_brush();
    let geometry = compositor.create_rectangle_geometry();
    let clip = compositor.create_inset_clip().as_clip();
    let view_box = compositor.create_view_box();
    let shape = compositor.create_sprite_shape();

    let lengths = [
        (
            "fill of a shape",
            longest_list(&brush.composition_object(), || {
                compositor.create_sprite_shape().set_fill_brush(Some(&brush));
            }),
        ),
        (
            "stroke of a shape",
            longest_list(&brush.composition_object(), || {
                compositor.create_sprite_shape().set_stroke_brush(Some(&brush));
            }),
        ),
        (
            "brush of a sprite",
            longest_list(&brush.composition_object(), || {
                compositor.create_sprite_visual().set_brush(Some(&brush));
            }),
        ),
        (
            "geometry of a shape",
            longest_list(&geometry.composition_object(), || {
                compositor.create_sprite_shape().set_geometry(Some(&geometry));
            }),
        ),
        (
            "geometry of a clip",
            longest_list(&geometry.composition_object(), || {
                compositor.create_geometric_clip().set_geometry(Some(&geometry));
            }),
        ),
        (
            "clip of a visual",
            longest_list(&clip.composition_object(), || {
                compositor.create_container_visual().set_clip(Some(&clip));
            }),
        ),
        (
            "clip of the children of a visual",
            longest_list(&clip.composition_object(), || {
                compositor.create_container_visual().set_children_clip(Some(&clip));
            }),
        ),
        (
            "view box of a visual",
            longest_list(&view_box.composition_object(), || {
                compositor.create_shape_visual().set_view_box(Some(&view_box));
            }),
        ),
        (
            "shape of a visual",
            longest_list(&shape.composition_object(), || {
                compositor.create_shape_visual().shapes().add(&shape);
            }),
        ),
    ];
    assert!(lengths.iter().all(|(_, length)| *length <= 1), "{lengths:?}");
}

/// Gives one owner `USERS` objects one after the other. Returns how many entries the old ones keep.
fn entries_in_old_objects(mut replace: impl FnMut() -> Strong<CompositionObject>) -> usize {
    let mut current = replace();
    (1..USERS)
        .map(|_| {
            let old = std::mem::replace(&mut current, replace());
            assert_eq!(current.dependents().len(), 1, "the new object knows its user");
            old.dependents().len()
        })
        .sum()
}

#[test]
fn a_replaced_object_forgets_its_user() {
    let compositor = Compositor::new();
    let shape = compositor.create_sprite_shape();
    let sprite = compositor.create_sprite_visual();
    let geometric = compositor.create_geometric_clip();
    let visual = compositor.create_shape_visual();
    let brush = || compositor.create_color_brush().as_brush();

    let entries = [
        (
            "fill of a shape",
            entries_in_old_objects(|| {
                let brush = brush();
                shape.set_fill_brush(Some(&brush));
                brush.composition_object()
            }),
        ),
        (
            "stroke of a shape",
            entries_in_old_objects(|| {
                let brush = brush();
                shape.set_stroke_brush(Some(&brush));
                brush.composition_object()
            }),
        ),
        (
            "geometry of a shape",
            entries_in_old_objects(|| {
                let geometry = compositor.create_ellipse_geometry();
                shape.set_geometry(Some(&geometry));
                geometry.composition_object()
            }),
        ),
        (
            "brush of a sprite",
            entries_in_old_objects(|| {
                let brush = brush();
                sprite.set_brush(Some(&brush));
                brush.composition_object()
            }),
        ),
        (
            "geometry of a clip",
            entries_in_old_objects(|| {
                let geometry = compositor.create_ellipse_geometry();
                geometric.set_geometry(Some(&geometry));
                geometry.composition_object()
            }),
        ),
        (
            "clip of a visual",
            entries_in_old_objects(|| {
                let clip = compositor.create_inset_clip().as_clip();
                visual.set_clip(Some(&clip));
                clip.composition_object()
            }),
        ),
        (
            "clip of the children of a visual",
            entries_in_old_objects(|| {
                let clip = compositor.create_inset_clip().as_clip();
                visual.set_children_clip(Some(&clip));
                clip.composition_object()
            }),
        ),
        (
            "view box of a visual",
            entries_in_old_objects(|| {
                let view_box = compositor.create_view_box();
                visual.set_view_box(Some(&view_box));
                view_box.composition_object()
            }),
        ),
    ];
    assert!(entries.iter().all(|(_, count)| *count == 0), "{entries:?}");
}

#[test]
fn a_brush_in_two_slots_stays_registered_until_the_last_one_lets_go() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_shape_visual();
    root.set_size(32.0, 8.0);
    let shape: CompositionSpriteShape = compositor.create_sprite_shape();
    let geometry = compositor.create_rectangle_geometry();
    geometry.set_offset(8.0, -8.0);
    geometry.set_size(16.0, 24.0);
    shape.set_geometry(Some(&geometry));
    shape.set_stroke_thickness(4.0);
    root.shapes().add(&shape);

    let shared = compositor.create_color_brush_with_color(0xFFFF_0000);
    let list = shared.composition_object();
    for stroke_first in [true, false] {
        shape.set_fill_brush(Some(&shared.as_brush()));
        shape.set_stroke_brush(Some(&shared.as_brush()));
        assert_eq!(list.dependents().len(), 1, "one entry for both slots");
        shared.set_color(0xFFFF_0000);
        // x 8 is on the stroke, x 16 in the fill.
        let other = compositor.create_color_brush_with_color(0xFF00_FF00).as_brush();
        let kept = if stroke_first {
            shape.set_fill_brush(Some(&other));
            8
        } else {
            shape.set_stroke_brush(Some(&other));
            16
        };
        assert_eq!(pixel(&compositor, &root, &factory, kept), [255, 0, 0, 255]);
        shared.set_color(0xFF00_00FF);
        assert_eq!(
            pixel(&compositor, &root, &factory, kept),
            [0, 0, 255, 255],
            "the slot that keeps the brush is drawn again"
        );
        shape.set_fill_brush(Some(&other));
        shape.set_stroke_brush(None);
        assert_eq!(list.dependents().len(), 0, "no slot holds the brush any more");
    }

    let clip = compositor.create_inset_clip().as_clip();
    root.set_clip(Some(&clip));
    root.set_children_clip(Some(&clip));
    root.set_clip(None);
    assert_eq!(clip.composition_object().dependents().len(), 1, "the children still use the clip");
    root.set_clip(Some(&clip));
    root.set_children_clip(None);
    assert_eq!(clip.composition_object().dependents().len(), 1, "the visual still uses the clip");
    root.set_clip(None);
    assert_eq!(clip.composition_object().dependents().len(), 0);
}

#[test]
fn the_same_object_stays_registered_and_none_unregisters() {
    let compositor = Compositor::new();
    let shape = compositor.create_sprite_shape();
    let brush = compositor.create_color_brush().as_brush();
    let view_box = compositor.create_view_box();
    let visual = compositor.create_shape_visual();
    for _ in 0..2 {
        shape.set_fill_brush(Some(&brush));
        visual.set_view_box(Some(&view_box));
        assert_eq!(brush.composition_object().dependents().len(), 1);
        assert_eq!(view_box.composition_object().dependents().len(), 1);
    }
    for _ in 0..2 {
        shape.set_fill_brush(None);
        visual.set_view_box(None);
        assert_eq!(brush.composition_object().dependents().len(), 0);
        assert_eq!(view_box.composition_object().dependents().len(), 0);
    }
}

#[test]
fn users_are_notified_in_the_order_in_which_they_registered() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(32.0, 8.0);
    let brush = compositor.create_color_brush_with_color(0xFFFF_0000);
    // Without a user there is nobody to tell.
    brush.set_color(0xFFFF_0000);
    let sprite = |x: f32| {
        let sprite = compositor.create_sprite_visual();
        sprite.set_offset(x, 0.0, 0.0);
        sprite.set_size(8.0, 8.0);
        sprite.set_brush(Some(&brush.as_brush()));
        sprite
    };
    let (a, b, c) = (sprite(0.0), sprite(8.0), sprite(16.0));
    root.children().insert_at_top(&a).expect("insert");
    root.children().insert_at_top(&c).expect("insert");
    assert_eq!(pixel(&compositor, &root, &factory, 20), [255, 0, 0, 255]);

    drop(b);
    brush.set_color(0xFF00_00FF);
    for x in [4, 20] {
        assert_eq!(pixel(&compositor, &root, &factory, x), [0, 0, 255, 255], "drawn again at {x}");
    }

    // The next user that registers cleans the list.
    let d = sprite(24.0);
    let order = brush.composition_object().dependents();
    let expected = [&a, &c, &d].map(|sprite| sprite.composition_object());
    assert_eq!(order.len(), expected.len());
    for (entry, user) in order.iter().zip(&expected) {
        assert!(entry.upgrade().is_some_and(|entry| entry.ptr_eq(user)), "the order is kept");
    }
}
