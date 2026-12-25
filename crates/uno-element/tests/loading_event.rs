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
    Border, ContentControl, Control, ControlTemplate, EventIndex, FrameworkElement, Grid,
    RoutedEventArgs, TemplateContext, TemplateFactory, UIElement,
};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{EVENT_FRAMEWORKELEMENT_LOADING, TYPE_CONTENTCONTROL};
use uno_props::DependencyObject;
use uno_types::SizeF;

const LOADING: EventIndex = EventIndex(EVENT_FRAMEWORKELEMENT_LOADING);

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
    UIElement::add_handler(element, LOADING, on_loading, std::ptr::null_mut(), None, false);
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
        LOADING,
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
