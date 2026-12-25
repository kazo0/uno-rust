//! `FrameworkElement.Loading` (D-22): raised synchronously at the start of an element's first
//! measure in a live tree, before its template, parent before child, once per stay in the tree.
//!
//! Expectations come from the pinned WinUI C++ (winui@14364e6c src/dxaml/xcp/core/core/elements):
//! - `CFrameworkElement::MeasureCore` calls `RaiseLoadingEventIfNeeded` before the
//!   layout-transition check and before `InvokeApplyTemplate` (framework.cpp:1493).
//! - `RaiseLoadingEventIfNeeded` raises while `m_firedLoadingEvent` is false and
//!   `ShouldRaiseEvent` is true, then sets the flag (framework.cpp:1702-1724).
//! - `CFrameworkElement::EnterImpl` clears the flag (framework.cpp:2387).
//! - `CUIElement::ShouldRaiseEvent` is false only while the element has no event list
//!   (uielement.cpp:1188-1221).
//!
//! The scenarios of Uno's `Given_FrameworkElement` (uno@2644c82a6f
//! src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement.cs) are named where used.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use support::{TestRoot, append_child};
use uno_base::Strong;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, FrameworkElement, Grid, Panel,
    RoutedEventArgs, TemplateContext, TemplateFactory, UIElement, UIElementCollection,
};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_CONTENTCONTROL;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const WINDOW: SizeF = SizeF { width: 200.0, height: 100.0 };

/// (what, element address): 'i' Loading, 'L' Loaded.
type Entry = (char, usize);

thread_local! {
    static LOG: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn push(what: char, object: &DependencyObject) {
    LOG.with(|log| log.borrow_mut().push((what, addr(object))));
}

fn take_log() -> Vec<Entry> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

extern "C" fn on_loading(_: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    assert!(args.original_source().is_none(), "Loading is raised with no args");
    push('i', sender);
}

extern "C" fn on_loaded(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    push('L', sender);
}

fn loading(element: &Strong<DependencyObject>) {
    UIElement::add_handler(element, FrameworkElement::LOADING, on_loading, std::ptr::null_mut(), None, false);
}

fn loaded(element: &Strong<DependencyObject>) {
    UIElement::add_handler(element, FrameworkElement::LOADED, on_loaded, std::ptr::null_mut(), None, false);
}

/// A live, laid out, empty Grid (Uno's `hostPanel` after `WaitForIdle`).
fn live_grid() -> (TestRoot, Strong<DependencyObject>) {
    let root = TestRoot::new(WINDOW, 1.0);
    let grid = Grid::create();
    root.set_content(&grid);
    root.layout().expect("layout");
    root.pump();
    take_log();
    (root, grid)
}

/// Uno `When_Add_Element_Then_Load_Raised` (Given_FrameworkElement.cs:907). The order is a WinUI
/// tick's: `UpdateLayout` (xcpcore.cpp:6121), then `RaiseLoadedEvent` (:6172-6174).
#[test]
fn an_element_added_to_a_live_panel_raises_loading_once_then_loaded_once() {
    let (root, grid) = live_grid();
    let sut = Border::create();
    loading(&sut);
    loaded(&sut);

    append_child(&grid, &sut);
    assert!(take_log().is_empty(), "entering the tree raises neither event");

    root.layout().expect("layout");
    root.pump();
    assert_eq!(take_log(), vec![('i', addr(&sut)), ('L', addr(&sut))]);
}

extern "C" fn on_loading_check_template(
    _: *mut c_void,
    sender: &DependencyObject,
    _: &mut RoutedEventArgs,
) {
    push('i', sender);
    assert!(Control::template_root(sender).is_none(), "Loading precedes InvokeApplyTemplate");
}

fn border_root(_: &mut TemplateContext) -> Strong<DependencyObject> {
    Border::create()
}

#[test]
fn loading_arrives_before_the_template_is_applied() {
    let (root, grid) = live_grid();
    let control = ContentControl::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_CONTENTCONTROL),
        TemplateFactory::new(border_root),
    );
    Control::set_template(&control, Some(&template)).expect("Template");
    UIElement::add_handler(
        &control,
        FrameworkElement::LOADING,
        on_loading_check_template,
        std::ptr::null_mut(),
        None,
        false,
    );
    append_child(&grid, &control);
    root.layout().expect("layout");

    assert_eq!(take_log(), vec![('i', addr(&control))]);
    assert!(Control::template_root(&control).is_some(), "the same measure applies the template");
}

