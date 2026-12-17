//! `Microsoft.UI.Xaml.Data.BindingOperations` (BIND-01): the static `SetBinding` entry point.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BindingExpression_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Data/BindingOperations.cs
//! Implements: Microsoft.UI.Xaml.Data.BindingOperations
//!
//! `BindingOperations.SetBinding(target, dp, binding)` is the non-FrameworkElement form of
//! `FrameworkElement.SetBinding`; both attach a `BindingExpression` through
//! [`crate::binding_expression::set_binding`].

use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_props::DependencyObject;

use crate::binding_expression::{BindingExpression, set_binding};

/// Entry points for `BindingOperations`.
pub struct BindingOperations;

impl BindingOperations {
    /// `BindingOperations.SetBinding`: attaches `binding` to `property` of `target`,
    /// replacing any expression already on the property.
    pub fn set_binding(
        target: &Strong<DependencyObject>,
        property: PropertyIndex,
        binding: &Strong<DependencyObject>,
    ) -> Rc<BindingExpression> {
        set_binding(target, property, binding)
    }
}
