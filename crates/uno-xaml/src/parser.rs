//! The XAML parser: scanner tokens to the typed, positioned node stream (XAML-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/XamlPullParser.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlStringParser.cs
//!
//! WinUI's `XamlPullParser` turns scanner output into StartObject / StartProperty / Value /
//! EndProperty / EndObject nodes against the schema context. This follows the same shape over
//! [`crate::scanner::Token`] and resolves names through [`crate::type_registry`]; anything the
//! schema cannot resolve is kept with its raw name and recorded in `XamlDocument::unknowns`.

use uno_meta::metadata_api::TypeIndex;

use crate::context::ParseOptions;
use crate::error::XamlParseError;
use crate::namespace::{self, XamlNamespace};
use crate::node::{SourcePos, Unknown, UnknownKind, XamlDocument, XamlNode};
use crate::scanner::{self, Token};
use crate::type_registry;

/// Parses `text` with [`ParseOptions::untrusted`].
pub fn parse(text: &str, file: &str) -> Result<XamlDocument, XamlParseError> {
    parse_with_options(text, file, &ParseOptions::untrusted())
}

/// Parses `text` with explicit options. Malformed or hostile input returns a positioned
/// error; it never panics.
pub fn parse_with_options(
    text: &str,
    file: &str,
    opts: &ParseOptions,
) -> Result<XamlDocument, XamlParseError> {
    let tokens = scanner::scan(text, file, opts)?;
    let mut parser = Parser {
        doc: XamlDocument {
            file: file.to_owned(),
            ..XamlDocument::default()
        },
        stack: Vec::new(),
    };
    for token in tokens {
        parser.token(token);
    }
    Ok(parser.doc)
}

/// An open element.
struct Frame {
    ty: Option<TypeIndex>,
}

struct Parser {
    doc: XamlDocument,
    stack: Vec<Frame>,
}

impl Parser {
    fn unknown(&mut self, kind: UnknownKind, raw_name: &str, pos: SourcePos) {
        self.doc.unknowns.push(Unknown {
            kind,
            raw_name: raw_name.to_owned(),
            pos,
        });
    }

    fn token(&mut self, token: Token) {
        match token {
            Token::StartTag {
                ns,
                local,
                raw,
                pos,
                decls,
                ..
            } => {
                self.doc.namespaces.extend(decls);
                let ns = namespace::classify(ns.as_deref());
                let ty = type_registry::resolve_type(ns, &local);
                if ty.is_none() {
                    let kind = match ns {
                        XamlNamespace::Unresolved => UnknownKind::Prefix,
                        _ => UnknownKind::Type,
                    };
                    self.unknown(kind, &raw, pos);
                }
                self.doc
                    .nodes
                    .push(XamlNode::StartObject { ty, name: raw, pos });
                self.stack.push(Frame { ty });
            }
            Token::Attribute {
                ns,
                local,
                raw,
                value,
                pos,
                ..
            } => {
                let owner = self.stack.last().and_then(|f| f.ty);
                let prop = match (namespace::classify(ns.as_deref()), owner) {
                    (XamlNamespace::Presentation, Some(owner)) if ns.is_none() => {
                        type_registry::resolve_property(owner, &local)
                    }
                    _ => None,
                };
                if prop.is_none() {
                    self.unknown(UnknownKind::Property, &raw, pos);
                }
                self.doc.nodes.push(XamlNode::StartProperty {
                    prop,
                    name: raw,
                    pos,
                    implicit: false,
                    collection: false,
                });
                self.doc.nodes.push(XamlNode::Value { text: value, pos });
                self.doc.nodes.push(XamlNode::EndProperty);
            }
            Token::Text { text, pos, .. } => {
                let text = collapse_whitespace(&text);
                if !text.is_empty() {
                    self.doc.nodes.push(XamlNode::Text { text, pos });
                }
            }
            Token::EndTag => {
                self.stack.pop();
                self.doc.nodes.push(XamlNode::EndObject);
            }
            Token::Comment { .. } => {}
        }
    }
}

/// XML whitespace normalization for XAML text: runs of space, tab, CR and LF become one space,
/// leading and trailing whitespace is dropped.
fn collapse_whitespace(text: &str) -> String {
    text.split([' ', '\t', '\r', '\n'])
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
