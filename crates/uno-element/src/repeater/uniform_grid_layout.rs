//! `Microsoft.UI.Xaml.Controls.UniformGridLayout`: a virtualising wrapping layout of equally
//! sized items over `FlowLayoutAlgorithm` (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/UniformGridLayout.cpp
//!   winui@14364e6c src/controls/dev/Repeater/UniformGridLayout.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/UniformGridLayout/UniformGridLayout.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.UniformGridLayout
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/UniformGridLayout/Given_UniformGridLayout.cs
//!
//! Items flow along the minor axis and wrap into lines; every item has the effective size of
//! `UniformGridLayoutState` (item 0's size or `MinItemWidth`/`MinItemHeight`, stretched by
//! `ItemsStretch`). `Orientation = Horizontal` (the default) flows left to right and scrolls
//! vertically; `MinColumnSpacing`/`MinRowSpacing` separate items and lines;
//! `MaximumRowsOrColumns` caps the items per line; `ItemsJustification` aligns each line.
//!
//! `m_minItemWidth`/`m_minItemHeight` start as NaN and only take the property value once the
//! property changes (UniformGridLayout.h:110-111), so an untouched `MinItemWidth` means "size
//! from item 0" although the property reads 0. The two fields live in the layout's built-in
//! fields slot; every other setting is read from its dependency property.

use std::any::Any;
use std::cell::Cell;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_UNIFORMGRIDLAYOUT_ITEMSJUSTIFICATION, PROP_UNIFORMGRIDLAYOUT_ITEMSSTRETCH,
    PROP_UNIFORMGRIDLAYOUT_MAXIMUMROWSORCOLUMNS, PROP_UNIFORMGRIDLAYOUT_MINCOLUMNSPACING,
    PROP_UNIFORMGRIDLAYOUT_MINITEMHEIGHT, PROP_UNIFORMGRIDLAYOUT_MINITEMWIDTH,
    PROP_UNIFORMGRIDLAYOUT_MINROWSPACING, PROP_UNIFORMGRIDLAYOUT_ORIENTATION,
    TYPE_UNIFORMGRIDLAYOUT,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::{RectF, SizeF};

use crate::repeater::flow_layout_algorithm::{
    FlowLayoutAlgorithmDelegates, FlowLayoutAnchorInfo, LineAlignment,
};
use crate::repeater::items_source_view::NotifyCollectionChangedArgs;
use crate::repeater::layout::{Layout, create_layout_object_with_fields, layout_fields};
use crate::repeater::layout_context::LayoutContext;
use crate::repeater::orientation_based_measures::{OrientationBasedMeasures, ScrollOrientation};
use crate::repeater::uniform_grid_layout_state::{
    GridSizing, ITEMS_STRETCH_FILL, UniformGridLayoutState, UniformGridLayoutStateData,
};
use crate::repeater::virtualizing_layout::{VIRTUALIZING_LAYOUT_VTABLE, VirtualizingLayoutOverrides};
use crate::repeater::virtualizing_layout_context::VirtualizingLayoutContext;

/// `Orientation.Horizontal`.
const ORIENTATION_HORIZONTAL: i64 = 1;
/// `IndexBasedLayoutOrientation.TopToBottom` / `LeftToRight`.
const INDEX_BASED_TOP_TO_BOTTOM: i64 = 1;
const INDEX_BASED_LEFT_TO_RIGHT: i64 = 2;

/// `m_minItemWidth` / `m_minItemHeight` (UniformGridLayout.h:110-111).
struct GridFields {
    min_item_width: Cell<f64>,
    min_item_height: Cell<f64>,
}

fn new_fields() -> Rc<dyn Any> {
    Rc::new(GridFields {
        min_item_width: Cell::new(f64::NAN),
        min_item_height: Cell::new(f64::NAN),
    })
}

static UNIFORM_GRID_LAYOUT_OVERRIDES: VirtualizingLayoutOverrides = VirtualizingLayoutOverrides {
    initialize_for_context_core: Some(grid_initialize_for_context),
    uninitialize_for_context_core: Some(grid_uninitialize_for_context),
    measure_override: Some(UniformGridLayout::measure_override),
    arrange_override: Some(UniformGridLayout::arrange_override),
    on_items_changed_core: Some(grid_on_items_changed),
    create_default_item_transition_provider: None,
};

