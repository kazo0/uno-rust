//! `Microsoft.UI.Xaml.ResourceDictionary` (RES-01): keyed entries, merged dictionaries,
//! lazy factories, merge-cycle rejection and WinUI's lookup order.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/resources/ResourceDictionary.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Resources.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceDictionary.cs
//! Implements: Microsoft.UI.Xaml.ResourceDictionary
//!
//! A dictionary is a `DependencyObject` (class data holds the entries) so it can sit in
//! `FrameworkElement.Resources` like any other object value. Lookup follows WinUI
//! `CResourceDictionary::GetKeyNoRefImpl` (Resources.cpp): the dictionary's own entries, then
//! its `MergedDictionaries` last-merged-first (each searched in full). Every walk is an
//! explicit stack with a visited guard, never recursion, and merge cycles are rejected before
//! the link is made (Uno `Given_ResourceDictionary_MergeCycle`).

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_DEPENDENCYOBJECT, TYPE_RESOURCEDICTIONARY};
use uno_props::{ClassVTable, DependencyObject, Theme, Value};

/// A resource key: an interned string (`x:Key`) or a type (`{x:Type ...}` implicit styles,
/// `DataTemplateKey`). WinUI's `ResourceKey` carries the same two shapes
/// (`ResourceDictionaryKey.h`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ResourceKey {
    /// A string key, interned per thread.
    String(Rc<str>),
    /// A type key.
    Type(TypeIndex),
}

thread_local! {
    static INTERNED_STRINGS: RefCell<HashSet<Rc<str>>> = RefCell::new(HashSet::new());
}

fn intern(text: &str) -> Rc<str> {
    INTERNED_STRINGS.with(|interned| {
        let mut interned = interned.borrow_mut();
        if let Some(existing) = interned.get(text) {
            return existing.clone();
        }
        let key: Rc<str> = Rc::from(text);
        interned.insert(key.clone());
        key
    })
}

impl ResourceKey {
    /// Interns a string key for this thread.
    pub fn string(key: &str) -> Self {
        ResourceKey::String(intern(key))
    }

    /// A type key (implicit style lookup).
    pub fn type_key(type_index: TypeIndex) -> Self {
        ResourceKey::Type(type_index)
    }
}

impl From<&str> for ResourceKey {
    fn from(key: &str) -> Self {
        ResourceKey::string(key)
    }
}

impl From<TypeIndex> for ResourceKey {
    fn from(type_index: TypeIndex) -> Self {
        ResourceKey::type_key(type_index)
    }
}

/// Context handed to a lazy resource factory: the dictionary that owns the entry
/// (`WeakResourceInitializer`'s owner in Uno).
pub struct LazyContext {
    dictionary: Strong<DependencyObject>,
}

impl LazyContext {
    /// The dictionary whose entry is being materialized.
    pub fn dictionary(&self) -> &Strong<DependencyObject> {
        &self.dictionary
    }
}

/// A lazy entry factory. A plain function pointer (binary-size rule: no stored closures).
pub type LazyFactory = fn(&LazyContext) -> Value;

struct LazyEntry {
    factory: LazyFactory,
    /// `x:Shared`: the default (`true`) materializes once and caches; `false` builds a fresh
    /// value on every lookup.
    shared: bool,
    cache: Rc<RefCell<Option<Value>>>,
}

enum Entry {
    Value(Value),
    Lazy(LazyEntry),
}

struct ResourceDictionaryData {
    entries: RefCell<BTreeMap<ResourceKey, Entry>>,
    merged: RefCell<Vec<Strong<DependencyObject>>>,
}

impl ResourceDictionaryData {
    fn new() -> Self {
        Self {
            entries: RefCell::new(BTreeMap::new()),
            merged: RefCell::new(Vec::new()),
        }
    }

    /// Moves every owned strong reference into the release worklist so release stays iterative
    /// (Pitfall 6).
    fn take_owned(&self, out: &mut Vec<Strong<DependencyObject>>) {
        let entries = std::mem::take(&mut *self.entries.borrow_mut());
        for (_, entry) in entries {
            match entry {
                Entry::Value(Value::Object(object)) => out.push(object),
                Entry::Lazy(lazy) => {
                    if let Some(Value::Object(object)) = lazy.cache.borrow_mut().take() {
                        out.push(object);
                    }
                }
                _ => {}
            }
        }
        out.append(&mut self.merged.borrow_mut());
    }
}

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

static RESOURCE_DICTIONARY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RESOURCEDICTIONARY),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_resource_dictionary),
    drain_class_data: Some(drain_resource_dictionary),
    ..ClassVTable::EMPTY
};

/// This crate's class vtables, sorted by `TypeIndex` for binary search.
pub static VTABLES: &[&ClassVTable] = &[&RESOURCE_DICTIONARY_VTABLE];

