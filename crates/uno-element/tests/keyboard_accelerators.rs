//! Keyboard accelerator tests (TREE-06): code-built trees driven through `window_input` (D-02,
//! D-17).
//!
//! Written from WinUI `KeyboardAcceleratorUtility.cpp` and `KeyboardInputProcessor.cpp` first;
//! the ported Uno `KeyboardAcceleratorTests` cases follow their upstream names at the end.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_CONTROL;
use uno_element::{
    ContentControl, FocusState, Grid, KeyboardAccelerator, KeyboardAcceleratorCollection,
    KeyboardAcceleratorInvokedEventArgs, RoutedEventArgs, UIElement, window_input,
};
use uno_host::input_event::{InputEvent, InputKind};
use uno_props::DependencyObject;
use uno_types::SizeF;

const TS: u64 = 1_000_000;
const VK_S: u32 = 83;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct InvokedRecord {
    accelerator: usize,
    element: usize,
    handled_before: bool,
}

thread_local! {
    static INVOKED: RefCell<Vec<InvokedRecord>> = const { RefCell::new(Vec::new()) };
}

fn addr(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

fn take_invoked() -> Vec<InvokedRecord> {
    INVOKED.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// Records the `Invoked` args; a non-null `ctx` marks the args handled.
extern "C" fn on_invoked(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let invoked = args
        .payload::<KeyboardAcceleratorInvokedEventArgs>()
        .expect("KeyboardAcceleratorInvokedEventArgs payload");
    INVOKED.with(|log| {
        log.borrow_mut().push(InvokedRecord {
            accelerator: invoked.keyboard_accelerator().map(|e| addr(e)).unwrap_or(0),
            element: invoked.element().map(|e| addr(e)).unwrap_or(0),
            handled_before: invoked.handled(),
        })
    });
    if !ctx.is_null() {
        args.payload_mut::<KeyboardAcceleratorInvokedEventArgs>()
            .expect("KeyboardAcceleratorInvokedEventArgs payload")
            .set_handled(true);
    }
}

fn key_event(key: u32, modifiers: u32) -> InputEvent<'static> {
    InputEvent::new(InputKind::KeyDown, TS)
        .with_key(key, 0x1F, 1)
        .with_modifiers(modifiers)
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) -> uno_element::InputResult {
    window_input(&root.content_root(), event).expect("valid input event")
}

// ---- Task 1 tracer ----

#[test]
fn tracer_ctrl_s_pressed_anywhere_in_the_root_invokes_an_elements_keyboard_accelerator() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let grid = Grid::create();
    let first = ContentControl::create();
    let second = ContentControl::create();
    support::append_child(&grid, &first);
    support::append_child(&grid, &second);
    root.set_content(&grid);

    let accelerator = KeyboardAccelerator::create();
    KeyboardAccelerator::set_key(&accelerator, VK_S).expect("key");
    KeyboardAccelerator::set_modifiers(&accelerator, VIRTUAL_KEY_MODIFIER_CONTROL)
        .expect("modifiers");
    let collection = UIElement::keyboard_accelerators(&second);
    KeyboardAcceleratorCollection::add(&collection, &accelerator).expect("add accelerator");
    let token = KeyboardAccelerator::add_invoked_handler(
        &accelerator,
        on_invoked,
        std::ptr::null_mut(),
        None,
    );
    assert!(UIElement::focus(&first, FocusState::Programmatic));

    // S with Control held, focus on the other control: the accelerator on `second` fires once.
    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(!result.handled, "an unhandled Invoked leaves the key unhandled");
    let log = take_invoked();
    assert_eq!(log.len(), 1, "Invoked is raised once");
    assert_eq!(log[0].element, addr(&second), "args.Element is the owner element");
    assert_eq!(
        log[0].accelerator,
        addr(&accelerator),
        "args.KeyboardAccelerator is the accelerator"
    );
    assert!(!log[0].handled_before);

    // S with no modifier matches nothing.
    let result = send(&root, &key_event(VK_S, 0));
    assert!(!result.handled);
    assert!(take_invoked().is_empty(), "exact modifiers required");

    // A handler that marks the args handled makes window_input report the key handled.
    assert!(KeyboardAccelerator::remove_handler(&accelerator, token));
    KeyboardAccelerator::add_invoked_handler(
        &accelerator,
        on_invoked,
        addr(&accelerator) as *mut c_void,
        None,
    );
    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(result.handled, "handled Invoked reports the key handled");
    let log = take_invoked();
    assert_eq!(log.len(), 1);
    assert!(!log[0].handled_before);
}
