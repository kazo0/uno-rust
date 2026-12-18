//! `ThemeResource` and `StaticResource` lookup (RES-02): a live `ThemeResource` reference is a
//! [`PropertyExpression`] in the per-object expression map (F-1) that re-resolves on a theme
//! change; a `StaticResource` is a one-shot lookup with no stored reference.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/theming/ThemeResource.cpp
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/Theming.cpp
//!     (`SetThemeResourceBinding`, `UpdateAllThemeReferences`, `UpdateThemeReference`)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/ResourceDictionary.cs
//! Implements: Microsoft.UI.Xaml.ThemeResource
//! Implements: Microsoft.UI.Xaml.StaticResource
//!
//! WinUI stores the resolved value in the property store and the reference in the object's
//! theme-resource map; a local write detaches the reference (`ClearThemeResource`,
//! `PropertySystem.cpp:1893-1894`). This module mirrors that: [`set_theme_resource`] resolves
//! the key under the object's effective theme (or the application base theme when the object
//! has not been theme-walked yet, WinUI's `RequestedThemeForSubTree`), applies the value at the
//! property's base source (`Local`/`Style`/`BuiltInStyle`) and stores a [`ThemeResourceRef`]
//! expression. On a theme walk the expression re-resolves and re-applies at the same source.
//! A key that does not resolve records `ThemeResourceUnresolved` in strict mode (D-06); the
//! permissive default leaves the property untouched (WinUI-faithful default, D-06).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{TYPE_DEPENDENCYOBJECT, TYPE_THEMERESOURCE};
use uno_props::diagnostics::{self, DiagnosticKind};
use uno_props::expression::PropertyExpression;
use uno_props::theming;
use uno_props::{BaseSource, ClassVTable, DependencyObject, Theme, Value};

use crate::framework_theming;
use crate::resource_dictionary::ResourceKey;
use crate::resource_resolver;
use crate::scoped_resources::ResourceScope;

/// Class data of a `{ThemeResource Key}` markup value (a code-built `ThemeResource` object
/// used as a `Setter.Value`, plan 04-08).
struct ThemeResourceKeyData {
    key: ResourceKey,
}

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

pub(crate) static THEME_RESOURCE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_THEMERESOURCE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_theme_resource),
    ..ClassVTable::EMPTY
};

fn create_theme_resource(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &THEME_RESOURCE_VTABLE)
}

/// Builds a code-built `{ThemeResource Key}` markup value: a `ThemeResource` dependency object
/// carrying `key`. A `Setter.Value` holding this object resolves through the live
/// [`set_theme_resource`] machinery at the setter's base source (plan 04-08).
pub fn theme_resource_value(key: impl Into<ResourceKey>) -> Value {
    let object = create_theme_resource(TypeIndex(TYPE_THEMERESOURCE));
    object.set_class_data(ThemeResourceKeyData { key: key.into() });
    Value::Object(object)
}

/// The key of a `{ThemeResource Key}` markup value built by [`theme_resource_value`], or
/// `None` for any other value.
pub fn theme_resource_key(value: &Value) -> Option<ResourceKey> {
    let Value::Object(object) = value else {
        return None;
    };
    object.class_data::<ThemeResourceKeyData, _>(|data| data.key.clone())
}

/// The `ThemeResource` reference expression stored in the F-1 expression map.
pub struct ThemeResourceRef {
    target: Weak<DependencyObject>,
    property: PropertyIndex,
    key: ResourceKey,
    base_source: BaseSource,
    /// The template definition scope the key resolves against (a template member's captured
    /// `ResourceScope`, 04-02); `None` for ambient lookup.
    scope: Option<ResourceScope>,
    own_write: Cell<bool>,
}

impl ThemeResourceRef {
    /// The key this reference resolves.
    pub fn key(&self) -> &ResourceKey {
        &self.key
    }

    /// The property this reference writes.
    pub fn property(&self) -> PropertyIndex {
        self.property
    }

    /// The base source the resolved value is applied at.
    pub fn base_source(&self) -> BaseSource {
        self.base_source
    }

    fn resolve(&self, target: &DependencyObject, theme: Theme) -> Option<Value> {
        let high_contrast = framework_theming::high_contrast();
        resource_resolver::lookup_with_scope(
            target,
            self.scope.as_ref(),
            &self.key,
            theme,
            high_contrast,
        )
    }

