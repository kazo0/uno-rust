//! `Microsoft.UI.Xaml.Controls.DataTemplateSelector`: app logic that picks a `DataTemplate` per
//! item (TMPL-05).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DataTemplateSelector_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/DataTemplateSelector.cs
//! Implements: Microsoft.UI.Xaml.Controls.DataTemplateSelector
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_DataTemplateSelector.cs
//!
//! `SelectTemplate(item, container)` calls the `SelectTemplateCore(item, container)` overridable
//! and `SelectTemplate(item)` calls `SelectTemplateCore(item)`. Both defaults return null
//! (`SelectTemplateCoreImpl`/`SelectTemplateForItemCoreImpl`). Uno's base implementation throws
//! for a null container; WinUI does not, and WinUI wins (D-02).
//!
//! A subclass supplies its overrides in a [`DataTemplateSelectorOverrides`] table on its own
//! `ClassVTable::overrides` slot (base chained to [`DataTemplateSelector::class_vtable`]), and
//! may carry state in a context object ([`DataTemplateSelector::create_derived`]). A result that
//! is not a `DataTemplate` is treated as null.
//!
//! `DataTemplateSelector` is an `IElementFactory` (`GetElementImpl` / `RecycleElementImpl`,
//! DataTemplateSelector_Partial.cpp:21-58): `GetElement` selects with `SelectTemplate(item)`,
//! falls back to `SelectTemplate(item, null)`, and asks the selected `DataTemplate` for an
//! element; `RecycleElement` hands the element back to the template that produced it.

use std::any::Any;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_DATATEMPLATESELECTOR;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::data_template::{DataTemplate, selected_template};
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

/// `SelectTemplateCore(item, container)`: `container` is `None` when the caller passed null.
pub type SelectTemplateCoreFn = fn(
    selector: &DependencyObject,
    item: &Value,
    container: Option<&DependencyObject>,
) -> Option<Strong<DependencyObject>>;

/// `SelectTemplateCore(item)` (the `SelectTemplateForItem` overload).
pub type SelectTemplateForItemCoreFn =
    fn(selector: &DependencyObject, item: &Value) -> Option<Strong<DependencyObject>>;

/// The overridables of `DataTemplateSelector`. A `None` slot inherits the base class's.
pub struct DataTemplateSelectorOverrides {
    pub select_template_core: Option<SelectTemplateCoreFn>,
    pub select_template_for_item_core: Option<SelectTemplateForItemCoreFn>,
}

/// Per-selector state: the subclass's context object.
struct DataTemplateSelectorData {
    ctx: Option<Rc<dyn Any>>,
}

pub(crate) static DATA_TEMPLATE_SELECTOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DATATEMPLATESELECTOR),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_data_template_selector),
    ..ClassVTable::EMPTY
};

fn create_data_template_selector(type_index: TypeIndex) -> Strong<DependencyObject> {
    let selector = DependencyObject::with_type(type_index, &DATA_TEMPLATE_SELECTOR_VTABLE);
    selector.set_class_data(DataTemplateSelectorData { ctx: None });
    selector
}

/// Keeps only a `DataTemplate` result.
fn data_template_only(result: Option<Strong<DependencyObject>>) -> Option<Strong<DependencyObject>> {
    result.filter(|template| DataTemplate::is_data_template(template))
}

/// Entry points for `Microsoft.UI.Xaml.Controls.DataTemplateSelector`.
pub struct DataTemplateSelector;

impl DataTemplateSelector {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &DATA_TEMPLATE_SELECTOR_VTABLE
    }

    /// A base selector (selects nothing).
    pub fn create() -> Strong<DependencyObject> {
        create_data_template_selector(TypeIndex(TYPE_DATATEMPLATESELECTOR))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and carries a
    /// [`DataTemplateSelectorOverrides`] table; `ctx` is the subclass's state.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        let selector = DependencyObject::with_type(type_index, vtable);
        selector.set_class_data(DataTemplateSelectorData { ctx });
        selector
    }

    /// The subclass context passed to [`Self::create_derived`].
    pub fn ctx(selector: &DependencyObject) -> Option<Rc<dyn Any>> {
        selector
            .class_data::<DataTemplateSelectorData, _>(|data| data.ctx.clone())
            .flatten()
    }

    /// Whether `object` is a `DataTemplateSelector` (or derived).
    pub fn is_data_template_selector(object: &DependencyObject) -> bool {
        object
            .class_data::<DataTemplateSelectorData, _>(|_| ())
            .is_some()
    }

    /// `SelectTemplate(item, container)`.
    pub fn select_template(
        selector: &DependencyObject,
        item: &Value,
        container: Option<&DependencyObject>,
    ) -> Option<Strong<DependencyObject>> {
        let core = selector
            .class()
            .overrides_chain::<DataTemplateSelectorOverrides>()
            .find_map(|table| table.select_template_core)?;
        data_template_only(core(selector, item, container))
    }

    /// `SelectTemplate(item)` (`SelectTemplateForItem`).
    pub fn select_template_for_item(
        selector: &DependencyObject,
        item: &Value,
    ) -> Option<Strong<DependencyObject>> {
        let core = selector
            .class()
            .overrides_chain::<DataTemplateSelectorOverrides>()
            .find_map(|table| table.select_template_for_item_core)?;
        data_template_only(core(selector, item))
    }

    /// `IElementFactory.GetElement(args)` (`DataTemplateSelector::GetElementImpl`,
    /// DataTemplateSelector_Partial.cpp:21-45): `None` when no template is selected.
    pub fn get_element(
        selector: &DependencyObject,
        data: &Value,
        parent: Option<&Strong<DependencyObject>>,
    ) -> Option<Strong<DependencyObject>> {
        // SelectTemplateForItem was not implemented or returned null: fall back to the
        // SelectTemplate overload with a null container.
        let template = Self::select_template_for_item(selector, data)
            .or_else(|| Self::select_template(selector, data, None))?;
        DataTemplate::get_element(&template, parent)
    }

    /// `IElementFactory.RecycleElement(args)` (`DataTemplateSelector::RecycleElementImpl`,
    /// DataTemplateSelector_Partial.cpp:47-58): back into the template that produced it.
    pub fn recycle_element(element: &Strong<DependencyObject>, parent: Option<&Strong<DependencyObject>>) {
        if let Some(template) = selected_template(element) {
            DataTemplate::recycle_element(&template, element, parent);
        }
    }
}
