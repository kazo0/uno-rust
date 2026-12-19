//! `Microsoft.UI.Xaml.Controls.RecyclePool`: keyed pools of recycled elements, remembering the
//! panel each element still sits under (LAYT-04, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/RecyclePool.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/RecyclePool.cs
//! Implements: Microsoft.UI.Xaml.Controls.RecyclePool
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RecyclePoolTests.mux.cs
//!
//! `PutElement(element, key[, owner])` and `TryGetElement(key[, owner])` call the
//! `PutElementCore`/`TryGetElementCore` overridables ([`RecyclePoolOverrides`], read through
//! `overrides_chain`). The base cores keep one list per key (`RecyclePool.cpp:44-68`) and, when
//! asked for an element, prefer one with the same owner or no owner, else the last one, which
//! is then removed from its old owner's children (`:70-120`). The attached `PoolInstance`,
//! `ReuseKey` and `OriginTemplate` properties live in `recycle_pool_factory.rs` and are exposed
//! here as WinUI's `RecyclePool` statics.
//!
//! The owner must be a `Panel` or null (`EnsureOwnerIsPanelOrNull`, `:124-137`). WinUI's
//! `ItemsRepeater` is a `Panel`; here it is a `FrameworkElement` with its own children, so it is
//! accepted as a panel too. A non-panel owner and a pooled element missing from its owner's
//! children throw `E_FAIL` in WinUI and return [`ElementFactoryError`] here. A null key cannot
//! be expressed (`&str`).

use std::any::Any;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::{TYPE_ITEMSREPEATER, TYPE_RECYCLEPOOL};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::panel::Panel;
use crate::repeater::element_factory::ElementFactoryError;
use crate::repeater::{recycle_pool_factory, view_manager};
use crate::ui_element_collection::UIElementCollection;

/// `PutElementCore(element, key, owner)`.
pub type PutElementCoreFn = fn(
    pool: &DependencyObject,
    element: &Strong<DependencyObject>,
    key: &str,
    owner: Option<&Strong<DependencyObject>>,
) -> Result<(), ElementFactoryError>;

/// `TryGetElementCore(key, owner)`.
pub type TryGetElementCoreFn = fn(
    pool: &DependencyObject,
    key: &str,
    owner: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError>;

/// The overridables of `RecyclePool`. A `None` slot inherits the base class's.
pub struct RecyclePoolOverrides {
    pub put_element_core: Option<PutElementCoreFn>,
    pub try_get_element_core: Option<TryGetElementCoreFn>,
}

/// `ElementInfo` (RecyclePool.h): a pooled element and the panel it was recycled under.
struct ElementInfo {
    element: Strong<DependencyObject>,
    owner: Option<Weak<DependencyObject>>,
}

impl ElementInfo {
    fn owner(&self) -> Option<Strong<DependencyObject>> {
        self.owner.as_ref().and_then(Weak::upgrade)
    }
}

#[derive(Default)]
struct RecyclePoolData {
    /// `m_elements`: one list per reuse key, in first-use order.
    elements: Vec<(String, Vec<ElementInfo>)>,
    ctx: Option<Rc<dyn Any>>,
}

static RECYCLE_POOL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RECYCLEPOOL),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_recycle_pool),
    drain_class_data: Some(drain_recycle_pool),
    ..ClassVTable::EMPTY
};

fn create_recycle_pool(type_index: TypeIndex) -> Strong<DependencyObject> {
    let pool = DependencyObject::with_type(type_index, &RECYCLE_POOL_VTABLE);
    pool.set_class_data(RecyclePoolData::default());
    pool
}

fn drain_recycle_pool(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    object.class_data_mut::<RecyclePoolData, _>(|data| {
        for (_, list) in data.elements.drain(..) {
            out.extend(list.into_iter().map(|info| info.element));
        }
    });
}

/// `EnsureOwnerIsPanelOrNull` (RecyclePool.cpp:124-137).
fn ensure_owner_is_panel_or_null(
    owner: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    match owner {
        None => Ok(None),
        Some(owner) if is_panel_like(owner) => Ok(Some(owner.clone())),
        Some(_) => Err(ElementFactoryError::OwnerNotPanel),
    }
}

fn is_panel_like(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_ITEMSREPEATER), object.type_index())
        || Panel::children(object).is_some()
}

/// `RecyclePool::PutElementCore` (RecyclePool.cpp:44-68).
fn put_element_core_base(
    pool: &DependencyObject,
    element: &Strong<DependencyObject>,
    key: &str,
    owner: Option<&Strong<DependencyObject>>,
) -> Result<(), ElementFactoryError> {
    let owner = ensure_owner_is_panel_or_null(owner)?;
    let info = ElementInfo {
        element: element.clone(),
        owner: owner.map(|owner| owner.downgrade()),
    };
    pool.class_data_mut::<RecyclePoolData, _>(|data| {
        match data.elements.iter_mut().find(|(existing, _)| existing == key) {
            Some((_, list)) => list.push(info),
            None => data.elements.push((key.to_owned(), vec![info])),
        }
    });
    Ok(())
}

