//! `BindingExpression` (BIND-01): attaches a `Binding` to one target property, resolves its
//! effective source, evaluates the path through a [`PropertyPathListener`] and writes the result
//! to the target at Local precedence.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BindingExpression_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BindingExpression_Partial.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Binder.cs
//! Implements: Microsoft.UI.Xaml.Data.BindingExpression
//!
//! The expression lives in the target's F-1 expression map: its own Local write reports
//! `is_own_write`, so the store does not detach it, and any other local set detaches it
//! (`on_detach` disconnects everything). Activation runs when the binding is set
//! (`OnAttach`) and again on live Enter (`on_enter`), which re-resolves sources that depend on
//! the tree. A `DataContext` source follows the target's inherited `DataContext` through a
//! property observer (`DataContextChanged`).
//!
//! State is `Cell`/`RefCell` fields read and written in short scopes: no borrow is held while
//! the listener, a source, a converter or the target store runs (ADR 0003). Callbacks reach the
//! expression through a small integer id in a thread-local registry, never a raw pointer.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::rc::{Rc, Weak as RcWeak};

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from, property_info};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_DATACONTEXT, TYPE_FRAMEWORKELEMENT};
use uno_props::{DependencyObject, PropertyChange, PropertyExpression, Value};

use crate::binding::{Binding, BindingMode};
use crate::bindable_object::BindingSource;
use crate::property_path_listener::PropertyPathListener;

/// WinUI `BEState`: which direction the expression is currently transferring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BeState {
    Normal,
    SettingTarget,
}

/// Where the effective source came from (`EffectiveSourceType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EffectiveSourceType {
    None,
    BindingSource,
    DataContext,
}

thread_local! {
    static EXPRESSIONS: RefCell<BTreeMap<u64, RcWeak<BindingExpression>>> =
        const { RefCell::new(BTreeMap::new()) };
    static NEXT_EXPRESSION: Cell<u64> = const { Cell::new(1) };
}

fn lookup(ctx: *mut c_void) -> Option<Rc<BindingExpression>> {
    let id = ctx as usize as u64;
    EXPRESSIONS.with(|map| map.borrow().get(&id).and_then(RcWeak::upgrade))
}

fn listener_changed(ctx: *mut c_void, value: Option<&Value>) {
    if let Some(expression) = lookup(ctx) {
        expression.source_changed(value.cloned());
    }
}

extern "C" fn data_context_changed(
    ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    if let Some(expression) = lookup(ctx) {
        expression.data_context_changed();
    }
}

/// A `Binding` attached to one property of one target.
pub struct BindingExpression {
    id: u64,
    binding: Strong<DependencyObject>,
    target: Weak<DependencyObject>,
    property: PropertyIndex,
    state: Cell<BeState>,
    attached: Cell<bool>,
    source_type: Cell<EffectiveSourceType>,
    listener: RefCell<Option<Rc<PropertyPathListener>>>,
    /// Observer token on the target's `DataContext` (0 when not listening).
    data_context_token: Cell<u64>,
    /// True while the expression itself re-points the listener (initial evaluation and
    /// DataContext changes): a OneTime binding transfers only then.
    refreshing: Cell<bool>,
}

impl BindingExpression {
    /// The `Binding` this expression evaluates (`BindingExpression.ParentBinding`).
    pub fn parent_binding(&self) -> &Strong<DependencyObject> {
        &self.binding
    }

    /// The target object, while it is alive.
    pub fn target(&self) -> Option<Strong<DependencyObject>> {
        self.target.upgrade()
    }

    /// The target property.
    pub fn target_property(&self) -> PropertyIndex {
        self.property
    }

    /// `BindingExpression.DataItem`: the effective source, if any.
    pub fn data_item(&self) -> Option<BindingSource> {
        let listener = self.listener.borrow().clone()?;
        listener.source()
    }

    fn mode(&self) -> BindingMode {
        Binding::mode(&self.binding)
    }

