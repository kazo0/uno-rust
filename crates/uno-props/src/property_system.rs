//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DependencyObject.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Store.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.PropertySystem.mux.cs
//! Implements: Microsoft.UI.Xaml.DependencyObject
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Propagation.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.ManualPropagation.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyPropertyDetailsCollection.cs
//!
//! The sparse property store, the value-precedence stack (OBJM-02) and the change-callout
//! pipeline (OBJM-03). Inheritance lands in plan 02-15.
//!
//! Ported mechanics (`PropertySystem.cpp`):
//! - `EvaluateBaseValue` (:1230) resolves Local > Style > BuiltInStyle > Default, and
//!   `EvaluateEffectiveValue` (:1313) applies the animation modifier on top.
//! - `GetValue` (:810) returns the effective value.
//! - `ReadLocalValue` (:1455) reports the local value, template-bound, or "unset".
//! - `ClearValue` (:298) drops the local value and re-evaluates the base.
//! - `SetAnimatedValue` (:1504), `ClearAnimatedValue` (:255) and `GetAnimationBaseValue`
//!   (:562) drive the animation modifier.
//! - `SetEffectiveValue` (:1536) / `UpdateEffectiveValue` (:1831) mutate first, capture the old
//!   effective value, and only then call out. Callout order follows `SetEffectiveValue` then
//!   `NotifyPropertyChanged` (DXaml `DependencyObject.cpp:2236`): the property's metadata
//!   changed callback, the class vtable's `on_property_changed`, then
//!   `RegisterPropertyChangedCallback` observers in registration order.
//! - A change whose old and new effective values are equal fires nothing.
//!
//! Every borrow of the store or observer list is scoped to one statement or helper that
//! returns before any callout, so a callback may set properties, register or unregister
//! observers, and drop objects without a borrow panic (ADR 0003, ARCHITECTURE Â§7.7 rule 5).

use uno_meta::dynamic_metadata::DYNAMIC_BASE;
use uno_meta::metadata_api::{
    PropRef, PropertyIndex, TypeIndex, declaring_type, is_assignable_from, property_info,
    type_info,
};
use uno_meta::tables::*;

use uno_base::{Strong, Weak};
use uno_types::{CornerRadius, Thickness};

use crate::class_vtable::ClassVTable;
use crate::dependency_object::{ANY_PROPERTY, DependencyObject, LocalValue, Observer};
use crate::dependency_property::{PropertyChange, PropertyError, with_metadata};
use crate::handler_nesting::{self, Listener, Raised};
use crate::inherited_properties;
use crate::modified_value::{BaseSource, ModifiedValue};
use crate::theming;
use crate::value::{StructValue, Value, zero_of_type};
use crate::value_buffer;

/// Class overrides for scalar properties whose **winning request** must be coerced
/// on both set and clear. Unlike a write rewrite, the request stays at its source.
/// The hook reads the old effective value and can update dependent properties before
/// its result becomes visible. Register on the owning class's `ClassVTable::overrides`.
pub struct EffectiveValueCoercion {
    pub properties: &'static [u32],
    pub coerce: crate::class_vtable::CoerceValueFn,
}

/// Whether the local value of `property` is stored as a weak pointer
/// (`CDependencyObject::IsDependencyPropertyWeakRef`, PropertySystem.cpp:124-162; Uno
/// has `FrameworkPropertyMetadataOptions.WeakStorage`, but not on these two): it points back at an object that holds the
/// owner, so a strong pointer would keep both for good. It reads as null once the object is gone.
///
/// - `Page.Frame`: the first property of WinUI's list. The other ones of the list are strong here.
/// - `OrientedVirtualizingPanel.ScrollOwner`: no dependency property in WinUI, which holds the
///   owner weakly in `ScrollData` (ScrollData.cpp:40-49, `m_wrScrollOwner`, `ctl::AsWeak`).
fn is_weak_ref(property: PropertyIndex) -> bool {
    matches!(property.0, PROP_PAGE_FRAME | PROP_ORIENTEDVIRTUALIZINGPANEL_SCROLLOWNER)
}

/// A local value as the store holds it. A style or animation value has no weak form: its setter
/// or key frame holds the object anyway.
pub(crate) enum Stored {
    Value(Value),
    Weak(Weak<DependencyObject>),
}

impl Stored {
    /// "Wrap value in weak ref if necessary (e.g. Page_Frame)" (DependencyObject.cpp:1399).
    fn wrap(property: PropertyIndex, value: Value) -> Stored {
        match value {
            Value::Object(object) if is_weak_ref(property) => Stored::Weak(object.downgrade()),
            value => Stored::Value(value),
        }
    }

    /// "Unwrap value from weak ref if necessary (e.g. Page_Frame)" (DependencyObject.cpp:1049).
    fn unwrap(&self) -> Value {
        match self {
            Stored::Value(value) => value.clone(),
            Stored::Weak(object) => object.upgrade().map_or(Value::Null, Value::Object),
        }
    }
}

/// One sparse store entry: the settable base levels, the animation modifier and the
/// template-bound bit. An entry holding none of them is removed.
#[derive(Default)]
pub(crate) struct Entry {
    pub(crate) local: Option<Stored>,
    pub(crate) style: Option<Value>,
    pub(crate) built_in_style: Option<Value>,
    pub(crate) modifier: Option<Box<ModifiedValue>>,
    /// `IsPropertyTemplateBound` (framework.cpp:2286).
    pub(crate) template_bound: bool,
    /// A coerced value effective over every other level, written by the owning class and
    /// leaving the base levels untouched (`CUIElement::m_fCoercedIsEnabled`, the only WinUI
    /// property that keeps one: `IsEnabled` reads the coerced value while `SetValue` writes the
    /// app's value).
    pub(crate) coerced: Option<Value>,
}

impl Entry {
    fn is_empty(&self) -> bool {
        self.local.is_none()
            && self.style.is_none()
            && self.built_in_style.is_none()
            && self.modifier.is_none()
            && !self.template_bound
            && self.coerced.is_none()
    }

    /// `EvaluateBaseValue` (PropertySystem.cpp:1230-1307): local, style, built-in style;
    /// `None` means the default.
    fn base(&self) -> Option<Value> {
        match &self.local {
            Some(stored) => Some(stored.unwrap()),
            None => self.style.as_ref().or(self.built_in_style.as_ref()).cloned(),
        }
    }

