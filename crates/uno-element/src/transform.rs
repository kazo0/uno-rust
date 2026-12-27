//! `Microsoft.UI.Xaml.Media.Transform` and the simple 2D transforms: `TranslateTransform`,
//! `ScaleTransform`, `RotateTransform` and `SkewTransform` (LAYT-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/inc/Transform.h
//!   winui@14364e6c src/dxaml/xcp/components/transforms/Transform.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/TranslateTransform.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ScaleTransform.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/RotateTransform.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/SkewTransform.cpp
//!   winui@14364e6c src/dxaml/xcp/components/base/MinMath.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Transform.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/TranslateTransform.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/ScaleTransform.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/RotateTransform.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/SkewTransform.cs
//! Implements: Microsoft.UI.Xaml.Media.Transform, Microsoft.UI.Xaml.Media.TranslateTransform, Microsoft.UI.Xaml.Media.ScaleTransform, Microsoft.UI.Xaml.Media.RotateTransform, Microsoft.UI.Xaml.Media.SkewTransform
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_Transform.cs
//!
//! Each transform's matrix is `CTransform::GetTransform` in `f32` (D-01): a row-vector 3x2
//! `[m11, m12, m21, m22, m31, m32]`. `RotateTransform` and `SkewTransform` use WinUI's
//! `BuildRotateMatrix`/`BuildSkewMatrix` with `ClampAngle360`'s exact 90/180/270-degree special
//! cases (`Transform.cpp:91-184`) and `MathCosDegrees`/`MathSinDegrees`/`MathTanDegrees`
//! (`MinMath.cpp`). `CompositeTransform`, `MatrixTransform` and `TransformGroup` live in their
//! own files.
//!
//! A transform is a shareable `DependencyObject`: elements using it as `RenderTransform` (and
//! parent `TransformGroup`s) register as weak owners in its class data, and any property change
//! notifies them through the one `on_property_changed` observer (`transform_property_changed`)
//! so the owner's visual transform matrix updates without a layout pass or a content re-record
//! (`CTransform::NWSetRenderDirty`). NaN/infinite transform components are rejected at
//! property validation (T-03-42).

use uno_base::{Strong, Weak};

use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ROTATETRANSFORM_ANGLE, PROP_ROTATETRANSFORM_CENTERX, PROP_ROTATETRANSFORM_CENTERY,
    PROP_SCALETRANSFORM_CENTERX, PROP_SCALETRANSFORM_CENTERY, PROP_SCALETRANSFORM_SCALEX,
    PROP_SCALETRANSFORM_SCALEY, PROP_SKEWTRANSFORM_ANGLEX, PROP_SKEWTRANSFORM_ANGLEY,
    PROP_SKEWTRANSFORM_CENTERX, PROP_SKEWTRANSFORM_CENTERY, PROP_TRANSLATETRANSFORM_X,
    PROP_TRANSLATETRANSFORM_Y, TYPE_COMPOSITETRANSFORM, TYPE_GENERALTRANSFORM,
    TYPE_MATRIXTRANSFORM, TYPE_ROTATETRANSFORM, TYPE_SCALETRANSFORM, TYPE_SKEWTRANSFORM,
    TYPE_TRANSFORM, TYPE_TRANSFORMGROUP, TYPE_TRANSLATETRANSFORM,
};
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value,
};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::ui_element::xcp_floor;

/// Row-vector identity `Matrix3x2` (`System.Numerics.Matrix3x2.Identity`).
pub(crate) const IDENTITY_3X2: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Row-vector `Matrix3x2` product `a * b`: applies `a` then `b` (`System.Numerics` order).
pub(crate) fn mat3x2_mul(a: &[f32; 6], b: &[f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

/// Row-vector translation `[1, 0, 0, 1, x, y]`.
pub(crate) fn mat3x2_translation(x: f32, y: f32) -> [f32; 6] {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

/// `CGeneralTransform` vtable (abstract; the base of `Transform`).
pub(crate) static GENERAL_TRANSFORM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GENERALTRANSFORM),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

/// `CTransform` vtable: the one property-changed observer notifying owners on any transform
/// property change.
pub(crate) static TRANSFORM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TRANSFORM),
    base: Some(&GENERAL_TRANSFORM_VTABLE),
    on_property_changed: Some(transform_property_changed),
    ..ClassVTable::EMPTY
};

/// Per-transform class data: the weak owners to notify when the transform changes. Owners are
/// elements using the transform as `RenderTransform` and parent `TransformGroup`s; weak so a
/// shared transform never keeps an element or group alive (Uno's weak `RegisterChanged`).
#[derive(Default)]
pub(crate) struct TransformData {
    owners: Vec<Weak<DependencyObject>>,
}

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

