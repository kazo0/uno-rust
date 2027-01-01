//! `Microsoft.UI.Xaml.Controls.Primitives.OrientedVirtualizingPanel`: the base of the
//! virtualizing panels that drive the legacy `ItemContainerGenerator` path and implement
//! `IScrollInfo` (LAYT-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/OrientedVirtualizingPanel_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/OrientedVirtualizingPanel_Partial.h
//! Implements: Microsoft.UI.Xaml.Controls.Primitives.OrientedVirtualizingPanel
//!
//! Ported in 07-29:
//! - Scrolling (`IScrollInfo`, `:101-672`): `LineUp/Down/Left/Right`, `PageUp/Down/Left/Right`,
//!   `MouseWheelUp/Down/Left/Right`, `SetHorizontal/VerticalOffset`, `CanHorizontally/VerticallyScroll`,
//!   `Extent*/Viewport*/HorizontalOffset/VerticalOffset/ScrollOwner` and `MakeVisible` (WinUI
//!   returns an empty rect — `:484-504`).
//! - The generation loop helpers: `IndexToGeneratorPositionForStart` (`:2453-2485`),
//!   `InsertContainer`/`AddContainerFromGenerator` (`:1311-1557`), `GeneratePreviousChild`
//!   (`:1561-1618`), `GeneratePreviousItems`/`FillRemainingSpace` (`:930-1133`),
//!   `PreviousChildIsGenerated` (`:1441-1463`), `MeasureChild` (`:2663-2696`).
//! - Scrolling data: `ComputeIndexOfFirstVisibleItem` (`:1270-1282`), `ComputeLogicalExtent`
//!   (`:892-925`), `UpdateLogicalScrollData` (`:1138-1266`), `SetAndVerifyScrollingData`
//!   (`:2738-2770`), `ComputePixelOffset` (`:800-887`), `ComputePhysicalFromLogicalOffset`
//!   (`:2774-2821`), `Translate{Vertical,Horizontal}PixelDeltaToOffset` (`:2929-3251`),
//!   `ComputeTotalRealizedChildrenDimension` (`:4177-4235`),
//!   `ComputeUnrealizedChildrenEstimatedDimension` (`:4237-4260`).
//! - Container cleanup and recycling: `CleanupContainers` (`:1971-2171`, the focus-trail
//!   checks of VSP's override `:1411-1608`), `CleanupRange` (`:2534-2606`), `NotifyCleanupItem`
//!   (`:2489-2512`), `AdjustCacheWindow`/`IsOutsideCacheWindow` (`:1873-1920`),
//!   `IsInsideViewWindowLocationBased` (`:1923-1959`), `CollectRecycledContainers`
//!   (`:2394-2449`), `ChildIndexFromRealizedIndex` (`:2347-2389`),
//!   `EnsureRealizedChildren` (`:2175-2202`), `AdjustFirstVisibleChildIndex` (`:2642-2659`).
//! - Collection changes: `OnItemsChanged`/`OnItemsAdd`/`OnItemsReplace`/`OnItemsRemove`/
//!   `RemoveChildRange` (`:735-779`, `:1622-1870`), `OnClearChildren` (`:783-794`).
//! - Arrange helpers: `ArrangeExtraContainers` (`:4591-4680`), `GetItemsBounds`,
//!   `GetLastItemIndexInViewport`, `GetItemsPerPage`, `VisibleStartItemIndex`,
//!   `IsFirstItemInLine`, `GetGeneratedIndex`, `GetDesiredSize`, `GetSizeOfFirstVisibleChild`.
//! - `AreScrollSnapPointsRegular` (`:3602-3611`): the base answers `true`; `VirtualizingStackPanel`
//!   overrides it with the property.
//!
//! Differences forced by the Rust core:
//! - DirectManipulation zoom, layout transitions (`SetIsEntering`, `CancelTransition`,
//!   `IsLocationValid`) and `OffsetMemento` (a cache of the last wheel delta translation) are
//!   not ported; `Translate*PixelDeltaToOffset` computes the same result every time.
//! - The snap-point change notifications (`HorizontalSnapPointsChanged`/
//!   `VerticalSnapPointsChanged`) are not in the API model, so `NotifySnapPointsChanges` is a
//!   no-op; the snap-point getters are still answered on demand.
//! - `IsContainerDragDropOwner` (ListViewBase) has no caller until ListViewBase lands (08-04).
//! - `ScrollOwner` is the hosting `ScrollContentPresenter` (the port's scroll client); the
//!   presenter's `HookupScrollingComponents` equivalent is in `scroll_content_presenter.rs`.
//!
//! The state lives in the `VirtualizingPanel` class-data `subclass` slot
//! (`virtualizing_panel::set_vp_subclass`) so it shares `PanelData::extra` with the base
//! `VirtualizingPanel` fields.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_ORIENTEDVIRTUALIZINGPANEL_CANHORIZONTALLYSCROLL,
    PROP_ORIENTEDVIRTUALIZINGPANEL_CANVERTICALLYSCROLL,
    PROP_ORIENTEDVIRTUALIZINGPANEL_EXTENTHEIGHT, PROP_ORIENTEDVIRTUALIZINGPANEL_EXTENTWIDTH,
    PROP_ORIENTEDVIRTUALIZINGPANEL_HORIZONTALOFFSET,
    PROP_ORIENTEDVIRTUALIZINGPANEL_SCROLLOWNER,
    PROP_ORIENTEDVIRTUALIZINGPANEL_VERTICALOFFSET,
    PROP_ORIENTEDVIRTUALIZINGPANEL_VIEWPORTHEIGHT,
    PROP_ORIENTEDVIRTUALIZINGPANEL_VIEWPORTWIDTH, TYPE_ORIENTEDVIRTUALIZINGPANEL,
};
use uno_props::{ClassVTable, CollectionChange, DependencyObject, PropertyChange, Value};
use uno_types::{RectF, SizeF};

use crate::focus_events::FocusState;
use crate::item_collection::ItemCollection;
use crate::items_control::ItemsControl;
use crate::panel::{Panel, panel_default_value, panel_for_each_child};
use crate::scroll_content_presenter::validate_input_offset;
use crate::scrolling::scroll_content_presenter_managed::{are_close, scroller};
use crate::ui_element::UIElement;
use crate::ui_element_collection::UIElementCollection;
use crate::virtualization::item_container_generator::{
    GeneratorDirection, GeneratorPosition, ItemContainerGenerator, ItemsChangedEventArgs,
};
use crate::virtualization::layout_strategy_base::Orientation;
use crate::virtualization::virtualizing_panel::{
    VirtualizingPanel, VirtualizingPanelOverrides, drain_virtualizing_panel_class_data,
    set_vp_subclass, take_vp_subclass, vp_subclass, vp_subclass_mut,
};

/// `VirtualizationMode_Standard` / `VirtualizationMode_Recycling` enum values.
pub(crate) const VIRTUALIZATION_MODE_STANDARD: i64 = 0;
pub(crate) const VIRTUALIZATION_MODE_RECYCLING: i64 = 1;

/// `VirtualizingPanel::ExtraContainerArrangeOffset` (`VirtualizingPanel_Partial.cpp:14`).
pub(crate) const EXTRA_CONTAINER_ARRANGE_OFFSET: f32 = 50000.0;

/// `ScrollViewerLineDelta` (`ScrollViewer.focus.cs` / WinUI): one line is 16 px.
const SCROLL_VIEWER_LINE_DELTA: f64 = 16.0;
/// `ScrollViewerDefaultMouseWheelDelta` (`WHEEL_DELTA`).
const SCROLL_VIEWER_DEFAULT_MOUSE_WHEEL_DELTA: f64 = 120.0;

/// `ScrollIntoViewAlignment` enum values.
pub(crate) const SCROLL_INTO_VIEW_DEFAULT: i64 = 0;
pub(crate) const SCROLL_INTO_VIEW_LEADING: i64 = 1;

/// `CleanUpVirtualizedItemEventArgs` payload: the item and container being cleaned up, and the
/// app's `Cancel` answer (`CleanUpVirtualizedItemEventArgs` properties).
pub struct CleanUpVirtualizedItemEventArgs {
    /// `Value`: the data item.
    pub value: Value,
    /// `UIElement`: the container.
    pub ui_element: Option<Strong<DependencyObject>>,
    /// `Cancel`: set by a handler to keep the container realized.
    pub cancel: bool,
}

/// `OnCleanUpVirtualizedItem` overridable: `(panel, args)`.
pub type OnCleanUpVirtualizedItemOverrideFn =
    fn(panel: &Strong<DependencyObject>, args: &mut CleanUpVirtualizedItemEventArgs);

/// `BringIndexIntoView(index)` overridable: `(panel, index)`.
pub type BringIndexIntoViewOverrideFn = fn(panel: &Strong<DependencyObject>, index: i32);

/// Overridables added by `OrientedVirtualizingPanel` (the protected virtuals).
pub struct OrientedVirtualizingPanelOverrides {
    /// `OnCleanUpVirtualizedItemProtected`: `VirtualizingStackPanel` raises the event here.
    pub on_clean_up_virtualized_item_protected: Option<OnCleanUpVirtualizedItemOverrideFn>,
    /// `BringIndexIntoView`: `VirtualizingStackPanel` scrolls the index into view here.
    pub bring_index_into_view: Option<BringIndexIntoViewOverrideFn>,
}

impl OrientedVirtualizingPanelOverrides {
    /// A table that overrides nothing.
    pub const NONE: OrientedVirtualizingPanelOverrides = OrientedVirtualizingPanelOverrides {
        on_clean_up_virtualized_item_protected: None,
        bring_index_into_view: None,
    };
}

static VP_OVERRIDES: VirtualizingPanelOverrides = VirtualizingPanelOverrides {
    on_items_changed: Some(ovp_on_items_changed),
    on_clear_children: Some(ovp_on_clear_children),
    bring_index_into_view: Some(ovp_bring_index_into_view),
};

/// The panel's `IScrollInfo` scroll data (`ScrollData.h:20-85`), in logical units (items).
#[derive(Clone, Copy, Default)]
pub(crate) struct ScrollData {
    pub(crate) viewport: SizeF,
    pub(crate) extent: SizeF,
    pub(crate) offset_x: f64,
    pub(crate) offset_y: f64,
    pub(crate) computed_x: f64,
    pub(crate) computed_y: f64,
    pub(crate) arranged_x: f64,
    pub(crate) arranged_y: f64,
    pub(crate) max_desired_size: SizeF,
}

/// VSP-only fields (`VirtualizingStackPanel_Partial.h:16-21`).
pub(crate) struct VspState {
    pub(crate) new_items_start_position: f32,
    pub(crate) viewport_size_in_pixels: f64,
}

impl VspState {
    pub(crate) fn new() -> Self {
        VspState {
            new_items_start_position: 0.0,
            viewport_size_in_pixels: 0.0,
        }
    }
}

/// `OrientedVirtualizingPanel`'s state (the fields of `OrientedVirtualizingPanel_Partial.h:33-107`).
#[allow(dead_code)]
pub(crate) struct OvpState {
    pub(crate) scroll: ScrollData,
    pub(crate) visible_start: i32,
    pub(crate) visible_count: i32,
    pub(crate) items_count: u32,
    pub(crate) cache_start: i32,
    pub(crate) first_visible_child_index: i32,
    pub(crate) before_trail: i32,
    pub(crate) after_trail: i32,
    pub(crate) items_per_line: u32,
    pub(crate) line_count: u32,
    pub(crate) virtualization_mode: i64,
    pub(crate) is_virtualizing: bool,
    pub(crate) realized_children: Option<Vec<Strong<DependencyObject>>>,
    pub(crate) in_measure: bool,
    pub(crate) item_based_scrolling: bool,
    pub(crate) precache_window_size: f64,
    pub(crate) precache_before_trail_size: f64,
    pub(crate) precache_after_trail_size: f64,
    pub(crate) arranged_items_rect: RectF,
    pub(crate) last_set_available_size: SizeF,
    pub(crate) last_set_child_layout_slot_size: SizeF,
    pub(crate) index_to_ensure_in_view: i32,
    pub(crate) should_measure_buffers: bool,
    pub(crate) is_generating_new_containers: bool,
    pub(crate) scroll_owner: Option<Weak<DependencyObject>>,
    pub(crate) zoom_factor: f32,
    pub(crate) can_horizontally_scroll: bool,
    pub(crate) can_vertically_scroll: bool,
    pub(crate) ignoring_transitions: bool,
    pub(crate) orientation: i64,
    pub(crate) regular_snap_point_key: f32,
    pub(crate) lower_margin_snap_point_key: f32,
    pub(crate) upper_margin_snap_point_key: f32,
    pub(crate) are_snap_points_keys_horizontal: bool,
    pub(crate) irregular_snap_point_keys: Vec<f32>,
    pub(crate) irregular_snap_point_keys_offset: f32,
    pub(crate) vsp: VspState,
}

