//! Ported Uno binder suites (BIND-01): TwoWay, converters, TargetNullValue, indexer bindings
//! and path writes, all code-built.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BindingExpression_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Binder.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_Binder.TwoWay.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_Binder.Converter.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_Binder.TargetNullValue.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_Binder.Indexer.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/BinderTests/Given_BindingPath.cs
//!
//! Uno's `MyDP` is a runtime-registered dependency-object type with custom properties; Uno's
//! CLR view-models and indexer classes are Rust `BindableObject` implementations; `Grid.Tag`
//! and `TextBlock.Text` targets are custom properties on a runtime `FrameworkElement` subtype
//! (`Tag` is the real `FrameworkElement.Tag`). `When_TwoWay_And_ConvertBack_Normal_xBind` is
//! `x:Bind` (Phase 9); the two `BindingPath` animation-precedence rows test Uno's internal
//! `BindingPath(forAnimations)` write mode, which the port does not have (storyboards write
//! through `set_animated_value`, 04-06).

mod common;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_TAG, TYPE_DEPENDENCYOBJECT};
use uno_props::events::{add_handler_record, remove_handler_record};
use uno_props::{
    ClassVTable, CollectionSource, DependencyObject, PropertyChange, RoutedEventArgs, Value, VectorChangedFn, namescope,
};
use uno_styling::{Application, DebugSettings};

use uno_binding::{
    BindableObject, Binding, BindingMode, BindingOperations, IndexKey, PropertyChangeFn,
    PropertyPathListener, RelativeSource, RelativeSourceMode, SourceError, ValueConverter, binding_failed_message,
    set_binding,
};

use common::{
    ViewModel, dependency_object_type, double_property, framework_element, instance,
    int_property, object_property, string_property, text,
};

fn data_context() -> PropertyIndex {
    PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)
}

fn tag() -> PropertyIndex {
    PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)
}

// --- Converters ------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum ConvertMode {
    /// Returns the value unchanged (`IdentityConverter`, `LanguageRecordingConverter`).
    Identity,
    /// `int + 1` both ways (`IncrementConverter`).
    Increment,
    /// double -> "$0.00"; text -> double (`StringToDoubleConverter`).
    Currency,
    /// Null becomes a fixed string (`NeverNullConverter`).
    NeverNull,
    /// Returns `DependencyProperty.UnsetValue`.
    Unset,
    /// Enum <-> member name (`EnumStringConverter`, `TestEnum { Hello, World }`).
    EnumName,
}

struct TestConverter {
    mode: Cell<ConvertMode>,
    convert_count: Cell<u32>,
    convert_back_count: Cell<u32>,
    convert_language: RefCell<Option<String>>,
    convert_back_language: RefCell<Option<String>>,
}

const NEVER_NULL: &str = "converted from null";

impl TestConverter {
    fn new(mode: ConvertMode) -> Rc<Self> {
        Rc::new(TestConverter {
            mode: Cell::new(mode),
            convert_count: Cell::new(0),
            convert_back_count: Cell::new(0),
            convert_language: RefCell::new(None),
            convert_back_language: RefCell::new(None),
        })
    }
}

impl ValueConverter for TestConverter {
    fn convert(
        &self,
        value: &Value,
        _target_type: TypeIndex,
        _parameter: &Value,
        language: &str,
    ) -> Result<Option<Value>, String> {
        self.convert_count.set(self.convert_count.get() + 1);
        *self.convert_language.borrow_mut() = Some(language.to_string());
        Ok(Some(match (self.mode.get(), value) {
            (ConvertMode::Increment, Value::I32(i)) => Value::I32(i + 1),
            (ConvertMode::Currency, Value::F64(d)) => text(&format!("${d:.2}")),
            (ConvertMode::NeverNull, Value::Null) => text(NEVER_NULL),
            (ConvertMode::Unset, _) => return Ok(None),
            (ConvertMode::EnumName, Value::Enum(0)) => text("Hello"),
            (ConvertMode::EnumName, Value::Enum(_)) => text("World"),
            (_, value) => value.clone(),
        }))
    }

    fn convert_back(
        &self,
        value: &Value,
        _target_type: TypeIndex,
        _parameter: &Value,
        language: &str,
    ) -> Result<Option<Value>, String> {
        self.convert_back_count.set(self.convert_back_count.get() + 1);
        *self.convert_back_language.borrow_mut() = Some(language.to_string());
        Ok(Some(match (self.mode.get(), value) {
            (ConvertMode::Increment, Value::I32(i)) => Value::I32(i + 1),
            (ConvertMode::Currency, Value::Str(s)) => Value::F64(s.parse().unwrap_or(0.0)),
            (ConvertMode::Currency, _) => Value::F64(0.0),
            (ConvertMode::EnumName, Value::Str(s)) if &**s == "World" => Value::Enum(1),
            (ConvertMode::EnumName, Value::Str(_)) => Value::Enum(0),
            (_, value) => value.clone(),
        }))
    }
}