pub(crate) fn install_transform_data(object: &DependencyObject) {
    object.set_class_data(TransformData::default());
}

/// Registers `owner` to be notified when `transform` changes (deduplicated by identity). The
/// weak link never keeps `owner` alive: a shared transform outlives the elements using it.
///
/// The owner also becomes the transform's parent. WinUI parents a transform to the object that
/// holds it (`CDependencyObject::SetEffectiveValue` and `CDOCollection::SetAssociation`, both
/// through `AddParent`), and `CAnimation::CheckElementUsingAnimatedTarget` walks from an animated
/// transform over its group or geometry to the element it moves: without the link the animation
/// counts as dependent and never runs. One parent per object here, so a transform shared by
/// several owners keeps its first.
pub(crate) fn register_transform_owner(
    transform: &DependencyObject,
    owner: Weak<DependencyObject>,
) {
    let Some(strong) = owner.upgrade() else {
        return;
    };
    let owner_ptr = address(&strong);
    if transform.parent().is_none() {
        transform.set_parent(Some(&strong));
    }
    transform.class_data_mut::<TransformData, _>(|data| {
        data.owners.retain(|weak| weak.upgrade().is_some());
        if data
            .owners
            .iter()
            .any(|weak| weak.upgrade().is_some_and(|current| address(&current) == owner_ptr))
        {
            return;
        }
        data.owners.push(owner.clone());
    });
}

/// Removes `owner` from `transform`'s notification list, and as its parent.
pub(crate) fn unregister_transform_owner(transform: &DependencyObject, owner: &DependencyObject) {
    let owner_ptr = address(owner);
    if transform.parent().is_some_and(|parent| address(&parent) == owner_ptr) {
        transform.set_parent(None);
    }
    transform.class_data_mut::<TransformData, _>(|data| {
        data.owners
            .retain(|weak| weak.upgrade().is_some_and(|current| address(&current) != owner_ptr));
    });
}

fn live_owners(transform: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    transform
        .class_data::<TransformData, _>(|data| data.owners.iter().filter_map(Weak::upgrade).collect())
        .unwrap_or_default()
}

/// Notifies every live owner of `transform` (and, transitively, of any parent `TransformGroup`)
/// that its matrix changed: elements update their visual transform matrix in place, with no
/// layout invalidation and no content re-record.
pub(crate) fn notify_transform_changed(transform: &DependencyObject) {
    let mut visited: Vec<usize> = vec![address(transform)];
    let mut stack: Vec<Strong<DependencyObject>> = live_owners(transform);
    while let Some(current) = stack.pop() {
        let ptr = address(&current);
        if visited.contains(&ptr) {
            continue;
        }
        visited.push(ptr);
        if Transform::is_transform(&current) {
            stack.extend(live_owners(&current));
        } else if uno_props::Brush::is_brush(&current) {
            // A brush's Transform/RelativeTransform changed: repaint the brush's owners (Uno
            // `Brush.OnTransformChange` -> `OnInvalidateRender`).
            crate::brush_paint::notify_brush_changed(&current);
        } else if crate::geometry::Geometry::is_geometry(&current) {
            // A geometry's Transform changed: re-measure the shapes using it (Uno
            // `Geometry.OnTransformSubChanged` -> `RaiseGeometryChanged`).
            crate::geometry::notify_geometry_changed(&current);
        } else if crate::ui_element::is_ui_element(&current) {
            crate::ui_element::UIElement::on_render_transform_changed(&current);
        }
    }
}

/// The one property-changed observer for every transform class: any change notifies owners.
fn transform_property_changed(object: &DependencyObject, _change: &PropertyChange) {
    notify_transform_changed(object);
}

/// Rejects NaN/infinite numeric transform components at property validation (T-03-42). Used by
/// every concrete transform vtable (WinUI/Uno's `SetValue` validation of transform values).
pub(crate) fn transform_validate_set(
    _object: &DependencyObject,
    _property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    let finite = match value {
        Value::F64(v) => v.is_finite(),
        Value::Struct(StructValue::Point(p)) => p.x.is_finite() && p.y.is_finite(),
        Value::Struct(StructValue::Matrix(m)) => {
            m.m11.is_finite()
                && m.m12.is_finite()
                && m.m21.is_finite()
                && m.m22.is_finite()
                && m.offset_x.is_finite()
                && m.offset_y.is_finite()
        }
        _ => true,
    };
    if finite {
        Ok(())
    } else {
        Err(PropertyError::InvalidValue)
    }
}

