//! Data binding (BIND-01/02/04): `BindableObject`, property-path parsing, binding expressions and
//! diagnostics. Phase 4 plan 04-01 scaffolds the crate and its vtable registry seam; later plans
//! in the phase fill the engine.

#![forbid(unsafe_code)]

use uno_props::ClassVTable;

/// Every class vtable owned by this crate, sorted by `TypeIndex` for binary search (no per-type
/// registration at startup, PROJECT.md binary-size rule). `uno-element` activation falls through
/// to this slice after its own `VTABLES`.
pub fn vtables() -> &'static [&'static ClassVTable] {
    &[]
}