/// Uno's `MyDP`: `MyInt`, `MyString`, `MyDouble`.
struct MyDp {
    ty: TypeIndex,
    my_int: PropertyIndex,
    my_string: PropertyIndex,
    my_double: PropertyIndex,
}

fn my_dp(name: &str) -> MyDp {
    let ty = dependency_object_type(name);
    MyDp {
        ty,
        my_int: int_property(ty, "MyInt"),
        my_string: string_property(ty, "MyString"),
        my_double: double_property(ty, "MyDouble"),
    }
}

fn source_binding(
    source: &Strong<DependencyObject>,
    path: &str,
    mode: BindingMode,
) -> Strong<DependencyObject> {
    let binding = Binding::with_path(path);
    Binding::set_source(&binding, Value::Object(source.clone())).unwrap();
    Binding::set_mode(&binding, mode).unwrap();
    binding
}

// --- Given_Binder.TwoWay ---------------------------------------------------------------------

#[test]
fn when_two_way_and_convert_back() {
    let types = my_dp("Uno.Binder.Tests.TwoWay.ConvertBack");
    let (dp1, dp2) = (instance(types.ty), instance(types.ty));
    let conv = TestConverter::new(ConvertMode::Increment);
    let binding = source_binding(&dp1, "MyInt", BindingMode::TwoWay);
    Binding::set_converter(&binding, conv.clone()).unwrap();

    BindingOperations::set_binding(&dp2, types.my_int, &binding);
    assert_eq!(dp2.get_value(types.my_int), Value::I32(1));
    assert_eq!((conv.convert_count.get(), conv.convert_back_count.get()), (1, 0));

    dp2.set_value(types.my_int, Value::I32(7)).unwrap();
    assert_eq!(dp2.get_value(types.my_int), Value::I32(7));
    assert_eq!(dp1.get_value(types.my_int), Value::I32(8));
    assert_eq!((conv.convert_count.get(), conv.convert_back_count.get()), (1, 1));

    dp1.set_value(types.my_int, Value::I32(19)).unwrap();
    assert_eq!(dp1.get_value(types.my_int), Value::I32(19));
    assert_eq!(dp2.get_value(types.my_int), Value::I32(20));
    assert_eq!((conv.convert_count.get(), conv.convert_back_count.get()), (2, 1));
}

#[test]
fn when_two_way_and_convert_back_normal_binding() {
    let types = my_dp("Uno.Binder.Tests.TwoWay.Normal");
    let (dp1, dp2) = (instance(types.ty), instance(types.ty));
    let conv = TestConverter::new(ConvertMode::Currency);
    let binding = source_binding(&dp1, "MyDouble", BindingMode::TwoWay);
    Binding::set_converter(&binding, conv.clone()).unwrap();

    BindingOperations::set_binding(&dp2, types.my_string, &binding);
    assert_eq!(dp2.get_value(types.my_string), text("$0.00"));
    assert_eq!((conv.convert_count.get(), conv.convert_back_count.get()), (1, 0));

    // The source write's notification is ignored while the binding writes the source.
    dp2.set_value(types.my_string, text("42")).unwrap();
    assert_eq!(dp2.get_value(types.my_string), text("42"));
    assert_eq!(dp1.get_value(types.my_double), Value::F64(42.0));
    assert_eq!((conv.convert_count.get(), conv.convert_back_count.get()), (1, 1));
}

thread_local! {
    static CALLBACKS: Cell<u32> = const { Cell::new(0) };
    static SENDER: RefCell<Option<(Strong<DependencyObject>, PropertyIndex)>> =
        const { RefCell::new(None) };
}

fn register_sender(object: &Strong<DependencyObject>, property: PropertyIndex) {
    SENDER.with(|cell| *cell.borrow_mut() = Some((object.clone(), property)));
    CALLBACKS.with(|c| c.set(0));
}

fn sender() -> (Strong<DependencyObject>, PropertyIndex) {
    SENDER.with(|cell| cell.borrow().clone()).expect("sender registered")
}

extern "C" fn force_42(_: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    CALLBACKS.with(|c| c.set(c.get() + 1));
    let (object, property) = sender();
    object.set_value(property, Value::I32(42)).unwrap();
}

extern "C" fn increment_to_42(_: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    CALLBACKS.with(|c| c.set(c.get() + 1));
    let (object, property) = sender();
    if let Value::I32(value) = object.get_value(property)
        && value < 42
    {
        object.set_value(property, Value::I32(value + 1)).unwrap();
    }
}

#[test]
fn when_modified_from_callback() {
    let types = my_dp("Uno.Binder.Tests.TwoWay.Callback");
    let dp = instance(types.ty);
    register_sender(&dp, types.my_int);
    dp.register_property_changed_callback(types.my_int, force_42, ptr::null_mut());
    dp.set_value(types.my_int, Value::I32(11)).unwrap();
    assert_eq!(dp.get_value(types.my_int), Value::I32(42));
    assert_eq!(CALLBACKS.with(Cell::get), 2);
}

