//! `ModernCollectionBasePanel::LayoutDataInfoProvider`: the item and group counts the layout
//! strategy reads (`ILayoutDataInfoProvider`, LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_LayoutDataInfoProvider.cpp
//!
//! WinUI hands the strategy a provider object that calls back into the panel
//! (`Initialize`/`Uninitialize`/`GetPanelRef`, `:9-97`). Here the panel answers the same
//! questions into a [`LayoutDataInfo`] snapshot that `RunVirtualization` gives the strategy before
//! each pass, so the strategy never calls back into the panel while the panel's state is borrowed
//! (ADR 0003). Ported in 07-27: the provider's `GetTotalItemCount`/`GetTotalGroupCount`
//! (`:24-46`) over `GetTotalItemCountImpl`/`GetTotalGroupCountImpl` (`:99-111`). Ported in
//! 08-51: `GetTotalGroupCountImpl` answers the cache manager's `GetTotalLayoutGroupCount`, and
//! `GetGroupInformationFromItemIndex`/`GetGroupInformationFromGroupIndex` with their `Impl`s
//! (`:48-68`, `:113-133`) answer from the layout groups in the snapshot
//! ([`LayoutDataInfo::layout_groups`], each layout index already mapped through
//! `LayoutIndexToDataIndex`).

use uno_props::DependencyObject;

use crate::virtualization::layout_strategy_base::LayoutDataInfo;
use crate::virtualization::modern_collection_base_panel_cache_manager::{self as cache_manager, GroupCacheState};
use crate::virtualization::modern_collection_base_panel::{ModernCollectionBasePanel, total_item_count};

impl ModernCollectionBasePanel {
    /// `GetTotalItemCountImpl` (`:99-104`): the cache manager's item count.
    pub fn total_item_count(panel: &DependencyObject) -> i32 {
        total_item_count(panel)
    }

    /// `GetTotalGroupCountImpl` (`:106-111`): `GetTotalLayoutGroupCount`, 0 without grouping.
    pub fn total_group_count(panel: &DependencyObject) -> i32 {
        cache_manager::with_group_cache(panel, GroupCacheState::get_total_layout_group_count).unwrap_or(0)
    }
}

/// The provider's answers for the next strategy pass.
pub(crate) fn layout_data_info(panel: &DependencyObject) -> LayoutDataInfo {
    LayoutDataInfo {
        total_item_count: ModernCollectionBasePanel::total_item_count(panel),
        layout_groups: cache_manager::layout_groups(panel),
    }
}
