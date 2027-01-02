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

use std::cell::RefCell;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_UIELEMENT_LOSTFOCUS, PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_UIELEMENT_FOCUSSTATE, PROP_UIELEMENT_OPACITY,
};
use uno_props::diagnostics::{DiagnosticKind, take_records};
use uno_props::inherited_properties::CHILD_DATA_CONTEXT;
use uno_props::{DependencyObject, EventIndex, RoutedEventArgs, Value, events, namescope};

use uno_binding::{
    Binding, BindingMode, BindingOperations, ExternalObjectReference, RelativeSource,
    RelativeSourceMode, UpdateSourceTrigger, ValueConverter, get_binding_expression, set_binding,
};

use common::{
    ViewModel, add_child, dependency_object_type, double_property, framework_element, instance,
    int_property, panel, string_property, text,
};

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
    vm.set_field("Name", text("updated"));
    assert_eq!(element.get_value(target), text("updated"));
}

// --- Modes, triggers, value pipeline, sources (BIND-01) -----------------------------------------

/// A converter that fails (a converter exception) or echoes.
struct FailingConverter;

impl ValueConverter for FailingConverter {
    fn convert(&self, _: &Value, _: TypeIndex, _: &Value, _: &str) -> Result<Option<Value>, String> {
        Err("converter threw".to_string())
    }
    fn convert_back(&self, _: &Value, _: TypeIndex, _: &Value, _: &str) -> Result<Option<Value>, String> {
        Err("converter threw".to_string())
    }
}

fn source_binding(
    source: &Strong<DependencyObject>,
    path: &str,
    mode: BindingMode,
) -> Strong<DependencyObject> {
    let binding = Binding::with_path(path);
    Binding::set_source(&binding, Value::Object(source.clone())).unwrap();
    Binding::set_mode(&binding, mode).unwrap();
    binding
}

#[test]
fn one_time_transfers_once_and_on_data_context_change() {
    let (element, ty) = framework_element("Uno.Binding.Tests.OneTime");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("first"));
    element.set_value(data_context(), vm.wrap()).unwrap();
    let binding = Binding::with_path("Name");
    Binding::set_mode(&binding, BindingMode::OneTime).unwrap();
    set_binding(&element, target, &binding);
    assert_eq!(element.get_value(target), text("first"));

    vm.set_field("Name", text("ignored"));
    assert_eq!(element.get_value(target), text("first"), "OneTime ignores property changes");

    let vm2 = ViewModel::new();
    vm2.set_field("Name", text("new context"));
    element.set_value(data_context(), vm2.wrap()).unwrap();
    assert_eq!(element.get_value(target), text("new context"), "a DataContext change re-evaluates");
}

#[test]
fn two_way_property_changed_trigger_updates_source() {
    let (element, ty) = framework_element("Uno.Binding.Tests.TwoWay.Trigger");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("a"));
    element.set_value(data_context(), vm.wrap()).unwrap();
    let binding = Binding::with_path("Name");
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    Binding::set_update_source_trigger(&binding, UpdateSourceTrigger::PropertyChanged).unwrap();
    set_binding(&element, target, &binding);

    element.set_value(target, text("b")).unwrap();
    assert_eq!(vm.field("Name"), Some(text("b")));
    assert!(element.has_expression(target), "a TwoWay binding stays attached on local set");

    // ClearValue still removes the binding.
    element.clear_value(target).unwrap();
    assert!(!element.has_expression(target));
}

/// Uno and WinUI `FocusState.Unfocused` / `FocusState.Programmatic`.
const UNFOCUSED: i64 = 0;
const PROGRAMMATIC: i64 = 3;

fn set_focus_state(element: &DependencyObject, state: i64) {
    element
        .set_value_internal(PropertyIndex(PROP_UIELEMENT_FOCUSSTATE), Value::Enum(state))
        .unwrap();
}

fn raise_lost_focus(element: &DependencyObject) {
    let event = EventIndex(EVENT_UIELEMENT_LOSTFOCUS);
    events::raise_direct_event(element, event, &mut RoutedEventArgs::new());
}