    /// The level [`Entry::base`] comes from.
    pub(crate) fn base_source(&self) -> Option<BaseSource> {
        if self.local.is_some() {
            Some(BaseSource::Local)
        } else if self.style.is_some() {
            Some(BaseSource::Style)
        } else {
            self.built_in_style.as_ref().map(|_| BaseSource::BuiltInStyle)
        }
    }

    /// `EvaluateEffectiveValue` (:1313-1353) with `CModifiedValue::GetEffectiveValue`: the
    /// animated value unless a local value is newer, else the base. `None` means the default.
    fn effective(&self) -> Option<Value> {
        if let Some(value) = &self.coerced {
            return Some(value.clone());
        }
        self.uncoerced()
    }

    /// The effective value without the coerced level.
    fn uncoerced(&self) -> Option<Value> {
        match &self.modifier {
            Some(modifier) if !(modifier.local_newer && self.local.is_some()) => {
                Some(modifier.animated.clone())
            }
            _ => self.base(),
        }
    }

    /// `CModifiedValue::SetBaseValue` after the base was re-evaluated: a local base is newer
    /// than the animated value, any other base is not (ModifiedValue.cpp:204-213).
    fn rebase(&mut self) {
        let local = self.local.is_some();
        if let Some(modifier) = &mut self.modifier {
            modifier.local_newer = local;
        }
    }

    /// An explicit local write or clear stops a template binding; during an animation the
    /// stop is deferred to the animation's end (framework.cpp:430-460).
    fn stop_template_binding(&mut self) {
        if self.template_bound {
            match &mut self.modifier {
                Some(modifier) => modifier.stop_template_binding = true,
                None => self.template_bound = false,
            }
        }
    }

    /// The slot of a style level (`Style` or `BuiltInStyle`).
    fn style_level(&mut self, source: BaseSource) -> &mut Option<Value> {
        if source == BaseSource::Style {
            &mut self.style
        } else {
            &mut self.built_in_style
        }
    }

    /// Every value the entry holds, for the iterative release loop.
    pub(crate) fn into_values(self) -> impl Iterator<Item = Value> {
        let local = match self.local {
            Some(Stored::Value(value)) => Some(value),
            _ => None,
        };
        local
            .into_iter()
            .chain(self.style)
            .chain(self.built_in_style)
            .chain(self.modifier.map(|modifier| modifier.animated))
            .chain(self.coerced)
    }

    /// Every object-valued value the entry holds, for the theme walk (WinUI
    /// `NotifyThemeChangedCoreImpl` visits property-held objects).
    pub(crate) fn object_values(&self) -> Vec<Strong<DependencyObject>> {
        let mut out = Vec::new();
        let mut push = |value: &Value| {
            if let Value::Object(object) = value {
                out.push(object.clone());
            }
        };
        // Not a weak value: WinUI walks no back reference (`IsDependencyPropertyBackReference`).
        if let Some(Stored::Value(value)) = &self.local {
            push(value);
        }
        if let Some(value) = &self.style {
            push(value);
        }
        if let Some(value) = &self.built_in_style {
            push(value);
        }
        if let Some(modifier) = &self.modifier {
            push(&modifier.animated);
        }
        if let Some(value) = &self.coerced {
            push(value);
        }
        out
    }
}

/// A resolved property: its declared kind, type, flags and (for generated properties) its
/// static table entry.
pub(crate) struct Resolved {
    pub(crate) value_kind: i32,
    pub(crate) value_type: u32,
    pub(crate) flags: u32,
    pub(crate) static_info: Option<&'static PropInfo>,
}

fn is_value_kind(kind: i32) -> bool {
    matches!(
        kind,
        VALUE_KIND_BOOL
            | VALUE_KIND_I32
            | VALUE_KIND_I64
            | VALUE_KIND_F64
            | VALUE_KIND_ENUM
            | VALUE_KIND_STRUCT
    )
}

/// Whether `value` is a legal value for a property described by `info`: kind equality, the
/// struct type id when the property pins one, and assignability for object kinds. Null is
/// accepted here; the set path rejects it for generated value kinds separately.
fn value_matches_kind(value: &Value, info: &Resolved) -> bool {
    if matches!(value, Value::Null) {
        return true;
    }
    // A property declared as `object` (VALUE_KIND_OBJECT with no pinned type) accepts any value:
    // WinUI boxes strings and numbers into a `valueObject` slot (`ContentControl.Content` is
    // object, and stores a string content without a parent link).
    if info.value_kind == VALUE_KIND_OBJECT && info.value_type == 0 {
        return true;
    }
    if value.kind() != info.value_kind {
        return false;
    }
    match value {
        Value::Struct(s) if info.value_type != 0 => s.type_id() == info.value_type,
        // An interface-typed property (`ButtonBase.Command` is an `ICommand`) takes any object:
        // the model records no implemented-interface lists, so the consumer queries the
        // interface at use, as WinUI's `do_query_interface` does.
        Value::Object(o) if info.value_type != 0 => {
            let expected = TypeIndex(info.value_type);
            type_info(expected).is_none_or(|t| t.kind() == TypeKind::Interface)
                || is_assignable_from(expected, o.type_index())
        }
        _ => true,
    }
}

/// Set-time validation (T-02-01). WinUI skips validation for custom DPs (`SetEffectiveValue`,
/// PropertySystem.cpp:1557); generated properties reject a null value for non-nullable value
/// kinds (`ValueBuffer::RepackageValue_Null`, ValueBuffer.cpp:767-843). `Timeline.BeginTime` is
/// a nullable `TimeSpan?` in WinUI and accepts null (research A1), as do the nullable
/// `DoubleAnimation.From`/`To`/`By` (`CAnimation::SetValue`, `IsAnimationValueNull`), and
/// `ToggleButton.IsChecked` (an `IReference<bool>`: null is the indeterminate state).
fn validate_for_set(
    property: PropertyIndex,
    value: &Value,
    info: &Resolved,
) -> Result<(), PropertyError> {
    if matches!(value, Value::Null) {
        if matches!(
            property.0,
            PROP_TIMELINE_BEGINTIME
                | PROP_TOGGLEBUTTON_ISCHECKED
                | PROP_DOUBLEANIMATION_FROM
                | PROP_DOUBLEANIMATION_TO
                | PROP_DOUBLEANIMATION_BY
                | PROP_COLORANIMATION_FROM
                | PROP_COLORANIMATION_TO
                | PROP_COLORANIMATION_BY
                | PROP_POINTANIMATION_FROM
                | PROP_POINTANIMATION_TO
                | PROP_POINTANIMATION_BY
        ) {
            return Ok(());
        }
        if info.static_info.is_some() && is_value_kind(info.value_kind) {
            return Err(PropertyError::TypeMismatch);
        }
        return Ok(());
    }
    if value_matches_kind(value, info) {
        Ok(())
    } else {
        Err(PropertyError::TypeMismatch)
    }
}

