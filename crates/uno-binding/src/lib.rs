//! Data binding (BIND-01/02/04): `BindableObject`, property-path parsing, binding expressions and
//! diagnostics. Plan 04-04 lands the source seam (`BindableObject`, `ExternalObjectReference`),
//! the WinUI `PropertyPathParser` port and the per-step re-subscribing path listener; plan
//! 04-07 adds the binding expression pipeline.

#![forbid(unsafe_code)]

pub mod bindable_object;
pub mod external_object_reference;
pub mod property_path_listener;
pub mod property_path_parser;
mod property_path_step;

use uno_props::ClassVTable;

pub use bindable_object::{
    BindableObject, BindingSource, IndexKey, PropertyChangeFn, SourceError,
};
pub use external_object_reference::ExternalObjectReference;
pub use property_path_listener::{ListenerCallbackFn, PropertyPathListener};
pub use property_path_parser::{PathParseError, PathParseErrorKind, PathStep, parse};

/// Every class vtable owned by this crate, sorted by `TypeIndex` for binary search (no per-type
/// registration at startup, PROJECT.md binary-size rule). `uno-element` activation falls through
/// to this slice after its own `VTABLES`.
pub fn vtables() -> &'static [&'static ClassVTable] {
    external_object_reference::vtables()
}
