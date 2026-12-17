//! Binding failure diagnostics (BIND-04, D-04a): every failed binding leaves a structured
//! record, and `DebugSettings.BindingFailed` fires when an application exists with binding
//! tracing enabled.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BindingExpression_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DebugOutput.cpp
//!
//! WinUI traces path errors, `TraceConvertFailed` and `TraceSetterFailed` through
//! `DebugOutput::LogBindingErrorMessage`, which raises `BindingFailed` on the application's
//! `DebugSettings` (`DebugOutput.cpp:88-110`). The record (`uno_props::diagnostics`) is written
//! regardless of the strict flag, so a broken binding is never silent.

mod common;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT;
use uno_props::diagnostics::{DiagnosticKind, take_records};
use uno_props::events::{add_handler_record, remove_handler_record};
use uno_props::{DependencyObject, RoutedEventArgs, Value};
use uno_styling::{Application, DebugSettings};

use uno_binding::{
    Binding, BindingMode, ValueConverter, binding_failed_message, set_binding,
};

use common::{ViewModel, framework_element, int_property, string_property, text};

fn data_context() -> PropertyIndex {
    PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)
}

thread_local! {
    static FAILURES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn on_binding_failed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let message = binding_failed_message().map(|m| m.to_string()).unwrap_or_default();
    FAILURES.with(|f| f.borrow_mut().push(message));
}

fn failures() -> Vec<String> {
    FAILURES.with(|f| std::mem::take(&mut *f.borrow_mut()))
}

struct Throwing {
    calls: Cell<u32>,
}

impl ValueConverter for Throwing {
    fn convert(&self, _: &Value, _: TypeIndex, _: &Value, _: &str) -> Result<Option<Value>, String> {
        self.calls.set(self.calls.get() + 1);
        Err("converter threw".to_string())
    }
    fn convert_back(&self, _: &Value, _: TypeIndex, _: &Value, _: &str) -> Result<Option<Value>, String> {
        Err("converter threw".to_string())
    }
}

#[test]
fn path_broken_records_and_applies_fallback() {
    let _ = take_records();
    let (element, ty) = framework_element("Uno.Binding.Diagnostics.PathBroken");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("x"));
    element.set_value(data_context(), vm.wrap()).unwrap();

    let binding = Binding::with_path("Missing.Leaf");
    Binding::set_fallback_value(&binding, text("fallback")).unwrap();
    set_binding(&element, target, &binding);
    assert_eq!(element.get_value(target), text("fallback"));

    let records = take_records();
    assert_eq!(records.len(), 1, "{records:?}");
    let record = &records[0];
    assert_eq!(record.kind, DiagnosticKind::BindingPathBroken);
    assert_eq!(record.key_or_path, "Missing.Leaf");
    assert_eq!(record.property, Some(target));
    assert!(record.reason.contains("Missing"), "{}", record.reason);
    assert!(record.upgrade_target().is_some_and(|t| t.ptr_eq(&element)));
    assert!(take_records().is_empty(), "take_records drains the list");
}

#[test]
fn null_data_context_is_not_a_path_error() {
    let _ = take_records();
    let (element, ty) = framework_element("Uno.Binding.Diagnostics.NoSource");
    let target = string_property(ty, "Text");
    set_binding(&element, target, &Binding::with_path("Name"));
    assert!(take_records().is_empty(), "no source yet is not a broken path");
}

