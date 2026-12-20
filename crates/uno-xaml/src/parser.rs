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
//!   its subtree before any type or property lookup;
//! - text follows XAML's mixed-content whitespace rules (`Logic_TextContent`): whitespace-only
//!   text is kept only where a whitespace-significant collection (`InlineCollection`) takes it,
//!   runs of whitespace collapse to one space, the first and last runs are trimmed, text next
//!   to a trim-surrounding element (`LineBreak`) is trimmed on that side, and
//!   `xml:space="preserve"` (inherited by descendants) keeps text verbatim.

use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex};
use uno_meta::tables::{TYPE_INLINECOLLECTION, TYPE_LINEBREAK, VALUE_KIND_STRING};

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
    // Comments carry nothing; dropping them up front lets text see its real neighbour.
    let mut tokens = tokens
        .into_iter()
        .filter(|t| !matches!(t, Token::Comment { .. }))
        .peekable();
    while let Some(token) = tokens.next() {
        parser.token(token, tokens.peek())?;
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

/// The `xml:space` attribute (`http://www.w3.org/XML/1998/namespace`).
const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// An open element. `preserve` is the `xml:space="preserve"` state in effect for its content.
enum Frame {
    /// An object element; `content_open` is true while its implicit content property is open.
    /// `previous_child` is the type of the last child element that ended (WinUI's
    /// `CurrentPreviousChildType`), `None` before the first.
    Object {
        ty: Option<TypeIndex>,
        name: String,
        content_open: bool,
        preserve: bool,
        previous_child: Option<Option<TypeIndex>>,
    },
    /// A property element (`<Grid.RowDefinitions>`).
    Property { prop: Option<PropertyIndex>, preserve: bool },
}

impl Frame {
    fn preserve(&self) -> bool {
        match self {
            Frame::Object { preserve, .. } | Frame::Property { preserve, .. } => *preserve,
        }
    }

    fn set_preserve(&mut self, value: bool) {
        match self {
            Frame::Object { preserve, .. } | Frame::Property { preserve, .. } => *preserve = value,
        }
    }
}

/// The member text would go to (WinUI `CurrentMember`).
enum Member {
    /// No member is open: text would start the element's content.
    None,
    /// A member the schema resolved.
    Known(PropertyIndex),
    /// The implicit items of a collection type (`CurrentInItemsProperty`).
    Items(Option<TypeIndex>),
    /// A member the schema does not know.
    Unknown,
}

/// What follows a text token (WinUI's `m_Scanner->Peek`).
enum Next {
    /// An object element and its type.
    Element(Option<TypeIndex>),
    PropertyElement,
    EndTag,
    Other,
}

/// `[ClassFlags(IsWhitespaceSignificant = true)]`: whitespace-only text between its items is
/// content (winui@14364e6c src/dxaml/xcp/tools/XCPTypesAutoGen/XamlOM/Model/Microsoft.UI.Xaml.Documents.cs:374).
fn is_whitespace_significant(ty: TypeIndex) -> bool {
    ty.0 == TYPE_INLINECOLLECTION
}

/// `[ClassFlags(TrimSurroundingWhitespace = true)]`: text on either side is trimmed toward it
/// (winui@14364e6c src/dxaml/xcp/tools/XCPTypesAutoGen/XamlOM/Model/Microsoft.UI.Xaml.Documents.cs:808).
fn trims_surrounding_whitespace(ty: Option<TypeIndex>) -> bool {
    ty.is_some_and(|ty| ty.0 == TYPE_LINEBREAK)
}

fn is_xml_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

/// The value type of a property.
fn property_type(prop: PropertyIndex) -> Option<TypeIndex> {
    metadata_api::property_info(prop).map(|info| TypeIndex(info.value_type()))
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

    fn inclusion<'a>(&mut self, raw: &str, ns: Option<&'a str>, pos: SourcePos) -> Result<Inclusion<'a>, XamlParseError> {
        let prefix = prefix_of(raw);
        let decision = self.scope.decide(prefix, ns).map_err(|m| self.error(pos, m))?;
        let profile = self.scope.profile;
        if ns.is_some_and(|uri| uri.contains('?'))
            || prefix.is_some_and(|p| profile.included_prefixes().contains(&p) || profile.excluded_prefixes().contains(&p))
        {
            self.doc.conditional.push((pos, prefix.unwrap_or_default().to_owned(), matches!(decision, Inclusion::Keep(_))));
        }
        Ok(decision)
    }

    fn token(&mut self, token: Token, next: Option<&Token>) -> Result<(), XamlParseError> {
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
                let ns = match self.inclusion(&raw, ns.as_deref(), pos)? {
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
                // Preserve the compiler's one private directive even under mc:Ignorable.
                // The runtime object writer ignores it like other compiler metadata.
                if ns.as_deref() == Some("urn:uno-rust:xamlc") && local == "Compile" {
                    self.doc.nodes.push(XamlNode::Directive {
                        kind: DirectiveKind::Compile,
                        value,
                        pos,
                    });
                    return Ok(());
                }
                // `xml:space` is scanner state, not a member: it sets whitespace handling for
                // the element's content and its descendants.
                if ns.as_deref() == Some(XML_NAMESPACE) && local == "space" {
                    if let Some(frame) = self.stack.last_mut() {
                        frame.set_preserve(value == "preserve");
                    }
                    return Ok(());
                }
                match self.inclusion(&raw, ns.as_deref(), pos)? {
                    Inclusion::Skip => {}
                    Inclusion::Keep(uri) => self.attribute(uri, &local, raw, value, pos),
                }
            }
            Token::Text { text, pos, .. } => {
                let next = self.classify_next(next);
                if let Some(text) = self.text_content(&text, &next) {
                    self.open_content(pos);
                    self.doc.nodes.push(XamlNode::Text { text, pos });
                }
            }
            Token::EndTag => match self.stack.pop() {
                Some(Frame::Object { content_open, ty, .. }) => {
                    if content_open {
                        self.doc.nodes.push(XamlNode::EndProperty);
                    }
                    self.doc.nodes.push(XamlNode::EndObject);
                    // winui@14364e6c src/dxaml/xcp/core/Parser/XamlPullParser.cpp:217
                    // (`Logic_EndObject`): the parent remembers its previous child's type.
                    if let Some(Frame::Object { previous_child, .. }) =
                        self.stack.iter_mut().rev().find(|f| matches!(f, Frame::Object { .. }))
                    {
                        *previous_child = Some(ty);
                    }
                }
                Some(Frame::Property { .. }) => self.doc.nodes.push(XamlNode::EndProperty),
                None => {}
            },
            Token::Comment { .. } => {}
        }
        Ok(())
    }

    /// The kind of the token after a text run.
    fn classify_next(&self, next: Option<&Token>) -> Next {
        match next {
            Some(Token::StartTag { ns, local, .. }) => {
                let in_object = matches!(self.stack.last(), Some(Frame::Object { .. }));
                if in_object && local.contains('.') {
                    Next::PropertyElement
                } else {
                    Next::Element(type_registry::resolve_element(namespace::classify(ns.as_deref()), local))
                }
            }
            Some(Token::EndTag) => Next::EndTag,
            _ => Next::Other,
        }
    }

    /// The member text in the current element would go to.
    fn current_member(&self) -> Member {
        match self.stack.last() {
            Some(Frame::Property { prop: Some(prop), .. }) => Member::Known(*prop),
            Some(Frame::Property { prop: None, .. }) => Member::Unknown,
            Some(Frame::Object { ty, content_open: true, .. }) => match ty.and_then(type_registry::content_property) {
                Some(prop) => Member::Known(prop),
                None if ty.is_some_and(type_registry::is_collection_type) => Member::Items(*ty),
                None => Member::Unknown,
            },
            _ => Member::None,
        }
    }

    /// The type and previous child of the nearest object element.
    fn current_object(&self) -> (Option<TypeIndex>, Option<Option<TypeIndex>>) {
        self.stack
            .iter()
            .rev()
            .find_map(|f| match f {
                Frame::Object { ty, previous_child, .. } => Some((*ty, *previous_child)),
                Frame::Property { .. } => None,
            })
            .unwrap_or((None, None))
    }

    /// The text a text token contributes, or `None` when it is discarded: WinUI's
    /// `Logic_TextContent` (winui@14364e6c src/dxaml/xcp/core/Parser/XamlPullParser.cpp:383).
    fn text_content(&self, text: &str, next: &Next) -> Option<String> {
        if text.is_empty() {
            return None;
        }
        let preserve = self.stack.last().is_some_and(Frame::preserve);
        if text.chars().all(is_xml_whitespace) && self.is_discardable_whitespace(preserve, next) {
            return None;
        }
        if preserve {
            // winui@14364e6c src/dxaml/xcp/core/Parser/XamlPullParser.cpp:487: preserved text
            // is neither collapsed nor trimmed.
            return Some(text.to_owned());
        }
        // winui@14364e6c src/dxaml/xcp/core/Parser/XamlPullParser.cpp:650
        // (`Logic_ApplyFinalTextTrimming`): trailing whitespace goes before an end tag, a
        // property element or a trim-surrounding element; leading whitespace goes at the start
        // of the content or after a trim-surrounding element.
        let (_, previous_child) = self.current_object();
        let trim_start = previous_child.is_none_or(trims_surrounding_whitespace);
        let trim_end = match next {
            Next::EndTag | Next::PropertyElement => true,
            Next::Element(ty) => trims_surrounding_whitespace(*ty),
            Next::Other => false,
        };
        let mut text = collapse_whitespace(text);
        if trim_start {
            text = text.trim_start_matches(' ').to_owned();
        }
        if trim_end {
            text.truncate(text.trim_end_matches(' ').len());
        }
        (!text.is_empty()).then_some(text)
    }

    /// Whether whitespace-only text is dropped before any trimming: WinUI's
    /// `Logic_IsDiscardableWhitespace` (winui@14364e6c src/dxaml/xcp/core/Parser/XamlPullParser.cpp:988).
    fn is_discardable_whitespace(&self, preserve: bool, next: &Next) -> bool {
        let member = self.current_member();
        let (ty, previous_child) = self.current_object();
        match member {
            // Unknown members keep whitespace, to preserve as much information as possible.
            Member::Unknown => false,
            Member::Items(collection) => !collection.is_some_and(is_whitespace_significant),
            _ => match next {
                // Whitespace before a child element is content only where the member (or, with
                // no member open, the content property) is a whitespace-significant collection.
                Next::Element(_) => {
                    let prop = match member {
                        Member::Known(prop) => Some(prop),
                        _ => ty.and_then(type_registry::content_property),
                    };
                    !prop.and_then(property_type).is_some_and(is_whitespace_significant)
                }
                // Preserved whitespace alone before an end tag is content in a property element
                // with no other child, or in an element whose content property takes a string or
                // is a whitespace-significant collection (winui XamlPullParser.cpp:1096).
                Next::EndTag if preserve => match member {
                    Member::Known(_) => previous_child.is_some(),
                    _ => !ty.and_then(type_registry::content_property).is_some_and(|prop| {
                        metadata_api::property_info(prop).is_some_and(|info| info.value_kind() == VALUE_KIND_STRING)
                            || property_type(prop).is_some_and(is_whitespace_significant)
                    }),
                },
                _ => true,
            },
        }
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
        let preserve = self.stack.last().is_some_and(Frame::preserve);
        self.stack.push(Frame::Object {
            ty,
            name: raw,
            content_open: false,
            preserve,
            previous_child: None,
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
        let preserve = self.stack.last().is_some_and(Frame::preserve);
        self.stack.push(Frame::Property { prop, preserve });
    }

    /// Opens the current object's content property before its first bare child or text.
    fn open_content(&mut self, pos: SourcePos) {
        let Some(Frame::Object {
            ty,
            name,
            content_open,
            ..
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

/// XML whitespace normalization for XAML text: each run of space, tab, CR and LF becomes one
/// space (`XamlText` collapsing); trimming is decided by the caller.
fn collapse_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_run = false;
    for c in text.chars() {
        if is_xml_whitespace(c) {
            if !in_run {
                out.push(' ');
            }
            in_run = true;
        } else {
            out.push(c);
            in_run = false;
        }
    }
    out
}
