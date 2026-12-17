//! `Microsoft.UI.Xaml.Controls.ControlTemplate`: a control's visual tree recipe with a
//! `TargetType` (TMPL-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Template.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp (ApplyTemplate :1314-1360)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ControlTemplate.cs
//! Implements: Microsoft.UI.Xaml.Controls.ControlTemplate
//!
//! A code-authored template is a [`TemplateFactory`] whose function builds the tree, names its
//! parts and records its `TemplateBinding`s:
//!
//! ```ignore
//! fn button_like_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
//!     let root = Border::create();
//!     let _ = cx.register_name("RootBorder", &root);
//!     cx.template_bind(&root, PropertyIndex(PROP_BORDER_BACKGROUND), PropertyIndex(PROP_CONTROL_BACKGROUND));
//!     root
//! }
//! let template = ControlTemplate::create(TemplateFactory::new(button_like_template));
//! ```
//!
//! `TargetType` is validated when the template is applied: a control whose type is not
//! assignable to it gets `PropertyError::TypeMismatch` (WinUI `ValidateTargetType`,
//! framework.cpp:1350-1360).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_CONTROLTEMPLATE;
use uno_props::{ClassVTable, DependencyObject};
use uno_styling::ResourceScope;

use crate::framework_template::{
    FRAMEWORK_TEMPLATE_VTABLE, FrameworkTemplate, FrameworkTemplateData, TemplateFactory,
    create_template,
};

pub(crate) static CONTROL_TEMPLATE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTROLTEMPLATE),
    base: Some(&FRAMEWORK_TEMPLATE_VTABLE),
    create: Some(create_control_template),
    ..ClassVTable::EMPTY
};

fn create_control_template(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_template(type_index, &CONTROL_TEMPLATE_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ControlTemplate`; instances are
/// `Strong<DependencyObject>`.
pub struct ControlTemplate;

impl ControlTemplate {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CONTROL_TEMPLATE_VTABLE
    }

    /// A template with `factory` as its recipe and no `TargetType`.
    pub fn create(factory: TemplateFactory) -> Strong<DependencyObject> {
        let template = create_control_template(TypeIndex(TYPE_CONTROLTEMPLATE));
        FrameworkTemplate::set_factory(&template, factory);
        template
    }

    /// A template with a `TargetType`.
    pub fn create_for_target(target: TypeIndex, factory: TemplateFactory) -> Strong<DependencyObject> {
        let template = Self::create(factory);
        Self::set_target_type(&template, Some(target));
        template
    }

    /// A template whose members resolve resources in `scope` (the dictionaries captured where
    /// the template is defined, 04-02).
    pub fn create_with_scope(
        target: Option<TypeIndex>,
        factory: TemplateFactory,
        scope: ResourceScope,
    ) -> Strong<DependencyObject> {
        let template = Self::create(factory);
        Self::set_target_type(&template, target);
        FrameworkTemplate::set_resource_scope(&template, scope);
        template
    }

    /// Whether `object` is a `ControlTemplate`.
    pub fn is_control_template(object: &DependencyObject) -> bool {
        std::ptr::eq(object.class(), &CONTROL_TEMPLATE_VTABLE)
    }

    /// `ControlTemplate.TargetType`.
    pub fn target_type(template: &DependencyObject) -> Option<TypeIndex> {
        template
            .class_data::<FrameworkTemplateData, _>(|data| data.target_type)
            .flatten()
    }

    /// Sets `ControlTemplate.TargetType`.
    pub fn set_target_type(template: &DependencyObject, target: Option<TypeIndex>) {
        template.class_data_mut::<FrameworkTemplateData, _>(|data| data.target_type = target);
    }
}