#[test]
fn when_modified_from_callback_repeated() {
    let types = my_dp("Uno.Binder.Tests.TwoWay.Repeated");
    let dp = instance(types.ty);
    register_sender(&dp, types.my_int);
    dp.register_property_changed_callback(types.my_int, increment_to_42, ptr::null_mut());
    dp.set_value(types.my_int, Value::I32(11)).unwrap();
    assert_eq!(dp.get_value(types.my_int), Value::I32(42));
    assert_eq!(CALLBACKS.with(Cell::get), 32);
}

#[test]
fn when_modified_from_callback_and_two_way() {
    let types = my_dp("Uno.Binder.Tests.TwoWay.CallbackTwoWay");
    let (dp1, dp2) = (instance(types.ty), instance(types.ty));
    BindingOperations::set_binding(
        &dp2,
        types.my_int,
        &source_binding(&dp1, "MyInt", BindingMode::TwoWay),
    );
    register_sender(&dp1, types.my_int);
    dp1.register_property_changed_callback(types.my_int, force_42, ptr::null_mut());

    dp2.set_value(types.my_int, Value::I32(11)).unwrap();
    assert_eq!(dp1.get_value(types.my_int), Value::I32(42));
    assert_eq!(dp2.get_value(types.my_int), Value::I32(11));
    assert_eq!(CALLBACKS.with(Cell::get), 2);
}

#[test]
fn when_two_way_binding_overwritten() {
    let (slider, ty) = framework_element("Uno.Binder.Tests.TwoWay.Slider");
    let value = double_property(ty, "Value");
    let old_dc = ViewModel::new();
    old_dc.set_field("MyValue", Value::I32(3));
    let new_dc = ViewModel::new();
    new_dc.set_field("MyValue", Value::I32(7));

    let binding = Binding::with_path("MyValue");
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    Binding::set_source(&binding, old_dc.wrap()).unwrap();
    set_binding(&slider, value, &binding);
    assert_eq!(slider.get_value(value), Value::F64(3.0));

    // Should remove the previous binding.
    let binding = Binding::with_path("MyValue");
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    Binding::set_source(&binding, new_dc.wrap()).unwrap();
    set_binding(&slider, value, &binding);
    assert_eq!(slider.get_value(value), Value::F64(7.0));
    assert_eq!(old_dc.field("MyValue"), Some(Value::I32(3)));
    assert_eq!(new_dc.field("MyValue"), Some(Value::I32(7)));

    slider.set_value(value, Value::F64(12.0)).unwrap();
    assert_eq!(old_dc.field("MyValue"), Some(Value::I32(3)));
    // A CLR source has no declared type here, so the double arrives as is.
    assert_eq!(new_dc.field("MyValue"), Some(Value::F64(12.0)));
}

// --- Given_Binder.Converter ------------------------------------------------------------------

#[test]
fn when_converter_returns_unset_value() {
    let (sut, ty) = framework_element("Uno.Binder.Tests.Converter.Unset");
    let my_property = string_property(ty, "MyProperty");
    let conv = TestConverter::new(ConvertMode::Identity);
    let binding = Binding::with_path(".");
    Binding::set_converter(&binding, conv.clone()).unwrap();
    Binding::set_fallback_value(&binding, text("fallback value")).unwrap();
    Binding::set_target_null_value(&binding, text("null value")).unwrap();
    set_binding(&sut, my_property, &binding);

    sut.set_value(data_context(), text("hello")).unwrap();
    assert_eq!(sut.get_value(my_property), text("hello"));

    conv.mode.set(ConvertMode::Unset);
    sut.set_value(data_context(), text("hello 3")).unwrap();
    assert_eq!(sut.get_value(my_property), text("fallback value"));
}

#[test]
fn when_two_way_with_enum() {
    let (sut, ty) = framework_element("Uno.Binder.Tests.Converter.Enum");
    let my_property = string_property(ty, "MyProperty");
    let binding = Binding::with_path("Value");
    Binding::set_converter(&binding, TestConverter::new(ConvertMode::EnumName)).unwrap();
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    set_binding(&sut, my_property, &binding);

    let source = ViewModel::new();
    source.set_field("Value", Value::Enum(0));
    sut.set_value(data_context(), source.wrap()).unwrap();
    assert_eq!(sut.get_value(my_property), text("Hello"));

    sut.set_value(my_property, text("World")).unwrap();
    assert_eq!(source.field("Value"), Some(Value::Enum(1)));
}

fn assert_converter_language(expected: &str, set_language: bool, name: &str) {
    let (sut, ty) = framework_element(name);
    let my_property = string_property(ty, "MyProperty");
    let conv = TestConverter::new(ConvertMode::Identity);
    let source = ViewModel::new();
    source.set_field("Value", text("hello"));
    let binding = Binding::with_path("Value");
    Binding::set_converter(&binding, conv.clone()).unwrap();
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    if set_language {
        Binding::set_converter_language(&binding, expected).unwrap();
    }
    set_binding(&sut, my_property, &binding);
    sut.set_value(data_context(), source.wrap()).unwrap();
    assert_eq!(conv.convert_language.borrow().as_deref(), Some(expected));

    sut.set_value(my_property, text("world")).unwrap();
    assert_eq!(conv.convert_back_language.borrow().as_deref(), Some(expected));
    assert_eq!(source.field("Value"), Some(text("world")));
}

