//! `{Binding}` on real elements (BIND-01): DataContext propagation through panels and borders,
//! DataContext bindings that feed the inherited value, and activation on live Enter.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/BindingExpression_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Binder.cs
//!
//! Ported rows (these inventories are cited by `border.rs` and `tests/inheritance.rs`):
//! `Given_Border.Check_DataContext_Propagation` and
//! `Given_DependencyProperty.DataContext.When_DataContext_Binding{,_Two_Levels}`. Uno's
//! `MyObject.InnerObject` chain is a `Border.Child` chain (the tree link that carries
//! inheritance here); the anonymous `new { a = 42 }` objects are Rust view-models.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr;
use std::rc::Rc;

use uno_base::Strong;
use uno_binding::{
    BindableObject, Binding, ExternalObjectReference, PropertyChangeFn, SourceError, set_binding,
};
use uno_dispatch::DispatcherQueue;
use uno_element::{Border, ContentRoot, Grid, Panel, TextBlock, UIElementCollection};
use uno_host::HostCallbacks;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_TEXTBLOCK_TEXT};
use uno_props::{DependencyObject, Value};

extern "C" fn noop(_: *mut c_void) {}

fn queue() -> DispatcherQueue {
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    })
}

fn data_context() -> PropertyIndex {
    PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)
}

/// A read-only CLR-style object (`new { a = 42 }`, `MyContext`): fixed fields, no
/// notifications.
struct Anonymous {
    fields: RefCell<BTreeMap<&'static str, Value>>,
}

impl Anonymous {
    fn value(fields: &[(&'static str, Value)]) -> Value {
        let object = Rc::new(Anonymous {
            fields: RefCell::new(fields.iter().cloned().collect()),
        });
        Value::Object(ExternalObjectReference::wrap(object))
    }
}

impl BindableObject for Anonymous {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        Ok(self.fields.borrow().get(name).cloned())
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}
}

fn chain(levels: usize) -> Vec<Strong<DependencyObject>> {
    let nodes: Vec<Strong<DependencyObject>> = (0..levels).map(|_| Border::create()).collect();
    for pair in nodes.windows(2) {
        Border::set_child(&pair[0], Some(&pair[1])).unwrap();
    }
    nodes
}

#[test]
fn check_data_context_propagation() {
    let _queue = queue();
    let tb = TextBlock::create();
    let text = PropertyIndex(PROP_TEXTBLOCK_TEXT);
    set_binding(&tb, text, &Binding::with_path("TestText"));
    let sut = Border::create();
    Border::set_child(&sut, Some(&tb)).unwrap();

    let root = Grid::create();
    root.set_value(data_context(), Anonymous::value(&[("TestText", Value::Str(Rc::from("Vampire squid")))]))
        .unwrap();
    let children = Panel::children(&root).expect("grid children");
    UIElementCollection::append(&children, Value::Object(sut.clone())).unwrap();

    let content_root = ContentRoot::new();
    content_root.set_root_visual(Some(root.clone())).unwrap();
    assert_eq!(tb.get_value(text), Value::Str(Rc::from("Vampire squid")));
}

#[test]
fn when_data_context_binding() {
    let nodes = chain(3);
    let (sut, level1, level2) = (&nodes[0], &nodes[1], &nodes[2]);
    let dc = Anonymous::value(&[("a", Value::I32(42))]);
    sut.set_value(data_context(), dc.clone()).unwrap();
    assert_eq!(level1.get_value(data_context()), dc);
    assert_eq!(level2.get_value(data_context()), dc);

    set_binding(level1, data_context(), &Binding::with_path("a"));
    assert_eq!(level1.get_value(data_context()), Value::I32(42));
    assert_eq!(level2.get_value(data_context()), Value::I32(42));

    sut.set_value(data_context(), Value::Null).unwrap();
    assert_eq!(level1.get_value(data_context()), Value::Null);
    assert_eq!(level2.get_value(data_context()), Value::Null);
}

#[test]
fn when_data_context_binding_two_levels() {
    let nodes = chain(4);
    let (sut, level1, level2, level3) = (&nodes[0], &nodes[1], &nodes[2], &nodes[3]);
    let dca = Anonymous::value(&[("b", Value::I32(42))]);
    let dc = Anonymous::value(&[("a", dca.clone())]);
    sut.set_value(data_context(), dc.clone()).unwrap();
    for level in [level1, level2, level3] {
        assert_eq!(level.get_value(data_context()), dc);
    }

    set_binding(level1, data_context(), &Binding::with_path("a"));
    for level in [level1, level2, level3] {
        assert_eq!(level.get_value(data_context()), dca);
    }

    set_binding(level2, data_context(), &Binding::with_path("b"));
    assert_eq!(level1.get_value(data_context()), dca);
    assert_eq!(level2.get_value(data_context()), Value::I32(42));
    assert_eq!(level3.get_value(data_context()), Value::I32(42));

    sut.set_value(data_context(), Value::Null).unwrap();
    for level in [level1, level2, level3] {
        assert_eq!(level.get_value(data_context()), Value::Null);
    }
}
