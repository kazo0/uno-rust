//! `ViewManager`: the `ItemsRepeater`'s element realisation, pinning, clearing and
//! collection-change bookkeeping (LAYT-04, D-07).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ViewManager.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ViewManager.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ViewManagerTests.mux.cs
//!
//! Every element the repeater holds has a [`VirtualizationInfo`] kept beside it in
//! [`ViewManagerState::records`], in children order (WinUI attaches it to the element and walks
//! `Children()`). What is ported from `ViewManager.cpp`:
//!
//! - `GetElement(index, forceCreate, suppressAutoRecycle)` (:22-96): an element already held by
//!   the layout (unless `forceCreate`), else the unique-id reset pool, else the pinned pool,
//!   else the element factory, then the `AutoRecycleCandidate` / `KeepAlive` flags.
//! - The unique-id reset (`ClearElementToUniqueIdResetPool`, :884-893,
//!   `GetElementFromUniqueIdResetPool`, :644-672, `OnOwnerArranged`, :572-592,
//!   `OnLayoutChanging`, :563-570): when the source has a key-index mapping, a Reset (or a layout
//!   change) sends the realised elements to a [`UniqueIdElementPool`]; the next pass takes them
//!   back by `KeyFromIndex`, and whatever is left is cleared after arrange.
//! - `ClearElement(element, isClearedDueToCollectionChange)` (:98-136) with
//!   `ClearElementToPinnedPool` (:914-943) and `ClearElementToElementFactory` (:148-206), which
//!   raises `ElementClearing` before the element leaves the layout, clears a `DataContext` the
//!   view manager set, and recycles the element into `ItemTemplateShim()` (it stays a child,
//!   owned by the element factory) or, with no template, removes it from the children; and the
//!   first/last realised
//!   index tracking (`GetElementIfAlreadyHeldByLayout`, :600-642,
//!   `InvalidateRealizedIndicesHeldByLayout`, :1025-1029).
//! - `GetElementFromElementFactory` (:715-880): with no `ItemTemplate` a `UIElement` item is its
//!   own element; anything else goes through `ItemTemplateShim()`, which defaults to a
//!   `DataTemplate` of `<TextBlock Text="{Binding}"/>` set as the repeater's `ItemTemplate`
//!   (:748-756). An element that is not the item gets the item (or the item's own
//!   `DataContext` when the item is a `FrameworkElement` that has one) as its `DataContext`,
//!   remembered as `MustClearDataContext` (:787-831). The element gets its unique id from
//!   `KeyFromIndex` when the source has a key-index mapping, joins the children before
//!   `ElementPrepared` is raised (:851-858), and updates the realised range.
//! - `OnItemsSourceChanged` (:389-552): Add / Replace / Remove / Reset keep realised indices
//!   right and raise `ElementIndexChanged` through `UpdateElementIndex` (:1015-1023); a Remove or
//!   Reset clears the affected auto-recycle candidates.
//! - `PrunePinnedElements` (:319-354), `UpdatePin` (:356-387, walking every ancestor
//!   repeater), `GetElementIndex` (:308-317) and `GetElementFromPinnedElements` (:674-713).
//!
//! `GetElementFromElementFactory`'s x:Bind / `x:Phase` branch (`GetDataTemplateComponent`,
//! :791-802) has no counterpart: the core has no compiled bindings, so every templated element
//! takes the `DataContext` branch. A factory error (WinUI throws during measure) realises
//! nothing for that index.
//!
//! `ClearElement` tries the unique-id reset pool, then the transition animator
//! (`ClearElementToAnimator`, 07-39: the element stays realised under the animator until its
//! Remove transition completes), then the pinned pool, then the element factory.
//!
//! - Focus pinning (`UpdateFocusedElement`, :945-998; `OnFocusChanged`/`EnsureEventSubscriptions`,
//!   :1000-1013): the repeater's `GotFocus`/`LostFocus` (subscribed on the first
//!   `PrunePinnedElements`, :321) pin the realised child holding keyboard focus, in every
//!   ancestor repeater, and unpin the previous one. When the focused element is cleared to the
//!   element factory or the animator, `MoveFocusFromClearedIndex` (:208-237) focuses the
//!   `FindFocusCandidate` (:239-306) result: the nearest realised element at or after the
//!   cleared index, else the one before it, and pins it.
//!
//! Deferred: phasing (`m_phaser`, 07-30).
//!
//! No class-data borrow is held across the children-collection mutations, the item reads or
//! the element events (ADR 0003): every state access is a short `with_repeater_data` call and
//! the loops walk a snapshot of the records.

use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_LOSTFOCUS, PROP_FRAMEWORKELEMENT_DATACONTEXT,
    PROP_TEXTBLOCK_TEXT, TYPE_ITEMSREPEATER,
};
use uno_props::events::RoutedEventArgs;
use uno_props::{DependencyObject, Value};

use crate::control::is_control;
use crate::data_template::DataTemplate;
use crate::event_manager::add_handler_record;
use crate::focus_events::FocusState;
use crate::focus_manager::FocusManager;
use crate::routed_event::EventIndex;
use crate::framework_template::{TemplateContext, TemplateFactory};
use crate::repeater::items_repeater::{
    self, ItemsRepeater, clear_element_impl, item_template_shim, on_element_clearing,
    on_element_index_changed, on_element_prepared, with_repeater_data,
};
use crate::repeater::items_source_view::{
    ItemsSourceView, NotifyCollectionChangedAction, NotifyCollectionChangedArgs,
};
use crate::repeater::transition_manager;
use crate::repeater::unique_id_element_pool::UniqueIdElementPool;
use crate::repeater::virtualization_info::{ElementOwner, VirtualizationInfo};
use crate::text_block::TextBlock;
use crate::ui_element::{UIElement, is_framework_element, is_ui_element};
use crate::ui_element_collection::UIElementCollection;

