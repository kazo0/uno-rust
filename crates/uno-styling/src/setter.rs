//! `Microsoft.UI.Xaml.Setter` and `Microsoft.UI.Xaml.SetterBase` (RES-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Setter.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/Setter.h
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Setter_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Setter.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/SetterBase.cs
//! Implements: Microsoft.UI.Xaml.Setter, Microsoft.UI.Xaml.SetterBase
//!
//! A `Setter` holds the property it writes (`Property`, a `PropertyIndex` in this codebase's
//! property identifiers), the value it writes (`Value`, any value) and an optional `Target`
//! (`TargetPropertyPath` inside a template, consumed by plan 04-10). The members live in class
//! data rather than the property store so the sealing check (`SetterBase.IsSealed`, Uno
//! `ValidateIsSealed`) can refuse mutation with [`StyleError::Sealed`] without touching the
//! property system's error vocabulary. `IsSealed` itself is mirrored into its read-only DP so
//! `get_value(PROP_SETTERBASE_ISSEALED)` reports it.

use std::cell::RefCell;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_SETTERBASE_ISSEALED, TYPE_DEPENDENCYOBJECT, TYPE_SETTER, TYPE_SETTERBASE,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::style::StyleError;

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

pub(crate) static SETTER_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SETTERBASE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

pub(crate) static SETTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SETTER),
    base: Some(&SETTER_BASE_VTABLE),
    create: Some(create_setter),
    drain_class_data: Some(drain_setter),
    ..ClassVTable::EMPTY
};

struct SetterData {
    property: Option<PropertyIndex>,
    value: Value,
    target: Option<Value>,
    sealed: bool,
}

impl Default for SetterData {
    fn default() -> Self {
        Self {
            property: None,
            value: Value::Null,
            target: None,
            sealed: false,
        }
    }
}

fn create_setter(type_index: TypeIndex) -> Strong<DependencyObject> {
    let setter = DependencyObject::with_type(type_index, &SETTER_VTABLE);
    setter.set_class_data(RefCell::new(SetterData::default()));
    setter
}

fn drain_setter(setter: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    let data = setter
        .class_data_mut::<RefCell<SetterData>, _>(|data| std::mem::take(&mut *data.borrow_mut()));
    if let Some(data) = data {
        if let Value::Object(object) = data.value {
            out.push(object);
        }
        if let Some(Value::Object(object)) = data.target {
            out.push(object);
        }
    }
}

fn with_data<R>(setter: &DependencyObject, f: impl FnOnce(&SetterData) -> R) -> Option<R> {
    setter.class_data::<RefCell<SetterData>, R>(|data| f(&data.borrow()))
}

fn with_data_mut<R>(
    setter: &DependencyObject,
    f: impl FnOnce(&mut SetterData) -> R,
) -> Option<R> {
    setter.class_data::<RefCell<SetterData>, R>(|data| f(&mut data.borrow_mut()))
}

/// Entry points for `Microsoft.UI.Xaml.Setter`; instances are `Strong<DependencyObject>`.
pub struct Setter;

impl Setter {
    /// The class vtable, for activation by name and base chaining.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SETTER_VTABLE
    }

    /// `new Setter()`: an empty setter.
    pub fn create() -> Strong<DependencyObject> {
        create_setter(TypeIndex(TYPE_SETTER))
    }

    /// `new Setter(property, value)`.
    pub fn create_with(property: PropertyIndex, value: Value) -> Strong<DependencyObject> {
        let setter = Self::create();
        let _ = with_data_mut(&setter, |data| {
            data.property = Some(property);
            data.value = value;
        });
        setter
    }

    /// Whether `object` is a `Setter` (or a `SetterBase` subclass carrying setter data).
    pub fn is_setter(object: &DependencyObject) -> bool {
        object
            .class_data::<RefCell<SetterData>, _>(|_| ())
            .is_some()
    }

    /// `Setter.Property`: the dependency property this setter writes. The identifier is the
    /// property index (`PROP_SETTER_PROPERTY` in the API model).
    pub fn property(setter: &DependencyObject) -> Option<PropertyIndex> {
        with_data(setter, |data| data.property).flatten()
    }

    /// Sets `Setter.Property`; refused once the setter is sealed.
    pub fn set_property(
        setter: &DependencyObject,
        property: Option<PropertyIndex>,
    ) -> Result<(), StyleError> {
        with_data_mut(setter, |data| {
            if data.sealed {
                return Err(StyleError::Sealed);
            }
            data.property = property;
            Ok(())
        })
        .unwrap_or(Err(StyleError::NotASetter))
    }

    /// `Setter.Value`: the value applied to the property (`PROP_SETTER_VALUE` in the API model).
    pub fn value(setter: &DependencyObject) -> Value {
        with_data(setter, |data| data.value.clone()).unwrap_or(Value::Null)
    }

    /// Sets `Setter.Value`; refused once the setter is sealed (Uno
    /// `Given_Style.When_Sealed_Style_Setter_Update`).
    pub fn set_value(setter: &DependencyObject, value: Value) -> Result<(), StyleError> {
        with_data_mut(setter, |data| {
            if data.sealed {
                return Err(StyleError::Sealed);
            }
            data.value = value;
            Ok(())
        })
        .unwrap_or(Err(StyleError::NotASetter))
    }

    /// `Setter.Target`: the target property path for a setter inside a template (plan 04-10).
    /// Stored verbatim; a setter with a target is not auto-sealed on collection add (Uno
    /// `SetterBaseCollection.OnAdded`).
    pub fn target(setter: &DependencyObject) -> Option<Value> {
        with_data(setter, |data| data.target.clone()).flatten()
    }

    /// Sets `Setter.Target`; refused once the setter is sealed.
    pub fn set_target(setter: &DependencyObject, target: Option<Value>) -> Result<(), StyleError> {
        with_data_mut(setter, |data| {
            if data.sealed {
                return Err(StyleError::Sealed);
            }
            data.target = target;
            Ok(())
        })
        .unwrap_or(Err(StyleError::NotASetter))
    }

    /// `SetterBase.IsSealed`.
    pub fn is_sealed(setter: &DependencyObject) -> bool {
        with_data(setter, |data| data.sealed).unwrap_or(false)
    }

    /// Seals the setter (`SetterBase.Seal`): marks it sealed and mirrors the read-only
    /// `IsSealed` DP. Idempotent.
    pub(crate) fn seal(setter: &DependencyObject) -> Result<(), StyleError> {
        let newly_sealed = with_data_mut(setter, |data| {
            if data.sealed {
                false
            } else {
                data.sealed = true;
                true
            }
        })
        .unwrap_or(false);
        if newly_sealed {
            let _ = setter.set_value_internal(PropertyIndex(PROP_SETTERBASE_ISSEALED), Value::Bool(true));
        }
        if Self::is_setter(setter) {
            Ok(())
        } else {
            Err(StyleError::NotASetter)
        }
    }
}
