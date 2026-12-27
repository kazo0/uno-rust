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
//!
//! A string resource on a property of another type goes through the property's type converter, as
//! in WinUI, where `SetThemeResourceBinding` (Theming.cpp:389-393) hands the value to `SetValue`
//! and `ValueBuffer::RepackageValue` (ValueBuffer.cpp:97-120, `RepackageValue_String` 1110-1175)
//! converts it. The converters are above this crate, so [`install_string_converter`] brings them
//! in. WinUI fails the call when the string does not convert; here that is a diagnostic, and the
//! property keeps its next base value.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropRef, PropertyIndex, TypeIndex, property_info};
use uno_meta::tables::{TYPE_DEPENDENCYOBJECT, TYPE_THEMERESOURCE, VALUE_KIND_OBJECT, VALUE_KIND_STRING};
use uno_props::diagnostics::{self, DiagnosticKind};
use uno_props::expression::PropertyExpression;
use uno_props::theming;
use uno_props::{BaseSource, ClassVTable, DependencyObject, PropertyError, Theme, Value};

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
    /// The reference of another base level on the same property (a built-in style's
    /// `{ThemeResource}` setter under an implicit style's, `CModifiedValue` keeps each base level
    /// apart): the expression map holds one expression per property, so the levels chain, and a
    /// theme walk re-resolves every level, not only the last one applied.
    shadowed: RefCell<Option<Rc<dyn PropertyExpression>>>,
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

    fn resolve(&self, target: &DependencyObject, theme: Theme, refresh: bool) -> Option<Value> {
        let high_contrast = framework_theming::high_contrast();
        // Template construction uses the declaration scope. Once loaded, live
        // ThemeResource refreshes use the visual tree, including ancestors of
        // the templated parent (Given_ThemeResource.When_Theme_Changed).
        let lookup = if refresh || matches!(self.base_source, BaseSource::Style | BaseSource::BuiltInStyle) {
            resource_resolver::lookup_visual_state_setter
        } else {
            resource_resolver::lookup_with_scope
        };
        lookup(target, self.scope.as_ref(), &self.key, theme, high_contrast)
    }

    /// Re-resolves the reference during a theme walk (`UpdateThemeReference` ->
    /// `SetThemeResourceBinding`, Theming.cpp:264-399). A key the new theme does not define
    /// (`CThemeResource::RefreshValue` finds nothing, ThemeResource.cpp:96-118, and reports the
    /// lookup failure) must not leave the previous theme's value in place: the value written at
    /// the reference's base source is cleared, so the property falls back to its next base level
    /// or default, and the reference stays attached to resolve again on a later theme.
    ///
    /// With `only_changes` a value that is the base value already is not written again: a local
    /// write is newer than the animated value and would displace it.
    fn apply(&self, target: &DependencyObject, theme: Theme, only_changes: bool) {
        let resolved = self.resolve(target, theme, true);
        if resolved.is_none() {
            record_unresolved(target, Some(self.property), &self.key, theme);
        }
        let clear = || target.clear_value_with_source(self.property, self.base_source);
        self.own_write.set(true);
        match resolved {
            Some(value) => write(
                target,
                self.property,
                &self.key,
                value,
                |value| {
                    if only_changes
                        && target.base_value_source(self.property) == self.base_source
                        && target.get_animation_base_value(self.property) == value
                    {
                        return Ok(());
                    }
                    target.set_value_with_source(self.property, value, self.base_source)
                },
                clear,
            ),
            None => {
                let _ = clear();
            }
        }
        self.own_write.set(false);
    }
}

impl PropertyExpression for ThemeResourceRef {
    /// The value of the current visual state stays when the resource is still the same: no theme
    /// walk follows that applies the state again.
    fn on_enter(&self) {
        if let Some(target) = self.target.upgrade()
            && uno_props::namescope::templated_parent(&target).is_some()
        {
            let theme = resolution_theme(&target);
            let shadowed = self.shadowed.borrow().clone();
            self.apply(&target, theme, true);
            if let Some(shadowed) = shadowed {
                shadowed.on_theme_changed(theme);
            }
        }
    }