impl OvpState {
    pub(crate) fn new() -> Self {
        OvpState {
            scroll: ScrollData::default(),
            visible_start: -1,
            visible_count: 0,
            items_count: 0,
            cache_start: 0,
            first_visible_child_index: -1,
            before_trail: 0,
            after_trail: 0,
            items_per_line: 1,
            line_count: 0,
            virtualization_mode: VIRTUALIZATION_MODE_STANDARD,
            is_virtualizing: false,
            realized_children: None,
            in_measure: false,
            item_based_scrolling: false,
            precache_window_size: 200.0,
            precache_before_trail_size: 0.0,
            precache_after_trail_size: 0.0,
            arranged_items_rect: RectF::default(),
            last_set_available_size: SizeF::default(),
            last_set_child_layout_slot_size: SizeF::default(),
            index_to_ensure_in_view: -1,
            should_measure_buffers: false,
            is_generating_new_containers: false,
            scroll_owner: None,
            zoom_factor: 1.0,
            can_horizontally_scroll: false,
            can_vertically_scroll: false,
            ignoring_transitions: false,
            orientation: 0,
            regular_snap_point_key: -1.0,
            lower_margin_snap_point_key: 0.0,
            upper_margin_snap_point_key: 0.0,
            are_snap_points_keys_horizontal: false,
            irregular_snap_point_keys: Vec::new(),
            irregular_snap_point_keys_offset: 0.0,
            vsp: VspState::new(),
        }
    }
}

pub(crate) static ORIENTED_VIRTUALIZING_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ORIENTEDVIRTUALIZINGPANEL),
    base: Some(VirtualizingPanel::class_vtable()),
    create: Some(create_oriented_virtualizing_panel),
    on_property_changed: Some(ovp_property_changed),
    default_value: Some(oriented_virtualizing_panel_default_value),
    drain_class_data: Some(drain_ovp_class_data),
    for_each_child: Some(panel_for_each_child),
    overrides: Some(&VP_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_oriented_virtualizing_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_oriented_virtualizing_panel_with(type_index, &ORIENTED_VIRTUALIZING_PANEL_VTABLE)
}

/// Shared constructor: `VirtualizingStackPanel` passes its own vtable.
pub(crate) fn create_oriented_virtualizing_panel_with(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let object = VirtualizingPanel::create_derived(type_index, vtable);
    set_vp_subclass(&object, OvpState::new());
    object
}

pub(crate) fn drain_ovp_class_data(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    if let Some(state) = take_vp_subclass::<OvpState>(object)
        && let Some(realized) = state.realized_children
    {
        out.extend(realized);
    }
    drain_virtualizing_panel_class_data(object, out);
}

fn ovp_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = ORIENTED_VIRTUALIZING_PANEL_VTABLE.base.and_then(|base| base.find_property_changed()) {
        base(object, change);
    }
    match change.property.0 {
        PROP_ORIENTEDVIRTUALIZINGPANEL_CANHORIZONTALLYSCROLL => {
            let value = matches!(change.new_value, Value::Bool(true));
            let changed = st_mut(object, |state| {
                let changed = state.can_horizontally_scroll != value;
                state.can_horizontally_scroll = value;
                changed
            })
            .unwrap_or(false);
            if changed {
                UIElement::invalidate_measure(object);
            }
        }
        PROP_ORIENTEDVIRTUALIZINGPANEL_CANVERTICALLYSCROLL => {
            let value = matches!(change.new_value, Value::Bool(true));
            let changed = st_mut(object, |state| {
                let changed = state.can_vertically_scroll != value;
                state.can_vertically_scroll = value;
                changed
            })
            .unwrap_or(false);
            if changed {
                UIElement::invalidate_measure(object);
            }
        }
        PROP_ORIENTEDVIRTUALIZINGPANEL_SCROLLOWNER => {
            let new_owner = match &change.new_value {
                Value::Object(owner) => Some(owner.clone()),
                _ => None,
            };
            set_scroll_owner_impl(object, new_owner.as_ref());
        }
        _ => {}
    }
}

fn ovp_bring_index_into_view(panel: &Strong<DependencyObject>, index: i32) {
    if let Some(hook) = panel
        .class()
        .overrides_chain::<OrientedVirtualizingPanelOverrides>()
        .find_map(|table| table.bring_index_into_view)
    {
        hook(panel, index);
    }
}

/// `oriented_virtualizing_panel_default_value`: the read-only `IScrollInfo` properties and the
/// two `Can*Scroll` properties.
pub(crate) fn oriented_virtualizing_panel_default_value(
    object: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    let state = st(object, |state| {
        (
            state.scroll,
            state.can_horizontally_scroll,
            state.can_vertically_scroll,
            state.scroll_owner.as_ref().and_then(Weak::upgrade),
        )
    });
    let (scroll, can_h, can_v, owner) = state?;
    match property.0 {
        PROP_ORIENTEDVIRTUALIZINGPANEL_CANHORIZONTALLYSCROLL => Some(Value::Bool(can_h)),
        PROP_ORIENTEDVIRTUALIZINGPANEL_CANVERTICALLYSCROLL => Some(Value::Bool(can_v)),
        PROP_ORIENTEDVIRTUALIZINGPANEL_EXTENTHEIGHT => Some(Value::F64(f64::from(scroll.extent.height))),
        PROP_ORIENTEDVIRTUALIZINGPANEL_EXTENTWIDTH => Some(Value::F64(f64::from(scroll.extent.width))),
        PROP_ORIENTEDVIRTUALIZINGPANEL_HORIZONTALOFFSET => Some(Value::F64(scroll.computed_x)),
        PROP_ORIENTEDVIRTUALIZINGPANEL_VERTICALOFFSET => Some(Value::F64(scroll.computed_y)),
        PROP_ORIENTEDVIRTUALIZINGPANEL_VIEWPORTHEIGHT => Some(Value::F64(f64::from(scroll.viewport.height))),
        PROP_ORIENTEDVIRTUALIZINGPANEL_VIEWPORTWIDTH => Some(Value::F64(f64::from(scroll.viewport.width))),
        PROP_ORIENTEDVIRTUALIZINGPANEL_SCROLLOWNER => Some(match owner {
            Some(owner) => Value::Object(owner),
            None => Value::Null,
        }),
        _ => panel_default_value(object, property),
    }
}

// ---- State access ------------------------------------------------------------------------

fn st<R>(panel: &DependencyObject, f: impl FnOnce(&OvpState) -> R) -> Option<R> {
    vp_subclass::<OvpState, R>(panel, f)
}

fn st_mut<R>(panel: &DependencyObject, f: impl FnOnce(&mut OvpState) -> R) -> Option<R> {
    vp_subclass_mut::<OvpState, R>(panel, f)
}

fn strong(panel: &DependencyObject) -> Option<Strong<DependencyObject>> {
    Weak::from_ref(panel).upgrade()
}

