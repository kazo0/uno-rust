//! The tokenizer seam: XML text to a flat token stream with byte ranges and 1-based positions.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/MeScanner.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlStringParser.cs
//!
//! `roxmltree` (approved under D-15) does the XML work: well-formedness, entity decoding and
//! namespace binding. It is confined to this file; the parser sees only [`Token`]s, so XAML
//! semantics never depend on the XML library. Two XAML-specific adjustments happen here:
//!
//! - DOCTYPE and entity declarations are refused (`allow_dtd: false`), and the byte and depth
//!   limits of [`ParseOptions`] are enforced, all with positioned errors (T-06-01).
//! - A prefix no `xmlns:` declares is not fatal in XAML (D-04): it is bound on the root element
//!   to `ParseOptions::namespaces` or to an "unresolved" marker URI, and the document is
//!   re-tokenized. Positions are always computed on the caller's original text.

use std::ops::Range;

use crate::context::ParseOptions;
use crate::error::XamlParseError;
use crate::namespace::UNRESOLVED_PREFIX_URI;
use crate::node::{NamespaceDecl, SourcePos};

const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";
/// Bound on distinct undeclared prefixes; each costs one re-tokenize.
const MAX_UNDECLARED_PREFIXES: usize = 32;

/// One XML token. Attributes follow their `StartTag`; children follow the attributes; every
/// `StartTag` is closed by an `EndTag`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Token {
    StartTag {
        /// Namespace URI the element's prefix (or default namespace) binds to.
        ns: Option<String>,
        local: String,
        /// Qualified name as written.
        raw: String,
        pos: SourcePos,
        range: Range<usize>,
        /// `xmlns` declarations made on this element.
        decls: Vec<NamespaceDecl>,
    },
    Attribute {
        ns: Option<String>,
        local: String,
        raw: String,
        /// Entity-decoded value.
        value: String,
        pos: SourcePos,
        range: Range<usize>,
    },
    EndTag,
    Text {
        text: String,
        pos: SourcePos,
        range: Range<usize>,
    },
    Comment {
        text: String,
        pos: SourcePos,
    },
}

/// Line-start table over the caller's original text.
struct Lines<'t> {
    text: &'t str,
    starts: Vec<usize>,
    file_id: u32,
}

impl Lines<'_> {
    fn pos(&self, offset: usize) -> SourcePos {
        let line = self.starts.partition_point(|&s| s <= offset).max(1);
        let start = self.starts[line - 1];
        let column = self
            .text
            .get(start..offset)
            .map_or(1, |s| s.chars().count() + 1);
        SourcePos {
            file: self.file_id,
            line: line as u32,
            column: column as u32,
        }
    }
}

/// Text actually handed to `roxmltree`, with any injected prefix declarations.
struct Source {
    text: String,
    insert_at: usize,
    inserted: usize,
}

impl Source {
    /// Maps an offset in the injected text back to the original text.
    fn original(&self, offset: usize) -> usize {
        if offset >= self.insert_at + self.inserted {
            offset - self.inserted
        } else {
            offset.min(self.insert_at)
        }
    }
}

struct Ctx<'a, 'doc, 'input> {
    lines: &'a Lines<'a>,
    src: &'a Source,
    doc: &'doc roxmltree::Document<'input>,
    opts: &'a ParseOptions,
    file: &'a str,
}

impl Ctx<'_, '_, '_> {
    fn pos(&self, src_offset: usize) -> SourcePos {
        self.lines.pos(self.src.original(src_offset))
    }
}

/// Tokenizes `text`. Never panics on malformed input.
pub fn scan(text: &str, file: &str, opts: &ParseOptions) -> Result<Vec<Token>, XamlParseError> {
    let lines = Lines {
        text,
        starts: std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect(),
        file_id: opts.file_id,
    };
    let error = |pos: SourcePos, message: String| XamlParseError {
        file: file.to_owned(),
        line: pos.line,
        column: pos.column,
        message,
    };
    if text.len() > opts.max_document_bytes {
        return Err(error(
            lines.pos(0),
            format!(
                "document is {} bytes; the limit is {} bytes",
                text.len(),
                opts.max_document_bytes
            ),
        ));
    }

    let mut injected: Vec<(String, String)> = Vec::new();
    loop {
        let src = inject(text, &injected)
            .ok_or_else(|| error(lines.pos(0), "no root element".to_owned()))?;
        let options = roxmltree::ParsingOptions {
            allow_dtd: false,
            ..roxmltree::ParsingOptions::default()
        };
        match roxmltree::Document::parse_with_options(&src.text, options) {
            Ok(doc) => {
                let ctx = Ctx {
                    lines: &lines,
                    src: &src,
                    doc: &doc,
                    opts,
                    file,
                };
                let mut out = Vec::new();
                for child in doc.root().children() {
                    visit(&ctx, child, 1, &mut out)?;
                }
                return Ok(out);
            }
            Err(roxmltree::Error::UnknownNamespace(prefix, _))
                if injected.len() < MAX_UNDECLARED_PREFIXES
                    && !injected.iter().any(|(p, _)| *p == prefix) =>
            {
                let uri = opts
                    .namespaces
                    .iter()
                    .find(|(p, _)| *p == prefix)
                    .map_or_else(|| UNRESOLVED_PREFIX_URI.to_owned(), |(_, u)| u.clone());
                injected.push((prefix, uri));
            }
            Err(roxmltree::Error::DtdDetected) => {
                let at = text.find("<!DOCTYPE").unwrap_or(0);
                return Err(error(
                    lines.pos(at),
                    "DOCTYPE and entity declarations are not allowed in XAML".to_owned(),
                ));
            }
            Err(e) => {
                let p = e.pos();
                let at = src.original(offset_at(&src.text, p.row, p.col));
                return Err(error(lines.pos(at), e.to_string()));
            }
        }
    }
}

