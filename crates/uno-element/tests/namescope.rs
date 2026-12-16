//! Name scopes and `FrameworkElement::find_name` (TREE-02). Names are registered through the
//! namescope API because there is no XAML loader yet (Phase 6).

use uno_base::{Strong, live_objects};
use uno_element::{Canvas, FrameworkElement, Panel, UIElementCollection, UserControl, register_name};
use uno_props::{DependencyObject, Value};

fn append(parent: &Strong<DependencyObject>, child: Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child)).expect("append child");
}

#[test]
fn tracer_page_scope_resolves_from_descendant() {
    let baseline = live_objects();
    let page = UserControl::create();
    let middle = Canvas::create();
    let leaf = Canvas::create();
    UserControl::set_content(&page, Value::Object(middle.clone())).unwrap();
    append(&middle, leaf.clone());

    register_name(&page, "leaf", &leaf).unwrap();

    let found = FrameworkElement::find_name(&middle, "leaf").expect("found from middle canvas");
    assert!(found.ptr_eq(&leaf));
    let from_leaf = FrameworkElement::find_name(&leaf, "leaf").expect("found from leaf");
    assert!(from_leaf.ptr_eq(&leaf));
    assert!(FrameworkElement::find_name(&middle, "nope").is_none());
    assert!(FrameworkElement::find_name(&middle, "").is_none());
    let from_page = FrameworkElement::find_name(&page, "leaf").expect("found from owner");
    assert!(from_page.ptr_eq(&leaf));

    drop(from_page);
    drop(from_leaf);
    drop(found);
    drop(leaf);
    drop(middle);
    drop(page);
    assert_eq!(live_objects(), baseline, "weak registrations free the tree");
}
