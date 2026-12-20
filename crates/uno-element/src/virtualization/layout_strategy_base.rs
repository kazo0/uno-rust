//! Common logic of the stacking and wrapping layout strategies used by
//! `ModernCollectionBasePanel` (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/moco/lib/LayoutStrategyBase.cpp
//!   winui@14364e6c src/dxaml/xcp/components/moco/inc/LayoutStrategyBase.h
//!
//! Ported in 07-26: the whole file. C++ pointers-to-member (`PointFromRectInVirtualizingDirection`
//! and friends, `:12-130`) become the free accessors below, which return a `&mut f32` into the
//! rect/size/point for the axis the virtualization direction selects; the panel
//! (`ModernCollectionBasePanel_Partial.cpp:3580-3705`) uses the same accessors.

use uno_types::{PointF, RectF, SizeF, Thickness};

/// `xaml_controls::Orientation` (`Vertical = 0`, `Horizontal = 1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Vertical,
    Horizontal,
}

impl Orientation {
    /// From the `Orientation` enum value stored in a dependency property.
    pub fn from_enum(value: i64) -> Self {
        if value == 1 {
            Orientation::Horizontal
        } else {
            Orientation::Vertical
        }
    }
}

/// `GroupHeaderStrategy` (`EnumDefs.g.h`): how group headers are placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GroupHeaderStrategy {
    #[default]
    None,
    Parallel,
    Inline,
}

/// `RelativePosition`: where a reference rect lies relative to a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelativePosition {
    Before,
    Inside,
    After,
}

/// `xaml_controls::ReferenceIdentity`: where the reference element sits relative to the
/// element being laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ReferenceIdentity {
    #[default]
    Myself,
    BeforeMe,
    AfterMe,
}

/// `xaml_controls::LayoutReference` (the ILayoutStrategy layout input).
#[derive(Clone, Copy, Debug, Default)]
pub struct LayoutReference {
    pub relative_location: ReferenceIdentity,
    pub reference_bounds: RectF,
    pub header_bounds: RectF,
    pub reference_is_header: bool,
}

/// `xaml_controls::EstimationReference` for an item container; `element_index` is -1 for an
/// invalid reference (`CreateDefaultEstimationReference`,
/// `ModernCollectionBasePanel_Partial.cpp:2613-2622`).
#[derive(Clone, Copy, Debug)]
pub struct EstimationReference {
    pub element_index: i32,
    pub element_bounds: RectF,
}

impl Default for EstimationReference {
    fn default() -> Self {
        EstimationReference {
            element_index: -1,
            element_bounds: RectF::default(),
        }
    }
}

/// The `ILayoutDataInfoProvider` answers a strategy reads
/// (`ModernCollectionBasePanel_LayoutDataInfoProvider.cpp`): the panel refreshes this snapshot
/// before each strategy call instead of the strategy calling back into the panel.
///
/// `layout_groups` holds `(start_item_index, item_count)` per *layout* group (empty groups
/// removed when the group style hides them), which is what the provider's
/// `GetGroupInformationFromGroupIndexImpl` answers after `LayoutIndexToDataIndex`.
#[derive(Clone, Debug, Default)]
pub struct LayoutDataInfo {
    pub total_item_count: i32,
    pub layout_groups: Vec<(i32, i32)>,
}

impl LayoutDataInfo {
    /// `GetTotalGroupCount`: the layout group count.
    pub fn get_total_group_count(&self) -> i32 {
        self.layout_groups.len() as i32
    }

    /// `GetGroupInformationFromGroupIndex`: `(start_item_index, item_count)`, `(-1, -1)` for an
    /// index outside the groups (T-08-43: never indexes out of range).
    pub fn get_group_information_from_group_index(&self, group_index: i32) -> (i32, i32) {
        usize::try_from(group_index)
            .ok()
            .and_then(|index| self.layout_groups.get(index).copied())
            .unwrap_or((-1, -1))
    }

