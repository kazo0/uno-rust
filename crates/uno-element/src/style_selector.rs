//! `Microsoft.UI.Xaml.Controls.StyleSelector`: app logic that picks an item container's
//! `Style` (TMPL-05, `ItemsControl.ItemContainerStyleSelector`).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/StyleSelector_Partial.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/StyleSelector.cs
//! Implements: Microsoft.UI.Xaml.Controls.StyleSelector
//!
//! `SelectStyle(item, container)` calls the `SelectStyleCore` overridable, whose default returns
//! null. A subclass supplies it in a [`StyleSelectorOverrides`] table on its own
//! `ClassVTable::overrides` slot and may carry state in a context object. A result that is not
//! a `Style` is treated as null.

use std::any::Any;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_STYLESELECTOR;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

/// `SelectStyleCore(item, container)`.
pub type SelectStyleCoreFn = fn(
    selector: &DependencyObject,
    item: &Value,
    container: Option<&DependencyObject>,
) -> Option<Strong<DependencyObject>>;

/// The overridables of `StyleSelector`.
pub struct StyleSelectorOverrides {
    pub select_style_core: Option<SelectStyleCoreFn>,
}

struct StyleSelectorData {
    ctx: Option<Rc<dyn Any>>,
}

pub(crate) static STYLE_SELECTOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_STYLESELECTOR),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_style_selector),
    ..ClassVTable::EMPTY
};

fn create_style_selector(type_index: TypeIndex) -> Strong<DependencyObject> {
    let selector = DependencyObject::with_type(type_index, &STYLE_SELECTOR_VTABLE);
    selector.set_class_data(StyleSelectorData { ctx: None });
    selector
}

/// Entry points for `Microsoft.UI.Xaml.Controls.StyleSelector`.
pub struct StyleSelector;

impl StyleSelector {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &STYLE_SELECTOR_VTABLE
    }

    /// A base selector (selects nothing).
    pub fn create() -> Strong<DependencyObject> {
        create_style_selector(TypeIndex(TYPE_STYLESELECTOR))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and carries a
    /// [`StyleSelectorOverrides`] table; `ctx` is the subclass's state.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        let selector = DependencyObject::with_type(type_index, vtable);
        selector.set_class_data(StyleSelectorData { ctx });
        selector
    }

    /// The subclass context passed to [`Self::create_derived`].
    pub fn ctx(selector: &DependencyObject) -> Option<Rc<dyn Any>> {
        selector
            .class_data::<StyleSelectorData, _>(|data| data.ctx.clone())
            .flatten()
    }

    /// `SelectStyle(item, container)`.
    pub fn select_style(
        selector: &DependencyObject,
        item: &Value,
        container: Option<&DependencyObject>,
    ) -> Option<Strong<DependencyObject>> {
        let core = selector
            .class()
            .overrides_chain::<StyleSelectorOverrides>()
            .find_map(|table| table.select_style_core)?;
        core(selector, item, container).filter(|style| uno_styling::Style::is_style(style))
    }
}
