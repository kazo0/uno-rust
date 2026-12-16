//! Property inheritance along the element tree (OBJM-05): the same-DP lazy walk, the
//! cross-DP text-formatting family, and the RequestedTheme theme walk.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/common/InheritedProperties.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/common/TextFormatting.cpp
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/Theming.cpp
//!
//! WinUI's three inheritance mechanisms (RESEARCH Pitfall 3) each have their own test group:
//! the same-DP walk (`GetValueInherited`, PropertySystem.cpp:858), the text-formatting family
//! (`GetCorrespondingInheritedProperty`, InheritedProperties.cpp:502), and the theme walk
//! (`NotifyThemeChanged`, Theming.cpp:110).

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;

use uno_base::Strong;
use uno_element::{Canvas, Panel, UIElementCollection};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::PROP_FRAMEWORKELEMENT_DATACONTEXT;
use uno_props::{DependencyObject, PropertyChange, Value};

thread_local! {
    static LEAF_CHANGES: RefCell<Vec<(Value, Value)>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_leaf_change(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    let change = unsafe { &*change };
    LEAF_CHANGES.with(|log| {
        log.borrow_mut()
            .push((change.old_value.clone(), change.new_value.clone()))
    });
}

fn take_leaf_changes() -> Vec<(Value, Value)> {
    LEAF_CHANGES.with(|log| log.borrow_mut().drain(..).collect())
}

fn append(parent: &Strong<DependencyObject>, child: Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child)).expect("append child");
}

fn text(value: &str) -> Value {
    Value::Str(value.into())
}

// --- Task 1 tracer: DataContext inherited down the tree and change propagation -----------

#[test]
fn tracer_data_context_set_on_root_is_effective_on_grandchild_and_notifies() {
    let _ = take_leaf_changes();
    let root = Canvas::create();
    let middle = Canvas::create();
    let leaf = Canvas::create();
    append(&root, middle.clone());
    append(&middle, leaf.clone());

    let data_context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    leaf.register_property_changed_callback(data_context, record_leaf_change, ptr::null_mut());
    assert_eq!(leaf.get_value(data_context), Value::Null);

    // Root value: the grandchild reads it and its observer fires once.
    root.set_value(data_context, text("root")).unwrap();
    assert_eq!(leaf.get_value(data_context), text("root"));
    assert_eq!(take_leaf_changes(), vec![(Value::Null, text("root"))]);

    // A local value on the middle shadows the root for the grandchild.
    middle.set_value(data_context, text("middle")).unwrap();
    assert_eq!(leaf.get_value(data_context), text("middle"));
    assert_eq!(take_leaf_changes(), vec![(text("root"), text("middle"))]);

    // Clearing the middle's local value falls back to the root's.
    middle.clear_value(data_context).unwrap();
    assert_eq!(leaf.get_value(data_context), text("root"));
    assert_eq!(take_leaf_changes(), vec![(text("middle"), text("root"))]);
}
