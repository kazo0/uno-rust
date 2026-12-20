//! The positioned parse error: `Microsoft.UI.Xaml.Markup.XamlParseException` (XAML-07).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/ParserErrorService.cpp (file/line/column report)
//!   uno@2644c82a6f src/Uno.Foundation/Microsoft.UI.Xaml.Markup/XamlParseException.cs

use std::fmt;

use crate::node::SourcePos;

/// A XAML parse failure with its 1-based position. `Display` is `file:line:column: message`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct XamlParseException {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub message: String,
}

/// The parser-internal name for [`XamlParseException`].
pub type XamlParseError = XamlParseException;

impl XamlParseException {
    /// An error at `pos` in `file`.
    pub fn new(file: &str, pos: SourcePos, message: impl Into<String>) -> XamlParseException {
        XamlParseException {
            file: file.to_owned(),
            line: pos.line,
            column: pos.column,
            message: message.into(),
        }
    }
}

impl fmt::Display for XamlParseException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}: {}",
            self.file, self.line, self.column, self.message
        )
    }
}

impl std::error::Error for XamlParseException {}
