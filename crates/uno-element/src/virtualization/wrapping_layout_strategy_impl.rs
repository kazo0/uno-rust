//! The wrapping layout strategy behind `ItemsWrapGrid` (LAYT-03): fixed-size cells in a grid
//! of stacking lines (columns for a vertical virtualization direction, rows for a horizontal
//! one), exact container geometry and extent, and estimation from the cell size.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/moco/lib/WrappingLayoutStrategyImpl.cpp
//!   winui@14364e6c src/dxaml/xcp/components/moco/inc/WrappingLayoutStrategyImpl.h
//!
//! Ported in 07-28 (the item-container path the panel drives, non-grouped):
//! `WrappingLayoutStrategyImpl`/`BeginMeasure`/`EndMeasure` (`.h:18-26`),
//! `GetElementMeasureSize` (`:36-78`), `GetElementBounds` (`:80-108`) through `GetContainerBounds`
//! (`:1138-1218`), `GetElementArrangeBounds` (`:110-149`), `ShouldContinueFillingUpSpace`
//! (`:151-243`), `GetPositionOfFirstElement` (`:245-250`), `EstimateElementIndex` (`:256-285`)
//! through `EstimateItemIndexFromWindow` (`:1332-1509`, non-grouped), `EstimateElementBounds`
//! (`:287-319`) through `EstimateContainerLocation` (`:1633-1734`, non-grouped),
//! `EstimatePanelExtent` (`:321-348`) through `EstimateNonGroupedExtent` (`:1867-1890`), the
//! snap-point queries (`:852-887`), `GetElementTransitionsBounds` (`:891-923`),
//! `GetItemsPerPage` (`:925-942`), `DetermineLineInformation` (`:944-959`),
//! `DetermineMaxStackingLine` (`:961-988`), `GetVirtualizedExtentOfItems` (`:1029-1043`),
//! `GetItemStackingPosition` (`:1045-1059`), `SetItemWidth`/`SetItemHeight` and the size-set
//! queries (`:1061-1098`), `RegisterSpecialContainerSize`/`RegisterSpecialHeaderSize`
//! (`:1106-1132`) and the special element methods (`.h:162-170`).
//!
//! Ported in 08-51 (grouped extent estimation over the panel's group cache):
//! `EstimatePanelExtent`'s grouped branch through `EstimateGroupedExtent` (`:1892-1945`),
//! `EnsureGroupCache` (`:1947-1982`), `InvalidateGroupCache` (`:1100-1104`),
//! `GetDistanceBetweenGroups` (`:990-996`), `GetVirtualizedGroupExtent` (`:998-1020`),
//! `GetAverageHeaderExtent` (`:1022-1027`) and `m_headerSizeSet`.
//!
//! Not ported yet: the other grouped paths (`GetHeaderBounds` `:1220-1329`,
//! `EstimateGroupIndexFromWindow` `:1513-1630`, `EstimateHeaderLocation` `:1737-1865`, and the
//! grouping branches of the item methods) land with grouped generation in 08-47, as does the `IItemLookupPanel`
//! surface (`EstimateIndexFromPoint` `:354-449`, `GetTargetIndexFromNavigationAction`
//! `:451-807`, `IsIndexLayoutBoundary` `:809-846`) used by ListViewBase keyboard navigation and
//! drag-and-drop. Until then the panel only asks for item containers.
//!
//! Threat T-07-34: a zero or non-finite item size falls back to the first container's measured
//! size (`RegisterSpecialContainerSize` clamps to at least 1x1), and the divisions by the cell
//! extent in `DetermineMaxStackingLine`, `EstimateItemIndexFromWindow` and `GetItemsPerPage`
//! guard against a zero/non-finite cell so the stacking-line count stays bounded.

use uno_types::{PointF, RectF, SizeF};

use crate::virtualization::layout_strategy_base::{
    EstimationReference, GroupHeaderStrategy, LayoutDataInfo, LayoutReference,
    LayoutStrategyBase, ReferenceIdentity, get_rect_point_v, get_rect_size_nv, get_rect_size_v,
    get_size_nv, get_size_v, rect_point_nv, rect_point_v, rect_size_nv, size_nv, size_v,
};

