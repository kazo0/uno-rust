//! `Microsoft.UI.Xaml.Controls.RecyclingElementFactory`: an element factory over keyed
//! `DataTemplate`s that recycles through a `RecyclePool` (LAYT-04, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/RecyclingElementFactory.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/RecyclingElementFactory.cs
//! Implements: Microsoft.UI.Xaml.Controls.RecyclingElementFactory
//!
//! `GetElementCore` (`RecyclingElementFactory.cpp:75-113`) picks the template key (the only
//! key when there is one template, else `OnSelectTemplateKeyCore`), takes an element from the
//! `RecyclePool` under that key, or loads the keyed template and records the key as the
//! element's `ReuseKey`. `RecycleElementCore` (`:115-120`) puts the element back under its
//! `ReuseKey`. The base `OnSelectTemplateKeyCore` (`:46-71`) raises `SelectTemplateKey` with a
//! reused [`SelectTemplateEventArgs`].
//!
//! `Templates` is WinUI's `IMap<hstring, DataTemplate>`; here it is an insertion-ordered list
//! with map semantics (setting an existing key replaces its template). Every WinUI
//! `hresult_error` (no templates, an empty or unknown key) returns an [`ElementFactoryError`];
//! a factory with no `RecyclePool` (WinUI dereferences null) returns
//! [`ElementFactoryError::NoRecyclePool`]. No class-data borrow is held while the
//! `SelectTemplateKey` handlers, the pool or `LoadContent` run (T-07-42).

use std::any::Any;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{EVENT_RECYCLINGELEMENTFACTORY_SELECTTEMPLATEKEY, TYPE_RECYCLINGELEMENTFACTORY};
use uno_props::events::{
    EventIndex, HandlerToken, RoutedEventArgs, RoutedEventHandlerFn, add_handler_record,
    raise_direct_event, remove_handler_record,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::data_template::DataTemplate;
use crate::repeater::element_factory::{
    ELEMENT_FACTORY_VTABLE, ElementFactoryError, ElementFactoryOverrides,
};
use crate::repeater::recycle_pool::RecyclePool;
use crate::repeater::select_template_event_args::SelectTemplateEventArgs;

/// `OnSelectTemplateKeyCore(dataContext, owner)`: the template key for `data_context`.
pub type OnSelectTemplateKeyCoreFn = fn(
    factory: &DependencyObject,
    data_context: &Value,
    owner: Option<&Strong<DependencyObject>>,
) -> Result<String, ElementFactoryError>;

/// The overridables of `RecyclingElementFactory`. A `None` slot inherits the base class's.
pub struct RecyclingElementFactoryOverrides {
    pub on_select_template_key_core: Option<OnSelectTemplateKeyCoreFn>,
}

#[derive(Default)]
struct RecyclingElementFactoryData {
    /// `m_templates`, in insertion order.
    templates: Vec<(String, Strong<DependencyObject>)>,
    /// `m_recyclePool`.
    recycle_pool: Option<Strong<DependencyObject>>,
    /// `m_args`: the reused `SelectTemplateEventArgs`.
    args: Option<Strong<DependencyObject>>,
    ctx: Option<Rc<dyn Any>>,
}

static RECYCLING_ELEMENT_FACTORY_OVERRIDES: ElementFactoryOverrides = ElementFactoryOverrides {
    get_element_core: Some(get_element_core),
    recycle_element_core: Some(recycle_element_core),
};

static RECYCLING_ELEMENT_FACTORY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RECYCLINGELEMENTFACTORY),
    base: Some(&ELEMENT_FACTORY_VTABLE),
    create: Some(create_recycling_element_factory),
    overrides: Some(&RECYCLING_ELEMENT_FACTORY_OVERRIDES),
    drain_class_data: Some(drain_recycling_element_factory),
    ..ClassVTable::EMPTY
};

fn create_recycling_element_factory(type_index: TypeIndex) -> Strong<DependencyObject> {
    let factory = DependencyObject::with_type(type_index, &RECYCLING_ELEMENT_FACTORY_VTABLE);
    factory.set_class_data(RecyclingElementFactoryData::default());
    factory
}

