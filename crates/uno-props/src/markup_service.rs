//! The markup-extension seam (XAML-02): the typed error every `{...}` dispatch returns.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/markup/MarkupExtension.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/MarkupExtension.cs

use std::fmt;

/// Why a markup extension could not provide a value. Every unknown name or failed lookup is a
/// typed error; dispatch never panics on markup text (T-06-04).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MarkupExtensionError {
    /// No built-in or registered type matches the extension name.
    UnknownExtension(String),
    /// The name resolves to a type that is not a `MarkupExtension` (no `provide_value` slot).
    NotAMarkupExtension(String),
    /// The extension ran and failed, or its value was refused by the target property.
    ProvideValueFailed(String),
    /// `{StaticResource}` / `{ThemeResource}` found no resource for the key.
    UnresolvedResource(String),
    /// `{TemplateBinding}` used outside a template and not as a `Setter.Value`.
    NotInTemplate,
    /// A named or positional argument is unknown or has a value of the wrong shape.
    InvalidArgument(String),
    /// `{x:Type}` names a type the API model does not know.
    UnknownType(String),
}

impl fmt::Display for MarkupExtensionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownExtension(name) => write!(f, "unknown markup extension '{name}'"),
            Self::NotAMarkupExtension(name) => write!(f, "'{name}' is not a MarkupExtension"),
            Self::ProvideValueFailed(message) => write!(f, "ProvideValue failed: {message}"),
            Self::UnresolvedResource(key) => {
                write!(f, "cannot find a resource with the key '{key}'")
            }
            Self::NotInTemplate => write!(f, "TemplateBinding is only valid inside a template"),
            Self::InvalidArgument(message) => write!(f, "invalid argument: {message}"),
            Self::UnknownType(name) => write!(f, "unknown type '{name}'"),
        }
    }
}

impl std::error::Error for MarkupExtensionError {}
