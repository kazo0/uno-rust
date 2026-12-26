//! `Microsoft.UI.Xaml.Data.Binding` (BIND-01): the binding description a `BindingExpression`
//! evaluates, plus the `IValueConverter` seam for Rust converters.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Binding.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Data/Binding.cs
//! Implements: Microsoft.UI.Xaml.Data.Binding
//!
//! `Binding` is a dependency object whose properties (`Path`, `Mode`, `Source`, `ElementName`,
//! `RelativeSource`, `Converter`, `ConverterParameter`, `ConverterLanguage`, `FallbackValue`,
//! `TargetNullValue`, `UpdateSourceTrigger`) are the generated API-model properties; this file
//! adds the vtable and typed accessors.
//!
//! `IValueConverter` is an interface in the model. A Rust converter implements
//! [`ValueConverter`] and is wrapped in a dependency object typed as `IValueConverter`
//! ([`ValueConverterObject::wrap`]) so it fits the `Binding.Converter` slot, the same pattern
//! `ExternalObjectReference` uses for view-models (D-03). The converter is called with no
//! borrow held (ADR 0003).

use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BINDING_CONVERTER, PROP_BINDING_CONVERTERLANGUAGE, PROP_BINDING_CONVERTERPARAMETER,
    PROP_BINDING_ELEMENTNAME, PROP_BINDING_FALLBACKVALUE, PROP_BINDING_MODE, PROP_BINDING_PATH,
    PROP_BINDING_RELATIVESOURCE, PROP_BINDING_SOURCE, PROP_BINDING_TARGETNULLVALUE,
    PROP_BINDING_UPDATESOURCETRIGGER, TYPE_BINDING, TYPE_DEPENDENCYOBJECT, TYPE_IVALUECONVERTER,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

pub(crate) static BINDING_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BINDING),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_binding),
    ..ClassVTable::EMPTY
};

pub(crate) static VALUE_CONVERTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_IVALUECONVERTER),
    ..ClassVTable::EMPTY
};

fn create_binding(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &BINDING_VTABLE)
}

/// `Microsoft.UI.Xaml.Data.BindingMode` (API-model values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingMode {
    OneWay = 1,
    OneTime = 2,
    TwoWay = 3,
}

impl BindingMode {
    fn from_i64(value: i64) -> Self {
        match value {
            2 => BindingMode::OneTime,
            3 => BindingMode::TwoWay,
            _ => BindingMode::OneWay,
        }
    }
}

/// `Microsoft.UI.Xaml.Data.UpdateSourceTrigger` (API-model values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateSourceTrigger {
    /// `LostFocus` for `TextBox.Text`, `PropertyChanged` for every other target property
    /// (BindingExpression_Partial.cpp:355-364).
    Default = 0,
    PropertyChanged = 1,
    Explicit = 2,
    /// The source is written when the target loses focus, and at once while it has no focus
    /// (BindingExpression_Partial.cpp:1567-1643). The target must be a `UIElement`.
    LostFocus = 3,
}

impl UpdateSourceTrigger {
    fn from_i64(value: i64) -> Self {
        match value {
            1 => UpdateSourceTrigger::PropertyChanged,
            2 => UpdateSourceTrigger::Explicit,
            3 => UpdateSourceTrigger::LostFocus,
            _ => UpdateSourceTrigger::Default,
        }
    }
}

/// `Microsoft.UI.Xaml.Data.IValueConverter` for Rust converters.
///
/// `Ok(None)` is `DependencyProperty.UnsetValue` (the binding uses the fallback/default for
/// `convert` and skips the source update for `convert_back`). `Err` is a converter failure: the
/// binding records `BindingConvertFailed` and uses the fallback (BIND-04). `target_type` is the
/// API-model type of the target property (or `TypeIndex(0)` when unknown).
pub trait ValueConverter {
    fn convert(
        &self,
        value: &Value,
        target_type: TypeIndex,
        parameter: &Value,
        language: &str,
    ) -> Result<Option<Value>, String>;

    fn convert_back(
        &self,
        value: &Value,
        target_type: TypeIndex,
        parameter: &Value,
        language: &str,
    ) -> Result<Option<Value>, String>;
}

/// Wraps a [`ValueConverter`] as a dependency object typed `IValueConverter`.
pub struct ValueConverterObject;

impl ValueConverterObject {
    /// Wraps `converter` so it can be stored in `Binding.Converter`.
    pub fn wrap(converter: Rc<dyn ValueConverter>) -> Strong<DependencyObject> {
        let object =
            DependencyObject::with_type(TypeIndex(TYPE_IVALUECONVERTER), &VALUE_CONVERTER_VTABLE);
        object.set_class_data(converter);
        object
    }

    /// The wrapped converter, cloned out with no borrow held.
    pub fn converter(object: &DependencyObject) -> Option<Rc<dyn ValueConverter>> {
        object.class_data::<Rc<dyn ValueConverter>, _>(Rc::clone)
    }
}

fn prop(id: u32) -> PropertyIndex {
    PropertyIndex(id)
}

