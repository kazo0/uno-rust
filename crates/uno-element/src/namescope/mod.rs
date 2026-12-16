//! Name scopes (TREE-02): the per-thread registry, standard (page/UserControl) tables and
//! `FrameworkElement::find_name` lookup.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/dll/xcpcore_namescope.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/NameScope.cs
//!
//! WinUI's `CCoreServices` keeps one `NameScopeRoot` and exposes `SetNamedObject` /
//! `GetNamedObject` / `ClearNamedObject` on it. Here the root is the thread-local `ROOT` and
//! these functions are those entry points. `TryGetElementByName` is [`find_name`]: a template
//! member resolves through its templated parent's template table, and any other element walks
//! parents to the nearest standard namescope owner
//! (`GetAdjustedReferenceObjectAndNamescopeType`). Uno's `NameScope` is the managed wrapper over
//! the same table: weak references, exact case-sensitive string keys.

pub mod name_scope_root;
pub mod name_scope_table;
pub mod name_scope_table_entry;
pub mod standard_name_scope_table;

use std::cell::RefCell;
use std::fmt;

use uno_base::Strong;
use uno_props::DependencyObject;

pub use name_scope_root::{NameScopeRoot, NameScopeType};
pub use name_scope_table::NameScopeTable;
pub use name_scope_table_entry::NameScopeTableEntry;
pub use standard_name_scope_table::StandardNameScopeTable;

/// Why a name could not be registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameScopeError {
    /// The name is already registered to a different element in this scope (WinUI's
    /// `AG_E_PARSER_DUPLICATE_NAME`: "The name already exists in the tree: %0.").
    DuplicateName(String),
}

impl fmt::Display for NameScopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NameScopeError::DuplicateName(name) => {
                write!(f, "The name already exists in the tree: {name}.")
            }
        }
    }
}

impl std::error::Error for NameScopeError {}

thread_local! {
    static ROOT: RefCell<NameScopeRoot> = RefCell::new(NameScopeRoot::new());
}

/// Runs `f` with this thread's namescope registry.
pub(crate) fn with_root<R>(f: impl FnOnce(&mut NameScopeRoot) -> R) -> R {
    ROOT.with(|root| f(&mut root.borrow_mut()))
}

/// Ensures `owner` owns a standard namescope table (`EnsureNameScope(owner, nullptr)`).
pub fn ensure_name_scope(owner: &Strong<DependencyObject>) {
    with_root(|root| root.ensure_standard_name_scope(owner));
}

/// Registers `name` -> `element` in `owner`'s standard namescope (`SetNamedObject`).
pub fn register_name(
    owner: &Strong<DependencyObject>,
    name: &str,
    element: &Strong<DependencyObject>,
) -> Result<(), NameScopeError> {
    with_root(|root| root.register_name(owner, name, element))
}

/// Removes `name` from `owner`'s standard namescope (`ClearNamedObject`); returns whether an
/// entry was removed.
pub fn unregister_name(owner: &DependencyObject, name: &str) -> bool {
    with_root(|root| root.unregister_name(owner, name))
}

/// Removes `owner`'s standard namescope table (`RemoveNameScope`); returns whether one existed.
pub fn remove_name_scope(owner: &DependencyObject) -> bool {
    with_root(|root| root.remove_name_scope(owner))
}

/// Number of live namescope tables on this thread after pruning tables whose owner has died.
pub fn scope_count() -> usize {
    with_root(|root| root.scope_count())
}

/// `CCoreServices::TryGetElementByName`: resolves `name` from `element`.
pub(crate) fn find_name(
    element: &DependencyObject,
    name: &str,
) -> Option<Strong<DependencyObject>> {
    if name.is_empty() {
        return None;
    }
    with_root(|root| {
        if root.has_standard_name_scope(element) {
            return root.get_named_object(element, name);
        }
        let mut parent = element.parent();
        while let Some(current) = parent {
            if root.has_standard_name_scope(&current) {
                return root.get_named_object(&current, name);
            }
            parent = current.parent();
        }
        None
    })
}
