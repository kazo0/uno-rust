//! `RepeaterLayoutContext`: the `VirtualizingLayoutContext` an `ItemsRepeater` hands its layout
//! (LAYT-04, D-07). Internal: the object borrows `TYPE_VIRTUALIZINGLAYOUTCONTEXT` and is never
//! registered in `repeater::vtables()` (the `popup_root.rs` precedent).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/RepeaterLayoutContext.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/RepeaterLayoutContext.cs
//!
//! Every `*Core` override delegates to the owning `ItemsRepeater` (held through a `Weak`, as
//! `RepeaterLayoutContext.cpp:426-429` does to avoid an ownership cycle):
//!
//! - `ItemCountCore` -> `ItemsSourceView().Count()` (`:433-441`);
//! - `GetOrCreateElementAtCore` -> `ItemsRepeater::GetElementImpl(index, ForceCreate,
//!   SuppressAutoRecycle)` (`:443-448`);
//! - `GetItemAtCore` -> `ItemsSourceView().GetAt(index)` (`:468-472`);
//! - `RecycleElementCore` -> `ItemsRepeater::ClearElementImpl(element)` (`:474-479`);
//! - `VisibleRectCore` -> the viewport manager's `GetLayoutVisibleWindow()` (`:481-484`);
//! - `RealizationRectCore` -> its `GetLayoutRealizationWindow()` (`:486-489`);
//! - `RecommendedAnchorIndexCore` -> the index of `SuggestedAnchor()` (`:491-502`);
//! - `LayoutOriginCore` get/set -> the repeater's `LayoutOrigin` (`:504-512`).
//!
//! `LayoutState` is the context object's own `LayoutContextData::layout_state`, cleared by the
//! repeater when its `Layout` changes (the observable behaviour of
//! `RepeaterLayoutContext.cpp:450-462` delegating to `ItemsRepeater::LayoutState`, which
//! `ItemsRepeater::OnLayoutChanged` clears).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_VIRTUALIZINGLAYOUTCONTEXT;
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{PointF, RectF};

use crate::repeater::items_repeater::{
    clear_element_impl, get_element_impl, with_repeater_data,
};
use crate::repeater::items_source_view::ItemsSourceView;
use crate::repeater::layout_context::{create_layout_context_object, with_context_data};
use crate::repeater::view_manager;
use crate::repeater::viewport_manager_with_platform_features as viewport_manager;
use crate::repeater::virtualizing_layout_context::{
    ELEMENT_REALIZATION_FORCE_CREATE, ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE,
    VirtualizingLayoutContextOverrides, VIRTUALIZING_LAYOUT_CONTEXT_VTABLE,
};

fn owner_of(context: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_context_data(context, |data| {
        data.element_owner.as_ref().and_then(Weak::upgrade)
    })
    .flatten()
}

fn item_count_core(context: &Strong<DependencyObject>) -> i32 {
    let Some(owner) = owner_of(context) else {
        return 0;
    };
    let view = with_repeater_data(&owner, |data| data.items_source_view.clone()).flatten();
    view.map_or(0, |view| ItemsSourceView::count(&view))
}

fn get_item_at_core(context: &Strong<DependencyObject>, index: i32) -> Value {
    let Some(owner) = owner_of(context) else {
        return Value::Null;
    };
    let Some(view) = with_repeater_data(&owner, |data| data.items_source_view.clone()).flatten()
    else {
        return Value::Null;
    };
    ItemsSourceView::get_at(&view, index)
}

fn get_or_create_element_at_core(
    context: &Strong<DependencyObject>,
    index: i32,
    options: i64,
) -> Option<Strong<DependencyObject>> {
    let owner = owner_of(context)?;
    let force_create = options & ELEMENT_REALIZATION_FORCE_CREATE != 0;
    let suppress_auto_recycle = options & ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE != 0;
    get_element_impl(&owner, index, force_create, suppress_auto_recycle)
}

fn recycle_element_core(
    context: &Strong<DependencyObject>,
    element: &Strong<DependencyObject>,
) {
    if let Some(owner) = owner_of(context) {
        clear_element_impl(&owner, element);
    }
}

fn visible_rect_core(context: &Strong<DependencyObject>) -> RectF {
    owner_of(context)
        .map(|owner| viewport_manager::layout_visible_window(&owner))
        .unwrap_or_default()
}

fn realization_rect_core(context: &Strong<DependencyObject>) -> RectF {
    owner_of(context)
        .map(|owner| viewport_manager::layout_realization_window(&owner))
        .unwrap_or_default()
}

fn recommended_anchor_index_core(context: &Strong<DependencyObject>) -> i32 {
    let Some(owner) = owner_of(context) else {
        return -1;
    };
    let anchor = viewport_manager::suggested_anchor(&owner);
    anchor.map_or(-1, |anchor| {
        view_manager::get_element_index(&owner, &anchor)
    })
}

fn layout_origin_core(context: &Strong<DependencyObject>) -> PointF {
    owner_of(context)
        .and_then(|owner| with_repeater_data(&owner, |data| data.layout_origin))
        .unwrap_or_default()
}

fn layout_origin_set_core(context: &Strong<DependencyObject>, origin: PointF) {
    if let Some(owner) = owner_of(context) {
        with_repeater_data(&owner, |data| data.layout_origin = origin);
    }
}

static REPEATER_LAYOUT_CONTEXT_OVERRIDES: VirtualizingLayoutContextOverrides =
    VirtualizingLayoutContextOverrides {
        item_count_core: Some(item_count_core),
        get_item_at_core: Some(get_item_at_core),
        get_or_create_element_at_core: Some(get_or_create_element_at_core),
        recycle_element_core: Some(recycle_element_core),
        visible_rect_core: Some(visible_rect_core),
        realization_rect_core: Some(realization_rect_core),
        recommended_anchor_index_core: Some(recommended_anchor_index_core),
        layout_origin_core: Some(layout_origin_core),
        layout_origin_set_core: Some(layout_origin_set_core),
    };

/// The internal `RepeaterLayoutContext` vtable: typed as `VirtualizingLayoutContext`, never
/// registered for activation.
pub(crate) static REPEATER_LAYOUT_CONTEXT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIRTUALIZINGLAYOUTCONTEXT),
    base: Some(&VIRTUALIZING_LAYOUT_CONTEXT_VTABLE),
    create: Some(create_repeater_layout_context),
    overrides: Some(&REPEATER_LAYOUT_CONTEXT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_repeater_layout_context(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_layout_context_object(type_index, &REPEATER_LAYOUT_CONTEXT_VTABLE)
}

/// Creates the layout context of `owner`.
pub(crate) fn create(owner: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let context = create_layout_context_object(
        TypeIndex(TYPE_VIRTUALIZINGLAYOUTCONTEXT),
        &REPEATER_LAYOUT_CONTEXT_VTABLE,
    );
    let weak = owner.downgrade();
    with_context_data(&context, |data| data.element_owner = Some(weak));
    context
}