#[test]
fn convert_failed_raises_binding_failed_once_when_tracing() {
    let _ = take_records();
    let _ = failures();
    let _app = Application::current();
    let settings = Application::debug_settings();
    assert!(DebugSettings::is_binding_tracing_enabled(&settings), "tracing defaults to on");
    let token = add_handler_record(&settings, DebugSettings::BINDING_FAILED, on_binding_failed, std::ptr::null_mut(), None, false);

    let (element, ty) = framework_element("Uno.Binding.Diagnostics.ConvertFailed");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("x"));
    element.set_value(data_context(), vm.wrap()).unwrap();
    let binding = Binding::with_path("Name");
    Binding::set_converter(&binding, Rc::new(Throwing { calls: Cell::new(0) })).unwrap();
    set_binding(&element, target, &binding);

    let records = take_records();
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].kind, DiagnosticKind::BindingConvertFailed);
    let raised = failures();
    assert_eq!(raised.len(), 1, "BindingFailed raised exactly once");
    assert!(raised[0].contains("Path='Name'"), "{}", raised[0]);
    assert!(binding_failed_message().is_none(), "the message is scoped to the raise");
    remove_handler_record(&settings, token);
}

#[test]
fn tracing_off_no_event_but_record_still_written() {
    let _ = take_records();
    let _ = failures();
    let _app = Application::current();
    let settings = Application::debug_settings();
    DebugSettings::set_is_binding_tracing_enabled(&settings, false).unwrap();
    let token = add_handler_record(&settings, DebugSettings::BINDING_FAILED, on_binding_failed, std::ptr::null_mut(), None, false);

    let (element, ty) = framework_element("Uno.Binding.Diagnostics.TracingOff");
    let target = int_property(ty, "Count");
    let vm = ViewModel::new();
    vm.set_field("Count", text("not a number"));
    element.set_value(data_context(), vm.wrap()).unwrap();
    set_binding(&element, target, &Binding::with_path("Count"));

    assert_eq!(element.get_value(target), Value::I32(0));
    let records = take_records();
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].kind, DiagnosticKind::BindingConvertFailed);
    assert!(failures().is_empty(), "no BindingFailed with tracing off");
    remove_handler_record(&settings, token);
}

#[test]
fn no_application_records_without_event() {
    // WinUI raises BindingFailed only through the application's DebugSettings; with no
    // application the record is still written.
    let _ = take_records();
    let (element, ty) = framework_element("Uno.Binding.Diagnostics.NoApp");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    element.set_value(data_context(), vm.wrap()).unwrap();
    set_binding(&element, target, &Binding::with_path("Missing"));
    assert!(Application::existing().is_none(), "the binding did not create an application");
    assert_eq!(take_records().len(), 1);
}

#[test]
fn setter_failed_records_on_two_way_into_read_only_source() {
    let _ = take_records();
    let (element, ty) = framework_element("Uno.Binding.Diagnostics.SetterFailed");
    let target = string_property(ty, "Text");
    let vm = ViewModel::new();
    vm.set_field("Name", text("a"));
    vm.make_read_only("Name");
    element.set_value(data_context(), vm.wrap()).unwrap();
    let binding = Binding::with_path("Name");
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    set_binding(&element, target, &binding);
    assert!(take_records().is_empty());

    element.set_value(target, text("b")).unwrap();
    let records = take_records();
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0].kind, DiagnosticKind::BindingSetterFailed);
    assert_eq!(vm.field("Name"), Some(text("a")));
}

#[test]
fn stale_source_target_released_does_not_panic() {
    let _ = take_records();
    let vm = ViewModel::new();
    vm.set_field("Name", text("a"));
    {
        let (element, ty) = framework_element("Uno.Binding.Diagnostics.Stale");
        let target = string_property(ty, "Text");
        element.set_value(data_context(), vm.wrap()).unwrap();
        set_binding(&element, target, &Binding::with_path("Missing"));
        assert_eq!(vm.subscriber_count(), 1, "the listener observes the missing member");
    }
    // The target and its binding are gone: the view-model's subscription went with them, and
    // the record from the broken path holds the target weakly.
    assert_eq!(vm.subscriber_count(), 0);
    vm.set_field("Name", text("b"));
    let records = take_records();
    assert_eq!(records.len(), 1);
    assert!(records[0].upgrade_target().is_none(), "records do not keep targets alive");
}
