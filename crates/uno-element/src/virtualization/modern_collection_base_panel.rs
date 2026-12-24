//! `ModernCollectionBasePanel`: WinUI's virtualizing core behind `ItemsStackPanel` and
//! `ItemsWrapGrid` (LAYT-03). Measure realizes the containers of the items that intersect the
//! realization window (the effective viewport plus the `CacheLength` buffer), asking a layout
//! strategy where each one goes; arrange places them and publishes the visible/cache indices.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_Partial.h
//!
//! WinUI's `ModernCollectionBasePanel` is internal (not in the API model): here it is the
//! state an `ItemsStackPanel` keeps in `PanelData::extra` plus these functions, and the
//! `ILayoutStrategy` it drives is the [`LayoutStrategy`] trait. The owning `ItemsControl`
//! registers itself as the items host (`RegisterItemsHostImpl`, `:148-229`) when it loads the
//! panel, and the panel generates containers through its `IGeneratorHost`
//! (`modern_collection_base_panel_iicg2.rs`). WinUI's `UIElement::VirtualizationInformation`
//! (item link, bounds, generated/prepared/realized flags) lives in the panel's
//! `virtualization_information` map keyed by element.
//!
//! Ported in 07-26: the constructor defaults (`:41-77`), `Initialize` (`:102-128`, the layout
//! data provider as a snapshot), `GetDefaultCacheLength` (`:130-134`), `SetLayoutStrategyBase`/
//! `GetLayoutStrategy` (`:136-146`), `RegisterItemsHostImpl` without grouping (`:148-229`),
//! `IsItemsHostRegistered` (`:334-337`), `SetGroupHeaderPlacement` (`:339-344`),
//! `MeasureOverride` (`:467-512`), `RunVirtualization` (`:514-610`),
//! `MeasureElementsInGarbageSection` (`:612-676`), `MeasureSpecialElements` (`:678-786`),
//! `RunGenerate` without viewport tracking (`:788-867`), `RemoveMeasureLeftOvers` without
//! grouping (`:869-996`), `Generate` without grouping (`:998-1516`), `PrunePinnedContainers`
//! (`:1518-1555`), `ArrangeOverride` (`:2008-2295`), `ArrangeElements` (`:2305-2507`),
//! `CreateDefaultLayoutReference`/`CreateDefaultEstimationReference` (`:2605-2622`),
//! `GetGenerationAnchorInformation` without grouping (`:3432-3534`), `ShouldElementBeVisible`
//! for items (`:3536-3578`), the axis helpers (`:3580-3724`), `get_/put_CacheLengthBase`
//! (`:3726-3758`), the garbage-section helpers (`:3760-3800`) and the cache manager's
//! `GetItemsHost`/`GetItem`/`GetTotalItemCount`/`GetChildren`.
//!
//! Ported in 08-47: grouped generation and arrangement, including floating headers.
//! Obsolete headers leave the tree instead of entering a second recycling queue.
//! Not ported yet: `SynchronousScrollByPage`, the lookup queries
//! (`GetLastVisibleContainer`, `GetClosestElementInfo`, `GetInsertionIndex`, `:2656-3431`),
//! transitions (`IsIgnoringTransitions`, `SetIsEntering`), the panning-direction
//! tick and `VisibleIndicesUpdated` need ListViewBase, the layout tick and transition plumbing
//! (08-04).
//!
//! Ported in 07-41: `EnsureRecycleContainerCandidate` without grouping or a recycling context
//! (`:1557-1866`) and its two calls in `Generate`, `Generate`/`RunGenerate` walking a
//! `CollectionIterator` (`modern_collection_base_panel_collection_iterator.rs`), the `CorrectForEstimationErrors` step of
//! `RunVirtualization` (`:597`), and the coerced-window hand-back to the ScrollViewer in
//! `ArrangeOverride` (`:2221-2238`).
//!
//! Ported in 07-27: the focused-container and `CanRecycleContainer` branches of
//! `EnsureRecycleContainerCandidate`, `VerifyStoredFocusedContainer` in `RunVirtualization`
//! (`:575`) and `PrunePinnedContainers`'s `CanRecycleContainer` check. The cache manager's
//! lookups moved to `modern_collection_base_panel_cache_manager.rs` and the
//! `IItemContainerMapping` entry points to `modern_collection_base_panel_iicm.rs`. Viewport
//! tracking (`modern_collection_base_panel_viewport_management.rs`) drives `RunGenerate` from the
//! tracked element (`:806-835`), `Generate`'s window to fill and its size-change tracking
//! (`:1037-1047`, `:1336-1356`), `RunVirtualization`'s `TrackLastElement` (`:601`) and
//! `ArrangeOverride`'s `EndTrackingFirstVisibleElement` (`:2065`). `m_refreshPendingLayout` stays
//! set until a pass has a viewport (the effective viewport arrives after the first arrange).
//! `ArrangeElements` collects the snap-point rects and `ArrangeOverride` runs `UpdateSnapPoints`
//! (`:2214`, `modern_collection_base_panel_snap_points.rs`); `RunVirtualization` takes the
//! strategy's data from `modern_collection_base_panel_layout_data_info_provider.rs`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_props::events::HandlerToken;
use uno_props::{ClassVTable, CollectionChange, DependencyObject, Value};
use uno_types::{PointF, RectF, SizeF, Thickness};

use crate::items_control::ItemsControl;
use crate::selectors::list_view_base::ListViewBase;
use crate::panel::{
    Panel, PanelData, create_panel_object, drain_panel_class_data, panel_extra_mut, set_panel_extra,
};
use crate::ui_element::UIElement;
use crate::ui_element_collection::UIElementCollection;
use crate::virtualization::layout_strategy_base::{
    EstimationReference, GroupHeaderStrategy, LayoutDataInfo, LayoutReference, Orientation,
    ReferenceIdentity, get_rect_point_v, get_rect_size_nv, get_rect_size_v, get_size_nv, get_size_v,
    rect_point_nv, rect_point_v, rect_size_nv, rect_size_v, size_nv,
};
use crate::virtualization::modern_collection_base_panel_cache_manager::{self as cache_manager, GroupCacheState};
pub(crate) use crate::virtualization::modern_collection_base_panel_cache_manager::{
    get_item, items_host, total_item_count,
};
use crate::virtualization::modern_collection_base_panel_collection_iterator::CollectionIterator;
use crate::virtualization::modern_collection_base_panel_container_mapper::{
    self as container_mapper, ContainerManager, ElementType,
};
use crate::virtualization::modern_collection_base_panel_iicg2 as iicg2;
use crate::virtualization::modern_collection_base_panel_layout_data_info_provider::layout_data_info;
use crate::virtualization::modern_collection_base_panel_snap_points::{SnapPointState, update_snap_points};
use crate::virtualization::modern_collection_base_panel_sticky_headers as sticky_headers;
use crate::virtualization::modern_collection_base_panel_viewport_management::{self as viewport_management, ViewportBehavior};
use crate::virtualization::modern_collection_base_panel_window_management::are_close;
use crate::virtualization::modern_collection_base_panel_window_management::{
    self as window_management, WindowState,
};

/// `WindowsDefaultCacheLength` (`:28`): total cache, not per side.
pub const WINDOWS_DEFAULT_CACHE_LENGTH: f64 = 4.0;
/// `EdgeOverlayDisambiguationDelta` (`:39`).
pub(crate) const EDGE_OVERLAY_DISAMBIGUATION_DELTA: f32 = 0.01;
/// `GetOffScreenPosition` (`.h:2225`).
const OFF_SCREEN_POSITION: PointF = PointF {
    x: -15000.0,
    y: -15000.0,
};
/// The virtualization pass bailout (`:493`).
const MAX_VIRTUALIZATION_PASSES: i32 = 100;

