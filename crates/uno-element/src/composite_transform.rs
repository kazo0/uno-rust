//! `Microsoft.UI.Xaml.Media.CompositeTransform`: scale, skew, rotate about a center point,
//! then translate, in WinUI's fixed order (LAYT-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/transforms/CompositeTransform.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/CompositeTransform.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/CompositeTransform.cs
//! Implements: Microsoft.UI.Xaml.Media.CompositeTransform
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_CompositeTransform.cs
//!
//! `CCompositeTransform::GetTransform` (`CompositeTransform.cpp:570-643`) applies, in order:
//! shift to `(-CenterX, -CenterY)`, scale, skew, rotate, undo the center shift and translate
//! by `(CenterX + TranslateX, CenterY + TranslateY)`. `RenderTransformOrigin` is applied
//! around this matrix by the element's visual sync (`Transform::matrix_with_origin`), which
//! yields Uno's combined pivot `origin + CenterX/Y`.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_COMPOSITETRANSFORM_CENTERX, PROP_COMPOSITETRANSFORM_CENTERY,
    PROP_COMPOSITETRANSFORM_ROTATION, PROP_COMPOSITETRANSFORM_SCALEX,
    PROP_COMPOSITETRANSFORM_SCALEY, PROP_COMPOSITETRANSFORM_SKEWX,
    PROP_COMPOSITETRANSFORM_SKEWY, PROP_COMPOSITETRANSFORM_TRANSLATEX,
    PROP_COMPOSITETRANSFORM_TRANSLATEY, TYPE_COMPOSITETRANSFORM,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

use crate::transform::{
    IDENTITY_3X2, TRANSFORM_VTABLE, build_rotate_matrix, build_skew_matrix,
    install_transform_data, mat3x2_mul, mat3x2_translation, transform_validate_set,
};

pub(crate) static COMPOSITE_TRANSFORM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COMPOSITETRANSFORM),
    base: Some(&TRANSFORM_VTABLE),
    create: Some(create_composite_transform),
    validate_set: Some(transform_validate_set),
    ..ClassVTable::EMPTY
};

fn create_composite_transform(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &COMPOSITE_TRANSFORM_VTABLE);
    install_transform_data(&object);
    object
}

pub(crate) fn f64_property(object: &DependencyObject, property: u32) -> f32 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

/// `CCompositeTransform::GetTransform` (`CompositeTransform.cpp:570-643`), verbatim in `f32`:
/// `T(-c) * S * K * R * T(c + t)`.
pub(crate) fn matrix(transform: &DependencyObject) -> [f32; 6] {
    let center_x = f64_property(transform, PROP_COMPOSITETRANSFORM_CENTERX);
    let center_y = f64_property(transform, PROP_COMPOSITETRANSFORM_CENTERY);
    let scale_x = f64_property(transform, PROP_COMPOSITETRANSFORM_SCALEX);
    let scale_y = f64_property(transform, PROP_COMPOSITETRANSFORM_SCALEY);
    let skew_x = f64_property(transform, PROP_COMPOSITETRANSFORM_SKEWX);
    let skew_y = f64_property(transform, PROP_COMPOSITETRANSFORM_SKEWY);
    let rotation = f64_property(transform, PROP_COMPOSITETRANSFORM_ROTATION);
    let translate_x = f64_property(transform, PROP_COMPOSITETRANSFORM_TRANSLATEX);
    let translate_y = f64_property(transform, PROP_COMPOSITETRANSFORM_TRANSLATEY);

    let mut result = IDENTITY_3X2;

    if center_x != 0.0 || center_y != 0.0 {
        result = mat3x2_mul(&result, &mat3x2_translation(-center_x, -center_y));
    }
    if scale_x != 1.0 || scale_y != 1.0 {
        result = mat3x2_mul(&result, &[scale_x, 0.0, 0.0, scale_y, 0.0, 0.0]);
    }
    if skew_x != 0.0 || skew_y != 0.0 {
        result = mat3x2_mul(&result, &build_skew_matrix(skew_x, skew_y, 0.0, 0.0));
    }
    if rotation != 0.0 {
        result = mat3x2_mul(&result, &build_rotate_matrix(rotation, 0.0, 0.0));
    }
    if center_x != 0.0 || center_y != 0.0 || translate_x != 0.0 || translate_y != 0.0 {
        result = mat3x2_mul(
            &result,
            &mat3x2_translation(center_x + translate_x, center_y + translate_y),
        );
    }
    result
}

/// Entry points for `Microsoft.UI.Xaml.Media.CompositeTransform`.
pub struct CompositeTransform;

impl CompositeTransform {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &COMPOSITE_TRANSFORM_VTABLE
    }

    /// Creates a `CompositeTransform` (ScaleX = ScaleY = 1, the rest 0).
    pub fn create() -> Strong<DependencyObject> {
        create_composite_transform(TypeIndex(TYPE_COMPOSITETRANSFORM))
    }

    /// Sets `CenterX`.
    pub fn set_center_x(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_COMPOSITETRANSFORM_CENTERX), Value::F64(value))
    }

    /// Sets `CenterY`.
    pub fn set_center_y(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_COMPOSITETRANSFORM_CENTERY), Value::F64(value))
    }

    /// Sets `Rotation` in degrees.
    pub fn set_rotation(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_COMPOSITETRANSFORM_ROTATION), Value::F64(value))
    }

    /// Sets `ScaleX`.
    pub fn set_scale_x(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_COMPOSITETRANSFORM_SCALEX), Value::F64(value))
    }

    /// Sets `ScaleY`.
    pub fn set_scale_y(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_COMPOSITETRANSFORM_SCALEY), Value::F64(value))
    }

    /// Sets `SkewX` in degrees.
    pub fn set_skew_x(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_COMPOSITETRANSFORM_SKEWX), Value::F64(value))
    }

    /// Sets `SkewY` in degrees.
    pub fn set_skew_y(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_COMPOSITETRANSFORM_SKEWY), Value::F64(value))
    }

    /// Sets `TranslateX`.
    pub fn set_translate_x(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEX), Value::F64(value))
    }

    /// Sets `TranslateY`.
    pub fn set_translate_y(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEY), Value::F64(value))
    }
}