/// `c_specialItemIndex` / `c_specialGroupIndex` (`LayoutStrategyBase.h:71-72`).
const SPECIAL_ITEM_INDEX: i32 = LayoutStrategyBase::SPECIAL_ITEM_INDEX;
const SPECIAL_GROUP_INDEX: i32 = LayoutStrategyBase::SPECIAL_GROUP_INDEX;

/// A positive finite extent, else `fallback` (T-07-34: a zero or non-finite cell extent must
/// never divide by zero or produce a NaN row/column count).
fn positive_or(extent: f32, fallback: f32) -> f32 {
    if extent.is_finite() && extent > 0.0 { extent } else { fallback }
}

/// `DoubleUtil::AreClose` on the cell size.
fn are_close(value1: f32, value2: f32) -> bool {
    let (value1, value2) = (f64::from(value1), f64::from(value2));
    if value1 == value2 {
        return true;
    }
    let eps = (value1.abs() + value2.abs() + 10.0) * f64::EPSILON;
    let delta = value1 - value2;
    -eps < delta && eps > delta
}

/// `WrappingLayoutStrategyImpl` (`.h:13-288`).
#[derive(Clone, Debug)]
pub struct WrappingLayoutStrategyImpl {
    pub base: LayoutStrategyBase,
    /// `GetLayoutDataInfoProviderNoRef()` answers, refreshed by the panel.
    pub data_info: LayoutDataInfo,
    /// `m_cellSize`: the size every container gets, whether it wants to or not.
    cell_size: SizeF,
    cell_size_set: bool,
    /// `m_headerSize`: headers are constrained to the first header's size.
    header_size: SizeF,
    header_size_set: bool,
    /// `m_maxRowsOrColumns`, -1 when unset.
    max_rows_or_columns: i32,
    /// `m_itemWidthFromPanel` / `m_itemHeightFromPanel`: NaN when unset.
    item_width_from_panel: f64,
    item_height_from_panel: f64,
    /// `m_cachedGroupLocations`: where each group's extent would end, so that every group is not
    /// walked every frame.
    cached_group_locations: Vec<f32>,
    /// `m_cachedStackingLines`.
    cached_stacking_lines: i32,
    /// `m_cachedCellSize`.
    cached_cell_size: SizeF,
}

impl Default for WrappingLayoutStrategyImpl {
    fn default() -> Self {
        Self::new()
    }
}

impl WrappingLayoutStrategyImpl {
    /// The constructor (`:18-30`): `useFullWidthHeaders`, `isWrapping`, `m_cellSize({1})`,
    /// `m_headerSize({1})`, `m_maxRowsOrColumns(-1)` and NaN item sizes.
    pub fn new() -> Self {
        WrappingLayoutStrategyImpl {
            base: LayoutStrategyBase::new(true, true),
            data_info: LayoutDataInfo::default(),
            cell_size: SizeF { width: 1.0, height: 0.0 },
            cell_size_set: false,
            header_size: SizeF { width: 1.0, height: 0.0 },
            header_size_set: false,
            max_rows_or_columns: -1,
            item_width_from_panel: f64::NAN,
            item_height_from_panel: f64::NAN,
            cached_group_locations: Vec::new(),
            cached_stacking_lines: 0,
            cached_cell_size: SizeF::default(),
        }
    }

    fn dir(&self) -> crate::virtualization::layout_strategy_base::Orientation {
        self.base.get_virtualization_direction()
    }

    /// `BeginMeasure` (`.h:25`): the wrapping layout does no book keeping.
    pub fn begin_measure(&mut self) {}

    /// `EndMeasure` (`.h:26`).
    pub fn end_measure(&mut self) {}

