//! `Microsoft.UI.Xaml.Controls.LinedFlowLayout`: a virtualising layout that places items of
//! varying aspect ratio into lines of one height, equalising the lines (LAYT-04, D-08, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/LinedFlowLayout.cpp
//!   winui@14364e6c src/controls/dev/Repeater/LinedFlowLayout.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/LinedFlowLayout/LinedFlowLayout.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.LinedFlowLayout
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/LinedFlowLayout/Given_LinedFlowLayout.cs
//!
//! `LinedFlowLayout.cpp` is ported into this one file across three plans along its algorithm
//! seams. 07-36 ported the regular path; 07-37 the `ItemsInfoRequested` contract and the fast
//! path it enables; 07-38 the locked and frozen items. Ported methods:
//! `OnPropertyChanged`, `InitializeForContextCore`,
//! `UninitializeForContextCore`, `MeasureOverride`, `ArrangeOverride`, `OnItemsChangedCore`,
//! `ArrangeConstrainedLines`, `ArrangeUnconstrainedLine`, `ClearItemAspectRatios`,
//! `ComputeFrozenItemsAndLayout`, `ComputeFrozenItemsRange`, `ComputeItemsLayoutDrawback`,
//! `ComputeItemsLayoutFastPath`, `ComputeItemsLayoutWithLockedItems`,
//! `ComputeItemsLayoutRegularPath`, `ComputeLineExpandFactor`, `ComputeLineShrinkFactor`,
//! `CopyItemsInfo`, `CreateDefaultItemTransitionProvider`, `EnsureAndMeasureItemRange`,
//! `EnsureAndResizeItemAspectRatios`,
//! `EnsureElementAvailableWidths`, `EnsureElementDesiredWidths`, `EnsureElementRealized`,
//! `EnsureItemAspectRatios`, `EnsureItemRange`, `EnsureItemRangeFastPath`,
//! `EnsureItemsInfoDesiredAspectRatios/MinWidths/MaxWidths/ArrangeWidths`,
//! `EnsureLineItemCounts`, `ExitRegularPath`, `GetArrangeWidth`, `GetArrangeWidthFromItemsInfo`,
//! `GetAverageAspectRatio`, `GetAverageAspectRatioFromStorage`, `GetAverageItemsPerLine`,
//! `GetDesiredAspectRatioFromItemsInfo`, `GetDesiredSizeForAvailableSize`,
//! `GetFirstAndLastDisplayedLineIndexes`, `GetFirstFullyRealizedLineIndex`,
//! `GetFirstItemIndexInLineIndex`, `GetFrozenLineIndexFromFrozenItemIndex`,
//! `GetItemDrawbackImprovement`, `GetItemLineIndex`, `GetItemsInfoRequestedRange`,
//! `GetItemWidthMultiplierThreshold`, `GetItemsLayout`, `GetItemsRangeArrangeWidth`,
//! `GetLastItemIndexInLineIndex`, `GetLineCount`, `GetLineIndex`,
//! `GetLineIndexFromAverageItemsPerLine`, `GetLinesDesiredWidth`, `GetMaxWidthFromItemsInfo`,
//! `GetMinWidthFromItemsInfo`, `GetNextLockedItem`, `GetRealizationRectHeightDeficit`,
//! `GetRealizedItemsFromSizedItems`, `GetRoundedDouble`, `GetRoundedFloat`,
//! `GetSizedItemsRectHeight`, `InitializeForRelayout`, `InvalidateItemsInfo`,
//! `InvalidateLayout`, `InvalidateMeasureAsync`, `InvalidateMeasureTimerStart/Stop/Tick`,
//! `IsItemsLayoutContractionWorthy`, `IsItemsLayoutEqualizationWorthy`,
//! `IsItemsLayoutExpansionWorthy`, `IsLockedItem`, `IsVirtualizingContext`,
//! `ItemRangesHaveNewDesiredWidths`, `LineHasInternalLockedItem`, `LineHasLockedItem`,
//! `LineItemsCountTotal`, `LockItemToLine`, `LockItemToLineInternal`, `MeasureConstrainedLinesFastPath`,
//! `MeasureConstrainedLinesRegularPath`, `MeasureConstrainedLines`, `MeasureItemRange`,
//! `MeasureItemRangeRegularPath`, `MeasureUnconstrainedLine`, `RaiseItemsInfoRequested`,
//! `RequestItemsInfo`, `RequestedRangeStartIndex`, `RequestedRangeLength`, `ResetItemsInfo`,
//! `ResetItemsInfoForFastPath`, `ResetLinesInfo`, `ResetSizedLines`,
//! `SetArrangeWidthFromItemsInfo`, `SetAverageItemsPerLine`,
//! `SetDesiredAspectRatios/SetMinWidths/SetMaxWidths` (from the header),
//! `SetDesiredAspectRatioFromItemsInfo`, `SetItemRangeArrangeWidth`, `SnapAverageItemsPerLine`,
//! `SnapToPower`, `UnlockItems`, `UpdateActualLineHeight`, `UpdateAspectRatiosWithItemsInfo`,
//! `UpdateItemsInfo`, `UpdateRoundingScaleFactor`, `UsesArrangeWidthInfo`, `UsesFastPathLayout`.
//! The one-line `EnsureItemsInfo*` and `SetDesiredAspectRatioFromItemsInfo` are inlined at their
//! callers (`UpdateItemsInfo`, `RequestItemsInfo`, `CopyItemsInfo`).
//!
//! 07-38 ports `LockItemToLine`, `GetFrozenLineIndexFromFrozenItemIndex`, the `ItemsUnlocked`
//! event raised by `UnlockItems`, and the upstream tests; 07-39 ports
//! `CreateDefaultItemTransitionProvider`, which returns a
//! `LinedFlowLayoutItemCollectionTransitionProvider`. The
//! `LayoutsTestHooks` (`*Dbg`, including `IsFastPathSupportedDbg`) and `DBG` tracing are not
//! ported (`tracking/deviations/07-38-lined-flow-layout-test-hooks.md`): the fast path is
//! attempted whenever an `ItemsInfoRequested` handler is attached.
//!
//! The fast-path arrays (`m_itemsInfo*ForFastPath`) live in a `RefCell` beside the state: the
//! handler fills them through the event args while the measure pass has the state moved out,
//! and nothing holds a borrow while the handler runs. Indexes into the items-info vectors that
//! WinUI only `MUX_ASSERT`s are bounds-checked (a value outside the supplied range reads as
//! "no info"), so hostile handler data cannot panic the layout (T-07-48).
//!
//! State lives in the layout's built-in fields slot. During measure, arrange and collection
//! changes the state is moved out of its cell so element callouts never run inside a borrow
//! (ADR 0003); `m_forceRelayout` stays in a `Cell` so a property change raised from such a
//! callout is not lost. `InvalidateMeasureAsync` posts to the thread's `DispatcherQueue` and the
//! re-measure timer is a `DispatcherQueueTimer`, both advancing on pump time: the layout never
//! reads a clock. WinUI throws `E_INVALID_OPERATION` when one instance is initialised for a
//! second context ("LinedFlowLayout cannot be shared."); the port ignores the second context.
//! Out-of-range `ElementManager::GetAt` reads (undefined in WinUI) return no element.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority, DispatcherQueueTimer};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_LINEDFLOWLAYOUT_ITEMSINFOREQUESTED, EVENT_LINEDFLOWLAYOUT_ITEMSUNLOCKED,
    PROP_FRAMEWORKELEMENT_MAXWIDTH, PROP_FRAMEWORKELEMENT_MINWIDTH,
    PROP_LINEDFLOWLAYOUT_ACTUALLINEHEIGHT, PROP_LINEDFLOWLAYOUT_ITEMSJUSTIFICATION,
    PROP_LINEDFLOWLAYOUT_ITEMSSTRETCH, PROP_LINEDFLOWLAYOUT_LINEHEIGHT,
    PROP_LINEDFLOWLAYOUT_LINESPACING, PROP_LINEDFLOWLAYOUT_MINITEMSPACING,
    PROP_LINEDFLOWLAYOUT_REQUESTEDRANGELENGTH, PROP_LINEDFLOWLAYOUT_REQUESTEDRANGESTARTINDEX,
    TYPE_FRAMEWORKELEMENT, TYPE_LINEDFLOWLAYOUT,
};
use uno_props::events::{
    EventIndex, HandlerToken, ReleaseFn, RoutedEventArgs, RoutedEventHandlerFn, add_handler_record, has_handler,
    raise_direct_event, remove_handler_record,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::{RectF, SizeF};

use crate::repeater::element_manager::ElementManager;
use crate::repeater::items_source_view::{NotifyCollectionChangedAction, NotifyCollectionChangedArgs};
use crate::repeater::layout::{Layout, create_layout_object_with_fields, layout_fields};
use crate::repeater::lined_flow_layout_item_aspect_ratios::{
    ItemAspectRatio, LinedFlowLayoutItemAspectRatios,
};
use crate::repeater::lined_flow_layout_item_collection_transition_provider::LinedFlowLayoutItemCollectionTransitionProvider;
use crate::repeater::lined_flow_layout_items_info_requested_event_args::{
    ItemsInfoArray, LinedFlowLayoutItemsInfoRequestedEventArgs,
};
use crate::repeater::virtualizing_layout::{VIRTUALIZING_LAYOUT_VTABLE, VirtualizingLayoutOverrides};
use crate::repeater::virtualizing_layout_context::{
    ELEMENT_REALIZATION_FORCE_CREATE, VirtualizingLayoutContext as Vlc,
};
use crate::ui_element::UIElement;

/// `LinedFlowLayoutItemsJustification` values.
pub const ITEMS_JUSTIFICATION_START: i64 = 0;
pub const ITEMS_JUSTIFICATION_CENTER: i64 = 1;
pub const ITEMS_JUSTIFICATION_END: i64 = 2;
pub const ITEMS_JUSTIFICATION_SPACE_AROUND: i64 = 3;
pub const ITEMS_JUSTIFICATION_SPACE_BETWEEN: i64 = 4;
pub const ITEMS_JUSTIFICATION_SPACE_EVENLY: i64 = 5;
/// `LinedFlowLayoutItemsStretch` values.
pub const ITEMS_STRETCH_NONE: i64 = 0;
pub const ITEMS_STRETCH_FILL: i64 = 1;

/// `IndexBasedLayoutOrientation.LeftToRight`.
const INDEX_BASED_LEFT_TO_RIGHT: i64 = 2;

/// `c_offsetEqualityEpsilon`.
const OFFSET_EQUALITY_EPSILON: f64 = 0.01;
/// `c_maxAspectRatioWeight`: weights grow from 1 to 16 as an item is re-measured.
const MAX_ASPECT_RATIO_WEIGHT: i32 = 16;
/// `c_maxAnchorIndexRetentionCount`.
const MAX_ANCHOR_INDEX_RETENTION_COUNT: i32 = 10;
/// `c_frozenLinesRatio`.
const FROZEN_LINES_RATIO: f64 = 0.8;
/// `s_measureCountdownStart`.
const MEASURE_COUNTDOWN_START: i32 = 5;
/// 100 ms in `TimeSpan` ticks (`timerBase`).
const TIMER_BASE_TICKS: f64 = 1_000_000.0;

/// `tracker_ref<UIElement> -> float` maps: keyed by element address, the element kept alive as
/// WinUI's `tracker_ref` does.
type WidthMap = HashMap<usize, (Strong<DependencyObject>, f32)>;

fn key_of(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

/// `LinedFlowLayout::ItemsInfo` (LinedFlowLayout.h:222-229): what one `ItemsInfoRequested`
/// handler supplied.
#[derive(Clone, Copy)]
struct ItemsInfo {
    items_range_start_index: i32,
    items_range_length: i32,
    min_width: f64,
    max_width: f64,
}

/// `s_emptyItemsInfo`.
const EMPTY_ITEMS_INFO: ItemsInfo =
    ItemsInfo { items_range_start_index: -1, items_range_length: -1, min_width: -1.0, max_width: -1.0 };

/// `m_itemsInfo*ForFastPath`: the arrays an `ItemsInfoRequested` handler hands over. They live
/// beside the state, not in it, because the handler writes them while the measure pass has the
/// state moved out of its cell.
#[derive(Default)]
struct FastPathItemsInfo {
    desired_aspect_ratios: Vec<f64>,
    min_widths: Vec<f64>,
    max_widths: Vec<f64>,
}

/// `LinedFlowLayout::ItemsLayout`.
#[derive(Clone, Default)]
struct ItemsLayout {
    line_item_counts: Vec<i32>,
    line_item_widths: Vec<f64>,
    available_line_items_width: f64,
    drawback: f64,
    smallest_head_item_width: f64,
    smallest_tail_item_width: f64,
    best_equalizing_head_item_drawback_improvement: f64,
    best_equalizing_tail_item_drawback_improvement: f64,
    best_equalizing_head_item_index: i32,
    best_equalizing_tail_item_index: i32,
    best_equalizing_head_line_index: i32,
    best_equalizing_tail_line_index: i32,
}

/// The layout's per-instance fields (LinedFlowLayout.h:745-830).
struct State {
    element_manager: ElementManager,
    aspect_ratios: Option<LinedFlowLayoutItemAspectRatios>,
    /// `m_lockedItemIndexes`: item index -> line index (filled by `LockItemToLine`).
    locked_item_indexes: BTreeMap<i32, i32>,
    anchor_index: i32,
    anchor_index_retention_countdown: i32,
    element_available_widths: Option<WidthMap>,
    element_desired_widths: Option<WidthMap>,
    line_item_counts: Vec<i32>,
    /// `m_itemsInfoArrangeWidths`: final item widths computed from the items info.
    items_info_arrange_widths: Vec<f32>,
    /// `m_itemsInfo*ForRegularPath`: items info gathered by successive requests.
    items_info_desired_aspect_ratios: Vec<f64>,
    items_info_min_widths: Vec<f64>,
    items_info_max_widths: Vec<f64>,
    /// `m_itemsInfoFirstIndex`: the item of the regular-path vectors' first slot, -1 when none
    /// (and on the fast path, which covers every item).
    items_info_first_index: i32,
    items_info_min_width: f64,
    items_info_max_width: f64,
    measure_countdown: i32,
    item_count: i32,
    unsized_near_line_count: i32,
    unrealized_near_line_count: i32,
    first_sized_line_index: i32,
    last_sized_line_index: i32,
    first_sized_item_index: i32,
    last_sized_item_index: i32,
    first_frozen_line_index: i32,
    last_frozen_line_index: i32,
    first_frozen_item_index: i32,
    last_frozen_item_index: i32,
    is_virtualizing_context: bool,
    was_initialized_for_context: bool,
    is_first_or_last_item_locked: bool,
    previous_available_width: f32,
    max_line_width: f32,
    rounding_scale_factor: f64,
    /// (raw, snapped to a power of 1.1).
    average_items_per_line: (f64, f64),
}

impl Default for State {
    fn default() -> Self {
        State {
            element_manager: ElementManager::new(false),
            aspect_ratios: None,
            locked_item_indexes: BTreeMap::new(),
            anchor_index: -1,
            anchor_index_retention_countdown: 0,
            element_available_widths: None,
            element_desired_widths: None,
            line_item_counts: Vec::new(),
            items_info_arrange_widths: Vec::new(),
            items_info_desired_aspect_ratios: Vec::new(),
            items_info_min_widths: Vec::new(),
            items_info_max_widths: Vec::new(),
            items_info_first_index: -1,
            items_info_min_width: -1.0,
            items_info_max_width: -1.0,
            measure_countdown: MEASURE_COUNTDOWN_START,
            item_count: 0,
            unsized_near_line_count: -1,
            unrealized_near_line_count: -1,
            first_sized_line_index: -1,
            last_sized_line_index: -1,
            first_sized_item_index: -1,
            last_sized_item_index: -1,
            first_frozen_line_index: -1,
            last_frozen_line_index: -1,
            first_frozen_item_index: -1,
            last_frozen_item_index: -1,
            is_virtualizing_context: false,
            was_initialized_for_context: false,
            is_first_or_last_item_locked: false,
            previous_available_width: 0.0,
            max_line_width: 0.0,
            rounding_scale_factor: 1.0,
            average_items_per_line: (0.0, 0.0),
        }
    }
}

thread_local! {
    /// Registry key -> layout, for the timer tick and the posted re-measure (plain fn pointers
    /// with an integer context, PROJECT.md binary-size rule).
    static OWNERS: RefCell<HashMap<usize, Weak<DependencyObject>>> = RefCell::new(HashMap::new());
    static NEXT_KEY: Cell<usize> = const { Cell::new(1) };
}

/// The built-in fields slot of a `LinedFlowLayout`.
struct Fields {
    state: RefCell<State>,
    /// `m_forceRelayout`.
    force_relayout: Cell<bool>,
    /// `m_invalidateMeasureTimer`.
    timer: RefCell<Option<DispatcherQueueTimer>>,
    /// `m_invalidateMeasureTimerTickCount`.
    timer_tick_count: Cell<i32>,
    /// `m_itemsInfo*ForFastPath`.
    fast_path_items_info: RefCell<FastPathItemsInfo>,
    key: usize,
}

impl Drop for Fields {
    fn drop(&mut self) {
        // `~LinedFlowLayout` stops the timer; dropping it removes the host timer.
        let _ = OWNERS.try_with(|owners| owners.borrow_mut().remove(&self.key));
    }
}

fn new_fields() -> Rc<Fields> {
    let key = NEXT_KEY.with(|next| next.replace(next.get() + 1));
    Rc::new(Fields {
        state: RefCell::new(State::default()),
        force_relayout: Cell::new(false),
        timer: RefCell::new(None),
        timer_tick_count: Cell::new(0),
        fast_path_items_info: RefCell::new(FastPathItemsInfo::default()),
        key,
    })
}

fn fields_of(layout: &DependencyObject) -> Option<Rc<Fields>> {
    layout_fields::<Fields>(layout)
}

static LINED_FLOW_LAYOUT_OVERRIDES: VirtualizingLayoutOverrides = VirtualizingLayoutOverrides {
    initialize_for_context_core: Some(lined_initialize_for_context),
    uninitialize_for_context_core: Some(lined_uninitialize_for_context),
    measure_override: Some(LinedFlowLayout::measure_override),
    arrange_override: Some(LinedFlowLayout::arrange_override),
    on_items_changed_core: Some(lined_on_items_changed),
    create_default_item_transition_provider: Some(lined_create_default_item_transition_provider),
};

pub(crate) static LINED_FLOW_LAYOUT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LINEDFLOWLAYOUT),
    base: Some(&VIRTUALIZING_LAYOUT_VTABLE),
    create: Some(create_lined_flow_layout),
    on_property_changed: Some(lined_property_changed),
    default_value: Some(lined_default_value),
    overrides: Some(&LINED_FLOW_LAYOUT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_with(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
    ctx: Option<Rc<dyn Any>>,
) -> Strong<DependencyObject> {
    let fields = new_fields();
    let key = fields.key;
    let layout = create_layout_object_with_fields(type_index, vtable, ctx, fields);
    OWNERS.with(|owners| owners.borrow_mut().insert(key, layout.downgrade()));
    // `LinedFlowLayout()` (LinedFlowLayout.cpp:35-45).
    Layout::set_index_based_layout_orientation(&layout, INDEX_BASED_LEFT_TO_RIGHT);
    layout
}

fn create_lined_flow_layout(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_with(type_index, &LINED_FLOW_LAYOUT_VTABLE, None)
}

/// The `s_default*` values (LinedFlowLayout.h:22-27).
fn lined_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_LINEDFLOWLAYOUT_REQUESTEDRANGESTARTINDEX => {
            Some(Value::I32(LinedFlowLayout::requested_range_start_index(object)))
        }
        PROP_LINEDFLOWLAYOUT_REQUESTEDRANGELENGTH => Some(Value::I32(LinedFlowLayout::requested_range_length(object))),
        PROP_LINEDFLOWLAYOUT_ITEMSJUSTIFICATION => Some(Value::Enum(ITEMS_JUSTIFICATION_START)),
        PROP_LINEDFLOWLAYOUT_ITEMSSTRETCH => Some(Value::Enum(ITEMS_STRETCH_NONE)),
        PROP_LINEDFLOWLAYOUT_ACTUALLINEHEIGHT
        | PROP_LINEDFLOWLAYOUT_LINESPACING
        | PROP_LINEDFLOWLAYOUT_MINITEMSPACING => Some(Value::F64(0.0)),
        PROP_LINEDFLOWLAYOUT_LINEHEIGHT => Some(Value::F64(f64::NAN)),
        _ => None,
    }
}

/// `OnPropertyChanged` (LinedFlowLayout.cpp:184-195): any of its properties but
/// `ActualLineHeight` forces a re-layout.
fn lined_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = VIRTUALIZING_LAYOUT_VTABLE.find_property_changed() {
        base(object, change);
    }
    if matches!(
        change.property.0,
        PROP_LINEDFLOWLAYOUT_ITEMSJUSTIFICATION
            | PROP_LINEDFLOWLAYOUT_ITEMSSTRETCH
            | PROP_LINEDFLOWLAYOUT_LINEHEIGHT
            | PROP_LINEDFLOWLAYOUT_LINESPACING
            | PROP_LINEDFLOWLAYOUT_MINITEMSPACING
    ) {
        invalidate_layout(object, true, false, true);
    }
}

/// `InvalidateLayout(forceRelayout, resetItemsInfo, invalidateMeasure)` (LinedFlowLayout.cpp:
/// 5143-5168), callable outside a measure pass.
fn invalidate_layout(layout: &DependencyObject, force_relayout: bool, reset_items_info: bool, invalidate_measure: bool) {
    if let Some(fields) = fields_of(layout) {
        if force_relayout {
            fields.force_relayout.set(true);
        }
        if reset_items_info && let Ok(mut state) = fields.state.try_borrow_mut() {
            reset_items_info_of(&mut state);
        }
    }
    if invalidate_measure {
        Layout::invalidate_measure(layout);
    }
}

/// `ResetItemsInfo` (LinedFlowLayout.cpp:7274-7283).
fn reset_items_info_of(state: &mut State) {
    state.items_info_desired_aspect_ratios.clear();
    state.items_info_min_widths.clear();
    state.items_info_max_widths.clear();
    state.items_info_arrange_widths.clear();
    state.items_info_first_index = -1;
    state.items_info_min_width = -1.0;
    state.items_info_max_width = -1.0;
}

/// `SetDesiredAspectRatios` / `SetMinWidths` / `SetMaxWidths` (LinedFlowLayout.h:52-65), called
/// by the event args while the `ItemsInfoRequested` handler runs.
pub(crate) fn set_items_info_array(layout: &DependencyObject, array: ItemsInfoArray, values: &[f64]) {
    if let Some(fields) = fields_of(layout)
        && let Ok(mut info) = fields.fast_path_items_info.try_borrow_mut()
    {
        let target = match array {
            ItemsInfoArray::DesiredAspectRatios => &mut info.desired_aspect_ratios,
            ItemsInfoArray::MinWidths => &mut info.min_widths,
            ItemsInfoArray::MaxWidths => &mut info.max_widths,
        };
        *target = values.to_vec();
    }
}

/// Runs `f` on the layout's state moved out of its cell, so element callouts never run inside a
/// borrow (ADR 0003).
fn with_engine<R>(layout: &DependencyObject, default: R, f: impl FnOnce(&mut Engine<'_>) -> R) -> R {
    let Some(fields) = fields_of(layout) else {
        return default;
    };
    let Ok(mut cell) = fields.state.try_borrow_mut() else {
        return default;
    };
    let mut state = std::mem::take(&mut *cell);
    drop(cell);
    let result = {
        let mut engine = Engine { layout, fields: &fields, s: &mut state };
        f(&mut engine)
    };
    *fields.state.borrow_mut() = state;
    result
}

/// `CreateDefaultItemTransitionProvider` (LinedFlowLayout.cpp:201-204): the layout's default
/// item transition provider.
fn lined_create_default_item_transition_provider(
    _layout: &DependencyObject,
) -> Option<Strong<DependencyObject>> {
    Some(LinedFlowLayoutItemCollectionTransitionProvider::create())
}

/// `InitializeForContextCore` (LinedFlowLayout.cpp:210-226).
fn lined_initialize_for_context(layout: &DependencyObject, context: &Strong<DependencyObject>) {
    with_engine(layout, (), |e| {
        if e.s.was_initialized_for_context {
            // WinUI: E_INVALID_OPERATION "LinedFlowLayout cannot be shared."
            return;
        }
        e.s.was_initialized_for_context = true;
        e.s.is_virtualizing_context = is_virtualizing_context(context);
        e.s.item_count = Vlc::item_count(context);
        e.s.element_manager.set_context(context);
    });
}

/// `UninitializeForContextCore` (LinedFlowLayout.cpp:228-248).
fn lined_uninitialize_for_context(layout: &DependencyObject, _context: &Strong<DependencyObject>) {
    with_engine(layout, (), |e| {
        e.s.was_initialized_for_context = false;
        e.s.item_count = 0;
        if e.s.is_virtualizing_context {
            e.s.is_virtualizing_context = false;
            e.s.element_manager.clear_all_realized();
        }
        e.invalidate_measure_timer_stop();
        e.unlock_items();
    });
}

/// `OnItemsChangedCore` (LinedFlowLayout.cpp:530-567).
fn lined_on_items_changed(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    _source: &Value,
    args: &NotifyCollectionChangedArgs,
) {
    with_engine(layout, (), |e| {
        e.s.element_manager.data_source_changed(args);
        e.s.item_count = Vlc::item_count(context);
        if e.s.item_count == 0 && !e.uses_arrange_width_info() {
            e.invalidate_measure_timer_stop();
        }
        e.invalidate_layout(true, true, false);
        if args.action == NotifyCollectionChangedAction::Reset {
            e.clear_item_aspect_ratios();
            e.s.measure_countdown = MEASURE_COUNTDOWN_START;
        }
    });
    // `__super::OnItemsChangedCore`: InvalidateMeasure.
    Layout::invalidate_measure(layout);
    with_engine(layout, (), |e| e.unlock_items());
}

/// `IsVirtualizingContext` (LinedFlowLayout.cpp:5407-5417).
fn is_virtualizing_context(context: &Strong<DependencyObject>) -> bool {
    let rect = Vlc::realization_rect(context);
    !(rect.height == f32::INFINITY || rect.width == f32::INFINITY)
}

fn is_framework_element(element: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), element.type_index())
}

