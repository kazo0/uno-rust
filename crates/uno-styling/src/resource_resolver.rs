//! Resource lookup order (RES-01): port of WinUI `ResourceResolver.cpp`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/resources/ResourceResolver.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceDictionary.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceResolver.cs
//!
//! `lookup` walks the element's own `Resources` dictionary and then its parent chain
//! iteratively (`GetAmbientValuesRuntime`), looking a key up in each dictionary with WinUI's
//! order, and finally falls back to the application-level dictionary seam
//! (`FallbackGetKeyForResourceResolutionNoRef`). A template member's walk never goes past its
//! templated parent; [`lookup_with_scope`] then falls back to the template's captured definition
//! scope (`ScopedResources.cpp` / cached parser context). Plan 04-05 installs
//! `Application.Resources`; until then [`application_resources`] returns `None`.
//!
//! [`update_system_color_and_brush_resources`] ports Uno's
//! `ResourceResolver.UpdateSystemColorAndBrushResources` (uno@2644c82a6f
//! src/Uno.UI/UI/Xaml/ResourceResolver.cs:1366-1610): the high-contrast pass that rewrites
//! existing system color/brush entries of HighContrast theme dictionaries in place, remembering
//! each overridden entry's baseline so a later pass can restore it.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_RESOURCES, TYPE_CONTROL, TYPE_FRAMEWORKELEMENT, TYPE_SOLIDCOLORBRUSH,
};
use uno_props::namescope;
use uno_props::{DependencyObject, Theme, Value};

use crate::framework_theming::ColorAndBrushResourceInfo;
use crate::resource_dictionary::{ResourceDictionary, ResourceKey};
use crate::scoped_resources::{self, ResourceScope};

type Builder = fn(&Strong<DependencyObject>);
type Factory = fn() -> Strong<DependencyObject>;

thread_local! {
    static DICTIONARIES: RefCell<HashMap<String, Builder>> = RefCell::new(HashMap::new());
    static COMPONENTS: RefCell<HashMap<String, Factory>> = RefCell::new(HashMap::new());
    static LOADING: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static LOCATION: PropertyIndex = uno_meta::dynamic_metadata::register_property(
        TypeIndex(uno_meta::tables::TYPE_RESOURCEDICTIONARY), "OriginalSourceLocation",
        uno_meta::tables::VALUE_KIND_STRING, 0, uno_meta::tables::PROP_FLAG_ATTACHED,
    ).expect("source location property");
}

/// Uno ResourceResolver.RegisterResourceDictionaryBySource uses OrdinalIgnoreCase.
/// The generator emits ASCII package paths. Preserve the original Source on the
/// instance and normalize only the lookup key.
fn package_key(uri: &str) -> Option<String> {
    for prefix in ["ms-appx:///", "ms-resource:///Files/"] {
        if let Some((scheme, path)) = uri.split_at_checked(prefix.len())
            && scheme.eq_ignore_ascii_case(prefix)
            && !path.is_empty()
        {
            return Some(path.to_ascii_lowercase());
        }
    }
    None
}

/// Add a generated dictionary builder. Repeating register_all is harmless.
pub fn register_compiled_dictionary(uri: &str, build: fn(&Strong<DependencyObject>)) {
    let key = package_key(uri).expect("compiled dictionary URI");
    DICTIONARIES.with(|map| { map.borrow_mut().entry(key).or_insert(build); });
}

/// Factory for Application.LoadComponent(uri), including typed pages and dictionaries.
pub fn register_compiled_component(uri: &str, create: fn() -> Strong<DependencyObject>) {
    let key = package_key(uri).expect("compiled component URI");
    COMPONENTS.with(|map| { map.borrow_mut().entry(key).or_insert(create); });
}

struct Loading(String);

impl Drop for Loading {
    fn drop(&mut self) {
        LOADING.with(|set| set.borrow_mut().remove(&self.0));
    }
}