fn f64_property(object: &DependencyObject, property: u32) -> f32 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

/// `DEGREES_TO_RADIANS` (`MinMath.h:5`): WinUI's literal `0.01745329252f` kept verbatim so the
/// degree trig functions match its f32 results.
#[allow(clippy::excessive_precision)]
const DEGREES_TO_RADIANS: f32 = 0.017_453_292_52;

/// `ClampAngleTo0To360` (`MinMath.cpp:9-25`).
fn clamp_angle_to_0_to_360(degrees: f32) -> f32 {
    let mut degrees = degrees;
    if degrees >= 360.0 {
        let whole = (degrees / 360.0).floor() as i32;
        degrees -= 360.0 * whole as f32;
    } else if degrees < 0.0 {
        let whole = (degrees / -360.0).floor() as i32;
        degrees += 360.0 * (whole + 1) as f32;
    }
    degrees
}

/// `MathCosDegrees` (`MinMath.cpp:29-49`).
fn math_cos_degrees(degrees: f32) -> f32 {
    let degrees = clamp_angle_to_0_to_360(degrees);
    if degrees == 0.0 || degrees == 360.0 {
        1.0
    } else if degrees == 90.0 || degrees == 270.0 {
        0.0
    } else if degrees == 180.0 {
        -1.0
    } else {
        (degrees * DEGREES_TO_RADIANS).cos()
    }
}

/// `MathSinDegrees` (`MinMath.cpp:52-72`).
fn math_sin_degrees(degrees: f32) -> f32 {
    let degrees = clamp_angle_to_0_to_360(degrees);
    if degrees == 0.0 || degrees == 180.0 || degrees == 360.0 {
        0.0
    } else if degrees == 90.0 {
        1.0
    } else if degrees == 270.0 {
        -1.0
    } else {
        (degrees * DEGREES_TO_RADIANS).sin()
    }
}

/// `MathTanDegrees` (`MinMath.cpp:75-80`).
fn math_tan_degrees(degrees: f32) -> f32 {
    (clamp_angle_to_0_to_360(degrees) * DEGREES_TO_RADIANS).tan()
}

/// `CTransform::ClampAngle360` (`Transform.cpp:66-89`).
fn clamp_angle_360(original_angle: f32) -> f32 {
    let mut clamped = original_angle;
    let rotations = xcp_floor(f64::from(original_angle / 360.0)) as i32;
    if rotations == i32::MAX || rotations == i32::MIN {
        return 0.0;
    }
    clamped -= 360.0 * rotations as f32;
    while clamped < 0.0 {
        clamped += 360.0;
    }
    while clamped >= 360.0 {
        clamped -= 360.0;
    }
    clamped
}

/// `CTransform::BuildRotateMatrix` (`Transform.cpp:91-137`): rotation in degrees about
/// `(center_x, center_y)`.
pub(crate) fn build_rotate_matrix(angle: f32, center_x: f32, center_y: f32) -> [f32; 6] {
    let clamped = clamp_angle_360(angle);
    let (cos, sin) = if clamped == 90.0 {
        (0.0, 1.0)
    } else if clamped == 180.0 {
        (-1.0, 0.0)
    } else if clamped == 270.0 {
        (0.0, -1.0)
    } else {
        (math_cos_degrees(angle), math_sin_degrees(angle))
    };
    [
        cos,
        sin,
        -sin,
        cos,
        center_x * (1.0 - cos) + (center_y * sin),
        center_y * (1.0 - cos) - (center_x * sin),
    ]
}

/// `CTransform::BuildSkewMatrix` (`Transform.cpp:139-184`): skew in degrees about
/// `(center_x, center_y)`.
pub(crate) fn build_skew_matrix(angle_x: f32, angle_y: f32, center_x: f32, center_y: f32) -> [f32; 6] {
    let clamped_x = clamp_angle_360(angle_x);
    let clamped_y = clamp_angle_360(angle_y);
    let tan_x = if clamped_x == 180.0 {
        0.0
    } else {
        math_tan_degrees(angle_x)
    };
    let tan_y = if clamped_y == 180.0 {
        0.0
    } else {
        math_tan_degrees(angle_y)
    };
    [1.0, tan_y, tan_x, 1.0, -center_y * tan_x, -center_x * tan_y]
}