/// `xaml_controls::ILayoutStrategy` as `ModernCollectionBasePanel` uses it for item containers.
pub trait LayoutStrategy {
    /// `spStrategy.Cast<StackingLayoutStrategy>()`: the concrete strategy.
    fn as_any(&self) -> &dyn std::any::Any;
    /// The mutable downcast, for the strategy's configuration setters.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
    fn set_layout_data_info_provider(&mut self, data_info: LayoutDataInfo);
    fn begin_measure(&mut self);
    fn end_measure(&mut self);
    fn get_element_measure_size(&self, element_index: i32, window_constraint: RectF) -> SizeF;
    fn get_element_bounds(
        &mut self,
        element_index: i32,
        container_desired_size: SizeF,
        reference_information: LayoutReference,
        window_constraint: RectF,
    ) -> RectF;
    fn get_element_arrange_bounds(
        &self,
        element_index: i32,
        container_bounds: RectF,
        window_constraint: RectF,
        final_size: SizeF,
    ) -> RectF;
    fn should_continue_filling_up_space(
        &self,
        element_index: i32,
        reference_information: LayoutReference,
        window_to_fill: RectF,
    ) -> bool;
    fn get_position_of_first_element(&self) -> PointF;
    fn get_virtualization_direction(&self) -> Orientation;
    fn estimate_element_index(
        &self,
        header_reference: EstimationReference,
        container_reference: EstimationReference,
        window: RectF,
    ) -> (i32, RectF);
    fn estimate_element_bounds(
        &self,
        element_index: i32,
        header_reference: EstimationReference,
        container_reference: EstimationReference,
        window: RectF,
    ) -> RectF;
    /// `&mut`: the wrapping strategy's `EnsureGroupCache` fills its group locations here.
    fn estimate_panel_extent(
        &mut self,
        last_header_reference: EstimationReference,
        last_container_reference: EstimationReference,
        window_constraint: RectF,
    ) -> SizeF;
    fn get_regular_snap_points(&self) -> Option<(f32, f32, f32)>;
    fn has_irregular_snap_points(&self) -> bool;
    fn has_snap_point_on_element(&self, element_index: i32) -> bool;
    fn get_is_wrapping_strategy(&self) -> bool;
    fn get_element_transitions_bounds(&self, element_index: i32, window_constraint: RectF) -> RectF;
    fn needs_special_item(&self) -> bool;
    fn needs_special_group(&self) -> bool;
    fn get_special_item_index(&self) -> i32;
    fn get_special_group_index(&self) -> i32;
    fn register_special_container_size(&mut self, item_index: i32, container_desired_size: SizeF);
    fn register_special_header_size(&mut self, group_index: i32, header_desired_size: SizeF);
    fn set_group_header_strategy(&mut self, strategy: GroupHeaderStrategy);
    fn set_virtualization_direction(&mut self, direction: Orientation);
    fn set_group_padding(&mut self, padding: Thickness);
    /// `WrappingLayoutStrategy::InvalidateGroupCache`, called from `OnCollectionChangeProcessed`
    /// (only `ItemsWrapGrid` overrides it).
    fn invalidate_group_cache(&mut self) {}
}

/// `UIElement::VirtualizationInformation` for an element the panel manages.
#[derive(Default)]
pub(crate) struct VirtualizationInformation {
    pub(crate) item: Option<Value>,
    pub(crate) bounds: RectF,
    pub(crate) is_generated: bool,
    pub(crate) is_prepared: bool,
    pub(crate) is_realized: bool,
    pub(crate) is_header: bool,
}

/// The panel's state in `PanelData::extra` (WinUI's `ModernCollectionBasePanel` members).
pub(crate) struct McbpState {
    pub(crate) link: u64,
    /// `m_cacheManager`'s registered items host.
    pub(crate) host: Option<Weak<DependencyObject>>,
    pub(crate) strategy: Box<dyn LayoutStrategy>,
    pub(crate) window_state: WindowState,
    pub(crate) container_manager: ContainerManager,
    pub(crate) virtualization_information: HashMap<usize, VirtualizationInformation>,
    pub(crate) recycle_queue: Vec<Weak<DependencyObject>>,
    /// The cache manager's `m_spFocusedChild`, `None` while `m_isFocusedChildValid` is false.
    pub(crate) focused_child: Option<Option<Weak<DependencyObject>>>,
    /// The cache manager's group cache (`m_cachedGroupInformation` and friends).
    pub(crate) group_cache: GroupCacheState,
    /// Last measured wrapping header, used to skip whole groups on a viewport jump.
    wrapping_header_extent: f32,
    pub(crate) cache_length: f64,
    pub(crate) estimated_size: SizeF,
    pub(crate) element_count_at_last_measure: i32,
    pub(crate) group_header_placement: i64,
    pub(crate) layout_in_progress: bool,
    pub(crate) is_registered_for_callbacks: bool,
    pub(crate) effective_viewport_token: Option<HandlerToken>,
    /// `m_firstCacheIndexBase`, `m_firstVisibleIndexBase`, `m_lastVisibleIndexBase`,
    /// `m_lastCacheIndexBase`.
    pub(crate) index_bases: [i32; 4],
    /// The subclass's FirstCacheIndex/FirstVisibleIndex/LastVisibleIndex/LastCacheIndex
    /// properties (`get_FirstVisibleIndex` and friends read the bases).
    pub(crate) index_properties: [u32; 4],
    /// `GetItemsUpdatingScrollMode()` (`ModernCollectionBasePanel_Partial.h:261`): the base
    /// answers `KeepScrollOffset`; `ItemsStackPanel` overrides it with its property, and
    /// `ItemsWrapGrid` does not support the maintain-viewport behavior.
    pub(crate) items_updating_scroll_mode: i64,
    /// `AreStickyGroupHeadersEnabledBase` (consumed by grouping's
    /// `ReevaluateGroupHeaderStrategy`, 08-04).
    pub(crate) are_sticky_group_headers_enabled: bool,
    /// `m_viewportBehavior`.
    pub(crate) viewport_behavior: ViewportBehavior,
    /// `m_tpFirstVisibleElementBeforeOrientationChange` and its index.
    pub(crate) first_visible_element_before_orientation_change: Option<(i32, Weak<DependencyObject>)>,
    /// `m_refreshPendingLayout`: true until the first virtualization pass with a viewport.
    pub(crate) refresh_pending_layout: bool,
    /// `m_inCollectionChange`.
    pub(crate) in_collection_change: bool,
    /// Collection changes raised while one is being processed (a callout into the app during
    /// generation or preparation), applied in order once it finishes. WinUI fails fast instead.
    /// Each entry is `(is_changed, change, index)`: `NotifyOfItemsChanged` or
    /// `NotifyOfItemsChanging`.
    pub(crate) pending_collection_changes: std::collections::VecDeque<(bool, CollectionChange, i32)>,
    /// `m_containerManager.m_isScrollIntoViewPending`.
    pub(crate) is_scroll_into_view_pending: bool,
    /// `m_snapPointState`.
    pub(crate) snap_point_state: SnapPointState,
    /// `m_arrangeRects[ElementType_ItemContainer]`: the arranged containers with a snap point.
    pub(crate) arrange_rects: Vec<RectF>,
}

thread_local! {
    static PANEL_LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

pub(crate) fn link_ctx(id: u64) -> *mut c_void {
    std::ptr::without_provenance_mut::<c_void>(id as usize)
}

pub(crate) fn panel_for(ctx: *mut c_void) -> Option<Strong<DependencyObject>> {
    let id = ctx.addr() as u64;
    PANEL_LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, panel)| panel.upgrade())
    })
}

