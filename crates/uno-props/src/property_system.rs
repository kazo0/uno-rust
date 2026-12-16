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
//! The sparse property store and the change-callout pipeline (OBJM-03). This plan implements
//! the Local and Default levels; the full precedence stack with style, inheritance and the
//! animation modifier is plan 02-10.
//!
//! Ported mechanics (`PropertySystem.cpp`):
//! - `GetValue` (:810) resolves the local value when set, else the property's default.
//! - `ReadLocalValue` (:1455) reports the local value or "unset".
//! - `ClearValue` (:298) drops the local value and re-resolves the default.
//! - `SetEffectiveValue` (:1536) / `UpdateEffectiveValue` (:1831) mutate first, capture the old
//!   effective value, and only then call out. Callout order follows `SetEffectiveValue` then
//!   `NotifyPropertyChanged` (DXaml `DependencyObject.cpp:2236`): the property's metadata
//!   changed callback, the class vtable's `on_property_changed`, then
//!   `RegisterPropertyChangedCallback` observers in registration order.
//! - A change whose old and new effective values are equal fires nothing.
//!
//! Every borrow of the store or observer list is scoped to one statement or helper that
//! returns before any callout, so a callback may set properties, register or unregister
//! observers, and drop objects without a borrow panic (ADR 0003, ARCHITECTURE §7.7 rule 5).

use uno_meta::metadata_api::{
    PropRef, PropertyIndex, TypeIndex, declaring_type, is_assignable_from, property_info,
    type_info,
};
use uno_meta::tables::{
    DefaultValue, PROP_FLAG_ATTACHED, PROP_FLAG_READ_ONLY, PropInfo, VALUE_KIND_BOOL,
    VALUE_KIND_ENUM, VALUE_KIND_F64, VALUE_KIND_I32, VALUE_KIND_I64, VALUE_KIND_STRUCT,
};

use crate::dependency_object::{DependencyObject, LocalValue, Observer};
use crate::dependency_property::{PropertyChange, PropertyError, with_metadata};
use crate::value::{Value, zero_of_type};

/// One sparse store entry. Plan 02-10 extends this with the style/inheritance/animation
/// levels; this plan stores the Local level.
pub(crate) struct Entry {
    pub(crate) local: Option<Value>,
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
    if value.kind() != info.value_kind {
        return false;
    }
    match value {
        Value::Struct(s) if info.value_type != 0 => s.type_id() == info.value_type,
        Value::Object(o) if info.value_type != 0 => {
            let expected = TypeIndex(info.value_type);
            type_info(expected).is_none() || is_assignable_from(expected, o.type_index())
        }
        _ => true,
    }
}