/// `CDependencyObject::ValidateCValue` (`PropertySystem.cpp:3180-3219`): the numbers that WinUI refuses
/// for a property. A property that is not in the lists below takes every number, also one of the app.
/// `grid_definitions.rs` checks a `GridLength`, and geometries and transforms check their own numbers.
fn validate_number(property: PropertyIndex, value: &Value) -> Result<(), PropertyError> {
    let is_valid = match value {
        // WinUI keeps these as floats: 1e300 is infinity there, and -1e-300 is 0.
        Value::F64(value) => validate_float_value(property, *value as f32),
        Value::I32(value) => validate_signed_value(property, *value),
        Value::Struct(StructValue::Thickness(value)) => validate_thickness_value(property, value),
        Value::Struct(StructValue::CornerRadius(value)) => validate_corner_radius_value(property, value),
        _ => true,
    };
    if is_valid { Ok(()) } else { Err(PropertyError::InvalidValue) }
}

/// `CDependencyObject::ValidateFloatValue` (`PropertySystem.cpp:3222-3292`). Its last case refuses NaN
/// and infinity for every other property that is stored as a float. The port does not know which
/// ones these are, so they are listed.
fn validate_float_value(property: PropertyIndex, value: f32) -> bool {
    match property.0 {
        // NaN means auto.
        PROP_FRAMEWORKELEMENT_WIDTH | PROP_FRAMEWORKELEMENT_HEIGHT => {
            value.is_nan() || value.is_finite() && value >= 0.0
        }
        PROP_FRAMEWORKELEMENT_MINWIDTH
        | PROP_FRAMEWORKELEMENT_MAXWIDTH
        | PROP_FRAMEWORKELEMENT_MINHEIGHT
        | PROP_FRAMEWORKELEMENT_MAXHEIGHT
        | PROP_ROWDEFINITION_MAXHEIGHT
        | PROP_COLUMNDEFINITION_MAXWIDTH => value >= 0.0,
        PROP_TEXTBLOCK_FONTSIZE
        | PROP_RICHTEXTBLOCK_FONTSIZE
        | PROP_TEXTELEMENT_FONTSIZE
        | PROP_CONTROL_FONTSIZE
        | PROP_CONTENTPRESENTER_FONTSIZE => value.is_finite() && value > 0.0,
        PROP_ROWDEFINITION_MINHEIGHT
        | PROP_COLUMNDEFINITION_MINWIDTH
        | PROP_UIELEMENT_OPACITY
        | PROP_BRUSH_OPACITY
        | PROP_GRADIENTSTOP_OFFSET
        | PROP_LISTVIEWITEMPRESENTER_DISABLEDOPACITY
        | PROP_LISTVIEWITEMPRESENTER_DRAGOPACITY
        | PROP_LISTVIEWITEMPRESENTER_REORDERHINTOFFSET
        | PROP_GRIDVIEWITEMPRESENTER_DISABLEDOPACITY
        | PROP_GRIDVIEWITEMPRESENTER_DRAGOPACITY
        | PROP_GRIDVIEWITEMPRESENTER_REORDERHINTOFFSET
        | PROP_TEXTBLOCK_LINEHEIGHT
        | PROP_RICHTEXTBLOCK_LINEHEIGHT
        | PROP_RICHTEXTBLOCK_TEXTINDENT
        | PROP_CONTENTPRESENTER_LINEHEIGHT
        | PROP_BLOCK_LINEHEIGHT
        | PROP_PARAGRAPH_TEXTINDENT
        | PROP_SHAPE_STROKETHICKNESS
        | PROP_SHAPE_STROKEMITERLIMIT
        | PROP_SHAPE_STROKEDASHOFFSET
        | PROP_LINE_X1
        | PROP_LINE_Y1
        | PROP_LINE_X2
        | PROP_LINE_Y2
        | PROP_RECTANGLE_RADIUSX
        | PROP_RECTANGLE_RADIUSY
        | PROP_STACKPANEL_SPACING
        | PROP_GRID_ROWSPACING
        | PROP_GRID_COLUMNSPACING
        | PROP_POPUP_HORIZONTALOFFSET
        | PROP_POPUP_VERTICALOFFSET
        | PROP_PLANEPROJECTION_LOCALOFFSETX
        | PROP_PLANEPROJECTION_LOCALOFFSETY
        | PROP_PLANEPROJECTION_LOCALOFFSETZ
        | PROP_PLANEPROJECTION_ROTATIONX
        | PROP_PLANEPROJECTION_ROTATIONY
        | PROP_PLANEPROJECTION_ROTATIONZ
        | PROP_PLANEPROJECTION_CENTEROFROTATIONX
        | PROP_PLANEPROJECTION_CENTEROFROTATIONY
        | PROP_PLANEPROJECTION_CENTEROFROTATIONZ
        | PROP_PLANEPROJECTION_GLOBALOFFSETX
        | PROP_PLANEPROJECTION_GLOBALOFFSETY
        | PROP_PLANEPROJECTION_GLOBALOFFSETZ => value.is_finite(),
        _ => true,
    }
}

/// `CDependencyObject::ValidateSignedValue` (`PropertySystem.cpp:3294-3318`).
fn validate_signed_value(property: PropertyIndex, value: i32) -> bool {
    match property.0 {
        PROP_GRID_ROW | PROP_GRID_COLUMN => value >= 0,
        PROP_GRID_ROWSPAN | PROP_GRID_COLUMNSPAN => value > 0,
        _ => true,
    }
}