/// Runs `f` on the panel's state; `None` when `panel` is not a ModernCollectionBasePanel. The
/// borrow never spans a callout (ADR 0003).
pub(crate) fn with_state<R>(panel: &DependencyObject, f: impl FnOnce(&mut McbpState) -> R) -> Option<R> {
    panel_extra_mut::<McbpState, _>(panel, f)
}

/// The key of `element` in `virtualization_information`.
pub(crate) fn element_key(element: &DependencyObject) -> usize {
    std::ptr::from_ref(element).addr()
}

/// The strategy's virtualization direction.
pub(crate) fn direction(panel: &DependencyObject) -> Orientation {
    with_state(panel, |state| state.strategy.get_virtualization_direction()).unwrap_or(Orientation::Vertical)
}

/// `ModernCollectionBasePanel()` + `Initialize` + `SetLayoutStrategyBase`: a panel object with
/// `vtable`, driven by `strategy`.
pub(crate) fn create_modern_collection_base_panel(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
    strategy: Box<dyn LayoutStrategy>,
    index_properties: [u32; 4],
) -> Strong<DependencyObject> {
    let object = create_panel_object(type_index, vtable);
    let link = NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    PANEL_LINKS.with(|links| links.borrow_mut().push((link, object.downgrade())));
    set_panel_extra(
        &object,
        McbpState {
            link,
            host: None,
            strategy,
            window_state: WindowState::new(),
            container_manager: ContainerManager::new(),
            virtualization_information: HashMap::new(),
            recycle_queue: Vec::new(),
            focused_child: None,
            group_cache: GroupCacheState::default(),
            wrapping_header_extent: 0.0,
            cache_length: WINDOWS_DEFAULT_CACHE_LENGTH,
            estimated_size: SizeF::default(),
            element_count_at_last_measure: 0,
            group_header_placement: 0,
            layout_in_progress: false,
            is_registered_for_callbacks: false,
            effective_viewport_token: None,
            index_bases: [-1; 4],
            index_properties,
            items_updating_scroll_mode: viewport_management::KEEP_SCROLL_OFFSET,
            are_sticky_group_headers_enabled: true,
            viewport_behavior: ViewportBehavior::new(),
            first_visible_element_before_orientation_change: None,
            refresh_pending_layout: true,
            in_collection_change: false,
            pending_collection_changes: std::collections::VecDeque::new(),
            is_scroll_into_view_pending: false,
            snap_point_state: SnapPointState::new(),
            arrange_rects: Vec::new(),
        },
    );
    object
}

/// Releases the panel's dispatcher link, then Panel's class data.
pub(crate) fn drain_modern_collection_base_panel_class_data(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    if let Some(link) = with_state(object, |state| state.link) {
        // At thread exit the table may already be destroyed: nothing is left to remove then.
        let _ = PANEL_LINKS.try_with(|links| links.borrow_mut().retain(|(id, _)| *id != link));
    }
    drain_panel_class_data(object, out);
}

/// Entry points for the `ModernCollectionBasePanel` core.
pub struct ModernCollectionBasePanel;

impl ModernCollectionBasePanel {
    /// Whether `object` is driven by the ModernCollectionBasePanel core.
    pub fn is_modern_collection_base_panel(object: &DependencyObject) -> bool {
        object
            .class_data::<PanelData, _>(|data| data.extra.as_ref().is_some_and(|extra| extra.is::<McbpState>()))
            .unwrap_or(false)
    }

    /// `RegisterItemsHostImpl` (`:148-229`): `host` generates and prepares the containers.
    pub fn register_items_host(panel: &DependencyObject, host: &Strong<DependencyObject>) {
        with_state(panel, |state| state.host = Some(host.downgrade()));
        UIElement::invalidate_measure(panel);
    }

    /// The number of containers in the valid (realized) range.
    pub fn realized_container_count(panel: &DependencyObject) -> i32 {
        with_state(panel, |state| state.container_manager.get_valid_container_count()).unwrap_or(0)
    }

    /// The item index of the first container in the valid range (-1 when none).
    pub fn first_realized_index(panel: &DependencyObject) -> i32 {
        with_state(panel, |state| {
            let cm = &state.container_manager;
            if cm.get_valid_container_count() > 0 {
                cm.get_item_index_from_valid_index(0)
            } else {
                -1
            }
        })
        .unwrap_or(-1)
    }

    /// `GetQueueLength` (`ModernCollectionBasePanel_IICG2_Partial.cpp:2374-2379`): the
    /// recycled containers waiting for reuse.
    pub fn recycle_queue_length(panel: &DependencyObject) -> usize {
        iicg2::get_queue_length(panel)
    }

    /// `get_CacheLengthBase` (`:3726-3738`).
    pub fn cache_length(panel: &DependencyObject) -> f64 {
        with_state(panel, |state| state.cache_length).unwrap_or(WINDOWS_DEFAULT_CACHE_LENGTH)
    }
}

/// `IsItemsHostRegistered` (`:334-337`).
fn is_items_host_registered(panel: &DependencyObject) -> bool {
    items_host(panel).is_some()
}

/// `GetBoundsFromElement`.
pub(crate) fn get_bounds_from_element(panel: &DependencyObject, element: &DependencyObject) -> RectF {
    with_state(panel, |state| {
        state
            .virtualization_information
            .get(&element_key(element))
            .map(|info| info.bounds)
    })
    .flatten()
    .unwrap_or_default()
}

/// `SetBoundsForElement` (`:3786-3800`).
pub(crate) fn set_bounds_for_element(panel: &DependencyObject, element: &DependencyObject, bounds: RectF) {
    with_state(panel, |state| {
        state
            .virtualization_information
            .entry(element_key(element))
            .or_default()
            .bounds = bounds;
    });
}

/// `SetElementEmptySizeInGarbageSection` (`:3770-3774`).
pub(crate) fn set_element_empty_size_in_garbage_section(panel: &DependencyObject, element: &DependencyObject) {
    set_element_size_in_garbage_section(panel, element, SizeF::default());
}

/// `SetElementSizeInGarbageSection` (`:3776-3784`): off-screen bounds.
fn set_element_size_in_garbage_section(panel: &DependencyObject, element: &DependencyObject, size: SizeF) {
    set_bounds_for_element(
        panel,
        element,
        RectF {
            x: OFF_SCREEN_POSITION.x,
            y: OFF_SCREEN_POSITION.y,
            width: size.width,
            height: size.height,
        },
    );
}

/// `put_FirstCacheIndexBase` and friends: the bases and the subclass's read-only properties.
pub(crate) fn set_index_properties(panel: &DependencyObject, values: [i32; 4]) {
    let Some(properties) = with_state(panel, |state| {
        state.index_bases = values;
        state.index_properties
    }) else {
        return;
    };
    for (property, value) in properties.into_iter().zip(values) {
        if panel.get_value(PropertyIndex(property)) != Value::I32(value) {
            let _ = panel.set_value_internal(PropertyIndex(property), Value::I32(value));
        }
    }
}

/// `put_CacheLengthBase` (`:3740-3758`); the subclass validates the value.
pub(crate) fn put_cache_length_base(panel: &Strong<DependencyObject>, value: f64) {
    with_state(panel, |state| state.cache_length = value);
    window_management::reset_cache_buffers(panel);
}

/// `SetGroupHeaderPlacement` (`:339-344`). The strategy is reevaluated at measure.
pub(crate) fn set_group_header_placement(panel: &DependencyObject, placement: i64) {
    with_state(panel, |state| state.group_header_placement = placement);
}

