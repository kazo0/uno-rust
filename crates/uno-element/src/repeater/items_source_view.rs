//! `Microsoft.UI.Xaml.Controls.ItemsSourceView`: the standardized read-only view an
//! `ItemsRepeater` reads its items through (LAYT-04, D-07, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ItemsSourceView.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ItemsSourceView.cs
//! Implements: Microsoft.UI.Xaml.Controls.ItemsSourceView
//!
//! `ItemsSourceView.cpp` is the base over the `*Core` overridables (`GetSizeCore`, `GetAtCore`,
//! `HasKeyIndexMappingCore`, `KeyFromIndexCore`, `IndexFromKeyCore`, `IndexOfCore`) with a
//! cached `Count` (`m_cachedSize`, ItemsSourceView.cpp:660-670). A subclass supplies the
//! overridables in an [`ItemsSourceViewOverrides`] table; the base table reads the vector held
//! in the view's class data (`from_values`).
//!
//! `CollectionChanged` (ItemsSourceView.cpp:49-57) is a list of plain callbacks with a context
//! pointer; the protected `OnItemsSourceChanged` (ItemsSourceView.cpp:63-67) refreshes the
//! cached size, then raises the event to a snapshot of the handlers, so a handler that adds or
//! removes a handler is safe (ADR 0003). `inspecting_data_source.rs` is the subclass over app
//! collections; the base table reports no key-index mapping and `KeyFromIndex`/`IndexFromKey`
//! return `""`/`-1`, where WinUI's base `*Core` throws `E_NOTIMPL`.

use std::any::Any;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{TypeIndex, is_assignable_from};
use uno_meta::tables::TYPE_ITEMSSOURCEVIEW;
use uno_props::handler_nesting::{self, Listener, Raised};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

/// `GetSizeCore()`.
pub type GetSizeCoreFn = fn(view: &DependencyObject) -> i32;
/// `GetAtCore(index)`.
pub type GetAtCoreFn = fn(view: &DependencyObject, index: i32) -> Value;
/// `HasKeyIndexMappingCore()`.
pub type HasKeyIndexMappingCoreFn = fn(view: &DependencyObject) -> bool;
/// `KeyFromIndexCore(index)`.
pub type KeyFromIndexCoreFn = fn(view: &DependencyObject, index: i32) -> String;
/// `IndexFromKeyCore(key)`.
pub type IndexFromKeyCoreFn = fn(view: &DependencyObject, key: &str) -> i32;
/// `IndexOfCore(value)`.
pub type IndexOfCoreFn = fn(view: &DependencyObject, value: &Value) -> i32;

/// The overridables of `ItemsSourceView`. A `None` slot inherits the base class's.
pub struct ItemsSourceViewOverrides {
    pub get_size_core: Option<GetSizeCoreFn>,
    pub get_at_core: Option<GetAtCoreFn>,
    pub has_key_index_mapping_core: Option<HasKeyIndexMappingCoreFn>,
    pub key_from_index_core: Option<KeyFromIndexCoreFn>,
    pub index_from_key_core: Option<IndexFromKeyCoreFn>,
    pub index_of_core: Option<IndexOfCoreFn>,
}

impl ItemsSourceViewOverrides {
    /// A table that overrides nothing.
    pub const NONE: ItemsSourceViewOverrides = ItemsSourceViewOverrides {
        get_size_core: None,
        get_at_core: None,
        has_key_index_mapping_core: None,
        key_from_index_core: None,
        index_from_key_core: None,
        index_of_core: None,
    };
}

/// `Microsoft.UI.Xaml.Interop.NotifyCollectionChangedAction`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotifyCollectionChangedAction {
    Add = 0,
    Remove = 1,
    Replace = 2,
    Move = 3,
    Reset = 4,
}

/// `Microsoft.UI.Xaml.Interop.NotifyCollectionChangedEventArgs` as the repeater reads it: the
/// action, the starting indices and the sizes of `NewItems` / `OldItems` (WinUI's repeater only
/// reads their counts; `InspectingDataSource::OnVectorChanged` fills them with nulls).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotifyCollectionChangedArgs {
    pub action: NotifyCollectionChangedAction,
    pub new_starting_index: i32,
    pub new_items_count: i32,
    pub old_starting_index: i32,
    pub old_items_count: i32,
}

impl NotifyCollectionChangedArgs {
    /// A `Reset` with no items and both indices -1 (ItemsRepeater.cpp:551-556).
    pub const RESET: NotifyCollectionChangedArgs = NotifyCollectionChangedArgs {
        action: NotifyCollectionChangedAction::Reset,
        new_starting_index: -1,
        new_items_count: 0,
        old_starting_index: -1,
        old_items_count: 0,
    };

