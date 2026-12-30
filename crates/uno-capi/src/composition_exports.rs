//! Composition C ABI exports (REND-01, D-13, D-22): compositor and visual creation, member
//! access, visual-tree children and gradient stops over the one handle table.
//!
//! Every export validates its arguments (null pointers, handles, thread), maps a wrong
//! handle variant or composition kind to `UNO_ERR_TYPE_MISMATCH` (T-03-17), calls the Rust
//! API in `uno-composition`, and runs inside [`guard`] so a panic becomes `UNO_ERR_PANIC`
//! instead of unwinding into C (T-03-18). Composition member dispatch lives here so
//! `uno-composition` does not depend on `uno-meta`.

use uno_base::Strong;
use uno_composition::{
    CompositionBrush, CompositionColorBrush, CompositionClip, CompositionError,
    CompositionGeometricClip, CompositionGeometry, CompositionGradientBrush,
    CompositionGradientExtendMode, CompositionLinearGradientBrush, CompositionMappingMode,
    CompositionObject, CompositionRadialGradientBrush, CompositionShape, CompositionSpriteShape,
    CompositionStrokeCap, CompositionStrokeLineJoin, Compositor, ContainerVisual, InsetClip,
    RectangleClip, SpriteVisual, Visual, VisualCollectionError,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, declaring_type, is_assignable_from};
use uno_meta::tables::{
    PROP_COMPOSITIONCLIP_ANCHORPOINT, PROP_COMPOSITIONCLIP_CENTERPOINT, PROP_COMPOSITIONCLIP_OFFSET,
    PROP_COMPOSITIONCLIP_ROTATIONANGLE, PROP_COMPOSITIONCLIP_ROTATIONANGLEINDEGREES,
    PROP_COMPOSITIONCLIP_SCALE, PROP_COMPOSITIONCOLORBRUSH_COLOR,
    PROP_COMPOSITIONELLIPSEGEOMETRY_CENTER, PROP_COMPOSITIONELLIPSEGEOMETRY_RADIUS,
    PROP_COMPOSITIONGEOMETRICCLIP_GEOMETRY, PROP_COMPOSITIONGEOMETRY_TRIMEND,
    PROP_COMPOSITIONGEOMETRY_TRIMOFFSET, PROP_COMPOSITIONGEOMETRY_TRIMSTART,
    PROP_COMPOSITIONGRADIENTBRUSH_CENTERPOINT, PROP_COMPOSITIONGRADIENTBRUSH_EXTENDMODE,
    PROP_COMPOSITIONGRADIENTBRUSH_MAPPINGMODE, PROP_COMPOSITIONGRADIENTBRUSH_OFFSET,
    PROP_COMPOSITIONGRADIENTBRUSH_ROTATIONANGLE,
    PROP_COMPOSITIONGRADIENTBRUSH_ROTATIONANGLEINDEGREES, PROP_COMPOSITIONGRADIENTBRUSH_SCALE,
    PROP_COMPOSITIONLINEARGRADIENTBRUSH_ENDPOINT, PROP_COMPOSITIONLINEARGRADIENTBRUSH_STARTPOINT,
    PROP_COMPOSITIONRADIALGRADIENTBRUSH_ELLIPSECENTER,
    PROP_COMPOSITIONRADIALGRADIENTBRUSH_ELLIPSERADIUS,
    PROP_COMPOSITIONRADIALGRADIENTBRUSH_GRADIENTORIGINOFFSET,
    PROP_COMPOSITIONRECTANGLEGEOMETRY_OFFSET, PROP_COMPOSITIONRECTANGLEGEOMETRY_SIZE,
    PROP_COMPOSITIONROUNDEDRECTANGLEGEOMETRY_CORNERRADIUS,
    PROP_COMPOSITIONROUNDEDRECTANGLEGEOMETRY_OFFSET,
    PROP_COMPOSITIONROUNDEDRECTANGLEGEOMETRY_SIZE, PROP_COMPOSITIONSHAPE_CENTERPOINT,
    PROP_COMPOSITIONSHAPE_OFFSET, PROP_COMPOSITIONSHAPE_ROTATIONANGLE,
    PROP_COMPOSITIONSHAPE_ROTATIONANGLEINDEGREES, PROP_COMPOSITIONSHAPE_SCALE,
    PROP_COMPOSITIONSPRITESHAPE_FILLBRUSH, PROP_COMPOSITIONSPRITESHAPE_GEOMETRY,
    PROP_COMPOSITIONSPRITESHAPE_STROKEBRUSH, PROP_COMPOSITIONSPRITESHAPE_STROKEDASHCAP,
    PROP_COMPOSITIONSPRITESHAPE_STROKEDASHOFFSET, PROP_COMPOSITIONSPRITESHAPE_STROKEENDCAP,
    PROP_COMPOSITIONSPRITESHAPE_STROKELINEJOIN, PROP_COMPOSITIONSPRITESHAPE_STROKEMITERLIMIT,
    PROP_COMPOSITIONSPRITESHAPE_STROKESTARTCAP, PROP_COMPOSITIONSPRITESHAPE_STROKETHICKNESS,
    PROP_INSETCLIP_BOTTOMINSET, PROP_INSETCLIP_LEFTINSET, PROP_INSETCLIP_RIGHTINSET,
    PROP_INSETCLIP_TOPINSET, PROP_RECTANGLECLIP_BOTTOM, PROP_RECTANGLECLIP_BOTTOMLEFTRADIUS,
    PROP_RECTANGLECLIP_BOTTOMRIGHTRADIUS, PROP_RECTANGLECLIP_LEFT, PROP_RECTANGLECLIP_RIGHT,
    PROP_RECTANGLECLIP_TOP, PROP_RECTANGLECLIP_TOPLEFTRADIUS, PROP_RECTANGLECLIP_TOPRIGHTRADIUS,
    PROP_SPRITEVISUAL_BRUSH, PROP_VISUAL_ANCHORPOINT, PROP_VISUAL_CENTERPOINT, PROP_VISUAL_CLIP,
    PROP_VISUAL_ISVISIBLE, PROP_VISUAL_OFFSET, PROP_VISUAL_OPACITY, PROP_VISUAL_ROTATIONANGLE,
    PROP_VISUAL_ROTATIONANGLEINDEGREES, PROP_VISUAL_SCALE, PROP_VISUAL_SIZE,
    TYPE_COMPOSITIONBRUSH, TYPE_COMPOSITIONCLIP, TYPE_COMPOSITIONCOLORBRUSH,
    TYPE_COMPOSITIONCOLORGRADIENTSTOP, TYPE_COMPOSITIONELLIPSEGEOMETRY,
    TYPE_COMPOSITIONGEOMETRICCLIP, TYPE_COMPOSITIONGEOMETRY, TYPE_COMPOSITIONGRADIENTBRUSH,
    TYPE_COMPOSITIONLINEARGRADIENTBRUSH, TYPE_COMPOSITIONOBJECT, TYPE_COMPOSITIONPATHGEOMETRY,
    TYPE_COMPOSITIONRADIALGRADIENTBRUSH, TYPE_COMPOSITIONRECTANGLEGEOMETRY,
    TYPE_COMPOSITIONROUNDEDRECTANGLEGEOMETRY, TYPE_COMPOSITIONSHAPE, TYPE_COMPOSITIONSPRITESHAPE,
    TYPE_COMPOSITOR, TYPE_CONTAINERVISUAL, TYPE_INSETCLIP, TYPE_RECTANGLECLIP, TYPE_SHAPEVISUAL,
    TYPE_SPRITEVISUAL, TYPE_UIELEMENT, TYPE_VISUAL, TYPE_VISUALCOLLECTION,
};

