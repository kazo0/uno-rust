//! Damage tracking and selective re-record: commits do only the work a change requires and
//! report where pixels changed, in device pixels (REND-01).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/Visual.Damage.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/DamageRegion.skia.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_Visual_Damage.cs

use uno_composition::{Compositor, DamageRegion};
use uno_gfx::RectF;
use uno_gfx_skia::SkiaDrawingFactory;

fn factory() -> SkiaDrawingFactory {
    let path = uno_skia_sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    SkiaDrawingFactory::load(&path).expect("libSkiaSharp loads")
}

fn damage_bounds(damage: &[RectF]) -> Option<RectF> {
    let mut iter = damage.iter();
    let first = *iter.next()?;
    let mut acc = first;
    for rect in iter {
        let left = acc.x.min(rect.x);
        let top = acc.y.min(rect.y);
        let right = (acc.x + acc.width).max(rect.x + rect.width);
        let bottom = (acc.y + acc.height).max(rect.y + rect.height);
        acc = RectF {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        };
    }
    Some(acc)
}

fn damage_contains(damage: &[RectF], x: f32, y: f32) -> bool {
    damage.iter().any(|r| {
        x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height
    })
}

fn magenta(compositor: &Compositor) -> uno_composition::CompositionColorBrush {
    compositor.create_color_brush_with_color(0xFFFF_00FF)
}

#[test]
fn color_change_damages_only_that_sprite() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(32.0, 32.0);
    let sprite = compositor.create_sprite_visual();
    sprite.set_offset(4.0, 4.0, 0.0);
    sprite.set_size(8.0, 8.0);
    let brush = magenta(&compositor);
    sprite.set_brush(Some(&brush.as_brush()));
    root.children().insert_at_top(&sprite).expect("insert");

    let _first = compositor.commit(&root, &factory, (32, 32), 1.0);
    compositor.reset_recorded_visual_count();

    brush.set_color(0xFF00_FF00);
    let snapshot = compositor.commit(&root, &factory, (32, 32), 1.0);
    assert_eq!(compositor.recorded_visual_count(), 1, "only the changed sprite is re-recorded");
    assert_eq!(snapshot.damage.len(), 1, "damage is the sprite's bounds");
    assert_eq!(
        snapshot.damage[0],
        RectF {
            x: 4.0,
            y: 4.0,
            width: 8.0,
            height: 8.0
        }
    );
}

#[test]
fn move_damages_old_and_new_bounds() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(32.0, 32.0);
    let sprite = compositor.create_sprite_visual();
    sprite.set_offset(4.0, 4.0, 0.0);
    sprite.set_size(8.0, 8.0);
    let brush = magenta(&compositor);
    sprite.set_brush(Some(&brush.as_brush()));
    root.children().insert_at_top(&sprite).expect("insert");

    let _first = compositor.commit(&root, &factory, (32, 32), 1.0);
    compositor.reset_recorded_visual_count();

    sprite.set_offset(20.0, 4.0, 0.0);
    let snapshot = compositor.commit(&root, &factory, (32, 32), 1.0);
    assert_eq!(compositor.recorded_visual_count(), 0, "a move keeps the cached recording");
    assert!(damage_contains(&snapshot.damage, 6.0, 6.0), "old position is damaged");
    assert!(damage_contains(&snapshot.damage, 22.0, 6.0), "new position is damaged");
    assert!(
        !damage_contains(&snapshot.damage, 16.0, 6.0),
        "the gap between old and new positions is not damaged"
    );
}

#[test]
fn container_opacity_change_damages_subtree() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(32.0, 32.0);
    let child = compositor.create_sprite_visual();
    child.set_offset(4.0, 4.0, 0.0);
    child.set_size(8.0, 8.0);
    let brush = magenta(&compositor);
    child.set_brush(Some(&brush.as_brush()));
    root.children().insert_at_top(&child).expect("insert");

    let _first = compositor.commit(&root, &factory, (32, 32), 1.0);
    compositor.reset_recorded_visual_count();

    root.set_opacity(0.5);
    let snapshot = compositor.commit(&root, &factory, (32, 32), 1.0);
    assert_eq!(compositor.recorded_visual_count(), 0, "children are not re-recorded");
    let bounds = damage_bounds(&snapshot.damage).expect("damage covers the subtree");
    assert_eq!(
        bounds,
        RectF {
            x: 4.0,
            y: 4.0,
            width: 8.0,
            height: 8.0
        },
        "damage is the container's subtree bounds"
    );
    assert!(damage_contains(&snapshot.damage, 6.0, 6.0));
}

