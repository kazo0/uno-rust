//! `InspectingDataSource`: the `ItemsSourceView` an `ItemsRepeater` builds over an app collection
//! (LAYT-04, D-07). Internal: the object borrows `TYPE_ITEMSSOURCEVIEW` and is never registered
//! in `repeater::vtables()` (the `popup_root.rs` precedent).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/InspectingDataSource.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/InspectingDataSource.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/InspectingDataSourceTests.mux.cs
//!
//! WinUI inspects the source for `IVector`, `IBindableVector`, `IVectorView` or `IIterable` and
//! listens to `INotifyCollectionChanged`, `IBindableObservableVector` or `IObservableVector`
//! (InspectingDataSource.cpp:10-46, 153-190). The core has one collection seam: an object whose
//! class exposes a [`CollectionSource`] (`ClassVTable::collection`), the observable vector every
//! collection class stores. `GetSizeCore` / `GetAtCore` / `IndexOfCore` read it, and its
//! `VectorChanged` is translated to `NotifyCollectionChangedArgs` exactly as `OnVectorChanged`
//! does (InspectingDataSource.cpp:209-266): an insert is `Add(index, 1)`, a removal
//! `Remove(index, 1)`, a set `Replace(index, 1, 1)`, a reset `Reset`. The translated change goes
//! through `ItemsSourceView::OnItemsSourceChanged`, which refreshes the cached count first.
//!
//! `IKeyIndexMapping` (`m_uniqueIdMaping = source.try_as<IKeyIndexMapping>()`, :45) is a
//! [`KeyIndexMapping`] table found on the source class's `overrides` chain, or supplied
//! explicitly with [`InspectingDataSource::create_with_key_mapping`]. Without one,
//! `HasKeyIndexMapping` is false and `KeyFromIndex`/`IndexFromKey` return `""`/`-1` (WinUI
//! throws `E_NOTIMPL`). A source that exposes no collection is rejected with `None` (WinUI's
//! `E_INVALIDARG`, :38-41).
//!
//! No borrow is held while the change is raised: the observer looks the view up by id in a
//! weak registry and calls `OnItemsSourceChanged` with no class data borrowed (ADR 0003).

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_ITEMSSOURCEVIEW;
use uno_props::{ClassVTable, CollectionChange, CollectionSource, DependencyObject, Value};

use crate::repeater::items_source_view::{
    ITEMS_SOURCE_VIEW_VTABLE, ItemsSourceView, ItemsSourceViewOverrides,
    NotifyCollectionChangedArgs,
};

/// `IKeyIndexMapping` over a source object: `KeyFromIndex` and `IndexFromKey`. Place it on the
/// source class's `ClassVTable::overrides` slot, or pass it to
/// [`InspectingDataSource::create_with_key_mapping`].
pub struct KeyIndexMapping {
    pub key_from_index: fn(source: &DependencyObject, index: i32) -> String,
    pub index_from_key: fn(source: &DependencyObject, key: &str) -> i32,
}

/// The subclass state carried as the `ItemsSourceView` ctx.
struct InspectingState {
    source: Strong<DependencyObject>,
    vector: Rc<dyn CollectionSource>,
    mapping: Option<&'static KeyIndexMapping>,
    link: u64,
    token: Cell<u64>,
}

thread_local! {
    static LINKS: RefCell<Vec<(u64, Weak<DependencyObject>)>> = const { RefCell::new(Vec::new()) };
    static NEXT_LINK: Cell<u64> = const { Cell::new(1) };
}

fn state(view: &DependencyObject) -> Option<Rc<InspectingState>> {
    ItemsSourceView::ctx(view)?.downcast::<InspectingState>().ok()
}

fn get_size_core(view: &DependencyObject) -> i32 {
    state(view).map_or(0, |state| state.vector.size() as i32)
}

fn get_at_core(view: &DependencyObject, index: i32) -> Value {
    if index < 0 {
        return Value::Null;
    }
    state(view)
        .and_then(|state| state.vector.get_at(index as u32))
        .unwrap_or(Value::Null)
}

fn has_key_index_mapping_core(view: &DependencyObject) -> bool {
    state(view).is_some_and(|state| state.mapping.is_some())
}

fn key_from_index_core(view: &DependencyObject, index: i32) -> String {
    let Some(state) = state(view) else {
        return String::new();
    };
    state
        .mapping
        .map_or_else(String::new, |mapping| (mapping.key_from_index)(&state.source, index))
}

fn index_from_key_core(view: &DependencyObject, key: &str) -> i32 {
    let Some(state) = state(view) else {
        return -1;
    };
    state
        .mapping
        .map_or(-1, |mapping| (mapping.index_from_key)(&state.source, key))
}

