//! `Microsoft.UI.Xaml.Data.CollectionViewSource` and its view: grouped data for `ListView`,
//! `GridView` and any `ItemsControl` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/CollectionViewSource_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/GroupedDataCollectionView_Partial.cpp (grouped view flattening)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Data/CollectionViewSource.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Data/CollectionView.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Data/CollectionViewGroup.cs
//! Implements: Microsoft.UI.Xaml.Data.CollectionViewSource
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/ItemsControlTests/Given_ItemsControl.cs
//!
//! Ported:
//! - `Source`, `IsSourceGrouped`, `ItemsPath` and the read-only `View`: the view is the
//!   source's items, or — when `IsSourceGrouped` — every group's items in group order (each
//!   top-level source item is a group; its items are the group itself when it is a collection,
//!   else the collection at `ItemsPath` on it). `CollectionGroups` is [`groups`]: each group's
//!   object, first item index in the view and item count.
//! - The view follows the source: a change to `Source`/`IsSourceGrouped`/`ItemsPath`, to the
//!   source collection or to any group's collection re-mirrors it (one `VectorChanged` on the
//!   view, consumed by the `ItemsControl` that uses it).
//! - Uno's `ItemsControl.ItemsSource = cvs` (the binding-free form of WinUI's
//!   `ItemsSource="{Binding Source={StaticResource cvs}}"`, which resolves to `View`): the
//!   source object exposes its view as its collection.
//!
//! `ItemsPath` is a `PropertyPath` in the API model; the port has no `PropertyPath` object yet,
//! so the path is set as a string through [`CollectionViewSource::set_items_path`]. Currency
//! (`CurrentItem`, `MoveCurrentTo*`) and `LoadMoreItemsAsync` are not ported.
//!
//! No borrow is held while the view is re-mirrored (its `VectorChanged` runs app code;
//! ADR 0003).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_COLLECTIONVIEWSOURCE_ISSOURCEGROUPED, PROP_COLLECTIONVIEWSOURCE_SOURCE,
    PROP_COLLECTIONVIEWSOURCE_VIEW, TYPE_COLLECTIONVIEWSOURCE,
};
use uno_props::{ClassVTable, CollectionChange, CollectionSource, DependencyObject, PropertyChange, PropertyError, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::host_driver::drop_dead;
use crate::item_collection::ItemCollection;
use crate::observable_vector::class_data_collection;

/// One `CollectionViewGroup`: the group object and its items' range in the view.
#[derive(Clone, Debug, PartialEq)]
pub struct CollectionViewGroup {
    /// `Group`.
    pub group: Value,
    /// The view index of the group's first item.
    pub start: u32,
    /// The number of items in the group (`GroupItems.Size`).
    pub count: u32,
}

type Subscription = (Rc<dyn CollectionSource>, u64);

struct CvsState {
    link: u64,
    weak: Weak<DependencyObject>,
    view: Strong<DependencyObject>,
    items_path: String,
    subscriptions: Vec<Subscription>,
    groups: Vec<CollectionViewGroup>,
}

thread_local! {
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static SOURCES: ManuallyDrop<RefCell<Vec<CvsState>>> = const { ManuallyDrop::new(RefCell::new(Vec::new())) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

/// Drops the views of sources that are gone, and says whether there was one.
pub(crate) fn drop_dead_sources() -> bool {
    SOURCES.with(|list| drop_dead(list, |entry| &entry.weak))
}

fn with_state<R>(cvs: &DependencyObject, f: impl FnOnce(&mut CvsState) -> R) -> Option<R> {
    drop_dead_sources();
    SOURCES.with(|list| {
        let mut list = list.borrow_mut();
        list.iter_mut()
            .find(|entry| entry.weak.upgrade().is_some_and(|object| std::ptr::eq(&*object, cvs)))
            .map(f)
    })
}

static CVS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COLLECTIONVIEWSOURCE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_cvs),
    on_property_changed: Some(cvs_property_changed),
    collection: Some(cvs_collection),
    ..ClassVTable::EMPTY
};

fn create_cvs(type_index: TypeIndex) -> Strong<DependencyObject> {
    let cvs = DependencyObject::with_type(type_index, &CVS_VTABLE);
    let view = ItemCollection::create();
    let _ = cvs.set_value_internal(PropertyIndex(PROP_COLLECTIONVIEWSOURCE_VIEW), Value::Object(view.clone()));
    let link = NEXT_LINK.with(|next| {
        let id = next.get();
        next.set(id + 1);
        id
    });
    SOURCES.with(|list| {
        list.borrow_mut().push(CvsState {
            link,
            weak: cvs.downgrade(),
            view,
            items_path: String::new(),
            subscriptions: Vec::new(),
            groups: Vec::new(),
        });
    });
    cvs
}

/// The CVS exposes its view's items as its own collection (`ItemsSource = cvs`).
fn cvs_collection(object: &DependencyObject) -> Option<Rc<dyn CollectionSource>> {
    let view = with_state(object, |state| state.view.clone())?;
    class_data_collection(&view)
}

fn cvs_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if matches!(change.property.0, PROP_COLLECTIONVIEWSOURCE_SOURCE | PROP_COLLECTIONVIEWSOURCE_ISSOURCEGROUPED)
        && let Some(cvs) = Weak::from_ref(object).upgrade()
    {
        rebuild(&cvs);
    }
}

fn collection_of(value: &Value) -> Option<Rc<dyn CollectionSource>> {
    match value {
        Value::Object(object) => object.class().find_collection().and_then(|hook| hook(object)),
        _ => None,
    }
}