/// `RecyclePool::TryGetElementCore` (RecyclePool.cpp:70-120).
fn try_get_element_core_base(
    pool: &DependencyObject,
    key: &str,
    owner: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    let owner_as_panel = ensure_owner_is_panel_or_null(owner)?;
    let taken = pool
        .class_data_mut::<RecyclePoolData, _>(|data| {
            let (_, elements) = data.elements.iter_mut().find(|(existing, _)| existing == key)?;
            if elements.is_empty() {
                return None;
            }
            // Prefer an element from the same owner or with no owner so that we don't incur
            // the enter/leave cost during recycling.
            let position = elements.iter().position(|info| match (info.owner(), owner) {
                (None, _) => true,
                (Some(info_owner), Some(owner)) => info_owner.ptr_eq(owner),
                (Some(_), None) => false,
            });
            Some(match position {
                Some(position) => elements.remove(position),
                None => elements.pop().expect("non-empty"),
            })
        })
        .flatten();
    let Some(info) = taken else {
        return Ok(None);
    };
    if let Some(old_owner) = info.owner()
        && !owner_as_panel
            .as_ref()
            .is_some_and(|owner| owner.ptr_eq(&old_owner))
    {
        // Element is still under its parent: remove it from its parent.
        remove_from_owner(&old_owner, &info.element)?;
    }
    Ok(Some(info.element))
}

fn remove_from_owner(
    owner: &Strong<DependencyObject>,
    element: &Strong<DependencyObject>,
) -> Result<(), ElementFactoryError> {
    if remove_from_panel(owner, element) {
        Ok(())
    } else {
        Err(ElementFactoryError::ChildNotFound)
    }
}

/// Removes `element` from the children of `owner` (a `Panel` or an `ItemsRepeater`); returns
/// whether it was found there.
pub(crate) fn remove_from_panel(
    owner: &Strong<DependencyObject>,
    element: &Strong<DependencyObject>,
) -> bool {
    if let Some(children) = Panel::children(owner) {
        let index = UIElementCollection::index_of(&children, &Value::Object(element.clone()));
        return index >= 0 && UIElementCollection::remove_at(&children, index as u32).is_ok();
    }
    view_manager::detach_recycled_element(owner, element)
}

/// Entry points for `Microsoft.UI.Xaml.Controls.RecyclePool`.
pub struct RecyclePool;

impl RecyclePool {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RECYCLE_POOL_VTABLE
    }

    /// `RecyclePool()`.
    pub fn create() -> Strong<DependencyObject> {
        create_recycle_pool(TypeIndex(TYPE_RECYCLEPOOL))
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and may carry a
    /// [`RecyclePoolOverrides`] table; `ctx` is the subclass's state.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        let pool = DependencyObject::with_type(type_index, vtable);
        pool.set_class_data(RecyclePoolData {
            elements: Vec::new(),
            ctx,
        });
        pool
    }

    /// The subclass context passed to [`Self::create_derived`].
    pub fn ctx(pool: &DependencyObject) -> Option<Rc<dyn Any>> {
        pool.class_data::<RecyclePoolData, _>(|data| data.ctx.clone())
            .flatten()
    }

    /// Whether `object` is a `RecyclePool` (or derived).
    pub fn is_recycle_pool(object: &DependencyObject) -> bool {
        object.class_data::<RecyclePoolData, _>(|_| ()).is_some()
    }

    /// `PutElement(element, key, owner)` (RecyclePool.cpp:11-25); `owner` is a panel or `None`.
    pub fn put_element(
        pool: &DependencyObject,
        element: &Strong<DependencyObject>,
        key: &str,
        owner: Option<&Strong<DependencyObject>>,
    ) -> Result<(), ElementFactoryError> {
        let core = pool
            .class()
            .overrides_chain::<RecyclePoolOverrides>()
            .find_map(|table| table.put_element_core)
            .unwrap_or(put_element_core_base);
        core(pool, element, key, owner)
    }

    /// `TryGetElement(key, owner)` (RecyclePool.cpp:27-39).
    pub fn try_get_element(
        pool: &DependencyObject,
        key: &str,
        owner: Option<&Strong<DependencyObject>>,
    ) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
        let core = pool
            .class()
            .overrides_chain::<RecyclePoolOverrides>()
            .find_map(|table| table.try_get_element_core)
            .unwrap_or(try_get_element_core_base);
        core(pool, key, owner)
    }

    /// The base `PutElementCore`, for a subclass override that chains to it.
    pub fn base_put_element_core(
        pool: &DependencyObject,
        element: &Strong<DependencyObject>,
        key: &str,
        owner: Option<&Strong<DependencyObject>>,
    ) -> Result<(), ElementFactoryError> {
        put_element_core_base(pool, element, key, owner)
    }

    /// The base `TryGetElementCore`, for a subclass override that chains to it.
    pub fn base_try_get_element_core(
        pool: &DependencyObject,
        key: &str,
        owner: Option<&Strong<DependencyObject>>,
    ) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
        try_get_element_core_base(pool, key, owner)
    }

    /// `RecyclePool.GetPoolInstance(dataTemplate)`.
    pub fn get_pool_instance(template: &DependencyObject) -> Option<Strong<DependencyObject>> {
        recycle_pool_factory::get_pool_instance(template)
    }

    /// `RecyclePool.SetPoolInstance(dataTemplate, value)`.
    pub fn set_pool_instance(template: &DependencyObject, pool: Option<&Strong<DependencyObject>>) {
        recycle_pool_factory::set_pool_instance(template, pool);
    }

    /// `RecyclePool::GetReuseKey(element)` (internal static in WinUI).
    pub fn get_reuse_key(element: &DependencyObject) -> String {
        recycle_pool_factory::get_reuse_key(element)
    }

    /// `RecyclePool::SetReuseKey(element, value)`.
    pub fn set_reuse_key(element: &DependencyObject, key: &str) {
        recycle_pool_factory::set_reuse_key(element, key);
    }

    /// `RecyclePool::GetOriginTemplate(element)`: the template that created `element`.
    pub fn get_origin_template(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
        recycle_pool_factory::get_origin_template(element)
    }

    /// `RecyclePool::SetOriginTemplate(element, value)`.
    pub fn set_origin_template(element: &DependencyObject, template: &DependencyObject) {
        recycle_pool_factory::set_origin_template(element, template);
    }
}
