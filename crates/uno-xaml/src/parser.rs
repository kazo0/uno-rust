//! The XAML parser: scanner tokens to the typed, positioned node stream (XAML-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/XamlPullParser.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlStringParser.cs
//!
//! WinUI's `XamlPullParser` turns scanner output into StartObject / StartProperty / Value /
//! EndProperty / EndObject nodes against the schema context. This follows the same shape over
//! [`crate::scanner::Token`] and resolves names through [`crate::type_registry`]:
//!
//! - an element named `Owner.Member` is a property element (`Grid.RowDefinitions`, or an
//!   attached form such as `Grid.Row` on another element);
//! - bare children and text of an object go to its content property, opened implicitly;
//! - `x:` attributes become `Directive` nodes;
//! - anything the schema cannot resolve keeps its raw name and is recorded in
//!   `XamlDocument::unknowns` (D-04);
//! - conditional XAML (XAML-03) is decided first: an element or attribute in a skipped
//!   namespace (a false conditional predicate, or a `mc:Ignorable` namespace) is dropped with
//!   its subtree before any type or property lookup.

use uno_meta::metadata_api::TypeIndex;

use crate::context::ParseOptions;
use crate::error::XamlParseError;
use crate::namespace::{
    self, ConditionalScope, Inclusion, MARKUP_COMPATIBILITY_NAMESPACE, XamlNamespace,
};
use crate::node::{DirectiveKind, SourcePos, Unknown, UnknownKind, XamlDocument, XamlNode};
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
    let mut scope = ConditionalScope::new(opts.profile);
    root_ignorable(&tokens, &mut scope);
    let mut parser = Parser {
        doc: XamlDocument {
            file: file.to_owned(),
            ..XamlDocument::default()
        },
        stack: Vec::new(),
        scope,
        skipping: 0,
    };
    for token in tokens {
        parser.token(token)?;
    }
    // A known type with no content property (AnimatedIcon, whose `Source` content property is
    // omitted from the model as deferred-v2 REND-05) reports the synthetic
    // `<owner>._UnknownContent` member for its first bare child. When that child is itself an
    // unknown element, the child's unknown type is the real entry; drop the wrapper so the
    // report names it once.
    let unknown_children: Vec<SourcePos> = parser
        .doc
        .unknowns
        .iter()
        .filter(|u| matches!(u.kind, UnknownKind::Type | UnknownKind::Prefix))
        .map(|u| u.pos)
        .collect();
    parser.doc.unknowns.retain(|u| {
        !(u.kind == UnknownKind::Property
            && u.raw_name.ends_with("._UnknownContent")
            && unknown_children.contains(&u.pos))
    });
    Ok(parser.doc)
}

/// Reads the root element's `mc:Ignorable` before anything is resolved: WinUI's scanner
/// pre-processes the first element's attributes for the same reason.
fn root_ignorable(tokens: &[Token], scope: &mut ConditionalScope) {
    let Some(start) = tokens
        .iter()
        .position(|t| matches!(t, Token::StartTag { .. }))
    else {
        return;
    };
    let Token::StartTag { decls, .. } = &tokens[start] else {
        return;
    };
    for token in &tokens[start + 1..] {
        let Token::Attribute {
            ns, local, value, ..
        } = token
        else {
            break;
        };
        if is_ignorable_attribute(ns.as_deref(), local) {
            scope.ignore_prefixes(value, decls);
        }
    }
}

fn is_ignorable_attribute(ns: Option<&str>, local: &str) -> bool {
    ns == Some(MARKUP_COMPATIBILITY_NAMESPACE) && local == "Ignorable"
}

/// The prefix of a qualified name as written (`win` in `win:Margin`).
fn prefix_of(raw: &str) -> Option<&str> {
    raw.split_once(':').map(|(p, _)| p)
}

/// An open element.
enum Frame {
    /// An object element; `content_open` is true while its implicit content property is open.
    Object {
        ty: Option<TypeIndex>,
        name: String,
        content_open: bool,
    },
    /// A property element (`<Grid.RowDefinitions>`).
    Property,
}

