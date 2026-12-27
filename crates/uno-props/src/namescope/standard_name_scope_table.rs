//! The standard namescope table, for pages, UserControls and other non-templated roots
//! (TREE-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/namescope/lib/StandardNameScopeTable.h
//!   winui@14364e6c src/dxaml/xcp/components/namescope/lib/StandardNameScopeTable.cpp
//!
//! WinUI's `StandardNameScopeTable` stores a `containers::vector_map<xstring_ptr,
//! NameScopeTableEntry>` keyed by name. Here a `BTreeMap` keeps the same sorted, exact
//! (case-sensitive) UTF-8 lookup.

use std::collections::BTreeMap;

use uno_base::Strong;
use crate::DependencyObject;

use super::name_scope_table::{lookup_in_map, name_in_map, register_in_map, NameScopeTable};
use super::name_scope_table_entry::NameScopeTableEntry;
use super::NameScopeError;

/// Page/UserControl namescope table: one table per namescope owner.
#[derive(Default)]
pub struct StandardNameScopeTable {
    entries: BTreeMap<String, NameScopeTableEntry>,
}

impl StandardNameScopeTable {
    /// An empty table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of registered names (including entries whose element has been released).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no names are registered.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl NameScopeTable for StandardNameScopeTable {
    fn register_name(
        &mut self,
        name: &str,
        element: &Strong<DependencyObject>,
    ) -> Result<(), NameScopeError> {
        register_in_map(&mut self.entries, name, element)
    }

    fn unregister_name(&mut self, name: &str) -> bool {
        self.entries.remove(name).is_some()
    }

    fn try_get_element(&self, name: &str) -> Option<Strong<DependencyObject>> {
        lookup_in_map(&self.entries, name)
    }

    fn name_of(&self, element: &DependencyObject) -> Option<String> {
        name_in_map(&self.entries, element)
    }
}