#[test]
fn two_way_lost_focus_waits_while_the_target_has_focus() {
    let (element, ty) = framework_element("Uno.Binding.Tests.TwoWay.LostFocus");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("a"));
    element.set_value(data_context(), vm.wrap()).unwrap();
    let binding = Binding::with_path("Name");
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    Binding::set_update_source_trigger(&binding, UpdateSourceTrigger::LostFocus).unwrap();
    set_binding(&element, target, &binding);
    // The target is not the focused element, so the change is written at once
    // (BindingExpression_Partial.cpp:1596-1611).
    element.set_value(target, text("b")).unwrap();
    assert_eq!(vm.field("Name"), Some(text("b")));
    assert_eq!(vm.set_count.get(), 1);
    // That write cleared the dirty mark (1497-1503).
    raise_lost_focus(&element);
    assert_eq!(vm.set_count.get(), 1, "nothing is pending");

    set_focus_state(&element, PROGRAMMATIC);
    element.set_value(target, text("c")).unwrap();
    element.set_value(target, text("d")).unwrap();
    assert_eq!(vm.field("Name"), Some(text("b")), "a focused target waits");
    set_focus_state(&element, UNFOCUSED);
    assert_eq!(vm.set_count.get(), 1, "the event writes, not the FocusState");
    raise_lost_focus(&element);
    assert_eq!(vm.field("Name"), Some(text("d")));
    assert_eq!(vm.set_count.get(), 2, "only the last value is written");
    raise_lost_focus(&element);
    assert_eq!(vm.set_count.get(), 2, "an unchanged value is not written (1634-1640)");

    // Detaching removes the handler (404-432).
    element.clear_value(target).unwrap();
    assert!(!events::has_handler(&element, EventIndex(EVENT_UIELEMENT_LOSTFOCUS)));
}

#[test]
fn two_way_default_trigger_ignores_focus_unless_the_target_is_text_box_text() {
    let (element, ty) = framework_element("Uno.Binding.Tests.TwoWay.DefaultFocused");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("a"));
    element.set_value(data_context(), vm.wrap()).unwrap();
    let binding = Binding::with_path("Name");
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    set_binding(&element, target, &binding);

    element.set_value(target, text("b")).unwrap();
    assert_eq!(vm.set_count.get(), 1);
    set_focus_state(&element, PROGRAMMATIC);
    element.set_value(target, text("c")).unwrap();
    element.set_value(target, text("d")).unwrap();
    assert_eq!(vm.field("Name"), Some(text("d")));
    assert_eq!(vm.set_count.get(), 3);
    set_focus_state(&element, UNFOCUSED);
    raise_lost_focus(&element);
    assert_eq!(vm.set_count.get(), 3);
}

/// WinUI fails to attach the binding (BindingExpression_Partial.cpp:375-378, 184-190).
#[test]
fn two_way_lost_focus_needs_a_ui_element() {
    let ty = dependency_object_type("Uno.Binding.Tests.TwoWay.NotAnElement");
    let target = string_property(ty, "Text");
    let object = instance(ty);
    object.set_value(target, text("own")).unwrap();
    let vm = ViewModel::new();
    vm.set_field("Name", text("a"));
    let binding = Binding::with_path("Name");
    Binding::set_source(&binding, vm.wrap()).unwrap();
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    Binding::set_update_source_trigger(&binding, UpdateSourceTrigger::LostFocus).unwrap();
    let _ = take_records();
    set_binding(&object, target, &binding);

    let records = take_records();
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].kind, DiagnosticKind::BindingSetterFailed);
    assert_eq!(
        records[0].reason,
        "The Target of a two-way Binding using UpdateSourceTrigger.LostFocus must be derived from \
         UIElement."
    );
    assert!(!object.has_expression(target));
    assert_eq!(object.get_value(target), text("own"));
    object.set_value(target, text("local")).unwrap();
    assert_eq!(object.get_value(target), text("local"));
    assert_eq!(vm.set_count.get(), 0);

    // Only a TwoWay binding listens.
    let binding = Binding::with_path("Name");
    Binding::set_source(&binding, vm.wrap()).unwrap();
    Binding::set_update_source_trigger(&binding, UpdateSourceTrigger::LostFocus).unwrap();
    set_binding(&object, target, &binding);
    assert!(take_records().is_empty());
    assert_eq!(object.get_value(target), text("a"));
}

#[test]
fn explicit_trigger_updates_source_only_on_update_source() {
    let (element, ty) = framework_element("Uno.Binding.Tests.Explicit");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("a"));
    element.set_value(data_context(), vm.wrap()).unwrap();
    let binding = Binding::with_path("Name");
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    Binding::set_update_source_trigger(&binding, UpdateSourceTrigger::Explicit).unwrap();
    let expression = set_binding(&element, target, &binding);

    element.set_value(target, text("b")).unwrap();
    assert_eq!(vm.field("Name"), Some(text("a")), "Explicit does not push on change");
    let found = get_binding_expression(&element, target).expect("expression attached");
    assert!(Rc::ptr_eq(&found, &expression));
    found.update_source();
    assert_eq!(vm.field("Name"), Some(text("b")));
}

