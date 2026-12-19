//! Virtualization family vtables (Phase 7 plans 07-07, 07-26, 07-40, 07-27, 07-28, 07-29):
//! the virtualizing panels (`ItemsStackPanel`, `ItemsWrapGrid`, `VirtualizingStackPanel`),
//! `ModernCollectionBasePanel` and `ItemContainerGenerator` (LAYT-03).
//!
//! `activation::find_vtable` consults this slice after the shared `VTABLES`, so later Phase 7
//! plans register a type by adding its vtable here, sorted by `TypeIndex`, and touch no shared
//! file. Internal types that borrow a public base's `TypeIndex` (the `popup_root.rs` precedent)
//! are never registered here.

pub mod item_container_generator;
pub mod items_stack_panel;
pub mod items_wrap_grid;
pub mod layout_strategy_base;
pub mod modern_collection_base_panel;
pub mod modern_collection_base_panel_cache_manager;
pub mod modern_collection_base_panel_collection_iterator;
pub mod modern_collection_base_panel_container_content_changing;
pub mod modern_collection_base_panel_container_mapper;
pub mod modern_collection_base_panel_iicg2;
pub mod modern_collection_base_panel_iicm;
pub mod modern_collection_base_panel_interaction;
pub mod modern_collection_base_panel_items_lookup;
pub mod modern_collection_base_panel_layout_data_info_provider;
pub mod modern_collection_base_panel_snap_points;
pub mod modern_collection_base_panel_sticky_headers;
pub mod modern_collection_base_panel_viewport_management;
pub mod modern_collection_base_panel_window_management;
pub mod oriented_virtualizing_panel;
pub mod stacking_layout_strategy;
pub mod stacking_layout_strategy_impl;
pub mod virtualizing_panel;
pub mod virtualizing_stack_panel;
pub mod wrapping_layout_strategy;
pub mod wrapping_layout_strategy_impl;

use uno_props::ClassVTable;

use self::item_container_generator::ItemContainerGenerator;
use self::items_stack_panel::ItemsStackPanel;
use self::items_wrap_grid::ItemsWrapGrid;
use self::oriented_virtualizing_panel::OrientedVirtualizingPanel;
use self::virtualizing_panel::VirtualizingPanel;
use self::virtualizing_stack_panel::VirtualizingStackPanel;

/// Every class vtable owned by the virtualization family, sorted by `TypeIndex` for binary search.
static VTABLES: [&ClassVTable; 6] = [
    ItemContainerGenerator::class_vtable(),     // 320 TYPE_ITEMCONTAINERGENERATOR
    ItemsStackPanel::class_vtable(),            // 323 TYPE_ITEMSSTACKPANEL
    ItemsWrapGrid::class_vtable(),              // 325 TYPE_ITEMSWRAPGRID
    OrientedVirtualizingPanel::class_vtable(),  // 390 TYPE_ORIENTEDVIRTUALIZINGPANEL
    VirtualizingPanel::class_vtable(),          // 473 TYPE_VIRTUALIZINGPANEL
    VirtualizingStackPanel::class_vtable(),     // 474 TYPE_VIRTUALIZINGSTACKPANEL
];

pub fn vtables() -> &'static [&'static ClassVTable] {
    &VTABLES
}
