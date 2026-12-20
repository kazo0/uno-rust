//! The backend-neutral XAML node stream (XAML-01): what the runtime loader (06-04) and the
//! Phase 9 compiler both consume.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/XamlNode.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlObjectDefinition.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlMemberDefinition.cs
//!
//! WinUI's `XamlNode` carries a node type (StartObject, EndObject, StartProperty, EndProperty,
//! Text/Value, namespace declarations) plus a line/column. Here every node keeps its typed
//! resolution (`Option<TypeIndex>` / `Option<PropertyIndex>`) next to the raw qualified name,
//! so an unresolved name stays data instead of failing the parse (D-04).

use uno_meta::metadata_api::{PropertyIndex, TypeIndex};

/// Where a node came from: file id (from `ParseOptions::file_id`), 1-based line and column.
/// Columns count Unicode scalar values, not bytes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct SourcePos {
    pub file: u32,
    pub line: u32,
    pub column: u32,
}

/// The directives retained in the IR (XAML-01).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DirectiveKind {
    Name,
    Key,
    Uid,
    Load,
    DeferLoadStrategy,
    Type,
    Null,
    Class,
    Shared,
    Phase,
    FieldModifier,
    /// Only `urn:uno-rust:xamlc`, never `x:Compile`.
    Compile,
}

impl DirectiveKind {
    /// Maps the local name of an `x:` attribute to its directive.
    pub fn from_local_name(name: &str) -> Option<DirectiveKind> {
        Some(match name {
            "Name" => DirectiveKind::Name,
            "Key" => DirectiveKind::Key,
            "Uid" => DirectiveKind::Uid,
            "Load" => DirectiveKind::Load,
            "DeferLoadStrategy" => DirectiveKind::DeferLoadStrategy,
            "Type" => DirectiveKind::Type,
            "Null" => DirectiveKind::Null,
            "Class" => DirectiveKind::Class,
            "Shared" => DirectiveKind::Shared,
            "Phase" => DirectiveKind::Phase,
            "FieldModifier" => DirectiveKind::FieldModifier,
            _ => return None,
        })
    }
}

/// Why a name was retained unresolved.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum UnknownKind {
    /// The prefix is not declared by any `xmlns:` in scope.
    Prefix,
    /// The prefix resolves but no type of that name exists in the API model.
    Type,
    /// The owning type resolves (or not) but the property or directive does not.
    Property,
}

/// One entry of the unknown report: an element or member the schema could not resolve.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Unknown {
    pub kind: UnknownKind,
    /// The name exactly as written, including any prefix (`Foo:Bar`, `Grid.Rowx`).
    pub raw_name: String,
    pub pos: SourcePos,
}

/// An `xmlns` / `xmlns:prefix` declaration, kept for conditional-XAML resolution (06-03).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NamespaceDecl {
    /// `None` for the default namespace.
    pub prefix: Option<String>,
    pub uri: String,
    /// Position of the element that declares it.
    pub pos: SourcePos,
}

/// One node of the XAML stream. Objects and properties nest and are always balanced.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum XamlNode {
    /// An element that creates an object. `ty` is `None` when the type is unknown.
    StartObject {
        ty: Option<TypeIndex>,
        /// Qualified name as written (`Border`, `local:MyControl`).
        name: String,
        pos: SourcePos,
    },
    EndObject,
    /// A member assignment: an attribute, a property element, or an implicit content property.
    StartProperty {
        prop: Option<PropertyIndex>,
        /// Name as written (`Text`, `Grid.Row`, `Grid.RowDefinitions`), or the content
        /// property's name when `implicit`.
        name: String,
        pos: SourcePos,
        /// True when the member came from the owner's content property, not from markup.
        implicit: bool,
        /// True when the property's value type is a collection: each object inside is an add.
        collection: bool,
    },
    EndProperty,
    /// An attribute value, unparsed (markup extensions are parsed by 06-02).
    Value {
        text: String,
        pos: SourcePos,
    },
    /// Element text content, whitespace-normalized per XAML rules.
    Text {
        text: String,
        pos: SourcePos,
    },
    /// An `x:` directive on the current object.
    Directive {
        kind: DirectiveKind,
        value: String,
        pos: SourcePos,
    },
}

/// A parsed XAML document.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct XamlDocument {
    pub file: String,
    pub nodes: Vec<XamlNode>,
    /// Every namespace declaration in document order.
    pub namespaces: Vec<NamespaceDecl>,
    /// Every name the schema could not resolve, in document order.
    pub unknowns: Vec<Unknown>,
    /// Evaluated platform/predicate branches in source order (position, prefix, taken).
    pub conditional: Vec<(SourcePos, String, bool)>,
}