#[test]
fn one_way_does_not_update_source() {
    let (element, ty) = framework_element("Uno.Binding.Tests.OneWay.NoSource");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("a"));
    element.set_value(data_context(), vm.wrap()).unwrap();
    let expression = set_binding(&element, target, &Binding::with_path("Name"));
    expression.update_source();
    assert_eq!(vm.set_count.get(), 0);
}

#[test]
fn fallback_value_for_broken_path_and_failed_convert() {
    let (element, ty) = framework_element("Uno.Binding.Tests.Fallback");
    let target = int_property(ty, "Count");
    let vm = ViewModel::new();
    vm.set_field("Count", text("not a number"));
    element.set_value(data_context(), vm.wrap()).unwrap();

    // Broken path -> FallbackValue, converted to the target type.
    let binding = Binding::with_path("Missing");
    Binding::set_fallback_value(&binding, text("7")).unwrap();
    set_binding(&element, target, &binding);
    assert_eq!(element.get_value(target), Value::I32(7));

    // Conversion failure -> FallbackValue.
    let binding = Binding::with_path("Count");
    Binding::set_fallback_value(&binding, Value::I32(9)).unwrap();
    set_binding(&element, target, &binding);
    assert_eq!(element.get_value(target), Value::I32(9));

    // Neither: the target default.
    set_binding(&element, target, &Binding::with_path("Missing"));
    assert_eq!(element.get_value(target), Value::I32(0));
}

#[test]
fn fallback_value_on_converter_error() {
    let (element, ty) = framework_element("Uno.Binding.Tests.Fallback.Converter");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("x"));
    element.set_value(data_context(), vm.wrap()).unwrap();
    let binding = Binding::with_path("Name");
    Binding::set_converter(&binding, Rc::new(FailingConverter)).unwrap();
    Binding::set_fallback_value(&binding, text("fallback")).unwrap();
    set_binding(&element, target, &binding);
    assert_eq!(element.get_value(target), text("fallback"));
}

#[test]
fn target_null_value_for_null_leaf_and_two_way_back() {
    let (element, ty) = framework_element("Uno.Binding.Tests.Tnv.Plain");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", Value::Null);
    element.set_value(data_context(), vm.wrap()).unwrap();
    let binding = Binding::with_path("Name");
    Binding::set_target_null_value(&binding, text("(none)")).unwrap();
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    set_binding(&element, target, &binding);
    assert_eq!(element.get_value(target), text("(none)"));

    // TwoWay: a target value equal to TargetNullValue writes null back.
    element.set_value(target, text("set")).unwrap();
    assert_eq!(vm.field("Name"), Some(text("set")));
    element.set_value(target, text("(none)")).unwrap();
    assert_eq!(vm.field("Name"), Some(Value::Null));
}

#[test]
fn relative_source_self_binds_to_target() {
    let (element, ty) = framework_element("Uno.Binding.Tests.Self");
    let source = string_property(ty, "Source");
    let target = string_property(ty, "Mirror");
    element.set_value(source, text("me")).unwrap();
    let binding = Binding::with_path("Source");
    Binding::set_relative_source(&binding, &RelativeSource::create(RelativeSourceMode::Self_))
        .unwrap();
    set_binding(&element, target, &binding);
    assert_eq!(element.get_value(target), text("me"));
    element.set_value(source, text("changed")).unwrap();
    assert_eq!(element.get_value(target), text("changed"));
    // Break the self cycle (the element never enters a tree here).
    element.clear_value(target).unwrap();
}

#[test]
fn relative_source_templated_parent_resolves_through_namescope() {
    let (templated_parent, parent_ty) =
        framework_element("Uno.Binding.Tests.TemplatedParent.Owner");
    let (part, part_ty) = framework_element("Uno.Binding.Tests.TemplatedParent.Part");
    let header = string_property(parent_ty, "Header");
    let target = string_property(part_ty, "Text");
    templated_parent.set_value(header, text("from templated parent")).unwrap();
    // `part` becomes a template-namescope member of `templated_parent`.
    let scope = namescope::TemplateNamescope::new(&templated_parent);
    scope.register_name("PART_Text", &part).unwrap();

    let binding = Binding::with_path("Header");
    Binding::set_relative_source(
        &binding,
        &RelativeSource::create(RelativeSourceMode::TemplatedParent),
    )
    .unwrap();
    set_binding(&part, target, &binding);
    assert_eq!(part.get_value(target), text("from templated parent"));
    templated_parent.set_value(header, text("updated")).unwrap();
    assert_eq!(part.get_value(target), text("updated"));
    part.clear_value(target).unwrap();
}