    /// `GetGroupInformationFromItemIndex`: `(index_of_group, index_inside_group,
    /// item_count_in_group)`, all -1 for an item outside the groups. The same `upper_bound` on
    /// the exclusive group end as the cache manager, so an empty group never claims an item.
    pub fn get_group_information_from_item_index(&self, item_index: i32) -> (i32, i32, i32) {
        if item_index < 0 {
            return (-1, -1, -1);
        }
        let position = self
            .layout_groups
            .partition_point(|&(start, count)| start + count <= item_index);
        match self.layout_groups.get(position) {
            Some(&(start, count)) if item_index >= start => {
                (position as i32, item_index - start, count)
            }
            _ => (-1, -1, -1),
        }
    }
}

/// `PointFromRectInVirtualizingDirection` (`:87-100`).
pub fn rect_point_v(direction: Orientation, rect: &mut RectF) -> &mut f32 {
    match direction {
        Orientation::Horizontal => &mut rect.x,
        Orientation::Vertical => &mut rect.y,
    }
}

/// `PointFromRectInNonVirtualizingDirection` (`:72-85`).
pub fn rect_point_nv(direction: Orientation, rect: &mut RectF) -> &mut f32 {
    match direction {
        Orientation::Horizontal => &mut rect.y,
        Orientation::Vertical => &mut rect.x,
    }
}

/// `SizeFromRectInVirtualizingDirection` (`:117-130`).
pub fn rect_size_v(direction: Orientation, rect: &mut RectF) -> &mut f32 {
    match direction {
        Orientation::Horizontal => &mut rect.width,
        Orientation::Vertical => &mut rect.height,
    }
}

/// `SizeFromRectInNonVirtualizingDirection` (`:102-115`).
pub fn rect_size_nv(direction: Orientation, rect: &mut RectF) -> &mut f32 {
    match direction {
        Orientation::Horizontal => &mut rect.height,
        Orientation::Vertical => &mut rect.width,
    }
}

/// `SizeInVirtualizingDirection` (`:57-70`).
pub fn size_v(direction: Orientation, size: &mut SizeF) -> &mut f32 {
    match direction {
        Orientation::Horizontal => &mut size.width,
        Orientation::Vertical => &mut size.height,
    }
}

/// `SizeInNonVirtualizingDirection` (`:42-55`).
pub fn size_nv(direction: Orientation, size: &mut SizeF) -> &mut f32 {
    match direction {
        Orientation::Horizontal => &mut size.height,
        Orientation::Vertical => &mut size.width,
    }
}

/// `PointInVirtualizingDirection` (`:27-40`).
pub fn point_v(direction: Orientation, point: &mut PointF) -> &mut f32 {
    match direction {
        Orientation::Horizontal => &mut point.x,
        Orientation::Vertical => &mut point.y,
    }
}

/// Read-only forms of the accessors above.
pub fn get_rect_point_v(direction: Orientation, mut rect: RectF) -> f32 {
    *rect_point_v(direction, &mut rect)
}
pub fn get_rect_size_v(direction: Orientation, mut rect: RectF) -> f32 {
    *rect_size_v(direction, &mut rect)
}
pub fn get_rect_point_nv(direction: Orientation, mut rect: RectF) -> f32 {
    *rect_point_nv(direction, &mut rect)
}
pub fn get_rect_size_nv(direction: Orientation, mut rect: RectF) -> f32 {
    *rect_size_nv(direction, &mut rect)
}
pub fn get_size_v(direction: Orientation, mut size: SizeF) -> f32 {
    *size_v(direction, &mut size)
}
pub fn get_size_nv(direction: Orientation, mut size: SizeF) -> f32 {
    *size_nv(direction, &mut size)
}

/// `LayoutStrategyBase` (`LayoutStrategyBase.h:14-88`).
#[derive(Clone, Debug)]
pub struct LayoutStrategyBase {
    virtualization_direction: Orientation,
    group_padding: Thickness,
    group_header_strategy: GroupHeaderStrategy,
    is_wrapping: bool,
    use_full_width_headers: bool,
}

