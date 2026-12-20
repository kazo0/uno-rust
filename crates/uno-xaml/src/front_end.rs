//! The one XAML front end both backends consume (XAML-06): the runtime loader
//! ([`crate::XamlReader`]) and the XAML compiler (`uno-xamlc`).
//!
//! [`parse_and_fold`] is the only way from XAML text to the IR: the scanner and parser produce
//! the positioned [`XamlDocument`], and [`object_writer::fold`] turns its balanced node stream
//! into [`ObjectNode`] trees. The loader builds live objects from that output; the compiler
//! emits Rust from the same output. Neither runs a pre- or post-pass of its own, so the two can
//! never see different IR for one input (`crates/uno-xamlc/tests/ir_equivalence.rs`).

use crate::context::ParseOptions;
use crate::loader::XamlError;
use crate::node::XamlDocument;
use crate::object_writer::{self, ObjectNode};
use crate::parser;

/// A parsed document and its folded element trees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldedDocument {
    /// The positioned node stream, namespaces and unknown names.
    pub doc: XamlDocument,
    /// The root elements of `doc.nodes`, folded (a well-formed document has exactly one).
    pub roots: Vec<ObjectNode>,
}

/// Parses `text` (reported as `file`) with `options` and folds the node stream into element
/// trees. Every limit in `options` applies (T-9-01); malformed input is a positioned error.
pub fn parse_and_fold(text: &str, file: &str, options: &ParseOptions) -> Result<FoldedDocument, XamlError> {
    let doc = parser::parse_with_options(text, file, options)?;
    let roots = object_writer::fold(&doc.nodes, &doc.file)?;
    Ok(FoldedDocument { doc, roots })
}
