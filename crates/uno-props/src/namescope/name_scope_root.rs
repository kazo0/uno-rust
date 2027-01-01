//! The namescope registry: one table per `(owner, NameScopeType)` (TREE-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/namescope/inc/NameScopeRoot.h
//!   winui@14364e6c src/dxaml/xcp/components/namescope/lib/NameScopeRoot.cpp
//!
//! WinUI's `NameScopeRoot` is owned by `CCoreServices` and keys its tables by the owner's
//! pointer and the `NameScopeType`. Here the root is thread-local (the core is single-threaded,
//! ADR 0003) and keys its tables by the owner's address while holding a weak reference to the
//! owner.
//!
//! WinUI needs no sweep: the destructor of the owner calls `RemoveNameScope` (`depends.cpp`). Here
//! the release of an object does not know the registry, so the entry of a dead owner stays until a
//! sweep removes it. A sweep runs when an insert finds the two maps at twice the number of entries
//! that were alive after the last one, plus [`SWEEP_SLACK`]; all sweeps together then cost in
//! proportion to the number of inserts. Every other operation looks at its own entry only and
//! treats it as absent when its owner is dead. An entry cannot be mistaken for one of a new object
//! at the same address: its weak reference keeps the memory of the dead object.

use std::collections::BTreeMap;

use uno_base::{Strong, Weak};
use crate::DependencyObject;

use super::NameScopeError;
use super::name_scope_table::NameScopeTable;
use super::standard_name_scope_table::StandardNameScopeTable;
use super::template_name_scope_table::TemplateNameScopeTable;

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

/// So many entries may come before a sweep even when nothing was alive after the last one.
const SWEEP_SLACK: usize = 64;