#[test]
fn no_change_reports_empty_damage() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(32.0, 32.0);
    let sprite = compositor.create_sprite_visual();
    sprite.set_offset(4.0, 4.0, 0.0);
    sprite.set_size(8.0, 8.0);
    let brush = magenta(&compositor);
    sprite.set_brush(Some(&brush.as_brush()));
    root.children().insert_at_top(&sprite).expect("insert");

    let _first = compositor.commit(&root, &factory, (32, 32), 1.0);
    compositor.reset_recorded_visual_count();

    let snapshot = compositor.commit(&root, &factory, (32, 32), 1.0);
    assert!(snapshot.damage.is_empty(), "a still frame reports no damage");
    assert_eq!(compositor.recorded_visual_count(), 0, "a still frame re-records nothing");
}

#[test]
fn damage_is_in_device_pixels_and_clamped() {
    let factory = factory();
    let compositor = Compositor::new();

    // Scale 2: a sprite at DIP (4,4) size (8,8) is device (8,8) size (16,16).
    let root = compositor.create_container_visual();
    root.set_size(16.0, 16.0);
    let sprite = compositor.create_sprite_visual();
    sprite.set_offset(4.0, 4.0, 0.0);
    sprite.set_size(8.0, 8.0);
    let brush = magenta(&compositor);
    sprite.set_brush(Some(&brush.as_brush()));
    root.children().insert_at_top(&sprite).expect("insert");
    let snapshot = compositor.commit(&root, &factory, (32, 32), 2.0);
    assert_eq!(
        snapshot.damage,
        vec![RectF {
            x: 8.0,
            y: 8.0,
            width: 16.0,
            height: 16.0
        }],
        "damage is reported in device pixels"
    );

    // A sprite running past the frame is clamped to the snapshot size.
    let root2 = compositor.create_container_visual();
    root2.set_size(16.0, 16.0);
    let edge = compositor.create_sprite_visual();
    edge.set_offset(12.0, 12.0, 0.0);
    edge.set_size(8.0, 8.0);
    edge.set_brush(Some(&brush.as_brush()));
    root2.children().insert_at_top(&edge).expect("insert");
    let snapshot2 = compositor.commit(&root2, &factory, (32, 32), 2.0);
    assert_eq!(
        snapshot2.damage,
        vec![RectF {
            x: 24.0,
            y: 24.0,
            width: 8.0,
            height: 8.0
        }],
        "damage is clamped to size_px"
    );
}

// --- Ported Uno tests (D-12: same asserts, tree built in Rust) ---

/// uno Given_Visual_Damage.When_Ancestor_Clip_Grows_Then_Revealed_Region_Is_Damaged.
#[test]
fn when_ancestor_clip_grows_then_revealed_region_is_damaged() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(200.0, 200.0);
    let child = compositor.create_sprite_visual();
    child.set_size(100.0, 100.0);
    let brush = magenta(&compositor);
    child.set_brush(Some(&brush.as_brush()));
    root.children().insert_at_top(&child).expect("insert");

    let small = compositor.create_rectangle_clip();
    small.set_left(0.0);
    small.set_top(0.0);
    small.set_right(100.0);
    small.set_bottom(50.0);
    root.set_clip(Some(&small.as_clip()));
    let _first = compositor.commit(&root, &factory, (200, 200), 1.0);

    let large = compositor.create_rectangle_clip();
    large.set_left(0.0);
    large.set_top(0.0);
    large.set_right(100.0);
    large.set_bottom(100.0);
    root.set_clip(Some(&large.as_clip()));
    let snapshot = compositor.commit(&root, &factory, (200, 200), 1.0);

    assert!(
        !snapshot.damage.is_empty(),
        "growing the clip must report damage for the revealed strip"
    );
    let bounds = damage_bounds(&snapshot.damage).expect("damage bounds");
    assert!(
        bounds.y + bounds.height >= 98.0,
        "damage covers the revealed strip down to y=100 (got {bounds:?})"
    );
    assert!(
        bounds.x + bounds.width <= 140.0,
        "damage stays near the revealed strip, not the whole surface (got {bounds:?})"
    );
}

