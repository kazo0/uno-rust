//! Icons family vtables (Phase 7 plan 07-21): `IconElement`, `FontIcon`, `SymbolIcon`,
//! `PathIcon`, `BitmapIcon`, `ImageIcon`, `IconSourceElement`, `AnimatedIcon` and the
//! `IconSource` family (CTRL-01, CTRL-02, CTRL-03).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

use uno_props::ClassVTable;

pub mod animated_icon;
pub mod bitmap_icon;
pub mod font_icon;
pub mod icon_element;
pub mod icon_source;
pub mod icon_source_element;
pub mod image_icon;
pub mod path_icon;
pub mod symbol_icon;

pub use animated_icon::AnimatedIcon;
pub use bitmap_icon::BitmapIcon;
pub use font_icon::FontIcon;
pub use icon_element::IconElement;
pub use icon_source::{
    BitmapIconSource, FontIconSource, IconSource, ImageIconSource, PathIconSource, SymbolIconSource,
};
pub use icon_source_element::IconSourceElement;
pub use image_icon::ImageIcon;
pub use path_icon::PathIcon;
pub use symbol_icon::SymbolIcon;

/// Every class vtable owned by the icons family, sorted by `TypeIndex` for binary search.
static ICON_VTABLES: &[&ClassVTable] = &[
    BitmapIcon::class_vtable(),        // 215 TYPE_BITMAPICON
    BitmapIconSource::class_vtable(),  // 216 TYPE_BITMAPICONSOURCE
    FontIcon::class_vtable(),          // 279 TYPE_FONTICON
    FontIconSource::class_vtable(),    // 280 TYPE_FONTICONSOURCE
    IconElement::class_vtable(),       // 305 TYPE_ICONELEMENT
    IconSource::class_vtable(),        // 306 TYPE_ICONSOURCE
    IconSourceElement::class_vtable(), // 307 TYPE_ICONSOURCEELEMENT
    PathIcon::class_vtable(),          // 354 TYPE_PATHICON
    PathIconSource::class_vtable(),    // 355 TYPE_PATHICONSOURCE
    SymbolIcon::class_vtable(),        // 449 TYPE_SYMBOLICON
    SymbolIconSource::class_vtable(),  // 450 TYPE_SYMBOLICONSOURCE
    ImageIcon::class_vtable(),         // 1013 TYPE_IMAGEICON
    ImageIconSource::class_vtable(),   // 1052 TYPE_IMAGEICONSOURCE
    AnimatedIcon::class_vtable(),      // 1120 TYPE_ANIMATEDICON
];

/// Every class vtable owned by the icons family, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    ICON_VTABLES
}