#[test]
fn when_converter_language_is_set() {
    assert_converter_language("de-DE-x-uno-25250", true, "Uno.Binder.Tests.Converter.LangSet");
}

#[test]
fn when_converter_language_is_not_set() {
    assert_converter_language("", false, "Uno.Binder.Tests.Converter.LangUnset");
}

// --- Given_Binder.TargetNullValue ------------------------------------------------------------

fn target_null_value_case(name: &str, path: &str, mode: ConvertMode) -> (Value, u32) {
    let (target, ty) = framework_element(name);
    let my_property = string_property(ty, "MyProperty");
    let vm = ViewModel::new();
    vm.set_field("NullValue", Value::Null);
    vm.set_field("NotNullValue", text("hello"));
    target.set_value(data_context(), vm.wrap()).unwrap();
    let conv = TestConverter::new(mode);
    let binding = Binding::with_path(path);
    Binding::set_converter(&binding, conv.clone()).unwrap();
    Binding::set_target_null_value(&binding, text("this is the targetNullValue")).unwrap();
    set_binding(&target, my_property, &binding);
    (target.get_value(my_property), conv.convert_count.get())
}

#[test]
fn when_converted_value_not_null() {
    let (value, count) =
        target_null_value_case("Uno.Binder.Tests.Tnv.NotNull", "NotNullValue", ConvertMode::Identity);
    assert_eq!(value, text("hello"));
    assert_eq!(count, 1);
}

#[test]
fn when_converted_value_null() {
    let (value, count) =
        target_null_value_case("Uno.Binder.Tests.Tnv.Null", "NullValue", ConvertMode::Identity);
    assert_eq!(value, text("this is the targetNullValue"));
    assert_eq!(count, 2, "the converter also converts TargetNullValue itself");
}

#[test]
fn when_value_null_converted_value_not_null() {
    let (value, count) =
        target_null_value_case("Uno.Binder.Tests.Tnv.NeverNull", "NullValue", ConvertMode::NeverNull);
    assert_eq!(value, text(NEVER_NULL), "TargetNullValue applies to the converted value only");
    assert_eq!(count, 1);
}

// --- Given_Binder.Indexer --------------------------------------------------------------------

/// A CLR-style indexer class: which C# indexer overloads it declares and what they store.
#[derive(Clone, Copy, PartialEq)]
enum IndexerKind {
    /// `int this[int]` get/set (`TestIntegerIndexer`).
    Int,
    /// `string this[string v] { set => v + value }` (`TestStringIndexer`).
    Str,
    /// Both of the above (`TestIntStringIndexer`).
    IntStr,
    /// `string this[object i] { set => value + i }` (`TestObjectIndexer`).
    Obj,
    /// `int this[int]` + `string this[object]` (`TestIntObjectIndexer`).
    IntObj,
    /// Read-only `string this[object i] => i + "1"` (`TestObjectIndexer_Readonly`).
    ObjReadOnly,
    /// Read-only `int this[int] => i + 1` + `string this[object]` (`TestIntObjectIndexer_Readonly`).
    IntObjReadOnly,
}

struct Indexer {
    kind: IndexerKind,
    int_value: Cell<i32>,
    string_value: RefCell<Option<String>>,
}

impl Indexer {
    fn new(kind: IndexerKind) -> Rc<Self> {
        Rc::new(Indexer { kind, int_value: Cell::new(0), string_value: RefCell::new(None) })
    }

    fn has_int(&self) -> bool {
        matches!(
            self.kind,
            IndexerKind::Int | IndexerKind::IntStr | IndexerKind::IntObj | IndexerKind::IntObjReadOnly
        )
    }

    fn string_slot(&self) -> Value {
        self.string_value.borrow().as_deref().map_or(Value::Null, text)
    }
}

/// Resolves a path key the way Uno's indexer binding does: a numeric key uses `this[int]` when
/// declared, otherwise the key's text goes to `this[string]`/`this[object]`.
fn key_text(key: &IndexKey) -> String {
    match key {
        IndexKey::Int(i) => i.to_string(),
        IndexKey::String(s) => s.to_string(),
    }
}

impl BindableObject for Indexer {
    fn get(&self, _name: &str) -> Result<Option<Value>, SourceError> {
        Ok(None)
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}

    fn get_index(&self, key: &IndexKey) -> Result<Option<Value>, SourceError> {
        if let IndexKey::Int(i) = key
            && self.has_int()
        {
            return Ok(Some(match self.kind {
                IndexerKind::IntObjReadOnly => Value::I32(*i as i32 + 1),
                _ => Value::I32(self.int_value.get()),
            }));
        }
        Ok(match self.kind {
            IndexerKind::Int => None,
            IndexerKind::ObjReadOnly | IndexerKind::IntObjReadOnly => {
                Some(text(&format!("{}1", key_text(key))))
            }
            _ => Some(self.string_slot()),
        })
    }