/// uno Given_Visual_Damage.When_Clip_Shape_Changes_Within_Same_Bounds_Then_It_Is_Damaged.
#[test]
fn when_clip_shape_changes_within_same_bounds_then_it_is_damaged() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(200.0, 200.0);
    let child = compositor.create_sprite_visual();
    child.set_size(100.0, 100.0);
    let brush = magenta(&compositor);
    child.set_brush(Some(&brush.as_brush()));
    root.children().insert_at_top(&child).expect("insert");

    let square = compositor.create_rectangle_clip();
    square.set_left(0.0);
    square.set_top(0.0);
    square.set_right(100.0);
    square.set_bottom(100.0);
    root.set_clip(Some(&square.as_clip()));
    for _ in 0..5 {
        let _frame = compositor.commit(&root, &factory, (200, 200), 1.0);
    }

    let rounded = compositor.create_rectangle_clip();
    rounded.set_left(0.0);
    rounded.set_top(0.0);
    rounded.set_right(100.0);
    rounded.set_bottom(100.0);
    rounded.set_top_left_radius(50.0, 50.0);
    rounded.set_top_right_radius(50.0, 50.0);
    rounded.set_bottom_right_radius(50.0, 50.0);
    rounded.set_bottom_left_radius(50.0, 50.0);
    root.set_clip(Some(&rounded.as_clip()));
    let snapshot = compositor.commit(&root, &factory, (200, 200), 1.0);

    assert!(
        !snapshot.damage.is_empty(),
        "a clip shape change within unchanged bounds must report damage"
    );
}

/// uno Given_Visual_Damage.When_Visual_Stops_Moving_Then_Damage_Falls_Silent.
#[test]
fn when_visual_stops_moving_then_damage_falls_silent() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(200.0, 200.0);
    let mover = compositor.create_container_visual();
    mover.set_size(200.0, 200.0);
    root.children().insert_at_top(&mover).expect("insert");
    let child = compositor.create_sprite_visual();
    child.set_size(100.0, 50.0);
    let brush = magenta(&compositor);
    child.set_brush(Some(&brush.as_brush()));
    mover.children().insert_at_top(&child).expect("insert");

    let _first = compositor.commit(&root, &factory, (200, 200), 1.0);

    for y in [20.0f32, 40.0, 60.0] {
        let previous_top = y - 20.0;
        mover.set_offset(0.0, y, 0.0);
        let snapshot = compositor.commit(&root, &factory, (200, 200), 1.0);
        let bounds = damage_bounds(&snapshot.damage).expect("a moved visual reports damage");
        assert!(
            bounds.y <= previous_top && bounds.y + bounds.height >= y + 50.0,
            "damage spans the vacated and new position (expected [{previous_top}, {}], got {bounds:?})",
            y + 50.0
        );
        // Uno asserts the union geometry contains the overlap point; our rect list covers it.
        assert!(
            damage_contains(&snapshot.damage, 50.0, y + 1.0),
            "the overlap of the two positions is damaged (got {bounds:?})"
        );
    }

    for frame in 0..3 {
        let snapshot = compositor.commit(&root, &factory, (200, 200), 1.0);
        assert!(
            snapshot.damage.is_empty(),
            "frame {frame} after the movement stopped still reported damage"
        );
    }
}

/// uno Given_Visual_Damage.When_Damage_Is_Far_Apart_Then_It_Is_Not_Merged.
#[test]
fn when_damage_is_far_apart_then_it_is_not_merged() {
    let mut damage = DamageRegion::new();
    let mut y = 0.0f32;
    while y < 200.0 {
        damage.union_rect(RectF {
            x: 0.0,
            y,
            width: 100.0,
            height: 20.0,
        });
        y += 10.0;
    }
    damage.union_rect(RectF {
        x: 900.0,
        y: 900.0,
        width: 20.0,
        height: 20.0,
    });
    damage.clamp_to(RectF {
        x: 0.0,
        y: 0.0,
        width: 1000.0,
        height: 1000.0,
    });
    let reported = damage.detach(1.0).expect("damage rects");
    assert!(damage_contains(&reported, 50.0, 100.0), "the scroll port is damaged");
    assert!(damage_contains(&reported, 910.0, 910.0), "the far region is damaged");
    assert!(
        !damage_contains(&reported, 500.0, 500.0),
        "the empty space between the two regions must not be damaged"
    );
}

