//! `Microsoft.UI.Xaml.Controls.StackLayout`: a virtualising single-line layout over
//! `FlowLayoutAlgorithm` (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/StackLayout.cpp
//!   winui@14364e6c src/controls/dev/Repeater/StackLayout.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/StackLayout.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.StackLayout
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/FlowLayoutTests.mux.cs
//!
//! Every item gets its own line (`Algorithm_ShouldBreakLine` is always true), measured with the
//! full available size. Extent and anchor estimates use the average major size of the last 100
//! measured items (`StackLayoutState`), with `Spacing` between items. `Orientation` is the
//! scrolling orientation and sets `IndexBasedLayoutOrientation` (TopToBottom or LeftToRight).
//! `IsVirtualizationEnabled = false` generates every item.
//!
//! The layout keeps no per-repeater state: `Orientation`/`Spacing`/`IsVirtualizationEnabled`
//! are read from the dependency properties, and everything else lives in the context's
//! `StackLayoutState`. A `LayoutState` that is not a `StackLayoutState` makes WinUI throw
//! `E_FAIL` at `InitializeForContextCore`; the port leaves the layout uninitialised for that
//! context, so its measure and arrange return 0x0, as WinUI's do with no state.
//!
//! App subclasses chain their vtable to [`StackLayout::class_vtable`] and may call the base
//! overrides through [`StackLayout::measure_override`] and [`StackLayout::arrange_override`].

use std::any::Any;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_STACKLAYOUT_ISVIRTUALIZATIONENABLED, PROP_STACKLAYOUT_ORIENTATION,
    PROP_STACKLAYOUT_SPACING, TYPE_STACKLAYOUT,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::{RectF, SizeF};

use crate::repeater::flow_layout_algorithm::{
    FlowLayoutAlgorithm, FlowLayoutAlgorithmDelegates, FlowLayoutAnchorInfo, LineAlignment,
};
use crate::repeater::items_source_view::NotifyCollectionChangedArgs;
use crate::repeater::layout::{Layout, create_layout_object};
use crate::repeater::layout_context::LayoutContext;
use crate::repeater::orientation_based_measures::{OrientationBasedMeasures, ScrollOrientation};
use crate::repeater::stack_layout_state::{StackLayoutState, StackLayoutStateData};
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

static STACK_LAYOUT_OVERRIDES: VirtualizingLayoutOverrides = VirtualizingLayoutOverrides {
    initialize_for_context_core: Some(stack_initialize_for_context),
    uninitialize_for_context_core: Some(stack_uninitialize_for_context),
    measure_override: Some(StackLayout::measure_override),
    arrange_override: Some(StackLayout::arrange_override),
    on_items_changed_core: Some(stack_on_items_changed),
    create_default_item_transition_provider: None,
};

pub(crate) static STACK_LAYOUT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_STACKLAYOUT),
    base: Some(&VIRTUALIZING_LAYOUT_VTABLE),
    create: Some(create_stack_layout),
    on_property_changed: Some(stack_layout_property_changed),
    default_value: Some(stack_layout_default_value),
    overrides: Some(&STACK_LAYOUT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_stack_layout(type_index: TypeIndex) -> Strong<DependencyObject> {
    let layout = create_layout_object(type_index, &STACK_LAYOUT_VTABLE, None);
    Layout::set_index_based_layout_orientation(&layout, INDEX_BASED_TOP_TO_BOTTOM);
    layout
}

fn stack_layout_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_STACKLAYOUT_ISVIRTUALIZATIONENABLED => Some(Value::Bool(true)),
        _ => None,
    }
}

/// `StackLayout::OnPropertyChanged` (StackLayout.cpp:330-350).
fn stack_layout_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = VIRTUALIZING_LAYOUT_VTABLE.find_property_changed() {
        base(object, change);
    }
    match change.property.0 {
        PROP_STACKLAYOUT_ORIENTATION => {
            let horizontal = matches!(change.new_value, Value::Enum(ORIENTATION_HORIZONTAL));
            Layout::set_index_based_layout_orientation(
                object,
                if horizontal { INDEX_BASED_LEFT_TO_RIGHT } else { INDEX_BASED_TOP_TO_BOTTOM },
            );
            Layout::invalidate_measure(object);
        }
        PROP_STACKLAYOUT_SPACING | PROP_STACKLAYOUT_ISVIRTUALIZATIONENABLED => {
            Layout::invalidate_measure(object);
        }
        _ => {}
    }
}