    fn set_index(&self, key: &IndexKey, value: Value) -> Result<(), SourceError> {
        if let IndexKey::Int(_) = key
            && self.has_int()
        {
            let Value::I32(v) = value else {
                return Err(SourceError::InvalidValue);
            };
            self.int_value.set(v);
            return Ok(());
        }
        let value = match value {
            Value::Str(s) => s.to_string(),
            Value::I32(i) => i.to_string(),
            _ => return Err(SourceError::InvalidValue),
        };
        let stored = match self.kind {
            IndexerKind::Int | IndexerKind::ObjReadOnly | IndexerKind::IntObjReadOnly => {
                return Err(SourceError::Unsupported);
            }
            IndexerKind::Str | IndexerKind::IntStr => format!("{}{value}", key_text(key)),
            IndexerKind::Obj | IndexerKind::IntObj => format!("{value}{}", key_text(key)),
        };
        *self.string_value.borrow_mut() = Some(stored);
        Ok(())
    }
}

/// A `Grid` with `DataContext = ctx` and `Tag` bound to `path`.
fn grid_bound(name: &str, ctx: &Rc<Indexer>, path: &str, mode: BindingMode) -> Strong<DependencyObject> {
    let (grid, _) = framework_element(name);
    grid.set_value(data_context(), Value::Object(uno_binding::ExternalObjectReference::wrap(ctx.clone())))
        .unwrap();
    let binding = Binding::with_path(path);
    Binding::set_mode(&binding, mode).unwrap();
    set_binding(&grid, tag(), &binding);
    grid
}

/// A one-row, one-column `DataTable.DefaultView` (`MyColumn` = 42, typed int).
struct Row {
    cell: Cell<i32>,
}

impl BindableObject for Row {
    fn get(&self, _: &str) -> Result<Option<Value>, SourceError> {
        Ok(None)
    }
    fn set(&self, _: &str, _: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }
    fn subscribe(&self, _: &str, _: PropertyChangeFn, _: *mut c_void) -> u64 {
        0
    }
    fn unsubscribe(&self, _: &str, _: u64) {}
    fn get_index(&self, key: &IndexKey) -> Result<Option<Value>, SourceError> {
        Ok(match key {
            IndexKey::Int(0) => Some(Value::I32(self.cell.get())),
            IndexKey::String(name) if &**name == "MyColumn" => Some(Value::I32(self.cell.get())),
            _ => None,
        })
    }
    fn set_index(&self, key: &IndexKey, value: Value) -> Result<(), SourceError> {
        let column = matches!(key, IndexKey::Int(0))
            || matches!(key, IndexKey::String(name) if &**name == "MyColumn");
        if !column {
            return Err(SourceError::Unsupported);
        }
        // `DataRow` converts the assigned value to the column type.
        let parsed = match value {
            Value::I32(v) => v,
            Value::Str(s) => s.parse().map_err(|_| SourceError::InvalidValue)?,
            _ => return Err(SourceError::InvalidValue),
        };
        self.cell.set(parsed);
        Ok(())
    }
}

struct Table {
    row: Rc<Row>,
}

impl BindableObject for Table {
    fn get(&self, _: &str) -> Result<Option<Value>, SourceError> {
        Ok(None)
    }
    fn set(&self, _: &str, _: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }
    fn subscribe(&self, _: &str, _: PropertyChangeFn, _: *mut c_void) -> u64 {
        0
    }
    fn unsubscribe(&self, _: &str, _: u64) {}
    fn get_index(&self, key: &IndexKey) -> Result<Option<Value>, SourceError> {
        Ok(match key {
            IndexKey::Int(0) => {
                Some(Value::Object(uno_binding::ExternalObjectReference::wrap(self.row.clone())))
            }
            _ => None,
        })
    }
}

fn table() -> (Rc<Table>, Rc<Row>) {
    let row = Rc::new(Row { cell: Cell::new(42) });
    (Rc::new(Table { row: row.clone() }), row)
}

#[test]
fn when_binding_data_table_with_integer_indexer_and_two_way() {
    let (table, row) = table();
    let (sut, ty) = framework_element("Uno.Binder.Tests.Indexer.TableInt");
    let text_property = string_property(ty, "Text");
    sut.set_value(data_context(), Value::Object(uno_binding::ExternalObjectReference::wrap(table)))
        .unwrap();
    let binding = Binding::with_path("[0][0]");
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    set_binding(&sut, text_property, &binding);
    assert_eq!(sut.get_value(text_property), text("42"));

    sut.set_value(text_property, text("43")).unwrap();
    assert_eq!(row.cell.get(), 43);
}

#[test]
fn when_binding_data_table_with_string_indexer_and_two_way() {
    let (table, row) = table();
    let (sut, _) = framework_element("Uno.Binder.Tests.Indexer.TableString");
    sut.set_value(data_context(), Value::Object(uno_binding::ExternalObjectReference::wrap(table)))
        .unwrap();
    let binding = Binding::with_path("[0][MyColumn]");
    Binding::set_mode(&binding, BindingMode::TwoWay).unwrap();
    set_binding(&sut, tag(), &binding);
    assert_eq!(sut.get_value(tag()), Value::I32(42));

    sut.set_value(tag(), Value::I32(43)).unwrap();
    assert_eq!(row.cell.get(), 43);
}

