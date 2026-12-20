//! `Microsoft.UI.Xaml.Style` (RES-03): TargetType, BasedOn flattening, sealing, and explicit /
//! implicit application at `BaseSource::Style`.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/style/Style.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Style.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp (OnStyleChanged/ApplyStyle)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Style/Style.cs
//! Implements: Microsoft.UI.Xaml.Style
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Style.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Explicit_Style.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Implicit_Style.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResource.cs
//!
//! A style applies every flattened setter through `set_value_with_source(prop, value,
//! BaseSource::Style)`: the property system already ranks `Local > Style > BuiltInStyle >
//! Default`. A `BasedOn` chain is walked with an explicit stack and a visited set before any
//! write (a cycle is [`StyleError::BasedOnCycle`], never a loop — Pitfall 4, T-04-22). The
//! first apply seals the style and its whole chain; adding a setter, updating a setter or
//! setting `BasedOn` on a sealed style is refused with [`StyleError::Sealed`] (Uno
//! `Given_Style`). `TargetType` is checked on apply (and before commit by the
//! `FrameworkElement.Style` validation hook): a mismatch is [`StyleError::TargetTypeMismatch`]
//! / `PropertyError::TypeMismatch` (T-04-23).
//!
//! Setter values that are `{ThemeResource Key}` markup objects route through the 04-05
//! `set_theme_resource(.., BaseSource::Style)` machinery; `Binding`-valued setters are returned
//! to the caller as bindings to attach (`04-07`); `TemplateBinding`-valued setters are returned
//! the same way and `uno-element` attaches them to the template member's templated parent
//! (plan 04-10).
//!
//! Per-element application records live in the `DependencyObject` style-state slot so
//! `unapply` clears exactly the properties a style wrote at its own base source, and an
//! implicit style is unapplied when the element leaves the live tree.

use std::collections::HashSet;
use std::fmt;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_STYLE, PROP_STYLE_BASEDON, PROP_STYLE_ISSEALED, PROP_STYLE_SETTERS,
    PROP_STYLE_TARGETTYPE, TYPE_BINDING, TYPE_DEPENDENCYOBJECT, TYPE_STYLE, TYPE_TEMPLATEBINDING,
};
use uno_props::{BaseSource, ClassVTable, DependencyObject, PropertyError, Theme, Value};

use crate::framework_theming;
use crate::setter::Setter;
use crate::setter_base_collection::SetterBaseCollection;
use crate::theme_resource::{clear_theme_resource_at, set_theme_resource_with_scope, theme_resource_key};

/// Why a style operation failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleError {
    /// The style, its setters collection or a setter is sealed (Uno `Given_Style`).
    Sealed,
    /// A `BasedOn` chain loops (Pitfall 4, T-04-22).
    BasedOnCycle,
    /// `TargetType` is not assignable from the element's type (T-04-23).
    TargetTypeMismatch { target: TypeIndex, element: TypeIndex },
    /// A setter in the style has no `Property` (Uno `EnumerateSetters`).
    SetterWithoutProperty,
    /// The object is not a `Style`.
    NotAStyle,
    /// The object is not a `Setter`.
    NotASetter,
    /// The collection index is past the end.
    IndexOutOfRange,
    /// A property write was refused by the property system.
    Property(PropertyError),
    /// The base source cannot be applied by a style.
    InvalidSource,
}

impl fmt::Display for StyleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StyleError::Sealed => f.write_str("the style or setter is sealed and cannot be modified"),
            StyleError::BasedOnCycle => f.write_str("a Style BasedOn chain contains a cycle"),
            StyleError::TargetTypeMismatch { target, element } => write!(
                f,
                "Style TargetType {} cannot be applied to element type {}",
                target.0, element.0
            ),
            StyleError::SetterWithoutProperty => {
                f.write_str("Property must be set on Setter used in Style")
            }
            StyleError::NotAStyle => f.write_str("the object is not a Style"),
            StyleError::NotASetter => f.write_str("the object is not a Setter"),
            StyleError::IndexOutOfRange => f.write_str("SetterBaseCollection index is out of range"),
            StyleError::Property(error) => write!(f, "style setter refused: {error}"),
            StyleError::InvalidSource => {
                f.write_str("a style applies only at Style or BuiltInStyle precedence")
            }
        }
    }
}