/// `CDependencyObject::ValidateThicknessValue` (`PropertySystem.cpp:3339-3371`): no side is below 0.
/// NaN passes.
fn validate_thickness_value(property: PropertyIndex, value: &Thickness) -> bool {
    !matches!(
        property.0,
        PROP_TEXTBLOCK_PADDING
            | PROP_RICHTEXTBLOCK_PADDING
            | PROP_BORDER_PADDING
            | PROP_BORDER_BORDERTHICKNESS
            | PROP_GRID_BORDERTHICKNESS
            | PROP_CONTENTPRESENTER_BORDERTHICKNESS
            | PROP_STACKPANEL_BORDERTHICKNESS
            | PROP_RELATIVEPANEL_BORDERTHICKNESS
    ) || ![value.left, value.top, value.right, value.bottom].iter().any(|side| (*side as f32) < 0.0)
}

/// `CDependencyObject::ValidateCornerRadiusValue` (`PropertySystem.cpp:3373-3401`).
fn validate_corner_radius_value(property: PropertyIndex, value: &CornerRadius) -> bool {
    property.0 != PROP_BORDER_CORNERRADIUS
        || [value.top_left, value.top_right, value.bottom_right, value.bottom_left]
            .iter()
            .all(|corner| (*corner as f32).is_finite() && *corner as f32 >= 0.0)
}

/// A custom DP's static default of null falls through to the zero-of-type default
/// (`DependencyObject::GetDefaultValueBase`).
fn normalize_default(default: Value, info: &Resolved) -> Value {
    match default {
        Value::Null if is_value_kind(info.value_kind) => {
            zero_of_type(info.value_kind, info.value_type)
        }
        other => other,
    }
}

impl DependencyObject {
    /// Resolves a property and checks that it belongs to this object: declared on the type
    /// chain, or attached.
    fn resolve(&self, property: PropertyIndex) -> Result<Resolved, PropertyError> {
        let prop = property_info(property).ok_or(PropertyError::UnknownProperty)?;
        let value_kind = prop.value_kind();
        let value_type = prop.value_type();
        let flags = prop.flags();
        let static_info = match prop {
            PropRef::Static(info) => Some(info),
            PropRef::Dynamic(_) => None,
        };
        if flags & PROP_FLAG_ATTACHED == 0 {
            let owner = declaring_type(property).ok_or(PropertyError::UnknownProperty)?;
            if !is_assignable_from(owner, self.type_index) {
                return Err(PropertyError::NotOnType);
            }
        } else {
            // Attached properties are valid on the model's `target_type` and its subclasses
            // (`MetadataAPI::IsAssignableFrom(targetType, type)`, DependencyObject.cpp:1117);
            // custom properties carry no target type and accept any object.
            let target = inherited_properties::property_target_type(property);
            if target != 0 && !is_assignable_from(TypeIndex(target), self.type_index) {
                return Err(PropertyError::NotOnType);
            }
        }
        Ok(Resolved {
            value_kind,
            value_type,
            flags,
            static_info,
        })
    }

    /// Runs `f` on the entry of `property` if the store has one.
    pub(crate) fn with_existing<R>(
        &self,
        property: PropertyIndex,
        f: impl FnOnce(&Entry) -> R,
    ) -> Option<R> {
        let store = self.store.borrow();
        store
            .iter()
            .find(|(candidate, _)| *candidate == property)
            .map(|(_, entry)| f(entry))
    }

    /// Mutates the entry of `property`, creating it on demand and removing it again when it
    /// holds nothing, so the store stays sparse. Whatever `f` returns (displaced values) is
    /// dropped by the caller after the borrow has ended.
    fn with_entry<R>(&self, property: PropertyIndex, f: impl FnOnce(&mut Entry) -> R) -> R {
        let mut store = self.store.borrow_mut();
        let index = match store
            .iter()
            .position(|(candidate, _)| *candidate == property)
        {
            Some(index) => index,
            None => {
                store.push((property, Entry::default()));
                store.len() - 1
            }
        };
        let result = f(&mut store[index].1);
        if store[index].1.is_empty() {
            store.swap_remove(index);
        }
        result
    }

    /// The stored effective value, or `None` when the property resolves to its default.
    pub(crate) fn stored_effective(&self, property: PropertyIndex) -> Option<Value> {
        self.with_existing(property, Entry::effective).flatten()
    }

    /// Every object value held in the sparse property store (for the theme walk, which visits
    /// property-held objects such as a `SolidColorBrush`).
    pub(crate) fn stored_object_values(&self) -> Vec<Strong<DependencyObject>> {
        let store = self.store.borrow();
        let mut out = Vec::new();
        for (_, entry) in store.iter() {
            out.extend(entry.object_values());
        }
        out
    }

    pub(crate) fn default_or_zero(&self, property: PropertyIndex, info: &Resolved) -> Value {
        match self.resolve_default(property, info) {
            Ok(value) => value,
            Err(_) => zero_of_type(info.value_kind, info.value_type),
        }
    }

    /// The property's own default, with no inheritance walk. Used as the inherited fallback
    /// and when a descendant reads its own value.
    ///
    /// Public for the binding engine's `GetDefaultValueInternal` use (a broken binding writes
    /// the target property's default, `BindingExpression_Partial.cpp:1167`).
    pub fn default_value_for(&self, property: PropertyIndex) -> Value {
        match self.resolve(property) {
            Ok(info) => self.default_or_zero(property, &info),
            Err(_) => Value::Null,
        }
    }

    /// The effective value of a property that has no own stored value: for an inherited
    /// property the ancestor walk (with its default fallback), else the property's default.
    fn inherited_or_default(&self, property: PropertyIndex, info: &Resolved) -> Value {
        if info.flags & PROP_FLAG_INHERITS != 0 {
            inherited_properties::get_value_inherited(self, property)
        } else {
            self.default_or_zero(property, info)
        }
    }

    /// Change a base or animation level. Only opted-in properties retain the old
    /// effective value over the new request while dependent changes run.
    fn update<R>(&self, property: PropertyIndex, source: Option<BaseSource>, mutate: impl FnOnce(&mut Entry) -> R) {
        let Some(hook) = self.class.overrides_chain::<EffectiveValueCoercion>()
            .find(|hook| hook.properties.contains(&property.0))
        else {
            return self.update_effective(property, mutate);
        };
        // A hidden style cannot change the winning request. In particular it
        // must not undo an effective bound raised by a dependent property.
        if let Some(source @ (BaseSource::Style | BaseSource::BuiltInStyle)) = source
            && !self.is_animated(property)
            && self.base_value_source(property) > source
        {
            return self.update_effective(property, mutate);
        }
        let old = self.get_value(property);
        let displaced = self.with_entry(property, |entry| {
            let previous = entry.coerced.replace(old);
            (previous, mutate(entry))
        });
        drop(displaced);
        let request = self.get_uncoerced_value(property);
        let effective = (hook.coerce)(self, property, request.clone());
        // A dependent notification can itself replace or clear this request.
        // A newer request already went through its own coercion and dispatch.
        if self.get_uncoerced_value(property) == request {
            let overlay = (effective != request).then_some(effective);
            self.update_effective(property, |entry| std::mem::replace(&mut entry.coerced, overlay));
        }
    }

