//! `FlowLayoutAlgorithm`: the virtualising line-flow engine shared by `StackLayout`,
//! `UniformGridLayout` and `FlowLayout` (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/FlowLayoutAlgorithm.cpp
//!   winui@14364e6c src/controls/dev/Repeater/FlowLayoutAlgorithm.h
//!   winui@14364e6c src/controls/dev/Repeater/IFlowLayoutAlgorithmDelegates.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/FlowLayoutAlgorithm.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.FlowLayoutAnchorInfo
//!
//! Measure picks an anchor (the recommended anchor, the first realised element of a connected
//! window, or an estimate for the realization rect), generates forward and backward from it
//! until the realization rect is filled, recycles what fell outside it through the
//! [`ElementManager`], and estimates the extent. Arrange aligns each line and arranges the
//! realised elements.
//!
//! Rust shape:
//!
//! - `IFlowLayoutAlgorithmDelegates` is the [`FlowLayoutAlgorithmDelegates`] trait. WinUI stores
//!   the callbacks pointer at `InitializeForContext`; the port passes the delegates to every
//!   call that needs them, so nothing is stored (PROJECT.md: no stored closures).
//! - Every field is a `Cell`/`RefCell` and every method takes `&self`, because the delegates
//!   call back into the algorithm (`MeasureElement`, `LastExtent`) while a measure runs. The
//!   element-manager borrow never spans a delegate call or element measure (ADR 0003).
//! - The generation loops are bounded by the item count (`IsIndexValidInData`) and step one
//!   index per iteration, so zero-size items realise every item and terminate (T-07-37).
//! - `LayoutId` tracing is not ported.

use std::cell::{Cell, RefCell};

use uno_base::{Strong, Weak};
use uno_props::DependencyObject;
use uno_types::{PointF, RectF, SizeF};

use crate::repeater::element_manager::ElementManager;
use crate::repeater::items_source_view::NotifyCollectionChangedArgs;
use crate::repeater::orientation_based_measures::{OrientationBasedMeasures, ScrollOrientation};
use crate::repeater::virtualizing_layout_context::{
    ELEMENT_REALIZATION_FORCE_CREATE, ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE,
    VirtualizingLayoutContext,
};
use crate::ui_element::UIElement;

const FORCE_CREATE_SUPPRESS: i64 =
    ELEMENT_REALIZATION_FORCE_CREATE | ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE;

/// `Microsoft.UI.Xaml.Controls.FlowLayoutAnchorInfo`: the anchor a layout picks, and its
/// major-axis offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowLayoutAnchorInfo {
    pub index: i32,
    pub offset: f64,
}

/// `FlowLayoutAlgorithm::LineAlignment` (FlowLayoutAlgorithm.h:14-22).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineAlignment {
    #[default]
    Start,
    Center,
    End,
    SpaceAround,
    SpaceBetween,
    SpaceEvenly,
}

impl LineAlignment {
    /// The alignment for a `FlowLayoutLineAlignment` / `UniformGridLayoutItemsJustification`
    /// enum value (both are `Start = 0 .. SpaceEvenly = 5`).
    pub fn from_enum(value: i64) -> LineAlignment {
        match value {
            1 => LineAlignment::Center,
            2 => LineAlignment::End,
            3 => LineAlignment::SpaceAround,
            4 => LineAlignment::SpaceBetween,
            5 => LineAlignment::SpaceEvenly,
            _ => LineAlignment::Start,
        }
    }
}