impl std::error::Error for StyleError {}

impl From<PropertyError> for StyleError {
    fn from(error: PropertyError) -> Self {
        StyleError::Property(error)
    }
}

#[derive(Default)]
struct StyleData {
    // A dictionary owns its styles. Capturing it strongly would form a cycle.
    definition: Option<Weak<DependencyObject>>,
    target_type: Option<TypeIndex>,
    sealed: bool,
}

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

pub(crate) static STYLE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_STYLE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_style),
    ..ClassVTable::EMPTY
};

fn create_style(type_index: TypeIndex) -> Strong<DependencyObject> {
    let style = DependencyObject::with_type(type_index, &STYLE_VTABLE);
    style.set_class_data(StyleData::default());
    let setters = SetterBaseCollection::create();
    // `Style.Setters` is read-only in the API model: fill it through the internal setter (F-6)
    // so `get_value(PROP_STYLE_SETTERS)` returns the collection.
    let _ = style.set_value_internal(
        PropertyIndex(PROP_STYLE_SETTERS),
        Value::Object(setters),
    );
    style
}

/// One setter a style wrote on an element, and how it was applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppliedKind {
    /// Written with `set_value_with_source` at the style's base source.
    Value,
    /// A `{ThemeResource Key}` setter attached through `set_theme_resource`.
    ThemeResource,
    /// A `{Binding}` setter returned to the caller to attach as a binding expression.
    Binding,
    /// A `{TemplateBinding}` setter returned to the caller to attach (plan 04-10).
    TemplateBinding,
}

struct AppliedSetter {
    property: PropertyIndex,
    kind: AppliedKind,
}

struct AppliedStyle {
    style: Weak<DependencyObject>,
    setters: Vec<AppliedSetter>,
}