/// `MeasureOverride` (`:467-512`).
pub(crate) fn mcbp_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let Some(panel) = Weak::from_ref(element).upgrade() else {
        return SizeF::default();
    };
    if !is_items_host_registered(&panel) {
        return SizeF::default();
    }
    with_state(&panel, |state| {
        state.layout_in_progress = true;
        let ws = &mut state.window_state;
        if ws.last_available_size != available {
            ws.last_available_size = available;
            // The available size changed: recalculate.
            ws.valid_window_calculation = false;
        }
    });

    // Generate, measure and pre-arrange; a pass restarts while a window command is pending.
    let mut passes = 0;
    loop {
        passes += 1;
        run_virtualization(&panel);
        let pending = with_state(&panel, |state| state.window_state.command.is_some()).unwrap_or(false);
        if !pending || passes >= MAX_VIRTUALIZATION_PASSES {
            break;
        }
    }
    with_state(&panel, |state| state.window_state.command = None);

    let extent = window_management::estimate_panel_extent(&panel);
    with_state(&panel, |state| {
        state.estimated_size = extent;
        state.layout_in_progress = false;
        state.window_state.scroll_requested_measure = false;
    });
    extent
}

/// `RunVirtualization` (`:514-610`): detect the window, generate/recycle, measure and
/// pre-arrange.
fn run_virtualization(panel: &Strong<DependencyObject>) {
    // The cache manager's strong-reference cache: the strategy's data snapshot, and focus is
    // looked up again.
    cache_manager::guarantee_cache(panel);
    let data_info = layout_data_info(panel);
    let grouped = ModernCollectionBasePanel::is_grouping(panel);
    with_state(panel, |state| {
        let vertical = state.strategy.get_virtualization_direction() == Orientation::Vertical;
        let inline = vertical == (state.group_header_placement == 0);
        state.strategy.set_group_header_strategy(if !grouped {
            GroupHeaderStrategy::None
        } else if inline {
            GroupHeaderStrategy::Inline
        } else {
            GroupHeaderStrategy::Parallel
        });
        state.strategy.set_layout_data_info_provider(data_info);
    });

    if !window_management::is_attached(panel) {
        window_management::attach_panel_components(panel);
    } else if !with_state(panel, |state| state.window_state.valid_window_calculation).unwrap_or(false) {
        window_management::prime_visible_window(panel, false);
        window_management::set_realization_window_from_visible_window(panel, false);
    }

    // The focused container is still focused, otherwise it goes to the recycle queue.
    iicg2::verify_stored_focused_container(panel);
    prune_pinned_containers(panel);
    measure_special_elements(panel);
    window_management::determine_window_and_anchors(panel);
    if grouped {
        generate_grouped(panel);
    } else {
        run_generate(panel);
        // In a grouped view the first header, not item zero, sits at the start.
        window_management::correct_for_estimation_errors(panel, true);
    }
    // KeepLastItemInView at the very end: shift to the (possibly new) last element.
    viewport_management::track_last_element(panel);
    measure_elements_in_garbage_section(panel);
    // The first pass has no viewport yet (the effective viewport arrives after the first
    // arrange); the refresh is pending until a pass lays out against one.
    with_state(panel, |state| {
        if state.window_state.valid_window_calculation {
            state.refresh_pending_layout = false;
        }
    });
}

/// `MeasureElementsInGarbageSection` (`:612-676`): measured now so arrange does not measure.
fn measure_elements_in_garbage_section(panel: &Strong<DependencyObject>) {
    let Some(children) = Panel::children(panel) else {
        return;
    };
    let Some((start, container_measure_size)) = with_state(panel, |state| {
        let window = state.window_state.get_realization_window();
        (
            state.container_manager.start_of_garbage_section(),
            state.strategy.get_element_measure_size(-1, window),
        )
    }) else {
        return;
    };
    let count = UIElementCollection::size(&children);
    for garbage_index in start.max(0) as u32..count {
        let Ok(Value::Object(element)) = UIElementCollection::get_at(&children, garbage_index) else {
            continue;
        };
        let measure_size = with_state(panel, |state| {
            match state
                .container_manager
                .get_is_element_pinned(ElementType::ItemContainer, &element)
            {
                Some(index) => {
                    let window = state.window_state.get_realization_window();
                    state.strategy.get_element_measure_size(index, window)
                }
                None => container_measure_size,
            }
        })
        .unwrap_or(container_measure_size);
        UIElement::measure(&element, measure_size);
        let desired = UIElement::desired_size(&element);
        set_element_size_in_garbage_section(panel, &element, desired);
    }
}

/// `MeasureSpecialElements` (`:678-786`): the strategy's special item is generated, pinned and
/// measured every pass so its size seeds the estimates.
fn measure_special_elements(panel: &Strong<DependencyObject>) {
    let total = total_item_count(panel);
    let special = with_state(panel, |state| {
        if state.strategy.needs_special_item() {
            let index = state.strategy.get_special_item_index();
            (index >= 0 && index < total).then_some(index)
        } else {
            None
        }
    })
    .flatten();
    let Some(special_index) = special else {
        return;
    };
    let measure_size = with_state(panel, |state| {
        let window = state.window_state.get_realization_window();
        state.strategy.get_element_measure_size(special_index, window)
    })
    .unwrap_or_default();
    let pinned = with_state(panel, |state| {
        state
            .container_manager
            .get_element_from_pinned_elements(ElementType::ItemContainer, special_index)
    })
    .flatten();
    let element = match pinned {
        Some(element) => element,
        None => {
            let existing = with_state(panel, |state| {
                state
                    .container_manager
                    .get_element_at_data_index(ElementType::ItemContainer, special_index)
            })
            .flatten();
            let element = match existing {
                Some(element) => element,
                None => {
                    // Not created yet: generate it into the tree (not necessarily the valid part).
                    let Some(element) = iicg2::generate_container_at_index(panel, special_index) else {
                        return;
                    };
                    container_mapper::place_in_garbage_region_if_not_in_children(panel, &element);
                    iicg2::prepare_container_via_items_host(panel, special_index, &element);
                    element
                }
            };
            with_state(panel, |state| {
                state
                    .container_manager
                    .register_pinned_element(ElementType::ItemContainer, special_index, &element);
            });
            element
        }
    };
    UIElement::measure(&element, measure_size);
    let desired = UIElement::desired_size(&element);
    // `RegisterSpecialElementSize`.
    with_state(panel, |state| {
        state.strategy.register_special_container_size(special_index, desired);
    });
}

/// `PrunePinnedContainers` (`:1518-1555`): a pinned container stays pinned while it is the
/// strategy's special item or the host refuses to recycle it (`CanRecycleContainer`); the others
/// unpin.
fn prune_pinned_containers(panel: &Strong<DependencyObject>) {
    let host = items_host(panel);
    let (special, pinned) = with_state(panel, |state| {
        (state.strategy.get_special_item_index(), state.container_manager.get_pinned_containers())
    })
    .unwrap_or((-1, Vec::new()));
    // The host is asked outside the state borrow (ADR 0003).
    let kept: Vec<i32> = pinned
        .into_iter()
        .filter(|(index, element)| {
            *index == special
                || host
                    .as_ref()
                    .is_some_and(|host| !ItemsControl::can_recycle_container(host, element))
        })
        .map(|(index, _)| index)
        .collect();
    let unpinned = with_state(panel, |state| {
        state
            .container_manager
            .take_unpinned_containers(|index| kept.contains(&index))
    })
    .unwrap_or_default();
    for (index, element) in unpinned {
        container_mapper::element_unpinned(panel, ElementType::ItemContainer, index, &element, true);
    }
}