#[test]
fn the_parent_raises_loading_before_its_children() {
    let (root, grid) = live_grid();
    let parent = Grid::create();
    let first = Border::create();
    let second = Border::create();
    append_child(&parent, &first);
    append_child(&parent, &second);
    for element in [&second, &first, &parent] {
        loading(element);
    }
    append_child(&grid, &parent);
    root.layout().expect("layout");
    assert_eq!(
        take_log(),
        vec![('i', addr(&parent)), ('i', addr(&first)), ('i', addr(&second))],
        "measure order, whatever the order the handlers were added in"
    );
}

// --- once per stay, re-entry and re-entrancy ---

type Action = Box<dyn FnOnce(&DependencyObject)>;

thread_local! {
    /// What the next `on_loading_act` call does after it logs.
    static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
}

extern "C" fn on_loading_act(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    push('i', sender);
    if let Some(action) = ACTION.with(|cell| cell.borrow_mut().take()) {
        action(sender);
    }
}

/// Adds a Loading handler that runs `action` the first time it is called.
fn loading_then(element: &Strong<DependencyObject>, action: impl FnOnce(&DependencyObject) + 'static) {
    ACTION.with(|cell| *cell.borrow_mut() = Some(Box::new(action)));
    UIElement::add_handler(
        element,
        FrameworkElement::LOADING,
        on_loading_act,
        std::ptr::null_mut(),
        None,
        false,
    );
}

fn remove_child(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    assert!(UIElementCollection::remove(&children, &Value::Object(child.clone())));
}

/// Dirties `element` itself, so the next pass runs its `MeasureCore` and not only the dirty path.
fn measure_again(root: &TestRoot, element: &Strong<DependencyObject>) {
    UIElement::invalidate_measure(element);
    root.layout().expect("layout");
}

/// framework.cpp:1705: nothing while `m_firedLoadingEvent` is set.
#[test]
fn a_second_measure_in_the_same_stay_raises_nothing() {
    let (root, grid) = live_grid();
    let sut = Border::create();
    loading(&sut);
    append_child(&grid, &sut);
    root.layout().expect("layout");
    assert_eq!(take_log(), vec![('i', addr(&sut))]);

    measure_again(&root, &sut);
    measure_again(&root, &sut);
    assert!(take_log().is_empty(), "once per stay in the tree");
}

/// framework.cpp:2387: `EnterImpl` clears the flag; uielement.cpp:1421-1473 makes every entering
/// element dirty, so the new stay measures the whole subtree again at an unchanged size.
#[test]
fn a_subtree_that_leaves_and_re_enters_raises_loading_again() {
    let (root, grid) = live_grid();
    let sut = Grid::create();
    let child = Border::create();
    append_child(&sut, &child);
    loading(&sut);
    loading(&child);
    append_child(&grid, &sut);
    root.layout().expect("layout");
    remove_child(&grid, &sut);
    root.layout().expect("layout");
    let once = vec![('i', addr(&sut)), ('i', addr(&child))];
    assert_eq!(take_log(), once);

    append_child(&grid, &sut);
    root.layout().expect("layout");
    assert_eq!(take_log(), once, "a new stay");
}

/// Uno `When_Removed_After_Add_But_Before_Loaded` (Given_FrameworkElement.cs:1063). Unloaded is
/// not checked: WinUI raises it here and Uno does not, as the upstream test notes.
#[test]
fn an_element_removed_before_it_is_measured_raises_neither_event() {
    let (root, grid) = live_grid();
    let sut = Border::create();
    loading(&sut);
    loaded(&sut);
    append_child(&grid, &sut);
    remove_child(&grid, &sut);
    root.layout().expect("layout");
    root.pump();
    assert!(take_log().is_empty());
}

/// Handlers join the event manager's requests on Enter (uielement.cpp:1355-1418), so a measure
/// outside a live tree finds none.
#[test]
fn a_measure_outside_a_live_tree_raises_nothing_and_does_not_use_up_the_event() {
    let (root, grid) = live_grid();
    let sut = Border::create();
    loading(&sut);
    UIElement::measure(&sut, WINDOW);
    assert!(take_log().is_empty());

    append_child(&grid, &sut);
    root.layout().expect("layout");
    assert_eq!(take_log(), vec![('i', addr(&sut))]);
}

/// Uno `When_Add_Element_While_Parent_Loading_Then_Load_Raised` (Given_FrameworkElement.cs:997).
#[test]
fn a_child_added_from_its_parents_loading_handler_gets_loading_and_loaded_once() {
    let root = TestRoot::new(WINDOW, 1.0);
    let host = Grid::create();
    let sut = Border::create();
    loading(&sut);
    loaded(&sut);
    let child = sut.clone();
    let panel = host.clone();
    loading_then(&host, move |_| {
        append_child(&panel, &child);
        assert_eq!(take_log(), vec![('i', addr(&panel))], "the child has raised nothing yet");
    });
    root.set_content(&host);
    root.layout().expect("layout");
    root.pump();
    root.layout().expect("layout");
    assert_eq!(take_log(), vec![('i', addr(&sut)), ('L', addr(&sut))]);
}

