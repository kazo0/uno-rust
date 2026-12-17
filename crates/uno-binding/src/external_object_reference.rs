//! `ExternalObjectReference`: wraps a Rust view-model as a `DependencyObject` so it fits in
//! `Value::Object` and the inherited `DataContext` slot (D-03, BIND-01/02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ExternalObjectReference_partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ExternalObjectReference_partial.h
//!
//! WinUI's `ExternalObjectReference` is an internal DXaml `DependencyObject` whose `Target`
//! holds a managed object that is not itself a dependency object; the core binds to the
//! wrapper and reads through to the target (`ShouldBeWrapped`/`Wrap`/`GetTarget`). Here the
//! wrapper's `class_data` holds the `Rc<dyn BindableObject>` plus a weak self link, and the
//! `BindableObject` blanket impl for `DependencyObject` forwards every operation to the target
//! with no borrow held across the call.
//!
//! The type is internal (not a public WinRT runtimeclass), so it takes a synthetic type index
//! outside the API-model tables rather than entering the public C ABI. Its vtable is registered
//! in the `uno-binding` vtable registry seam so construction goes through the same lookup as
//! every other `uno-binding`-owned class.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_props::{ClassVTable, DependencyObject};

use crate::bindable_object::BindableObject;

/// Synthetic internal type index for `ExternalObjectReference` (above the generated model
/// range, below `DYNAMIC_BASE`; no metadata entry exists for it).
pub const EXTERNAL_OBJECT_REFERENCE_TYPE: TypeIndex = TypeIndex(0x3FFF_FFFF);

static EXTERNAL_OBJECT_REFERENCE_VTABLE: ClassVTable = ClassVTable {
    type_index: EXTERNAL_OBJECT_REFERENCE_TYPE,
    create: Some(create_external_object_reference),
    ..ClassVTable::EMPTY
};

static VTABLES: [&ClassVTable; 1] = [&EXTERNAL_OBJECT_REFERENCE_VTABLE];

/// Every class vtable owned by `uno-binding`, sorted by `TypeIndex` for binary search.
pub(crate) fn vtables() -> &'static [&'static ClassVTable] {
    &VTABLES
}

fn create_external_object_reference(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &EXTERNAL_OBJECT_REFERENCE_VTABLE)
}

/// Per-wrapper state: the wrapped view-model and the weak self link (`GetTarget` context).
struct ExternalObjectReferenceData {
    target: Rc<dyn BindableObject>,
    self_weak: Weak<DependencyObject>,
}

/// Entry points for the internal `ExternalObjectReference` wrapper.
pub struct ExternalObjectReference;

impl ExternalObjectReference {
    /// The wrapper's class vtable.
    pub const fn class_vtable() -> &'static ClassVTable {
        &EXTERNAL_OBJECT_REFERENCE_VTABLE
    }

    /// Wraps `target` in an `ExternalObjectReference` dependency object (WinUI `Wrap`).
    pub fn wrap(target: Rc<dyn BindableObject>) -> Strong<DependencyObject> {
        let vtable = crate::vtables()
            .iter()
            .find(|vtable| vtable.type_index == EXTERNAL_OBJECT_REFERENCE_TYPE)
            .copied()
            .expect("the ExternalObjectReference vtable is in the uno-binding registry");
        let object = match vtable.create {
            Some(create) => create(vtable.type_index),
            None => DependencyObject::with_type(vtable.type_index, vtable),
        };
        let self_weak = object.downgrade();
        object.set_class_data(ExternalObjectReferenceData { target, self_weak });
        object
    }

    /// The wrapped view-model, if `object` is an `ExternalObjectReference` (WinUI `GetTarget`).
    pub fn target(object: &DependencyObject) -> Option<Rc<dyn BindableObject>> {
        target_of(object)
    }

    /// Whether `object` is an `ExternalObjectReference` wrapper (WinUI
    /// `IsExternalObjectReference`).
    pub fn is_external_object_reference(object: &DependencyObject) -> bool {
        object
            .class_data::<ExternalObjectReferenceData, _>(|_| ())
            .is_some()
    }

    /// Upgrades the wrapper's weak self link.
    pub fn weak_self(object: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object
            .class_data::<ExternalObjectReferenceData, _>(|data| data.self_weak.upgrade())
            .flatten()
    }
}

/// Clones the wrapped view-model out of `object`'s class data with no borrow held, or `None`
/// when `object` is not a wrapper.
pub(crate) fn target_of(object: &DependencyObject) -> Option<Rc<dyn BindableObject>> {
    object.class_data::<ExternalObjectReferenceData, _>(|data| Rc::clone(&data.target))
}
