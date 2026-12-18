//! The XAML front end (XAML-01): tokenizer, parser, typed IR and schema resolution, shared by
//! the runtime loader (06-04) and the Phase 9 compiler.
//!
//! Text goes through [`scanner`] (XML tokens with byte ranges and positions) and [`parser`]
//! (typed, positioned [`XamlNode`]s resolved through [`type_registry`] over `uno-meta`).

#![forbid(unsafe_code)]

pub mod context;
pub mod error;
pub mod loader;
pub mod markup_extensions;
pub mod namespace;
pub mod node;
pub mod object_writer;
pub mod parser;
pub mod scanner;
pub mod type_registry;

pub use context::ParseOptions;
pub use error::XamlParseError;
pub use loader::{XamlError, XamlReader};
pub use markup_extensions::{
    MarkupArgument, MarkupContext, MarkupExtensionValue, XamlServiceProvider, apply_markup_extension,
    parse_markup_extension, resolve_markup_extension, type_name_index,
};
pub use node::{
    DirectiveKind, NamespaceDecl, SourcePos, Unknown, UnknownKind, XamlDocument, XamlNode,
};
pub use parser::{parse, parse_with_options};