/// `FirstRealizedElementIndexDefault` (ViewManager.h).
const FIRST_REALIZED_ELEMENT_INDEX_DEFAULT: i32 = i32::MAX;
/// `LastRealizedElementIndexDefault` (ViewManager.h).
const LAST_REALIZED_ELEMENT_INDEX_DEFAULT: i32 = i32::MIN;

/// One child of the repeater and its [`VirtualizationInfo`].
pub(crate) struct ElementRecord {
    pub(crate) element: Strong<DependencyObject>,
    pub(crate) info: VirtualizationInfo,
}

/// The `ViewManager` state carried in the repeater's class data.
pub(crate) struct ViewManagerState {
    /// Every child with its info, in children order.
    pub(crate) records: Vec<ElementRecord>,
    /// `m_pinnedPool`: pinned elements the layout cleared, in the order they were cleared.
    pinned_pool: Vec<Strong<DependencyObject>>,
    /// `m_resetPool`.
    reset_pool: UniqueIdElementPool,
    /// `m_isDataSourceStableResetPending`.
    is_data_source_stable_reset_pending: bool,
    first_realized_element_index_held_by_layout: i32,
    last_realized_element_index_held_by_layout: i32,
    /// `m_recycleWithoutOwner` (Uno `ViewManager.RecycleWithoutOwner`): a non-virtualizing
    /// layout reset recycles its elements without passing the repeater as `Parent`.
    pub(crate) recycle_without_owner: bool,
    /// `m_lastFocusedElement`: the realised child holding focus, pinned while it does.
    last_focused_element: Option<Strong<DependencyObject>>,
    /// `m_gotFocus`/`m_lostFocus` are subscribed (`EnsureEventSubscriptions`).
    focus_subscribed: bool,
}

impl Default for ViewManagerState {
    fn default() -> Self {
        ViewManagerState {
            records: Vec::new(),
            pinned_pool: Vec::new(),
            reset_pool: UniqueIdElementPool::default(),
            is_data_source_stable_reset_pending: false,
            first_realized_element_index_held_by_layout: FIRST_REALIZED_ELEMENT_INDEX_DEFAULT,
            last_realized_element_index_held_by_layout: LAST_REALIZED_ELEMENT_INDEX_DEFAULT,
            recycle_without_owner: false,
            last_focused_element: None,
            focus_subscribed: false,
        }
    }
}

impl ViewManagerState {
    fn info_mut(&mut self, element: &DependencyObject) -> Option<&mut VirtualizationInfo> {
        self.records
            .iter_mut()
            .find(|record| std::ptr::eq(&*record.element, element))
            .map(|record| &mut record.info)
    }

    fn info(&self, element: &DependencyObject) -> Option<&VirtualizationInfo> {
        self.records
            .iter()
            .find(|record| std::ptr::eq(&*record.element, element))
            .map(|record| &record.info)
    }

    fn include_realized_index(&mut self, index: i32) {
        self.first_realized_element_index_held_by_layout =
            self.first_realized_element_index_held_by_layout.min(index);
        self.last_realized_element_index_held_by_layout =
            self.last_realized_element_index_held_by_layout.max(index);
    }

    /// `InvalidateRealizedIndicesHeldByLayout` (ViewManager.cpp:1025-1029).
    fn invalidate_realized_indices_held_by_layout(&mut self) {
        self.first_realized_element_index_held_by_layout = FIRST_REALIZED_ELEMENT_INDEX_DEFAULT;
        self.last_realized_element_index_held_by_layout = LAST_REALIZED_ELEMENT_INDEX_DEFAULT;
    }
}

/// A clone of `element`'s info in `repeater` (`ItemsRepeater::TryGetVirtualizationInfo`).
pub(crate) fn try_get_virtualization_info(
    repeater: &DependencyObject,
    element: &DependencyObject,
) -> Option<VirtualizationInfo> {
    with_repeater_data(repeater, |data| data.view.info(element).cloned()).flatten()
}

fn with_info<R>(
    repeater: &DependencyObject,
    element: &DependencyObject,
    f: impl FnOnce(&mut VirtualizationInfo) -> R,
) -> Option<R> {
    with_repeater_data(repeater, |data| data.view.info_mut(element).map(f)).flatten()
}

/// The children with their infos, cloned out so callers can raise events while walking.
fn snapshot(repeater: &DependencyObject) -> Vec<(Strong<DependencyObject>, VirtualizationInfo)> {
    with_repeater_data(repeater, |data| {
        data.view
            .records
            .iter()
            .map(|record| (record.element.clone(), record.info.clone()))
            .collect()
    })
    .unwrap_or_default()
}

fn items_source_view(repeater: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_repeater_data(repeater, |data| data.items_source_view.clone()).flatten()
}

/// `ViewManager::GetElement` (ViewManager.cpp:22-96).
/// Sets `element`'s phasing phase in `repeater`'s view records (`VirtualizationInfo::Phase`).
pub(crate) fn update_phase(repeater: &DependencyObject, element: &DependencyObject, phase: i32) {
    with_repeater_data(repeater, |data| {
        if let Some(info) = data.view.info_mut(element) {
            info.set_phase(phase);
        }
    });
}

