//! `{Binding}` expressions end to end (BIND-01): sources, modes, the value pipeline and
//! activation.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BindingExpression_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Binder.cs
//!
//! Trees are code-built (Phase 3 D-12): test elements are runtime-registered
//! `FrameworkElement` subtypes so `DataContext` inherits through `set_parent`. Live Enter is
//! exercised through `uno_props::expression::on_enter_all`, the hook `uno-element`'s
//! `live_tree::enter` calls for every entering element (uno-binding sits below uno-element, so
//! the test drives the same seam directly).

mod common;

use std::rc::Rc;

use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT;
use uno_props::Value;

use uno_binding::{Binding, ExternalObjectReference, set_binding};

use common::{ViewModel, add_child, framework_element, panel, string_property, text};

fn data_context() -> PropertyIndex {
    PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)
}

#[test]
fn one_way_data_context_source_follows_changes() {
    let (element, ty) = framework_element("Uno.Binding.Tests.OneWay.Element");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("Ada"));
    element
        .set_value(data_context(), Value::Object(ExternalObjectReference::wrap(vm.clone())))
        .unwrap();

    set_binding(&element, target, &Binding::with_path("Name"));
    assert_eq!(element.get_value(target), text("Ada"));

    vm.set_field("Name", text("Grace"));
    assert_eq!(element.get_value(target), text("Grace"));
}

#[test]
fn one_way_dotted_path_data_context_source() {
    let (element, ty) = framework_element("Uno.Binding.Tests.Dotted.Element");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    let child = ViewModel::new();
    child.set_field("Name", text("inner"));
    vm.set_child("Child", child.clone());
    element
        .set_value(data_context(), Value::Object(ExternalObjectReference::wrap(vm.clone())))
        .unwrap();

    set_binding(&element, target, &Binding::with_path("Child.Name"));
    assert_eq!(element.get_value(target), text("inner"));

    child.set_field("Name", text("changed"));
    assert_eq!(element.get_value(target), text("changed"));

    let other = ViewModel::new();
    other.set_field("Name", text("replaced"));
    vm.set_child("Child", other);
    assert_eq!(element.get_value(target), text("replaced"));
}

#[test]
fn local_set_detaches_binding() {
    let (element, ty) = framework_element("Uno.Binding.Tests.Detach.Element");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("bound"));
    element
        .set_value(data_context(), Value::Object(ExternalObjectReference::wrap(vm.clone())))
        .unwrap();

    set_binding(&element, target, &Binding::with_path("Name"));
    assert!(element.has_expression(target));
    assert_eq!(element.get_value(target), text("bound"));

    element.set_value(target, text("local")).unwrap();
    assert!(!element.has_expression(target), "a local set detaches the binding (F-1)");

    vm.set_field("Name", text("ignored"));
    assert_eq!(element.get_value(target), text("local"));
}

#[test]
fn data_context_source_inherited_and_missing() {
    let parent = panel("Uno.Binding.Tests.Inherit.Parent");
    let (child, child_ty) = framework_element("Uno.Binding.Tests.Inherit.Child");
    let target = string_property(child_ty, "Text");
    add_child(&parent, &child);

    // No DataContext anywhere: the target stays at its default.
    set_binding(&child, target, &Binding::with_path("Name"));
    assert_eq!(child.get_value(target), text(""));

    // DataContext set on the parent flows to the child's binding.
    let vm = ViewModel::new();
    vm.set_field("Name", text("from parent"));
    parent
        .set_value(data_context(), Value::Object(ExternalObjectReference::wrap(vm.clone())))
        .unwrap();
    assert_eq!(child.get_value(target), text("from parent"));

    // Replacing the DataContext re-resolves the source.
    let vm2 = ViewModel::new();
    vm2.set_field("Name", text("second"));
    parent
        .set_value(data_context(), Value::Object(ExternalObjectReference::wrap(vm2.clone())))
        .unwrap();
    assert_eq!(child.get_value(target), text("second"));
    vm.set_field("Name", text("stale"));
    assert_eq!(child.get_value(target), text("second"), "old source no longer observed");

    // Clearing the DataContext returns the target to its default.
    parent.clear_value(data_context()).unwrap();
    assert_eq!(child.get_value(target), text(""));
}

#[test]
fn data_context_source_activates_on_enter() {
    let root = panel("Uno.Binding.Tests.Enter.Root");
    let (element, ty) = framework_element("Uno.Binding.Tests.Enter.Element");
    let target = string_property(ty, "Text");

    set_binding(&element, target, &Binding::with_path("Name"));
    assert_eq!(element.get_value(target), text(""));

    // Parenting the element after the binding was set: live Enter re-resolves the
    // DataContext through the expression's `on_enter` (the hook live_tree::enter calls).
    let vm = ViewModel::new();
    vm.set_field("Name", text("entered"));
    root.set_value(data_context(), Value::Object(ExternalObjectReference::wrap(vm.clone())))
        .unwrap();
    add_child(&root, &element);
    uno_props::expression::on_enter_all(&element);
    assert_eq!(element.get_value(target), text("entered"));

    vm.set_field("Name", text("after enter"));
    assert_eq!(element.get_value(target), text("after enter"));
}

#[test]
fn one_way_explicit_source() {
    let (element, ty) = framework_element("Uno.Binding.Tests.Source.Element");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("explicit"));
    let binding = Binding::with_path("Name");
    Binding::set_source(&binding, Value::Object(ExternalObjectReference::wrap(vm.clone())))
        .unwrap();

    // An explicit Source wins over the DataContext.
    let other = ViewModel::new();
    other.set_field("Name", text("data context"));
    element
        .set_value(data_context(), Value::Object(ExternalObjectReference::wrap(other)))
        .unwrap();

    set_binding(&element, target, &binding);
    assert_eq!(element.get_value(target), text("explicit"));
    vm.set_field("Name", Value::Str(Rc::from("updated")));
    assert_eq!(element.get_value(target), text("updated"));
}
