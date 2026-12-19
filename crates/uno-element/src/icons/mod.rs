//! Icons family vtables (Phase 7 plan 07-21): `IconElement`, `FontIcon`, `SymbolIcon`,
//! `PathIcon`, `BitmapIcon`, `ImageIcon` and `IconSourceElement` (CTRL-01).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

use uno_props::ClassVTable;

pub mod font_icon;
pub mod icon_element;

pub use font_icon::FontIcon;
pub use icon_element::IconElement;

/// Every class vtable owned by the icons family, sorted by `TypeIndex` for binary search.
static ICON_VTABLES: &[&ClassVTable] = &[
    FontIcon::class_vtable(),    // 279 TYPE_FONTICON
    IconElement::class_vtable(), // 305 TYPE_ICONELEMENT
];

/// Every class vtable owned by the icons family, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    ICON_VTABLES
}