fn f64_value(object: &DependencyObject, property: u32, default: f64) -> f64 {
    match object.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => default,
    }
}

fn enum_value(object: &DependencyObject, property: u32) -> i64 {
    match object.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

/// `FrameworkElement.MinWidth` (0 for a non-FrameworkElement).
fn min_width_of(element: &DependencyObject) -> Option<f64> {
    is_framework_element(element).then(|| f64_value(element, PROP_FRAMEWORKELEMENT_MINWIDTH, 0.0))
}

/// `FrameworkElement.MaxWidth`.
fn max_width_of(element: &DependencyObject) -> f64 {
    f64_value(element, PROP_FRAMEWORKELEMENT_MAXWIDTH, f64::INFINITY)
}

fn desired(element: &DependencyObject) -> SizeF {
    UIElement::desired_size(element)
}

fn size(width: f32, height: f32) -> SizeF {
    SizeF { width, height }
}

/// The posted `InvalidateMeasureAsync` work item.
extern "C" fn on_invalidate_measure_async(ctx: *mut c_void) {
    if let Some(layout) = owner(ctx as usize) {
        invalidate_layout(&layout, false, false, true);
    }
}

/// `InvalidateMeasureTimerTick` (LinedFlowLayout.cpp:5257-5278).
extern "C" fn on_invalidate_measure_timer_tick(ctx: *mut c_void) {
    let Some(layout) = owner(ctx as usize) else {
        return;
    };
    with_engine(&layout, (), |e| {
        e.invalidate_measure_async();
        // The asynchronous measure pass is triggered 8 times in all.
        const MAX_INVALIDATE_MEASURE_TIMER_TICK_COUNT: i32 = 7;
        let tick_count = e.fields.timer_tick_count.get();
        if !e.uses_arrange_width_info() && tick_count < MAX_INVALIDATE_MEASURE_TIMER_TICK_COUNT {
            e.invalidate_measure_timer_start(tick_count + 1);
        } else {
            e.invalidate_measure_timer_stop();
        }
    });
}

fn owner(key: usize) -> Option<Strong<DependencyObject>> {
    OWNERS.with(|owners| owners.borrow().get(&key).and_then(Weak::upgrade))
}

/// The algorithm over the state moved out of the layout.
struct Engine<'a> {
    layout: &'a DependencyObject,
    fields: &'a Fields,
    s: &'a mut State,
}