pub(crate) fn get_element(
    repeater: &Strong<DependencyObject>,
    index: i32,
    force_create: bool,
    suppress_auto_recycle: bool,
) -> Option<Strong<DependencyObject>> {
    let view = items_source_view(repeater)?;
    if index < 0 || index >= ItemsSourceView::count(&view) {
        return None;
    }
    let mut element = if force_create {
        None
    } else {
        get_element_if_already_held_by_layout(repeater, index)
    };
    if element.is_none() {
        // ViewManager.cpp:26-66. Even ForceCreate must reuse the element made
        // for a pending bring-into-view and take it out of the pinned pool.
        let anchor = with_repeater_data(repeater, |data| {
            data.viewport.make_anchor().filter(|item| {
                data.view.info(item).is_some_and(|info| info.index() == index)
            })
        }).flatten();
        if let Some(anchor) = anchor {
            let pinned = get_element_from_pinned_elements(repeater, index);
            debug_assert!(pinned.is_none_or(|item| item.ptr_eq(&anchor)));
            element = Some(anchor);
        } else {
            element = get_element_from_unique_id_reset_pool(repeater, &view, index)
                .or_else(|| get_element_from_pinned_elements(repeater, index));
        }
    }
    if element.is_none() {
        element = get_element_from_element_factory(repeater, &view, index);
    }
    let element = element?;
    with_info(repeater, &element, |info| {
        if suppress_auto_recycle {
            info.set_auto_recycle_candidate(false);
        } else {
            info.set_auto_recycle_candidate(true);
            info.set_keep_alive(true);
        }
        debug_assert_eq!(info.owner(), ElementOwner::Layout);
    });
    Some(element)
}

/// `GetElementIfAlreadyHeldByLayout` (ViewManager.cpp:600-642): walks the children only when
/// the cached first/last realised indices are unknown or bracket `index`.
fn get_element_if_already_held_by_layout(
    repeater: &DependencyObject,
    index: i32,
) -> Option<Strong<DependencyObject>> {
    with_repeater_data(repeater, |data| {
        let view = &mut data.view;
        let cached_invalid =
            view.first_realized_element_index_held_by_layout == FIRST_REALIZED_ELEMENT_INDEX_DEFAULT;
        let in_range = view.first_realized_element_index_held_by_layout <= index
            && index <= view.last_realized_element_index_held_by_layout;
        if !cached_invalid && !in_range {
            return None;
        }
        let mut found = None;
        let mut first = view.first_realized_element_index_held_by_layout;
        let mut last = view.last_realized_element_index_held_by_layout;
        for record in &view.records {
            if !record.info.is_held_by_layout() {
                continue;
            }
            let child_index = record.info.index();
            first = first.min(child_index);
            last = last.max(child_index);
            if child_index == index {
                found = Some(record.element.clone());
                if !cached_invalid {
                    break;
                }
            }
        }
        view.first_realized_element_index_held_by_layout = first;
        view.last_realized_element_index_held_by_layout = last;
        found
    })
    .flatten()
}

/// `GetElementFromUniqueIdResetPool` (ViewManager.cpp:644-672): during a pending unique-id
/// reset, the element whose unique id is `KeyFromIndex(index)` returns to the layout at
/// `index`, raising `ElementIndexChanged` when its index moved.
fn get_element_from_unique_id_reset_pool(
    repeater: &Strong<DependencyObject>,
    view: &Strong<DependencyObject>,
    index: i32,
) -> Option<Strong<DependencyObject>> {
    let pending = with_repeater_data(repeater, |data| data.view.is_data_source_stable_reset_pending)
        .unwrap_or(false);
    if !pending {
        return None;
    }
    let key = ItemsSourceView::key_from_index(view, index);
    let element = with_repeater_data(repeater, |data| {
        let view = &mut data.view;
        let element = view.reset_pool.remove(&key)?;
        if let Some(info) = view.info_mut(&element) {
            info.move_ownership_to_layout_from_unique_id_reset_pool();
        }
        Some(element)
    })
    .flatten()?;
    update_element_index(repeater, &element, index);
    with_repeater_data(repeater, |data| data.view.include_realized_index(index));
    Some(element)
}

/// `GetElementFromPinnedElements` (ViewManager.cpp:674-713).
fn get_element_from_pinned_elements(
    repeater: &DependencyObject,
    index: i32,
) -> Option<Strong<DependencyObject>> {
    with_repeater_data(repeater, |data| {
        let view = &mut data.view;
        let position = view.pinned_pool.iter().position(|element| {
            view.records
                .iter()
                .any(|record| record.element.ptr_eq(element) && record.info.index() == index)
        })?;
        let element = view.pinned_pool.remove(position);
        if let Some(info) = view.info_mut(&element) {
            info.move_ownership_to_layout_from_pinned_pool();
        }
        view.include_realized_index(index);
        Some(element)
    })
    .flatten()
}

/// The default item template, `<TextBlock Text="{Binding}"/>` (ViewManager.cpp:750).
fn default_item_template_recipe(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let text_block = TextBlock::create();
    let binding = uno_binding::Binding::with_path("");
    uno_binding::set_binding(&text_block, PropertyIndex(PROP_TEXTBLOCK_TEXT), &binding);
    text_block
}

/// The element `ItemTemplateShim()` (or the item itself) provides for `data`
/// (ViewManager.cpp:735-768).
fn element_from_factory(
    repeater: &Strong<DependencyObject>,
    data: &Value,
) -> Option<Strong<DependencyObject>> {
    let mut shim = item_template_shim(repeater);
    if shim.is_none() {
        if let Value::Object(element) = data
            && is_ui_element(element)
        {
            return Some(element.clone());
        }
        // No ItemTemplate was provided: use a default one.
        let template = DataTemplate::create(TemplateFactory::new(default_item_template_recipe));
        let _ = ItemsRepeater::set_item_template(repeater, Some(&template));
        shim = item_template_shim(repeater);
    }
    shim?.get_element(data, repeater).ok().flatten()
}