use crate::exports::{finish, guard, require_ui_thread};
use crate::handles::{self, HandleObject};
use crate::status::{
    UNO_ERR_INVALID_ARGUMENT, UNO_ERR_NOT_ACTIVATABLE, UNO_ERR_NULL_POINTER, UNO_ERR_TYPE_MISMATCH,
    UNO_ERR_UNKNOWN_PROPERTY, UNO_ERR_UNKNOWN_TYPE, fail,
};

fn type_mismatch(message: &str) -> i32 {
    fail(UNO_ERR_TYPE_MISMATCH, message)
}

fn unknown_member(member_id: u32) -> i32 {
    if declaring_type(PropertyIndex(member_id)).is_some() {
        fail(
            UNO_ERR_TYPE_MISMATCH,
            "composition member is not supported by this setter",
        )
    } else {
        fail(UNO_ERR_UNKNOWN_PROPERTY, "unknown composition member id")
    }
}

fn compositor_of(handle: u64) -> Result<Compositor, i32> {
    let object = handles::get_composition(handle)?;
    Compositor::try_from_object(&object).ok_or_else(|| type_mismatch("handle is not a compositor"))
}

fn visual_of(object: &Strong<CompositionObject>) -> Result<Visual, i32> {
    Visual::try_from_object(object).ok_or_else(|| type_mismatch("handle is not a visual"))
}

fn container_of(object: &Strong<CompositionObject>) -> Result<ContainerVisual, i32> {
    ContainerVisual::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a container visual"))
}

fn sprite_of(object: &Strong<CompositionObject>) -> Result<SpriteVisual, i32> {
    SpriteVisual::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a sprite visual"))
}

fn brush_of(object: &Strong<CompositionObject>) -> Result<CompositionBrush, i32> {
    CompositionBrush::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a composition brush"))
}

fn color_brush_of(object: &Strong<CompositionObject>) -> Result<CompositionColorBrush, i32> {
    CompositionColorBrush::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a composition color brush"))
}

fn gradient_brush_of(object: &Strong<CompositionObject>) -> Result<CompositionGradientBrush, i32> {
    CompositionGradientBrush::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a gradient brush"))
}

fn linear_gradient_of(
    object: &Strong<CompositionObject>,
) -> Result<CompositionLinearGradientBrush, i32> {
    CompositionLinearGradientBrush::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a linear gradient brush"))
}

fn radial_gradient_of(
    object: &Strong<CompositionObject>,
) -> Result<CompositionRadialGradientBrush, i32> {
    CompositionRadialGradientBrush::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a radial gradient brush"))
}

fn shape_of(object: &Strong<CompositionObject>) -> Result<CompositionShape, i32> {
    CompositionShape::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a composition shape"))
}

fn sprite_shape_of(object: &Strong<CompositionObject>) -> Result<CompositionSpriteShape, i32> {
    CompositionSpriteShape::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a sprite shape"))
}

fn geometry_of(object: &Strong<CompositionObject>) -> Result<CompositionGeometry, i32> {
    CompositionGeometry::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a composition geometry"))
}

fn clip_of(object: &Strong<CompositionObject>) -> Result<CompositionClip, i32> {
    CompositionClip::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a composition clip"))
}

fn inset_clip_of(object: &Strong<CompositionObject>) -> Result<InsetClip, i32> {
    InsetClip::try_from_object(object).ok_or_else(|| type_mismatch("handle is not an inset clip"))
}

fn rectangle_clip_of(object: &Strong<CompositionObject>) -> Result<RectangleClip, i32> {
    RectangleClip::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a rectangle clip"))
}

fn geometric_clip_of(object: &Strong<CompositionObject>) -> Result<CompositionGeometricClip, i32> {
    CompositionGeometricClip::try_from_object(object)
        .ok_or_else(|| type_mismatch("handle is not a geometric clip"))
}

fn map_composition_error(error: CompositionError) -> i32 {
    fail(UNO_ERR_INVALID_ARGUMENT, error.to_string())
}

fn map_insert_error(error: VisualCollectionError) -> i32 {
    fail(UNO_ERR_INVALID_ARGUMENT, error.to_string())
}

fn composition_type_name(type_id: u32) -> Option<&'static str> {
    match type_id {
        TYPE_COMPOSITIONOBJECT => Some("CompositionObject"),
        TYPE_COMPOSITOR => Some("Compositor"),
        TYPE_VISUAL => Some("Visual"),
        TYPE_CONTAINERVISUAL => Some("ContainerVisual"),
        TYPE_SPRITEVISUAL => Some("SpriteVisual"),
        TYPE_SHAPEVISUAL => Some("ShapeVisual"),
        TYPE_VISUALCOLLECTION => Some("VisualCollection"),
        TYPE_COMPOSITIONBRUSH => Some("CompositionBrush"),
        TYPE_COMPOSITIONCOLORBRUSH => Some("CompositionColorBrush"),
        TYPE_COMPOSITIONGRADIENTBRUSH => Some("CompositionGradientBrush"),
        TYPE_COMPOSITIONLINEARGRADIENTBRUSH => Some("CompositionLinearGradientBrush"),
        TYPE_COMPOSITIONRADIALGRADIENTBRUSH => Some("CompositionRadialGradientBrush"),
        TYPE_COMPOSITIONCOLORGRADIENTSTOP => Some("CompositionColorGradientStop"),
        TYPE_COMPOSITIONSHAPE => Some("CompositionShape"),
        TYPE_COMPOSITIONSPRITESHAPE => Some("CompositionSpriteShape"),
        TYPE_COMPOSITIONGEOMETRY => Some("CompositionGeometry"),
        TYPE_COMPOSITIONPATHGEOMETRY => Some("CompositionPathGeometry"),
        TYPE_COMPOSITIONRECTANGLEGEOMETRY => Some("CompositionRectangleGeometry"),
        TYPE_COMPOSITIONELLIPSEGEOMETRY => Some("CompositionEllipseGeometry"),
        TYPE_COMPOSITIONROUNDEDRECTANGLEGEOMETRY => Some("CompositionRoundedRectangleGeometry"),
        TYPE_COMPOSITIONCLIP => Some("CompositionClip"),
        TYPE_INSETCLIP => Some("InsetClip"),
        TYPE_RECTANGLECLIP => Some("RectangleClip"),
        TYPE_COMPOSITIONGEOMETRICCLIP => Some("CompositionGeometricClip"),
        _ => None,
    }
}