/// The style applications recorded on one element (explicit, implicit, built-in).
#[derive(Default)]
struct ElementStyleState {
    explicit: Option<AppliedStyle>,
    implicit: Option<AppliedStyle>,
    built_in: Option<AppliedStyle>,
    built_in_applied: bool,
    /// Whether this element or one of its ancestors carries a `Resources` dictionary. Lets the
    /// enter hook skip the ancestor walk on a deep chain with no resources (O(n) instead of
    /// O(n^2) on a 10,000-deep tree).
    ancestry_has_resources: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StyleSlot {
    Explicit,
    Implicit,
    BuiltIn,
}

/// The result of applying a style: bindings the caller attaches through `uno-binding`'s
/// `set_binding` (`Binding`-valued setters, 04-07).
#[derive(Default)]
pub struct StyleApplication {
    /// `(property, binding object)` pairs to attach to the element.
    pub bindings: Vec<(PropertyIndex, Strong<DependencyObject>)>,
    /// `(property, TemplateBinding object)` pairs to attach to the element (plan 04-10).
    pub template_bindings: Vec<(PropertyIndex, Strong<DependencyObject>)>,
}

fn with_data<R>(style: &DependencyObject, f: impl FnOnce(&StyleData) -> R) -> Option<R> {
    style.class_data::<StyleData, R>(f)
}

fn with_data_mut<R>(style: &DependencyObject, f: impl FnOnce(&mut StyleData) -> R) -> Option<R> {
    style.class_data_mut::<StyleData, R>(f)
}

fn resolution_theme(element: &DependencyObject) -> Theme {
    match uno_props::theming::effective_theme(element) {
        Theme::None => framework_theming::effective_base_theme(),
        theme => theme,
    }
}

/// Walks the `BasedOn` chain from `style` up to the root, detecting cycles with an explicit
/// stack and a visited set (never recursion — Pitfall 4, T-04-22).
fn chain(style: &DependencyObject) -> Result<Vec<Strong<DependencyObject>>, StyleError> {
    if !Style::is_style(style) {
        return Err(StyleError::NotAStyle);
    }
    let mut nodes = Vec::new();
    let mut visited: HashSet<usize> = HashSet::new();
    let mut current = Some(
        Weak::from_ref(style)
            .upgrade()
            .ok_or(StyleError::NotAStyle)?,
    );
    while let Some(node) = current {
        let key = std::ptr::from_ref(&*node) as usize;
        if !visited.insert(key) {
            return Err(StyleError::BasedOnCycle);
        }
        let based = Style::based_on(&node);
        nodes.push(node);
        current = match based {
            Some(based) => {
                if !Style::is_style(&based) {
                    return Err(StyleError::NotAStyle);
                }
                Some(based)
            }
            None => None,
        };
    }
    Ok(nodes)
}

fn seal_single(style: &DependencyObject) -> Result<(), StyleError> {
    let newly_sealed = with_data_mut(style, |data| {
        if data.sealed {
            false
        } else {
            data.sealed = true;
            true
        }
    })
    .ok_or(StyleError::NotAStyle)?;
    if newly_sealed {
        let _ = style.set_value_internal(PropertyIndex(PROP_STYLE_ISSEALED), Value::Bool(true));
        let setters = Style::setters(style);
        SetterBaseCollection::seal(&setters);
    }
    Ok(())
}

struct StyleSetter {
    property: PropertyIndex,
    value: Value,
    definition: Option<Strong<DependencyObject>>,
}

/// The flattened setter map: the `BasedOn` chain is walked base-first, later (derived) setters
/// override earlier ones for the same property (Uno `EnumerateSetters`).
fn flattened_setters(
    style: &DependencyObject,
) -> Result<Vec<StyleSetter>, StyleError> {
    let nodes = chain(style)?;
    let mut out: Vec<StyleSetter> = Vec::new();
    for node in nodes.iter().rev() {
        let setters = Style::setters(node);
        for item in SetterBaseCollection::items(&setters) {
            if !Setter::is_setter(&item) {
                continue;
            }
            let Some(property) = Setter::property(&item) else {
                return Err(StyleError::SetterWithoutProperty);
            };
            let value = Setter::value(&item);
            let definition = if theme_resource_key(&value).is_some() {
                with_data(node, |data| data.definition.as_ref().and_then(Weak::upgrade)).flatten()
            } else {
                None
            };
            let setter = StyleSetter { property, value, definition };
            if let Some(slot) = out.iter_mut().find(|candidate| candidate.property == property) {
                *slot = setter;
            } else {
                out.push(setter);
            }
        }
    }
    Ok(out)
}

fn unapply_slot(element: &DependencyObject, slot: StyleSlot) {
    let record = element
        .style_state_mut::<ElementStyleState, _>(|state| match slot {
            StyleSlot::Explicit => state.explicit.take(),
            StyleSlot::Implicit => state.implicit.take(),
            StyleSlot::BuiltIn => state.built_in.take(),
        })
        .flatten();
    let Some(record) = record else {
        return;
    };
    let source = match slot {
        StyleSlot::BuiltIn => BaseSource::BuiltInStyle,
        _ => BaseSource::Style,
    };
    for applied in record.setters {
        match applied.kind {
            AppliedKind::Value => {
                let _ = element.clear_value_with_source(applied.property, source);
            }
            AppliedKind::ThemeResource => {
                let _ = element.clear_value_with_source(applied.property, source);
                clear_theme_resource_at(element, applied.property, source);
            }
            AppliedKind::Binding | AppliedKind::TemplateBinding => {
                // A binding expression writes at Local precedence (04-07); detach it and clear
                // the value it wrote.
                element.detach_expression(applied.property);
                let _ = element.clear_value(applied.property);
            }
        }
    }
}

fn apply_at(
    style: &Strong<DependencyObject>,
    element: &Strong<DependencyObject>,
    source: BaseSource,
    slot: StyleSlot,
) -> Result<StyleApplication, StyleError> {
    if !Style::is_style(style) {
        return Err(StyleError::NotAStyle);
    }
    if let Some(target) = Style::target_type(style)
        && !is_assignable_from(target, element.type_index())
    {
        return Err(StyleError::TargetTypeMismatch {
            target,
            element: element.type_index(),
        });
    }
    // Seal before the first setter write (T-04-24), and flatten only after the cycle check.
    Style::seal(style)?;
    let setters = flattened_setters(style)?;
    unapply_slot(element, slot);
    let mut applied = Vec::new();
    let mut bindings = Vec::new();
    let mut template_bindings = Vec::new();
    for StyleSetter { property, value, definition } in setters {
        if let Some(key) = theme_resource_key(&value) {
            // Keep the target and style precedence on the live reference. A shared
            // setter can see different ancestor resources on each template instance.
            let scope = definition.map(crate::ResourceScope::from_dictionary);
            set_theme_resource_with_scope(element, property, key, source, scope.as_ref());
            applied.push(AppliedSetter {
                property,
                kind: AppliedKind::ThemeResource,
            });
            continue;
        }
        if let Value::Object(object) = &value {
            if is_assignable_from(TypeIndex(TYPE_BINDING), object.type_index()) {
                bindings.push((property, object.clone()));
                applied.push(AppliedSetter {
                    property,
                    kind: AppliedKind::Binding,
                });
                continue;
            }
            if is_assignable_from(TypeIndex(TYPE_TEMPLATEBINDING), object.type_index()) {
                template_bindings.push((property, object.clone()));
                applied.push(AppliedSetter {
                    property,
                    kind: AppliedKind::TemplateBinding,
                });
                continue;
            }
        }
        // Uno `Style.ApplyTo` swallows a failed individual setter (WinUI's IGNOREHR): a setter
        // whose property does not belong to this element is skipped, not fatal.
        if element
            .set_value_with_source(property, value, source)
            .is_ok()
        {
            applied.push(AppliedSetter {
                property,
                kind: AppliedKind::Value,
            });
        }
    }
    let record = AppliedStyle {
        style: style.downgrade(),
        setters: applied,
    };
    element.with_style_state::<ElementStyleState, _>(|state| match slot {
        StyleSlot::Explicit => state.explicit = Some(record),
        StyleSlot::Implicit => state.implicit = Some(record),
        StyleSlot::BuiltIn => state.built_in = Some(record),
    });
    Ok(StyleApplication {
        bindings,
        template_bindings,
    })
}

/// Entry points for `Microsoft.UI.Xaml.Style`; instances are `Strong<DependencyObject>`.
pub struct Style;

impl Style {
    pub(crate) fn remember_definition(style: &DependencyObject, dictionary: &Strong<DependencyObject>) {
        with_data_mut(style, |data| {
            data.definition.get_or_insert_with(|| dictionary.downgrade());
        });
    }

