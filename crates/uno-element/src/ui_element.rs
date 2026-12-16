//! `Microsoft.UI.Xaml.UIElement`: the base class of every element (TREE-01 structure).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp
//!   winui@14364e6c src/dxaml/xcp/components/elements/UIElement.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/UIElement_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.cs
//! Implements: Microsoft.UI.Xaml.UIElement
//!
//! Phase 2 lands the object-model slice: the class vtable in the
//! DependencyObject -> UIElement -> FrameworkElement chain, the type check other element
//! classes use, and `AddHandler`/`RemoveHandler` (`CUIElement::AddEventListener`, :1880-1925;
//! a Loaded handler added to a live element joins the pending Loaded list). Enter/Leave
//! (`EnterImpl` :1251, `LeaveImpl` :1625) are the iterative walks in `live_tree`.
//! Layout and rendering are Phase 3 (those members are reported as not present by the port
//! tracker).

use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::TYPE_UIELEMENT;
use uno_props::{ClassVTable, DependencyObject};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::event_manager::{add_handler_record, remove_handler_record};
use crate::routed_event::{EventIndex, HandlerToken, ReleaseFn, RoutedEventHandlerFn};

pub(crate) static UI_ELEMENT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UIELEMENT),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: None,
    validate_set: None,
    on_property_changed: None,
    default_value: None,
    drain_class_data: None,
    for_each_child: None,
};

/// Entry points for `Microsoft.UI.Xaml.UIElement`; instances are `Strong<DependencyObject>`
/// like every other object.
pub struct UIElement;

impl UIElement {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &UI_ELEMENT_VTABLE
    }

    /// Registers `handler` for `event` on `element` (`UIElement.AddHandler`; also what `+=`
    /// does, with `handled_events_too == false`). Handlers on one element run in registration
    /// order. `release`, when given, is called once with `ctx` when the handler is removed or
    /// the element is freed; `ctx` must not hold a strong reference to `element` (use a weak
    /// one) or the element can never be freed.
    pub fn add_handler(
        element: &Strong<DependencyObject>,
        event: EventIndex,
        handler: RoutedEventHandlerFn,
        ctx: *mut c_void,
        release: Option<ReleaseFn>,
        handled_events_too: bool,
    ) -> HandlerToken {
        add_handler_record(element, event, handler, ctx, release, handled_events_too)
    }

    /// Removes the handler registered under `token` and calls its `release` once. Returns
    /// whether a handler was removed (an unknown token is a no-op, as in WinUI).
    pub fn remove_handler(element: &DependencyObject, token: HandlerToken) -> bool {
        remove_handler_record(element, token).is_some()
    }
}

/// Whether `object` is a `UIElement` or a subclass (WinUI `OfTypeByIndex<KnownTypeIndex::UIElement>`).
pub(crate) fn is_ui_element(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_UIELEMENT), object.type_index())
}

/// Whether `candidate` is `node` itself or one of `node`'s ancestors: adding it as a child
/// would make a cycle (`CDOCollection::CycleCheck`).
pub(crate) fn is_self_or_ancestor(
    node: &Strong<DependencyObject>,
    candidate: &Strong<DependencyObject>,
) -> bool {
    let mut ancestor = Some(node.clone());
    while let Some(current) = ancestor {
        if current.ptr_eq(candidate) {
            return true;
        }
        ancestor = current.parent();
    }
    false
}