/// uielement.cpp:1188-1221: `ShouldRaiseEvent` is true for Loading as soon as the element has an
/// event list, whichever event it is for, so the first measure sets the flag.
#[test]
fn a_loading_handler_added_late_to_an_element_with_other_handlers_waits_for_re_entry() {
    let (root, grid) = live_grid();
    let sut = Border::create();
    loaded(&sut);
    append_child(&grid, &sut);
    root.layout().expect("layout");
    root.pump();
    take_log();

    loading(&sut);
    measure_again(&root, &sut);
    assert!(take_log().is_empty(), "the first measure used up this stay's Loading");

    remove_child(&grid, &sut);
    append_child(&grid, &sut);
    root.layout().expect("layout");
    assert_eq!(take_log(), vec![('i', addr(&sut))]);
}

/// uielement.cpp:1207-1211: with no event list `ShouldRaiseEvent` is false, so the flag stays
/// clear (framework.cpp:1705-1722).
#[test]
fn a_loading_handler_added_late_to_an_element_without_handlers_runs_at_the_next_measure() {
    let (root, grid) = live_grid();
    let sut = Border::create();
    append_child(&grid, &sut);
    root.layout().expect("layout");

    loading(&sut);
    measure_again(&root, &sut);
    assert_eq!(take_log(), vec![('i', addr(&sut))]);
}

/// uielement.cpp:4065-4078: a collapsed element does not reach `MeasureCore`.
#[test]
fn a_collapsed_element_raises_loading_when_it_becomes_visible() {
    let (root, grid) = live_grid();
    let sut = Border::create();
    loading(&sut);
    support::set_visibility(&sut, false);
    append_child(&grid, &sut);
    root.layout().expect("layout");
    assert!(take_log().is_empty(), "not measured while collapsed");

    support::set_visibility(&sut, true);
    root.layout().expect("layout");
    assert_eq!(take_log(), vec![('i', addr(&sut))]);
}

/// T-9-42: the handler changes the tree its parent is measuring.
#[test]
fn a_handler_may_remove_its_own_element_from_the_tree() {
    let (root, grid) = live_grid();
    let sut = Border::create();
    let sibling = Border::create();
    loading(&sibling);
    append_child(&grid, &sut);
    append_child(&grid, &sibling);
    let panel = grid.clone();
    let element = sut.clone();
    loading_then(&sut, move |_| remove_child(&panel, &element));
    root.layout().expect("layout");

    assert!(!uno_element::is_live(&sut));
    assert_eq!(take_log(), vec![('i', addr(&sut)), ('i', addr(&sibling))]);
}

/// T-9-42: `REQUEST::m_bFired` is set before the callback and the raise does not refire
/// (eventmgr.cpp:1027-1044), so measuring the element from its handler does not recurse.
#[test]
fn a_handler_may_measure_its_own_element() {
    let (root, grid) = live_grid();
    let sut = Border::create();
    append_child(&grid, &sut);
    let element = sut.clone();
    loading_then(&sut, move |_| {
        // Added during the raise, so not called in it: `add_Loading` registers one core request
        // per element and its event source copies the handlers before it invokes them
        // (JoltClasses.h:285-317, 404-420).
        loading(&element);
        UIElement::measure(&element, SizeF { width: 11.0, height: 12.0 });
    });
    root.layout().expect("layout");
    assert_eq!(take_log(), vec![('i', addr(&sut))]);

    measure_again(&root, &sut);
    assert!(take_log().is_empty());
}

/// framework.cpp:1722 sets the flag after the raise, over the one `EnterImpl` cleared, so a
/// handler that re-adds its own element is not called again for the new stay (T-9-43).
#[test]
fn a_handler_that_re_adds_its_own_element_is_not_called_again() {
    let (root, grid) = live_grid();
    let sut = Border::create();
    append_child(&grid, &sut);
    let panel = grid.clone();
    let element = sut.clone();
    loading_then(&sut, move |_| {
        remove_child(&panel, &element);
        append_child(&panel, &element);
    });
    root.layout().expect("layout");
    assert!(uno_element::is_live(&sut));
    measure_again(&root, &sut);
    assert_eq!(take_log(), vec![('i', addr(&sut))]);
}