impl LayoutStrategyBase {
    /// `LayoutStrategyBase(useFullWidthHeaders, isWrapping)` (`.h:18-25`): horizontal by default.
    pub fn new(use_full_width_headers: bool, is_wrapping: bool) -> Self {
        LayoutStrategyBase {
            virtualization_direction: Orientation::Horizontal,
            group_padding: Thickness::default(),
            group_header_strategy: GroupHeaderStrategy::None,
            is_wrapping,
            use_full_width_headers,
        }
    }

    pub fn is_grouping(&self) -> bool {
        self.group_header_strategy != GroupHeaderStrategy::None
    }
    pub fn get_is_wrapping_strategy(&self) -> bool {
        self.is_wrapping
    }
    pub fn get_group_padding(&self) -> Thickness {
        self.group_padding
    }
    pub fn set_group_padding(&mut self, padding: Thickness) {
        self.group_padding = padding;
    }
    pub fn get_group_header_strategy(&self) -> GroupHeaderStrategy {
        self.group_header_strategy
    }
    pub fn set_group_header_strategy(&mut self, strategy: GroupHeaderStrategy) {
        self.group_header_strategy = strategy;
    }
    pub fn get_virtualization_direction(&self) -> Orientation {
        self.virtualization_direction
    }
    pub fn set_virtualization_direction(&mut self, direction: Orientation) {
        self.virtualization_direction = direction;
    }
    pub fn use_full_width_headers(&self) -> bool {
        self.use_full_width_headers
    }

    /// `GetGroupPaddingAtStart` (`:132-135`).
    pub fn get_group_padding_at_start(&self) -> SizeF {
        SizeF {
            width: self.group_padding.left as f32,
            height: self.group_padding.top as f32,
        }
    }

    /// `GetGroupPaddingAtEnd` (`:137-140`).
    pub fn get_group_padding_at_end(&self) -> SizeF {
        SizeF {
            width: self.group_padding.right as f32,
            height: self.group_padding.bottom as f32,
        }
    }

    /// `GetRemainingGroups` (`:142-167`).
    pub fn get_remaining_groups(
        reference_group_index: i32,
        total_groups: i32,
        position_of_reference: RelativePosition,
    ) -> i32 {
        match position_of_reference {
            RelativePosition::Before => total_groups - reference_group_index,
            RelativePosition::After => reference_group_index,
            RelativePosition::Inside => 0,
        }
    }

    /// `GetRemainingItems` (`:169-194`).
    pub fn get_remaining_items(
        reference_item_index: i32,
        total_items: i32,
        position_of_reference: RelativePosition,
    ) -> i32 {
        match position_of_reference {
            RelativePosition::Before => total_items - reference_item_index,
            RelativePosition::After => reference_item_index,
            RelativePosition::Inside => 0,
        }
    }

    /// `GetReferenceDirectionFromWindow` (`:196-222`).
    pub fn get_reference_direction_from_window(
        &self,
        reference_rect: RectF,
        window: RectF,
    ) -> RelativePosition {
        reference_direction_from_window(self.virtualization_direction, reference_rect, window)
    }

    /// `c_specialGroupIndex` / `c_specialItemIndex` (`.h:71-72`).
    pub const SPECIAL_GROUP_INDEX: i32 = 0;
    pub const SPECIAL_ITEM_INDEX: i32 = 0;
}

/// The body of `GetReferenceDirectionFromWindow`, shared with the panel's own copy
/// (`ModernCollectionBasePanel_WindowManagement_Partial.cpp:31-56`).
pub fn reference_direction_from_window(
    direction: Orientation,
    reference_rect: RectF,
    window: RectF,
) -> RelativePosition {
    let first_reference_edge = get_rect_point_v(direction, reference_rect);
    let last_reference_edge = first_reference_edge + get_rect_size_v(direction, reference_rect);
    let first_window_edge = get_rect_point_v(direction, window);
    let last_window_edge = first_window_edge + get_rect_size_v(direction, window);
    if last_reference_edge < first_window_edge {
        RelativePosition::Before
    } else if last_window_edge < first_reference_edge {
        RelativePosition::After
    } else {
        RelativePosition::Inside
    }
}