fn stroke_cap_from_i64(value: i64) -> Result<CompositionStrokeCap, i32> {
    match value {
        0 => Ok(CompositionStrokeCap::Flat),
        1 => Ok(CompositionStrokeCap::Square),
        2 => Ok(CompositionStrokeCap::Round),
        3 => Ok(CompositionStrokeCap::Triangle),
        _ => Err(fail(
            UNO_ERR_INVALID_ARGUMENT,
            "unknown CompositionStrokeCap value",
        )),
    }
}

fn stroke_cap_to_i64(cap: CompositionStrokeCap) -> i64 {
    match cap {
        CompositionStrokeCap::Flat => 0,
        CompositionStrokeCap::Square => 1,
        CompositionStrokeCap::Round => 2,
        CompositionStrokeCap::Triangle => 3,
    }
}

fn stroke_join_from_i64(value: i64) -> Result<CompositionStrokeLineJoin, i32> {
    match value {
        0 => Ok(CompositionStrokeLineJoin::Miter),
        1 => Ok(CompositionStrokeLineJoin::Bevel),
        2 => Ok(CompositionStrokeLineJoin::Round),
        3 => Ok(CompositionStrokeLineJoin::MiterOrBevel),
        _ => Err(fail(
            UNO_ERR_INVALID_ARGUMENT,
            "unknown CompositionStrokeLineJoin value",
        )),
    }
}

fn stroke_join_to_i64(join: CompositionStrokeLineJoin) -> i64 {
    match join {
        CompositionStrokeLineJoin::Miter => 0,
        CompositionStrokeLineJoin::Bevel => 1,
        CompositionStrokeLineJoin::Round => 2,
        CompositionStrokeLineJoin::MiterOrBevel => 3,
    }
}

fn mapping_mode_from_i64(value: i64) -> Result<CompositionMappingMode, i32> {
    match value {
        0 => Ok(CompositionMappingMode::Absolute),
        1 => Ok(CompositionMappingMode::Relative),
        _ => Err(fail(
            UNO_ERR_INVALID_ARGUMENT,
            "unknown CompositionMappingMode value",
        )),
    }
}

fn mapping_mode_to_i64(mode: CompositionMappingMode) -> i64 {
    match mode {
        CompositionMappingMode::Absolute => 0,
        CompositionMappingMode::Relative => 1,
    }
}

fn extend_mode_from_i64(value: i64) -> Result<CompositionGradientExtendMode, i32> {
    match value {
        0 => Ok(CompositionGradientExtendMode::Clamp),
        1 => Ok(CompositionGradientExtendMode::Wrap),
        2 => Ok(CompositionGradientExtendMode::Mirror),
        _ => Err(fail(
            UNO_ERR_INVALID_ARGUMENT,
            "unknown CompositionGradientExtendMode value",
        )),
    }
}

fn extend_mode_to_i64(mode: CompositionGradientExtendMode) -> i64 {
    match mode {
        CompositionGradientExtendMode::Clamp => 0,
        CompositionGradientExtendMode::Wrap => 1,
        CompositionGradientExtendMode::Mirror => 2,
    }
}