    /// `GetElementMeasureSize` (`:36-78`) for an item container (`elementIndex` -1 for a
    /// general, non-special item). The header limit (`:69-75`) applies to group headers only.
    pub fn get_element_measure_size(&self, element_index: i32, window_constraint: RectF) -> SizeF {
        let d = self.dir();
        let mut result = SizeF {
            width: f32::INFINITY,
            height: f32::INFINITY,
        };
        *size_nv(d, &mut result) = get_rect_size_nv(d, window_constraint);

        // Account for group padding in measure size: reduce the size in the non-virtualizing
        // direction by the amount of group padding.
        let group_padding_in_non_virtualizing_direction =
            get_size_nv(d, self.base.get_group_padding_at_start())
                + get_size_nv(d, self.base.get_group_padding_at_end());
        let measure_size_in_non_virtualizing_direction =
            get_size_nv(d, result) - group_padding_in_non_virtualizing_direction;
        *size_nv(d, &mut result) = measure_size_in_non_virtualizing_direction.max(0.0);

        // The item container path.
        if self.is_item_width_property_set() {
            result.width = self.item_width_from_panel as f32;
        }
        if self.is_item_height_property_set() {
            result.height = self.item_height_from_panel as f32;
        }
        if self.cell_size_set && element_index != SPECIAL_ITEM_INDEX {
            result = self.cell_size;
        }
        result
    }

    /// `GetElementBounds` for an item container (`:80-108`). Without grouping the index in its
    /// group is the item index (`:92-100`).
    pub fn get_element_bounds(
        &mut self,
        element_index: i32,
        _container_desired_size: SizeF,
        _reference_information: LayoutReference,
        window_constraint: RectF,
    ) -> RectF {
        self.get_container_bounds(element_index, window_constraint)
    }

    /// `GetElementArrangeBounds` for an item container (`:110-149`): by the time we arrange we
    /// have a cell size, and every container is arranged at it.
    pub fn get_element_arrange_bounds(
        &self,
        _element_index: i32,
        container_bounds: RectF,
        _window_constraint: RectF,
        _final_size: SizeF,
    ) -> RectF {
        let mut result = container_bounds;
        if self.cell_size_set {
            result.width = self.cell_size.width;
            result.height = self.cell_size.height;
        }
        result
    }

    /// `ShouldContinueFillingUpSpace` for an item container (`:151-243`): a container in the
    /// middle of a stacking line continues while the line's edge is in the window; the first
    /// stacking line of a new virtualizing line needs the previous line to fit.
    pub fn should_continue_filling_up_space(
        &self,
        element_index: i32,
        reference_information: LayoutReference,
        window_to_fill: RectF,
    ) -> bool {
        if reference_information.relative_location == ReferenceIdentity::Myself {
            // Always do yourself.
            return true;
        }
        let d = self.dir();
        let (stacking_lines, _virtualizing_line, stacking_line) =
            self.determine_line_information(window_to_fill, element_index);
        let reference = reference_information.reference_bounds;
        match reference_information.relative_location {
            ReferenceIdentity::Myself => true,
            ReferenceIdentity::BeforeMe => {
                if stacking_line == 0 {
                    if reference_information.reference_is_header
                        && self.base.get_group_header_strategy() == GroupHeaderStrategy::Parallel
                    {
                        // Under a parallel header: created whenever the header was.
                        get_rect_point_v(d, window_to_fill) + get_rect_size_v(d, window_to_fill)
                            > get_rect_point_v(d, reference)
                    } else {
                        // A new column/row: is there room to the right/bottom?
                        get_rect_point_v(d, window_to_fill) + get_rect_size_v(d, window_to_fill)
                            > get_rect_point_v(d, reference) + get_rect_size_v(d, reference)
                    }
                } else {
                    get_rect_point_v(d, window_to_fill) + get_rect_size_v(d, window_to_fill)
                        > get_rect_point_v(d, reference)
                }
            }
            ReferenceIdentity::AfterMe => {
                if reference_information.reference_is_header {
                    // A container in the last stacking line of the group left of the header.
                    get_rect_point_v(d, window_to_fill) <= get_rect_point_v(d, reference)
                } else if stacking_line == stacking_lines - 1 {
                    // A container at the end of a stacking line.
                    get_rect_point_v(d, window_to_fill) < get_rect_point_v(d, reference)
                } else {
                    get_rect_point_v(d, window_to_fill)
                        < get_rect_point_v(d, reference) + get_size_v(d, self.cell_size)
                }
            }
        }
    }

