//! `FocusManager.TryMoveFocusAsync` / `TryFocusAsync` and the `FocusAsyncValidation` event-order
//! harness (plan 08-27, gap G6).
//!
//! Ported tests:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs
//!
//! The upstream trees are XAML strings; they are rebuilt in code (D-17). Buttons carry no
//! control template here (no theme is loaded in uno-element), so each Button gets the explicit
//! `Height` its Fluent template would give it, which XY navigation needs to rank it.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    AsyncStatus, Button, FocusManager, FocusMovementResult, FocusNavigationDirection, FocusState,
    Panel, StackPanel, UIElement, UIElementCollection,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

thread_local! {
    static COMPLETED: RefCell<Vec<FocusMovementResult>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn on_completed(_ctx: *mut c_void, result: FocusMovementResult) {
    COMPLETED.with(|log| log.borrow_mut().push(result));
}

fn new_root() -> support::TestRoot {
    support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 400.0,
        },
        1.0,
    )
}

fn set_f64(element: &DependencyObject, property: u32, value: f64) {
    element
        .set_value(PropertyIndex(property), Value::F64(value))
        .expect("f64 property");
}

fn append(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

/// `<Button Width='50' Content='...'/>` with the template's height.
fn button() -> Strong<DependencyObject> {
    let button = Button::create();
    set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 32.0);
    button
}

fn is_focused(root: &support::TestRoot, element: &Strong<DependencyObject>) -> bool {
    FocusManager::get_focused_element(&root.content_root().xaml_root())
        .is_some_and(|focused| focused.ptr_eq(element))
}

/// Tracer: `TryMoveFocusAsync(Next)` moves focus from the first Button to the second and its
/// operation is already completed with `Succeeded == true` when the call returns.
#[test]
fn try_move_focus_async_next_succeeds() {
    let root = new_root();
    let panel = StackPanel::create();
    let first = button();
    let second = button();
    append(&panel, &first);
    append(&panel, &second);
    root.set_content(&panel);
    root.layout().expect("layout");
    assert!(UIElement::focus(&first, FocusState::Keyboard));

    COMPLETED.with(|log| log.borrow_mut().clear());
    let operation = FocusManager::try_move_focus_async(FocusNavigationDirection::Next);
    assert_eq!(operation.status(), AsyncStatus::Completed);
    assert!(is_focused(&root, &second));
    let result = operation.get_results().expect("completed");
    assert!(result.succeeded);
    operation.set_completed(on_completed, std::ptr::null_mut());
    assert_eq!(COMPLETED.with(|log| log.borrow().clone()), vec![result]);
    // `FocusMovement(xyFocusOptions, Next, nullptr)` focuses with FocusState::Programmatic.
    assert_eq!(UIElement::focus_state(&second), FocusState::Programmatic);
}