/// The per-thread table registry.
pub struct NameScopeRoot {
    tables: BTreeMap<(usize, NameScopeType), ScopeEntry>,
    /// Template member -> templated parent (both weak). WinUI's template expansion sets the
    /// templated parent and `IsTemplateNamescopeMember` on every instantiated member; until
    /// Phase 4, registering through a `TemplateNamescope` records the association here.
    template_members: BTreeMap<usize, (Weak<DependencyObject>, Weak<DependencyObject>)>,
    /// The number of entries in both maps at which the next insert sweeps.
    next_sweep: usize,
    /// How many entries sweeps and lookups have looked at, for the test of the cost.
    #[cfg(debug_assertions)]
    visited: u64,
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
            template_members: BTreeMap::new(),
            next_sweep: SWEEP_SLACK,
            #[cfg(debug_assertions)]
            visited: 0,
        }
    }

    /// Counts `entries` as looked at; nothing in a build without `debug_assertions`.
    fn visit(&mut self, entries: usize) {
        #[cfg(debug_assertions)]
        {
            self.visited += entries as u64;
        }
        #[cfg(not(debug_assertions))]
        let _ = entries;
    }

    /// Test access to [`Self::visit`]'s sum.
    #[cfg(debug_assertions)]
    #[doc(hidden)]
    pub fn peek_visited_entries(&self) -> u64 {
        self.visited
    }

    /// Test access to the number of entries in both maps, alive or dead, without a sweep.
    #[cfg(debug_assertions)]
    #[doc(hidden)]
    pub fn peek_entry_count(&self) -> usize {
        self.tables.len() + self.template_members.len()
    }

    fn owner_key(owner: &DependencyObject) -> usize {
        std::ptr::from_ref(owner) as usize
    }

    /// Drops tables whose owner has been released (`RemoveNameScope` on owner death) and
    /// template-member links that are no longer live. Tables and links hold weak references only,
    /// so nothing that is dropped here can run code that calls the registry again.
    fn prune_dead(&mut self) {
        self.visit(self.tables.len() + self.template_members.len());
        self.tables.retain(|_, entry| is_alive(&entry.owner));
        self.template_members.retain(|_, (member, parent)| is_alive(member) && is_alive(parent));
        self.next_sweep = 2 * (self.tables.len() + self.template_members.len()) + SWEEP_SLACK;
    }

    /// Called before an insert: the only place, beside the exact count, that sweeps.
    fn sweep_if_due(&mut self) {
        if self.tables.len() + self.template_members.len() >= self.next_sweep {
            self.prune_dead();
        }
    }

    /// `owner`'s table of `scope_type`, unless there is none or `owner` is being destroyed.
    fn live_table(
        &mut self,
        owner: &DependencyObject,
        scope_type: NameScopeType,
    ) -> Option<&mut dyn NameScopeTable> {
        self.visit(1);
        let entry = self.tables.get_mut(&(Self::owner_key(owner), scope_type))?;
        is_alive(&entry.owner).then_some(entry.table.as_mut())
    }

    fn ensure_table(
        &mut self,
        owner: &Strong<DependencyObject>,
        scope_type: NameScopeType,
    ) -> &mut dyn NameScopeTable {
        self.sweep_if_due();
        self.visit(1);
        let key = (Self::owner_key(owner), scope_type);
        let entry = self.tables.entry(key).or_insert_with(|| ScopeEntry {
            owner: owner.downgrade(),
            table: match scope_type {
                NameScopeType::StandardNameScope => Box::new(StandardNameScopeTable::new()),
                NameScopeType::TemplateNameScope => Box::new(TemplateNameScopeTable::new()),
            },
        });
        entry.table.as_mut()
    }

    /// `EnsureNameScope(owner, nullptr | templateContent)`: creates the owner's table if absent.
    pub fn ensure_name_scope(&mut self, owner: &Strong<DependencyObject>, scope_type: NameScopeType) {
        self.ensure_table(owner, scope_type);
    }

    /// Whether `owner` has a table of `scope_type` (`HasStandardNameScopeTable` for standard).
    pub fn has_name_scope(&mut self, owner: &DependencyObject, scope_type: NameScopeType) -> bool {
        self.live_table(owner, scope_type).is_some()
    }

    /// `SetNamedObject(name, owner, scope_type, element)`.
    pub fn register_name(
        &mut self,
        owner: &Strong<DependencyObject>,
        scope_type: NameScopeType,
        name: &str,
        element: &Strong<DependencyObject>,
    ) -> Result<(), NameScopeError> {
        self.ensure_table(owner, scope_type).register_name(name, element)
    }

    /// `ClearNamedObject` / `UnregisterName`: removes `name` from `owner`'s table.
    pub fn unregister_name(
        &mut self,
        owner: &DependencyObject,
        scope_type: NameScopeType,
        name: &str,
    ) -> bool {
        self.live_table(owner, scope_type).is_some_and(|table| table.unregister_name(name))
    }

    /// `GetNamedObjectIfExists`: resolves `name` in `owner`'s table.
    pub fn get_named_object(
        &mut self,
        owner: &DependencyObject,
        scope_type: NameScopeType,
        name: &str,
    ) -> Option<Strong<DependencyObject>> {
        self.live_table(owner, scope_type)?.try_get_element(name)
    }

    /// The name `element` is registered under in any live table.
    pub fn name_of(&mut self, element: &DependencyObject) -> Option<String> {
        self.visit(self.tables.len());
        self.tables
            .values()
            .filter(|entry| is_alive(&entry.owner))
            .find_map(|entry| entry.table.name_of(element))
    }

    /// Every live element registered in `owner`'s template namescope table.
    pub fn template_scope_elements(&mut self, owner: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        self.live_table(owner, NameScopeType::TemplateNameScope)
            .map(|table| table.elements())
            .unwrap_or_default()
    }

    /// `RemoveNameScope`: drops `owner`'s table of `scope_type`.
    pub fn remove_name_scope(
        &mut self,
        owner: &DependencyObject,
        scope_type: NameScopeType,
    ) -> bool {
        self.visit(1);
        self.tables
            .remove(&(Self::owner_key(owner), scope_type))
            .is_some_and(|entry| is_alive(&entry.owner))
    }

    /// Records `element` as a template member of `templated_parent`
    /// (`CDependencyObject::SetTemplatedParent` + `IsTemplateNamescopeMember`).
    pub fn set_templated_parent(
        &mut self,
        element: &Strong<DependencyObject>,
        templated_parent: &Strong<DependencyObject>,
    ) {
        self.sweep_if_due();
        self.visit(1);
        self.template_members.insert(
            Self::owner_key(element),
            (element.downgrade(), templated_parent.downgrade()),
        );
    }

    /// The templated parent of `element` when it is a template member.
    pub fn templated_parent(
        &mut self,
        element: &DependencyObject,
    ) -> Option<Strong<DependencyObject>> {
        self.visit(1);
        let (member, parent) = self.template_members.get(&Self::owner_key(element))?;
        is_alive(member).then(|| parent.upgrade())?
    }

    /// Number of live tables after pruning dead owners.
    pub fn scope_count(&mut self) -> usize {
        self.prune_dead();
        self.tables.len()
    }
}

/// Whether `object` still has a strong reference; an object that is being destroyed has none.
fn is_alive(object: &Weak<DependencyObject>) -> bool {
    object.upgrade().is_some()
}
