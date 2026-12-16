//! Per-class static vtable with base chaining (ARCHITECTURE §1, §7.7 rule 2).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/inc/depends.h
//!   winui@14364e6c src/dxaml/xcp/core/inc/MetadataAPI.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.cs
//!
//! WinUI keeps one `CClassInfo` per class plus virtual overrides on `CDependencyObject`
//! (`OnPropertySetImpl`, `GetDefaultValueInternal`) that derived classes override and chain
//! explicitly. Uno's counterpart is `DependencyObject.GetDefaultValue2` and the per-class
//! overridable methods. This crate collapses the core and DXaml layers into one object
//! (D-08): a `ClassVTable` holds the override slots a class supplies, `base` names the
//! parent class's vtable, and a hook that wants the base behaviour calls it explicitly.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};

use crate::dependency_object::DependencyObject;
use crate::dependency_property::{PropertyChange, PropertyError};
use crate::value::Value;

/// Allocates an instance of a class for a given object type index.
pub type CreateFn = fn(TypeIndex) -> Strong<DependencyObject>;
/// Class override invoked when a property's effective value changes.
pub type PropertyChangedHookFn = fn(&DependencyObject, &PropertyChange);
/// Class override that validates a property write before any store mutation.
pub type ValidateSetFn = fn(&DependencyObject, PropertyIndex, &Value) -> Result<(), PropertyError>;
/// Class override that supplies a default value for a property.
pub type DefaultValueHookFn = fn(&DependencyObject, PropertyIndex) -> Option<Value>;
/// Class override that moves class-specific owned references into the release worklist.
pub type DrainClassDataFn = fn(&DependencyObject, &mut Vec<Strong<DependencyObject>>);
/// Class override that enumerates the object's tree children, in order.
pub type ForEachChildFn = fn(&DependencyObject, &mut dyn FnMut(&Strong<DependencyObject>));

/// Static per-class table of overrides and construction hooks.
///
/// Tables are `static` values: no per-type registration at startup (PROJECT.md binary-size
/// rule). Slots are plain function pointers, never boxed closures.
pub struct ClassVTable {
    /// API-model type index of the class this vtable belongs to.
    pub type_index: TypeIndex,
    /// Parent class's vtable, for explicit chaining.
    pub base: Option<&'static ClassVTable>,
    /// Allocates an instance of the class (`type_index` is the object's type, which may be a
    /// derived dynamic type when a host subclass supplies this vtable).
    pub create: Option<CreateFn>,
    /// Called before any store mutation for every base-level and animated write. Returning
    /// `Err` refuses the write: nothing changes and nothing fires. A derived hook chains to
    /// `base` explicitly, like `on_property_changed`.
    pub validate_set: Option<ValidateSetFn>,
    /// Called after a property's effective value changes, after the property's metadata
    /// callback and before `RegisterPropertyChangedCallback` observers. A derived hook chains
    /// to `base` explicitly.
    pub on_property_changed: Option<PropertyChangedHookFn>,
    /// Supplies a per-class default value for a property (WinUI's
    /// `DependencyObject::GetDefaultValueInternal` override / Uno's `GetDefaultValue2`).
    /// Returning `None` falls through to the property's registered or generated default; a
    /// derived hook chains to `base` explicitly.
    pub default_value: Option<DefaultValueHookFn>,
    /// Moves class-specific owned references (stored in `class_data`) into the release
    /// worklist when the object is freed.
    pub drain_class_data: Option<DrainClassDataFn>,
    /// Enumerates the children the live-tree walks visit (WinUI's `EnterImpl`/`LeaveImpl`
    /// "work on the children" step): a Panel's `Children`, a content host's `Content`. The
    /// callback must not mutate the tree; callers collect the children first. Not chained
    /// automatically: a derived vtable names the hook it inherits.
    pub for_each_child: Option<ForEachChildFn>,
}

impl ClassVTable {
    /// Instantiates this class through its `create` hook, or with a plain `DependencyObject`
    /// when no hook is present.
    pub fn create_object(&'static self) -> Strong<DependencyObject> {
        match self.create {
            Some(create) => create(self.type_index),
            None => DependencyObject::with_type(self.type_index, self),
        }
    }
}
