//! Runtime metadata lookups over the generated const tables (OBJM-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/metadata/MetadataAPI.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/MetadataAPI.h
//!
//! WinUI's `MetadataAPI` — `GetClassInfoByIndex`, `GetPropertyByIndex`,
//! `TryGetClassInfoByFullName`, `IsAssignableFrom`, `TryGetDependencyPropertyByName` — is the
//! shape followed here. Lookups read the generated const slices directly: binary search for
//! names and IDs, base chaining through each type's `base` field. There is no initialisation
//! call and no per-type registration at startup.

use crate::tables::{PROPS_BY_ID, PropInfo, TYPES, TYPES_BY_NAME, TypeInfo, TypeKind};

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
}

impl TypeRef {
    pub fn name(&self) -> &str {
        match self {
            TypeRef::Static(t) => t.name,
        }
    }

    /// The base type, or `None` for a root type (`base == 0` in the generated table).
    pub fn base(&self) -> Option<TypeIndex> {
        match self {
            TypeRef::Static(t) => (t.base != 0).then_some(TypeIndex(t.base)),
        }
    }

    pub fn kind(&self) -> TypeKind {
        match self {
            TypeRef::Static(t) => t.kind,
        }
    }

    pub fn flags(&self) -> u32 {
        match self {
            TypeRef::Static(t) => t.flags,
        }
    }

    /// Properties declared on this type (not including inherited ones).
    pub fn properties(&self) -> Vec<PropRef> {
        match self {
            TypeRef::Static(t) => t.properties.iter().map(PropRef::Static).collect(),
        }
    }
}

/// A resolved property: an entry in the generated `PropInfo` tables or a runtime-registered
/// property.
#[derive(Debug)]
pub enum PropRef {
    Static(&'static PropInfo),
}

impl PropRef {
    pub fn id(&self) -> PropertyIndex {
        match self {
            PropRef::Static(p) => PropertyIndex(p.id),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            PropRef::Static(p) => p.name,
        }
    }

    pub fn value_kind(&self) -> i32 {
        match self {
            PropRef::Static(p) => p.value_kind,
        }
    }

    pub fn value_type(&self) -> u32 {
        match self {
            PropRef::Static(p) => p.value_type,
        }
    }

    pub fn flags(&self) -> u32 {
        match self {
            PropRef::Static(p) => p.flags,
        }
    }
}

/// Resolves a type by its full name. Names are exact, case-sensitive UTF-8 strings.
pub fn type_by_name(name: &str) -> Option<TypeIndex> {
    TYPES_BY_NAME
        .binary_search_by(|&(candidate, _)| candidate.cmp(name))
        .ok()
        .map(|i| TypeIndex(TYPES_BY_NAME[i].1))
}

/// Resolves a type by its index. `TYPES` is sorted by ID, so the static lookup is a binary
/// search.
pub fn type_info(index: TypeIndex) -> Option<TypeRef> {
    TYPES
        .binary_search_by(|t| t.id.cmp(&index.0))
        .ok()
        .map(|i| TypeRef::Static(&TYPES[i]))
}

/// Iterates the base chain of a type, nearest base first, excluding the type itself.
pub fn bases(index: TypeIndex) -> impl Iterator<Item = TypeIndex> {
    let mut next = type_info(index).and_then(|t| t.base());
    std::iter::from_fn(move || {
        let current = next?;
        next = type_info(current).and_then(|t| t.base());
        Some(current)
    })
}

/// Whether a value of type `derived` can be assigned to a slot of type `base`
/// (`MetadataAPI::IsAssignableFrom`): true when the types are equal or `base` appears in
/// `derived`'s base chain.
pub fn is_assignable_from(base: TypeIndex, derived: TypeIndex) -> bool {
    if type_info(base).is_none() || type_info(derived).is_none() {
        return false;
    }
    base == derived || bases(derived).any(|b| b == base)
}

/// Finds a property by name on a type or any of its bases, returning the declaring property.
pub fn property_by_name(ty: TypeIndex, name: &str) -> Option<PropertyIndex> {
    let mut current = Some(ty);
    while let Some(t) = current {
        let info = type_info(t)?;
        if let Some(prop) = info.properties().into_iter().find(|p| p.name() == name) {
            return Some(prop.id());
        }
        current = info.base();
    }
    None
}

/// The type that declares a property (`PROPS_BY_ID` maps property ID to owner type ID).
pub fn declaring_type(index: PropertyIndex) -> Option<TypeIndex> {
    PROPS_BY_ID
        .binary_search_by(|&(id, _)| id.cmp(&index.0))
        .ok()
        .map(|i| TypeIndex(PROPS_BY_ID[i].1))
}

/// Resolves a property by its index.
pub fn property_info(index: PropertyIndex) -> Option<PropRef> {
    let owner = declaring_type(index)?;
    type_info(owner)?
        .properties()
        .into_iter()
        .find(|p| p.id() == index)
}
