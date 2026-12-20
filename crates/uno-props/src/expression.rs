//! Property expressions: the per-object expression map and the `PropertyExpression` trait (F-1).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!     (`UpdateEffectiveValue` -> `ClearThemeResource`, :1893-1894)
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/BindingExpression.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Store.cs
//!
//! A property can carry one value expression (a `ThemeResource` reference, a `TemplateBinding`,
//! a `Binding`). The expression lives in the object's expression map
//! (`DependencyObject::expressions`) beside the property store. A local `set_value` or
//! `clear_value` on that property detaches the expression first: the `Rc<dyn
//! PropertyExpression>` is copied out, removed from the map and `on_detach` is called with no
//! borrow held (ADR 0003). An expression's own write reports [`PropertyExpression::is_own_write`]
//! and leaves itself attached.

use std::rc::Rc;

use uno_meta::metadata_api::PropertyIndex;

use crate::dependency_object::DependencyObject;
use crate::theming::Theme;

/// A value expression attached to one property of a [`DependencyObject`].
pub trait PropertyExpression {
    /// Called once when a local write or clear detaches this expression, before the store
    /// mutates.
    fn on_detach(&self) {}
    /// Called when the owning object's effective theme changes.
    fn on_theme_changed(&self, _theme: Theme) {}
    /// Called when the owning object enters the live tree.
    fn on_enter(&self) {}
    /// Called when the owning object leaves the live tree.
    fn on_leave(&self) {}
    /// True while this expression itself is writing its property, so the store does not detach
    /// it (`isOwnWrite` guard).
    fn is_own_write(&self) -> bool {
        false
    }
    /// True when a local `set_value` on the property goes through this expression instead of
    /// detaching it (WinUI `BindingExpressionBase::GetCanSetValue`: a TwoWay binding). A
    /// `clear_value` still detaches.
    fn can_set_value(&self) -> bool {
        false
    }
    /// The concrete expression, for an owner crate that chains its own expressions on one
    /// property (the `ThemeResource` references of several base levels).
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }
}

impl DependencyObject {
    /// Attaches `expression` to `property`, replacing any previous expression (whose `on_detach`
    /// runs after the map borrow ends).
    pub fn set_expression(&self, property: PropertyIndex, expression: Rc<dyn PropertyExpression>) {
        let old = self.expressions.borrow_mut().insert(property, expression);
        if let Some(old) = old {
            old.on_detach();
        }
    }

    /// Removes and returns the expression attached to `property` without calling `on_detach`.
    pub fn take_expression(&self, property: PropertyIndex) -> Option<Rc<dyn PropertyExpression>> {
        self.expressions.borrow_mut().remove(&property)
    }

    /// The expression attached to `property`, if any.
    pub fn expression(&self, property: PropertyIndex) -> Option<Rc<dyn PropertyExpression>> {
        self.expressions.borrow().get(&property).cloned()
    }

    /// Whether `property` currently carries an expression.
    pub fn has_expression(&self, property: PropertyIndex) -> bool {
        self.expressions.borrow().contains_key(&property)
    }

    /// Number of expressions attached to this object.
    pub fn expression_count(&self) -> usize {
        self.expressions.borrow().len()
    }

    /// Detaches the expression on `property` (WinUI `ClearThemeResource`): copies the `Rc` out,
    /// removes it and calls `on_detach` with no borrow held. An expression whose own write is in
    /// progress (`is_own_write`) stays attached and returns `false`.
    pub fn detach_expression(&self, property: PropertyIndex) -> bool {
        let Some(expression) = self.expression(property) else {
            return false;
        };
        if expression.is_own_write() {
            return false;
        }
        self.expressions.borrow_mut().remove(&property);
        expression.on_detach();
        true
    }

    /// Every attached expression, copied out so callbacks run with no map borrow held.
    pub fn expressions_snapshot(&self) -> Vec<Rc<dyn PropertyExpression>> {
        self.expressions.borrow().values().cloned().collect()
    }
}

/// Calls `on_enter` on every expression attached to `object` (snapshot first, no borrow held).
pub fn on_enter_all(object: &DependencyObject) {
    for expression in object.expressions_snapshot() {
        expression.on_enter();
    }
}

/// Calls `on_leave` on every expression attached to `object`.
pub fn on_leave_all(object: &DependencyObject) {
    for expression in object.expressions_snapshot() {
        expression.on_leave();
    }
}

/// Calls `on_theme_changed` on every expression attached to `object`.
pub fn on_theme_changed_all(object: &DependencyObject, theme: Theme) {
    for expression in object.expressions_snapshot() {
        expression.on_theme_changed(theme);
    }
}