fn set_f64_member(
    object: &Strong<CompositionObject>,
    member_id: u32,
    value: f64,
) -> Result<(), i32> {
    let value = value as f32;
    match member_id {
        // Visual
        PROP_VISUAL_OPACITY => visual_of(object)?.set_opacity(value),
        PROP_VISUAL_ROTATIONANGLE => visual_of(object)?.set_rotation_angle(value),
        PROP_VISUAL_ROTATIONANGLEINDEGREES => {
            visual_of(object)?.set_rotation_angle_in_degrees(value);
        }
        // CompositionGradientBrush
        PROP_COMPOSITIONGRADIENTBRUSH_ROTATIONANGLE => {
            gradient_brush_of(object)?.set_rotation_angle(value);
        }
        PROP_COMPOSITIONGRADIENTBRUSH_ROTATIONANGLEINDEGREES => {
            gradient_brush_of(object)?.set_rotation_angle_in_degrees(value);
        }
        // CompositionShape
        PROP_COMPOSITIONSHAPE_ROTATIONANGLE => shape_of(object)?.set_rotation_angle(value),
        PROP_COMPOSITIONSHAPE_ROTATIONANGLEINDEGREES => {
            shape_of(object)?.set_rotation_angle_in_degrees(value);
        }
        // CompositionClip
        PROP_COMPOSITIONCLIP_ROTATIONANGLE => clip_of(object)?.set_rotation_angle(value),
        PROP_COMPOSITIONCLIP_ROTATIONANGLEINDEGREES => {
            clip_of(object)?.set_rotation_angle_in_degrees(value);
        }
        // CompositionSpriteShape
        PROP_COMPOSITIONSPRITESHAPE_STROKETHICKNESS => {
            sprite_shape_of(object)?.set_stroke_thickness(value);
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKEMITERLIMIT => {
            sprite_shape_of(object)?.set_stroke_miter_limit(value);
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKEDASHOFFSET => {
            sprite_shape_of(object)?.set_stroke_dash_offset(value);
        }
        // CompositionGeometry
        PROP_COMPOSITIONGEOMETRY_TRIMSTART => {
            geometry_of(object)?
                .set_trim_start(value)
                .map_err(map_composition_error)?;
        }
        PROP_COMPOSITIONGEOMETRY_TRIMOFFSET => geometry_of(object)?.set_trim_offset(value),
        PROP_COMPOSITIONGEOMETRY_TRIMEND => {
            geometry_of(object)?
                .set_trim_end(value)
                .map_err(map_composition_error)?;
        }
        // InsetClip
        PROP_INSETCLIP_LEFTINSET => inset_clip_of(object)?.set_left_inset(value),
        PROP_INSETCLIP_TOPINSET => inset_clip_of(object)?.set_top_inset(value),
        PROP_INSETCLIP_RIGHTINSET => inset_clip_of(object)?.set_right_inset(value),
        PROP_INSETCLIP_BOTTOMINSET => inset_clip_of(object)?.set_bottom_inset(value),
        // RectangleClip
        PROP_RECTANGLECLIP_LEFT => rectangle_clip_of(object)?.set_left(value),
        PROP_RECTANGLECLIP_TOP => rectangle_clip_of(object)?.set_top(value),
        PROP_RECTANGLECLIP_RIGHT => rectangle_clip_of(object)?.set_right(value),
        PROP_RECTANGLECLIP_BOTTOM => rectangle_clip_of(object)?.set_bottom(value),
        _ => return Err(unknown_member(member_id)),
    }
    Ok(())
}

fn get_f64_member(object: &Strong<CompositionObject>, member_id: u32) -> Result<f64, i32> {
    let value = match member_id {
        PROP_VISUAL_OPACITY => f64::from(visual_of(object)?.opacity()),
        PROP_VISUAL_ROTATIONANGLE => f64::from(visual_of(object)?.rotation_angle()),
        PROP_VISUAL_ROTATIONANGLEINDEGREES => {
            f64::from(visual_of(object)?.rotation_angle().to_degrees())
        }
        PROP_COMPOSITIONGRADIENTBRUSH_ROTATIONANGLE => {
            f64::from(gradient_brush_of(object)?.rotation_angle())
        }
        PROP_COMPOSITIONGRADIENTBRUSH_ROTATIONANGLEINDEGREES => {
            f64::from(gradient_brush_of(object)?.rotation_angle().to_degrees())
        }
        PROP_COMPOSITIONSHAPE_ROTATIONANGLE => f64::from(shape_of(object)?.rotation_angle()),
        PROP_COMPOSITIONSHAPE_ROTATIONANGLEINDEGREES => {
            f64::from(shape_of(object)?.rotation_angle().to_degrees())
        }
        PROP_COMPOSITIONCLIP_ROTATIONANGLE => f64::from(clip_of(object)?.rotation_angle()),
        PROP_COMPOSITIONCLIP_ROTATIONANGLEINDEGREES => {
            f64::from(clip_of(object)?.rotation_angle().to_degrees())
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKETHICKNESS => {
            f64::from(sprite_shape_of(object)?.stroke_thickness())
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKEMITERLIMIT => {
            f64::from(sprite_shape_of(object)?.stroke_miter_limit())
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKEDASHOFFSET => {
            f64::from(sprite_shape_of(object)?.stroke_dash_offset())
        }
        PROP_COMPOSITIONGEOMETRY_TRIMSTART => f64::from(geometry_of(object)?.trim_start()),
        PROP_COMPOSITIONGEOMETRY_TRIMOFFSET => f64::from(geometry_of(object)?.trim_offset()),
        PROP_COMPOSITIONGEOMETRY_TRIMEND => f64::from(geometry_of(object)?.trim_end()),
        PROP_INSETCLIP_LEFTINSET => f64::from(inset_clip_of(object)?.left_inset()),
        PROP_INSETCLIP_TOPINSET => f64::from(inset_clip_of(object)?.top_inset()),
        PROP_INSETCLIP_RIGHTINSET => f64::from(inset_clip_of(object)?.right_inset()),
        PROP_INSETCLIP_BOTTOMINSET => f64::from(inset_clip_of(object)?.bottom_inset()),
        PROP_RECTANGLECLIP_LEFT => f64::from(rectangle_clip_of(object)?.left()),
        PROP_RECTANGLECLIP_TOP => f64::from(rectangle_clip_of(object)?.top()),
        PROP_RECTANGLECLIP_RIGHT => f64::from(rectangle_clip_of(object)?.right()),
        PROP_RECTANGLECLIP_BOTTOM => f64::from(rectangle_clip_of(object)?.bottom()),
        _ => return Err(unknown_member(member_id)),
    };
    Ok(value)
}

fn set_vec2_member(
    object: &Strong<CompositionObject>,
    member_id: u32,
    x: f32,
    y: f32,
) -> Result<(), i32> {
    match member_id {
        // Visual
        PROP_VISUAL_SIZE => visual_of(object)?.set_size(x, y),
        PROP_VISUAL_ANCHORPOINT => visual_of(object)?.set_anchor_point(x, y),
        // CompositionGradientBrush
        PROP_COMPOSITIONGRADIENTBRUSH_SCALE => gradient_brush_of(object)?.set_scale(x, y),
        PROP_COMPOSITIONGRADIENTBRUSH_OFFSET => gradient_brush_of(object)?.set_offset(x, y),
        PROP_COMPOSITIONGRADIENTBRUSH_CENTERPOINT => gradient_brush_of(object)?.set_center_point(x, y),
        // CompositionLinearGradientBrush
        PROP_COMPOSITIONLINEARGRADIENTBRUSH_STARTPOINT => {
            linear_gradient_of(object)?.set_start_point(x, y);
        }
        PROP_COMPOSITIONLINEARGRADIENTBRUSH_ENDPOINT => {
            linear_gradient_of(object)?.set_end_point(x, y);
        }
        // CompositionRadialGradientBrush
        PROP_COMPOSITIONRADIALGRADIENTBRUSH_GRADIENTORIGINOFFSET => {
            radial_gradient_of(object)?.set_gradient_origin_offset(x, y);
        }
        PROP_COMPOSITIONRADIALGRADIENTBRUSH_ELLIPSERADIUS => {
            radial_gradient_of(object)?.set_ellipse_radius(x, y);
        }
        PROP_COMPOSITIONRADIALGRADIENTBRUSH_ELLIPSECENTER => {
            radial_gradient_of(object)?.set_ellipse_center(x, y);
        }
        // CompositionShape
        PROP_COMPOSITIONSHAPE_SCALE => shape_of(object)?.set_scale(x, y),
        PROP_COMPOSITIONSHAPE_OFFSET => shape_of(object)?.set_offset(x, y),
        PROP_COMPOSITIONSHAPE_CENTERPOINT => shape_of(object)?.set_center_point(x, y),
        // CompositionClip
        PROP_COMPOSITIONCLIP_SCALE => clip_of(object)?.set_scale(x, y),
        PROP_COMPOSITIONCLIP_OFFSET => clip_of(object)?.set_offset(x, y),
        PROP_COMPOSITIONCLIP_CENTERPOINT => clip_of(object)?.set_center_point(x, y),
        PROP_COMPOSITIONCLIP_ANCHORPOINT => clip_of(object)?.set_anchor_point(x, y),
        // RectangleClip
        PROP_RECTANGLECLIP_TOPLEFTRADIUS => rectangle_clip_of(object)?.set_top_left_radius(x, y),
        PROP_RECTANGLECLIP_TOPRIGHTRADIUS => rectangle_clip_of(object)?.set_top_right_radius(x, y),
        PROP_RECTANGLECLIP_BOTTOMRIGHTRADIUS => {
            rectangle_clip_of(object)?.set_bottom_right_radius(x, y);
        }
        PROP_RECTANGLECLIP_BOTTOMLEFTRADIUS => {
            rectangle_clip_of(object)?.set_bottom_left_radius(x, y);
        }
        // Geometry subtypes
        PROP_COMPOSITIONELLIPSEGEOMETRY_CENTER => {
            let geometry = uno_composition::CompositionEllipseGeometry::try_from_object(object)
                .ok_or_else(|| type_mismatch("handle is not an ellipse geometry"))?;
            geometry.set_center(x, y);
        }
        PROP_COMPOSITIONELLIPSEGEOMETRY_RADIUS => {
            let geometry = uno_composition::CompositionEllipseGeometry::try_from_object(object)
                .ok_or_else(|| type_mismatch("handle is not an ellipse geometry"))?;
            geometry.set_radius(x, y);
        }
        PROP_COMPOSITIONRECTANGLEGEOMETRY_OFFSET => {
            let geometry = uno_composition::CompositionRectangleGeometry::try_from_object(object)
                .ok_or_else(|| type_mismatch("handle is not a rectangle geometry"))?;
            geometry.set_offset(x, y);
        }
        PROP_COMPOSITIONRECTANGLEGEOMETRY_SIZE => {
            let geometry = uno_composition::CompositionRectangleGeometry::try_from_object(object)
                .ok_or_else(|| type_mismatch("handle is not a rectangle geometry"))?;
            geometry.set_size(x, y);
        }
        PROP_COMPOSITIONROUNDEDRECTANGLEGEOMETRY_CORNERRADIUS => {
            let geometry =
                uno_composition::CompositionRoundedRectangleGeometry::try_from_object(object)
                    .ok_or_else(|| type_mismatch("handle is not a rounded rectangle geometry"))?;
            geometry.set_corner_radius(x, y);
        }
        PROP_COMPOSITIONROUNDEDRECTANGLEGEOMETRY_OFFSET => {
            let geometry =
                uno_composition::CompositionRoundedRectangleGeometry::try_from_object(object)
                    .ok_or_else(|| type_mismatch("handle is not a rounded rectangle geometry"))?;
            geometry.set_offset(x, y);
        }
        PROP_COMPOSITIONROUNDEDRECTANGLEGEOMETRY_SIZE => {
            let geometry =
                uno_composition::CompositionRoundedRectangleGeometry::try_from_object(object)
                    .ok_or_else(|| type_mismatch("handle is not a rounded rectangle geometry"))?;
            geometry.set_size(x, y);
        }
        _ => return Err(unknown_member(member_id)),
    }
    Ok(())
}

fn get_vec2_member(object: &Strong<CompositionObject>, member_id: u32) -> Result<[f32; 2], i32> {
    let value = match member_id {
        PROP_VISUAL_SIZE => visual_of(object)?.size(),
        PROP_VISUAL_ANCHORPOINT => visual_of(object)?.anchor_point(),
        PROP_COMPOSITIONGRADIENTBRUSH_SCALE => gradient_brush_of(object)?.scale(),
        PROP_COMPOSITIONGRADIENTBRUSH_OFFSET => gradient_brush_of(object)?.offset(),
        PROP_COMPOSITIONGRADIENTBRUSH_CENTERPOINT => gradient_brush_of(object)?.center_point(),
        PROP_COMPOSITIONLINEARGRADIENTBRUSH_STARTPOINT => linear_gradient_of(object)?.start_point(),
        PROP_COMPOSITIONLINEARGRADIENTBRUSH_ENDPOINT => linear_gradient_of(object)?.end_point(),
        PROP_COMPOSITIONRADIALGRADIENTBRUSH_GRADIENTORIGINOFFSET => {
            radial_gradient_of(object)?.gradient_origin_offset()
        }
        PROP_COMPOSITIONRADIALGRADIENTBRUSH_ELLIPSERADIUS => {
            radial_gradient_of(object)?.ellipse_radius()
        }
        PROP_COMPOSITIONRADIALGRADIENTBRUSH_ELLIPSECENTER => {
            radial_gradient_of(object)?.ellipse_center()
        }
        PROP_COMPOSITIONSHAPE_SCALE => shape_of(object)?.scale(),
        PROP_COMPOSITIONSHAPE_OFFSET => shape_of(object)?.offset(),
        PROP_COMPOSITIONSHAPE_CENTERPOINT => shape_of(object)?.center_point(),
        PROP_COMPOSITIONCLIP_SCALE => clip_of(object)?.scale(),
        PROP_COMPOSITIONCLIP_OFFSET => clip_of(object)?.offset(),
        PROP_COMPOSITIONCLIP_CENTERPOINT => clip_of(object)?.center_point(),
        PROP_COMPOSITIONCLIP_ANCHORPOINT => clip_of(object)?.anchor_point(),
        PROP_RECTANGLECLIP_TOPLEFTRADIUS => rectangle_clip_of(object)?.top_left_radius(),
        PROP_RECTANGLECLIP_TOPRIGHTRADIUS => rectangle_clip_of(object)?.top_right_radius(),
        PROP_RECTANGLECLIP_BOTTOMRIGHTRADIUS => rectangle_clip_of(object)?.bottom_right_radius(),
        PROP_RECTANGLECLIP_BOTTOMLEFTRADIUS => rectangle_clip_of(object)?.bottom_left_radius(),
        PROP_COMPOSITIONELLIPSEGEOMETRY_CENTER => {
            uno_composition::CompositionEllipseGeometry::try_from_object(object)
                .ok_or_else(|| type_mismatch("handle is not an ellipse geometry"))?
                .center()
        }
        PROP_COMPOSITIONELLIPSEGEOMETRY_RADIUS => {
            uno_composition::CompositionEllipseGeometry::try_from_object(object)
                .ok_or_else(|| type_mismatch("handle is not an ellipse geometry"))?
                .radius()
        }
        PROP_COMPOSITIONRECTANGLEGEOMETRY_OFFSET => {
            uno_composition::CompositionRectangleGeometry::try_from_object(object)
                .ok_or_else(|| type_mismatch("handle is not a rectangle geometry"))?
                .offset()
        }
        PROP_COMPOSITIONRECTANGLEGEOMETRY_SIZE => {
            uno_composition::CompositionRectangleGeometry::try_from_object(object)
                .ok_or_else(|| type_mismatch("handle is not a rectangle geometry"))?
                .size()
        }
        PROP_COMPOSITIONROUNDEDRECTANGLEGEOMETRY_CORNERRADIUS => {
            uno_composition::CompositionRoundedRectangleGeometry::try_from_object(object)
                .ok_or_else(|| type_mismatch("handle is not a rounded rectangle geometry"))?
                .corner_radius()
        }
        PROP_COMPOSITIONROUNDEDRECTANGLEGEOMETRY_OFFSET => {
            uno_composition::CompositionRoundedRectangleGeometry::try_from_object(object)
                .ok_or_else(|| type_mismatch("handle is not a rounded rectangle geometry"))?
                .offset()
        }
        PROP_COMPOSITIONROUNDEDRECTANGLEGEOMETRY_SIZE => {
            uno_composition::CompositionRoundedRectangleGeometry::try_from_object(object)
                .ok_or_else(|| type_mismatch("handle is not a rounded rectangle geometry"))?
                .size()
        }
        _ => return Err(unknown_member(member_id)),
    };
    Ok(value)
}

fn set_vec3_member(
    object: &Strong<CompositionObject>,
    member_id: u32,
    x: f32,
    y: f32,
    z: f32,
) -> Result<(), i32> {
    match member_id {
        PROP_VISUAL_OFFSET => visual_of(object)?.set_offset(x, y, z),
        PROP_VISUAL_CENTERPOINT => visual_of(object)?.set_center_point(x, y, z),
        PROP_VISUAL_SCALE => visual_of(object)?.set_scale(x, y, z),
        _ => return Err(unknown_member(member_id)),
    }
    Ok(())
}

fn get_vec3_member(
    object: &Strong<CompositionObject>,
    member_id: u32,
) -> Result<[f32; 3], i32> {
    let value = match member_id {
        PROP_VISUAL_OFFSET => visual_of(object)?.offset(),
        PROP_VISUAL_CENTERPOINT => visual_of(object)?.center_point(),
        PROP_VISUAL_SCALE => visual_of(object)?.scale(),
        _ => return Err(unknown_member(member_id)),
    };
    Ok(value)
}

fn set_bool_member(
    object: &Strong<CompositionObject>,
    member_id: u32,
    value: bool,
) -> Result<(), i32> {
    match member_id {
        PROP_VISUAL_ISVISIBLE => visual_of(object)?.set_is_visible(value),
        _ => return Err(unknown_member(member_id)),
    }
    Ok(())
}

fn get_bool_member(object: &Strong<CompositionObject>, member_id: u32) -> Result<bool, i32> {
    let value = match member_id {
        PROP_VISUAL_ISVISIBLE => visual_of(object)?.is_visible(),
        _ => return Err(unknown_member(member_id)),
    };
    Ok(value)
}

fn set_color_member(
    object: &Strong<CompositionObject>,
    member_id: u32,
    argb: u32,
) -> Result<(), i32> {
    match member_id {
        PROP_COMPOSITIONCOLORBRUSH_COLOR => color_brush_of(object)?.set_color(argb),
        _ => return Err(unknown_member(member_id)),
    }
    Ok(())
}

fn get_color_member(object: &Strong<CompositionObject>, member_id: u32) -> Result<u32, i32> {
    let value = match member_id {
        PROP_COMPOSITIONCOLORBRUSH_COLOR => color_brush_of(object)?.color(),
        _ => return Err(unknown_member(member_id)),
    };
    Ok(value)
}

fn set_object_member(
    object: &Strong<CompositionObject>,
    member_id: u32,
    value: Option<&Strong<CompositionObject>>,
) -> Result<(), i32> {
    match member_id {
        PROP_SPRITEVISUAL_BRUSH => {
            let sprite = sprite_of(object)?;
            let brush = value.map(brush_of).transpose()?;
            sprite.set_brush(brush.as_ref());
        }
        PROP_VISUAL_CLIP => {
            let visual = visual_of(object)?;
            let clip = value.map(clip_of).transpose()?;
            visual.set_clip(clip.as_ref());
        }
        PROP_COMPOSITIONSPRITESHAPE_GEOMETRY => {
            let shape = sprite_shape_of(object)?;
            let geometry = value.map(geometry_of).transpose()?;
            shape.set_geometry(geometry.as_ref());
        }
        PROP_COMPOSITIONSPRITESHAPE_FILLBRUSH => {
            let shape = sprite_shape_of(object)?;
            let brush = value.map(brush_of).transpose()?;
            shape.set_fill_brush(brush.as_ref());
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKEBRUSH => {
            let shape = sprite_shape_of(object)?;
            let brush = value.map(brush_of).transpose()?;
            shape.set_stroke_brush(brush.as_ref());
        }
        PROP_COMPOSITIONGEOMETRICCLIP_GEOMETRY => {
            let clip = geometric_clip_of(object)?;
            let geometry = value.map(geometry_of).transpose()?;
            clip.set_geometry(geometry.as_ref());
        }
        _ => return Err(unknown_member(member_id)),
    }
    Ok(())
}

fn get_object_member(
    object: &Strong<CompositionObject>,
    member_id: u32,
) -> Result<Option<Strong<CompositionObject>>, i32> {
    let value = match member_id {
        PROP_SPRITEVISUAL_BRUSH => sprite_of(object)?.brush().map(|b| b.composition_object()),
        PROP_VISUAL_CLIP => visual_of(object)?.clip().map(|c| c.composition_object()),
        PROP_COMPOSITIONSPRITESHAPE_GEOMETRY => {
            sprite_shape_of(object)?.geometry().map(|g| g.composition_object())
        }
        PROP_COMPOSITIONSPRITESHAPE_FILLBRUSH => sprite_shape_of(object)?
            .fill_brush()
            .map(|b| b.composition_object()),
        PROP_COMPOSITIONSPRITESHAPE_STROKEBRUSH => sprite_shape_of(object)?
            .stroke_brush()
            .map(|b| b.composition_object()),
        PROP_COMPOSITIONGEOMETRICCLIP_GEOMETRY => geometric_clip_of(object)?
            .geometry()
            .map(|g| g.composition_object()),
        _ => return Err(unknown_member(member_id)),
    };
    Ok(value)
}

fn set_enum_member(
    object: &Strong<CompositionObject>,
    member_id: u32,
    value: i64,
) -> Result<(), i32> {
    match member_id {
        PROP_COMPOSITIONGRADIENTBRUSH_MAPPINGMODE => {
            gradient_brush_of(object)?.set_mapping_mode(mapping_mode_from_i64(value)?);
        }
        PROP_COMPOSITIONGRADIENTBRUSH_EXTENDMODE => {
            gradient_brush_of(object)?.set_extend_mode(extend_mode_from_i64(value)?);
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKESTARTCAP => {
            sprite_shape_of(object)?.set_stroke_start_cap(stroke_cap_from_i64(value)?);
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKEENDCAP => {
            sprite_shape_of(object)?.set_stroke_end_cap(stroke_cap_from_i64(value)?);
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKEDASHCAP => {
            sprite_shape_of(object)?.set_stroke_dash_cap(stroke_cap_from_i64(value)?);
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKELINEJOIN => {
            sprite_shape_of(object)?.set_stroke_line_join(stroke_join_from_i64(value)?);
        }
        _ => return Err(unknown_member(member_id)),
    }
    Ok(())
}

fn get_enum_member(object: &Strong<CompositionObject>, member_id: u32) -> Result<i64, i32> {
    let value = match member_id {
        PROP_COMPOSITIONGRADIENTBRUSH_MAPPINGMODE => {
            mapping_mode_to_i64(gradient_brush_of(object)?.mapping_mode())
        }
        PROP_COMPOSITIONGRADIENTBRUSH_EXTENDMODE => {
            extend_mode_to_i64(gradient_brush_of(object)?.extend_mode())
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKESTARTCAP => {
            stroke_cap_to_i64(sprite_shape_of(object)?.stroke_start_cap())
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKEENDCAP => {
            stroke_cap_to_i64(sprite_shape_of(object)?.stroke_end_cap())
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKEDASHCAP => {
            stroke_cap_to_i64(sprite_shape_of(object)?.stroke_dash_cap())
        }
        PROP_COMPOSITIONSPRITESHAPE_STROKELINEJOIN => {
            stroke_join_to_i64(sprite_shape_of(object)?.stroke_line_join())
        }
        _ => return Err(unknown_member(member_id)),
    };
    Ok(value)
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
                TYPE_SHAPEVISUAL => compositor
                    .create_shape_visual()
                    .as_visual()
                    .composition_object(),
                TYPE_COMPOSITIONCOLORBRUSH => compositor
                    .create_color_brush()
                    .as_brush()
                    .composition_object(),
                TYPE_COMPOSITIONLINEARGRADIENTBRUSH => compositor
                    .create_linear_gradient_brush()
                    .as_gradient()
                    .composition_object(),
                TYPE_COMPOSITIONRADIALGRADIENTBRUSH => compositor
                    .create_radial_gradient_brush()
                    .as_gradient()
                    .composition_object(),
                TYPE_COMPOSITIONBRUSH => uno_composition::compositor::create_base_brush()
                    .composition_object(),
                TYPE_COMPOSITIONSPRITESHAPE => compositor
                    .create_sprite_shape()
                    .as_shape()
                    .composition_object(),
                TYPE_COMPOSITIONPATHGEOMETRY => compositor
                    .create_path_geometry()
                    .as_geometry()
                    .composition_object(),
                TYPE_COMPOSITIONRECTANGLEGEOMETRY => compositor
                    .create_rectangle_geometry()
                    .as_geometry()
                    .composition_object(),
                TYPE_COMPOSITIONELLIPSEGEOMETRY => compositor
                    .create_ellipse_geometry()
                    .as_geometry()
                    .composition_object(),
                TYPE_COMPOSITIONROUNDEDRECTANGLEGEOMETRY => compositor
                    .create_rounded_rectangle_geometry()
                    .as_geometry()
                    .composition_object(),
                TYPE_INSETCLIP => compositor
                    .create_inset_clip()
                    .as_clip()
                    .composition_object(),
                TYPE_RECTANGLECLIP => compositor
                    .create_rectangle_clip()
                    .as_clip()
                    .composition_object(),
                TYPE_COMPOSITIONGEOMETRICCLIP => compositor
                    .create_geometric_clip()
                    .as_clip()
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

/// Sets an `f64` member by stable composition member ID.
#[unsafe(no_mangle)]
pub extern "C" fn uno_composition_set_f64(handle: u64, member_id: u32, value: f64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let object = handles::get_composition(handle)?;
            set_f64_member(&object, member_id, value)
        };
        finish(run())
    })
}

/// Reads an `f64` member by stable composition member ID.
///
/// # Safety
/// `out_value` must be valid for one `f64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_composition_get_f64(
    handle: u64,
    member_id: u32,
    out_value: *mut f64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_value.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_value"));
            }
            let object = handles::get_composition(handle)?;
            let value = get_f64_member(&object, member_id)?;
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one f64 write.
            unsafe { *out_value = value };
            Ok(())
        };
        finish(run())
    })
}

/// Sets a 2D vector member (`x`, `y`) by stable composition member ID.
#[unsafe(no_mangle)]
pub extern "C" fn uno_composition_set_vec2(handle: u64, member_id: u32, x: f64, y: f64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let object = handles::get_composition(handle)?;
            set_vec2_member(&object, member_id, x as f32, y as f32)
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
            let [x, y] = get_vec2_member(&object, member_id)?;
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

/// Sets a 3D vector member (`x`, `y`, `z`) by stable composition member ID.
#[unsafe(no_mangle)]
pub extern "C" fn uno_composition_set_vec3(
    handle: u64,
    member_id: u32,
    x: f64,
    y: f64,
    z: f64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let object = handles::get_composition(handle)?;
            set_vec3_member(&object, member_id, x as f32, y as f32, z as f32)
        };
        finish(run())
    })
}

/// Reads a 3D vector member (`x`, `y`, `z`) by stable composition member ID.
///
/// # Safety
/// `out_x`, `out_y` and `out_z` must be valid for one `f64` write each.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_composition_get_vec3(
    handle: u64,
    member_id: u32,
    out_x: *mut f64,
    out_y: *mut f64,
    out_z: *mut f64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_x.is_null() || out_y.is_null() || out_z.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null vec3 output pointer"));
            }
            let object = handles::get_composition(handle)?;
            let [x, y, z] = get_vec3_member(&object, member_id)?;
            // SAFETY: non-null checked above; the caller guarantees the pointers are valid
            // for one f64 write each.
            unsafe {
                *out_x = f64::from(x);
                *out_y = f64::from(y);
                *out_z = f64::from(z);
            }
            Ok(())
        };
        finish(run())
    })
}

