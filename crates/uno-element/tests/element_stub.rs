//! ElementStub suite (TMPL-06): the `Load` property materializes and dematerializes, entering
//! the live tree does not materialize, layout forwards to the stub's first child, and visual
//! tree walks skip stubs.

mod support;

use std::cell::Cell;

use uno_base::Strong;
use uno_element::element_stub::ElementStub;
use uno_element::{
    Border, StackPanel, TemplateContext, TemplateFactory, UIElement, UIElementCollection,
    VisualTreeHelper, Panel,
};
use uno_meta::tables::PROP_FRAMEWORKELEMENT_HEIGHT;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

thread_local! {
    static BUILDS: Cell<u32> = const { Cell::new(0) };
}

/// A content builder that makes a 30-high Border and counts its runs.
fn build_border(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    BUILDS.with(|builds| builds.set(builds.get() + 1));
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    border
}

fn builds() -> u32 {
    BUILDS.with(Cell::get)
}

/// Uno `NewStub() => new(() => new Border())`.
fn new_stub() -> Strong<DependencyObject> {
    ElementStub::create_with_builder(TemplateFactory::new(build_border))
}

fn add(panel: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    support::append_child(panel, child);
}

fn raw_child(panel: &DependencyObject, index: u32) -> Strong<DependencyObject> {
    match UIElementCollection::get_at(&Panel::children(panel).expect("panel"), index) {
        Ok(Value::Object(child)) => child,
        other => panic!("no child {index}: {other:?}"),
    }
}

#[test]
fn load_true_materializes_in_the_stubs_place() {
    let panel = StackPanel::create();
    let stub = new_stub();
    add(&panel, &stub);

    ElementStub::set_load(&stub, true);
    assert!(ElementStub::is_materialized(&stub));
    let content = ElementStub::content(&stub).expect("content");
    assert!(raw_child(&panel, 0).ptr_eq(&content), "the real element took the stub's index");
    assert!(stub.parent().is_none(), "the stub left the tree");
}

#[test]
fn load_false_dematerializes_back_to_the_stub() {
    let panel = StackPanel::create();
    let stub = new_stub();
    add(&panel, &stub);
    ElementStub::set_load(&stub, true);
    let content = ElementStub::content(&stub).expect("content");

    ElementStub::set_load(&stub, false);
    assert!(!ElementStub::is_materialized(&stub));
    assert!(raw_child(&panel, 0).ptr_eq(&stub), "the stub is back in its slot");
    assert!(content.parent().is_none(), "the real element left the tree");
}

#[test]
fn materialize_is_idempotent() {
    let panel = StackPanel::create();
    let stub = new_stub();
    add(&panel, &stub);
    let before = builds();

    let first = ElementStub::materialize(&stub).expect("materializes");
    let second = ElementStub::materialize(&stub).expect("still materialized");
    assert!(first.ptr_eq(&second));
    assert_eq!(builds() - before, 1, "the builder ran once");
}

/// 06-REVIEW WR-06: a stub that is a single-child host's content materializes in place and
/// dematerializes back (Uno `SwapViews` is not limited to Panel and Border).
#[test]
fn a_stub_as_content_control_or_user_control_content_materializes() {
    use uno_element::{ContentControl, UserControl};
    type Content = (fn(&DependencyObject) -> Value, fn(&DependencyObject, Value) -> Result<(), uno_props::PropertyError>);
    let hosts: [(Strong<DependencyObject>, Content); 2] = [
        (ContentControl::create(), (ContentControl::content, ContentControl::set_content)),
        (UserControl::create(), (UserControl::content, UserControl::set_content)),
    ];
    for (host, (get, set)) in hosts {
        let stub = new_stub();
        set(&host, Value::Object(stub.clone())).expect("stub as content");

        ElementStub::set_load(&stub, true);
        assert!(ElementStub::is_materialized(&stub));
        let content = ElementStub::content(&stub).expect("content");
        assert_eq!(get(&host), Value::Object(content.clone()), "the real element is the content");
        assert!(stub.parent().is_none(), "the stub left the tree");

        ElementStub::set_load(&stub, false);
        assert!(!ElementStub::is_materialized(&stub));
        assert_eq!(get(&host), Value::Object(stub.clone()), "the stub is the content again");
    }
}

#[test]
fn a_stub_without_a_parent_does_not_materialize() {
    let stub = new_stub();
    let before = builds();
    ElementStub::set_load(&stub, true);
    assert!(!ElementStub::is_materialized(&stub));
    assert_eq!(builds(), before, "nothing was built");
}

