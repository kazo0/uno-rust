//! The stacking layout strategy behind `ItemsStackPanel` (LAYT-03): element measure sizes,
//! element bounds relative to a layout reference, and extent/index estimation from the
//! running average container size.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/moco/lib/StackingLayoutStrategyImpl.cpp
//!   winui@14364e6c src/dxaml/xcp/components/moco/inc/StackingLayoutStrategyImpl.h
//!
//! Ported in 07-26 (the item-container path the panel drives):
//! `StackingLayoutStrategyImpl`/`Initialize` (`:18-34`), `BeginMeasure`/`EndMeasure` (`.h:32-33`),
//! `GetElementMeasureSize` (`:40-70`), `GetElementBounds` for containers (`:72-104`) through
//! `GetContainerBounds` (`:761-831`), `GetElementArrangeBounds` (`:106-158`),
//! `ShouldContinueFillingUpSpace` (`:160-206`), `GetPositionOfFirstElement` (`:208-213`),
//! `EstimateElementIndex` for containers (`:219-250`) through `EstimateItemIndexFromWindow`
//! (`:941-1075`), `EstimateElementBounds` for containers (`:252-284`) through
//! `EstimateContainerLocation` (`:1197-1279`), `EstimatePanelExtent` without grouping
//! (`:286-313`) through `EstimateNonGroupedExtent` (`:1425-1450`), the snap-point queries
//! (`:596-628`, `.h:137-143`), `GetElementTransitionsBounds` (`:630-637`),
//! `GetDistanceBetweenGroups`/`GetVirtualizedGroupExtent`/`GetAverageVirtualizedGroupExtent`/
//! `GetAverageVirtualizedExtentOfItems` (`:640-690`), the special-element methods (`.h:156-163`,
//! `:692-703`), `RegisterSize` (`:705-743`) and the averages (`:745-755`).
//!
//! Ported in 08-51: `EstimatePanelExtent`'s grouped branch through `EstimateGroupedExtent`
//! (`:1452-1533`), reading the panel's group cache through the data snapshot.
//!
//! Not ported yet: the other group-header paths (`GetHeaderBounds` `:833-939`,
//! `EstimateGroupIndexFromWindow` `:1077-1195`, `EstimateHeaderLocation` `:1281-1423`) land
//! with grouped generation in 08-47
//! (`tracking/deviations/07-26-mcbp-listview-only-files.md`); `EstimateIndexFromPoint`,
//! `GetTargetIndexFromNavigationAction` and `IsIndexLayoutBoundary` (`:317-594`) serve
//! ListViewBase's keyboard navigation and drag-and-drop (`IItemLookupPanel`) and land with it
//! in 08-04. Until then the panel only asks for item containers, so the strategy API here is
//! container-only.

use uno_types::{PointF, RectF, SizeF};

use crate::virtualization::layout_strategy_base::{
    EstimationReference, GroupHeaderStrategy, LayoutDataInfo, LayoutReference,
    LayoutStrategyBase, ReferenceIdentity, RelativePosition, get_rect_point_nv,
    get_rect_point_v, get_rect_size_nv, get_rect_size_v, get_size_nv, get_size_v, rect_point_nv,
    rect_point_v, rect_size_nv, rect_size_v, size_nv, size_v,
};

/// `c_totalSizesForAveraging` (`.h:249`).
const TOTAL_SIZES_FOR_AVERAGING: usize = 1000;

/// `DoubleUtil::AreClose`.
fn are_close(value1: f64, value2: f64) -> bool {
    if value1 == value2 {
        return true;
    }
    let eps = (value1.abs() + value2.abs() + 10.0) * f64::EPSILON;
    let delta = value1 - value2;
    -eps < delta && eps > delta
}

