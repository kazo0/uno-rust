//! `PropertyPathParser`: the WinUI binding path grammar (BIND-01 path half).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathParser.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathParser.h
//!
//! `PropertyPathParser::Parse` walks the path once, collecting dotted property names,
//! parenthesised attached properties `(Owner.Property)`, numeric indexers `[3]` and string
//! indexers `[key]` / `["key"]`. This is the same state machine with two deliberate
//! tightenings from the plan's behavior list:
//! - An empty path is a typed error (WinUI's parser returns a single `SourceAccess` step); the
//!   binding expression handles the empty path before calling `parse`.
//! - A leading `.` and stray `]`/`)` outside a step are typed errors (WinUI's parser happens to
//!   accept `.A` as `A` and `A]B` as a property named `A]B`); malformed input never panics
//!   (T-04-11).
//!
//! Attached owners resolve through the metadata API at parse time (`(Canvas.Left)` resolves
//! `Canvas` to its `TypeIndex` and checks `Left` is declared on it); an unknown owner or
//! property is a typed error carrying the input offset.

use std::fmt;
use std::rc::Rc;

use smallvec::SmallVec;
use uno_meta::metadata_api::{TypeIndex, property_by_name, type_by_name};
use uno_meta::tables::TYPES;

/// One step of a parsed binding path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PathStep {
    /// A dotted property name (`A.B`).
    Property { name: Rc<str> },
    /// A parenthesised attached property (`(Canvas.Left)`).
    AttachedProperty { owner: TypeIndex, name: Rc<str> },
    /// A numeric indexer (`Items[3]`).
    IntIndexer(u32),
    /// A string indexer (`Map[key]` or `Map["key"]`).
    StringIndexer(Rc<str>),
}

/// Which part of the grammar failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathParseErrorKind {
    EmptyPath,
    MissingPropertyAfterDot,
    UnclosedAttachedProperty,
    InvalidAttachedProperty,
    UnknownOwnerType,
    UnknownAttachedProperty,
    UnclosedIndexer,
    InvalidIndexer,
    UnexpectedCharacter,
}

impl fmt::Display for PathParseErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            PathParseErrorKind::EmptyPath => "empty property path",
            PathParseErrorKind::MissingPropertyAfterDot => "expected a property after '.'",
            PathParseErrorKind::UnclosedAttachedProperty => "unclosed attached property '('",
            PathParseErrorKind::InvalidAttachedProperty => "invalid attached property syntax",
            PathParseErrorKind::UnknownOwnerType => "unknown attached property owner type",
            PathParseErrorKind::UnknownAttachedProperty => "unknown attached property",
            PathParseErrorKind::UnclosedIndexer => "unclosed indexer '['",
            PathParseErrorKind::InvalidIndexer => "invalid indexer",
            PathParseErrorKind::UnexpectedCharacter => "unexpected character",
        })
    }
}

/// A malformed binding path: what failed and the byte offset in the input where it failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathParseError {
    pub kind: PathParseErrorKind,
    pub offset: usize,
}

impl PathParseError {
    fn new(kind: PathParseErrorKind, offset: usize) -> Self {
        PathParseError { kind, offset }
    }
}

impl fmt::Display for PathParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at offset {}", self.kind, self.offset)
    }
}

impl std::error::Error for PathParseError {}

/// Resolves an attached property's owner name. A full type name resolves directly; a XAML
/// default-namespace shorthand (`Canvas`, `Grid`) resolves to the unique model type whose full
/// name ends with `.Canvas`.
fn resolve_owner(name: &str) -> Option<TypeIndex> {
    if let Some(index) = type_by_name(name) {
        return Some(index);
    }
    let suffix = format!(".{name}");
    let mut found = None;
    for info in TYPES {
        if info.name.ends_with(&suffix) {
            if found.is_some() {
                return None;
            }
            found = Some(TypeIndex(info.id));
        }
    }
    found
}