/// uno Given_Visual_Damage.When_Shape_Visual_Moves_Then_Damage_Covers_Its_Shapes.
#[test]
fn when_shape_visual_moves_then_damage_covers_its_shapes() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(200.0, 200.0);
    let mover = compositor.create_container_visual();
    mover.set_size(200.0, 200.0);
    root.children().insert_at_top(&mover).expect("insert");

    let shape_visual = compositor.create_shape_visual();
    shape_visual.set_size(160.0, 60.0);
    let geometry = compositor.create_rounded_rectangle_geometry();
    geometry.set_offset(20.0, 10.0);
    geometry.set_size(60.0, 30.0);
    let shape = compositor.create_sprite_shape();
    shape.set_geometry(Some(&geometry.as_geometry()));
    let brush = magenta(&compositor);
    shape.set_fill_brush(Some(&brush.as_brush()));
    shape_visual.shapes().add(&shape);
    mover.children().insert_at_top(&shape_visual).expect("insert");

    let _first = compositor.commit(&root, &factory, (200, 200), 1.0);
    mover.set_offset(0.0, 100.0, 0.0);
    let snapshot = compositor.commit(&root, &factory, (200, 200), 1.0);

    assert!(
        damage_contains(&snapshot.damage, 50.0, 25.0),
        "the vacated shape is covered"
    );
    assert!(
        damage_contains(&snapshot.damage, 50.0, 125.0),
        "the moved shape is covered"
    );
    let bounds = damage_bounds(&snapshot.damage).expect("damage bounds");
    assert!(
        bounds.x + bounds.width <= 120.0,
        "damage is bounded by the shape, not the visual size or clip (got {bounds:?})"
    );
}

/// uno Given_Visual_Damage.When_Many_Visuals_Move_Then_Collapsed_Damage_Is_A_Superset.
#[test]
fn when_many_visuals_move_then_collapsed_damage_is_a_superset() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(200.0, 200.0);
    let mover = compositor.create_container_visual();
    mover.set_size(200.0, 200.0);
    root.children().insert_at_top(&mover).expect("insert");
    let brush = magenta(&compositor);
    for i in 0..8 {
        let item = compositor.create_sprite_visual();
        item.set_size(100.0, 20.0);
        item.set_offset(0.0, i as f32 * 20.0, 0.0);
        item.set_brush(Some(&brush.as_brush()));
        mover.children().insert_at_top(&item).expect("insert");
    }

    let _first = compositor.commit(&root, &factory, (200, 200), 1.0);
    mover.set_offset(0.0, 5.0, 0.0);
    let snapshot = compositor.commit(&root, &factory, (200, 200), 1.0);

    for i in 0..8 {
        let centre = i as f32 * 20.0 + 10.0;
        assert!(
            damage_contains(&snapshot.damage, 50.0, centre),
            "item {i} vacated y={centre} is covered"
        );
        assert!(
            damage_contains(&snapshot.damage, 50.0, centre + 5.0),
            "item {i} moved to y={} is covered",
            centre + 5.0
        );
    }
    let bounds = damage_bounds(&snapshot.damage).expect("damage bounds");
    assert!(
        bounds.x + bounds.width <= 140.0,
        "collapsing must not widen damage across the frame (got {bounds:?})"
    );
}

/// uno Given_Visual_Damage.When_Container_Is_Hidden_Then_Its_Descendants_Are_Damaged.
#[test]
fn when_container_is_hidden_then_its_descendants_are_damaged() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(200.0, 200.0);
    let container = compositor.create_container_visual();
    container.set_size(200.0, 200.0);
    root.children().insert_at_top(&container).expect("insert");
    let child = compositor.create_sprite_visual();
    child.set_size(50.0, 50.0);
    child.set_offset(100.0, 100.0, 0.0);
    let brush = magenta(&compositor);
    child.set_brush(Some(&brush.as_brush()));
    container.children().insert_at_top(&child).expect("insert");

    let _first = compositor.commit(&root, &factory, (200, 200), 1.0);
    container.set_is_visible(false);
    let snapshot = compositor.commit(&root, &factory, (200, 200), 1.0);

    assert!(
        damage_contains(&snapshot.damage, 125.0, 125.0),
        "hiding the container damages the area its child painted"
    );
}

