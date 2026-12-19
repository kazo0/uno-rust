//! `Microsoft.UI.Xaml.Controls.FlowLayout`: a virtualising wrapping layout of variably sized
//! items over `FlowLayoutAlgorithm` (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/FlowLayout.cpp
//!   winui@14364e6c src/controls/dev/Repeater/FlowLayout.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/FlowLayout.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.FlowLayout
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/FlowLayoutCollectionChangeTests.mux.cs
//!
//! Items keep their desired size, flow along the minor axis and break to a new line when the
//! next one does not fit. `Orientation = Horizontal` (the default) flows left to right and
//! scrolls vertically; `MinColumnSpacing`/`MinRowSpacing` separate items and lines;
//! `LineAlignment` aligns each line. Extent and anchors are estimated from the average line
//! size and items per line of the last 100 lines (`FlowLayoutState`).
//!
//! The `IFlowLayoutOverrides` overridables (`GetMeasureSize` ... `OnLineArranged`) are a
//! [`FlowLayoutOverrides`] table an app subclass puts on its vtable (chained to
//! [`FlowLayout::class_vtable`]); a `None` slot uses the base implementation, which is public
//! on [`FlowLayout`] so an override can call it.

use std::any::Any;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FLOWLAYOUT_LINEALIGNMENT, PROP_FLOWLAYOUT_MINCOLUMNSPACING, PROP_FLOWLAYOUT_MINROWSPACING,
    PROP_FLOWLAYOUT_ORIENTATION, TYPE_FLOWLAYOUT,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::{RectF, SizeF};

use crate::repeater::flow_layout_algorithm::{
    FlowLayoutAlgorithm, FlowLayoutAlgorithmDelegates, FlowLayoutAnchorInfo, LineAlignment,
};
use crate::repeater::flow_layout_state::{FlowLayoutState, FlowLayoutStateData};
use crate::repeater::items_source_view::NotifyCollectionChangedArgs;
use crate::repeater::layout::{Layout, create_layout_object};
use crate::repeater::layout_context::LayoutContext;
use crate::repeater::orientation_based_measures::{OrientationBasedMeasures, ScrollOrientation};
use crate::repeater::virtualizing_layout::{VIRTUALIZING_LAYOUT_VTABLE, VirtualizingLayoutOverrides};
use crate::repeater::virtualizing_layout_context::{
    ELEMENT_REALIZATION_FORCE_CREATE, ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE,
    VirtualizingLayoutContext,
};

/// `Orientation.Horizontal`.
const ORIENTATION_HORIZONTAL: i64 = 1;
/// `IndexBasedLayoutOrientation.TopToBottom` / `LeftToRight`.
const INDEX_BASED_TOP_TO_BOTTOM: i64 = 1;
const INDEX_BASED_LEFT_TO_RIGHT: i64 = 2;

/// `GetMeasureSize(index, availableSize)`.
pub type FlowGetMeasureSizeFn = fn(layout: &DependencyObject, index: i32, available_size: SizeF) -> SizeF;
/// `GetProvisionalArrangeSize(index, measureSize, desiredSize)`.
pub type FlowGetProvisionalArrangeSizeFn =
    fn(layout: &DependencyObject, index: i32, measure_size: SizeF, desired_size: SizeF) -> SizeF;