/// Parses a WinUI binding path into its steps.
pub fn parse(path: &str) -> Result<SmallVec<[PathStep; 4]>, PathParseError> {
    if path.is_empty() {
        return Err(PathParseError::new(PathParseErrorKind::EmptyPath, 0));
    }
    let bytes = path.as_bytes();
    let len = bytes.len();
    let mut steps: SmallVec<[PathStep; 4]> = SmallVec::new();
    let mut i = 0usize;
    let mut after_dot = false;

    while i < len {
        match bytes[i] {
            b'(' => {
                let start = i;
                let close = match path[i + 1..].find(')') {
                    Some(offset) => i + 1 + offset,
                    None => {
                        return Err(PathParseError::new(
                            PathParseErrorKind::UnclosedAttachedProperty,
                            start,
                        ));
                    }
                };
                let inner = &path[i + 1..close];
                let Some((owner_name, property_name)) = inner.split_once('.') else {
                    return Err(PathParseError::new(
                        PathParseErrorKind::InvalidAttachedProperty,
                        start,
                    ));
                };
                if owner_name.is_empty()
                    || property_name.is_empty()
                    || property_name.contains('.')
                {
                    return Err(PathParseError::new(
                        PathParseErrorKind::InvalidAttachedProperty,
                        start,
                    ));
                }
                let owner = resolve_owner(owner_name).ok_or_else(|| {
                    PathParseError::new(PathParseErrorKind::UnknownOwnerType, start + 1)
                })?;
                if property_by_name(owner, property_name).is_none() {
                    return Err(PathParseError::new(
                        PathParseErrorKind::UnknownAttachedProperty,
                        start + 1,
                    ));
                }
                steps.push(PathStep::AttachedProperty {
                    owner,
                    name: Rc::from(property_name),
                });
                after_dot = false;
                i = close + 1;
                if i < len && !matches!(bytes[i], b'.' | b'[') {
                    return Err(PathParseError::new(
                        PathParseErrorKind::UnexpectedCharacter,
                        i,
                    ));
                }
            }
            b'[' => {
                if after_dot {
                    return Err(PathParseError::new(
                        PathParseErrorKind::MissingPropertyAfterDot,
                        i,
                    ));
                }
                let start = i;
                let close = match path[i + 1..].find(']') {
                    Some(offset) => i + 1 + offset,
                    None => {
                        return Err(PathParseError::new(
                            PathParseErrorKind::UnclosedIndexer,
                            start,
                        ));
                    }
                };
                let raw = &path[i + 1..close];
                let step = if raw.bytes().all(|byte| byte.is_ascii_digit()) {
                    // WinUI's `IsNumericIndex("")` is true and `_wtoi("")` is 0.
                    let value: u32 = if raw.is_empty() {
                        0
                    } else {
                        raw.parse().map_err(|_| {
                            PathParseError::new(PathParseErrorKind::InvalidIndexer, start + 1)
                        })?
                    };
                    PathStep::IntIndexer(value)
                } else {
                    let text = raw
                        .strip_prefix('"')
                        .and_then(|rest| rest.strip_suffix('"'))
                        .unwrap_or(raw);
                    PathStep::StringIndexer(Rc::from(text))
                };
                steps.push(step);
                after_dot = false;
                i = close + 1;
                if i < len && !matches!(bytes[i], b'.' | b'[') {
                    return Err(PathParseError::new(
                        PathParseErrorKind::UnexpectedCharacter,
                        i,
                    ));
                }
            }
            b'.' => {
                if after_dot || i == 0 {
                    return Err(PathParseError::new(
                        PathParseErrorKind::MissingPropertyAfterDot,
                        i,
                    ));
                }
                after_dot = true;
                i += 1;
                if i >= len {
                    return Err(PathParseError::new(
                        PathParseErrorKind::MissingPropertyAfterDot,
                        i,
                    ));
                }
            }
            b']' | b')' => {
                return Err(PathParseError::new(
                    PathParseErrorKind::UnexpectedCharacter,
                    i,
                ));
            }
            _ => {
                let start = i;
                while i < len && !matches!(bytes[i], b'.' | b'[' | b']' | b')') {
                    i += 1;
                }
                if i == start {
                    return Err(PathParseError::new(
                        PathParseErrorKind::UnexpectedCharacter,
                        i,
                    ));
                }
                steps.push(PathStep::Property {
                    name: Rc::from(&path[start..i]),
                });
                after_dot = false;
            }
        }
    }

    Ok(steps)
}
