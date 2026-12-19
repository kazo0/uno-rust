//! `VirtualLayoutContextAdapter`: the `NonVirtualizingLayoutContext` adapter of a
//! `VirtualizingLayoutContext`, so a non-virtualizing layout can drive a repeater (LAYT-04,
//! D-07, D-08). Internal: the object borrows `TYPE_NONVIRTUALIZINGLAYOUTCONTEXT` and is never
//! registered in `repeater::vtables()` (the `popup_root.rs` precedent).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/VirtualLayoutContextAdapter.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/VirtualLayoutContextAdapter.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/VirtualLayoutContextAdapter.ChildrenCollection.cs
//!
//! - `LayoutStateCore` get/set forwards to the wrapped virtualizing context
//!   (VirtualLayoutContextAdapter.cpp:616-631). The forwarding is the `state_owner` link in the
//!   adapter's `LayoutContextData`, so `LayoutContext::layout_state` on the adapter reads and
//!   writes the virtualizing context's state.
//! - `ChildrenCore` (VirtualLayoutContextAdapter.cpp:637-645) realises every index of the
//!   wrapped context: `Count` is `ItemCount` and `this[index]` is
//!   `GetOrCreateElementAt(index, ElementRealizationOptions::None)` (Uno's `ChildrenCollection`,
//!   `VirtualLayoutContextAdapter.ChildrenCollection.cs`). The adapter is created lazily and
//!   cached on the virtualizing context, as `VirtualizingLayoutContext.cpp:407-415` does.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_NONVIRTUALIZINGLAYOUTCONTEXT;
use uno_props::{ClassVTable, DependencyObject};

use crate::repeater::layout_context::{create_layout_context_object, with_context_data};
use crate::repeater::non_virtualizing_layout_context::{
    NON_VIRTUALIZING_LAYOUT_CONTEXT_VTABLE, NonVirtualizingLayoutContextOverrides,
};
use crate::repeater::virtualizing_layout_context::{
    cached_non_virtualizing_adapter, set_non_virtualizing_adapter, VirtualizingLayoutContext,
};

fn wrapped_context(context: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_context_data(context, |data| {
        data.state_owner.as_ref().and_then(Weak::upgrade)
    })
    .flatten()
}

fn children_core(context: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
    let Some(virtualizing_context) = wrapped_context(context) else {
        return Vec::new();
    };
    let count = VirtualizingLayoutContext::item_count(&virtualizing_context);
    (0..count.max(0))
        .filter_map(|index| {
            VirtualizingLayoutContext::get_or_create_element_at(&virtualizing_context, index)
        })
        .collect()
}

static ADAPTER_OVERRIDES: NonVirtualizingLayoutContextOverrides =
    NonVirtualizingLayoutContextOverrides {
        children_core: Some(children_core),
    };

/// The internal `VirtualLayoutContextAdapter` vtable: typed as `NonVirtualizingLayoutContext`,
/// never registered for activation.
pub(crate) static VIRTUAL_LAYOUT_CONTEXT_ADAPTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NONVIRTUALIZINGLAYOUTCONTEXT),
    base: Some(&NON_VIRTUALIZING_LAYOUT_CONTEXT_VTABLE),
    create: Some(create_adapter),
    overrides: Some(&ADAPTER_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_adapter(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_layout_context_object(type_index, &VIRTUAL_LAYOUT_CONTEXT_ADAPTER_VTABLE)
}

/// Creates the `NonVirtualizingLayoutContext` adapter over `virtualizing_context`.
pub(crate) fn create(virtualizing_context: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let adapter = create_layout_context_object(
        TypeIndex(TYPE_NONVIRTUALIZINGLAYOUTCONTEXT),
        &VIRTUAL_LAYOUT_CONTEXT_ADAPTER_VTABLE,
    );
    let weak = virtualizing_context.downgrade();
    with_context_data(&adapter, |data| data.state_owner = Some(weak));
    adapter
}

/// The cached adapter of `virtualizing_context`, created on first use
/// (VirtualizingLayoutContext.cpp:407-415).
pub(crate) fn adapter_for(
    virtualizing_context: &Strong<DependencyObject>,
) -> Strong<DependencyObject> {
    if let Some(adapter) = cached_non_virtualizing_adapter(virtualizing_context) {
        return adapter;
    }
    let adapter = create(virtualizing_context);
    set_non_virtualizing_adapter(virtualizing_context, &adapter);
    adapter
}