fn visit(
    ctx: &Ctx<'_, '_, '_>,
    node: roxmltree::Node<'_, '_>,
    depth: usize,
    out: &mut Vec<Token>,
) -> Result<(), XamlParseError> {
    let range = node.range();
    match node.node_type() {
        roxmltree::NodeType::Element => {
            if depth > ctx.opts.max_depth {
                let pos = ctx.pos(range.start);
                return Err(XamlParseError {
                    file: ctx.file.to_owned(),
                    line: pos.line,
                    column: pos.column,
                    message: format!(
                        "elements are nested deeper than the limit of {}",
                        ctx.opts.max_depth
                    ),
                });
            }
            let pos = ctx.pos(range.start);
            let tag = node.tag_name();
            let parent_ns: Vec<(Option<&str>, &str)> = node
                .parent()
                .map(|p| p.namespaces().map(|n| (n.name(), n.uri())).collect())
                .unwrap_or_default();
            let decls = node
                .namespaces()
                .filter(|n| n.uri() != XML_NAMESPACE && n.uri() != UNRESOLVED_PREFIX_URI)
                .filter(|n| !parent_ns.contains(&(n.name(), n.uri())))
                .map(|n| NamespaceDecl {
                    prefix: n.name().map(str::to_owned),
                    uri: n.uri().to_owned(),
                    pos,
                })
                .collect();
            out.push(Token::StartTag {
                ns: tag.namespace().map(str::to_owned),
                local: tag.name().to_owned(),
                raw: element_qname(&ctx.doc.input_text()[range.start..]).to_owned(),
                pos,
                range: ctx.src.original(range.start)..ctx.src.original(range.end),
                decls,
            });
            for a in node.attributes() {
                let q = a.range_qname();
                out.push(Token::Attribute {
                    ns: a.namespace().map(str::to_owned),
                    local: a.name().to_owned(),
                    raw: ctx.doc.input_text()[q.clone()].to_owned(),
                    value: a.value().to_owned(),
                    pos: ctx.pos(q.start),
                    range: ctx.src.original(a.range().start)..ctx.src.original(a.range().end),
                });
            }
            for child in node.children() {
                visit(ctx, child, depth + 1, out)?;
            }
            out.push(Token::EndTag);
        }
        roxmltree::NodeType::Text => out.push(Token::Text {
            text: node.text().unwrap_or_default().to_owned(),
            pos: ctx.pos(range.start),
            range: ctx.src.original(range.start)..ctx.src.original(range.end),
        }),
        roxmltree::NodeType::Comment => out.push(Token::Comment {
            text: node.text().unwrap_or_default().to_owned(),
            pos: ctx.pos(range.start),
        }),
        roxmltree::NodeType::Root | roxmltree::NodeType::PI => {}
    }
    Ok(())
}

/// The qualified name after `<` in a start tag.
fn element_qname(tag: &str) -> &str {
    let name = tag.strip_prefix('<').unwrap_or(tag);
    let end = name
        .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .unwrap_or(name.len());
    &name[..end]
}

/// Copies `text`, adding `xmlns:prefix="uri"` declarations to the root start tag.
/// `None` when no root start tag can be found.
fn inject(text: &str, decls: &[(String, String)]) -> Option<Source> {
    if decls.is_empty() {
        return Some(Source {
            text: text.to_owned(),
            insert_at: 0,
            inserted: 0,
        });
    }
    let at = root_name_end(text)?;
    let mut added = String::new();
    for (prefix, uri) in decls {
        let uri = uri
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;");
        added.push_str(&format!(" xmlns:{prefix}=\"{uri}\""));
    }
    let mut out = String::with_capacity(text.len() + added.len());
    out.push_str(&text[..at]);
    out.push_str(&added);
    out.push_str(&text[at..]);
    Some(Source {
        text: out,
        insert_at: at,
        inserted: added.len(),
    })
}

/// Byte offset just past the root element's name, skipping the prolog.
fn root_name_end(text: &str) -> Option<usize> {
    let mut i = if text.starts_with('\u{feff}') { 3 } else { 0 };
    loop {
        let rest = text.get(i..)?;
        let trimmed = rest.trim_start();
        i += rest.len() - trimmed.len();
        if trimmed.starts_with("<?") {
            i += trimmed.find("?>")? + 2;
        } else if let Some(body) = trimmed.strip_prefix("<!--") {
            i += 4 + body.find("-->")? + 3;
        } else if trimmed.starts_with('<') {
            return Some(i + 1 + element_qname(trimmed).len());
        } else {
            return None;
        }
    }
}

/// Byte offset of a 1-based row/column (column in chars) in `text`, clamped to its length.
fn offset_at(text: &str, row: u32, col: u32) -> usize {
    let line_start = if row <= 1 {
        0
    } else {
        text.match_indices('\n')
            .nth(row as usize - 2)
            .map_or(text.len(), |(i, _)| i + 1)
    };
    text[line_start..]
        .char_indices()
        .nth(col.saturating_sub(1) as usize)
        .map_or(text.len(), |(i, _)| line_start + i)
}