/// `StackingLayoutStrategyImpl` (`.h:17-259`).
#[derive(Clone, Debug)]
pub struct StackingLayoutStrategyImpl {
    pub base: LayoutStrategyBase,
    /// `GetLayoutDataInfoProviderNoRef()` answers, refreshed by the panel.
    pub data_info: LayoutDataInfo,
    header_size: SizeF,
    header_size_set: bool,
    container_sizes: Vec<f32>,
    header_sizes: Vec<f32>,
    container_sizes_total: f64,
    header_sizes_total: f64,
    container_sizes_stored_total: i32,
    header_sizes_stored_total: i32,
    extent_in_non_virtualizing_direction: f32,
}

impl Default for StackingLayoutStrategyImpl {
    fn default() -> Self {
        Self::new()
    }
}

impl StackingLayoutStrategyImpl {
    /// The constructor (`:18-28`) followed by `Initialize` (`:30-34`).
    pub fn new() -> Self {
        StackingLayoutStrategyImpl {
            base: LayoutStrategyBase::new(true, false),
            data_info: LayoutDataInfo::default(),
            header_size: SizeF::default(),
            header_size_set: false,
            container_sizes: vec![0.0; TOTAL_SIZES_FOR_AVERAGING],
            header_sizes: vec![0.0; TOTAL_SIZES_FOR_AVERAGING],
            container_sizes_total: 0.0,
            header_sizes_total: 0.0,
            container_sizes_stored_total: 0,
            header_sizes_stored_total: 0,
            extent_in_non_virtualizing_direction: 0.0,
        }
    }

    fn dir(&self) -> crate::virtualization::layout_strategy_base::Orientation {
        self.base.get_virtualization_direction()
    }

    /// `BeginMeasure` (`.h:32`).
    pub fn begin_measure(&mut self) {
        self.extent_in_non_virtualizing_direction = 0.0;
    }

    /// `EndMeasure` (`.h:33`).
    pub fn end_measure(&mut self) {}

    /// `GetElementMeasureSize` (`:40-70`) for an item container (`elementIndex` -1 for a general,
    /// non-special item). The parallel-header limit (`:59-67`) applies to headers only.
    pub fn get_element_measure_size(&self, _element_index: i32, window_constraint: RectF) -> SizeF {
        let d = self.dir();
        let mut result = SizeF {
            width: f32::INFINITY,
            height: f32::INFINITY,
        };
        *size_nv(d, &mut result) = get_rect_size_nv(d, window_constraint);
        let group_padding_in_non_virtualizing_direction =
            get_size_nv(d, self.base.get_group_padding_at_start())
                + get_size_nv(d, self.base.get_group_padding_at_end());
        let measure_size_in_non_virtualizing_direction =
            get_size_nv(d, result) - group_padding_in_non_virtualizing_direction;
        *size_nv(d, &mut result) = measure_size_in_non_virtualizing_direction.max(0.0);
        result
    }

    /// `GetElementBounds` for an item container (`:72-104`). Without grouping the index in its
    /// group is the item index (`:83-91`).
    pub fn get_element_bounds(
        &mut self,
        element_index: i32,
        container_desired_size: SizeF,
        reference_information: LayoutReference,
        window_constraint: RectF,
    ) -> RectF {
        let index_in_group = element_index;
        let result = self.get_container_bounds(
            element_index,
            index_in_group,
            container_desired_size,
            reference_information,
            window_constraint,
        );
        let d = self.dir();
        self.extent_in_non_virtualizing_direction = self
            .extent_in_non_virtualizing_direction
            .max(get_rect_point_nv(d, result) + get_rect_size_nv(d, result));
        result
    }