/// `ShouldBreakLine(index, remainingSpace)`.
pub type FlowShouldBreakLineFn = fn(layout: &DependencyObject, index: i32, remaining_space: f64) -> bool;
/// `GetAnchorForRealizationRect(availableSize, context)`.
pub type FlowGetAnchorForRealizationRectFn = fn(
    layout: &DependencyObject,
    available_size: SizeF,
    context: &Strong<DependencyObject>,
) -> FlowLayoutAnchorInfo;
/// `GetAnchorForTargetElement(targetIndex, availableSize, context)`.
pub type FlowGetAnchorForTargetElementFn = fn(
    layout: &DependencyObject,
    target_index: i32,
    available_size: SizeF,
    context: &Strong<DependencyObject>,
) -> FlowLayoutAnchorInfo;
/// `GetExtent(availableSize, context, firstRealized, firstRealizedItemIndex,
/// firstRealizedLayoutBounds, lastRealized, lastRealizedItemIndex, lastRealizedLayoutBounds)`.
pub type FlowGetExtentFn = fn(
    layout: &DependencyObject,
    available_size: SizeF,
    context: &Strong<DependencyObject>,
    first_realized: Option<&Strong<DependencyObject>>,
    first_realized_item_index: i32,
    first_realized_layout_bounds: RectF,
    last_realized: Option<&Strong<DependencyObject>>,
    last_realized_item_index: i32,
    last_realized_layout_bounds: RectF,
) -> RectF;
/// `OnElementMeasured(element, index, availableSize, measureSize, desiredSize,
/// provisionalArrangeSize, context)`.
pub type FlowOnElementMeasuredFn = fn(
    layout: &DependencyObject,
    element: &Strong<DependencyObject>,
    index: i32,
    available_size: SizeF,
    measure_size: SizeF,
    desired_size: SizeF,
    provisional_arrange_size: SizeF,
    context: &Strong<DependencyObject>,
);
/// `OnLineArranged(startIndex, countInLine, lineSize, context)`.
pub type FlowOnLineArrangedFn = fn(
    layout: &DependencyObject,
    start_index: i32,
    count_in_line: i32,
    line_size: f64,
    context: &Strong<DependencyObject>,
);

/// `IFlowLayoutOverrides`: a `None` slot inherits the base class's (finally `FlowLayout`'s).
pub struct FlowLayoutOverrides {
    pub get_measure_size: Option<FlowGetMeasureSizeFn>,
    pub get_provisional_arrange_size: Option<FlowGetProvisionalArrangeSizeFn>,
    pub should_break_line: Option<FlowShouldBreakLineFn>,
    pub get_anchor_for_realization_rect: Option<FlowGetAnchorForRealizationRectFn>,
    pub get_anchor_for_target_element: Option<FlowGetAnchorForTargetElementFn>,
    pub get_extent: Option<FlowGetExtentFn>,
    pub on_element_measured: Option<FlowOnElementMeasuredFn>,
    pub on_line_arranged: Option<FlowOnLineArrangedFn>,
}

impl FlowLayoutOverrides {
    /// A table that overrides nothing.
    pub const NONE: FlowLayoutOverrides = FlowLayoutOverrides {
        get_measure_size: None,
        get_provisional_arrange_size: None,
        should_break_line: None,
        get_anchor_for_realization_rect: None,
        get_anchor_for_target_element: None,
        get_extent: None,
        on_element_measured: None,
        on_line_arranged: None,
    };
}

static FLOW_LAYOUT_OVERRIDES: VirtualizingLayoutOverrides = VirtualizingLayoutOverrides {
    initialize_for_context_core: Some(flow_initialize_for_context),
    uninitialize_for_context_core: Some(flow_uninitialize_for_context),
    measure_override: Some(FlowLayout::measure_override),
    arrange_override: Some(FlowLayout::arrange_override),
    on_items_changed_core: Some(flow_on_items_changed),
    create_default_item_transition_provider: None,
};

pub(crate) static FLOW_LAYOUT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FLOWLAYOUT),
    base: Some(&VIRTUALIZING_LAYOUT_VTABLE),
    create: Some(create_flow_layout),
    on_property_changed: Some(flow_property_changed),
    default_value: Some(flow_default_value),
    overrides: Some(&FLOW_LAYOUT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_flow_layout(type_index: TypeIndex) -> Strong<DependencyObject> {
    let layout = create_layout_object(type_index, &FLOW_LAYOUT_VTABLE, None);
    Layout::set_index_based_layout_orientation(&layout, INDEX_BASED_LEFT_TO_RIGHT);
    layout
}

fn flow_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    (property.0 == PROP_FLOWLAYOUT_ORIENTATION).then_some(Value::Enum(ORIENTATION_HORIZONTAL))
}