fn object_value(value: Value) -> Option<Strong<DependencyObject>> {
    match value {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// `DoubleUtil::Fractional`.
fn fractional(value: f64) -> f64 {
    value - value.floor()
}

fn generator_for(panel: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let panel = strong(panel)?;
    VirtualizingPanel::item_container_generator(&panel)
}

fn items_control_of(panel: &DependencyObject) -> Option<Strong<DependencyObject>> {
    ItemsControl::get_items_owner(panel)
}

fn is_items_host(panel: &DependencyObject) -> bool {
    let Some(panel_strong) = strong(panel) else {
        return false;
    };
    items_control_of(panel).is_some_and(|owner| {
        ItemsControl::items_panel_root(&owner).is_some_and(|root| root.ptr_eq(&panel_strong))
    })
}

/// `InRecyclingMode()` (`OrientedVirtualizingPanel_Partial.h:564-567`).
pub(crate) fn in_recycling_mode(panel: &DependencyObject) -> bool {
    st(panel, |state| state.virtualization_mode == VIRTUALIZATION_MODE_RECYCLING).unwrap_or(false)
}

/// `m_bIsVirtualizing`.
pub fn is_virtualizing(panel: &DependencyObject) -> bool {
    st(panel, |state| state.is_virtualizing).unwrap_or(false)
}

/// `m_VirtualizationMode`.
pub fn virtualization_mode(panel: &DependencyObject) -> i64 {
    st(panel, |state| state.virtualization_mode).unwrap_or(VIRTUALIZATION_MODE_STANDARD)
}

/// Sets `m_VirtualizationMode` (the panel reads the attached property in its measure).
pub(crate) fn set_virtualization_mode(panel: &DependencyObject, mode: i64) {
    st_mut(panel, |state| state.virtualization_mode = mode);
}

/// `put_IsVirtualizing` (`VirtualizingStackPanel_Partial.cpp:1753-1770`).
pub(crate) fn put_is_virtualizing(panel: &DependencyObject, is_virtualizing: bool) {
    let is_items_host = is_items_host(panel);
    let is_virtualizing = is_virtualizing && is_items_host;
    st_mut(panel, |state| {
        if !is_virtualizing {
            state.realized_children = None;
        }
        state.is_virtualizing = is_virtualizing;
    });
}

/// `m_tpRealizedChildren` length (0 when not recycling).
pub fn realized_container_count(panel: &DependencyObject) -> u32 {
    get_realized_children(panel).len() as u32
}

/// `GetFirstCacheIndex()` (`OrientedVirtualizingPanel_Partial.h:118-121`).
pub fn first_cache_index(panel: &DependencyObject) -> i32 {
    st(panel, |state| if state.items_count == 0 { -1 } else { state.cache_start }).unwrap_or(-1)
}

/// `GetLastCacheIndex()` (`:123-126`).
pub fn last_cache_index(panel: &DependencyObject) -> i32 {
    st(panel, |state| {
        if state.items_count == 0 {
            -1
        } else {
            (state.cache_start + state.before_trail + state.visible_count - 1).max(0)
        }
    })
    .unwrap_or(-1)
}

/// `VisibleStartItemIndex()` (`:3254-3257`).
pub fn first_visible_index(panel: &DependencyObject) -> i32 {
    visible_start_item_index(panel)
}

/// `GetLastItemIndexInViewport` (`:4427-4436`).
pub fn last_visible_index(panel: &DependencyObject) -> i32 {
    let (visible_start, items_per_line, visible_count, after_trail) = st(panel, |state| {
        (state.visible_start, state.items_per_line as i32, state.visible_count, state.after_trail)
    })
    .unwrap_or((-1, 1, 0, 0));
    visible_start * items_per_line + (visible_count - after_trail) - 1
}

/// `m_iVisibleCount`: the generated items including the after-trail buffer.
pub fn visible_count(panel: &DependencyObject) -> i32 {
    st(panel, |state| state.visible_count).unwrap_or(0)
}

/// `m_iBeforeTrail`.
pub fn before_trail(panel: &DependencyObject) -> i32 {
    st(panel, |state| state.before_trail).unwrap_or(0)
}

/// `m_iAfterTrail`.
pub fn after_trail(panel: &DependencyObject) -> i32 {
    st(panel, |state| state.after_trail).unwrap_or(0)
}

/// `m_iFirstVisibleChildIndex`.
pub fn first_visible_child_index(panel: &DependencyObject) -> i32 {
    st(panel, |state| state.first_visible_child_index).unwrap_or(-1)
}

/// `GetItemsPerPage` (`:4446-4454`).
pub fn items_per_page(panel: &DependencyObject) -> f64 {
    st(panel, |state| f64::from(state.visible_count - state.after_trail)).unwrap_or(0.0)
}

/// `GetItemsBounds` (`:4355-4365`).
pub fn items_bounds(panel: &DependencyObject) -> RectF {
    st(panel, |state| state.arranged_items_rect).unwrap_or_default()
}

pub(crate) fn vsp_state_mut<R>(panel: &DependencyObject, f: impl FnOnce(&mut VspState) -> R) -> Option<R> {
    st_mut(panel, |state| f(&mut state.vsp))
}

// ---- IScrollInfo properties --------------------------------------------------------------

/// `ExtentWidth` (`:559-566`).
pub fn extent_width(panel: &DependencyObject) -> f64 {
    st(panel, |state| f64::from(state.scroll.extent.width)).unwrap_or(0.0)
}

/// `ExtentHeight` (`:569-576`).
pub fn extent_height(panel: &DependencyObject) -> f64 {
    st(panel, |state| f64::from(state.scroll.extent.height)).unwrap_or(0.0)
}

/// `ViewportWidth` (`:579-586`).
pub fn viewport_width(panel: &DependencyObject) -> f64 {
    st(panel, |state| f64::from(state.scroll.viewport.width)).unwrap_or(0.0)
}

/// `ViewportHeight` (`:589-596`).
pub fn viewport_height(panel: &DependencyObject) -> f64 {
    st(panel, |state| f64::from(state.scroll.viewport.height)).unwrap_or(0.0)
}

/// `HorizontalOffset` (`:599-606`): the computed offset in logical units.
pub fn horizontal_offset(panel: &DependencyObject) -> f64 {
    st(panel, |state| state.scroll.computed_x).unwrap_or(0.0)
}

/// `VerticalOffset` (`:609-616`): the computed offset in logical units.
pub fn vertical_offset(panel: &DependencyObject) -> f64 {
    st(panel, |state| state.scroll.computed_y).unwrap_or(0.0)
}

/// The offsets that were asked for last (`m_ScrollData.m_OffsetX`/`m_OffsetY`). The computed ones
/// above follow them in the next measure.
pub(crate) fn requested_offsets(panel: &DependencyObject) -> (f64, f64) {
    st(panel, |state| (state.scroll.offset_x, state.scroll.offset_y)).unwrap_or((0.0, 0.0))
}

/// `CanHorizontallyScroll` (`:508-517`).
pub fn can_horizontally_scroll(panel: &DependencyObject) -> bool {
    st(panel, |state| state.can_horizontally_scroll).unwrap_or(false)
}

/// `CanVerticallyScroll` (`:534-543`).
pub fn can_vertically_scroll(panel: &DependencyObject) -> bool {
    st(panel, |state| state.can_vertically_scroll).unwrap_or(false)
}

/// `put_CanHorizontallyScroll` (`:519-530`).
pub fn set_can_horizontally_scroll(panel: &DependencyObject, value: bool) {
    if can_horizontally_scroll(panel) != value {
        let _ = panel.set_value(PropertyIndex(PROP_ORIENTEDVIRTUALIZINGPANEL_CANHORIZONTALLYSCROLL), Value::Bool(value));
    }
}

/// `put_CanVerticallyScroll` (`:545-556`).
pub fn set_can_vertically_scroll(panel: &DependencyObject, value: bool) {
    if can_vertically_scroll(panel) != value {
        let _ = panel.set_value(PropertyIndex(PROP_ORIENTEDVIRTUALIZINGPANEL_CANVERTICALLYSCROLL), Value::Bool(value));
    }
}

/// `get_IsScrolling` (`:2886-2898`): the panel has a scroll owner.
pub fn is_scrolling(panel: &DependencyObject) -> bool {
    st(panel, |state| state.scroll_owner.as_ref().and_then(Weak::upgrade).is_some()).unwrap_or(false)
}

/// `get_ScrollOwner` (`:640-652`).
pub fn scroll_owner(panel: &DependencyObject) -> Option<Strong<DependencyObject>> {
    st(panel, |state| state.scroll_owner.as_ref().and_then(Weak::upgrade)).flatten()
}

/// `put_ScrollOwner` (`:654-672`): a differing owner resets the scroll data.
pub fn set_scroll_owner(panel: &DependencyObject, owner: Option<&Strong<DependencyObject>>) {
    set_scroll_owner_impl(panel, owner);
}

fn set_scroll_owner_impl(panel: &DependencyObject, owner: Option<&Strong<DependencyObject>>) {
    let current = scroll_owner(panel);
    let same = match (current.as_ref(), owner) {
        (Some(current), Some(owner)) => current.ptr_eq(owner),
        (None, None) => true,
        _ => false,
    };
    if same {
        return;
    }
    reset_scrolling(panel);
    st_mut(panel, |state| {
        state.scroll_owner = owner.map(Strong::downgrade);
    });
    // The property holds its owner weakly too, whoever sets it (`is_weak_ref` of the store).
    let _ = panel.set_value_internal(
        PropertyIndex(PROP_ORIENTEDVIRTUALIZINGPANEL_SCROLLOWNER),
        match owner {
            Some(owner) => Value::Object(owner.clone()),
            None => Value::Null,
        },
    );
}

/// `ResetScrolling` (`:2700-2715`).
pub(crate) fn reset_scrolling(panel: &DependencyObject) {
    UIElement::invalidate_measure(panel);
    st_mut(panel, |state| {
        if state.scroll_owner.as_ref().and_then(Weak::upgrade).is_some() {
            state.scroll = ScrollData::default();
        }
    });
}

/// `GetZoomFactor` (`:4468-4483`): the factor the owner draws with, or 1 when there is no owner.
pub(crate) fn get_zoom_factor(panel: &DependencyObject) -> f32 {
    match scroll_owner(panel) {
        Some(owner) => crate::scroll_content_presenter::scroll_state(&owner, |state| state.drawn_zoom),
        None => 1.0,
    }
}

// ---- IScrollInfo methods -----------------------------------------------------------------

/// `LineUpImpl` (`:101-111`).
pub fn line_up(panel: &DependencyObject) {
    let mut delta = -SCROLL_VIEWER_LINE_DELTA;
    let offset = translate_vertical_pixel_delta_to_offset(panel, &mut delta);
    set_vertical_offset(panel, offset);
}

/// `LineDownImpl` (`:116-126`).
pub fn line_down(panel: &DependencyObject) {
    let mut delta = SCROLL_VIEWER_LINE_DELTA;
    let offset = translate_vertical_pixel_delta_to_offset(panel, &mut delta);
    set_vertical_offset(panel, offset);
}

/// `LineLeftImpl` (`:131-141`).
pub fn line_left(panel: &DependencyObject) {
    let mut delta = -SCROLL_VIEWER_LINE_DELTA;
    let offset = translate_horizontal_pixel_delta_to_offset(panel, &mut delta);
    set_horizontal_offset(panel, offset);
}

/// `LineRightImpl` (`:146-156`).
pub fn line_right(panel: &DependencyObject) {
    let mut delta = SCROLL_VIEWER_LINE_DELTA;
    let offset = translate_horizontal_pixel_delta_to_offset(panel, &mut delta);
    set_horizontal_offset(panel, offset);
}

/// `PageUpImpl` (`:161-172`).
pub fn page_up(panel: &DependencyObject) {
    let offset = vertical_offset(panel);
    let viewport = viewport_height(panel);
    set_vertical_offset(panel, offset - viewport);
}

/// `PageDownImpl` (`:177-188`).
pub fn page_down(panel: &DependencyObject) {
    let offset = vertical_offset(panel);
    let viewport = viewport_height(panel);
    set_vertical_offset(panel, offset + viewport);
}

/// `PageLeftImpl` (`:193-204`).
pub fn page_left(panel: &DependencyObject) {
    let offset = horizontal_offset(panel);
    let viewport = viewport_width(panel);
    set_horizontal_offset(panel, offset - viewport);
}

/// `PageRightImpl` (`:209-220`).
pub fn page_right(panel: &DependencyObject) {
    let offset = horizontal_offset(panel);
    let viewport = viewport_width(panel);
    set_horizontal_offset(panel, offset + viewport);
}

/// `GetVerticalScrollWheelDelta` (`ScrollContentPresenter.mux.cs:23-26`).
fn scroll_wheel_delta(size: f32, delta: f64) -> f64 {
    let size = f64::from(size);
    (delta * size * 0.15 / SCROLL_VIEWER_DEFAULT_MOUSE_WHEEL_DELTA).clamp(-size, size)
}

/// `MouseWheelUp` (`:232-267`).
pub fn mouse_wheel_up(panel: &DependencyObject, mouse_wheel_delta: u32) {
    let desired = UIElement::desired_size(panel);
    if physical_orientation(panel) == Orientation::Vertical {
        let mut pixel_delta = -scroll_wheel_delta(desired.height, f64::from(mouse_wheel_delta));
        let offset = translate_vertical_pixel_delta_to_offset(panel, &mut pixel_delta);
        set_vertical_offset(panel, offset);
    } else {
        let mut pixel_delta = -scroll_wheel_delta(desired.width, f64::from(mouse_wheel_delta));
        let offset = translate_horizontal_pixel_delta_to_offset(panel, &mut pixel_delta);
        set_horizontal_offset(panel, offset);
    }
}

/// `MouseWheelDown` (`:279-314`).
pub fn mouse_wheel_down(panel: &DependencyObject, mouse_wheel_delta: u32) {
    let desired = UIElement::desired_size(panel);
    if physical_orientation(panel) == Orientation::Vertical {
        let mut pixel_delta = scroll_wheel_delta(desired.height, f64::from(mouse_wheel_delta));
        let offset = translate_vertical_pixel_delta_to_offset(panel, &mut pixel_delta);
        set_vertical_offset(panel, offset);
    } else {
        let mut pixel_delta = scroll_wheel_delta(desired.width, f64::from(mouse_wheel_delta));
        let offset = translate_horizontal_pixel_delta_to_offset(panel, &mut pixel_delta);
        set_horizontal_offset(panel, offset);
    }
}

/// `MouseWheelLeft` (`:326-337`).
pub fn mouse_wheel_left(panel: &DependencyObject, mouse_wheel_delta: u32) {
    let desired = UIElement::desired_size(panel);
    let mut pixel_delta = -scroll_wheel_delta(desired.width, f64::from(mouse_wheel_delta));
    let offset = translate_horizontal_pixel_delta_to_offset(panel, &mut pixel_delta);
    set_horizontal_offset(panel, offset);
}

/// `MouseWheelRight` (`:349-360`).
pub fn mouse_wheel_right(panel: &DependencyObject, mouse_wheel_delta: u32) {
    let desired = UIElement::desired_size(panel);
    let mut pixel_delta = scroll_wheel_delta(desired.width, f64::from(mouse_wheel_delta));
    let offset = translate_horizontal_pixel_delta_to_offset(panel, &mut pixel_delta);
    set_horizontal_offset(panel, offset);
}

/// `SetHorizontalOffsetImpl` (`:363-407`).
pub fn set_horizontal_offset(panel: &DependencyObject, offset: f64) {
    if st(panel, |state| state.in_measure).unwrap_or(false) {
        return;
    }
    let b_horizontal = physical_orientation(panel) == Orientation::Horizontal;
    let extent_width = extent_width(panel);
    let viewport_width = viewport_width(panel);
    let max = if b_horizontal { f64::MAX } else { extent_width - viewport_width };
    let mut scroll_x = validate_input_offset(offset, 0.0, max);
    let item_based = st(panel, |state| state.item_based_scrolling).unwrap_or(false);
    if item_based {
        scroll_x = scroll_x.floor();
    }
    let changed = st_mut(panel, |state| {
        if are_close(scroll_x, state.scroll.offset_x) {
            return false;
        }
        state.index_to_ensure_in_view = -1;
        state.scroll.offset_x = scroll_x;
        state.ignoring_transitions = true;
        true
    })
    .unwrap_or(false);
    if changed {
        UIElement::invalidate_measure(panel);
    }
}

/// `SetVerticalOffsetImpl` (`:410-454`).
pub fn set_vertical_offset(panel: &DependencyObject, offset: f64) {
    if st(panel, |state| state.in_measure).unwrap_or(false) {
        return;
    }
    let b_vertical = physical_orientation(panel) == Orientation::Vertical;
    let extent_height = extent_height(panel);
    let viewport_height = viewport_height(panel);
    let max = if b_vertical { f64::MAX } else { extent_height - viewport_height };
    let mut scroll_y = validate_input_offset(offset, 0.0, max);
    let item_based = st(panel, |state| state.item_based_scrolling).unwrap_or(false);
    if item_based {
        scroll_y = scroll_y.floor();
    }
    let changed = st_mut(panel, |state| {
        if are_close(scroll_y, state.scroll.offset_y) {
            return false;
        }
        state.index_to_ensure_in_view = -1;
        state.scroll.offset_y = scroll_y;
        state.ignoring_transitions = true;
        true
    })
    .unwrap_or(false);
    if changed {
        UIElement::invalidate_measure(panel);
    }
}

/// `MakeVisibleImpl` (`:484-504`): not supported by OrientedVirtualizingPanel; returns an
/// empty rect.
pub fn make_visible(panel: &DependencyObject, _visual: &DependencyObject, _rectangle: RectF) -> RectF {
    let _ = panel;
    RectF::default()
}

/// `get_PhysicalOrientation` (`:4288-4297`).
pub(crate) fn physical_orientation(panel: &DependencyObject) -> Orientation {
    Orientation::from_enum(st(panel, |state| state.orientation).unwrap_or(0))
}

/// `IsHorizontal` (`:4456-4466`).
pub(crate) fn is_horizontal(panel: &DependencyObject) -> bool {
    physical_orientation(panel) == Orientation::Horizontal
}

// ---- Scroll data -------------------------------------------------------------------------

/// `ComputeIndexOfFirstVisibleItem` (`:1270-1282`).
pub(crate) fn compute_index_of_first_visible_item(panel: &DependencyObject, is_horizontal: bool) -> (i32, f64) {
    let (offset, items_count, items_per_line) = st(panel, |state| {
        let offset = if is_horizontal { state.scroll.offset_x } else { state.scroll.offset_y };
        (offset, state.items_count, state.items_per_line)
    })
    .unwrap_or((0.0, 0, 1));
    let first_item_offset = fractional(offset);
    let per_line = f64::from(items_per_line.max(1));
    let count_lines = (f64::from(items_count) / per_line).ceil() - 1.0;
    let value = offset.min(count_lines).max(-1.0);
    (value as i32, first_item_offset)
}

/// `ComputeLogicalExtent` (`:892-925`).
pub(crate) fn compute_logical_extent(
    panel: &DependencyObject,
    stack_desired_size: SizeF,
    is_horizontal: bool,
) -> SizeF {
    let (line_count, zoom) = st(panel, |state| (state.line_count, state.zoom_factor)).unwrap_or((0, 1.0));
    if is_horizontal {
        SizeF {
            width: line_count as f32,
            height: stack_desired_size.height * zoom,
        }
    } else {
        SizeF {
            width: stack_desired_size.width * zoom,
            height: line_count as f32,
        }
    }
}

/// `UpdateLogicalScrollData` (`:1138-1266`).
pub(crate) fn update_logical_scroll_data(
    panel: &DependencyObject,
    stack_desired_size: &mut SizeF,
    constraint: SizeF,
    logical_visible_space: f64,
    extent: SizeF,
    last_viewport: i32,
    is_horizontal: bool,
) {
    let (visible_start, line_count, first_visible_child_index, item_based) = st(panel, |state| {
        (
            state.visible_start,
            state.line_count,
            state.first_visible_child_index,
            state.item_based_scrolling,
        )
    })
    .unwrap_or((0, 0, -1, false));
    let realized = get_realized_children(panel);
    let last_viewport = if last_viewport == -1 { line_count as i32 - 1 } else { last_viewport };
    let logical_extent = line_count as i32;
    let logical_viewport = f64::from(last_viewport - visible_start);
    let mut viewport = constraint;
    let (mut offset_x, mut offset_y) = st(panel, |state| (state.scroll.offset_x, state.scroll.offset_y)).unwrap_or((0.0, 0.0));

    if is_horizontal {
        if item_based {
            offset_x = f64::from(visible_start);
        }
        let mut child_width = 0.0f64;
        if first_visible_child_index >= 0
            && (first_visible_child_index as usize) < realized.len()
        {
            child_width = f64::from(get_desired_size(&realized[first_visible_child_index as usize]).width);
        }
        let logical_delta = if item_based {
            if logical_visible_space >= 0.0 { 1.0 } else { 0.0 }
        } else if child_width != 0.0 {
            (child_width + logical_visible_space) / child_width - fractional(offset_x)
        } else {
            0.0
        };
        viewport.width = (logical_viewport + logical_delta).max(0.0) as f32;
        if f64::from(logical_extent) > f64::from(viewport.width) && !constraint.width.is_infinite() {
            stack_desired_size.width = constraint.width;
        }
    } else {
        if item_based {
            offset_y = f64::from(visible_start);
        }
        let mut child_height = 0.0f64;
        if first_visible_child_index >= 0
            && (first_visible_child_index as usize) < realized.len()
        {
            child_height = f64::from(get_desired_size(&realized[first_visible_child_index as usize]).height);
        }
        let logical_delta = if item_based {
            if logical_visible_space >= 0.0 { 1.0 } else { 0.0 }
        } else if child_height != 0.0 {
            (child_height + logical_visible_space) / child_height - fractional(offset_y)
        } else {
            0.0
        };
        viewport.height = (logical_viewport + logical_delta).max(0.0) as f32;
        if f64::from(logical_extent) > f64::from(viewport.height) && !constraint.height.is_infinite() {
            stack_desired_size.height = constraint.height;
        }
    }

    // Coerce the viewport offset (`:1235-1237`). The limit of 0 comes last: extent minus an infinite
    // viewport (unlimited space) is negative.
    offset_x = offset_x.min(f64::from(extent.width) - f64::from(viewport.width)).max(0.0);
    offset_y = offset_y.min(f64::from(extent.height) - f64::from(viewport.height)).max(0.0);

    // Never larger than the parent suggestion.
    stack_desired_size.width = stack_desired_size.width.min(constraint.width);
    stack_desired_size.height = stack_desired_size.height.min(constraint.height);

    // Remember the maximum desired size so the ScrollViewer does not re-layout on every measure.
    let max_desired = st_mut(panel, |state| {
        if is_horizontal {
            state.scroll.max_desired_size.width = stack_desired_size.width;
            state.scroll.max_desired_size.height =
                stack_desired_size.height.max(state.scroll.max_desired_size.height);
        } else {
            state.scroll.max_desired_size.width =
                stack_desired_size.width.max(state.scroll.max_desired_size.width);
            state.scroll.max_desired_size.height = stack_desired_size.height;
        }
        state.scroll.max_desired_size
    })
    .unwrap_or(*stack_desired_size);
    *stack_desired_size = max_desired;

    set_and_verify_scrolling_data(panel, viewport, extent, offset_x, offset_y);
}

/// `SetAndVerifyScrollingData` (`:2738-2770`).
pub(crate) fn set_and_verify_scrolling_data(
    panel: &DependencyObject,
    viewport: SizeF,
    extent: SizeF,
    offset_x: f64,
    offset_y: f64,
) {
    let (old_viewport, old_extent, old_computed_x, old_computed_y) = st(panel, |state| {
        (state.scroll.viewport, state.scroll.extent, state.scroll.computed_x, state.scroll.computed_y)
    })
    .unwrap_or_default();
    let viewport_changed =
        !are_close(f64::from(viewport.height), f64::from(old_viewport.height))
            || !are_close(f64::from(viewport.width), f64::from(old_viewport.width));
    let extent_changed = !are_close(f64::from(extent.height), f64::from(old_extent.height))
        || !are_close(f64::from(extent.width), f64::from(old_extent.width));
    let offset_changed = !are_close(offset_x, old_computed_x) || !are_close(offset_y, old_computed_y);
    st_mut(panel, |state| {
        state.scroll.offset_x = offset_x;
        state.scroll.offset_y = offset_y;
        if viewport_changed || extent_changed || offset_changed {
            state.scroll.viewport = viewport;
            state.scroll.extent = extent;
            state.scroll.computed_x = offset_x;
            state.scroll.computed_y = offset_y;
        }
    });
    if viewport_changed || extent_changed || offset_changed {
        on_scroll_change(panel);
    }
}

/// `OnScrollChange` (`:2721-2734`): notify the scroll owner (`InvalidateScrollInfoImpl`).
/// The ScrollViewer's offset properties follow the provider's computed logical offset at once
/// (the panel updates them during its measure, when the ScrollViewer itself may not re-arrange).
pub(crate) fn on_scroll_change(panel: &DependencyObject) {
    let Some(owner) = scroll_owner(panel) else {
        return;
    };
    // The panel stands at its offset in pixels only after the presenter has arranged it, and a new
    // offset reaches the panel's measure without the presenter too: by the wheel, a line, a page.
    UIElement::invalidate_arrange(&owner);
    let Some(scroller) = scroller(&owner) else {
        return;
    };
    // Its arrange reads the extent and the viewport of the panel.
    UIElement::invalidate_arrange(&scroller);
    let (horizontal, vertical) =
        st(panel, |state| (state.scroll.computed_x, state.scroll.computed_y)).unwrap_or((0.0, 0.0));
    crate::scrolling::scroll_viewer::publish_provider_offsets(&scroller, horizontal, vertical);
    if !st(panel, |state| state.in_measure).unwrap_or(false) {
        crate::scrolling::ScrollViewer::invalidate_scroll_info(&scroller);
    }
}

/// `GetDesiredSize` (`:3269-3277`).
pub(crate) fn get_desired_size(child: &DependencyObject) -> SizeF {
    UIElement::desired_size(child)
}

/// `MeasureChild` (`:2663-2696`).
pub(crate) fn measure_child(panel: &DependencyObject, child: &Strong<DependencyObject>, layout_slot_size: SizeF) -> SizeF {
    let child_desired_size = UIElement::desired_size(child);
    UIElement::measure(child, layout_slot_size);
    let updated_desired_size = get_desired_size(child);
    if child_desired_size.height != updated_desired_size.height
        || child_desired_size.width != updated_desired_size.width
    {
        st_mut(panel, |state| state.scroll.max_desired_size = SizeF::default());
    }
    updated_desired_size
}

/// `ComputePixelOffset(isForHorizontalOrientation)` (`:800-887`).
pub(crate) fn compute_pixel_offset(panel: &DependencyObject, is_horizontal: bool) -> f64 {
    let estimated_offset = f64::from(compute_unrealized_children_estimated_dimension(panel));
    let zoom_factor = f64::from(get_zoom_factor(panel));
    let (actual_offset, first_visible_child_index, before_trail, items_per_line) = st(panel, |state| {
        (
            if is_horizontal { state.scroll.computed_x } else { state.scroll.computed_y },
            state.first_visible_child_index,
            state.before_trail,
            state.items_per_line as i32,
        )
    })
    .unwrap_or((0.0, -1, 0, 1));
    let realized = get_realized_children(panel);
    let fractional_item_offset = fractional(actual_offset);
    let mut physical_offset = 0.0f64;
    let mut i_realized_child_index = first_visible_child_index - items_per_line;
    if fractional_item_offset > 0.0
        && first_visible_child_index >= 0
        && let Some(child) = realized.get(first_visible_child_index as usize)
    {
        let child_desired = get_desired_size(child);
        physical_offset = fractional_item_offset
            * f64::from(if is_horizontal { child_desired.width } else { child_desired.height });
    }
    if before_trail > 0 {
        while i_realized_child_index >= first_visible_child_index - before_trail && i_realized_child_index >= 0 {
            if let Some(child) = realized.get(i_realized_child_index as usize) {
                let child_desired = get_desired_size(child);
                physical_offset += f64::from(if is_horizontal { child_desired.width } else { child_desired.height });
            }
            i_realized_child_index -= items_per_line;
        }
    }
    (estimated_offset + physical_offset) * zoom_factor
}

/// `ComputePhysicalFromLogicalOffset` (`:2774-2821`).
#[allow(dead_code)]
pub(crate) fn compute_physical_from_logical_offset(
    panel: &DependencyObject,
    logical_offset: i32,
    fractional_item_offset: f64,
    is_horizontal: bool,
) -> f64 {
    let (offset, first_visible_child_index, visible_start, item_based) = st(panel, |state| {
        (
            if is_horizontal { state.scroll.computed_x } else { state.scroll.computed_y },
            state.first_visible_child_index,
            state.visible_start,
            state.item_based_scrolling,
        )
    })
    .unwrap_or((0.0, -1, 0, false));
    let realized = get_realized_children(panel);
    let first_visible = first_visible_child_index + offset as i32 - visible_start;
    let mut first_visible_size = SizeF::default();
    if first_visible >= 0
        && (first_visible as usize) < realized.len()
    {
        first_visible_size = get_desired_size(&realized[first_visible as usize]);
    }
    let mut physical_offset = if item_based {
        0.0
    } else {
        -fractional_item_offset * f64::from(if is_horizontal { first_visible_size.width } else { first_visible_size.height })
    };
    for i in 0..logical_offset.max(0) {
        if let Some(child) = realized.get(i as usize) {
            let child_desired = get_desired_size(child);
            physical_offset -= f64::from(if is_horizontal { child_desired.width } else { child_desired.height });
        }
    }
    physical_offset
}

/// `ComputeTotalRealizedChildrenDimension` (`:4177-4235`).
pub(crate) fn compute_total_realized_children_dimension(panel: &DependencyObject) -> (f32, u32) {
    let horizontal = is_horizontal(panel);
    let (first_visible_child_index, before_trail, visible_count) = st(panel, |state| {
        (state.first_visible_child_index, state.before_trail, state.visible_count)
    })
    .unwrap_or((-1, 0, 0));
    let is_horizontal = horizontal;
    let realized = get_realized_children(panel);
    let mut n_count = realized.len() as u32;
    let mut cumulated_child_dim = 0.0f32;
    if first_visible_child_index > -1 && n_count > 0 {
        let start = first_visible_child_index - before_trail;
        let end = visible_count + first_visible_child_index;
        for child_index in start..end {
            if child_index < 0 {
                continue;
            }
            if let Some(child) = realized.get(child_index as usize) {
                let child_desired = get_desired_size(child);
                if is_horizontal {
                    cumulated_child_dim += child_desired.width;
                } else {
                    cumulated_child_dim += child_desired.height;
                }
            }
        }
        n_count = (visible_count + before_trail) as u32;
    }
    (cumulated_child_dim, n_count)
}

/// `ComputeUnrealizedChildrenEstimatedDimension` (`:4237-4260`).
pub(crate) fn compute_unrealized_children_estimated_dimension(panel: &DependencyObject) -> f32 {
    let (visible_start, before_trail, items_per_line) =
        st(panel, |state| (state.visible_start, state.before_trail, state.items_per_line.max(1) as i32))
            .unwrap_or((0, 0, 1));
    let before_trail_lines = before_trail / items_per_line;
    if visible_start - before_trail_lines > 0 {
        let (cumulated_child_dim, n_line_count) = compute_total_realized_children_dimension(panel);
        if n_line_count > 0 {
            return (visible_start - before_trail_lines) as f32 * cumulated_child_dim / n_line_count as f32;
        }
    }
    0.0
}

// ---- Pixel delta translation -------------------------------------------------------------

/// The average realized child dimension, used when the child at `child_index` is not realized.
fn realized_item_dimension(panel: &DependencyObject, realized: &[Strong<DependencyObject>], child_index: i32, horizontal: bool) -> f64 {
    if child_index >= 0
        && let Some(child) = realized.get(child_index as usize)
    {
        let desired = get_desired_size(child);
        return f64::from(if horizontal { desired.width } else { desired.height });
    }
    let (cumulated, count) = compute_total_realized_children_dimension(panel);
    if count == 0 {
        return 0.0;
    }
    f64::from(cumulated) / f64::from(count)
}

/// Room below this is none: the rounding of an offset that counts items leaves such rests.
const PIXEL_ROOM_EPSILON: f64 = 0.01;

/// The part of `delta`, in pixels, that the stacking axis has room for, from the offset that was
/// requested last. No WinUI counterpart: `Translate*PixelDeltaToOffset` does not tell how much it
/// used at an edge (`tracking/deviations/13-01-pixel-translation.md`). Walks over the sizes that
/// the translation uses, one step per item at most.
pub(crate) fn limit_pixel_delta(panel: &DependencyObject, delta: f64, horizontal: bool) -> f64 {
    let Some((offset, viewport, count, first_child)) = st(panel, |state| {
        (
            if horizontal { state.scroll.offset_x } else { state.scroll.offset_y },
            f64::from(if horizontal { state.last_set_available_size.width } else { state.last_set_available_size.height }),
            state.items_count as i32,
            state.first_visible_child_index - state.visible_start,
        )
    }) else {
        return 0.0;
    };
    let zoom_factor = f64::from(get_zoom_factor(panel));
    let realized = get_realized_children(panel);
    let size = |item: i32| realized_item_dimension(panel, &realized, first_child + item, horizontal).max(0.0) * zoom_factor;

    let wanted = delta.abs();
    let enough = wanted.max(PIXEL_ROOM_EPSILON);
    let mut item = (offset.floor() as i32).clamp(0, count);
    let before_offset = if fractional(offset) > 0.0 { fractional(offset) * size(item) } else { 0.0 };
    let room = if delta < 0.0 {
        let mut room = before_offset;
        while room < enough && item > 0 {
            item -= 1;
            room += size(item);
        }
        room
    } else {
        let mut room = -before_offset - viewport;
        while room < enough && item < count {
            room += size(item);
            item += 1;
        }
        room
    };
    if room < PIXEL_ROOM_EPSILON { 0.0 } else { room.min(wanted).copysign(delta) }
}

/// `TranslateVerticalPixelDeltaToOffset` (`:3092-3251`). Two guards that WinUI does not have, here and
/// in the horizontal twin: a delta that is not finite moves nothing, and the walk upwards ends at
/// item 0 (`tracking/deviations/13-01-pixel-translation.md`).
pub(crate) fn translate_vertical_pixel_delta_to_offset(panel: &DependencyObject, delta: &mut f64) -> f64 {
    let zoom_factor = f64::from(get_zoom_factor(panel));
    let (current_offset, items_count, visible_start, first_visible_child_index, items_per_line) = st(panel, |state| {
        (
            state.scroll.offset_y,
            state.items_count,
            state.visible_start,
            state.first_visible_child_index,
            state.items_per_line as i32,
        )
    })
    .unwrap_or((0.0, 0, 0, -1, 1));
    let b_horizontal = physical_orientation(panel) == Orientation::Horizontal;
    let offset = if !delta.is_finite() {
        *delta = 0.0;
        current_offset
    } else if !is_virtualizing(panel) || b_horizontal || *delta == 0.0 {
        current_offset + *delta
    } else {
        let realized = get_realized_children(panel);
        let mut logical_offset = current_offset.floor();
        let mut current_child_index = first_visible_child_index + logical_offset as i32 - visible_start;
        let mut item_logical_offset = fractional(current_offset);
        if *delta < 0.0 && logical_offset >= 0.0 {
            while *delta < 0.0 && logical_offset >= 0.0 {
                let item_height = realized_item_dimension(panel, &realized, current_child_index, false) * zoom_factor;
                let mut item_offset_top = item_logical_offset * item_height;
                item_offset_top += *delta;
                *delta = item_offset_top.min(0.0);
                if item_offset_top >= 0.0 {
                    logical_offset += item_offset_top / item_height;
                    break;
                }
                item_logical_offset = 1.0;
                logical_offset -= 1.0;
                current_child_index -= 1;
            }
        } else {
            while *delta > 0.0 && logical_offset < f64::from(items_count) {
                let item_height = realized_item_dimension(panel, &realized, current_child_index, false) * zoom_factor;
                let mut item_offset_bottom = (1.0 - item_logical_offset) * item_height;
                item_offset_bottom -= *delta;
                *delta = (-item_offset_bottom).max(0.0);
                if item_offset_bottom >= 0.0 {
                    logical_offset += (item_height - item_offset_bottom) / item_height;
                    break;
                }
                item_logical_offset = 0.0;
                logical_offset += 1.0;
                current_child_index += 1;
            }
        }
        logical_offset
    };
    let _ = items_per_line;
    offset.max(0.0)
}

/// `TranslateHorizontalPixelDeltaToOffset` (`:2929-3088`).
pub(crate) fn translate_horizontal_pixel_delta_to_offset(panel: &DependencyObject, delta: &mut f64) -> f64 {
    let zoom_factor = f64::from(get_zoom_factor(panel));
    let (current_offset, items_count, visible_start, first_visible_child_index) = st(panel, |state| {
        (
            state.scroll.offset_x,
            state.items_count,
            state.visible_start,
            state.first_visible_child_index,
        )
    })
    .unwrap_or((0.0, 0, 0, -1));
    let b_vertical = physical_orientation(panel) == Orientation::Vertical;
    let offset = if !delta.is_finite() {
        *delta = 0.0;
        current_offset
    } else if !is_virtualizing(panel) || b_vertical || *delta == 0.0 {
        current_offset + *delta
    } else {
        let realized = get_realized_children(panel);
        let mut logical_offset = current_offset.floor();
        let mut current_child_index = first_visible_child_index + logical_offset as i32 - visible_start;
        let mut item_logical_offset = fractional(current_offset);
        if *delta < 0.0 && logical_offset >= 0.0 {
            while *delta < 0.0 && logical_offset >= 0.0 {
                let item_width = realized_item_dimension(panel, &realized, current_child_index, true) * zoom_factor;
                let mut item_offset_left = item_logical_offset * item_width;
                item_offset_left += *delta;
                *delta = item_offset_left.min(0.0);
                if item_offset_left >= 0.0 {
                    logical_offset += item_offset_left / item_width;
                    break;
                }
                item_logical_offset = 1.0;
                logical_offset -= 1.0;
                current_child_index -= 1;
            }
        } else {
            while *delta > 0.0 && logical_offset < f64::from(items_count) {
                let item_width = realized_item_dimension(panel, &realized, current_child_index, true) * zoom_factor;
                let mut item_offset_right = (1.0 - item_logical_offset) * item_width;
                item_offset_right -= *delta;
                *delta = (-item_offset_right).max(0.0);
                if item_offset_right >= 0.0 {
                    logical_offset += (item_width - item_offset_right) / item_width;
                    break;
                }
                item_logical_offset = 0.0;
                logical_offset += 1.0;
                current_child_index += 1;
            }
        }
        logical_offset
    };
    offset.max(0.0)
}

// ---- Generator-driven container management ----------------------------------------------

/// `get_RealizedChildren` (`:2906-2925`): the recycling list, else `Children`.
pub(crate) fn get_realized_children(panel: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    if is_virtualizing(panel) && in_recycling_mode(panel) {
        ensure_realized_children(panel);
        return st(panel, |state| state.realized_children.clone()).flatten().unwrap_or_default();
    }
    let mut children = Vec::new();
    if let Some(collection) = Panel::children(panel) {
        for index in 0..UIElementCollection::size(&collection) {
            if let Ok(value) = UIElementCollection::get_at(&collection, index)
                && let Some(child) = object_value(value)
            {
                children.push(child);
            }
        }
    }
    children
}

/// `EnsureRealizedChildren` (`:2175-2202`).
fn ensure_realized_children(panel: &DependencyObject) {
    let has = st(panel, |state| state.realized_children.is_some()).unwrap_or(false);
    if has {
        return;
    }
    let mut realized = Vec::new();
    if let Some(collection) = Panel::children(panel) {
        for index in 0..UIElementCollection::size(&collection) {
            if let Ok(value) = UIElementCollection::get_at(&collection, index)
                && let Some(child) = object_value(value)
            {
                realized.push(child);
            }
        }
    }
    st_mut(panel, |state| state.realized_children = Some(realized));
}

/// `IndexToGeneratorPositionForStart` (`:2453-2485`).
pub(crate) fn index_to_generator_position_for_start(
    panel: &DependencyObject,
    index: i32,
) -> (i32, GeneratorPosition) {
    let mut position = GeneratorPosition::new(-1, 0);
    if let Some(generator) = generator_for(panel) {
        if let Some(found) = ItemContainerGenerator::generator_position_from_index(&generator, index) {
            position = found;
        }
    } else {
        position = GeneratorPosition::new(-1, index + 1);
    }
    let child_index = if position.offset == 0 { position.index } else { position.index + 1 };
    (child_index, position)
}

/// `GetGeneratedIndex` (`:2825-2841`).
pub(crate) fn get_generated_index(panel: &DependencyObject, child_index: i32) -> i32 {
    let Some(generator) = generator_for(panel) else {
        return 0;
    };
    ItemContainerGenerator::index_from_generator_position(
        &generator,
        GeneratorPosition::new(child_index, 0),
    )
}

/// `PreviousChildIsGenerated` (`:1441-1463`).
fn previous_child_is_generated(panel: &DependencyObject, child_index: i32) -> bool {
    let Some(generator) = generator_for(panel) else {
        return false;
    };
    let mut item_index = ItemContainerGenerator::index_from_generator_position(
        &generator,
        GeneratorPosition::new(child_index, 0),
    );
    if item_index > 0 {
        item_index -= 1;
        if let Some(position) = ItemContainerGenerator::generator_position_from_index(&generator, item_index) {
            return position.offset == 0 && position.index >= 0;
        }
    }
    false
}

/// `InsertNewContainer` (`:1287-1294`).
fn insert_new_container(
    panel: &DependencyObject,
    child_index: i32,
    child: &Strong<DependencyObject>,
    visual_order_changed: &mut bool,
) {
    insert_container(panel, child_index, child, false, visual_order_changed);
}

/// `InsertRecycledContainer` (`:1299-1306`).
fn insert_recycled_container(
    panel: &DependencyObject,
    child_index: i32,
    child: &Strong<DependencyObject>,
    visual_order_changed: &mut bool,
) {
    insert_container(panel, child_index, child, true, visual_order_changed);
}

/// Moves `old_index` so it sits before the element currently at `before_index`
/// (`UIElementCollection::MoveInternal` in WinUI's original indexing; `before_index == size`
/// appends). The Rust collection's `move_internal(index, destination)` takes the final index.
fn move_before(collection: &DependencyObject, old_index: u32, before_index: u32) {
    let len = UIElementCollection::size(collection);
    if len == 0 || old_index == before_index {
        return;
    }
    let destination = if before_index >= len {
        len - 1
    } else if old_index < before_index {
        before_index - 1
    } else {
        before_index
    };
    UIElementCollection::move_internal(collection, old_index, destination);
}

/// `InsertContainer` (`:1311-1437`): inserts a new or recycled container into `Children` at the
/// position of realized child `child_index`, then prepares it.
fn insert_container(
    panel: &DependencyObject,
    child_index: i32,
    child: &Strong<DependencyObject>,
    is_recycled: bool,
    visual_order_changed: &mut bool,
) {
    let Some(children) = Panel::children(panel) else {
        return;
    };
    let mut visual_tree_index = 0i32;
    let mut should_insert_realized = true;
    if child_index > 0 {
        visual_tree_index = child_index_from_realized_index(panel, child_index - 1);
        visual_tree_index += 1;
    }
    let n_count = UIElementCollection::size(&children);
    if is_recycled
        && (visual_tree_index as u32) < n_count
        && let Ok(value) = UIElementCollection::get_at(&children, visual_tree_index as u32)
        && let Some(existing) = object_value(value)
        && existing.ptr_eq(child)
    {
        should_insert_realized = false;
    }
    if is_virtualizing(panel) && in_recycling_mode(panel) {
        ensure_realized_children(panel);
        st_mut(panel, |state| {
            if let Some(realized) = state.realized_children.as_mut() {
                let index = (child_index.max(0) as usize).min(realized.len());
                realized.insert(index, child.clone());
            }
        });
    }
    if should_insert_realized {
        if (visual_tree_index as u32) < n_count {
            if is_recycled && child.parent().is_some() {
                let current = UIElementCollection::index_of(&children, &Value::Object(child.clone()));
                if current >= 0 {
                    move_before(&children, current as u32, visual_tree_index as u32);
                    *visual_order_changed = true;
                }
            } else {
                let _ = UIElementCollection::insert_at(
                    &children,
                    visual_tree_index.max(0) as u32,
                    Value::Object(child.clone()),
                );
            }
        } else if is_recycled && n_count > 0 {
            if child.parent().is_some() {
                let current = UIElementCollection::index_of(&children, &Value::Object(child.clone()));
                if current >= 0 && current as u32 != n_count - 1 {
                    UIElementCollection::move_internal(&children, current as u32, n_count - 1);
                    *visual_order_changed = true;
                }
            } else {
                let _ = UIElementCollection::append(&children, Value::Object(child.clone()));
            }
        } else {
            let _ = UIElementCollection::append(&children, Value::Object(child.clone()));
        }
    }
    if let Some(generator) = generator_for(panel) {
        ItemContainerGenerator::prepare_item_container(&generator, child);
    }
}

/// `ChildIndexFromRealizedIndex` (`:2347-2389`).
fn child_index_from_realized_index(panel: &DependencyObject, realized_child_index: i32) -> i32 {
    let mut child_index = realized_child_index;
    if is_virtualizing(panel) && in_recycling_mode(panel) {
        let realized = get_realized_children(panel);
        if realized_child_index >= 0
            && (realized_child_index as usize) < realized.len()
            && let Some(children) = Panel::children(panel)
        {
            let realized_child = &realized[realized_child_index as usize];
            let n_count = UIElementCollection::size(&children);
            for index in realized_child_index as u32..n_count {
                if let Ok(value) = UIElementCollection::get_at(&children, index)
                    && let Some(candidate) = object_value(value)
                    && candidate.ptr_eq(realized_child)
                {
                    child_index = index as i32;
                    break;
                }
            }
        }
    }
    child_index
}

/// `AddContainerFromGenerator` (`:1470-1557`).
pub(crate) fn add_container_from_generator(
    panel: &DependencyObject,
    child_index: i32,
    child: &Strong<DependencyObject>,
    newly_realized: bool,
    visual_order_changed: &mut bool,
) {
    if !newly_realized {
        if in_recycling_mode(panel) {
            let realized = get_realized_children(panel);
            let should_insert = realized
                .get(child_index.max(0) as usize)
                .is_none_or(|existing| !existing.ptr_eq(child));
            if should_insert {
                insert_recycled_container(panel, child_index, child, visual_order_changed);
            }
        } else if let Some(children) = Panel::children(panel) {
            // A realized container normally already sits at `child_index`; after a replace
            // (`OnItemsReplace`) the generator's new container is not a child yet, so insert it.
            let at = if child_index >= 0 && (child_index as u32) < UIElementCollection::size(&children) {
                UIElementCollection::get_at(&children, child_index as u32)
                    .ok()
                    .and_then(object_value)
            } else {
                None
            };
            if !at.is_some_and(|existing| existing.ptr_eq(child)) {
                insert_new_container(panel, child_index, child, visual_order_changed);
            }
        }
    } else {
        insert_new_container(panel, child_index, child, visual_order_changed);
    }
}

/// `GeneratePreviousChild` (`:1561-1618`).
pub(crate) fn generate_previous_child(
    panel: &DependencyObject,
    child_index: i32,
    layout_slot_size: SizeF,
) -> Option<Strong<DependencyObject>> {
    let generator = generator_for(panel)?;
    let mut new_index = ItemContainerGenerator::index_from_generator_position(
        &generator,
        GeneratorPosition::new(child_index, 0),
    );
    new_index -= 1;
    if new_index < 0 {
        return None;
    }
    let (_new_generated_index, position) = index_to_generator_position_for_start(panel, new_index);
    ItemContainerGenerator::start_at(&generator, position, GeneratorDirection::Forward, true);
    let generated = ItemContainerGenerator::generate_next(&generator);
    ItemContainerGenerator::stop(&generator);
    let (child, newly_realized) = generated?;
    let mut visual_order_changed = false;
    add_container_from_generator(panel, child_index, &child, newly_realized, &mut visual_order_changed);
    let first_visible = st(panel, |state| state.first_visible_child_index).unwrap_or(-1);
    if child_index <= first_visible {
        st_mut(panel, |state| state.first_visible_child_index += 1);
    }
    measure_child(panel, &child, layout_slot_size);
    Some(child)
}

/// `GeneratePreviousItems` (`:930-1119`). `logical_visible_space` is the pre-cache buffer; it is
/// consumed as previous children are generated.
#[allow(clippy::too_many_arguments)]
pub(crate) fn generate_previous_items(
    panel: &DependencyObject,
    logical_visible_space: &mut f64,
    stack_desired_size: &mut SizeF,
    layout_slot_size: SizeF,
    is_horizontal: bool,
    adjust_positions: bool,
    max_num_of_items_to_generate: i32,
) {
    let realized = get_realized_children(panel);
    let n_count = realized.len();
    let mut child_index = st(panel, |state| state.first_visible_child_index).unwrap_or(-1);
    let items_per_line = st(panel, |state| state.items_per_line.max(1) as i32).unwrap_or(1);
    let mut child_desired_size = SizeF::default();
    let mut child_pixel_offset = 0.0f64;
    if child_index >= 0 && (child_index as usize) < n_count {
        child_desired_size = get_desired_size(&realized[child_index as usize]);
        if is_horizontal {
            let offset = st(panel, |state| state.scroll.offset_x).unwrap_or(0.0);
            child_pixel_offset = f64::from(child_desired_size.width) * fractional(offset);
            stack_desired_size.width += child_pixel_offset as f32;
            if adjust_positions {
                st_mut(panel, |state| {
                    state.scroll.offset_x = state.scroll.offset_x.floor();
                    state.precache_before_trail_size = 0.0;
                });
            }
        } else {
            let offset = st(panel, |state| state.scroll.offset_y).unwrap_or(0.0);
            child_pixel_offset = f64::from(child_desired_size.height) * fractional(offset);
            stack_desired_size.height += child_pixel_offset as f32;
            if adjust_positions {
                st_mut(panel, |state| {
                    state.scroll.offset_y = state.scroll.offset_y.floor();
                    state.precache_before_trail_size = 0.0;
                });
            }
        }
    }
    let mut has_remaining_logical_visible_space = (*logical_visible_space as f32) > (child_pixel_offset as f32);
    *logical_visible_space -= child_pixel_offset;

    loop {
        let (visible_count, before_trail) =
            st(panel, |state| (state.visible_count, state.before_trail)).unwrap_or((0, 0));
        if !(has_remaining_logical_visible_space || (!adjust_positions && before_trail == 0))
            || visible_count + before_trail >= max_num_of_items_to_generate
        {
            break;
        }
        let mut not_previous_child = false;
        for _ in 0..items_per_line {
            let is_generated = previous_child_is_generated(panel, child_index);
            if !is_generated {
                match generate_previous_child(panel, child_index, layout_slot_size) {
                    Some(child) => child_desired_size = get_desired_size(&child),
                    None => {
                        not_previous_child = true;
                        break;
                    }
                }
            } else {
                child_index -= 1;
                let realized_now = get_realized_children(panel);
                if let Some(child) = realized_now.get(child_index.max(0) as usize) {
                    child_desired_size = measure_child(panel, child, layout_slot_size);
                }
            }
        }
        if not_previous_child {
            break;
        }
        if adjust_positions {
            if is_horizontal {
                st_mut(panel, |state| state.scroll.offset_x -= 1.0);
            } else {
                st_mut(panel, |state| state.scroll.offset_y -= 1.0);
            }
        }
        if is_horizontal {
            has_remaining_logical_visible_space = (*logical_visible_space as f32) > child_desired_size.width;
            *logical_visible_space -= f64::from(child_desired_size.width);
            stack_desired_size.width += child_desired_size.width;
            if *logical_visible_space < 0.0 {
                stack_desired_size.width += *logical_visible_space as f32;
            }
            stack_desired_size.height = stack_desired_size.height.max(child_desired_size.height);
        } else {
            has_remaining_logical_visible_space = (*logical_visible_space as f32) > child_desired_size.height;
            *logical_visible_space -= f64::from(child_desired_size.height);
            stack_desired_size.height += child_desired_size.height;
            if *logical_visible_space < 0.0 {
                stack_desired_size.height += *logical_visible_space as f32;
            }
            stack_desired_size.width = stack_desired_size.width.max(child_desired_size.width);
        }
        if adjust_positions {
            st_mut(panel, |state| state.visible_count += items_per_line);
        } else {
            let dimension = f64::from(if is_horizontal { child_desired_size.width } else { child_desired_size.height });
            st_mut(panel, |state| {
                state.precache_before_trail_size += dimension;
                state.before_trail += items_per_line;
            });
        }
    }

    if logical_visible_space.is_infinite() {
        *logical_visible_space = 0.0;
        has_remaining_logical_visible_space = false;
    }

    if adjust_positions {
        if *logical_visible_space < 0.0 {
            let dimension = f64::from(if is_horizontal { child_desired_size.width } else { child_desired_size.height });
            if dimension > 0.0 {
                let adjustment = 1.0 - (dimension + *logical_visible_space) / dimension;
                if is_horizontal {
                    st_mut(panel, |state| state.scroll.offset_x += adjustment);
                } else {
                    st_mut(panel, |state| state.scroll.offset_y += adjustment);
                }
            }
            st_mut(panel, |state| state.precache_before_trail_size = -*logical_visible_space);
            *logical_visible_space = 0.0;
            has_remaining_logical_visible_space = false;
        }
        let _ = has_remaining_logical_visible_space;
        st_mut(panel, |state| {
            state.first_visible_child_index = child_index;
            state.visible_start = 0;
        });
        if n_count != 0 && is_items_host(panel) {
            let generated = get_generated_index(panel, child_index);
            st_mut(panel, |state| state.visible_start = generated / items_per_line);
        }
    }
}

/// `FillRemainingSpace` (`:1124-1133`): `GeneratePreviousItems` with `adjustPositions = true`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_remaining_space(
    panel: &DependencyObject,
    logical_visible_space: &mut f64,
    stack_desired_size: &mut SizeF,
    layout_slot_size: SizeF,
    is_horizontal: bool,
    max_num_of_items_to_generate: i32,
) {
    generate_previous_items(
        panel,
        logical_visible_space,
        stack_desired_size,
        layout_slot_size,
        is_horizontal,
        true,
        max_num_of_items_to_generate,
    );
}

// ---- Cleanup and recycling ---------------------------------------------------------------

/// `VisibleStartItemIndex` (`:3254-3257`).
pub(crate) fn visible_start_item_index(panel: &DependencyObject) -> i32 {
    st(panel, |state| (state.visible_start * state.items_per_line as i32).max(-1)).unwrap_or(-1)
}

/// `AdjustFirstVisibleChildIndex` (`:2642-2659`).
fn adjust_first_visible_child_index(panel: &DependencyObject, start_index: i32, count: i32) {
    st_mut(panel, |state| {
        if start_index < state.first_visible_child_index {
            let end_index = start_index + count - 1;
            if end_index < state.first_visible_child_index {
                state.first_visible_child_index -= count;
            } else {
                state.first_visible_child_index = start_index;
            }
        }
    });
}

/// `AdjustCacheWindow` (`:1873-1914`).
fn adjust_cache_window(panel: &DependencyObject) {
    let (items_count, visible_start, visible_count, before_trail) = st(panel, |state| {
        (state.items_count, state.visible_start, state.visible_count, state.before_trail)
    })
    .unwrap_or((0, -1, 0, 0));
    if items_count == 0 {
        st_mut(panel, |state| state.cache_start = 0);
        return;
    }
    let mut first_container_index = (visible_start_item_index(panel) - before_trail).max(0);
    let mut last_container_index = (visible_start_item_index(panel) + visible_count - 1).max(0);
    if last_container_index >= items_count as i32 {
        last_container_index = items_count as i32 - 1;
        first_container_index = (last_container_index - visible_count - before_trail + 1).max(0);
    }
    st_mut(panel, |state| {
        let cache_end = (state.cache_start + state.before_trail + state.visible_count - 1).max(0);
        if first_container_index < state.cache_start {
            state.cache_start = first_container_index;
        } else if last_container_index > cache_end {
            state.cache_start += last_container_index - cache_end;
        }
    });
    let _ = visible_start;
}

/// `IsOutsideCacheWindow` (`:1916-1920`).
fn is_outside_cache_window(panel: &DependencyObject, item_index: i32) -> bool {
    st(panel, |state| {
        item_index < state.cache_start
            || item_index >= state.cache_start + state.before_trail + state.visible_count
    })
    .unwrap_or(false)
}

/// `IsInsideViewWindowLocationBased` (`:1923-1959`).
fn is_inside_view_window_location_based(child: &DependencyObject, constraint: SizeF) -> bool {
    let Some(layout_slot) = UIElement::layout_slot(child) else {
        return false;
    };
    if layout_slot.height <= 0.0 && layout_slot.width <= 0.0 {
        return false;
    }
    let intersects = layout_slot.x < constraint.width
        && layout_slot.x + layout_slot.width > 0.0
        && layout_slot.y < constraint.height
        && layout_slot.y + layout_slot.height > 0.0;
    intersects && layout_slot.x.is_finite()
}

/// `FindFocusedChildInRealizedChildren` (`VirtualizingStackPanel_Partial.cpp:1709-1749`):
/// `(focusedChild, previousFocusable, nextFocusable)`.
fn find_focused_child_in_realized_children(panel: &DependencyObject) -> (i32, i32, i32) {
    let realized = get_realized_children(panel);
    for (index, child) in realized.iter().enumerate() {
        if UIElement::focus_state(child) != FocusState::Unfocused {
            let index = index as i32;
            return (index, index - 1, index + 1);
        }
    }
    (-1, -1, -1)
}

/// `CleanupRange` (`:2534-2606`).
fn cleanup_range(panel: &DependencyObject, start_index: i32, count: i32) {
    let Some(generator) = generator_for(panel) else {
        return;
    };
    let position = GeneratorPosition::new(start_index, 0);
    if in_recycling_mode(panel) {
        ItemContainerGenerator::recycle(&generator, position, count);
        st_mut(panel, |state| {
            if let Some(realized) = state.realized_children.as_mut() {
                for _ in 0..count {
                    if start_index >= 0 && (start_index as usize) < realized.len() {
                        realized.remove(start_index as usize);
                    }
                }
            }
        });
    } else {
        ItemContainerGenerator::remove(&generator, position, count);
        if let Some(panel) = strong(panel) { VirtualizingPanel::remove_internal_child_range(&panel, start_index.max(0) as u32, count.max(0) as u32); }
    }
    adjust_first_visible_child_index(panel, start_index, count);
}

/// `NotifyCleanupItem` (`:2489-2512`): raises `CleanUpVirtualizedItem`; returns whether the
/// app cancelled the cleanup.
fn notify_cleanup_item(panel: &DependencyObject, item: &Value, child: &Strong<DependencyObject>) -> bool {
    let mut args = CleanUpVirtualizedItemEventArgs {
        value: item.clone(),
        ui_element: Some(child.clone()),
        cancel: false,
    };
    if let Some(panel) = strong(panel)
        && let Some(hook) = panel
            .class()
            .overrides_chain::<OrientedVirtualizingPanelOverrides>()
            .find_map(|table| table.on_clean_up_virtualized_item_protected)
    {
        hook(&panel, &mut args);
    }
    args.cancel
}

/// `CleanupContainers` (`OrientedVirtualizingPanel_Partial.cpp:1971-2171`, with the focus
/// trail checks of VSP's override `VirtualizingStackPanel_Partial.cpp:1411-1608`).
pub(crate) fn cleanup_containers(panel: &DependencyObject, constraint: SizeF) {
    let mut realized = get_realized_children(panel);
    let mut n_count = realized.len() as i32;
    if n_count == 0 {
        return;
    }
    adjust_cache_window(panel);
    let (mut focused_child, mut previous_focusable, mut next_focusable) = find_focused_child_in_realized_children(panel);
    let ignoring_transitions = st(panel, |state| state.ignoring_transitions).unwrap_or(false);
    let mut cleanup_range_start = -1i32;
    let mut cleanup_count = 0i32;
    let mut item_index = -1i32;
    let mut last_item_index;
    let mut perform_cleanup = false;
    let mut child_index = 0i32;
    while child_index < n_count {
        last_item_index = item_index;
        item_index = get_generated_index(panel, child_index);
        if item_index - last_item_index != 1 {
            // There is a generated gap: clean up the last range of items.
            perform_cleanup = true;
        }
        if perform_cleanup && cleanup_range_start >= 0 && cleanup_count > 0 {
            cleanup_range(panel, cleanup_range_start, cleanup_count);
            realized = get_realized_children(panel);
            n_count = realized.len() as i32;
            child_index -= cleanup_count;
            // The removed range moves the children after it.
            for index in [&mut focused_child, &mut previous_focusable, &mut next_focusable] {
                if *index > cleanup_range_start {
                    *index -= cleanup_count;
                }
            }
            cleanup_count = 0;
            cleanup_range_start = -1;
        }
        perform_cleanup = true;
        if is_outside_cache_window(panel, item_index)
            && child_index != focused_child
            && child_index != previous_focusable
            && child_index != next_focusable
        {
            let mut is_inside_view_window = false;
            let child = realized.get(child_index.max(0) as usize).cloned();
            if !ignoring_transitions && let Some(child) = &child {
                is_inside_view_window = is_inside_view_window_location_based(child, constraint);
            }
            if !is_inside_view_window && let Some(child) = &child {
                let item = items_control_of(panel).and_then(|control| {
                    if item_index < 0 {
                        None
                    } else {
                        ItemCollection::get_at(&ItemsControl::items(&control), item_index as u32).ok()
                    }
                });
                let is_own_container = match (&item, items_control_of(panel)) {
                    (Some(item), Some(control)) => ItemsControl::is_item_its_own_container(&control, item),
                    _ => false,
                };
                if !is_own_container {
                    let canceled = match &item {
                        Some(item) => notify_cleanup_item(panel, item, child),
                        None => false,
                    };
                    if !canceled {
                        perform_cleanup = false;
                        if cleanup_range_start == -1 {
                            cleanup_range_start = child_index;
                        }
                        cleanup_count += 1;
                    }
                }
            }
        }
        child_index += 1;
    }
    if cleanup_range_start >= 0 && cleanup_count > 0 {
        cleanup_range(panel, cleanup_range_start, cleanup_count);
        let (child_index, _position) =
            index_to_generator_position_for_start(panel, visible_start_item_index(panel));
        st_mut(panel, |state| state.first_visible_child_index = child_index);
    }
}

/// `CollectRecycledContainers` (`:2394-2449`): moves recycled containers still in `Children`
/// to the end.
pub(crate) fn collect_recycled_containers(panel: &DependencyObject) {
    let Some(children) = Panel::children(panel) else {
        return;
    };
    let n_visual = UIElementCollection::size(&children);
    if n_visual == 0 {
        return;
    }
    let realized = get_realized_children(panel);
    let n_realized = realized.len();
    let mut realized_index = 0usize;
    let mut index = 0u32;
    while index < n_visual {
        let visual_child = UIElementCollection::get_at(&children, index).ok().and_then(object_value);
        if n_realized > realized_index {
            if visual_child
                .as_ref()
                .is_some_and(|visual| visual.ptr_eq(&realized[realized_index]))
            {
                realized_index += 1;
            } else if index < n_visual - 1 {
                UIElementCollection::move_internal(&children, index, n_visual - 1);
                continue;
            }
        }
        index += 1;
    }
}

/// `ArrangeExtraContainers` (`:4591-4680`): arranges containers not in the realized list out of
/// view.
pub(crate) fn arrange_extra_containers(panel: &DependencyObject, is_horizontal: bool) {
    let Some(children) = Panel::children(panel) else {
        return;
    };
    let n_visual = UIElementCollection::size(&children);
    if n_visual == 0 {
        return;
    }
    let realized = get_realized_children(panel);
    let n_realized = realized.len();
    if n_realized >= n_visual as usize {
        return;
    }
    let mut realized_index = 0usize;
    let mut extra_child = RectF::default();
    for index in 0..n_visual {
        let Some(visual_child) = UIElementCollection::get_at(&children, index).ok().and_then(object_value) else {
            continue;
        };
        let is_realized = n_realized > realized_index
            && visual_child.ptr_eq(&realized[realized_index]);
        if is_realized {
            realized_index += 1;
        } else {
            let child_desired_size = UIElement::desired_size(&visual_child);
            if is_horizontal {
                extra_child.y = EXTRA_CONTAINER_ARRANGE_OFFSET;
            } else {
                extra_child.x = EXTRA_CONTAINER_ARRANGE_OFFSET;
            }
            extra_child.height = child_desired_size.height;
            extra_child.width = child_desired_size.width;
            UIElement::arrange(&visual_child, extra_child);
        }
    }
}

/// `GetSizeOfFirstVisibleChild` (`:4682-4703`).
#[allow(dead_code)]
pub(crate) fn get_size_of_first_visible_child(panel: &DependencyObject) -> SizeF {
    let realized = get_realized_children(panel);
    let first_visible = st(panel, |state| state.first_visible_child_index).unwrap_or(-1);
    if first_visible >= 0
        && let Some(child) = realized.get(first_visible as usize)
    {
        return get_desired_size(child);
    }
    SizeF::default()
}

// ---- Collection changes ------------------------------------------------------------------

/// `OnClearChildren` (`:783-794`).
fn ovp_on_clear_children(panel: &Strong<DependencyObject>) {
    st_mut(panel, |state| {
        state.realized_children = None;
        state.visible_start = -1;
        state.first_visible_child_index = -1;
        state.before_trail = 0;
        state.after_trail = 0;
        state.visible_count = 0;
        state.should_measure_buffers = false;
    });
}

/// `OnItemsChanged` (`:735-779`).
fn ovp_on_items_changed(panel: &Strong<DependencyObject>, args: &ItemsChangedEventArgs) {
    match args.action {
        CollectionChange::ItemInserted => on_items_add(panel, args),
        CollectionChange::ItemRemoved => on_items_remove(panel, args),
        CollectionChange::ItemChanged => on_items_replace(panel, args),
        CollectionChange::Reset => {}
    }
    if is_scrolling(panel) {
        st_mut(panel, |state| state.scroll.max_desired_size = SizeF::default());
    }
    st_mut(panel, |state| state.arranged_items_rect = RectF::default());
}

/// `OnItemsAdd` (`:1622-1716`).
fn on_items_add(panel: &Strong<DependencyObject>, args: &ItemsChangedEventArgs) {
    let Some(generator) = generator_for(panel) else {
        return;
    };
    let item_index = ItemContainerGenerator::index_from_generator_position(&generator, args.position);
    let children_count = Panel::children(panel).map(|children| UIElementCollection::size(&children)).unwrap_or(0);
    let (visible_start, visible_count) =
        st(panel, |state| (state.visible_start, state.visible_count)).unwrap_or((-1, 0));
    if (visible_start <= item_index && item_index <= visible_start + visible_count) || children_count == 0 {
        ItemContainerGenerator::start_at(&generator, args.position, GeneratorDirection::Forward, true);
        let generated = ItemContainerGenerator::generate_next(&generator);
        ItemContainerGenerator::stop(&generator);
        let position = ItemContainerGenerator::generator_position_from_index(&generator, item_index)
            .unwrap_or(GeneratorPosition::new(-1, 0));
        let Some((child, newly_realized)) = generated else {
            return;
        };
        let mut visual_order_changed = false;
        add_container_from_generator(panel, position.index, &child, newly_realized, &mut visual_order_changed);
        st_mut(panel, |state| {
            state.first_visible_child_index = state.first_visible_child_index.max(0);
        });
        measure_child_for_items_changed(panel, &child);
        let first_visible = st(panel, |state| state.first_visible_child_index).unwrap_or(0);
        if position.index < first_visible {
            st_mut(panel, |state| {
                state.visible_start += 1;
                state.first_visible_child_index += 1;
                state.before_trail += 1;
            });
        } else {
            let (cumulated_child_dim, _n_line_count) = compute_total_realized_children_dimension(panel);
            let horizontal = is_horizontal(panel);
            let available_size = st(panel, |state| {
                if horizontal {
                    state.last_set_available_size.width
                } else {
                    state.last_set_available_size.height
                }
            })
            .unwrap_or(0.0);
            if cumulated_child_dim < available_size {
                st_mut(panel, |state| {
                    if position.index - state.first_visible_child_index
                        > state.visible_count - state.after_trail
                    {
                        state.after_trail += 1;
                    }
                    state.visible_count += 1;
                });
            }
        }
    }
}

/// `OnItemsReplace` (`:1721-1758`).
fn on_items_replace(panel: &Strong<DependencyObject>, args: &ItemsChangedEventArgs) {
    remove_child_range(panel, args.position, args.item_count, args.item_ui_count);
    let Some(generator) = generator_for(panel) else {
        return;
    };
    ItemContainerGenerator::start_at(&generator, args.position, GeneratorDirection::Forward, true);
    let generated = ItemContainerGenerator::generate_next(&generator);
    ItemContainerGenerator::stop(&generator);
    let Some((child, newly_realized)) = generated else {
        return;
    };
    if newly_realized {
        return;
    }
    let mut visual_order_changed = false;
    add_container_from_generator(panel, args.position.index, &child, newly_realized, &mut visual_order_changed);
    measure_child_for_items_changed(panel, &child);
}

/// `OnItemsRemove` (`:1762-1777`).
fn on_items_remove(panel: &Strong<DependencyObject>, args: &ItemsChangedEventArgs) {
    remove_child_range(panel, args.position, args.item_count, args.item_ui_count);
}

/// `MeasureChildForItemsChanged` (`VirtualizingStackPanel_Partial.cpp:2291-2301`).
fn measure_child_for_items_changed(panel: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let layout_slot_size = st(panel, |state| state.last_set_child_layout_slot_size).unwrap_or_default();
    measure_child(panel, child, layout_slot_size);
}

/// `RemoveChildRange` (`:1781-1870`).
fn remove_child_range(
    panel: &DependencyObject,
    position: GeneratorPosition,
    item_count: i32,
    item_ui_count: i32,
) {
    let _ = item_count;
    if !is_items_host(panel) {
        return;
    }
    let mut pos = position.index;
    if position.offset > 0 {
        pos += 1;
    }
    let Some(children) = Panel::children(panel) else {
        return;
    };
    let n_count = UIElementCollection::size(&children);
    if pos >= n_count as i32 {
        return;
    }
    let ui_count = item_ui_count;
    if ui_count > 0 {
        let realized = get_realized_children(panel);
        let n_realized_items_count = realized.len();
        if n_count as usize == n_realized_items_count {
            if let Some(panel) = strong(panel) { VirtualizingPanel::remove_internal_child_range(&panel, pos.max(0) as u32, ui_count.max(0) as u32); }
        } else if let Some(realized_child) = realized.get(pos.max(0) as usize) {
            for j in 0..n_count {
                if let Ok(value) = UIElementCollection::get_at(&children, j)
                    && let Some(visual_child) = object_value(value)
                    && visual_child.ptr_eq(realized_child)
                {
                    if let Some(panel) = strong(panel) { VirtualizingPanel::remove_internal_child_range(&panel, j, ui_count.max(0) as u32); }
                    break;
                }
            }
        }
        if is_virtualizing(panel) && in_recycling_mode(panel) {
            st_mut(panel, |state| {
                if let Some(realized) = state.realized_children.as_mut() {
                    for index in (pos..pos + ui_count).rev() {
                        if index >= 0 && (index as usize) < realized.len() {
                            realized.remove(index as usize);
                        }
                    }
                }
            });
        }
        if position.offset <= 0 {
            st_mut(panel, |state| {
                if pos >= state.first_visible_child_index {
                    let real_visible_item_count = state.visible_count - state.after_trail;
                    if pos > real_visible_item_count {
                        state.after_trail -= 1;
                    }
                    state.visible_count -= 1;
                } else if pos >= 0 {
                    state.before_trail -= 1;
                    state.first_visible_child_index -= 1;
                }
            });
        }
    }
}

// ---- Entry points ------------------------------------------------------------------------

/// Entry points for `Microsoft.UI.Xaml.Controls.Primitives.OrientedVirtualizingPanel`.
pub struct OrientedVirtualizingPanel;

impl OrientedVirtualizingPanel {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ORIENTED_VIRTUALIZING_PANEL_VTABLE
    }

    /// Creates an OrientedVirtualizingPanel base instance.
    pub fn create() -> Strong<DependencyObject> {
        create_oriented_virtualizing_panel(TypeIndex(TYPE_ORIENTEDVIRTUALIZINGPANEL))
    }

    /// Whether `object` is an OrientedVirtualizingPanel (or derived).
    pub fn is_oriented_virtualizing_panel(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_ORIENTEDVIRTUALIZINGPANEL), object.type_index())
    }

    /// `LineUp`.
    pub fn line_up(panel: &DependencyObject) {
        line_up(panel);
    }

    /// `LineDown`.
    pub fn line_down(panel: &DependencyObject) {
        line_down(panel);
    }

    /// `LineLeft`.
    pub fn line_left(panel: &DependencyObject) {
        line_left(panel);
    }

    /// `LineRight`.
    pub fn line_right(panel: &DependencyObject) {
        line_right(panel);
    }

    /// `PageUp`.
    pub fn page_up(panel: &DependencyObject) {
        page_up(panel);
    }

    /// `PageDown`.
    pub fn page_down(panel: &DependencyObject) {
        page_down(panel);
    }

    /// `PageLeft`.
    pub fn page_left(panel: &DependencyObject) {
        page_left(panel);
    }

    /// `PageRight`.
    pub fn page_right(panel: &DependencyObject) {
        page_right(panel);
    }

    /// `MouseWheelUp(delta)`.
    pub fn mouse_wheel_up(panel: &DependencyObject, delta: u32) {
        mouse_wheel_up(panel, delta);
    }

    /// `MouseWheelDown(delta)`.
    pub fn mouse_wheel_down(panel: &DependencyObject, delta: u32) {
        mouse_wheel_down(panel, delta);
    }

    /// `MouseWheelLeft(delta)`.
    pub fn mouse_wheel_left(panel: &DependencyObject, delta: u32) {
        mouse_wheel_left(panel, delta);
    }

    /// `MouseWheelRight(delta)`.
    pub fn mouse_wheel_right(panel: &DependencyObject, delta: u32) {
        mouse_wheel_right(panel, delta);
    }

    /// `SetHorizontalOffset`.
    pub fn set_horizontal_offset(panel: &DependencyObject, offset: f64) {
        set_horizontal_offset(panel, offset);
    }

    /// `SetVerticalOffset`.
    pub fn set_vertical_offset(panel: &DependencyObject, offset: f64) {
        set_vertical_offset(panel, offset);
    }

    /// `MakeVisible`.
    pub fn make_visible(panel: &DependencyObject, visual: &DependencyObject, rectangle: RectF) -> RectF {
        make_visible(panel, visual, rectangle)
    }

    /// `ExtentWidth`.
    pub fn extent_width(panel: &DependencyObject) -> f64 {
        extent_width(panel)
    }

    /// `ExtentHeight`.
    pub fn extent_height(panel: &DependencyObject) -> f64 {
        extent_height(panel)
    }

    /// `ViewportWidth`.
    pub fn viewport_width(panel: &DependencyObject) -> f64 {
        viewport_width(panel)
    }

    /// `ViewportHeight`.
    pub fn viewport_height(panel: &DependencyObject) -> f64 {
        viewport_height(panel)
    }

    /// `HorizontalOffset`.
    pub fn horizontal_offset(panel: &DependencyObject) -> f64 {
        horizontal_offset(panel)
    }

    /// `VerticalOffset`.
    pub fn vertical_offset(panel: &DependencyObject) -> f64 {
        vertical_offset(panel)
    }

    /// `CanHorizontallyScroll`.
    pub fn can_horizontally_scroll(panel: &DependencyObject) -> bool {
        can_horizontally_scroll(panel)
    }

    /// `CanVerticallyScroll`.
    pub fn can_vertically_scroll(panel: &DependencyObject) -> bool {
        can_vertically_scroll(panel)
    }

    /// Sets `CanHorizontallyScroll` (the presenter mirrors its own flag here).
    pub fn set_can_horizontally_scroll(panel: &DependencyObject, value: bool) {
        set_can_horizontally_scroll(panel, value);
    }

    /// Sets `CanVerticallyScroll`.
    pub fn set_can_vertically_scroll(panel: &DependencyObject, value: bool) {
        set_can_vertically_scroll(panel, value);
    }

    /// `ScrollOwner`: the hosting `ScrollContentPresenter`.
    pub fn scroll_owner(panel: &DependencyObject) -> Option<Strong<DependencyObject>> {
        scroll_owner(panel)
    }

    /// Sets `ScrollOwner` (called by `ScrollContentPresenter`'s scrolling hookup).
    pub fn set_scroll_owner(panel: &DependencyObject, owner: Option<&Strong<DependencyObject>>) {
        set_scroll_owner(panel, owner);
    }

    /// Whether the panel is a scrolling panel (`IsScrolling`).
    pub fn is_scrolling(panel: &DependencyObject) -> bool {
        is_scrolling(panel)
    }

    /// `FirstVisibleIndex` (`VisibleStartItemIndex`).
    pub fn first_visible_index(panel: &DependencyObject) -> i32 {
        first_visible_index(panel)
    }

    /// `LastVisibleIndex` (`GetLastItemIndexInViewport`).
    pub fn last_visible_index(panel: &DependencyObject) -> i32 {
        last_visible_index(panel)
    }

    /// `FirstCacheIndex`.
    pub fn first_cache_index(panel: &DependencyObject) -> i32 {
        first_cache_index(panel)
    }

    /// `LastCacheIndex`.
    pub fn last_cache_index(panel: &DependencyObject) -> i32 {
        last_cache_index(panel)
    }

    /// The generated item count including the after-trail buffer.
    pub fn visible_count(panel: &DependencyObject) -> i32 {
        visible_count(panel)
    }

    /// The pre-trail generated item count.
    pub fn before_trail(panel: &DependencyObject) -> i32 {
        before_trail(panel)
    }

    /// The after-trail generated item count.
    pub fn after_trail(panel: &DependencyObject) -> i32 {
        after_trail(panel)
    }

    /// The realized container count (`Children` in Standard mode, the recycling list otherwise).
    pub fn realized_container_count(panel: &DependencyObject) -> u32 {
        realized_container_count(panel)
    }

    /// `IsVirtualizing`.
    pub fn is_virtualizing(panel: &DependencyObject) -> bool {
        is_virtualizing(panel)
    }

    /// `VirtualizationMode` (0 Standard, 1 Recycling).
    pub fn virtualization_mode(panel: &DependencyObject) -> i64 {
        virtualization_mode(panel)
    }

    /// `GetItemsPerPage`.
    pub fn items_per_page(panel: &DependencyObject) -> f64 {
        items_per_page(panel)
    }

    /// `GetItemsBounds`.
    pub fn items_bounds(panel: &DependencyObject) -> RectF {
        items_bounds(panel)
    }

    /// The first visible realized child index.
    pub fn first_visible_child_index(panel: &DependencyObject) -> i32 {
        first_visible_child_index(panel)
    }
}