pub(crate) fn load_compiled(
    uri: &str,
    into: Option<&Strong<DependencyObject>>,
) -> Option<Result<Strong<DependencyObject>, crate::resource_dictionary::XamlLoadError>> {
    let key = package_key(uri)?;
    // Release the table borrow before a builder loads its merged dictionaries.
    let factory = COMPONENTS.with(|map| map.borrow().get(&key).copied());
    let builder = DICTIONARIES.with(|map| map.borrow().get(&key).copied());
    if builder.is_none() && (factory.is_none() || into.is_some()) {
        return None;
    }
    if !LOADING.with(|set| set.borrow_mut().insert(key.clone())) {
        return Some(Err(crate::resource_dictionary::XamlLoadError {
            file: uri.into(), line: 1, column: 1, message: "cyclic compiled dictionary source".into(),
        }));
    }
    let _guard = Loading(key);
    if into.is_none() && let Some(create) = factory {
        return Some(Ok(create()));
    }
    let build = builder?;
    let target = match into {
        Some(obj) if ResourceDictionary::is_resource_dictionary(obj) => obj.clone(),
        Some(_) => return None,
        None => ResourceDictionary::create(),
    };
    build(&target);
    Some(Ok(target))
}

/// Uno's OriginalSourceLocation stamp. A subclass that initialized itself
/// already owns its declaration site, which takes precedence over a use site.
pub fn stamp_source(obj: &DependencyObject, location: &str) {
    LOCATION.with(|p| {
        if !matches!(obj.get_value(*p), Value::Str(_)) {
            obj.set_value_internal(*p, Value::Str(location.into())).expect("source location");
        }
    });
}

pub fn source_location(obj: &DependencyObject) -> Option<std::rc::Rc<str>> {
    LOCATION.with(|p| match obj.get_value(*p) {
        Value::Str(s) => Some(s),
        _ => None,
    })
}

/// App implementation of Uno's CustomXamlResourceLoader.GetResource. An unset
/// result leaves the target property at its existing value.
pub type CustomResourceLoader = fn(&str, &DependencyObject, Option<PropertyIndex>) -> Option<Value>;

thread_local! {
    static CUSTOM_LOADER: std::cell::Cell<Option<CustomResourceLoader>> = const { std::cell::Cell::new(None) };
}

pub fn set_custom_resource_loader(loader: Option<CustomResourceLoader>) {
    CUSTOM_LOADER.with(|slot| slot.set(loader));
}

pub fn custom_resource(key: &str, target: &DependencyObject, property: Option<PropertyIndex>) -> Option<Value> {
    CUSTOM_LOADER.with(std::cell::Cell::get)?(key, target, property)
}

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
    lookup_impl(element, scope, key, theme, high_contrast, true)
}

/// A VisualState setter's `{ThemeResource}` lookup (Uno `ResourceResolver.ApplyVisualStateSetter`
/// -> `TryVisualTreeRetrieval`, uno@2644c82a6f ResourceResolver.cs:485-555): the target's own and
/// every ancestor dictionary of the live visual tree, past the templated parent, so a key a
/// control's ancestor overrides wins over the application theme
/// (`Given_ThemeResource.ThemeResource_When_Setter_Override_State_From_Visual_Parent`), then the
/// template's definition scope and the application dictionary.
pub fn lookup_visual_state_setter(
    element: &DependencyObject,
    scope: Option<&ResourceScope>,
    key: &ResourceKey,
    theme: Theme,
    high_contrast: bool,
) -> Option<Value> {
    lookup_impl(element, scope, key, theme, high_contrast, false)
}

