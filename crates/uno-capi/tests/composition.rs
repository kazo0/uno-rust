//! Composition C ABI tests (REND-01, D-13, D-22): a host creates a compositor and visuals
//! over the generic ABI, configures them by member ID, and a DependencyProperty call on a
//! composition handle is refused with `UNO_ERR_TYPE_MISMATCH`.

use uno_base::live_objects;
use uno_capi::*;
use uno_meta::tables::{
    PROP_UIELEMENT_OPACITY, PROP_VISUAL_SIZE, TYPE_CANVAS, TYPE_COMPOSITIONOBJECT,
    TYPE_SPRITEVISUAL,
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
