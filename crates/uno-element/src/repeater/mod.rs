//! Repeater family vtables (Phase 7 plans 07-08, 07-33, 07-34, 07-31, 07-35, 07-36, 07-37,
//! 07-38, 07-30): `ItemsRepeater`, the `Layout` family and the element-recycling machinery
//! (LAYT-04, D-07, D-08).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

use uno_props::ClassVTable;

/// Every class vtable owned by the repeater family, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    &[]
}
