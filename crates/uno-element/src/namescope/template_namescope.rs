//! Template namescope helper (TREE-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/TemplateNamescope.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/TemplateNamescope.h
//!
//! WinUI's `NameScopeHelper` registers a template's names into the template table of its
//! owner (the templated parent) through `CCoreServices::SetNamedObject`. `TemplateNamescope` is
//! that helper: `new` ensures the owner's template table and `register_name` registers into
//! it. WinUI's template expansion marks every instantiated member as a template member (its
//! templated parent plus `IsTemplateNamescopeMember`); until that expansion lands in Phase 4,
//! registering an element here marks it as a member of this owner so
//! `FrameworkElement::find_name` resolves it through the template table.

use uno_base::{Strong, Weak};
use uno_props::DependencyObject;

use super::name_scope_root::NameScopeType;
use super::{NameScopeError, with_root};

/// A template namescope for one templated parent.
pub struct TemplateNamescope {
    owner: Weak<DependencyObject>,
}

impl TemplateNamescope {
    /// Creates the template namescope for `owner` (the templated parent), ensuring its
    /// template table exists (`EnsureNameScope(owner, templateContent)`).
    pub fn new(owner: &Strong<DependencyObject>) -> Self {
        with_root(|root| root.ensure_name_scope(owner, NameScopeType::TemplateNameScope));
        Self {
            owner: owner.downgrade(),
        }
    }

    /// The templated parent this scope belongs to, or `None` once it has been released.
    pub fn owner(&self) -> Option<Strong<DependencyObject>> {
        self.owner.upgrade()
    }

    /// Registers `name` -> `element` in this template instance's table
    /// (`NameScopeHelper::RegisterName`) and marks `element` as a member of this template
    /// instance.
    pub fn register_name(
        &self,
        name: &str,
        element: &Strong<DependencyObject>,
    ) -> Result<(), NameScopeError> {
        let Some(owner) = self.owner.upgrade() else {
            return Err(NameScopeError::OwnerReleased);
        };
        with_root(|root| {
            let result = root.register_name(&owner, NameScopeType::TemplateNameScope, name, element);
            if result.is_ok() {
                root.set_templated_parent(element, &owner);
            }
            result
        })
    }

    /// Removes `name` from this template instance's table (`UnregisterName`).
    pub fn unregister_name(&self, name: &str) -> bool {
        let Some(owner) = self.owner.upgrade() else {
            return false;
        };
        with_root(|root| root.unregister_name(&owner, NameScopeType::TemplateNameScope, name))
    }

    /// Resolves `name` in this template instance's table.
    pub fn find_name(&self, name: &str) -> Option<Strong<DependencyObject>> {
        let owner = self.owner.upgrade()?;
        with_root(|root| root.get_named_object(&owner, NameScopeType::TemplateNameScope, name))
    }
}
