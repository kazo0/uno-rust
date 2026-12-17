//! WinUI property path grammar and path listeners (BIND-01 path half, BIND-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathParser.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_BindingPath.cs

use std::rc::Rc;

use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_CANVAS, TYPE_GRID};

use uno_binding::property_path_parser::{PathParseErrorKind, PathStep, parse};

fn property(name: &str) -> PathStep {
    PathStep::Property { name: Rc::from(name) }
}

fn attached(owner: TypeIndex, name: &str) -> PathStep {
    PathStep::AttachedProperty { owner, name: Rc::from(name) }
}

fn string_indexer(key: &str) -> PathStep {
    PathStep::StringIndexer(Rc::from(key))
}

// --- Ported Given_BindingPath parse rows ----------------------------------------------------

#[test]
fn when_parse_simple_property() {
    let steps = parse("hello_world").unwrap();
    assert_eq!(steps.as_slice(), &[property("hello_world")]);
}

#[test]
fn when_parse_simple_properties() {
    let steps = parse("hello.world.bonjour.le.monde").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[
            property("hello"),
            property("world"),
            property("bonjour"),
            property("le"),
            property("monde"),
        ]
    );
}

#[test]
fn when_parse_attached_property() {
    let steps = parse("(Grid.Column)").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[attached(TypeIndex(TYPE_GRID), "Column")]
    );
}

#[test]
fn when_parse_indexer() {
    let steps = parse("[hello_world]").unwrap();
    assert_eq!(steps.as_slice(), &[string_indexer("hello_world")]);
}

#[test]
fn when_parse_indexers() {
    let steps = parse("[hello][world][bonjour][le][monde]").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[
            string_indexer("hello"),
            string_indexer("world"),
            string_indexer("bonjour"),
            string_indexer("le"),
            string_indexer("monde"),
        ]
    );
}

#[test]
fn when_parse_complex_path() {
    // Uno's row spells the attached step `(bonjour:le.monde)`; WinUI's grammar is
    // `(Owner.Property)`, so the ported path uses a real owner type (D-09).
    let steps = parse("hello[world](Grid.Row).value").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[
            property("hello"),
            string_indexer("world"),
            attached(TypeIndex(TYPE_GRID), "Row"),
            property("value"),
        ]
    );
}

// --- Grammar shapes -------------------------------------------------------------------------

#[test]
fn attached_property_carries_owner_and_name() {
    let steps = parse("(Canvas.Left)").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[attached(TypeIndex(TYPE_CANVAS), "Left")]
    );
}

#[test]
fn attached_property_mixed_with_property_and_int_indexer() {
    let steps = parse("(Grid.Row).X[2]").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[
            attached(TypeIndex(TYPE_GRID), "Row"),
            property("X"),
            PathStep::IntIndexer(2),
        ]
    );
}

#[test]
fn int_indexer_step() {
    let steps = parse("Items[3]").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[property("Items"), PathStep::IntIndexer(3)]
    );
}

#[test]
fn string_indexer_step() {
    let steps = parse("Map[key]").unwrap();
    assert_eq!(steps.as_slice(), &[property("Map"), string_indexer("key")]);
}

#[test]
fn quoted_string_indexer_step() {
    let steps = parse("Map[\"key\"]").unwrap();
    assert_eq!(steps.as_slice(), &[property("Map"), string_indexer("key")]);
}

#[test]
fn chained_int_indexers() {
    let steps = parse("Nested[0][1]").unwrap();
    assert_eq!(
        steps.as_slice(),
        &[
            property("Nested"),
            PathStep::IntIndexer(0),
            PathStep::IntIndexer(1),
        ]
    );
}

#[test]
fn empty_indexer_is_numeric_zero_like_winui() {
    // WinUI's `IsNumericIndex("")` is true and `_wtoi("")` is 0.
    let steps = parse("Items[]").unwrap();
    assert_eq!(steps.as_slice(), &[property("Items"), PathStep::IntIndexer(0)]);
}

// --- Malformed input: typed errors with offsets, never a panic ------------------------------

fn parse_error(path: &str) -> (PathParseErrorKind, usize) {
    let error = parse(path).expect_err("malformed path must be rejected");
    (error.kind, error.offset)
}

#[test]
fn rejects_empty_path() {
    assert_eq!(parse_error(""), (PathParseErrorKind::EmptyPath, 0));
}

#[test]
fn rejects_trailing_dot() {
    assert_eq!(
        parse_error("A."),
        (PathParseErrorKind::MissingPropertyAfterDot, 2)
    );
}

#[test]
fn rejects_leading_dot() {
    assert_eq!(
        parse_error(".A"),
        (PathParseErrorKind::MissingPropertyAfterDot, 0)
    );
}

#[test]
fn rejects_double_dot() {
    assert_eq!(
        parse_error("A..B"),
        (PathParseErrorKind::MissingPropertyAfterDot, 2)
    );
}

#[test]
fn rejects_unclosed_indexer() {
    assert_eq!(
        parse_error("A["),
        (PathParseErrorKind::UnclosedIndexer, 1)
    );
}

#[test]
fn rejects_unclosed_attached_property() {
    assert_eq!(
        parse_error("(Unclosed"),
        (PathParseErrorKind::UnclosedAttachedProperty, 0)
    );
}

#[test]
fn rejects_stray_closing_bracket() {
    assert_eq!(
        parse_error("A]B"),
        (PathParseErrorKind::UnexpectedCharacter, 1)
    );
}

#[test]
fn rejects_unknown_attached_owner() {
    assert_eq!(
        parse_error("(NoSuchOwner.Left)"),
        (PathParseErrorKind::UnknownOwnerType, 1)
    );
}

#[test]
fn rejects_unknown_attached_property() {
    assert_eq!(
        parse_error("(Grid.NotAProperty)"),
        (PathParseErrorKind::UnknownAttachedProperty, 1)
    );
}

#[test]
fn rejects_missing_property_after_dot_indexer() {
    assert_eq!(
        parse_error("A.[0]"),
        (PathParseErrorKind::MissingPropertyAfterDot, 2)
    );
}

#[test]
fn whitespace_inside_attached_parens_is_not_trimmed() {
    // WinUI hands the raw text inside the parentheses to the metadata lookup; no trimming.
    assert_eq!(
        parse_error("( Canvas.Left )"),
        (PathParseErrorKind::UnknownOwnerType, 1)
    );
}
