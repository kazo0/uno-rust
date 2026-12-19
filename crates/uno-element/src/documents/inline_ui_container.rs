//! `Microsoft.UI.Xaml.Documents.InlineUIContainer`: an element hosted inside a text flow
//! (CTRL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/TextLayout/InlineUIContainer.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/InlineUIContainer_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/InlineUIContainer.Properties.cs
//! Implements: Microsoft.UI.Xaml.Documents.InlineUIContainer
//!
//! `CInlineUIContainer` (`InlineUIContainer.cpp`): a sealed `Inline` with a `Child` UIElement.
//! Setting `Child` detaches the previous child and logically parents the new one
//! (`AddLogicalChild`/`RemoveLogicalChild`), and the owning text block is invalidated
//! (`InlineUIContainer.Properties.cs` `OnChildChanged`). WinUI only supports the container in
//! a `RichTextBlock`; adding one to a `TextBlock` throws (enforced by `InlineCollection`,
//! `Given_TextBlock.When_InlineUIContainer_Added_To_TextBlock_Throws`). The measure/arrange
//! helpers host the child at its run position when a rich-text layout consumes it.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_INLINEUICONTAINER_CHILD, TYPE_INLINEUICONTAINER, TYPE_UIELEMENT};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_types::{RectF, SizeF};

use crate::inline::{INLINE_VTABLE, notify_inline_tree_changed};
use crate::ui_element::UIElement;

pub(crate) static INLINE_UI_CONTAINER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_INLINEUICONTAINER),
    base: Some(&INLINE_VTABLE),
    create: Some(create_inline_ui_container),
    on_property_changed: Some(inline_ui_container_property_changed),
    ..ClassVTable::EMPTY
};

fn create_inline_ui_container(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &INLINE_UI_CONTAINER_VTABLE)
}

fn inline_ui_container_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = INLINE_UI_CONTAINER_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property != PropertyIndex(PROP_INLINEUICONTAINER_CHILD) {
        return;
    }
    let container = Weak::from_ref(object).upgrade();
    // RemoveLogicalChild: clear the old child's logical parent when it is this container.
    if let Value::Object(old_child) = &change.old_value
        && let Some(container) = &container
        && old_child
            .parent()
            .is_some_and(|parent| parent.ptr_eq(container))
    {
        old_child.set_parent(None);
    }
    // AddLogicalChild: the new child's logical parent is the container.
    if let Value::Object(new_child) = &change.new_value
        && let Some(container) = &container
        && is_assignable_from(TypeIndex(TYPE_UIELEMENT), new_child.type_index())
    {
        new_child.set_parent(Some(container));
    }
    // `InlineUIContainer.Properties.cs` `OnChildChanged`: invalidate the inline tree.
    notify_inline_tree_changed(object, true);
}

/// Entry points for `Microsoft.UI.Xaml.Documents.InlineUIContainer`.
pub struct InlineUIContainer;

impl InlineUIContainer {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &INLINE_UI_CONTAINER_VTABLE
    }

    /// Creates an empty container.
    pub fn create() -> Strong<DependencyObject> {
        create_inline_ui_container(TypeIndex(TYPE_INLINEUICONTAINER))
    }

    /// Whether `object` is an `InlineUIContainer`.
    pub fn is_inline_ui_container(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_INLINEUICONTAINER), object.type_index())
    }

    /// `InlineUIContainer.Child`, when set.
    pub fn child(container: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match container.get_value(PropertyIndex(PROP_INLINEUICONTAINER_CHILD)) {
            Value::Object(child) => Some(child),
            _ => None,
        }
    }

    /// Sets `InlineUIContainer.Child`.
    pub fn set_child(
        container: &DependencyObject,
        child: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        container.set_value(
            PropertyIndex(PROP_INLINEUICONTAINER_CHILD),
            child.map_or(Value::Null, |child| Value::Object(child.clone())),
        )
    }

    /// Measures the hosted child at its run position, returning its desired size.
    pub fn measure_child(container: &DependencyObject, available: SizeF) -> SizeF {
        let Some(child) = Self::child(container) else {
            return SizeF::default();
        };
        UIElement::measure(&child, available);
        UIElement::desired_size(&child)
    }

    /// Arranges the hosted child at its run position, returning its render size.
    pub fn arrange_child(container: &DependencyObject, rect: RectF) -> SizeF {
        let Some(child) = Self::child(container) else {
            return SizeF::default();
        };
        UIElement::arrange(&child, rect);
        UIElement::render_size(&child)
    }
}