/// `CTranslateTransform::GetTransform` (`TranslateTransform.cpp:28-36`).
pub(crate) fn translate_matrix(x: f32, y: f32) -> [f32; 6] {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

/// `CScaleTransform::GetTransform` (`ScaleTransform.cpp:29-37`).
pub(crate) fn scale_matrix(scale_x: f32, scale_y: f32, center_x: f32, center_y: f32) -> [f32; 6] {
    [
        scale_x,
        0.0,
        0.0,
        scale_y,
        center_x * (1.0 - scale_x),
        center_y * (1.0 - scale_y),
    ]
}

/// Entry points for `Microsoft.UI.Xaml.Media.Transform`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct Transform;

impl Transform {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TRANSFORM_VTABLE
    }

    /// Whether `object` is a `Transform` or a subclass (`OfTypeByIndex<KnownTypeIndex::Transform>`).
    pub fn is_transform(object: &DependencyObject) -> bool {
        uno_meta::metadata_api::is_assignable_from(
            TypeIndex(TYPE_TRANSFORM),
            object.type_index(),
        )
    }

    /// `CTransform::GetTransform`: the transform's row-vector 3x2 matrix.
    pub fn matrix(transform: &DependencyObject) -> [f32; 6] {
        match transform.type_index().0 {
            TYPE_TRANSLATETRANSFORM => translate_matrix(
                f64_property(transform, PROP_TRANSLATETRANSFORM_X),
                f64_property(transform, PROP_TRANSLATETRANSFORM_Y),
            ),
            TYPE_SCALETRANSFORM => scale_matrix(
                f64_property(transform, PROP_SCALETRANSFORM_SCALEX),
                f64_property(transform, PROP_SCALETRANSFORM_SCALEY),
                f64_property(transform, PROP_SCALETRANSFORM_CENTERX),
                f64_property(transform, PROP_SCALETRANSFORM_CENTERY),
            ),
            TYPE_ROTATETRANSFORM => build_rotate_matrix(
                f64_property(transform, PROP_ROTATETRANSFORM_ANGLE),
                f64_property(transform, PROP_ROTATETRANSFORM_CENTERX),
                f64_property(transform, PROP_ROTATETRANSFORM_CENTERY),
            ),
            TYPE_SKEWTRANSFORM => build_skew_matrix(
                f64_property(transform, PROP_SKEWTRANSFORM_ANGLEX),
                f64_property(transform, PROP_SKEWTRANSFORM_ANGLEY),
                f64_property(transform, PROP_SKEWTRANSFORM_CENTERX),
                f64_property(transform, PROP_SKEWTRANSFORM_CENTERY),
            ),
            TYPE_COMPOSITETRANSFORM => crate::composite_transform::matrix(transform),
            TYPE_MATRIXTRANSFORM => crate::matrix_transform::matrix(transform),
            TYPE_TRANSFORMGROUP => crate::transform_group::matrix(transform),
            _ => IDENTITY_3X2,
        }
    }

    /// The transform matrix with `RenderTransformOrigin` applied: WinUI's
    /// `XamlLocalTransformBuilder::ApplyTransform` (`T(-origin) * transform * T(origin)`,
    /// `XamlLocalTransformBuilder.cpp:172-204`). An identity transform ignores the origin.
    pub fn matrix_with_origin(transform: &DependencyObject, origin_x: f32, origin_y: f32) -> [f32; 6] {
        let matrix = Self::matrix(transform);
        if matrix == IDENTITY_3X2 || (origin_x == 0.0 && origin_y == 0.0) {
            return matrix;
        }
        mat3x2_mul(
            &mat3x2_mul(&mat3x2_translation(-origin_x, -origin_y), &matrix),
            &mat3x2_translation(origin_x, origin_y),
        )
    }
}

// --- TranslateTransform ---------------------------------------------------------------------

pub(crate) static TRANSLATE_TRANSFORM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TRANSLATETRANSFORM),
    base: Some(&TRANSFORM_VTABLE),
    create: Some(create_translate_transform),
    validate_set: Some(transform_validate_set),
    ..ClassVTable::EMPTY
};

fn create_translate_transform(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &TRANSLATE_TRANSFORM_VTABLE);
    install_transform_data(&object);
    object
}

/// Entry points for `Microsoft.UI.Xaml.Media.TranslateTransform`.
pub struct TranslateTransform;

impl TranslateTransform {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TRANSLATE_TRANSFORM_VTABLE
    }

    /// Creates a `TranslateTransform` (X = 0, Y = 0).
    pub fn create() -> Strong<DependencyObject> {
        create_translate_transform(TypeIndex(TYPE_TRANSLATETRANSFORM))
    }

    /// Sets `X`.
    pub fn set_x(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_TRANSLATETRANSFORM_X), Value::F64(value))
    }

    /// Sets `Y`.
    pub fn set_y(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_TRANSLATETRANSFORM_Y), Value::F64(value))
    }
}

