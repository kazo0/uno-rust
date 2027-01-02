//! Template definition scopes (RES-01): the resource dictionaries a template captures where it
//! is defined, held beside the template namescope (`TemplateContext` in plan 04-10).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/resources/ScopedResources.cpp
//!   winui@14364e6c src/dxaml/xcp/components/resources/ResourceResolver.cpp
//!     (`GetAmbientValuesRuntime` / `TryResolveResourceFromCachedParserContext`)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceDictionary.cs
//!
//! A template member resolves a key first in the ambient dictionaries of the scope where the
//! template was defined (`ResourceResolver.cpp` cached parser context), never walking past the
//! templated parent. This module holds that captured scope; [`crate::resource_resolver`] applies
//! the lookup order.

use uno_base::{Strong, Weak};
use uno_props::{DependencyObject, Theme, Value};

use crate::resource_dictionary::{ResourceDictionary, ResourceKey};
use crate::resource_resolver::resources_dictionary;

/// The resource dictionaries captured at a template's definition site, nearest first. They are held
/// weakly, because the dictionary that holds the template is one of them: WinUI replaces the
/// instances of the saved parser stack "with weakrefs", "in order to avoid circular references"
/// (`ObjectWriterRuntime::RemoveObjectReferencesFromStack`, ObjectWriterRuntime.cpp:733, 793-813).
#[derive(Clone, Default)]
pub struct ResourceScope {
    dictionaries: Vec<Weak<DependencyObject>>,
}

impl ResourceScope {
    /// An empty scope (a template defined where no element has resources).
    pub fn empty() -> Self {
        Self::default()
    }

    /// A scope holding one definition dictionary.
    pub fn from_dictionary(dictionary: Strong<DependencyObject>) -> Self {
        let mut scope = Self::empty();
        if ResourceDictionary::is_resource_dictionary(&dictionary) {
            scope.dictionaries.push(dictionary.downgrade());
        }
        scope
    }

    /// A scope over `dictionaries`, nearest first (the XAML loader's parser context: the
    /// dictionaries of the elements being loaded around a template or entry). Anything that is
    /// not a `ResourceDictionary` is skipped.
    pub fn from_dictionaries(dictionaries: Vec<Strong<DependencyObject>>) -> Self {
        Self {
            dictionaries: dictionaries
                .iter()
                .filter(|dictionary| ResourceDictionary::is_resource_dictionary(dictionary))
                .map(Strong::downgrade)
                .collect(),
        }
    }

    /// Captures the ambient `Resources` dictionaries of `element` and its parent chain at the
    /// template's definition site (element's own dictionary first).
    pub fn capture(element: &DependencyObject) -> Self {
        let mut dictionaries = Vec::new();
        let mut node = Node::Borrowed(element);
        loop {
            let parent = {
                let current = node.get();
                if let Some(dictionary) = resources_dictionary(current) {
                    dictionaries.push(dictionary.downgrade());
                }
                current.parent()
            };
            let Some(parent) = parent else { break };
            node = Node::Owned(parent);
        }
        Self { dictionaries }
    }

    /// Whether the scope captured no dictionaries.
    pub fn is_empty(&self) -> bool {
        self.dictionaries.is_empty()
    }

    /// The captured dictionaries that are still there, nearest first.
    pub fn dictionaries(&self) -> Vec<Strong<DependencyObject>> {
        self.dictionaries.iter().filter_map(Weak::upgrade).collect()
    }
}

/// Resolves `key` in the captured definition scope (`ResourceResolver.cpp` cached parser
/// context): each captured dictionary is searched with WinUI's dictionary order.
pub fn lookup(
    scope: &ResourceScope,
    key: &ResourceKey,
    theme: Theme,
    high_contrast: bool,
) -> Option<Value> {
    scope
        .dictionaries
        .iter()
        .filter_map(Weak::upgrade)
        .find_map(|dictionary| ResourceDictionary::lookup(&dictionary, key, theme, high_contrast))
}

enum Node<'a> {
    Borrowed(&'a DependencyObject),
    Owned(Strong<DependencyObject>),
}

impl Node<'_> {
    fn get(&self) -> &DependencyObject {
        match self {
            Node::Borrowed(element) => element,
            Node::Owned(element) => element,
        }
    }
}
