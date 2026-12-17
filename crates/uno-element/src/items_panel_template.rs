//! `Microsoft.UI.Xaml.Controls.ItemsPanelTemplate`: the panel recipe an ItemsControl lays its
//! items out in (TMPL-05 objects).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Template.cpp (CItemsPanelTemplate::LoadContent :189-252)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ItemsPanelTemplate.cs
//! Implements: Microsoft.UI.Xaml.Controls.ItemsPanelTemplate
//!
//! `LoadContent` needs a templated parent (the ItemsControl). With no recipe the default panel
//! is a `StackPanel`; the recipe's root must be a `Panel` (`AG_E_ITEMS_CONTROL_INVALID_PANEL`)
//! with no children (`AG_E_ITEMS_PANEL_TEMPLATE_CHILDREN`). Plan 04-13's ItemsPresenter calls
//! it.

use std::fmt;

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{TYPE_ITEMSPANELTEMPLATE, TYPE_PANEL};
use uno_props::namescope;
use uno_props::{ClassVTable, DependencyObject};

use crate::framework_template::{
    FRAMEWORK_TEMPLATE_VTABLE, FrameworkTemplate, TemplateFactory, create_template, instantiate,
};
use crate::panel::Panel;
use crate::stack_panel::StackPanel;
use crate::ui_element_collection::UIElementCollection;

/// Why an `ItemsPanelTemplate` could not produce a panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemsPanelTemplateError {
    /// The recipe's root is not a `Panel` (`AG_E_ITEMS_CONTROL_INVALID_PANEL`).
    InvalidPanel,
    /// The recipe's panel already has children (`AG_E_ITEMS_PANEL_TEMPLATE_CHILDREN`).
    PanelHasChildren,
}

impl fmt::Display for ItemsPanelTemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ItemsPanelTemplateError::InvalidPanel => {
                "ItemsPanelTemplate must create an object that derives from Panel"
            }
            ItemsPanelTemplateError::PanelHasChildren => {
                "the ItemsPanelTemplate panel must not have children"
            }
        })
    }
}

impl std::error::Error for ItemsPanelTemplateError {}

pub(crate) static ITEMS_PANEL_TEMPLATE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSPANELTEMPLATE),
    base: Some(&FRAMEWORK_TEMPLATE_VTABLE),
    create: Some(create_items_panel_template),
    ..ClassVTable::EMPTY
};

fn create_items_panel_template(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_template(type_index, &ITEMS_PANEL_TEMPLATE_VTABLE)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemsPanelTemplate`.
pub struct ItemsPanelTemplate;

impl ItemsPanelTemplate {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEMS_PANEL_TEMPLATE_VTABLE
    }

    /// An items-panel template with `factory` as its recipe.
    pub fn create(factory: TemplateFactory) -> Strong<DependencyObject> {
        let template = create_items_panel_template(TypeIndex(TYPE_ITEMSPANELTEMPLATE));
        FrameworkTemplate::set_factory(&template, factory);
        template
    }

    /// `CItemsPanelTemplate::LoadContent`: the panel for `templated_parent`, a `StackPanel`
    /// when the template has no recipe.
    pub fn load_content(
        template: &DependencyObject,
        templated_parent: &Strong<DependencyObject>,
    ) -> Result<Strong<DependencyObject>, ItemsPanelTemplateError> {
        let (panel, bindings) = match instantiate(template, Some(templated_parent)) {
            Some(instance) => (instance.root, instance.bindings),
            None => {
                let panel = StackPanel::create();
                namescope::set_templated_parent(&panel, templated_parent);
                (panel, Vec::new())
            }
        };
        if !is_assignable_from(TypeIndex(TYPE_PANEL), panel.type_index()) {
            return Err(ItemsPanelTemplateError::InvalidPanel);
        }
        if Panel::children(&panel).is_some_and(|children| UIElementCollection::size(&children) > 0) {
            return Err(ItemsPanelTemplateError::PanelHasChildren);
        }
        for binding in bindings {
            if let Some(target) = binding.target.upgrade() {
                crate::template_binding_expression::attach(
                    templated_parent,
                    &target,
                    binding.target_property,
                    binding.source_property,
                );
            }
        }
        Ok(panel)
    }
}
