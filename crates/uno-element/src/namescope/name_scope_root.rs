//! The namescope registry: one table per `(owner, NameScopeType)` (TREE-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/namescope/inc/NameScopeRoot.h
//!   winui@14364e6c src/dxaml/xcp/components/namescope/lib/NameScopeRoot.cpp
//!
//! WinUI's `NameScopeRoot` is owned by `CCoreServices` and keys its tables by the owner's
//! pointer and the `NameScopeType`. Here the root is thread-local (the core is single-threaded,
//! ADR 0003) and keys its tables by the owner's address while holding a weak reference to the
//! owner: every operation first prunes tables whose owner has been released, the stand-in for
//! `CDependencyObject`'s destructor calling `RemoveNameScope`.

use std::collections::BTreeMap;

use uno_base::{Strong, Weak};
use uno_props::DependencyObject;

use super::NameScopeError;
use super::name_scope_table::NameScopeTable;
use super::standard_name_scope_table::StandardNameScopeTable;

/// Which kind of namescope a table is (`Jupiter::NameScoping::NameScopeType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NameScopeType {
    /// A standard namescope table (page root, UserControl).
    StandardNameScope,
    /// A template namescope table (one per templated parent).
    TemplateNameScope,
}

struct ScopeEntry {
    owner: Weak<DependencyObject>,
    table: Box<dyn NameScopeTable>,
}

/// The per-thread table registry.
pub struct NameScopeRoot {
    tables: BTreeMap<(usize, NameScopeType), ScopeEntry>,
}

impl Default for NameScopeRoot {
    fn default() -> Self {
        Self::new()
    }
}

impl NameScopeRoot {
    /// An empty registry.
    pub fn new() -> Self {
        Self {
            tables: BTreeMap::new(),
        }
    }

    fn owner_key(owner: &DependencyObject) -> usize {
        std::ptr::from_ref(owner) as usize
    }

    /// Drops tables whose owner has been released (`RemoveNameScope` on owner death).
    fn prune_dead(&mut self) {
        self.tables.retain(|_, entry| entry.owner.upgrade().is_some());
    }

    fn ensure_standard_table(&mut self, owner: &Strong<DependencyObject>) -> &mut dyn NameScopeTable {
        self.prune_dead();
        let key = (Self::owner_key(owner), NameScopeType::StandardNameScope);
        let entry = self.tables.entry(key).or_insert_with(|| ScopeEntry {
            owner: owner.downgrade(),
            table: Box::new(StandardNameScopeTable::new()),
        });
        entry.table.as_mut()
    }

    /// `EnsureNameScope(owner, nullptr)`: creates the owner's standard table if absent.
    pub fn ensure_standard_name_scope(&mut self, owner: &Strong<DependencyObject>) {
        self.ensure_standard_table(owner);
    }

    /// Whether `owner` has a standard namescope table (`HasStandardNameScopeTable`).
    pub fn has_standard_name_scope(&mut self, owner: &DependencyObject) -> bool {
        self.prune_dead();
        self.tables
            .contains_key(&(Self::owner_key(owner), NameScopeType::StandardNameScope))
    }

    /// `SetNamedObject(name, owner, StandardNameScope, element)`.
    pub fn register_name(
        &mut self,
        owner: &Strong<DependencyObject>,
        name: &str,
        element: &Strong<DependencyObject>,
    ) -> Result<(), NameScopeError> {
        self.ensure_standard_table(owner).register_name(name, element)
    }

    /// `ClearNamedObject`: removes `name` from `owner`'s standard table.
    pub fn unregister_name(&mut self, owner: &DependencyObject, name: &str) -> bool {
        self.prune_dead();
        self.tables
            .get_mut(&(Self::owner_key(owner), NameScopeType::StandardNameScope))
            .is_some_and(|entry| entry.table.unregister_name(name))
    }

    /// `GetNamedObjectIfExists`: resolves `name` in `owner`'s standard table.
    pub fn get_named_object(
        &mut self,
        owner: &DependencyObject,
        name: &str,
    ) -> Option<Strong<DependencyObject>> {
        self.prune_dead();
        self.tables
            .get(&(Self::owner_key(owner), NameScopeType::StandardNameScope))
            .and_then(|entry| entry.table.try_get_element(name))
    }

    /// `RemoveNameScope`: drops `owner`'s standard table.
    pub fn remove_name_scope(&mut self, owner: &DependencyObject) -> bool {
        self.prune_dead();
        self.tables
            .remove(&(Self::owner_key(owner), NameScopeType::StandardNameScope))
            .is_some()
    }

    /// Number of live tables after pruning dead owners.
    pub fn scope_count(&mut self) -> usize {
        self.prune_dead();
        self.tables.len()
    }
}
