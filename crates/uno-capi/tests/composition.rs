//! Composition C ABI tests (REND-01, D-13, D-22): a host creates a compositor, visuals,
//! brushes and clips over the generic ABI, configures them by member ID, builds a visual
//! tree, and wrong handle kinds are refused with `UNO_ERR_TYPE_MISMATCH`.

use uno_base::live_objects;
use uno_capi::*;
use uno_meta::tables::{
    PROP_BORDER_CHILD, PROP_COMPOSITIONCOLORBRUSH_COLOR, PROP_COMPOSITIONGRADIENTBRUSH_MAPPINGMODE,
    PROP_COMPOSITIONLINEARGRADIENTBRUSH_STARTPOINT, PROP_SPRITEVISUAL_BRUSH, PROP_UIELEMENT_OPACITY,
    PROP_VISUAL_OPACITY, PROP_VISUAL_SIZE, TYPE_BORDER, TYPE_CANVAS, TYPE_COMPOSITIONCOLORBRUSH,
    TYPE_COMPOSITIONLINEARGRADIENTBRUSH, TYPE_COMPOSITIONOBJECT, TYPE_CONTAINERVISUAL,
    TYPE_SOLIDCOLORBRUSH, TYPE_SPRITEVISUAL,
};

fn init() {
    assert_eq!(uno_init(None, None, std::ptr::null_mut()), UNO_OK);
}

fn create_compositor() -> u64 {
    let mut handle = 0u64;
    // SAFETY: `handle` is a valid out pointer.
    let status = unsafe { uno_compositor_create(&mut handle) };
    assert_eq!(status, UNO_OK);
    assert_ne!(handle, 0);
    handle
}

fn create_composition(compositor: u64, type_id: u32) -> u64 {
    let mut handle = 0u64;
    // SAFETY: `handle` is a valid out pointer.
    let status = unsafe { uno_composition_create(compositor, type_id, &mut handle) };
    assert_eq!(status, UNO_OK);
    assert_ne!(handle, 0);
    handle
}

fn child_count(container: u64) -> u32 {
    let mut count = 0u32;
    // SAFETY: `count` is a valid out pointer.
    assert_eq!(
        unsafe { uno_visual_children_count(container, &mut count) },
        UNO_OK
    );
    count
}