fn lookup_impl(
    element: &DependencyObject,
    scope: Option<&ResourceScope>,
    key: &ResourceKey,
    theme: Theme,
    high_contrast: bool,
    stop_at_templated_parent: bool,
) -> Option<Value> {
    // System color/brush keys resolve from the host-provided system settings before any
    // dictionary lookup (D-02 lookup side, FrameworkTheming::RebuildColorAndBrushResources).
    if let ResourceKey::String(name) = key
        && let Some(value) = crate::framework_theming::system_resource(name)
    {
        return Some(value);
    }
    let templated_parent = namescope::templated_parent(element).filter(|_| stop_at_templated_parent);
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
    if let Some(application) = application_resources()
        && let Some(value) = ResourceDictionary::lookup(&application, key, theme, high_contrast)
    {
        return Some(value);
    }
    // Uno's system-dictionary fallback: the framework's built-in system colors.
    match key {
        ResourceKey::String(name) => {
            crate::framework_theming::built_in_system_resource(name, theme, high_contrast)
        }
        ResourceKey::Type(_) => None,
    }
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

/// The HighContrast theme-dictionary keys the pass updates.
const HIGH_CONTRAST_THEME_KEYS: [&str; 4] = [
    "HighContrast",
    "HighContrastBlack",
    "HighContrastWhite",
    "HighContrastCustom",
];

/// Uno `HighContrastResourceState`: per theme dictionary, each key's baseline (pre-override)
/// color and the color the last pass applied.
#[derive(Default)]
struct HighContrastResourceState {
    baseline_colors: HashMap<&'static str, uno_types::Color>,
    last_applied_colors: HashMap<&'static str, uno_types::Color>,
}

impl HighContrastResourceState {
    /// `GetTargetColor`: re-captures the baseline when the entry changed since the last pass
    /// (an app write), then returns the baseline on restore, else the system color.
    fn target_color(
        &mut self,
        key: &'static str,
        current: uno_types::Color,
        system: uno_types::Color,
        restore_default: bool,
    ) -> uno_types::Color {
        let stale = self
            .last_applied_colors
            .get(key)
            .is_some_and(|last| *last != current);
        if stale || !self.baseline_colors.contains_key(key) {
            self.baseline_colors.insert(key, current);
        }
        let target = if restore_default {
            self.baseline_colors[key]
        } else {
            system
        };
        self.last_applied_colors.insert(key, target);
        target
    }
}

thread_local! {
    /// Uno's `ConditionalWeakTable<ResourceDictionary, HighContrastResourceState>`, keyed weakly.
    static HIGH_CONTRAST_STATES: RefCell<Vec<(uno_base::Weak<DependencyObject>, HighContrastResourceState)>> =
        const { RefCell::new(Vec::new()) };
}

fn state_index(states: &[(uno_base::Weak<DependencyObject>, HighContrastResourceState)], dictionary: &DependencyObject) -> Option<usize> {
    states.iter().position(|(weak, _)| {
        weak.upgrade()
            .is_some_and(|candidate| std::ptr::eq(&*candidate, dictionary))
    })
}

fn has_state(dictionary: &DependencyObject) -> bool {
    HIGH_CONTRAST_STATES.with(|states| state_index(&states.borrow(), dictionary).is_some())
}

fn live_state_count() -> usize {
    HIGH_CONTRAST_STATES.with(|states| {
        let mut states = states.borrow_mut();
        states.retain(|(weak, _)| weak.upgrade().is_some());
        states.len()
    })
}

fn target_color(
    dictionary: &DependencyObject,
    key: &'static str,
    current: uno_types::Color,
    system: uno_types::Color,
    restore_default: bool,
) -> uno_types::Color {
    HIGH_CONTRAST_STATES.with(|states| {
        let mut states = states.borrow_mut();
        let index = match state_index(&states, dictionary) {
            Some(index) => index,
            None => {
                states.push((uno_base::Weak::from_ref(dictionary), HighContrastResourceState::default()));
                states.len() - 1
            }
        };
        states[index].1.target_color(key, current, system, restore_default)
    })
}

fn remove_state(dictionary: &DependencyObject) {
    HIGH_CONTRAST_STATES.with(|states| {
        let mut states = states.borrow_mut();
        if let Some(index) = state_index(&states, dictionary) {
            states.remove(index);
        }
    });
}

fn color_value(value: Option<Value>) -> Option<uno_types::Color> {
    match value? {
        Value::Struct(uno_props::StructValue::Color(color)) => Some(color),
        _ => None,
    }
}

/// Uno `ResourceResolver.UpdateSystemColorAndBrushResources(rootDictionary, resources,
/// restoreDefaults)`: walks `root` and its merged dictionaries for HighContrast theme
/// dictionaries and, in each (and its merged dictionaries), rewrites the color entries and the
/// solid brushes of the listed keys that already exist there. Missing keys are not added. With
/// `restore_defaults` the recorded baseline colors come back; when nothing was ever overridden
/// the walk is skipped so lazy theme dictionaries stay unmaterialized. Iterative, with one
/// visited guard (Pitfall 4).
pub fn update_system_color_and_brush_resources(
    root: &Strong<DependencyObject>,
    resources: &[ColorAndBrushResourceInfo],
    restore_defaults: bool,
) {
    if restore_defaults && live_state_count() == 0 {
        return;
    }
    enum Walk {
        Dictionary(Strong<DependencyObject>),
        ThemeDictionary(Strong<DependencyObject>),
    }
    let mut visited: HashSet<usize> = HashSet::new();
    let mut stack = vec![Walk::Dictionary(root.clone())];
    while let Some(item) = stack.pop() {
        match item {
            Walk::Dictionary(dictionary) => {
                if !visited.insert(address(&dictionary)) {
                    continue;
                }
                // Pushed in reverse so the walk visits theme dictionaries, then merged ones, in
                // Uno's order.
                for merged in ResourceDictionary::merged_dictionaries(&dictionary).into_iter().rev() {
                    stack.push(Walk::Dictionary(merged));
                }
                for key in HIGH_CONTRAST_THEME_KEYS.iter().rev() {
                    if let Some(theme_dictionary) = ResourceDictionary::theme_dictionary(&dictionary, key) {
                        stack.push(Walk::ThemeDictionary(theme_dictionary));
                    }
                }
            }
            Walk::ThemeDictionary(dictionary) => {
                if !visited.insert(address(&dictionary)) {
                    continue;
                }
                if !restore_defaults || has_state(&dictionary) {
                    update_theme_dictionary(&dictionary, resources, restore_defaults);
                }
                for merged in ResourceDictionary::merged_dictionaries(&dictionary).into_iter().rev() {
                    stack.push(Walk::ThemeDictionary(merged));
                }
            }
        }
    }
}

fn address(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object) as usize
}