    /// `OnAttach`: resolve the effective source, connect the listener and transfer once.
    fn attach(self: &Rc<Self>) {
        let Some(target) = self.target.upgrade() else {
            return;
        };
        self.attached.set(true);
        let listener = match PropertyPathListener::from_path(
            &Binding::path(&self.binding),
            listener_changed,
            self.id as usize as *mut c_void,
        ) {
            Ok(listener) => listener,
            Err(_) => {
                // A malformed path never resolves: the target takes its default.
                self.write_target(&target, target.default_value_for(self.property));
                return;
            }
        };
        *self.listener.borrow_mut() = Some(listener);
        self.calculate_effective_source(&target);
    }

    /// `CalculateEffectiveSource` + `ConnectToEffectiveSource`.
    fn calculate_effective_source(self: &Rc<Self>, target: &Strong<DependencyObject>) {
        if let Some(source) = Binding::source(&self.binding) {
            self.source_type.set(EffectiveSourceType::BindingSource);
            self.stop_listening_for_data_context(target);
            self.set_listener_source(BindingSource::from_value(&source));
            return;
        }
        self.source_type.set(EffectiveSourceType::DataContext);
        self.listen_for_data_context(target);
        let data_context = self.data_context(target);
        self.set_listener_source(data_context.as_ref().and_then(BindingSource::from_value));
    }

    fn set_listener_source(&self, source: Option<BindingSource>) {
        let Some(listener) = self.listener.borrow().clone() else {
            return;
        };
        self.refreshing.set(true);
        listener.set_source(source);
        self.refreshing.set(false);
    }

    /// The target's effective `DataContext` (`GetDataContext`). A binding on `DataContext`
    /// itself reads the parent's, so it does not bind to its own result.
    fn data_context(&self, target: &DependencyObject) -> Option<Value> {
        let data_context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
        if !is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), target.type_index()) {
            return None;
        }
        let value = if self.property == data_context {
            target.parent()?.get_value(data_context)
        } else {
            target.get_value(data_context)
        };
        match value {
            Value::Null => None,
            value => Some(value),
        }
    }

    fn data_context_owner(&self, target: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
        if !is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), target.type_index()) {
            return None;
        }
        if self.property == PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT) {
            target.parent()
        } else {
            Some(target.clone())
        }
    }

    fn listen_for_data_context(&self, target: &Strong<DependencyObject>) {
        self.stop_listening_for_data_context(target);
        let Some(owner) = self.data_context_owner(target) else {
            return;
        };
        let token = owner.register_property_changed_callback(
            PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
            data_context_changed,
            self.id as usize as *mut c_void,
        );
        self.data_context_token.set(token);
    }

    fn stop_listening_for_data_context(&self, target: &Strong<DependencyObject>) {
        let token = self.data_context_token.replace(0);
        if token == 0 {
            return;
        }
        if let Some(owner) = self.data_context_owner(target) {
            owner.unregister_property_changed_callback(
                PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
                token,
            );
        }
    }

    /// `DataContextChanged`: re-point the listener at the new DataContext when it changed.
    fn data_context_changed(&self) {
        if !self.attached.get() || self.source_type.get() != EffectiveSourceType::DataContext {
            return;
        }
        let Some(target) = self.target.upgrade() else {
            return;
        };
        let new_source = self.data_context(&target);
        let current = self.listener.borrow().clone().and_then(|listener| listener.source());
        let new_source = new_source.as_ref().and_then(BindingSource::from_value);
        let same = match (&current, &new_source) {
            (Some(a), Some(b)) => a.same(b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.set_listener_source(new_source);
        }
    }

    /// `SourceChanged` / `UpdateTarget`: the listener delivered a new leaf value.
    fn source_changed(&self, value: Option<Value>) {
        if !self.attached.get() || self.state.get() != BeState::Normal {
            return;
        }
        // A OneTime binding transfers on activation and DataContext changes only.
        if self.mode() == BindingMode::OneTime && !self.refreshing.get() {
            return;
        }
        let Some(target) = self.target.upgrade() else {
            return;
        };
        let converted = match value {
            Some(value) => self.convert_to_target(&target, value),
            None => target.default_value_for(self.property),
        };
        self.write_target(&target, converted);
    }

    /// `ConvertToTarget`: a value valid for the target property passes; otherwise the target
    /// takes its default.
    fn convert_to_target(&self, target: &DependencyObject, value: Value) -> Value {
        if value_fits(&value, self.property) {
            value
        } else {
            target.default_value_for(self.property)
        }
    }

    /// Writes the target at Local with the own-write guard held (`RefreshExpression`).
    fn write_target(&self, target: &DependencyObject, value: Value) {
        self.state.set(BeState::SettingTarget);
        let _ = target.set_value(self.property, value);
        self.state.set(BeState::Normal);
    }

    /// `OnDetach`: disconnect the listener and every observer.
    fn disconnect(&self) {
        self.attached.set(false);
        if let Some(target) = self.target.upgrade() {
            self.stop_listening_for_data_context(&target);
        }
        let listener = self.listener.borrow_mut().take();
        if let Some(listener) = listener {
            listener.stop();
        }
    }
}