/// Sets a `bool` member by stable composition member ID.
#[unsafe(no_mangle)]
pub extern "C" fn uno_composition_set_bool(handle: u64, member_id: u32, value: bool) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let object = handles::get_composition(handle)?;
            set_bool_member(&object, member_id, value)
        };
        finish(run())
    })
}

/// Reads a `bool` member by stable composition member ID.
///
/// # Safety
/// `out_value` must be valid for one `bool` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_composition_get_bool(
    handle: u64,
    member_id: u32,
    out_value: *mut bool,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_value.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_value"));
            }
            let object = handles::get_composition(handle)?;
            let value = get_bool_member(&object, member_id)?;
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one bool write.
            unsafe { *out_value = value };
            Ok(())
        };
        finish(run())
    })
}

/// Sets a color member (`0xAARRGGBB`) by stable composition member ID.
#[unsafe(no_mangle)]
pub extern "C" fn uno_composition_set_color(handle: u64, member_id: u32, argb: u32) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let object = handles::get_composition(handle)?;
            set_color_member(&object, member_id, argb)
        };
        finish(run())
    })
}

/// Reads a color member (`0xAARRGGBB`) by stable composition member ID.
///
/// # Safety
/// `out_argb` must be valid for one `u32` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_composition_get_color(
    handle: u64,
    member_id: u32,
    out_argb: *mut u32,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_argb.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_argb"));
            }
            let object = handles::get_composition(handle)?;
            let value = get_color_member(&object, member_id)?;
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u32 write.
            unsafe { *out_argb = value };
            Ok(())
        };
        finish(run())
    })
}

