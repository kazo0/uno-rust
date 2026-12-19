//! Parse options: plain data passed to the parser, no global registration.

use crate::namespace::PlatformProfile;

/// Options for one parse. Use [`ParseOptions::untrusted`] for app files and strings,
/// [`ParseOptions::trusted_embedded`] only for repo-controlled embedded data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseOptions {
    /// Copied into every `SourcePos::file`.
    pub file_id: u32,
    /// Strict diagnostics mode (`uno_props::diagnostics::strict()` at construction).
    pub strict: bool,
    /// Prefixes the document may use without declaring them (`("x", XAML_NAMESPACE)`).
    pub namespaces: Vec<(String, String)>,
    /// Inputs longer than this are rejected before tokenizing.
    pub max_document_bytes: usize,
    /// Elements nested deeper than this are rejected.
    pub max_depth: usize,
    /// Platform conditional XAML is evaluated for (`PlatformProfile::current()`).
    pub profile: PlatformProfile,
    /// Embedded theme data only: a dictionary entry whose element names a type that is not
    /// ported yet (or whose implicit key cannot resolve) is left out of the dictionary instead
    /// of failing the load. Each dropped entry is reported by `take_dropped_entries`. A member
    /// the schema does not know (an attached property of such a type) is skipped when the
    /// element is built; the parser's unknown list reports those names.
    pub drop_unresolved_entries: bool,
}

impl ParseOptions {
    /// 1 MiB, depth 128: the profile for any input that is not repo-controlled.
    pub fn untrusted() -> ParseOptions {
        ParseOptions {
            file_id: 0,
            strict: uno_props::diagnostics::strict(),
            namespaces: Vec::new(),
            max_document_bytes: 1024 * 1024,
            max_depth: 128,
            profile: PlatformProfile::current(),
            drop_unresolved_entries: false,
        }
    }

    /// 8 MiB for repo-controlled embedded data only (the generated Fluent merged dictionary
    /// is 2,553,022 bytes); depth stays 128.
    pub fn trusted_embedded() -> ParseOptions {
        ParseOptions {
            max_document_bytes: 8 * 1024 * 1024,
            ..ParseOptions::untrusted()
        }
    }
}

impl Default for ParseOptions {
    fn default() -> Self {
        ParseOptions::untrusted()
    }
}