    /// `GetElementArrangeBounds` for an item container (`:106-133`).
    pub fn get_element_arrange_bounds(
        &self,
        _element_index: i32,
        container_bounds: RectF,
        window_constraint: RectF,
        final_size: SizeF,
    ) -> RectF {
        let d = self.dir();
        let mut result = container_bounds;
        // Give the container what it asked for when bigger than the window; otherwise the
        // window (the viewport) so a big container does not influence smaller ones.
        *rect_size_nv(d, &mut result) =
            get_rect_size_nv(d, container_bounds).max(get_rect_size_nv(d, window_constraint));
        // An incorrectly configured panel (or an unconstrained ListView) may see infinity here.
        *rect_size_nv(d, &mut result) = get_rect_size_nv(d, result).min(get_size_nv(d, final_size));
        if self.header_size_set && self.base.get_group_header_strategy() == GroupHeaderStrategy::Parallel {
            *rect_size_nv(d, &mut result) -= get_size_nv(d, self.header_size);
        }
        *rect_size_nv(d, &mut result) -= get_size_nv(d, self.base.get_group_padding_at_start())
            + get_size_nv(d, self.base.get_group_padding_at_end());
        result
    }

    /// `ShouldContinueFillingUpSpace` for an item container (`:160-206`).
    pub fn should_continue_filling_up_space(
        &self,
        _element_index: i32,
        reference_information: LayoutReference,
        window_to_fill: RectF,
    ) -> bool {
        let d = self.dir();
        let requesting_header = false;
        let reference = reference_information.reference_bounds;
        match reference_information.relative_location {
            // Always do yourself.
            ReferenceIdentity::Myself => true,
            ReferenceIdentity::BeforeMe => {
                if reference_information.reference_is_header
                    && self.base.get_group_header_strategy() == GroupHeaderStrategy::Parallel
                    && !requesting_header
                {
                    // From a parallel header to a container: only the header's first edge has
                    // to be in view.
                    get_rect_point_v(d, window_to_fill) + get_rect_size_v(d, window_to_fill)
                        >= get_rect_point_v(d, reference)
                } else {
                    // Following an item or an inline header: the whole reference must be in
                    // the window.
                    get_rect_point_v(d, window_to_fill) + get_rect_size_v(d, window_to_fill)
                        >= get_rect_point_v(d, reference) + get_rect_size_v(d, reference)
                }
            }
            // Is there room to the left?
            ReferenceIdentity::AfterMe => {
                get_rect_point_v(d, window_to_fill) <= get_rect_point_v(d, reference)
            }
        }
    }

    /// `GetPositionOfFirstElement` (`:208-213`).
    pub fn get_position_of_first_element(&self) -> PointF {
        let initial_padding = self.base.get_group_padding_at_start();
        PointF {
            x: initial_padding.width,
            y: initial_padding.height,
        }
    }

    /// `EstimateElementIndex` for an item container (`:219-250`). Returns the target index and
    /// the target rect.
    pub fn estimate_element_index(
        &self,
        header_reference: EstimationReference,
        container_reference: EstimationReference,
        window: RectF,
    ) -> (i32, RectF) {
        self.estimate_item_index_from_window(header_reference, container_reference, window)
    }

    /// `EstimateElementBounds` for an item container (`:252-284`).
    pub fn estimate_element_bounds(
        &self,
        element_index: i32,
        header_reference: EstimationReference,
        container_reference: EstimationReference,
        window: RectF,
    ) -> RectF {
        self.estimate_container_location(element_index, header_reference, container_reference, window)
    }

    /// `EstimatePanelExtent` (`:286-313`).
    pub fn estimate_panel_extent(
        &mut self,
        last_header_reference: EstimationReference,
        last_container_reference: EstimationReference,
        window_constraint: RectF,
    ) -> SizeF {
        if self.base.is_grouping() {
            self.estimate_grouped_extent(last_header_reference, last_container_reference, window_constraint)
        } else {
            self.estimate_non_grouped_extent(last_container_reference, window_constraint)
        }
    }

    /// `GetRegularSnapPoints` (`:598-608`): stacking has no regular snap points.
    pub fn get_regular_snap_points(&self) -> Option<(f32, f32, f32)> {
        None
    }

    /// `HasIrregularSnapPoints` for item containers (`:610-626`): always.
    pub fn has_irregular_snap_points(&self) -> bool {
        true
    }