struct Parser {
    doc: XamlDocument,
    stack: Vec<Frame>,
    scope: ConditionalScope,
    /// Depth inside a skipped element; while non-zero every token is dropped.
    skipping: usize,
}

impl Parser {
    fn unknown(&mut self, kind: UnknownKind, raw_name: &str, pos: SourcePos) {
        self.doc.unknowns.push(Unknown {
            kind,
            raw_name: raw_name.to_owned(),
            pos,
        });
    }

    fn error(&self, pos: SourcePos, message: String) -> XamlParseError {
        XamlParseError::new(&self.doc.file, pos, message)
    }

    fn token(&mut self, token: Token) -> Result<(), XamlParseError> {
        if self.skipping > 0 {
            match token {
                Token::StartTag { .. } => self.skipping += 1,
                Token::EndTag => self.skipping -= 1,
                _ => {}
            }
            return Ok(());
        }
        match token {
            Token::StartTag {
                ns,
                local,
                raw,
                pos,
                decls,
                ..
            } => {
                // A malformed conditional namespace fails at its declaration, used or not.
                for decl in &decls {
                    self.scope
                        .evaluate_uri(&decl.uri)
                        .map_err(|m| self.error(decl.pos, m))?;
                }
                let ns = match self
                    .scope
                    .decide(prefix_of(&raw), ns.as_deref())
                    .map_err(|m| self.error(pos, m))?
                {
                    Inclusion::Skip => {
                        self.skipping = 1;
                        return Ok(());
                    }
                    Inclusion::Keep(uri) => namespace::classify(uri),
                };
                self.doc.namespaces.extend(decls);
                let in_object = matches!(self.stack.last(), Some(Frame::Object { .. }));
                match local.split_once('.') {
                    Some((owner, member)) if in_object => {
                        self.close_content();
                        self.start_property_element(ns, owner, member, raw, pos);
                    }
                    _ => {
                        self.open_content(pos);
                        self.start_object(ns, &local, raw, pos);
                    }
                }
            }
            Token::Attribute {
                ns,
                local,
                raw,
                value,
                pos,
                ..
            } => {
                // `mc:Ignorable` on the root was consumed by `root_ignorable`.
                if self.stack.len() == 1 && is_ignorable_attribute(ns.as_deref(), &local) {
                    return Ok(());
                }
                match self
                    .scope
                    .decide(prefix_of(&raw), ns.as_deref())
                    .map_err(|m| self.error(pos, m))?
                {
                    Inclusion::Skip => {}
                    Inclusion::Keep(uri) => self.attribute(uri, &local, raw, value, pos),
                }
            }
            Token::Text { text, pos, .. } => {
                let text = collapse_whitespace(&text);
                if !text.is_empty() {
                    self.open_content(pos);
                    self.doc.nodes.push(XamlNode::Text { text, pos });
                }
            }
            Token::EndTag => match self.stack.pop() {
                Some(Frame::Object { content_open, .. }) => {
                    if content_open {
                        self.doc.nodes.push(XamlNode::EndProperty);
                    }
                    self.doc.nodes.push(XamlNode::EndObject);
                }
                Some(Frame::Property) => self.doc.nodes.push(XamlNode::EndProperty),
                None => {}
            },
            Token::Comment { .. } => {}
        }
        Ok(())
    }

    fn start_object(&mut self, ns: XamlNamespace<'_>, local: &str, raw: String, pos: SourcePos) {
        let ty = type_registry::resolve_element(ns, local);
        let intrinsic = ns == XamlNamespace::Xaml && type_registry::is_intrinsic_element(local);
        if ty.is_none() && !intrinsic {
            let kind = match ns {
                XamlNamespace::Unresolved => UnknownKind::Prefix,
                _ => UnknownKind::Type,
            };
            self.unknown(kind, &raw, pos);
        }
        self.doc.nodes.push(XamlNode::StartObject {
            ty,
            name: raw.clone(),
            pos,
        });
        self.stack.push(Frame::Object {
            ty,
            name: raw,
            content_open: false,
        });
    }