#[cfg(test)]
mod tests {
    use uno_meta::tables::{
        PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_VIRTUALIZINGSTACKPANEL_ORIENTATION,
    };

    use super::*;
    use crate::virtualization::VirtualizingStackPanel;

    /// 1000 items of 30 px in a view of 300 px, the first 15 of them realized, at offset 5.5.
    fn panel(horizontal: bool) -> Strong<DependencyObject> {
        let panel = VirtualizingStackPanel::create();
        panel
            .set_value(PropertyIndex(PROP_VIRTUALIZINGSTACKPANEL_ORIENTATION), Value::Enum(i64::from(horizontal)))
            .expect("Orientation");
        let children = Panel::children(&panel).expect("children");
        for _ in 0..15 {
            let child = crate::border::Border::create();
            for size in [PROP_FRAMEWORKELEMENT_WIDTH, PROP_FRAMEWORKELEMENT_HEIGHT] {
                child.set_value(PropertyIndex(size), Value::F64(30.0)).expect("size");
            }
            UIElementCollection::append(&children, Value::Object(child.clone())).expect("child");
            UIElement::measure(&child, SizeF { width: 300.0, height: 300.0 });
        }
        st_mut(&panel, |state| {
            state.is_virtualizing = true;
            state.items_count = 1000;
            state.visible_start = 0;
            state.first_visible_child_index = 0;
            state.visible_count = 15;
            state.last_set_available_size = SizeF { width: 300.0, height: 300.0 };
            state.scroll.offset_x = 5.5;
            state.scroll.offset_y = 5.5;
        });
        panel
    }