/// Sets an object member to the composition object named by `value_handle`; handle 0 clears
/// the member.
#[unsafe(no_mangle)]
pub extern "C" fn uno_composition_set_object(handle: u64, member_id: u32, value_handle: u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let object = handles::get_composition(handle)?;
            let value = if value_handle == 0 {
                None
            } else {
                Some(handles::get_composition(value_handle)?)
            };
            set_object_member(&object, member_id, value.as_ref())
        };
        finish(run())
    })
}

/// Gets an object member and mints a new handle owning one strong reference to it (release
/// it with `uno_release`). A cleared member writes 0.
///
/// # Safety
/// `out_handle` must be valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_composition_get_object(
    handle: u64,
    member_id: u32,
    out_handle: *mut u64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_handle.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_handle"));
            }
            let object = handles::get_composition(handle)?;
            let value = get_object_member(&object, member_id)?;
            let minted = match value {
                Some(target) => handles::insert(HandleObject::Composition(target)),
                None => 0,
            };
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u64 write.
            unsafe { *out_handle = minted };
            Ok(())
        };
        finish(run())
    })
}

/// Sets an enum member by stable composition member ID.
#[unsafe(no_mangle)]
pub extern "C" fn uno_composition_set_enum(handle: u64, member_id: u32, value: i64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let object = handles::get_composition(handle)?;
            set_enum_member(&object, member_id, value)
        };
        finish(run())
    })
}