fn drain_recycling_element_factory(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    object.class_data_mut::<RecyclingElementFactoryData, _>(|data| {
        out.extend(data.templates.drain(..).map(|(_, template)| template));
        out.extend(data.recycle_pool.take());
        out.extend(data.args.take());
    });
}

fn with_data<R>(
    factory: &DependencyObject,
    f: impl FnOnce(&mut RecyclingElementFactoryData) -> R,
) -> Option<R> {
    factory.class_data_mut::<RecyclingElementFactoryData, _>(f)
}

/// `RecyclingElementFactory::OnSelectTemplateKeyCore` (RecyclingElementFactory.cpp:46-71).
fn on_select_template_key_core_base(
    factory: &DependencyObject,
    data_context: &Value,
    owner: Option<&Strong<DependencyObject>>,
) -> Result<String, ElementFactoryError> {
    let cached = with_data(factory, |data| data.args.clone()).flatten();
    let args = match cached {
        Some(args) => args,
        None => {
            let args = SelectTemplateEventArgs::create();
            with_data(factory, |data| data.args = Some(args.clone()));
            args
        }
    };
    SelectTemplateEventArgs::update(&args, data_context, owner);
    let mut routed = RoutedEventArgs::new();
    routed.set_payload(args.clone());
    raise_direct_event(
        factory,
        EventIndex(EVENT_RECYCLINGELEMENTFACTORY_SELECTTEMPLATEKEY),
        &mut routed,
    );
    let key = SelectTemplateEventArgs::template_key(&args);
    if key.is_empty() {
        return Err(ElementFactoryError::EmptyTemplateKey);
    }
    Ok(key)
}

fn on_select_template_key(
    factory: &DependencyObject,
    data_context: &Value,
    owner: Option<&Strong<DependencyObject>>,
) -> Result<String, ElementFactoryError> {
    let core = factory
        .class()
        .overrides_chain::<RecyclingElementFactoryOverrides>()
        .find_map(|table| table.on_select_template_key_core)
        .unwrap_or(on_select_template_key_core_base);
    core(factory, data_context, owner)
}

/// `RecyclingElementFactory::GetElementCore` (RecyclingElementFactory.cpp:75-113).
fn get_element_core(
    factory: &DependencyObject,
    data: &Value,
    parent: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    let (templates, pool) =
        with_data(factory, |data| (data.templates.clone(), data.recycle_pool.clone()))
            .unwrap_or_default();
    if templates.is_empty() {
        return Err(ElementFactoryError::NoTemplates);
    }
    let template_key = if templates.len() == 1 {
        templates[0].0.clone()
    } else {
        on_select_template_key(factory, data, parent)?
    };
    if template_key.is_empty() {
        // An empty key would only work while the recycle pool is not shared.
        return Err(ElementFactoryError::EmptyTemplateKey);
    }
    let pool = pool.ok_or(ElementFactoryError::NoRecyclePool)?;
    if let Some(element) = RecyclePool::try_get_element(&pool, &template_key, parent)? {
        return Ok(Some(element));
    }
    let Some((_, template)) = templates.iter().find(|(key, _)| *key == template_key) else {
        return Err(ElementFactoryError::UnknownTemplateKey(template_key));
    };
    let Some(element) = DataTemplate::load_content(template) else {
        return Ok(None);
    };
    // Associate the reuse key with the element.
    RecyclePool::set_reuse_key(&element, &template_key);
    Ok(Some(element))
}

