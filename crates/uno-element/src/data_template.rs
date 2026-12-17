//! `Microsoft.UI.Xaml.DataTemplate`: a recipe realised outside any control (TMPL-05 objects).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DataTemplate_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Template.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DataTemplate.cs
//! Implements: Microsoft.UI.Xaml.DataTemplate
//!
//! A `DataTemplate` holds the same [`TemplateFactory`] recipe as a `ControlTemplate`.
//! `LoadContent` (`DataTemplate::LoadContentImpl` -> `CDataTemplate_LoadContent`) runs it with
//! no templated parent: the names it registers go into a fresh namescope owned by the returned
//! root, and a `TemplateBinding` inside it has nothing to bind to (strict mode records
//! `TemplateBindingUnresolved`). Plan 04-13 realises item content through this entry point.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_DATATEMPLATE;
use uno_props::{ClassVTable, DependencyObject};
use uno_styling::ResourceScope;

use crate::framework_template::{
    FRAMEWORK_TEMPLATE_VTABLE, FrameworkTemplate, TemplateFactory, create_template, instantiate,
};

pub(crate) static DATA_TEMPLATE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DATATEMPLATE),
    base: Some(&FRAMEWORK_TEMPLATE_VTABLE),
    create: Some(create_data_template),
    ..ClassVTable::EMPTY
};

fn create_data_template(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_template(type_index, &DATA_TEMPLATE_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.DataTemplate`; instances are `Strong<DependencyObject>`.
pub struct DataTemplate;

impl DataTemplate {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &DATA_TEMPLATE_VTABLE
    }

    /// A data template with `factory` as its recipe.
    pub fn create(factory: TemplateFactory) -> Strong<DependencyObject> {
        let template = create_data_template(TypeIndex(TYPE_DATATEMPLATE));
        FrameworkTemplate::set_factory(&template, factory);
        template
    }

    /// A data template whose members resolve resources in its definition `scope` first.
    pub fn create_with_scope(factory: TemplateFactory, scope: ResourceScope) -> Strong<DependencyObject> {
        let template = Self::create(factory);
        FrameworkTemplate::set_resource_scope(&template, scope);
        template
    }

    /// Whether `object` is a `DataTemplate`.
    pub fn is_data_template(object: &DependencyObject) -> bool {
        std::ptr::eq(object.class(), &DATA_TEMPLATE_VTABLE)
    }

    /// `DataTemplate.LoadContent()`: a new instance of the template's tree, or `None` when the
    /// template has no recipe. Each call builds a fresh tree with its own namescope.
    pub fn load_content(template: &DependencyObject) -> Option<Strong<DependencyObject>> {
        instantiate(template, None).map(|instance| instance.root)
    }
}
