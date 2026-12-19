//! `Microsoft.UI.Xaml.Documents.TextElement` and `Inline`: the base of `Run`, `Span` and
//! `LineBreak` (REND-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/TextBlock/Inline.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/Inline.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/TextElement.cs
//! Implements: Microsoft.UI.Xaml.Documents.Inline, Microsoft.UI.Xaml.Documents.TextElement
//!
//! An inline inherits its formatting (font family/size/weight/style/stretch, foreground,
//! character spacing, text scale, decorations) through the parent link set by `InlineCollection`
//! (the owning `TextBlock` or `Span`), which the Phase 2 text-formatting family resolves lazily
//! on read. Changing a formatting property on an inline invalidates the owning `TextBlock`.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_TEXTELEMENT_CHARACTERSPACING, PROP_TEXTELEMENT_FONTFAMILY, PROP_TEXTELEMENT_FONTSIZE,
    PROP_TEXTELEMENT_FONTSTRETCH, PROP_TEXTELEMENT_FONTSTYLE, PROP_TEXTELEMENT_FONTWEIGHT,
    PROP_TEXTELEMENT_FOREGROUND, PROP_TEXTELEMENT_ISTEXTSCALEFACTORENABLED,
    PROP_TEXTELEMENT_LANGUAGE, PROP_TEXTELEMENT_TEXTDECORATIONS, TYPE_INLINE, TYPE_TEXTELEMENT,
    TYPE_TEXTBLOCK, TYPE_UIELEMENT,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::ui_element::UIElement;

/// `TextElement`: abstract base of `Inline` (and `Block`).
pub(crate) static TEXT_ELEMENT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TEXTELEMENT),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    on_property_changed: Some(text_element_property_changed),
    ..ClassVTable::EMPTY
};

/// `Inline`: abstract base of `Run`, `Span` and `LineBreak`.
pub(crate) static INLINE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_INLINE),
    base: Some(&TEXT_ELEMENT_VTABLE),
    ..ClassVTable::EMPTY
};

/// Entry points for `Microsoft.UI.Xaml.Documents.Inline` (abstract in the API model).
pub struct Inline;

impl Inline {
    /// The class vtable, for base chaining (the abstract class is not activatable).
    pub const fn class_vtable() -> &'static ClassVTable {
        &INLINE_VTABLE
    }

    /// `Inline.XamlRoot`: the `XamlRoot` of the tree containing the inline
    /// (`TextElement.XamlRoot.cs` `XamlRoot.GetForElement`).
    pub fn xaml_root(element: &DependencyObject) -> Option<crate::xaml_root::XamlRoot> {
        TextElement::xaml_root(element)
    }
}

/// Entry points for `Microsoft.UI.Xaml.Documents.TextElement`.
pub struct TextElement;

impl TextElement {
    /// The class vtable, for base chaining.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TEXT_ELEMENT_VTABLE
    }

    /// `TextElement.XamlRoot`: the `XamlRoot` of the `UIElement` owning the inline tree, or
    /// `None` when the inline is not in a live tree (`XamlRoot.GetForElement`).
    pub fn xaml_root(element: &DependencyObject) -> Option<crate::xaml_root::XamlRoot> {
        let mut current = element.parent();
        while let Some(node) = current {
            if is_assignable_from(TypeIndex(TYPE_UIELEMENT), node.type_index()) {
                return UIElement::xaml_root(&node);
            }
            current = node.parent();
        }
        None
    }
}

/// Whether `property` is a text formatting property whose change affects layout.
fn is_layout_formatting(property: PropertyIndex) -> bool {
    matches!(
        property.0,
        PROP_TEXTELEMENT_FONTFAMILY
            | PROP_TEXTELEMENT_FONTSIZE
            | PROP_TEXTELEMENT_FONTSTRETCH
            | PROP_TEXTELEMENT_FONTSTYLE
            | PROP_TEXTELEMENT_FONTWEIGHT
            | PROP_TEXTELEMENT_CHARACTERSPACING
            | PROP_TEXTELEMENT_ISTEXTSCALEFACTORENABLED
            | PROP_TEXTELEMENT_TEXTDECORATIONS
            | PROP_TEXTELEMENT_LANGUAGE
    )
}

/// `TextElement` property hooks (`Inline.cs` `InvalidateInlinesForFormatChange`): a formatting
/// change invalidates the owning `TextBlock`'s measure and render; `Foreground` repaints only.
fn text_element_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if change.property == PropertyIndex(PROP_TEXTELEMENT_FOREGROUND) {
        notify_inline_tree_changed(object, false);
    } else if is_layout_formatting(change.property) {
        notify_inline_tree_changed(object, true);
    }
}

/// The `TextBlock` that owns `object` through the parent chain, if any.
pub(crate) fn root_text_block(object: &DependencyObject) -> Option<Strong<DependencyObject>> {
    let mut current = object.parent();
    while let Some(node) = current {
        if is_assignable_from_text_block(&node) {
            return Some(node);
        }
        current = node.parent();
    }
    None
}

fn is_assignable_from_text_block(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_TEXTBLOCK), object.type_index())
}

/// Invalidates the owning `TextBlock` after an inline tree or formatting change: its `Text` is
/// synchronized with the inline tree and its layout/repaint is invalidated (`measure == false`
/// invalidates render only).
pub(crate) fn notify_inline_tree_changed(object: &DependencyObject, measure: bool) {
    if is_assignable_from_text_block(object) {
        crate::text_block::sync_text_from_inlines(object);
        if measure {
            UIElement::invalidate_measure(object);
        }
        UIElement::invalidate_render(object);
        return;
    }
    let Some(block) = root_text_block(object) else {
        return;
    };
    crate::text_block::sync_text_from_inlines(&block);
    if measure {
        UIElement::invalidate_measure(&block);
    }
    UIElement::invalidate_render(&block);
}