    fn on_theme_changed(&self, theme: Theme) {
        let shadowed = self.shadowed.borrow().clone();
        if let Some(target) = self.target.upgrade() {
            self.apply(&target, theme, false);
        }
        if let Some(shadowed) = shadowed {
            shadowed.on_theme_changed(theme);
        }
    }

    fn is_own_write(&self) -> bool {
        self.own_write.get()
            || self
                .shadowed
                .borrow()
                .as_ref()
                .is_some_and(|shadowed| shadowed.is_own_write())
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
}

fn as_theme_resource_ref(expression: &Rc<dyn PropertyExpression>) -> Option<&ThemeResourceRef> {
    expression.as_any()?.downcast_ref::<ThemeResourceRef>()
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
    record(target, property, key, &format!("no resource found for key under {theme:?} theme"));
}

fn record(target: &DependencyObject, property: Option<PropertyIndex>, key: &ResourceKey, reason: &str) {
    diagnostics::record(DiagnosticKind::ThemeResourceUnresolved, target, property, &key_name(key), reason);
}

/// Converts the text of a string resource to the value a property takes, or says why it cannot.
pub type StringConverterFn = fn(PropertyIndex, &str) -> Result<Value, String>;

thread_local! {
    static STRING_CONVERTER: Cell<Option<StringConverterFn>> = const { Cell::new(None) };
}

/// Installs the conversion that `{StaticResource}` uses, for the strings behind `{ThemeResource}`.
/// The XAML loader, the compiled Fluent theme and the generated `register_all` call it.
pub fn install_string_converter(converter: StringConverterFn) {
    STRING_CONVERTER.set(Some(converter));
}

/// Writes the resource `key` to `property` with `set`. A string is converted first, unless the
/// property takes strings. A value the property refuses is recorded and `clear` runs instead.
fn write(
    target: &DependencyObject,
    property: PropertyIndex,
    key: &ResourceKey,
    value: Value,
    set: impl FnOnce(Value) -> Result<(), PropertyError>,
    clear: impl FnOnce() -> Result<(), PropertyError>,
) {
    let takes_strings = |info: PropRef| {
        info.value_kind() == VALUE_KIND_STRING || info.value_kind() == VALUE_KIND_OBJECT && info.value_type() == 0
    };
    let converted = match (&value, STRING_CONVERTER.get()) {
        (Value::Str(text), Some(convert)) if !property_info(property).is_none_or(takes_strings) => convert(property, text),
        _ => Ok(value),
    };
    if let Err(reason) = converted.and_then(|value| set(value).map_err(|error| error.to_string())) {
        record(target, Some(property), key, &reason);
        let _ = clear();
    }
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
/// the element's own and ancestor dictionaries (up to the templated parent for ordinary
/// markup, through it for style setters), then `scope`, then the application. The stored
/// reference checks the full visual tree before that scope on load and theme changes.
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
    let theme = resolution_theme(object);
    let reference = ThemeResourceRef {
        target: Weak::from_ref(object),
        property,
        key: key.into(),
        base_source,
        scope: scope.cloned(),
        own_write: Cell::new(false),
        shadowed: RefCell::new(None),
    };
    let resolved = reference.resolve(object, theme, false);
    let found = resolved.is_some();
    match resolved {
        Some(value) => write(
            object,
            property,
            &reference.key,
            value,
            |value| object.set_value_with_source(property, value, base_source),
            || object.clear_value_with_source(property, base_source),
        ),
        None => record_unresolved(object, Some(property), &reference.key, theme),
    }
    // Another base level's reference on the property stays live under this one; a reference of
    // the same level is replaced, together with what it shadowed of other levels.
    let shadowed = object.expression(property).and_then(|previous| {
        let previous_ref = as_theme_resource_ref(&previous)?;
        if previous_ref.base_source == base_source {
            previous_ref.shadowed.borrow().clone()
        } else {
            Some(previous)
        }
    });
    reference.shadowed.replace(shadowed);
    object.set_expression(property, Rc::new(reference));
    found
}

/// Removes the `ThemeResource` reference of one base level from `property`
/// (`ClearThemeResource` for a style being unapplied), keeping the other levels' references.
/// Returns whether one was removed.
pub fn clear_theme_resource_at(
    object: &DependencyObject,
    property: PropertyIndex,
    base_source: BaseSource,
) -> bool {
    let Some(top) = object.expression(property) else {
        return false;
    };
    let Some(top_ref) = as_theme_resource_ref(&top) else {
        return false;
    };
    if top_ref.base_source == base_source {
        let shadowed = top_ref.shadowed.borrow_mut().take();
        object.take_expression(property);
        if let Some(shadowed) = shadowed {
            object.set_expression(property, shadowed);
        }
        return true;
    }
    // Unlink the level further down the chain.
    let mut link = top.clone();
    loop {
        let Some(link_ref) = as_theme_resource_ref(&link) else {
            return false;
        };
        let next = link_ref.shadowed.borrow().clone();
        let Some(next) = next else {
            return false;
        };
        let Some(next_ref) = as_theme_resource_ref(&next) else {
            return false;
        };
        if next_ref.base_source == base_source {
            let rest = next_ref.shadowed.borrow_mut().take();
            *link_ref.shadowed.borrow_mut() = rest;
            return true;
        }
        link = next;
    }
}

/// One active animated theme-resource binding: a VisualState setter whose value is a
/// `{ThemeResource}` markup object, applied at animation precedence. The listener re-applies
/// the resolved value at animation precedence whenever the target's effective theme changes,
/// so the setter re-resolves while its state is active (WinUI `ThemeResource_In_Visual_States`).
/// It resolves in the theme of `owner`, see [`set_theme_resource_animated`].
struct AnimatedBinding {
    token: u64,
    /// Token returned by `theming::register_theme_changed_listener`; the one clear unregisters.
    listener_token: u64,
    target: Weak<DependencyObject>,
    owner: Weak<DependencyObject>,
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
                (binding.property, binding.key.clone(), binding.scope.clone(), binding.owner.clone())
            })
        })
    });
    let Some((property, key, scope, owner)) = entry else {
        return;
    };
    let theme = owner.upgrade().map_or(new_theme, |owner| resolution_theme(&owner));
    let high_contrast = framework_theming::high_contrast();
    match resource_resolver::lookup_visual_state_setter(sender, scope.as_ref(), &key, theme, high_contrast)
    {
        Some(value) => write(
            sender,
            property,
            &key,
            value,
            |value| sender.set_animated_value(property, value),
            || sender.clear_animated_value(property),
        ),
        // A key the new theme does not define clears the stale animated value, like a base
        // reference (`ThemeResourceRef::apply`); the binding stays for a later theme.
        None => {
            record_unresolved(sender, Some(property), &key, theme);
            let _ = sender.clear_animated_value(property);
        }
    }
}

