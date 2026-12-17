//! Resource lookup order (RES-01): port of WinUI `ResourceResolver.cpp`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/resources/ResourceResolver.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceDictionary.cs
//!
//! `lookup` walks the element's own `Resources` dictionary and then its parent chain
//! iteratively (`GetAmbientValuesRuntime`), looking a key up in each dictionary with WinUI's
//! order, and finally falls back to the application-level dictionary seam
//! (`FallbackGetKeyForResourceResolutionNoRef`). A template member's walk never goes past its
//! templated parent; [`lookup_with_scope`] then falls back to the template's captured definition
//! scope (`ScopedResources.cpp` / cached parser context). Plan 04-05 installs
//! `Application.Resources`; until then [`application_resources`] returns `None`.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_RESOURCES, TYPE_CONTROL, TYPE_FRAMEWORKELEMENT};
use uno_props::namescope;
use uno_props::{DependencyObject, Theme, Value};

use crate::resource_dictionary::{ResourceDictionary, ResourceKey};
use crate::scoped_resources::{self, ResourceScope};

/// The application-level dictionary seam (`CCoreServices::GetApplicationResourceDictionary`).
/// Returns `None` until plan 04-05 installs `Application.Resources`.
pub fn application_resources() -> Option<Strong<DependencyObject>> {
    crate::application::Application::existing_resources()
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
    lookup_with_scope(element, None, key, theme, high_contrast)
}

/// [`lookup`] with a template's captured definition scope: the element's own and parent
/// dictionaries are searched first, stopping at the templated parent for a template member,
/// then the captured [`ResourceScope`], then the application dictionary.
pub fn lookup_with_scope(
    element: &DependencyObject,
    scope: Option<&ResourceScope>,
    key: &ResourceKey,
    theme: Theme,
    high_contrast: bool,
) -> Option<Value> {
    // System color/brush keys resolve from the host-provided system settings before any
    // dictionary lookup (D-02 lookup side, FrameworkTheming::RebuildColorAndBrushResources).
    if let ResourceKey::String(name) = key
        && let Some(value) = crate::framework_theming::system_resource(name)
    {
        return Some(value);
    }
    let templated_parent = namescope::templated_parent(element);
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
        // A template member never walks past its templated parent.
        if templated_parent
            .as_ref()
            .is_some_and(|templated| parent.ptr_eq(templated))
        {
            break;
        }
        node = Node::Owned(parent);
    }
    if let Some(scope) = scope
        && let Some(value) = scoped_resources::lookup(scope, key, theme, high_contrast)
    {
        return Some(value);
    }
    let application = application_resources()?;
    ResourceDictionary::lookup(&application, key, theme, high_contrast)
}

/// `ResourceResolver::ResolveImplicitStyleKeyImpl`: the implicit/type-keyed walk.
///
/// Walks the element's own and parent `Resources` dictionaries for a `TypeIndex` key. For a
/// non-`Control` element that has a templated parent, the walk stops at the template root (it
/// does not check the templated parent). When the walk finds nothing, `Application.Resources` is
/// searched only for controls and for elements that are not template parts.
pub fn find_by_type(
    element: &DependencyObject,
    type_index: TypeIndex,
    theme: Theme,
    high_contrast: bool,
) -> Option<Value> {
    let key = ResourceKey::type_key(type_index);
    let is_control = is_assignable_from(TypeIndex(TYPE_CONTROL), element.type_index());
    let templated_parent = namescope::templated_parent(element);

    let mut node = Node::Borrowed(element);
    loop {
        let (found, parent) = {
            let current = node.get();
            let found = resources_dictionary(current).and_then(|dictionary| {
                ResourceDictionary::lookup(&dictionary, &key, theme, high_contrast)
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
        // For non-Control elements with a templated parent, stop at the template root: do not
        // look the implicit style up on the templated parent (ResourceResolver.cpp:867-870).
        if !is_control
            && templated_parent
                .as_ref()
                .is_some_and(|templated| parent.ptr_eq(templated))
        {
            break;
        }
        node = Node::Owned(parent);
    }

    // Application resources: all controls, and non-controls that are not template parts.
    if is_control || templated_parent.is_none() {
        let application = application_resources()?;
        return ResourceDictionary::lookup(&application, &key, theme, high_contrast);
    }
    None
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
pub(crate) fn resources_dictionary(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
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
