//! Focus core tests (TREE-06): code-built trees driven through `UIElement::focus` (D-11, D-17).
//!
//! Written from WinUI `focusmgr.cpp` (`SetFocusedElement`, `UpdateFocus`) and Uno
//! `FocusManager.mux.cs` first; the Uno focus tests that need only what this plan built are
//! ported at the end under their mapped names.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    ContentControl, EventIndex, FocusManager, FocusState, RoutedEventArgs, StackPanel, UIElement,
};
use uno_meta::tables::{EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_LOSTFOCUS};
use uno_props::DependencyObject;
use uno_types::SizeF;

const LOST_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_LOSTFOCUS);
const GOT_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_GOTFOCUS);

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

thread_local! {
    static EVENT_LOG: RefCell<Vec<(&'static str, usize)>> = const { RefCell::new(Vec::new()) };
}

fn take_log() -> Vec<(&'static str, usize)> {
    EVENT_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

extern "C" fn record_lost(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    EVENT_LOG.with(|log| log.borrow_mut().push(("lost", addr(sender))));
}

extern "C" fn record_got(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    EVENT_LOG.with(|log| log.borrow_mut().push(("got", addr(sender))));
}

fn watch(element: &Strong<DependencyObject>) {
    UIElement::add_handler(element, LOST_FOCUS, record_lost, std::ptr::null_mut(), None, false);
    UIElement::add_handler(element, GOT_FOCUS, record_got, std::ptr::null_mut(), None, false);
}

/// Two `ContentControl`s in a `StackPanel` under a `TestRoot`.
fn two_controls() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let a = ContentControl::create();
    let b = ContentControl::create();
    support::append_child(&panel, &a);
    support::append_child(&panel, &b);
    root.set_content(&panel);
    (root, a, b)
}

#[test]
fn focus_moves_between_controls_with_focus_state_and_events() {
    let (root, a, b) = two_controls();
    watch(&a);
    watch(&b);
    let xaml_root = root.content_root().xaml_root();

    assert!(UIElement::focus(&a, FocusState::Programmatic), "a is focusable");
    assert_eq!(UIElement::focus_state(&a), FocusState::Programmatic);
    assert!(
        FocusManager::get_focused_element(&xaml_root)
            .is_some_and(|focused| focused.ptr_eq(&a)),
        "a is the focused element"
    );
    let log = take_log();
    assert_eq!(log, vec![("got", addr(&a))], "GotFocus on a");

    assert!(UIElement::focus(&b, FocusState::Keyboard), "b is focusable");
    assert_eq!(UIElement::focus_state(&a), FocusState::Unfocused);
    assert_eq!(UIElement::focus_state(&b), FocusState::Keyboard);
    assert!(
        FocusManager::get_focused_element(&xaml_root)
            .is_some_and(|focused| focused.ptr_eq(&b)),
        "b is the focused element"
    );
    let log = take_log();
    assert_eq!(
        log,
        vec![("lost", addr(&a)), ("got", addr(&b))],
        "LostFocus on a then GotFocus on b"
    );

    assert!(
        !UIElement::focus(&a, FocusState::Unfocused),
        "Focus(Unfocused) is refused"
    );
    assert_eq!(UIElement::focus_state(&b), FocusState::Keyboard, "focus is unchanged");
    assert!(
        FocusManager::get_focused_element(&xaml_root)
            .is_some_and(|focused| focused.ptr_eq(&b)),
        "focus is still on b"
    );
}