/// `FlowLayout::OnPropertyChanged` (FlowLayout.cpp:388-416).
fn flow_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = VIRTUALIZING_LAYOUT_VTABLE.find_property_changed() {
        base(object, change);
    }
    match change.property.0 {
        PROP_FLOWLAYOUT_ORIENTATION => {
            let horizontal = matches!(change.new_value, Value::Enum(ORIENTATION_HORIZONTAL));
            Layout::set_index_based_layout_orientation(
                object,
                if horizontal { INDEX_BASED_LEFT_TO_RIGHT } else { INDEX_BASED_TOP_TO_BOTTOM },
            );
        }
        PROP_FLOWLAYOUT_MINCOLUMNSPACING | PROP_FLOWLAYOUT_MINROWSPACING | PROP_FLOWLAYOUT_LINEALIGNMENT => {}
        _ => return,
    }
    Layout::invalidate_measure(object);
}

/// The layout's settings for one measure or arrange.
#[derive(Clone, Copy)]
struct FlowSettings {
    om: OrientationBasedMeasures,
    min_row_spacing: f64,
    min_column_spacing: f64,
    line_alignment: i64,
}

impl FlowSettings {
    fn read(layout: &DependencyObject) -> Self {
        let f64_of = |property| match layout.get_value(PropertyIndex(property)) {
            Value::F64(value) => value,
            _ => 0.0,
        };
        // Horizontal orientation scrolls vertically, and the reverse (FlowLayout.cpp:395-398).
        let horizontal = !matches!(
            layout.get_value(PropertyIndex(PROP_FLOWLAYOUT_ORIENTATION)),
            Value::Enum(0)
        );
        FlowSettings {
            om: OrientationBasedMeasures::new(if horizontal {
                ScrollOrientation::Vertical
            } else {
                ScrollOrientation::Horizontal
            }),
            min_row_spacing: f64_of(PROP_FLOWLAYOUT_MINROWSPACING),
            min_column_spacing: f64_of(PROP_FLOWLAYOUT_MINCOLUMNSPACING),
            line_alignment: match layout.get_value(PropertyIndex(PROP_FLOWLAYOUT_LINEALIGNMENT)) {
                Value::Enum(value) => value,
                _ => 0,
            },
        }
    }

    fn vertical_scroll(&self) -> bool {
        self.om.scroll_orientation() == ScrollOrientation::Vertical
    }

    /// `LineSpacing()` (FlowLayout.h:146-149).
    fn line_spacing(&self) -> f64 {
        if self.vertical_scroll() { self.min_row_spacing } else { self.min_column_spacing }
    }

    /// `MinItemSpacing()` (FlowLayout.h:151-154).
    fn min_item_spacing(&self) -> f64 {
        if self.vertical_scroll() { self.min_column_spacing } else { self.min_row_spacing }
    }
}

/// `InitializeForContextCore` (FlowLayout.cpp:22-44).
fn flow_initialize_for_context(_layout: &DependencyObject, context: &Strong<DependencyObject>) {
    let state = match LayoutContext::layout_state(context) {
        Value::Object(state) if FlowLayoutState::data(&state).is_some() => state,
        Value::Null => FlowLayoutState::create(),
        // WinUI: "LayoutState must derive from FlowLayoutState." (E_FAIL).
        _ => return,
    };
    FlowLayoutState::initialize_for_context(&state, context);
}

/// `UninitializeForContextCore` (FlowLayout.cpp:46-50).
fn flow_uninitialize_for_context(_layout: &DependencyObject, context: &Strong<DependencyObject>) {
    if let Value::Object(state) = LayoutContext::layout_state(context)
        && FlowLayoutState::data(&state).is_some()
    {
        FlowLayoutState::uninitialize_for_context(&state, context);
    }
}

/// `OnItemsChangedCore` (FlowLayout.cpp:83-91).
fn flow_on_items_changed(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    _source: &Value,
    args: &NotifyCollectionChangedArgs,
) {
    if let Some(state) = FlowLayoutState::from_context(context) {
        state.flow_algorithm().on_items_source_changed(args);
    }
    // Always invalidate layout to keep the view accurate.
    Layout::invalidate_measure(layout);
}