    fn translate(panel: &DependencyObject, horizontal: bool, delta: f64) -> f64 {
        let mut delta = delta;
        if horizontal {
            translate_horizontal_pixel_delta_to_offset(panel, &mut delta)
        } else {
            translate_vertical_pixel_delta_to_offset(panel, &mut delta)
        }
    }

    #[test]
    fn a_delta_that_is_not_finite_moves_nothing() {
        for horizontal in [false, true] {
            let panel = panel(horizontal);
            assert_eq!(translate(&panel, horizontal, 45.0), 7.0, "a delta that is");
            for delta in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                assert_eq!(translate(&panel, horizontal, delta), 5.5, "{delta}, horizontal: {horizontal}");
            }
        }
    }

    #[test]
    fn a_huge_delta_ends_at_the_items() {
        for horizontal in [true, false] {
            let panel = panel(horizontal);
            assert_eq!(translate(&panel, horizontal, 1e300), 1000.0, "horizontal: {horizontal}");
            assert_eq!(translate(&panel, horizontal, -1e300), 0.0, "horizontal: {horizontal}");
        }
    }

    #[test]
    fn the_room_in_pixels_ends_at_both_ends() {
        for horizontal in [false, true] {
            let panel = panel(horizontal);
            let limit = |delta| limit_pixel_delta(&panel, delta, horizontal);
            assert_eq!([limit(-30.0), limit(30.0), limit(0.1), limit(0.0)], [-30.0, 30.0, 0.1, 0.0], "it fits");
            assert_eq!(limit(-1e300), -165.0, "5.5 items to the start");
            assert_eq!(limit(1e300), 994.5 * 30.0 - 300.0, "to the end, less the view");
            // Beyond the end there is no way back by a movement forwards.
            st_mut(&panel, |state| (state.scroll.offset_x, state.scroll.offset_y) = (2000.0, 2000.0));
            assert_eq!(limit(30.0), 0.0);
            st_mut(&panel, |state| state.last_set_available_size = SizeF { width: f32::INFINITY, height: f32::INFINITY });
            assert_eq!(limit(30.0), 0.0, "a view without an end shows all");
        }
    }
}