    fn start_property_element(
        &mut self,
        ns: XamlNamespace<'_>,
        owner: &str,
        member: &str,
        raw: String,
        pos: SourcePos,
    ) {
        let prop = type_registry::resolve_element(ns, owner)
            .and_then(|t| type_registry::resolve_property(t, member));
        if prop.is_none() {
            let kind = match ns {
                XamlNamespace::Unresolved => UnknownKind::Prefix,
                _ => UnknownKind::Property,
            };
            self.unknown(kind, &raw, pos);
        }
        self.doc.nodes.push(XamlNode::StartProperty {
            prop,
            name: raw,
            pos,
            implicit: false,
            collection: prop.is_some_and(type_registry::is_collection_property),
        });
        self.stack.push(Frame::Property);
    }

    /// Opens the current object's content property before its first bare child or text.
    fn open_content(&mut self, pos: SourcePos) {
        let Some(Frame::Object {
            ty,
            name,
            content_open,
        }) = self.stack.last_mut()
        else {
            return;
        };
        if *content_open {
            return;
        }
        *content_open = true;
        let ty = *ty;
        let element = name.clone();
        let content = ty.and_then(type_registry::content_property);
        let (name, collection) = match (content, ty) {
            (Some(p), _) => (
                uno_meta::metadata_api::property_info(p)
                    .map(|i| i.name().to_owned())
                    .unwrap_or_default(),
                type_registry::is_collection_property(p),
            ),
            // A collection or dictionary type takes its children as items (`_Items`).
            (None, Some(t)) if type_registry::is_collection_type(t) => ("_Items".to_owned(), true),
            (None, known) => {
                // An unknown type is already reported; report a known type with no content
                // unless its content is initialization text or a template's root.
                if known.is_some_and(|t| !type_registry::takes_initialization_content(t)) {
                    self.unknown(
                        UnknownKind::Property,
                        &format!("{element}._UnknownContent"),
                        pos,
                    );
                }
                ("_UnknownContent".to_owned(), false)
            }
        };
        self.doc.nodes.push(XamlNode::StartProperty {
            prop: content,
            name,
            pos,
            implicit: true,
            collection,
        });
    }

    /// Closes an open implicit content property before a property element.
    fn close_content(&mut self) {
        if let Some(Frame::Object { content_open, .. }) = self.stack.last_mut()
            && *content_open
        {
            *content_open = false;
            self.doc.nodes.push(XamlNode::EndProperty);
        }
    }

    fn attribute(
        &mut self,
        ns: Option<&str>,
        local: &str,
        raw: String,
        value: String,
        pos: SourcePos,
    ) {
        let owner = match self.stack.last() {
            Some(Frame::Object { ty, .. }) => *ty,
            _ => None,
        };
        let class = namespace::classify(ns);
        if class == XamlNamespace::Xaml
            && let Some(kind) = DirectiveKind::from_local_name(local)
        {
            self.doc
                .nodes
                .push(XamlNode::Directive { kind, value, pos });
            return;
        }
        let prop = match (local.split_once('.'), class) {
            // `Grid.Row="1"`: attached or qualified, owner resolved in the attribute's namespace.
            (Some((owner_name, member)), XamlNamespace::Presentation | XamlNamespace::Using(_)) => {
                type_registry::resolve_element(class, owner_name)
                    .and_then(|t| type_registry::resolve_property(t, member))
            }
            // A plain member of the element's own type: unprefixed, or prefixed with a (kept
            // conditional) alias of the presentation namespace (`contract7Present:Margin`).
            (None, XamlNamespace::Presentation) => {
                owner.and_then(|o| type_registry::resolve_property(o, local))
            }
            _ => None,
        };
        if prop.is_none() {
            let kind = match class {
                XamlNamespace::Unresolved => UnknownKind::Prefix,
                _ => UnknownKind::Property,
            };
            self.unknown(kind, &raw, pos);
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
}

/// XML whitespace normalization for XAML text: runs of space, tab, CR and LF become one space,
/// leading and trailing whitespace is dropped.
fn collapse_whitespace(text: &str) -> String {
    text.split([' ', '\t', '\r', '\n'])
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
