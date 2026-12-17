//! Resource lookup order (RES-01): port of WinUI `ResourceResolver.cpp`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/resources/ResourceResolver.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceDictionary.cs
//!
//! `lookup` walks the element's own `Resources` dictionary and then its parent chain
//! iteratively (`GetAmbientValuesRuntime`), looking a key up in each dictionary with WinUI's
//! order, and finally falls back to the application-level dictionary seam
//! (`FallbackGetKeyForResourceResolutionNoRef`). Plan 04-05 installs `Application.Resources`;
//! until then [`application_resources`] returns `None`.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_RESOURCES, TYPE_FRAMEWORKELEMENT};
use uno_props::{DependencyObject, Theme, Value};

use crate::resource_dictionary::{ResourceDictionary, ResourceKey};

/// The application-level dictionary seam (`CCoreServices::GetApplicationResourceDictionary`).
/// Returns `None` until plan 04-05 installs `Application.Resources`.
pub fn application_resources() -> Option<Strong<DependencyObject>> {
    None
}

/// Resolves `key` for `element` in WinUI's lookup order: the element's own `Resources`
/// dictionary (own entries, then merged last-merged-first, then the active theme dictionary),
/// then each parent's dictionary, then the application dictionary.
pub fn lookup(
    element: &DependencyObject,
    key: &ResourceKey,
    theme: Theme,
    high_contrast: bool,
) -> Option<Value> {
    let mut node = Node::Borrowed(element);
    loop {
        let (found, parent) = {
            let current = node.get();
            let found = resources_dictionary(current)
                .and_then(|dictionary| {
                    ResourceDictionary::lookup(&dictionary, key, theme, high_contrast)
                });
            let parent = if found.is_some() {
                None
            } else {
                current.parent()
            };
            (found, parent)
        };
        if let Some(value) = found {
            return Some(value);
        }
        let Some(parent) = parent else { break };
        node = Node::Owned(parent);
    }
    let application = application_resources()?;
    ResourceDictionary::lookup(&application, key, theme, high_contrast)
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

/// The element's attached `FrameworkElement.Resources` dictionary (`GetResourcesNoCreate`).
fn resources_dictionary(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    if !is_assignable_from(TypeIndex(TYPE_FRAMEWORKELEMENT), element.type_index()) {
        return None;
    }
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES)) {
        Value::Object(dictionary) if ResourceDictionary::is_resource_dictionary(&dictionary) => {
            Some(dictionary)
        }
        _ => None,
    }
}
