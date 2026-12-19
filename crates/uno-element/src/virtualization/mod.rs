//! Virtualization family vtables (Phase 7 plans 07-07, 07-26, 07-40, 07-27, 07-28, 07-29):
//! the virtualizing panels (`ItemsStackPanel`, `ItemsWrapGrid`, `VirtualizingStackPanel`),
//! `ModernCollectionBasePanel` and `ItemContainerGenerator` (LAYT-03).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

pub mod item_container_generator;

use uno_props::ClassVTable;

/// Every class vtable owned by the virtualization family, sorted by `TypeIndex` for binary search.
static VTABLES: [&ClassVTable; 1] = [
    &item_container_generator::ITEM_CONTAINER_GENERATOR_VTABLE, // 320 TYPE_ITEMCONTAINERGENERATOR
];

pub fn vtables() -> &'static [&'static ClassVTable] {
    &VTABLES
}