    /// `GetPositionOfFirstElement` (`:245-250`).
    pub fn get_position_of_first_element(&self) -> PointF {
        let initial_padding = self.base.get_group_padding_at_start();
        PointF {
            x: initial_padding.width,
            y: initial_padding.height,
        }
    }

    /// `EstimateElementIndex` for an item container (`:256-285`): non-grouped, the calculation
    /// is exact. Returns the target index and the target rect.
    pub fn estimate_element_index(
        &self,
        _header_reference: EstimationReference,
        _container_reference: EstimationReference,
        window: RectF,
    ) -> (i32, RectF) {
        self.estimate_item_index_from_window(window)
    }

    /// `EstimateElementBounds` for an item container (`:287-319`): non-grouped, exact.
    pub fn estimate_element_bounds(
        &self,
        element_index: i32,
        _header_reference: EstimationReference,
        _container_reference: EstimationReference,
        window: RectF,
    ) -> RectF {
        self.estimate_container_location(element_index, window)
    }

    /// `EstimatePanelExtent` (`:321-348`).
    pub fn estimate_panel_extent(
        &mut self,
        last_header_reference: EstimationReference,
        last_container_reference: EstimationReference,
        window_constraint: RectF,
    ) -> SizeF {
        if self.base.is_grouping() {
            self.estimate_grouped_extent(last_header_reference, last_container_reference, window_constraint)
        } else {
            self.estimate_non_grouped_extent(window_constraint)
        }
    }

    /// `GetRegularSnapPoints` (`:852-879`): non-grouped wrapping has regular snap points at
    /// the cell extent; grouped wrapping has none.
    pub fn get_regular_snap_points(&self) -> Option<(f32, f32, f32)> {
        if self.base.is_grouping() {
            return None;
        }
        let d = self.dir();
        let near_offset = get_size_v(d, self.base.get_group_padding_at_start());
        let far_offset = get_size_v(d, self.base.get_group_padding_at_end());
        let spacing = if self.cell_size_set {
            get_size_v(d, self.cell_size)
        } else {
            0.0
        };
        Some((near_offset, far_offset, spacing))
    }

    /// `HasIrregularSnapPoints` (`:881-887`): non-grouped IWG always reports regular snap
    /// points; grouped IWG snaps to headers and containers.
    pub fn has_irregular_snap_points(&self) -> bool {
        self.base.is_grouping()
    }

    /// `HasSnapPointOnElement` (`.h:131-137`): IWG always has a snap point on an element.
    pub fn has_snap_point_on_element(&self, _element_index: i32) -> bool {
        true
    }

    /// `GetElementTransitionsBounds` (`:891-923`) for an item container.
    pub fn get_element_transitions_bounds(&self, _element_index: i32, window_constraint: RectF) -> RectF {
        let d = self.dir();
        let item_count = self.data_info.total_item_count;
        let stacking_lines = self.determine_max_stacking_line(window_constraint).min(item_count);
        let mut result = RectF::default();
        *rect_point_nv(d, &mut result) = self.get_item_stacking_position(0);
        *rect_size_nv(d, &mut result) =
            stacking_lines as f32 * get_size_nv(d, self.cell_size);
        result
    }

    /// `GetItemsPerPage` (`:925-942`).
    pub fn get_items_per_page(&self, window: RectF) -> f64 {
        if self.cell_size_set
            && self.cell_size.width.is_finite()
            && self.cell_size.height.is_finite()
            && self.cell_size.width > 0.0
            && self.cell_size.height > 0.0
        {
            let rows = (window.height / self.cell_size.height).ceil() as i32;
            let cols = (window.width / self.cell_size.width).ceil() as i32;
            f64::from(rows) * f64::from(cols)
        } else {
            0.0
        }
    }

    /// `NeedsSpecialItem` (`.h:163`): the first container's desired size determines the cell
    /// size unless both ItemWidth and ItemHeight are set.
    pub fn needs_special_item(&self) -> bool {
        !self.is_item_size_property_set()
    }

