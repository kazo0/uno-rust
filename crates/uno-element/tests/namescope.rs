//! Name scopes and `FrameworkElement::find_name` (TREE-02). Names are registered through the
//! namescope API because there is no XAML loader yet (Phase 6).

use uno_base::{Strong, live_objects};
use uno_element::{
    Canvas, ContentControl, FrameworkElement, NameScopeError, Panel, TemplateNamescope,
    UIElementCollection, UserControl, ensure_name_scope, register_name, remove_name_scope,
    scope_count, unregister_name,
};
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

#[test]
fn template_instances_keep_separate_tables() {
    let page = UserControl::create();
    let content = Canvas::create();
    UserControl::set_content(&page, Value::Object(content.clone())).unwrap();
    let a = ContentControl::create();
    let b = ContentControl::create();
    append(&content, a.clone());
    append(&content, b.clone());

    let a_part = Canvas::create();
    let b_part = Canvas::create();
    let a_scope = TemplateNamescope::new(&a);
    let b_scope = TemplateNamescope::new(&b);
    a_scope.register_name("PART_Root", &a_part).unwrap();
    b_scope.register_name("PART_Root", &b_part).unwrap();

    // Lookups through each template scope return that instance's element.
    assert!(a_scope.find_name("PART_Root").unwrap().ptr_eq(&a_part));
    assert!(b_scope.find_name("PART_Root").unwrap().ptr_eq(&b_part));
    // A template member resolves through its templated parent's table.
    assert!(FrameworkElement::find_name(&a_part, "PART_Root").unwrap().ptr_eq(&a_part));
    assert!(FrameworkElement::find_name(&b_part, "PART_Root").unwrap().ptr_eq(&b_part));
    // Neither template part is visible from the page or the templated parents' page scope.
    assert!(FrameworkElement::find_name(&page, "PART_Root").is_none());
    assert!(FrameworkElement::find_name(&a, "PART_Root").is_none());
    assert!(FrameworkElement::find_name(&b, "PART_Root").is_none());
}

#[test]
fn template_scope_is_isolated_from_page_scope() {
    let page = UserControl::create();
    let page_leaf = Canvas::create();
    UserControl::set_content(&page, Value::Object(page_leaf.clone())).unwrap();
    register_name(&page, "page_name", &page_leaf).unwrap();
    register_name(&page, "PART_Root", &page_leaf).unwrap();

    let templated = ContentControl::create();
    let scope = TemplateNamescope::new(&templated);
    let part = Canvas::create();
    let inner = Canvas::create();
    append(&part, inner.clone());
    scope.register_name("PART_Root", &part).unwrap();
    scope.register_name("PART_Inner", &inner).unwrap();

    // A template member sees its template scope, never the page scope (T-02-35).
    assert!(FrameworkElement::find_name(&part, "PART_Root").unwrap().ptr_eq(&part));
    assert!(FrameworkElement::find_name(&part, "page_name").is_none());
    // The page sees its own PART_Root, not the template's part, and not template-only names.
    assert!(FrameworkElement::find_name(&page, "PART_Root").unwrap().ptr_eq(&page_leaf));
    assert!(FrameworkElement::find_name(&page, "PART_Inner").is_none());
}

#[test]
fn user_control_scope_is_a_namescope_boundary() {
    let page = UserControl::create();
    let page_content = Canvas::create();
    UserControl::set_content(&page, Value::Object(page_content.clone())).unwrap();
    let page_leaf = Canvas::create();
    append(&page_content, page_leaf.clone());

    let user_control = UserControl::create();
    let uc_content = Canvas::create();
    UserControl::set_content(&user_control, Value::Object(uc_content.clone())).unwrap();
    let uc_leaf = Canvas::create();
    append(&uc_content, uc_leaf.clone());
    append(&page_content, user_control.clone());

    register_name(&page, "page_name", &page_leaf).unwrap();
    register_name(&user_control, "inner_name", &uc_leaf).unwrap();
    register_name(&page, "shared", &page_leaf).unwrap();
    let uc_shared = Canvas::create();
    append(&uc_content, uc_shared.clone());
    register_name(&user_control, "shared", &uc_shared).unwrap();

    // Found via the UserControl and from inside its own scope.
    assert!(FrameworkElement::find_name(&user_control, "inner_name").unwrap().ptr_eq(&uc_leaf));
    assert!(FrameworkElement::find_name(&uc_leaf, "inner_name").unwrap().ptr_eq(&uc_leaf));
    // Not found via the outer page or from elements outside the UserControl.
    assert!(FrameworkElement::find_name(&page, "inner_name").is_none());
    assert!(FrameworkElement::find_name(&page_leaf, "inner_name").is_none());
    // A name inside the UserControl does not shadow the page's name outside it.
    assert!(FrameworkElement::find_name(&page_leaf, "shared").unwrap().ptr_eq(&page_leaf));
    assert!(FrameworkElement::find_name(&uc_leaf, "shared").unwrap().ptr_eq(&uc_shared));
    // The page's names are not visible inside the UserControl's scope.
    assert!(FrameworkElement::find_name(&uc_leaf, "page_name").is_none());
}