/// `GetElementFromElementFactory` (ViewManager.cpp:715-880).
fn get_element_from_element_factory(
    repeater: &Strong<DependencyObject>,
    view: &Strong<DependencyObject>,
    index: i32,
) -> Option<Strong<DependencyObject>> {
    let data = ItemsSourceView::get_at(view, index);
    let element = element_from_factory(repeater, &data)?;
    let data_is_element = matches!(&data, Value::Object(object) if object.ptr_eq(&element));

    // `GetDataTemplateComponent` (ViewManager.cpp:797-808): a template root with x:Bind /
    // x:Phase runs phase 0 before DataContext is set and takes no DataContext.
    let component = (!data_is_element)
        .then(|| crate::repeater::phaser::get_data_template_component(&element))
        .flatten();
    // The DataContext the element takes when it is not the item itself (:803-831).
    let data_context = (component.is_none() && !data_is_element && is_framework_element(&element)).then(|| match &data {
        Value::Object(object) if is_framework_element(object) => {
            match object.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)) {
                Value::Null => data.clone(),
                data_context => data_context,
            }
        }
        _ => data.clone(),
    });

    let unique_id = if ItemsSourceView::has_key_index_mapping(view) {
        ItemsSourceView::key_from_index(view, index)
    } else {
        String::new()
    };

    let is_child = element.parent().is_some_and(|parent| parent.ptr_eq(repeater));
    with_repeater_data(repeater, |data| {
        let view = &mut data.view;
        match view.info_mut(&element) {
            Some(info) if info.owner() == ElementOwner::ElementFactory => {
                info.move_ownership_to_layout_from_element_factory(index, &unique_id);
            }
            Some(info) => {
                // The same UIElement item requested again with ForceCreate while the layout
                // still holds it: it stays the layout's element at its current index.
                info.update_index(index);
            }
            None => {
                let mut info = VirtualizationInfo::new();
                info.move_ownership_to_layout_from_element_factory(index, &unique_id);
                view.records.push(ElementRecord {
                    element: element.clone(),
                    info,
                });
            }
        }
    });
    if let Some(component) = &component {
        // Clear out old data and run phase 0.
        component.recycle();
        let next_phase = component.process_bindings(&data, index, 0);
        with_info(repeater, &element, |info| info.set_phase(next_phase));
    }
    with_info(repeater, &element, |info| {
        info.set_must_clear_data_context(data_context.is_some());
    });
    if let Some(data_context) = data_context {
        let _ = element.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), data_context);
    }

    // Join the children before ElementPrepared so handlers can walk up the tree (:851-858).
    if !is_child && let Some(children) = children_of(repeater) {
        let _ = UIElementCollection::append(&children, Value::Object(element.clone()));
    }
    transition_manager::on_element_prepared(repeater, &element);
    on_element_prepared(repeater, &element, index);
    if !data_is_element {
        crate::repeater::phaser::phase_element(repeater, &element);
    }
    with_repeater_data(repeater, |data| data.view.include_realized_index(index));
    Some(element)
}

/// `ViewManager::ClearElement` (ViewManager.cpp:98-136).
pub(crate) fn clear_element(
    repeater: &Strong<DependencyObject>,
    element: &Strong<DependencyObject>,
    is_cleared_due_to_collection_change: bool,
) {
    let Some(index) = with_info(repeater, element, |info| info.index()) else {
        return;
    };
    let cleared = clear_element_to_unique_id_reset_pool(repeater, element)
        || clear_element_to_animator(repeater, element)
        || clear_element_to_pinned_pool(repeater, element, is_cleared_due_to_collection_change);
    if !cleared {
        clear_element_to_element_factory(repeater, element);
    }
    crate::repeater::phaser::stop_phasing(repeater, element);
    with_repeater_data(repeater, |data| {
        let view = &mut data.view;
        let first = view.first_realized_element_index_held_by_layout;
        let last = view.last_realized_element_index_held_by_layout;
        if index == first && index == last {
            view.invalidate_realized_indices_held_by_layout();
        } else if index == first {
            view.first_realized_element_index_held_by_layout += 1;
        } else if index == last {
            view.last_realized_element_index_held_by_layout -= 1;
        }
    });
}

/// `ClearElementToUniqueIdResetPool` (ViewManager.cpp:884-893): during a pending unique-id
/// reset an element held by the layout goes to the reset pool under its unique id. An element
/// already in the pool counts as cleared (WinUI would throw on the duplicate id).
fn clear_element_to_unique_id_reset_pool(
    repeater: &DependencyObject,
    element: &Strong<DependencyObject>,
) -> bool {
    with_repeater_data(repeater, |data| {
        let view = &mut data.view;
        if !view.is_data_source_stable_reset_pending {
            return false;
        }
        let Some(info) = view.info_mut(element) else {
            return false;
        };
        if info.is_in_unique_id_reset_pool() {
            return true;
        }
        if !info.is_held_by_layout() {
            return false;
        }
        let unique_id = info.unique_id().to_owned();
        info.move_ownership_to_unique_id_reset_pool_from_layout();
        let added = view.reset_pool.add(&unique_id, element);
        debug_assert!(added, "unique id {unique_id:?} is not unique");
        true
    })
    .unwrap_or(false)
}

