//! Element tree tests (TREE-01): activation by name, parent/child links, `UIElementCollection`
//! and `VisualTreeHelper`. Observer callbacks are `extern "C"` function pointers with
//! thread-local logs, never boxed closures (binary-size rule).

use std::cell::{Cell, RefCell};

use uno_base::{Strong, live_objects};
use uno_element::{
    Panel, UIElementCollection, VisualTreeHelper, activate,
};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_CANVAS;
use uno_props::{DependencyObject, Value};

thread_local! {
    static EVENTS: RefCell<Vec<(uno_element::CollectionChange, u32)>> =
        const { RefCell::new(Vec::new()) };
    static CURRENT_CHILD: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static PARENT_SEEN_IN_CALLBACK: Cell<bool> = const { Cell::new(false) };
}

#[test]
fn tracer_canvas_activate_add_child_parent_and_walk() {
    let baseline = live_objects();
    let root = activate("Microsoft.UI.Xaml.Controls.Canvas").expect("Canvas activates");
    assert_eq!(root.type_index(), TypeIndex(TYPE_CANVAS));

    let child = activate("Microsoft.UI.Xaml.Controls.Canvas").expect("second Canvas activates");
    assert!(!root.ptr_eq(&child));

    let children = Panel::children(&root).expect("Canvas has Children");
    assert_eq!(
        UIElementCollection::append(&children, Value::Object(child.clone())).unwrap(),
        0
    );
    assert!(child.parent().expect("parent set").ptr_eq(&root));
    assert_eq!(VisualTreeHelper::get_children_count(&root), 1);
    let got = VisualTreeHelper::get_child(&root, 0).expect("child 0");
    assert!(got.ptr_eq(&child));
    assert!(VisualTreeHelper::get_parent(&child).expect("parent").ptr_eq(&root));
    assert!(VisualTreeHelper::get_parent(&root).is_none());

    drop(got);
    drop(children);
    drop(child);
    drop(root);
    assert_eq!(live_objects(), baseline, "dropping the root releases the tree");
}