#[test]
fn element_name_resolves_through_standard_namescope() {
    let root = panel("Uno.Binding.Tests.ElementName.Root");
    let (named, named_ty) = framework_element("Uno.Binding.Tests.ElementName.Named");
    let (element, ty) = framework_element("Uno.Binding.Tests.ElementName.Element");
    let label = string_property(named_ty, "Label");
    let target = string_property(ty, "Text");
    add_child(&root, &named);
    add_child(&root, &element);
    namescope::ensure_name_scope(&root);
    namescope::register_name(&root, "Source", &named).unwrap();
    named.set_value(label, text("named")).unwrap();

    let binding = Binding::with_path("Label");
    Binding::set_element_name(&binding, "Source").unwrap();
    set_binding(&element, target, &binding);
    assert_eq!(element.get_value(target), text("named"));
    named.set_value(label, text("renamed")).unwrap();
    assert_eq!(element.get_value(target), text("renamed"));

    // An unresolvable name falls back.
    let binding = Binding::with_path("Label");
    Binding::set_element_name(&binding, "Nobody").unwrap();
    Binding::set_fallback_value(&binding, text("no element")).unwrap();
    set_binding(&element, target, &binding);
    assert_eq!(element.get_value(target), text("no element"));
}

#[test]
fn element_name_resolves_on_enter() {
    let root = panel("Uno.Binding.Tests.ElementName.Late.Root");
    let (named, named_ty) = framework_element("Uno.Binding.Tests.ElementName.Late.Named");
    let (element, ty) = framework_element("Uno.Binding.Tests.ElementName.Late.Element");
    let label = string_property(named_ty, "Label");
    let target = string_property(ty, "Text");
    named.set_value(label, text("late")).unwrap();
    let binding = Binding::with_path("Label");
    Binding::set_element_name(&binding, "Source").unwrap();
    set_binding(&element, target, &binding);
    assert_eq!(element.get_value(target), text(""), "not in a namescope yet");

    add_child(&root, &named);
    add_child(&root, &element);
    namescope::ensure_name_scope(&root);
    namescope::register_name(&root, "Source", &named).unwrap();
    uno_props::expression::on_enter_all(&element);
    assert_eq!(element.get_value(target), text("late"));
}

/// A page that one of its own elements binds to by name goes when the app drops it: the source
/// holds the target as its descendant, so the binding holds the source weakly, as Uno does.
#[test]
fn element_name_does_not_keep_an_ancestor() {
    let root = panel("Uno.Binding.Tests.ElementName.Ancestor.Root");
    let (element, ty) = framework_element("Uno.Binding.Tests.ElementName.Ancestor.Element");
    let label = string_property(root.type_index(), "Label");
    let target = string_property(ty, "Text");
    add_child(&root, &element);
    namescope::ensure_name_scope(&root);
    namescope::register_name(&root, "Root", &root).unwrap();
    root.set_value(label, text("first")).unwrap();
    let binding = Binding::with_path("Label");
    Binding::set_element_name(&binding, "Root").unwrap();
    set_binding(&element, target, &binding);
    root.set_value(label, text("second")).unwrap();
    assert_eq!(element.get_value(target), text("second"));

    let watched = [root.downgrade(), element.downgrade()];
    drop((root, element, binding));
    assert_eq!(watched.iter().filter(|object| object.upgrade().is_some()).count(), 0);
}

