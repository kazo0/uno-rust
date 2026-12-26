//! The one XAML front end both backends consume (XAML-06): the runtime loader
//! ([`crate::XamlReader`]) and the XAML compiler (`uno-xamlc`).
//!
//! [`parse_and_fold`] is the only way from XAML text to the IR: the scanner and parser produce
//! the positioned [`XamlDocument`], and [`object_writer::fold`] turns its balanced node stream
//! into [`ObjectNode`] trees. The loader builds live objects from that output; the compiler
//! emits Rust from the same output. Neither runs a pre- or post-pass of its own, so the two can
//! never see different IR for one input (`crates/uno-xamlc/tests/ir_equivalence.rs`).
//!
//! The schema surface the compiler needs is deliberately narrow (T-9-03): [`SchemaContext`]
//! resolves names in a document's namespaces, [`validate`] and [`check_not_root`] apply the
//! loader's load-time checks, and [`convert_attribute`] is the loader's own string conversion.
//! The object writer's walk state (`Env`) and `DocumentInfo` stay private to this crate.

use std::borrow::Cow;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_props::{DependencyObject, Value};

use crate::context::ParseOptions;
use crate::loader::XamlError;
use crate::node::{SourcePos, XamlDocument};
use crate::object_writer::{self, DocumentInfo, ObjectNode};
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

/// Name resolution and error positioning for one document, as the loader sees it.
pub struct SchemaContext {
    doc: Rc<DocumentInfo>,
}

impl SchemaContext {
    /// Classify a markup extension prefix using this document's declarations.
    pub fn namespace(&self, prefix: Option<&str>) -> crate::namespace::XamlNamespace<'_> {
        self.doc.namespace(prefix)
    }

    /// The context of `doc`: its namespaces, file name, base URI and
    /// `ParseOptions::drop_unresolved_entries`.
    pub fn new(doc: &XamlDocument, base_uri: Option<&str>, drop_unresolved_entries: bool) -> SchemaContext {
        SchemaContext { doc: DocumentInfo::new(doc, base_uri, drop_unresolved_entries) }
    }

    /// A `prefix:Name` or bare type name resolved in the document's namespaces.
    pub fn resolve_type_name(&self, name: &str) -> Option<TypeIndex> {
        self.doc.resolve_type_name(name)
    }

    /// A positioned error in the document (`file:line:column: message`).
    pub fn error(&self, pos: SourcePos, message: impl Into<String>) -> XamlError {
        self.doc.error(pos, message)
    }
}

/// The load-time check of a deferred subtree (template content, dictionary entry): every
/// element names a known, creatable type, and the root carries no `x:Load` (T-06-07). Unknown
/// types are skipped instead when the context drops unresolved entries.
pub fn validate(root: &ObjectNode, schema: &SchemaContext) -> Result<(), XamlError> {
    object_writer::validate(root, &schema.doc, schema.doc.drop_unresolved_entries)
}

/// Converts attribute text to the value `prop` takes, exactly as the loader does.
/// `Setter.Value` converts against `setter_target` (the setter's `Property`); with no target
/// (a `Setter.Target` setter) the text is kept as a string.
pub fn convert_attribute(prop: PropertyIndex, text: &str, setter_target: Option<PropertyIndex>) -> Result<Value, String> {
    object_writer::convert_attribute(prop, text, setter_target)
}

/// Adds `item` to the collection property `prop` of `object`, as the loader does. The compiler
/// asks this about new objects at build time, and compiled pages add their items with it.
pub fn add_item(object: &Strong<DependencyObject>, prop: PropertyIndex, item: Value) -> Result<(), String> {
    object_writer::add_item(object, prop, item)
}

/// [`add_item`] for an item of the collection object itself.
pub fn append(collection: &Strong<DependencyObject>, item: &Value) -> Result<(), String> {
    object_writer::add_to_collection(collection, item)
}

/// Whether an attribute literal is an `ms-resource:` URI. A malformed one is an error.
pub fn is_ms_resource(text: &str) -> Result<bool, String> {
    crate::xuid::ms_resource_uri(text).map(|uri| uri.is_some())
}

/// The text of an attribute of `object`, with an `ms-resource:` URI replaced by the localized
/// string or package file it names. Compiled pages call this when they run, because the
/// language can change after the build.
pub fn ms_resource_text<'a>(object: &DependencyObject, text: &'a str) -> Result<Cow<'a, str>, String> {
    object_writer::attribute_text(object, text)
}

/// [`ms_resource_text`] converted to the value `prop` of `object` takes, as the loader does.
/// `Setter.Value` converts against the setter's own `Property`.
pub fn ms_resource_value(object: &DependencyObject, prop: PropertyIndex, text: &str) -> Result<Value, String> {
    object_writer::literal_value(object, prop, &ms_resource_text(object, text)?)
}

/// The loader's check of `ms-appx:` families in a `FontFamily` literal. A URI that names no
/// file passes: the app package is only known at run time.
pub fn check_font_uri(prop: PropertyIndex, text: &str) -> Result<(), String> {
    crate::xuid::check_font_uri(None, prop, text)
}

/// The root-element rule (WMC0913): `x:Load` cannot be on a document, template or
/// dictionary-entry root.
pub fn check_not_root(node: &ObjectNode, schema: &SchemaContext) -> Result<(), XamlError> {
    crate::deferred::check_not_root(node, &schema.doc)
}
