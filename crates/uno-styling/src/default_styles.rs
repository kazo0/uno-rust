//! Default (built-in) style registry (RES-04): the code-built stand-in for
//! `Themes/Generic.xaml`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DefaultStyles.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Control.cpp
//!     (`CControl::EnterImpl` -> `ApplyBuiltInStyle` -> `GetBuiltInStyle`)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Style/Style.cs
//!     (`RegisterDefaultStyleForType`, `GetDefaultStyleForType`)
//!
//! WinUI resolves a control's built-in style from the per-library `generic.xaml` cache, keyed
//! by the control's `DefaultStyleKey` (a type by default). Real Fluent `Generic.xaml` data is
//! Phase 6 (RES-06, D-08): Phase 4 fills this registry with code-built `ResourceDictionary`
//! values, so the lookup is a thread-local registry shaped like the `VTABLES` static lookup —
//! one framework dictionary plus per-library dictionaries registered through
//! [`register_library_generic`], with no per-type startup registration (PROJECT.md
//! binary-size rule). Phase 6 replaces the code-built dictionaries with the sorted static
//! generic.xaml table.
//!
//! `get_built_in_style` resolves a `TypeIndex` key through the 04-02 `ResourceDictionary`
//! lookup (own entries, merged last-merged-first, active theme dictionary under the caller's
//! theme and high-contrast flag).

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, type_by_name};
use uno_meta::tables::PROP_CONTROL_DEFAULTSTYLEKEY;
use uno_props::{DependencyObject, Theme, Value};

use crate::resource_dictionary::{ResourceDictionary, ResourceKey};

struct Registry {
    framework: Option<Strong<DependencyObject>>,
    libraries: Vec<(Rc<str>, Strong<DependencyObject>)>,
}

thread_local! {
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static REGISTRY: ManuallyDrop<RefCell<Registry>> = const {
        ManuallyDrop::new(RefCell::new(Registry {
            framework: None,
            libraries: Vec::new(),
        }))
    };
}

/// The framework generic dictionary (`Microsoft.UI.Xaml;component/themes/generic.xaml`): created
/// on first access. Code-built default styles for framework controls are inserted here keyed by
/// their `DefaultStyleKey` type.
pub fn framework_generic() -> Strong<DependencyObject> {
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        if let Some(dictionary) = &registry.framework {
            return dictionary.clone();
        }
        let dictionary = ResourceDictionary::create();
        registry.framework = Some(dictionary.clone());
        dictionary
    })
}

/// Registers a library's generic dictionary (`RegisterDefaultStyleForType` /
/// `DefaultStyles` per-assembly cache). Re-registering the same `library_key` replaces the
/// previous dictionary. Returns `false` when `dictionary` is not a `ResourceDictionary`.
pub fn register_library_generic(
    library_key: &str,
    dictionary: &Strong<DependencyObject>,
) -> bool {
    if !ResourceDictionary::is_resource_dictionary(dictionary) {
        return false;
    }
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        if let Some((_, existing)) = registry
            .libraries
            .iter_mut()
            .find(|(key, _)| &**key == library_key)
        {
            *existing = dictionary.clone();
        } else {
            registry.libraries.push((Rc::from(library_key), dictionary.clone()));
        }
    });
    true
}

/// The key a control's built-in style is looked up under (`Control.DefaultStyleKey`, WinUI
/// `CControl::GetBuiltInStyle`). Defaults to the element's own type; a string key resolves to
/// the type of that name when the type exists, else stays a string key (WinUI's few
/// string-keyed default styles such as `Pivot`).
pub fn default_style_key(element: &DependencyObject) -> ResourceKey {
    match element.get_value(PropertyIndex(PROP_CONTROL_DEFAULTSTYLEKEY)) {
        Value::Str(name) => match type_by_name(&name) {
            Some(type_index) => ResourceKey::type_key(type_index),
            None => ResourceKey::string(&name),
        },
        _ => ResourceKey::type_key(element.type_index()),
    }
}

/// Resolves `key` through the framework dictionary first, then each registered library
/// dictionary, under `theme` and `high_contrast`.
pub fn get_built_in_style_for_key(
    key: &ResourceKey,
    theme: Theme,
    high_contrast: bool,
) -> Option<Value> {
    // Clone the dictionaries out before any lookup: a lazy entry's factory may re-enter the
    // registry, and the borrow must not be held across it.
    let (framework, libraries) = REGISTRY.with(|registry| {
        let registry = registry.borrow();
        (
            registry.framework.clone(),
            registry
                .libraries
                .iter()
                .map(|(_, dictionary)| dictionary.clone())
                .collect::<Vec<_>>(),
        )
    });
    if let Some(framework) = framework
        && let Some(value) = ResourceDictionary::lookup(&framework, key, theme, high_contrast)
    {
        return Some(value);
    }
    for library in libraries {
        if let Some(value) = ResourceDictionary::lookup(&library, key, theme, high_contrast) {
            return Some(value);
        }
    }
    None
}

/// `GetBuiltInStyle`: the built-in style registered for `type_index` (a `DefaultStyleKey`),
/// resolved under the element's `theme` and `high_contrast` flag.
pub fn get_built_in_style(
    type_index: TypeIndex,
    theme: Theme,
    high_contrast: bool,
) -> Option<Value> {
    get_built_in_style_for_key(&ResourceKey::type_key(type_index), theme, high_contrast)
}