    /// `count` items added at `index`.
    pub const fn add(index: i32, count: i32) -> NotifyCollectionChangedArgs {
        NotifyCollectionChangedArgs {
            action: NotifyCollectionChangedAction::Add,
            new_starting_index: index,
            new_items_count: count,
            old_starting_index: -1,
            old_items_count: 0,
        }
    }

    /// `count` items removed at `index`.
    pub const fn remove(index: i32, count: i32) -> NotifyCollectionChangedArgs {
        NotifyCollectionChangedArgs {
            action: NotifyCollectionChangedAction::Remove,
            new_starting_index: -1,
            new_items_count: 0,
            old_starting_index: index,
            old_items_count: count,
        }
    }

    /// `old_count` items at `index` replaced by `new_count` items.
    pub const fn replace(index: i32, old_count: i32, new_count: i32) -> NotifyCollectionChangedArgs {
        NotifyCollectionChangedArgs {
            action: NotifyCollectionChangedAction::Replace,
            new_starting_index: index,
            new_items_count: new_count,
            old_starting_index: index,
            old_items_count: old_count,
        }
    }
}

/// `CollectionChanged` handler: `sender` is the `ItemsSourceView`.
pub type CollectionChangedFn =
    extern "C" fn(ctx: *mut c_void, sender: &DependencyObject, args: &NotifyCollectionChangedArgs);

/// Per-view state in the view's class data.
struct ItemsSourceViewData {
    values: Vec<Value>,
    cached_size: i32,
    ctx: Option<Rc<dyn Any>>,
    next_token: u64,
    collection_changed: Vec<(u64, CollectionChangedFn, *mut c_void)>,
}

fn default_get_size_core(view: &DependencyObject) -> i32 {
    view.class_data::<ItemsSourceViewData, _>(|data| data.values.len() as i32)
        .unwrap_or(0)
}

fn default_get_at_core(view: &DependencyObject, index: i32) -> Value {
    if index < 0 {
        return Value::Null;
    }
    view.class_data::<ItemsSourceViewData, _>(|data| {
        data.values.get(index as usize).cloned()
    })
    .flatten()
    .unwrap_or(Value::Null)
}

fn default_has_key_index_mapping_core(_view: &DependencyObject) -> bool {
    false
}

fn default_key_from_index_core(_view: &DependencyObject, _index: i32) -> String {
    String::new()
}

fn default_index_from_key_core(_view: &DependencyObject, _key: &str) -> i32 {
    -1
}

fn default_index_of_core(view: &DependencyObject, value: &Value) -> i32 {
    view.class_data::<ItemsSourceViewData, _>(|data| {
        data.values
            .iter()
            .position(|item| item == value)
            .map_or(-1, |index| index as i32)
    })
    .unwrap_or(-1)
}

static DEFAULT_ITEMS_SOURCE_VIEW_OVERRIDES: ItemsSourceViewOverrides = ItemsSourceViewOverrides {
    get_size_core: Some(default_get_size_core),
    get_at_core: Some(default_get_at_core),
    has_key_index_mapping_core: Some(default_has_key_index_mapping_core),
    key_from_index_core: Some(default_key_from_index_core),
    index_from_key_core: Some(default_index_from_key_core),
    index_of_core: Some(default_index_of_core),
};