/// `RunGenerate` (`:788-867`) without viewport tracking: generate forward from the first valid
/// element, then backward from the new first one.
fn run_generate(panel: &Strong<DependencyObject>) {
    if total_item_count(panel) == 0 {
        return;
    }
    with_state(panel, |state| state.strategy.begin_measure());

    let tracking = with_state(panel, |state| state.viewport_behavior).filter(|behavior| behavior.is_tracking);
    if let Some(behavior) = tracking {
        // Every element shifts under the realization window that accounts for the viewport
        // shift, and generation starts from the tracked element, relative to itself.
        viewport_management::apply_tracked_element_shift(panel);
        let mut iterator = CollectionIterator::new(total_item_count(panel), behavior.index);
        let mut reference = LayoutReference {
            relative_location: ReferenceIdentity::Myself,
            reference_bounds: behavior.element_bounds,
            ..LayoutReference::default()
        };
        generate(panel, iterator, reference, true);
        // Backward off the same point: the tracked element is visible, so not recycled.
        iterator = CollectionIterator::new(total_item_count(panel), behavior.index);
        if iterator.move_previous() {
            reference.relative_location = ReferenceIdentity::AfterMe;
            generate(panel, iterator, reference, false);
        }
        with_state(panel, |state| state.strategy.end_measure());
        return;
    }

    if let Some((reference, iterator)) = get_generation_anchor_information(panel) {
        let reference = LayoutReference {
            relative_location: ReferenceIdentity::Myself,
            ..reference
        };
        generate(panel, iterator, reference, true);
    }
    // The original reference may be gone: take a new one from the new start of the range.
    if let Some((reference, mut iterator)) = get_generation_anchor_information(panel)
        && iterator.move_previous()
    {
        let reference = LayoutReference {
            relative_location: ReferenceIdentity::AfterMe,
            ..reference
        };
        generate(panel, iterator, reference, false);
    }

    with_state(panel, |state| state.strategy.end_measure());
}

/// Keep a contiguous valid section while moving either way or jumping to a disconnected
/// window. Headers use compact layout indices, containers use flat view indices.
fn trim_grouped_range(panel: &Strong<DependencyObject>, ty: ElementType, first: i32, last: i32) {
    loop {
        let next = with_state(panel, |state| {
            let cm = &state.container_manager;
            let end = cm.get_valid_element_count(ty) - 1;
            if end < 0 {
                return None;
            }
            let slot = if cm.get_data_index_from_valid_index(ty, 0) < first {
                0
            } else if cm.get_data_index_from_valid_index(ty, end) > last {
                end
            } else {
                return None;
            };
            Some((slot, cm.get_element_at_valid_index(ty, slot)))
        }).flatten();
        let Some((slot, element)) = next else { break };
        if ty == ElementType::ItemContainer && let Some(element) = element {
            iicg2::recycle_container(panel, &element);
        }
        container_mapper::remove_from_valid_elements(panel, ty, slot, false, -1);
    }
}

fn begin_grouped_range(panel: &Strong<DependencyObject>, ty: ElementType, index: i32) {
    let old_first = with_state(panel, |state| state.container_manager.get_data_index_from_valid_index(ty, 0))
        .unwrap_or(-1);
    // When moving backwards by several slots, generation cannot insert into a gap.
    trim_grouped_range(panel, ty, index, if old_first > index + 1 { -1 } else { i32::MAX });
}

/// Generate and prepare only the groups intersecting the realization window. A group
/// that starts before the window still needs its floating header (Generate :1373-1453).
fn generate_grouped(panel: &Strong<DependencyObject>) {
    use ElementType::{GroupHeader, ItemContainer};
    use super::stacking_layout_strategy::StackingLayoutStrategy;

    let Some(host) = items_host(panel) else { return };
    let groups = ListViewBase::groups(&host);
    let d = direction(panel);
    let Some((window, inline, wrap, origin, average, mut header_size)) = with_state(panel, |state| {
        state.strategy.begin_measure();
        let stack = state.strategy.as_any().downcast_ref::<StackingLayoutStrategy>();
        (
            state.window_state.get_realization_window(),
            (d == Orientation::Vertical) == (state.group_header_placement == 0),
            state.strategy.get_is_wrapping_strategy(),
            state.strategy.get_position_of_first_element(),
            stack.map_or(1.0, StackingLayoutStrategy::get_average_container_size).max(1.0),
            stack.map_or(state.wrapping_header_extent, StackingLayoutStrategy::get_average_header_size),
        )
    }) else { return };
    let start = get_rect_point_v(d, window);
    let limit = start + get_rect_size_v(d, window);
    let (mut top, cross) = match d {
        Orientation::Vertical => (origin.y, origin.x),
        Orientation::Horizontal => (origin.x, origin.y),
    };
    let padding = if wrap {
        uno_meta::tables::PROP_ITEMSWRAPGRID_GROUPPADDING
    } else {
        uno_meta::tables::PROP_ITEMSSTACKPANEL_GROUPPADDING
    };
    let gap = match panel.get_value(PropertyIndex(padding)) {
        Value::Struct(uno_props::StructValue::Thickness(p)) => match d {
            Orientation::Vertical => p.top + p.bottom,
            Orientation::Horizontal => p.left + p.right,
        },
        _ => 0.0,
    } as f32;
    let mut last_header = -1;
    let mut last_item = -1;
    let mut layout = -1;
    let hides = cache_manager::with_group_cache(panel, GroupCacheState::get_hides_if_empty).unwrap_or(false);
    for group in groups {
        if group.count == 0 && hides { continue }
        layout += 1;
        let count = group.count as i32;
        let first = group.start as i32;
        let estimated_items = if wrap && count > 0 {
            let cell = group_cell(panel, count - 1, window);
            get_rect_point_v(d, cell) + get_rect_size_v(d, cell)
        } else {
            count as f32 * average
        };
        let estimated_end = top + if inline { header_size + estimated_items } else { header_size.max(estimated_items) };
        if estimated_end < start && last_header < 0 && header_size > 0.0 {
            top = estimated_end + gap;
            continue;
        }
        if last_header >= 0 && top > limit { break }
        if last_header < 0 {
            begin_grouped_range(panel, GroupHeader, layout);
        }
        last_header = layout;
        let existing = with_state(panel, |state| state.container_manager.get_element_at_data_index(GroupHeader, layout))
            .flatten();
        let header = match existing {
            Some(header) if container_mapper::interface_data_item_from_element(panel, &header) == group.group => header,
            _ => {
                let header = ListViewBase::prepare_group_header(&host, &group.group);
                with_state(panel, |state| {
                    let info = state.virtualization_information.entry(element_key(&header)).or_default();
                    info.is_header = true;
                    info.is_generated = true;
                    info.is_prepared = true;
                    info.item = Some(group.group.clone());
                });
                container_mapper::place_in_valid_elements(panel, GroupHeader, layout, Some(&header));
                header
            }
        };
        let mut constraint = SizeF { width: f32::INFINITY, height: f32::INFINITY };
        *size_nv(d, &mut constraint) = (get_rect_size_nv(d, window) - cross).max(0.0);
        UIElement::measure(&header, constraint);
        let desired = UIElement::desired_size(&header);
        header_size = get_size_v(d, desired);
        with_state(panel, |state| {
            state.strategy.register_special_header_size(layout, desired);
            if wrap {
                state.wrapping_header_extent = header_size;
            }
        });
        let mut bounds = RectF { width: desired.width, height: desired.height, ..RectF::default() };
        *rect_point_v(d, &mut bounds) = top;
        *rect_point_nv(d, &mut bounds) = cross;
        set_bounds_for_element(panel, &header, bounds);

        let items_top = top + if inline { header_size } else { 0.0 };
        let mut bottom = top + header_size;
        let mut local = if wrap {
            // Locate the first intersecting row without generating all earlier cells.
            let (mut low, mut high) = (0, count);
            while low < high {
                let mid = low + (high - low) / 2;
                let cell = group_cell(panel, mid, window);
                if items_top + get_rect_point_v(d, cell) + get_rect_size_v(d, cell) < start {
                    low = mid + 1;
                } else {
                    high = mid;
                }
            }
            low
        } else {
            (((start - items_top) / average) as i32).clamp(0, count.saturating_sub(1).max(0))
        };
        let mut cursor = items_top + local as f32 * average;
        while local < count {
            let index = first + local;
            let mut cell = if wrap { group_cell(panel, local, window) } else { RectF::default() };
            if wrap { cursor = items_top + get_rect_point_v(d, cell) }
            if cursor > limit && (last_item >= 0 || limit > start) { break }
            if last_item < 0 {
                begin_grouped_range(panel, ItemContainer, index);
            }
            let current = with_state(panel, |state| state.container_manager.get_container_at_item_index(index)).flatten();
            let container = match current {
                Some(container) => container,
                None => {
                    let Some(container) = iicg2::generate_container_at_index(panel, index) else { break };
                    container_mapper::place_in_valid_elements(panel, ItemContainer, index, Some(&container));
                    iicg2::prepare_container_via_items_host(panel, index, &container);
                    container
                }
            };
            last_item = index;
            let size = with_state(panel, |state| state.strategy.get_element_measure_size(index, window)).unwrap_or_default();
            UIElement::measure(&container, size);
            if !wrap {
                let desired = UIElement::desired_size(&container);
                let mut reference = LayoutReference { relative_location: ReferenceIdentity::Myself, ..Default::default() };
                *rect_point_v(d, &mut reference.reference_bounds) = cursor;
                cell = with_state(panel, |state| state.strategy.get_element_bounds(index, desired, reference, window))
                    .unwrap_or_default();
            }
            *rect_point_v(d, &mut cell) = cursor;
            set_bounds_for_element(panel, &container, cell);
            cursor += get_rect_size_v(d, cell);
            bottom = bottom.max(cursor);
            local += 1;
        }
        if local < count { break }
        top = bottom + gap;
    }
    trim_grouped_range(panel, GroupHeader, 0, last_header);
    trim_grouped_range(panel, ItemContainer, 0, last_item);
    with_state(panel, |state| state.strategy.end_measure());
}

