//! Composition C ABI exports (REND-01, D-13, D-22): compositor and visual creation and
//! member access over the one handle table.
//!
//! Every export validates its arguments (null pointers, handles, thread), maps a wrong
//! handle variant or composition kind to `UNO_ERR_TYPE_MISMATCH` (T-03-17), calls the Rust
//! API in `uno-composition`, and runs inside [`guard`] so a panic becomes `UNO_ERR_PANIC`
//! instead of unwinding into C (T-03-18). Composition member dispatch lives here so
//! `uno-composition` does not depend on `uno-meta`.

use uno_base::Strong;
use uno_composition::{CompositionObject, Compositor, Visual};
use uno_meta::tables::{
    PROP_VISUAL_ANCHORPOINT, PROP_VISUAL_SIZE, TYPE_COMPOSITIONBRUSH, TYPE_COMPOSITIONCOLORBRUSH,
    TYPE_COMPOSITIONOBJECT, TYPE_COMPOSITOR, TYPE_CONTAINERVISUAL, TYPE_SPRITEVISUAL, TYPE_VISUAL,
};

use crate::exports::{finish, guard, require_ui_thread};
use crate::handles::{self, HandleObject};
use crate::status::{
    UNO_ERR_NOT_ACTIVATABLE, UNO_ERR_NULL_POINTER, UNO_ERR_TYPE_MISMATCH,
    UNO_ERR_UNKNOWN_PROPERTY, UNO_ERR_UNKNOWN_TYPE, fail,
};

fn compositor_of(handle: u64) -> Result<Compositor, i32> {
    let object = handles::get_composition(handle)?;
    Compositor::try_from_object(&object)
        .ok_or_else(|| fail(UNO_ERR_TYPE_MISMATCH, "handle is not a compositor"))
}

fn visual_of(object: &Strong<CompositionObject>) -> Result<Visual, i32> {
    Visual::try_from_object(object)
        .ok_or_else(|| fail(UNO_ERR_TYPE_MISMATCH, "handle is not a visual"))
}

fn composition_type_name(type_id: u32) -> Option<&'static str> {
    match type_id {
        TYPE_COMPOSITIONOBJECT => Some("CompositionObject"),
        TYPE_COMPOSITOR => Some("Compositor"),
        TYPE_VISUAL => Some("Visual"),
        TYPE_CONTAINERVISUAL => Some("ContainerVisual"),
        TYPE_SPRITEVISUAL => Some("SpriteVisual"),
        TYPE_COMPOSITIONBRUSH => Some("CompositionBrush"),
        TYPE_COMPOSITIONCOLORBRUSH => Some("CompositionColorBrush"),
        _ => None,
    }
}

/// Creates a compositor and returns a handle that owns one strong reference to it.
///
/// # Safety
/// `out_handle` must be valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_compositor_create(out_handle: *mut u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_handle.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_handle"));
            }
            let compositor = Compositor::new();
            let handle = handles::insert(HandleObject::Composition(compositor.composition_object()));
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u64 write.
            unsafe { *out_handle = handle };
            Ok(())
        };
        finish(run())
    })
}

/// Creates a composition object of `type_id` through `compositor`'s factory method.
///
/// # Safety
/// `out_handle` must be valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_composition_create(
    compositor: u64,
    type_id: u32,
    out_handle: *mut u64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_handle.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_handle"));
            }
            let Some(type_name) = composition_type_name(type_id) else {
                return Err(fail(UNO_ERR_UNKNOWN_TYPE, "unknown composition type id"));
            };
            let compositor = compositor_of(compositor)?;
            let object = match type_id {
                TYPE_CONTAINERVISUAL => compositor
                    .create_container_visual()
                    .as_visual()
                    .composition_object(),
                TYPE_SPRITEVISUAL => compositor
                    .create_sprite_visual()
                    .as_visual()
                    .composition_object(),
                TYPE_COMPOSITIONCOLORBRUSH => compositor
                    .create_color_brush()
                    .as_brush()
                    .composition_object(),
                TYPE_COMPOSITIONBRUSH => uno_composition::compositor::create_base_brush()
                    .composition_object(),
                _ => {
                    return Err(fail(
                        UNO_ERR_NOT_ACTIVATABLE,
                        format!("composition type {type_name} is not creatable"),
                    ));
                }
            };
            let handle = handles::insert(HandleObject::Composition(object));
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u64 write.
            unsafe { *out_handle = handle };
            Ok(())
        };
        finish(run())
    })
}

/// Sets a 2D vector member (`x`, `y`) by stable composition member ID.
#[unsafe(no_mangle)]
pub extern "C" fn uno_composition_set_vec2(
    handle: u64,
    member_id: u32,
    x: f64,
    y: f64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let object = handles::get_composition(handle)?;
            match member_id {
                PROP_VISUAL_SIZE => visual_of(&object)?.set_size(x as f32, y as f32),
                PROP_VISUAL_ANCHORPOINT => visual_of(&object)?.set_anchor_point(x as f32, y as f32),
                _ => return Err(fail(UNO_ERR_UNKNOWN_PROPERTY, "unknown composition member id")),
            }
            Ok(())
        };
        finish(run())
    })
}

/// Reads a 2D vector member (`x`, `y`) by stable composition member ID.
///
/// # Safety
/// `out_x` and `out_y` must be valid for one `f64` write each.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_composition_get_vec2(
    handle: u64,
    member_id: u32,
    out_x: *mut f64,
    out_y: *mut f64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_x.is_null() || out_y.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null vec2 output pointer"));
            }
            let object = handles::get_composition(handle)?;
            let [x, y] = match member_id {
                PROP_VISUAL_SIZE => visual_of(&object)?.size(),
                PROP_VISUAL_ANCHORPOINT => visual_of(&object)?.anchor_point(),
                _ => return Err(fail(UNO_ERR_UNKNOWN_PROPERTY, "unknown composition member id")),
            };
            // SAFETY: non-null checked above; the caller guarantees the pointers are valid
            // for one f64 write each.
            unsafe {
                *out_x = f64::from(x);
                *out_y = f64::from(y);
            }
            Ok(())
        };
        finish(run())
    })
}