    /// `HasSnapPointOnElement` (`.h:137-143`): ISP always has a snap point on an element.
    pub fn has_snap_point_on_element(&self, _element_index: i32) -> bool {
        true
    }

    /// `GetElementTransitionsBounds` (`:630-637`).
    pub fn get_element_transitions_bounds(&self, _element_index: i32, _window_constraint: RectF) -> RectF {
        RectF::default()
    }

    /// `GetDistanceBetweenGroups` (`:640-647`).
    pub fn get_distance_between_groups(&self) -> f32 {
        let group_padding = self.base.get_group_padding();
        match self.dir() {
            crate::virtualization::layout_strategy_base::Orientation::Vertical => {
                (group_padding.bottom + group_padding.top) as f32
            }
            crate::virtualization::layout_strategy_base::Orientation::Horizontal => {
                (group_padding.left + group_padding.right) as f32
            }
        }
    }

    /// `GetVirtualizedGroupExtent` (`:649-671`).
    pub fn get_virtualized_group_extent(&self, items_in_group: f32, header_extent: f32) -> f32 {
        let mut result = self.get_average_virtualized_extent_of_items(items_in_group);
        match self.base.get_group_header_strategy() {
            GroupHeaderStrategy::Parallel => result = result.max(header_extent),
            GroupHeaderStrategy::Inline => result += header_extent,
            GroupHeaderStrategy::None => {}
        }
        result + self.get_distance_between_groups()
    }

    /// `GetAverageVirtualizedGroupExtent` (`:673-679`).
    pub fn get_average_virtualized_group_extent(&self, average_items_per_group: f32) -> f32 {
        self.get_virtualized_group_extent(average_items_per_group, self.get_average_header_size())
    }

    /// `GetAverageVirtualizedExtentOfItems` (`:681-690`).
    pub fn get_average_virtualized_extent_of_items(&self, item_count: f32) -> f32 {
        if item_count > 0.0 {
            self.get_average_container_size() * item_count
        } else {
            0.0
        }
    }

    /// `NeedsSpecialItem` (`.h:156`).
    pub fn needs_special_item(&self) -> bool {
        true
    }
    /// `NeedsSpecialGroup` (`.h:157`).
    pub fn needs_special_group(&self) -> bool {
        self.base.is_grouping()
    }
    /// `GetSpecialItemIndex` (`.h:159`).
    pub fn get_special_item_index(&self) -> i32 {
        LayoutStrategyBase::SPECIAL_ITEM_INDEX
    }
    /// `GetSpecialGroupIndex` (`.h:160`).
    pub fn get_special_group_index(&self) -> i32 {
        if self.base.is_grouping() {
            LayoutStrategyBase::SPECIAL_GROUP_INDEX
        } else {
            -1
        }
    }

    /// `RegisterSpecialContainerSize` (`:692-696`).
    pub fn register_special_container_size(&mut self, item_index: i32, container_desired_size: SizeF) {
        let size = get_size_v(self.dir(), container_desired_size);
        self.register_size(item_index, false, size);
    }

    /// `RegisterSpecialHeaderSize` (`:697-703`).
    pub fn register_special_header_size(&mut self, group_index: i32, header_desired_size: SizeF) {
        self.header_size = header_desired_size;
        self.header_size_set = true;
        let size = get_size_v(self.dir(), header_desired_size);
        self.register_size(group_index, true, size);
    }

    /// `RegisterSize` (`:705-743`): a size for better averaging.
    fn register_size(&mut self, index: i32, is_header: bool, new_size: f32) {
        let modded_index = index.rem_euclid(TOTAL_SIZES_FOR_AVERAGING as i32) as usize;
        let (sizes, total, stored) = if is_header {
            (
                &mut self.header_sizes,
                &mut self.header_sizes_total,
                &mut self.header_sizes_stored_total,
            )
        } else {
            (
                &mut self.container_sizes,
                &mut self.container_sizes_total,
                &mut self.container_sizes_stored_total,
            )
        };
        let old_size = sizes[modded_index];
        sizes[modded_index] = new_size;
        *total += f64::from(new_size - old_size);
        if are_close(0.0, f64::from(old_size)) && !are_close(0.0, f64::from(new_size)) {
            *stored += 1;
        }
        if !are_close(0.0, f64::from(old_size)) && are_close(0.0, f64::from(new_size)) {
            *stored -= 1;
        }
    }