    /// The class vtable, for activation by name and base chaining.
    pub const fn class_vtable() -> &'static ClassVTable {
        &STYLE_VTABLE
    }

    /// `new Style()` (Uno allows a style with no `TargetType`).
    pub fn create() -> Strong<DependencyObject> {
        create_style(TypeIndex(TYPE_STYLE))
    }

    /// `new Style(typeof(T))`.
    pub fn create_for_target(target: TypeIndex) -> Strong<DependencyObject> {
        let style = Self::create();
        let _ = with_data_mut(&style, |data| data.target_type = Some(target));
        style
    }

    /// Whether `object` is a `Style`.
    pub fn is_style(object: &DependencyObject) -> bool {
        object.class_data::<StyleData, _>(|_| ()).is_some()
    }

    /// `Style.TargetType`: the type the style targets (`PROP_STYLE_TARGETTYPE` in the API
    /// model; `TypeName` is a struct the value system does not model, so the index lives in
    /// class data).
    pub fn target_type(style: &DependencyObject) -> Option<TypeIndex> {
        let _ = PROP_STYLE_TARGETTYPE;
        with_data(style, |data| data.target_type).flatten()
    }

    /// Sets `Style.TargetType`; refused once sealed.
    pub fn set_target_type(
        style: &DependencyObject,
        target: Option<TypeIndex>,
    ) -> Result<(), StyleError> {
        with_data_mut(style, |data| {
            if data.sealed {
                return Err(StyleError::Sealed);
            }
            data.target_type = target;
            Ok(())
        })
        .unwrap_or(Err(StyleError::NotAStyle))
    }