impl Engine<'_> {
    fn min_item_spacing(&self) -> f64 {
        LinedFlowLayout::min_item_spacing(self.layout)
    }

    fn line_spacing(&self) -> f64 {
        LinedFlowLayout::line_spacing(self.layout)
    }

    fn actual_line_height(&self) -> f64 {
        LinedFlowLayout::actual_line_height(self.layout)
    }

    /// `UsesArrangeWidthInfo` (LinedFlowLayout.cpp:7840-7843).
    fn uses_arrange_width_info(&self) -> bool {
        !self.s.items_info_arrange_widths.is_empty()
    }

    fn realized(&self, data_index: i32) -> bool {
        self.s.element_manager.is_data_index_realized(data_index)
    }

    fn realized_element(&mut self, data_index: i32) -> Option<Strong<DependencyObject>> {
        self.s.element_manager.get_realized_element(data_index)
    }

    fn first_realized(&self) -> i32 {
        self.s.element_manager.first_realized_data_index()
    }

    fn realized_count(&self) -> i32 {
        self.s.element_manager.realized_element_count()
    }

    /// `InvalidateLayout` (LinedFlowLayout.cpp:5143-5168).
    fn invalidate_layout(&mut self, force_relayout: bool, reset_items_info: bool, invalidate_measure: bool) {
        if force_relayout {
            self.fields.force_relayout.set(true);
        }
        if reset_items_info {
            reset_items_info_of(self.s);
        }
        if invalidate_measure {
            Layout::invalidate_measure(self.layout);
        }
    }

    /// `InvalidateMeasureAsync` (LinedFlowLayout.cpp:5171-5192): an InvalidateMeasure posted to
    /// the dispatcher queue.
    fn invalidate_measure_async(&self) {
        if let Some(queue) = DispatcherQueue::get_for_current_thread() {
            queue.try_enqueue(
                DispatcherQueuePriority::Normal,
                on_invalidate_measure_async,
                self.fields.key as *mut c_void,
            );
        }
    }

    /// `InvalidateMeasureTimerStart` (LinedFlowLayout.cpp:5202-5234): 100 ms, then 50% longer on
    /// each restart.
    fn invalidate_measure_timer_start(&self, tick_count: i32) {
        let mut timer = self.fields.timer.borrow_mut();
        let timer = timer.get_or_insert_with(|| {
            let timer = DispatcherQueueTimer::new();
            timer.add_tick(on_invalidate_measure_timer_tick, self.fields.key as *mut c_void);
            timer
        });
        if timer.is_running() {
            let _ = timer.stop();
        }
        self.fields.timer_tick_count.set(tick_count);
        let interval = (TIMER_BASE_TICKS * 1.5f64.powi(tick_count)) as i64;
        // Errors mean no dispatcher on this thread: nothing can tick, as in WinUI without one.
        let _ = timer.set_interval(interval);
        let _ = timer.start();
    }

    /// `InvalidateMeasureTimerStop` (LinedFlowLayout.cpp:5237-5252).
    fn invalidate_measure_timer_stop(&self) {
        if let Some(timer) = self.fields.timer.borrow().as_ref()
            && timer.is_running()
        {
            let _ = timer.stop();
        }
    }

    /// `UnlockItems` (LinedFlowLayout.cpp:7505-7517): clears the locks and raises
    /// `ItemsUnlocked` (with no args, as WinUI's `m_itemsUnlockedEventSource(*this, nullptr)`).
    fn unlock_items(&mut self) {
        if !self.s.locked_item_indexes.is_empty() || self.s.is_first_or_last_item_locked {
            self.s.locked_item_indexes.clear();
            self.s.is_first_or_last_item_locked = false;
            let mut args = RoutedEventArgs::new();
            raise_direct_event(self.layout, EventIndex(EVENT_LINEDFLOWLAYOUT_ITEMSUNLOCKED), &mut args);
        }
    }

    /// `LockItemToLine` (LinedFlowLayout.cpp:56-183): locks `item_index` onto its current line
    /// (frozen item line, sized line, fast-path line or the average-items-per-line estimate) and
    /// returns that line index. -1 before the first measure pass (`AverageItemsPerLine` is still
    /// 0). Out-of-range indices are `hresult_out_of_bounds` in WinUI, an error here (T-07-50).
    fn lock_item_to_line(&mut self, item_index: i32) -> Result<i32, LinedFlowLayoutError> {
        if item_index < 0 || item_index >= self.s.item_count {
            return Err(LinedFlowLayoutError::OutOfRange);
        }
        if self.s.average_items_per_line.1 == 0.0 {
            // Called before the first measure pass or when ActualLineHeight <= 0: the caller
            // must try again after a measure pass has established an average items per line.
            return Ok(-1);
        }

        let uses_fast_path_layout = self.uses_fast_path_layout();
        let mut locked_line_index = -1;

        if item_index == 0 {
            // The first item is implicitly on the first line; the flag makes UnlockItems raise.
            self.s.is_first_or_last_item_locked = true;
            locked_line_index = 0;
        } else if item_index == self.s.item_count - 1 {
            self.s.is_first_or_last_item_locked = true;
            locked_line_index = if uses_fast_path_layout {
                self.get_line_index_fast_path(item_index)
            } else {
                get_line_index_from_average_items_per_line(item_index, self.s.average_items_per_line.1)
            };
        }

        if let Some(&line_index) = self.s.locked_item_indexes.get(&item_index) {
            return Ok(line_index);
        }

        if locked_line_index == -1 {
            if uses_fast_path_layout {
                locked_line_index = self.get_line_index_fast_path(item_index);
            } else if self.s.first_frozen_item_index != -1
                && self.s.last_frozen_item_index != -1
                && item_index >= self.s.first_frozen_item_index
                && item_index <= self.s.last_frozen_item_index
            {
                locked_line_index = self.get_frozen_line_index_from_frozen_item_index(item_index);
            } else {
                locked_line_index =
                    get_line_index_from_average_items_per_line(item_index, self.s.average_items_per_line.1);
            }
        }
        if locked_line_index < 0 {
            // WinUI MUX_ASSERTs lockedLineIndex >= 0; fall back to the estimate instead of failing.
            locked_line_index = get_line_index_from_average_items_per_line(item_index, self.s.average_items_per_line.1);
        }

        if !self.s.locked_item_indexes.is_empty() {
            // Any unlocked item squeezed between two locked items on that line is declared locked.
            let same_line_locked_item = self
                .s
                .locked_item_indexes
                .iter()
                .find(|(_, line_index)| **line_index == locked_line_index)
                .map(|(&item, _)| item);
            if let Some(locked_item_index) = same_line_locked_item {
                if locked_item_index < item_index {
                    for locked_item_index_tmp in locked_item_index + 1..item_index {
                        self.s.locked_item_indexes.entry(locked_item_index_tmp).or_insert(locked_line_index);
                    }
                } else {
                    for locked_item_index_tmp in (item_index + 1..locked_item_index).rev() {
                        self.s.locked_item_indexes.entry(locked_item_index_tmp).or_insert(locked_line_index);
                    }
                }
            }
        }

        // Finally lock the provided item itself, unless it is the first or last item.
        if item_index != 0 && item_index != self.s.item_count - 1 {
            self.s.locked_item_indexes.insert(item_index, locked_line_index);
        }

        Ok(locked_line_index)
    }

    /// `ClearItemAspectRatios`.
    fn clear_item_aspect_ratios(&mut self) {
        if let Some(aspect_ratios) = self.s.aspect_ratios.as_mut() {
            aspect_ratios.clear();
        }
    }

    fn reset_lines_info(&mut self) {
        self.s.line_item_counts.clear();
    }

    /// `ResetSizedLines` (LinedFlowLayout.cpp:7302-7312).
    fn reset_sized_lines(&mut self) {
        let s = &mut *self.s;
        s.first_sized_line_index = -1;
        s.last_sized_line_index = -1;
        s.first_sized_item_index = -1;
        s.last_sized_item_index = -1;
        s.first_frozen_line_index = -1;
        s.last_frozen_line_index = -1;
        s.first_frozen_item_index = -1;
        s.last_frozen_item_index = -1;
    }

    /// `EnsureLineItemCounts`.
    fn ensure_line_item_counts(&mut self, line_count: i32) {
        self.s.line_item_counts.clear();
        self.s.line_item_counts.resize(line_count.max(0) as usize, 0);
    }

    fn get_rounded_double(&self, value: f64) -> f64 {
        (value * self.s.rounding_scale_factor).round() / self.s.rounding_scale_factor
    }

    fn get_rounded_float(&self, value: f32) -> f32 {
        ((f64::from(value) * self.s.rounding_scale_factor).round() / self.s.rounding_scale_factor) as f32
    }

    /// `SetAverageItemsPerLine` (LinedFlowLayout.cpp:7345-7373).
    fn set_average_items_per_line(&mut self, average_items_per_line: (f64, f64), unlock_items: bool) {
        if average_items_per_line.1 == self.s.average_items_per_line.1 {
            self.s.average_items_per_line.0 = average_items_per_line.0;
        } else {
            self.s.average_items_per_line = average_items_per_line;
            if unlock_items {
                self.unlock_items();
            }
        }
    }

    /// `UsesFastPathLayout` (LinedFlowLayout.cpp:7845-7848): the handler supplied info for every
    /// item.
    fn uses_fast_path_layout(&self) -> bool {
        self.uses_arrange_width_info() && self.s.items_info_first_index == -1
    }

    fn fast_path_items_info(&self) -> std::cell::Ref<'_, FastPathItemsInfo> {
        self.fields.fast_path_items_info.borrow()
    }

    /// `ResetItemsInfoForFastPath` (LinedFlowLayout.cpp:7285-7292).
    fn reset_items_info_for_fast_path(&self) {
        *self.fields.fast_path_items_info.borrow_mut() = FastPathItemsInfo::default();
    }

    /// `ExitRegularPath` (LinedFlowLayout.cpp:3370-3378).
    fn exit_regular_path(&mut self) {
        self.s.items_info_first_index = -1;
        self.s.unsized_near_line_count = -1;
        self.s.unrealized_near_line_count = -1;
        self.s.element_available_widths = None;
        self.s.element_desired_widths = None;
        self.reset_sized_lines();
    }

    /// `RaiseItemsInfoRequested` (LinedFlowLayout.cpp:7070-7105). The handler runs with no
    /// borrow held; the args are disconnected when it returns.
    fn raise_items_info_requested(&self, items_range_start_index: i32, items_range_requested_length: i32) -> ItemsInfo {
        let event = EventIndex(EVENT_LINEDFLOWLAYOUT_ITEMSINFOREQUESTED);
        if !has_handler(self.layout, event) {
            return EMPTY_ITEMS_INFO;
        }
        let args = LinedFlowLayoutItemsInfoRequestedEventArgs::create(
            self.layout,
            items_range_start_index,
            items_range_requested_length,
        );
        let mut routed = RoutedEventArgs::new();
        routed.set_payload(args.clone());
        raise_direct_event(self.layout, event, &mut routed);
        LinedFlowLayoutItemsInfoRequestedEventArgs::reset_lined_flow_layout(&args);
        // A handler may have lowered ItemsRangeStartIndex to supply more than requested.
        ItemsInfo {
            items_range_start_index: LinedFlowLayoutItemsInfoRequestedEventArgs::items_range_start_index(&args),
            items_range_length: LinedFlowLayoutItemsInfoRequestedEventArgs::items_range_length(&args),
            min_width: f64::from(LinedFlowLayoutItemsInfoRequestedEventArgs::min_width(&args) as f32),
            max_width: f64::from(LinedFlowLayoutItemsInfoRequestedEventArgs::max_width(&args) as f32),
        }
    }

    /// `RequestItemsInfo` (LinedFlowLayout.cpp:7131-7272): true when the info covers the whole
    /// collection and the fast path must be engaged.
    fn request_items_info(&mut self, items_info: ItemsInfo, begin_sized_item_index: i32, end_sized_item_index: i32) -> bool {
        let new_items_info = if items_info.items_range_start_index != -1
            && begin_sized_item_index >= items_info.items_range_start_index
            && end_sized_item_index < items_info.items_range_start_index + items_info.items_range_length
        {
            // The info gathered during the fast path attempt covers this request.
            items_info
        } else {
            let new_items_info =
                self.raise_items_info_requested(begin_sized_item_index, end_sized_item_index - begin_sized_item_index + 1);
            if new_items_info.items_range_length <= 0 {
                // No aspect ratios: discard all info and realise every sized item instead.
                reset_items_info_of(self.s);
                return false;
            }
            new_items_info
        };
        let desired_aspect_ratios_count = new_items_info.items_range_length;

        self.s.items_info_min_width = if new_items_info.min_width < 0.0 { -1.0 } else { new_items_info.min_width };
        self.s.items_info_max_width = if new_items_info.max_width < 0.0 { -1.0 } else { new_items_info.max_width };

        let fast = self.fields.fast_path_items_info.borrow();
        let min_widths_count = fast.min_widths.len();
        let max_widths_count = fast.max_widths.len();
        // The args reject arrays shorter than the request, so the supplied ratios cover it; the
        // extra bound keeps the copy below in range regardless.
        let items_range_length = desired_aspect_ratios_count
            .min(self.s.item_count - new_items_info.items_range_start_index)
            .min(i32::try_from(fast.desired_aspect_ratios.len()).unwrap_or(i32::MAX));
        if items_range_length <= 0 {
            drop(fast);
            reset_items_info_of(self.s);
            return false;
        }
        if items_range_length == self.s.item_count {
            // Ratios for the entire collection: backtrack to the fast path.
            return true;
        }

        let s = &mut *self.s;
        s.items_info_first_index = if s.items_info_first_index == -1 {
            new_items_info.items_range_start_index
        } else {
            new_items_info.items_range_start_index.min(s.items_info_first_index)
        };
        let min_required_size = (new_items_info.items_range_start_index + items_range_length - s.items_info_first_index)
            .min(s.item_count) as usize;
        if s.items_info_desired_aspect_ratios.len() < min_required_size {
            s.items_info_desired_aspect_ratios.resize(min_required_size, -1.0);
        }
        if min_widths_count > 0 && s.items_info_min_widths.len() < min_required_size {
            s.items_info_min_widths.resize(min_required_size, -1.0);
        }
        if max_widths_count > 0 && s.items_info_max_widths.len() < min_required_size {
            s.items_info_max_widths.resize(min_required_size, -1.0);
        }
        if s.items_info_arrange_widths.len() < min_required_size {
            s.items_info_arrange_widths.resize(min_required_size, -1.0);
        }
        let start = (new_items_info.items_range_start_index - s.items_info_first_index) as usize;
        for index in 0..items_range_length as usize {
            s.items_info_desired_aspect_ratios[start + index] = fast.desired_aspect_ratios[index];
            if index < min_widths_count {
                s.items_info_min_widths[start + index] = fast.min_widths[index];
            }
            if index < max_widths_count {
                s.items_info_max_widths[start + index] = fast.max_widths[index];
            }
        }
        false
    }

    /// `UpdateItemsInfo` (LinedFlowLayout.cpp:7682-7814): requests info for the sized items not
    /// covered yet. True when the fast path must be engaged.
    fn update_items_info(&mut self, items_info: ItemsInfo, old_first_items_info_index: i32, old_last_items_info_index: i32) -> bool {
        let (first_sized, last_sized) = (self.s.first_sized_item_index, self.s.last_sized_item_index);
        if old_first_items_info_index == -1 || last_sized < old_first_items_info_index || first_sized > old_last_items_info_index {
            // No overlap: build the items info from scratch.
            reset_items_info_of(self.s);
            if self.request_items_info(items_info, first_sized, last_sized) {
                return true;
            }
            self.update_aspect_ratios_with_items_info();
        } else if first_sized < old_first_items_info_index || last_sized > old_last_items_info_index {
            // Partial overlap: keep the overlapping old info, request the rest.
            let old_desired = std::mem::take(&mut self.s.items_info_desired_aspect_ratios);
            let old_min = std::mem::take(&mut self.s.items_info_min_widths);
            let old_max = std::mem::take(&mut self.s.items_info_max_widths);
            let old_arrange = std::mem::take(&mut self.s.items_info_arrange_widths);
            let count = (last_sized - first_sized + 1).max(0) as usize;
            self.s.items_info_desired_aspect_ratios = vec![-1.0; count];
            if !old_min.is_empty() {
                self.s.items_info_min_widths = vec![-1.0; count];
            }
            if !old_max.is_empty() {
                self.s.items_info_max_widths = vec![-1.0; count];
            }
            self.s.items_info_arrange_widths = vec![-1.0; count];
            self.s.items_info_first_index = first_sized;

            let old_first_overlaps = old_first_items_info_index >= first_sized && old_first_items_info_index <= last_sized;
            let old_last_overlaps = old_last_items_info_index >= first_sized && old_last_items_info_index <= last_sized;
            let new_first_overlaps = first_sized >= old_first_items_info_index && first_sized <= old_last_items_info_index;
            let new_last_overlaps = last_sized >= old_first_items_info_index && last_sized <= old_last_items_info_index;
            let old = [&old_desired, &old_min, &old_max];
            if old_first_overlaps && old_last_overlaps {
                let copy_count = old_last_items_info_index - old_first_items_info_index + 1;
                self.copy_items_info(old, &old_arrange, 0, old_first_items_info_index - first_sized, copy_count);
            } else if new_first_overlaps && old_last_overlaps {
                let copy_count = old_last_items_info_index - first_sized + 1;
                self.copy_items_info(old, &old_arrange, first_sized - old_first_items_info_index, 0, copy_count);
            } else if old_first_overlaps && new_last_overlaps {
                let copy_count = last_sized - old_first_items_info_index + 1;
                self.copy_items_info(old, &old_arrange, 0, old_first_items_info_index - first_sized, copy_count);
            }

            if first_sized < old_first_items_info_index
                && self.request_items_info(items_info, first_sized, old_first_items_info_index - 1)
            {
                return true;
            }
            if last_sized > old_last_items_info_index
                && self.request_items_info(items_info, old_last_items_info_index + 1, last_sized)
            {
                return true;
            }
            self.update_aspect_ratios_with_items_info();
        }
        // Else full overlap: the gathered info already covers the sized items.
        false
    }

    /// `CopyItemsInfo` (LinedFlowLayout.cpp:2713-2755); out-of-range slots are skipped.
    fn copy_items_info(
        &mut self,
        old: [&Vec<f64>; 3],
        old_arrange_widths: &[f32],
        old_start: i32,
        new_start: i32,
        copy_count: i32,
    ) {
        let [old_desired, old_min, old_max] = old;
        let s = &mut *self.s;
        for index in 0..copy_count.max(0) {
            let (Ok(from), Ok(to)) = (usize::try_from(old_start + index), usize::try_from(new_start + index)) else {
                break;
            };
            if from >= old_desired.len() || to >= s.items_info_desired_aspect_ratios.len() {
                break;
            }
            s.items_info_desired_aspect_ratios[to] = old_desired[from];
            if let (Some(&value), Some(slot)) = (old_min.get(from), s.items_info_min_widths.get_mut(to)) {
                *slot = value;
            }
            if let (Some(&value), Some(slot)) = (old_max.get(from), s.items_info_max_widths.get_mut(to)) {
                *slot = value;
            }
            if let (Some(&value), Some(slot)) = (old_arrange_widths.get(from), s.items_info_arrange_widths.get_mut(to)) {
                *slot = value;
            }
        }
    }

    /// `UpdateAspectRatiosWithItemsInfo` (LinedFlowLayout.cpp:7591-7677): supplied ratios enter
    /// the storage at the maximum weight; ratios <= 0 (placeholders) are not stored.
    fn update_aspect_ratios_with_items_info(&mut self) {
        let actual_line_height = self.actual_line_height();
        let rounding = self.s.rounding_scale_factor;
        let first = self.s.items_info_first_index;
        for index in 0..self.s.items_info_desired_aspect_ratios.len() as i32 {
            let mut desired_aspect_ratio = self.s.items_info_desired_aspect_ratios[index as usize];
            if desired_aspect_ratio <= 0.0 {
                continue;
            }
            let min_width = self.get_min_width_from_items_info(first + index);
            let max_width = self.get_max_width_from_items_info(first + index);
            if min_width > 0.0 || max_width >= 0.0 {
                let mut desired_width = desired_aspect_ratio * actual_line_height;
                if min_width > 0.0 && min_width > desired_width {
                    desired_width = min_width;
                }
                if max_width >= 0.0 && max_width < desired_width {
                    desired_width = max_width;
                }
                desired_aspect_ratio = desired_width / actual_line_height;
            }
            let Some(ratios) = self.s.aspect_ratios.as_mut() else {
                return;
            };
            let mut item_aspect_ratio = ratios.get_at(first + index);
            let aspect_ratio = desired_aspect_ratio as f32;
            let mut update = false;
            if item_aspect_ratio.weight == 0 {
                item_aspect_ratio = ItemAspectRatio::new(aspect_ratio, MAX_ASPECT_RATIO_WEIGHT);
                update = true;
            } else {
                if item_aspect_ratio.weight != MAX_ASPECT_RATIO_WEIGHT {
                    item_aspect_ratio.weight = MAX_ASPECT_RATIO_WEIGHT;
                    update = true;
                }
                // Deltas from pixel-snapping rounding keep the measured ratio.
                if f64::from((item_aspect_ratio.aspect_ratio - aspect_ratio).abs()) > 0.5 / (rounding * actual_line_height) {
                    item_aspect_ratio.aspect_ratio = aspect_ratio;
                    update = true;
                }
            }
            if update {
                ratios.set_at(first + index, item_aspect_ratio);
            }
        }
    }

    /// `GetDesiredAspectRatioFromItemsInfo` (LinedFlowLayout.cpp:3561-3586); -1 (fall back to
    /// the average) for an index outside the supplied range.
    fn get_desired_aspect_ratio_from_items_info(&self, item_index: i32, uses_fast_path_layout: bool) -> f64 {
        if uses_fast_path_layout {
            usize::try_from(item_index)
                .ok()
                .and_then(|index| self.fast_path_items_info().desired_aspect_ratios.get(index).copied())
                .unwrap_or(-1.0)
        } else {
            usize::try_from(item_index - self.s.items_info_first_index)
                .ok()
                .and_then(|index| self.s.items_info_desired_aspect_ratios.get(index).copied())
                .unwrap_or(-1.0)
        }
    }

    /// `GetMinWidthFromItemsInfo` (LinedFlowLayout.cpp:4923-4949).
    fn get_min_width_from_items_info(&self, item_index: i32) -> f64 {
        let per_item = if self.uses_fast_path_layout() {
            usize::try_from(item_index).ok().and_then(|index| self.fast_path_items_info().min_widths.get(index).copied())
        } else {
            usize::try_from(item_index - self.s.items_info_first_index)
                .ok()
                .and_then(|index| self.s.items_info_min_widths.get(index).copied())
        };
        per_item.map_or(self.s.items_info_min_width, |width| self.s.items_info_min_width.max(width))
    }

    /// `GetMaxWidthFromItemsInfo` (LinedFlowLayout.cpp:4895-4921). As in WinUI a per-item
    /// maximum is `std::min`-ed with the args' `MaxWidth`, which is -1 when unset.
    fn get_max_width_from_items_info(&self, item_index: i32) -> f64 {
        let per_item = if self.uses_fast_path_layout() {
            usize::try_from(item_index).ok().and_then(|index| self.fast_path_items_info().max_widths.get(index).copied())
        } else {
            usize::try_from(item_index - self.s.items_info_first_index)
                .ok()
                .and_then(|index| self.s.items_info_max_widths.get(index).copied())
        };
        per_item.map_or(self.s.items_info_max_width, |width| self.s.items_info_max_width.min(width))
    }

    /// `GetArrangeWidthFromItemsInfo` (LinedFlowLayout.cpp:3425-3446).
    fn get_arrange_width_from_items_info(
        &self,
        sized_item_index: i32,
        actual_line_height: f64,
        average_aspect_ratio: f64,
        scale_factor: f64,
    ) -> f32 {
        let mut desired_aspect_ratio =
            self.get_desired_aspect_ratio_from_items_info(sized_item_index, self.uses_fast_path_layout());
        if desired_aspect_ratio <= 0.0 {
            // The average aspect ratio stands in for a placeholder ratio.
            desired_aspect_ratio = average_aspect_ratio;
        }
        get_arrange_width(
            desired_aspect_ratio,
            self.get_min_width_from_items_info(sized_item_index),
            self.get_max_width_from_items_info(sized_item_index),
            actual_line_height,
            scale_factor,
        ) as f32
    }

    /// The `m_itemsInfoArrangeWidths` index of `item_index`: offset by `m_itemsInfoFirstIndex`
    /// on the regular path, absolute on the fast path.
    fn items_info_arrange_widths_index(&self, item_index: i32) -> Option<usize> {
        let offset = if self.s.items_info_first_index == -1 { 0 } else { self.s.items_info_first_index };
        usize::try_from(item_index - offset).ok().filter(|&index| index < self.s.items_info_arrange_widths.len())
    }

    /// The `m_itemsInfoArrangeWidths` slot of `item_index`, if any.
    fn items_info_arrange_width(&self, item_index: i32) -> Option<f32> {
        self.items_info_arrange_widths_index(item_index).map(|index| self.s.items_info_arrange_widths[index])
    }

    /// `SetArrangeWidthFromItemsInfo` (LinedFlowLayout.cpp:7312-7340).
    fn set_arrange_width_from_items_info(&mut self, item_index: i32, arrange_width: f32) {
        if let Some(index) = self.items_info_arrange_widths_index(item_index) {
            self.s.items_info_arrange_widths[index] = arrange_width;
        }
    }

    /// `SetItemRangeArrangeWidth` (LinedFlowLayout.cpp:7399-7422): the range's total width.
    fn set_item_range_arrange_width(
        &mut self,
        begin_item_index: i32,
        end_item_index: i32,
        actual_line_height: f64,
        average_aspect_ratio: f64,
        scale_factor: f64,
    ) -> f32 {
        let mut total_arrange_width = 0.0f32;
        for item_index in begin_item_index..=end_item_index {
            let arrange_width =
                self.get_arrange_width_from_items_info(item_index, actual_line_height, average_aspect_ratio, scale_factor);
            self.set_arrange_width_from_items_info(item_index, arrange_width);
            total_arrange_width += arrange_width;
        }
        total_arrange_width
    }

    /// `ComputeItemsLayoutFastPath` (LinedFlowLayout.cpp:1823-2057): one forward pass over every
    /// item's supplied width, never touching an element. Returns the widest line.
    fn compute_items_layout_fast_path(&mut self, available_width: f32, actual_line_height: f64) -> f32 {
        let item_count = self.s.item_count;
        self.s.items_info_arrange_widths = vec![-1.0; item_count.max(0) as usize];
        // The current average stands in for ratios <= 0.
        let average_aspect_ratio = self.get_average_aspect_ratio(available_width, actual_line_height);
        for item_index in 0..item_count {
            let arrange_width =
                self.get_arrange_width_from_items_info(item_index, actual_line_height, average_aspect_ratio, 1.0);
            self.set_arrange_width_from_items_info(item_index, arrange_width);
        }

        // Lines are allocated for 5 items each, growing by 25% as needed.
        const ITEMS_PER_LINE_ALLOCATION: i32 = 5;
        const LINE_COUNT_GROWTH_FACTOR: f64 = 1.25;
        let mut allocated_line_count = item_count / ITEMS_PER_LINE_ALLOCATION + 1;
        self.ensure_line_item_counts(allocated_line_count);

        let min_item_spacing = self.min_item_spacing() as f32;
        let items_are_stretched = LinedFlowLayout::items_stretch(self.layout) == ITEMS_STRETCH_FILL;
        let mut line_index = -1i32;
        let mut line_item_count = 0i32;
        let mut line_width = 0.0f32;
        let mut max_line_width = 0.0f32;
        let grow = |allocated: i32| (allocated + 1).max((LINE_COUNT_GROWTH_FACTOR * f64::from(allocated)) as i32);

        for item_index in 0..item_count {
            let arrange_width = self.s.items_info_arrange_widths[item_index as usize];
            let mut scale_factor = 1.0f64;
            if line_width == 0.0 || line_width + min_item_spacing + arrange_width > available_width {
                let mut cumulate = line_width != 0.0;
                if cumulate {
                    // The item goes beyond the available width: shrink the line to take it, or
                    // start a new line, whichever distorts less.
                    let shrink_scale_factor = self.compute_line_shrink_factor(
                        true,
                        item_index - line_item_count,
                        line_item_count + 1,
                        f64::from(line_width) + f64::from(min_item_spacing) + f64::from(arrange_width),
                        f64::from(available_width),
                        f64::from(line_item_count) * f64::from(min_item_spacing),
                        actual_line_height,
                        average_aspect_ratio,
                    );
                    let expand_scale_factor = self.compute_line_expand_factor(
                        true,
                        item_index - line_item_count,
                        line_item_count,
                        f64::from(line_width),
                        f64::from(available_width),
                        (f64::from(line_item_count) - 1.0) * f64::from(min_item_spacing),
                        actual_line_height,
                        average_aspect_ratio,
                    );
                    if expand_scale_factor - 1.0 < 1.0 - shrink_scale_factor || shrink_scale_factor == 0.0 {
                        cumulate = false;
                        if items_are_stretched {
                            scale_factor = expand_scale_factor;
                        }
                    } else {
                        scale_factor = shrink_scale_factor;
                    }
                }

                if cumulate {
                    line_width += min_item_spacing + arrange_width;
                    line_item_count += 1;
                } else {
                    if line_index >= 0 && self.s.line_item_counts[line_index as usize] == 0 {
                        self.s.line_item_counts[line_index as usize] = line_item_count;
                        if line_index + 1 == allocated_line_count {
                            allocated_line_count = grow(allocated_line_count);
                            self.s.line_item_counts.resize(allocated_line_count as usize, 0);
                        }
                        if scale_factor == 1.0 {
                            max_line_width = max_line_width.max(line_width);
                        } else {
                            let total_arrange_width = self.set_item_range_arrange_width(
                                item_index - line_item_count,
                                item_index - 1,
                                actual_line_height,
                                average_aspect_ratio,
                                scale_factor,
                            );
                            max_line_width = max_line_width
                                .max(total_arrange_width + (line_item_count - 1) as f32 * min_item_spacing);
                        }
                    }
                    line_width = arrange_width;
                    line_item_count = 1;
                    line_index += 1;
                }
            } else {
                line_width += min_item_spacing + arrange_width;
                line_item_count += 1;
            }

            if line_width >= available_width {
                self.s.line_item_counts[line_index as usize] = line_item_count;
                if line_index + 1 == allocated_line_count {
                    allocated_line_count = grow(allocated_line_count);
                    self.s.line_item_counts.resize(allocated_line_count as usize, 0);
                }
                if line_item_count == 1 && line_width != available_width {
                    // A single item wider than the line.
                    scale_factor = self.compute_line_shrink_factor(
                        true,
                        item_index,
                        1,
                        f64::from(line_width),
                        f64::from(available_width),
                        0.0,
                        actual_line_height,
                        average_aspect_ratio,
                    );
                }
                if scale_factor != 0.0 && scale_factor != 1.0 {
                    let total_arrange_width = self.set_item_range_arrange_width(
                        item_index - line_item_count + 1,
                        item_index,
                        actual_line_height,
                        average_aspect_ratio,
                        scale_factor,
                    );
                    max_line_width =
                        max_line_width.max(total_arrange_width + (line_item_count - 1) as f32 * min_item_spacing);
                } else {
                    max_line_width = max_line_width.max(line_width);
                }
                line_width = 0.0;
                line_item_count = 0;
            }
        }

        if line_item_count > 0 && line_index >= 0 {
            max_line_width = max_line_width.max(line_width);
            self.s.line_item_counts[line_index as usize] = line_item_count;
        }
        self.s.line_item_counts.truncate((line_index + 1).max(0) as usize);
        max_line_width
    }

    /// `MeasureConstrainedLinesFastPath` (LinedFlowLayout.cpp:5740-5883): (line count, widest
    /// line, items info). A line count of -1 hands the gathered info to the regular path.
    fn measure_constrained_lines_fast_path(
        &mut self,
        context: &Strong<DependencyObject>,
        available_width: f32,
        actual_line_height: f64,
        mut force_layout_without_items_info_request: bool,
    ) -> (i32, f32, ItemsInfo) {
        let mut max_line_width = 0.0f32;
        let mut unlock_items = false;
        loop {
            if self.fields.force_relayout.get()
                || self.s.previous_available_width != available_width
                || force_layout_without_items_info_request
            {
                if force_layout_without_items_info_request {
                    // The regular path already got the info for the whole collection.
                    force_layout_without_items_info_request = false;
                } else {
                    let (start, length) = self.get_items_info_requested_range(context, available_width, actual_line_height);
                    let items_info = self.raise_items_info_requested(start, length);
                    // Fall back to the regular path unless the info starts at item 0 and covers
                    // the whole collection.
                    if items_info.items_range_start_index != 0 || items_info.items_range_length < self.s.item_count {
                        if self.s.items_info_first_index == -1 {
                            reset_items_info_of(self.s);
                        }
                        return (-1, 0.0, items_info);
                    }
                    reset_items_info_of(self.s);
                    self.s.items_info_min_width = if items_info.min_width < 0.0 { -1.0 } else { items_info.min_width };
                    self.s.items_info_max_width = if items_info.max_width < 0.0 { -1.0 } else { items_info.max_width };
                }

                max_line_width = self.compute_items_layout_fast_path(available_width, actual_line_height);
                // The supplied arrays are only read by ComputeItemsLayoutFastPath.
                self.reset_items_info_for_fast_path();
                self.fields.force_relayout.set(false);
                unlock_items = true;
            } else if !self.uses_fast_path_layout() {
                return (-1, 0.0, EMPTY_ITEMS_INFO);
            }

            self.ensure_item_range_fast_path(context, actual_line_height);
            if !self.fields.force_relayout.get() {
                break;
            }
        }

        if self.s.is_virtualizing_context {
            if self.realized_count() > 0 {
                let first = self.first_realized();
                self.measure_item_range(actual_line_height, first, first + self.realized_count() - 1);
            }
            if max_line_width == 0.0 {
                max_line_width = self.s.max_line_width;
            }
        } else {
            let last = self.s.item_count - 1;
            self.measure_item_range(actual_line_height, 0, last);
        }

        // The average for the next request; the likely incomplete last line does not count.
        let line_count = self.s.line_item_counts.len() as i32;
        let average_items_per_line = if line_count <= 1 {
            f64::from(self.s.item_count)
        } else {
            (f64::from(self.s.item_count) - f64::from(self.s.line_item_counts[line_count as usize - 1]))
                / (f64::from(line_count) - 1.0)
        };
        self.set_average_items_per_line((average_items_per_line, average_items_per_line), false);
        if unlock_items {
            self.unlock_items();
        }
        (line_count, max_line_width, EMPTY_ITEMS_INFO)
    }

    /// `GetItemsInfoRequestedRange` (LinedFlowLayout.cpp:3927-4076): the items around the
    /// realization rect worth 5 viewports, estimated from the average items per line.
    fn get_items_info_requested_range(
        &self,
        context: &Strong<DependencyObject>,
        available_width: f32,
        actual_line_height: f64,
    ) -> (i32, i32) {
        let item_count = self.s.item_count;
        if !self.s.is_virtualizing_context {
            // Non-virtualizing: the whole collection.
            return (0, item_count);
        }
        let realization_rect = Vlc::realization_rect(context);
        let near_realization_rect = self.get_rounded_float(realization_rect.y);
        let far_realization_rect = near_realization_rect + realization_rect.height;
        let line_spacing = self.line_spacing();
        let sized_items_rect_height = self.get_sized_items_rect_height(context, actual_line_height, line_spacing);
        let deficit = (sized_items_rect_height - far_realization_rect + near_realization_rect).max(0.0);
        let mut near_sized_items_rect = near_realization_rect - deficit / 2.0;
        let mut far_sized_items_rect = far_realization_rect + deficit / 2.0;

        let min_item_spacing = self.min_item_spacing();
        // A recorded average, or square items for a first rough estimate (at least one per line,
        // as GetLineIndexFromAverageItemsPerLine asserts).
        let average_items_per_line = if self.s.average_items_per_line.1 == 0.0 {
            ((f64::from(available_width) + min_item_spacing) / (actual_line_height + min_item_spacing)).max(1.0)
        } else {
            self.s.average_items_per_line.1
        };
        let line_count = self.get_line_count(average_items_per_line);
        let new_recommended_anchor_index = Vlc::recommended_anchor_index(context);
        let mut sized_items_rect_height = far_sized_items_rect - near_sized_items_rect;

        if self.s.anchor_index != -1 || new_recommended_anchor_index != -1 {
            let anchor = if new_recommended_anchor_index == -1 { self.s.anchor_index } else { new_recommended_anchor_index };
            let anchor_line_index = (f64::from(anchor) / average_items_per_line) as i32;
            let anchor_line_near_edge = (f64::from(anchor_line_index) * (actual_line_height + line_spacing)) as f32;
            if f64::from(anchor_line_near_edge) - 2.0 * actual_line_height - line_spacing <= f64::from(near_sized_items_rect)
                || f64::from(anchor_line_near_edge) + actual_line_height + line_spacing >= f64::from(far_sized_items_rect)
            {
                // Size the anchor: a non-inflated rect centred on its anticipated line.
                let anchor_line_middle = (f64::from(anchor_line_near_edge) + actual_line_height / 2.0) as f32;
                sized_items_rect_height = far_realization_rect - near_realization_rect;
                near_sized_items_rect = self.get_rounded_float(anchor_line_middle - sized_items_rect_height / 2.0);
                far_sized_items_rect = near_sized_items_rect + sized_items_rect_height;
            }
        }

        let lines_spacing = if line_count == 0 { 0.0 } else { (f64::from(line_count) - 1.0) * line_spacing };
        let lines_height = f64::from(line_count) * actual_line_height + lines_spacing;
        let scroll_viewport = f64::from(Vlc::visible_rect(context).height);
        let scrollable_size = (lines_height - scroll_viewport).max(0.0);
        if near_sized_items_rect < 0.0 {
            sized_items_rect_height += near_sized_items_rect;
            near_sized_items_rect = 0.0;
        }
        if f64::from(far_sized_items_rect) > lines_height {
            sized_items_rect_height += (lines_height - f64::from(far_sized_items_rect)) as f32;
            far_sized_items_rect = lines_height as f32;
        }
        let sized_height = f64::from(sized_items_rect_height);
        let mut clamped_near = scrollable_size.min(f64::from(near_sized_items_rect));
        let clamped_far = (clamped_near + sized_height).max(f64::from(far_sized_items_rect)).min(lines_height);
        clamped_near = (clamped_far - sized_height).min(clamped_near).max(0.0);

        let (first_sized_line_index, last_sized_line_index) = match self.get_first_and_last_displayed_line_indexes(
            clamped_far - clamped_near,
            clamped_near,
            line_spacing,
            actual_line_height,
            line_count,
        ) {
            // WinUI asserts a non-empty range; an empty one (a zero-height viewport) requests
            // every line.
            (-1, _) => (0, line_count - 1),
            range => range,
        };
        let new_first = 0.max((f64::from(first_sized_line_index) * average_items_per_line) as i32 - 1).min(item_count - 1);
        let new_last = (item_count - 1)
            .min((f64::from(last_sized_line_index + 1) * average_items_per_line) as i32)
            .max(new_first);
        (new_first, new_last - new_first + 1)
    }

    /// `GetRealizedItemsFromSizedItems` (LinedFlowLayout.cpp:5045-5085): (unrealized near item
    /// count, realized item count) when the items info sizes items without realising them.
    fn get_realized_items_from_sized_items(&self, realized_line_count: i32, line_count: i32) -> (i32, i32) {
        let s = &*self.s;
        let average = s.average_items_per_line.1;
        let unrealized_near_item_count = ((f64::from(s.unrealized_near_line_count) * average).round() as i32)
            .min(s.item_count - 1)
            .max(s.unrealized_near_line_count)
            .max(s.first_sized_item_index);
        let realized_item_count = if s.unrealized_near_line_count + realized_line_count == line_count {
            s.item_count - unrealized_near_item_count
        } else {
            (f64::from(realized_line_count) * average).round() as i32
        };
        let realized_item_count = realized_item_count
            .max(1)
            .max(realized_line_count)
            .min(s.last_sized_item_index - unrealized_near_item_count + 1);
        (unrealized_near_item_count, realized_item_count)
    }

    /// `GetFirstItemIndexInLineIndex` (LinedFlowLayout.cpp:3813-3827).
    fn get_first_item_index_in_line_index(&self, line_vector_index: i32) -> i32 {
        self.s.line_item_counts.iter().take(line_vector_index.max(0) as usize).sum()
    }

    /// `GetLastItemIndexInLineIndex` (LinedFlowLayout.cpp:4706-4715).
    fn get_last_item_index_in_line_index(&self, line_vector_index: i32) -> i32 {
        self.get_first_item_index_in_line_index(line_vector_index)
            + self.s.line_item_counts.get(line_vector_index.max(0) as usize).copied().unwrap_or(0)
            - 1
    }

    /// `GetLineIndex(itemIndex, usesFastPathLayout = true)` (LinedFlowLayout.cpp:4753-4762):
    /// walks the complete line vector; an index past the last line maps to the last line.
    fn get_line_index_fast_path(&self, item_index: i32) -> i32 {
        let mut line_index = 0usize;
        let mut line_item_counts = 0;
        while let Some(&count) = self.s.line_item_counts.get(line_index) {
            if line_item_counts + count > item_index || line_index + 1 == self.s.line_item_counts.len() {
                break;
            }
            line_item_counts += count;
            line_index += 1;
        }
        line_index as i32
    }

    /// `EnsureItemRange` (LinedFlowLayout.cpp:2997-3052): realises without measuring.
    fn ensure_item_range(&mut self, forward: bool, begin_realized_item_index: i32, end_realized_item_index: i32) {
        if (forward && begin_realized_item_index > end_realized_item_index)
            || (!forward && begin_realized_item_index < end_realized_item_index)
        {
            return;
        }
        let mut realized_new_element = false;
        let mut realized_item_index = begin_realized_item_index;
        loop {
            if !self.realized(realized_item_index) {
                self.s.element_manager.ensure_element_realized(forward, realized_item_index);
                realized_new_element = true;
            }
            if realized_item_index == end_realized_item_index {
                break;
            }
            realized_item_index += if forward { 1 } else { -1 };
        }
        if realized_new_element && !self.uses_arrange_width_info() {
            self.invalidate_measure_timer_start(0);
        }
    }

    /// `EnsureItemRangeFastPath` (LinedFlowLayout.cpp:3055-3333): realises exactly the items of
    /// the lines crossing the realization rect.
    fn ensure_item_range_fast_path(&mut self, context: &Strong<DependencyObject>, actual_line_height: f64) {
        let new_recommended_anchor_index = Vlc::recommended_anchor_index(context);
        let item_count = self.s.item_count;
        let mut new_first_realized_item_index = 0;
        let mut new_last_realized_item_index;

        if self.s.is_virtualizing_context {
            let realization_rect = Vlc::realization_rect(context);
            let realization_rect_height = realization_rect.height;
            if realization_rect_height == 0.0 {
                return;
            }
            let line_count = self.s.line_item_counts.len() as i32;
            let line_spacing = self.line_spacing();
            let realized_lines = |engine: &Self, near: f32| match engine.get_first_and_last_displayed_line_indexes(
                f64::from(realization_rect_height),
                f64::from(near),
                line_spacing,
                actual_line_height,
                line_count,
            ) {
                (-1, _) => (0, 0),
                range => range,
            };
            let mut near_realization_rect = self.get_rounded_float(realization_rect.y);
            let (mut first_realized_line_index, mut last_realized_line_index) = realized_lines(self, near_realization_rect);
            new_first_realized_item_index = self.get_first_item_index_in_line_index(first_realized_line_index);
            new_last_realized_item_index = self.get_last_item_index_in_line_index(last_realized_line_index);

            let mut centered_around_anchor = false;
            if self.s.anchor_index != -1 || new_recommended_anchor_index != -1 {
                let anchor = if new_recommended_anchor_index == -1 { self.s.anchor_index } else { new_recommended_anchor_index };
                let anchor_line_index = self.get_line_index_fast_path(anchor);
                if anchor_line_index < first_realized_line_index || anchor_line_index > last_realized_line_index {
                    // The anchor line is disconnected: centre the realization window on it.
                    let anchor_line_near_edge = (f64::from(anchor_line_index) * (actual_line_height + line_spacing)) as f32;
                    let anchor_line_middle = (f64::from(anchor_line_near_edge) + actual_line_height / 2.0) as f32;
                    near_realization_rect = self.get_rounded_float(anchor_line_middle - realization_rect_height / 2.0);
                    centered_around_anchor = true;
                    if new_recommended_anchor_index == -1 {
                        self.s.anchor_index_retention_countdown -= 1;
                        if self.s.anchor_index_retention_countdown <= 0 {
                            self.s.anchor_index = -1;
                        }
                    } else {
                        self.s.anchor_index_retention_countdown = MAX_ANCHOR_INDEX_RETENTION_COUNT;
                        self.s.anchor_index = new_recommended_anchor_index;
                    }
                    // Keep measuring until the retention countdown reaches 0.
                    self.invalidate_measure_async();
                }
            }

            if centered_around_anchor {
                (first_realized_line_index, last_realized_line_index) = realized_lines(self, near_realization_rect);
                new_first_realized_item_index = self.get_first_item_index_in_line_index(first_realized_line_index);
                new_last_realized_item_index = self.get_last_item_index_in_line_index(last_realized_line_index);
            } else {
                self.s.anchor_index = -1;
            }
        } else {
            // Non-virtualizing: every item is realised.
            new_last_realized_item_index = item_count - 1;
        }
        let Some((first, last)) =
            bound_realized_item_range(new_first_realized_item_index, new_last_realized_item_index, item_count)
        else {
            return;
        };
        (new_first_realized_item_index, new_last_realized_item_index) = (first, last);

        let new_realized_item_count = new_last_realized_item_index - new_first_realized_item_index + 1;
        let old_first_realized_item_index = self.first_realized();
        let old_last_realized_item_index =
            if old_first_realized_item_index == -1 { -1 } else { old_first_realized_item_index + self.realized_count() - 1 };

        // Discard the first realised items fallen off the realization window.
        if old_first_realized_item_index != -1 && old_first_realized_item_index < new_first_realized_item_index {
            let start = new_first_realized_item_index.min(old_first_realized_item_index + self.realized_count()) - 1;
            self.s.element_manager.discard_elements_outside_window(false, start);
        }

        let mut first_still_realized_item_index = -1;
        let mut last_still_realized_item_index = -1;
        if old_first_realized_item_index != -1 && old_last_realized_item_index != -1 {
            if new_first_realized_item_index >= old_first_realized_item_index
                && new_first_realized_item_index <= old_last_realized_item_index
            {
                first_still_realized_item_index = new_first_realized_item_index;
                last_still_realized_item_index = old_last_realized_item_index.min(new_last_realized_item_index);
            } else if new_last_realized_item_index >= old_first_realized_item_index
                && new_last_realized_item_index <= old_last_realized_item_index
            {
                last_still_realized_item_index = new_last_realized_item_index;
                first_still_realized_item_index = old_first_realized_item_index.max(new_first_realized_item_index);
            }
        }

        let end = new_first_realized_item_index + new_realized_item_count - 1;
        if self.first_realized() != -1 && new_first_realized_item_index < self.first_realized() {
            // Items before the old first realised item.
            self.ensure_item_range(false, (old_first_realized_item_index - 1).min(end), new_first_realized_item_index);
            if first_still_realized_item_index != -1 {
                if first_still_realized_item_index > 0 && old_first_realized_item_index < first_still_realized_item_index {
                    self.ensure_item_range(true, old_first_realized_item_index, first_still_realized_item_index - 1);
                }
                if last_still_realized_item_index < end {
                    self.ensure_item_range(true, last_still_realized_item_index + 1, end);
                }
            } else if end >= old_first_realized_item_index {
                self.ensure_item_range(true, old_first_realized_item_index, end);
            }
        } else if first_still_realized_item_index != -1 {
            if first_still_realized_item_index > 0 && new_first_realized_item_index < first_still_realized_item_index {
                self.ensure_item_range(true, new_first_realized_item_index, first_still_realized_item_index - 1);
            }
            if last_still_realized_item_index < end {
                self.ensure_item_range(true, last_still_realized_item_index + 1, end);
            }
        } else {
            self.ensure_item_range(true, new_first_realized_item_index, end);
        }

        // Discard the last realised items fallen off the realization window.
        if old_last_realized_item_index != -1 && old_last_realized_item_index > new_last_realized_item_index {
            self.s.element_manager.discard_elements_outside_window(true, new_last_realized_item_index + 1);
        }
    }

    /// `MeasureItemRange` (LinedFlowLayout.cpp:6857-6903): measures realised items with their
    /// final `m_itemsInfoArrangeWidths` width.
    fn measure_item_range(&mut self, actual_line_height: f64, begin_realized_item_index: i32, end_realized_item_index: i32) {
        for realized_item_index in begin_realized_item_index..=end_realized_item_index {
            if !self.realized(realized_item_index) {
                continue;
            }
            let Some(element) = self.realized_element(realized_item_index) else {
                continue;
            };
            if let Some(arrange_width) = self.items_info_arrange_width(realized_item_index)
                && arrange_width >= 0.0
            {
                UIElement::measure(&element, size(arrange_width, actual_line_height as f32));
            }
        }
    }

    /// `MeasureOverride` (LinedFlowLayout.cpp:250-504). With no `ItemsInfoRequested` handler
    /// the regular path runs directly.
    fn measure_override(&mut self, context: &Strong<DependencyObject>, available_size: SizeF) -> SizeF {
        let available_width = available_size.width;

        if !self.s.is_virtualizing_context {
            // Hosted by a non-virtualizing panel: always a complete re-layout.
            self.fields.force_relayout.set(true);
            let new_item_count = Vlc::item_count(context);
            if !self.uses_arrange_width_info() {
                if self.s.item_count < new_item_count {
                    self.invalidate_measure_timer_start(0);
                } else if self.s.item_count > 0 && new_item_count == 0 {
                    self.invalidate_measure_timer_stop();
                }
            }
            self.s.item_count = new_item_count;
            self.unlock_items();
        }

        if self.s.measure_countdown > 1 {
            self.s.measure_countdown -= 1;
        }

        let actual_line_height_changed = self.update_actual_line_height(context, available_size);
        let actual_line_height = self.actual_line_height();
        let mut desired_width = 0.0f32;
        let mut lines_spacing = 0.0f64;
        let mut line_count = 0;

        if self.s.item_count > 0 && actual_line_height > 0.0 {
            if available_width.is_infinite() {
                reset_items_info_of(self.s);
                desired_width = self.measure_unconstrained_line(context);
                line_count = 1;
            } else {
                // With no ItemsInfoRequested handler the fast path is not even attempted.
                if has_handler(self.layout, EventIndex(EVENT_LINEDFLOWLAYOUT_ITEMSINFOREQUESTED)) {
                    if actual_line_height_changed && !self.fields.force_relayout.get() {
                        // A new line height needs a complete fast-path re-layout, with a new
                        // ItemsInfoRequested since the arrays were reset after the last one.
                        self.fields.force_relayout.set(true);
                    }
                    let (fast_line_count, fast_max_line_width, items_info) =
                        self.measure_constrained_lines_fast_path(context, available_width, actual_line_height, false);
                    line_count = fast_line_count;
                    if line_count == -1 {
                        // The info gathered by the fast path attempt often serves the regular
                        // path without a new request.
                        line_count = self.measure_constrained_lines_regular_path(
                            context,
                            items_info,
                            available_width,
                            actual_line_height,
                        );
                        if line_count == -1 {
                            // The regular path got info for the whole collection: switch.
                            let (fast_line_count, fast_max_line_width, _) =
                                self.measure_constrained_lines_fast_path(context, available_width, actual_line_height, true);
                            line_count = fast_line_count.max(0);
                            self.s.max_line_width = fast_max_line_width;
                        } else {
                            self.s.max_line_width = self.get_lines_desired_width();
                        }
                    } else {
                        self.s.max_line_width = fast_max_line_width;
                        self.exit_regular_path();
                    }
                } else {
                    if self.uses_arrange_width_info() {
                        // A prior fast path whose handler was removed.
                        self.s.items_info_arrange_widths.clear();
                    }
                    line_count = self.measure_constrained_lines_regular_path(
                        context,
                        EMPTY_ITEMS_INFO,
                        available_width,
                        actual_line_height,
                    );
                    self.s.max_line_width = self.get_lines_desired_width();
                }

                desired_width = available_width;
                let desired_extra_width = self.s.max_line_width - available_width;
                // Only account for the extra desired width beyond pixel-snapping rounding.
                if f64::from(desired_extra_width)
                    > f64::from(0.5f32 / self.s.rounding_scale_factor as f32) * self.s.average_items_per_line.1
                {
                    desired_width += desired_extra_width;
                }
            }

            lines_spacing = (f64::from(line_count) - 1.0) * self.line_spacing();

            if self.s.is_virtualizing_context && self.s.items_info_first_index == -1 {
                let first = self.first_realized();
                let last = first + self.realized_count() - 1;
                if self
                    .s
                    .aspect_ratios
                    .as_ref()
                    .is_some_and(|ratios| ratios.has_lower_weight(first, last, MAX_ASPECT_RATIO_WEIGHT))
                {
                    // Another layout lets growing weights reach the maximum.
                    self.invalidate_measure_async();
                }
            }
        } else {
            if self.s.is_virtualizing_context {
                self.s.element_manager.clear_all_realized();
            }
            self.s.element_available_widths = None;
            self.s.element_desired_widths = None;
            self.set_average_items_per_line((0.0, 0.0), true);
            self.clear_item_aspect_ratios();
            self.s.unsized_near_line_count = -1;
            self.s.unrealized_near_line_count = -1;
            self.s.max_line_width = 0.0;
            reset_items_info_of(self.s);
            self.reset_lines_info();
            self.reset_sized_lines();
        }

        self.s.previous_available_width = available_size.width;
        size(desired_width, (f64::from(line_count) * actual_line_height + lines_spacing) as f32)
    }

    /// `ArrangeConstrainedLines` (LinedFlowLayout.cpp:574-873).
    fn arrange_constrained_lines(&mut self, _context: &Strong<DependencyObject>) {
        let actual_line_height = self.actual_line_height();
        if self.s.line_item_counts.is_empty() || actual_line_height <= 0.0 {
            return;
        }
        let min_item_spacing = self.min_item_spacing() as f32;
        let line_spacing = self.line_spacing();
        let first_sized_line_index = self.s.first_sized_line_index.max(0);
        let line_count = if self.s.first_sized_line_index == -1 {
            self.s.line_item_counts.len() as i32
        } else {
            self.get_line_count(self.s.average_items_per_line.1)
        };
        let items_stretch = LinedFlowLayout::items_stretch(self.layout);
        let items_justification = LinedFlowLayout::items_justification(self.layout);

        let (first_fully_realized_line_index, first_item_in_fully_realized_line) =
            self.get_first_fully_realized_line_index();
        if first_fully_realized_line_index == -1 {
            return;
        }

        let uses_arrange_width_info = self.uses_arrange_width_info();
        let rounding = self.s.rounding_scale_factor;
        let last_sized_line_vector_index = self.s.line_item_counts.len() as i32 - 1;
        let mut sized_item_index = first_item_in_fully_realized_line;

        for sized_line_vector_index in
            (first_fully_realized_line_index - first_sized_line_index)..=last_sized_line_vector_index
        {
            let mut cumulated_offset = 0.0f32;
            let mut item_spacing = min_item_spacing;
            let line_items_count = self.s.line_item_counts[sized_line_vector_index as usize];
            let line_arrange_width = self.get_items_range_arrange_width(
                sized_item_index,
                sized_item_index + line_items_count - 1,
                uses_arrange_width_info,
            );
            let line_extra_available_width = f64::from(self.s.previous_available_width)
                - f64::from(line_arrange_width)
                - f64::from(item_spacing) * (f64::from(line_items_count) - 1.0);

            if items_stretch == ITEMS_STRETCH_NONE {
                if line_extra_available_width > 0.0 {
                    match items_justification {
                        ITEMS_JUSTIFICATION_CENTER => {
                            cumulated_offset = (line_extra_available_width / 2.0) as f32;
                        }
                        ITEMS_JUSTIFICATION_END => cumulated_offset = line_extra_available_width as f32,
                        ITEMS_JUSTIFICATION_SPACE_EVENLY => {
                            cumulated_offset =
                                (line_extra_available_width / (f64::from(line_items_count) + 1.0)) as f32;
                            item_spacing += cumulated_offset;
                        }
                        ITEMS_JUSTIFICATION_SPACE_AROUND => {
                            cumulated_offset =
                                (line_extra_available_width / f64::from(line_items_count) / 2.0) as f32;
                            item_spacing += cumulated_offset * 2.0;
                        }
                        ITEMS_JUSTIFICATION_SPACE_BETWEEN if line_items_count > 1 => {
                            item_spacing +=
                                (line_extra_available_width / (f64::from(line_items_count) - 1.0)) as f32;
                        }
                        _ => {}
                    }
                } else if line_extra_available_width < 0.0
                    && line_extra_available_width >= -0.5 / rounding * f64::from(line_items_count)
                {
                    // Pixel snapping left a small delta: distribute it over the spacings.
                    item_spacing +=
                        (line_extra_available_width / (f64::from(line_items_count) - 1.0)) as f32;
                }
            } else if line_extra_available_width != 0.0 {
                let adjusted_for_rounding =
                    line_extra_available_width.abs() <= 0.5 / rounding * f64::from(line_items_count);
                let adjusted_for_min_max_width = !adjusted_for_rounding
                    && line_extra_available_width > 0.0
                    && line_count != first_sized_line_index + sized_line_vector_index + 1;
                if adjusted_for_rounding || adjusted_for_min_max_width {
                    item_spacing +=
                        (line_extra_available_width / (f64::from(line_items_count) - 1.0)) as f32;
                }
            }

            let line_index = sized_line_vector_index + self.s.unsized_near_line_count.max(0);

            for _ in 0..line_items_count {
                if !self.realized(sized_item_index) {
                    // The unrealized area was reached.
                    return;
                }
                if let Some(element) = self.realized_element(sized_item_index) {
                    // The supplied info wins over a DesiredSize whose content failed to load.
                    let arrange_width = if uses_arrange_width_info {
                        self.items_info_arrange_width(sized_item_index).unwrap_or(0.0)
                    } else {
                        desired(&element).width
                    };
                    let element_rect = RectF {
                        x: cumulated_offset,
                        y: (f64::from(line_index) * (actual_line_height + line_spacing)) as f32,
                        width: arrange_width,
                        height: actual_line_height as f32,
                    };
                    UIElement::arrange(&element, element_rect);
                    cumulated_offset += element_rect.width + item_spacing;
                }
                sized_item_index += 1;
            }
        }
    }

    /// `ArrangeUnconstrainedLine` (LinedFlowLayout.cpp:876-916).
    fn arrange_unconstrained_line(&mut self, context: &Strong<DependencyObject>) {
        if self.actual_line_height() <= 0.0 {
            return;
        }
        let min_item_spacing = self.min_item_spacing() as f32;
        let mut cumulated_offset = 0.0f32;
        if LinedFlowLayout::items_stretch(self.layout) == ITEMS_STRETCH_NONE {
            match LinedFlowLayout::items_justification(self.layout) {
                ITEMS_JUSTIFICATION_SPACE_EVENLY => cumulated_offset = min_item_spacing,
                ITEMS_JUSTIFICATION_SPACE_AROUND => cumulated_offset = min_item_spacing / 2.0,
                _ => {}
            }
        }
        for item_index in 0..Vlc::item_count(context) {
            if let Some(element) = self.get_at(item_index) {
                let desired_size = desired(&element);
                UIElement::arrange(
                    &element,
                    RectF { x: cumulated_offset, y: 0.0, width: desired_size.width, height: desired_size.height },
                );
                cumulated_offset += desired_size.width + min_item_spacing;
            }
        }
    }

    /// `ElementManager::GetAt`, with an out-of-range realised index giving no element.
    fn get_at(&mut self, index: i32) -> Option<Strong<DependencyObject>> {
        if index < 0 || index >= self.realized_count() {
            return None;
        }
        self.s.element_manager.get_at(index)
    }

    /// `GetFirstFullyRealizedLineIndex` (LinedFlowLayout.cpp:3777-3810): (line, first item).
    fn get_first_fully_realized_line_index(&self) -> (i32, i32) {
        let first_realized_item_index = if self.s.is_virtualizing_context { self.first_realized() } else { 0 };
        if first_realized_item_index == -1 {
            return (-1, -1);
        }
        let mut sized_item_index = self.s.first_sized_item_index.max(0);
        let mut sized_line_index = self.s.first_sized_line_index.max(0);
        let mut sized_line_vector_index = 0usize;
        while sized_item_index < first_realized_item_index {
            let Some(&count) = self.s.line_item_counts.get(sized_line_vector_index) else {
                return (-1, -1);
            };
            sized_item_index += count;
            sized_line_index += 1;
            sized_line_vector_index += 1;
        }
        (sized_line_index, sized_item_index)
    }

    /// `GetItemsRangeArrangeWidth` (LinedFlowLayout.cpp:4670-4703).
    fn get_items_range_arrange_width(
        &mut self,
        begin_sized_item_index: i32,
        end_sized_item_index: i32,
        uses_arrange_width_info: bool,
    ) -> f32 {
        let mut cumulated_arrange_width = 0.0f32;
        for sized_item_index in begin_sized_item_index..=end_sized_item_index {
            if uses_arrange_width_info {
                // The supplied info, consistent with ArrangeConstrainedLines.
                cumulated_arrange_width += self.items_info_arrange_width(sized_item_index).unwrap_or(0.0);
            } else if self.realized(sized_item_index)
                && let Some(element) = self.realized_element(sized_item_index)
            {
                cumulated_arrange_width += desired(&element).width;
            }
        }
        cumulated_arrange_width
    }

    /// `GetLinesDesiredWidth` (LinedFlowLayout.cpp:4829-4893): the widest sized line with items
    /// info, else the widest frozen line.
    fn get_lines_desired_width(&mut self) -> f32 {
        if self.s.first_frozen_line_index == -1 {
            return 0.0;
        }
        // With items info the sized lines count, otherwise only the frozen ones.
        let uses_arrange_width_info = self.uses_arrange_width_info();
        let min_item_spacing = self.min_item_spacing() as f32;
        let (first_line_index, last_line_index, mut item_index) = if uses_arrange_width_info {
            (self.s.first_sized_line_index, self.s.last_sized_line_index, self.s.first_sized_item_index)
        } else {
            (self.s.first_frozen_line_index, self.s.last_frozen_line_index, self.s.first_frozen_item_index)
        };
        let mut max_line_width = 0.0f32;
        for line_index in first_line_index..=last_line_index {
            let line_items_count = self
                .s
                .line_item_counts
                .get((line_index - self.s.first_sized_line_index) as usize)
                .copied()
                .unwrap_or(0);
            let mut line_width = 0.0f32;
            for line_item_index in 0..line_items_count {
                let item_width = if uses_arrange_width_info {
                    self.items_info_arrange_width(item_index).unwrap_or(0.0)
                } else if self.realized(item_index) {
                    self.realized_element(item_index).map_or(0.0, |element| desired(&element).width)
                } else {
                    0.0
                };
                if line_item_index > 0 {
                    line_width += min_item_spacing;
                }
                line_width += item_width;
                item_index += 1;
            }
            max_line_width = max_line_width.max(line_width);
        }
        max_line_width
    }

    /// `GetLineCount` (LinedFlowLayout.cpp:4717-4734).
    fn get_line_count(&self, average_items_per_line: f64) -> i32 {
        if self.s.item_count == 0 {
            return 0;
        }
        get_line_index_from_average_items_per_line(self.s.item_count - 1, average_items_per_line) + 1
    }

    /// `GetLineIndex(itemIndex, usesFastPathLayout = false)` (LinedFlowLayout.cpp:4737-4813).
    fn get_line_index(&self, item_index: i32) -> i32 {
        if item_index == 0 {
            return 0;
        }
        if let Some(&line_index) = self.s.locked_item_indexes.get(&item_index) {
            return line_index;
        }
        let s = &*self.s;
        let mut sized_item_index = s.first_sized_item_index;
        let sized_item_count = s.last_sized_item_index - s.first_sized_item_index + 1;
        let sized_line_vector_count = s.line_item_counts.len() as i32;
        if sized_item_index != -1
            && item_index >= sized_item_index
            && item_index < sized_item_index + sized_item_count
            && s.last_sized_line_index - s.first_sized_line_index + 1 == sized_line_vector_count
        {
            let mut sized_line_vector_index = 0;
            while sized_line_vector_index < sized_line_vector_count - 1
                && sized_item_index + s.line_item_counts[sized_line_vector_index as usize] - 1 < item_index
            {
                sized_item_index += s.line_item_counts[sized_line_vector_index as usize];
                sized_line_vector_index += 1;
            }
            s.first_sized_line_index + sized_line_vector_index
        } else {
            get_line_index_from_average_items_per_line(item_index, s.average_items_per_line.1)
        }
    }

    /// `GetFrozenLineIndexFromFrozenItemIndex` (LinedFlowLayout.cpp:3829-3860): the line of a
    /// frozen item, walking the sized line counts from the first frozen line. -1 when the item
    /// is outside the frozen range (WinUI MUX_ASSERTs the preconditions).
    fn get_frozen_line_index_from_frozen_item_index(&self, frozen_item_index: i32) -> i32 {
        let s = &*self.s;
        if s.first_sized_line_index == -1
            || s.last_sized_line_index == -1
            || s.first_frozen_line_index == -1
            || s.last_frozen_line_index == -1
            || s.first_frozen_item_index == -1
            || frozen_item_index < s.first_frozen_item_index
            || frozen_item_index > s.last_frozen_item_index
        {
            return -1;
        }
        let mut frozen_item_vector_index = frozen_item_index - s.first_frozen_item_index;
        let first_line_vector_index = s.first_frozen_line_index - s.first_sized_line_index;
        let last_line_vector_index = s.last_frozen_line_index - s.first_sized_line_index;
        for frozen_line_vector_index in first_line_vector_index..=last_line_vector_index {
            if frozen_line_vector_index < 0 {
                continue;
            }
            let Some(&line_items_count) = s.line_item_counts.get(frozen_line_vector_index as usize) else {
                break;
            };
            if frozen_item_vector_index < line_items_count {
                return frozen_line_vector_index + s.first_sized_line_index;
            }
            frozen_item_vector_index -= line_items_count;
        }
        -1
    }

    /// `GetItemLineIndex` (LinedFlowLayout.cpp:3900-3920): the line a realised element sits
    /// on, or -1 when it is not among the sized items.
    #[allow(dead_code)] // no caller in WinUI's LinedFlowLayout.cpp either; kept so every release-build method is ported
    fn get_item_line_index(&mut self, element: &DependencyObject) -> i32 {
        let sized_line_vector_count = self.s.line_item_counts.len() as i32;
        let mut sized_item_index = self.s.first_sized_item_index;
        for sized_line_vector_index in 0..sized_line_vector_count {
            let line_items_count = self.s.line_item_counts[sized_line_vector_index as usize];
            for _ in 0..line_items_count {
                if self.realized(sized_item_index)
                    && self
                        .realized_element(sized_item_index)
                        .is_some_and(|realized| std::ptr::eq(&*realized, element))
                {
                    return sized_line_vector_index + self.s.first_sized_line_index;
                }
                sized_item_index += 1;
            }
        }
        -1
    }

    /// `GetFirstAndLastDisplayedLineIndexes` (LinedFlowLayout.cpp:3659-3774) with no padding:
    /// (-1, -1) when no line is displayed.
    fn get_first_and_last_displayed_line_indexes(
        &self,
        scroll_viewport: f64,
        scroll_offset: f64,
        line_spacing: f64,
        actual_line_height: f64,
        line_count: i32,
    ) -> (i32, i32) {
        let line_height = actual_line_height + line_spacing;
        if line_height == 0.0 || scroll_viewport == 0.0 || line_count <= 0 {
            return (-1, -1);
        }
        let lines_spacing = (f64::from(line_count) - 1.0) * line_spacing;
        let scroll_extent = f64::from(line_count) * actual_line_height + lines_spacing;
        let max_scroll_offset = (scroll_extent - scroll_viewport).max(0.0);
        let line_spacing_portion = line_spacing / line_height;
        let mut scroll_offset = max_scroll_offset.min(scroll_offset);
        if scroll_offset.abs() < OFFSET_EQUALITY_EPSILON {
            scroll_offset = 0.0;
        }
        let mut near_displayed = scroll_offset;
        let mut far_displayed = scroll_offset + scroll_viewport;
        if !(far_displayed > 0.0 && near_displayed < scroll_extent) {
            return (-1, -1);
        }
        near_displayed = near_displayed.max(0.0);
        far_displayed = far_displayed.min(scroll_extent);

        let fractional_first = near_displayed / line_height;
        let rounded_first = fractional_first as i32;
        // A portion before the first item smaller than the line spacing is ignored.
        let first = if f64::from(rounded_first) + 1.0 - fractional_first <= line_spacing_portion
            && rounded_first + 1 < line_count
        {
            rounded_first + 1
        } else {
            rounded_first
        };
        let fractional_last = (far_displayed + line_spacing) / line_height;
        let rounded_last = fractional_last as i32;
        let last = if fractional_last - f64::from(rounded_last) <= line_spacing_portion {
            (rounded_last - 1).max(0)
        } else {
            rounded_last
        };
        if first > last { (-1, -1) } else { (first, last) }
    }

    /// `UpdateActualLineHeight` (LinedFlowLayout.cpp:7521-7584). Returns whether it changed.
    fn update_actual_line_height(&mut self, context: &Strong<DependencyObject>, available_size: SizeF) -> bool {
        let line_height = LinedFlowLayout::line_height(self.layout);
        let old_actual_line_height = self.actual_line_height();
        let mut new_actual_line_height = 0.0;
        if line_height.is_nan() {
            if Vlc::item_count(context) > 0 {
                let mut desired_height = -1.0f32;
                if old_actual_line_height != 0.0
                    && self.realized(0)
                    && let Some(element) = self.realized_element(0)
                {
                    let size =
                        self.get_desired_size_for_available_size(0, &element, available_size, old_actual_line_height);
                    desired_height = size.height;
                    if desired_height != -1.0 {
                        new_actual_line_height = f64::from(desired_height);
                    }
                }
                if desired_height == -1.0
                    && let Some(element) =
                        Vlc::get_or_create_element_at_with_options(context, 0, ELEMENT_REALIZATION_FORCE_CREATE)
                {
                    // WinUI does not recycle this element (Bug 41896454).
                    UIElement::measure(&element, available_size);
                    new_actual_line_height = f64::from(desired(&element).height);
                }
            }
        } else {
            new_actual_line_height = line_height;
        }
        if old_actual_line_height != new_actual_line_height {
            let _ = self.layout.set_value_internal(
                PropertyIndex(PROP_LINEDFLOWLAYOUT_ACTUALLINEHEIGHT),
                Value::F64(new_actual_line_height),
            );
            return true;
        }
        false
    }

    /// `GetDesiredSizeForAvailableSize` (LinedFlowLayout.cpp:3590-3657): measures with
    /// `available_size`, then restores the recorded width; (-1, -1) with nothing recorded.
    fn get_desired_size_for_available_size(
        &self,
        item_index: i32,
        element: &Strong<DependencyObject>,
        available_size: SizeF,
        actual_line_height_to_restore: f64,
    ) -> SizeF {
        let mut measure_width_to_restore = 0.0f32;
        if let Some(arrange_width) = self.items_info_arrange_width(item_index) {
            if arrange_width < 0.0 {
                // No arrange width recorded yet: the measure could not be undone.
                return size(-1.0, -1.0);
            }
            measure_width_to_restore = arrange_width;
        } else if let (Some(available), Some(desired_widths)) =
            (self.s.element_available_widths.as_ref(), self.s.element_desired_widths.as_ref())
        {
            let key = key_of(element);
            match available.get(&key).or_else(|| desired_widths.get(&key)) {
                Some((_, width)) => measure_width_to_restore = *width,
                None => return size(-1.0, -1.0),
            }
        }
        UIElement::measure(element, available_size);
        let desired_size = desired(element);
        UIElement::measure(element, size(measure_width_to_restore, actual_line_height_to_restore as f32));
        desired_size
    }

    /// `UpdateRoundingScaleFactor` (LinedFlowLayout.cpp:7819-7832).
    fn update_rounding_scale_factor(&mut self, element: &Strong<DependencyObject>) {
        self.s.rounding_scale_factor =
            UIElement::xaml_root(element).map_or(1.0, |root| f64::from(root.rasterization_scale() as f32));
    }

    /// `MeasureUnconstrainedLine` (LinedFlowLayout.cpp:6978-7042).
    fn measure_unconstrained_line(&mut self, _context: &Strong<DependencyObject>) -> f32 {
        let actual_line_height = self.actual_line_height() as f32;
        let measure_available_size = size(f32::INFINITY, actual_line_height);
        let mut desired_width = 0.0f32;
        let mut is_newly_realized_element_measured_with_min_width = false;
        for item_index in 0..self.s.item_count {
            let mut is_element_newly_realized = false;
            if self.s.is_virtualizing_context && !self.realized(item_index) {
                self.s.element_manager.ensure_element_realized(true, item_index);
                is_element_newly_realized = true;
            }
            if let Some(element) = self.get_at(item_index) {
                UIElement::measure(&element, measure_available_size);
                if let Some(min_width) = min_width_of(&element) {
                    let min_width = min_width as f32;
                    if desired(&element).width == min_width {
                        // Stretch the item to its MinWidth.
                        UIElement::measure(&element, size(min_width, actual_line_height));
                        if is_element_newly_realized {
                            is_newly_realized_element_measured_with_min_width = true;
                        }
                    }
                }
                desired_width += desired(&element).width;
            }
        }
        if is_newly_realized_element_measured_with_min_width {
            self.invalidate_measure_timer_start(0);
        }
        let snapped = snap_average_items_per_line(self.s.average_items_per_line.0, f64::from(self.s.item_count));
        self.set_average_items_per_line(snapped, true);
        if self.s.item_count > 0 {
            desired_width += (f64::from(self.s.item_count - 1) * self.min_item_spacing()) as f32;
        }
        desired_width
    }

    /// `EnsureItemAspectRatios` + `EnsureAndResizeItemAspectRatios` (LinedFlowLayout.cpp:
    /// 2937-2958): storage for about 10 viewports of items.
    fn ensure_and_resize_item_aspect_ratios(&mut self, scroll_viewport: f64, actual_line_height: f64, line_spacing: f64) {
        const SCROLL_VIEWPORT_COUNT: f64 = 10.0;
        const MIN_ITEMS_PER_SCROLL_VIEWPORT: f64 = 20.0;
        let s = &mut *self.s;
        let reference_item_index = (s.last_sized_item_index - s.first_sized_item_index) / 2;
        let lines_per_scroll_viewport = scroll_viewport / (actual_line_height + line_spacing);
        let average_items_per_scroll_viewport =
            MIN_ITEMS_PER_SCROLL_VIEWPORT.max(lines_per_scroll_viewport * s.average_items_per_line.1);
        let storage_size = ((average_items_per_scroll_viewport * SCROLL_VIEWPORT_COUNT) as i32)
            .max(s.last_sized_item_index - s.first_sized_item_index + 1)
            .min(s.item_count);
        s.aspect_ratios
            .get_or_insert_with(LinedFlowLayoutItemAspectRatios::new)
            .resize(storage_size.max(1), reference_item_index.max(0));
    }

    /// `GetAverageAspectRatio` (LinedFlowLayout.cpp:3452-3471).
    fn get_average_aspect_ratio(&self, available_width: f32, actual_line_height: f64) -> f64 {
        if self.s.aspect_ratios.as_ref().is_none_or(LinedFlowLayoutItemAspectRatios::is_empty) {
            if self.s.average_items_per_line.1 == 0.0 || actual_line_height == 0.0 {
                return 1.0;
            }
            return f64::from(available_width) / self.s.average_items_per_line.1 / actual_line_height;
        }
        self.get_average_aspect_ratio_from_storage()
    }

    /// `GetAverageAspectRatioFromStorage` (LinedFlowLayout.cpp:3474-3490): items outside the
    /// realised range count only at the maximum weight.
    fn get_average_aspect_ratio_from_storage(&self) -> f64 {
        let Some(ratios) = self.s.aspect_ratios.as_ref().filter(|ratios| !ratios.is_empty()) else {
            return 1.0;
        };
        let first = if self.s.is_virtualizing_context { self.first_realized() } else { 0 };
        let last = first + self.realized_count() - 1;
        let average = ratios.get_average_aspect_ratio(first, last, MAX_ASPECT_RATIO_WEIGHT);
        if average == 0.0 { 1.0 } else { f64::from(average) }
    }

    /// `GetAverageItemsPerLine` (LinedFlowLayout.cpp:3492-3559).
    fn get_average_items_per_line(&mut self, available_width: f32) -> (f64, f64) {
        let min_item_spacing = self.min_item_spacing();
        let actual_line_height = self.actual_line_height();
        // During initial loading the average aspect ratio is kept no lower than 1.5, 1.25, 1.0.
        let min_average_item_aspect_ratio = f64::from(self.s.measure_countdown) * 0.25 + 0.5;
        let mut average_width = if self.s.aspect_ratios.as_ref().is_some_and(|ratios| !ratios.is_empty()) {
            let mut average_item_aspect_ratio = self.get_average_aspect_ratio_from_storage();
            if self.s.items_info_first_index == -1
                && self.s.measure_countdown > 1
                && average_item_aspect_ratio < min_average_item_aspect_ratio
            {
                average_item_aspect_ratio = min_average_item_aspect_ratio;
                // A later pass with a lower countdown stops the adjustment.
                self.invalidate_measure_async();
            }
            average_item_aspect_ratio * actual_line_height
        } else {
            min_average_item_aspect_ratio * actual_line_height
        };
        // minItemSpacing is over-counted once for the last item, and compensated below.
        average_width = (average_width + min_item_spacing).max(1.0);
        let average_items_per_line_raw =
            ((f64::from(available_width) + min_item_spacing) / average_width).max(1.0);
        snap_average_items_per_line(self.s.average_items_per_line.0, average_items_per_line_raw)
    }

    /// `GetRealizationRectHeightDeficit` (LinedFlowLayout.cpp:5016-5042).
    fn get_realization_rect_height_deficit(&self, context: &Strong<DependencyObject>, actual_line_height: f64, line_spacing: f64) -> f32 {
        const MINIMUM_CACHE_LENGTH: f32 = 2.0;
        const MINIMUM_CACHE_LINE_COUNT: f32 = 4.0;
        let realization_rect_height = Vlc::realization_rect(context).height;
        let line_height = (actual_line_height + line_spacing) as f32;
        let scroll_viewport = Vlc::visible_rect(context).height;
        let deficit = ((MINIMUM_CACHE_LENGTH + 1.0) * scroll_viewport - realization_rect_height).max(0.0);
        deficit.max((MINIMUM_CACHE_LENGTH + 1.0) * MINIMUM_CACHE_LINE_COUNT * line_height - realization_rect_height)
    }

    /// `GetSizedItemsRectHeight` (LinedFlowLayout.cpp:5087-5102): 5 viewports and 20 lines.
    fn get_sized_items_rect_height(&self, context: &Strong<DependencyObject>, actual_line_height: f64, line_spacing: f64) -> f32 {
        const MINIMUM_CACHE_LENGTH: f32 = 4.0;
        const MINIMUM_CACHE_LINE_COUNT: f32 = 4.0;
        let sized_items_rect_height = (MINIMUM_CACHE_LENGTH + 1.0) * Vlc::visible_rect(context).height;
        sized_items_rect_height
            .max((MINIMUM_CACHE_LENGTH + 1.0) * MINIMUM_CACHE_LINE_COUNT * (actual_line_height + line_spacing) as f32)
    }

    /// `LineItemsCountTotal`.
    fn line_items_count_total(&self) -> i32 {
        self.s.line_item_counts.iter().sum()
    }

    /// `MeasureConstrainedLinesRegularPath` (LinedFlowLayout.cpp:6026-6252): the line count, or
    /// -1 when the `ItemsInfoRequested` handler covered the whole collection and the fast path
    /// must be engaged.
    fn measure_constrained_lines_regular_path(
        &mut self,
        context: &Strong<DependencyObject>,
        items_info: ItemsInfo,
        available_width: f32,
        actual_line_height: f64,
    ) -> i32 {
        let line_spacing = self.line_spacing();
        let line_height = actual_line_height + line_spacing;
        let new_recommended_anchor_index = Vlc::recommended_anchor_index(context);
        let scroll_viewport = f64::from(Vlc::visible_rect(context).height);
        let mut line_count;
        let mut line_index_approximation_cache = 0;

        loop {
            let realization_rect = Vlc::realization_rect(context);
            let mut near_realization_rect = self.get_rounded_float(realization_rect.y);
            let mut far_realization_rect = near_realization_rect + realization_rect.height;
            let mut realization_rect_height = 0.0f32;
            let mut scroll_offset = 0.0f64;

            if self.s.is_virtualizing_context {
                let realization_rect_height_deficit = self
                    .get_realization_rect_height_deficit(context, actual_line_height, line_spacing)
                    / 2.0
                    / self.s.measure_countdown as f32
                    + (f64::from(line_index_approximation_cache) * line_height) as f32;
                let inflated_near = near_realization_rect - realization_rect_height_deficit;
                let inflated_far = far_realization_rect + realization_rect_height_deficit;
                let mut centered_around_anchor = false;

                if self.s.anchor_index != -1 || new_recommended_anchor_index != -1 {
                    let anchor = if new_recommended_anchor_index == -1 {
                        self.s.anchor_index
                    } else {
                        new_recommended_anchor_index
                    };
                    let anchor_line_index = self.get_line_index(anchor);
                    let anchor_line_near_edge = (f64::from(anchor_line_index) * line_height) as f32;
                    if f64::from(anchor_line_near_edge) - 2.0 * actual_line_height - line_spacing
                        <= f64::from(inflated_near)
                        || f64::from(anchor_line_near_edge) + line_height >= f64::from(inflated_far)
                    {
                        // The anchor would not be realised: centre a non-inflated rect on its line.
                        let anchor_line_middle = (f64::from(anchor_line_near_edge) + actual_line_height / 2.0) as f32;
                        realization_rect_height = far_realization_rect - near_realization_rect;
                        near_realization_rect = self.get_rounded_float(anchor_line_middle - realization_rect_height / 2.0);
                        far_realization_rect = near_realization_rect + realization_rect_height;
                        scroll_offset = (f64::from(anchor_line_middle) - scroll_viewport / 2.0).max(0.0);
                        centered_around_anchor = true;

                        if new_recommended_anchor_index == -1 {
                            self.s.anchor_index_retention_countdown -= 1;
                            if self.s.anchor_index_retention_countdown <= 0 {
                                self.s.anchor_index = -1;
                            }
                        } else {
                            self.s.anchor_index_retention_countdown = MAX_ANCHOR_INDEX_RETENTION_COUNT;
                            self.s.anchor_index = new_recommended_anchor_index;
                        }
                        // Keep measuring until the retention countdown reaches 0.
                        self.invalidate_measure_async();
                    }
                }

                if !centered_around_anchor {
                    self.s.anchor_index = -1;
                    near_realization_rect = inflated_near;
                    far_realization_rect = inflated_far;
                    realization_rect_height = far_realization_rect - near_realization_rect;
                    scroll_offset = f64::from(Vlc::visible_rect(context).y);
                }

                let clamped_near = f64::from(near_realization_rect).max(0.0);
                self.s.unrealized_near_line_count = (clamped_near / line_height) as i32;
            } else {
                // All lines are realised in non-virtualizing mode.
                self.s.unrealized_near_line_count = 0;
            }

            if self.s.average_items_per_line.1 == 0.0 {
                let average = self.get_average_items_per_line(available_width);
                self.set_average_items_per_line(average, true);
            }

            let mut processed: Vec<f64> = Vec::new();
            let mut force_relayout = false;
            if self.fields.force_relayout.get() {
                force_relayout = true;
                self.fields.force_relayout.set(false);
            } else if self.s.previous_available_width != available_width {
                // The width of the owning control changed.
                force_relayout = true;
            }

            loop {
                processed.push(self.s.average_items_per_line.1);
                let mut new_average = (self.s.average_items_per_line.0, 0.0);
                line_count = self.measure_constrained_lines(
                    context,
                    &processed,
                    items_info,
                    force_relayout,
                    available_width,
                    near_realization_rect,
                    far_realization_rect,
                    scroll_viewport,
                    scroll_offset,
                    actual_line_height,
                    &mut new_average,
                );
                if line_count == -1 {
                    // Ratios for the entire collection: the fast path takes over.
                    return -1;
                }

                if new_average.1 == self.s.average_items_per_line.1 {
                    // Guaranteed to end the loop: a value is never processed twice.
                    force_relayout = false;
                } else {
                    let old_average = self.s.average_items_per_line;
                    self.set_average_items_per_line(new_average, true);
                    if self.s.is_virtualizing_context {
                        // Approximate the new offset from the old and new averages; scroll
                        // anchoring corrects it.
                        line_count = self.get_line_count(self.s.average_items_per_line.1);
                        let lines_spacing = (f64::from(line_count) - 1.0) * line_spacing;
                        let scroll_extent = f64::from(line_count) * actual_line_height + lines_spacing;
                        let max_scroll_offset = (scroll_extent - scroll_viewport).max(0.0);
                        let new_scroll_offset = max_scroll_offset
                            .min(self.get_rounded_double(scroll_offset * old_average.1 / new_average.1));
                        near_realization_rect = self.get_rounded_double(
                            f64::from(near_realization_rect) + new_scroll_offset - scroll_offset,
                        ) as f32;
                        far_realization_rect = near_realization_rect + realization_rect_height;
                        let clamped_near = f64::from(near_realization_rect).max(0.0);
                        self.s.unrealized_near_line_count = (clamped_near / line_height) as i32;
                        scroll_offset = new_scroll_offset;
                    }
                    force_relayout = true;
                }
                if !force_relayout {
                    break;
                }
            }

            let is_disconnected_anchor_virtualized =
                new_recommended_anchor_index != -1 && !self.realized(new_recommended_anchor_index);
            // The cache grows a line per attempt; bounded by the item count (T-07-47).
            if is_disconnected_anchor_virtualized && line_index_approximation_cache < self.s.item_count {
                line_index_approximation_cache += 1;
            } else {
                break;
            }
        }
        // Clear the arrays collected from the ItemsInfoRequested handler.
        self.reset_items_info_for_fast_path();
        line_count
    }

    /// `MeasureConstrainedLines` (LinedFlowLayout.cpp:6260-6857).
    #[allow(clippy::too_many_arguments)]
    fn measure_constrained_lines(
        &mut self,
        context: &Strong<DependencyObject>,
        average_items_per_line_processed: &[f64],
        items_info: ItemsInfo,
        force_relayout: bool,
        available_width: f32,
        near_realization_rect: f32,
        far_realization_rect: f32,
        scroll_viewport: f64,
        scroll_offset: f64,
        actual_line_height: f64,
        new_average_items_per_line: &mut (f64, f64),
    ) -> i32 {
        *new_average_items_per_line = self.s.average_items_per_line;
        let line_count = self.get_line_count(self.s.average_items_per_line.1);
        if self.s.unrealized_near_line_count >= line_count {
            self.reset_lines_info();
            self.reset_sized_lines();
            return line_count;
        }

        let line_spacing = self.line_spacing();
        let line_height = actual_line_height + line_spacing;
        let lines_spacing = if line_count == 0 { 0.0 } else { (f64::from(line_count) - 1.0) * line_spacing };
        let lines_height = f64::from(line_count) * actual_line_height + lines_spacing;
        let clamped_far_realization_rect = f64::from(far_realization_rect).min(lines_height).max(0.0);
        let unrealized_far_line_count = ((lines_height - clamped_far_realization_rect) / line_height) as i32;
        let realized_line_count = line_count - self.s.unrealized_near_line_count - unrealized_far_line_count;
        if realized_line_count <= 0 {
            self.reset_lines_info();
            self.reset_sized_lines();
            return line_count;
        }

        // The rect holding the unrealised sized and the realised items.
        let sized_items_rect_height = self.get_sized_items_rect_height(context, actual_line_height, line_spacing);
        let realization_rect_height_deficit =
            (sized_items_rect_height - far_realization_rect + near_realization_rect).max(0.0);
        let near_sized_items_rect = near_realization_rect - realization_rect_height_deficit / 2.0;
        let far_sized_items_rect = far_realization_rect + realization_rect_height_deficit / 2.0;
        let clamped_near_sized_items_rect = f64::from(near_sized_items_rect).max(0.0);
        self.s.unsized_near_line_count = (clamped_near_sized_items_rect / line_height) as i32;
        let clamped_far_sized_items_rect = f64::from(far_sized_items_rect).min(lines_height).max(0.0);
        let unsized_far_line_count = ((lines_height - clamped_far_sized_items_rect) / line_height) as i32;
        let sized_line_count = line_count - self.s.unsized_near_line_count - unsized_far_line_count;

        let old_first_realized_data_index = self.first_realized();
        let old_last_realized_data_index = if old_first_realized_data_index == -1 {
            -1
        } else {
            old_first_realized_data_index + self.realized_count() - 1
        };
        let old_first_sized_item_index = self.s.first_sized_item_index;
        let old_last_sized_item_index = self.s.last_sized_item_index;
        let old_first_sized_line_index = self.s.first_sized_line_index;
        let old_last_sized_line_index = self.s.last_sized_line_index;
        let old_first_items_info_index = self.s.items_info_first_index;
        let old_last_items_info_index = if old_first_items_info_index == -1 {
            -1
        } else {
            old_first_items_info_index + self.s.items_info_desired_aspect_ratios.len() as i32 - 1
        };

        self.s.first_sized_line_index = self.s.unsized_near_line_count;
        self.s.last_sized_line_index = self.s.unsized_near_line_count + sized_line_count - 1;

        let mut old_line_item_counts: Vec<i32> =
            if force_relayout { Vec::new() } else { self.s.line_item_counts.clone() };
        let old_element_available_widths = self.s.element_available_widths.replace(WidthMap::new());
        let old_element_desired_widths = self.s.element_desired_widths.replace(WidthMap::new());

        self.ensure_line_item_counts(sized_line_count);
        let mut first_still_sized_line_index = -1;
        let mut last_still_sized_line_index = -1;
        let mut first_still_sized_item_index = -1;
        let mut last_still_sized_item_index = -1;
        let mut first_still_realized_item_index = -1;
        let mut last_still_realized_item_index = -1;

        let (first_sized_line, last_sized_line) = (self.s.first_sized_line_index, self.s.last_sized_line_index);
        if !force_relayout && !old_line_item_counts.is_empty() {
            if first_sized_line >= old_first_sized_line_index && first_sized_line <= old_last_sized_line_index {
                first_still_sized_line_index = first_sized_line;
                last_still_sized_line_index = old_last_sized_line_index.min(last_sized_line);
            }
            if last_sized_line >= old_first_sized_line_index && last_sized_line <= old_last_sized_line_index {
                last_still_sized_line_index = last_sized_line;
                first_still_sized_line_index = old_first_sized_line_index.max(first_sized_line);
            }
            if first_sized_line <= old_first_sized_line_index && last_sized_line >= old_last_sized_line_index {
                first_still_sized_line_index = old_first_sized_line_index;
                last_still_sized_line_index = old_last_sized_line_index;
            }
            if first_still_sized_line_index != -1 {
                // Old lines that stay sized keep their item counts.
                let old_first_line_vector_index =
                    old_first_sized_line_index.max(first_sized_line) - old_first_sized_line_index;
                let old_last_line_vector_index =
                    old_last_sized_line_index.min(last_sized_line) - old_first_sized_line_index;
                first_still_sized_item_index = old_first_sized_item_index
                    + old_line_item_counts[..old_first_line_vector_index as usize].iter().sum::<i32>();
                last_still_sized_item_index = first_still_sized_item_index;
                for line_vector_index in old_first_line_vector_index..=old_last_line_vector_index {
                    let target =
                        first_still_sized_line_index - first_sized_line + line_vector_index - old_first_line_vector_index;
                    self.s.line_item_counts[target as usize] = old_line_item_counts[line_vector_index as usize];
                    last_still_sized_item_index += old_line_item_counts[line_vector_index as usize];
                }
                last_still_sized_item_index -= 1;
            }
        }

        let mut sized_item_count = 0;
        let average = self.s.average_items_per_line.1;
        let item_count = self.s.item_count;
        if self.s.is_virtualizing_context {
            // How many items fill the sized rect.
            if first_still_sized_line_index != -1
                && first_still_sized_line_index == first_sized_line
                && last_still_sized_line_index == last_sized_line
            {
                sized_item_count = self.line_items_count_total();
            } else if first_still_sized_line_index != -1
                && first_sized_line == 0
                && last_still_sized_line_index == last_sized_line
            {
                sized_item_count = self.line_items_count_total() + first_still_sized_item_index;
            } else if self.s.unsized_near_line_count + sized_line_count < line_count {
                sized_item_count = (f64::from(sized_line_count) * average).round() as i32;
                if first_still_sized_line_index != -1 && first_sized_line == 0 {
                    sized_item_count = sized_item_count.max(old_last_sized_item_index - old_first_sized_item_index + 1);
                }
                sized_item_count = sized_item_count.min(item_count);
            }
        }

        let mut unsized_near_item_count = 0;
        if first_still_sized_line_index != -1 {
            if first_sized_line != 0 {
                unsized_near_item_count = first_still_sized_item_index;
                if old_first_sized_line_index > first_sized_line {
                    if sized_item_count == 0 {
                        unsized_near_item_count -= unsized_near_item_count.min(
                            (f64::from(old_first_sized_line_index - first_sized_line) * average).round() as i32,
                        );
                    } else {
                        let new_sized_item_count = sized_item_count - self.line_items_count_total();
                        let new_near_sized_line_count = old_first_sized_line_index - first_sized_line;
                        let new_far_sized_line_count = (last_sized_line - old_last_sized_line_index).max(0);
                        if unsized_near_item_count < self.s.unsized_near_line_count + new_sized_item_count
                            || new_sized_item_count < new_near_sized_line_count + new_far_sized_line_count
                        {
                            // Complete re-layout.
                            self.ensure_line_item_counts(sized_line_count);
                            first_still_sized_line_index = -1;
                            last_still_sized_line_index = -1;
                            first_still_sized_item_index = -1;
                            last_still_sized_item_index = -1;
                            old_line_item_counts.clear();
                            unsized_near_item_count =
                                (f64::from(self.s.unsized_near_line_count) * average).round() as i32;
                        } else {
                            // New near and far sized items are proportional to the new lines.
                            let new_near_sized_item_count = new_near_sized_line_count.max(
                                new_near_sized_line_count * new_sized_item_count
                                    / (new_near_sized_line_count + new_far_sized_line_count),
                            );
                            unsized_near_item_count -= new_near_sized_item_count;
                        }
                    }
                } else if unsized_near_item_count + sized_item_count + unsized_far_line_count > item_count {
                    sized_item_count = item_count - unsized_near_item_count - unsized_far_line_count;
                }
            }
        } else if self.s.is_virtualizing_context {
            unsized_near_item_count = (f64::from(self.s.unsized_near_line_count) * average).round() as i32;
        }
        // Keep at least one item per unsized line and leave an item to size (defensive: WinUI
        // asserts these).
        unsized_near_item_count = unsized_near_item_count.clamp(self.s.unsized_near_line_count.min(item_count - 1), item_count - 1);

        if self.s.unsized_near_line_count + sized_line_count == line_count {
            sized_item_count = item_count - unsized_near_item_count;
        }
        sized_item_count = sized_item_count.clamp(1, item_count - unsized_near_item_count);

        self.s.first_sized_item_index = unsized_near_item_count;
        self.s.last_sized_item_index = unsized_near_item_count + sized_item_count - 1;

        self.ensure_and_resize_item_aspect_ratios(scroll_viewport, actual_line_height, line_spacing);

        if self.s.is_virtualizing_context
            && self.update_items_info(items_info, old_first_items_info_index, old_last_items_info_index)
        {
            // Ratios for the entire collection: leave the regular path for the fast one.
            self.exit_regular_path();
            return -1;
        }

        let (unrealized_near_item_count, realized_item_count) = if !self.s.is_virtualizing_context
            || (self.s.items_info_desired_aspect_ratios.len() as i32) < sized_item_count
        {
            // No info for every sized item (or no virtualization): realise all the sized items.
            (unsized_near_item_count, sized_item_count)
        } else {
            self.get_realized_items_from_sized_items(realized_line_count, line_count)
        };

        if first_still_sized_line_index != -1 {
            let new_first = unrealized_near_item_count;
            let new_last = new_first + realized_item_count - 1;
            if new_first >= old_first_realized_data_index && new_first <= old_last_realized_data_index {
                first_still_realized_item_index = new_first;
                last_still_realized_item_index = old_last_realized_data_index.min(new_last);
            } else if new_last >= old_first_realized_data_index && new_last <= old_last_realized_data_index {
                last_still_realized_item_index = new_last;
                first_still_realized_item_index = old_first_realized_data_index.max(new_first);
            }
        }

        // Discard the first realised items fallen off the realization window.
        if self.first_realized() != -1 && unrealized_near_item_count > self.first_realized() {
            let start = unrealized_near_item_count.min(self.first_realized() + self.realized_count()) - 1;
            self.s.element_manager.discard_elements_outside_window(false, start);
        }

        let end_realized = unrealized_near_item_count + realized_item_count - 1;
        if self.first_realized() != -1 && unrealized_near_item_count < self.first_realized() {
            // Items before the old first realised item.
            self.ensure_and_measure_item_range(
                actual_line_height,
                false,
                (old_first_realized_data_index - 1).min(end_realized),
                unrealized_near_item_count,
            );
            if first_still_realized_item_index != -1 {
                if first_still_realized_item_index > 0 && old_first_realized_data_index < first_still_realized_item_index {
                    self.ensure_and_measure_item_range(
                        actual_line_height,
                        true,
                        old_first_realized_data_index,
                        first_still_realized_item_index - 1,
                    );
                }
                if last_still_realized_item_index < end_realized {
                    self.ensure_and_measure_item_range(actual_line_height, true, last_still_realized_item_index + 1, end_realized);
                }
            } else if end_realized >= old_first_realized_data_index {
                self.ensure_and_measure_item_range(actual_line_height, true, old_first_realized_data_index, end_realized);
            }
        } else if first_still_realized_item_index != -1 {
            if first_still_realized_item_index > 0 && unrealized_near_item_count < first_still_realized_item_index {
                self.ensure_and_measure_item_range(
                    actual_line_height,
                    true,
                    unrealized_near_item_count,
                    first_still_realized_item_index - 1,
                );
            }
            if last_still_realized_item_index < end_realized {
                self.ensure_and_measure_item_range(actual_line_height, true, last_still_realized_item_index + 1, end_realized);
            }
        } else {
            self.ensure_and_measure_item_range(actual_line_height, true, unrealized_near_item_count, end_realized);
        }

        // Discard the last realised items fallen off the realization window.
        if self.s.is_virtualizing_context && unrealized_far_line_count > 0 && self.realized_count() > realized_item_count {
            self.s
                .element_manager
                .discard_elements_outside_window(true, unrealized_near_item_count + realized_item_count);
        }

        if self.realized(unrealized_near_item_count)
            && let Some(first_element) = self.realized_element(unrealized_near_item_count)
        {
            self.update_rounding_scale_factor(&first_element);
        }

        let average_items_per_line = self.get_average_items_per_line(available_width);
        if average_items_per_line.1 == self.s.average_items_per_line.1 {
            if average_items_per_line.0 != self.s.average_items_per_line.0 {
                // The new raw value becomes the reference for later snapping.
                self.set_average_items_per_line(average_items_per_line, true);
            }
        } else if !average_items_per_line_processed.contains(&average_items_per_line.1) {
            *new_average_items_per_line = average_items_per_line;
            self.s.first_sized_line_index = -1;
            self.s.last_sized_line_index = -1;
            return line_count;
        }

        let item_has_new_desired_width = self.compute_frozen_items_and_layout(
            &mut old_line_item_counts,
            old_element_available_widths,
            old_element_desired_widths,
            scroll_viewport,
            scroll_offset,
            line_spacing,
            actual_line_height,
            available_width,
            line_count,
            sized_line_count,
            unsized_near_item_count,
            sized_item_count,
            [first_still_sized_line_index, last_still_sized_line_index],
            [first_still_sized_item_index, last_still_sized_item_index],
        );

        if item_has_new_desired_width {
            // A new desired width may change the average items per line.
            let average_items_per_line = self.get_average_items_per_line(available_width);
            if average_items_per_line.1 != self.s.average_items_per_line.1
                && !average_items_per_line_processed.contains(&average_items_per_line.1)
            {
                self.s.first_sized_line_index = -1;
                self.s.last_sized_line_index = -1;
                *new_average_items_per_line = average_items_per_line;
            }
        }
        line_count
    }

    /// `EnsureAndMeasureItemRange` (LinedFlowLayout.cpp:2762-2934): realises the range and
    /// measures each item once at an infinite width, recording its weighted aspect ratio.
    fn ensure_and_measure_item_range(
        &mut self,
        actual_line_height: f64,
        forward: bool,
        begin_realized_item_index: i32,
        end_realized_item_index: i32,
    ) {
        if (forward && begin_realized_item_index > end_realized_item_index)
            || (!forward && begin_realized_item_index < end_realized_item_index)
        {
            return;
        }
        let mut realized_new_element = false;
        let mut realized_item_index = begin_realized_item_index;
        loop {
            let mut is_element_newly_realized = false;
            if !self.realized(realized_item_index) {
                // `EnsureElementRealized`.
                self.s.element_manager.ensure_element_realized(forward, realized_item_index);
                realized_new_element = true;
                is_element_newly_realized = true;
            }
            // With items info the items are only realised: their widths come from the info.
            if self.s.items_info_first_index == -1
                && self.realized(realized_item_index)
                && let Some(element) = self.realized_element(realized_item_index)
            {
                let key = key_of(&element);
                let already = self.s.element_desired_widths.as_ref().is_some_and(|map| map.contains_key(&key));
                if !already {
                    UIElement::measure(&element, size(f32::INFINITY, actual_line_height as f32));
                    let desired_size = desired(&element);
                    // Items wider than their MinWidth get the maximum weight at once; the others
                    // may still be loading their content.
                    let desired_width_greater_than_min_width =
                        min_width_of(&element).is_some_and(|min_width| desired_size.width > min_width as f32);
                    self.s
                        .element_desired_widths
                        .get_or_insert_with(WidthMap::new)
                        .insert(key, (element.clone(), desired_size.width));
                    if desired_size.height != 0.0
                        && let Some(ratios) = self.s.aspect_ratios.as_mut()
                    {
                        let mut item_aspect_ratio = ratios.get_at(realized_item_index);
                        let aspect_ratio = desired_size.width / desired_size.height;
                        let initial_weight = if desired_width_greater_than_min_width { MAX_ASPECT_RATIO_WEIGHT } else { 1 };
                        if item_aspect_ratio.weight == 0 {
                            item_aspect_ratio = ItemAspectRatio::new(aspect_ratio, initial_weight);
                        } else {
                            if is_element_newly_realized {
                                item_aspect_ratio.weight = initial_weight;
                            } else if item_aspect_ratio.weight < MAX_ASPECT_RATIO_WEIGHT {
                                if desired_width_greater_than_min_width {
                                    item_aspect_ratio.weight = MAX_ASPECT_RATIO_WEIGHT;
                                } else {
                                    item_aspect_ratio.weight += 1;
                                }
                            }
                            item_aspect_ratio.aspect_ratio = aspect_ratio;
                        }
                        ratios.set_at(realized_item_index, item_aspect_ratio);
                    }
                }
            }
            if realized_item_index == end_realized_item_index {
                break;
            }
            realized_item_index += if forward { 1 } else { -1 };
        }
        if realized_new_element && !self.uses_arrange_width_info() {
            self.invalidate_measure_timer_start(0);
        }
    }

    /// `ComputeFrozenItemsAndLayout` (LinedFlowLayout.cpp:933-1300): updates the frozen range
    /// and lays out either every sized line or the unfrozen blocks around the frozen lines.
    /// Returns whether a still-sized item has a new desired width.
    #[allow(clippy::too_many_arguments)]
    fn compute_frozen_items_and_layout(
        &mut self,
        old_line_item_counts: &mut Vec<i32>,
        old_element_available_widths: Option<WidthMap>,
        old_element_desired_widths: Option<WidthMap>,
        scroll_viewport: f64,
        scroll_offset: f64,
        line_spacing: f64,
        actual_line_height: f64,
        available_width: f32,
        line_count: i32,
        sized_line_count: i32,
        unsized_near_item_count: i32,
        sized_item_count: i32,
        still_sized_lines: [i32; 2],
        still_sized_items: [i32; 2],
    ) -> bool {
        let [first_still_sized_line_index, last_still_sized_line_index] = still_sized_lines;
        let [first_still_sized_item_index, last_still_sized_item_index] = still_sized_items;
        let mut item_has_new_desired_width = false;

        if first_still_sized_line_index == -1 {
            // No recurring sized lines: lay out all the new sized lines.
            let (first_line, last_line) = (self.s.first_sized_line_index, self.s.last_sized_line_index);
            self.compute_items_layout_regular_path(
                available_width,
                scroll_viewport,
                line_spacing,
                actual_line_height,
                [first_line, last_line],
                [unsized_near_item_count, unsized_near_item_count + sized_item_count - 1],
                0,
                last_line < line_count - 1,
            );
            self.compute_frozen_items_range(
                scroll_viewport,
                scroll_offset,
                line_spacing,
                actual_line_height,
                line_count,
                [first_line, last_line],
                [unsized_near_item_count, unsized_near_item_count + sized_item_count - 1],
            );
            return false;
        }

        let first_realized_item_index = self.first_realized();
        let last_realized_item_index = first_realized_item_index + self.realized_count() - 1;
        let clamp_realized = |index: i32| index.max(first_realized_item_index).min(last_realized_item_index);
        let mut pre_frozen_item_has_new_desired_width = false;
        let mut post_frozen_item_has_new_desired_width = false;

        let (mut force_relayout, adjusted_first_still_sized_item_index, adjusted_last_still_sized_item_index) = self
            .compute_frozen_items_range(
                scroll_viewport,
                scroll_offset,
                line_spacing,
                actual_line_height,
                line_count,
                [first_still_sized_line_index, last_still_sized_line_index],
                [first_still_sized_item_index, last_still_sized_item_index],
            );

        if !force_relayout && self.s.items_info_first_index != -1 {
            // Items info: measure the realised items with their computed arrange widths.
            self.measure_item_range(actual_line_height, first_realized_item_index, last_realized_item_index);
        } else if !force_relayout
            && let (Some(old_desired), Some(old_available)) =
                (old_element_desired_widths.as_ref(), old_element_available_widths.as_ref())
        {
            let clamped_first = clamp_realized(adjusted_first_still_sized_item_index);
            let clamped_last = clamp_realized(adjusted_last_still_sized_item_index);
            self.ensure_and_measure_item_range(actual_line_height, true, clamped_first, clamped_last);

            // A frozen item with a new desired width forces a full re-layout; a pre- or
            // post-frozen one re-lays out its own block.
            let (pre, frozen, post) = self.item_ranges_have_new_desired_widths(
                old_desired,
                first_still_sized_item_index.min(self.s.first_frozen_item_index),
                last_still_sized_item_index.max(self.s.last_frozen_item_index),
            );
            force_relayout = frozen;
            item_has_new_desired_width = force_relayout || pre || post;
            if !force_relayout {
                pre_frozen_item_has_new_desired_width = pre;
                post_frozen_item_has_new_desired_width = post;
                if !pre && !post {
                    self.measure_item_range_regular_path(old_available, actual_line_height, clamped_first, clamped_last);
                } else {
                    let (first_frozen, last_frozen) = (self.s.first_frozen_item_index, self.s.last_frozen_item_index);
                    self.measure_item_range_regular_path(old_available, actual_line_height, first_frozen, last_frozen);
                    if !pre && clamped_first < first_frozen {
                        self.measure_item_range_regular_path(old_available, actual_line_height, clamped_first, first_frozen - 1);
                    }
                    if !post && last_frozen < clamped_last {
                        self.measure_item_range_regular_path(old_available, actual_line_height, last_frozen + 1, clamped_last);
                    }
                }
            }
        }

        if force_relayout {
            // Lay out all the sized lines.
            self.ensure_line_item_counts(sized_line_count);
            old_line_item_counts.clear();
            let (first_line, last_line) = (self.s.first_sized_line_index, self.s.last_sized_line_index);
            let (first_item, last_item) = (self.s.first_sized_item_index, self.s.last_sized_item_index);
            self.compute_items_layout_regular_path(
                available_width,
                scroll_viewport,
                line_spacing,
                actual_line_height,
                [first_line, last_line],
                [first_item, last_item],
                0,
                last_line < line_count - 1,
            );
            self.compute_frozen_items_range(
                scroll_viewport,
                scroll_offset,
                line_spacing,
                actual_line_height,
                line_count,
                [first_line, last_line],
                [first_item, last_item],
            );
            return item_has_new_desired_width;
        }

        let s = &*self.s;
        let (first_line, last_line) = (s.first_sized_line_index, s.last_sized_line_index);
        let (first_item, last_item) = (s.first_sized_item_index, s.last_sized_item_index);
        let (first_frozen_line, last_frozen_line) = (s.first_frozen_line_index, s.last_frozen_line_index);
        let (first_frozen_item, last_frozen_item) = (s.first_frozen_item_index, s.last_frozen_item_index);
        let line_vector_count = s.line_item_counts.len() as i32;

        if first_line < first_still_sized_line_index {
            if first_frozen_line > first_still_sized_line_index {
                self.ensure_and_measure_item_range(
                    actual_line_height,
                    false,
                    clamp_realized(adjusted_first_still_sized_item_index - 1),
                    clamp_realized(first_still_sized_item_index),
                );
            }
            // Unfrozen sized lines before the frozen ones, laid out backward.
            self.compute_items_layout_regular_path(
                available_width,
                scroll_viewport,
                line_spacing,
                actual_line_height,
                [first_frozen_line - 1, first_line],
                [adjusted_first_still_sized_item_index - 1, first_item],
                0,
                true,
            );
        } else if pre_frozen_item_has_new_desired_width {
            self.compute_items_layout_regular_path(
                available_width,
                scroll_viewport,
                line_spacing,
                actual_line_height,
                [first_frozen_line - 1, first_line],
                [first_frozen_item - 1, first_item],
                0,
                true,
            );
        }

        if last_line > last_still_sized_line_index {
            if last_frozen_line < last_still_sized_line_index {
                self.ensure_and_measure_item_range(
                    actual_line_height,
                    true,
                    clamp_realized(adjusted_last_still_sized_item_index + 1),
                    clamp_realized(last_still_sized_item_index),
                );
            }
            // Unfrozen sized lines after the frozen ones.
            self.compute_items_layout_regular_path(
                available_width,
                scroll_viewport,
                line_spacing,
                actual_line_height,
                [last_frozen_line + 1, last_line],
                [adjusted_last_still_sized_item_index + 1, last_item],
                line_vector_count - last_line + last_frozen_line,
                last_line < line_count - 1,
            );
        } else if post_frozen_item_has_new_desired_width {
            self.compute_items_layout_regular_path(
                available_width,
                scroll_viewport,
                line_spacing,
                actual_line_height,
                [last_frozen_line + 1, last_line],
                [last_frozen_item + 1, last_item],
                line_vector_count - last_line + last_frozen_line,
                last_line < line_count - 1,
            );
        }
        item_has_new_desired_width
    }

    /// `ComputeFrozenItemsRange` (LinedFlowLayout.cpp:1322-1513): updates the frozen lines and
    /// items. Returns (full re-layout needed, adjusted begin item, adjusted end item).
    #[allow(clippy::too_many_arguments)]
    fn compute_frozen_items_range(
        &mut self,
        scroll_viewport: f64,
        scroll_offset: f64,
        line_spacing: f64,
        actual_line_height: f64,
        line_count: i32,
        sized_lines: [i32; 2],
        sized_items: [i32; 2],
    ) -> (bool, i32, i32) {
        let [begin_sized_line_index, end_sized_line_index] = sized_lines;
        let [begin_sized_item_index, end_sized_item_index] = sized_items;
        if !self.s.is_virtualizing_context {
            // Non-virtualizing: every line and item is frozen.
            let s = &mut *self.s;
            s.first_frozen_line_index = 0;
            s.last_frozen_line_index = s.last_sized_line_index;
            s.first_frozen_item_index = 0;
            s.last_frozen_item_index = s.item_count - 1;
            return (false, -1, -1);
        }

        let (first_displayed_line_index, last_displayed_line_index) = self.get_first_and_last_displayed_line_indexes(
            scroll_viewport,
            scroll_offset,
            line_spacing,
            actual_line_height,
            line_count,
        );
        let s = &mut *self.s;
        if first_displayed_line_index == -1 {
            s.first_frozen_line_index = -1;
            s.last_frozen_line_index = -1;
            s.first_frozen_item_index = -1;
            s.last_frozen_item_index = -1;
            return (false, -1, -1);
        }

        let lines_per_scroll_viewport = (scroll_viewport / (actual_line_height + line_spacing)) as i32;
        // Frozen lines on each side: 80% of a viewport or 40% of the sized area, the larger.
        let near_frozen_lines_count = ((FROZEN_LINES_RATIO * f64::from(lines_per_scroll_viewport)) as i32 + 1)
            .min(first_displayed_line_index - s.first_sized_line_index)
            .max(
                (FROZEN_LINES_RATIO / 2.0 * (f64::from(first_displayed_line_index) - f64::from(s.first_sized_line_index)))
                    as i32,
            );
        let far_frozen_lines_count = ((FROZEN_LINES_RATIO * f64::from(lines_per_scroll_viewport)) as i32 + 1)
            .min(s.last_sized_line_index - last_displayed_line_index)
            .max(
                (FROZEN_LINES_RATIO / 2.0 * (f64::from(s.last_sized_line_index) - f64::from(last_displayed_line_index)))
                    as i32,
            );
        s.first_frozen_line_index = first_displayed_line_index - near_frozen_lines_count;
        s.last_frozen_line_index = last_displayed_line_index + far_frozen_lines_count;

        let near_unfrozen_lines_count = s.first_frozen_line_index - begin_sized_line_index;
        let far_unfrozen_lines_count = end_sized_line_index - s.last_frozen_line_index;
        if near_unfrozen_lines_count < 0 || far_unfrozen_lines_count < 0 {
            // The frozen lines crossed the previous sized lines (fast scroll or a jump).
            return (true, -1, -1);
        }

        let mut first_frozen_item_index = begin_sized_item_index;
        let mut last_frozen_item_index = end_sized_item_index;
        let mut adjusted_begin = begin_sized_item_index;
        let mut adjusted_end = end_sized_item_index;
        let vector_count = s.line_item_counts.len() as i32;

        if s.first_sized_line_index < begin_sized_line_index {
            if near_unfrozen_lines_count > 0 {
                let start = begin_sized_line_index - s.first_sized_line_index;
                for frozen_line_vector_index in start..start + near_unfrozen_lines_count {
                    let slot = &mut s.line_item_counts[frozen_line_vector_index as usize];
                    adjusted_begin += *slot;
                    *slot = 0;
                }
                first_frozen_item_index = adjusted_begin;
            }
        } else if near_unfrozen_lines_count > 0 {
            first_frozen_item_index += s.line_item_counts[..near_unfrozen_lines_count as usize].iter().sum::<i32>();
        }

        if end_sized_line_index < s.last_sized_line_index {
            if far_unfrozen_lines_count > 0 {
                let end = vector_count - s.last_sized_line_index + end_sized_line_index;
                for frozen_line_vector_index in end - far_unfrozen_lines_count..end {
                    let slot = &mut s.line_item_counts[frozen_line_vector_index as usize];
                    adjusted_end -= *slot;
                    *slot = 0;
                }
                last_frozen_item_index = adjusted_end;
            }
        } else if far_unfrozen_lines_count > 0 {
            last_frozen_item_index -= s.line_item_counts[(vector_count - far_unfrozen_lines_count) as usize..]
                .iter()
                .sum::<i32>();
        }

        s.first_frozen_item_index = first_frozen_item_index;
        s.last_frozen_item_index = last_frozen_item_index;
        (false, adjusted_begin, adjusted_end)
    }

    /// `ItemRangesHaveNewDesiredWidths` (LinedFlowLayout.cpp:5465-5618): whether an item
    /// before, inside or after the frozen range has a new or changed desired width.
    fn item_ranges_have_new_desired_widths(
        &mut self,
        old_element_desired_widths: &WidthMap,
        begin_realized_item_index: i32,
        end_realized_item_index: i32,
    ) -> (bool, bool, bool) {
        let mut pre = false;
        let mut frozen = false;
        let mut item_index = begin_realized_item_index;
        while item_index <= end_realized_item_index {
            if self.realized(item_index)
                && let Some(element) = self.realized_element(item_index)
            {
                let key = key_of(&element);
                if let Some(&(_, new_desired_width)) =
                    self.s.element_desired_widths.as_ref().and_then(|map| map.get(&key))
                {
                    let changed = old_element_desired_widths
                        .get(&key)
                        .is_none_or(|&(_, old_desired_width)| old_desired_width != new_desired_width);
                    if changed {
                        if item_index < self.s.first_frozen_item_index {
                            pre = true;
                            // Skip the rest of the pre-frozen range.
                            item_index = self.s.first_frozen_item_index - 1;
                        } else if item_index <= self.s.last_frozen_item_index {
                            frozen = true;
                            item_index = self.s.last_frozen_item_index;
                        } else {
                            return (pre, frozen, true);
                        }
                    }
                }
            }
            item_index += 1;
        }
        (pre, frozen, false)
    }

    /// `MeasureItemRangeRegularPath` (LinedFlowLayout.cpp:6910-6975): re-measures realised items
    /// with their previously recorded available widths and records them again.
    fn measure_item_range_regular_path(
        &mut self,
        element_available_widths: &WidthMap,
        actual_line_height: f64,
        begin_realized_item_index: i32,
        end_realized_item_index: i32,
    ) {
        for realized_item_index in begin_realized_item_index..=end_realized_item_index {
            if !self.realized(realized_item_index) {
                continue;
            }
            let Some(element) = self.realized_element(realized_item_index) else {
                continue;
            };
            let key = key_of(&element);
            let mut element_available_width = -1.0f32;
            if let Some(&(_, width)) = element_available_widths.get(&key) {
                // Scaled up or down: keep the recording and measure with it again.
                element_available_width = width;
                self.s
                    .element_available_widths
                    .get_or_insert_with(WidthMap::new)
                    .insert(key, (element.clone(), width));
            } else if let Some(min_width) = min_width_of(&element) {
                let min_width = min_width as f32;
                if desired(&element).width == min_width {
                    // Stretch the item to its MinWidth.
                    element_available_width = min_width;
                }
            }
            if element_available_width != -1.0 {
                UIElement::measure(&element, size(element_available_width, actual_line_height as f32));
            }
        }
    }

    /// `ComputeItemsLayoutRegularPath` (LinedFlowLayout.cpp:2073-2485): picks the items
    /// distribution with the lowest drawback over six phases, then measures the items.
    #[allow(clippy::too_many_arguments)]
    fn compute_items_layout_regular_path(
        &mut self,
        available_width: f32,
        scroll_viewport: f64,
        line_spacing: f64,
        actual_line_height: f64,
        sized_lines: [i32; 2],
        sized_items: [i32; 2],
        begin_line_vector_index: i32,
        is_last_sized_line_stretch_enabled: bool,
    ) {
        let [begin_sized_line_index, end_sized_line_index] = sized_lines;
        let available = f64::from(available_width);
        let min_item_spacing = self.min_item_spacing();
        let average_aspect_ratio = self.get_average_aspect_ratio(available_width, actual_line_height);
        let mut average_line_items_width = f64::MAX;
        let mut items_layouts: Vec<ItemsLayout> = Vec::new();
        // Internal locks force an item onto a particular line.
        let mut internal_locked_item_indexes: BTreeMap<i32, i32> = BTreeMap::new();

        let request = LayoutRequest {
            scroll_viewport,
            average_aspect_ratio,
            available_width: available,
            line_spacing,
            actual_line_height,
            sized_lines,
            sized_items,
            begin_line_vector_index,
            is_last_sized_line_stretch_enabled,
        };

        // Phase 1: the MeasureOverride available width.
        let mut items_layout = self.get_items_layout(&internal_locked_item_indexes, &request, available, -1.0);
        items_layouts.push(items_layout.clone());

        let mut available_widths_processed: Vec<f64> = Vec::new();
        if begin_sized_line_index != end_sized_line_index {
            available_widths_processed.push(available);

            // Phase 2: the average line width of Phase 1.
            let total_line_item_widths: f64 = items_layout.line_item_widths.iter().sum();
            average_line_items_width = total_line_item_widths / items_layout.line_item_widths.len() as f64;
            let mut available_widths_to_process: Vec<f64> = vec![average_line_items_width];
            let mut lower_bound = average_line_items_width;
            let mut upper_bound = average_line_items_width;

            // Phase 3: widths within 30% of the average, from the smallest head and tail items.
            const AVAILABLE_WIDTH_CLAMPING_PERCENT: f64 = 0.3;
            while let Some(adjusted_available_width) =
                available_widths_to_process.iter().copied().reduce(f64::min)
            {
                items_layout = self.get_items_layout(
                    &internal_locked_item_indexes,
                    &request,
                    adjusted_available_width,
                    average_line_items_width,
                );
                items_layouts.push(items_layout.clone());
                available_widths_processed.push(adjusted_available_width);

                let within = |width: f64| {
                    (width - average_line_items_width).abs()
                        < AVAILABLE_WIDTH_CLAMPING_PERCENT * average_line_items_width
                };
                if is_items_layout_expansion_worthy(&items_layout) {
                    let width = adjusted_available_width + min_item_spacing + items_layout.smallest_head_item_width;
                    if within(width)
                        && width > upper_bound
                        && width != available
                        && !available_widths_processed.contains(&width)
                        && !available_widths_to_process.contains(&width)
                    {
                        upper_bound = width;
                        available_widths_to_process.push(width);
                    }
                }
                if is_items_layout_contraction_worthy(&items_layout) {
                    let width = adjusted_available_width - min_item_spacing - items_layout.smallest_tail_item_width;
                    if width > 0.0
                        && within(width)
                        && width < lower_bound
                        && width != available
                        && !available_widths_processed.contains(&width)
                        && !available_widths_to_process.contains(&width)
                    {
                        lower_bound = width;
                        available_widths_to_process.push(width);
                    }
                }
                available_widths_to_process.retain(|&width| width != adjusted_available_width);
            }
        }

        let mut best_items_layout = items_layouts[0].clone();
        if items_layouts.len() > 1 {
            let mut best_drawback = f64::MAX;
            for candidate in &items_layouts {
                if candidate.drawback < best_drawback {
                    best_drawback = candidate.drawback;
                    best_items_layout = candidate.clone();
                }
            }

            // Phase 4: the average of the best width so far and the average line width.
            let adjusted_available_width =
                (best_items_layout.available_line_items_width + average_line_items_width) / 2.0;
            if !available_widths_processed.contains(&adjusted_available_width) {
                items_layout = self.get_items_layout(
                    &internal_locked_item_indexes,
                    &request,
                    adjusted_available_width,
                    average_line_items_width,
                );
                if items_layout.drawback < best_items_layout.drawback {
                    best_items_layout = items_layout.clone();
                }
            }

            // Phase 5: move the best equalizing head or tail item to its neighboring line with an
            // internal lock while that keeps improving the drawback.
            let mut items_layout_to_improve = best_items_layout.clone();
            let mut no_drawback_decrease_count = 0usize;
            let forward = begin_sized_line_index < end_sized_line_index;
            loop {
                let head = items_layout_to_improve.best_equalizing_head_item_drawback_improvement;
                let tail = items_layout_to_improve.best_equalizing_tail_item_drawback_improvement;
                let mut moved = false;
                if head != 0.0
                    && (tail == 0.0 || head > tail)
                    && is_items_layout_equalization_worthy(&items_layout_to_improve, true)
                {
                    let line = items_layout_to_improve.best_equalizing_head_line_index + if forward { -1 } else { 1 };
                    if self.lock_item_to_line_internal(
                        &mut internal_locked_item_indexes,
                        sized_lines,
                        sized_items,
                        line,
                        items_layout_to_improve.best_equalizing_head_item_index,
                    ) {
                        moved = true;
                    }
                }
                if !moved {
                    if !(tail != 0.0 && (head == 0.0 || tail > head))
                        || !is_items_layout_equalization_worthy(&items_layout_to_improve, false)
                    {
                        break;
                    }
                    let line = items_layout_to_improve.best_equalizing_tail_line_index + if forward { 1 } else { -1 };
                    if !self.lock_item_to_line_internal(
                        &mut internal_locked_item_indexes,
                        sized_lines,
                        sized_items,
                        line,
                        items_layout_to_improve.best_equalizing_tail_item_index,
                    ) {
                        break;
                    }
                }
                items_layout = self.get_items_layout(
                    &internal_locked_item_indexes,
                    &request,
                    items_layout_to_improve.available_line_items_width,
                    average_line_items_width,
                );
                if items_layout.drawback < best_items_layout.drawback {
                    best_items_layout = items_layout.clone();
                    no_drawback_decrease_count = 0;
                } else {
                    no_drawback_decrease_count += 1;
                }
                items_layout_to_improve = items_layout.clone();
                if no_drawback_decrease_count >= best_items_layout.line_item_counts.len() / 2 {
                    break;
                }
            }
        }

        // Phase 6: final item measurements.
        self.compute_items_layout_with_locked_items(
            &best_items_layout,
            available,
            min_item_spacing,
            actual_line_height,
            average_aspect_ratio,
            sized_items,
            begin_line_vector_index,
            is_last_sized_line_stretch_enabled,
        );
    }

    /// `GetItemsLayout` (LinedFlowLayout.cpp:4095-4667): assigns the sized items to lines for
    /// `adjusted_available_width`, honouring public and internal locks.
    fn get_items_layout(
        &mut self,
        internal_locked_item_indexes: &BTreeMap<i32, i32>,
        request: &LayoutRequest,
        adjusted_available_width: f64,
        average_line_items_width: f64,
    ) -> ItemsLayout {
        let [begin_sized_line_index, end_sized_line_index] = request.sized_lines;
        let [begin_sized_item_index, end_sized_item_index] = request.sized_items;
        let forward = begin_sized_item_index <= end_sized_item_index;
        let sized_line_count = if forward {
            end_sized_line_index - begin_sized_line_index + 1
        } else {
            begin_sized_line_index - end_sized_line_index + 1
        };
        let count = sized_line_count.max(1) as usize;
        let min_item_spacing = self.min_item_spacing();
        let item_width_multiplier_threshold = ITEM_WIDTH_MULTIPLIER_THRESHOLD;
        let mut line_items_count = 0;
        let mut last_item_index = i32::MAX;
        let mut cumulated_lines_width = 0.0;
        let mut cumulated_width = 0.0;
        let mut last_item_width = f64::MAX;
        let mut head_item_widths = vec![0.0f64; count];
        let mut tail_item_widths = vec![0.0f64; count];
        let mut head_item_drawback_improvements = vec![0.0f64; count];
        let mut tail_item_drawback_improvements = vec![0.0f64; count];
        let mut head_item_indexes = vec![i32::MAX; count];
        let mut tail_item_indexes = vec![i32::MAX; count];

        let mut items_layout = ItemsLayout {
            available_line_items_width: adjusted_available_width,
            line_item_counts: vec![0; count],
            line_item_widths: vec![0.0; count],
            ..ItemsLayout::default()
        };
        let line_base = if forward { begin_sized_line_index } else { end_sized_line_index };
        let mut line_vector_index: i32 = if forward { 0 } else { sized_line_count - 1 };
        let last_vector_index = count as i32 - 1;

        let mut sized_item_index = begin_sized_item_index;
        loop {
            let item_width = if self.s.items_info_first_index == -1 {
                if self.realized(sized_item_index) {
                    self.realized_element(sized_item_index)
                        .map_or(0.0, |element| f64::from(desired(&element).width))
                } else {
                    0.0
                }
            } else {
                // The width the items info gives the item.
                let mut desired_aspect_ratio = self.get_desired_aspect_ratio_from_items_info(sized_item_index, false);
                if desired_aspect_ratio <= 0.0 {
                    desired_aspect_ratio = request.average_aspect_ratio;
                }
                let mut item_width = desired_aspect_ratio * request.actual_line_height;
                let desired_min_width = self.get_min_width_from_items_info(sized_item_index);
                if desired_min_width >= 0.0 {
                    item_width = item_width.max(desired_min_width);
                }
                let desired_max_width = self.get_max_width_from_items_info(sized_item_index);
                if desired_max_width >= 0.0 {
                    item_width = item_width.min(desired_max_width);
                }
                item_width
            };
            let internal_locked_line_index = internal_locked_item_indexes.get(&sized_item_index).copied();
            let is_internal_locked_item = internal_locked_line_index.is_some();
            let internal_locked_line_index = internal_locked_line_index.unwrap_or(-1);
            let is_locked_item =
                self.is_locked_item(forward, begin_sized_line_index, end_sized_line_index, sized_item_index);
            let locked_line_index =
                if is_locked_item { self.s.locked_item_indexes[&sized_item_index] } else { -1 };
            let (next_locked_item_index, next_locked_line_index) = self.get_next_locked_item(
                Some(internal_locked_item_indexes),
                forward,
                begin_sized_line_index,
                end_sized_line_index,
                sized_item_index,
            );
            let current_line = line_base + line_vector_index;

            // The item must join the current line.
            let must_cumulate = line_items_count == 0
                || (forward && self.line_has_locked_item(current_line, false, sized_item_index))
                || (!forward && self.line_has_locked_item(current_line, true, sized_item_index))
                || (forward && line_has_internal_locked_item(internal_locked_item_indexes, current_line, false, sized_item_index))
                || (!forward && line_has_internal_locked_item(internal_locked_item_indexes, current_line, true, sized_item_index))
                || (forward && line_vector_index == sized_line_count - 1)
                || (!forward && line_vector_index == 0);
            // The item fits on the current line.
            let can_cumulate = cumulated_width
                + if line_items_count == 0 { 0.0 } else { min_item_spacing }
                + item_width
                <= adjusted_available_width;
            let mut must_not_cumulate = false;
            let mut should_not_cumulate = false;
            let mut should_cumulate = false;

            if !must_cumulate {
                must_not_cumulate = (forward && end_sized_item_index - sized_item_index < sized_line_count - 1 - line_vector_index)
                    || (!forward && sized_item_index - end_sized_item_index < line_vector_index)
                    || (is_locked_item && locked_line_index != current_line)
                    || (is_internal_locked_item && internal_locked_line_index != current_line)
                    || (forward
                        && next_locked_item_index != -1
                        && next_locked_item_index - sized_item_index < next_locked_line_index - current_line)
                    || (!forward
                        && next_locked_item_index != -1
                        && sized_item_index - next_locked_item_index < current_line - next_locked_line_index);

                if !must_not_cumulate {
                    if can_cumulate && next_locked_item_index != -1 {
                        // Avoid under-filled lines around publicly locked items.
                        let (next_public_item, next_public_line) = self.get_next_locked_item(
                            None,
                            forward,
                            begin_sized_line_index,
                            end_sized_line_index,
                            sized_item_index,
                        );
                        if next_public_item != -1 {
                            let lines_to_fill =
                                if forward { next_public_line - current_line } else { current_line - next_public_line };
                            let lines_per_scroll_viewport =
                                (request.scroll_viewport / (request.actual_line_height + request.line_spacing)) as i32;
                            if lines_to_fill <= lines_per_scroll_viewport {
                                let items_available = if forward {
                                    next_public_item - sized_item_index + line_items_count
                                } else {
                                    sized_item_index - next_public_item + line_items_count
                                };
                                let average_items_to_fill =
                                    (self.s.average_items_per_line.1 * f64::from(lines_to_fill)) as i32;
                                should_not_cumulate = items_available < average_items_to_fill;
                            }
                        }
                    }

                    if average_line_items_width > 0.0 && (!can_cumulate || !should_not_cumulate) {
                        // Compare the cumulated widths against the expected total for this line.
                        let line_count = if forward { line_vector_index + 1 } else { sized_line_count - line_vector_index };
                        let expected = average_line_items_width * f64::from(line_count);
                        let actual = cumulated_lines_width + cumulated_width + item_width;
                        if can_cumulate {
                            if actual - expected > item_width_multiplier_threshold * item_width {
                                should_not_cumulate = true;
                            }
                        } else if expected - actual > item_width_multiplier_threshold * item_width {
                            should_cumulate = true;
                        }
                    }
                }
            }

            if must_cumulate || ((can_cumulate || should_cumulate) && !must_not_cumulate && !should_not_cumulate) {
                // Appended to the current line.
                if is_locked_item
                    || is_internal_locked_item
                    || sized_item_index == begin_sized_item_index
                    || sized_item_index == end_sized_item_index
                {
                    last_item_width = f64::MAX;
                    last_item_index = i32::MAX;
                } else {
                    last_item_width = item_width;
                    last_item_index = sized_item_index;
                }
                if line_items_count != 0 {
                    cumulated_width += min_item_spacing;
                }
                cumulated_width += item_width;
                line_items_count += 1;
            } else {
                // Starts a new line.
                if last_item_width != f64::MAX {
                    tail_item_widths[line_vector_index as usize] = last_item_width;
                    tail_item_indexes[line_vector_index as usize] = last_item_index;
                    last_item_width = f64::MAX;
                    last_item_index = i32::MAX;
                }
                cumulated_lines_width += cumulated_width;
                cumulated_width = item_width;
                line_items_count = 1;

                line_vector_index = if is_locked_item {
                    locked_line_index - line_base
                } else if is_internal_locked_item {
                    internal_locked_line_index - line_base
                } else if sized_item_index == end_sized_item_index {
                    if forward { sized_line_count - 1 } else { 0 }
                } else if forward {
                    line_vector_index + 1
                } else {
                    line_vector_index - 1
                };
                line_vector_index = line_vector_index.clamp(0, last_vector_index);

                if !is_locked_item
                    && !is_internal_locked_item
                    && sized_item_index != begin_sized_item_index
                    && sized_item_index != end_sized_item_index
                    && ((forward && end_sized_item_index - sized_item_index >= sized_line_count - line_vector_index)
                        || (!forward && sized_item_index - end_sized_item_index > line_vector_index))
                {
                    head_item_widths[line_vector_index as usize] = item_width;
                    head_item_indexes[line_vector_index as usize] = sized_item_index;
                }
            }

            items_layout.line_item_counts[line_vector_index as usize] = line_items_count;
            items_layout.line_item_widths[line_vector_index as usize] = cumulated_width;

            if sized_item_index == end_sized_item_index {
                break;
            }
            sized_item_index += if forward { 1 } else { -1 };
        }

        for index in 0..count {
            if items_layout.line_item_counts[index] <= 1 {
                continue;
            }
            let neighbor_head = if forward { index as i32 - 1 } else { index as i32 + 1 };
            if head_item_widths[index] != 0.0 && neighbor_head >= 0 && neighbor_head <= last_vector_index {
                head_item_drawback_improvements[index] = self.get_item_drawback_improvement(
                    head_item_widths[index] + min_item_spacing,
                    adjusted_available_width,
                    items_layout.line_item_widths[index],
                    items_layout.line_item_widths[neighbor_head as usize],
                    request.begin_line_vector_index + index as i32,
                    request.begin_line_vector_index + neighbor_head,
                );
            }
            let neighbor_tail = if forward { index as i32 + 1 } else { index as i32 - 1 };
            if tail_item_widths[index] != 0.0 && neighbor_tail >= 0 && neighbor_tail <= last_vector_index {
                tail_item_drawback_improvements[index] = self.get_item_drawback_improvement(
                    tail_item_widths[index] + min_item_spacing,
                    adjusted_available_width,
                    items_layout.line_item_widths[index],
                    items_layout.line_item_widths[neighbor_tail as usize],
                    request.begin_line_vector_index + index as i32,
                    request.begin_line_vector_index + neighbor_tail,
                );
            }
        }

        let mut smallest_head_item_width = f64::MAX;
        let mut smallest_tail_item_width = f64::MAX;
        let mut best_head_improvement = 0.0;
        let mut best_tail_improvement = 0.0;
        let mut best_head_item_index = i32::MAX;
        let mut best_tail_item_index = i32::MAX;
        let mut best_head_line_index = i32::MAX;
        let mut best_tail_line_index = i32::MAX;
        for index in 0..count {
            let line_index = line_base + index as i32;
            if smallest_head_item_width > head_item_widths[index] && head_item_widths[index] > 0.0 {
                smallest_head_item_width = head_item_widths[index];
            }
            if best_head_improvement < head_item_drawback_improvements[index] {
                best_head_improvement = head_item_drawback_improvements[index];
                best_head_item_index = head_item_indexes[index];
                best_head_line_index = line_index;
            }
            let room = tail_item_widths[index] + adjusted_available_width - items_layout.line_item_widths[index];
            if items_layout.line_item_widths[index] <= adjusted_available_width
                && tail_item_widths[index] > 0.0
                && smallest_tail_item_width > room
            {
                smallest_tail_item_width = room;
            }
            if best_tail_improvement < tail_item_drawback_improvements[index] {
                best_tail_improvement = tail_item_drawback_improvements[index];
                best_tail_item_index = tail_item_indexes[index];
                best_tail_line_index = line_index;
            }
        }
        items_layout.smallest_head_item_width = smallest_head_item_width;
        items_layout.smallest_tail_item_width = smallest_tail_item_width;
        items_layout.best_equalizing_head_item_drawback_improvement = best_head_improvement;
        items_layout.best_equalizing_tail_item_drawback_improvement = best_tail_improvement;
        items_layout.best_equalizing_head_item_index = best_head_item_index;
        items_layout.best_equalizing_tail_item_index = best_tail_item_index;
        items_layout.best_equalizing_head_line_index = best_head_line_index;
        items_layout.best_equalizing_tail_line_index = best_tail_line_index;

        compute_items_layout_drawback(request.available_width, request.is_last_sized_line_stretch_enabled, &mut items_layout);
        items_layout
    }

    /// `ComputeItemsLayoutWithLockedItems` (LinedFlowLayout.cpp:1565-1816): stores the line
    /// counts of `items_layout` and measures every item, shrunk or (with `ItemsStretch.Fill`)
    /// expanded to the available width.
    #[allow(clippy::too_many_arguments)]
    fn compute_items_layout_with_locked_items(
        &mut self,
        items_layout: &ItemsLayout,
        available_width: f64,
        min_item_spacing: f64,
        actual_line_height: f64,
        average_aspect_ratio: f64,
        sized_items: [i32; 2],
        begin_line_vector_index: i32,
        is_last_sized_line_stretch_enabled: bool,
    ) {
        let [begin_sized_item_index, end_sized_item_index] = sized_items;
        let forward = begin_sized_item_index <= end_sized_item_index;
        let sized_line_count = items_layout.line_item_counts.len() as i32;
        for (index, &count) in items_layout.line_item_counts.iter().enumerate() {
            if let Some(slot) = self.s.line_item_counts.get_mut(begin_line_vector_index as usize + index) {
                *slot = count;
            }
        }
        let items_are_stretched = LinedFlowLayout::items_stretch(self.layout) == ITEMS_STRETCH_FILL;
        let mut sized_item_index = begin_sized_item_index;
        let mut line_vector_index = if forward { 0 } else { sized_line_count - 1 };
        loop {
            let line_items_count = items_layout.line_item_counts[line_vector_index as usize];
            let line_items_width = items_layout.line_item_widths[line_vector_index as usize];
            let min_item_spacings =
                if line_items_count > 1 { (f64::from(line_items_count) - 1.0) * min_item_spacing } else { 0.0 };
            let mut scale_factor = 1.0;
            let stretch_limit = if is_last_sized_line_stretch_enabled { sized_line_count } else { sized_line_count - 1 };
            if line_items_width - min_item_spacings > 0.0 {
                if line_items_width > available_width {
                    scale_factor = self.compute_line_shrink_factor(
                        forward,
                        sized_item_index,
                        line_items_count,
                        line_items_width,
                        available_width,
                        min_item_spacings,
                        actual_line_height,
                        average_aspect_ratio,
                    );
                } else if (!forward || line_vector_index < stretch_limit)
                    && line_items_width < available_width
                    && items_are_stretched
                {
                    scale_factor = self.compute_line_expand_factor(
                        forward,
                        sized_item_index,
                        line_items_count,
                        line_items_width,
                        available_width,
                        min_item_spacings,
                        actual_line_height,
                        average_aspect_ratio,
                    );
                }
            }

            for _ in 0..line_items_count {
                if self.s.items_info_first_index != -1 {
                    // Partial items info: the arrange width comes from the info, scaled.
                    let arrange_width = self.get_arrange_width_from_items_info(
                        sized_item_index,
                        actual_line_height,
                        average_aspect_ratio,
                        scale_factor,
                    );
                    self.set_arrange_width_from_items_info(sized_item_index, arrange_width);
                    if self.realized(sized_item_index)
                        && let Some(element) = self.realized_element(sized_item_index)
                    {
                        UIElement::measure(&element, size(arrange_width, actual_line_height as f32));
                    }
                } else if self.realized(sized_item_index)
                    && let Some(element) = self.realized_element(sized_item_index)
                {
                    if scale_factor != 1.0 {
                        let min_width = if scale_factor < 1.0 { min_width_of(&element).unwrap_or(0.0) } else { 0.0 };
                        let width = (min_width as f32).max((f64::from(desired(&element).width) * scale_factor) as f32);
                        UIElement::measure(&element, size(width, actual_line_height as f32));
                        let item_width = desired(&element).width;
                        self.s
                            .element_available_widths
                            .get_or_insert_with(WidthMap::new)
                            .entry(key_of(&element))
                            .or_insert((element.clone(), item_width));
                    } else {
                        // Measured even unscaled so the items fill their available width.
                        let arrange_width = desired(&element).width;
                        UIElement::measure(&element, size(arrange_width, actual_line_height as f32));
                    }
                }
                sized_item_index += if forward { 1 } else { -1 };
            }

            if (forward && line_vector_index == sized_line_count - 1) || (!forward && line_vector_index == 0) {
                break;
            }
            line_vector_index += if forward { 1 } else { -1 };
        }
    }

    /// `ComputeLineExpandFactor` (LinedFlowLayout.cpp:2488-2607): the scale (> 1) filling the
    /// available width, ignoring items capped by `MaxWidth` or stuck at `MinWidth`.
    #[allow(clippy::too_many_arguments)]
    fn compute_line_expand_factor(
        &mut self,
        forward: bool,
        sized_item_index: i32,
        line_items_count: i32,
        line_items_width: f64,
        available_width: f64,
        min_item_spacings: f64,
        actual_line_height: f64,
        average_aspect_ratio: f64,
    ) -> f64 {
        let uses_fast_path_layout = self.uses_fast_path_layout();
        let mut available_width = available_width - min_item_spacings;
        let mut line_items_width = line_items_width - min_item_spacings;
        let mut ignored: Vec<i32> = Vec::new();
        let rounding = self.s.rounding_scale_factor;
        let mut scale_factor;
        loop {
            let mut larger_scale_factor_needed = false;
            scale_factor = available_width / line_items_width;
            let mut sized_item_index_tmp = sized_item_index;
            for item_index in 0..line_items_count {
                if !ignored.contains(&item_index) {
                    let mut min_width = 0.0;
                    let mut max_width = f64::INFINITY;
                    let mut desired_width = 0.0;
                    let mut element = None;
                    if !uses_fast_path_layout && self.s.items_info_first_index == -1 {
                        element = if self.realized(sized_item_index_tmp) {
                            self.realized_element(sized_item_index_tmp)
                        } else {
                            None
                        };
                        if let Some(element) = element.as_ref()
                            && let Some(min) = min_width_of(element)
                        {
                            min_width = min;
                            max_width = max_width_of(element);
                            desired_width = f64::from(desired(element).width);
                        }
                    } else {
                        let (min, max, width) = self.items_info_width_limits(
                            sized_item_index_tmp,
                            uses_fast_path_layout,
                            actual_line_height,
                            average_aspect_ratio,
                            true,
                        );
                        if let Some(min) = min {
                            min_width = min;
                        }
                        if let Some(max) = max {
                            max_width = max;
                        }
                        desired_width = width;
                    }
                    if max_width < desired_width * scale_factor {
                        available_width = (available_width - max_width).max(0.0);
                        line_items_width = (line_items_width - desired_width).max(0.0);
                        ignored.push(item_index);
                        larger_scale_factor_needed = true;
                        break;
                    }
                    // Only elements measured without items info can stick to their MinWidth.
                    if let Some(element) = element.as_ref()
                        && (scale_factor - 1.0) * min_width > 1.0 / rounding
                        && (min_width - desired_width).abs() <= 1.0 / rounding
                    {
                        let scaled_available_size =
                            size((desired_width * scale_factor) as f32, actual_line_height as f32);
                        let scaled_desired_size = self.get_desired_size_for_available_size(
                            sized_item_index_tmp,
                            element,
                            scaled_available_size,
                            actual_line_height,
                        );
                        if scaled_desired_size.width != -1.0
                            && (min_width - f64::from(scaled_desired_size.width)).abs() <= 1.0 / rounding
                        {
                            // The desired width stays at MinWidth however wide the slot.
                            available_width = (available_width - min_width).max(0.0);
                            line_items_width = (line_items_width - min_width).max(0.0);
                            ignored.push(item_index);
                            larger_scale_factor_needed = true;
                            break;
                        }
                    }
                }
                sized_item_index_tmp += if forward { 1 } else { -1 };
            }
            if !(available_width > 0.0 && line_items_width > 0.0 && larger_scale_factor_needed) {
                break;
            }
        }
        scale_factor
    }

    /// The items-info branch shared by `ComputeLineExpandFactor` and `ComputeLineShrinkFactor`:
    /// (min width, max width, desired width) from the supplied ratio, the average standing in
    /// for a placeholder. The expand factor applies the minimum first, the shrink factor the
    /// maximum first, as upstream does.
    fn items_info_width_limits(
        &self,
        item_index: i32,
        uses_fast_path_layout: bool,
        actual_line_height: f64,
        average_aspect_ratio: f64,
        min_first: bool,
    ) -> (Option<f64>, Option<f64>, f64) {
        let mut desired_aspect_ratio = self.get_desired_aspect_ratio_from_items_info(item_index, uses_fast_path_layout);
        if desired_aspect_ratio <= 0.0 {
            desired_aspect_ratio = average_aspect_ratio;
        }
        let mut desired_width = desired_aspect_ratio * actual_line_height;
        let min_width = Some(self.get_min_width_from_items_info(item_index)).filter(|&width| width >= 0.0);
        let max_width = Some(self.get_max_width_from_items_info(item_index)).filter(|&width| width >= 0.0);
        if min_first {
            if let Some(min) = min_width {
                desired_width = desired_width.max(min);
            }
            if let Some(max) = max_width {
                desired_width = desired_width.min(max);
            }
        } else {
            if let Some(max) = max_width {
                desired_width = desired_width.min(max);
            }
            if let Some(min) = min_width {
                desired_width = desired_width.max(min);
            }
        }
        (min_width, max_width, desired_width)
    }

    /// `ComputeLineShrinkFactor` (LinedFlowLayout.cpp:2611-2710): the scale (< 1) fitting the
    /// available width, or 0 when MinWidths prevent it.
    #[allow(clippy::too_many_arguments)]
    fn compute_line_shrink_factor(
        &mut self,
        forward: bool,
        sized_item_index: i32,
        line_items_count: i32,
        line_items_width: f64,
        available_width: f64,
        min_item_spacings: f64,
        actual_line_height: f64,
        average_aspect_ratio: f64,
    ) -> f64 {
        let uses_fast_path_layout = self.uses_fast_path_layout();
        let mut available_width = available_width - min_item_spacings;
        let mut line_items_width = line_items_width - min_item_spacings;
        let mut ignored: Vec<i32> = Vec::new();
        let mut scale_factor;
        let mut smaller_scale_factor_needed;
        loop {
            smaller_scale_factor_needed = false;
            scale_factor = available_width / line_items_width;
            let mut sized_item_index_tmp = sized_item_index;
            for item_index in 0..line_items_count {
                if !ignored.contains(&item_index) {
                    let mut min_width = 0.0;
                    let mut desired_width = 0.0;
                    if !uses_fast_path_layout && self.s.items_info_first_index == -1 {
                        if self.realized(sized_item_index_tmp)
                            && let Some(element) = self.realized_element(sized_item_index_tmp)
                        {
                            min_width = min_width_of(&element).unwrap_or(0.0);
                            desired_width = f64::from(desired(&element).width);
                        }
                    } else {
                        let (min, _, width) = self.items_info_width_limits(
                            sized_item_index_tmp,
                            uses_fast_path_layout,
                            actual_line_height,
                            average_aspect_ratio,
                            false,
                        );
                        if let Some(min) = min {
                            min_width = min;
                        }
                        desired_width = width;
                    }
                    if min_width > desired_width * scale_factor {
                        available_width = (available_width - min_width).max(0.0);
                        line_items_width = (line_items_width - desired_width).max(0.0);
                        ignored.push(item_index);
                        smaller_scale_factor_needed = true;
                        break;
                    }
                }
                sized_item_index_tmp += if forward { 1 } else { -1 };
            }
            if !(available_width > 0.0 && line_items_width > 0.0 && smaller_scale_factor_needed) {
                break;
            }
        }
        if smaller_scale_factor_needed { 0.0 } else { scale_factor }
    }

    /// `GetItemDrawbackImprovement` (LinedFlowLayout.cpp:3861-3898); the last line is not graded
    /// while shorter than the available width.
    fn get_item_drawback_improvement(
        &self,
        moving_width: f64,
        available_width: f64,
        current_line_items_width: f64,
        neighbor_line_items_width: f64,
        current_line_index: i32,
        neighbor_line_index: i32,
    ) -> f64 {
        let last_line_index = self.get_line_count(self.s.average_items_per_line.1) - 1;
        let mut current_drawback = 0.0;
        if current_line_index != last_line_index || current_line_items_width > available_width {
            current_drawback = (current_line_items_width - available_width).powi(2);
        }
        if neighbor_line_index != last_line_index || neighbor_line_items_width > available_width {
            current_drawback += (neighbor_line_items_width - available_width).powi(2);
        }
        let mut new_drawback = 0.0;
        if current_line_index != last_line_index || current_line_items_width - moving_width > available_width {
            new_drawback = (current_line_items_width - moving_width - available_width).powi(2);
        }
        if neighbor_line_index != last_line_index || neighbor_line_items_width + moving_width > available_width {
            new_drawback += (neighbor_line_items_width + moving_width - available_width).powi(2);
        }
        current_drawback - new_drawback
    }

    /// `LockItemToLineInternal` (LinedFlowLayout.cpp:5635-5714).
    fn lock_item_to_line_internal(
        &self,
        internal_locked_item_indexes: &mut BTreeMap<i32, i32>,
        sized_lines: [i32; 2],
        sized_items: [i32; 2],
        line_index: i32,
        item_index: i32,
    ) -> bool {
        let [begin_sized_line_index, end_sized_line_index] = sized_lines;
        let [begin_sized_item_index, end_sized_item_index] = sized_items;
        if line_index > item_index {
            return false;
        }
        let line_count = self.get_line_count(self.s.average_items_per_line.1);
        if line_count - line_index > self.s.item_count - item_index
            || (begin_sized_line_index - line_index).abs() > (begin_sized_item_index - item_index).abs()
            || (end_sized_line_index - line_index).abs() > (end_sized_item_index - item_index).abs()
        {
            return false;
        }
        let (before_item, before_line) =
            self.get_next_locked_item(Some(internal_locked_item_indexes), false, line_count - 1, 0, item_index);
        let (after_item, after_line) =
            self.get_next_locked_item(Some(internal_locked_item_indexes), true, 0, line_count - 1, item_index);
        if (before_item == -1 || item_index - before_item >= line_index - before_line)
            && (after_item == -1 || after_item - item_index >= after_line - line_index)
        {
            internal_locked_item_indexes.insert(item_index, line_index);
            return true;
        }
        false
    }

    /// `GetNextLockedItem` (LinedFlowLayout.cpp:4951-5014): the closest internally or publicly
    /// locked item after (`forward`) or before `item_index`, within the line range.
    fn get_next_locked_item(
        &self,
        internal_locked_item_indexes: Option<&BTreeMap<i32, i32>>,
        forward: bool,
        begin_line_index: i32,
        end_line_index: i32,
        item_index: i32,
    ) -> (i32, i32) {
        let mut result = (-1, -1);
        let mut distance = i32::MAX;
        let maps = internal_locked_item_indexes.into_iter().chain(std::iter::once(&self.s.locked_item_indexes));
        for map in maps {
            for (&locked_item, &locked_line) in map {
                if forward
                    && locked_item > item_index
                    && locked_item - item_index < distance
                    && locked_line >= begin_line_index
                    && locked_line <= end_line_index
                {
                    distance = locked_item - item_index;
                    result = (locked_item, locked_line);
                } else if !forward
                    && locked_item < item_index
                    && item_index - locked_item < distance
                    && locked_line <= begin_line_index
                    && locked_line >= end_line_index
                {
                    distance = item_index - locked_item;
                    result = (locked_item, locked_line);
                }
            }
        }
        result
    }

    /// `LineHasLockedItem` (LinedFlowLayout.cpp:5441-5460).
    fn line_has_locked_item(&self, line_index: i32, before: bool, item_index: i32) -> bool {
        line_has_internal_locked_item(&self.s.locked_item_indexes, line_index, before, item_index)
    }

    /// `IsLockedItem` (LinedFlowLayout.cpp:5376-5405).
    fn is_locked_item(&self, forward: bool, begin_line_index: i32, end_line_index: i32, item_index: i32) -> bool {
        self.s.locked_item_indexes.get(&item_index).is_some_and(|&line_index| {
            if forward {
                line_index >= begin_line_index && line_index <= end_line_index
            } else {
                line_index <= begin_line_index && line_index >= end_line_index
            }
        })
    }
}