    /// `NeedsSpecialGroup` (`.h:164`).
    pub fn needs_special_group(&self) -> bool {
        self.base.is_grouping()
    }

    /// `GetSpecialItemIndex` (`.h:166`).
    pub fn get_special_item_index(&self) -> i32 {
        SPECIAL_ITEM_INDEX
    }

    /// `GetSpecialGroupIndex` (`.h:167`).
    pub fn get_special_group_index(&self) -> i32 {
        if self.base.is_grouping() {
            SPECIAL_GROUP_INDEX
        } else {
            -1
        }
    }

    /// `SetMaximumRowsOrColumns` (`.h:150`).
    pub fn set_maximum_rows_or_columns(&mut self, max_rows_or_columns: i32) {
        self.max_rows_or_columns = max_rows_or_columns;
    }

    /// `SetItemWidth` (`:1061-1071`).
    pub fn set_item_width(&mut self, item_width: f64) {
        self.item_width_from_panel = item_width;
        self.cell_size.width = item_width as f32;
        self.cell_size_set = self.is_item_size_property_set();
    }

    /// `SetItemHeight` (`:1073-1083`).
    pub fn set_item_height(&mut self, item_height: f64) {
        self.item_height_from_panel = item_height;
        self.cell_size.height = item_height as f32;
        self.cell_size_set = self.is_item_size_property_set();
    }

    /// `IsItemWidthPropertySet` (`:1085-1088`). A non-finite width is treated as unset
    /// (T-07-34): WinUI only checks `!_isnan && > 0`, which would let an infinite width through
    /// and poison the wrapping math; falling back to the first container's size keeps it finite.
    pub fn is_item_width_property_set(&self) -> bool {
        !self.item_width_from_panel.is_nan()
            && self.item_width_from_panel.is_finite()
            && self.item_width_from_panel > 0.0
    }

    /// `IsItemHeightPropertySet` (`:1090-1093`), same finite guard as the width.
    pub fn is_item_height_property_set(&self) -> bool {
        !self.item_height_from_panel.is_nan()
            && self.item_height_from_panel.is_finite()
            && self.item_height_from_panel > 0.0
    }

    /// `IsItemSizePropertySet` (`:1095-1098`).
    pub fn is_item_size_property_set(&self) -> bool {
        self.is_item_width_property_set() && self.is_item_height_property_set()
    }

    /// `RegisterSpecialContainerSize` (`:1106-1123`).
    pub fn register_special_container_size(&mut self, _item_index: i32, container_desired_size: SizeF) {
        let width = if container_desired_size.width.is_finite() {
            container_desired_size.width.max(1.0)
        } else {
            1.0
        };
        let height = if container_desired_size.height.is_finite() {
            container_desired_size.height.max(1.0)
        } else {
            1.0
        };
        if !self.is_item_width_property_set() {
            self.cell_size.width = width;
        }
        if !self.is_item_height_property_set() {
            self.cell_size.height = height;
        }
        self.cell_size_set = true;
    }

    /// `RegisterSpecialHeaderSize` (`:1125-1132`).
    pub fn register_special_header_size(&mut self, _group_index: i32, header_desired_size: SizeF) {
        let width = if header_desired_size.width.is_finite() {
            header_desired_size.width.max(1.0)
        } else {
            1.0
        };
        let height = if header_desired_size.height.is_finite() {
            header_desired_size.height.max(1.0)
        } else {
            1.0
        };
        self.header_size = SizeF { width, height };
        self.header_size_set = true;
    }

    /// `InvalidateGroupCache` (`:1100-1104`).
    pub fn invalidate_group_cache(&mut self) {
        self.cached_group_locations.clear();
        self.cached_stacking_lines = 0;
    }

    /// `GetDistanceBetweenGroups` (`:990-996`): laying out vertically wraps rows, so groups are
    /// separated by the padding in the virtualizing direction.
    pub fn get_distance_between_groups(&self) -> f32 {
        let d = self.dir();
        get_size_v(d, self.base.get_group_padding_at_start()) + get_size_v(d, self.base.get_group_padding_at_end())
    }