    /// `Style.BasedOn`.
    pub fn based_on(style: &DependencyObject) -> Option<Strong<DependencyObject>> {
        match style.get_value(PropertyIndex(PROP_STYLE_BASEDON)) {
            Value::Object(based) => Some(based),
            _ => None,
        }
    }

    /// Sets `Style.BasedOn`; refused once sealed (Uno `Given_Style`).
    pub fn set_based_on(
        style: &DependencyObject,
        based_on: Option<&Strong<DependencyObject>>,
    ) -> Result<(), StyleError> {
        if Self::is_sealed(style) {
            return Err(StyleError::Sealed);
        }
        if let Some(based) = based_on
            && !Self::is_style(based)
        {
            return Err(StyleError::NotAStyle);
        }
        let value = match based_on {
            Some(based) => Value::Object(based.clone()),
            None => Value::Null,
        };
        style
            .set_value(PropertyIndex(PROP_STYLE_BASEDON), value)
            .map_err(StyleError::Property)
    }

    /// `Style.Setters`: the `SetterBaseCollection` this style owns.
    pub fn setters(style: &DependencyObject) -> Strong<DependencyObject> {
        match style.get_value(PropertyIndex(PROP_STYLE_SETTERS)) {
            Value::Object(collection) => collection,
            _ => unreachable!("Style.Setters is created with the Style"),
        }
    }

    /// `Style.IsSealed`.
    pub fn is_sealed(style: &DependencyObject) -> bool {
        let _ = PROP_STYLE_ISSEALED;
        with_data(style, |data| data.sealed).unwrap_or(false)
    }

    /// `Style.Seal`: seals this style, its `Setters` collection and its whole `BasedOn` chain.
    /// Idempotent; a cycle in the chain is [`StyleError::BasedOnCycle`].
    pub fn seal(style: &DependencyObject) -> Result<(), StyleError> {
        let nodes = chain(style)?;
        for node in nodes {
            seal_single(&node)?;
        }
        Ok(())
    }

    /// Applies the style's flattened setters at `BaseSource::Style` as the element's explicit
    /// style. An explicit style replaces (is not additive with) an implicit style.
    pub fn apply(
        style: &Strong<DependencyObject>,
        element: &Strong<DependencyObject>,
    ) -> Result<StyleApplication, StyleError> {
        unapply_slot(element, StyleSlot::Implicit);
        apply_at(style, element, BaseSource::Style, StyleSlot::Explicit)
    }

    /// Unapplies the element's explicit style: clears every property it wrote at
    /// `BaseSource::Style` and detaches its ThemeResource / Binding expressions.
    pub fn unapply(element: &DependencyObject) {
        unapply_slot(element, StyleSlot::Explicit);
    }

    /// Applies an implicit (type-keyed) style at `BaseSource::Style`.
    pub fn apply_implicit(
        style: &Strong<DependencyObject>,
        element: &Strong<DependencyObject>,
    ) -> Result<StyleApplication, StyleError> {
        apply_at(style, element, BaseSource::Style, StyleSlot::Implicit)
    }

    /// Unapplies the element's implicit style (on live-tree leave, WinUI
    /// `CFrameworkElement::LeaveImpl`).
    pub fn unapply_implicit(element: &DependencyObject) {
        unapply_slot(element, StyleSlot::Implicit);
    }

    /// Applies a default (generic dictionary) style at `BaseSource::BuiltInStyle`.
    pub fn apply_built_in(
        style: &Strong<DependencyObject>,
        element: &Strong<DependencyObject>,
    ) -> Result<StyleApplication, StyleError> {
        apply_at(style, element, BaseSource::BuiltInStyle, StyleSlot::BuiltIn)
    }