/// The fixed inputs of one `GetItemsLayout` evaluation.
struct LayoutRequest {
    scroll_viewport: f64,
    average_aspect_ratio: f64,
    available_width: f64,
    line_spacing: f64,
    actual_line_height: f64,
    sized_lines: [i32; 2],
    sized_items: [i32; 2],
    begin_line_vector_index: i32,
    is_last_sized_line_stretch_enabled: bool,
}

/// `GetItemWidthMultiplierThreshold` (LinedFlowLayout.cpp:4081-4090) without the test hook:
/// wrapping flips when the cumulated widths drift by more than twice the item width.
const ITEM_WIDTH_MULTIPLIER_THRESHOLD: f64 = 2.0;

/// `ComputeItemsLayoutDrawback` (LinedFlowLayout.cpp:1517-1561): the sum of line width
/// deltas, squared when short and cubed when too wide.
fn compute_items_layout_drawback(available_width: f64, is_last_sized_line_stretch_enabled: bool, items_layout: &mut ItemsLayout) {
    let sized_line_count = items_layout.line_item_widths.len();
    let line_vector_count =
        if is_last_sized_line_stretch_enabled { sized_line_count } else { sized_line_count.saturating_sub(1) };
    if line_vector_count == 0 {
        items_layout.drawback = 0.0;
        return;
    }
    let mut drawback = 0.0;
    for &width in &items_layout.line_item_widths[..line_vector_count] {
        let delta = width - available_width;
        if delta != 0.0 {
            drawback += delta.powf(if delta > 0.0 { 3.0 } else { 2.0 });
        }
    }
    if !is_last_sized_line_stretch_enabled {
        let delta = items_layout.line_item_widths[sized_line_count - 1] - available_width;
        if delta > 0.0 {
            drawback += delta.powf(3.0);
        }
    }
    items_layout.drawback = drawback;
}

