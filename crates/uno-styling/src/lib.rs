//! Styling, resources, themes and templating (RES-01..05, TMPL-01..05).
//!
//! Phase 4 plan 04-01 scaffolds the crate and its vtable registry seam; later plans in the phase
//! fill `ResourceDictionary`, resource resolution, `ThemeResource`, `Style`, default styles,
//! `Application` and `DebugSettings`.

#![forbid(unsafe_code)]

use uno_props::ClassVTable;

/// Every class vtable owned by this crate, sorted by `TypeIndex` for binary search (no per-type
/// registration at startup, PROJECT.md binary-size rule). `uno-element` activation falls through
/// to this slice after its own `VTABLES`.
pub fn vtables() -> &'static [&'static ClassVTable] {
    &[]
}