#[test]
fn duplicate_name_in_one_scope_returns_error() {
    let page = UserControl::create();
    let first = Canvas::create();
    let second = Canvas::create();
    register_name(&page, "dup", &first).unwrap();
    let err = register_name(&page, "dup", &second).unwrap_err();
    assert_eq!(err, NameScopeError::DuplicateName("dup".to_string()));
    assert_eq!(
        err.to_string(),
        "The name already exists in the tree: dup."
    );
    // The original registration is kept.
    assert!(FrameworkElement::find_name(&page, "dup").unwrap().ptr_eq(&first));
    // Re-registering the same element is idempotent.
    register_name(&page, "dup", &first).unwrap();
    // The same name in a different scope is fine.
    let other = UserControl::create();
    register_name(&other, "dup", &second).unwrap();
    assert!(FrameworkElement::find_name(&other, "dup").unwrap().ptr_eq(&second));

    // Template scopes apply the same duplicate rule.
    let templated = ContentControl::create();
    let scope = TemplateNamescope::new(&templated);
    let part = Canvas::create();
    let other_part = Canvas::create();
    scope.register_name("PART_Root", &part).unwrap();
    assert_eq!(
        scope.register_name("PART_Root", &other_part),
        Err(NameScopeError::DuplicateName("PART_Root".to_string()))
    );
    assert!(scope.find_name("PART_Root").unwrap().ptr_eq(&part));
}

#[test]
fn weak_registrations_do_not_keep_elements_alive() {
    let baseline = live_objects();
    let page = UserControl::create();
    let leaf = Canvas::create();
    register_name(&page, "leaf", &leaf).unwrap();
    assert!(FrameworkElement::find_name(&page, "leaf").is_some());

    let weak = leaf.downgrade();
    drop(leaf);
    assert!(weak.upgrade().is_none(), "the table does not keep the element alive");
    assert!(FrameworkElement::find_name(&page, "leaf").is_none());
    drop(weak);
    drop(page);
    assert_eq!(live_objects(), baseline);
}

#[test]
fn unregister_then_reregister() {
    let page = UserControl::create();
    let first = Canvas::create();
    let second = Canvas::create();
    register_name(&page, "x", &first).unwrap();
    assert!(unregister_name(&page, "x"));
    assert!(!unregister_name(&page, "x"));
    assert!(FrameworkElement::find_name(&page, "x").is_none());
    register_name(&page, "x", &second).unwrap();
    assert!(FrameworkElement::find_name(&page, "x").unwrap().ptr_eq(&second));

    assert!(remove_name_scope(&page));
    assert!(FrameworkElement::find_name(&page, "x").is_none());
    ensure_name_scope(&page);
    register_name(&page, "x", &first).unwrap();
    assert!(FrameworkElement::find_name(&page, "x").unwrap().ptr_eq(&first));
}

#[test]
fn owner_tables_pruned_when_owners_die() {
    let baseline = scope_count();
    {
        let page = UserControl::create();
        ensure_name_scope(&page);
        assert_eq!(scope_count(), baseline + 1, "a document owns a standard scope");
        let templated = ContentControl::create();
        let scope = TemplateNamescope::new(&templated);
        assert_eq!(scope_count(), baseline + 2);
        drop(scope);
        drop(templated);
        assert_eq!(scope_count(), baseline + 1, "template table pruned on owner death");
    }
    assert_eq!(scope_count(), baseline, "standard table pruned on owner death");
}

#[test]
fn find_name_empty_unknown_and_case_sensitive() {
    let page = UserControl::create();
    let leaf = Canvas::create();
    register_name(&page, "Leaf", &leaf).unwrap();
    assert!(FrameworkElement::find_name(&page, "").is_none());
    assert!(FrameworkElement::find_name(&leaf, "").is_none());
    assert!(FrameworkElement::find_name(&page, "nope").is_none());
    assert!(FrameworkElement::find_name(&page, "leaf").is_none());
    assert!(FrameworkElement::find_name(&page, "Leaf").unwrap().ptr_eq(&leaf));
}

/// Port of Uno `Given_FindName.When_SimpleElement`: a named child is found from its container.
/// Phase 2 registers names through the namescope API; the `Name` property's auto-registration
/// arrives with the XAML loader in Phase 6.
#[test]
fn when_simple_element() {
    let sut = Canvas::create();
    let child = Canvas::create();
    append(&sut, child.clone());
    register_name(&sut, "test", &child).unwrap();
    let found = FrameworkElement::find_name(&sut, "test").expect("named child resolves");
    assert!(found.ptr_eq(&child));
}

#[test]
fn a_user_control_made_in_code_has_no_scope_until_it_gets_a_name() {
    let baseline = scope_count();
    let control = UserControl::create();
    assert_eq!(scope_count(), baseline);
    let part = Canvas::create();
    register_name(&control, "Part", &part).unwrap();
    assert_eq!(scope_count(), baseline + 1);
    assert!(FrameworkElement::find_name(&control, "Part").unwrap().ptr_eq(&part));
}