/// Reads an enum member by stable composition member ID.
///
/// # Safety
/// `out_value` must be valid for one `i64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_composition_get_enum(
    handle: u64,
    member_id: u32,
    out_value: *mut i64,
) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_value.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_value"));
            }
            let object = handles::get_composition(handle)?;
            let value = get_enum_member(&object, member_id)?;
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one i64 write.
            unsafe { *out_value = value };
            Ok(())
        };
        finish(run())
    })
}

fn container_and_child(
    container: u64,
    child: u64,
) -> Result<(ContainerVisual, Visual), i32> {
    let container_object = handles::get_composition(container)?;
    let container = container_of(&container_object)?;
    let child_object = handles::get_composition(child)?;
    let child = visual_of(&child_object)?;
    Ok((container, child))
}

// The two inserts below refuse a child that has a parent (remove it there first), and one that is
// the container or an ancestor of it: `UNO_ERR_INVALID_ARGUMENT`, and nothing changes. This is not
// in the doc comments because those are part of the published C header.

/// Inserts `child` at the top of `container`'s children (rendered last, above every sibling).
#[unsafe(no_mangle)]
pub extern "C" fn uno_visual_children_insert_at_top(container: u64, child: u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let (container, child) = container_and_child(container, child)?;
            container.children().insert_at_top(&child).map_err(map_insert_error)
        };
        finish(run())
    })
}

