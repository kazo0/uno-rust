//! Runtime metadata lookups over the generated const tables (OBJM-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/metadata/MetadataAPI.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/MetadataAPI.h
//!
//! WinUI's `MetadataAPI` — `GetClassInfoByIndex`, `GetPropertyByIndex`,
//! `TryGetClassInfoByFullName`, `IsAssignableFrom`, `TryGetDependencyPropertyByName` — is the
//! shape followed here. Lookups read the generated const slices directly: by index for IDs
//! (WinUI's `GetClassInfoByIndex` indexes its table the same way), binary search for names, base
//! chaining through each type's `base` field. A lookup by static ID allocates nothing. There is
//! no initialisation call and no per-type registration at startup; IDs at or above
//! [`DYNAMIC_BASE`] and names missing from the static tables fall back to the runtime registry.

use crate::dynamic_metadata::{self, DYNAMIC_BASE, DynamicPropRef, DynamicTypeRef};
use crate::tables::{PropInfo, TYPES, TYPES_BY_NAME, TypeInfo, TypeKind};

/// One past the highest static property ID.
const PROP_SLOT_COUNT: usize = {
    let mut highest = 0;
    let mut t = 0;
    while t < TYPES.len() {
        let props = TYPES[t].properties;
        let mut p = 0;
        while p < props.len() {
            if props[p].id > highest {
                highest = props[p].id;
            }
            p += 1;
        }
        t += 1;
    }
    highest as usize + 1
};

/// Property ID -> (slot of the declaring type in `TYPES` plus one, index in that type's
/// `properties`); `(0, 0)` means no property has the ID. Property IDs are sparse and some
/// per-type lists are not sorted by ID, so the index is stored. Evaluated at compile time.
static PROP_SLOTS: [(u16, u16); PROP_SLOT_COUNT] = {
    assert!(TYPES.len() < u16::MAX as usize);
    let mut slots = [(0u16, 0u16); PROP_SLOT_COUNT];
    let mut t = 0;
    while t < TYPES.len() {
        let props = TYPES[t].properties;
        assert!(props.len() <= u16::MAX as usize);
        let mut p = 0;
        while p < props.len() {
            let slot = &mut slots[props[p].id as usize];
            assert!(slot.0 == 0, "a property ID is declared twice");
            *slot = (t as u16 + 1, p as u16);
            p += 1;
        }
        t += 1;
    }
    slots
};

/// The static type with ID `id`. IDs are dense from 1 and `TYPES` is sorted, so the entry is at
/// `id - 1`; the binary search only runs if a future model leaves a gap.
fn static_type(id: u32) -> Option<&'static TypeInfo> {
    let slot = (id as usize).checked_sub(1)?;
    match TYPES.get(slot) {
        Some(t) if t.id == id => Some(t),
        _ => TYPES.binary_search_by(|t| t.id.cmp(&id)).ok().map(|i| &TYPES[i]),
    }
}

/// The static property with ID `id` and the type that declares it.
fn static_property(id: u32) -> Option<(&'static TypeInfo, &'static PropInfo)> {
    let &(slot, index) = PROP_SLOTS.get(id as usize)?;
    let owner = &TYPES[(slot as usize).checked_sub(1)?];
    Some((owner, &owner.properties[index as usize]))
}

/// The base of a type (`TypeIndex(0)` for a root type), or `None` when the type does not exist.
fn base_of(index: TypeIndex) -> Option<TypeIndex> {
    if index.0 >= DYNAMIC_BASE {
        dynamic_metadata::base_of(index)
    } else {
        static_type(index.0).map(|t| TypeIndex(t.base))
    }
}

/// Index of a type in the API model (`KnownTypeIndex` in WinUI).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct TypeIndex(pub u32);

/// Index of a property in the API model (`KnownPropertyIndex` in WinUI).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct PropertyIndex(pub u32);

/// A resolved type: an entry in the generated `TYPES` table or a runtime-registered type.
#[derive(Debug)]
pub enum TypeRef {
    Static(&'static TypeInfo),
    Dynamic(DynamicTypeRef),
}

impl TypeRef {
    pub fn name(&self) -> &str {
        match self {
            TypeRef::Static(t) => t.name,
            TypeRef::Dynamic(t) => &t.name,
        }
    }

    /// The base type, or `None` for a root type (`base == 0` in the generated table).
    pub fn base(&self) -> Option<TypeIndex> {
        match self {
            TypeRef::Static(t) => (t.base != 0).then_some(TypeIndex(t.base)),
            TypeRef::Dynamic(t) => (t.base.0 != 0).then_some(t.base),
        }
    }

    pub fn kind(&self) -> TypeKind {
        match self {
            TypeRef::Static(t) => t.kind,
            TypeRef::Dynamic(_) => TypeKind::Class,
        }
    }

    pub fn flags(&self) -> u32 {
        match self {
            TypeRef::Static(t) => t.flags,
            TypeRef::Dynamic(t) => t.flags,
        }
    }