    /// The single change path (`UpdateEffectiveValue`, PropertySystem.cpp:1831): capture the
    /// old effective value, mutate the entry, drop displaced values after the store borrow
    /// ends (a `Foreign` release callback may re-enter the core), re-read the effective value
    /// and call out only when it changed.
    fn update_effective<R>(&self, property: PropertyIndex, mutate: impl FnOnce(&mut Entry) -> R) {
        inherited_properties::note_mutation();
        let old_effective = self.get_value(property);
        let inherited = inherited_properties::property_inherits(property);
        // Record descendants' old effective values before the mutation so the propagation can
        // compare against them after the node's own callouts (T-02-33/T-02-34).
        let snapshot = if inherited {
            inherited_properties::snapshot_descendants(self, property, &old_effective)
        } else {
            Vec::new()
        };
        let displaced = self.with_entry(property, mutate);
        drop(displaced);
        let new_effective = self.get_value(property);
        if old_effective != new_effective {
            let data_context = inherited_properties::DataContextChange::begin(self, property, &snapshot);
            let change = PropertyChange { property, old_value: old_effective, new_value: new_effective };
            self.dispatch_change(&change);
            if inherited && data_context.as_ref().is_none_or(|data_context| data_context.notify(self, &change)) {
                inherited_properties::propagate_change(snapshot, &change.new_value, data_context.as_ref());
            }
        }
    }

    /// Runs the class's pre-mutation validation hook, when it has one. The nearest hook on the
    /// base chain runs (a derived hook chains to `base` explicitly, like `on_property_changed`),
    /// so a subclass without its own hook inherits the base class's validation (e.g. a Control
    /// subclass inherits FrameworkElement's `Style` TargetType validation).
    fn validate_class(&self, property: PropertyIndex, value: &Value) -> Result<(), PropertyError> {
        let mut class = self.class;
        loop {
            if let Some(validate) = class.validate_set {
                return validate(self, property, value);
            }
            match class.base {
                Some(base) => class = base,
                None => return Ok(()),
            }
        }
    }

    /// The nearest class `coerce_value` hook's rewrite of a validated write, or `value`.
    fn coerce_class(&self, property: PropertyIndex, value: Value) -> Value {
        let mut class = self.class;
        loop {
            if let Some(coerce) = class.coerce_value {
                return coerce(self, property, value);
            }
            match class.base {
                Some(base) => class = base,
                None => return value,
            }
        }
    }

    /// Validation shared by every base-level write (T-02-22). Returns the value repackaged for
    /// the property's storage type (`ValueBuffer::RepackageValue`), which is what gets stored.
    /// Nothing is stored here, so the XAML compiler can ask a new object at build time whether a
    /// set would be refused.
    pub fn check_writable(&self, property: PropertyIndex, value: Value) -> Result<Value, PropertyError> {
        let info = self.resolve(property)?;
        if info.flags & PROP_FLAG_READ_ONLY != 0 {
            return Err(PropertyError::ReadOnly);
        }
        let value = value_buffer::repackage(value, &info);
        validate_for_set(property, &value, &info)?;
        validate_number(property, &value)?;
        self.validate_class(property, &value)?;
        Ok(value)
    }

    /// Internal write for read-only properties (F-6): repeats [`check_writable`] minus the
    /// read-only branch so `ActualTheme` / `CurrentState` / `*TemplateSettings` change callouts
    /// fire, then mutates through [`update`] so metadata, vtable and observer callbacks run.
    pub fn set_value_internal(
        &self,
        property: PropertyIndex,
        value: Value,
    ) -> Result<(), PropertyError> {
        let info = self.resolve(property)?;
        let value = value_buffer::repackage(value, &info);
        validate_for_set(property, &value, &info)?;
        validate_number(property, &value)?;
        self.validate_class(property, &value)?;
        let value = Stored::wrap(property, self.coerce_class(property, value));
        self.update(property, Some(BaseSource::Local), |entry| {
            let old = entry.local.replace(value);
            entry.stop_template_binding();
            entry.rebase();
            old
        });
        Ok(())
    }

    fn set_local(
        &self,
        property: PropertyIndex,
        value: Value,
        template_bound: bool,
    ) -> Result<(), PropertyError> {
        let value = self.check_writable(property, value)?;
        let value = Stored::wrap(property, self.coerce_class(property, value));
        if !template_bound
            && !self
                .expression(property)
                .is_some_and(|expression| expression.can_set_value())
        {
            // WinUI `UpdateEffectiveValue` calls `ClearThemeResource` on a local write
            // (PropertySystem.cpp:1893-1894): the expression's `on_detach` runs before the
            // store mutates, with no borrow held. An expression's own write stays attached.
            // An expression that accepts sets (a TwoWay binding, `GetCanSetValue`,
            // DependencyObject.cpp:1575-1581) stays attached and observes the new value.
            self.detach_expression(property);
        }
        self.update(property, Some(BaseSource::Local), |entry| {
            let old = entry.local.replace(value);
            if template_bound {
                entry.template_bound = true;
            } else {
                entry.stop_template_binding();
            }
            entry.rebase();
            old
        });
        Ok(())
    }

