//! `StackingLayoutStrategy`: the `ILayoutStrategy` adapter `ItemsStackPanel` hands to
//! `ModernCollectionBasePanel`, forwarding to the moco [`StackingLayoutStrategyImpl`] (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/StackingLayoutStrategy_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/StackingLayoutStrategy_Partial.h
//!
//! Ported in 07-26: `Initialize` (`:12-17`), `SetLayoutDataInfoProvider` (`:19-26`, as a data
//! snapshot), the layout methods (`:28-121`), `GetVirtualizationDirection` (`:127-133`), the
//! container estimation methods (`:135-193`), the snap-point methods (`:279-320`),
//! `GetIsWrappingStrategy` (`:322-329`), `GetElementTransitionsBounds` (`:331-345`), the special
//! elements (`:347-385`) and `SetGroupHeaderStrategy` (`:387-391`). The items-lookup methods
//! (`EstimateIndexFromPoint`, `GetTargetIndexFromNavigationAction`, `IsIndexLayoutBoundary`,
//! `:197-277`) serve ListViewBase's keyboard navigation and drag-and-drop (`IItemLookupPanel`)
//! and land with it in 08-04; header element types land with grouping in 08-04.

use uno_types::{PointF, RectF, SizeF, Thickness};

use crate::virtualization::layout_strategy_base::{
    EstimationReference, GroupHeaderStrategy, LayoutDataInfo, LayoutReference, Orientation,
};
use crate::virtualization::modern_collection_base_panel::LayoutStrategy;
use crate::virtualization::stacking_layout_strategy_impl::StackingLayoutStrategyImpl;

/// `StackingLayoutStrategy` (`StackingLayoutStrategy_Partial.h`).
#[derive(Default)]
pub struct StackingLayoutStrategy {
    layout_strategy_impl: StackingLayoutStrategyImpl,
}

impl StackingLayoutStrategy {
    /// `ctl::make<StackingLayoutStrategy>` + `Initialize` (`:12-17`).
    pub fn new() -> Self {
        StackingLayoutStrategy {
            layout_strategy_impl: StackingLayoutStrategyImpl::new(),
        }
    }

    /// `SetVirtualizationDirection` (forwarded to `LayoutStrategyBase`).
    pub fn set_virtualization_direction(&mut self, direction: Orientation) {
        self.layout_strategy_impl.base.set_virtualization_direction(direction);
    }

    /// `SetGroupPadding` (forwarded to `LayoutStrategyBase`).
    pub fn set_group_padding(&mut self, padding: Thickness) {
        self.layout_strategy_impl.base.set_group_padding(padding);
    }

    /// `GetAverageHeaderSize` (`ItemsStackPanel_Partial.cpp:233-244`).
    pub fn get_average_header_size(&self) -> f32 {
        self.layout_strategy_impl.get_average_header_size()
    }

    /// `GetAverageContainerSize` (`ItemsStackPanel_Partial.cpp:247-258`).
    pub fn get_average_container_size(&self) -> f32 {
        self.layout_strategy_impl.get_average_container_size()
    }
}

