//! `Microsoft.UI.Xaml.Controls.VirtualizingLayoutContext`: the layout context of a virtualizing
//! layout: item access, element realisation and recycling, and the visible/realization windows
//! (LAYT-04, D-07, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/VirtualizingLayoutContext.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/VirtualizingLayoutContext.cs
//! Implements: Microsoft.UI.Xaml.Controls.VirtualizingLayoutContext
//!
//! Each public method routes to the class's `*Core` override (`VirtualizingLayoutContext.cpp:
//! 302-354`); a subclass supplies them in a [`VirtualizingLayoutContextOverrides`] table on its
//! `ClassVTable::overrides` slot. The base table returns the empty values (count 0, null item,
//! no element, zero rects, anchor -1, origin 0,0), where WinUI throws `E_NOTIMPL`: the port has
//! no exception channel, so an unimplemented override is inert instead of throwing.
//!
//! `GetOrCreateElementAt(index)` is `GetOrCreateElementAtCore(index, ElementRealizationOptions::
//! None)` and the options overload is
//! [`get_or_create_element_at_with_options`](VirtualizingLayoutContext::get_or_create_element_at_with_options)
//! (the API model keys the unnamed IDL overload `GetOrCreateElementAtWithOptions`; 07-10).
//!
//! The `NonVirtualizingLayoutContext` adapter (`GetNonVirtualizingContextAdapter`,
//! VirtualizingLayoutContext.cpp:407-415) lives in `virtual_layout_context_adapter.rs` and lands
//! with `NonVirtualizingLayout` (Task 2).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_VIRTUALIZINGLAYOUTCONTEXT;
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{PointF, RectF};

use crate::repeater::layout_context::{
    LAYOUT_CONTEXT_VTABLE, LayoutContextData, create_layout_context_object, with_context_data,
};

/// `ElementRealizationOptions::None` (`Microsoft.UI.Xaml.Controls.ElementRealizationOptions`).
pub const ELEMENT_REALIZATION_NONE: i64 = 0;
/// `ElementRealizationOptions::ForceCreate`: a fresh element even when the index is realised.
pub const ELEMENT_REALIZATION_FORCE_CREATE: i64 = 1;
/// `ElementRealizationOptions::SuppressAutoRecycle`: keep the element alive across measure
/// passes.
pub const ELEMENT_REALIZATION_SUPPRESS_AUTO_RECYCLE: i64 = 2;

/// `ItemCountCore()`.
pub type ItemCountCoreFn = fn(context: &Strong<DependencyObject>) -> i32;
/// `GetItemAtCore(index)`.
pub type GetItemAtCoreFn = fn(context: &Strong<DependencyObject>, index: i32) -> Value;
/// `GetOrCreateElementAtCore(index, options)`: `options` is an `ElementRealizationOptions`
/// bitmask.
pub type GetOrCreateElementAtCoreFn =
    fn(context: &Strong<DependencyObject>, index: i32, options: i64) -> Option<Strong<DependencyObject>>;
/// `RecycleElementCore(element)`.
pub type RecycleElementCoreFn =
    fn(context: &Strong<DependencyObject>, element: &Strong<DependencyObject>);
/// `VisibleRectCore()`.
pub type VisibleRectCoreFn = fn(context: &Strong<DependencyObject>) -> RectF;
/// `RealizationRectCore()`.
pub type RealizationRectCoreFn = fn(context: &Strong<DependencyObject>) -> RectF;
/// `RecommendedAnchorIndexCore()`.
pub type RecommendedAnchorIndexCoreFn = fn(context: &Strong<DependencyObject>) -> i32;
/// `LayoutOriginCore()` getter.
pub type LayoutOriginCoreFn = fn(context: &Strong<DependencyObject>) -> PointF;
/// `LayoutOriginCore(value)` setter.
pub type LayoutOriginSetCoreFn = fn(context: &Strong<DependencyObject>, origin: PointF);

