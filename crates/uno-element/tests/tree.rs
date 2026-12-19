//! Element tree tests (TREE-01): activation by name, parent/child links, `UIElementCollection`
//! and `VisualTreeHelper`. Observer callbacks are `extern "C"` function pointers with
//! thread-local logs, never boxed closures (binary-size rule).

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr;

use uno_base::{Strong, live_objects};
use uno_element::{
    Canvas, CollectionChange, CollectionError, ContentControl, Panel, TextBlock, UIElementCollection,
    UserControl, VisualTreeHelper, activate,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_CONTENTCONTROL_CONTENT, PROP_PANEL_CHILDREN, PROP_USERCONTROL_CONTENT, TYPE_CANVAS,
};
use uno_props::{DependencyObject, PropertyError, Value};

thread_local! {
    static EVENTS: RefCell<Vec<(CollectionChange, u32)>> = const { RefCell::new(Vec::new()) };
    static CURRENT_CHILD: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static PARENT_SEEN_IN_CALLBACK: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn record_event(_ctx: *mut c_void, change: CollectionChange, index: u32) {
    EVENTS.with(|events| events.borrow_mut().push((change, index)));
    let seen = CURRENT_CHILD.with(|child| {
        child
            .borrow()
            .as_ref()
            .and_then(|object| object.parent())
            .is_some()
    });
    PARENT_SEEN_IN_CALLBACK.with(|flag| flag.set(seen));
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

// --- Task 2: Control, ContentControl, UserControl, TextBlock; content parent rules --------

#[test]
fn content_control_content_sets_and_clears_parent() {
    let control = ContentControl::create();
    let first = TextBlock::create();
    let second = TextBlock::create();

    ContentControl::set_content(&control, Value::Object(first.clone())).unwrap();
    assert!(first.parent().expect("first parent").ptr_eq(&control));
    assert_eq!(ContentControl::content(&control), Value::Object(first.clone()));

    ContentControl::set_content(&control, Value::Object(second.clone())).unwrap();
    assert!(second.parent().expect("second parent").ptr_eq(&control));
    assert!(
        first.parent().is_none(),
        "replacing content clears the old child's parent"
    );

    ContentControl::set_content(&control, Value::Null).unwrap();
    assert!(
        second.parent().is_none(),
        "clearing content clears the child's parent"
    );
}

#[test]
fn content_control_rejects_itself_as_content() {
    let control = ContentControl::create();
    assert_eq!(
        ContentControl::set_content(&control, Value::Object(control.clone())),
        Err(PropertyError::Cycle),
        "a ContentControl cannot hold itself as Content"
    );
    assert_eq!(ContentControl::content(&control), Value::Null);
    assert!(control.parent().is_none());
}

#[test]
fn content_control_rejects_an_ancestor_as_content() {
    let a = ContentControl::create();
    let b = ContentControl::create();
    ContentControl::set_content(&a, Value::Object(b.clone())).unwrap();
    assert_eq!(
        ContentControl::set_content(&b, Value::Object(a.clone())),
        Err(PropertyError::Cycle),
        "a host cannot take one of its ancestors as Content"
    );
    assert_eq!(ContentControl::content(&b), Value::Null);
    assert!(a.parent().is_none());
    assert!(b.parent().expect("b parent").ptr_eq(&a));
}

#[test]
fn user_control_rejects_itself_and_an_ancestor_as_content() {
    let control = UserControl::create();
    assert_eq!(
        UserControl::set_content(&control, Value::Object(control.clone())),
        Err(PropertyError::Cycle)
    );
    assert_eq!(UserControl::content(&control), Value::Null);
    assert!(control.parent().is_none());

    let a = UserControl::create();
    let b = UserControl::create();
    UserControl::set_content(&a, Value::Object(b.clone())).unwrap();
    assert_eq!(
        UserControl::set_content(&b, Value::Object(a.clone())),
        Err(PropertyError::Cycle)
    );
    assert_eq!(UserControl::content(&b), Value::Null);
    assert!(a.parent().is_none());
    assert!(b.parent().expect("b parent").ptr_eq(&a));
}

#[test]
fn content_rejects_an_element_already_in_a_panel() {
    let canvas = Canvas::create();
    let children = Panel::children(&canvas).unwrap();
    let child = TextBlock::create();
    UIElementCollection::append(&children, Value::Object(child.clone())).unwrap();
    let control = ContentControl::create();
    assert_eq!(
        ContentControl::set_content(&control, Value::Object(child.clone())),
        Err(PropertyError::AlreadyParented)
    );
    assert!(child.parent().expect("child parent").ptr_eq(&canvas));
    assert_eq!(UIElementCollection::size(&children), 1);
}

#[test]
fn content_set_again_to_the_same_element_succeeds() {
    let control = ContentControl::create();
    let x = TextBlock::create();
    ContentControl::set_content(&control, Value::Object(x.clone())).unwrap();
    assert_eq!(
        ContentControl::set_content(&control, Value::Object(x.clone())),
        Ok(())
    );
    assert!(x.parent().expect("x parent").ptr_eq(&control));
    assert_eq!(
        ContentControl::set_content(&control, Value::Str("text".into())),
        Ok(())
    );
    assert!(x.parent().is_none());
}

#[test]
fn content_cycle_through_panel_children_is_rejected() {
    let sut = ContentControl::create();
    let inner1 = Canvas::create();
    let inner2 = Canvas::create();
    ContentControl::set_content(&sut, Value::Object(inner1.clone())).unwrap();
    let inner1_children = Panel::children(&inner1).unwrap();
    UIElementCollection::append(&inner1_children, Value::Object(inner2.clone())).unwrap();
    let inner2_children = Panel::children(&inner2).unwrap();
    assert_eq!(
        UIElementCollection::append(&inner2_children, Value::Object(sut.clone())),
        Err(CollectionError::Cycle)
    );
    assert!(sut.parent().is_none());
}

#[test]
fn content_control_accepts_string_content_without_parent() {
    let control = ContentControl::create();
    ContentControl::set_content(&control, Value::Str("Hello".into())).unwrap();
    assert_eq!(ContentControl::content(&control), Value::Str("Hello".into()));

    let child = TextBlock::create();
    ContentControl::set_content(&control, Value::Object(child.clone())).unwrap();
    assert!(child.parent().expect("parent").ptr_eq(&control));

    ContentControl::set_content(&control, Value::Str("replaced".into())).unwrap();
    assert_eq!(ContentControl::content(&control), Value::Str("replaced".into()));
    assert!(
        child.parent().is_none(),
        "replacing UIElement content with a string clears the child's parent"
    );
    assert_eq!(
        control.set_value(
            PropertyIndex(PROP_CONTENTCONTROL_CONTENT),
            Value::Str("direct".into())
        ),
        Ok(())
    );
    assert_eq!(ContentControl::content(&control), Value::Str("direct".into()));
}

#[test]
fn user_control_content_sets_and_clears_parent() {
    let control = UserControl::create();
    let first = Canvas::create();
    let second = TextBlock::create();

    UserControl::set_content(&control, Value::Object(first.clone())).unwrap();
    assert!(first.parent().expect("parent").ptr_eq(&control));

    UserControl::set_content(&control, Value::Object(second.clone())).unwrap();
    assert!(second.parent().expect("parent").ptr_eq(&control));
    assert!(first.parent().is_none());

    assert_eq!(
        UserControl::set_content(&control, Value::Str("not a UIElement".into())),
        Err(PropertyError::TypeMismatch),
        "UserControl.Content is typed UIElement"
    );
    assert!(
        second.parent().expect("parent").ptr_eq(&control),
        "a refused set leaves content and parent unchanged"
    );
    assert_eq!(UserControl::content(&control), Value::Object(second.clone()));
    assert_eq!(
        control.set_value(
            PropertyIndex(PROP_USERCONTROL_CONTENT),
            Value::Object(second.clone())
        ),
        Ok(())
    );
}

#[test]
fn panel_children_rejects_child_with_parent_and_leaves_both_trees_unchanged() {
    let first = Canvas::create();
    let second = Canvas::create();
    let child = TextBlock::create();
    let first_children = Panel::children(&first).unwrap();
    let second_children = Panel::children(&second).unwrap();

    UIElementCollection::append(&first_children, Value::Object(child.clone())).unwrap();
    let error = UIElementCollection::append(&second_children, Value::Object(child.clone()))
        .expect_err("child already has a parent");
    assert_eq!(error, CollectionError::AlreadyParented);
    assert_eq!(error.to_string(), "element is already the child of another element");
    assert_eq!(UIElementCollection::size(&first_children), 1);
    assert_eq!(UIElementCollection::size(&second_children), 0);
    assert!(child.parent().expect("parent").ptr_eq(&first));

    assert_eq!(
        UIElementCollection::insert_at(&second_children, 0, Value::Object(child.clone())),
        Err(CollectionError::AlreadyParented)
    );
    assert_eq!(UIElementCollection::size(&second_children), 0);
}

#[test]
fn panel_children_rejects_cycle() {
    let outer = Canvas::create();
    let inner = Canvas::create();
    let outer_children = Panel::children(&outer).unwrap();
    let inner_children = Panel::children(&inner).unwrap();

    UIElementCollection::append(&outer_children, Value::Object(inner.clone())).unwrap();
    assert_eq!(
        UIElementCollection::append(&inner_children, Value::Object(outer.clone())),
        Err(CollectionError::Cycle),
        "adding an ancestor to a descendant's Children is refused"
    );
    assert_eq!(UIElementCollection::size(&inner_children), 0);
    assert_eq!(UIElementCollection::size(&outer_children), 1);
    assert!(outer.parent().is_none());

    assert_eq!(
        UIElementCollection::append(&outer_children, Value::Object(outer.clone())),
        Err(CollectionError::Cycle),
        "adding a panel to its own Children is refused"
    );
    assert_eq!(UIElementCollection::size(&outer_children), 1);
}

#[test]
fn re_adding_child_to_same_parent_is_an_error() {
    // WinUI CDOCollection::PreAddToCollection checks IsObjectAssociated before inserting, so
    // re-adding an element that is already in this collection is the same association error.
    let panel = Canvas::create();
    let child = TextBlock::create();
    let children = Panel::children(&panel).unwrap();
    UIElementCollection::append(&children, Value::Object(child.clone())).unwrap();
    assert_eq!(
        UIElementCollection::append(&children, Value::Object(child.clone())),
        Err(CollectionError::AlreadyParented)
    );
    assert_eq!(UIElementCollection::size(&children), 1);
}

#[test]
fn removing_and_replacing_children_clears_parent() {
    let panel = Canvas::create();
    let children = Panel::children(&panel).unwrap();
    let a = TextBlock::create();
    let b = TextBlock::create();
    let c = TextBlock::create();

    UIElementCollection::append(&children, Value::Object(a.clone())).unwrap();
    UIElementCollection::append(&children, Value::Object(b.clone())).unwrap();

    UIElementCollection::set_at(&children, 0, Value::Object(c.clone())).unwrap();
    assert!(a.parent().is_none(), "replaced child loses its parent");
    assert!(c.parent().expect("c parent").ptr_eq(&panel));

    let d = TextBlock::create();
    UIElementCollection::insert_at(&children, 1, Value::Object(d.clone())).unwrap();
    assert!(d.parent().expect("d parent").ptr_eq(&panel));

    UIElementCollection::remove_at(&children, 0).unwrap();
    assert!(c.parent().is_none());

    assert!(UIElementCollection::remove(&children, &Value::Object(d.clone())));
    assert!(d.parent().is_none());

    UIElementCollection::remove_at_end(&children).unwrap();
    assert!(b.parent().is_none());
    assert_eq!(UIElementCollection::size(&children), 0);

    let e = TextBlock::create();
    UIElementCollection::append(&children, Value::Object(e.clone())).unwrap();
    UIElementCollection::clear(&children).unwrap();
    assert!(e.parent().is_none(), "cleared children lose their parent");
    assert_eq!(UIElementCollection::size(&children), 0);
}

#[test]
fn collection_removal_clears_parent_only_when_owner() {
    let canvas = Canvas::create();
    let other = Canvas::create();
    let children = Panel::children(&canvas).unwrap();

    let a = TextBlock::create();
    UIElementCollection::append(&children, Value::Object(a.clone())).unwrap();
    a.set_parent(Some(&other));
    UIElementCollection::remove_at(&children, 0).unwrap();
    assert!(a.parent().expect("a keeps other").ptr_eq(&other));

    let b = TextBlock::create();
    UIElementCollection::append(&children, Value::Object(b.clone())).unwrap();
    b.set_parent(Some(&other));
    UIElementCollection::remove_at_end(&children).unwrap();
    assert!(b.parent().expect("b keeps other").ptr_eq(&other));

    let c = TextBlock::create();
    UIElementCollection::append(&children, Value::Object(c.clone())).unwrap();
    c.set_parent(Some(&other));
    UIElementCollection::clear(&children).unwrap();
    assert!(c.parent().expect("c keeps other").ptr_eq(&other));
    assert_eq!(UIElementCollection::size(&children), 0);
}

#[test]
fn children_vector_changed_raises_after_parent_set() {
    let panel = Canvas::create();
    let children = Panel::children(&panel).unwrap();
    let child = TextBlock::create();
    EVENTS.with(|events| events.borrow_mut().clear());
    PARENT_SEEN_IN_CALLBACK.with(|flag| flag.set(false));
    CURRENT_CHILD.with(|current| *current.borrow_mut() = Some(child.clone()));

    let token =
        UIElementCollection::add_vector_changed(&children, record_event, ptr::null_mut());
    UIElementCollection::append(&children, Value::Object(child.clone())).unwrap();
    assert_eq!(
        EVENTS.with(|events| events.borrow().clone()),
        vec![(CollectionChange::ItemInserted, 0)]
    );
    assert!(
        PARENT_SEEN_IN_CALLBACK.with(|flag| flag.get()),
        "parent is set before VectorChanged is raised"
    );

    UIElementCollection::remove_vector_changed(&children, token);
    CURRENT_CHILD.with(|current| *current.borrow_mut() = None);
}

#[test]
fn panel_children_property_default_is_the_children_collection() {
    let panel = Canvas::create();
    let Value::Object(by_property) = panel.get_value(PropertyIndex(PROP_PANEL_CHILDREN)) else {
        panic!("Panel.Children default is the collection object");
    };
    let children = Panel::children(&panel).unwrap();
    assert!(by_property.ptr_eq(&children));
    assert_eq!(
        panel.set_value(PropertyIndex(PROP_PANEL_CHILDREN), Value::Object(children)),
        Err(PropertyError::ReadOnly)
    );
}

#[test]
fn text_block_stores_text_property() {
    let block = TextBlock::create();
    assert_eq!(TextBlock::text(&block), Value::Null);
    TextBlock::set_text(&block, Value::Str("hello".into())).unwrap();
    assert_eq!(TextBlock::text(&block), Value::Str("hello".into()));
}

// --- Task 3: VisualTreeHelper edge cases and ported Uno test -----------------------------

fn assert_walk(panel: &DependencyObject, expected: &[&Strong<DependencyObject>]) {
    assert_eq!(
        VisualTreeHelper::get_children_count(panel),
        expected.len() as u32
    );
    for (index, child) in expected.iter().enumerate() {
        let got = VisualTreeHelper::get_child(panel, index as i32)
            .unwrap_or_else(|| panic!("child {index} present"));
        assert!(got.ptr_eq(child), "child {index} is the expected element");
    }
    assert!(VisualTreeHelper::get_child(panel, expected.len() as i32).is_none());
    assert!(VisualTreeHelper::get_child(panel, -1).is_none());
}

/// Ported from Uno `Given_VisualTreeHelper_GetChild.When_NoStubs`. Uno uses a `StackPanel`
/// and `Border` children; the Phase 2 element set has `Canvas` (a `Panel`) and `TextBlock`
/// children, which exercise the same walk. ElementStub cases are `awaiting:phase4:templates`.
#[test]
fn when_no_stubs() {
    let panel = Canvas::create();
    let a = TextBlock::create();
    let b = TextBlock::create();
    let children = Panel::children(&panel).unwrap();
    UIElementCollection::append(&children, Value::Object(a.clone())).unwrap();
    UIElementCollection::append(&children, Value::Object(b.clone())).unwrap();
    assert_walk(&panel, &[&a, &b]);

    let c = TextBlock::create();
    UIElementCollection::insert_at(&children, 1, Value::Object(c.clone())).unwrap();
    assert_walk(&panel, &[&a, &c, &b]);

    assert!(UIElementCollection::remove(&children, &Value::Object(c.clone())));
    assert_walk(&panel, &[&a, &b]);

    UIElementCollection::clear(&children).unwrap();
    assert_walk(&panel, &[]);
}

/// WinUI `GetChildStatic` calls `IVector::GetAt`, which errors (`E_BOUNDS`) for an index
/// outside the vector; Uno returns null (`ElementAtOrDefault`). The Rust API returns `None`
/// for out-of-range and negative indices, and 0 children / `None` for a non-Panel reference.
#[test]
fn visual_tree_helper_out_of_range_get_child_returns_none() {
    let panel = Canvas::create();
    let children = Panel::children(&panel).unwrap();
    let child = TextBlock::create();
    UIElementCollection::append(&children, Value::Object(child.clone())).unwrap();

    assert_eq!(VisualTreeHelper::get_children_count(&panel), 1);
    assert!(VisualTreeHelper::get_child(&panel, 1).is_none());
    assert!(VisualTreeHelper::get_child(&panel, 99).is_none());
    assert!(VisualTreeHelper::get_child(&panel, -1).is_none());

    let block = TextBlock::create();
    assert_eq!(VisualTreeHelper::get_children_count(&block), 0);
    assert!(VisualTreeHelper::get_child(&block, 0).is_none());
    assert!(VisualTreeHelper::get_parent(&panel).is_none());
}

/// WinUI: ContentControl content is a logical child until a template (Phase 4) hosts it in a
/// ContentPresenter; before templates there are no visual children. A UserControl's content is
/// its first and only visual child (`CUserControl::SetContent`, Control.cpp:1215-1235).
#[test]
fn content_control_content_is_logical_child_not_visual_child_before_templates() {
    let control = ContentControl::create();
    let content = Canvas::create();
    ContentControl::set_content(&control, Value::Object(content.clone())).unwrap();
    assert!(VisualTreeHelper::get_parent(&content).expect("logical parent").ptr_eq(&control));
    assert_eq!(
        VisualTreeHelper::get_children_count(&control),
        0,
        "no template => content is not a visual child"
    );
    assert!(VisualTreeHelper::get_child(&control, 0).is_none());

    let user_control = UserControl::create();
    let content2 = TextBlock::create();
    UserControl::set_content(&user_control, Value::Object(content2.clone())).unwrap();
    assert!(
        VisualTreeHelper::get_parent(&content2)
            .expect("logical parent")
            .ptr_eq(&user_control)
    );
    assert_eq!(VisualTreeHelper::get_children_count(&user_control), 1);
    assert!(VisualTreeHelper::get_child(&user_control, 0).is_some_and(|child| child.ptr_eq(&content2)));
}