/// `ClearElementToAnimator` (ViewManager.cpp:895-912): the provider animates the element out;
/// ownership moves to the animator until its Remove transition completes.
fn clear_element_to_animator(
    repeater: &DependencyObject,
    element: &Strong<DependencyObject>,
) -> bool {
    let cleared = transition_manager::clear_element(repeater, element);
    if cleared {
        let cleared_index = with_info(repeater, element, |info| {
            let index = info.index();
            info.move_ownership_to_animator();
            index
        });
        if let Some(cleared_index) = cleared_index
            && is_last_focused_element(repeater, element)
        {
            // Focused element is going away: pick a reasonable next focus among the realised
            // elements.
            move_focus_from_cleared_index(repeater, cleared_index);
        }
    }
    cleared
}

/// `ClearElementToPinnedPool` (ViewManager.cpp:914-943): a pinned element cleared by layout
/// moves to the pinned pool; an element already there counts as cleared.
fn clear_element_to_pinned_pool(
    repeater: &DependencyObject,
    element: &Strong<DependencyObject>,
    is_cleared_due_to_collection_change: bool,
) -> bool {
    with_repeater_data(repeater, |data| {
        let view = &mut data.view;
        let Some(info) = view.info_mut(element) else {
            return false;
        };
        let is_in_pinned_pool = info.is_in_pinned_pool();
        let move_to_pinned_pool =
            !is_cleared_due_to_collection_change && info.is_pinned() && !is_in_pinned_pool;
        if move_to_pinned_pool {
            info.move_ownership_to_pinned_pool();
            debug_assert!(!view.pinned_pool.iter().any(|pinned| pinned.ptr_eq(element)));
            view.pinned_pool.push(element.clone());
        }
        is_in_pinned_pool || move_to_pinned_pool
    })
    .unwrap_or(false)
}

/// `ClearElementToElementFactory` (ViewManager.cpp:148-206): raise `ElementClearing`, clear a
/// `DataContext` the view manager set, then recycle the element into `ItemTemplateShim()` (it
/// stays a child, owned by the element factory) or, with no template, remove it from the
/// children.
pub(crate) fn clear_element_to_element_factory(
    repeater: &Strong<DependencyObject>,
    element: &Strong<DependencyObject>,
) {
    on_element_clearing(repeater, element);
    let cleared = with_info(repeater, element, |info| {
        info.move_ownership_to_element_factory();
        // `virtInfo->Index()` after the move (ViewManager.cpp:200): always -1.
        (info.must_clear_data_context(), info.index())
    });
    let Some((must_clear_data_context, cleared_index)) = cleared else {
        return;
    };
    if must_clear_data_context {
        let _ = element.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT), Value::Null);
    }
    let recycle_without_owner = with_repeater_data(repeater, |data| data.view.recycle_without_owner)
        .unwrap_or(false);
    if let Some(shim) = item_template_shim(repeater) {
        let parent = (!recycle_without_owner).then_some(repeater);
        let _ = shim.recycle_element(element, parent);
    } else {
        // No ItemTemplate to recycle to: remove the element from the children collection.
        detach_recycled_element(repeater, element);
    }
    if is_last_focused_element(repeater, element) {
        // Focused element is going away (:198-203). As upstream (WinUI and Uno), the index is
        // read after `MoveOwnershipToElementFactory` reset it to -1, so the candidate search
        // starts from the first realised element (tracking/deviations/08-34-repeater-focus.md).
        move_focus_from_cleared_index(repeater, cleared_index);
    }
}

fn is_last_focused_element(repeater: &DependencyObject, element: &DependencyObject) -> bool {
    with_repeater_data(repeater, |data| {
        data.view.last_focused_element.as_ref().is_some_and(|last| std::ptr::eq(&**last, element))
    })
    .unwrap_or(false)
}

/// `MoveFocusFromClearedIndex` (ViewManager.cpp:208-237).
fn move_focus_from_cleared_index(repeater: &DependencyObject, cleared_index: i32) {
    let Some((candidate, focused_child)) = find_focus_candidate(repeater, cleared_index) else {
        // We could not find a candidate.
        with_repeater_data(repeater, |data| data.view.last_focused_element = None);
        return;
    };
    let last = with_repeater_data(repeater, |data| data.view.last_focused_element.clone()).flatten();
    // If the last focused element has focus, use its focus state, if not use programmatic.
    let focus_state = last
        .filter(|last| is_control(last))
        .map_or(FocusState::Programmatic, |last| UIElement::focus_state(&last));
    let focus_state = if focus_state == FocusState::Unfocused { FocusState::Programmatic } else { focus_state };
    // `FocusNoActivate`: the window is never activated by a focus change here.
    UIElement::focus(&candidate, focus_state);
    with_repeater_data(repeater, |data| data.view.last_focused_element = Some(focused_child.clone()));
    // Add pin to hold the focused element.
    update_pin(&focused_child, true);
}

/// `FindFocusCandidate` (ViewManager.cpp:239-306): the realised element nearest after (or at,
/// when the focused one was deleted) the cleared index, else the nearest before it; the
/// container itself when it is a `Control`, else its first focusable descendant. Returns the
/// control to focus and the child that holds it.
fn find_focus_candidate(
    repeater: &DependencyObject,
    cleared_index: i32,
) -> Option<(Strong<DependencyObject>, Strong<DependencyObject>)> {
    let mut previous: Option<(i32, Strong<DependencyObject>)> = None;
    let mut next: Option<(i32, Strong<DependencyObject>)> = None;
    for (child, info) in snapshot(repeater) {
        if !info.is_held_by_layout() {
            continue;
        }
        let index = info.index();
        if index < cleared_index {
            if previous.as_ref().is_none_or(|(best, _)| index > *best) {
                previous = Some((index, child));
            }
        } else if next.as_ref().is_none_or(|(best, _)| index < *best) {
            // `>=`: when the focused element was deleted, the next one now has its index.
            next = Some((index, child));
        }
    }
    if let Some((_, next)) = next {
        let candidate = if is_control(&next) {
            Some(next.clone())
        } else {
            FocusManager::find_first_focusable_element(&next).filter(|first| is_control(first))
        };
        if let Some(candidate) = candidate {
            return Some((candidate, next));
        }
    }
    // Upstream's descendant fallback for the previous element tests `!previousElement`, which is
    // never true there, so only a `Control` container qualifies.
    let (_, previous) = previous?;
    is_control(&previous).then(|| (previous.clone(), previous))
}