    /// Resolves the property's default with no store borrow held.
    ///
    /// Order: the class vtable's `default_value` hook (WinUI `GetDefaultValueInternal` /
    /// Uno `GetDefaultValue2`), then for a custom DP its `CreateDefaultValueCallback` or
    /// registered default (`CCustomDependencyProperty::GetDefaultValue`, MetadataAPI.cpp:1757),
    /// then the generated default, else zero-of-type.
    fn resolve_default(
        &self,
        property: PropertyIndex,
        info: &Resolved,
    ) -> Result<Value, PropertyError> {
        // A class default-value hook chains to its base chain when it returns None (WinUI
        // `GetDefaultValueInternal` chains), so a subclass inherits FrameworkElement's defaults.
        let mut class = self.class;
        loop {
            if let Some(hook) = class.default_value
                && let Some(value) = hook(self, property)
            {
                return Ok(value);
            }
            match class.base {
                Some(base) => class = base,
                None => break,
            }
        }
        if let Some(prop) = info.static_info {
            return Ok(match prop.default {
                DefaultValue::Computed => zero_of_type(prop.value_kind, prop.value_type),
                ref default => Value::from_default(default, prop),
            });
        }
        // Copy the callback out of the side table and release every borrow before calling it:
        // the callback may read other objects or register properties.
        if let Some(create_default) = with_metadata(property, |m| m.create_default).flatten() {
            let value = create_default();
            return match value {
                Value::Null => Ok(zero_of_type(info.value_kind, info.value_type)),
                value if value_matches_kind(&value, info) => Ok(value),
                _ => Err(PropertyError::TypeMismatch),
            };
        }
        if let Some(default) = with_metadata(property, |m| m.default.clone()) {
            return Ok(normalize_default(default, info));
        }
        Ok(zero_of_type(info.value_kind, info.value_type))
    }

    /// Checked read of the effective value (`GetValue`, :810).
    ///
    /// Returns `PropertyError::TypeMismatch` when a `CreateDefaultValueCallback` produced a
    /// value of the wrong kind; [`DependencyObject::get_value`] returns zero-of-type instead.
    pub fn try_get_value(&self, property: PropertyIndex) -> Result<Value, PropertyError> {
        let info = self.resolve(property)?;
        if let Some(value) = self.stored_effective(property) {
            return Ok(value);
        }
        if info.flags & PROP_FLAG_INHERITS != 0 {
            return Ok(inherited_properties::inherited_walk(self, property)
                .or_else(|| crate::text_formatting::root_default(property))
                .unwrap_or_else(|| self.default_or_zero(property, &info)));
        }
        self.resolve_default(property, &info)
    }

    /// The effective value: the animated value, else the local, style, built-in style value,
    /// else for an inherited property the ancestor walk, else the property's default. Never
    /// panics: an unknown or off-type property and a bad create-default value both read as a
    /// zero value.
    pub fn get_value(&self, property: PropertyIndex) -> Value {
        let Ok(info) = self.resolve(property) else {
            return Value::Null;
        };
        if let Some(value) = self.stored_effective(property) {
            return value;
        }
        self.inherited_or_default(property, &info)
    }

    /// Sets the local value of `property` (`SetValue`, :1635).
    ///
    /// An explicit local value stops a template binding on the property; during an animation
    /// the binding stops once the animation ends. A local value set under an active animation
    /// becomes the effective value until the animation writes again (WinUI's
    /// `fvsLocalValueNewerThanAnimatedValue`). Validation failures return an error and leave
    /// the store unchanged. On a change the mutation completes and every borrow is released
    /// before any callback runs.
    pub fn set_value(&self, property: PropertyIndex, value: Value) -> Result<(), PropertyError> {
        self.set_local(property, value, false)
    }

    /// Sets a template-bound local value: what a templated parent's `TemplateBinding` pushes
    /// (TemplateBinding itself is Phase 4). `read_local_value` then reports
    /// [`LocalValue::TemplateBound`] until an explicit local set or clear stops the binding.
    pub fn set_template_bound(
        &self,
        property: PropertyIndex,
        value: Value,
    ) -> Result<(), PropertyError> {
        self.set_local(property, value, true)
    }

    /// Sets the value of `property` at a base level. `Local` is [`DependencyObject::set_value`];
    /// `Style` and `BuiltInStyle` are the internal entry points the Phase 4 `Style` setters
    /// call. `Default` and `Inherited` are not settable (`PropertyError::InvalidSource`).
    pub fn set_value_with_source(
        &self,
        property: PropertyIndex,
        value: Value,
        source: BaseSource,
    ) -> Result<(), PropertyError> {
        match source {
            BaseSource::Local => self.set_value(property, value),
            BaseSource::Style | BaseSource::BuiltInStyle => {
                let value = self.check_writable(property, value)?;
                let value = self.coerce_class(property, value);
                self.update(property, Some(source), |entry| {
                    let old = entry.style_level(source).replace(value);
                    entry.rebase();
                    old
                });
                Ok(())
            }
            BaseSource::Default | BaseSource::Inherited => Err(PropertyError::InvalidSource),
        }
    }

    /// Clears the local value of `property` (`ClearValue`, :298), re-evaluating the base from
    /// the style levels or the default. Stops a template binding. Fires one change
    /// notification when the effective value changes; under an active animation it does not.
    pub fn clear_value(&self, property: PropertyIndex) -> Result<(), PropertyError> {
        self.resolve(property)?;
        // A clear detaches any expression on the property first (WinUI `ClearThemeResource`).
        self.detach_expression(property);
        let has_local = self
            .with_existing(property, |entry| {
                entry.local.is_some() || entry.template_bound
            })
            .unwrap_or(false);
        if !has_local {
            return Ok(());
        }
        self.update(property, Some(BaseSource::Local), |entry| {
            let old = entry.local.take();
            entry.stop_template_binding();
            entry.rebase();
            old
        });
        Ok(())
    }

    /// Clears one base level of `property`. `Local` is [`DependencyObject::clear_value`].
    pub fn clear_value_with_source(
        &self,
        property: PropertyIndex,
        source: BaseSource,
    ) -> Result<(), PropertyError> {
        match source {
            BaseSource::Local => self.clear_value(property),
            BaseSource::Style | BaseSource::BuiltInStyle => {
                self.resolve(property)?;
                let has_level = self
                    .with_existing(property, |entry| match source {
                        BaseSource::Style => entry.style.is_some(),
                        _ => entry.built_in_style.is_some(),
                    })
                    .unwrap_or(false);
                if has_level {
                    self.update(property, Some(source), |entry| {
                        let old = entry.style_level(source).take();
                        entry.rebase();
                        old
                    });
                }
                Ok(())
            }
            BaseSource::Default | BaseSource::Inherited => Err(PropertyError::InvalidSource),
        }
    }