/// Ported from Uno `Given_Visual_Damage.cs`
/// `When_Visual_Is_Translated_Then_It_Keeps_Its_Recording_And_Damages_Both_Positions`: moving a
/// visual by Offset, ArrangeOffset or AnchorPoint keeps its cached recording and damages both
/// the vacated and the new bounds.
#[test]
fn when_visual_is_translated_then_it_keeps_its_recording_and_damages_both_positions() {
    let factory = factory();
    for property in ["Offset", "ArrangeOffset", "AnchorPoint"] {
        let compositor = Compositor::new();
        let root = compositor.create_container_visual();
        root.set_size(200.0, 200.0);
        let sprite = compositor.create_sprite_visual();
        sprite.set_size(100.0, 50.0);
        let brush = magenta(&compositor);
        sprite.set_brush(Some(&brush.as_brush()));
        root.children().insert_at_top(&sprite).expect("insert");

        let _first = compositor.commit(&root, &factory, (200, 200), 1.0);
        compositor.reset_recorded_visual_count();

        match property {
            "Offset" => sprite.set_offset(0.0, 100.0, 0.0),
            "ArrangeOffset" => sprite.set_arrange_offset(0.0, 100.0, 0.0),
            _ => sprite.set_anchor_point(0.0, 100.0),
        }
        let snapshot = compositor.commit(&root, &factory, (200, 200), 1.0);
        assert_eq!(
            compositor.recorded_visual_count(),
            0,
            "changing {property} re-recorded the visual's content"
        );
        assert!(
            damage_contains(&snapshot.damage, 50.0, 25.0),
            "changing {property}: the vacated region is not damaged ({:?})",
            snapshot.damage
        );
        assert!(
            damage_contains(&snapshot.damage, 50.0, 125.0),
            "changing {property}: the new region is not damaged ({:?})",
            snapshot.damage
        );
    }
}

/// Ported from Uno `Given_Visual_Damage.cs`
/// `When_Visual_With_Content_Path_Moves_Then_Both_Positions_Are_Damaged`: when only an ancestor
/// moves, the child's own paint is untouched and both positions are damaged.
#[test]
fn when_visual_with_content_path_moves_then_both_positions_are_damaged() {
    let factory = factory();
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(200.0, 200.0);
    let mover = compositor.create_container_visual();
    mover.set_size(200.0, 200.0);
    root.children().insert_at_top(&mover).expect("insert");
    let child = compositor.create_sprite_visual();
    child.set_size(100.0, 50.0);
    let brush = magenta(&compositor);
    child.set_brush(Some(&brush.as_brush()));
    mover.children().insert_at_top(&child).expect("insert");

    let _first = compositor.commit(&root, &factory, (200, 200), 1.0);
    compositor.reset_recorded_visual_count();

    mover.set_offset(0.0, 100.0, 0.0);
    let snapshot = compositor.commit(&root, &factory, (200, 200), 1.0);
    assert_eq!(
        compositor.recorded_visual_count(),
        0,
        "an ancestor move keeps the child's recording"
    );
    let bounds = damage_bounds(&snapshot.damage).expect("damage exists");
    assert!(
        bounds.y <= 0.0 && bounds.y + bounds.height >= 150.0,
        "damage does not span the vacated and new positions (got {bounds:?})"
    );
    assert!(
        damage_contains(&snapshot.damage, 50.0, 25.0),
        "the vacated region has a hole"
    );
    assert!(
        damage_contains(&snapshot.damage, 50.0, 125.0),
        "the new region has a hole"
    );
    assert!(
        bounds.x + bounds.width <= 140.0,
        "damage is wider than the moved visual (got {bounds:?})"
    );
}

struct ShapeScene {
    compositor: Compositor,
    root: uno_composition::ContainerVisual,
    shape_visual: uno_composition::ShapeVisual,
    shape: uno_composition::CompositionSpriteShape,
    geometry: uno_composition::CompositionRoundedRectangleGeometry,
    brush: uno_composition::CompositionColorBrush,
}

