//! `Microsoft.UI.Xaml.Controls.ElementFactory` and the `IElementFactory` call surface the
//! repeater uses (LAYT-04, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ElementFactory.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ElementFactory.cs
//! Implements: Microsoft.UI.Xaml.Controls.ElementFactory
//!
//! `GetElement(args)`/`RecycleElement(args)` call the `GetElementCore`/`RecycleElementCore`
//! overridables ([`ElementFactoryOverrides`], read through `overrides_chain`). The base cores
//! throw `hresult_not_implemented` in WinUI; here they return nothing / do nothing.
//!
//! `IElementFactory` is implemented by `ElementFactory` (and `RecyclingElementFactory`),
//! `DataTemplate` and `DataTemplateSelector`. [`ElementFactory::get_element`] and
//! [`ElementFactory::recycle_element`] accept any of them. WinUI passes the call's data, parent
//! and element in reusable `ElementFactoryGetArgs`/`ElementFactoryRecycleArgs` objects; the port
//! passes them as arguments (the repeater clears its args after each call, so nothing reads them
//! later).

use std::any::Any;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::TYPE_ELEMENTFACTORY;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::data_template::DataTemplate;
use crate::data_template_selector::DataTemplateSelector;
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

/// The errors WinUI's element factories and pools throw (`hresult_error`); the core has no
/// exception channel, so the factory calls return them (T-07-42).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElementFactoryError {
    /// `RecyclePool`: "owner must to be a Panel or null." (RecyclePool.cpp:131).
    OwnerNotPanel,
    /// `RecyclePool`: "ItemsRepeater's child not found in its Children collection."
    ChildNotFound,
    /// `ItemTemplateWrapper`: "Null encountered as data template." (ItemTemplateWrapper.cpp:64).
    NullTemplate,
    /// `RecyclingElementFactory`: "Templates property cannot be null or empty."
    NoTemplates,
    /// `RecyclingElementFactory`: "Template key cannot be empty or null." / "Please provide a
    /// valid template identifier in the handler for the SelectTemplateKey event."
    EmptyTemplateKey,
    /// `RecyclingElementFactory`: "No templates of key {key} were found in the templates
    /// collection."
    UnknownTemplateKey(String),
    /// `RecyclingElementFactory` used with no `RecyclePool` (WinUI dereferences null).
    NoRecyclePool,
}

/// `GetElementCore(args)`: `data` is `args.Data()`, `parent` is `args.Parent()`.
pub type GetElementCoreFn = fn(
    factory: &DependencyObject,
    data: &Value,
    parent: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError>;

/// `RecycleElementCore(args)`: `element` is `args.Element()`, `parent` is `args.Parent()`.
pub type RecycleElementCoreFn = fn(
    factory: &DependencyObject,
    element: &Strong<DependencyObject>,
    parent: Option<&Strong<DependencyObject>>,
) -> Result<(), ElementFactoryError>;

/// The overridables of `ElementFactory`. A `None` slot inherits the base class's.
pub struct ElementFactoryOverrides {
    pub get_element_core: Option<GetElementCoreFn>,
    pub recycle_element_core: Option<RecycleElementCoreFn>,
}

/// Per-factory state: the subclass's context object.
struct ElementFactoryData {
    ctx: Option<Rc<dyn Any>>,
}

pub(crate) static ELEMENT_FACTORY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELEMENTFACTORY),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_element_factory),
    ..ClassVTable::EMPTY
};

fn create_element_factory(type_index: TypeIndex) -> Strong<DependencyObject> {
    let factory = DependencyObject::with_type(type_index, &ELEMENT_FACTORY_VTABLE);
    factory.set_class_data(ElementFactoryData { ctx: None });
    factory
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ElementFactory` and the `IElementFactory`
/// calls.
pub struct ElementFactory;

impl ElementFactory {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ELEMENT_FACTORY_VTABLE
    }

    /// `ElementFactory()`: a base factory, whose cores create and recycle nothing.
    pub fn create() -> Strong<DependencyObject> {
        create_element_factory(TypeIndex(TYPE_ELEMENTFACTORY))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and carries an
    /// [`ElementFactoryOverrides`] table; `ctx` is the subclass's state.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        let factory = DependencyObject::with_type(type_index, vtable);
        factory.set_class_data(ElementFactoryData { ctx });
        factory
    }

    /// The subclass context passed to [`Self::create_derived`].
    pub fn ctx(factory: &DependencyObject) -> Option<Rc<dyn Any>> {
        factory
            .class_data::<ElementFactoryData, _>(|data| data.ctx.clone())
            .flatten()
    }

    /// Whether `object` is an `ElementFactory` (or derived, such as `RecyclingElementFactory`).
    pub fn is_element_factory(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_ELEMENTFACTORY), object.type_index())
    }

    /// Whether `object` implements `IElementFactory`.
    pub fn is_ielement_factory(object: &DependencyObject) -> bool {
        Self::is_element_factory(object)
            || DataTemplate::is_data_template(object)
            || DataTemplateSelector::is_data_template_selector(object)
    }

    /// `IElementFactory.GetElement(args)` on any element factory (ElementFactory.cpp:12-15,
    /// `DataTemplate::GetElementImpl`, `DataTemplateSelector::GetElementImpl`).
    pub fn get_element(
        factory: &DependencyObject,
        data: &Value,
        parent: Option<&Strong<DependencyObject>>,
    ) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
        if DataTemplate::is_data_template(factory) {
            return Ok(DataTemplate::get_element(factory, parent));
        }
        if DataTemplateSelector::is_data_template_selector(factory) {
            return Ok(DataTemplateSelector::get_element(factory, data, parent));
        }
        match factory
            .class()
            .overrides_chain::<ElementFactoryOverrides>()
            .find_map(|table| table.get_element_core)
        {
            Some(core) => core(factory, data, parent),
            // `ElementFactory::GetElementCore` throws hresult_not_implemented.
            None => Ok(None),
        }
    }

    /// `IElementFactory.RecycleElement(args)` on any element factory (ElementFactory.cpp:17-20,
    /// `DataTemplate::RecycleElementImpl`, `DataTemplateSelector::RecycleElementImpl`).
    pub fn recycle_element(
        factory: &DependencyObject,
        element: &Strong<DependencyObject>,
        parent: Option<&Strong<DependencyObject>>,
    ) -> Result<(), ElementFactoryError> {
        if DataTemplate::is_data_template(factory) {
            DataTemplate::recycle_element(factory, element, parent);
            return Ok(());
        }
        if DataTemplateSelector::is_data_template_selector(factory) {
            DataTemplateSelector::recycle_element(element, parent);
            return Ok(());
        }
        match factory
            .class()
            .overrides_chain::<ElementFactoryOverrides>()
            .find_map(|table| table.recycle_element_core)
        {
            Some(core) => core(factory, element, parent),
            // `ElementFactory::RecycleElementCore` throws hresult_not_implemented.
            None => Ok(()),
        }
    }
}
