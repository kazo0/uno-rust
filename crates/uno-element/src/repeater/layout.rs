//! `Microsoft.UI.Xaml.Controls.Layout`: the base of the layouts an `ItemsRepeater` runs
//! (LAYT-04, D-07, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/Layout.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/Layout.cs
//! Implements: Microsoft.UI.Xaml.Controls.Layout
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/LayoutTests.mux.cs
//!
//! `Layout.cpp` routes `InitializeForContext`, `UninitializeForContext`, `Measure` and
//! `Arrange` to whichever overridables interface the layout implements: a virtualizing layout
//! supplies [`VirtualizingLayoutOverrides`], a non-virtualizing layout supplies
//! [`NonVirtualizingLayoutOverrides`], and a bare `Layout` subclass supplies
//! [`LayoutOverrides`]. In Rust a class vtable carries one `overrides` table, so each layout
//! family owns a table type and the dispatch below reads the matching table with
//! `overrides_chain` (most derived first), converting the context to the kind the override
//! expects exactly as `Layout.cpp:47-82` does:
//!
//! - a `VirtualizingLayout` given a `VirtualizingLayoutContext` receives it unchanged; given a
//!   `NonVirtualizingLayoutContext` it receives that context's `LayoutContextAdapter`
//!   (`layout_context_adapter.rs`);
//! - a `NonVirtualizingLayout` given a `VirtualizingLayoutContext` receives its
//!   `VirtualLayoutContextAdapter` (`virtual_layout_context_adapter.rs`); given a
//!   `NonVirtualizingLayoutContext` it receives it unchanged.
//!
//! `MeasureInvalidated` / `ArrangeInvalidated` are handler lists on the layout: a layout raises
//! them through the protected [`Layout::invalidate_measure`] /
//! [`Layout::invalidate_arrange`], and the repeater subscribes so it re-invalidates itself.
//! The handler list is cloned before it is called, so a handler that adds or removes a handler
//! is safe (ADR 0003: no borrow across callouts).
//!
//! `CreateDefaultItemTransitionProvider` defaults to none (the WinUI base default,
//! `Layout.h:2030`); a virtualizing or non-virtualizing layout overrides it in its own
//! overrides table (`LinedFlowLayout` returns its transition provider, 07-39, D-08a), and the
//! repeater's transition manager consumes it when no provider was set.
//! `LayoutId` and the `LayoutsTestHooks` forced orientation are debugging/test-hook surface and
//! are not ported.

use std::any::Any;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_LAYOUT_INDEXBASEDLAYOUTORIENTATION, TYPE_LAYOUT,
};
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::SizeF;

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::repeater::non_virtualizing_layout::{NonVirtualizingLayoutOverrides, is_non_virtualizing_layout};
use crate::repeater::layout_context_adapter;
use crate::repeater::non_virtualizing_layout_context::{
    adapter_or_self, is_non_virtualizing_layout_context,
};
use crate::repeater::virtualizing_layout::VirtualizingLayoutOverrides;
use crate::repeater::virtualizing_layout_context::is_virtualizing_layout_context;

/// `Layout.InvalidateMeasure` / `ArrangeInvalidated` handler: a plain callback plus its context
/// (no stored closures, PROJECT.md binary-size rule).
pub type LayoutInvalidatedFn = extern "C" fn(ctx: *mut c_void);

/// `InitializeForContextCore(context)`.
pub type LayoutInitializeForContextFn =
    fn(layout: &DependencyObject, context: &Strong<DependencyObject>);
/// `UninitializeForContextCore(context)`.
pub type LayoutUninitializeForContextFn =
    fn(layout: &DependencyObject, context: &Strong<DependencyObject>);
/// `CreateDefaultItemTransitionProvider()`.
pub type CreateDefaultItemTransitionProviderFn =
    fn(layout: &DependencyObject) -> Option<Strong<DependencyObject>>;

/// The overridables of `Layout` itself. A `None` slot inherits the base class's.
pub struct LayoutOverrides {
    pub initialize_for_context_core: Option<LayoutInitializeForContextFn>,
    pub uninitialize_for_context_core: Option<LayoutUninitializeForContextFn>,
    pub create_default_item_transition_provider: Option<CreateDefaultItemTransitionProviderFn>,
}

impl LayoutOverrides {
    /// A table that overrides nothing.
    pub const NONE: LayoutOverrides = LayoutOverrides {
        initialize_for_context_core: None,
        uninitialize_for_context_core: None,
        create_default_item_transition_provider: None,
    };
}