/// Root 200x200 > ShapeVisual 160x60 holding one magenta rounded-rect sprite shape at (20,10) 60x30.
fn shape_scene() -> ShapeScene {
    let compositor = Compositor::new();
    let root = compositor.create_container_visual();
    root.set_size(200.0, 200.0);
    let shape_visual = compositor.create_shape_visual();
    shape_visual.set_size(160.0, 60.0);
    let geometry = compositor.create_rounded_rectangle_geometry();
    geometry.set_offset(20.0, 10.0);
    geometry.set_size(60.0, 30.0);
    let shape = compositor.create_sprite_shape();
    shape.set_geometry(Some(&geometry.as_geometry()));
    let brush = magenta(&compositor);
    shape.set_fill_brush(Some(&brush.as_brush()));
    shape_visual.shapes().add(&shape);
    root.children().insert_at_top(&shape_visual).expect("insert");
    ShapeScene {
        compositor,
        root,
        shape_visual,
        shape,
        geometry,
        brush,
    }
}

/// C-CR-02: a shape's brush change must reach its ShapeVisual (uno CompositionShapeCollection
/// registers the collection as the shape's context).
#[test]
fn when_shape_fill_color_changes_then_shape_visual_is_rerecorded_and_damaged() {
    let factory = factory();
    let scene = shape_scene();
    let _first = scene.compositor.commit(&scene.root, &factory, (200, 200), 1.0);
    scene.compositor.reset_recorded_visual_count();

    scene.brush.set_color(0xFF00_FF00);
    let snapshot = scene.compositor.commit(&scene.root, &factory, (200, 200), 1.0);
    assert_eq!(scene.compositor.recorded_visual_count(), 1, "the ShapeVisual is re-recorded");
    assert!(
        damage_contains(&snapshot.damage, 50.0, 25.0),
        "the shape is damaged (got {:?})",
        snapshot.damage
    );
}

/// C-CR-02: a shape's geometry change must reach its ShapeVisual.
#[test]
fn when_shape_geometry_changes_then_shape_visual_is_rerecorded_and_damaged() {
    let factory = factory();
    let scene = shape_scene();
    let _first = scene.compositor.commit(&scene.root, &factory, (200, 200), 1.0);
    scene.compositor.reset_recorded_visual_count();

    scene.geometry.set_size(120.0, 30.0);
    let snapshot = scene.compositor.commit(&scene.root, &factory, (200, 200), 1.0);
    assert_eq!(scene.compositor.recorded_visual_count(), 1, "the ShapeVisual is re-recorded");
    assert!(
        damage_contains(&snapshot.damage, 130.0, 25.0),
        "the newly covered area is damaged (got {:?})",
        snapshot.damage
    );
}

/// C-CR-02: removing a shape (uno RemoveContext) stops its changes dirtying the old ShapeVisual,
/// whether it leaves through `remove` or `clear`.
#[test]
fn when_shape_is_removed_then_its_changes_do_not_dirty_the_visual() {
    let factory = factory();
    for use_clear in [false, true] {
        let scene = shape_scene();
        let _first = scene.compositor.commit(&scene.root, &factory, (200, 200), 1.0);
        if use_clear {
            scene.shape_visual.shapes().clear();
        } else {
            assert!(scene.shape_visual.shapes().remove(&scene.shape));
        }
        // A remaining shape gives the visual content, so a stray dirty flag would re-record it.
        let keeper_geometry = scene.compositor.create_rounded_rectangle_geometry();
        keeper_geometry.set_offset(100.0, 10.0);
        keeper_geometry.set_size(40.0, 30.0);
        let keeper = scene.compositor.create_sprite_shape();
        keeper.set_geometry(Some(&keeper_geometry.as_geometry()));
        let keeper_brush = magenta(&scene.compositor);
        keeper.set_fill_brush(Some(&keeper_brush.as_brush()));
        scene.shape_visual.shapes().add(&keeper);
        let _removed = scene.compositor.commit(&scene.root, &factory, (200, 200), 1.0);
        scene.compositor.reset_recorded_visual_count();

        scene.brush.set_color(0xFF00_FF00);
        let snapshot = scene.compositor.commit(&scene.root, &factory, (200, 200), 1.0);
        assert_eq!(
            scene.compositor.recorded_visual_count(),
            0,
            "nothing re-records (clear: {use_clear})"
        );
        assert!(
            snapshot.damage.is_empty(),
            "no damage (clear: {use_clear}, got {:?})",
            snapshot.damage
        );
    }
}