/// `IFlowLayoutAlgorithmDelegates` (IFlowLayoutAlgorithmDelegates.h).
pub trait FlowLayoutAlgorithmDelegates {
    fn get_measure_size(
        &self,
        index: i32,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
    ) -> SizeF;
    fn get_provisional_arrange_size(
        &self,
        index: i32,
        measure_size: SizeF,
        desired_size: SizeF,
        context: &Strong<DependencyObject>,
    ) -> SizeF;
    fn should_break_line(&self, index: i32, remaining_space: f64) -> bool;
    fn get_anchor_for_realization_rect(
        &self,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
    ) -> FlowLayoutAnchorInfo;
    fn get_anchor_for_target_element(
        &self,
        target_index: i32,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
    ) -> FlowLayoutAnchorInfo;
    #[allow(clippy::too_many_arguments)]
    fn get_extent(
        &self,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
        first_realized: Option<&Strong<DependencyObject>>,
        first_realized_item_index: i32,
        first_realized_layout_bounds: RectF,
        last_realized: Option<&Strong<DependencyObject>>,
        last_realized_item_index: i32,
        last_realized_layout_bounds: RectF,
    ) -> RectF;
    #[allow(clippy::too_many_arguments)]
    fn on_element_measured(
        &self,
        element: &Strong<DependencyObject>,
        index: i32,
        available_size: SizeF,
        measure_size: SizeF,
        desired_size: SizeF,
        provisional_arrange_size: SizeF,
        context: &Strong<DependencyObject>,
    );
    fn on_line_arranged(
        &self,
        start_index: i32,
        count_in_line: i32,
        line_size: f64,
        context: &Strong<DependencyObject>,
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GenerateDirection {
    Forward,
    Backward,
}

/// `FlowLayoutAlgorithm` (FlowLayoutAlgorithm.h:10-147).
pub struct FlowLayoutAlgorithm {
    measures: Cell<OrientationBasedMeasures>,
    element_manager: RefCell<ElementManager>,
    last_available_size: Cell<SizeF>,
    last_item_spacing: Cell<f64>,
    collection_change_pending: Cell<bool>,
    context: RefCell<Option<Weak<DependencyObject>>>,
    last_extent: Cell<RectF>,
    first_realized_data_index_inside_realization_window: Cell<i32>,
    last_realized_data_index_inside_realization_window: Cell<i32>,
    /// One line only (the minor size is infinite): lines are not aligned.
    scroll_orientation_same_as_flow: Cell<bool>,
}

impl Default for FlowLayoutAlgorithm {
    fn default() -> Self {
        Self::new()
    }
}

impl FlowLayoutAlgorithm {
    pub fn new() -> Self {
        FlowLayoutAlgorithm {
            measures: Cell::new(OrientationBasedMeasures::default()),
            element_manager: RefCell::new(ElementManager::new(true)),
            last_available_size: Cell::new(SizeF::default()),
            last_item_spacing: Cell::new(0.0),
            collection_change_pending: Cell::new(false),
            context: RefCell::new(None),
            last_extent: Cell::new(RectF::default()),
            first_realized_data_index_inside_realization_window: Cell::new(-1),
            last_realized_data_index_inside_realization_window: Cell::new(-1),
            scroll_orientation_same_as_flow: Cell::new(false),
        }
    }

    fn om(&self) -> OrientationBasedMeasures {
        self.measures.get()
    }

    fn ctx(&self) -> Option<Strong<DependencyObject>> {
        self.context.borrow().as_ref().and_then(Weak::upgrade)
    }

    fn em(&self) -> std::cell::RefMut<'_, ElementManager> {
        self.element_manager.borrow_mut()
    }

    /// `GetScrollOrientation`.
    pub fn scroll_orientation(&self) -> ScrollOrientation {
        self.om().scroll_orientation()
    }

    fn set_scroll_orientation(&self, orientation: ScrollOrientation) {
        self.measures.set(OrientationBasedMeasures::new(orientation));
    }

    /// `LastExtent`.
    pub fn last_extent(&self) -> RectF {
        self.last_extent.get()
    }

    /// `InitializeForContext` (FlowLayoutAlgorithm.cpp:11-18).
    pub fn initialize_for_context(&self, context: &Strong<DependencyObject>) {
        *self.context.borrow_mut() = Some(context.downgrade());
        self.em().set_context(context);
    }

    /// `UninitializeForContext` (FlowLayoutAlgorithm.cpp:20-29): lets go of every element
    /// and removes the layout state from the context.
    pub fn uninitialize_for_context(&self, context: &Strong<DependencyObject>) {
        if self.is_virtualizing_context() {
            self.em().clear_all_realized();
        }
        crate::repeater::layout_context::LayoutContext::set_layout_state(
            context,
            uno_props::Value::Null,
        );
    }

    /// `Measure` (FlowLayoutAlgorithm.cpp:31-96).
    #[allow(clippy::too_many_arguments)]
    pub fn measure(
        &self,
        available_size: SizeF,
        _context: &Strong<DependencyObject>,
        is_wrapping: bool,
        min_item_spacing: f64,
        line_spacing: f64,
        max_items_per_line: u32,
        orientation: ScrollOrientation,
        is_virtualization_enabled: bool,
        cb: &dyn FlowLayoutAlgorithmDelegates,
    ) -> SizeF {
        self.set_scroll_orientation(orientation);
        let om = self.om();
        // If minor size is infinity, there is only one line and no need to align that line.
        self.scroll_orientation_same_as_flow
            .set(om.minor(available_size) == f32::INFINITY);
        let Some(context) = self.ctx() else {
            return SizeF::default();
        };

        let suggested_anchor_index = VirtualizingLayoutContext::recommended_anchor_index(&context);
        let make_anchor = {
            let em = self.em();
            em.is_index_valid_in_data(suggested_anchor_index)
                && !em.is_data_index_realized(suggested_anchor_index)
        };
        if make_anchor {
            self.make_anchor(&context, suggested_anchor_index, available_size, cb);
        }

        if is_virtualization_enabled {
            self.em().on_begin_measure(orientation);
        }

        let anchor_index = self.get_anchor_index(
            &context,
            available_size,
            is_wrapping,
            min_item_spacing,
            is_virtualization_enabled,
            cb,
        );
        self.generate(
            &context,
            GenerateDirection::Forward,
            anchor_index,
            available_size,
            min_item_spacing,
            line_spacing,
            max_items_per_line,
            is_virtualization_enabled,
            is_wrapping,
            cb,
        );
        self.generate(
            &context,
            GenerateDirection::Backward,
            anchor_index,
            available_size,
            min_item_spacing,
            line_spacing,
            max_items_per_line,
            is_virtualization_enabled,
            is_wrapping,
            cb,
        );
        if is_wrapping && self.is_reflow_required() {
            {
                let mut em = self.em();
                let mut first_element_bounds = em.layout_bounds_for_realized_index(0);
                om.set_minor_start(&mut first_element_bounds, 0.0);
                em.set_layout_bounds_for_realized_index(0, first_element_bounds);
            }
            self.generate(
                &context,
                GenerateDirection::Forward,
                0,
                available_size,
                min_item_spacing,
                line_spacing,
                max_items_per_line,
                is_virtualization_enabled,
                is_wrapping,
                cb,
            );
        }

        self.raise_line_arranged(&context, cb);
        self.collection_change_pending.set(false);
        let extent = self.estimate_extent(&context, available_size, cb);
        self.last_extent.set(extent);
        self.set_layout_origin(&context);

        SizeF {
            width: extent.width,
            height: extent.height,
        }
    }

    /// `Arrange` (FlowLayoutAlgorithm.cpp:98-115).
    pub fn arrange(
        &self,
        final_size: SizeF,
        _context: &Strong<DependencyObject>,
        is_wrapping: bool,
        line_alignment: LineAlignment,
    ) -> SizeF {
        self.arrange_virtualizing_layout(final_size, line_alignment, is_wrapping);
        let extent = self.last_extent.get();
        SizeF {
            width: final_size.width.max(extent.width),
            height: final_size.height.max(extent.height),
        }
    }

    /// `MakeAnchor` (FlowLayoutAlgorithm.cpp:117-136): the anchor must be the first element in
    /// its row, so every element from the row start to `index` is realised.
    fn make_anchor(
        &self,
        context: &Strong<DependencyObject>,
        index: i32,
        available_size: SizeF,
        cb: &dyn FlowLayoutAlgorithmDelegates,
    ) {
        self.em().clear_all_realized();
        let internal_anchor = cb.get_anchor_for_target_element(index, available_size, context);
        debug_assert!(internal_anchor.index <= index);

        for data_index in internal_anchor.index..index + 1 {
            let Some(element) = VirtualizingLayoutContext::get_or_create_element_at_with_options(
                context,
                data_index,
                FORCE_CREATE_SUPPRESS,
            ) else {
                continue;
            };
            UIElement::measure(
                &element,
                cb.get_measure_size(data_index, available_size, context),
            );
            self.em().add(Some(element), data_index);
        }
    }

    /// `OnItemsSourceChanged` (FlowLayoutAlgorithm.cpp:138-145).
    pub fn on_items_source_changed(&self, args: &NotifyCollectionChangedArgs) {
        self.em().data_source_changed(args);
        self.collection_change_pending.set(true);
    }

    /// `MeasureElement` (FlowLayoutAlgorithm.cpp:147-159): measures with the layout's measure
    /// size and returns the provisional arrange size.
    pub fn measure_element(
        element: &Strong<DependencyObject>,
        index: i32,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
        cb: &dyn FlowLayoutAlgorithmDelegates,
    ) -> SizeF {
        let measure_size = cb.get_measure_size(index, available_size, context);
        UIElement::measure(element, measure_size);
        let desired = UIElement::desired_size(element);
        let provisional =
            cb.get_provisional_arrange_size(index, measure_size, desired, context);
        cb.on_element_measured(
            element,
            index,
            available_size,
            measure_size,
            desired,
            provisional,
            context,
        );
        provisional
    }

    /// `GetAnchorIndex` (FlowLayoutAlgorithm.cpp:163-314).
    fn get_anchor_index(
        &self,
        context: &Strong<DependencyObject>,
        available_size: SizeF,
        is_wrapping: bool,
        min_item_spacing: f64,
        is_virtualization_enabled: bool,
        cb: &dyn FlowLayoutAlgorithmDelegates,
    ) -> i32 {
        let om = self.om();
        let mut anchor_position = PointF::default();
        let anchor_index;

        if !self.is_virtualizing_context() || !is_virtualization_enabled {
            // Non virtualizing host, start generating from the element 0.
            anchor_index = if VirtualizingLayoutContext::item_count(context) > 0 { 0 } else { -1 };
        } else {
            let is_realization_window_connected = self.em().is_window_connected(
                self.realization_rect(),
                om.scroll_orientation(),
                self.scroll_orientation_same_as_flow.get(),
            );
            // Item spacing and size in the non-virtualizing direction can reflow elements to a
            // new column; the anchor must then be positioned in the right column.
            let need_anchor_column_reevaluation = is_wrapping
                && (om.minor(self.last_available_size.get()) != om.minor(available_size)
                    || self.last_item_spacing.get() != min_item_spacing
                    || self.collection_change_pending.get());

            let suggested_anchor_index = VirtualizingLayoutContext::recommended_anchor_index(context);
            let is_anchor_suggestion_valid = suggested_anchor_index >= 0
                && self.em().is_data_index_realized(suggested_anchor_index);

            if is_anchor_suggestion_valid {
                anchor_index = cb
                    .get_anchor_for_target_element(suggested_anchor_index, available_size, context)
                    .index;

                let anchor_realized = self.em().is_data_index_realized(anchor_index);
                if anchor_realized {
                    let anchor_bounds = self.em().layout_bounds_for_data_index(anchor_index);
                    anchor_position = if need_anchor_column_reevaluation {
                        // The anchor is the first element in its row, so its minor position
                        // can be forced to 0.
                        om.minor_major_point(0.0, om.major_start(anchor_bounds))
                    } else {
                        PointF {
                            x: anchor_bounds.x,
                            y: anchor_bounds.y,
                        }
                    };
                } else {
                    // A collection change can make GetAnchorForTargetElement return an index
                    // before the realised range (insert at 0 in a grid): realise the gap.
                    let first_realized_data_index =
                        self.em().data_index_from_realized_range_index(0);
                    debug_assert!(anchor_index < first_realized_data_index);
                    let mut i = first_realized_data_index - 1;
                    while i >= anchor_index {
                        self.em().ensure_element_realized(false, i);
                        i -= 1;
                    }
                    let anchor_bounds =
                        self.em().layout_bounds_for_data_index(suggested_anchor_index);
                    anchor_position = om.minor_major_point(0.0, om.major_start(anchor_bounds));
                }
            } else if need_anchor_column_reevaluation || !is_realization_window_connected {
                // The anchor is based on the realization window: a connected repeater might
                // intersect the realization window but not the visible window.
                let anchor_info = cb.get_anchor_for_realization_rect(available_size, context);
                anchor_index = anchor_info.index;
                anchor_position = om.minor_major_point(0.0, anchor_info.offset as f32);
            } else {
                // No suggestion: pick the first element of the realised range.
                let em = self.em();
                anchor_index = em.data_index_from_realized_range_index(0);
                anchor_position = om.minor_major_point(
                    0.0,
                    om.major_start(em.layout_bounds_for_realized_index(0)),
                );
            }
        }

        debug_assert!(anchor_index == -1 || self.em().is_index_valid_in_data(anchor_index));
        self.first_realized_data_index_inside_realization_window.set(anchor_index);
        self.last_realized_data_index_inside_realization_window.set(anchor_index);
        if self.em().is_index_valid_in_data(anchor_index) {
            if !self.em().is_data_index_realized(anchor_index) {
                // Disconnected: throw everything away and create a new anchor.
                self.em().clear_all_realized();
                let anchor = VirtualizingLayoutContext::get_or_create_element_at_with_options(
                    context,
                    anchor_index,
                    FORCE_CREATE_SUPPRESS,
                );
                self.em().add(anchor, anchor_index);
            }

            let anchor_element = self.em().get_realized_element(anchor_index);
            let desired_size = anchor_element.map_or(SizeF::default(), |element| {
                Self::measure_element(&element, anchor_index, available_size, context, cb)
            });
            let layout_bounds = RectF {
                x: anchor_position.x,
                y: anchor_position.y,
                width: desired_size.width,
                height: desired_size.height,
            };
            self.em()
                .set_layout_bounds_for_data_index(anchor_index, layout_bounds);
        } else {
            // Throw everything away.
            self.em().clear_all_realized();
        }

        self.last_available_size.set(available_size);
        self.last_item_spacing.set(min_item_spacing);
        anchor_index
    }

    /// `Generate` (FlowLayoutAlgorithm.cpp:317-500).
    #[allow(clippy::too_many_arguments)]
    fn generate(
        &self,
        context: &Strong<DependencyObject>,
        direction: GenerateDirection,
        anchor_index: i32,
        available_size: SizeF,
        min_item_spacing: f64,
        line_spacing: f64,
        max_items_per_line: u32,
        is_virtualization_enabled: bool,
        is_wrapping: bool,
        cb: &dyn FlowLayoutAlgorithmDelegates,
    ) {
        if anchor_index == -1 {
            return;
        }
        let om = self.om();
        let forward = direction == GenerateDirection::Forward;
        let step = if forward { 1 } else { -1 };

        let mut previous_index = anchor_index;
        let mut current_index = anchor_index + step;
        let anchor_bounds = self.em().layout_bounds_for_data_index(anchor_index);
        let mut line_offset = om.major_start(anchor_bounds);
        let mut line_major_size = om.major_size(anchor_bounds);
        let mut count_in_line: u32 = 1;
        let mut line_needs_reposition = false;

        loop {
            let valid = self.em().is_index_valid_in_data(current_index);
            if !valid
                || (is_virtualization_enabled
                    && !self.should_continue_filling_up_space(context, previous_index, direction))
            {
                break;
            }
            // Ensure layout element.
            self.em().ensure_element_realized(forward, current_index);
            let current_element = self.em().get_realized_element(current_index);
            let desired_size = current_element.map_or(SizeF::default(), |element| {
                Self::measure_element(&element, current_index, available_size, context, cb)
            });

            // Lay it out.
            let mut current_bounds = RectF {
                x: 0.0,
                y: 0.0,
                width: desired_size.width,
                height: desired_size.height,
            };
            let previous_element_bounds = self.em().layout_bounds_for_data_index(previous_index);

            if forward {
                let remaining_space = om.minor(available_size) as f64
                    - (om.minor_start(previous_element_bounds) as f64
                        + om.minor_size(previous_element_bounds) as f64
                        + min_item_spacing
                        + om.minor(desired_size) as f64);
                if count_in_line >= max_items_per_line
                    || cb.should_break_line(current_index, remaining_space)
                {
                    // No more space in this row: wrap to the next row.
                    om.set_minor_start(&mut current_bounds, 0.0);
                    om.set_major_start(
                        &mut current_bounds,
                        om.major_start(previous_element_bounds)
                            + line_major_size
                            + line_spacing as f32,
                    );

                    if line_needs_reposition {
                        // Reposition the previous line (countInLine items).
                        let mut em = self.em();
                        for i in 0..count_in_line {
                            let data_index = current_index - 1 - i as i32;
                            let mut bounds = em.layout_bounds_for_data_index(data_index);
                            om.set_major_size(&mut bounds, line_major_size);
                            em.set_layout_bounds_for_data_index(data_index, bounds);
                        }
                    }

                    // Set up for the next line.
                    line_major_size = om.major_size(current_bounds);
                    line_offset = om.major_start(current_bounds);
                    line_needs_reposition = false;
                    count_in_line = 1;
                } else {
                    // More space is available in this row.
                    om.set_minor_start(
                        &mut current_bounds,
                        om.minor_start(previous_element_bounds)
                            + om.minor_size(previous_element_bounds)
                            + min_item_spacing as f32,
                    );
                    om.set_major_start(&mut current_bounds, line_offset);
                    line_major_size = line_major_size.max(om.major_size(current_bounds));
                    line_needs_reposition =
                        om.major_size(previous_element_bounds) != om.major_size(current_bounds);
                    count_in_line += 1;
                }
            } else {
                let remaining_space = om.minor_start(previous_element_bounds) as f64
                    - (om.minor(desired_size) as f64 + min_item_spacing);
                if count_in_line >= max_items_per_line
                    || cb.should_break_line(current_index, remaining_space)
                {
                    if is_wrapping {
                        // Does not fit: wrap to the previous row. A finite available size
                        // starts from its end; otherwise the last extent positions the item.
                        let available_size_minor = om.minor(available_size);
                        let minor_start = if available_size_minor.is_finite() {
                            available_size_minor - om.minor(desired_size)
                        } else {
                            om.minor_size(self.last_extent.get()) - om.minor(desired_size)
                        };
                        om.set_minor_start(&mut current_bounds, minor_start);
                    }
                    // Else keep MinorStart at 0, as going forward.

                    om.set_major_start(
                        &mut current_bounds,
                        line_offset - om.major(desired_size) - line_spacing as f32,
                    );

                    if line_needs_reposition {
                        let mut em = self.em();
                        let previous_line_offset = om.major_start(
                            em.layout_bounds_for_data_index(current_index + count_in_line as i32 + 1),
                        );
                        // Reposition the previous line (countInLine items).
                        for i in 0..count_in_line {
                            let data_index = current_index + 1 + i as i32;
                            if data_index != anchor_index {
                                let mut bounds = em.layout_bounds_for_data_index(data_index);
                                om.set_major_start(
                                    &mut bounds,
                                    previous_line_offset - line_major_size - line_spacing as f32,
                                );
                                om.set_major_size(&mut bounds, line_major_size);
                                em.set_layout_bounds_for_data_index(data_index, bounds);
                            }
                        }
                    }

                    // Set up for the next line.
                    line_major_size = om.major_size(current_bounds);
                    line_offset = om.major_start(current_bounds);
                    line_needs_reposition = false;
                    count_in_line = 1;
                } else {
                    // Fits in this row: put it in the previous position.
                    om.set_minor_start(
                        &mut current_bounds,
                        om.minor_start(previous_element_bounds)
                            - om.minor(desired_size)
                            - min_item_spacing as f32,
                    );
                    om.set_major_start(&mut current_bounds, line_offset);
                    line_major_size = line_major_size.max(om.major_size(current_bounds));
                    line_needs_reposition =
                        om.major_size(previous_element_bounds) != om.major_size(current_bounds);
                    count_in_line += 1;
                }
            }

            self.em()
                .set_layout_bounds_for_data_index(current_index, current_bounds);

            previous_index = current_index;
            current_index += step;
        }

        let data_count = VirtualizingLayoutContext::item_count(context);

        // If we did not reach the top or bottom of the extent, one extra item was realised
        // before we knew we were outside the realization window; do not count it as inside.
        if forward {
            let last = if previous_index == data_count - 1 {
                data_count - 1
            } else {
                previous_index - 1
            };
            self.last_realized_data_index_inside_realization_window
                .set(last.max(0));
        } else {
            let first = if previous_index == 0 { 0 } else { previous_index + 1 };
            self.first_realized_data_index_inside_realization_window
                .set(first.min(data_count - 1));
        }

        self.em()
            .discard_elements_outside_window(forward, current_index);
    }

    /// `IsReflowRequired` (FlowLayoutAlgorithm.cpp:502-511): the first element is realised
    /// but not at the very beginning.
    fn is_reflow_required(&self) -> bool {
        let em = self.em();
        em.realized_element_count() > 0
            && em.data_index_from_realized_range_index(0) == 0
            && if self.scroll_orientation() == ScrollOrientation::Vertical {
                em.layout_bounds_for_realized_index(0).x != 0.0
            } else {
                em.layout_bounds_for_realized_index(0).y != 0.0
            }
    }

    /// `ShouldContinueFillingUpSpace` (FlowLayoutAlgorithm.cpp:513-545): both axes are tested so
    /// that a flow in the scrolling direction still stops at the end of the rect.
    fn should_continue_filling_up_space(
        &self,
        context: &Strong<DependencyObject>,
        index: i32,
        direction: GenerateDirection,
    ) -> bool {
        if !self.is_virtualizing_context() {
            return true;
        }
        let om = self.om();
        let realization_rect = VirtualizingLayoutContext::realization_rect(context);
        let element_bounds = self.em().layout_bounds_for_data_index(index);

        let element_major_start = om.major_start(element_bounds);
        let element_major_end = om.major_end(element_bounds);
        let rect_major_start = om.major_start(realization_rect);
        let rect_major_end = om.major_end(realization_rect);

        let element_minor_start = om.minor_start(element_bounds);
        let element_minor_end = om.minor_end(element_bounds);
        let rect_minor_start = om.minor_start(realization_rect);
        let rect_minor_end = om.minor_end(realization_rect);

        match direction {
            GenerateDirection::Forward => {
                element_major_start < rect_major_end && element_minor_start < rect_minor_end
            }
            GenerateDirection::Backward => {
                element_major_end > rect_major_start && element_minor_end > rect_minor_start
            }
        }
    }

    /// `EstimateExtent` (FlowLayoutAlgorithm.cpp:547-583).
    fn estimate_extent(
        &self,
        context: &Strong<DependencyObject>,
        available_size: SizeF,
        cb: &dyn FlowLayoutAlgorithmDelegates,
    ) -> RectF {
        let mut first_realized = None;
        let mut first_bounds = RectF::default();
        let mut last_realized = None;
        let mut last_bounds = RectF::default();
        let mut first_data_index = -1;
        let mut last_data_index = -1;

        {
            let mut em = self.em();
            if em.realized_element_count() > 0 {
                first_realized = em.get_at(0);
                first_bounds = em.layout_bounds_for_realized_index(0);
                first_data_index = em.data_index_from_realized_range_index(0);

                let last = em.realized_element_count() - 1;
                last_realized = em.get_at(last);
                last_data_index = em.data_index_from_realized_range_index(last);
                last_bounds = em.layout_bounds_for_realized_index(last);
            }
        }

        cb.get_extent(
            available_size,
            context,
            first_realized.as_ref(),
            first_data_index,
            first_bounds,
            last_realized.as_ref(),
            last_data_index,
            last_bounds,
        )
    }

    /// `RaiseLineArranged` (FlowLayoutAlgorithm.cpp:585-619).
    fn raise_line_arranged(
        &self,
        context: &Strong<DependencyObject>,
        cb: &dyn FlowLayoutAlgorithmDelegates,
    ) {
        let realization_rect = self.realization_rect();
        if realization_rect.width == 0.0 && realization_rect.height == 0.0 {
            return;
        }
        if self.em().realized_element_count() == 0 {
            return;
        }
        let om = self.om();
        let first = self.first_realized_data_index_inside_realization_window.get();
        let last = self.last_realized_data_index_inside_realization_window.get();
        debug_assert!(first != -1 && last != -1);
        let bounds: Vec<RectF> = {
            let em = self.em();
            (first..=last)
                .map(|index| em.layout_bounds_for_data_index(index))
                .collect()
        };
        let Some(first_bounds) = bounds.first() else {
            return;
        };
        let mut count_in_line = 0;
        let mut current_line_offset = om.major_start(*first_bounds);
        let mut current_line_size = om.major_size(*first_bounds);
        for (offset, current_bounds) in bounds.iter().enumerate() {
            let current_data_index = first + offset as i32;
            if om.major_start(*current_bounds) != current_line_offset {
                // Starting a new line.
                cb.on_line_arranged(
                    current_data_index - count_in_line,
                    count_in_line,
                    current_line_size as f64,
                    context,
                );
                count_in_line = 0;
                current_line_offset = om.major_start(*current_bounds);
                current_line_size = 0.0;
            }
            current_line_size = current_line_size.max(om.major_size(*current_bounds));
            count_in_line += 1;
        }
        // Raise for the last line.
        cb.on_line_arranged(
            last - count_in_line + 1,
            count_in_line,
            current_line_size as f64,
            context,
        );
    }

    /// `ArrangeVirtualizingLayout` (FlowLayoutAlgorithm.cpp:625-671): walks the realised
    /// elements one line at a time, aligns each line and arranges its elements.
    fn arrange_virtualizing_layout(
        &self,
        final_size: SizeF,
        line_alignment: LineAlignment,
        is_wrapping: bool,
    ) {
        let om = self.om();
        let bounds: Vec<RectF> = {
            let em = self.em();
            (0..em.realized_element_count())
                .map(|index| em.layout_bounds_for_realized_index(index))
                .collect()
        };
        let realized_element_count = bounds.len() as i32;
        if realized_element_count == 0 {
            return;
        }
        let mut count_in_line = 1;
        let mut previous_element_bounds = bounds[0];
        let mut current_line_offset = om.major_start(previous_element_bounds);
        let mut space_at_line_start = om.minor_start(previous_element_bounds);
        let mut current_line_size = om.major_size(previous_element_bounds);

        for (i, current_bounds) in bounds.iter().copied().enumerate().skip(1) {
            let i = i as i32;
            if om.major_start(current_bounds) != current_line_offset {
                let space_at_line_end = om.minor(final_size)
                    - om.minor_start(previous_element_bounds)
                    - om.minor_size(previous_element_bounds);
                self.perform_line_alignment(
                    i - count_in_line,
                    count_in_line,
                    space_at_line_start,
                    space_at_line_end,
                    current_line_size,
                    line_alignment,
                    is_wrapping,
                    final_size,
                );
                space_at_line_start = om.minor_start(current_bounds);
                count_in_line = 0;
                current_line_offset = om.major_start(current_bounds);
                current_line_size = 0.0;
            }
            count_in_line += 1;
            current_line_size = current_line_size.max(om.major_size(current_bounds));
            previous_element_bounds = current_bounds;
        }

        // Last line.
        if count_in_line > 0 {
            let space_at_end = om.minor(final_size)
                - om.minor_start(previous_element_bounds)
                - om.minor_size(previous_element_bounds);
            self.perform_line_alignment(
                realized_element_count - count_in_line,
                count_in_line,
                space_at_line_start,
                space_at_end,
                current_line_size,
                line_alignment,
                is_wrapping,
                final_size,
            );
        }
    }

    /// `PerformLineAlignment` (FlowLayoutAlgorithm.cpp:675-763): aligns the elements of one
    /// line and arranges them. Layout bounds are not modified, so repeated measures keep them.
    #[allow(clippy::too_many_arguments)]
    fn perform_line_alignment(
        &self,
        line_start_index: i32,
        count_in_line: i32,
        space_at_line_start: f32,
        space_at_line_end: f32,
        line_size: f32,
        line_alignment: LineAlignment,
        is_wrapping: bool,
        final_size: SizeF,
    ) {
        let om = self.om();
        let last_extent = self.last_extent.get();
        for range_index in line_start_index..line_start_index + count_in_line {
            let (mut bounds, element) = {
                let mut em = self.em();
                (
                    em.layout_bounds_for_realized_index(range_index),
                    em.get_at(range_index),
                )
            };
            om.set_major_size(&mut bounds, line_size);

            // Space at start could be negative.
            if !self.scroll_orientation_same_as_flow.get()
                && (space_at_line_start != 0.0 || space_at_line_end != 0.0)
            {
                let total_space = space_at_line_start + space_at_line_end;
                let position = (range_index - line_start_index) as f32;
                let count = count_in_line as f32;
                let minor_start = om.minor_start(bounds);
                let aligned = match line_alignment {
                    LineAlignment::Start => minor_start - space_at_line_start,
                    LineAlignment::End => minor_start + space_at_line_end,
                    LineAlignment::Center => minor_start - space_at_line_start + total_space / 2.0,
                    LineAlignment::SpaceAround => {
                        let inter_item_space =
                            if count_in_line >= 1 { total_space / (count * 2.0) } else { 0.0 };
                        minor_start - space_at_line_start
                            + inter_item_space * ((position + 1.0) * 2.0 - 1.0)
                    }
                    LineAlignment::SpaceBetween => {
                        let inter_item_space =
                            if count_in_line > 1 { total_space / (count - 1.0) } else { 0.0 };
                        minor_start - space_at_line_start + inter_item_space * position
                    }
                    LineAlignment::SpaceEvenly => {
                        let inter_item_space =
                            if count_in_line >= 1 { total_space / (count + 1.0) } else { 0.0 };
                        minor_start - space_at_line_start + inter_item_space * (position + 1.0)
                    }
                };
                om.set_minor_start(&mut bounds, aligned);
            }

            bounds.x -= last_extent.x;
            bounds.y -= last_extent.y;

            if !is_wrapping {
                let minor_size = om.minor_size(bounds).max(om.minor(final_size));
                om.set_minor_size(&mut bounds, minor_size);
            }

            if let Some(element) = element {
                UIElement::arrange(&element, bounds);
            }
        }
    }

    /// `RealizationRect` (FlowLayoutAlgorithm.cpp:769-774).
    fn realization_rect(&self) -> RectF {
        match self.ctx() {
            Some(context) if self.is_virtualizing_context() => {
                VirtualizingLayoutContext::realization_rect(&context)
            }
            _ => RectF {
                x: 0.0,
                y: 0.0,
                width: f32::INFINITY,
                height: f32::INFINITY,
            },
        }
    }

    /// `SetLayoutOrigin` (FlowLayoutAlgorithm.cpp:776-788): a non-virtualizing layout always
    /// starts at the first item, so its origin stays 0.
    fn set_layout_origin(&self, context: &Strong<DependencyObject>) {
        let extent = self.last_extent.get();
        if self.is_virtualizing_context() {
            VirtualizingLayoutContext::set_layout_origin(
                context,
                PointF {
                    x: extent.x,
                    y: extent.y,
                },
            );
        } else {
            debug_assert!(extent.x == 0.0 && extent.y == 0.0);
        }
    }

    /// `GetElementIfRealized` (FlowLayoutAlgorithm.cpp:790-799).
    pub fn get_element_if_realized(&self, data_index: i32) -> Option<Strong<DependencyObject>> {
        let mut em = self.em();
        if em.is_data_index_realized(data_index) {
            em.get_realized_element(data_index)
        } else {
            None
        }
    }

    /// `IsVirtualizingContext` (FlowLayoutAlgorithm.cpp:801-810).
    fn is_virtualizing_context(&self) -> bool {
        self.ctx().is_some_and(|context| {
            let rect = VirtualizingLayoutContext::realization_rect(&context);
            !(rect.height == f32::INFINITY || rect.width == f32::INFINITY)
        })
    }
}