fn has_multi_item_line(items_layout: &ItemsLayout) -> bool {
    items_layout.line_item_widths.len() > 1 && items_layout.line_item_counts.iter().any(|&count| count > 1)
}

/// `IsItemsLayoutContractionWorthy` (LinedFlowLayout.cpp:5281-5303).
fn is_items_layout_contraction_worthy(items_layout: &ItemsLayout) -> bool {
    items_layout.smallest_tail_item_width != f64::MAX
        && items_layout.smallest_tail_item_width != 0.0
        && has_multi_item_line(items_layout)
}

/// `IsItemsLayoutEqualizationWorthy` (LinedFlowLayout.cpp:5305-5329).
fn is_items_layout_equalization_worthy(items_layout: &ItemsLayout, with_head_item: bool) -> bool {
    let index = if with_head_item {
        items_layout.best_equalizing_head_item_index
    } else {
        items_layout.best_equalizing_tail_item_index
    };
    index != i32::MAX && has_multi_item_line(items_layout)
}

/// `IsItemsLayoutExpansionWorthy` (LinedFlowLayout.cpp:5332-5373): a line is wider than the
/// width being tried.
fn is_items_layout_expansion_worthy(items_layout: &ItemsLayout) -> bool {
    items_layout.smallest_head_item_width != f64::MAX
        && items_layout.smallest_head_item_width != 0.0
        && has_multi_item_line(items_layout)
        && items_layout
            .line_item_widths
            .iter()
            .any(|&width| width > items_layout.available_line_items_width)
}