/// Wrapping strategies compute the cell relative to the start of each group.
fn group_cell(panel: &DependencyObject, local: i32, window: RectF) -> RectF {
    with_state(panel, |state| {
        let mut cell = state.strategy.get_element_bounds(local, SizeF::default(), LayoutReference::default(), window);
        let origin = state.strategy.get_position_of_first_element();
        match state.strategy.get_virtualization_direction() {
            Orientation::Vertical => cell.y -= origin.y,
            Orientation::Horizontal => cell.x -= origin.x,
        }
        cell
    }).unwrap_or_default()
}

/// ArrangeElements (:2305-2507) for the valid header section.
fn arrange_headers(panel: &Strong<DependencyObject>, final_size: SizeF) {
    let d = direction(panel);
    let headers = with_state(panel, |state| {
        let cm = &state.container_manager;
        let inline = (d == Orientation::Vertical) == (state.group_header_placement == 0);
        let ty = ElementType::GroupHeader;
        (0..cm.get_valid_element_count(ty)).filter_map(|slot| {
            let header = cm.get_element_at_valid_index(ty, slot)?;
            let mut bounds = state.virtualization_information.get(&element_key(&header))?.bounds;
            if inline {
                let cross = *rect_point_nv(d, &mut bounds);
                *rect_size_nv(d, &mut bounds) = (get_size_nv(d, final_size) - cross).max(0.0);
            }
            let index = cm.get_data_index_from_valid_index(ty, slot);
            Some((state.group_cache.layout_index_to_data_index(ty, index), header, bounds))
        }).collect::<Vec<_>>()
    }).unwrap_or_default();
    let host = items_host(panel).filter(|_| sticky_headers::uses_sticky_headers(panel));
    for (slot, (index, header, bounds)) in headers.iter().enumerate() {
        UIElement::arrange(header, *bounds);
        if let Some(host) = &host {
            // A floating header may precede the window by many viewports. Use the
            // panel extent until the next realized header gives us an exact limit.
            let bottom = headers.get(slot + 1).map_or(final_size.height, |(_, _, next)| next.y);
            ListViewBase::configure_group_header(host, header, *index as u32, *bounds, Some(f64::from(bottom)));
        } else {
            sticky_headers::remove_sticky_header(header);
        }
    }
}

/// `RemoveMeasureLeftOvers` (`:869-996`) without grouping: recycle the valid containers past
/// `item_index` in the generation direction.
fn remove_measure_left_overs(panel: &Strong<DependencyObject>, item_index: i32, go_forward: bool) {
    let Some((valid_count_after, _)) = with_state(panel, |state| {
        let cm = &state.container_manager;
        let last_valid_container_index = cm.get_valid_container_index_from_item_index(item_index);
        let valid_count = cm.get_valid_container_count();
        let left_over = if go_forward {
            if valid_count > 0 { valid_count - last_valid_container_index } else { 0 }
        } else {
            last_valid_container_index + 1
        };
        let left_over = left_over.clamp(0, valid_count);
        (valid_count - left_over, ())
    }) else {
        return;
    };
    loop {
        let next = with_state(panel, |state| {
            let cm = &state.container_manager;
            let count = cm.get_valid_container_count();
            if count <= valid_count_after {
                return None;
            }
            let valid_index = if go_forward { count - 1 } else { 0 };
            Some((valid_index, cm.get_container_at_valid_index(valid_index)))
        })
        .flatten();
        let Some((valid_index, element)) = next else {
            break;
        };
        if let Some(element) = element {
            iicg2::recycle_container(panel, &element);
        }
        container_mapper::remove_from_valid_containers(panel, valid_index, false);
    }
}

