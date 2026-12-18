//! Schema resolution over `uno-meta`: element names to `TypeIndex`, member names to
//! `PropertyIndex`. Unknown names return `None`, never an error, so the parser can retain them.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/XamlSchemaContext.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlTypeResolver.cs

use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex};

use crate::namespace::XamlNamespace;

/// CLR namespaces the presentation `xmlns` maps to (WinUI's default XAML namespace list).
const PRESENTATION_CLR_NAMESPACES: [&str; 14] = [
    "Microsoft.UI.Xaml.Controls",
    "Microsoft.UI.Xaml",
    "Microsoft.UI.Xaml.Controls.Primitives",
    "Microsoft.UI.Xaml.Media",
    "Microsoft.UI.Xaml.Media.Animation",
    "Microsoft.UI.Xaml.Media.Imaging",
    "Microsoft.UI.Xaml.Shapes",
    "Microsoft.UI.Xaml.Documents",
    "Microsoft.UI.Xaml.Data",
    "Microsoft.UI.Xaml.Input",
    "Microsoft.UI.Xaml.Markup",
    "Microsoft.UI.Xaml.Navigation",
    "Microsoft.UI.Xaml.Automation",
    "Microsoft.UI.Xaml.Automation.Peers",
];

/// Resolves an element's local name in its namespace to a type.
pub fn resolve_type(ns: XamlNamespace<'_>, local: &str) -> Option<TypeIndex> {
    match ns {
        XamlNamespace::Presentation => PRESENTATION_CLR_NAMESPACES
            .iter()
            .find_map(|clr| metadata_api::type_by_name(&format!("{clr}.{local}"))),
        XamlNamespace::Using(clr) => metadata_api::type_by_name(&format!("{clr}.{local}")),
        XamlNamespace::Xaml | XamlNamespace::Unresolved | XamlNamespace::Other(_) => None,
    }
}

/// Resolves a member name on a type or any of its bases.
pub fn resolve_property(owner: TypeIndex, name: &str) -> Option<PropertyIndex> {
    metadata_api::property_by_name(owner, name)
}
