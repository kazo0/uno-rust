//! One entry in a namescope table (TREE-02, OBJM-09).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/namescope/lib/NameScopeTableEntry.h
//!   winui@14364e6c src/dxaml/xcp/components/namescope/lib/NameScopeTableEntry.cpp
//!
//! WinUI's entry is a tagged union over a strong reference, a weak reference and a deferred
//! element creator (`Tag::StrongRef`, `Tag::WeakRef`, `Tag::DeferredElementCreator`). Phase 2
//! registrations always hold the element weakly (OBJM-09: a name never keeps the element it
//! names alive); `TryGetElement` upgrades the weak reference and returns null once the element
//! has been released, which is WinUI's weak-ref path. Deferred elements (`x:Load`,
//! ElementStub) arrive with Phase 6.

use uno_base::{Strong, Weak};
use uno_props::DependencyObject;

/// A namescope table entry: a weak reference to the named element.
pub struct NameScopeTableEntry {
    element: Weak<DependencyObject>,
}

impl NameScopeTableEntry {
    /// Wraps a weak reference to `element` (`NameScopeTableEntry(weakref_ptr)`).
    pub fn new_weak(element: &Strong<DependencyObject>) -> Self {
        Self {
            element: element.downgrade(),
        }
    }

    /// Upgrades the entry (`NameScopeTableEntry::TryGetElement`): `None` once the element has
    /// been released.
    pub fn try_get_element(&self) -> Option<Strong<DependencyObject>> {
        self.element.upgrade()
    }
}