fn create_resource_dictionary(type_index: TypeIndex) -> Strong<DependencyObject> {
    let dictionary = DependencyObject::with_type(type_index, &RESOURCE_DICTIONARY_VTABLE);
    dictionary.set_class_data(ResourceDictionaryData::new());
    dictionary
}

fn drain_resource_dictionary(dictionary: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    dictionary.class_data::<ResourceDictionaryData, _>(|data| data.take_owned(out));
}

/// Why a resource-dictionary operation failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResourceDictionaryError {
    /// The merge would create a cycle (`Given_ResourceDictionary_MergeCycle`).
    MergeCycle,
    /// The object is not a `ResourceDictionary`.
    NotAResourceDictionary,
    /// The merge index is past the end of `MergedDictionaries`.
    IndexOutOfRange,
}

impl fmt::Display for ResourceDictionaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResourceDictionaryError::MergeCycle => f.write_str(
                "A ResourceDictionary can't be merged into itself or into a dictionary it merges.",
            ),
            ResourceDictionaryError::NotAResourceDictionary => {
                f.write_str("the object is not a ResourceDictionary")
            }
            ResourceDictionaryError::IndexOutOfRange => {
                f.write_str("MergedDictionaries index is out of range")
            }
        }
    }
}

impl std::error::Error for ResourceDictionaryError {}

/// Entry points for `Microsoft.UI.Xaml.ResourceDictionary`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct ResourceDictionary;

impl ResourceDictionary {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RESOURCE_DICTIONARY_VTABLE
    }

    /// Creates an empty dictionary.
    pub fn create() -> Strong<DependencyObject> {
        create_resource_dictionary(TypeIndex(TYPE_RESOURCEDICTIONARY))
    }

    /// Whether `object` is a `ResourceDictionary`.
    pub fn is_resource_dictionary(object: &DependencyObject) -> bool {
        object
            .class_data::<ResourceDictionaryData, _>(|_| ())
            .is_some()
    }

    fn with_data<R>(
        dictionary: &DependencyObject,
        f: impl FnOnce(&ResourceDictionaryData) -> R,
    ) -> Option<R> {
        dictionary.class_data::<ResourceDictionaryData, R>(f)
    }

    /// Adds or replaces an entry (`ResourceDictionary` indexer set).
    pub fn insert(dictionary: &DependencyObject, key: ResourceKey, value: Value) -> bool {
        Self::with_data(dictionary, |data| {
            data.entries.borrow_mut().insert(key, Entry::Value(value));
        })
        .is_some()
    }

    /// Adds a lazy entry materialized at most once per dictionary (`x:Shared=true`, the default).
    pub fn insert_lazy(
        dictionary: &DependencyObject,
        key: ResourceKey,
        factory: LazyFactory,
    ) -> bool {
        Self::insert_lazy_entry(dictionary, key, factory, true)
    }

    fn insert_lazy_entry(
        dictionary: &DependencyObject,
        key: ResourceKey,
        factory: LazyFactory,
        shared: bool,
    ) -> bool {
        let entry = Entry::Lazy(LazyEntry {
            factory,
            shared,
            cache: Rc::new(RefCell::new(None)),
        });
        Self::with_data(dictionary, |data| {
            data.entries.borrow_mut().insert(key, entry);
        })
        .is_some()
    }

    /// Removes a key from the dictionary's own entries (`RemoveKey`); returns whether one was
    /// removed.
    pub fn remove(dictionary: &DependencyObject, key: &ResourceKey) -> bool {
        Self::with_data(dictionary, |data| data.entries.borrow_mut().remove(key).is_some())
            .unwrap_or(false)
    }

    /// `CResourceDictionary::GetKeyNoRefImpl`: the dictionary's own entries, then merged
    /// dictionaries last-merged-first. Iterative with a visited guard (Pitfall 4).
    pub fn lookup(
        dictionary: &Strong<DependencyObject>,
        key: &ResourceKey,
        _theme: Theme,
        _high_contrast: bool,
    ) -> Option<Value> {
        lookup_local(dictionary, key)
    }

    /// Whether `lookup` finds `key`.
    pub fn contains_key(
        dictionary: &Strong<DependencyObject>,
        key: &ResourceKey,
        _theme: Theme,
        _high_contrast: bool,
    ) -> bool {
        lookup_local(dictionary, key).is_some()
    }

    /// Adds `merged` to `dictionary`'s `MergedDictionaries` (`MergedDictionaryCollection.Add`).
    ///
    /// Rejects a merge that would make a cycle before linking: merging a dictionary into
    /// itself, two dictionaries into each other, or an ancestor into a descendant. Merging the
    /// same dictionary into two different parents is allowed.
    pub fn merge(
        dictionary: &DependencyObject,
        merged: &Strong<DependencyObject>,
    ) -> Result<(), ResourceDictionaryError> {
        check_merge_cycle(dictionary, merged)?;
        Self::with_data(dictionary, |data| {
            data.merged.borrow_mut().push(merged.clone());
        })
        .ok_or(ResourceDictionaryError::NotAResourceDictionary)
    }

    /// Replaces `MergedDictionaries[index]` (`MergedDictionaryCollection.SetItem`), running the
    /// same cycle check first so a failed replacement leaves the list unchanged.
    pub fn replace_merged(
        dictionary: &DependencyObject,
        index: usize,
        merged: &Strong<DependencyObject>,
    ) -> Result<(), ResourceDictionaryError> {
        check_merge_cycle(dictionary, merged)?;
        let replaced = Self::with_data(dictionary, |data| {
            let mut list = data.merged.borrow_mut();
            if index < list.len() {
                list[index] = merged.clone();
                true
            } else {
                false
            }
        })
        .ok_or(ResourceDictionaryError::NotAResourceDictionary)?;
        if replaced {
            Ok(())
        } else {
            Err(ResourceDictionaryError::IndexOutOfRange)
        }
    }

    /// Number of merged dictionaries.
    pub fn merged_count(dictionary: &DependencyObject) -> usize {
        Self::with_data(dictionary, |data| data.merged.borrow().len()).unwrap_or(0)
    }

    /// The merged dictionary at `index`.
    pub fn merged_at(
        dictionary: &DependencyObject,
        index: usize,
    ) -> Option<Strong<DependencyObject>> {
        Self::with_data(dictionary, |data| data.merged.borrow().get(index).cloned()).flatten()
    }

    /// Every merged dictionary, in insertion order.
    pub fn merged_dictionaries(dictionary: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        Self::with_data(dictionary, |data| data.merged.borrow().clone()).unwrap_or_default()
    }
}