/// Set-time validation (T-02-01). WinUI skips validation for custom DPs (`SetEffectiveValue`,
/// PropertySystem.cpp:1557); generated properties reject a null value for non-nullable value
/// kinds (`ValueBuffer::RepackageValue_Null`, ValueBuffer.cpp:767-843).
fn validate_for_set(value: &Value, info: &Resolved) -> Result<(), PropertyError> {
    if matches!(value, Value::Null) {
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
        }
        Ok(Resolved {
            value_kind,
            value_type,
            flags,
            static_info,
        })
    }

    fn local_value(&self, property: PropertyIndex) -> Option<Value> {
        let store = self.store.borrow();
        store
            .iter()
            .find(|(candidate, _)| *candidate == property)
            .and_then(|(_, entry)| entry.local.clone())
    }

    /// Replaces the local value and returns the previous one (to be dropped after the borrow).
    fn store_local(&self, property: PropertyIndex, value: Value) -> Option<Value> {
        let mut store = self.store.borrow_mut();
        if let Some((_, entry)) = store.iter_mut().find(|(candidate, _)| *candidate == property) {
            entry.local.replace(value)
        } else {
            store.push((property, Entry { local: Some(value) }));
            None
        }
    }

    /// Removes and returns the local value, keeping the sparse store sparse.
    fn take_local(&self, property: PropertyIndex) -> Option<Value> {
        let mut store = self.store.borrow_mut();
        let index = store
            .iter()
            .position(|(candidate, _)| *candidate == property)?;
        let value = store[index].1.local.take();
        if store[index].1.local.is_none() {
            store.swap_remove(index);
        }
        value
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
        if let Some(hook) = self.class.default_value
            && let Some(value) = hook(self, property)
        {
            return Ok(value);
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

    /// Checked read: the local value when set, else the resolved default.
    ///
    /// Returns `PropertyError::TypeMismatch` when a `CreateDefaultValueCallback` produced a
    /// value of the wrong kind; [`DependencyObject::get_value`] returns zero-of-type instead.
    pub fn try_get_value(&self, property: PropertyIndex) -> Result<Value, PropertyError> {
        let info = self.resolve(property)?;
        if let Some(value) = self.local_value(property) {
            return Ok(value);
        }
        self.resolve_default(property, &info)
    }

    /// The local value when set, else the property's default. Never panics: an unknown or
    /// off-type property and a bad create-default value both read as a zero value.
    pub fn get_value(&self, property: PropertyIndex) -> Value {
        let Ok(info) = self.resolve(property) else {
            return Value::Null;
        };
        if let Some(value) = self.local_value(property) {
            return value;
        }
        match self.resolve_default(property, &info) {
            Ok(value) => value,
            Err(_) => zero_of_type(info.value_kind, info.value_type),
        }
    }

    /// Sets the local value of `property`.
    ///
    /// Validation failures return an error and leave the store unchanged. On a change the
    /// mutation completes and every borrow is released before any callback runs.
    pub fn set_value(&self, property: PropertyIndex, value: Value) -> Result<(), PropertyError> {
        let info = self.resolve(property)?;
        if info.flags & PROP_FLAG_READ_ONLY != 0 {
            return Err(PropertyError::ReadOnly);
        }
        validate_for_set(&value, &info)?;

        let old_effective = self.get_value(property);
        let equal = old_effective == value;
        let old_local = self.store_local(property, value.clone());
        // Release the overwritten value outside the store borrow (a Foreign release callback
        // may re-enter the core). `old_effective` still holds a clone for the callout.
        drop(old_local);
        if !equal {
            self.dispatch_change(property, old_effective, value);
        }
        Ok(())
    }

    /// Clears the local value of `property`, reverting to the default. Fires one change
    /// notification when the effective value changes.
    pub fn clear_value(&self, property: PropertyIndex) -> Result<(), PropertyError> {
        let info = self.resolve(property)?;
        let Some(old_value) = self.take_local(property) else {
            return Ok(());
        };
        let new_effective = match self.resolve_default(property, &info) {
            Ok(value) => value,
            Err(_) => zero_of_type(info.value_kind, info.value_type),
        };
        if old_value == new_effective {
            drop(old_value);
            return Ok(());
        }
        self.dispatch_change(property, old_value, new_effective);
        Ok(())
    }

    /// The local value of `property`, or [`LocalValue::Unset`].
    pub fn read_local_value(&self, property: PropertyIndex) -> LocalValue {
        match self.local_value(property) {
            Some(value) => LocalValue::Value(value),
            None => LocalValue::Unset,
        }
    }

    /// Fires the property-changed callouts after the mutation is complete and no borrow is
    /// held: metadata callback, class vtable hook, then observers in registration order.
    fn dispatch_change(&self, property: PropertyIndex, old_value: Value, new_value: Value) {
        let change = PropertyChange {
            property,
            old_value,
            new_value,
        };
        if let Some(callback) = with_metadata(property, |m| m.changed).flatten() {
            callback(self, &change);
        }
        if let Some(callback) = self.class.on_property_changed {
            callback(self, &change);
        }
        let snapshot: Vec<Observer> = self
            .observers
            .borrow()
            .iter()
            .filter(|observer| observer.property == property)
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
                .any(|current| current.token == observer.token && current.property == property);
            if still_registered {
                (observer.callback)(observer.ctx, sender, &change);
            }
        }
    }
}
