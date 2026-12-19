//! `Microsoft.UI.Xaml.Controls.NonVirtualizingLayoutContext`: the layout context of a
//! non-virtualizing layout, exposing the host's children (LAYT-04, D-07, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/NonvirtualizingLayoutContext.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/NonvirtualizingLayoutContext.cs
//! Implements: Microsoft.UI.Xaml.Controls.NonVirtualizingLayoutContext
//!
//! `Children` routes to the class's `ChildrenCore` override (`NonvirtualizingLayoutContext.cpp:
//! 575-589`); a subclass supplies it in a [`NonVirtualizingLayoutContextOverrides`] table. The
//! base table returns no children (WinUI throws `E_NOTIMPL`). The children are returned as a
//! snapshot vector rather than a live `IVectorView`: a non-virtualizing layout consumes them
//! during one measure/arrange pass, and `VirtualLayoutContextAdapter::ChildrenCore` realises
//! every index through the wrapped virtualizing context as Uno's `ChildrenCollection` does
//! (`VirtualLayoutContextAdapter.ChildrenCollection.cs`).
//!
//! `GetVirtualizingContextAdapter` (the `LayoutContextAdapter` that lets a virtualizing layout
//! run against a non-virtualizing context) is `layout_context_adapter::adapter_for`, cached in
//! the context's `LayoutContextData`.

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::TYPE_NONVIRTUALIZINGLAYOUTCONTEXT;
use uno_props::{ClassVTable, DependencyObject};

use crate::repeater::layout_context::{LAYOUT_CONTEXT_VTABLE, create_layout_context_object};
use crate::repeater::virtualizing_layout_context::is_virtualizing_layout_context;
use crate::repeater::virtual_layout_context_adapter;

/// `ChildrenCore()`: the host's children, in order.
pub type ChildrenCoreFn = fn(context: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>>;

/// The overridables of `NonVirtualizingLayoutContext`. A `None` slot inherits the base
/// class's.
pub struct NonVirtualizingLayoutContextOverrides {
    pub children_core: Option<ChildrenCoreFn>,
}

impl NonVirtualizingLayoutContextOverrides {
    /// A table that overrides nothing.
    pub const NONE: NonVirtualizingLayoutContextOverrides = NonVirtualizingLayoutContextOverrides {
        children_core: None,
    };
}

fn default_children_core(_context: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
    Vec::new()
}

static DEFAULT_NON_VIRTUALIZING_CONTEXT_OVERRIDES: NonVirtualizingLayoutContextOverrides =
    NonVirtualizingLayoutContextOverrides {
        children_core: Some(default_children_core),
    };

pub(crate) static NON_VIRTUALIZING_LAYOUT_CONTEXT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NONVIRTUALIZINGLAYOUTCONTEXT),
    base: Some(&LAYOUT_CONTEXT_VTABLE),
    create: Some(create_non_virtualizing_layout_context),
    overrides: Some(&DEFAULT_NON_VIRTUALIZING_CONTEXT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_non_virtualizing_layout_context(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_layout_context_object(type_index, &NON_VIRTUALIZING_LAYOUT_CONTEXT_VTABLE)
}

/// Whether `context` is a `NonVirtualizingLayoutContext` (or implements its overridables).
pub(crate) fn is_non_virtualizing_layout_context(context: &DependencyObject) -> bool {
    context
        .class()
        .overrides_chain::<NonVirtualizingLayoutContextOverrides>()
        .next()
        .is_some()
}

/// The context a non-virtualizing layout override receives (`Layout.cpp:66-81`): a
/// `NonVirtualizingLayoutContext` unchanged, else the `VirtualLayoutContextAdapter` of a
/// virtualizing context.
pub(crate) fn adapter_or_self(
    context: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    if is_non_virtualizing_layout_context(context) {
        return Some(context.clone());
    }
    if is_virtualizing_layout_context(context) {
        return Some(virtual_layout_context_adapter::adapter_for(context));
    }
    None
}

/// Entry points for `Microsoft.UI.Xaml.Controls.NonVirtualizingLayoutContext`.
pub struct NonVirtualizingLayoutContext;

impl NonVirtualizingLayoutContext {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &NON_VIRTUALIZING_LAYOUT_CONTEXT_VTABLE
    }

    /// Creates a base `NonVirtualizingLayoutContext` (no children).
    pub fn create() -> Strong<DependencyObject> {
        create_non_virtualizing_layout_context(TypeIndex(TYPE_NONVIRTUALIZINGLAYOUTCONTEXT))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and may carry a
    /// [`NonVirtualizingLayoutContextOverrides`] table.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
    ) -> Strong<DependencyObject> {
        create_layout_context_object(type_index, vtable)
    }

    /// `Children`: the host's children in order.
    pub fn children(context: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
        context
            .class()
            .overrides_chain::<NonVirtualizingLayoutContextOverrides>()
            .find_map(|table| table.children_core)
            .map_or_else(Vec::new, |hook| hook(context))
    }

    /// Whether `context` is a `NonVirtualizingLayoutContext` (or derived).
    pub fn is_non_virtualizing_layout_context(context: &DependencyObject) -> bool {
        is_non_virtualizing_layout_context(context)
            || is_assignable_from(TypeIndex(TYPE_NONVIRTUALIZINGLAYOUTCONTEXT), context.type_index())
    }
}
