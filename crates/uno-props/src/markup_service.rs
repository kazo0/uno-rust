//! The markup-extension seam (XAML-02): the service provider a custom `MarkupExtension`'s
//! `provide_value` slot receives and the typed error every `{...}` dispatch returns.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/markup/MarkupExtension.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/MarkupExtension.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/IXamlServiceProvider.cs
//!
//! WinUI hands `ProvideValue` an `IXamlServiceProvider` that answers `GetService` for
//! `IProvideValueTarget`, `IRootObjectProvider` and `IXamlTypeResolver`. Here those services
//! are the methods of one object-safe trait, kept to what a markup extension needs.

use std::fmt;

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;

use crate::dependency_object::DependencyObject;
use crate::value::Value;

/// What a custom markup extension sees while it provides its value.
pub trait MarkupServiceProvider {
    /// `IProvideValueTarget.TargetObject`.
    fn target_object(&self) -> Option<Strong<DependencyObject>>;
    /// `IProvideValueTarget.TargetProperty`.
    fn target_property(&self) -> Option<PropertyIndex>;
    /// `IRootObjectProvider.RootObject`: the root of the document being loaded.
    fn root_object(&self) -> Option<Strong<DependencyObject>>;
    /// Resolves an `x:Name` in the namescope of the target.
    fn resolve_name(&self, name: &str) -> Option<Strong<DependencyObject>>;
    /// The extension's positional arguments, in order (named arguments are set as properties
    /// on the extension object before `provide_value` runs).
    fn positional_arguments(&self) -> &[Value];
}

/// `MarkupExtension.ProvideValue`: `Ok(None)` is `DependencyProperty.UnsetValue` (the target
/// property is left unchanged), the convention `IValueConverter` already uses.
pub type ProvideValueFn = fn(
    &DependencyObject,
    &mut dyn MarkupServiceProvider,
) -> Result<Option<Value>, MarkupExtensionError>;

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

#[cfg(test)]
mod tests {
    use uno_meta::metadata_api::TypeIndex;
    use uno_meta::tables::{TYPE_DEPENDENCYOBJECT, TYPE_MARKUPEXTENSION};

    use super::*;
    use crate::class_vtable::ClassVTable;

    struct Provider(Vec<Value>);

    impl MarkupServiceProvider for Provider {
        fn target_object(&self) -> Option<Strong<DependencyObject>> {
            None
        }
        fn target_property(&self) -> Option<PropertyIndex> {
            None
        }
        fn root_object(&self) -> Option<Strong<DependencyObject>> {
            None
        }
        fn resolve_name(&self, _name: &str) -> Option<Strong<DependencyObject>> {
            None
        }
        fn positional_arguments(&self) -> &[Value] {
            &self.0
        }
    }

    fn first_argument(
        _extension: &DependencyObject,
        services: &mut dyn MarkupServiceProvider,
    ) -> Result<Option<Value>, MarkupExtensionError> {
        Ok(services.positional_arguments().first().cloned())
    }

    static BASE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_MARKUPEXTENSION),
        provide_value: Some(first_argument),
        ..ClassVTable::EMPTY
    };

    static DERIVED: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_MARKUPEXTENSION),
        base: Some(&BASE),
        ..ClassVTable::EMPTY
    };

    static PLAIN: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
        ..ClassVTable::EMPTY
    };

    #[test]
    fn find_provide_value_walks_the_base_chain() {
        assert!(PLAIN.find_provide_value().is_none());
        let slot = DERIVED.find_provide_value().expect("inherited from the base");
        let extension = DependencyObject::new(&DERIVED);
        let mut provider = Provider(vec![Value::I32(7)]);
        assert_eq!(slot(&extension, &mut provider), Ok(Some(Value::I32(7))));
    }

    #[test]
    fn errors_name_what_failed() {
        assert_eq!(
            MarkupExtensionError::UnknownExtension("Foo".to_owned()).to_string(),
            "unknown markup extension 'Foo'"
        );
        assert_eq!(
            MarkupExtensionError::UnresolvedResource("Key".to_owned()).to_string(),
            "cannot find a resource with the key 'Key'"
        );
    }
}