#[test]
fn when_binding_test_object_indexer_readonly_and_integer() {
    let sut = grid_bound("Uno.Binder.Tests.Indexer.ObjRoInt", &Indexer::new(IndexerKind::ObjReadOnly), "[42]", BindingMode::OneWay);
    assert_eq!(sut.get_value(tag()), text("421"));
}

#[test]
fn when_binding_test_object_indexer_readonly_and_string() {
    let sut = grid_bound("Uno.Binder.Tests.Indexer.ObjRoStr", &Indexer::new(IndexerKind::ObjReadOnly), "[toto]", BindingMode::OneWay);
    assert_eq!(sut.get_value(tag()), text("toto1"));
}

#[test]
fn when_binding_test_int_object_indexer_readonly_and_integer() {
    let sut = grid_bound("Uno.Binder.Tests.Indexer.IntObjRoInt", &Indexer::new(IndexerKind::IntObjReadOnly), "[42]", BindingMode::OneWay);
    assert_eq!(sut.get_value(tag()), Value::I32(43));
}

#[test]
fn when_binding_test_int_object_indexer_readonly_and_string() {
    let sut = grid_bound("Uno.Binder.Tests.Indexer.IntObjRoStr", &Indexer::new(IndexerKind::IntObjReadOnly), "[toto]", BindingMode::OneWay);
    assert_eq!(sut.get_value(tag()), text("toto1"));
}

#[test]
fn when_binding_integer_only_indexer_two_way() {
    let ctx = Indexer::new(IndexerKind::Int);
    let sut = grid_bound("Uno.Binder.Tests.Indexer.IntTwoWay", &ctx, "[42]", BindingMode::TwoWay);
    assert_eq!(sut.get_value(tag()), Value::I32(0));
    sut.set_value(tag(), Value::I32(44)).unwrap();
    assert_eq!(ctx.int_value.get(), 44);
}

#[test]
fn when_binding_integer_only_indexer_and_invalid() {
    let ctx = Indexer::new(IndexerKind::Int);
    let sut = grid_bound("Uno.Binder.Tests.Indexer.IntInvalid", &ctx, "[toto]", BindingMode::TwoWay);
    assert_eq!(sut.get_value(tag()), Value::Null);
    sut.set_value(tag(), Value::I32(44)).unwrap();
    assert_eq!(ctx.int_value.get(), 0);
}

#[test]
fn when_binding_string_only_indexer_and_integer() {
    let ctx = Indexer::new(IndexerKind::Str);
    let sut = grid_bound("Uno.Binder.Tests.Indexer.StrInt", &ctx, "[42]", BindingMode::TwoWay);
    assert_eq!(sut.get_value(tag()), Value::Null);
    sut.set_value(tag(), text("43")).unwrap();
    assert_eq!(ctx.string_slot(), text("4243"));
}

#[test]
fn when_binding_string_only_indexer_and_string() {
    let ctx = Indexer::new(IndexerKind::Str);
    let sut = grid_bound("Uno.Binder.Tests.Indexer.StrStr", &ctx, "[toto]", BindingMode::TwoWay);
    assert_eq!(sut.get_value(tag()), Value::Null);
    sut.set_value(tag(), text("43")).unwrap();
    assert_eq!(ctx.string_slot(), text("toto43"));
}

#[test]
fn when_binding_test_int_string_indexer_and_integer() {
    let ctx = Indexer::new(IndexerKind::IntStr);
    let sut = grid_bound("Uno.Binder.Tests.Indexer.IntStrInt", &ctx, "[42]", BindingMode::TwoWay);
    assert_eq!(sut.get_value(tag()), Value::I32(0));
    sut.set_value(tag(), Value::I32(43)).unwrap();
    assert_eq!(ctx.int_value.get(), 43);
}

#[test]
fn when_binding_test_int_string_indexer_and_string() {
    let ctx = Indexer::new(IndexerKind::IntStr);
    let sut = grid_bound("Uno.Binder.Tests.Indexer.IntStrStr", &ctx, "[toto]", BindingMode::TwoWay);
    assert_eq!(sut.get_value(tag()), Value::Null);
    sut.set_value(tag(), text("43")).unwrap();
    assert_eq!(ctx.string_slot(), text("toto43"));
}

#[test]
fn when_binding_test_object_indexer_and_integer() {
    let ctx = Indexer::new(IndexerKind::Obj);
    let sut = grid_bound("Uno.Binder.Tests.Indexer.ObjInt", &ctx, "[42]", BindingMode::TwoWay);
    assert_eq!(sut.get_value(tag()), Value::Null);
    sut.set_value(tag(), text("43")).unwrap();
    assert_eq!(ctx.string_slot(), text("4342"));
}