    /// `GetVirtualizedGroupExtent` (`:998-1020`): a group's items, its header (beside them or
    /// above them) and the distance to the next group.
    pub fn get_virtualized_group_extent(&self, items_in_group: i32, max_stacking_line: i32, header_extent: f32) -> f32 {
        let mut result = self.get_virtualized_extent_of_items(items_in_group, max_stacking_line);
        match self.base.get_group_header_strategy() {
            // Constrain it by the header size.
            GroupHeaderStrategy::Parallel => result = result.max(header_extent),
            // Add the header size.
            GroupHeaderStrategy::Inline => result += header_extent,
            // WinUI asserts: only reached while grouping.
            GroupHeaderStrategy::None => {}
        }
        result + self.get_distance_between_groups()
    }

    /// `GetAverageHeaderExtent` (`:1022-1027`): the first header's extent ("TODO: Track an
    /// actual average" upstream).
    pub fn get_average_header_extent(&self) -> f32 {
        get_size_v(self.dir(), self.header_size)
    }

    /// `DetermineLineInformation` (`:944-959`): the stacking line count, the virtualizing line
    /// and the stacking line for `index_in_group`.
    fn determine_line_information(&self, window_constraint: RectF, index_in_group: i32) -> (i32, i32, i32) {
        let stacking_lines = self.determine_max_stacking_line(window_constraint);
        let virtualizing_line = index_in_group / stacking_lines;
        let stacking_line = index_in_group - virtualizing_line * stacking_lines;
        (stacking_lines, virtualizing_line, stacking_line)
    }

    /// `DetermineMaxStackingLine` (`:961-988`): how many cells fit across the non-virtualizing
    /// direction, bounded by `MaximumRowsOrColumns` and a hard limit of 50,000.
    fn determine_max_stacking_line(&self, window_constraint: RectF) -> i32 {
        let d = self.dir();
        let mut available_stacking_extent = get_rect_size_nv(d, window_constraint);
        // Account for the padding.
        available_stacking_extent -= get_size_nv(d, self.base.get_group_padding_at_start())
            + get_size_nv(d, self.base.get_group_padding_at_end());
        if self.base.get_group_header_strategy() == GroupHeaderStrategy::Parallel {
            available_stacking_extent -= get_size_nv(d, self.header_size);
        }
        available_stacking_extent = available_stacking_extent.max(0.0);

        // The available size may be infinity, so to avoid overflow issues do the calculation
        // in floating-point, casting back to an integer on the way out.
        let cell_extent = positive_or(get_size_nv(d, self.cell_size), 1.0);
        let mut max_stacking_line_float = (available_stacking_extent / cell_extent).max(1.0); // at least 1 line
        if self.max_rows_or_columns > 0 {
            max_stacking_line_float = max_stacking_line_float.min(self.max_rows_or_columns as f32);
        }
        max_stacking_line_float = max_stacking_line_float.min(50000.0); // hardcoded maximum
        max_stacking_line_float as i32
    }

    /// `GetVirtualizedExtentOfItems` (`:1029-1043`): the virtualizing extent of `item_count`
    /// items in lines of `max_stacking_line`.
    fn get_virtualized_extent_of_items(&self, item_count: i32, max_stacking_line: i32) -> f32 {
        if item_count > 0 && max_stacking_line > 0 {
            let virtualizing_lines = (item_count + (max_stacking_line - 1)) / max_stacking_line;
            get_size_v(self.dir(), self.cell_size) * virtualizing_lines as f32
        } else {
            0.0
        }
    }

    /// `GetItemStackingPosition` (`:1045-1059`): the non-virtualizing position of a stacking
    /// line, including the start padding and a parallel header.
    fn get_item_stacking_position(&self, stacking_line: i32) -> f32 {
        let d = self.dir();
        let mut result = stacking_line as f32 * get_size_nv(d, self.cell_size);
        result += get_size_nv(d, self.base.get_group_padding_at_start());
        if self.base.get_group_header_strategy() == GroupHeaderStrategy::Parallel {
            result += get_size_nv(d, self.header_size);
        }
        result
    }