    /// `GetAverageHeaderSize` (`:745-749`).
    pub fn get_average_header_size(&self) -> f32 {
        if self.header_sizes_stored_total > 0 {
            (self.header_sizes_total / f64::from(self.header_sizes_stored_total)) as f32
        } else {
            10.0
        }
    }

    /// `GetAverageContainerSize` (`:751-755`).
    pub fn get_average_container_size(&self) -> f32 {
        if self.container_sizes_stored_total > 0 {
            (self.container_sizes_total / f64::from(self.container_sizes_stored_total)) as f32
        } else {
            10.0
        }
    }

    /// `GetContainerBounds` (`:761-831`).
    fn get_container_bounds(
        &mut self,
        index_in_items: i32,
        _index_in_group: i32,
        container_desired_size: SizeF,
        reference_information: LayoutReference,
        _window_constraint: RectF,
    ) -> RectF {
        let d = self.dir();
        let mut bounds = RectF::default();
        // Register the size of this item for better averaging.
        self.register_size(index_in_items, false, get_size_v(d, container_desired_size));
        let reference = reference_information.reference_bounds;
        let desired_v = get_size_v(d, container_desired_size);

        if reference_information.reference_is_header {
            let distance_between_groups = self.get_distance_between_groups();
            if reference_information.relative_location == ReferenceIdentity::BeforeMe {
                *rect_point_v(d, &mut bounds) = get_rect_point_v(d, reference);
                if self.base.get_group_header_strategy() == GroupHeaderStrategy::Inline {
                    // Add the size of the inline header.
                    *rect_point_v(d, &mut bounds) += get_rect_size_v(d, reference);
                }
            } else {
                // The last container of a new group whose header is created next.
                *rect_point_v(d, &mut bounds) =
                    get_rect_point_v(d, reference) - desired_v - distance_between_groups;
            }
        } else {
            // A sibling container.
            *rect_point_v(d, &mut bounds) = match reference_information.relative_location {
                ReferenceIdentity::BeforeMe => {
                    get_rect_point_v(d, reference) + get_rect_size_v(d, reference)
                }
                ReferenceIdentity::AfterMe => get_rect_point_v(d, reference) - desired_v,
                ReferenceIdentity::Myself => get_rect_point_v(d, reference),
            };
        }

        *rect_point_nv(d, &mut bounds) = get_size_nv(d, self.base.get_group_padding_at_start());
        if self.base.get_group_header_strategy() == GroupHeaderStrategy::Parallel {
            // Move out of a parallel header's way.
            *rect_point_nv(d, &mut bounds) += get_size_nv(d, self.header_size);
        }
        *rect_size_v(d, &mut bounds) = desired_v;
        *rect_size_nv(d, &mut bounds) = get_size_nv(d, container_desired_size);
        bounds
    }

