//! `Microsoft.UI.Xaml.ResourceDictionary` (RES-01): keyed entries, merged and theme
//! dictionaries, lazy factories with `x:Shared` semantics, merge-cycle rejection, WinUI's
//! lookup order and `Source` URI validation.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/resources/ResourceDictionary.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Resources.cpp
//!   winui@14364e6c src/dxaml/xcp/components/theming/FrameworkTheming.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceDictionary.cs
//! Implements: Microsoft.UI.Xaml.ResourceDictionary
//!
//! A dictionary is a `DependencyObject` (class data holds the entries) so it can sit in
//! `FrameworkElement.Resources` like any other object value. Lookup follows WinUI
//! `CResourceDictionary::GetKeyNoRefImpl` (Resources.cpp): the dictionary's own entries, then
//! its `MergedDictionaries` last-merged-first (each searched in full), then the active
//! `ThemeDictionaries` entry (`EnsureActiveThemeDictionary`: HighContrast when the caller's
//! high-contrast flag is set, else Light/Dark for the caller's theme, else Default). Every walk
//! is an explicit stack with a visited guard, never recursion, and merge cycles are rejected
//! before the link is made (Uno `Given_ResourceDictionary_MergeCycle`).
//!
//! `Source` stores a package URI. [`ResourceDictionary::load_source`] consults
//! compiled builders before the loader seam ([`install_xaml_loader`]). `uno-xaml`
//! depends on this crate, so the loader is installed from above as a plain function pointer
//! instead of being called directly (the dependency edge would cycle).

use std::any::Any;
use std::cell::{Cell, RefCell};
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
/// (`WeakResourceInitializer`'s owner in Uno), the entry's key, the theme the lookup runs
/// under, and the entry's own context object when it was inserted with one.
pub struct LazyContext {
    dictionary: Strong<DependencyObject>,
    key: ResourceKey,
    theme: Theme,
    high_contrast: bool,
    ctx: Option<Rc<dyn Any>>,
}

impl LazyContext {
    /// The dictionary whose entry is being materialized.
    pub fn dictionary(&self) -> &Strong<DependencyObject> {
        &self.dictionary
    }

    /// The key being looked up.
    pub fn key(&self) -> &ResourceKey {
        &self.key
    }

    /// The theme of the lookup that materializes the entry.
    pub fn theme(&self) -> Theme {
        self.theme
    }

    /// The high-contrast flag of the lookup.
    pub fn high_contrast(&self) -> bool {
        self.high_contrast
    }

    /// The context object passed to [`ResourceDictionary::insert_lazy_with_context`].
    pub fn ctx(&self) -> Option<&Rc<dyn Any>> {
        self.ctx.as_ref()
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
    ctx: Option<Rc<dyn Any>>,
}

enum Entry {
    Value(Value),
    Lazy(LazyEntry),
}

/// A `ThemeDictionaries` entry: built, or a factory materialized on first access (Uno
/// `ResourceDictionary.ResourceInitializer` theme entries).
#[derive(Clone)]
enum ThemeSlot {
    Ready(Strong<DependencyObject>),
    Lazy(LazyFactory),
}

struct ResourceDictionaryData {
    entries: RefCell<BTreeMap<ResourceKey, Entry>>,
    merged: RefCell<Vec<Strong<DependencyObject>>>,
    theme_dictionaries: RefCell<Vec<(Rc<str>, ThemeSlot)>>,
    source: RefCell<Option<uno_types::Uri>>,
}

impl ResourceDictionaryData {
    fn new() -> Self {
        Self {
            entries: RefCell::new(BTreeMap::new()),
            merged: RefCell::new(Vec::new()),
            theme_dictionaries: RefCell::new(Vec::new()),
            source: RefCell::new(None),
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
        for (_, slot) in self.theme_dictionaries.borrow_mut().drain(..) {
            if let ThemeSlot::Ready(dictionary) = slot {
                out.push(dictionary);
            }
        }
    }
}

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

pub(crate) static RESOURCE_DICTIONARY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RESOURCEDICTIONARY),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_resource_dictionary),
    drain_class_data: Some(drain_resource_dictionary),
    ..ClassVTable::EMPTY
};