/// `Generate` (`:998-1516`) without grouping: from `item_index`, measure existing containers
/// and generate missing ones while the strategy says the window still needs filling, placing
/// each against the previous one; then recycle the leftovers past the stop point.
fn generate(
    panel: &Strong<DependencyObject>,
    mut iterator: CollectionIterator,
    mut reference: LayoutReference,
    go_forward: bool,
) {
    let total = total_item_count(panel);
    let valid = with_state(panel, |state| state.window_state.valid_window_calculation).unwrap_or(false);
    if total == 0 || !valid {
        return;
    }
    // Tracking starts during this pass (a size change) or before it: the window to fill is
    // where the viewport is going (`EndTrackingFirstVisibleElement`).
    let were_tracking_before = with_state(panel, |state| state.viewport_behavior.is_tracking).unwrap_or(false);
    let mut window_to_fill = viewport_management::window_to_fill(panel);
    let reference_direction = if go_forward {
        ReferenceIdentity::BeforeMe
    } else {
        ReferenceIdentity::AfterMe
    };
    // Not grouping: no header reference.
    reference.header_bounds = RectF::default();

    let mut continue_generating = true;
    let mut in_collection = true;
    while continue_generating && in_collection {
        let item_index = iterator.current().item_index;
        let current = with_state(panel, |state| state.container_manager.get_container_at_item_index(item_index))
            .flatten();
        // `ShouldElementBeVisible` is always true for items.
        continue_generating = current.is_some()
            || with_state(panel, |state| {
                state
                    .strategy
                    .should_continue_filling_up_space(item_index, reference, window_to_fill)
            })
            .unwrap_or(false);

        if continue_generating {
            let measure_size = with_state(panel, |state| {
                state.strategy.get_element_measure_size(item_index, window_to_fill)
            })
            .unwrap_or_default();
            let old_bounds = current.as_ref().map(|container| get_bounds_from_element(panel, container));
            let container = match current {
                Some(container) => container,
                None => {
                    // Hopefully the recycle queue gets a candidate; if not, a new container.
                    // Candidates are at the front of the generation direction.
                    ensure_recycle_container_candidate(panel, item_index, go_forward);
                    let still_filling_sentinels = with_state(panel, |state| {
                        let cm = &state.container_manager;
                        cm.is_valid_element_index_within_bounds(
                            ElementType::ItemContainer,
                            cm.get_valid_container_index_from_item_index(item_index),
                        )
                    })
                    .unwrap_or(false);
                    if still_filling_sentinels {
                        // Recycle future elements from the end we are generating to.
                        ensure_recycle_container_candidate(panel, item_index, !go_forward);
                    }
                    let Some(container) = iicg2::generate_container_at_index(panel, item_index) else {
                        break;
                    };
                    container_mapper::place_in_valid_elements(
                        panel,
                        ElementType::ItemContainer,
                        item_index,
                        Some(&container),
                    );
                    iicg2::prepare_container_via_items_host(panel, item_index, &container);
                    container
                }
            };
            UIElement::measure(&container, measure_size);
            let desired = UIElement::desired_size(&container);
            let bounds = with_state(panel, |state| {
                state
                    .strategy
                    .get_element_bounds(item_index, desired, reference, window_to_fill)
            })
            .unwrap_or_default();
            // Elements changing size start tracking the first visible element.
            if let Some(old_bounds) = old_bounds
                && (!are_close(bounds.width, old_bounds.width) || !are_close(bounds.height, old_bounds.height))
            {
                viewport_management::begin_tracking_on_measure_change(panel, item_index);
            }
            // Tracking started for this very element: its new bounds move the window to fill.
            let tracks_this = with_state(panel, |state| {
                let behavior = &mut state.viewport_behavior;
                let tracks_this = behavior.is_tracking && !were_tracking_before && behavior.index == item_index;
                if tracks_this {
                    behavior.element_bounds = bounds;
                }
                tracks_this
            })
            .unwrap_or(false);
            if tracks_this {
                window_to_fill = viewport_management::get_realization_window_after_viewport_shift(panel);
            }
            set_bounds_for_element(panel, &container, bounds);
            reference = LayoutReference {
                reference_is_header: false,
                relative_location: reference_direction,
                reference_bounds: bounds,
                header_bounds: reference.header_bounds,
            };

            // Move to the next one and attempt to continue.
            in_collection = if go_forward {
                iterator.move_next()
            } else {
                iterator.move_previous()
            };
        }
    }

    // Clean out the leftovers past where we stopped.
    if in_collection {
        remove_measure_left_overs(panel, iterator.current().item_index, go_forward);
    }
    with_state(panel, |state| state.container_manager.trim_edge_sentinels());
}

/// `ValidContainersBeforeFallback` (`:36`): how far `EnsureRecycleContainerCandidate` looks.
const VALID_CONTAINERS_BEFORE_FALLBACK: i32 = 30;

/// `EnsureRecycleContainerCandidate` (`:1557-1866`) without grouping and without a recycling
/// context: when the recycle queue is empty, recycle the valid containers at the `from_front`
/// end that lie outside the realization window, up to the first recyclable one, so the next
/// generation reuses it. Pinned containers, and containers the host refuses to recycle (which
/// get pinned), are skipped but leave the valid range. The focused container is skipped too:
/// it moves to the focused slot (out of the valid range, not recycled) only when a container
/// past it is recycled.
pub(crate) fn ensure_recycle_container_candidate(panel: &Strong<DependencyObject>, index: i32, from_front: bool) {
    let last_valid_container_index =
        with_state(panel, |state| state.container_manager.get_valid_container_count() - 1).unwrap_or(-1);
    if iicg2::find_recycling_candidate(panel, index) || last_valid_container_index < 0 {
        return;
    }
    let host = items_host(panel);

    // Valid indices are walked from 0 up or from the last one down; positions always count up.
    let index_first_recycle_candidate = if from_front { 0 } else { last_valid_container_index };
    let increment = if from_front { 1 } else { -1 };
    let mut index_recycle_candidate = index_first_recycle_candidate;
    let mut focused: Option<(i32, Strong<DependencyObject>)> = None;
    let mut current_position = 0;
    let mut found_position = None;
    let mut disjoint = true;
    let window = viewport_management::window_to_fill(panel);
    while disjoint && found_position.is_none() && current_position < VALID_CONTAINERS_BEFORE_FALLBACK {
        let Some(candidate) = with_state(panel, |state| {
            let cm = &state.container_manager;
            cm.is_valid_element_index_within_bounds(ElementType::ItemContainer, index_recycle_candidate)
                .then(|| cm.get_container_at_valid_index(index_recycle_candidate))
        })
        .flatten() else {
            break;
        };
        // A sentinel (not realized yet) is not disjoint.
        disjoint = candidate
            .as_ref()
            .is_some_and(|candidate| are_disjoint(get_bounds_from_element(panel, candidate), window));
        // Not disjoint: the start of the realization window, no candidate past it.
        let Some(candidate) = candidate.filter(|_| disjoint) else {
            break;
        };
        let has_focus = cache_manager::is_focused_child(panel, &candidate);
        let is_recyclable = host
            .as_ref()
            .is_none_or(|host| ItemsControl::can_recycle_container(host, &candidate));
        let mut is_pinned = with_state(panel, |state| {
            state
                .container_manager
                .get_is_element_pinned(ElementType::ItemContainer, &candidate)
                .is_some()
        })
        .unwrap_or(false);
        if has_focus {
            // Not used; it moves out of the valid range only if the next one is recycled.
            focused = Some((current_position, candidate));
        } else if !is_recyclable && !is_pinned {
            // Pin containers that are not pinned yet but should be.
            with_state(panel, |state| {
                let item_index = state.container_manager.get_item_index_from_valid_index(index_recycle_candidate);
                state
                    .container_manager
                    .register_pinned_element(ElementType::ItemContainer, item_index, &candidate);
            });
            is_pinned = true;
        }
        if is_pinned || has_focus {
            // Not eligible: try the next one.
            current_position += 1;
            index_recycle_candidate += increment;
        } else {
            found_position = Some(current_position);
        }
    }

    let Some(found_position) = found_position else {
        return;
    };
    // Recycle the containers between positions 0 and `found_position` except the focused one.
    // From the front, removing one slides the others down; from the end, the index moves.
    let increment2 = if from_front { 0 } else { -1 };
    let focused_position = focused.as_ref().map(|(position, _)| *position);
    let mut focused_index_in_valid_containers = -1;
    let mut index_recycle_candidate = index_first_recycle_candidate;
    for i in 0..=found_position {
        if Some(i) == focused_position {
            focused_index_in_valid_containers = index_recycle_candidate;
            if from_front {
                // The focused container stays for now: step over it.
                index_recycle_candidate += 1;
            }
            index_recycle_candidate += increment2;
            continue;
        }
        let candidate = with_state(panel, |state| {
            state.container_manager.get_container_at_valid_index(index_recycle_candidate)
        })
        .flatten();
        // Just past the focused container: move it to the focused slot (pinned, out of the
        // valid range).
        if let Some((position, focused_container)) = &focused
            && i == position + 1
        {
            let item_index = with_state(panel, |state| {
                state
                    .container_manager
                    .get_item_index_from_valid_index(focused_index_in_valid_containers)
            })
            .unwrap_or(-1);
            container_mapper::set_focused_container(panel, item_index, Some(focused_container));
            container_mapper::remove_from_valid_elements(
                panel,
                ElementType::ItemContainer,
                focused_index_in_valid_containers,
                false,
                index,
            );
            if from_front {
                index_recycle_candidate -= 1;
            }
        }
        // `TryRecycleContainer` no-ops on a pinned container.
        if let Some(candidate) = &candidate {
            iicg2::recycle_container(panel, candidate);
        }
        container_mapper::remove_from_valid_elements(
            panel,
            ElementType::ItemContainer,
            index_recycle_candidate,
            false,
            index,
        );
        index_recycle_candidate += increment2;
    }
}