    /// `EstimateItemIndexFromWindow` (`:941-1075`) for a container reference; a header
    /// reference needs grouping (08-04), so `header_reference.element_index` is -1 here.
    fn estimate_item_index_from_window(
        &self,
        _header_reference: EstimationReference,
        container_reference: EstimationReference,
        window: RectF,
    ) -> (i32, RectF) {
        let d = self.dir();
        let total_items = self.data_info.total_item_count;
        let reference_index = container_reference.element_index;
        let reference_rect = container_reference.element_bounds;
        let header_adjustment = 0.0f32;
        let reference_is_header = false;

        let mut virtualized_reference_point = get_rect_point_v(d, reference_rect);
        let relative_reference_position = self
            .base
            .get_reference_direction_from_window(reference_rect, window);
        let average_container_size = self.get_average_container_size();

        let mut item_delta = match relative_reference_position {
            RelativePosition::Before => {
                // Take a potential inline header into account.
                virtualized_reference_point += header_adjustment;
                let near_window_edge = get_rect_point_v(d, window);
                let distance = near_window_edge - virtualized_reference_point;
                if distance > 0.0 {
                    (distance / average_container_size).floor() as i32
                } else {
                    0
                }
            }
            RelativePosition::After => {
                let near_window_edge = get_rect_point_v(d, window) + get_rect_size_v(d, window);
                let distance = near_window_edge - virtualized_reference_point;
                if distance < 0.0 && !reference_is_header {
                    (distance / average_container_size).floor() as i32
                } else {
                    // Going backwards from a header: the first item in the group.
                    0
                }
            }
            RelativePosition::Inside => 0,
        };

        // Bounds-check the target index and recompute the distance moved.
        let target_item_index = (reference_index + item_delta).max(0).min(total_items - 1);
        item_delta = target_item_index - reference_index;
        let calculated_position = virtualized_reference_point + item_delta as f32 * average_container_size;

        let mut target_rect = RectF::default();
        *rect_point_v(d, &mut target_rect) = calculated_position;
        *rect_point_nv(d, &mut target_rect) = match self.base.get_group_header_strategy() {
            GroupHeaderStrategy::Parallel => get_size_nv(d, self.header_size),
            GroupHeaderStrategy::Inline | GroupHeaderStrategy::None => 0.0,
        };
        *rect_point_nv(d, &mut target_rect) += get_size_nv(d, self.base.get_group_padding_at_start());
        *rect_size_v(d, &mut target_rect) = average_container_size;
        *rect_size_nv(d, &mut target_rect) = 0.0;
        (target_item_index, target_rect)
    }

    /// `EstimateContainerLocation` (`:1197-1279`) for a container reference.
    fn estimate_container_location(
        &self,
        target_item_index: i32,
        _header_reference: EstimationReference,
        container_reference: EstimationReference,
        _window: RectF,
    ) -> RectF {
        let d = self.dir();
        let reference_index = container_reference.element_index;
        let reference_rect = container_reference.element_bounds;
        let header_adjustment = 0.0f32;
        let virtualized_reference_point = get_rect_point_v(d, reference_rect) + header_adjustment;
        let average_container_size = self.get_average_container_size();
        let item_delta = target_item_index - reference_index;

        let mut target_rect = RectF::default();
        *rect_point_v(d, &mut target_rect) =
            virtualized_reference_point + item_delta as f32 * average_container_size;
        *rect_point_nv(d, &mut target_rect) = match self.base.get_group_header_strategy() {
            GroupHeaderStrategy::Parallel => get_size_nv(d, self.header_size),
            GroupHeaderStrategy::Inline | GroupHeaderStrategy::None => 0.0,
        };
        *rect_point_nv(d, &mut target_rect) += get_size_nv(d, self.base.get_group_padding_at_start());
        *rect_size_v(d, &mut target_rect) = average_container_size;
        *rect_size_nv(d, &mut target_rect) = 0.0;
        target_rect
    }