/// `UpdateFocusedElement` (ViewManager.cpp:945-998): pins the realised direct child that holds
/// (or contains) the focused element and unpins the previous one, so the focused element is
/// never recycled.
fn update_focused_element(repeater: &Strong<DependencyObject>) {
    let mut focused_element = None;
    let mut child = crate::content_root::xaml_root_for(repeater)
        .and_then(|root| FocusManager::get_focused_element(&root));
    // Find out if the focused element belongs to one of our direct children.
    while let Some(current) = child {
        let Some(parent) = crate::VisualTreeHelper::get_parent(&current) else { break };
        if is_assignable_from(TypeIndex(TYPE_ITEMSREPEATER), parent.type_index()) {
            if parent.ptr_eq(repeater)
                && try_get_virtualization_info(repeater, &current).is_some_and(|info| info.is_realized())
            {
                focused_element = Some(current);
            }
            break;
        }
        child = Some(parent);
    }
    let last = with_repeater_data(repeater, |data| data.view.last_focused_element.clone()).flatten();
    let changed = match (&last, &focused_element) {
        (Some(last), Some(focused)) => !last.ptr_eq(focused),
        (None, None) => false,
        _ => true,
    };
    if changed {
        if let Some(last) = &last {
            update_pin(last, false);
        }
        if let Some(focused) = &focused_element {
            update_pin(focused, true);
        }
        with_repeater_data(repeater, |data| data.view.last_focused_element = focused_element);
    }
}

/// `OnFocusChanged` (ViewManager.cpp:1000-1003): the repeater's `GotFocus`/`LostFocus`.
extern "C" fn on_focus_changed(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    if let Some(repeater) = items_repeater::repeater_for(ctx) {
        update_focused_element(&repeater);
    }
}

/// `EnsureEventSubscriptions` (ViewManager.cpp:1005-1013).
fn ensure_event_subscriptions(repeater: &Strong<DependencyObject>) {
    let link = with_repeater_data(repeater, |data| {
        (!std::mem::replace(&mut data.view.focus_subscribed, true)).then_some(data.link)
    })
    .flatten();
    let Some(link) = link else { return };
    for event in [EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_LOSTFOCUS] {
        add_handler_record(
            repeater,
            EventIndex(event),
            on_focus_changed,
            items_repeater::link_ctx(link),
            None,
            false,
        );
    }
}

/// Drops `element`'s record and removes it from the repeater's children: the no-template
/// clear, and a `RecyclePool` handing an element this repeater recycled to another owner
/// (RecyclePool.cpp:100-114). Returns whether `element` was one of the repeater's elements.
pub(crate) fn detach_recycled_element(
    repeater: &DependencyObject,
    element: &Strong<DependencyObject>,
) -> bool {
    let record = with_repeater_data(repeater, |data| {
        let position = data
            .view
            .records
            .iter()
            .position(|record| record.element.ptr_eq(element))?;
        Some(data.view.records.remove(position))
    })
    .flatten();
    let is_child = element
        .parent()
        .is_some_and(|parent| std::ptr::eq(&*parent, repeater));
    if is_child && let Some(children) = children_of(repeater) {
        let _ = UIElementCollection::remove(&children, &Value::Object(element.clone()));
    }
    drop(record);
    is_child
}

/// `PrunePinnedElements` (ViewManager.cpp:319-354): pinned-pool elements that lost their last
/// pin go back to the element factory.
pub(crate) fn prune_pinned_elements(repeater: &Strong<DependencyObject>) {
    ensure_event_subscriptions(repeater);
    let unpinned = with_repeater_data(repeater, |data| {
        let view = &mut data.view;
        let mut unpinned = Vec::new();
        let records = &view.records;
        view.pinned_pool.retain(|element| {
            let pinned = records
                .iter()
                .find(|record| record.element.ptr_eq(element))
                .is_some_and(|record| record.info.is_pinned());
            if !pinned {
                unpinned.push(element.clone());
            }
            pinned
        });
        unpinned
    })
    .unwrap_or_default();
    for element in unpinned {
        clear_element_to_element_factory(repeater, &element);
    }
}

/// `UpdatePin` (ViewManager.cpp:356-387): adds or removes a pin on `element` in every ancestor
/// repeater; the last pin removed invalidates that repeater's measure so the next pass can
/// clear the element.
pub(crate) fn update_pin(element: &DependencyObject, add_pin: bool) {
    let mut child = uno_base::Weak::from_ref(element).upgrade();
    let mut parent = child.as_ref().and_then(|child| child.parent());
    while let (Some(current_child), Some(current_parent)) = (child.clone(), parent.clone()) {
        if is_assignable_from(TypeIndex(TYPE_ITEMSREPEATER), current_parent.type_index()) {
            let invalidate = with_info(&current_parent, &current_child, |info| {
                if !info.is_realized() {
                    return false;
                }
                if add_pin {
                    info.add_pin();
                    false
                } else if info.is_pinned() {
                    info.remove_pin() == 0
                } else {
                    false
                }
            })
            .unwrap_or(false);
            if invalidate {
                UIElement::invalidate_measure(&current_parent);
            }
        }
        parent = current_parent.parent();
        child = Some(current_parent);
    }
}

