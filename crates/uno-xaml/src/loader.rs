//! The runtime XAML loader (XAML-04): `XamlReader.Load` and the URI entry points.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/XamlReader.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/XamlReader.cs
//! Implements: Microsoft.UI.Xaml.Markup.XamlReader
//!
//! `XamlReader::load` parses with the untrusted limits (`ParseOptions::untrusted`, 06-01) and
//! hands the node stream to [`crate::object_writer`]. URIs (`ms-appx:///`, or relative to the
//! document's base URI) always pass through `uno_imaging::ms_appx::resolve` before the package
//! provider sees them, so a lookup can never leave the package root (T-06-06).

use std::fmt;

use uno_base::Strong;
use uno_props::{DependencyObject, MarkupExtensionError};

use crate::context::ParseOptions;
use crate::error::XamlParseError;
use crate::node::SourcePos;
use crate::object_writer;
use crate::parser;

/// A load failure. Every variant carries the file, line and column it happened at;
/// `Display` is `file:line:column: message`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum XamlError {
    /// Malformed markup, an unknown type or member, or a value that does not convert.
    Parse(XamlParseError),
    /// A markup extension failed to provide its value (`at` holds the extension's position).
    MarkupExtension {
        at: XamlParseError,
        error: MarkupExtensionError,
    },
}

impl XamlError {
    /// A positioned error in `file`.
    pub fn at(file: &str, pos: SourcePos, message: impl Into<String>) -> XamlError {
        XamlError::Parse(XamlParseError::new(file, pos, message))
    }

    /// The positioned error underneath.
    pub fn position(&self) -> &XamlParseError {
        match self {
            XamlError::Parse(error) | XamlError::MarkupExtension { at: error, .. } => error,
        }
    }

    /// The message, without the position.
    pub fn message(&self) -> &str {
        &self.position().message
    }
}

impl From<XamlParseError> for XamlError {
    fn from(error: XamlParseError) -> Self {
        XamlError::Parse(error)
    }
}

impl fmt::Display for XamlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.position().fmt(f)
    }
}

impl std::error::Error for XamlError {}

/// The file name errors report for a document with no URI.
const STRING_DOCUMENT: &str = "<string>";

/// Entry points for `Microsoft.UI.Xaml.Markup.XamlReader`.
pub struct XamlReader;

impl XamlReader {
    /// `XamlReader.Load(xaml)`: builds the object graph `text` describes. `base_uri` is the
    /// URI relative `Source` values resolve against. Uses the untrusted parse limits.
    pub fn load(text: &str, base_uri: Option<&str>) -> Result<Strong<DependencyObject>, XamlError> {
        Self::load_with_options(text, base_uri, &ParseOptions::untrusted())
    }

    /// [`XamlReader::load`] with explicit parse options (`ParseOptions::trusted_embedded` for
    /// repo-controlled embedded XAML only).
    pub fn load_with_options(
        text: &str,
        base_uri: Option<&str>,
        options: &ParseOptions,
    ) -> Result<Strong<DependencyObject>, XamlError> {
        let file = base_uri.unwrap_or(STRING_DOCUMENT);
        let doc = parser::parse_with_options(text, file, options)?;
        object_writer::write_document(&doc, base_uri)
    }

    /// Loads the XAML file at `uri` (`ms-appx:///...`) from the registered package provider.
    pub fn load_from_uri(uri: &str) -> Result<Strong<DependencyObject>, XamlError> {
        let text = package_text(uri)?;
        Self::load(text, Some(uri))
    }
}

/// The text of the package file at `uri`, resolved and root-confined.
pub(crate) fn package_text(uri: &str) -> Result<&'static str, XamlError> {
    let error = |message: String| XamlError::at(uri, SourcePos::default(), message);
    let path = uno_imaging::ms_appx::resolve(uri)
        .map_err(|e| error(format!("invalid XAML URI '{uri}': {e}")))?;
    uno_imaging::package_provider::lookup(&path)
        .ok_or_else(|| error(format!("no package file at '{uri}'")))
}
