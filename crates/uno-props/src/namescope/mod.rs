//! Name scopes (TREE-02): the per-thread registry, standard (page/UserControl) and template
//! tables, and `FrameworkElement::find_name` lookup.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/dll/xcpcore_namescope.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/NameScope.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Namescope.cs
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
pub mod template_name_scope_table;
pub mod template_namescope;

use std::cell::RefCell;
use std::fmt;

use uno_base::Strong;
use crate::DependencyObject;

pub use name_scope_root::{NameScopeRoot, NameScopeType};
pub use name_scope_table::NameScopeTable;
pub use name_scope_table_entry::NameScopeTableEntry;
pub use standard_name_scope_table::StandardNameScopeTable;
pub use template_name_scope_table::TemplateNameScopeTable;
pub use template_namescope::TemplateNamescope;

/// Why a name could not be registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameScopeError {
    /// The name is already registered to a different element in this scope (WinUI's
    /// `AG_E_PARSER_DUPLICATE_NAME`: "The name already exists in the tree: %0.").
    DuplicateName(String),
    /// The namescope owner has been released; a `TemplateNamescope` can no longer reach its
    /// table.
    OwnerReleased,
}

impl fmt::Display for NameScopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NameScopeError::DuplicateName(name) => {
                write!(f, "The name already exists in the tree: {name}.")
            }
            NameScopeError::OwnerReleased => f.write_str("the namescope owner has been released"),
        }
    }
}

impl std::error::Error for NameScopeError {}

thread_local! {
    // Thread end: both kinds of table have names and weak references.
    static ROOT: RefCell<NameScopeRoot> = RefCell::new(NameScopeRoot::new());
}

/// Runs `f` with this thread's namescope registry.
pub(crate) fn with_root<R>(f: impl FnOnce(&mut NameScopeRoot) -> R) -> R {
    ROOT.with(|root| f(&mut root.borrow_mut()))
}

/// Ensures `owner` owns a standard namescope table (`EnsureNameScope(owner, nullptr)`).
pub fn ensure_name_scope(owner: &Strong<DependencyObject>) {
    with_root(|root| root.ensure_name_scope(owner, NameScopeType::StandardNameScope));
}

/// Registers `name` -> `element` in `owner`'s standard namescope (`SetNamedObject`).
pub fn register_name(
    owner: &Strong<DependencyObject>,
    name: &str,
    element: &Strong<DependencyObject>,
) -> Result<(), NameScopeError> {
    with_root(|root| {
        root.register_name(owner, NameScopeType::StandardNameScope, name, element)
    })
}

/// Removes `name` from `owner`'s standard namescope (`ClearNamedObject`); returns whether an
/// entry was removed.
pub fn unregister_name(owner: &DependencyObject, name: &str) -> bool {
    with_root(|root| root.unregister_name(owner, NameScopeType::StandardNameScope, name))
}

/// Removes `owner`'s standard namescope table (`RemoveNameScope`); returns whether one existed.
pub fn remove_name_scope(owner: &DependencyObject) -> bool {
    with_root(|root| root.remove_name_scope(owner, NameScopeType::StandardNameScope))
}

/// Number of live namescope tables on this thread after pruning tables whose owner has died.
pub fn scope_count() -> usize {
    with_root(|root| root.scope_count())
}

/// Test access: entries that sweeps and lookups of this thread's registry have looked at so far.
#[cfg(debug_assertions)]
#[doc(hidden)]
pub fn peek_visited_entries() -> u64 {
    with_root(|root| root.peek_visited_entries())
}

/// Test access: entries in this thread's registry, alive or dead, without a sweep.
#[cfg(debug_assertions)]
#[doc(hidden)]
pub fn peek_entry_count() -> usize {
    with_root(|root| root.peek_entry_count())
}

/// The templated parent of `element` when it is a template namescope member
/// (`CDependencyObject::GetTemplatedParent`), else `None`.
pub fn templated_parent(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_root(|root| root.templated_parent(element))
}

/// Every live element registered in `owner`'s template namescope (the named template members,
/// including non-visual ones such as a Grid's `ColumnDefinition`s).
pub fn template_scope_elements(owner: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    with_root(|root| root.template_scope_elements(owner))
}

/// Records `element` as a template member of `templated_parent` (WinUI template expansion sets
/// the templated parent on every instantiated member, not only the named ones).
pub fn set_templated_parent(
    element: &Strong<DependencyObject>,
    templated_parent: &Strong<DependencyObject>,
) {
    with_root(|root| root.set_templated_parent(element, templated_parent));
}

/// Removes `owner`'s template namescope table (`RemoveNameScope(owner, TemplateNameScope)`),
/// used when a control's template child is removed; returns whether one existed.
pub fn remove_template_name_scope(owner: &DependencyObject) -> bool {
    with_root(|root| root.remove_name_scope(owner, NameScopeType::TemplateNameScope))
}

/// `GetNamedObject(name, owner, TemplateNameScope)`: resolves `name` in `owner`'s template
/// namescope without creating one (`CControl::GetTemplateChild`).
pub fn find_template_name(owner: &DependencyObject, name: &str) -> Option<Strong<DependencyObject>> {
    if name.is_empty() {
        return None;
    }
    with_root(|root| root.get_named_object(owner, NameScopeType::TemplateNameScope, name))
}

/// The `x:Name` of `object`. In WinUI every `DependencyObject` stores it (`DependencyObject_Name`);
/// here only a `FrameworkElement` and a few others have a `Name` property, so for the rest (a
/// `FlyoutBase`) the namescope is the one place that knows it.
// ponytail: searches every table; give DependencyObject a name slot if this gets a hot caller.
pub fn name_of(object: &DependencyObject) -> Option<String> {
    with_root(|root| root.name_of(object))
}

/// `CCoreServices::TryGetElementByName`: resolves `name` from `element`.
pub fn find_name(
    element: &DependencyObject,
    name: &str,
) -> Option<Strong<DependencyObject>> {
    if name.is_empty() {
        return None;
    }
    with_root(|root| {
        let is_standard_owner = root.has_name_scope(element, NameScopeType::StandardNameScope);
        // GetAdjustedReferenceObjectAndNamescopeType, case 1: a template member that is not
        // itself a standard namescope owner resolves through its templated parent's template
        // table (a UserControl inside a template still uses its own standard scope).
        if !is_standard_owner
            && let Some(templated_parent) = root.templated_parent(element)
        {
            return root.get_named_object(
                &templated_parent,
                NameScopeType::TemplateNameScope,
                name,
            );
        }
        // Case 2: walk parents to the nearest standard namescope owner.
        if is_standard_owner {
            return root.get_named_object(element, NameScopeType::StandardNameScope, name);
        }
        let mut parent = element.parent();
        while let Some(current) = parent {
            if root.has_name_scope(&current, NameScopeType::StandardNameScope) {
                return root.get_named_object(&current, NameScopeType::StandardNameScope, name);
            }
            parent = current.parent();
        }
        None
    })
}
