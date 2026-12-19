//! `ModernCollectionBasePanel`'s paginated-panel queries: the last item in the viewport and the
//! average items per page that page-wise navigation moves by (LAYT-03), plus the panel's
//! `IItemContainerMapping` index lookup.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_IItemsLookupAndIPaginatedPanel.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_ContainerMapper_Partial.cpp (`Interface_IndexFromElement`, `:910-1011`)
//!
//! Ported in 07-41: `GetLastItemIndexInViewport` (`:14-128`) and `GetItemsPerPage`/
//! `GetItemsPerPageImpl` (`:130-215`) without grouping, and `Interface_IndexFromElement` for
//! item containers. WinUI computes the window from an `IScrollInfo`'s offsets and viewport
//! (`CalculateVisibleWindowFromScrollData`); here that is the panel's scroll-state visible
//! window, which the effective viewport keeps equal to it
//! (`modern_collection_base_panel_window_management.rs`). The grouped branch (last visible
//! group) lands with grouping in 08-04; the preparation holding area and the focused container
//! slot that `Interface_IndexFromElement` also checks land with ContainerContentChanging
//! (08-04) and focus (07-27); the fanning-out search starts at the last found index as
//! upstream.

use uno_props::DependencyObject;
use uno_types::RectF;

use crate::ui_element::UIElement;
use crate::virtualization::layout_strategy_base::{Orientation, get_rect_size_v, get_size_v};
use crate::virtualization::modern_collection_base_panel::{
    ModernCollectionBasePanel, direction, get_bounds_from_element, with_state,
};
use crate::virtualization::modern_collection_base_panel_container_mapper::ElementType;

impl ModernCollectionBasePanel {
    /// `GetLastItemIndexInViewport` (`:14-128`) without grouping: walking the realized containers
    /// back from the end, the first one that starts before the window's far edge; -1 when none.
    pub fn last_item_index_in_viewport(panel: &DependencyObject) -> i32 {
        let orientation = direction(panel);
        let Some((window, containers)) = with_state(panel, |state| {
            let cm = &state.container_manager;
            let containers: Vec<_> = (0..cm.get_valid_container_count())
                .map(|valid_index| (valid_index, cm.get_container_at_valid_index(valid_index)))
                .collect();
            (state.window_state.get_visible_window(), containers)
        }) else {
            return -1;
        };
        let closest_valid_container_index = containers.into_iter().rev().find_map(|(valid_index, container)| {
            // Sentinels are skipped.
            let container = container?;
            let bounds = get_bounds_from_element(panel, &container);
            let before_far_edge = match orientation {
                Orientation::Horizontal => bounds.x < window.x + window.width,
                Orientation::Vertical => bounds.y < window.y + window.height,
            };
            before_far_edge.then_some(valid_index)
        });
        match closest_valid_container_index {
            Some(valid_index) => {
                with_state(panel, |state| state.container_manager.get_item_index_from_valid_index(valid_index))
                    .unwrap_or(-1)
            }
            None => -1,
        }
    }

    /// `GetItemsPerPage` (`:130-174`) for the current visible window.
    pub fn items_per_page(panel: &DependencyObject) -> f64 {
        let window = with_state(panel, |state| state.window_state.get_visible_window()).unwrap_or_default();
        items_per_page_impl(panel, window)
    }

    /// `IItemContainerMapping::IndexFromContainer` (`Interface_IndexFromElement` for item
    /// containers): the item index of a valid or pinned container, -1 for any other element.
    pub fn index_from_container(panel: &DependencyObject, container: &DependencyObject) -> i32 {
        with_state(panel, |state| state.container_manager.index_from_element(ElementType::ItemContainer, container))
            .unwrap_or(-1)
    }
}

/// `GetItemsPerPageImpl` (`:176-215`): following StackPanel's lead, the average items per page
/// from the element count at the last measure and how many windows the panel's extent spans.
fn items_per_page_impl(panel: &DependencyObject, window: RectF) -> f64 {
    let orientation = direction(panel);
    let panel_extent = get_size_v(orientation, UIElement::desired_size(panel));
    let window_size = get_rect_size_v(orientation, window);
    let element_count_at_last_measure = with_state(panel, |state| state.element_count_at_last_measure).unwrap_or(0);
    if panel_extent == 0.0 {
        return 0.0;
    }
    // (elements/panel) * (pixels/window) / (pixels/panel) => elements/window.
    f64::from(element_count_at_last_measure) * f64::from(window_size / panel_extent)
}