// --- ScaleTransform -------------------------------------------------------------------------

pub(crate) static SCALE_TRANSFORM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SCALETRANSFORM),
    base: Some(&TRANSFORM_VTABLE),
    create: Some(create_scale_transform),
    validate_set: Some(transform_validate_set),
    ..ClassVTable::EMPTY
};

fn create_scale_transform(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &SCALE_TRANSFORM_VTABLE);
    install_transform_data(&object);
    object
}

/// Entry points for `Microsoft.UI.Xaml.Media.ScaleTransform`.
pub struct ScaleTransform;

impl ScaleTransform {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SCALE_TRANSFORM_VTABLE
    }

    /// Creates a `ScaleTransform` (ScaleX = ScaleY = 1, centers 0).
    pub fn create() -> Strong<DependencyObject> {
        create_scale_transform(TypeIndex(TYPE_SCALETRANSFORM))
    }

    /// Sets `ScaleX`.
    pub fn set_scale_x(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_SCALETRANSFORM_SCALEX), Value::F64(value))
    }

    /// Sets `ScaleY`.
    pub fn set_scale_y(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_SCALETRANSFORM_SCALEY), Value::F64(value))
    }

    /// Sets `CenterX`.
    pub fn set_center_x(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_SCALETRANSFORM_CENTERX), Value::F64(value))
    }

    /// Sets `CenterY`.
    pub fn set_center_y(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_SCALETRANSFORM_CENTERY), Value::F64(value))
    }
}

// --- RotateTransform ------------------------------------------------------------------------

pub(crate) static ROTATE_TRANSFORM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ROTATETRANSFORM),
    base: Some(&TRANSFORM_VTABLE),
    create: Some(create_rotate_transform),
    validate_set: Some(transform_validate_set),
    ..ClassVTable::EMPTY
};

fn create_rotate_transform(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &ROTATE_TRANSFORM_VTABLE);
    install_transform_data(&object);
    object
}

/// Entry points for `Microsoft.UI.Xaml.Media.RotateTransform`.
pub struct RotateTransform;

impl RotateTransform {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ROTATE_TRANSFORM_VTABLE
    }

    /// Creates a `RotateTransform` (Angle = 0, centers 0).
    pub fn create() -> Strong<DependencyObject> {
        create_rotate_transform(TypeIndex(TYPE_ROTATETRANSFORM))
    }

    /// Sets `Angle` in degrees.
    pub fn set_angle(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_ROTATETRANSFORM_ANGLE), Value::F64(value))
    }

    /// Sets `CenterX`.
    pub fn set_center_x(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_ROTATETRANSFORM_CENTERX), Value::F64(value))
    }

    /// Sets `CenterY`.
    pub fn set_center_y(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_ROTATETRANSFORM_CENTERY), Value::F64(value))
    }
}

// --- SkewTransform --------------------------------------------------------------------------

pub(crate) static SKEW_TRANSFORM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SKEWTRANSFORM),
    base: Some(&TRANSFORM_VTABLE),
    create: Some(create_skew_transform),
    validate_set: Some(transform_validate_set),
    ..ClassVTable::EMPTY
};

fn create_skew_transform(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &SKEW_TRANSFORM_VTABLE);
    install_transform_data(&object);
    object
}

/// Entry points for `Microsoft.UI.Xaml.Media.SkewTransform`.
pub struct SkewTransform;

impl SkewTransform {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SKEW_TRANSFORM_VTABLE
    }

    /// Creates a `SkewTransform` (AngleX = AngleY = 0, centers 0).
    pub fn create() -> Strong<DependencyObject> {
        create_skew_transform(TypeIndex(TYPE_SKEWTRANSFORM))
    }

    /// Sets `AngleX` in degrees.
    pub fn set_angle_x(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_SKEWTRANSFORM_ANGLEX), Value::F64(value))
    }

    /// Sets `AngleY` in degrees.
    pub fn set_angle_y(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_SKEWTRANSFORM_ANGLEY), Value::F64(value))
    }

    /// Sets `CenterX`.
    pub fn set_center_x(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_SKEWTRANSFORM_CENTERX), Value::F64(value))
    }

    /// Sets `CenterY`.
    pub fn set_center_y(transform: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        transform.set_value(PropertyIndex(PROP_SKEWTRANSFORM_CENTERY), Value::F64(value))
    }
}