fn create_resource_dictionary(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_resource_dictionary_with(type_index, &RESOURCE_DICTIONARY_VTABLE)
}

fn create_resource_dictionary_with(
    type_index: TypeIndex,
    class: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let dictionary = DependencyObject::with_type(type_index, class);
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
    /// `Source` is not a valid `ms-appx:///` URI.
    InvalidSource(String),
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
            ResourceDictionaryError::InvalidSource(reason) => {
                write!(f, "invalid ResourceDictionary.Source: {reason}")
            }
        }
    }
}

impl std::error::Error for ResourceDictionaryError {}

/// A XAML load failure reported through the loader seam. `Display` is
/// `file:line:column: message`, the XAML loader's positioned error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XamlLoadError {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl fmt::Display for XamlLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}: {}", self.file, self.line, self.column, self.message)
    }
}

impl std::error::Error for XamlLoadError {}

/// Loads the XAML document at an `ms-appx:///` URI. With `into`, the document's root element
/// populates that existing object (`LoadComponent(component, uri)`, a dictionary's `Source`)
/// and it is returned; without, a new root object is built.
pub type XamlUriLoader = fn(
    uri: &str,
    into: Option<&Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, XamlLoadError>;

thread_local! {
    static XAML_LOADER: Cell<Option<XamlUriLoader>> = const { Cell::new(None) };
}

/// Installs the XAML loader `load_source` and `Application::load_component` call. `uno-xaml`
/// installs its entry point here (`uno_xaml::loader::install_styling_loader`).
pub fn install_xaml_loader(loader: XamlUriLoader) {
    XAML_LOADER.with(|slot| slot.set(Some(loader)));
}

/// Loads `uri` through the installed XAML loader.
pub(crate) fn load_xaml_uri(
    uri: &str,
    into: Option<&Strong<DependencyObject>>,
) -> Result<Strong<DependencyObject>, XamlLoadError> {
    if let Some(result) = crate::resource_resolver::load_compiled(uri, into) {
        return result;
    }
    match XAML_LOADER.with(Cell::get) {
        Some(loader) => loader(uri, into),
        None => Err(XamlLoadError {
            file: uri.to_owned(),
            line: 0,
            column: 0,
            message: "no XAML loader installed".to_owned(),
        }),
    }
}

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

    /// Creates an empty instance of a `ResourceDictionary` subclass whose vtable is `class` (its
    /// `base` chain reaches [`ResourceDictionary::class_vtable`]; ABI-02 host subclasses).
    pub fn create_subclass(class: &'static ClassVTable) -> Strong<DependencyObject> {
        create_resource_dictionary_with(class.type_index, class)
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
        Self::insert_lazy_entry(dictionary, key, factory, true, None)
    }

    /// Adds a lazy entry that builds a fresh value on every lookup (`x:Shared=false`).
    pub fn insert_not_shared(
        dictionary: &DependencyObject,
        key: ResourceKey,
        factory: LazyFactory,
    ) -> bool {
        Self::insert_lazy_entry(dictionary, key, factory, false, None)
    }

    /// [`ResourceDictionary::insert_lazy`] with a context object the factory reads back through
    /// [`LazyContext::ctx`] (the XAML loader's entry recipe), like `TemplateFactory::with_context`.
    pub fn insert_lazy_with_context(
        dictionary: &DependencyObject,
        key: ResourceKey,
        factory: LazyFactory,
        ctx: Rc<dyn Any>,
    ) -> bool {
        Self::insert_lazy_entry(dictionary, key, factory, true, Some(ctx))
    }

    /// [`ResourceDictionary::insert_not_shared`] with a context object.
    pub fn insert_not_shared_with_context(
        dictionary: &DependencyObject,
        key: ResourceKey,
        factory: LazyFactory,
        ctx: Rc<dyn Any>,
    ) -> bool {
        Self::insert_lazy_entry(dictionary, key, factory, false, Some(ctx))
    }

    fn insert_lazy_entry(
        dictionary: &DependencyObject,
        key: ResourceKey,
        factory: LazyFactory,
        shared: bool,
        ctx: Option<Rc<dyn Any>>,
    ) -> bool {
        let entry = Entry::Lazy(LazyEntry {
            factory,
            shared,
            cache: Rc::new(RefCell::new(None)),
            ctx,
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
    /// dictionaries last-merged-first, then the active `ThemeDictionaries` entry. Iterative
    /// with a visited guard (Pitfall 4).
    pub fn lookup(
        dictionary: &Strong<DependencyObject>,
        key: &ResourceKey,
        theme: Theme,
        high_contrast: bool,
    ) -> Option<Value> {
        lookup_local(dictionary, key, theme, high_contrast)
    }

    /// Whether `lookup` finds `key`.
    pub fn contains_key(
        dictionary: &Strong<DependencyObject>,
        key: &ResourceKey,
        theme: Theme,
        high_contrast: bool,
    ) -> bool {
        lookup_local(dictionary, key, theme, high_contrast).is_some()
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

    /// Sets `ThemeDictionaries[key]` (replacing an existing entry for the key).
    pub fn add_theme_dictionary(
        dictionary: &DependencyObject,
        key: &str,
        theme_dictionary: Strong<DependencyObject>,
    ) -> Result<(), ResourceDictionaryError> {
        if !Self::is_resource_dictionary(&theme_dictionary) {
            return Err(ResourceDictionaryError::NotAResourceDictionary);
        }
        set_theme_slot(dictionary, key, ThemeSlot::Ready(theme_dictionary))
            .then_some(())
            .ok_or(ResourceDictionaryError::NotAResourceDictionary)
    }

    /// Sets `ThemeDictionaries[key]` to a factory run on first access (Uno's
    /// `ThemeDictionaries.Add(key, new ResourceInitializer(...))`); the factory must return a
    /// `ResourceDictionary`. Returns whether `dictionary` is a `ResourceDictionary`.
    pub fn add_theme_dictionary_lazy(
        dictionary: &DependencyObject,
        key: &str,
        factory: LazyFactory,
    ) -> bool {
        set_theme_slot(dictionary, key, ThemeSlot::Lazy(factory))
    }

    /// Removes `ThemeDictionaries[key]`; returns whether one was removed.
    pub fn remove_theme_dictionary(dictionary: &DependencyObject, key: &str) -> bool {
        Self::with_data(dictionary, |data| {
            let mut list = data.theme_dictionaries.borrow_mut();
            let before = list.len();
            list.retain(|(candidate, _)| &**candidate != key);
            list.len() != before
        })
        .unwrap_or(false)
    }

    /// Clears `ThemeDictionaries`.
    pub fn clear_theme_dictionaries(dictionary: &DependencyObject) {
        Self::with_data(dictionary, |data| data.theme_dictionaries.borrow_mut().clear());
    }

    /// ThemeDictionaries.ContainsKey does not run the lazy factory.
    pub fn contains_theme_dictionary(dictionary: &DependencyObject, key: &str) -> bool {
        Self::with_data(dictionary, |data| {
            data.theme_dictionaries.borrow().iter().any(|(name, _)| &**name == key)
        }).unwrap_or(false)
    }

    /// The theme dictionary registered under `key`, materializing a lazy one
    /// (`TryGetThemeDictionary`).
    pub fn theme_dictionary(
        dictionary: &DependencyObject,
        key: &str,
    ) -> Option<Strong<DependencyObject>> {
        resolve_theme_dictionary(dictionary, key)
    }

    /// The dictionary's own entry for `key` (`ContainsKeyLocal` + `TryGetValue` with
    /// `shouldCheckSystem: false` on own entries): no merged, theme or system lookup.
    pub fn lookup_own(dictionary: &Strong<DependencyObject>, key: &ResourceKey) -> Option<Value> {
        let found = find_own(dictionary, key)?;
        Some(materialize(dictionary, key, found, Theme::None, false))
    }

    /// [`ResourceDictionary::lookup`] then the system resources (Uno's indexer with
    /// `shouldCheckSystem: true`): provider system colors, then the built-in system colors.
    pub fn lookup_with_system(
        dictionary: &Strong<DependencyObject>,
        key: &ResourceKey,
        theme: Theme,
        high_contrast: bool,
    ) -> Option<Value> {
        lookup_local(dictionary, key, theme, high_contrast).or_else(|| match key {
            ResourceKey::String(name) => crate::framework_theming::system_resource(name)
                .or_else(|| {
                    crate::framework_theming::built_in_system_resource(name, theme, high_contrast)
                }),
            ResourceKey::Type(_) => None,
        })
    }

    /// Sets `ResourceDictionary.Source` after validating the package URI. See
    /// [`ResourceDictionary::load_source`] for loading its payload.
    pub fn set_source(
        dictionary: &DependencyObject,
        uri: &str,
    ) -> Result<uno_types::Uri, ResourceDictionaryError> {
        let parsed = uno_types::Uri::parse(uri)
            .map_err(|error| ResourceDictionaryError::InvalidSource(error.to_string()))?;
        let files = parsed.scheme() == "ms-resource"
            && parsed.path().get(..7).is_some_and(|s| s.eq_ignore_ascii_case("/Files/"))
            && parsed.path().len() > 7;
        if (parsed.scheme() != "ms-appx" && !files)
            || !parsed.host().is_empty()
            || !parsed.path().starts_with('/')
        {
            return Err(ResourceDictionaryError::InvalidSource(format!(
                "`{uri}` is not an ms-appx:/// or ms-resource:///Files/ URI"
            )));
        }
        Self::with_data(dictionary, |data| {
            *data.source.borrow_mut() = Some(parsed.clone());
        })
        .ok_or(ResourceDictionaryError::NotAResourceDictionary)?;
        Ok(parsed)
    }

    /// The validated `Source` URI, if one has been set.
    pub fn source(dictionary: &DependencyObject) -> Option<uno_types::Uri> {
        Self::with_data(dictionary, |data| data.source.borrow().clone()).flatten()
    }

    /// Loads the XAML payload referenced by `Source` into this dictionary through the installed
    /// XAML loader ([`install_xaml_loader`]): the document's root `ResourceDictionary` element
    /// populates `dictionary` (WinUI loads the file into the dictionary that declares it).
    /// Returns the dictionary. A load failure, or a document whose root is not a
    /// `ResourceDictionary`, is [`ResourceDictionaryError::InvalidSource`].
    pub fn load_source(dictionary: &DependencyObject) -> Result<Value, ResourceDictionaryError> {
        Self::load_source_with(dictionary, load_xaml_uri)
    }

    /// [`ResourceDictionary::load_source`] for compiled pages: only a dictionary registered with
    /// [`crate::resource_resolver::register_compiled_dictionary`] can be loaded. The XAML loader
    /// is never called, so a page cannot fall back to it unnoticed (Phase 9 D-20).
    pub fn load_compiled_source(dictionary: &DependencyObject) -> Result<Value, ResourceDictionaryError> {
        Self::load_source_with(dictionary, |uri, into| {
            crate::resource_resolver::load_compiled(uri, into).unwrap_or_else(|| {
                Err(XamlLoadError {
                    file: uri.to_owned(),
                    line: 0,
                    column: 0,
                    message: "no compiled dictionary is registered for this file".to_owned(),
                })
            })
        })
    }

    fn load_source_with(
        dictionary: &DependencyObject,
        load: XamlUriLoader,
    ) -> Result<Value, ResourceDictionaryError> {
        if !Self::is_resource_dictionary(dictionary) {
            return Err(ResourceDictionaryError::NotAResourceDictionary);
        }
        let Some(source) = Self::source(dictionary) else {
            return Err(ResourceDictionaryError::InvalidSource(
                "Source is not set".into(),
            ));
        };
        let target = uno_base::Weak::from_ref(dictionary)
            .upgrade()
            .ok_or(ResourceDictionaryError::NotAResourceDictionary)?;
        let loaded = load(&source.to_string(), Some(&target))
            .map_err(|error| ResourceDictionaryError::InvalidSource(error.to_string()))?;
        if !Self::is_resource_dictionary(&loaded) {
            return Err(ResourceDictionaryError::InvalidSource(format!(
                "`{source}` is not a ResourceDictionary"
            )));
        }
        Ok(Value::Object(target))
    }
}

enum Found {
    Value(Value),
    Lazy {
        factory: LazyFactory,
        shared: bool,
        cache: Rc<RefCell<Option<Value>>>,
        ctx: Option<Rc<dyn Any>>,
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
                ctx: lazy.ctx.clone(),
            }),
        }
    })
    .flatten()
}