/// The scrolling orientation (`Orientation`: Vertical -> Vertical, Horizontal -> Horizontal).
fn scroll_orientation(layout: &DependencyObject) -> ScrollOrientation {
    match layout.get_value(PropertyIndex(PROP_STACKLAYOUT_ORIENTATION)) {
        Value::Enum(ORIENTATION_HORIZONTAL) => ScrollOrientation::Horizontal,
        _ => ScrollOrientation::Vertical,
    }
}

fn item_spacing(layout: &DependencyObject) -> f64 {
    match layout.get_value(PropertyIndex(PROP_STACKLAYOUT_SPACING)) {
        Value::F64(spacing) => spacing,
        _ => 0.0,
    }
}

fn is_virtualization_enabled(layout: &DependencyObject) -> bool {
    !matches!(
        layout.get_value(PropertyIndex(PROP_STACKLAYOUT_ISVIRTUALIZATIONENABLED)),
        Value::Bool(false)
    )
}

/// `InitializeForContextCore` (StackLayout.cpp:28-50).
fn stack_initialize_for_context(_layout: &DependencyObject, context: &Strong<DependencyObject>) {
    let state = match LayoutContext::layout_state(context) {
        Value::Object(state) if StackLayoutState::data(&state).is_some() => state,
        // A custom deriving layout could be stateful; the base state is created here.
        Value::Null => StackLayoutState::create(),
        // WinUI: "LayoutState must derive from StackLayoutState." (E_FAIL).
        _ => return,
    };
    StackLayoutState::initialize_for_context(&state, context);
}

/// `UninitializeForContextCore` (StackLayout.cpp:52-58).
fn stack_uninitialize_for_context(_layout: &DependencyObject, context: &Strong<DependencyObject>) {
    if let Value::Object(state) = LayoutContext::layout_state(context)
        && StackLayoutState::data(&state).is_some()
    {
        StackLayoutState::uninitialize_for_context(&state, context);
    }
}

/// `OnItemsChangedCore` (StackLayout.cpp:103-116).
fn stack_on_items_changed(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    _source: &Value,
    args: &NotifyCollectionChangedArgs,
) {
    if let Some(state) = StackLayoutState::from_context(context) {
        state.flow_algorithm().on_items_source_changed(args);
    }
    // Always invalidate layout to keep the view accurate.
    Layout::invalidate_measure(layout);
}

/// The `IFlowLayoutAlgorithmDelegates` of a `StackLayout` for one measure or arrange.
struct StackDelegates<'a> {
    state: &'a StackLayoutStateData,
    om: OrientationBasedMeasures,
    item_spacing: f64,
}

impl<'a> StackDelegates<'a> {
    fn new(layout: &DependencyObject, state: &'a StackLayoutStateData) -> Self {
        StackDelegates {
            state,
            om: OrientationBasedMeasures::new(scroll_orientation(layout)),
            item_spacing: item_spacing(layout),
        }
    }

    /// `GetAverageElementSize` (StackLayout.cpp:354-375): measures item 0 once when nothing
    /// was measured yet.
    fn average_element_size(&self, available_size: SizeF, context: &Strong<DependencyObject>) -> f64 {
        if VirtualizingLayoutContext::item_count(context) <= 0 {
            return 0.0;
        }
        if self.state.total_elements_measured() == 0
            && let Some(tmp_element) = VirtualizingLayoutContext::get_or_create_element_at_with_options(
                context,
                0,
                ELEMENT_REALIZATION_FORCE_CREATE | ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE,
            )
        {
            FlowLayoutAlgorithm::measure_element(&tmp_element, 0, available_size, context, self);
            VirtualizingLayoutContext::recycle_element(context, &tmp_element);
        }
        let measured = self.state.total_elements_measured();
        if measured <= 0 {
            return 0.0;
        }
        (self.state.total_element_size() / measured as f64).round()
    }
}

