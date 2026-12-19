//! C ABI slice (ABI-01/03): `extern "C"` exports, slotmap handle table, status codes and
//! `uno_last_error()`. No behaviour of its own; every entry catches panics at the boundary.
//!
//! Not a port of upstream code: the ABI has no WinUI counterpart (ARCHITECTURE §7 is the
//! design). `bindings/c/uno_generic.h` is generated from this crate by cbindgen; see
//! `crates/uno-capi/cbindgen.toml` and `cargo xtask capi-header-check`.

mod composition_exports;
mod exports;
mod foreign_bindable;
mod foreign_class;
mod handles;
mod host_contract;
mod status;

pub use composition_exports::*;
pub use exports::*;
pub use foreign_class::*;
pub use host_contract::*;
pub use status::*;