pub(crate) static UNIFORM_GRID_LAYOUT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UNIFORMGRIDLAYOUT),
    base: Some(&VIRTUALIZING_LAYOUT_VTABLE),
    create: Some(create_uniform_grid_layout),
    on_property_changed: Some(grid_property_changed),
    default_value: Some(grid_default_value),
    overrides: Some(&UNIFORM_GRID_LAYOUT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_uniform_grid_layout(type_index: TypeIndex) -> Strong<DependencyObject> {
    let layout = create_layout_object_with_fields(type_index, &UNIFORM_GRID_LAYOUT_VTABLE, None, new_fields());
    Layout::set_index_based_layout_orientation(&layout, INDEX_BASED_LEFT_TO_RIGHT);
    layout
}

fn grid_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_UNIFORMGRIDLAYOUT_ORIENTATION => Some(Value::Enum(ORIENTATION_HORIZONTAL)),
        PROP_UNIFORMGRIDLAYOUT_MAXIMUMROWSORCOLUMNS => Some(Value::I32(-1)),
        _ => None,
    }
}

/// `UniformGridLayout::OnPropertyChanged` (UniformGridLayout.cpp:249-293).
fn grid_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = VIRTUALIZING_LAYOUT_VTABLE.find_property_changed() {
        base(object, change);
    }
    let fields = layout_fields::<GridFields>(object);
    match change.property.0 {
        PROP_UNIFORMGRIDLAYOUT_ORIENTATION => {
            let horizontal = matches!(change.new_value, Value::Enum(ORIENTATION_HORIZONTAL));
            Layout::set_index_based_layout_orientation(
                object,
                if horizontal { INDEX_BASED_LEFT_TO_RIGHT } else { INDEX_BASED_TOP_TO_BOTTOM },
            );
        }
        PROP_UNIFORMGRIDLAYOUT_MINITEMWIDTH => {
            if let (Some(fields), Value::F64(value)) = (&fields, &change.new_value) {
                fields.min_item_width.set(*value);
            }
        }
        PROP_UNIFORMGRIDLAYOUT_MINITEMHEIGHT => {
            if let (Some(fields), Value::F64(value)) = (&fields, &change.new_value) {
                fields.min_item_height.set(*value);
            }
        }
        PROP_UNIFORMGRIDLAYOUT_MINCOLUMNSPACING
        | PROP_UNIFORMGRIDLAYOUT_MINROWSPACING
        | PROP_UNIFORMGRIDLAYOUT_ITEMSJUSTIFICATION
        | PROP_UNIFORMGRIDLAYOUT_ITEMSSTRETCH
        | PROP_UNIFORMGRIDLAYOUT_MAXIMUMROWSORCOLUMNS => {}
        _ => return,
    }
    Layout::invalidate_measure(object);
}

fn f64_property(layout: &DependencyObject, property: u32) -> f64 {
    match layout.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn enum_property(layout: &DependencyObject, property: u32, default: i64) -> i64 {
    match layout.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => default,
    }
}

/// The layout's settings for one measure or arrange.
#[derive(Clone, Copy)]
struct GridSettings {
    orientation: i64,
    min_row_spacing: f64,
    min_column_spacing: f64,
    items_justification: i64,
    items_stretch: i64,
    /// `m_maximumRowsOrColumns`: the property's `int` as `unsigned` (-1 -> `MAXUINT`).
    maximum_rows_or_columns: u32,
    min_item_width: f64,
    min_item_height: f64,
}