impl FlowLayoutAlgorithmDelegates for StackDelegates<'_> {
    /// `Algorithm_GetMeasureSize` (StackLayout.cpp:241-244).
    fn get_measure_size(&self, _index: i32, available_size: SizeF, _context: &Strong<DependencyObject>) -> SizeF {
        available_size
    }

    /// `Algorithm_GetProvisionalArrangeSize` (StackLayout.cpp:246-254).
    fn get_provisional_arrange_size(
        &self,
        _index: i32,
        measure_size: SizeF,
        desired_size: SizeF,
        _context: &Strong<DependencyObject>,
    ) -> SizeF {
        let om = self.om;
        let measure_size_minor = om.minor(measure_size);
        let minor = if measure_size_minor.is_finite() {
            measure_size_minor.max(om.minor(desired_size))
        } else {
            om.minor(desired_size)
        };
        om.minor_major_size(minor, om.major(desired_size))
    }

    /// `Algorithm_ShouldBreakLine` (StackLayout.cpp:256-259).
    fn should_break_line(&self, _index: i32, _remaining_space: f64) -> bool {
        true
    }

    /// `GetAnchorForRealizationRect` (StackLayout.cpp:122-156).
    fn get_anchor_for_realization_rect(
        &self,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
    ) -> FlowLayoutAnchorInfo {
        let om = self.om;
        let mut anchor_index = -1;
        let mut offset = f64::NAN;

        let items_count = VirtualizingLayoutContext::item_count(context);
        if items_count > 0 {
            let realization_rect = VirtualizingLayoutContext::realization_rect(context);
            let last_extent = self.state.flow_algorithm().last_extent();

            let average_element_size =
                self.average_element_size(available_size, context) + self.item_spacing;
            let realization_window_offset_in_extent =
                om.major_start(realization_rect) as f64 - om.major_start(last_extent) as f64;
            let major_size = if om.major_size(last_extent) == 0.0 {
                (average_element_size * items_count as f64 - self.item_spacing).max(0.0)
            } else {
                om.major_size(last_extent) as f64
            };
            // A MajorSize of 0 covers a nested repeater outside the realization rect that is
            // still measured: keeping one element realised also helps XYFocus.
            if om.major_size(realization_rect) >= 0.0
                && realization_window_offset_in_extent + om.major_size(realization_rect) as f64 >= 0.0
                && realization_window_offset_in_extent <= major_size
            {
                anchor_index = (realization_window_offset_in_extent / average_element_size) as i32;
                offset = anchor_index as f64 * average_element_size + om.major_start(last_extent) as f64;
                anchor_index = anchor_index.min(items_count - 1).max(0);
            }
        }

        FlowLayoutAnchorInfo { index: anchor_index, offset }
    }

    /// `Algorithm_GetAnchorForTargetElement` (StackLayout.cpp:268-286).
    fn get_anchor_for_target_element(
        &self,
        target_index: i32,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
    ) -> FlowLayoutAnchorInfo {
        let mut offset = f64::NAN;
        let mut index = -1;
        let items_count = VirtualizingLayoutContext::item_count(context);
        if target_index >= 0 && target_index < items_count {
            index = target_index;
            let average_element_size =
                self.average_element_size(available_size, context) + self.item_spacing;
            offset = index as f64 * average_element_size
                + self.om.major_start(self.state.flow_algorithm().last_extent()) as f64;
        }
        FlowLayoutAnchorInfo { index, offset }
    }

    /// `GetExtent` (StackLayout.cpp:158-213).
    fn get_extent(
        &self,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
        first_realized: Option<&Strong<DependencyObject>>,
        first_realized_item_index: i32,
        first_realized_layout_bounds: RectF,
        _last_realized: Option<&Strong<DependencyObject>>,
        last_realized_item_index: i32,
        last_realized_layout_bounds: RectF,
    ) -> RectF {
        let om = self.om;
        let mut extent = RectF::default();
        let items_count = VirtualizingLayoutContext::item_count(context);
        let average_element_size = self.average_element_size(available_size, context) + self.item_spacing;

        om.set_minor_size(&mut extent, self.state.max_arrange_bounds() as f32);
        om.set_major_size(
            &mut extent,
            ((items_count as f64 * average_element_size - self.item_spacing) as f32).max(0.0),
        );
        if items_count > 0 {
            if first_realized.is_some() {
                om.set_major_start(
                    &mut extent,
                    (om.major_start(first_realized_layout_bounds) as f64
                        - first_realized_item_index as f64 * average_element_size) as f32,
                );
                let remaining_items = items_count - last_realized_item_index - 1;
                let major_size = om.major_end(last_realized_layout_bounds) - om.major_start(extent)
                    + (remaining_items as f64 * average_element_size) as f32;
                om.set_major_size(&mut extent, major_size);
            }
        } else {
            debug_assert_eq!(first_realized_item_index, -1);
            debug_assert_eq!(last_realized_item_index, -1);
        }
        extent
    }

    /// `OnElementMeasured` (StackLayout.cpp:215-235).
    fn on_element_measured(
        &self,
        _element: &Strong<DependencyObject>,
        index: i32,
        _available_size: SizeF,
        _measure_size: SizeF,
        _desired_size: SizeF,
        provisional_arrange_size: SizeF,
        _context: &Strong<DependencyObject>,
    ) {
        self.state.on_element_measured(
            index,
            self.om.major(provisional_arrange_size) as f64,
            self.om.minor(provisional_arrange_size) as f64,
        );
    }

    /// `Algorithm_OnLineArranged` (StackLayout.h:89-93): nothing to do.
    fn on_line_arranged(&self, _start: i32, _count: i32, _line_size: f64, _context: &Strong<DependencyObject>) {}
}