fn materialize(
    dictionary: &Strong<DependencyObject>,
    key: &ResourceKey,
    found: Found,
    theme: Theme,
    high_contrast: bool,
) -> Value {
    match found {
        Found::Value(value) => value,
        Found::Lazy {
            factory,
            shared,
            cache,
            ctx,
        } => {
            let context = LazyContext {
                dictionary: dictionary.clone(),
                key: key.clone(),
                theme,
                high_contrast,
                ctx,
            };
            if shared && let Some(value) = cache.borrow().clone() {
                return value;
            }
            let value = factory(&context);
            if let Value::Object(style) = &value
                && style.type_index().0 == uno_meta::tables::TYPE_STYLE
            {
                crate::Style::remember_definition(style, dictionary);
            }
            if shared {
                *cache.borrow_mut() = Some(value.clone());
            }
            value
        }
    }
}

fn pointer_key(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object) as usize
}

/// `CResourceDictionary::EnsureActiveThemeDictionary`: the high-contrast dictionary when the
/// caller's flag is set, else the Light/Dark dictionary for the caller's theme, else Default.
fn active_theme_dictionary(
    dictionary: &DependencyObject,
    theme: Theme,
    high_contrast: bool,
) -> Option<Strong<DependencyObject>> {
    let names: Vec<Rc<str>> = ResourceDictionary::with_data(dictionary, |data| {
        data.theme_dictionaries
            .borrow()
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    })
    .unwrap_or_default();
    let has = |name: &str| names.iter().any(|candidate| &**candidate == name);
    let name = if high_contrast && has("HighContrast") {
        "HighContrast"
    } else {
        match theme {
            Theme::Light if has("Light") => "Light",
            Theme::Dark if has("Dark") => "Dark",
            _ if has("Default") => "Default",
            _ => return None,
        }
    };
    resolve_theme_dictionary(dictionary, name)
}

