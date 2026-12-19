//! `Microsoft.UI.Xaml.Controls.NonVirtualizingLayout`: the base of layouts that arrange every
//! child through a `NonVirtualizingLayoutContext` (LAYT-04, D-07, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/NonVirtualizingLayout.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/NonVirtualizingLayout.cs
//! Implements: Microsoft.UI.Xaml.Controls.NonVirtualizingLayout
//!
//! A subclass supplies its overridables in a [`NonVirtualizingLayoutOverrides`] table on its
//! `ClassVTable::overrides` slot, with `base: Some(NonVirtualizingLayout::class_vtable())` so
//! any slot it leaves `None` falls through to the base table:
//!
//! - `InitializeForContextCore` / `UninitializeForContextCore` do nothing
//!   (NonVirtualizingLayout.cpp:540-548);
//! - `MeasureOverride` returns 0x0 (WinUI throws `E_NOTIMPL`, `:550-553`; the port has no
//!   exception channel);
//! - `ArrangeOverride` returns `finalSize` (WinUI throws, `:555-558`; a no-op arrange keeps the
//!   layout pass safe).
//!
//! `Layout::measure` / `Layout::arrange` / `Layout::initialize_for_context` dispatch to these
//! slots (layout.rs). A `NonVirtualizingLayout` given a `VirtualizingLayoutContext` — the
//! repeater's `RepeaterLayoutContext` — receives its `VirtualLayoutContextAdapter`
//! (`virtual_layout_context_adapter.rs`), as `Layout.cpp:66-81` routes it.

use std::any::Any;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_NONVIRTUALIZINGLAYOUT;
use uno_props::{ClassVTable, DependencyObject};
use uno_types::SizeF;

use crate::repeater::layout::{
    CreateDefaultItemTransitionProviderFn, LAYOUT_VTABLE, Layout, LayoutInitializeForContextFn,
    LayoutUninitializeForContextFn, create_layout_object,
};

/// `MeasureOverride(context, availableSize)`.
pub type NonVirtualizingLayoutMeasureFn = fn(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    available_size: SizeF,
) -> SizeF;
/// `ArrangeOverride(context, finalSize)`.
pub type NonVirtualizingLayoutArrangeFn = fn(
    layout: &DependencyObject,
    context: &Strong<DependencyObject>,
    final_size: SizeF,
) -> SizeF;

/// The overridables of `NonVirtualizingLayout`. A `None` slot inherits the base class's.
pub struct NonVirtualizingLayoutOverrides {
    pub initialize_for_context_core: Option<LayoutInitializeForContextFn>,
    pub uninitialize_for_context_core: Option<LayoutUninitializeForContextFn>,
    pub measure_override: Option<NonVirtualizingLayoutMeasureFn>,
    pub arrange_override: Option<NonVirtualizingLayoutArrangeFn>,
    /// `Layout.CreateDefaultItemTransitionProvider` (inherited from `Layout`).
    pub create_default_item_transition_provider: Option<CreateDefaultItemTransitionProviderFn>,
}

impl NonVirtualizingLayoutOverrides {
    /// A table that overrides nothing (subclasses name their slots and finish with
    /// `..NonVirtualizingLayoutOverrides::NONE`).
    pub const NONE: NonVirtualizingLayoutOverrides = NonVirtualizingLayoutOverrides {
        initialize_for_context_core: None,
        uninitialize_for_context_core: None,
        measure_override: None,
        arrange_override: None,
        create_default_item_transition_provider: None,
    };
}

fn non_virtualizing_initialize_default(
    _layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
) {
}

fn non_virtualizing_uninitialize_default(
    _layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
) {
}

fn non_virtualizing_measure_default(
    _layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
    _available_size: SizeF,
) -> SizeF {
    SizeF::default()
}

fn non_virtualizing_arrange_default(
    _layout: &DependencyObject,
    _context: &Strong<DependencyObject>,
    final_size: SizeF,
) -> SizeF {
    final_size
}

static DEFAULT_NON_VIRTUALIZING_LAYOUT_OVERRIDES: NonVirtualizingLayoutOverrides =
    NonVirtualizingLayoutOverrides {
        initialize_for_context_core: Some(non_virtualizing_initialize_default),
        uninitialize_for_context_core: Some(non_virtualizing_uninitialize_default),
        measure_override: Some(non_virtualizing_measure_default),
        arrange_override: Some(non_virtualizing_arrange_default),
        create_default_item_transition_provider: None,
    };

pub(crate) static NON_VIRTUALIZING_LAYOUT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NONVIRTUALIZINGLAYOUT),
    base: Some(&LAYOUT_VTABLE),
    create: Some(create_non_virtualizing_layout),
    overrides: Some(&DEFAULT_NON_VIRTUALIZING_LAYOUT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_non_virtualizing_layout(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_layout_object(type_index, &NON_VIRTUALIZING_LAYOUT_VTABLE, None)
}

/// Whether `layout` implements the non-virtualizing layout overridables (`Layout.cpp`'s
/// `try_as<INonVirtualizingLayoutOverrides>`).
pub(crate) fn is_non_virtualizing_layout(layout: &DependencyObject) -> bool {
    layout
        .class()
        .overrides_chain::<NonVirtualizingLayoutOverrides>()
        .next()
        .is_some()
}

/// Entry points for `Microsoft.UI.Xaml.Controls.NonVirtualizingLayout`.
pub struct NonVirtualizingLayout;

impl NonVirtualizingLayout {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &NON_VIRTUALIZING_LAYOUT_VTABLE
    }

    /// Creates a base `NonVirtualizingLayout`.
    pub fn create() -> Strong<DependencyObject> {
        create_non_virtualizing_layout(TypeIndex(TYPE_NONVIRTUALIZINGLAYOUT))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and carries a
    /// [`NonVirtualizingLayoutOverrides`] table; `ctx` is the subclass's state.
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
}
