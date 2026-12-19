//! Icons family vtables (Phase 7 plan 07-21): `IconElement`, `FontIcon`, `SymbolIcon`,
//! `PathIcon`, `BitmapIcon`, `ImageIcon` and `IconSourceElement` (CTRL-01).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

use uno_props::ClassVTable;

pub mod bitmap_icon;
pub mod font_icon;
pub mod icon_element;
pub mod image_icon;
pub mod path_icon;
pub mod symbol_icon;

pub use bitmap_icon::BitmapIcon;
pub use font_icon::FontIcon;
pub use icon_element::IconElement;
pub use image_icon::ImageIcon;
pub use path_icon::PathIcon;
pub use symbol_icon::SymbolIcon;

/// Every class vtable owned by the icons family, sorted by `TypeIndex` for binary search.
static ICON_VTABLES: &[&ClassVTable] = &[
    BitmapIcon::class_vtable(),  // 215 TYPE_BITMAPICON
    FontIcon::class_vtable(),    // 279 TYPE_FONTICON
    IconElement::class_vtable(), // 305 TYPE_ICONELEMENT
    PathIcon::class_vtable(),    // 354 TYPE_PATHICON
    SymbolIcon::class_vtable(),  // 449 TYPE_SYMBOLICON
    ImageIcon::class_vtable(),   // 1013 TYPE_IMAGEICON
];

/// Every class vtable owned by the icons family, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    ICON_VTABLES
}
