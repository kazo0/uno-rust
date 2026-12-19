//! Dropdowns family vtables (Phase 8 plans 08-09, 08-10): `ComboBox`, `ComboBoxItem` and `AutoSuggestBox` (CTRL-02).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so Phase 8 plans
//! register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared file.
//! Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent) are
//! never registered here.

use uno_props::ClassVTable;

/// Sorted by `TypeIndex`. Empty until the first control of the family lands.
static DROPDOWN_VTABLES: &[&ClassVTable] = &[];

/// Every class vtable owned by the dropdowns family, sorted by `TypeIndex` for binary
/// search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    DROPDOWN_VTABLES
}