/// `IndexOfCore` (InspectingDataSource.cpp:110-131): the first equal item, else -1.
fn index_of_core(view: &DependencyObject, value: &Value) -> i32 {
    let Some(state) = state(view) else {
        return -1;
    };
    (0..state.vector.size())
        .find(|&i| state.vector.get_at(i).as_ref() == Some(value))
        .map_or(-1, |i| i as i32)
}

static INSPECTING_DATA_SOURCE_OVERRIDES: ItemsSourceViewOverrides = ItemsSourceViewOverrides {
    get_size_core: Some(get_size_core),
    get_at_core: Some(get_at_core),
    has_key_index_mapping_core: Some(has_key_index_mapping_core),
    key_from_index_core: Some(key_from_index_core),
    index_from_key_core: Some(index_from_key_core),
    index_of_core: Some(index_of_core),
};

/// The internal `InspectingDataSource` vtable: typed as `ItemsSourceView`, never registered for
/// activation.
static INSPECTING_DATA_SOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSSOURCEVIEW),
    base: Some(&ITEMS_SOURCE_VIEW_VTABLE),
    overrides: Some(&INSPECTING_DATA_SOURCE_OVERRIDES),
    drain_class_data: Some(drain_inspecting_data_source),
    ..ClassVTable::EMPTY
};

/// `~InspectingDataSource` -> `UnListenToCollectionChanges` (InspectingDataSource.cpp:48-51,
/// 139-153).
fn drain_inspecting_data_source(view: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let Some(state) = state(view) else {
        return;
    };
    state.vector.remove_vector_changed(state.token.get());
    let link = state.link;
    let _ = LINKS.try_with(|links| links.borrow_mut().retain(|(id, _)| *id != link));
    out.push(state.source.clone());
}

/// `OnVectorChanged` (InspectingDataSource.cpp:209-266).
extern "C" fn on_vector_changed(ctx: *mut c_void, change: CollectionChange, index: u32) {
    let id = ctx.addr() as u64;
    let view = LINKS.with(|links| {
        links
            .borrow()
            .iter()
            .find(|(link, _)| *link == id)
            .and_then(|(_, view)| view.upgrade())
    });
    let Some(view) = view else {
        return;
    };
    let index = index as i32;
    let args = match change {
        CollectionChange::ItemInserted => NotifyCollectionChangedArgs::add(index, 1),
        CollectionChange::ItemRemoved => NotifyCollectionChangedArgs::remove(index, 1),
        CollectionChange::ItemChanged => NotifyCollectionChangedArgs::replace(index, 1, 1),
        CollectionChange::Reset => NotifyCollectionChangedArgs::RESET,
    };
    ItemsSourceView::on_items_source_changed(&view, &args);
}

/// Entry points for the internal `InspectingDataSource`.
pub struct InspectingDataSource;

impl InspectingDataSource {
    /// `ItemsSourceView(source)` / `InspectingDataSource(source)`: a view over the collection
    /// `source` exposes, listening to its changes; the key-index mapping is the source class's
    /// [`KeyIndexMapping`] table when it has one. `None` when `source` exposes no collection.
    pub fn create(source: &Value) -> Option<Strong<DependencyObject>> {
        let Value::Object(object) = source else {
            return None;
        };
        let mapping = object.class().overrides_chain::<KeyIndexMapping>().next();
        Self::create_inner(object, mapping)
    }

    /// Like [`Self::create`], with an explicit `IKeyIndexMapping`.
    pub fn create_with_key_mapping(
        source: &Value,
        mapping: &'static KeyIndexMapping,
    ) -> Option<Strong<DependencyObject>> {
        let Value::Object(object) = source else {
            return None;
        };
        Self::create_inner(object, Some(mapping))
    }

    fn create_inner(
        source: &Strong<DependencyObject>,
        mapping: Option<&'static KeyIndexMapping>,
    ) -> Option<Strong<DependencyObject>> {
        let vector = source.class().find_collection().and_then(|hook| hook(source))?;
        let link = NEXT_LINK.with(|next| {
            let id = next.get();
            next.set(id + 1);
            id
        });
        let state = Rc::new(InspectingState {
            source: source.clone(),
            vector: vector.clone(),
            mapping,
            link,
            token: Cell::new(0),
        });
        let ctx: Rc<dyn Any> = state.clone();
        let view = ItemsSourceView::create_derived(
            TypeIndex(TYPE_ITEMSSOURCEVIEW),
            &INSPECTING_DATA_SOURCE_VTABLE,
            Some(ctx),
        );
        LINKS.with(|links| links.borrow_mut().push((link, view.downgrade())));
        let token = vector.add_framework_vector_changed(
            on_vector_changed,
            std::ptr::without_provenance_mut::<c_void>(link as usize),
        );
        state.token.set(token);
        Some(view)
    }

    /// Whether `view` is an `InspectingDataSource`.
    pub fn is_inspecting_data_source(view: &DependencyObject) -> bool {
        std::ptr::eq(view.class(), &INSPECTING_DATA_SOURCE_VTABLE)
    }
}