fn overrides(layout: &DependencyObject) -> impl Iterator<Item = &'static FlowLayoutOverrides> {
    layout.class().overrides_chain::<FlowLayoutOverrides>()
}

/// `FlowLayout`'s `IFlowLayoutAlgorithmDelegates`: each `Algorithm_*` forwards to the
/// overridable (FlowLayout.cpp:303-384).
struct FlowDelegates<'a> {
    layout: &'a DependencyObject,
}

impl FlowLayoutAlgorithmDelegates for FlowDelegates<'_> {
    fn get_measure_size(&self, index: i32, available_size: SizeF, _context: &Strong<DependencyObject>) -> SizeF {
        let hook = overrides(self.layout)
            .find_map(|t| t.get_measure_size)
            .unwrap_or(FlowLayout::get_measure_size);
        hook(self.layout, index, available_size)
    }

    fn get_provisional_arrange_size(
        &self,
        index: i32,
        measure_size: SizeF,
        desired_size: SizeF,
        _context: &Strong<DependencyObject>,
    ) -> SizeF {
        let hook = overrides(self.layout)
            .find_map(|t| t.get_provisional_arrange_size)
            .unwrap_or(FlowLayout::get_provisional_arrange_size);
        hook(self.layout, index, measure_size, desired_size)
    }

    fn should_break_line(&self, index: i32, remaining_space: f64) -> bool {
        let hook = overrides(self.layout)
            .find_map(|t| t.should_break_line)
            .unwrap_or(FlowLayout::should_break_line);
        hook(self.layout, index, remaining_space)
    }

    fn get_anchor_for_realization_rect(
        &self,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
    ) -> FlowLayoutAnchorInfo {
        let hook = overrides(self.layout)
            .find_map(|t| t.get_anchor_for_realization_rect)
            .unwrap_or(FlowLayout::get_anchor_for_realization_rect);
        hook(self.layout, available_size, context)
    }

    fn get_anchor_for_target_element(
        &self,
        target_index: i32,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
    ) -> FlowLayoutAnchorInfo {
        let hook = overrides(self.layout)
            .find_map(|t| t.get_anchor_for_target_element)
            .unwrap_or(FlowLayout::get_anchor_for_target_element);
        hook(self.layout, target_index, available_size, context)
    }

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
    ) -> RectF {
        let hook = overrides(self.layout)
            .find_map(|t| t.get_extent)
            .unwrap_or(FlowLayout::get_extent);
        hook(
            self.layout,
            available_size,
            context,
            first_realized,
            first_realized_item_index,
            first_realized_layout_bounds,
            last_realized,
            last_realized_item_index,
            last_realized_layout_bounds,
        )
    }

    fn on_element_measured(
        &self,
        element: &Strong<DependencyObject>,
        index: i32,
        available_size: SizeF,
        measure_size: SizeF,
        desired_size: SizeF,
        provisional_arrange_size: SizeF,
        context: &Strong<DependencyObject>,
    ) {
        let hook = overrides(self.layout)
            .find_map(|t| t.on_element_measured)
            .unwrap_or(FlowLayout::on_element_measured);
        hook(
            self.layout,
            element,
            index,
            available_size,
            measure_size,
            desired_size,
            provisional_arrange_size,
            context,
        );
    }

    fn on_line_arranged(&self, start_index: i32, count_in_line: i32, line_size: f64, context: &Strong<DependencyObject>) {
        let hook = overrides(self.layout)
            .find_map(|t| t.on_line_arranged)
            .unwrap_or(FlowLayout::on_line_arranged);
        hook(self.layout, start_index, count_in_line, line_size, context);
    }
}

