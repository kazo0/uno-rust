//! `Microsoft.UI.Xaml.Media.MatrixTransform`: a render transform from an explicit 2D matrix
//! (LAYT-06).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/transforms/MatrixTransform.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/MatrixTransform.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/MatrixTransform.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/MatrixTransform.cs
//! Implements: Microsoft.UI.Xaml.Media.MatrixTransform
//!
//! `CMatrixTransform::GetTransform` (`MatrixTransform.cpp:39-51`): the `Matrix` property's
//! six components, or identity when no matrix is set (`m_pMatrix == nullptr`). The generated
//! property default is `DefaultValue::Zero`, so the class `default_value` hook supplies
//! `Matrix.Identity`, matching WinUI's null-matrix identity and Uno's
//! `FrameworkPropertyMetadata(Matrix.Identity)`.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_MATRIXTRANSFORM_MATRIX, TYPE_MATRIXTRANSFORM};
use uno_props::{ClassVTable, DependencyObject, PropertyError, StructValue, Value};
use uno_types::Matrix;

use crate::transform::{
    IDENTITY_3X2, TRANSFORM_VTABLE, install_transform_data, transform_validate_set,
};

pub(crate) static MATRIX_TRANSFORM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_MATRIXTRANSFORM),
    base: Some(&TRANSFORM_VTABLE),
    create: Some(create_matrix_transform),
    validate_set: Some(transform_validate_set),
    default_value: Some(matrix_transform_default_value),
    ..ClassVTable::EMPTY
};

fn create_matrix_transform(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &MATRIX_TRANSFORM_VTABLE);
    install_transform_data(&object);
    object
}

/// `MatrixTransform.Matrix` default: identity (WinUI's null matrix; Uno's registered default).
fn matrix_transform_default_value(
    object: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    if property == PropertyIndex(PROP_MATRIXTRANSFORM_MATRIX) {
        return Some(Value::Struct(StructValue::Matrix(Matrix::IDENTITY)));
    }
    MATRIX_TRANSFORM_VTABLE
        .base
        .and_then(|base| base.default_value)
        .and_then(|hook| hook(object, property))
}

/// `CMatrixTransform::GetTransform` (`MatrixTransform.cpp:39-51`): the `Matrix` property in
/// `f32` (D-01), identity when no matrix is set.
pub(crate) fn matrix(transform: &DependencyObject) -> [f32; 6] {
    match transform.get_value(PropertyIndex(PROP_MATRIXTRANSFORM_MATRIX)) {
        Value::Struct(StructValue::Matrix(m)) => [
            m.m11 as f32,
            m.m12 as f32,
            m.m21 as f32,
            m.m22 as f32,
            m.offset_x as f32,
            m.offset_y as f32,
        ],
        _ => IDENTITY_3X2,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Media.MatrixTransform`.
pub struct MatrixTransform;

impl MatrixTransform {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &MATRIX_TRANSFORM_VTABLE
    }

    /// Creates a `MatrixTransform` whose `Matrix` defaults to identity.
    pub fn create() -> Strong<DependencyObject> {
        create_matrix_transform(TypeIndex(TYPE_MATRIXTRANSFORM))
    }

    /// Sets `Matrix`.
    pub fn set_matrix(transform: &DependencyObject, matrix: Matrix) -> Result<(), PropertyError> {
        transform.set_value(
            PropertyIndex(PROP_MATRIXTRANSFORM_MATRIX),
            Value::Struct(StructValue::Matrix(matrix)),
        )
    }
}