fn update_theme_dictionary(
    dictionary: &Strong<DependencyObject>,
    resources: &[ColorAndBrushResourceInfo],
    restore_defaults: bool,
) {
    let color_property = PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR);
    for resource in resources {
        let [alpha, r, g, b] = resource.rgb_value.to_be_bytes();
        let system = uno_types::Color {
            a: if resource.override_alpha { 0xFF } else { alpha },
            r,
            g,
            b,
        };
        let color_key = ResourceKey::string(resource.color_key);
        if let Some(current) = color_value(ResourceDictionary::lookup_own(dictionary, &color_key)) {
            let target = target_color(dictionary, resource.color_key, current, system, restore_defaults);
            if current != target {
                ResourceDictionary::insert(
                    dictionary,
                    color_key,
                    Value::Struct(uno_props::StructValue::Color(target)),
                );
            }
        }
        let Some(brush_key) = resource.brush_key else {
            continue;
        };
        if let Some(Value::Object(brush)) =
            ResourceDictionary::lookup_own(dictionary, &ResourceKey::string(brush_key))
            && is_assignable_from(TypeIndex(TYPE_SOLIDCOLORBRUSH), brush.type_index())
        {
            let current = color_value(Some(brush.get_value(color_property))).unwrap_or_default();
            let target = target_color(dictionary, brush_key, current, system, restore_defaults);
            if current != target {
                let _ = brush.set_value(
                    color_property,
                    Value::Struct(uno_props::StructValue::Color(target)),
                );
            }
        }
    }
    if restore_defaults {
        remove_state(dictionary);
    }
}