/// `RecyclingElementFactory::RecycleElementCore` (RecyclingElementFactory.cpp:115-120).
fn recycle_element_core(
    factory: &DependencyObject,
    element: &Strong<DependencyObject>,
    parent: Option<&Strong<DependencyObject>>,
) -> Result<(), ElementFactoryError> {
    let pool = with_data(factory, |data| data.recycle_pool.clone())
        .flatten()
        .ok_or(ElementFactoryError::NoRecyclePool)?;
    let key = RecyclePool::get_reuse_key(element);
    RecyclePool::put_element(&pool, element, &key, parent)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.RecyclingElementFactory`.
pub struct RecyclingElementFactory;

impl RecyclingElementFactory {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RECYCLING_ELEMENT_FACTORY_VTABLE
    }

    /// `RecyclingElementFactory()`: no templates, no recycle pool.
    pub fn create() -> Strong<DependencyObject> {
        create_recycling_element_factory(TypeIndex(TYPE_RECYCLINGELEMENTFACTORY))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and may carry
    /// `ElementFactoryOverrides` / [`RecyclingElementFactoryOverrides`] tables; `ctx` is the
    /// subclass's state.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        let factory = DependencyObject::with_type(type_index, vtable);
        factory.set_class_data(RecyclingElementFactoryData {
            ctx,
            ..RecyclingElementFactoryData::default()
        });
        factory
    }

    /// The subclass context passed to [`Self::create_derived`].
    pub fn ctx(factory: &DependencyObject) -> Option<Rc<dyn Any>> {
        factory
            .class_data::<RecyclingElementFactoryData, _>(|data| data.ctx.clone())
            .flatten()
    }

    /// `RecyclePool`.
    pub fn recycle_pool(factory: &DependencyObject) -> Option<Strong<DependencyObject>> {
        factory
            .class_data::<RecyclingElementFactoryData, _>(|data| data.recycle_pool.clone())
            .flatten()
    }

    /// `RecyclePool = value`.
    pub fn set_recycle_pool(factory: &DependencyObject, pool: Option<&Strong<DependencyObject>>) {
        let previous = with_data(factory, |data| std::mem::replace(&mut data.recycle_pool, pool.cloned()));
        drop(previous);
    }

    /// `Templates`: the keyed templates, in insertion order.
    pub fn templates(factory: &DependencyObject) -> Vec<(String, Strong<DependencyObject>)> {
        factory
            .class_data::<RecyclingElementFactoryData, _>(|data| data.templates.clone())
            .unwrap_or_default()
    }

    /// `Templates[key] = template` (`IMap::Insert`).
    pub fn set_template(factory: &DependencyObject, key: &str, template: &Strong<DependencyObject>) {
        let previous = with_data(factory, |data| {
            match data.templates.iter_mut().find(|(existing, _)| existing == key) {
                Some((_, slot)) => Some(std::mem::replace(slot, template.clone())),
                None => {
                    data.templates.push((key.to_owned(), template.clone()));
                    None
                }
            }
        });
        drop(previous);
    }

    /// `SelectTemplateKey += handler`: the handler gets the reused [`SelectTemplateEventArgs`]
    /// as the `RoutedEventArgs` payload and sets its `TemplateKey`.
    pub fn add_select_template_key(
        factory: &Strong<DependencyObject>,
        handler: RoutedEventHandlerFn,
        ctx: *mut c_void,
    ) -> HandlerToken {
        add_handler_record(
            factory,
            EventIndex(EVENT_RECYCLINGELEMENTFACTORY_SELECTTEMPLATEKEY),
            handler,
            ctx,
            None,
            false,
        )
    }

    /// `SelectTemplateKey -= handler`.
    pub fn remove_select_template_key(factory: &DependencyObject, token: HandlerToken) {
        remove_handler_record(factory, token);
    }

    /// `OnSelectTemplateKeyCore(dataContext, owner)` through the overrides chain.
    pub fn on_select_template_key(
        factory: &DependencyObject,
        data_context: &Value,
        owner: Option<&Strong<DependencyObject>>,
    ) -> Result<String, ElementFactoryError> {
        on_select_template_key(factory, data_context, owner)
    }

    /// The base `GetElementCore`, for a subclass override that chains to it.
    pub fn base_get_element_core(
        factory: &DependencyObject,
        data: &Value,
        parent: Option<&Strong<DependencyObject>>,
    ) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
        get_element_core(factory, data, parent)
    }

    /// The base `RecycleElementCore`, for a subclass override that chains to it.
    pub fn base_recycle_element_core(
        factory: &DependencyObject,
        element: &Strong<DependencyObject>,
        parent: Option<&Strong<DependencyObject>>,
    ) -> Result<(), ElementFactoryError> {
        recycle_element_core(factory, element, parent)
    }
}
