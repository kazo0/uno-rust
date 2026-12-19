//! `Microsoft.UI.Xaml.Controls.LayoutContext`: the base context a `Layout` receives during
//! measure and arrange (LAYT-04, D-07, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/LayoutContext.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/LayoutContext.cs
//! Implements: Microsoft.UI.Xaml.Controls.LayoutContext
//!
//! `LayoutState` is the layout's per-host state object (`LayoutContext.cpp:217-239`). The
//! public get/set routes to the class's `LayoutStateCore` override; a subclass supplies it in a
//! [`LayoutContextOverrides`] table on its `ClassVTable::overrides` slot. The base table keeps
//! the state in the context object's class data (`LayoutContextData::layout_state`).
//!
//! Every context object (public or internal, such as `RepeaterLayoutContext` and
//! `VirtualLayoutContextAdapter`) carries a [`LayoutContextData`] in its class data: the layout
//! state, the lazily created adapter to the other context kind, and the owner weak reference.
//! An adapter forwards `LayoutState` to its wrapped context through `state_owner`, so the state
//! stays one object per repeater, as WinUI's `VirtualLayoutContextAdapter::LayoutStateCore`
//! does (VirtualLayoutContextAdapter.cpp:616-631).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_LAYOUTCONTEXT;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

/// `LayoutStateCore` getter.
pub type LayoutStateGetCoreFn = fn(context: &DependencyObject) -> Value;
/// `LayoutStateCore` setter.
pub type LayoutStateSetCoreFn = fn(context: &DependencyObject, state: Value);

/// The overridables of `LayoutContext`. A `None` slot inherits the base class's.
pub struct LayoutContextOverrides {
    pub layout_state_core: Option<LayoutStateGetCoreFn>,
    pub layout_state_set_core: Option<LayoutStateSetCoreFn>,
}

impl LayoutContextOverrides {
    /// A table that overrides nothing.
    pub const NONE: LayoutContextOverrides = LayoutContextOverrides {
        layout_state_core: None,
        layout_state_set_core: None,
    };
}

/// Per-context state stored in every context object's class data.
pub(crate) struct LayoutContextData {
    /// The layout's state object when this context stores it (`LayoutState`).
    pub(crate) layout_state: Value,
    /// The context this context forwards `LayoutState` to (an adapter's wrapped context).
    pub(crate) state_owner: Option<Weak<DependencyObject>>,
    /// The lazily created `NonVirtualizingLayoutContext` adapter of a virtualizing context.
    pub(crate) non_virtualizing_adapter: Option<Weak<DependencyObject>>,
    /// The lazily created `LayoutContextAdapter` of a non-virtualizing context
    /// (`m_contextAdapter`, held strongly; the adapter holds this context weakly).
    pub(crate) virtualizing_adapter: Option<Strong<DependencyObject>>,
    /// The owning `ItemsRepeater` of a `RepeaterLayoutContext`.
    pub(crate) element_owner: Option<Weak<DependencyObject>>,
}

impl Default for LayoutContextData {
    fn default() -> LayoutContextData {
        LayoutContextData {
            layout_state: Value::Null,
            state_owner: None,
            non_virtualizing_adapter: None,
            virtualizing_adapter: None,
            element_owner: None,
        }
    }
}

static DEFAULT_LAYOUT_CONTEXT_OVERRIDES: LayoutContextOverrides = LayoutContextOverrides {
    layout_state_core: Some(default_layout_state_get),
    layout_state_set_core: Some(default_layout_state_set),
};

fn default_layout_state_get(context: &DependencyObject) -> Value {
    if let Some(owner) = context
        .class_data::<LayoutContextData, _>(|data| data.state_owner.as_ref().and_then(Weak::upgrade))
        .flatten()
    {
        return owner
            .class_data::<LayoutContextData, _>(|data| data.layout_state.clone())
            .unwrap_or(Value::Null);
    }
    context
        .class_data::<LayoutContextData, _>(|data| data.layout_state.clone())
        .unwrap_or(Value::Null)
}

fn default_layout_state_set(context: &DependencyObject, state: Value) {
    if let Some(owner) = context
        .class_data::<LayoutContextData, _>(|data| data.state_owner.as_ref().and_then(Weak::upgrade))
        .flatten()
    {
        owner.class_data_mut::<LayoutContextData, _>(|data| data.layout_state = state);
        return;
    }
    context.class_data_mut::<LayoutContextData, _>(|data| data.layout_state = state);
}

pub(crate) static LAYOUT_CONTEXT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_LAYOUTCONTEXT),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_layout_context),
    overrides: Some(&DEFAULT_LAYOUT_CONTEXT_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_layout_context(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_layout_context_object(type_index, &LAYOUT_CONTEXT_VTABLE)
}

/// Allocates a context object with its [`LayoutContextData`] class data (the create path shared
/// by `LayoutContext` and its subclasses, public and internal).
pub(crate) fn create_layout_context_object(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(LayoutContextData::default());
    object
}

/// Reads or mutates a context object's [`LayoutContextData`].
pub(crate) fn with_context_data<R>(
    context: &DependencyObject,
    f: impl FnOnce(&mut LayoutContextData) -> R,
) -> Option<R> {
    context.class_data_mut::<LayoutContextData, _>(f)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.LayoutContext`.
pub struct LayoutContext;

impl LayoutContext {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &LAYOUT_CONTEXT_VTABLE
    }

    /// Creates a base `LayoutContext` (no state storage beyond `LayoutState`).
    pub fn create() -> Strong<DependencyObject> {
        create_layout_context(TypeIndex(TYPE_LAYOUTCONTEXT))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and may carry a
    /// [`LayoutContextOverrides`] table.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
    ) -> Strong<DependencyObject> {
        create_layout_context_object(type_index, vtable)
    }

    /// `LayoutState`: the layout's state object for this context.
    pub fn layout_state(context: &DependencyObject) -> Value {
        if let Some(hook) = context
            .class()
            .overrides_chain::<LayoutContextOverrides>()
            .find_map(|table| table.layout_state_core)
        {
            return hook(context);
        }
        context
            .class_data::<LayoutContextData, _>(|data| data.layout_state.clone())
            .unwrap_or(Value::Null)
    }

    /// Sets `LayoutState` through the class's `LayoutStateCore` override.
    pub fn set_layout_state(context: &DependencyObject, state: Value) {
        if let Some(hook) = context
            .class()
            .overrides_chain::<LayoutContextOverrides>()
            .find_map(|table| table.layout_state_set_core)
        {
            hook(context, state);
            return;
        }
        context.class_data_mut::<LayoutContextData, _>(|data| data.layout_state = state);
    }
}