/// `GetAverageLineInfo` (FlowLayout.cpp:420-446): returns the average line size and the
/// average items per line; measures item 0 once when no line was measured yet.
fn average_line_info(
    layout: &DependencyObject,
    available_size: SizeF,
    context: &Strong<DependencyObject>,
    state: &FlowLayoutStateData,
    om: OrientationBasedMeasures,
) -> (f64, f64) {
    debug_assert!(VirtualizingLayoutContext::item_count(context) > 0);
    if state.total_lines_measured() == 0
        && let Some(tmp_element) = VirtualizingLayoutContext::get_or_create_element_at_with_options(
            context,
            0,
            ELEMENT_REALIZATION_FORCE_CREATE | ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE,
        )
    {
        let desired_size = FlowLayoutAlgorithm::measure_element(
            &tmp_element,
            0,
            available_size,
            context,
            &FlowDelegates { layout },
        );
        VirtualizingLayoutContext::recycle_element(context, &tmp_element);

        let estimated_count_in_line =
            ((om.minor(available_size) / om.minor(desired_size)) as i32).max(1);
        state.on_line_arranged(0, estimated_count_in_line, om.major(desired_size) as f64, context);
        state.set_special_element_desired_size(desired_size);
    }

    let lines = state.total_lines_measured();
    if lines <= 0 {
        // Default to 1 item per line with 0 size.
        return (0.0, 1.0);
    }
    let avg_count_in_line = (state.total_items_per_line() / lines as f64).max(1.0);
    let avg_line_size = (state.total_line_size() / lines as f64).round();
    (avg_line_size, avg_count_in_line)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.FlowLayout`.
pub struct FlowLayout;

impl FlowLayout {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FLOW_LAYOUT_VTABLE
    }

    /// Creates a `FlowLayout` (horizontal flow, no spacing, lines aligned at the start).
    pub fn create() -> Strong<DependencyObject> {
        create_flow_layout(TypeIndex(TYPE_FLOWLAYOUT))
    }

    /// An app subclass instance: `vtable` chains to [`Self::class_vtable`] and may carry a
    /// [`FlowLayoutOverrides`] table; `ctx` is read back with `Layout::ctx`.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        let layout = create_layout_object(type_index, vtable, ctx);
        Layout::set_index_based_layout_orientation(&layout, INDEX_BASED_LEFT_TO_RIGHT);
        layout
    }

    /// `MeasureOverride(context, availableSize)` (FlowLayout.cpp:52-67).
    pub fn measure_override(
        layout: &DependencyObject,
        context: &Strong<DependencyObject>,
        available_size: SizeF,
    ) -> SizeF {
        let Some(state) = FlowLayoutState::from_context(context) else {
            return SizeF::default();
        };
        let settings = FlowSettings::read(layout);
        state.flow_algorithm().measure(
            available_size,
            context,
            true,
            settings.min_item_spacing(),
            settings.line_spacing(),
            u32::MAX,
            settings.om.scroll_orientation(),
            true,
            &FlowDelegates { layout },
        )
    }

    /// `ArrangeOverride(context, finalSize)` (FlowLayout.cpp:69-80).
    pub fn arrange_override(
        layout: &DependencyObject,
        context: &Strong<DependencyObject>,
        final_size: SizeF,
    ) -> SizeF {
        let Some(state) = FlowLayoutState::from_context(context) else {
            return SizeF::default();
        };
        let settings = FlowSettings::read(layout);
        state.flow_algorithm().arrange(
            final_size,
            context,
            true,
            LineAlignment::from_enum(settings.line_alignment),
        )
    }

    /// `GetMeasureSize` (FlowLayout.cpp:97-102): the available size.
    pub fn get_measure_size(_layout: &DependencyObject, _index: i32, available_size: SizeF) -> SizeF {
        available_size
    }

    /// `GetProvisionalArrangeSize` (FlowLayout.cpp:104-110): the desired size.
    pub fn get_provisional_arrange_size(
        _layout: &DependencyObject,
        _index: i32,
        _measure_size: SizeF,
        desired_size: SizeF,
    ) -> SizeF {
        desired_size
    }

    /// `ShouldBreakLine` (FlowLayout.cpp:112-117).
    pub fn should_break_line(_layout: &DependencyObject, _index: i32, remaining_space: f64) -> bool {
        remaining_space < 0.0
    }

    /// `GetAnchorForRealizationRect` (FlowLayout.cpp:119-155).
    pub fn get_anchor_for_realization_rect(
        layout: &DependencyObject,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
    ) -> FlowLayoutAnchorInfo {
        let mut anchor_index = -1;
        let mut offset = f64::NAN;

        let items_count = VirtualizingLayoutContext::item_count(context);
        if items_count > 0
            && let Some(state) = FlowLayoutState::from_context(context)
        {
            let settings = FlowSettings::read(layout);
            let om = settings.om;
            let realization_rect = VirtualizingLayoutContext::realization_rect(context);
            let last_extent = state.flow_algorithm().last_extent();

            let (line_size, average_items_per_line) =
                average_line_info(layout, available_size, context, &state, om);
            let average_line_size = line_size + settings.line_spacing();

            let extent_major_size = if om.major_size(last_extent) == 0.0 {
                (items_count as f64 / average_items_per_line) * average_line_size
            } else {
                om.major_size(last_extent) as f64
            };
            let extent = om.minor_major_rect(
                om.minor_start(last_extent),
                om.major_start(last_extent),
                om.minor(available_size),
                extent_major_size as f32,
            );
            // `DoesRealizationWindowOverlapExtent` (FlowLayout.h:141-144).
            let overlaps = om.major_end(realization_rect) >= om.major_start(extent)
                && om.major_start(realization_rect) <= om.major_end(extent);
            if om.major_size(realization_rect) > 0.0 && overlaps {
                let realization_window_start_within_extent =
                    om.major_start(realization_rect) as f64 - om.major_start(last_extent) as f64;
                let line_index = ((realization_window_start_within_extent / average_line_size) as i32).max(0);
                anchor_index = (line_index as f64 * average_items_per_line) as i32;
                // Clamp it to be within the valid range.
                anchor_index = anchor_index.min(items_count - 1).max(0);
                offset = line_index as f64 * average_line_size + om.major_start(last_extent) as f64;
            }
        }

        FlowLayoutAnchorInfo { index: anchor_index, offset }
    }

    /// `GetAnchorForTargetElement` (FlowLayout.cpp:157-178).
    pub fn get_anchor_for_target_element(
        layout: &DependencyObject,
        target_index: i32,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
    ) -> FlowLayoutAnchorInfo {
        let mut offset = f64::NAN;
        let mut index = -1;
        let items_count = VirtualizingLayoutContext::item_count(context);

        if target_index >= 0
            && target_index < items_count
            && let Some(state) = FlowLayoutState::from_context(context)
        {
            index = target_index;
            let settings = FlowSettings::read(layout);
            let (line_size, average_items_per_line) =
                average_line_info(layout, available_size, context, &state, settings.om);
            let average_line_size = line_size + settings.line_spacing();
            let line_index = (target_index as f64 / average_items_per_line) as i32;
            offset = line_index as f64 * average_line_size
                + settings.om.major_start(state.flow_algorithm().last_extent()) as f64;
        }

        FlowLayoutAnchorInfo { index, offset }
    }

    /// `GetExtent` (FlowLayout.cpp:180-268).
    #[allow(clippy::too_many_arguments)]
    pub fn get_extent(
        layout: &DependencyObject,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
        first_realized: Option<&Strong<DependencyObject>>,
        first_realized_item_index: i32,
        first_realized_layout_bounds: RectF,
        _last_realized: Option<&Strong<DependencyObject>>,
        last_realized_item_index: i32,
        last_realized_layout_bounds: RectF,
    ) -> RectF {
        let mut extent = RectF::default();
        let items_count = VirtualizingLayoutContext::item_count(context);
        if items_count <= 0 {
            debug_assert_eq!(first_realized_item_index, -1);
            debug_assert_eq!(last_realized_item_index, -1);
            return extent;
        }
        let Some(state) = FlowLayoutState::from_context(context) else {
            return extent;
        };
        let settings = FlowSettings::read(layout);
        let om = settings.om;
        let available_size_minor = om.minor(available_size);
        let (line_size, average_items_per_line) =
            average_line_info(layout, available_size, context, &state, om);
        let average_line_size = line_size + settings.line_spacing();

        if first_realized.is_some() {
            let lines_before_first = (first_realized_item_index as f64 / average_items_per_line) as i32;
            let extent_major_start =
                om.major_start(first_realized_layout_bounds) as f64 - lines_before_first as f64 * average_line_size;
            om.set_major_start(&mut extent, extent_major_start as f32);
            let remaining_items = items_count - last_realized_item_index - 1;
            let remaining_lines_after_last = (remaining_items as f64 / average_items_per_line) as i32;
            let extent_major_size = om.major_end(last_realized_layout_bounds) as f64
                - om.major_start(extent) as f64
                + remaining_lines_after_last as f64 * average_line_size;
            om.set_major_size(&mut extent, extent_major_size as f32);

            // With an infinite available size every item was realised in one line, so the
            // minor extent is the end of the last realised element.
            let minor_size = if available_size_minor.is_finite() {
                available_size_minor
            } else {
                om.minor_end(last_realized_layout_bounds).max(0.0)
            };
            om.set_minor_size(&mut extent, minor_size);
        } else {
            // Nothing realised: an educated guess.
            let line_spacing = settings.line_spacing();
            let min_item_spacing = settings.min_item_spacing();
            let num_lines = (items_count as f64 / average_items_per_line).ceil() as i32;
            extent = if available_size_minor.is_finite() {
                om.minor_major_rect(
                    0.0,
                    0.0,
                    available_size_minor,
                    ((num_lines as f64 * average_line_size - line_spacing) as f32).max(0.0),
                )
            } else {
                om.minor_major_rect(
                    0.0,
                    0.0,
                    (((om.minor(state.special_element_desired_size()) as f64 + min_item_spacing)
                        * items_count as f64
                        - min_item_spacing) as f32)
                        .max(0.0),
                    ((average_line_size - line_spacing) as f32).max(0.0),
                )
            };
        }
        extent
    }

    /// `OnElementMeasured` (FlowLayout.cpp:270-279): nothing to do.
    #[allow(clippy::too_many_arguments)]
    pub fn on_element_measured(
        _layout: &DependencyObject,
        _element: &Strong<DependencyObject>,
        _index: i32,
        _available_size: SizeF,
        _measure_size: SizeF,
        _desired_size: SizeF,
        _provisional_arrange_size: SizeF,
        _context: &Strong<DependencyObject>,
    ) {
    }

    /// `OnLineArranged` (FlowLayout.cpp:281-297): records the line in the state's estimates.
    pub fn on_line_arranged(
        _layout: &DependencyObject,
        start_index: i32,
        count_in_line: i32,
        line_size: f64,
        context: &Strong<DependencyObject>,
    ) {
        if let Some(state) = FlowLayoutState::from_context(context) {
            state.on_line_arranged(start_index, count_in_line, line_size, context);
        }
    }

    /// Sets `Orientation` (`Vertical` = 0, `Horizontal` = 1).
    pub fn set_orientation(layout: &DependencyObject, orientation: i64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_FLOWLAYOUT_ORIENTATION), Value::Enum(orientation))
    }

    /// Sets `MinRowSpacing`.
    pub fn set_min_row_spacing(layout: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_FLOWLAYOUT_MINROWSPACING), Value::F64(value))
    }

    /// Sets `MinColumnSpacing`.
    pub fn set_min_column_spacing(layout: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_FLOWLAYOUT_MINCOLUMNSPACING), Value::F64(value))
    }

    /// Sets `LineAlignment` (`Start` = 0 .. `SpaceEvenly` = 5).
    pub fn set_line_alignment(layout: &DependencyObject, value: i64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_FLOWLAYOUT_LINEALIGNMENT), Value::Enum(value))
    }
}
