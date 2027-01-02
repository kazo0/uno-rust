//! Dynamic metadata storage: types and properties registered at runtime (OBJM-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/metadata/DynamicMetadataStorage/DynamicMetadataStorage.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/DynamicMetadataStorage.h
//!
//! Runtime-registered types and properties take IDs at or above [`DYNAMIC_BASE`] and resolve
//! through the same lookups as the generated tables. The registry is thread-local and created
//! lazily on first registration, so static lookups by ID never touch it.

use std::cell::RefCell;
use std::fmt;

use crate::metadata_api::{PropertyIndex, TypeIndex, property_by_name, type_info};

/// First ID of the runtime-allocated type and property ranges.
pub const DYNAMIC_BASE: u32 = 0x4000_0000;

/// Why a dynamic registration was refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MetaError {
    /// The name already exists in the static tables or the dynamic registry.
    DuplicateName,
    /// The base type or property owner does not exist.
    UnknownType,
    /// The dynamic ID range would wrap past `u32::MAX`.
    Exhausted,
}

impl fmt::Display for MetaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MetaError::DuplicateName => {
                f.write_str("a type or property with this name already exists")
            }
            MetaError::UnknownType => f.write_str("unknown type index"),
            MetaError::Exhausted => f.write_str("dynamic ID range exhausted"),
        }
    }
}

impl std::error::Error for MetaError {}

/// Snapshot of a runtime-registered type, handed out by `type_info`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamicTypeRef {
    pub(crate) index: TypeIndex,
    pub(crate) name: Box<str>,
    pub(crate) base: TypeIndex,
    pub(crate) flags: u32,
}

/// Snapshot of a runtime-registered property, handed out by `property_info`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamicPropRef {
    pub(crate) index: PropertyIndex,
    pub(crate) name: Box<str>,
    pub(crate) owner: TypeIndex,
    pub(crate) value_kind: i32,
    pub(crate) value_type: u32,
    pub(crate) flags: u32,
}

#[derive(Debug)]
struct DynamicType {
    index: TypeIndex,
    name: Box<str>,
    base: TypeIndex,
    flags: u32,
}

#[derive(Debug)]
struct DynamicProperty {
    index: PropertyIndex,
    name: Box<str>,
    owner: TypeIndex,
    value_kind: i32,
    value_type: u32,
    flags: u32,
}

#[derive(Debug, Default)]
struct Registry {
    types: Vec<DynamicType>,
    properties: Vec<DynamicProperty>,
}

thread_local! {
    static REGISTRY: RefCell<Registry> = const {
        RefCell::new(Registry { types: Vec::new(), properties: Vec::new() })
    };
}

/// Runs a compiler schema pass with an empty dynamic registry, restoring the caller's
/// registrations even on early return or unwind. Static metadata is always visible.
/// Only return portable data (names and generated source). Dynamic IDs and objects
/// created by the pass belong to its private registry and must not escape the call.
pub fn with_compiler_registry<R>(compile: impl FnOnce() -> R) -> R {
    struct Restore(Registry);
    impl Drop for Restore {
        fn drop(&mut self) {
            REGISTRY.with(|registry| registry.replace(std::mem::take(&mut self.0)));
        }
    }
    let _restore = Restore(REGISTRY.with(RefCell::take));
    compile()
}

/// Registers a runtime type with the given full name, chaining to `base` (`TypeIndex(0)` for a
/// root type). Returns the new index at or above [`DYNAMIC_BASE`].
pub fn register_type(name: &str, base: TypeIndex) -> Result<TypeIndex, MetaError> {
    if crate::metadata_api::type_by_name(name).is_some() {
        return Err(MetaError::DuplicateName);
    }
    if base.0 != 0 && type_info(base).is_none() {
        return Err(MetaError::UnknownType);
    }
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        let index = TypeIndex(next_index(DYNAMIC_BASE, registry.types.len())?);
        registry.types.push(DynamicType { index, name: name.into(), base, flags: 0 });
        Ok(index)
    })
}