impl PropertyExpression for BindingExpression {
    fn on_detach(&self) {
        self.disconnect();
        EXPRESSIONS.with(|map| {
            map.borrow_mut().remove(&self.id);
        });
    }

    fn on_enter(&self) {
        // Re-resolve tree-dependent sources on live Enter (ARCHITECTURE §2).
        let Some(expression) = lookup(self.id as usize as *mut c_void) else {
            return;
        };
        let Some(target) = self.target.upgrade() else {
            return;
        };
        if !self.attached.get() {
            expression.attach();
        } else if self.source_type.get() == EffectiveSourceType::DataContext {
            expression.listen_for_data_context(&target);
            expression.data_context_changed();
        }
    }

    fn is_own_write(&self) -> bool {
        self.state.get() == BeState::SettingTarget
    }
}

impl Drop for BindingExpression {
    fn drop(&mut self) {
        EXPRESSIONS.with(|map| {
            map.borrow_mut().remove(&self.id);
        });
    }
}

/// Whether `value` can be stored in `property` without conversion (`IsInstanceOfType`).
fn value_fits(value: &Value, property: PropertyIndex) -> bool {
    let Some(info) = property_info(property) else {
        return true;
    };
    crate::dynamic_value_converter::is_instance_of(value, info.value_kind(), info.value_type())
}

/// Attaches `binding` to `property` of `target` (`FrameworkElement.SetBinding` /
/// `BindingOperations.SetBinding`), replacing any expression already on the property, and
/// transfers the initial value.
pub fn set_binding(
    target: &Strong<DependencyObject>,
    property: PropertyIndex,
    binding: &Strong<DependencyObject>,
) -> Rc<BindingExpression> {
    let id = NEXT_EXPRESSION.with(|next| {
        let id = next.get();
        next.set(id.wrapping_add(1));
        id
    });
    let expression = Rc::new(BindingExpression {
        id,
        binding: binding.clone(),
        target: target.downgrade(),
        property,
        state: Cell::new(BeState::Normal),
        attached: Cell::new(false),
        source_type: Cell::new(EffectiveSourceType::None),
        listener: RefCell::new(None),
        data_context_token: Cell::new(0),
        refreshing: Cell::new(false),
    });
    EXPRESSIONS.with(|map| {
        map.borrow_mut().insert(id, Rc::downgrade(&expression));
    });
    target.set_expression(property, expression.clone());
    expression.attach();
    expression
}

/// The binding expression attached to `property` of `target`
/// (`FrameworkElement.GetBindingExpression`).
pub fn get_binding_expression(
    target: &DependencyObject,
    property: PropertyIndex,
) -> Option<Rc<BindingExpression>> {
    // ponytail: linear scan of the live expressions; key by (target, property) if it shows up
    // in a profile.
    let expressions: Vec<Rc<BindingExpression>> = EXPRESSIONS.with(|map| {
        map.borrow().values().filter_map(RcWeak::upgrade).collect()
    });
    expressions.into_iter().find(|expression| {
        expression.property == property
            && expression
                .target
                .upgrade()
                .is_some_and(|candidate| std::ptr::eq(&*candidate, target))
            && target.has_expression(property)
    })
}