fn object_or_none(value: Value) -> Option<Strong<DependencyObject>> {
    match value {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

fn non_null(value: Value) -> Option<Value> {
    match value {
        Value::Null => None,
        value => Some(value),
    }
}

/// Entry points for `Binding`; instances are `Strong<DependencyObject>`.
pub struct Binding;

impl Binding {
    /// The class vtable.
    pub const fn class_vtable() -> &'static ClassVTable {
        &BINDING_VTABLE
    }

    /// Creates an empty `Binding` (`Mode` OneWay, `UpdateSourceTrigger` Default).
    pub fn create() -> Strong<DependencyObject> {
        create_binding(TypeIndex(TYPE_BINDING))
    }

    /// Creates a `Binding` with `path`.
    pub fn with_path(path: &str) -> Strong<DependencyObject> {
        let binding = Self::create();
        // `Path` is a string property; a string always matches.
        let _ = Self::set_path(&binding, path);
        binding
    }

    pub fn path(binding: &DependencyObject) -> Rc<str> {
        match binding.get_value(prop(PROP_BINDING_PATH)) {
            Value::Str(path) => path,
            _ => Rc::from(""),
        }
    }

    pub fn set_path(binding: &DependencyObject, path: &str) -> Result<(), PropertyError> {
        binding.set_value(prop(PROP_BINDING_PATH), Value::Str(Rc::from(path)))
    }

    pub fn mode(binding: &DependencyObject) -> BindingMode {
        match binding.get_value(prop(PROP_BINDING_MODE)) {
            Value::Enum(mode) => BindingMode::from_i64(mode),
            _ => BindingMode::OneWay,
        }
    }

    pub fn set_mode(binding: &DependencyObject, mode: BindingMode) -> Result<(), PropertyError> {
        binding.set_value(prop(PROP_BINDING_MODE), Value::Enum(mode as i64))
    }

    pub fn update_source_trigger(binding: &DependencyObject) -> UpdateSourceTrigger {
        match binding.get_value(prop(PROP_BINDING_UPDATESOURCETRIGGER)) {
            Value::Enum(trigger) => UpdateSourceTrigger::from_i64(trigger),
            _ => UpdateSourceTrigger::Default,
        }
    }

    pub fn set_update_source_trigger(
        binding: &DependencyObject,
        trigger: UpdateSourceTrigger,
    ) -> Result<(), PropertyError> {
        binding.set_value(prop(PROP_BINDING_UPDATESOURCETRIGGER), Value::Enum(trigger as i64))
    }

    /// `Binding.Source`, or `None` when unset/null.
    pub fn source(binding: &DependencyObject) -> Option<Value> {
        non_null(binding.get_value(prop(PROP_BINDING_SOURCE)))
    }

    pub fn set_source(binding: &DependencyObject, source: Value) -> Result<(), PropertyError> {
        binding.set_value(prop(PROP_BINDING_SOURCE), source)
    }

    /// `Binding.ElementName`, or `None` when unset/empty.
    pub fn element_name(binding: &DependencyObject) -> Option<Rc<str>> {
        match binding.get_value(prop(PROP_BINDING_ELEMENTNAME)) {
            Value::Str(name) if !name.is_empty() => Some(name),
            _ => None,
        }
    }

    pub fn set_element_name(binding: &DependencyObject, name: &str) -> Result<(), PropertyError> {
        binding.set_value(prop(PROP_BINDING_ELEMENTNAME), Value::Str(Rc::from(name)))
    }

    pub fn relative_source(binding: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object_or_none(binding.get_value(prop(PROP_BINDING_RELATIVESOURCE)))
    }

    pub fn set_relative_source(
        binding: &DependencyObject,
        relative_source: &Strong<DependencyObject>,
    ) -> Result<(), PropertyError> {
        binding.set_value(
            prop(PROP_BINDING_RELATIVESOURCE),
            Value::Object(relative_source.clone()),
        )
    }

    /// The Rust converter stored in `Binding.Converter`, if any.
    pub fn converter(binding: &DependencyObject) -> Option<Rc<dyn ValueConverter>> {
        object_or_none(binding.get_value(prop(PROP_BINDING_CONVERTER)))
            .and_then(|object| ValueConverterObject::converter(&object))
    }

    pub fn set_converter(
        binding: &DependencyObject,
        converter: Rc<dyn ValueConverter>,
    ) -> Result<(), PropertyError> {
        binding.set_value(
            prop(PROP_BINDING_CONVERTER),
            Value::Object(ValueConverterObject::wrap(converter)),
        )
    }

    pub fn converter_parameter(binding: &DependencyObject) -> Value {
        binding.get_value(prop(PROP_BINDING_CONVERTERPARAMETER))
    }

    pub fn set_converter_parameter(
        binding: &DependencyObject,
        parameter: Value,
    ) -> Result<(), PropertyError> {
        binding.set_value(prop(PROP_BINDING_CONVERTERPARAMETER), parameter)
    }

    pub fn converter_language(binding: &DependencyObject) -> Rc<str> {
        match binding.get_value(prop(PROP_BINDING_CONVERTERLANGUAGE)) {
            Value::Str(language) => language,
            _ => Rc::from(""),
        }
    }

    pub fn set_converter_language(
        binding: &DependencyObject,
        language: &str,
    ) -> Result<(), PropertyError> {
        binding.set_value(prop(PROP_BINDING_CONVERTERLANGUAGE), Value::Str(Rc::from(language)))
    }

    /// `Binding.FallbackValue`, or `None` when unset/null.
    pub fn fallback_value(binding: &DependencyObject) -> Option<Value> {
        non_null(binding.get_value(prop(PROP_BINDING_FALLBACKVALUE)))
    }

    pub fn set_fallback_value(binding: &DependencyObject, value: Value) -> Result<(), PropertyError> {
        binding.set_value(prop(PROP_BINDING_FALLBACKVALUE), value)
    }

    /// `Binding.TargetNullValue`, or `None` when unset/null.
    pub fn target_null_value(binding: &DependencyObject) -> Option<Value> {
        non_null(binding.get_value(prop(PROP_BINDING_TARGETNULLVALUE)))
    }

    pub fn set_target_null_value(
        binding: &DependencyObject,
        value: Value,
    ) -> Result<(), PropertyError> {
        binding.set_value(prop(PROP_BINDING_TARGETNULLVALUE), value)
    }
}
