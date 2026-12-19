//! Data binding (BIND-01/02/04): `BindableObject`, property-path parsing, binding expressions and
//! diagnostics. Plan 04-04 lands the source seam (`BindableObject`, `ExternalObjectReference`),
//! the WinUI `PropertyPathParser` port and the per-step re-subscribing path listener; plan
//! 04-07 adds the binding expression pipeline (`Binding`, `BindingExpression`, converters,
//! `RelativeSource`, `BindingOperations`) and binding failure diagnostics.

#![forbid(unsafe_code)]

pub mod bindable_object;
pub mod binding;
pub mod binding_expression;
pub mod binding_operations;
pub mod default_value_converter;
pub mod dynamic_value_converter;
pub mod external_object_reference;
pub mod property_path_listener;
pub mod property_path_parser;
mod property_path_step;
pub mod relative_source;

use uno_props::ClassVTable;

pub use bindable_object::{
    BindableObject, BindingSource, IndexKey, PropertyChangeFn, SourceError,
};
pub use binding::{Binding, BindingMode, UpdateSourceTrigger, ValueConverter, ValueConverterObject};
pub use binding_expression::{
    resolve_templated_parent_bindings,
    BindingExpression, binding_failed_message, get_binding_expression, set_binding,
};
pub use binding_operations::BindingOperations;
pub use relative_source::{RelativeSource, RelativeSourceMode};
pub use external_object_reference::ExternalObjectReference;
pub use property_path_listener::{ListenerCallbackFn, PropertyPathListener};
pub use property_path_parser::{PathParseError, PathParseErrorKind, PathStep, parse};

/// Every class vtable owned by this crate, sorted by `TypeIndex` for binary search (no per-type
/// registration at startup, PROJECT.md binary-size rule). `uno-element` activation falls through
/// to this slice after its own `VTABLES`.
pub fn vtables() -> &'static [&'static ClassVTable] {
    &VTABLES
}

static VTABLES: [&ClassVTable; 4] = [
    &binding::BINDING_VTABLE,
    &binding::VALUE_CONVERTER_VTABLE,
    &relative_source::RELATIVE_SOURCE_VTABLE,
    &external_object_reference::EXTERNAL_OBJECT_REFERENCE_VTABLE,
];