/// `LineHasInternalLockedItem` (LinedFlowLayout.cpp:5419-5439).
fn line_has_internal_locked_item(map: &BTreeMap<i32, i32>, line_index: i32, before: bool, item_index: i32) -> bool {
    map.iter().any(|(&locked_item, &locked_line)| {
        locked_line == line_index && ((before && locked_item <= item_index) || (!before && locked_item >= item_index))
    })
}

/// `GetArrangeWidth` (LinedFlowLayout.cpp:3380-3416): the ratio's width clamped to the limits
/// (< 0 meaning none), then scaled and clamped again on the side the scale moves towards.
fn get_arrange_width(desired_aspect_ratio: f64, min_width: f64, max_width: f64, actual_line_height: f64, scale_factor: f64) -> f64 {
    let min_width = min_width.max(0.0);
    let mut arrange_width = (desired_aspect_ratio * actual_line_height).max(min_width);
    if max_width >= 0.0 {
        arrange_width = arrange_width.min(max_width);
    }
    if scale_factor != 1.0 {
        arrange_width *= scale_factor;
        if scale_factor < 1.0 {
            arrange_width = arrange_width.max(min_width);
        }
        if max_width >= 0.0 && scale_factor > 1.0 {
            arrange_width = arrange_width.min(max_width);
        }
    }
    arrange_width
}