/// `GetElementIndex(virtInfo)` (ViewManager.cpp:308-317) behind `GetElementIndexImpl`'s parent
/// check (ItemsRepeater.cpp:283-293).
pub(crate) fn get_element_index(repeater: &Strong<DependencyObject>, element: &DependencyObject) -> i32 {
    if !element.parent().is_some_and(|parent| parent.ptr_eq(repeater)) {
        return -1;
    }
    with_repeater_data(repeater, |data| {
        data.view.info(element).map_or(-1, |info| {
            if info.is_realized() || info.is_in_unique_id_reset_pool() {
                info.index()
            } else {
                -1
            }
        })
    })
    .unwrap_or(-1)
}

/// `GetElementFromIndexImpl(index)` (ItemsRepeater.cpp:295-311): the realised element (held by
/// the layout or in the pinned pool) for `index`.
pub(crate) fn try_get_element(
    repeater: &Strong<DependencyObject>,
    index: i32,
) -> Option<Strong<DependencyObject>> {
    with_repeater_data(repeater, |data| {
        data.view
            .records
            .iter()
            .find(|record| record.info.is_realized() && record.info.index() == index)
            .map(|record| record.element.clone())
    })
    .flatten()
}

/// `ItemsRepeater::MeasureOverride`'s auto-clear sweep (ItemsRepeater.cpp:132-148): elements
/// held by the layout as auto-recycle candidates that the layout did not keep alive this pass.
pub(crate) fn auto_recycle_unkept(repeater: &Strong<DependencyObject>) {
    for (element, info) in snapshot(repeater) {
        if info.owner() == ElementOwner::Layout && info.auto_recycle_candidate() && !info.keep_alive()
        {
            clear_element_impl(repeater, &element);
        }
    }
}

/// `ViewManager::OnLayoutChanging` (ViewManager.cpp:563-570): a layout change on a keyed source
/// starts a unique-id reset so the realised elements survive into the new layout.
pub(crate) fn on_layout_changing(repeater: &DependencyObject) {
    let keyed = items_source_view(repeater).is_some_and(|view| ItemsSourceView::has_key_index_mapping(&view));
    if keyed {
        with_repeater_data(repeater, |data| data.view.is_data_source_stable_reset_pending = true);
    }
}

/// `ViewManager::OnOwnerArranged` (ViewManager.cpp:572-592): ends a pending unique-id reset by
/// clearing every element the layout did not take back, which empties the pool (T-07-41).
pub(crate) fn on_owner_arranged_reset_pool(repeater: &Strong<DependencyObject>) {
    let leftovers = with_repeater_data(repeater, |data| {
        let view = &mut data.view;
        if !view.is_data_source_stable_reset_pending {
            return None;
        }
        view.is_data_source_stable_reset_pending = false;
        Some(view.reset_pool.drain())
    })
    .flatten();
    let Some(leftovers) = leftovers else {
        return;
    };
    for element in leftovers {
        clear_element(repeater, &element, true);
    }
    with_repeater_data(repeater, |data| {
        debug_assert!(data.view.reset_pool.is_empty());
        data.view.invalidate_realized_indices_held_by_layout();
    });
}

/// `ItemsRepeater::ArrangeOverride`'s per-child pass (ItemsRepeater.cpp:189-220): every child
/// stops being kept alive; factory-owned and pinned-pool elements are arranged off-screen at
/// size 0 so XY focus skips them; the others record their layout slot as arrange bounds.
pub(crate) fn on_owner_arranged(repeater: &Strong<DependencyObject>) {
    for (element, info) in snapshot(repeater) {
        with_info(repeater, &element, |info| info.set_keep_alive(false));
        if matches!(info.owner(), ElementOwner::ElementFactory | ElementOwner::PinnedPool) {
            let desired = UIElement::desired_size(&element);
            let rect = uno_types::RectF {
                x: items_repeater::CLEARED_ELEMENTS_ARRANGE_POSITION.x - desired.width,
                y: items_repeater::CLEARED_ELEMENTS_ARRANGE_POSITION.y - desired.height,
                width: 0.0,
                height: 0.0,
            };
            UIElement::arrange(&element, rect);
        } else if let Some(bounds) = UIElement::layout_slot(&element) {
            // A bounds change queues a Move transition (`ItemsRepeater.cpp:210-219`).
            let old_bounds = info.arrange_bounds();
            if old_bounds != crate::repeater::virtualization_info::INVALID_RECT
                && bounds != old_bounds
            {
                transition_manager::on_element_bounds_changed(
                    repeater,
                    &element,
                    old_bounds,
                    bounds,
                );
            }
            with_info(repeater, &element, |info| info.set_arrange_bounds(bounds));
        }
    }
}

/// Every child of the repeater (`Children()`), for the viewport manager's anchor-candidate walks
/// (ViewportManagerWithPlatformFeatures.cpp:611-621, :1017-1028).
pub(crate) fn all_children(repeater: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    snapshot(repeater).into_iter().map(|(element, _)| element).collect()
}

/// The realised children, for the non-virtualizing data-source change (ItemsRepeater.cpp:
/// 572-583) and a layout change (:705-714).
pub(crate) fn realized_elements(repeater: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    snapshot(repeater)
        .into_iter()
        .filter(|(_, info)| info.is_realized())
        .map(|(element, _)| element)
        .collect()
}

