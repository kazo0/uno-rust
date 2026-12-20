//! `{TemplateBinding}`: a template member property that follows a templated-parent property
//! (TMPL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Control.cpp (SubscribeToPropertyChanges / RemoveTemplateBinding / RefreshTemplateBindings :460-520, :880-960)
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/TemplateBindingExtension.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TemplateBindingExpression.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Data/TemplateBinding.cs
//! Implements: Microsoft.UI.Xaml.Data.TemplateBinding
//!
//! WinUI keeps the subscriptions on the templated parent (`CControl::m_propertySubscriptions`):
//! when a source property changes, every subscribed target is written with the template-bound
//! flag (`set_template_bound`). A subscription lives while its target property is still
//! template-bound (`IsPropertyTemplateBound`): an explicit local set or a clear removes the flag
//! (WinUI `SetValue` -> `RemoveTemplateBinding`), which stops it. A write at a style level does
//! not: the binding takes no slot in the F-1 expression map, so a style's `{ThemeResource}`
//! reference on the same property (`NavigationViewItemPresenter`'s `Foreground` under
//! `{TemplateBinding Foreground}`) neither evicts it nor is evicted by it. A binding whose source property is not
//! on the templated parent's type records `TemplateBindingUnresolved` in strict mode (D-06) and
//! attaches nothing.
//!
//! The `TemplateBinding` object itself (`{TemplateBinding Property}` as a `Setter.Value`) holds
//! the source property; a style applied to a template member attaches the same expression
//! (completing the RES-03 setter-value matrix).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::TYPE_TEMPLATEBINDING;
use uno_props::diagnostics::{DiagnosticKind, record};
use uno_props::{ClassVTable, DependencyObject, PropertyChange};

use crate::control::ControlData;
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

/// One `TargetPropertySubscription` on the templated parent.
pub(crate) struct Subscription {
    source_property: PropertyIndex,
    target: Weak<DependencyObject>,
    target_property: PropertyIndex,
}

impl Subscription {
    /// The target, while it is alive and its property still template-bound.
    fn live_target(&self) -> Option<Strong<DependencyObject>> {
        self.target
            .upgrade()
            .filter(|target| is_template_bound(target, self.target_property))
    }
}

/// `CControl::SetTemplateBinding` + the initial refresh: binds `target.target_property` to
/// `templated_parent.source_property` and pushes the current value. Returns whether the
/// binding was attached.
pub(crate) fn attach(
    templated_parent: &DependencyObject,
    target: &Strong<DependencyObject>,
    target_property: PropertyIndex,
    source_property: PropertyIndex,
) -> bool {
    let Ok(value) = templated_parent.try_get_value(source_property) else {
        record(
            DiagnosticKind::TemplateBindingUnresolved,
            target,
            Some(target_property),
            &source_property.0.to_string(),
            "the TemplateBinding source property is not on the templated parent's type",
        );
        return false;
    };
    if templated_parent
        .class_data::<ControlData, _>(|_| ())
        .is_none()
    {
        return false;
    }
    templated_parent.class_data_mut::<ControlData, _>(|data| {
        // Drop dead subscriptions and any earlier one on this target property, which the
        // template-bound flag set below would otherwise revive (`RemoveTemplateBinding`).
        data.template_bindings.retain(|subscription| {
            subscription.live_target().is_some_and(|other| {
                !(std::ptr::eq(&*other, &**target) && subscription.target_property == target_property)
            })
        });
        data.template_bindings.push(Subscription {
            source_property,
            target: target.downgrade(),
            target_property,
        });
    });
    // `RefreshTemplateBindings(All)`; a refused write leaves the target as it was.
    let _ = target.set_template_bound(target_property, value);
    true
}

/// Whether `target.property` currently follows a TemplateBinding (`IsPropertyTemplateBound`).
pub(crate) fn is_template_bound(target: &DependencyObject, property: PropertyIndex) -> bool {
    target.read_local_value(property) == uno_props::LocalValue::TemplateBound
}

/// `CControl` source-property change: pushes the new value to every live subscription of
/// `change.property`. The list is snapshotted first, so a target callback that sets properties
/// on the templated parent re-enters safely (T-04-28, ADR 0003).
pub(crate) fn on_source_changed(templated_parent: &DependencyObject, change: &PropertyChange) {
    let targets: Vec<(Strong<DependencyObject>, PropertyIndex)> = templated_parent
        .class_data::<ControlData, _>(|data| {
            data.template_bindings
                .iter()
                .filter(|subscription| subscription.source_property == change.property)
                .filter_map(|subscription| {
                    subscription
                        .live_target()
                        .map(|target| (target, subscription.target_property))
                })
                .collect()
        })
        .unwrap_or_default();
    for (target, property) in targets {
        let _ = target.set_template_bound(property, change.new_value.clone());
    }
}

/// Drops every subscription (the template child was removed).
pub(crate) fn clear(templated_parent: &DependencyObject) {
    let removed = templated_parent
        .class_data_mut::<ControlData, _>(|data| std::mem::take(&mut data.template_bindings))
        .unwrap_or_default();
    drop(removed);
}

/// Class data of a `TemplateBinding` markup object: its source `Property`.
struct TemplateBindingData {
    property: Option<PropertyIndex>,
}

pub(crate) static TEMPLATE_BINDING_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TEMPLATEBINDING),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_template_binding),
    ..ClassVTable::EMPTY
};

fn create_template_binding(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &TEMPLATE_BINDING_VTABLE);
    object.set_class_data(TemplateBindingData { property: None });
    object
}

/// Entry points for `Microsoft.UI.Xaml.Data.TemplateBinding` (`{TemplateBinding Property}`).
pub struct TemplateBinding;

impl TemplateBinding {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TEMPLATE_BINDING_VTABLE
    }

    /// `{TemplateBinding property}`.
    pub fn create(property: PropertyIndex) -> Strong<DependencyObject> {
        let object = create_template_binding(TypeIndex(TYPE_TEMPLATEBINDING));
        object.class_data_mut::<TemplateBindingData, _>(|data| data.property = Some(property));
        object
    }

    /// `TemplateBinding.Property`: the templated-parent property it follows.
    pub fn property(template_binding: &DependencyObject) -> Option<PropertyIndex> {
        template_binding
            .class_data::<TemplateBindingData, _>(|data| data.property)
            .flatten()
    }

    /// Attaches a `TemplateBinding`-valued setter to a template member: `element.property`
    /// follows its templated parent's source property. An element that is not a template
    /// member, or a binding with no `Property`, records `TemplateBindingUnresolved` in strict
    /// mode and does nothing.
    pub fn attach_to(
        element: &Strong<DependencyObject>,
        property: PropertyIndex,
        template_binding: &DependencyObject,
    ) -> bool {
        let source = Self::property(template_binding);
        let templated_parent = uno_props::namescope::templated_parent(element);
        match (source, templated_parent) {
            (Some(source), Some(templated_parent)) => {
                attach(&templated_parent, element, property, source)
            }
            _ => {
                record(
                    DiagnosticKind::TemplateBindingUnresolved,
                    element,
                    Some(property),
                    "TemplatedParent",
                    "a TemplateBinding setter applied to an element with no templated parent",
                );
                false
            }
        }
    }
}