enum Found {
    Value(Value),
    Lazy {
        factory: LazyFactory,
        shared: bool,
        cache: Rc<RefCell<Option<Value>>>,
    },
}

fn find_own(dictionary: &DependencyObject, key: &ResourceKey) -> Option<Found> {
    ResourceDictionary::with_data(dictionary, |data| {
        let entries = data.entries.borrow();
        match entries.get(key)? {
            Entry::Value(value) => Some(Found::Value(value.clone())),
            Entry::Lazy(lazy) => Some(Found::Lazy {
                factory: lazy.factory,
                shared: lazy.shared,
                cache: lazy.cache.clone(),
            }),
        }
    })
    .flatten()
}

fn materialize(dictionary: &Strong<DependencyObject>, found: Found) -> Value {
    match found {
        Found::Value(value) => value,
        Found::Lazy {
            factory,
            shared,
            cache,
        } => {
            let context = LazyContext {
                dictionary: dictionary.clone(),
            };
            if shared {
                let cached = cache.borrow().clone();
                if let Some(value) = cached {
                    return value;
                }
                let value = factory(&context);
                *cache.borrow_mut() = Some(value.clone());
                value
            } else {
                factory(&context)
            }
        }
    }
}

fn pointer_key(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object) as usize
}

fn lookup_local(
    dictionary: &Strong<DependencyObject>,
    key: &ResourceKey,
) -> Option<Value> {
    if !ResourceDictionary::is_resource_dictionary(dictionary) {
        return None;
    }
    let mut stack: Vec<Strong<DependencyObject>> = vec![dictionary.clone()];
    let mut visited: HashSet<usize> = HashSet::new();
    while let Some(current) = stack.pop() {
        if !visited.insert(pointer_key(&current)) {
            continue;
        }
        if !ResourceDictionary::is_resource_dictionary(&current) {
            continue;
        }
        if let Some(found) = find_own(&current, key) {
            return Some(materialize(&current, found));
        }
        // Push merged dictionaries in insertion order so the last one is popped first
        // (last-merged-first precedence).
        for merged in ResourceDictionary::merged_dictionaries(&current) {
            stack.push(merged);
        }
    }
    None
}

fn check_merge_cycle(
    dictionary: &DependencyObject,
    merged: &Strong<DependencyObject>,
) -> Result<(), ResourceDictionaryError> {
    if !ResourceDictionary::is_resource_dictionary(merged) {
        return Err(ResourceDictionaryError::NotAResourceDictionary);
    }
    if std::ptr::eq(dictionary, &**merged) {
        return Err(ResourceDictionaryError::MergeCycle);
    }
    // `merged` must not already merge `dictionary` (Uno `MergesOrIs`), searched with an
    // explicit stack over the merged graph (Pitfall 4).
    let mut stack: Vec<Strong<DependencyObject>> = vec![merged.clone()];
    let mut visited: HashSet<usize> = HashSet::new();
    while let Some(current) = stack.pop() {
        if !visited.insert(pointer_key(&current)) {
            continue;
        }
        if std::ptr::eq(dictionary, &*current) {
            return Err(ResourceDictionaryError::MergeCycle);
        }
        for child in ResourceDictionary::merged_dictionaries(&current) {
            stack.push(child);
        }
    }
    Ok(())
}