#[test]
fn entering_the_live_tree_does_not_materialize() {
    let root = support::TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let panel = StackPanel::create();
    let stub = new_stub();
    add(&panel, &stub);
    let before = builds();

    root.set_content(&panel);
    root.layout().expect("layout");
    root.pump();
    assert!(!ElementStub::is_materialized(&stub));
    assert_eq!(builds(), before, "entering and layout built nothing");
}

#[test]
fn an_unmaterialized_stub_takes_no_space_and_the_real_element_does() {
    let panel = StackPanel::create();
    let stub = new_stub();
    add(&panel, &stub);

    UIElement::measure(&stub, SizeF { width: 100.0, height: 100.0 });
    assert_eq!(UIElement::desired_size(&stub), SizeF::default(), "a stub with no child measures to zero");
    UIElement::measure(&panel, SizeF { width: 100.0, height: 100.0 });
    assert_eq!(UIElement::desired_size(&panel).height, 0.0);

    ElementStub::set_load(&stub, true);
    UIElement::measure(&panel, SizeF { width: 100.0, height: 100.0 });
    assert_eq!(UIElement::desired_size(&panel).height, 30.0, "the real element's height counts");
}

#[test]
fn visual_tree_helper_skips_stubs() {
    let panel = StackPanel::create();
    let a = Border::create();
    let stub = new_stub();
    add(&panel, &stub);
    add(&panel, &a);

    assert_eq!(VisualTreeHelper::get_children_count(&panel), 1);
    assert!(VisualTreeHelper::get_child(&panel, 0).expect("child").ptr_eq(&a));
    assert!(VisualTreeHelper::get_child(&panel, 1).is_none());
}

#[test]
fn a_materialized_stub_shows_its_real_element_to_visual_tree_helper() {
    let panel = StackPanel::create();
    let stub = new_stub();
    add(&panel, &stub);
    ElementStub::set_load(&stub, true);

    assert_eq!(VisualTreeHelper::get_children_count(&panel), 1);
    let child = VisualTreeHelper::get_child(&panel, 0).expect("child");
    assert!(!ElementStub::is_element_stub(&child));
    assert!(child.ptr_eq(&ElementStub::content(&stub).expect("content")));
}

// --- Ported: Uno Given_VisualTreeHelper_GetChild stub cases ---------------------------------

/// Uno `AssertWalk`.
fn assert_walk(panel: &DependencyObject, expected: &[&Strong<DependencyObject>]) {
    assert_eq!(VisualTreeHelper::get_children_count(panel), expected.len() as u32);
    for (index, child) in expected.iter().enumerate() {
        let got = VisualTreeHelper::get_child(panel, index as i32).unwrap_or_else(|| panic!("child {index}"));
        assert!(got.ptr_eq(child), "child {index} is the expected element");
    }
    assert!(VisualTreeHelper::get_child(panel, expected.len() as i32).is_none());
    assert!(VisualTreeHelper::get_child(panel, -1).is_none());
}

/// Ported from Uno `Given_VisualTreeHelper_GetChild.When_StubsSkipped`.
#[test]
fn when_stubs_skipped() {
    let panel = StackPanel::create();
    let a = Border::create();
    let b = Border::create();
    let stub = new_stub();
    add(&panel, &stub);
    add(&panel, &a);
    add(&panel, &new_stub());
    add(&panel, &b);
    assert_walk(&panel, &[&a, &b]);

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(stub)));
    assert_walk(&panel, &[&a, &b]);
}

/// Ported from Uno `Given_VisualTreeHelper_GetChild.When_StubMaterialized`.
#[test]
fn when_stub_materialized() {
    let panel = StackPanel::create();
    let a = Border::create();
    let stub = new_stub();
    add(&panel, &a);
    add(&panel, &stub);
    assert_walk(&panel, &[&a]);

    ElementStub::set_load(&stub, true);
    assert_eq!(VisualTreeHelper::get_children_count(&panel), 2);
    assert!(VisualTreeHelper::get_child(&panel, 0).expect("a").ptr_eq(&a));
    let second = VisualTreeHelper::get_child(&panel, 1).expect("materialized child");
    assert!(!ElementStub::is_element_stub(&second));
}

/// Ported from Uno `Given_VisualTreeHelper_GetChild.When_StubsCleared_ThenFastPath`.
#[test]
fn when_stubs_cleared_then_fast_path() {
    let panel = StackPanel::create();
    add(&panel, &new_stub());
    UIElementCollection::clear(&Panel::children(&panel).expect("children")).expect("clear");
    let a = Border::create();
    add(&panel, &a);
    assert_walk(&panel, &[&a]);
}
