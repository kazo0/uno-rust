//! Tab navigation tests (TREE-06): code-built trees driven through `window_input` (D-02, D-17).
//!
//! Written from WinUI `focusmgr.cpp` (`GetNextTabStop`, `GetPreviousTabStop`,
//! `GetTabStopCandidateElement`, `ProcessTabStop`, `FindNextFocus`) and Uno
//! `FocusManager.mux.cs` first; the inherited Uno `FocusTests` rows that need only tab
//! navigation are ported at the end under their mapped names.

mod support;

use std::ffi::c_void;

use uno_base::Strong;
use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT;
use uno_element::{
    ContentControl, EventIndex, FocusManager, FocusState, Panel, RoutedEventArgs, StackPanel,
    UIElement, UIElementCollection, window_input,
};
use uno_host::input_event::{InputEvent, InputKind};
use uno_meta::tables::EVENT_UIELEMENT_KEYDOWN;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const KEY_DOWN: EventIndex = EventIndex(EVENT_UIELEMENT_KEYDOWN);
const TS: u64 = 1_000_000;
const VK_TAB: u32 = 9;

fn send_key(root: &support::TestRoot, key: u32, modifiers: u32) -> bool {
    let event = InputEvent::new(InputKind::KeyDown, TS)
        .with_key(key, 0x0F, 1)
        .with_modifiers(modifiers);
    window_input(&root.content_root(), &event)
        .expect("valid input event")
        .handled
}

fn send_tab(root: &support::TestRoot) -> bool {
    send_key(root, VK_TAB, 0)
}

fn send_shift_tab(root: &support::TestRoot) -> bool {
    send_key(root, VK_TAB, VIRTUAL_KEY_MODIFIER_SHIFT)
}

fn focused(root: &support::TestRoot) -> Option<usize> {
    FocusManager::get_focused_element(&root.content_root().xaml_root())
        .map(|element| &*element as *const DependencyObject as usize)
}

fn addr(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

fn append(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

/// Root StackPanel with three focusable `ContentControl`s A, B and C.
fn three_controls() -> (
    support::TestRoot,
    Strong<DependencyObject>,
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
    let c = ContentControl::create();
    append(&panel, &a);
    append(&panel, &b);
    append(&panel, &c);
    root.set_content(&panel);
    (root, a, b, c)
}

// ---- Task 1 tracer ----

#[test]
fn tracer_tab_and_shift_tab_move_keyboard_focus_through_three_controls() {
    let (root, a, b, c) = three_controls();
    assert!(UIElement::focus(&a, FocusState::Keyboard));

    assert!(send_tab(&root), "Tab from A is handled");
    assert_eq!(focused(&root), Some(addr(&b)), "Tab moves A -> B");
    assert_eq!(UIElement::focus_state(&b), FocusState::Keyboard);

    assert!(send_tab(&root), "Tab from B is handled");
    assert_eq!(focused(&root), Some(addr(&c)), "Tab moves B -> C");
    assert_eq!(UIElement::focus_state(&c), FocusState::Keyboard);

    assert!(send_tab(&root), "Tab from C wraps");
    assert_eq!(focused(&root), Some(addr(&a)), "Tab wraps C -> A");
    assert_eq!(UIElement::focus_state(&a), FocusState::Keyboard);

    assert!(send_shift_tab(&root), "Shift+Tab from A wraps backwards");
    assert_eq!(focused(&root), Some(addr(&c)), "Shift+Tab wraps A -> C");
    assert_eq!(UIElement::focus_state(&c), FocusState::Keyboard);
}

extern "C" fn handle_key_down(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    args.set_handled(true);
}

#[test]
fn handled_tab_key_down_moves_no_focus() {
    let (root, a, b, _c) = three_controls();
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    UIElement::add_handler(&a, KEY_DOWN, handle_key_down, std::ptr::null_mut(), None, false);

    let handled = send_tab(&root);

    assert!(handled, "the handler marked the key handled");
    assert_eq!(focused(&root), Some(addr(&a)), "a handled Tab moves nothing");
    assert_ne!(focused(&root), Some(addr(&b)));
}