/// Registers a runtime property on `owner`. Returns the new index at or above [`DYNAMIC_BASE`].
pub fn register_property(
    owner: TypeIndex,
    name: &str,
    value_kind: i32,
    value_type: u32,
    flags: u32,
) -> Result<PropertyIndex, MetaError> {
    if type_info(owner).is_none() {
        return Err(MetaError::UnknownType);
    }
    if property_by_name(owner, name).is_some() {
        return Err(MetaError::DuplicateName);
    }
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        let index = PropertyIndex(next_index(DYNAMIC_BASE, registry.properties.len())?);
        registry.properties.push(DynamicProperty {
            index,
            name: name.into(),
            owner,
            value_kind,
            value_type,
            flags,
        });
        Ok(index)
    })
}

/// Position in a registry vector of the entry with this ID: IDs are allocated in order from
/// [`DYNAMIC_BASE`]. The caller still compares the entry's own ID.
fn slot(id: u32) -> Option<usize> {
    id.checked_sub(DYNAMIC_BASE).map(|slot| slot as usize)
}

fn next_index(base: u32, offset: usize) -> Result<u32, MetaError> {
    let offset = u32::try_from(offset).map_err(|_| MetaError::Exhausted)?;
    base.checked_add(offset).ok_or(MetaError::Exhausted)
}

pub(crate) fn type_by_name(name: &str) -> Option<TypeIndex> {
    REGISTRY.with(|registry| {
        registry
            .borrow()
            .types
            .iter()
            .find(|ty| &*ty.name == name)
            .map(|ty| ty.index)
    })
}

pub(crate) fn type_by_index(index: TypeIndex) -> Option<DynamicTypeRef> {
    // While the thread ends the registry may be gone already.
    REGISTRY.try_with(|registry| {
        registry
            .borrow()
            .types
            .get(slot(index.0)?)
            .filter(|ty| ty.index == index)
            .map(|ty| DynamicTypeRef {
                index: ty.index,
                name: ty.name.clone(),
                base: ty.base,
                flags: ty.flags,
            })
    })
    .ok()
    .flatten()
}

/// The base of a dynamic type, without cloning its name; `None` when it is not registered. At
/// thread exit the registry may already be destroyed, and an object that goes then has no known
/// type any more.
pub(crate) fn base_of(index: TypeIndex) -> Option<TypeIndex> {
    let base = REGISTRY.try_with(|registry| {
        registry
            .borrow()
            .types
            .get(slot(index.0)?)
            .filter(|ty| ty.index == index)
            .map(|ty| ty.base)
    });
    base.ok().flatten()
}

/// The runtime-registered property called `name` that `owner` itself declares.
pub(crate) fn property_of(owner: TypeIndex, name: &str) -> Option<PropertyIndex> {
    REGISTRY.with(|registry| {
        registry
            .borrow()
            .properties
            .iter()
            .find(|prop| prop.owner == owner && &*prop.name == name)
            .map(|prop| prop.index)
    })
}

pub(crate) fn property_by_index(index: PropertyIndex) -> Option<DynamicPropRef> {
    REGISTRY.with(|registry| {
        registry
            .borrow()
            .properties
            .get(slot(index.0)?)
            .filter(|prop| prop.index == index)
            .map(|prop| DynamicPropRef {
                index: prop.index,
                name: prop.name.clone(),
                owner: prop.owner,
                value_kind: prop.value_kind,
                value_type: prop.value_type,
                flags: prop.flags,
            })
    })
}

pub(crate) fn properties_of(owner: TypeIndex) -> Vec<DynamicPropRef> {
    REGISTRY.with(|registry| {
        registry
            .borrow()
            .properties
            .iter()
            .filter(|prop| prop.owner == owner)
            .map(|prop| DynamicPropRef {
                index: prop.index,
                name: prop.name.clone(),
                owner: prop.owner,
                value_kind: prop.value_kind,
                value_type: prop.value_type,
                flags: prop.flags,
            })
            .collect()
    })
}