/// Entry points for `Microsoft.UI.Xaml.Controls.StackLayout`.
pub struct StackLayout;

impl StackLayout {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &STACK_LAYOUT_VTABLE
    }

    /// Creates a `StackLayout` (vertical, no spacing, virtualising).
    pub fn create() -> Strong<DependencyObject> {
        create_stack_layout(TypeIndex(TYPE_STACKLAYOUT))
    }

    /// An app subclass instance: `vtable` chains to [`Self::class_vtable`]; `ctx` is read back
    /// with `Layout::ctx`.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        let layout = create_layout_object(type_index, vtable, ctx);
        Layout::set_index_based_layout_orientation(&layout, INDEX_BASED_TOP_TO_BOTTOM);
        layout
    }

    /// Whether `object` is a `StackLayout` (or derived).
    pub fn is_stack_layout(object: &DependencyObject) -> bool {
        uno_meta::metadata_api::is_assignable_from(TypeIndex(TYPE_STACKLAYOUT), object.type_index())
    }

    /// `MeasureOverride(context, availableSize)` (StackLayout.cpp:60-82).
    pub fn measure_override(
        layout: &DependencyObject,
        context: &Strong<DependencyObject>,
        available_size: SizeF,
    ) -> SizeF {
        let Some(state) = StackLayoutState::from_context(context) else {
            return SizeF::default();
        };
        state.on_measure_start();
        let delegates = StackDelegates::new(layout, &state);
        state.flow_algorithm().measure(
            available_size,
            context,
            false,
            0.0,
            delegates.item_spacing,
            u32::MAX,
            delegates.om.scroll_orientation(),
            is_virtualization_enabled(layout),
            &delegates,
        )
    }

    /// `ArrangeOverride(context, finalSize)` (StackLayout.cpp:84-101).
    pub fn arrange_override(
        _layout: &DependencyObject,
        context: &Strong<DependencyObject>,
        final_size: SizeF,
    ) -> SizeF {
        let Some(state) = StackLayoutState::from_context(context) else {
            return SizeF::default();
        };
        state
            .flow_algorithm()
            .arrange(final_size, context, false, LineAlignment::Start)
    }

    /// `Orientation`.
    pub fn orientation(layout: &DependencyObject) -> i64 {
        match layout.get_value(PropertyIndex(PROP_STACKLAYOUT_ORIENTATION)) {
            Value::Enum(value) => value,
            _ => 0,
        }
    }

    /// Sets `Orientation` (`Vertical` = 0, `Horizontal` = 1).
    pub fn set_orientation(layout: &DependencyObject, orientation: i64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_STACKLAYOUT_ORIENTATION), Value::Enum(orientation))
    }

    /// `Spacing`.
    pub fn spacing(layout: &DependencyObject) -> f64 {
        item_spacing(layout)
    }

    /// Sets `Spacing`.
    pub fn set_spacing(layout: &DependencyObject, spacing: f64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_STACKLAYOUT_SPACING), Value::F64(spacing))
    }

    /// `IsVirtualizationEnabled`.
    pub fn is_virtualization_enabled(layout: &DependencyObject) -> bool {
        is_virtualization_enabled(layout)
    }

    /// Sets `IsVirtualizationEnabled`.
    pub fn set_is_virtualization_enabled(layout: &DependencyObject, enabled: bool) -> Result<(), PropertyError> {
        layout.set_value(
            PropertyIndex(PROP_STACKLAYOUT_ISVIRTUALIZATIONENABLED),
            Value::Bool(enabled),
        )
    }
}
