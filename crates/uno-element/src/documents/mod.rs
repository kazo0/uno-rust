//! Documents family vtables (Phase 7 plan 07-24): `InlineUIContainer`, `TextHighlighter` and
//! `TextHighlighterCollection` (CTRL-01).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

use uno_props::ClassVTable;

pub mod inline_ui_container;
pub mod text_highlighter;
pub mod text_highlighter_collection;

static VTABLES: [&ClassVTable; 3] = [
    inline_ui_container::InlineUIContainer::class_vtable(), // 522 TYPE_INLINEUICONTAINER
    text_highlighter::TextHighlighter::class_vtable(),      // 530 TYPE_TEXTHIGHLIGHTER
    text_highlighter_collection::TextHighlighterCollection::class_vtable(), // 1050 TYPE_TEXTHIGHLIGHTERCOLLECTION
];

/// Every class vtable owned by the documents family, sorted by `TypeIndex` for binary search.
pub fn vtables() -> &'static [&'static ClassVTable] {
    &VTABLES
}
