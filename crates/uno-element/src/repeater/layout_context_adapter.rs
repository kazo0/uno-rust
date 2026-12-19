//! `LayoutContextAdapter`: the `VirtualizingLayoutContext` adapter of a
//! `NonVirtualizingLayoutContext`, so a virtualizing layout can run in a non-virtualizing host
//! (LAYT-04, D-07). Internal: the object borrows `TYPE_VIRTUALIZINGLAYOUTCONTEXT` and is never
//! registered in `repeater::vtables()` (the `popup_root.rs` precedent).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/LayoutContextAdapter.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/LayoutContextAdapter.cs
//!
//! Every override reads the wrapped context's `Children` (LayoutContextAdapter.cpp:34-80):
//! `ItemCount` is the child count, `GetItemAt` / `GetOrCreateElementAt` return the child at the
//! index, `RecycleElement` does nothing. The visible and realization rects are infinite, so
//! everything is realised (an `ElementManager` treats the context as non-virtualizing), the
//! recommended anchor is -1 and `LayoutOrigin` is (0,0) (:82-107). `LayoutState` forwards to the
//! wrapped context (:13-28) through the adapter's `state_owner` link, as
//! `virtual_layout_context_adapter.rs` does in the other direction.
//!
//! The wrapped context is held weakly (`winrt::make_weak`, :10); the wrapped context caches the
//! adapter strongly (`NonVirtualizingLayoutContext::GetVirtualizingContextAdapter`). Setting a
//! non-zero `LayoutOrigin` is ignored where WinUI throws `E_INVALIDARG` ("LayoutOrigin must be
//! at (0,0) when RealizationRect is infinite sized."). WinUI's `GetElementIndexCore` (:62-78) has
//! no slot in the port's `VirtualizingLayoutContextOverrides`, which follows the public API
//! model.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_VIRTUALIZINGLAYOUTCONTEXT;
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{PointF, RectF};

use crate::repeater::layout_context::{create_layout_context_object, with_context_data};
use crate::repeater::non_virtualizing_layout_context::NonVirtualizingLayoutContext;
use crate::repeater::virtualizing_layout_context::{
    VIRTUALIZING_LAYOUT_CONTEXT_VTABLE, VirtualizingLayoutContextOverrides,
};

fn wrapped_context(adapter: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_context_data(adapter, |data| data.state_owner.as_ref().and_then(Weak::upgrade)).flatten()
}

fn children(adapter: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    wrapped_context(adapter).map_or_else(Vec::new, |context| {
        NonVirtualizingLayoutContext::children(&context)
    })
}

fn child_at(adapter: &DependencyObject, index: i32) -> Option<Strong<DependencyObject>> {
    usize::try_from(index)
        .ok()
        .and_then(|index| children(adapter).into_iter().nth(index))
}

fn item_count_core(adapter: &Strong<DependencyObject>) -> i32 {
    children(adapter).len() as i32
}

fn get_item_at_core(adapter: &Strong<DependencyObject>, index: i32) -> Value {
    child_at(adapter, index).map_or(Value::Null, Value::Object)
}

fn get_or_create_element_at_core(
    adapter: &Strong<DependencyObject>,
    index: i32,
    _options: i64,
) -> Option<Strong<DependencyObject>> {
    child_at(adapter, index)
}

fn recycle_element_core(_adapter: &Strong<DependencyObject>, _element: &Strong<DependencyObject>) {}

const INFINITE_RECT: RectF = RectF {
    x: 0.0,
    y: 0.0,
    width: f32::INFINITY,
    height: f32::INFINITY,
};

fn visible_rect_core(_adapter: &Strong<DependencyObject>) -> RectF {
    INFINITE_RECT
}

fn realization_rect_core(_adapter: &Strong<DependencyObject>) -> RectF {
    INFINITE_RECT
}

fn recommended_anchor_index_core(_adapter: &Strong<DependencyObject>) -> i32 {
    -1
}

fn layout_origin_core(_adapter: &Strong<DependencyObject>) -> PointF {
    PointF::default()
}

fn layout_origin_set_core(_adapter: &Strong<DependencyObject>, _origin: PointF) {}

static LAYOUT_CONTEXT_ADAPTER_OVERRIDES: VirtualizingLayoutContextOverrides =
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

/// The internal `LayoutContextAdapter` vtable: typed as `VirtualizingLayoutContext`, never
/// registered for activation.
static LAYOUT_CONTEXT_ADAPTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIRTUALIZINGLAYOUTCONTEXT),
    base: Some(&VIRTUALIZING_LAYOUT_CONTEXT_VTABLE),
    create: Some(create_adapter),
    overrides: Some(&LAYOUT_CONTEXT_ADAPTER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_adapter(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_layout_context_object(type_index, &LAYOUT_CONTEXT_ADAPTER_VTABLE)
}

/// `LayoutContextAdapter(nonVirtualizingContext)` (LayoutContextAdapter.cpp:8-11).
fn create(non_virtualizing_context: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let adapter = create_adapter(TypeIndex(TYPE_VIRTUALIZINGLAYOUTCONTEXT));
    let weak = non_virtualizing_context.downgrade();
    with_context_data(&adapter, |data| data.state_owner = Some(weak));
    adapter
}

/// `NonVirtualizingLayoutContext::GetVirtualizingContextAdapter`: the adapter of
/// `non_virtualizing_context`, created on first use and cached on it.
pub(crate) fn adapter_for(non_virtualizing_context: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    if let Some(adapter) =
        with_context_data(non_virtualizing_context, |data| data.virtualizing_adapter.clone()).flatten()
    {
        return adapter;
    }
    let adapter = create(non_virtualizing_context);
    with_context_data(non_virtualizing_context, |data| {
        data.virtualizing_adapter = Some(adapter.clone());
    });
    adapter
}