impl GridSettings {
    fn read(layout: &DependencyObject) -> Self {
        let fields = layout_fields::<GridFields>(layout);
        GridSettings {
            orientation: enum_property(layout, PROP_UNIFORMGRIDLAYOUT_ORIENTATION, ORIENTATION_HORIZONTAL),
            min_row_spacing: f64_property(layout, PROP_UNIFORMGRIDLAYOUT_MINROWSPACING),
            min_column_spacing: f64_property(layout, PROP_UNIFORMGRIDLAYOUT_MINCOLUMNSPACING),
            items_justification: enum_property(layout, PROP_UNIFORMGRIDLAYOUT_ITEMSJUSTIFICATION, 0),
            items_stretch: enum_property(layout, PROP_UNIFORMGRIDLAYOUT_ITEMSSTRETCH, 0),
            maximum_rows_or_columns: match layout
                .get_value(PropertyIndex(PROP_UNIFORMGRIDLAYOUT_MAXIMUMROWSORCOLUMNS))
            {
                Value::I32(value) => value as u32,
                _ => u32::MAX,
            },
            min_item_width: fields.as_ref().map_or(f64::NAN, |f| f.min_item_width.get()),
            min_item_height: fields.as_ref().map_or(f64::NAN, |f| f.min_item_height.get()),
        }
    }

    fn horizontal(&self) -> bool {
        self.orientation == ORIENTATION_HORIZONTAL
    }

    /// Horizontal orientation scrolls vertically, and the reverse.
    fn scroll_orientation(&self) -> ScrollOrientation {
        if self.horizontal() {
            ScrollOrientation::Vertical
        } else {
            ScrollOrientation::Horizontal
        }
    }

    /// `LineSpacing()` (UniformGridLayout.h:97-100).
    fn line_spacing(&self) -> f64 {
        if self.horizontal() { self.min_row_spacing } else { self.min_column_spacing }
    }

    /// `MinItemSpacing()` (UniformGridLayout.h:102-105).
    fn min_item_spacing(&self) -> f64 {
        if self.horizontal() { self.min_column_spacing } else { self.min_row_spacing }
    }
}

/// `InitializeForContextCore` (UniformGridLayout.cpp:27-49).
fn grid_initialize_for_context(_layout: &DependencyObject, context: &Strong<DependencyObject>) {
    let state = match LayoutContext::layout_state(context) {
        Value::Object(state) if UniformGridLayoutState::data(&state).is_some() => state,
        Value::Null => UniformGridLayoutState::create(),
        // WinUI: "LayoutState must derive from UniformGridLayoutState." (E_FAIL).
        _ => return,
    };
    UniformGridLayoutState::initialize_for_context(&state, context);
}

/// `UninitializeForContextCore` (UniformGridLayout.cpp:51-55).
fn grid_uninitialize_for_context(_layout: &DependencyObject, context: &Strong<DependencyObject>) {
    if let Value::Object(state) = LayoutContext::layout_state(context)
        && UniformGridLayoutState::data(&state).is_some()
    {
        UniformGridLayoutState::uninitialize_for_context(&state, context);
    }
}

/// `OnItemsChangedCore` (UniformGridLayout.cpp:97-105).
fn grid_on_items_changed(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    _source: &Value,
    args: &NotifyCollectionChangedArgs,
) {
    if let Some(state) = UniformGridLayoutState::from_context(context) {
        state.flow_algorithm().on_items_source_changed(args);
    }
    // Always invalidate layout to keep the view accurate.
    Layout::invalidate_measure(layout);
}

/// `min(max(1, fit), max(1, maximumRowsOrColumns))` in unsigned arithmetic, as WinUI; a count
/// past `i32::MAX` (zero-size items) is clamped instead of wrapping negative (T-07-37).
fn clamp_items_per_line(fit: u32, maximum_rows_or_columns: u32) -> i32 {
    fit.max(1).min(maximum_rows_or_columns.max(1)).min(i32::MAX as u32) as i32
}

/// The `IFlowLayoutAlgorithmDelegates` of a `UniformGridLayout` for one measure or arrange.
struct GridDelegates<'a> {
    state: &'a UniformGridLayoutStateData,
    settings: GridSettings,
    om: OrientationBasedMeasures,
}

