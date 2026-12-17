//! Property expression map (F-1): attach/detach semantics of the per-object expression map.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!     (`UpdateEffectiveValue` -> `ClearThemeResource`, :1893-1894)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Store.cs

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{TYPE_UIELEMENT, VALUE_KIND_F64};
use uno_props::{
    ClassVTable, DependencyObject, DependencyProperty, PropertyExpression, PropertyMetadata,
    Theme, Value, expression,
};

thread_local! {
    static TYPE_COUNTER: Cell<u32> = const { Cell::new(0) };
}

static EMPTY_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_UIELEMENT),
    ..ClassVTable::EMPTY
};

fn new_test_type(prefix: &str) -> TypeIndex {
    let n = TYPE_COUNTER.with(|c| {
        let v = c.get();
        c.set(v + 1);
        v
    });
    register_type(
        &format!("Uno.Props.ExpressionTests.{prefix}.{n}"),
        TypeIndex(TYPE_UIELEMENT),
    )
    .expect("dynamic type name is unique")
}

fn custom_f64(prefix: &str) -> (Strong<DependencyObject>, PropertyIndex) {
    let ty = new_test_type(prefix);
    let p = DependencyProperty::register(
        ty,
        "Value",
        VALUE_KIND_F64,
        PropertyMetadata {
            default: Value::F64(0.0),
            ..PropertyMetadata::default()
        },
        0,
    )
    .unwrap();
    (DependencyObject::with_type(ty, &EMPTY_VTABLE), p)
}

#[derive(Default)]
struct TestExpression {
    detached: Cell<u32>,
    own_write: Cell<bool>,
    entered: Cell<u32>,
    left: Cell<u32>,
    themes: RefCell<Vec<Theme>>,
}

impl PropertyExpression for TestExpression {
    fn on_detach(&self) {
        self.detached.set(self.detached.get() + 1);
    }
    fn on_theme_changed(&self, theme: Theme) {
        self.themes.borrow_mut().push(theme);
    }
    fn on_enter(&self) {
        self.entered.set(self.entered.get() + 1);
    }
    fn on_leave(&self) {
        self.left.set(self.left.get() + 1);
    }
    fn is_own_write(&self) -> bool {
        self.own_write.get()
    }
}

fn attach(
    object: &DependencyObject,
    property: PropertyIndex,
) -> (Rc<TestExpression>, Rc<dyn PropertyExpression>) {
    let concrete = Rc::new(TestExpression::default());
    let erased: Rc<dyn PropertyExpression> = concrete.clone();
    object.set_expression(property, erased.clone());
    (concrete, erased)
}

#[test]
fn local_set_detaches_expression() {
    let (object, property) = custom_f64("local_set");
    let (concrete, _erased) = attach(&object, property);
    assert!(object.has_expression(property));

    object.set_value(property, Value::F64(1.0)).unwrap();

    assert_eq!(concrete.detached.get(), 1, "on_detach runs once on a local set");
    assert!(!object.has_expression(property), "expression is removed");
    assert_eq!(object.get_value(property), Value::F64(1.0));
}

#[test]
fn own_write_does_not_detach_expression() {
    let (object, property) = custom_f64("own_write");
    let (concrete, _erased) = attach(&object, property);
    concrete.own_write.set(true);

    object.set_value(property, Value::F64(2.0)).unwrap();

    assert_eq!(concrete.detached.get(), 0, "the expression's own write keeps it attached");
    assert!(object.has_expression(property));
    assert_eq!(object.get_value(property), Value::F64(2.0));

    // An external write afterwards detaches it.
    concrete.own_write.set(false);
    object.set_value(property, Value::F64(3.0)).unwrap();
    assert_eq!(concrete.detached.get(), 1);
    assert!(!object.has_expression(property));
}

#[test]
fn clear_value_detaches_expression() {
    let (object, property) = custom_f64("clear");
    let (concrete, _erased) = attach(&object, property);

    object.clear_value(property).unwrap();

    assert_eq!(concrete.detached.get(), 1, "clear detaches the expression");
    assert!(!object.has_expression(property));
}

#[test]
fn template_bound_set_does_not_detach_expression() {
    let (object, property) = custom_f64("template_bound");
    let (concrete, _erased) = attach(&object, property);

    object.set_template_bound(property, Value::F64(5.0)).unwrap();

    assert_eq!(concrete.detached.get(), 0);
    assert!(object.has_expression(property));
}

#[test]
fn expression_lifecycle_hooks_fire_from_snapshots() {
    let (object, property) = custom_f64("lifecycle");
    let (concrete, _erased) = attach(&object, property);

    expression::on_enter_all(&object);
    expression::on_leave_all(&object);
    expression::on_theme_changed_all(&object, Theme::Dark);

    assert_eq!(concrete.entered.get(), 1);
    assert_eq!(concrete.left.get(), 1);
    assert_eq!(*concrete.themes.borrow(), vec![Theme::Dark]);
    assert_eq!(object.expression_count(), 1);
}