/// `GetLineIndexFromAverageItemsPerLine` (LinedFlowLayout.cpp:4815-4824).
fn get_line_index_from_average_items_per_line(item_index: i32, average_items_per_line: f64) -> i32 {
    (f64::from(item_index) / average_items_per_line.max(1.0)) as i32
}

/// The `std::clamp(newLast, newFirst, itemCount - 1)` of `EnsureItemRangeFastPath`, made total:
/// WinUI's clamp asserts on `lo > hi` where `Ord::clamp` panics. Line data can be stale after a
/// collection shrink, so the first index is bounded before the last is clamped (WR-06). `None`
/// for an empty collection.
fn bound_realized_item_range(first: i32, last: i32, item_count: i32) -> Option<(i32, i32)> {
    if item_count <= 0 {
        return None;
    }
    let first = first.clamp(0, item_count - 1);
    Some((first, last.clamp(first, item_count - 1)))
}

/// `SnapAverageItemsPerLine` (LinedFlowLayout.cpp:7428-7457): snaps to a power of 1.1, keeping
/// the old pair when the raw values are within 0.1 of each other.
fn snap_average_items_per_line(old_raw: f64, new_raw: f64) -> (f64, f64) {
    const VALUE_POWER: f64 = 1.1;
    const DISTANCE_THRESHOLD: f64 = 0.1;
    let old_snapped = if old_raw == 0.0 { 0.0 } else { snap_to_power(old_raw, VALUE_POWER) };
    let new_snapped = if new_raw == 0.0 { 0.0 } else { snap_to_power(new_raw, VALUE_POWER) };
    if old_snapped != new_snapped && (old_raw - new_raw).abs() <= DISTANCE_THRESHOLD {
        return (old_raw, old_snapped);
    }
    (new_raw, new_snapped)
}