#[test]
fn when_binding_test_object_indexer_and_string() {
    let ctx = Indexer::new(IndexerKind::Obj);
    let sut = grid_bound("Uno.Binder.Tests.Indexer.ObjStr", &ctx, "[toto]", BindingMode::TwoWay);
    assert_eq!(sut.get_value(tag()), Value::Null);
    sut.set_value(tag(), text("43")).unwrap();
    assert_eq!(ctx.string_slot(), text("43toto"));
}

#[test]
fn when_binding_test_int_object_indexer_and_integer() {
    let ctx = Indexer::new(IndexerKind::IntObj);
    let sut = grid_bound("Uno.Binder.Tests.Indexer.IntObjInt", &ctx, "[42]", BindingMode::TwoWay);
    assert_eq!(sut.get_value(tag()), Value::I32(0));
    sut.set_value(tag(), Value::I32(43)).unwrap();
    assert_eq!(ctx.int_value.get(), 43);
}

#[test]
fn when_binding_test_int_object_indexer_and_string() {
    let ctx = Indexer::new(IndexerKind::IntObj);
    let sut = grid_bound("Uno.Binder.Tests.Indexer.IntObjStr", &ctx, "[toto]", BindingMode::TwoWay);
    assert_eq!(sut.get_value(tag()), Value::Null);
    sut.set_value(tag(), text("43")).unwrap();
    assert_eq!(ctx.string_slot(), text("43toto"));
}

// --- Given_BindingPath -----------------------------------------------------------------------

fn noop_listener(_ctx: *mut c_void, _value: Option<&Value>) {}

#[test]
fn when_set_value_then_target_updated() {
    let ty = dependency_object_type("Uno.Binder.Tests.BindingPath.MyTarget");
    let value = string_property(ty, "Value");
    let target = instance(ty);
    target.set_value(value, text("__default__")).unwrap();
    let sut = PropertyPathListener::from_path("Value", noop_listener, ptr::null_mut()).unwrap();
    sut.start(uno_binding::BindingSource::from_object(&target));

    sut.set_value(text("42")).unwrap();
    assert_eq!(target.get_value(value), text("42"));
}

// --- Self and TemplatedParent sources are held weakly (261223-l6c) ----------------------------
// `BindingExpression::AttachToTarget`/`AttachToTemplatedParent` (BindingExpression_Partial.cpp:
// 667-740): "We do not want to have a ref-cycle".

fn relative_binding(mode: RelativeSourceMode, path: &str) -> Strong<DependencyObject> {
    let binding = Binding::with_path(path);
    Binding::set_relative_source(&binding, &RelativeSource::create(mode)).unwrap();
    binding
}

/// An observable one-item list on a dependency object.
#[derive(Default)]
struct OneItem {
    observers: RefCell<Vec<u64>>,
}

impl CollectionSource for OneItem {
    fn size(&self) -> u32 {
        1
    }
    fn get_at(&self, index: u32) -> Option<Value> {
        (index == 0).then(|| text("item"))
    }
    fn set_at(&self, _index: u32, _value: Value) -> bool {
        false
    }
    fn add_vector_changed(&self, _callback: VectorChangedFn, _ctx: *mut c_void) -> u64 {
        self.observers.borrow_mut().push(7);
        7
    }
    fn remove_vector_changed(&self, token: u64) {
        self.observers.borrow_mut().retain(|observer| *observer != token);
    }
}

fn one_item_hook(object: &DependencyObject) -> Option<Rc<dyn CollectionSource>> {
    object.class_data::<Rc<OneItem>, _>(|item| Rc::clone(item) as Rc<dyn CollectionSource>)
}

static ONE_ITEM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    collection: Some(one_item_hook),
    ..ClassVTable::EMPTY
};

#[test]
fn a_self_binding_does_not_keep_its_target_alive() {
    let dp = my_dp("Uno.Binder.Tests.Weak.SelfTarget");
    let mirror = string_property(dp.ty, "Mirror");
    let object = instance(dp.ty);
    object.set_value(dp.my_string, text("first")).unwrap();
    set_binding(&object, mirror, &relative_binding(RelativeSourceMode::Self_, "MyString"));
    object.set_value(dp.my_string, text("second")).unwrap();
    assert_eq!(object.get_value(mirror), text("second"));
    let weak = object.downgrade();
    drop(object);
    assert!(weak.upgrade().is_none(), "a property step");

    // An indexer step on the source itself subscribes to its `VectorChanged`.
    let list = DependencyObject::with_type(dp.ty, &ONE_ITEM_VTABLE);
    let item = Rc::new(OneItem::default());
    list.set_class_data(item.clone());
    set_binding(&list, mirror, &relative_binding(RelativeSourceMode::Self_, "[0]"));
    assert_eq!(list.get_value(mirror), text("item"));
    assert_eq!(item.observers.borrow().len(), 1);
    let weak = list.downgrade();
    drop(list);
    assert!(weak.upgrade().is_none(), "an indexer step");
}