/// Inserts `child` at the bottom of `container`'s children (rendered first).
#[unsafe(no_mangle)]
pub extern "C" fn uno_visual_children_insert_at_bottom(container: u64, child: u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let (container, child) = container_and_child(container, child)?;
            container.children().insert_at_bottom(&child).map_err(map_insert_error)
        };
        finish(run())
    })
}

/// Removes `child` from `container`'s children. Removing a child that is not present is a
/// no-op (Uno's `VisualCollection.Remove` returns void).
#[unsafe(no_mangle)]
pub extern "C" fn uno_visual_children_remove(container: u64, child: u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let (container, child) = container_and_child(container, child)?;
            container.children().remove(&child);
            Ok(())
        };
        finish(run())
    })
}

/// Writes the number of children of `container`.
///
/// # Safety
/// `out_count` must be valid for one `u32` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_visual_children_count(container: u64, out_count: *mut u32) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_count.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_count"));
            }
            let object = handles::get_composition(container)?;
            let container = container_of(&object)?;
            let count = container.children().count() as u32;
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u32 write.
            unsafe { *out_count = count };
            Ok(())
        };
        finish(run())
    })
}

/// Returns the composition visual that backs a XAML element
/// (`ElementCompositionPreview.GetElementVisual`). The visual is owned by the element; the new
/// handle owns one strong reference to it (release it with `uno_release`). A handle that is not
/// a `UIElement` (including a composition handle) returns `UNO_ERR_TYPE_MISMATCH`.
///
/// # Safety
/// `out_visual` must be valid for one `u64` write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn uno_element_get_visual(element: u64, out_visual: *mut u64) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            if out_visual.is_null() {
                return Err(fail(UNO_ERR_NULL_POINTER, "null out_visual"));
            }
            let object = handles::get_dependency_object(element)?;
            if !is_assignable_from(TypeIndex(TYPE_UIELEMENT), object.type_index()) {
                return Err(type_mismatch("handle is not a UIElement"));
            }
            let visual = uno_element::ElementCompositionPreview::get_element_visual(&object);
            let handle = handles::insert(HandleObject::Composition(visual.composition_object()));
            // SAFETY: non-null checked above; the caller guarantees the pointer is valid for
            // one u64 write.
            unsafe { *out_visual = handle };
            Ok(())
        };
        finish(run())
    })
}

/// Appends a color stop (`offset`, `0xAARRGGBB`) to a gradient brush.
#[unsafe(no_mangle)]
pub extern "C" fn uno_gradient_brush_append_stop(brush: u64, offset: f64, argb: u32) -> i32 {
    guard(|| {
        let run = || -> Result<(), i32> {
            require_ui_thread()?;
            let object = handles::get_composition(brush)?;
            gradient_brush_of(&object)?.add_color_stop(offset as f32, argb);
            Ok(())
        };
        finish(run())
    })
}