/// `Children().Clear()` after a non-virtualizing data-source change (ItemsRepeater.cpp:585).
pub(crate) fn clear_children(repeater: &DependencyObject) {
    let records = with_repeater_data(repeater, |data| {
        data.view.pinned_pool.clear();
        drop(data.view.reset_pool.drain());
        data.view.invalidate_realized_indices_held_by_layout();
        std::mem::take(&mut data.view.records)
    })
    .unwrap_or_default();
    if let Some(children) = children_of(repeater) {
        let _ = UIElementCollection::clear(&children);
    }
    drop(records);
}

/// `UpdateElementIndex` (ViewManager.cpp:1015-1023).
fn update_element_index(repeater: &Strong<DependencyObject>, element: &Strong<DependencyObject>, index: i32) {
    let old_index = with_info(repeater, element, |info| {
        let old_index = info.index();
        if old_index != index {
            info.update_index(index);
        }
        old_index
    });
    if let Some(old_index) = old_index
        && old_index != index
    {
        on_element_index_changed(repeater, element, old_index, index);
    }
}

/// `EnsureFirstLastRealizedIndices` (ViewManager.cpp:554-561).
fn ensure_first_last_realized_indices(repeater: &DependencyObject) {
    let invalid = with_repeater_data(repeater, |data| {
        data.view.first_realized_element_index_held_by_layout == FIRST_REALIZED_ELEMENT_INDEX_DEFAULT
    })
    .unwrap_or(false);
    if invalid {
        let _ = get_element_if_already_held_by_layout(repeater, 0);
    }
}

/// `ViewManager::OnItemsSourceChanged` (ViewManager.cpp:389-552). Removed items keep their old
/// (now invalid) index. WinUI's `E_FAIL` on a malformed Replace is an ignored change here.
pub(crate) fn on_items_source_changed(
    repeater: &Strong<DependencyObject>,
    args: &NotifyCollectionChangedArgs,
) {
    match args.action {
        NotifyCollectionChangedAction::Add => {
            let new_index = args.new_starting_index;
            let new_count = args.new_items_count;
            ensure_first_last_realized_indices(repeater);
            let affects_layout_range = with_repeater_data(repeater, |data| {
                let view = &mut data.view;
                if new_index <= view.last_realized_element_index_held_by_layout {
                    view.last_realized_element_index_held_by_layout += new_count;
                    true
                } else {
                    false
                }
            })
            .unwrap_or(false);
            let candidates = if affects_layout_range {
                snapshot(repeater)
            } else {
                // Indices held by layout are unaffected; the pinned pool may still need updates.
                snapshot(repeater)
                    .into_iter()
                    .filter(|(_, info)| info.is_in_pinned_pool())
                    .collect()
            };
            for (element, info) in candidates {
                let data_index = info.index();
                if info.is_realized() && data_index >= new_index {
                    update_element_index(repeater, &element, data_index + new_count);
                }
            }
        }
        NotifyCollectionChangedAction::Replace => {
            let old_start_index = args.old_starting_index;
            let old_count = args.old_items_count;
            let new_count = args.new_items_count;
            if old_start_index != args.new_starting_index || old_count == 0 || new_count == 0 {
                return;
            }
            let count_change = new_count - old_count;
            if count_change != 0 {
                for (element, info) in snapshot(repeater) {
                    let data_index = info.index();
                    if info.is_realized() && data_index >= old_start_index + old_count {
                        update_element_index(repeater, &element, data_index + count_change);
                    }
                }
                ensure_first_last_realized_indices(repeater);
                with_repeater_data(repeater, |data| {
                    data.view.last_realized_element_index_held_by_layout += count_change;
                });
            }
        }
        NotifyCollectionChangedAction::Remove => {
            let old_start_index = args.old_starting_index;
            let old_count = args.old_items_count;
            for (element, _) in snapshot(repeater) {
                // Re-read: an earlier clear in this walk may have changed or removed it.
                let Some(info) = try_get_virtualization_info(repeater, &element) else {
                    continue;
                };
                let data_index = info.index();
                if !info.is_realized() {
                    continue;
                }
                if info.auto_recycle_candidate()
                    && old_start_index <= data_index
                    && data_index < old_start_index + old_count
                {
                    clear_element_impl(repeater, &element);
                } else if data_index >= old_start_index + old_count {
                    update_element_index(repeater, &element, data_index - old_count);
                }
            }
            with_repeater_data(repeater, |data| {
                data.view.invalidate_realized_indices_held_by_layout();
            });
        }
        NotifyCollectionChangedAction::Reset => {
            // Back-to-back resets before a layout pass clear the elements only once.
            let pending = with_repeater_data(repeater, |data| data.view.is_data_source_stable_reset_pending)
                .unwrap_or(false);
            if !pending {
                let keyed = items_source_view(repeater)
                    .is_some_and(|view| ItemsSourceView::has_key_index_mapping(&view));
                with_repeater_data(repeater, |data| {
                    debug_assert!(data.view.reset_pool.is_empty());
                    data.view.is_data_source_stable_reset_pending = keyed;
                });
                // Elements cleared here go to the unique-id reset pool when the source is keyed.
                for (element, _) in snapshot(repeater) {
                    let Some(info) = try_get_virtualization_info(repeater, &element) else {
                        continue;
                    };
                    if info.is_realized() && info.auto_recycle_candidate() {
                        clear_element_impl(repeater, &element);
                    }
                }
            }
            with_repeater_data(repeater, |data| {
                data.view.invalidate_realized_indices_held_by_layout();
            });
        }
        NotifyCollectionChangedAction::Move => {}
    }
}

/// The repeater's `Children` collection.
fn children_of(repeater: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_repeater_data(repeater, |data| data.children.clone())
}