/// `GetGenerationAnchorInformation` (`:3432-3534`) without grouping: the first valid container
/// is the reference, `AfterMe`, and the iterator starts at it.
fn get_generation_anchor_information(panel: &DependencyObject) -> Option<(LayoutReference, CollectionIterator)> {
    let (index, element) = with_state(panel, |state| {
        let cm = &state.container_manager;
        if cm.get_valid_container_count() > 0 {
            Some((cm.get_item_index_from_valid_index(0), cm.get_container_at_valid_index(0)?))
        } else {
            None
        }
    })
    .flatten()?;
    Some((
        LayoutReference {
            reference_is_header: false,
            reference_bounds: get_bounds_from_element(panel, &element),
            relative_location: ReferenceIdentity::AfterMe,
            header_bounds: RectF::default(),
        },
        CollectionIterator::new(total_item_count(panel), index),
    ))
}

/// `RectUtil::AreDisjoint`.
pub(crate) fn are_disjoint(rect: RectF, rect2: RectF) -> bool {
    let do_intersect = !(rect.width < 0.0 || rect2.width < 0.0)
        && rect2.x <= rect.x + rect.width
        && rect2.x + rect2.width >= rect.x
        && rect2.y <= rect.y + rect.height
        && rect2.y + rect2.height >= rect.y;
    !do_intersect
}

/// `ArrangeOverride` (`:2008-2295`).
pub(crate) fn mcbp_arrange(element: &DependencyObject, final_rect: RectF) -> SizeF {
    let final_size = SizeF {
        width: final_rect.width,
        height: final_rect.height,
    };
    let Some(panel) = Weak::from_ref(element).upgrade() else {
        return final_size;
    };
    if !is_items_host_registered(&panel) {
        return final_size;
    }

    // No ViewChanging/ViewChanged has come in yet: get a window ourselves.
    window_management::prime_visible_window(&panel, true);
    window_management::set_realization_window_from_visible_window(&panel, false);
    viewport_management::end_tracking_first_visible_element(&panel);

    // Avoid ambiguity due to edge overlay between elements; ignore the non-virtualizing axis.
    let orientation = direction(&panel);
    let mut adjusted_visible_window =
        with_state(&panel, |state| state.window_state.get_visible_window()).unwrap_or_default();
    *rect_point_v(orientation, &mut adjusted_visible_window) += EDGE_OVERLAY_DISAMBIGUATION_DELTA;
    *rect_size_v(orientation, &mut adjusted_visible_window) -= EDGE_OVERLAY_DISAMBIGUATION_DELTA * 2.0;
    if get_rect_size_v(orientation, adjusted_visible_window) < 0.0 {
        *rect_size_v(orientation, &mut adjusted_visible_window) = 0.0;
    }
    *rect_point_nv(orientation, &mut adjusted_visible_window) = 0.0;

    arrange_elements(&panel, final_size, adjusted_visible_window);
    arrange_headers(&panel, final_size);

    // The garbage section.
    if let Some(children) = Panel::children(&panel) {
        let start = with_state(&panel, |state| state.container_manager.start_of_garbage_section()).unwrap_or(0);
        let count = UIElementCollection::size(&children);
        for garbage_index in start.max(0) as u32..count {
            let Ok(Value::Object(element)) = UIElementCollection::get_at(&children, garbage_index) else {
                continue;
            };
            let bounds = get_bounds_from_element(&panel, &element);
            let arranged = with_state(&panel, |state| {
                state
                    .strategy
                    .get_element_arrange_bounds(-1, bounds, adjusted_visible_window, final_size)
            })
            .unwrap_or(bounds);
            UIElement::arrange(&element, arranged);
        }
    }

    update_snap_points(&panel);

    // The window command has run by now.
    let coerced = with_state(&panel, |state| {
        state.window_state.command = None;
        state.window_state.get_coerced_visible_window()
    })
    .flatten();
    // A coerced window goes to the ScrollViewer; when it lands where we asked, its
    // EffectiveViewportChanged does not invalidate measure. Clear it once done; a ScrollViewer
    // whose extent lags this pass's measure is asked again once, after the next dispatcher
    // turn's layout.
    if let Some(coerced) = coerced {
        let done = window_management::set_scroll_viewer_offsets_to(&panel, coerced);
        let retry = !done && with_state(&panel, |state| !state.window_state.coerced_window_retried).unwrap_or(false);
        if retry {
            window_management::retry_coerced_window_after_layout(&panel);
        } else {
            with_state(&panel, |state| {
                state.window_state.clear_coerced_window();
                state.window_state.coerced_window_retried = false;
            });
        }
    }

    // `UpdateStickyHeaders` after the containers are arranged (StickyHeaders.cpp:128).
    super::modern_collection_base_panel_sticky_headers::update_sticky_headers_from_window(&panel);

    // Our desired size is the estimated extent; stretch takes more when given.
    let desired = UIElement::desired_size(&panel);
    SizeF {
        width: desired.width.max(final_size.width),
        height: desired.height.max(final_size.height),
    }
}

/// `ArrangeElements` (`:2305-2507`) for item containers: arrange each valid container at its
/// strategy bounds and publish the cache/visible indices.
fn arrange_elements(panel: &Strong<DependencyObject>, final_size: SizeF, adjusted_visible_window: RectF) {
    let orientation = direction(panel);
    let elements: Vec<(i32, Strong<DependencyObject>, RectF)> = with_state(panel, |state| {
        let cm = &state.container_manager;
        (0..cm.get_valid_container_count())
            .filter_map(|valid_index| {
                let element = cm.get_container_at_valid_index(valid_index)?;
                let data_index = cm.get_item_index_from_valid_index(valid_index);
                let bounds = state
                    .virtualization_information
                    .get(&element_key(&element))
                    .map(|info| info.bounds)
                    .unwrap_or_default();
                let arranged =
                    state
                        .strategy
                        .get_element_arrange_bounds(data_index, bounds, adjusted_visible_window, final_size);
                Some((data_index, element, arranged))
            })
            .collect()
    })
    .unwrap_or_default();

    let (mut first_cache, mut first_visible, mut last_visible, mut last_cache) = (-1, -1, -1, -1);
    // The arranged rects of containers with a snap point (`m_arrangeRects`, `:2335-2468`).
    let snap_rects: Vec<RectF> = with_state(panel, |state| {
        if !state.strategy.has_irregular_snap_points() {
            return Vec::new();
        }
        elements
            .iter()
            .filter(|(data_index, _, _)| state.strategy.has_snap_point_on_element(*data_index))
            .map(|(_, _, arranged)| *arranged)
            .collect()
    })
    .unwrap_or_default();
    with_state(panel, |state| state.arrange_rects = snap_rects);
    for (data_index, element, arranged) in elements {
        let mut inside_visible_window = !are_disjoint(arranged, adjusted_visible_window);
        // A first arrange sees a window without dimensions: assume inside.
        if get_rect_size_v(orientation, adjusted_visible_window) < 5.0 {
            inside_visible_window = true;
        }
        if first_cache == -1 {
            first_cache = data_index;
        }
        if first_visible == -1 && inside_visible_window {
            first_visible = data_index;
        }
        if last_visible < data_index && inside_visible_window {
            last_visible = data_index;
        }
        if last_cache < data_index {
            last_cache = data_index;
        }
        UIElement::arrange(&element, arranged);
    }
    set_index_properties(panel, [first_cache, first_visible, last_visible, last_cache]);
}