impl LayoutStrategy for StackingLayoutStrategy {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn set_layout_data_info_provider(&mut self, data_info: LayoutDataInfo) {
        self.layout_strategy_impl.data_info = data_info;
    }
    fn begin_measure(&mut self) {
        self.layout_strategy_impl.begin_measure();
    }
    fn end_measure(&mut self) {
        self.layout_strategy_impl.end_measure();
    }
    fn get_element_measure_size(&self, element_index: i32, window_constraint: RectF) -> SizeF {
        self.layout_strategy_impl
            .get_element_measure_size(element_index, window_constraint)
    }
    fn get_element_bounds(
        &mut self,
        element_index: i32,
        container_desired_size: SizeF,
        reference_information: LayoutReference,
        window_constraint: RectF,
    ) -> RectF {
        self.layout_strategy_impl.get_element_bounds(
            element_index,
            container_desired_size,
            reference_information,
            window_constraint,
        )
    }
    fn get_element_arrange_bounds(
        &self,
        element_index: i32,
        container_bounds: RectF,
        window_constraint: RectF,
        final_size: SizeF,
    ) -> RectF {
        self.layout_strategy_impl.get_element_arrange_bounds(
            element_index,
            container_bounds,
            window_constraint,
            final_size,
        )
    }
    fn should_continue_filling_up_space(
        &self,
        element_index: i32,
        reference_information: LayoutReference,
        window_to_fill: RectF,
    ) -> bool {
        self.layout_strategy_impl.should_continue_filling_up_space(
            element_index,
            reference_information,
            window_to_fill,
        )
    }
    fn get_position_of_first_element(&self) -> PointF {
        self.layout_strategy_impl.get_position_of_first_element()
    }
    fn get_virtualization_direction(&self) -> Orientation {
        self.layout_strategy_impl.base.get_virtualization_direction()
    }
    fn estimate_element_index(
        &self,
        header_reference: EstimationReference,
        container_reference: EstimationReference,
        window: RectF,
    ) -> (i32, RectF) {
        self.layout_strategy_impl
            .estimate_element_index(header_reference, container_reference, window)
    }
    fn estimate_element_bounds(
        &self,
        element_index: i32,
        header_reference: EstimationReference,
        container_reference: EstimationReference,
        window: RectF,
    ) -> RectF {
        self.layout_strategy_impl.estimate_element_bounds(
            element_index,
            header_reference,
            container_reference,
            window,
        )
    }
    fn estimate_panel_extent(
        &mut self,
        last_header_reference: EstimationReference,
        last_container_reference: EstimationReference,
        window_constraint: RectF,
    ) -> SizeF {
        self.layout_strategy_impl.estimate_panel_extent(
            last_header_reference,
            last_container_reference,
            window_constraint,
        )
    }
    fn get_regular_snap_points(&self) -> Option<(f32, f32, f32)> {
        self.layout_strategy_impl.get_regular_snap_points()
    }
    fn has_irregular_snap_points(&self) -> bool {
        self.layout_strategy_impl.has_irregular_snap_points()
    }
    fn has_snap_point_on_element(&self, element_index: i32) -> bool {
        self.layout_strategy_impl.has_snap_point_on_element(element_index)
    }
    fn get_is_wrapping_strategy(&self) -> bool {
        self.layout_strategy_impl.base.get_is_wrapping_strategy()
    }
    fn get_element_transitions_bounds(&self, element_index: i32, window_constraint: RectF) -> RectF {
        self.layout_strategy_impl
            .get_element_transitions_bounds(element_index, window_constraint)
    }
    fn needs_special_item(&self) -> bool {
        self.layout_strategy_impl.needs_special_item()
    }
    fn needs_special_group(&self) -> bool {
        self.layout_strategy_impl.needs_special_group()
    }
    fn get_special_item_index(&self) -> i32 {
        self.layout_strategy_impl.get_special_item_index()
    }
    fn get_special_group_index(&self) -> i32 {
        self.layout_strategy_impl.get_special_group_index()
    }
    fn register_special_container_size(&mut self, item_index: i32, container_desired_size: SizeF) {
        self.layout_strategy_impl
            .register_special_container_size(item_index, container_desired_size);
    }
    fn register_special_header_size(&mut self, group_index: i32, header_desired_size: SizeF) {
        self.layout_strategy_impl
            .register_special_header_size(group_index, header_desired_size);
    }
    fn set_group_header_strategy(&mut self, strategy: GroupHeaderStrategy) {
        self.layout_strategy_impl.base.set_group_header_strategy(strategy);
    }
    fn set_virtualization_direction(&mut self, direction: Orientation) {
        StackingLayoutStrategy::set_virtualization_direction(self, direction);
    }
    fn set_group_padding(&mut self, padding: Thickness) {
        StackingLayoutStrategy::set_group_padding(self, padding);
    }
}