    /// `EstimateGroupedExtent` (`:1452-1533`): from the end of the last realized header's group
    /// (its last realized container, or the header plus an estimate of its items), then the
    /// remaining groups at the average group extent.
    ///
    /// T-08-43: WinUI asserts the header reference is a valid group; here an invalid reference
    /// (`(-1, -1)` from the snapshot) starts at 0 with every group remaining.
    fn estimate_grouped_extent(
        &self,
        header_reference: EstimationReference,
        container_reference: EstimationReference,
        _window_constraint: RectF,
    ) -> SizeF {
        let d = self.dir();
        let total_items = self.data_info.total_item_count;
        let total_groups = self.data_info.get_total_group_count();
        let mut extent = SizeF::default();

        let average_header_size = self.get_average_header_size();
        let reference_header_extent = if get_rect_size_v(d, header_reference.element_bounds) > 0.0 {
            get_rect_size_v(d, header_reference.element_bounds)
        } else {
            average_header_size
        };

        let (first_item_index_in_group, item_count_in_group) = self
            .data_info
            .get_group_information_from_group_index(header_reference.element_index);
        let mut reference_point;
        if first_item_index_in_group < 0 {
            reference_point = 0.0;
        } else if container_reference.element_index != -1
            && container_reference.element_index >= first_item_index_in_group
        {
            // This item gives a better idea of the group extent than the header, so estimate
            // from here to the end of the group, then pick back up with average group sizes.
            reference_point = get_rect_point_v(d, container_reference.element_bounds)
                + get_rect_size_v(d, container_reference.element_bounds);
            let item_in_group = container_reference.element_index - first_item_index_in_group;
            let items_left_in_this_group = (item_count_in_group - item_in_group - 1).max(0);
            reference_point += self.get_average_container_size() * items_left_in_this_group as f32;
            // Make sure we don't have a header that's bigger than this.
            let header_end = get_rect_point_v(d, header_reference.element_bounds) + reference_header_extent;
            if header_end > reference_point {
                reference_point = header_end;
            }
            // Take the group padding at the end of this group into account.
            reference_point += get_size_v(d, self.base.get_group_padding_at_end());
        } else {
            // No item in this group: estimate it from its item count and the average item size.
            reference_point = get_rect_point_v(d, header_reference.element_bounds);
            reference_point += self.get_virtualized_group_extent(item_count_in_group as f32, reference_header_extent);
            // GetVirtualizedGroupExtent adds the group padding on both ends, but the header has
            // already had the left/top padding applied: do not count it twice.
            reference_point -= get_size_v(d, self.base.get_group_padding_at_start());
        }

        // Estimate any remaining groups from an average group size.
        let remaining_groups = LayoutStrategyBase::get_remaining_groups(
            header_reference.element_index.max(-1) + 1,
            total_groups,
            RelativePosition::Before,
        );
        let remaining_items = LayoutStrategyBase::get_remaining_items(
            first_item_index_in_group.max(0) + item_count_in_group.max(0),
            total_items,
            RelativePosition::Before,
        );
        if remaining_groups > 0 {
            let average_items_per_remaining_group = remaining_items as f32 / remaining_groups as f32;
            let average_extent_of_remaining_groups =
                self.get_average_virtualized_group_extent(average_items_per_remaining_group);
            reference_point += remaining_groups as f32 * average_extent_of_remaining_groups;
        }

        *size_v(d, &mut extent) = reference_point;
        *size_nv(d, &mut extent) = self.extent_in_non_virtualizing_direction;
        extent
    }

    /// `EstimateNonGroupedExtent` (`:1425-1450`).
    fn estimate_non_grouped_extent(
        &self,
        container_reference: EstimationReference,
        _window_constraint: RectF,
    ) -> SizeF {
        let d = self.dir();
        let total_items = self.data_info.total_item_count;
        // Containers are variable size, so average over the items after the last one.
        let mut distance = 0.0;
        if total_items > container_reference.element_index + 1 {
            distance = self.get_average_virtualized_extent_of_items(
                (total_items - (container_reference.element_index + 1)) as f32,
            );
        }
        let mut estimate = SizeF::default();
        *size_v(d, &mut estimate) = distance
            + get_rect_point_v(d, container_reference.element_bounds)
            + get_rect_size_v(d, container_reference.element_bounds);
        // Account for the padding at the end.
        *size_v(d, &mut estimate) += get_size_v(d, self.base.get_group_padding_at_end());
        *size_nv(d, &mut estimate) = self.extent_in_non_virtualizing_direction;
        estimate
    }
}