/// Per-layout state in the layout's class data.
pub(crate) struct LayoutData {
    /// The app subclass context supplied to [`Layout::create_derived`].
    ctx: Option<Rc<dyn Any>>,
    /// A built-in layout's configuration fields (`UniformGridLayout`'s `m_minItemWidth`...),
    /// kept apart from `ctx` so an app subclass of a built-in layout keeps its own context.
    fields: Option<Rc<dyn Any>>,
    index_based_layout_orientation: i64,
    next_token: u64,
    measure_invalidated: Vec<(u64, LayoutInvalidatedFn, *mut c_void)>,
    arrange_invalidated: Vec<(u64, LayoutInvalidatedFn, *mut c_void)>,
}

impl LayoutData {
    fn new(ctx: Option<Rc<dyn Any>>) -> LayoutData {
        LayoutData {
            ctx,
            fields: None,
            index_based_layout_orientation: 0,
            next_token: 1,
            measure_invalidated: Vec::new(),
            arrange_invalidated: Vec::new(),
        }
    }
}

fn layout_initialize_default(_layout: &DependencyObject, _context: &Strong<DependencyObject>) {}

fn layout_uninitialize_default(_layout: &DependencyObject, _context: &Strong<DependencyObject>) {}

static DEFAULT_LAYOUT_OVERRIDES: LayoutOverrides = LayoutOverrides {
    initialize_for_context_core: Some(layout_initialize_default),
    uninitialize_for_context_core: Some(layout_uninitialize_default),
    create_default_item_transition_provider: None,
};

pub(crate) static LAYOUT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LAYOUT),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_layout),
    overrides: Some(&DEFAULT_LAYOUT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_layout(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_layout_object(type_index, &LAYOUT_VTABLE, None)
}

/// Allocates a layout object with its [`LayoutData`] class data (the create path shared by
/// `Layout` and its subclasses).
pub(crate) fn create_layout_object(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
    ctx: Option<Rc<dyn Any>>,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(LayoutData::new(ctx));
    object
}

/// Allocates a built-in layout object carrying its configuration `fields`.
pub(crate) fn create_layout_object_with_fields(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
    ctx: Option<Rc<dyn Any>>,
    fields: Rc<dyn Any>,
) -> Strong<DependencyObject> {
    let object = create_layout_object(type_index, vtable, ctx);
    object.class_data_mut::<LayoutData, _>(|data| data.fields = Some(fields));
    object
}

/// A built-in layout's configuration fields, when they are a `T`.
pub(crate) fn layout_fields<T: 'static>(layout: &DependencyObject) -> Option<Rc<T>> {
    layout
        .class_data::<LayoutData, _>(|data| data.fields.clone())
        .flatten()
        .and_then(|fields| fields.downcast::<T>().ok())
}

/// Whether `object` is a `Layout` (or derived).
pub(crate) fn is_layout(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_LAYOUT), object.type_index())
}

/// The layout context a virtualizing layout override receives (`Layout.cpp:49-64`): a
/// `VirtualizingLayoutContext` unchanged, else the `LayoutContextAdapter` of a non-virtualizing
/// context.
pub(crate) fn get_virtualizing_layout_context(
    context: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    if is_virtualizing_layout_context(context) {
        return Some(context.clone());
    }
    if is_non_virtualizing_layout_context(context) {
        return Some(layout_context_adapter::adapter_for(context));
    }
    None
}

/// The layout context a non-virtualizing layout override receives (`Layout.cpp:66-81`): a
/// `NonVirtualizingLayoutContext` unchanged, else the adapter of a virtualizing context
/// (`VirtualLayoutContextAdapter.cpp`).
fn get_non_virtualizing_layout_context(
    context: &Strong<DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    adapter_or_self(context)
}