    /// `GetContainerBounds` (`:1138-1218`), non-grouped: the exact grid cell for `index_in_group`.
    fn get_container_bounds(&self, index_in_group: i32, window_constraint: RectF) -> RectF {
        let d = self.dir();
        let (_stacking_lines, virtualizing_line, stacking_line) =
            self.determine_line_information(window_constraint, index_in_group);
        let mut bounds = RectF::default();
        *rect_point_v(d, &mut bounds) = get_size_v(d, self.base.get_group_padding_at_start())
            + virtualizing_line as f32 * get_size_v(d, self.cell_size);
        *rect_point_nv(d, &mut bounds) = self.get_item_stacking_position(stacking_line);
        bounds.width = self.cell_size.width;
        bounds.height = self.cell_size.height;
        bounds
    }

    /// `EstimateItemIndexFromWindow` (`:1332-1509`), non-grouped: exact from the window edge.
    fn estimate_item_index_from_window(&self, window: RectF) -> (i32, RectF) {
        let d = self.dir();
        let total_items = self.data_info.total_item_count;
        let max_stacking_lines = if total_items > 0 {
            self.determine_max_stacking_line(window)
        } else {
            1
        };
        let mut target_rect = RectF::default();
        if total_items <= 0 {
            target_rect.width = self.cell_size.width;
            target_rect.height = self.cell_size.height;
            return (-1, target_rect);
        }
        // How many virtualizing lines does it take to get from the start to here?
        let cell_v = positive_or(get_size_v(d, self.cell_size), 1.0);
        let distance_from_start = (get_rect_point_v(d, window)
            - get_size_v(d, self.base.get_group_padding_at_start()))
        .max(0.0);
        let virtualizing_line_distance = (distance_from_start / cell_v) as i32;

        // Calculate the index and clamp to the valid range.
        // A finite offset can overflow the product: 50,000 cells per line (an unconstrained cross
        // size) once a `MaximumRowsOrColumns` of 1 is removed while scrolled 50,000 lines down.
        let mut target_index = virtualizing_line_distance.saturating_mul(max_stacking_lines);
        target_index = target_index.max(0);
        target_index = target_index.min(total_items - 1);

        // With the final index, calculate its position.
        let (_ignored, virtualizing_line, stacking_line) =
            self.determine_line_information(window, target_index);
        *rect_point_v(d, &mut target_rect) = virtualizing_line as f32 * get_size_v(d, self.cell_size)
            + get_size_v(d, self.base.get_group_padding_at_start());
        *rect_point_nv(d, &mut target_rect) = self.get_item_stacking_position(stacking_line);
        target_rect.width = self.cell_size.width;
        target_rect.height = self.cell_size.height;
        (target_index, target_rect)
    }

    /// `EstimateContainerLocation` (`:1633-1734`), non-grouped: exact.
    fn estimate_container_location(&self, target_item_index: i32, window: RectF) -> RectF {
        let d = self.dir();
        let total_items = self.data_info.total_item_count;
        let mut result = RectF::default();
        let target_item_index = if total_items > 0 {
            target_item_index.max(0).min(total_items - 1)
        } else {
            0
        };
        let (_max_stacking_lines, virtualizing_line, stacking_line) =
            self.determine_line_information(window, target_item_index);
        *rect_point_v(d, &mut result) = virtualizing_line as f32 * get_size_v(d, self.cell_size)
            + get_size_v(d, self.base.get_group_padding_at_start());
        *rect_point_nv(d, &mut result) = self.get_item_stacking_position(stacking_line);
        result.width = self.cell_size.width;
        result.height = self.cell_size.height;
        result
    }

