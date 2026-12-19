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
//! (`:24-46`) over `GetTotalItemCountImpl`/`GetTotalGroupCountImpl` (`:99-111`), 0 groups until
//! grouping. `GetGroupInformationFromItemIndex`/`GetGroupInformationFromGroupIndex` and their
//! `Impl`s (`:48-68`, `:113-133`) answer from the group cache, which lands with grouping in 08-04.

use uno_props::DependencyObject;

use crate::virtualization::layout_strategy_base::LayoutDataInfo;
use crate::virtualization::modern_collection_base_panel::{ModernCollectionBasePanel, total_item_count};

impl ModernCollectionBasePanel {
    /// `GetTotalItemCountImpl` (`:99-104`): the cache manager's item count.
    pub fn total_item_count(panel: &DependencyObject) -> i32 {
        total_item_count(panel)
    }

    /// `GetTotalGroupCountImpl` (`:106-111`): `GetTotalLayoutGroupCount`, 0 without grouping.
    pub fn total_group_count(_panel: &DependencyObject) -> i32 {
        0
    }
}

/// The provider's answers for the next strategy pass.
pub(crate) fn layout_data_info(panel: &DependencyObject) -> LayoutDataInfo {
    LayoutDataInfo {
        total_item_count: ModernCollectionBasePanel::total_item_count(panel),
    }
}
