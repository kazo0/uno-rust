//! `xmlns` URI classification: the presentation namespace, the `x` namespace and `using:`
//! CLR namespaces.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/XamlSchemaContext.cpp (GetXamlNamespace)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlTypeResolver.cs

/// The WinUI presentation namespace (default `xmlns`).
pub const PRESENTATION_NAMESPACE: &str =
    "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
/// The XAML language namespace (`xmlns:x`).
pub const XAML_NAMESPACE: &str = "http://schemas.microsoft.com/winfx/2006/xaml";
/// URI the scanner binds to a prefix no `xmlns:` declares, so the name stays data.
pub(crate) const UNRESOLVED_PREFIX_URI: &str = "urn:uno-xaml:unresolved-prefix";

/// What an element or attribute namespace means to XAML.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum XamlNamespace<'a> {
    /// The presentation namespace, or no namespace at all.
    Presentation,
    /// The `x:` language namespace.
    Xaml,
    /// `using:<clr-namespace>`.
    Using(&'a str),
    /// The prefix was never declared.
    Unresolved,
    /// Any other URI (`mc:`, `d:`, a third-party schema URI).
    Other(&'a str),
}

/// Classifies a namespace URI. A conditional suffix (`...presentation?IsApiContractPresent(...)`)
/// is ignored here; conditional XAML is evaluated by 06-03.
pub fn classify(uri: Option<&str>) -> XamlNamespace<'_> {
    let Some(uri) = uri else {
        return XamlNamespace::Presentation;
    };
    let base = uri.split_once('?').map_or(uri, |(b, _)| b);
    if let Some(clr) = base.strip_prefix("using:") {
        return XamlNamespace::Using(clr);
    }
    match base {
        PRESENTATION_NAMESPACE => XamlNamespace::Presentation,
        XAML_NAMESPACE => XamlNamespace::Xaml,
        UNRESOLVED_PREFIX_URI => XamlNamespace::Unresolved,
        _ => XamlNamespace::Other(base),
    }
}

/// The CLR namespace of a `using:` URI (`using:Microsoft.UI.Xaml.Controls`).
pub fn clr_namespace(uri: &str) -> Option<&str> {
    match classify(Some(uri)) {
        XamlNamespace::Using(clr) => Some(clr),
        _ => None,
    }
}