impl GridDelegates<'_> {
    fn item_size(&self) -> SizeF {
        SizeF {
            width: self.state.effective_item_width() as f32,
            height: self.state.effective_item_height() as f32,
        }
    }

    /// `GetMinorSizeWithSpacing` (UniformGridLayout.cpp:306-313).
    fn minor_size_with_spacing(&self) -> f32 {
        let spacing = self.settings.min_item_spacing();
        if self.om.scroll_orientation() == ScrollOrientation::Vertical {
            (self.state.effective_item_width() + spacing) as f32
        } else {
            (self.state.effective_item_height() + spacing) as f32
        }
    }

    /// `GetMajorSizeWithSpacing` (UniformGridLayout.cpp:315-322).
    fn major_size_with_spacing(&self) -> f32 {
        let spacing = self.settings.line_spacing();
        if self.om.scroll_orientation() == ScrollOrientation::Vertical {
            (self.state.effective_item_height() + spacing) as f32
        } else {
            (self.state.effective_item_width() + spacing) as f32
        }
    }

    /// `GetItemsPerLine` (UniformGridLayout.cpp:297-304).
    fn items_per_line(&self, available_size: SizeF) -> i32 {
        let fit = ((self.om.minor(available_size) as f64 + self.settings.min_item_spacing())
            / self.minor_size_with_spacing() as f64) as u32;
        clamp_items_per_line(fit, self.settings.maximum_rows_or_columns)
    }

    /// `GetLayoutRectForDataIndex` (UniformGridLayout.cpp:324-342).
    fn layout_rect_for_data_index(&self, available_size: SizeF, index: i32, last_extent: RectF) -> RectF {
        let om = self.om;
        let items_per_line = self.items_per_line(available_size);
        let row_index = index / items_per_line;
        let index_in_row = index - row_index * items_per_line;
        let vertical = om.scroll_orientation() == ScrollOrientation::Vertical;
        let width = self.state.effective_item_width() as f32;
        let height = self.state.effective_item_height() as f32;
        om.minor_major_rect(
            index_in_row as f32 * self.minor_size_with_spacing() + om.minor_start(last_extent),
            row_index as f32 * self.major_size_with_spacing() + om.major_start(last_extent),
            if vertical { width } else { height },
            if vertical { height } else { width },
        )
    }
}