/// Whether `layout` implements the virtualizing layout overridables (`Layout.cpp`'s
/// `try_as<IVirtualizingLayoutOverrides>`).
pub(crate) fn is_virtualizing_layout(layout: &DependencyObject) -> bool {
    layout
        .class()
        .overrides_chain::<VirtualizingLayoutOverrides>()
        .next()
        .is_some()
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Layout`.
pub struct Layout;

impl Layout {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LAYOUT_VTABLE
    }

    /// Creates a base `Layout` (no measure or arrange override).
    pub fn create() -> Strong<DependencyObject> {
        create_layout(TypeIndex(TYPE_LAYOUT))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and may carry a layout
    /// overrides table; `ctx` is the subclass's state, read back with [`Self::ctx`].
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        create_layout_object(type_index, vtable, ctx)
    }

    /// The subclass context passed to [`Self::create_derived`].
    pub fn ctx(layout: &DependencyObject) -> Option<Rc<dyn Any>> {
        layout
            .class_data::<LayoutData, _>(|data| data.ctx.clone())
            .flatten()
    }

    /// `InitializeForContext(context)` (`Layout.cpp:85-102`).
    pub fn initialize_for_context(
        layout: &DependencyObject,
        context: &Strong<DependencyObject>,
    ) {
        if is_virtualizing_layout(layout) {
            if let Some(context) = get_virtualizing_layout_context(context)
                && let Some(hook) = layout
                    .class()
                    .overrides_chain::<VirtualizingLayoutOverrides>()
                    .find_map(|table| table.initialize_for_context_core)
            {
                hook(layout, &context);
            }
            return;
        }
        if is_non_virtualizing_layout(layout) {
            if let Some(context) = get_non_virtualizing_layout_context(context)
                && let Some(hook) = layout
                    .class()
                    .overrides_chain::<NonVirtualizingLayoutOverrides>()
                    .find_map(|table| table.initialize_for_context_core)
            {
                hook(layout, &context);
            }
            return;
        }
        if let Some(hook) = layout
            .class()
            .overrides_chain::<LayoutOverrides>()
            .find_map(|table| table.initialize_for_context_core)
        {
            hook(layout, context);
        }
    }

    /// `UninitializeForContext(context)` (`Layout.cpp:104-121`).
    pub fn uninitialize_for_context(
        layout: &DependencyObject,
        context: &Strong<DependencyObject>,
    ) {
        if is_virtualizing_layout(layout) {
            if let Some(context) = get_virtualizing_layout_context(context)
                && let Some(hook) = layout
                    .class()
                    .overrides_chain::<VirtualizingLayoutOverrides>()
                    .find_map(|table| table.uninitialize_for_context_core)
            {
                hook(layout, &context);
            }
            return;
        }
        if is_non_virtualizing_layout(layout) {
            if let Some(context) = get_non_virtualizing_layout_context(context)
                && let Some(hook) = layout
                    .class()
                    .overrides_chain::<NonVirtualizingLayoutOverrides>()
                    .find_map(|table| table.uninitialize_for_context_core)
            {
                hook(layout, &context);
            }
            return;
        }
        if let Some(hook) = layout
            .class()
            .overrides_chain::<LayoutOverrides>()
            .find_map(|table| table.uninitialize_for_context_core)
        {
            hook(layout, context);
        }
    }

    /// `Measure(context, availableSize)` (`Layout.cpp:123-143`).
    pub fn measure(
        layout: &DependencyObject,
        context: &Strong<DependencyObject>,
        available_size: SizeF,
    ) -> SizeF {
        if is_virtualizing_layout(layout) {
            let Some(context) = get_virtualizing_layout_context(context) else {
                return SizeF::default();
            };
            return layout
                .class()
                .overrides_chain::<VirtualizingLayoutOverrides>()
                .find_map(|table| table.measure_override)
                .map_or(SizeF::default(), |hook| hook(layout, &context, available_size));
        }
        if is_non_virtualizing_layout(layout) {
            let Some(context) = get_non_virtualizing_layout_context(context) else {
                return SizeF::default();
            };
            return layout
                .class()
                .overrides_chain::<NonVirtualizingLayoutOverrides>()
                .find_map(|table| table.measure_override)
                .map_or(SizeF::default(), |hook| hook(layout, &context, available_size));
        }
        SizeF::default()
    }

    /// `Arrange(context, finalSize)` (`Layout.cpp:145-164`).
    pub fn arrange(
        layout: &DependencyObject,
        context: &Strong<DependencyObject>,
        final_size: SizeF,
    ) -> SizeF {
        if is_virtualizing_layout(layout) {
            let Some(context) = get_virtualizing_layout_context(context) else {
                return final_size;
            };
            return layout
                .class()
                .overrides_chain::<VirtualizingLayoutOverrides>()
                .find_map(|table| table.arrange_override)
                .map_or(final_size, |hook| hook(layout, &context, final_size));
        }
        if is_non_virtualizing_layout(layout) {
            let Some(context) = get_non_virtualizing_layout_context(context) else {
                return final_size;
            };
            return layout
                .class()
                .overrides_chain::<NonVirtualizingLayoutOverrides>()
                .find_map(|table| table.arrange_override)
                .map_or(final_size, |hook| hook(layout, &context, final_size));
        }
        final_size
    }

    /// `CreateDefaultItemTransitionProvider()`: the base default is none; a virtualizing or
    /// non-virtualizing layout may override it in its own overrides table (as `Layout.cpp`'s
    /// virtual does).
    pub fn create_default_item_transition_provider(
        layout: &DependencyObject,
    ) -> Option<Strong<DependencyObject>> {
        if is_virtualizing_layout(layout) {
            if let Some(hook) = layout
                .class()
                .overrides_chain::<VirtualizingLayoutOverrides>()
                .find_map(|table| table.create_default_item_transition_provider)
            {
                return hook(layout);
            }
        } else if is_non_virtualizing_layout(layout)
            && let Some(hook) = layout
                .class()
                .overrides_chain::<NonVirtualizingLayoutOverrides>()
                .find_map(|table| table.create_default_item_transition_provider)
        {
            return hook(layout);
        }
        layout
            .class()
            .overrides_chain::<LayoutOverrides>()
            .find_map(|table| table.create_default_item_transition_provider)
            .and_then(|hook| hook(layout))
    }

    /// `Layout.InvalidateMeasure` (`Layout.cpp:190-193`): raises `MeasureInvalidated`.
    pub fn invalidate_measure(layout: &DependencyObject) {
        let handlers = layout
            .class_data::<LayoutData, _>(|data| data.measure_invalidated.clone())
            .unwrap_or_default();
        for (_, callback, ctx) in handlers {
            if let Some(_nested) = handler_nesting::enter(
                Raised::Text("The handlers of Layout.MeasureInvalidated keep calling each other."),
                callback as usize,
                ctx.addr(),
                Some(layout),
                Listener::Framework,
            ) {
                callback(ctx);
            }
        }
    }

    /// `Layout.InvalidateArrange` (`Layout.cpp:195-198`): raises `ArrangeInvalidated`.
    pub fn invalidate_arrange(layout: &DependencyObject) {
        let handlers = layout
            .class_data::<LayoutData, _>(|data| data.arrange_invalidated.clone())
            .unwrap_or_default();
        for (_, callback, ctx) in handlers {
            if let Some(_nested) = handler_nesting::enter(
                Raised::Text("The handlers of Layout.ArrangeInvalidated keep calling each other."),
                callback as usize,
                ctx.addr(),
                Some(layout),
                Listener::Framework,
            ) {
                callback(ctx);
            }
        }
    }

    /// Subscribes to `MeasureInvalidated`; returns the token for
    /// [`Self::remove_measure_invalidated_handler`].
    pub fn add_measure_invalidated_handler(
        layout: &DependencyObject,
        callback: LayoutInvalidatedFn,
        ctx: *mut c_void,
    ) -> u64 {
        layout
            .class_data_mut::<LayoutData, _>(|data| {
                let token = data.next_token;
                data.next_token += 1;
                data.measure_invalidated.push((token, callback, ctx));
                token
            })
            .unwrap_or(0)
    }

    /// Unsubscribes a `MeasureInvalidated` handler.
    pub fn remove_measure_invalidated_handler(layout: &DependencyObject, token: u64) {
        layout.class_data_mut::<LayoutData, _>(|data| {
            data.measure_invalidated.retain(|(t, _, _)| *t != token);
        });
    }

    /// Subscribes to `ArrangeInvalidated`; returns the token for
    /// [`Self::remove_arrange_invalidated_handler`].
    pub fn add_arrange_invalidated_handler(
        layout: &DependencyObject,
        callback: LayoutInvalidatedFn,
        ctx: *mut c_void,
    ) -> u64 {
        layout
            .class_data_mut::<LayoutData, _>(|data| {
                let token = data.next_token;
                data.next_token += 1;
                data.arrange_invalidated.push((token, callback, ctx));
                token
            })
            .unwrap_or(0)
    }

    /// Unsubscribes an `ArrangeInvalidated` handler.
    pub fn remove_arrange_invalidated_handler(layout: &DependencyObject, token: u64) {
        layout.class_data_mut::<LayoutData, _>(|data| {
            data.arrange_invalidated.retain(|(t, _, _)| *t != token);
        });
    }

    /// `IndexBasedLayoutOrientation` (`Layout.cpp:42-45`).
    pub fn index_based_layout_orientation(layout: &DependencyObject) -> i64 {
        layout
            .class_data::<LayoutData, _>(|data| data.index_based_layout_orientation)
            .unwrap_or(0)
    }

    /// `Layout.SetIndexBasedLayoutOrientation` (`Layout.cpp:200-203`): stores the orientation
    /// and updates the read-only property.
    pub fn set_index_based_layout_orientation(layout: &DependencyObject, orientation: i64) {
        layout.class_data_mut::<LayoutData, _>(|data| {
            data.index_based_layout_orientation = orientation;
        });
        let _ = layout.set_value_internal(
            PropertyIndex(PROP_LAYOUT_INDEXBASEDLAYOUTORIENTATION),
            Value::Enum(orientation),
        );
    }
}