pub(crate) static ITEMS_SOURCE_VIEW_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSSOURCEVIEW),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_items_source_view),
    overrides: Some(&DEFAULT_ITEMS_SOURCE_VIEW_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn create_items_source_view(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_items_source_view_object(type_index, &ITEMS_SOURCE_VIEW_VTABLE, Vec::new(), None)
}

fn create_items_source_view_object(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
    values: Vec<Value>,
    ctx: Option<Rc<dyn Any>>,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(ItemsSourceViewData {
        values,
        cached_size: -1,
        ctx,
        next_token: 1,
        collection_changed: Vec::new(),
    });
    object
}

/// Whether `object` is an `ItemsSourceView` (or derived).
pub(crate) fn is_items_source_view(object: &DependencyObject) -> bool {
    is_assignable_from(TypeIndex(TYPE_ITEMSSOURCEVIEW), object.type_index())
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemsSourceView`.
pub struct ItemsSourceView;

impl ItemsSourceView {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEMS_SOURCE_VIEW_VTABLE
    }

    /// Creates an empty base `ItemsSourceView`.
    pub fn create() -> Strong<DependencyObject> {
        create_items_source_view(TypeIndex(TYPE_ITEMSSOURCEVIEW))
    }

    /// Creates an `ItemsSourceView` over a vector of items.
    pub fn from_values(values: Vec<Value>) -> Strong<DependencyObject> {
        create_items_source_view_object(
            TypeIndex(TYPE_ITEMSSOURCEVIEW),
            &ITEMS_SOURCE_VIEW_VTABLE,
            values,
            None,
        )
    }

    /// A subclass instance: `vtable` chains to [`Self::class_vtable`] and may carry an
    /// [`ItemsSourceViewOverrides`] table; `ctx` is the subclass's state.
    pub fn create_derived(
        type_index: TypeIndex,
        vtable: &'static ClassVTable,
        ctx: Option<Rc<dyn Any>>,
    ) -> Strong<DependencyObject> {
        create_items_source_view_object(type_index, vtable, Vec::new(), ctx)
    }

    /// The subclass context passed to [`Self::create_derived`].
    pub fn ctx(view: &DependencyObject) -> Option<Rc<dyn Any>> {
        view.class_data::<ItemsSourceViewData, _>(|data| data.ctx.clone())
            .flatten()
    }

    /// `Count`: the cached size (`ItemsSourceView.cpp:660-670`).
    pub fn count(view: &DependencyObject) -> i32 {
        let cached = view
            .class_data::<ItemsSourceViewData, _>(|data| data.cached_size)
            .unwrap_or(-1);
        if cached >= 0 {
            return cached;
        }
        let size = view
            .class()
            .overrides_chain::<ItemsSourceViewOverrides>()
            .find_map(|table| table.get_size_core)
            .map_or(0, |hook| hook(view));
        view.class_data_mut::<ItemsSourceViewData, _>(|data| data.cached_size = size);
        size
    }

    /// `GetAt(index)`.
    pub fn get_at(view: &DependencyObject, index: i32) -> Value {
        view.class()
            .overrides_chain::<ItemsSourceViewOverrides>()
            .find_map(|table| table.get_at_core)
            .map_or(Value::Null, |hook| hook(view, index))
    }

    /// `HasKeyIndexMapping`.
    pub fn has_key_index_mapping(view: &DependencyObject) -> bool {
        view.class()
            .overrides_chain::<ItemsSourceViewOverrides>()
            .find_map(|table| table.has_key_index_mapping_core)
            .is_some_and(|hook| hook(view))
    }

    /// `KeyFromIndex(index)`.
    pub fn key_from_index(view: &DependencyObject, index: i32) -> String {
        view.class()
            .overrides_chain::<ItemsSourceViewOverrides>()
            .find_map(|table| table.key_from_index_core)
            .map_or_else(String::new, |hook| hook(view, index))
    }

    /// `IndexFromKey(key)`.
    pub fn index_from_key(view: &DependencyObject, key: &str) -> i32 {
        view.class()
            .overrides_chain::<ItemsSourceViewOverrides>()
            .find_map(|table| table.index_from_key_core)
            .map_or(-1, |hook| hook(view, key))
    }

    /// `IndexOf(value)`.
    pub fn index_of(view: &DependencyObject, value: &Value) -> i32 {
        view.class()
            .overrides_chain::<ItemsSourceViewOverrides>()
            .find_map(|table| table.index_of_core)
            .map_or(-1, |hook| hook(view, value))
    }
    /// Subscribes to `CollectionChanged`; returns the token for
    /// [`Self::remove_collection_changed`].
    pub fn add_collection_changed(
        view: &DependencyObject,
        handler: CollectionChangedFn,
        ctx: *mut c_void,
    ) -> u64 {
        view.class_data_mut::<ItemsSourceViewData, _>(|data| {
            let token = data.next_token;
            data.next_token += 1;
            data.collection_changed.push((token, handler, ctx));
            token
        })
        .unwrap_or(0)
    }

    /// Unsubscribes a `CollectionChanged` handler.
    pub fn remove_collection_changed(view: &DependencyObject, token: u64) {
        view.class_data_mut::<ItemsSourceViewData, _>(|data| {
            data.collection_changed.retain(|(t, _, _)| *t != token);
        });
    }

    /// The protected `OnItemsSourceChanged(args)` (ItemsSourceView.cpp:63-67): refreshes the
    /// cached size from `GetSizeCore`, then raises `CollectionChanged`. A handler removed by an
    /// earlier handler of the same raise is skipped.
    pub fn on_items_source_changed(view: &DependencyObject, args: &NotifyCollectionChangedArgs) {
        let size = view
            .class()
            .overrides_chain::<ItemsSourceViewOverrides>()
            .find_map(|table| table.get_size_core)
            .map_or(0, |hook| hook(view));
        let handlers = view
            .class_data_mut::<ItemsSourceViewData, _>(|data| {
                data.cached_size = size;
                data.collection_changed.clone()
            })
            .unwrap_or_default();
        for (token, handler, ctx) in handlers {
            let registered = view
                .class_data::<ItemsSourceViewData, _>(|data| {
                    data.collection_changed.iter().any(|(t, _, _)| *t == token)
                })
                .unwrap_or(false);
            if registered {
                if let Some(_nested) = handler_nesting::enter(
                    Raised::Text("The handlers of ItemsSourceView.CollectionChanged keep calling each other."),
                    handler as usize,
                    ctx.addr(),
                    Some(view),
                    Listener::Framework,
                ) {
                    handler(ctx, view, args);
                }
            }
        }
    }
}