    /// `EstimateGroupedExtent` (`:1892-1945`): the cached group locations, corrected by how far
    /// the last realized header's group actually ends from where the cache placed it.
    ///
    /// T-08-43: WinUI asserts the header reference is a valid group and the cache is not empty;
    /// here an invalid reference estimates from the cache alone and an empty cache gives 0.
    fn estimate_grouped_extent(
        &mut self,
        header_reference: EstimationReference,
        _container_reference: EstimationReference,
        window_constraint: RectF,
    ) -> SizeF {
        let d = self.dir();
        let total_items = self.data_info.total_item_count;
        let reference_header_extent = if get_rect_size_v(d, header_reference.element_bounds) > 0.0 {
            get_rect_size_v(d, header_reference.element_bounds)
        } else {
            self.get_average_header_extent()
        };
        let max_stacking_lines = if total_items > 0 {
            self.determine_max_stacking_line(window_constraint)
        } else {
            1
        };
        self.ensure_group_cache(max_stacking_lines);

        // Start with our initial guess, based on average header sizes, and adjust from there.
        let mut estimated_extent = self.cached_group_locations.last().copied().unwrap_or(0.0);
        let (_start, item_count_in_group) = self
            .data_info
            .get_group_information_from_group_index(header_reference.element_index);
        if let Some(&estimated_end_of_current_group) = usize::try_from(header_reference.element_index)
            .ok()
            .and_then(|index| self.cached_group_locations.get(index))
        {
            // The last realized element is a header: its location, minus the left/top padding.
            let reference_point = get_rect_point_v(d, header_reference.element_bounds)
                - get_size_v(d, self.base.get_group_padding_at_start());
            let end_of_current_group = reference_point
                + self.get_virtualized_group_extent(item_count_in_group, max_stacking_lines, reference_header_extent);
            // Keep the estimates of the unrealized groups, added to where we actually are.
            estimated_extent += end_of_current_group - estimated_end_of_current_group;
        }

        let mut extent = SizeF::default();
        *size_v(d, &mut extent) = estimated_extent;
        *size_nv(d, &mut extent) = if total_items > 0 {
            self.get_item_stacking_position(max_stacking_lines.min(total_items))
                + get_size_nv(d, self.base.get_group_padding_at_end())
        } else {
            get_size_nv(d, self.header_size) + get_size_nv(d, self.base.get_group_padding_at_end())
        };
        extent
    }

    /// `EnsureGroupCache` (`:1947-1982`): recomputes where every group ends when the group
    /// count, the stacking-line count or the cell size changed.
    fn ensure_group_cache(&mut self, max_stacking_lines: i32) {
        let group_count = self.data_info.get_total_group_count();
        if group_count as usize != self.cached_group_locations.len()
            || max_stacking_lines != self.cached_stacking_lines
            || !are_close(self.cell_size.width, self.cached_cell_size.width)
            || !are_close(self.cell_size.height, self.cached_cell_size.height)
        {
            self.cached_stacking_lines = max_stacking_lines;
            self.cached_cell_size = self.cell_size;
            let average_header_size = self.get_average_header_extent();
            let mut accumulated_position = 0.0;
            let locations: Vec<f32> = (0..group_count)
                .map(|i| {
                    let (_start, items_in_group) = self.data_info.get_group_information_from_group_index(i);
                    accumulated_position +=
                        self.get_virtualized_group_extent(items_in_group, max_stacking_lines, average_header_size);
                    accumulated_position
                })
                .collect();
            self.cached_group_locations = locations;
        }
    }

    /// `EstimateNonGroupedExtent` (`:1867-1890`): every container is the same size, so the
    /// extent is exact.
    fn estimate_non_grouped_extent(&self, window_constraint: RectF) -> SizeF {
        let d = self.dir();
        let total_items = self.data_info.total_item_count;
        let max_stacking_line = self.determine_max_stacking_line(window_constraint);
        let mut extent = SizeF::default();
        *size_v(d, &mut extent) = self.get_virtualized_extent_of_items(total_items, max_stacking_line)
            + get_size_v(d, self.base.get_group_padding_at_start())
            + get_size_v(d, self.base.get_group_padding_at_end());
        *size_nv(d, &mut extent) = self.get_item_stacking_position(max_stacking_line.min(total_items))
            + get_size_nv(d, self.base.get_group_padding_at_end());
        extent
    }
}
