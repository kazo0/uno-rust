//! The compiler's single IR entry (XAML-06): a call into `uno_xaml::front_end::parse_and_fold`
//! with the compiler's parse options. No XAML is parsed here a second time.

use uno_xaml::namespace::PlatformProfile;
use uno_xaml::{FoldedDocument, ParseOptions, XamlError, parse_and_fold};

/// The IR of one XAML file, exactly as the shared front end produces it.
pub fn load_ir(text: &str, file: &str, options: &ParseOptions) -> Result<FoldedDocument, XamlError> {
    parse_and_fold(text, file, options)
}

/// Parse options for an app page compiled for `profile`. Pages are repo files, so the trusted
/// size limit applies, but an unresolved entry is always an error: only the embedded theme
/// corpus may drop entries (T-9-02).
pub fn compiler_options(profile: PlatformProfile) -> ParseOptions {
    ParseOptions {
        profile,
        drop_unresolved_entries: false,
        ..ParseOptions::trusted_embedded()
    }
}

/// Parse options for the embedded theme corpus compiled for `profile`: the same options the
/// runtime theme load uses (`uno_theme_fluent::parse_options`), so entries naming unported
/// types are dropped and reported rather than failing the theme.
pub fn theme_options(profile: PlatformProfile) -> ParseOptions {
    ParseOptions {
        profile,
        drop_unresolved_entries: true,
        ..ParseOptions::trusted_embedded()
    }
}