#[test]
fn default_value_converter_string_and_number_conversions() {
    let (element, ty) = framework_element("Uno.Binding.Tests.DefaultConverter");
    let number = double_property(ty, "Number");
    let label = string_property(ty, "Label");
    let count = int_property(ty, "Count");
    let vm = ViewModel::new();
    vm.set_field("Text", text("42"));
    vm.set_field("Double", Value::F64(2.5));
    vm.set_field("Int", Value::I32(7));
    element.set_value(data_context(), vm.wrap()).unwrap();

    set_binding(&element, number, &Binding::with_path("Text"));
    assert_eq!(element.get_value(number), Value::F64(42.0), "\"42\" -> number");
    set_binding(&element, label, &Binding::with_path("Double"));
    assert_eq!(element.get_value(label), text("2.5"), "number -> string");
    set_binding(&element, count, &Binding::with_path("Double"));
    assert_eq!(element.get_value(count), Value::I32(2), "number -> number truncates");
    set_binding(&element, label, &Binding::with_path("Int"));
    assert_eq!(element.get_value(label), text("7"));

    // TwoWay into a dependency-object source converts back to the leaf property's type.
    let types = dependency_object_type("Uno.Binding.Tests.DefaultConverter.Source");
    let source = instance(types);
    let source_count = int_property(types, "Count");
    set_binding(&element, label, &source_binding(&source, "Count", BindingMode::TwoWay));
    assert_eq!(element.get_value(label), text("0"));
    element.set_value(label, text("13")).unwrap();
    assert_eq!(source.get_value(source_count), Value::I32(13), "\"13\" -> int (ConvertBack)");
}

#[test]
fn default_value_converter_brush_struct_enum_and_bool() {
    use uno_binding::default_value_converter::convert;
    use uno_meta::tables::{
        TYPE_SOLIDCOLORBRUSH, TYPE_THICKNESS, TYPE_VISIBILITY, VALUE_KIND_BOOL, VALUE_KIND_ENUM,
        VALUE_KIND_OBJECT, VALUE_KIND_STRUCT,
    };
    let Ok(Value::Object(brush)) = convert(&text("Red"), VALUE_KIND_OBJECT, TYPE_SOLIDCOLORBRUSH)
    else {
        panic!("string -> brush produces a SolidColorBrush");
    };
    assert_eq!(
        uno_props::SolidColorBrush::color(&brush),
        Some(uno_types::Color::from_argb(0xFF, 0xFF, 0, 0))
    );
    assert!(matches!(
        convert(&text("1,2,3,4"), VALUE_KIND_STRUCT, TYPE_THICKNESS),
        Ok(Value::Struct(_))
    ));
    assert_eq!(convert(&text("Collapsed"), VALUE_KIND_ENUM, TYPE_VISIBILITY), Ok(Value::Enum(1)));
    assert_eq!(convert(&Value::Bool(false), VALUE_KIND_ENUM, TYPE_VISIBILITY), Ok(Value::Enum(1)));
    assert_eq!(convert(&Value::Enum(0), VALUE_KIND_BOOL, 0), Ok(Value::Bool(true)));
    assert_eq!(convert(&text("True"), VALUE_KIND_BOOL, 0), Ok(Value::Bool(true)));
    assert!(convert(&text("nope"), VALUE_KIND_BOOL, 0).is_err());
}

#[test]
fn reentrant_converter_setting_target_does_not_panic() {
    // T-04-19: a converter that sets the bound property during evaluation detaches the binding
    // (a local set); the pending write is dropped and nothing panics.
    struct Reentrant {
        target: RefCell<Option<(Strong<DependencyObject>, PropertyIndex)>>,
    }
    impl ValueConverter for Reentrant {
        fn convert(&self, value: &Value, _: TypeIndex, _: &Value, _: &str) -> Result<Option<Value>, String> {
            let target = self.target.borrow().clone();
            if let Some((element, property)) = target {
                element.set_value(property, text("from converter")).unwrap();
            }
            Ok(Some(value.clone()))
        }
        fn convert_back(&self, value: &Value, _: TypeIndex, _: &Value, _: &str) -> Result<Option<Value>, String> {
            Ok(Some(value.clone()))
        }
    }
    let (element, ty) = framework_element("Uno.Binding.Tests.Reentrant");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("a"));
    element.set_value(data_context(), vm.wrap()).unwrap();
    let converter = Rc::new(Reentrant { target: RefCell::new(None) });
    let binding = Binding::with_path("Name");
    Binding::set_converter(&binding, converter.clone()).unwrap();
    set_binding(&element, target, &binding);
    assert_eq!(element.get_value(target), text("a"));

    *converter.target.borrow_mut() = Some((element.clone(), target));
    vm.set_field("Name", text("b"));
    assert_eq!(element.get_value(target), text("from converter"));
    assert!(!element.has_expression(target));
    *converter.target.borrow_mut() = None;
}

