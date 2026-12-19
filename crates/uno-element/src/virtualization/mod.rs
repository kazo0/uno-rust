//! Virtualization family vtables (Phase 7 plans 07-07, 07-26, 07-40, 07-27, 07-28, 07-29):
//! the virtualizing panels (`ItemsStackPanel`, `ItemsWrapGrid`, `VirtualizingStackPanel`),
//! `ModernCollectionBasePanel` and `ItemContainerGenerator` (LAYT-03).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

pub mod item_container_generator;
pub mod virtualizing_panel;

use uno_props::ClassVTable;

use self::item_container_generator::ItemContainerGenerator;
use self::virtualizing_panel::VirtualizingPanel;

/// Every class vtable owned by the virtualization family, sorted by `TypeIndex` for binary search.
static VTABLES: [&ClassVTable; 2] = [
    ItemContainerGenerator::class_vtable(), // 320 TYPE_ITEMCONTAINERGENERATOR
    VirtualizingPanel::class_vtable(),      // 473 TYPE_VIRTUALIZINGPANEL
];

pub fn vtables() -> &'static [&'static ClassVTable] {
    &VTABLES
}