#[test]
fn sprite_visual_size_round_trips_and_dp_call_is_type_mismatch() {
    init();
    let baseline = live_objects();
    let compositor = create_compositor();
    let sprite = create_composition(compositor, TYPE_SPRITEVISUAL);

    assert_eq!(
        uno_composition_set_vec2(sprite, PROP_VISUAL_SIZE, 8.0, 8.0),
        UNO_OK
    );
    let mut width = 0.0;
    let mut height = 0.0;
    // SAFETY: both out pointers are valid.
    assert_eq!(
        unsafe { uno_composition_get_vec2(sprite, PROP_VISUAL_SIZE, &mut width, &mut height) },
        UNO_OK
    );
    assert_eq!((width, height), (8.0, 8.0));

    // A DependencyProperty call on a composition handle is a type mismatch and changes nothing.
    assert_eq!(
        uno_set_f64(sprite, PROP_UIELEMENT_OPACITY, 0.5),
        UNO_ERR_TYPE_MISMATCH
    );

    // A composition call on a DependencyObject handle is the same type mismatch.
    let mut canvas = 0u64;
    // SAFETY: `canvas` is a valid out pointer.
    assert_eq!(unsafe { uno_create(TYPE_CANVAS, &mut canvas) }, UNO_OK);
    assert_eq!(
        uno_composition_set_vec2(canvas, PROP_VISUAL_SIZE, 1.0, 1.0),
        UNO_ERR_TYPE_MISMATCH
    );

    // Unknown and non-creatable composition type ids are reported.
    let mut out = 0u64;
    // SAFETY: `out` is a valid out pointer.
    assert_eq!(
        unsafe { uno_composition_create(compositor, TYPE_CANVAS, &mut out) },
        UNO_ERR_UNKNOWN_TYPE
    );
    // SAFETY: `out` is a valid out pointer.
    assert_eq!(
        unsafe { uno_composition_create(compositor, TYPE_COMPOSITIONOBJECT, &mut out) },
        UNO_ERR_NOT_ACTIVATABLE
    );

    assert_eq!(uno_release(canvas), UNO_OK);
    assert_eq!(uno_release(sprite), UNO_OK);
    assert_eq!(uno_release(compositor), UNO_OK);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn every_dp_entry_point_rejects_composition_handles() {
    init();
    let baseline = live_objects();
    let compositor = create_compositor();
    let sprite = create_composition(compositor, TYPE_SPRITEVISUAL);

    assert_eq!(
        uno_set_f64(sprite, PROP_UIELEMENT_OPACITY, 0.5),
        UNO_ERR_TYPE_MISMATCH
    );
    let mut value = 0.0;
    // SAFETY: `value` is a valid out pointer.
    assert_eq!(
        unsafe { uno_get_f64(sprite, PROP_UIELEMENT_OPACITY, &mut value) },
        UNO_ERR_TYPE_MISMATCH
    );
    assert_eq!(
        uno_clear_value(sprite, PROP_UIELEMENT_OPACITY),
        UNO_ERR_TYPE_MISMATCH
    );
    assert_eq!(uno_set_i32(sprite, 0, 1), UNO_ERR_TYPE_MISMATCH);
    assert_eq!(uno_set_bool(sprite, 0, true), UNO_ERR_TYPE_MISMATCH);
    assert_eq!(uno_set_object(sprite, 0, 0), UNO_ERR_TYPE_MISMATCH);
    // SAFETY: a null pointer with length 0 is the empty string.
    assert_eq!(
        unsafe { uno_set_string(sprite, 0, std::ptr::null(), 0) },
        UNO_ERR_TYPE_MISMATCH
    );

    assert_eq!(uno_release(sprite), UNO_OK);
    assert_eq!(uno_release(compositor), UNO_OK);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn visual_children_insert_at_top_remove_and_count() {
    init();
    let baseline = live_objects();
    let compositor = create_compositor();
    let container = create_composition(compositor, TYPE_CONTAINERVISUAL);
    let sprite_a = create_composition(compositor, TYPE_SPRITEVISUAL);
    let sprite_b = create_composition(compositor, TYPE_SPRITEVISUAL);

    assert_eq!(
        uno_visual_children_insert_at_top(container, sprite_a),
        UNO_OK
    );
    assert_eq!(
        uno_visual_children_insert_at_top(container, sprite_b),
        UNO_OK
    );
    assert_eq!(child_count(container), 2);

    assert_eq!(uno_visual_children_remove(container, sprite_a), UNO_OK);
    assert_eq!(child_count(container), 1);

    assert_eq!(
        uno_visual_children_insert_at_bottom(container, sprite_a),
        UNO_OK
    );
    assert_eq!(child_count(container), 2);

    // A brush is not a visual and cannot be inserted as a child.
    let brush = create_composition(compositor, TYPE_COMPOSITIONCOLORBRUSH);
    assert_eq!(
        uno_visual_children_insert_at_top(container, brush),
        UNO_ERR_TYPE_MISMATCH
    );
    let mut count = 0u32;
    // SAFETY: `count` is a valid out pointer.
    assert_eq!(
        unsafe { uno_visual_children_count(brush, &mut count) },
        UNO_ERR_TYPE_MISMATCH
    );

    assert_eq!(uno_release(brush), UNO_OK);
    assert_eq!(uno_release(sprite_a), UNO_OK);
    assert_eq!(uno_release(sprite_b), UNO_OK);
    assert_eq!(uno_release(container), UNO_OK);
    assert_eq!(uno_release(compositor), UNO_OK);
    assert_eq!(live_objects(), baseline);
}

/// Both inserts of `child` into `container` are refused with `message` as the last error.
fn assert_insert_refused(container: u64, child: u64, message: &str) {
    let count = child_count(container);
    for insert in [uno_visual_children_insert_at_top, uno_visual_children_insert_at_bottom] {
        // A failure of another kind, so that the message is not one of an earlier insert.
        assert_eq!(uno_visual_children_remove(0, 0), UNO_ERR_STALE_HANDLE);
        assert_eq!(insert(container, child), UNO_ERR_INVALID_ARGUMENT);
        assert_eq!(last_error(), message);
        assert_eq!(child_count(container), count);
    }
}

const CYCLE: &str = "a visual cannot be put into itself or into one of its descendants";
const PARENTED: &str = "the visual already has a parent; remove it there first";

#[test]
fn visual_children_insert_refuses_a_cycle_and_a_second_parent() {
    init();
    let baseline = live_objects();
    let compositor = create_compositor();
    let [outer, inner, other] =
        [(); 3].map(|()| create_composition(compositor, TYPE_CONTAINERVISUAL));
    assert_eq!(uno_visual_children_insert_at_top(outer, inner), UNO_OK);

    assert_insert_refused(outer, outer, CYCLE);
    assert_insert_refused(inner, outer, CYCLE);
    assert_insert_refused(other, inner, PARENTED);
    assert_insert_refused(outer, inner, PARENTED);
    assert_eq!([outer, inner, other].map(child_count), [1, 0, 0]);

    assert_eq!(uno_visual_children_remove(outer, inner), UNO_OK);
    assert_eq!(uno_visual_children_insert_at_bottom(other, inner), UNO_OK);
    assert_eq!([outer, inner, other].map(child_count), [0, 0, 1]);

    for handle in [outer, inner, other, compositor] {
        assert_eq!(uno_release(handle), UNO_OK);
    }
    assert_eq!(live_objects(), baseline);
}

/// The same with the visuals of the elements that a window shows. Its next frame ends.
#[test]
fn visual_children_insert_refuses_a_cycle_of_element_visuals_and_the_frame_ends() {
    init();
    let mut window = 0u64;
    // SAFETY: `window` is a valid out pointer.
    assert_eq!(unsafe { uno_window_create(100.0, 100.0, 1.0, &mut window) }, UNO_OK);
    let [content, child] = [(); 2].map(|()| {
        let mut border = 0u64;
        // SAFETY: `border` is a valid out pointer.
        assert_eq!(unsafe { uno_create(TYPE_BORDER, &mut border) }, UNO_OK);
        border
    });
    assert_eq!(uno_set_object(content, PROP_BORDER_CHILD, child), UNO_OK);
    assert_eq!(uno_window_set_content(window, content), UNO_OK);
    let frame = |now_ns: u64| {
        let mut needs_frame = 0i32;
        // SAFETY: `needs_frame` is a valid out pointer.
        assert_eq!(unsafe { uno_window_frame(window, now_ns, &mut needs_frame) }, UNO_OK);
    };
    frame(0);

    let [content_visual, child_visual] = [content, child].map(|element| {
        let mut visual = 0u64;
        // SAFETY: `visual` is a valid out pointer.
        assert_eq!(unsafe { uno_element_get_visual(element, &mut visual) }, UNO_OK);
        visual
    });
    let compositor = create_compositor();
    let container = create_composition(compositor, TYPE_CONTAINERVISUAL);
    let objects = live_objects();
    assert_insert_refused(content_visual, content_visual, CYCLE);
    assert_insert_refused(child_visual, content_visual, CYCLE);
    assert_insert_refused(container, child_visual, PARENTED);
    assert_eq!(live_objects(), objects);
    frame(16_000_000);
    assert_eq!([content_visual, child_visual, container].map(child_count), [1, 0, 0]);

    assert_eq!(uno_window_destroy(window), UNO_OK);
    for handle in [container, compositor, content_visual, child_visual, content, child] {
        assert_eq!(uno_release(handle), UNO_OK);
    }
}

#[test]
fn brush_color_is_set_and_assigned_to_sprite() {
    init();
    let baseline = live_objects();
    let compositor = create_compositor();
    let sprite = create_composition(compositor, TYPE_SPRITEVISUAL);
    let brush = create_composition(compositor, TYPE_COMPOSITIONCOLORBRUSH);

    assert_eq!(
        uno_composition_set_color(brush, PROP_COMPOSITIONCOLORBRUSH_COLOR, 0xFF11_2233),
        UNO_OK
    );
    let mut color = 0u32;
    // SAFETY: `color` is a valid out pointer.
    assert_eq!(
        unsafe { uno_composition_get_color(brush, PROP_COMPOSITIONCOLORBRUSH_COLOR, &mut color) },
        UNO_OK
    );
    assert_eq!(color, 0xFF11_2233);

    assert_eq!(
        uno_composition_set_object(sprite, PROP_SPRITEVISUAL_BRUSH, brush),
        UNO_OK
    );
    let mut got = 0u64;
    // SAFETY: `got` is a valid out pointer.
    assert_eq!(
        unsafe { uno_composition_get_object(sprite, PROP_SPRITEVISUAL_BRUSH, &mut got) },
        UNO_OK
    );
    assert_ne!(got, 0);
    let mut got_color = 0u32;
    // SAFETY: `got_color` is a valid out pointer.
    assert_eq!(
        unsafe {
            uno_composition_get_color(got, PROP_COMPOSITIONCOLORBRUSH_COLOR, &mut got_color)
        },
        UNO_OK
    );
    assert_eq!(got_color, 0xFF11_2233);

    // Clearing the brush writes handle 0.
    assert_eq!(
        uno_composition_set_object(sprite, PROP_SPRITEVISUAL_BRUSH, 0),
        UNO_OK
    );
    let mut cleared = 99u64;
    // SAFETY: `cleared` is a valid out pointer.
    assert_eq!(
        unsafe { uno_composition_get_object(sprite, PROP_SPRITEVISUAL_BRUSH, &mut cleared) },
        UNO_OK
    );
    assert_eq!(cleared, 0);

    assert_eq!(uno_release(got), UNO_OK);
    assert_eq!(uno_release(brush), UNO_OK);
    assert_eq!(uno_release(sprite), UNO_OK);
    assert_eq!(uno_release(compositor), UNO_OK);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn unknown_member_and_wrong_setter_return_errors() {
    init();
    let baseline = live_objects();
    let compositor = create_compositor();
    let sprite = create_composition(compositor, TYPE_SPRITEVISUAL);

    assert_eq!(
        uno_composition_set_f64(sprite, 0xFFFF_FFFF, 1.0),
        UNO_ERR_UNKNOWN_PROPERTY
    );
    let mut value = 0.0;
    // SAFETY: `value` is a valid out pointer.
    assert_eq!(
        unsafe { uno_composition_get_f64(sprite, 0xFFFF_FFFF, &mut value) },
        UNO_ERR_UNKNOWN_PROPERTY
    );
    assert_eq!(
        uno_composition_set_vec2(sprite, 0xFFFF_FFFF, 1.0, 1.0),
        UNO_ERR_UNKNOWN_PROPERTY
    );
    // A known member of the wrong value kind is a type mismatch, not an unknown property.
    assert_eq!(
        uno_composition_set_f64(sprite, PROP_VISUAL_SIZE, 1.0),
        UNO_ERR_TYPE_MISMATCH
    );
    // A member declared on another composition type is also a type mismatch.
    assert_eq!(
        uno_composition_set_color(sprite, PROP_COMPOSITIONCOLORBRUSH_COLOR, 0xFF00_0000),
        UNO_ERR_TYPE_MISMATCH
    );

    // The visual members still work on a SpriteVisual (it derives from Visual).
    assert_eq!(
        uno_composition_set_f64(sprite, PROP_VISUAL_OPACITY, 0.25),
        UNO_OK
    );
    // SAFETY: `value` is a valid out pointer.
    assert_eq!(
        unsafe { uno_composition_get_f64(sprite, PROP_VISUAL_OPACITY, &mut value) },
        UNO_OK
    );
    assert_eq!(value, 0.25);

    assert_eq!(uno_release(sprite), UNO_OK);
    assert_eq!(uno_release(compositor), UNO_OK);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn object_type_mismatch_on_wrong_value_handle() {
    init();
    let baseline = live_objects();
    let compositor = create_compositor();
    let sprite = create_composition(compositor, TYPE_SPRITEVISUAL);
    let other_sprite = create_composition(compositor, TYPE_SPRITEVISUAL);
    let mut canvas = 0u64;
    // SAFETY: `canvas` is a valid out pointer.
    assert_eq!(unsafe { uno_create(TYPE_CANVAS, &mut canvas) }, UNO_OK);

    // A DependencyObject handle is not a composition object.
    assert_eq!(
        uno_composition_set_object(sprite, PROP_SPRITEVISUAL_BRUSH, canvas),
        UNO_ERR_TYPE_MISMATCH
    );
    // A composition handle of the wrong kind is also a type mismatch.
    assert_eq!(
        uno_composition_set_object(sprite, PROP_SPRITEVISUAL_BRUSH, other_sprite),
        UNO_ERR_TYPE_MISMATCH
    );
    // And a composition call on a DependencyObject handle is refused too.
    assert_eq!(
        uno_composition_set_object(canvas, PROP_SPRITEVISUAL_BRUSH, sprite),
        UNO_ERR_TYPE_MISMATCH
    );

    assert_eq!(uno_release(canvas), UNO_OK);
    assert_eq!(uno_release(other_sprite), UNO_OK);
    assert_eq!(uno_release(sprite), UNO_OK);
    assert_eq!(uno_release(compositor), UNO_OK);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn gradient_brush_stops_and_members_round_trip() {
    init();
    let baseline = live_objects();
    let compositor = create_compositor();
    let brush = create_composition(compositor, TYPE_COMPOSITIONLINEARGRADIENTBRUSH);
    let color_brush = create_composition(compositor, TYPE_COMPOSITIONCOLORBRUSH);

    assert_eq!(uno_gradient_brush_append_stop(brush, 0.0, 0xFFFF_0000), UNO_OK);
    assert_eq!(uno_gradient_brush_append_stop(brush, 1.0, 0xFF00_00FF), UNO_OK);
    assert_eq!(
        uno_composition_set_vec2(
            brush,
            PROP_COMPOSITIONLINEARGRADIENTBRUSH_STARTPOINT,
            0.0,
            0.5
        ),
        UNO_OK
    );
    let mut x = 0.0;
    let mut y = 0.0;
    // SAFETY: both out pointers are valid.
    assert_eq!(
        unsafe {
            uno_composition_get_vec2(
                brush,
                PROP_COMPOSITIONLINEARGRADIENTBRUSH_STARTPOINT,
                &mut x,
                &mut y,
            )
        },
        UNO_OK
    );
    assert_eq!((x, y), (0.0, 0.5));

    assert_eq!(
        uno_composition_set_enum(brush, PROP_COMPOSITIONGRADIENTBRUSH_MAPPINGMODE, 0),
        UNO_OK
    );
    let mut mode = -1i64;
    // SAFETY: `mode` is a valid out pointer.
    assert_eq!(
        unsafe {
            uno_composition_get_enum(brush, PROP_COMPOSITIONGRADIENTBRUSH_MAPPINGMODE, &mut mode)
        },
        UNO_OK
    );
    assert_eq!(mode, 0);

    // Appending a stop on a non-gradient brush is a type mismatch.
    assert_eq!(
        uno_gradient_brush_append_stop(color_brush, 0.5, 0xFF00_FF00),
        UNO_ERR_TYPE_MISMATCH
    );

    assert_eq!(uno_release(color_brush), UNO_OK);
    assert_eq!(uno_release(brush), UNO_OK);
    assert_eq!(uno_release(compositor), UNO_OK);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn element_get_visual_returns_the_elements_visual_and_rejects_non_elements() {
    init();
    // The first element visual creates the thread's shared compositor, which lives for the
    // thread; warm it up so the baseline counts only the objects this test creates and frees.
    let mut warmup = 0u64;
    // SAFETY: `warmup` is a valid out pointer.
    assert_eq!(unsafe { uno_create(TYPE_BORDER, &mut warmup) }, UNO_OK);
    let mut warmup_visual = 0u64;
    // SAFETY: `warmup_visual` is a valid out pointer.
    assert_eq!(
        unsafe { uno_element_get_visual(warmup, &mut warmup_visual) },
        UNO_OK
    );
    assert_eq!(uno_release(warmup_visual), UNO_OK);
    assert_eq!(uno_release(warmup), UNO_OK);
    let baseline = live_objects();
    let mut border = 0u64;
    // SAFETY: `border` is a valid out pointer.
    assert_eq!(unsafe { uno_create(TYPE_BORDER, &mut border) }, UNO_OK);

    let mut visual = 0u64;
    // SAFETY: `visual` is a valid out pointer.
    assert_eq!(unsafe { uno_element_get_visual(border, &mut visual) }, UNO_OK);
    assert_ne!(visual, 0);

    // A fresh element has not been arranged, so its render size is 0x0 and so is its visual's.
    let mut width = 0.0;
    let mut height = 0.0;
    // SAFETY: both out pointers are valid.
    assert_eq!(
        unsafe { uno_composition_get_vec2(visual, PROP_VISUAL_SIZE, &mut width, &mut height) },
        UNO_OK
    );
    assert_eq!((width, height), (0.0, 0.0));

    // Both handles refer to the element's one visual object: a write through one is visible
    // through the other.
    let mut visual_again = 0u64;
    // SAFETY: `visual_again` is a valid out pointer.
    assert_eq!(
        unsafe { uno_element_get_visual(border, &mut visual_again) },
        UNO_OK
    );
    assert_ne!(visual_again, 0);
    assert_eq!(
        uno_composition_set_vec2(visual, PROP_VISUAL_SIZE, 12.0, 34.0),
        UNO_OK
    );
    let mut width_again = 0.0;
    let mut height_again = 0.0;
    // SAFETY: both out pointers are valid.
    assert_eq!(
        unsafe {
            uno_composition_get_vec2(
                visual_again,
                PROP_VISUAL_SIZE,
                &mut width_again,
                &mut height_again,
            )
        },
        UNO_OK
    );
    assert_eq!((width_again, height_again), (12.0, 34.0));

    // A DependencyObject that is not a UIElement is a type mismatch.
    let mut brush = 0u64;
    // SAFETY: `brush` is a valid out pointer.
    assert_eq!(unsafe { uno_create(TYPE_SOLIDCOLORBRUSH, &mut brush) }, UNO_OK);
    let mut out = 0u64;
    // SAFETY: `out` is a valid out pointer.
    assert_eq!(
        unsafe { uno_element_get_visual(brush, &mut out) },
        UNO_ERR_TYPE_MISMATCH
    );
    // A composition handle is a type mismatch too.
    let compositor = create_compositor();
    // SAFETY: `out` is a valid out pointer.
    assert_eq!(
        unsafe { uno_element_get_visual(compositor, &mut out) },
        UNO_ERR_TYPE_MISMATCH
    );
    // A null out pointer is refused.
    // SAFETY: null is a valid argument value to reject.
    assert_eq!(
        unsafe { uno_element_get_visual(border, std::ptr::null_mut()) },
        UNO_ERR_NULL_POINTER
    );

    assert_eq!(uno_release(visual), UNO_OK);
    assert_eq!(uno_release(visual_again), UNO_OK);
    assert_eq!(uno_release(brush), UNO_OK);
    assert_eq!(uno_release(border), UNO_OK);
    assert_eq!(uno_release(compositor), UNO_OK);
    assert_eq!(live_objects(), baseline);
}