/// The overridables of `VirtualizingLayoutContext`. A `None` slot inherits the base class's.
pub struct VirtualizingLayoutContextOverrides {
    pub item_count_core: Option<ItemCountCoreFn>,
    pub get_item_at_core: Option<GetItemAtCoreFn>,
    pub get_or_create_element_at_core: Option<GetOrCreateElementAtCoreFn>,
    pub recycle_element_core: Option<RecycleElementCoreFn>,
    pub visible_rect_core: Option<VisibleRectCoreFn>,
    pub realization_rect_core: Option<RealizationRectCoreFn>,
    pub recommended_anchor_index_core: Option<RecommendedAnchorIndexCoreFn>,
    pub layout_origin_core: Option<LayoutOriginCoreFn>,
    pub layout_origin_set_core: Option<LayoutOriginSetCoreFn>,
}

impl VirtualizingLayoutContextOverrides {
    /// A table that overrides nothing.
    pub const NONE: VirtualizingLayoutContextOverrides = VirtualizingLayoutContextOverrides {
        item_count_core: None,
        get_item_at_core: None,
        get_or_create_element_at_core: None,
        recycle_element_core: None,
        visible_rect_core: None,
        realization_rect_core: None,
        recommended_anchor_index_core: None,
        layout_origin_core: None,
        layout_origin_set_core: None,
    };
}

fn default_item_count(_context: &Strong<DependencyObject>) -> i32 {
    0
}

fn default_get_item_at(_context: &Strong<DependencyObject>, _index: i32) -> Value {
    Value::Null
}

fn default_get_or_create_element_at(
    _context: &Strong<DependencyObject>,
    _index: i32,
    _options: i64,
) -> Option<Strong<DependencyObject>> {
    None
}

fn default_recycle_element(
    _context: &Strong<DependencyObject>,
    _element: &Strong<DependencyObject>,
) {
}

fn default_visible_rect(_context: &Strong<DependencyObject>) -> RectF {
    RectF::default()
}

fn default_realization_rect(_context: &Strong<DependencyObject>) -> RectF {
    RectF::default()
}

fn default_recommended_anchor_index(_context: &Strong<DependencyObject>) -> i32 {
    -1
}

fn default_layout_origin(_context: &Strong<DependencyObject>) -> PointF {
    PointF::default()
}

fn default_layout_origin_set(_context: &Strong<DependencyObject>, _origin: PointF) {}

static DEFAULT_VIRTUALIZING_CONTEXT_OVERRIDES: VirtualizingLayoutContextOverrides =
    VirtualizingLayoutContextOverrides {
        item_count_core: Some(default_item_count),
        get_item_at_core: Some(default_get_item_at),
        get_or_create_element_at_core: Some(default_get_or_create_element_at),
        recycle_element_core: Some(default_recycle_element),
        visible_rect_core: Some(default_visible_rect),
        realization_rect_core: Some(default_realization_rect),
        recommended_anchor_index_core: Some(default_recommended_anchor_index),
        layout_origin_core: Some(default_layout_origin),
        layout_origin_set_core: Some(default_layout_origin_set),
    };

pub(crate) static VIRTUALIZING_LAYOUT_CONTEXT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIRTUALIZINGLAYOUTCONTEXT),
    base: Some(&LAYOUT_CONTEXT_VTABLE),
    create: Some(create_virtualizing_layout_context),
    overrides: Some(&DEFAULT_VIRTUALIZING_CONTEXT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_virtualizing_layout_context(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_layout_context_object(type_index, &VIRTUALIZING_LAYOUT_CONTEXT_VTABLE)
}

/// Whether `context` is a `VirtualizingLayoutContext` (or a class implementing its overridables).
pub(crate) fn is_virtualizing_layout_context(context: &DependencyObject) -> bool {
    context
        .class()
        .overrides_chain::<VirtualizingLayoutContextOverrides>()
        .next()
        .is_some()
}

fn overrides(context: &DependencyObject) -> impl Iterator<Item = &'static VirtualizingLayoutContextOverrides> {
    context
        .class()
        .overrides_chain::<VirtualizingLayoutContextOverrides>()
}

/// Entry points for `Microsoft.UI.Xaml.Controls.VirtualizingLayoutContext`.
pub struct VirtualizingLayoutContext;