/// `SnapToPower` (LinedFlowLayout.cpp:7461-7503): the closest power of `value_power`.
fn snap_to_power(value: f64, value_power: f64) -> f64 {
    let value_exp = (value.ln() / value_power.ln()).ceil();
    let ceil = value_power.powf(value_exp);
    let floor = ceil / value_power;
    if (ceil - value).abs() <= (floor - value).abs() { ceil } else { floor }
}


/// The `hresult_error` cases of `LinedFlowLayout`'s public API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinedFlowLayoutError {
    /// An item index outside `[0, ItemCount)` (`hresult_out_of_bounds`, T-07-50).
    OutOfRange,
}

/// Entry points for `Microsoft.UI.Xaml.Controls.LinedFlowLayout`.
pub struct LinedFlowLayout;

impl LinedFlowLayout {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LINED_FLOW_LAYOUT_VTABLE
    }

    /// Creates a `LinedFlowLayout` (`new LinedFlowLayout()`).
    pub fn create() -> Strong<DependencyObject> {
        create_lined_flow_layout(TypeIndex(TYPE_LINEDFLOWLAYOUT))
    }

    /// An app subclass instance: `vtable` chains to [`Self::class_vtable`]; `ctx` is read back
    /// with `Layout::ctx`.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        create_with(type_index, vtable, ctx)
    }

    /// Whether `object` is a `LinedFlowLayout` (or derived).
    pub fn is_lined_flow_layout(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_LINEDFLOWLAYOUT), object.type_index())
    }

    /// `MeasureOverride(context, availableSize)` (LinedFlowLayout.cpp:250-504).
    pub fn measure_override(
        layout: &DependencyObject,
        context: &Strong<DependencyObject>,
        available_size: SizeF,
    ) -> SizeF {
        with_engine(layout, SizeF::default(), |e| e.measure_override(context, available_size))
    }

    /// `ArrangeOverride(context, finalSize)` (LinedFlowLayout.cpp:506-528).
    pub fn arrange_override(
        layout: &DependencyObject,
        context: &Strong<DependencyObject>,
        final_size: SizeF,
    ) -> SizeF {
        with_engine(layout, (), |e| {
            if e.s.previous_available_width.is_infinite() {
                e.arrange_unconstrained_line(context);
            } else {
                e.arrange_constrained_lines(context);
            }
        });
        final_size
    }

    /// `ItemsJustification`.
    pub fn items_justification(layout: &DependencyObject) -> i64 {
        enum_value(layout, PROP_LINEDFLOWLAYOUT_ITEMSJUSTIFICATION)
    }

    /// Sets `ItemsJustification` (`ITEMS_JUSTIFICATION_*`).
    pub fn set_items_justification(layout: &DependencyObject, value: i64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_LINEDFLOWLAYOUT_ITEMSJUSTIFICATION), Value::Enum(value))
    }

    /// `ItemsStretch`.
    pub fn items_stretch(layout: &DependencyObject) -> i64 {
        enum_value(layout, PROP_LINEDFLOWLAYOUT_ITEMSSTRETCH)
    }

    /// Sets `ItemsStretch` (`ITEMS_STRETCH_*`).
    pub fn set_items_stretch(layout: &DependencyObject, value: i64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_LINEDFLOWLAYOUT_ITEMSSTRETCH), Value::Enum(value))
    }

    /// `MinItemSpacing`.
    pub fn min_item_spacing(layout: &DependencyObject) -> f64 {
        f64_value(layout, PROP_LINEDFLOWLAYOUT_MINITEMSPACING, 0.0)
    }

    /// Sets `MinItemSpacing`.
    pub fn set_min_item_spacing(layout: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_LINEDFLOWLAYOUT_MINITEMSPACING), Value::F64(value))
    }

    /// `LineSpacing`.
    pub fn line_spacing(layout: &DependencyObject) -> f64 {
        f64_value(layout, PROP_LINEDFLOWLAYOUT_LINESPACING, 0.0)
    }

    /// Sets `LineSpacing`.
    pub fn set_line_spacing(layout: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_LINEDFLOWLAYOUT_LINESPACING), Value::F64(value))
    }

    /// `LineHeight` (NaN: the first item's desired height).
    pub fn line_height(layout: &DependencyObject) -> f64 {
        f64_value(layout, PROP_LINEDFLOWLAYOUT_LINEHEIGHT, f64::NAN)
    }

    /// Sets `LineHeight`.
    pub fn set_line_height(layout: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        layout.set_value(PropertyIndex(PROP_LINEDFLOWLAYOUT_LINEHEIGHT), Value::F64(value))
    }

    /// `ActualLineHeight` (read-only).
    pub fn actual_line_height(layout: &DependencyObject) -> f64 {
        f64_value(layout, PROP_LINEDFLOWLAYOUT_ACTUALLINEHEIGHT, 0.0)
    }

    /// Subscribes to `ItemsInfoRequested` (`EVENT_LINEDFLOWLAYOUT_ITEMSINFOREQUESTED`): the
    /// handler's `RoutedEventArgs` payload is the `LinedFlowLayoutItemsInfoRequestedEventArgs`
    /// (`Strong<DependencyObject>`). While a handler is attached, measure passes with a
    /// constrained width try the fast path first.
    pub fn add_items_info_requested(
        layout: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        add_handler_record(layout, EventIndex(EVENT_LINEDFLOWLAYOUT_ITEMSINFOREQUESTED), handler, ctx, release, false)
    }

    /// Unsubscribes an `ItemsInfoRequested` handler; whether one was removed.
    pub fn remove_items_info_requested(layout: &DependencyObject, token: HandlerToken) -> bool {
        remove_handler_record(layout, token).is_some()
    }

    /// `InvalidateItemsInfo()` (LinedFlowLayout.cpp:5133-5138): discards the gathered items info
    /// and forces a complete re-layout, so `ItemsInfoRequested` is raised again.
    pub fn invalidate_items_info(layout: &DependencyObject) {
        invalidate_layout(layout, true, true, true);
    }

    /// `LockItemToLine(itemIndex)` (LinedFlowLayout.cpp:56-183): locks the item onto the line it
    /// currently occupies and returns that line index. Returns -1 when called before the first
    /// measure pass has established an average items per line, and
    /// [`LinedFlowLayoutError::OutOfRange`] for an index outside the collection. Locks last
    /// until the collection or the average items per line changes (`ItemsUnlocked`).
    pub fn lock_item_to_line(layout: &DependencyObject, item_index: i32) -> Result<i32, LinedFlowLayoutError> {
        with_engine(layout, Err(LinedFlowLayoutError::OutOfRange), |e| e.lock_item_to_line(item_index))
    }

    /// Subscribes to `ItemsUnlocked` (`EVENT_LINEDFLOWLAYOUT_ITEMSUNLOCKED`): raised with a null
    /// args object when previously locked items are cleared because the source collection or the
    /// average items per line changed.
    pub fn add_items_unlocked(
        layout: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut c_void,
        release: Option<ReleaseFn>,
    ) -> HandlerToken {
        add_handler_record(layout, EventIndex(EVENT_LINEDFLOWLAYOUT_ITEMSUNLOCKED), handler, ctx, release, false)
    }

    /// Unsubscribes an `ItemsUnlocked` handler; whether one was removed.
    pub fn remove_items_unlocked(layout: &DependencyObject, token: HandlerToken) -> bool {
        remove_handler_record(layout, token).is_some()
    }

    /// `RequestedRangeStartIndex` (LinedFlowLayout.cpp:7114-7117): the first item the items
    /// info covers (0 on the fast path, -1 with none). An app whose sizing info changed outside
    /// the requested range need not call [`Self::invalidate_items_info`].
    pub fn requested_range_start_index(layout: &DependencyObject) -> i32 {
        with_state(layout, -1, |state| {
            if uses_fast_path_layout_of(state) { 0 } else { state.items_info_first_index }
        })
    }

    /// `RequestedRangeLength` (LinedFlowLayout.cpp:7123-7126): how many items the items info
    /// covers (the item count on the fast path).
    pub fn requested_range_length(layout: &DependencyObject) -> i32 {
        with_state(layout, 0, |state| {
            if uses_fast_path_layout_of(state) {
                state.item_count
            } else {
                state.items_info_desired_aspect_ratios.len() as i32
            }
        })
    }
}

/// Reads the layout's state outside a measure pass (`default` while one has it moved out).
fn with_state<R>(layout: &DependencyObject, default: R, f: impl FnOnce(&State) -> R) -> R {
    match fields_of(layout) {
        Some(fields) => match fields.state.try_borrow() {
            Ok(state) => f(&state),
            Err(_) => default,
        },
        None => default,
    }
}

/// `UsesFastPathLayout` over a borrowed state.
fn uses_fast_path_layout_of(state: &State) -> bool {
    !state.items_info_arrange_widths.is_empty() && state.items_info_first_index == -1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_to_power_picks_the_closest_power_of_1_1() {
        // 1.1^14 = 3.7975, 1.1^15 = 4.1772.
        assert!((snap_to_power(3.75, 1.1) - 1.1f64.powi(14)).abs() < 1e-9);
        assert!((snap_to_power(4.1, 1.1) - 1.1f64.powi(15)).abs() < 1e-9);
        // 3.95 -> 1.1^14; 4.00 would snap to 1.1^15 but stays within 0.1 of 3.95.
        let (raw, snapped) = snap_average_items_per_line(3.95, 4.0);
        assert_eq!(raw, 3.95);
        assert!((snapped - 1.1f64.powi(14)).abs() < 1e-9);
    }

    #[test]
    fn drawback_grades_long_lines_cubed_and_short_lines_squared() {
        let mut layout = ItemsLayout { line_item_widths: vec![110.0, 90.0, 50.0], ..ItemsLayout::default() };
        compute_items_layout_drawback(100.0, false, &mut layout);
        // The short last line is not graded.
        assert_eq!(layout.drawback, 1000.0 + 100.0);
        compute_items_layout_drawback(100.0, true, &mut layout);
        assert_eq!(layout.drawback, 1000.0 + 100.0 + 2500.0);
    }

    /// WR-06 regression: stale line data or an empty collection must not panic in `clamp`.
    #[test]
    fn realized_item_range_is_bounded_without_panicking() {
        assert_eq!(bound_realized_item_range(2, 7, 10), Some((2, 7)));
        assert_eq!(bound_realized_item_range(2, 30, 10), Some((2, 9)));
        // The first realized index from stale lines lies past the shrunken collection.
        assert_eq!(bound_realized_item_range(12, 15, 10), Some((9, 9)));
        assert_eq!(bound_realized_item_range(0, -1, 0), None);
    }
}
