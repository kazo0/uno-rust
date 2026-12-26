//! The XAML front end (XAML-01): tokenizer, parser, typed IR and schema resolution, shared by
//! the runtime loader (06-04) and the Phase 9 compiler.
//!
//! Text goes through [`scanner`] (XML tokens with byte ranges and positions) and [`parser`]
//! (typed, positioned [`XamlNode`]s resolved through [`type_registry`] over `uno-meta`);
//! [`loader`] and [`object_writer`] build the live object graph (XAML-04).

#![forbid(unsafe_code)]

pub mod context;
pub mod deferred;
pub mod error;
pub mod front_end;
pub mod loader;
pub mod markup_extensions;
pub mod namespace;
pub mod node;
pub mod object_writer;
pub mod parser;
pub mod scanner;
pub mod type_registry;
pub mod xuid;

// Compiled key frames and splines use the same animation runtime as the loader.
#[doc(hidden)]
pub use uno_anim;

// Generated applications share the loader's binding runtime.
#[doc(hidden)]
pub use uno_binding;
pub use context::ParseOptions;
pub use error::{XamlParseError, XamlParseException};
pub use front_end::{FoldedDocument, SchemaContext, parse_and_fold};
pub use loader::{
    EventConnector, XamlError, XamlReader, install_styling_loader, load_component_with_events,
    load_dictionary_from_string, load_dictionary_from_uri, resolve_uri,
};
pub use markup_extensions::{
    MarkupArgument, MarkupContext, MarkupExtensionValue, XamlServiceProvider, apply_markup_extension,
    parse_markup_extension, resolve_markup_extension, type_name_index,
};
pub use node::{
    DirectiveKind, NamespaceDecl, SourcePos, Unknown, UnknownKind, XamlDocument, XamlNode,
};
pub use object_writer::{report_deferred_error, take_deferred_errors, take_dropped_entries};
pub use parser::{parse, parse_with_options};