fn snapshot(source: &dyn CollectionSource) -> Vec<Value> {
    (0..source.size()).filter_map(|index| source.get_at(index)).collect()
}

fn resolve_path(item: &Value, path: &str) -> Value {
    let mut current = item.clone();
    for segment in path.split('.').filter(|segment| !segment.is_empty()) {
        let Some(source) = uno_binding::BindingSource::from_value(&current) else {
            return Value::Null;
        };
        current = source.get(segment).ok().flatten().unwrap_or(Value::Null);
    }
    current
}

extern "C" fn on_source_changed(ctx: *mut c_void, _change: CollectionChange, _index: u32) {
    let link = ctx.addr() as u64;
    let cvs = SOURCES.with(|list| {
        list.borrow()
            .iter()
            .find(|state| state.link == link)
            .and_then(|state| state.weak.upgrade())
    });
    if let Some(cvs) = cvs {
        rebuild(&cvs);
    }
}

/// Re-mirrors `Source` into the view (the `CollectionView` refresh).
fn rebuild(cvs: &Strong<DependencyObject>) {
    let Some((link, view, path, old)) = with_state(cvs, |state| {
        (state.link, state.view.clone(), state.items_path.clone(), std::mem::take(&mut state.subscriptions))
    }) else {
        return;
    };
    for (source, token) in old {
        source.remove_vector_changed(token);
    }
    let ctx = std::ptr::without_provenance_mut::<c_void>(link as usize);
    let source_value = cvs.get_value(PropertyIndex(PROP_COLLECTIONVIEWSOURCE_SOURCE));
    let grouped = matches!(cvs.get_value(PropertyIndex(PROP_COLLECTIONVIEWSOURCE_ISSOURCEGROUPED)), Value::Bool(true));
    let mut subscriptions = Vec::new();
    let mut items = Vec::new();
    let mut groups = Vec::new();
    if let Some(source) = collection_of(&source_value) {
        subscriptions.push((Rc::clone(&source), source.add_framework_vector_changed(on_source_changed, ctx)));
        if grouped {
            for group in snapshot(&*source) {
                let group_items = if path.is_empty() { group.clone() } else { resolve_path(&group, &path) };
                let start = items.len() as u32;
                if let Some(collection) = collection_of(&group_items) {
                    subscriptions.push((Rc::clone(&collection), collection.add_framework_vector_changed(on_source_changed, ctx)));
                    items.extend(snapshot(&*collection));
                }
                groups.push(CollectionViewGroup { group, start, count: items.len() as u32 - start });
            }
        } else {
            items = snapshot(&*source);
        }
    }
    with_state(cvs, |state| {
        state.subscriptions = subscriptions;
        state.groups = groups;
    });
    let current: Vec<Value> = (0..ItemCollection::size(&view))
        .filter_map(|index| ItemCollection::get_at(&view, index).ok())
        .collect();
    if current != items {
        ItemCollection::replace_all(&view, items);
    }
}

/// The groups of a grouped `CollectionViewSource`, found from the CVS or from its `View`
/// (`ICollectionView.CollectionGroups`). `None` when `object` is neither or the source is not
/// grouped.
pub fn groups(object: &DependencyObject) -> Option<Vec<CollectionViewGroup>> {
    SOURCES.with(|list| {
        list.borrow().iter().find_map(|state| {
            let cvs = state.weak.upgrade()?;
            let matches = std::ptr::eq(&*cvs, object) || std::ptr::eq(&*state.view, object);
            let grouped = matches!(
                cvs.get_value(PropertyIndex(PROP_COLLECTIONVIEWSOURCE_ISSOURCEGROUPED)),
                Value::Bool(true)
            );
            (matches && grouped).then(|| state.groups.clone())
        })
    })
}

/// Entry points for `Microsoft.UI.Xaml.Data.CollectionViewSource`.
pub struct CollectionViewSource;

impl CollectionViewSource {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CVS_VTABLE
    }

    /// Creates a `CollectionViewSource` with an empty view.
    pub fn create() -> Strong<DependencyObject> {
        create_cvs(TypeIndex(TYPE_COLLECTIONVIEWSOURCE))
    }

    /// Sets `Source`.
    pub fn set_source(cvs: &DependencyObject, source: Value) -> Result<(), PropertyError> {
        cvs.set_value(PropertyIndex(PROP_COLLECTIONVIEWSOURCE_SOURCE), source)
    }

    /// Sets `IsSourceGrouped`.
    pub fn set_is_source_grouped(cvs: &DependencyObject, grouped: bool) -> Result<(), PropertyError> {
        cvs.set_value(PropertyIndex(PROP_COLLECTIONVIEWSOURCE_ISSOURCEGROUPED), Value::Bool(grouped))
    }

    /// Sets `ItemsPath` (the path of each group's items).
    pub fn set_items_path(cvs: &Strong<DependencyObject>, path: &str) {
        with_state(cvs, |state| state.items_path = path.to_owned());
        rebuild(cvs);
    }

    /// `View`.
    pub fn view(cvs: &DependencyObject) -> Strong<DependencyObject> {
        match cvs.get_value(PropertyIndex(PROP_COLLECTIONVIEWSOURCE_VIEW)) {
            Value::Object(view) => view,
            _ => unreachable!("a CollectionViewSource is created with its View"),
        }
    }

    /// `View.CollectionGroups`.
    pub fn groups(cvs: &DependencyObject) -> Vec<CollectionViewGroup> {
        groups(cvs).unwrap_or_default()
    }
}
