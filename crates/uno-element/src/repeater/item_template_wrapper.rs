//! `ItemTemplateWrapper`: the element factory an `ItemsRepeater` builds over a `DataTemplate` or
//! a `DataTemplateSelector` set as its `ItemTemplate` (LAYT-04, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ItemTemplateWrapper.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ItemTemplateWrapper.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ItemTemplateTests.mux.cs
//!
//! `GetElement` (`ItemTemplateWrapper.cpp:41-94`) picks the template (the `DataTemplate`, or
//! the selector's `SelectTemplate(item)` then `SelectTemplate(item, null)`), takes an element
//! from that template's `RecyclePool` (`RecyclePool::GetPoolInstance`) under the empty key, or
//! loads new content and records the template as the element's `OriginTemplate`. Content that
//! loads as null becomes a 0x0 `Rectangle`. `RecycleElement` (`:96-110`) puts the element back
//! into its template's pool, creating the pool on first use.
//!
//! A selector that selects nothing throws `hresult_invalid_argument` in WinUI and returns
//! [`ElementFactoryError::NullTemplate`] here. The wrapper is internal: the repeater holds it
//! by value and no class-data borrow is held while the selector or `LoadContent` runs.

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH};
use uno_props::{DependencyObject, Value};

use crate::data_template::DataTemplate;
use crate::data_template_selector::DataTemplateSelector;
use crate::repeater::element_factory::ElementFactoryError;
use crate::repeater::recycle_pool::RecyclePool;
use crate::shapes::rectangle::Rectangle;

/// `ItemTemplateWrapper` over exactly one of a `DataTemplate` or a `DataTemplateSelector`.
#[derive(Clone)]
pub(crate) struct ItemTemplateWrapper {
    data_template: Option<Strong<DependencyObject>>,
    data_template_selector: Option<Strong<DependencyObject>>,
}

impl ItemTemplateWrapper {
    /// `ItemTemplateWrapper(dataTemplate)`.
    pub(crate) fn from_template(template: Strong<DependencyObject>) -> Self {
        ItemTemplateWrapper {
            data_template: Some(template),
            data_template_selector: None,
        }
    }

    /// `ItemTemplateWrapper(dataTemplateSelector)`.
    pub(crate) fn from_selector(selector: Strong<DependencyObject>) -> Self {
        ItemTemplateWrapper {
            data_template: None,
            data_template_selector: Some(selector),
        }
    }

    fn select_template(&self, data: &Value) -> Option<Strong<DependencyObject>> {
        if let Some(template) = &self.data_template {
            return Some(template.clone());
        }
        let selector = self.data_template_selector.as_ref()?;
        // `SelectTemplate(item)`, then the container overload with a null container.
        DataTemplateSelector::select_template_for_item(selector, data)
            .or_else(|| DataTemplateSelector::select_template(selector, data, None))
    }

    /// `ItemTemplateWrapper::GetElement` (ItemTemplateWrapper.cpp:41-94).
    pub(crate) fn get_element(
        &self,
        data: &Value,
        parent: Option<&Strong<DependencyObject>>,
    ) -> Result<Strong<DependencyObject>, ElementFactoryError> {
        let selected = self
            .select_template(data)
            .ok_or(ElementFactoryError::NullTemplate)?;
        if let Some(pool) = RecyclePool::get_pool_instance(&selected)
            && let Some(element) = RecyclePool::try_get_element(&pool, "", parent)?
        {
            return Ok(element);
        }
        // No element was found in the recycle pool: create one.
        let element = DataTemplate::load_content(&selected).unwrap_or_else(|| {
            // Template returned null, so insert an empty element to render nothing.
            let rectangle = Rectangle::create();
            let _ = rectangle.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(0.0));
            let _ = rectangle.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(0.0));
            rectangle
        });
        RecyclePool::set_origin_template(&element, &selected);
        Ok(element)
    }

    /// `ItemTemplateWrapper::RecycleElement` (ItemTemplateWrapper.cpp:96-110).
    pub(crate) fn recycle_element(
        &self,
        element: &Strong<DependencyObject>,
        parent: Option<&Strong<DependencyObject>>,
    ) -> Result<(), ElementFactoryError> {
        let Some(selected) = self
            .data_template
            .clone()
            .or_else(|| RecyclePool::get_origin_template(element))
        else {
            // The origin template is gone: nothing to recycle into (WinUI would pass null).
            return Ok(());
        };
        let pool = match RecyclePool::get_pool_instance(&selected) {
            Some(pool) => pool,
            None => {
                // No recycle pool on the template: create one.
                let pool = RecyclePool::create();
                RecyclePool::set_pool_instance(&selected, Some(&pool));
                pool
            }
        };
        // Release item observers while the element is parked, even if it is never reused.
        if let Some(component) = super::phaser::get_data_template_component(element) {
            component.recycle();
        }
        RecyclePool::put_element(&pool, element, "", parent)
    }
}