fn set_theme_slot(dictionary: &DependencyObject, key: &str, slot: ThemeSlot) -> bool {
    let key: Rc<str> = intern(key);
    ResourceDictionary::with_data(dictionary, |data| {
        let mut list = data.theme_dictionaries.borrow_mut();
        if let Some((_, existing)) = list.iter_mut().find(|(candidate, _)| *candidate == key) {
            *existing = slot;
        } else {
            list.push((key, slot));
        }
    })
    .is_some()
}

/// The theme dictionary under `key`, running a lazy entry's factory once (no borrow is held
/// while it runs) and caching the built dictionary in its slot.
fn resolve_theme_dictionary(
    dictionary: &DependencyObject,
    key: &str,
) -> Option<Strong<DependencyObject>> {
    let slot = ResourceDictionary::with_data(dictionary, |data| {
        data.theme_dictionaries
            .borrow()
            .iter()
            .find(|(candidate, _)| &**candidate == key)
            .map(|(_, slot)| slot.clone())
    })
    .flatten()?;
    let factory = match slot {
        ThemeSlot::Ready(theme_dictionary) => return Some(theme_dictionary),
        ThemeSlot::Lazy(factory) => factory,
    };
    let context = LazyContext {
        dictionary: uno_base::Weak::from_ref(dictionary).upgrade()?,
        key: ResourceKey::string(key),
        theme: Theme::None,
        high_contrast: key.starts_with("HighContrast"),
        ctx: None,
    };
    let Value::Object(built) = factory(&context) else {
        return None;
    };
    if !ResourceDictionary::is_resource_dictionary(&built) {
        return None;
    }
    set_theme_slot(dictionary, key, ThemeSlot::Ready(built.clone()));
    Some(built)
}

fn lookup_local(
    dictionary: &Strong<DependencyObject>,
    key: &ResourceKey,
    theme: Theme,
    high_contrast: bool,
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
            return Some(materialize(&current, key, found, theme, high_contrast));
        }
        // Push the active theme dictionary first so it is processed after every merged
        // dictionary; push merged dictionaries in insertion order so the last one is on top
        // (last-merged-first precedence).
        if let Some(theme_dictionary) = active_theme_dictionary(&current, theme, high_contrast) {
            stack.push(theme_dictionary);
        }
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
