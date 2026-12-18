//! Strict diagnostics sink (F-2, D-06): permissive default, strict recording, drain, weak target.

use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::TYPE_UIELEMENT;
use uno_props::diagnostics::{self, DiagnosticKind};
use uno_props::{ClassVTable, DependencyObject};

static EMPTY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UIELEMENT),
    ..ClassVTable::EMPTY
};

fn new_object() -> Strong<DependencyObject> {
    let ty = register_type("Uno.Props.DiagnosticsTests.Object", TypeIndex(TYPE_UIELEMENT))
        .expect("type registered once");
    DependencyObject::with_type(ty, &EMPTY_VTABLE)
}

#[test]
fn strict_off_records_nothing() {
    diagnostics::set_strict(false);
    let object = new_object();
    diagnostics::record(
        DiagnosticKind::TemplatePartMissing,
        &object,
        Some(PropertyIndex(1)),
        "PART_Root",
        "no such template part",
    );
    assert!(!diagnostics::strict());
    assert!(diagnostics::take_records().is_empty());
}

#[test]
fn strict_on_records_and_take_records_drains() {
    diagnostics::set_strict(true);
    let object = new_object();
    diagnostics::record(
        DiagnosticKind::ThemeResourceUnresolved,
        &object,
        Some(PropertyIndex(7)),
        "AccentFill",
        "key not found",
    );
    diagnostics::record(
        DiagnosticKind::BindingPathBroken,
        &object,
        None,
        "Source.Missing",
        "no property",
    );

    let records = diagnostics::take_records();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].kind, DiagnosticKind::ThemeResourceUnresolved);
    assert_eq!(records[0].property, Some(PropertyIndex(7)));
    assert_eq!(records[0].key_or_path, "AccentFill");
    assert_eq!(records[0].reason, "key not found");
    let upgraded = records[0].upgrade_target().expect("target alive");
    assert!(upgraded.ptr_eq(&object));
    assert_eq!(records[1].kind, DiagnosticKind::BindingPathBroken);
    assert_eq!(records[1].property, None);

    assert!(diagnostics::take_records().is_empty(), "take_records drains");
    diagnostics::set_strict(false);
}

#[test]
fn record_target_is_weak() {
    diagnostics::set_strict(true);
    let object = new_object();
    diagnostics::record(
        DiagnosticKind::VisualStateMissing,
        &object,
        None,
        "Expanded",
        "no such state",
    );
    let records = diagnostics::take_records();
    drop(object);
    assert!(records[0].upgrade_target().is_none(), "record does not keep the object alive");
    diagnostics::set_strict(false);
}

fn pos(line: u32, column: u32) -> diagnostics::XamlPosition {
    diagnostics::XamlPosition { file: "Page.xaml".into(), line, column }
}

#[test]
fn records_carry_the_current_position_and_format_with_it() {
    diagnostics::set_strict(true);
    let object = new_object();
    diagnostics::record(DiagnosticKind::VisualStateMissing, &object, None, "Outside", "none");
    diagnostics::with_position(Some(pos(3, 9)), || {
        diagnostics::record(DiagnosticKind::VisualStateMissing, &object, None, "Inner", "no state");
        diagnostics::with_position(Some(pos(4, 2)), || {
            diagnostics::record(DiagnosticKind::VisualStateMissing, &object, None, "Nested", "x");
        });
        diagnostics::record_positioned(
            DiagnosticKind::StoryboardTargetUnresolved,
            &object,
            None,
            "Root",
            "explicit",
            Some(pos(7, 1)),
        );
    });
    let records = diagnostics::take_records();
    diagnostics::set_strict(false);
    assert_eq!(records[0].position, None);
    assert_eq!(records[1].position, Some(pos(3, 9)));
    assert_eq!(records[2].position, Some(pos(4, 2)));
    assert_eq!(records[3].position, Some(pos(7, 1)));
    assert_eq!(records[1].to_string(), "Page.xaml:3:9: VisualStateMissing: Inner: no state");
    assert!(records[0].to_string().starts_with("<unknown>: "));
    assert_eq!(diagnostics::current_position(), None, "position restored");
}

#[test]
fn record_list_is_bounded_and_messages_are_capped() {
    diagnostics::set_strict(true);
    let object = new_object();
    let long = "é".repeat(1000);
    for _ in 0..diagnostics::MAX_DIAGNOSTIC_RECORDS + 5 {
        diagnostics::record(DiagnosticKind::ThemeResourceUnresolved, &object, None, &long, &long);
    }
    let records = diagnostics::take_records();
    diagnostics::set_strict(false);
    assert_eq!(records.len(), diagnostics::MAX_DIAGNOSTIC_RECORDS);
    assert!(records[0].key_or_path.len() <= diagnostics::MAX_DIAGNOSTIC_MESSAGE_BYTES);
    assert!(records[0].reason.len() <= diagnostics::MAX_DIAGNOSTIC_MESSAGE_BYTES);
    assert!(records[0].reason.len() > diagnostics::MAX_DIAGNOSTIC_MESSAGE_BYTES - 4);
}