    /// Sets the animated value of `property` (`SetAnimatedValue`, :1504). The animated value
    /// is effective over every base level, including a local value set earlier.
    ///
    /// A number that the property refuses gives an error before anything is stored, so the value
    /// from before stays. WinUI stores it first and fails in `SetEffectiveValue`
    /// (`tracking/deviations/28-06-animated-values-that-are-refused.md`).
    pub fn set_animated_value(
        &self,
        property: PropertyIndex,
        value: Value,
    ) -> Result<(), PropertyError> {
        let info = self.resolve(property)?;
        let value = value_buffer::repackage(value, &info);
        validate_for_set(property, &value, &info)?;
        validate_number(property, &value)?;
        self.validate_class(property, &value)?;
        self.update(property, None, |entry| match &mut entry.modifier {
            Some(modifier) => {
                modifier.local_newer = false;
                Some(std::mem::replace(&mut modifier.animated, value))
            }
            None => {
                entry.modifier = Some(Box::new(ModifiedValue {
                    animated: value,
                    local_newer: false,
                    stop_template_binding: false,
                }));
                None
            }
        });
        Ok(())
    }

    /// Ends the animation of `property` (`ClearAnimatedValue`, :255): the base value becomes
    /// effective again, and a template binding stopped during the animation is removed.
    pub fn clear_animated_value(&self, property: PropertyIndex) -> Result<(), PropertyError> {
        self.resolve(property)?;
        if !self.is_animated(property) {
            return Ok(());
        }
        self.update(property, None, |entry| {
            let modifier = entry.modifier.take();
            if modifier.as_ref().is_some_and(|m| m.stop_template_binding) {
                entry.template_bound = false;
            }
            modifier
        });
        Ok(())
    }

    /// Sets (`Some`) or removes (`None`) the coerced value of `property`: while set it is the
    /// effective value over the animated and base levels, which keep the values written to
    /// them. The change callouts fire when the effective value changes. Used by `IsEnabled`
    /// coercion (`CUIElement::SetCoercedIsEnabled` + `NotifyPropertyChanged`,
    /// uielement.cpp:6169-6243).
    pub fn set_coerced_value(
        &self,
        property: PropertyIndex,
        value: Option<Value>,
    ) -> Result<(), PropertyError> {
        let info = self.resolve(property)?;
        let value = value.map(|value| value_buffer::repackage(value, &info));
        if let Some(value) = &value {
            validate_for_set(property, value, &info)?;
        }
        if value.is_none() && !self.with_existing(property, |entry| entry.coerced.is_some()).unwrap_or(false) {
            return Ok(());
        }
        self.update_effective(property, |entry| std::mem::replace(&mut entry.coerced, value));
        Ok(())
    }

    /// The effective value of `property` ignoring its coerced value (WinUI `GetIsEnabled`, the
    /// app's value under `IsEnabled` coercion).
    pub fn get_uncoerced_value(&self, property: PropertyIndex) -> Value {
        let Ok(info) = self.resolve(property) else {
            return Value::Null;
        };
        match self.with_existing(property, Entry::uncoerced).flatten() {
            Some(value) => value,
            None => self.inherited_or_default(property, &info),
        }
    }

    /// Whether an animation modifier is active on `property`.
    pub fn is_animated(&self, property: PropertyIndex) -> bool {
        self.with_existing(property, |entry| entry.modifier.is_some())
            .unwrap_or(false)
    }

    /// The base value under an active animation, else the effective value
    /// (`GetAnimationBaseValue`, :562).
    pub fn get_animation_base_value(&self, property: PropertyIndex) -> Value {
        let Ok(info) = self.resolve(property) else {
            return Value::Null;
        };
        let animated_base = self.with_existing(property, |entry| {
            entry
                .modifier
                .is_some()
                .then(|| entry.base())
        });
        match animated_base.flatten() {
            Some(Some(value)) => value,
            Some(None) => self.inherited_or_default(property, &info),
            None => self.get_value(property),
        }
    }

    /// Where the base value of `property` comes from; an animation is reported separately by
    /// [`DependencyObject::is_animated`]. A value inherited from an ancestor reports
    /// [`BaseSource::Inherited`].
    pub fn base_value_source(&self, property: PropertyIndex) -> BaseSource {
        if let Some(source) = self
            .with_existing(property, Entry::base_source)
            .flatten()
        {
            return source;
        }
        if inherited_properties::property_inherits(property)
            && inherited_properties::inherited_walk(self, property).is_some()
        {
            return BaseSource::Inherited;
        }
        BaseSource::Default
    }

    /// `ReadLocalValue` (:1455): [`LocalValue::TemplateBound`] for a template-bound property,
    /// the local value when set, else [`LocalValue::Unset`] (including when an animation sits
    /// over a style or default base).
    pub fn read_local_value(&self, property: PropertyIndex) -> LocalValue {
        self.with_existing(property, |entry| {
            if entry.template_bound {
                LocalValue::TemplateBound
            } else {
                entry
                    .local
                    .as_ref()
                    .map_or(LocalValue::Unset, |stored| LocalValue::Value(stored.unwrap()))
            }
        })
        .unwrap_or(LocalValue::Unset)
    }