/// Applies `key` to `property` at animation precedence and keeps it live: the resolved value is
/// written with `set_animated_value` and re-resolved on every theme change of `object` until
/// [`clear_theme_resource_animated`] removes it (a VisualState setter, 04-14). `scope` is the
/// template's definition scope when the setter belongs to a template.
///
/// The theme is that of `owner`, the element holding the visual state groups, and not of
/// `object`: WinUI's setter holds the `ThemeResource` itself and is themed with the groups
/// (`CSetter::NotifyThemeChangedCore`, Setter.cpp:202-209, `ResolveSetterAnimationTargets`,
/// VisualStateSetterHelper.cpp:57-60). A state that also sets `RequestedTheme` on the target
/// (the Focused state of `ComboBoxTextBoxStyle`) keeps its Foreground in the control's theme.
pub fn set_theme_resource_animated(
    object: &DependencyObject,
    owner: &DependencyObject,
    property: PropertyIndex,
    key: impl Into<ResourceKey>,
    scope: Option<&ResourceScope>,
) -> bool {
    clear_theme_resource_animated(object, property);
    prune_animated_bindings();
    let key = key.into();
    let theme = resolution_theme(owner);
    let high_contrast = framework_theming::high_contrast();
    let resolved = resource_resolver::lookup_visual_state_setter(object, scope, &key, theme, high_contrast);
    let found = resolved.is_some();
    match resolved {
        Some(value) => write(
            object,
            property,
            &key,
            value,
            |value| object.set_animated_value(property, value),
            || object.clear_animated_value(property),
        ),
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
            owner: Weak::from_ref(owner),
            property,
            key,
            scope: scope.cloned(),
        });
    });
    found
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