impl FlowLayoutAlgorithmDelegates for GridDelegates<'_> {
    /// `Algorithm_GetMeasureSize` (UniformGridLayout.cpp:110-114).
    fn get_measure_size(&self, _index: i32, _available_size: SizeF, _context: &Strong<DependencyObject>) -> SizeF {
        self.item_size()
    }

    /// `Algorithm_GetProvisionalArrangeSize` (UniformGridLayout.cpp:116-120).
    fn get_provisional_arrange_size(
        &self,
        _index: i32,
        _measure_size: SizeF,
        _desired_size: SizeF,
        _context: &Strong<DependencyObject>,
    ) -> SizeF {
        self.item_size()
    }

    /// `Algorithm_ShouldBreakLine` (UniformGridLayout.cpp:122-125).
    fn should_break_line(&self, _index: i32, remaining_space: f64) -> bool {
        remaining_space < 0.0
    }

    /// `Algorithm_GetAnchorForRealizationRect` (UniformGridLayout.cpp:127-158).
    fn get_anchor_for_realization_rect(
        &self,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
    ) -> FlowLayoutAnchorInfo {
        let om = self.om;
        let mut bounds = RectF {
            x: f32::NAN,
            y: f32::NAN,
            width: f32::NAN,
            height: f32::NAN,
        };
        let mut anchor_index = -1;

        let items_count = VirtualizingLayoutContext::item_count(context);
        let realization_rect = VirtualizingLayoutContext::realization_rect(context);
        if items_count > 0 && om.major_size(realization_rect) > 0.0 {
            let last_extent = self.state.flow_algorithm().last_extent();
            let items_per_line = self.items_per_line(available_size);
            let major_size = (items_count / items_per_line) as f64 * self.major_size_with_spacing() as f64;
            let realization_window_start_within_extent =
                om.major_start(realization_rect) as f64 - om.major_start(last_extent) as f64;
            if realization_window_start_within_extent + om.major_size(realization_rect) as f64 >= 0.0
                && realization_window_start_within_extent <= major_size
            {
                let offset =
                    (om.major_start(realization_rect) - om.major_start(last_extent)).max(0.0) as f64;
                let anchor_row_index = (offset / self.major_size_with_spacing() as f64) as i32;
                anchor_index = (anchor_row_index * items_per_line).min(items_count - 1).max(0);
                bounds = self.layout_rect_for_data_index(available_size, anchor_index, last_extent);
            }
        }

        FlowLayoutAnchorInfo {
            index: anchor_index,
            offset: om.major_start(bounds) as f64,
        }
    }

    /// `Algorithm_GetAnchorForTargetElement` (UniformGridLayout.cpp:160-182): the first item of
    /// the target's line.
    fn get_anchor_for_target_element(
        &self,
        target_index: i32,
        available_size: SizeF,
        context: &Strong<DependencyObject>,
    ) -> FlowLayoutAnchorInfo {
        let mut index = -1;
        let mut offset = f64::NAN;
        let count = VirtualizingLayoutContext::item_count(context);
        if target_index >= 0 && target_index < count {
            let items_per_line = self.items_per_line(available_size);
            let index_of_first_in_line = (target_index / items_per_line) * items_per_line;
            index = index_of_first_in_line;
            offset = self.om.major_start(self.layout_rect_for_data_index(
                available_size,
                index_of_first_in_line,
                self.state.flow_algorithm().last_extent(),
            )) as f64;
        }
        FlowLayoutAnchorInfo { index, offset }
    }

    /// `Algorithm_GetExtent` (UniformGridLayout.cpp:184-245).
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
        let available_size_minor = om.minor(available_size);
        let fit = if available_size_minor.is_finite() {
            ((available_size_minor as f64 + self.settings.min_item_spacing())
                / self.minor_size_with_spacing() as f64) as u32
        } else {
            items_count as u32
        };
        let items_per_line = clamp_items_per_line(fit, self.settings.maximum_rows_or_columns);
        let line_size = self.major_size_with_spacing();

        if items_count > 0 {
            // Only use all of the space if item stretch is fill; otherwise size by the items.
            let minor_size =
                if available_size_minor.is_finite() && self.settings.items_stretch == ITEMS_STRETCH_FILL {
                    available_size_minor
                } else {
                    (items_per_line as f32 * self.minor_size_with_spacing()
                        - self.settings.min_item_spacing() as f32)
                        .max(0.0)
                };
            om.set_minor_size(&mut extent, minor_size);
            om.set_major_size(
                &mut extent,
                ((items_count / items_per_line) as f32 * line_size - self.settings.line_spacing() as f32)
                    .max(0.0),
            );

            if first_realized.is_some() {
                om.set_major_start(
                    &mut extent,
                    om.major_start(first_realized_layout_bounds)
                        - (first_realized_item_index / items_per_line) as f32 * line_size,
                );
                let remaining_items = items_count - last_realized_item_index - 1;
                let major_size = om.major_end(last_realized_layout_bounds) - om.major_start(extent)
                    + (remaining_items / items_per_line) as f32 * line_size;
                om.set_major_size(&mut extent, major_size);
            }
        } else {
            debug_assert_eq!(first_realized_item_index, -1);
            debug_assert_eq!(last_realized_item_index, -1);
        }
        extent
    }

    /// `Algorithm_OnElementMeasured` (UniformGridLayout.h:57-64): nothing to do.
    fn on_element_measured(
        &self,
        _element: &Strong<DependencyObject>,
        _index: i32,
        _available_size: SizeF,
        _measure_size: SizeF,
        _desired_size: SizeF,
        _provisional_arrange_size: SizeF,
        _context: &Strong<DependencyObject>,
    ) {
    }

    /// `Algorithm_OnLineArranged` (UniformGridLayout.h:65-69): nothing to do.
    fn on_line_arranged(&self, _start: i32, _count: i32, _line_size: f64, _context: &Strong<DependencyObject>) {}
}

/// Entry points for `Microsoft.UI.Xaml.Controls.UniformGridLayout`.
pub struct UniformGridLayout;