    /// Fires the property-changed callouts after the mutation is complete and no borrow is
    /// held: metadata callback, class vtable hook, then observers in registration order.
    pub(crate) fn dispatch_change(&self, change: &PropertyChange) {
        let property = change.property;
        crate::visual_sync::on_property_changed(self, change);
        if let Some(callback) = with_metadata(property, |m| m.changed).flatten() {
            let raised = Raised::Property { ty: self.type_index, property };
            let ctx = property.0 as usize;
            let nested = handler_nesting::enter(raised, callback as usize, ctx, Some(self), Listener::App);
            if nested.is_some() {
                callback(self, change);
            }
        }
        self.call_class_hook(change);
        // `UpdateEffectiveValue` (PropertySystem.cpp:1897-1900) triggers the theme handling for
        // the new value; a `RequestedTheme` change starts the theme walk here (Theming.cpp).
        if property == PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME) {
            theming::on_requested_theme_changed(self);
        }
        self.notify_observers(property, change);
    }

    /// Runs the nearest `on_property_changed` hook of the class. The hook of a built-in class always
    /// runs. When the one of a class of the app is refused, the hook of its nearest built-in base
    /// runs in its place, so the control itself hears of every change.
    fn call_class_hook(&self, change: &PropertyChange) {
        let is_of_app = |class: &ClassVTable| class.type_index.0 >= DYNAMIC_BASE;
        let mut classes = std::iter::successors(Some(self.class), |class| class.base);
        let Some((class, hook)) = classes.find_map(|class| Some((class, class.on_property_changed?))) else {
            return;
        };
        if !is_of_app(class) {
            return hook(self, change);
        }
        let raised = Raised::Property { ty: self.type_index, property: change.property };
        let ctx = change.property.0 as usize;
        let nested = handler_nesting::enter(raised, hook as usize, ctx, Some(self), Listener::App);
        if nested.is_some() {
            hook(self, change);
        } else if let Some(hook) =
            classes.find(|class| !is_of_app(class)).and_then(ClassVTable::find_property_changed)
        {
            hook(self, change);
        }
    }

    /// Runs the observers registered for `property`, in registration order.
    pub(crate) fn notify_observers(&self, property: PropertyIndex, change: &PropertyChange) {
        let snapshot: Vec<Observer> = self
            .observers
            .borrow()
            .iter()
            .filter(|observer| {
                observer.property == property
                    || observer.property == ANY_PROPERTY && property == change.property
            })
            .copied()
            .collect();
        let sender: *const DependencyObject = self;
        for observer in snapshot {
            // The list may have changed during an earlier observer's callback: skip entries
            // removed during this dispatch.
            let still_registered = self
                .observers
                .borrow()
                .iter()
                .any(|current| current.token == observer.token && current.property == observer.property);
            if !still_registered {
                continue;
            }
            let nested = handler_nesting::enter(
                Raised::Property { ty: self.type_index, property: change.property },
                observer.callback as usize,
                observer.ctx.addr(),
                Some(self),
                observer.listener,
            );
            if nested.is_some() {
                (observer.callback)(observer.ctx, sender, change);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::ffi::c_void;

    use uno_meta::dynamic_metadata::register_type;
    use uno_meta::tables::{PROP_FLAG_READ_ONLY, TYPE_UIELEMENT, VALUE_KIND_I32};

    use super::*;
    use crate::{ClassVTable, DependencyProperty, PropertyMetadata};

    thread_local! {
        static CALLED: Cell<u32> = const { Cell::new(0) };
    }

    static EMPTY: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_UIELEMENT),
        ..ClassVTable::EMPTY
    };

    extern "C" fn count_callback(
        _ctx: *mut c_void,
        _sender: *const DependencyObject,
        _change: *const PropertyChange,
    ) {
        CALLED.with(|c| c.set(c.get() + 1));
    }

    #[test]
    fn hidden_style_writes_do_not_reapply_effective_coercion() {
        use uno_meta::tables::PROP_UIELEMENT_OPACITY;

        static TABLE: ClassVTable = ClassVTable {
            type_index: TypeIndex(TYPE_UIELEMENT),
            overrides: Some(&EffectiveValueCoercion {
                properties: &[PROP_UIELEMENT_OPACITY],
                coerce: |_, _, value| {
                    CALLED.set(CALLED.get() + 1);
                    value
                },
            }),
            ..ClassVTable::EMPTY
        };
        let object = DependencyObject::with_type(TypeIndex(TYPE_UIELEMENT), &TABLE);
        let property = PropertyIndex(PROP_UIELEMENT_OPACITY);
        object.set_value(property, Value::F64(0.5)).unwrap();
        CALLED.set(0);
        object.set_value_with_source(property, Value::F64(0.25), BaseSource::Style).unwrap();
        object.clear_value_with_source(property, BaseSource::Style).unwrap();
        assert_eq!(CALLED.get(), 0);
    }

    #[test]
    fn effective_coercion_preserves_requests_across_source_changes() {
        use uno_meta::tables::PROP_UIELEMENT_OPACITY;

        fn clamp(object: &DependencyObject, property: PropertyIndex, value: Value) -> Value {
            assert_eq!(object.get_uncoerced_value(property), value);
            let Value::F64(request) = value else { unreachable!() };
            Value::F64(request.min(0.5))
        }
        static TABLE: ClassVTable = ClassVTable {
            type_index: TypeIndex(TYPE_UIELEMENT),
            overrides: Some(&EffectiveValueCoercion {
                properties: &[PROP_UIELEMENT_OPACITY],
                coerce: clamp,
            }),
            ..ClassVTable::EMPTY
        };
        let object = DependencyObject::with_type(TypeIndex(TYPE_UIELEMENT), &TABLE);
        let property = PropertyIndex(PROP_UIELEMENT_OPACITY);
        object.register_property_changed_callback(property, count_callback, std::ptr::null_mut());
        CALLED.set(0);
        object.set_template_bound(property, Value::F64(0.9)).unwrap();
        object.set_value_with_source(property, Value::F64(0.8), BaseSource::Style).unwrap();
        assert_eq!(object.read_local_value(property), LocalValue::TemplateBound);
        assert_eq!(object.get_value(property), Value::F64(0.5));
        object.clear_value(property).unwrap();
        assert_eq!(object.read_local_value(property), LocalValue::Unset);
        assert_eq!(object.get_uncoerced_value(property), Value::F64(0.8));
        assert_eq!(object.base_value_source(property), BaseSource::Style);
        object.clear_value_with_source(property, BaseSource::Style).unwrap();
        assert_eq!(object.base_value_source(property), BaseSource::Default);
        assert_eq!(object.get_value(property), Value::F64(0.5));
        assert_eq!(CALLED.get(), 1);
        object.set_value(property, Value::F64(0.25)).unwrap();
        assert_eq!(object.get_value(property), Value::F64(0.25));
        assert_eq!(CALLED.get(), 2);
    }

    #[test]
    fn set_value_internal_writes_read_only_property_and_fires_callout() {
        let ty = register_type(
            "Uno.Props.PropertySystemTests.ReadOnly",
            TypeIndex(TYPE_UIELEMENT),
        )
        .unwrap();
        let property = DependencyProperty::register(
            ty,
            "ActualTheme",
            VALUE_KIND_I32,
            PropertyMetadata {
                default: Value::I32(0),
                ..PropertyMetadata::default()
            },
            PROP_FLAG_READ_ONLY,
        )
        .unwrap();
        let object = DependencyObject::with_type(ty, &EMPTY);
        object.register_property_changed_callback(property, count_callback, std::ptr::null_mut());
        CALLED.with(|c| c.set(0));

        assert_eq!(object.set_value(property, Value::I32(1)), Err(PropertyError::ReadOnly));
        assert_eq!(object.get_value(property), Value::I32(0));

        object.set_value_internal(property, Value::I32(1)).unwrap();
        assert_eq!(object.get_value(property), Value::I32(1));
        assert_eq!(CALLED.with(Cell::get), 1, "internal write fires the change callout");
    }
}