    /// Properties declared on this type (not including inherited ones): the generated
    /// static entries plus any runtime-registered properties owned by this type.
    pub fn properties(&self) -> Vec<PropRef> {
        match self {
            TypeRef::Static(t) => t
                .properties
                .iter()
                .map(PropRef::Static)
                .chain(
                    dynamic_metadata::properties_of(TypeIndex(t.id))
                        .into_iter()
                        .map(PropRef::Dynamic),
                )
                .collect(),
            TypeRef::Dynamic(t) => dynamic_metadata::properties_of(t.index)
                .into_iter()
                .map(PropRef::Dynamic)
                .collect(),
        }
    }
}

/// A resolved property: an entry in the generated `PropInfo` tables or a runtime-registered
/// property.
#[derive(Debug)]
pub enum PropRef {
    Static(&'static PropInfo),
    Dynamic(DynamicPropRef),
}

impl PropRef {
    pub fn id(&self) -> PropertyIndex {
        match self {
            PropRef::Static(p) => PropertyIndex(p.id),
            PropRef::Dynamic(p) => p.index,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            PropRef::Static(p) => p.name,
            PropRef::Dynamic(p) => &p.name,
        }
    }

    pub fn value_kind(&self) -> i32 {
        match self {
            PropRef::Static(p) => p.value_kind,
            PropRef::Dynamic(p) => p.value_kind,
        }
    }

    pub fn value_type(&self) -> u32 {
        match self {
            PropRef::Static(p) => p.value_type,
            PropRef::Dynamic(p) => p.value_type,
        }
    }

    pub fn flags(&self) -> u32 {
        match self {
            PropRef::Static(p) => p.flags,
            PropRef::Dynamic(p) => p.flags,
        }
    }
}

/// Resolves a type by its full name. Names are exact, case-sensitive UTF-8 strings.
pub fn type_by_name(name: &str) -> Option<TypeIndex> {
    TYPES_BY_NAME
        .binary_search_by(|&(candidate, _)| candidate.cmp(name))
        .ok()
        .map(|i| TypeIndex(TYPES_BY_NAME[i].1))
        .or_else(|| dynamic_metadata::type_by_name(name))
}

/// Resolves a type by its index: static IDs index `TYPES`; IDs at or above [`DYNAMIC_BASE`]
/// resolve through the dynamic registry.
pub fn type_info(index: TypeIndex) -> Option<TypeRef> {
    if index.0 >= DYNAMIC_BASE {
        return dynamic_metadata::type_by_index(index).map(TypeRef::Dynamic);
    }
    static_type(index.0).map(TypeRef::Static)
}

/// Iterates the base chain of a type, nearest base first, excluding the type itself.
pub fn bases(index: TypeIndex) -> impl Iterator<Item = TypeIndex> {
    let step = |index| base_of(index).filter(|base| base.0 != 0);
    let mut next = step(index);
    std::iter::from_fn(move || {
        let current = next?;
        next = step(current);
        Some(current)
    })
}

/// Whether a value of type `derived` can be assigned to a slot of type `base`
/// (`MetadataAPI::IsAssignableFrom`): true when the types are equal or `base` appears in
/// `derived`'s base chain. Both types must exist.
pub fn is_assignable_from(base: TypeIndex, derived: TypeIndex) -> bool {
    if base_of(base).is_none() {
        return false;
    }
    let mut current = derived;
    // A type that does not exist ends the walk, including `derived` itself.
    while let Some(next) = base_of(current) {
        if current == base {
            return true;
        }
        current = next;
    }
    false
}

/// Finds a property by name on a type or any of its bases, returning the declaring property.
/// On one level the generated properties come before the runtime-registered ones.
pub fn property_by_name(ty: TypeIndex, name: &str) -> Option<PropertyIndex> {
    let mut current = ty;
    while let Some(base) = base_of(current) {
        let found = static_type(current.0)
            .and_then(|t| t.properties.iter().find(|p| p.name == name))
            .map(|p| PropertyIndex(p.id))
            .or_else(|| dynamic_metadata::property_of(current, name));
        if found.is_some() {
            return found;
        }
        current = base;
    }
    None
}

/// The type that declares a property.
pub fn declaring_type(index: PropertyIndex) -> Option<TypeIndex> {
    if index.0 >= DYNAMIC_BASE {
        return dynamic_metadata::property_by_index(index).map(|p| p.owner);
    }
    static_property(index.0).map(|(owner, _)| TypeIndex(owner.id))
}

/// Resolves a property by its index.
pub fn property_info(index: PropertyIndex) -> Option<PropRef> {
    if index.0 >= DYNAMIC_BASE {
        return dynamic_metadata::property_by_index(index).map(PropRef::Dynamic);
    }
    static_property(index.0).map(|(_, prop)| PropRef::Static(prop))
}