impl UniformGridLayout {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &UNIFORM_GRID_LAYOUT_VTABLE
    }

    /// Creates a `UniformGridLayout` (horizontal, items sized from item 0).
    pub fn create() -> Strong<DependencyObject> {
        create_uniform_grid_layout(TypeIndex(TYPE_UNIFORMGRIDLAYOUT))
    }

    /// An app subclass instance: `vtable` chains to [`Self::class_vtable`].
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        let layout = create_layout_object_with_fields(type_index, vtable, ctx, new_fields());
        Layout::set_index_based_layout_orientation(&layout, INDEX_BASED_LEFT_TO_RIGHT);
        layout
    }

    /// Whether `object` is a `UniformGridLayout` (or derived).
    pub fn is_uniform_grid_layout(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_UNIFORMGRIDLAYOUT), object.type_index())
    }

    /// `MeasureOverride(context, availableSize)` (UniformGridLayout.cpp:57-78): sizes the items
    /// from item 0 (or the presets), then runs the flow algorithm.
    pub fn measure_override(
        layout: &DependencyObject,
        context: &Strong<DependencyObject>,
        available_size: SizeF,
    ) -> SizeF {
        let Some(state) = UniformGridLayoutState::from_context(context) else {
            return SizeF::default();
        };
        let settings = GridSettings::read(layout);
        state.ensure_element_size(
            available_size,
            context,
            GridSizing {
                layout_item_width: settings.min_item_width,
                layout_item_height: settings.min_item_height,
                stretch: settings.items_stretch,
                orientation: settings.orientation,
                min_row_spacing: settings.min_row_spacing,
                min_column_spacing: settings.min_column_spacing,
                max_items_per_line: settings.maximum_rows_or_columns,
            },
        );
        let delegates = GridDelegates {
            state: &state,
            settings,
            om: OrientationBasedMeasures::new(settings.scroll_orientation()),
        };
        state.flow_algorithm().measure(
            available_size,
            context,
            true,
            settings.min_item_spacing(),
            settings.line_spacing(),
            settings.maximum_rows_or_columns,
            settings.scroll_orientation(),
            true,
            &delegates,
        )
    }

    /// `ArrangeOverride(context, finalSize)` (UniformGridLayout.cpp:80-95): arranges with the
    /// `ItemsJustification`, then lets the next pass re-measure item 0.
    pub fn arrange_override(
        layout: &DependencyObject,
        context: &Strong<DependencyObject>,
        final_size: SizeF,
    ) -> SizeF {
        let Some(state) = UniformGridLayoutState::from_context(context) else {
            return SizeF::default();
        };
        let settings = GridSettings::read(layout);
        let value = state.flow_algorithm().arrange(
            final_size,
            context,
            true,
            LineAlignment::from_enum(settings.items_justification),
        );
        state.invalidate_element_size();
        value
    }

    /// Sets `Orientation` (`Vertical` = 0, `Horizontal` = 1).
    pub fn set_orientation(layout: &DependencyObject, orientation: i64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_UNIFORMGRIDLAYOUT_ORIENTATION), Value::Enum(orientation))
    }

    /// Sets `MinItemWidth`.
    pub fn set_min_item_width(layout: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_UNIFORMGRIDLAYOUT_MINITEMWIDTH), Value::F64(value))
    }

    /// Sets `MinItemHeight`.
    pub fn set_min_item_height(layout: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_UNIFORMGRIDLAYOUT_MINITEMHEIGHT), Value::F64(value))
    }

    /// Sets `MinRowSpacing`.
    pub fn set_min_row_spacing(layout: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_UNIFORMGRIDLAYOUT_MINROWSPACING), Value::F64(value))
    }

    /// Sets `MinColumnSpacing`.
    pub fn set_min_column_spacing(layout: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_UNIFORMGRIDLAYOUT_MINCOLUMNSPACING), Value::F64(value))
    }

    /// Sets `ItemsJustification` (`Start` = 0 .. `SpaceEvenly` = 5).
    pub fn set_items_justification(layout: &DependencyObject, value: i64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_UNIFORMGRIDLAYOUT_ITEMSJUSTIFICATION), Value::Enum(value))
    }

    /// Sets `ItemsStretch` (`None` = 0, `Fill` = 1, `Uniform` = 2).
    pub fn set_items_stretch(layout: &DependencyObject, value: i64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_UNIFORMGRIDLAYOUT_ITEMSSTRETCH), Value::Enum(value))
    }

    /// Sets `MaximumRowsOrColumns` (-1 = no limit).
    pub fn set_maximum_rows_or_columns(layout: &DependencyObject, value: i32) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_UNIFORMGRIDLAYOUT_MAXIMUMROWSORCOLUMNS), Value::I32(value))
    }
}