    /// [`Style::apply_built_in`] or [`Style::apply`] selected by base source (`Style` /
    /// `BuiltInStyle` only).
    pub fn apply_with_source(
        style: &Strong<DependencyObject>,
        element: &Strong<DependencyObject>,
        source: BaseSource,
    ) -> Result<StyleApplication, StyleError> {
        match source {
            BaseSource::Style => Self::apply(style, element),
            BaseSource::BuiltInStyle => Self::apply_built_in(style, element),
            _ => Err(StyleError::InvalidSource),
        }
    }

    /// Whether the built-in style has been applied to the element (`m_fIsBuiltInStyleApplied`:
    /// once per object, never reset on leave).
    pub fn built_in_applied(element: &DependencyObject) -> bool {
        element
            .style_state::<ElementStyleState, _>(|state| state.built_in_applied)
            .unwrap_or(false)
    }

    /// Marks the built-in style as applied (WinUI sets the flag even when no style is found).
    pub fn mark_built_in_applied(element: &DependencyObject) {
        element.with_style_state::<ElementStyleState, _>(|state| state.built_in_applied = true);
    }

    /// `CFrameworkElement::EnterImpl` style step: when the element has no explicit style, looks
    /// up its implicit type-keyed style through `find_by_type` (04-02, with the non-Control
    /// template-root stop rule) and applies it at `BaseSource::Style`. Returns bindings for
    /// `Binding`-valued setters.
    pub fn on_enter_tree(
        element: &Strong<DependencyObject>,
    ) -> StyleApplication {
        if matches!(
            element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE)),
            Value::Object(_)
        ) {
            return StyleApplication::default();
        }
        // No implicit style can exist without a resource dictionary on this element, an
        // ancestor, or the application. Recording the ancestor flag keeps a deep chain with no
        // resources O(n) instead of walking every ancestor for every element.
        let own_resources = crate::resource_resolver::resources_dictionary(element).is_some();
        let parent_resources = element.parent().is_some_and(|parent| {
            crate::resource_resolver::resources_dictionary(&parent).is_some()
                || parent
                    .style_state::<ElementStyleState, _>(|state| state.ancestry_has_resources)
                    .unwrap_or(false)
        });
        if own_resources || parent_resources {
            element.with_style_state::<ElementStyleState, _>(|state| {
                state.ancestry_has_resources = true;
            });
        } else if crate::resource_resolver::application_resources().is_none() {
            return StyleApplication::default();
        }
        let theme = resolution_theme(element);
        let high_contrast = framework_theming::high_contrast();
        let Some(Value::Object(style)) =
            crate::resource_resolver::find_by_type(element, element.type_index(), theme, high_contrast)
        else {
            return StyleApplication::default();
        };
        if !Self::is_style(&style) {
            return StyleApplication::default();
        }
        let already_applied = element
            .style_state::<ElementStyleState, _>(|state| {
                state.implicit.as_ref().is_some_and(|applied| {
                    applied
                        .style
                        .upgrade()
                        .is_some_and(|applied_style| applied_style.ptr_eq(&style))
                })
            })
            .unwrap_or(false);
        if already_applied {
            return StyleApplication::default();
        }
        Self::apply_implicit(&style, element).unwrap_or_default()
    }

    /// `CFrameworkElement::LeaveImpl` implicit-style step: unapplies the implicit style.
    pub fn on_leave_tree(element: &DependencyObject) {
        unapply_slot(element, StyleSlot::Implicit);
    }

    /// `CFrameworkElement::SetValue` style step: unapplies the previous explicit style; a new
    /// `Style` value is applied at `BaseSource::Style` (sealing it), while a null/cleared value
    /// falls back to the implicit style when the element is live. Returns bindings for
    /// `Binding`-valued setters.
    pub fn on_style_property_changed(
        element: &Strong<DependencyObject>,
        new_value: &Value,
        live: bool,
    ) -> StyleApplication {
        Self::unapply(element);
        unapply_slot(element, StyleSlot::Implicit);
        if let Value::Object(style) = new_value
            && Self::is_style(style)
        {
            return Self::apply(style, element).unwrap_or_default();
        }
        if live {
            Self::on_enter_tree(element)
        } else {
            StyleApplication::default()
        }
    }
}