/// The binding hears the parent after the parent's `DataContextChanged`, which can keep the change
/// from the children (FrameworkElement_partial.cpp:493-512).
#[test]
fn data_context_binding_drop_unregisters_parent_observer() {
    let parent = panel("Uno.Binding.Tests.Drop.Parent");
    let (child, _) = framework_element("Uno.Binding.Tests.Drop.Child");
    child.set_parent(Some(&parent));
    let before = parent.property_changed_callback_count(CHILD_DATA_CONTEXT);

    let vm = ViewModel::new();
    vm.set_field("Name", text("Ada"));
    parent
        .set_value(data_context(), Value::Object(ExternalObjectReference::wrap(vm.clone())))
        .unwrap();
    set_binding(&child, data_context(), &Binding::with_path("Name"));
    assert_eq!(parent.property_changed_callback_count(CHILD_DATA_CONTEXT), before + 1);

    child.set_parent(None);
    drop(child);
    assert_eq!(parent.property_changed_callback_count(CHILD_DATA_CONTEXT), before);
}

#[test]
fn two_way_binding_loop_between_two_objects_terminates() {
    // T-04-21: A.MyInt <-> B.MyInt TwoWay both ways; the BEState guards stop the ping-pong.
    let ty = dependency_object_type("Uno.Binding.Tests.Loop");
    let my_int = int_property(ty, "MyInt");
    let (a, b) = (instance(ty), instance(ty));
    BindingOperations::set_binding(&b, my_int, &source_binding(&a, "MyInt", BindingMode::TwoWay));
    BindingOperations::set_binding(&a, my_int, &source_binding(&b, "MyInt", BindingMode::TwoWay));
    a.set_value(my_int, Value::I32(5)).unwrap();
    assert_eq!(a.get_value(my_int), Value::I32(5));
    assert_eq!(b.get_value(my_int), Value::I32(5));
    b.set_value(my_int, Value::I32(6)).unwrap();
    assert_eq!(a.get_value(my_int), Value::I32(6));
    assert_eq!(b.get_value(my_int), Value::I32(6));
}

#[test]
fn flags_enum_strings_combine_comma_separated_members() {
    use uno_binding::default_value_converter::convert;
    use uno_meta::tables::{TYPE_HORIZONTALALIGNMENT, TYPE_MANIPULATIONMODES, VALUE_KIND_ENUM};
    // `ManipulationModes.System` (0x10000) | `TranslateX` (1): the Fluent ToggleSwitch thumb.
    assert_eq!(
        convert(&Value::Str("System,TranslateX".into()), VALUE_KIND_ENUM, TYPE_MANIPULATIONMODES),
        Ok(Value::Enum(0x10001))
    );
    assert_eq!(convert(&Value::Str("TranslateX, TranslateY".into()), VALUE_KIND_ENUM, TYPE_MANIPULATIONMODES), Ok(Value::Enum(3)));
    assert!(convert(&Value::Str(",TranslateX".into()), VALUE_KIND_ENUM, TYPE_MANIPULATIONMODES).is_err());
    assert!(convert(&Value::Str("Left,Right".into()), VALUE_KIND_ENUM, TYPE_HORIZONTALALIGNMENT).is_err(), "not a flags enum");
}

/// A number that the target refuses (D-03) is a failed write for every property, as it always was
/// for `Width`: the value from before stays, the app finds a record, and the binding goes on.
#[test]
fn a_refused_number_keeps_the_target_and_the_binding() {
    for (name, property) in [
        ("Uno.Binding.Tests.Refused.Width", PROP_FRAMEWORKELEMENT_WIDTH),
        ("Uno.Binding.Tests.Refused.Opacity", PROP_UIELEMENT_OPACITY),
    ] {
        let (element, _) = framework_element(name);
        let target = PropertyIndex(property);
        let vm = ViewModel::new();
        vm.set_field("Number", Value::F64(0.25));
        element
            .set_value(data_context(), Value::Object(ExternalObjectReference::wrap(vm.clone())))
            .unwrap();
        set_binding(&element, target, &Binding::with_path("Number"));
        take_records();

        for number in [f64::INFINITY, 1e300] {
            vm.set_field("Number", Value::F64(number));
            assert_eq!(element.get_value(target), Value::F64(0.25), "{name}, {number}");
            let records = take_records();
            assert_eq!(records.len(), 1, "{name}: {records:?}");
            assert_eq!(records[0].kind, DiagnosticKind::BindingSetterFailed);
        }
        vm.set_field("Number", Value::F64(0.5));
        assert_eq!(element.get_value(target), Value::F64(0.5));
    }
}