/// The binding sits on a keyframe-like object that never enters a tree: it keeps following the
/// control, through an intermediate object too, and neither keeps the control alive nor breaks
/// when the control is gone first.
#[test]
fn a_templated_parent_binding_on_a_non_element_follows_and_releases_the_control() {
    let control_ty = dependency_object_type("Uno.Binder.Tests.Weak.Control");
    let width = int_property(control_ty, "Width");
    let settings = object_property(control_ty, "Settings");
    let settings_ty = dependency_object_type("Uno.Binder.Tests.Weak.Settings");
    let offset = int_property(settings_ty, "Offset");
    let frame = my_dp("Uno.Binder.Tests.Weak.KeyFrame");
    let other = int_property(frame.ty, "Other");
    let settings_with = |value: i32| {
        let object = instance(settings_ty);
        object.set_value(offset, Value::I32(value)).unwrap();
        object
    };

    let control = instance(control_ty);
    control.set_value(width, Value::I32(1)).unwrap();
    let first = settings_with(10);
    control.set_value(settings, Value::Object(first.clone())).unwrap();
    let key_frame = instance(frame.ty);
    namescope::set_templated_parent(&key_frame, &control);
    set_binding(&key_frame, frame.my_int, &relative_binding(RelativeSourceMode::TemplatedParent, "Width"));
    set_binding(&key_frame, other, &relative_binding(RelativeSourceMode::TemplatedParent, "Settings.Offset"));
    let read = || (key_frame.get_value(frame.my_int), key_frame.get_value(other));
    assert_eq!(read(), (Value::I32(1), Value::I32(10)));

    control.set_value(width, Value::I32(2)).unwrap();
    first.set_value(offset, Value::I32(20)).unwrap();
    assert_eq!(read(), (Value::I32(2), Value::I32(20)));
    let second = settings_with(30);
    control.set_value(settings, Value::Object(second.clone())).unwrap();
    assert_eq!(read(), (Value::I32(2), Value::I32(30)));

    let weak = control.downgrade();
    drop(control);
    assert!(weak.upgrade().is_none(), "the binding does not hold the control");
    // The intermediate object outlives the control: the path no longer resolves.
    second.set_value(offset, Value::I32(40)).unwrap();
    assert_eq!(read(), (Value::I32(2), Value::I32(0)));
}

thread_local! {
    static FAILURES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_binding_failed(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let message = binding_failed_message().map(|message| message.to_string()).unwrap_or_default();
    FAILURES.with(|failures| failures.borrow_mut().push(message));
}

/// `get_DataItem` unwraps the weak reference (BindingExpression_Partial.cpp:270-272).
#[test]
fn data_item_is_the_element_of_a_relative_source() {
    let dp = my_dp("Uno.Binder.Tests.Weak.DataItem");
    let any = object_property(dp.ty, "Any");
    let control = instance(dp.ty);
    let part = instance(dp.ty);
    namescope::set_templated_parent(&part, &control);
    for (mode, source) in [(RelativeSourceMode::Self_, &part), (RelativeSourceMode::TemplatedParent, &control)] {
        for path in ["MyString", ""] {
            // An empty path on Self would store the target in itself, which is the app's cycle.
            let property = if path.is_empty() { dp.my_int } else { any };
            let expression = set_binding(&part, property, &relative_binding(mode, path));
            assert_eq!(expression.data_item(), Some(Value::Object(source.clone())), "{mode:?} '{path}'");
        }
    }

    let _app = Application::current();
    let settings = Application::debug_settings();
    let token =
        add_handler_record(&settings, DebugSettings::BINDING_FAILED, record_binding_failed, ptr::null_mut(), None, false);
    set_binding(&part, any, &relative_binding(RelativeSourceMode::Self_, "Missing"));
    remove_handler_record(&settings, token);
    let failures = FAILURES.with(RefCell::take);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("DataItem='Uno.Binder.Tests.Weak.DataItem'"), "{}", failures[0]);
}

/// Every other source stays alive as long as the binding.
#[test]
fn a_data_context_or_source_only_the_binding_holds_stays_alive() {
    let vm = ViewModel::new();
    vm.set_field("Name", text("vm"));
    let dp = my_dp("Uno.Binder.Tests.Weak.Source");
    let object = instance(dp.ty);
    object.set_value(dp.my_string, text("dp")).unwrap();
    let (element, ty) = framework_element("Uno.Binder.Tests.Weak.Element");
    let (from_context, from_source) = (string_property(ty, "FromContext"), string_property(ty, "FromSource"));
    element.set_value(data_context(), vm.wrap()).unwrap();
    set_binding(&element, from_context, &Binding::with_path("Name"));
    set_binding(&element, from_source, &source_binding(&object, "MyString", BindingMode::OneWay));
    let (vm, object) = (Rc::downgrade(&vm), {
        let weak = object.downgrade();
        drop(object);
        weak
    });

    vm.upgrade().expect("the DataContext stays").set_field("Name", text("vm 2"));
    object.upgrade().expect("the Source stays").set_value(dp.my_string, text("dp 2")).unwrap();
    assert_eq!(element.get_value(from_context), text("vm 2"));
    assert_eq!(element.get_value(from_source), text("dp 2"));
}