    fn apply(&self, target: &DependencyObject, theme: Theme) {
        match self.resolve(target, theme) {
            Some(value) => {
                self.own_write.set(true);
                let result = target.set_value_with_source(self.property, value, self.base_source);
                self.own_write.set(false);
                let _ = result;
            }
            None => record_unresolved(target, Some(self.property), &self.key, theme),
        }
    }
}

impl PropertyExpression for ThemeResourceRef {
    fn on_theme_changed(&self, theme: Theme) {
        let Some(target) = self.target.upgrade() else {
            return;
        };
        self.apply(&target, theme);
    }

    fn is_own_write(&self) -> bool {
        self.own_write.get()
    }
}

fn key_name(key: &ResourceKey) -> String {
    match key {
        ResourceKey::String(name) => name.to_string(),
        ResourceKey::Type(type_index) => format!("Type({})", type_index.0),
    }
}

fn record_unresolved(
    target: &DependencyObject,
    property: Option<PropertyIndex>,
    key: &ResourceKey,
    theme: Theme,
) {
    diagnostics::record(
        DiagnosticKind::ThemeResourceUnresolved,
        target,
        property,
        &key_name(key),
        &format!("no resource found for key under {theme:?} theme"),
    );
}

/// The theme a lookup on `object` uses: its effective theme, or the application base theme
/// when it has not been theme-walked yet (WinUI's `RequestedThemeForSubTree`).
fn resolution_theme(object: &DependencyObject) -> Theme {
    match uno_props::theming::effective_theme(object) {
        Theme::None => framework_theming::effective_base_theme(),
        theme => theme,
    }
}

/// Applies `key` to `property` as a live `ThemeResource` reference (`SetThemeResourceBinding`):
/// resolves under the object's effective theme, writes the resolved value at `base_source`
/// (Local/Style/BuiltInStyle), and stores a [`ThemeResourceRef`] that re-resolves on every
/// theme change. Returns whether the key resolved now.
///
/// The property store holds the resolved value, never the reference (RESEARCH anti-pattern).
/// A local `set_value`/`clear_value` on `property` detaches the reference (F-1).
pub fn set_theme_resource(
    object: &DependencyObject,
    property: PropertyIndex,
    key: impl Into<ResourceKey>,
    base_source: BaseSource,
) -> bool {
    set_theme_resource_with_scope(object, property, key, base_source, None)
}

/// [`set_theme_resource`] with a template definition scope: the key resolves through
/// `lookup_with_scope` (the element's own and ancestor dictionaries up to the templated
/// parent, then `scope`, then the application), and the stored reference re-resolves with the
/// same scope on every theme change.
pub fn set_theme_resource_with_scope(
    object: &DependencyObject,
    property: PropertyIndex,
    key: impl Into<ResourceKey>,
    base_source: BaseSource,
    scope: Option<&ResourceScope>,
) -> bool {
    if matches!(base_source, BaseSource::Default | BaseSource::Inherited) {
        return false;
    }
    let key = key.into();
    let theme = resolution_theme(object);
    let high_contrast = framework_theming::high_contrast();
    let resolved = resource_resolver::lookup_with_scope(object, scope, &key, theme, high_contrast);
    match &resolved {
        Some(value) => {
            let _ = object.set_value_with_source(property, value.clone(), base_source);
        }
        None => record_unresolved(object, Some(property), &key, theme),
    }
    let reference = ThemeResourceRef {
        target: Weak::from_ref(object),
        property,
        key,
        base_source,
        scope: scope.cloned(),
        own_write: Cell::new(false),
    };
    object.set_expression(property, Rc::new(reference));
    resolved.is_some()
}

/// One active animated theme-resource binding: a VisualState setter whose value is a
/// `{ThemeResource}` markup object, applied at animation precedence. The listener re-applies
/// the resolved value at animation precedence whenever the target's effective theme changes,
/// so the setter re-resolves while its state is active (WinUI `ThemeResource_In_Visual_States`).
struct AnimatedBinding {
    token: u64,
    /// Token returned by `theming::register_theme_changed_listener`; the one clear unregisters.
    listener_token: u64,
    target: Weak<DependencyObject>,
    property: PropertyIndex,
    key: ResourceKey,
    scope: Option<ResourceScope>,
}

thread_local! {
    static ANIMATED_BINDINGS: RefCell<Vec<AnimatedBinding>> = const { RefCell::new(Vec::new()) };
}

