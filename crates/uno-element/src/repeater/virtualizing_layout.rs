//! `Microsoft.UI.Xaml.Controls.VirtualizingLayout`: the base of layouts that realise elements on
//! demand through a `VirtualizingLayoutContext` (LAYT-04, D-07, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/VirtualizingLayout.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/VirtualizingLayout.cs
//! Implements: Microsoft.UI.Xaml.Controls.VirtualizingLayout
//!
//! A subclass supplies its overridables in a [`VirtualizingLayoutOverrides`] table on its
//! `ClassVTable::overrides` slot, with `base: Some(VirtualizingLayout::class_vtable())` so any
//! slot it leaves `None` falls through to the base table:
//!
//! - `InitializeForContextCore` / `UninitializeForContextCore` do nothing;
//! - `MeasureOverride` returns 0x0 (WinUI throws `E_NOTIMPL`; the port has no exception
//!   channel);
//! - `ArrangeOverride` returns `finalSize` ("Do not throw. If the layout decides to arrange its
//!   children during measure, then an ArrangeOverride is not required", VirtualizingLayout.cpp:
//!   275-280);
//! - `OnItemsChangedCore` calls `InvalidateMeasure()` (VirtualizingLayout.cpp:282-285).
//!
//! `Layout::measure` / `Layout::arrange` / `Layout::initialize_for_context` dispatch to these
//! slots (layout.rs), so the overrides chain is read in one place.

use std::any::Any;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_VIRTUALIZINGLAYOUT;
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::SizeF;

use crate::repeater::items_source_view::NotifyCollectionChangedArgs;
use crate::repeater::layout::{
    CreateDefaultItemTransitionProviderFn, Layout, LayoutInitializeForContextFn,
    LayoutUninitializeForContextFn, create_layout_object, get_virtualizing_layout_context,
};

/// `MeasureOverride(context, availableSize)`.
pub type VirtualizingLayoutMeasureFn = fn(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    available_size: SizeF,
) -> SizeF;
/// `ArrangeOverride(context, finalSize)`.
pub type VirtualizingLayoutArrangeFn = fn(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    final_size: SizeF,
) -> SizeF;
/// `OnItemsChangedCore(context, source, args)`: `source` is the `ItemsSourceView`.
pub type VirtualizingLayoutOnItemsChangedFn = fn(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    source: &Value,
    args: &NotifyCollectionChangedArgs,
);

/// The overridables of `VirtualizingLayout`. A `None` slot inherits the base class's.
pub struct VirtualizingLayoutOverrides {
    pub initialize_for_context_core: Option<LayoutInitializeForContextFn>,
    pub uninitialize_for_context_core: Option<LayoutUninitializeForContextFn>,
    pub measure_override: Option<VirtualizingLayoutMeasureFn>,
    pub arrange_override: Option<VirtualizingLayoutArrangeFn>,
    pub on_items_changed_core: Option<VirtualizingLayoutOnItemsChangedFn>,
    /// `Layout.CreateDefaultItemTransitionProvider` (inherited from `Layout`).
    pub create_default_item_transition_provider: Option<CreateDefaultItemTransitionProviderFn>,
}

impl VirtualizingLayoutOverrides {
    /// A table that overrides nothing (subclasses name their slots and finish with
    /// `..VirtualizingLayoutOverrides::NONE`).
    pub const NONE: VirtualizingLayoutOverrides = VirtualizingLayoutOverrides {
        initialize_for_context_core: None,
        uninitialize_for_context_core: None,
        measure_override: None,
        arrange_override: None,
        on_items_changed_core: None,
        create_default_item_transition_provider: None,
    };
}

fn virtualizing_initialize_default(
    _layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
) {
}

fn virtualizing_uninitialize_default(
    _layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
) {
}

fn virtualizing_measure_default(
    _layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
    _available_size: SizeF,
) -> SizeF {
    SizeF::default()
}

fn virtualizing_arrange_default(
    _layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
    final_size: SizeF,
) -> SizeF {
    final_size
}

fn virtualizing_on_items_changed_default(
    layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
    _source: &Value,
    _args: &NotifyCollectionChangedArgs,
) {
    Layout::invalidate_measure(layout);
}

static DEFAULT_VIRTUALIZING_LAYOUT_OVERRIDES: VirtualizingLayoutOverrides =
    VirtualizingLayoutOverrides {
        initialize_for_context_core: Some(virtualizing_initialize_default),
        uninitialize_for_context_core: Some(virtualizing_uninitialize_default),
        measure_override: Some(virtualizing_measure_default),
        arrange_override: Some(virtualizing_arrange_default),
        on_items_changed_core: Some(virtualizing_on_items_changed_default),
        create_default_item_transition_provider: None,
    };

pub(crate) static VIRTUALIZING_LAYOUT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_VIRTUALIZINGLAYOUT),
    base: Some(&crate::repeater::layout::LAYOUT_VTABLE),
    create: Some(create_virtualizing_layout),
    overrides: Some(&DEFAULT_VIRTUALIZING_LAYOUT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_virtualizing_layout(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_layout_object(type_index, &VIRTUALIZING_LAYOUT_VTABLE, None)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.VirtualizingLayout`.
pub struct VirtualizingLayout;

impl VirtualizingLayout {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &VIRTUALIZING_LAYOUT_VTABLE
    }

    /// Creates a base `VirtualizingLayout`.
    pub fn create() -> Strong<DependencyObject> {
        create_virtualizing_layout(TypeIndex(TYPE_VIRTUALIZINGLAYOUT))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and carries a
    /// [`VirtualizingLayoutOverrides`] table; `ctx` is the subclass's state.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        create_layout_object(type_index, vtable, ctx)
    }

    /// The subclass context passed to [`Self::create_derived`].
    pub fn ctx(layout: &DependencyObject) -> Option<Rc<dyn Any>> {
        Layout::ctx(layout)
    }

    /// `OnItemsChangedCore(context, source, args)`: called by `ItemsRepeater` when its items
    /// source changes (ItemsRepeater.cpp:565-571, 768-771).
    pub fn on_items_changed(
        layout: &DependencyObject,
        context: &Strong<DependencyObject>,
        source: &Value,
        args: &NotifyCollectionChangedArgs,
    ) {
        let Some(context) = get_virtualizing_layout_context(context) else {
            return;
        };
        if let Some(hook) = layout
            .class()
            .overrides_chain::<VirtualizingLayoutOverrides>()
            .find_map(|table| table.on_items_changed_core)
        {
            hook(layout, &context, source, args);
        }
    }
}
