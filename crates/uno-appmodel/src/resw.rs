//! `.resw` string tables: `<root><data name="Key"><value>Text</value></data></root>`.
//!
//! Port of:
//!   uno@2644c82a6f src/SourceGenerators/Uno.UI.Tasks/ResourcesGenerator/ResourcesGenerationTask.cs
//!
//! Uno converts `.resw` files to binary `.upri` tables at build time; the runtime loader reads
//! the XML directly instead. The parse uses the XAML scanner's limits (T-06-11): at most 1 MiB of
//! input, and DOCTYPE/entity declarations are refused. Malformed input is a [`ReswError`], never
//! a panic.

use std::collections::HashMap;
use std::fmt;

/// The XAML scanner's untrusted-document byte cap (`ParseOptions::untrusted`).
pub const MAX_RESW_BYTES: usize = 1024 * 1024;

/// Why a `.resw` file could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReswError {
    /// The file is larger than [`MAX_RESW_BYTES`].
    TooLarge(usize),
    /// The XML is malformed or declares a DOCTYPE (the parser's message).
    Xml(String),
    /// The document element is not `<root>`.
    NotResw,
}

impl fmt::Display for ReswError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReswError::TooLarge(len) => {
                write!(f, "the .resw file is {len} bytes, over the {MAX_RESW_BYTES}-byte limit")
            }
            ReswError::Xml(message) => write!(f, "malformed .resw: {message}"),
            ReswError::NotResw => f.write_str("the .resw document element is not <root>"),
        }
    }
}

impl std::error::Error for ReswError {}

/// The `name -> value` entries of one `.resw` file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReswTable {
    entries: HashMap<String, String>,
}

impl ReswTable {
    /// Parses `.resw` text. A `<data>` without a `name` is skipped; one without a `<value>`
    /// maps to the empty string (as Uno's generator writes it).
    pub fn parse(text: &str) -> Result<ReswTable, ReswError> {
        if text.len() > MAX_RESW_BYTES {
            return Err(ReswError::TooLarge(text.len()));
        }
        let options = roxmltree::ParsingOptions {
            allow_dtd: false,
            ..roxmltree::ParsingOptions::default()
        };
        let doc = roxmltree::Document::parse_with_options(text, options)
            .map_err(|error| ReswError::Xml(error.to_string()))?;
        let root = doc.root_element();
        if root.tag_name().name() != "root" {
            return Err(ReswError::NotResw);
        }
        let mut entries = HashMap::new();
        for data in root.children().filter(|n| n.has_tag_name("data")) {
            let Some(name) = data.attribute("name") else {
                continue;
            };
            let value = data
                .children()
                .find(|n| n.has_tag_name("value"))
                .map(|v| v.text().unwrap_or("").to_owned())
                .unwrap_or_default();
            entries.insert(name.to_owned(), value);
        }
        Ok(ReswTable { entries })
    }

    /// The value of `name` (exact, case-sensitive as WinUI's resource map is for keys written
    /// by the same file).
    pub fn get(&self, name: &str) -> Option<&str> {
        self.entries.get(name).map(String::as_str)
    }

    /// Every entry name.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
}