impl VirtualizingLayoutContext {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &VIRTUALIZING_LAYOUT_CONTEXT_VTABLE
    }

    /// Creates a base `VirtualizingLayoutContext` (every override inert).
    pub fn create() -> Strong<DependencyObject> {
        create_virtualizing_layout_context(TypeIndex(TYPE_VIRTUALIZINGLAYOUTCONTEXT))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and may carry a
    /// [`VirtualizingLayoutContextOverrides`] table.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
    ) -> Strong<DependencyObject> {
        create_layout_context_object(type_index, vtable)
    }

    /// `ItemCount`.
    pub fn item_count(context: &Strong<DependencyObject>) -> i32 {
        overrides(context)
            .find_map(|table| table.item_count_core)
            .map_or(0, |hook| hook(context))
    }

    /// `GetItemAt(index)`.
    pub fn get_item_at(context: &Strong<DependencyObject>, index: i32) -> Value {
        overrides(context)
            .find_map(|table| table.get_item_at_core)
            .map_or(Value::Null, |hook| hook(context, index))
    }

    /// `GetOrCreateElementAt(index)` (no options).
    pub fn get_or_create_element_at(
        context: &Strong<DependencyObject>,
        index: i32,
    ) -> Option<Strong<DependencyObject>> {
        Self::get_or_create_element_at_with_options(context, index, ELEMENT_REALIZATION_NONE)
    }

    /// `GetOrCreateElementAt(index, options)`.
    pub fn get_or_create_element_at_with_options(
        context: &Strong<DependencyObject>,
        index: i32,
        options: i64,
    ) -> Option<Strong<DependencyObject>> {
        overrides(context)
            .find_map(|table| table.get_or_create_element_at_core)
            .and_then(|hook| hook(context, index, options))
    }

    /// `RecycleElement(element)`.
    pub fn recycle_element(
        context: &Strong<DependencyObject>,
        element: &Strong<DependencyObject>,
    ) {
        if let Some(hook) = overrides(context).find_map(|table| table.recycle_element_core) {
            hook(context, element);
        }
    }

    /// `VisibleRect`.
    pub fn visible_rect(context: &Strong<DependencyObject>) -> RectF {
        overrides(context)
            .find_map(|table| table.visible_rect_core)
            .map_or(RectF::default(), |hook| hook(context))
    }

    /// `RealizationRect`.
    pub fn realization_rect(context: &Strong<DependencyObject>) -> RectF {
        overrides(context)
            .find_map(|table| table.realization_rect_core)
            .map_or(RectF::default(), |hook| hook(context))
    }

    /// `RecommendedAnchorIndex`.
    pub fn recommended_anchor_index(context: &Strong<DependencyObject>) -> i32 {
        overrides(context)
            .find_map(|table| table.recommended_anchor_index_core)
            .map_or(-1, |hook| hook(context))
    }

    /// `LayoutOrigin`.
    pub fn layout_origin(context: &Strong<DependencyObject>) -> PointF {
        overrides(context)
            .find_map(|table| table.layout_origin_core)
            .map_or(PointF::default(), |hook| hook(context))
    }

    /// Sets `LayoutOrigin`.
    pub fn set_layout_origin(context: &Strong<DependencyObject>, origin: PointF) {
        if let Some(hook) = overrides(context).find_map(|table| table.layout_origin_set_core) {
            hook(context, origin);
        }
    }
}

/// `VirtualizingLayoutContext.GetNonVirtualizingContextAdapter`
/// (VirtualizingLayoutContext.cpp:407-415): the cached `NonVirtualizingLayoutContext` adapter of
/// this context, created on first use (Task 2).
pub(crate) fn set_non_virtualizing_adapter(
    context: &DependencyObject,
    adapter: &Strong<DependencyObject>,
) {
    with_context_data(context, |data: &mut LayoutContextData| {
        data.non_virtualizing_adapter = Some(adapter.downgrade());
    });
}

/// The cached `NonVirtualizingLayoutContext` adapter, if one was created.
pub(crate) fn cached_non_virtualizing_adapter(
    context: &DependencyObject,
) -> Option<Strong<DependencyObject>> {
    context
        .class_data::<LayoutContextData, _>(|data| {
            data.non_virtualizing_adapter.as_ref().and_then(|weak| weak.upgrade())
        })
        .flatten()
}
