//! The abstract namescope table (TREE-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/namescope/inc/NameScopeTable.h
//!   winui@14364e6c src/dxaml/xcp/components/namescope/lib/NameScopeTable.cpp
//!
//! `NameScopeTable::RegisterName` / `UnregisterName` / `TryGetElement` are the shared surface;
//! `StandardNameScopeTable` and `TemplateNameScopeTable` supply the storage. `TryGetElement`
//! rejects the empty name (`"\0"` is an invalid element name). Registrations are weak
//! (`NameScopeTableEntry`), so a table never keeps an element alive.

use std::collections::BTreeMap;

use uno_base::Strong;
use crate::DependencyObject;

use super::name_scope_table_entry::NameScopeTableEntry;
use super::NameScopeError;

/// Storage-independent namescope table operations.
pub trait NameScopeTable {
    /// Registers `name` -> `element`, overriding a dead entry. Returns
    /// [`NameScopeError::DuplicateName`] when a live different element already holds `name` in
    /// this table.
    fn register_name(
        &mut self,
        name: &str,
        element: &Strong<DependencyObject>,
    ) -> Result<(), NameScopeError>;

    /// Removes `name`; returns whether an entry was removed (`UnregisterName`).
    fn unregister_name(&mut self, name: &str) -> bool;

    /// Resolves `name`; `None` for the empty name, an unknown name, or a released element.
    fn try_get_element(&self, name: &str) -> Option<Strong<DependencyObject>>;

    /// The name `element` is registered under, the reverse of `try_get_element`.
    fn name_of(&self, element: &DependencyObject) -> Option<String>;

    /// Every live element registered in this table (template expansion walks them to record
    /// the templated parent, `mark_template_members`).
    fn elements(&self) -> Vec<Strong<DependencyObject>> {
        Vec::new()
    }
}

/// Registers `element` under `name` in a sorted entry map (`RegisterNameImpl`).
///
/// WinUI's table silently overwrites an existing entry. The port returns
/// [`NameScopeError::DuplicateName`] when a live different element already holds the name, as
/// the plan requires (recorded in `tracking/deviations/02-16-duplicate-name-error.md`);
/// re-registering the same element, or a name whose previous element has been released,
/// succeeds.
pub(crate) fn register_in_map(
    entries: &mut BTreeMap<String, NameScopeTableEntry>,
    name: &str,
    element: &Strong<DependencyObject>,
) -> Result<(), NameScopeError> {
    if let Some(existing) = entries.get(name)
        && let Some(existing_element) = existing.try_get_element()
        && !existing_element.ptr_eq(element)
    {
        return Err(NameScopeError::DuplicateName(name.to_string()));
    }
    entries.insert(name.to_string(), NameScopeTableEntry::new_weak(element));
    Ok(())
}

/// `NameScopeTable::TryGetElement`: empty names resolve to nothing, exact case-sensitive keys.
pub(crate) fn lookup_in_map(
    entries: &BTreeMap<String, NameScopeTableEntry>,
    name: &str,
) -> Option<Strong<DependencyObject>> {
    if name.is_empty() {
        return None;
    }
    entries.get(name).and_then(NameScopeTableEntry::try_get_element)
}

/// `NameScopeTable::name_of` over a sorted entry map.
pub(crate) fn name_in_map(
    entries: &BTreeMap<String, NameScopeTableEntry>,
    element: &DependencyObject,
) -> Option<String> {
    entries
        .iter()
        .find(|(_, entry)| entry.try_get_element().is_some_and(|named| std::ptr::eq(&*named, element)))
        .map(|(name, _)| name.clone())
}