fn prune_animated_bindings() {
    ANIMATED_BINDINGS.with(|bindings| {
        bindings.borrow_mut().retain(|binding| binding.target.upgrade().is_some());
    });
}

fn animated_theme_changed(
    ctx: *mut c_void,
    sender: &DependencyObject,
    _old_theme: Theme,
    new_theme: Theme,
) {
    let token = ctx as usize as u64;
    let entry = ANIMATED_BINDINGS.with(|bindings| {
        bindings.borrow().iter().find_map(|binding| {
            (binding.token == token).then(|| {
                (binding.property, binding.key.clone(), binding.scope.clone())
            })
        })
    });
    let Some((property, key, scope)) = entry else {
        return;
    };
    let high_contrast = framework_theming::high_contrast();
    match resource_resolver::lookup_with_scope(sender, scope.as_ref(), &key, new_theme, high_contrast)
    {
        Some(value) => {
            let _ = sender.set_animated_value(property, value);
        }
        None => record_unresolved(sender, Some(property), &key, new_theme),
    }
}

/// Applies `key` to `property` at animation precedence and keeps it live: the resolved value is
/// written with `set_animated_value` and re-resolved on every theme change of `object` until
/// [`clear_theme_resource_animated`] removes it (a VisualState setter, 04-14). `scope` is the
/// template's definition scope when the setter belongs to a template.
pub fn set_theme_resource_animated(
    object: &DependencyObject,
    property: PropertyIndex,
    key: impl Into<ResourceKey>,
    scope: Option<&ResourceScope>,
) -> bool {
    clear_theme_resource_animated(object, property);
    prune_animated_bindings();
    let key = key.into();
    let theme = resolution_theme(object);
    let high_contrast = framework_theming::high_contrast();
    let resolved = resource_resolver::lookup_with_scope(object, scope, &key, theme, high_contrast);
    match &resolved {
        Some(value) => {
            let _ = object.set_animated_value(property, value.clone());
        }
        None => record_unresolved(object, Some(property), &key, theme),
    }
    // The listener context is a registry token so the callback finds its binding without
    // holding a pointer to it (the same token-in-ctx pattern the VSM completion links use).
    let token = next_animated_token();
    let listener_token = theming::register_theme_changed_listener(
        object,
        animated_theme_changed,
        std::ptr::without_provenance_mut(token as usize),
    );
    ANIMATED_BINDINGS.with(|bindings| {
        bindings.borrow_mut().push(AnimatedBinding {
            token,
            listener_token,
            target: Weak::from_ref(object),
            property,
            key,
            scope: scope.cloned(),
        });
    });
    resolved.is_some()
}

thread_local! {
    static NEXT_ANIMATED_TOKEN: Cell<u64> = const { Cell::new(1) };
}

fn next_animated_token() -> u64 {
    NEXT_ANIMATED_TOKEN.with(|next| {
        let token = next.get();
        next.set(token + 1);
        token
    })
}

/// Removes the animated theme-resource binding on `object.property`, if any.
pub fn clear_theme_resource_animated(object: &DependencyObject, property: PropertyIndex) -> bool {
    let removed = ANIMATED_BINDINGS.with(|bindings| {
        let mut bindings = bindings.borrow_mut();
        let index = bindings.iter().position(|binding| {
            binding.property == property
                && binding
                    .target
                    .upgrade()
                    .is_some_and(|target| std::ptr::from_ref(&*target) == std::ptr::from_ref(object))
        })?;
        Some(bindings.remove(index))
    });
    let Some(binding) = removed else {
        return false;
    };
    theming::unregister_theme_changed_listener(object, binding.listener_token);
    true
}

/// Removes the expression attached to `property` (`ClearThemeResource`). Returns whether one
/// was detached.
pub fn clear_theme_resource(object: &DependencyObject, property: PropertyIndex) -> bool {
    object.detach_expression(property)
}

/// One-shot `StaticResource` lookup (`FindResource`): resolves `key` under the object's
/// effective theme and returns the value with no stored reference, so later theme changes
/// never touch a value assigned from it.
pub fn static_resource(object: &DependencyObject, key: impl Into<ResourceKey>) -> Option<Value> {
    let key = key.into();
    let theme = resolution_theme(object);
    let high_contrast = framework_theming::high_contrast();
    let resolved = resource_resolver::lookup(object, &key, theme, high_contrast);
    if resolved.is_none() {
        record_unresolved(object, None, &key, theme);
    }
    resolved
}
