//! The positioned parse error.

use std::fmt;

use crate::node::SourcePos;

/// A XAML parse failure with its position. `Display` is `file:line:column: message`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct XamlParseError {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl XamlParseError {
    /// An error at `pos` in `file`.
    pub fn new(file: &str, pos: SourcePos, message: impl Into<String>) -> XamlParseError {
        XamlParseError {
            file: file.to_owned(),
            line: pos.line,
            column: pos.column,
            message: message.into(),
        }
    }
}

impl fmt::Display for XamlParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}: {}",
            self.file, self.line, self.column, self.message
        )
    }
}

impl std::error::Error for XamlParseError {}
