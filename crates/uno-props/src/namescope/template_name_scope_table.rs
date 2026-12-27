//! The template namescope table: one per templated parent (TREE-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/namescope/lib/TemplateNameScopeTable.h
//!   winui@14364e6c src/dxaml/xcp/components/namescope/lib/TemplateNameScopeTable.cpp
//!
//! WinUI's `TemplateNameScopeTable` shares a string -> index table in `CTemplateContent` and
//! stores a per-instance vector of entries indexed by it, so two instances of one template
//! keep separate entries. `TemplateContent` (and that shared name index) arrives with template
//! expansion in Phase 4; until then each table owns its sorted name map, which gives the same
//! per-instance isolation and exact lookup.

use std::collections::BTreeMap;

use uno_base::Strong;
use crate::DependencyObject;

use super::NameScopeError;
use super::name_scope_table::{NameScopeTable, lookup_in_map, name_in_map, register_in_map};
use super::name_scope_table_entry::NameScopeTableEntry;

/// Per-template-instance namescope table.
#[derive(Default)]
pub struct TemplateNameScopeTable {
    entries: BTreeMap<String, NameScopeTableEntry>,
}

impl TemplateNameScopeTable {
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

impl NameScopeTable for TemplateNameScopeTable {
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

    fn elements(&self) -> Vec<Strong<DependencyObject>> {
        self.entries
            .values()
            .filter_map(NameScopeTableEntry::try_get_element)
            .collect()
    }
}
