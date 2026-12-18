//! Keyboard accelerator tests (TREE-06): code-built trees driven through `window_input` (D-02,
//! D-17).
//!
//! Written from WinUI `KeyboardAcceleratorUtility.cpp` and `KeyboardInputProcessor.cpp` first;
//! the ported Uno `KeyboardAcceleratorTests` cases follow their upstream names at the end.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::keyboard::{
    VIRTUAL_KEY_MODIFIER_CONTROL, VIRTUAL_KEY_MODIFIER_MENU, VIRTUAL_KEY_MODIFIER_SHIFT,
};
use uno_element::{
    ContentControl, EventIndex, FocusManager, FocusState, Grid, HandlerToken, KeyboardAccelerator,
    KeyboardAcceleratorCollection, KeyboardAcceleratorInvokedEventArgs, Panel,
    ProcessKeyboardAcceleratorEventArgs, RoutedEventArgs, StackPanel, UIElement,
    UIElementCollection, window_input,
};
use uno_host::input_event::{InputEvent, InputKind, UNO_INPUT_FLAG_KEY_WAS_DOWN};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_PROCESSKEYBOARDACCELERATORS, PROP_CONTROL_ISENABLED,
};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const TS: u64 = 1_000_000;
const VK_TAB: u32 = 9;
const VK_S: u32 = 83;
const VK_Q: u32 = 81;
const VK_F5: u32 = 116;
const PROCESS_KEYBOARD_ACCELERATORS: EventIndex =
    EventIndex(EVENT_UIELEMENT_PROCESSKEYBOARDACCELERATORS);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct InvokedRecord {
    accelerator: usize,
    element: usize,
    handled_before: bool,
}

thread_local! {
    static INVOKED: RefCell<Vec<InvokedRecord>> = const { RefCell::new(Vec::new()) };
    static PKA_LOG: RefCell<Vec<(usize, u32, u32, bool)>> = const { RefCell::new(Vec::new()) };
    static EXTRA_TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn take_pka_log() -> Vec<(usize, u32, u32, bool)> {
    PKA_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn mark() -> *mut c_void {
    std::ptr::dangling_mut::<c_void>()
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

fn key_event_with(
    kind: InputKind,
    key: u32,
    modifiers: u32,
    flags: u32,
    repeat_count: u32,
) -> InputEvent<'static> {
    InputEvent::new(kind, TS)
        .with_key(key, 0x1F, repeat_count)
        .with_modifiers(modifiers)
        .with_flags(flags)
}

fn key_event(key: u32, modifiers: u32) -> InputEvent<'static> {
    key_event_with(InputKind::KeyDown, key, modifiers, 0, 1)
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) -> uno_element::InputResult {
    window_input(&root.content_root(), event).expect("valid input event")
}

fn add_accelerator(
    owner: &Strong<DependencyObject>,
    key: u32,
    modifiers: u32,
) -> Strong<DependencyObject> {
    let accelerator = KeyboardAccelerator::create();
    KeyboardAccelerator::set_key(&accelerator, key).expect("key");
    KeyboardAccelerator::set_modifiers(&accelerator, modifiers).expect("modifiers");
    let collection = UIElement::keyboard_accelerators(owner);
    KeyboardAcceleratorCollection::add(&collection, &accelerator).expect("add accelerator");
    accelerator
}

fn watch(accelerator: &Strong<DependencyObject>, mark_handled: bool) -> HandlerToken {
    KeyboardAccelerator::add_invoked_handler(
        accelerator,
        on_invoked,
        if mark_handled {
            mark()
        } else {
            std::ptr::null_mut()
        },
        None,
    )
}

fn tree(children: &[&Strong<DependencyObject>]) -> support::TestRoot {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 400.0,
        },
        1.0,
    );
    let grid = Grid::create();
    for child in children {
        support::append_child(&grid, child);
    }
    root.set_content(&grid);
    root
}

fn focused(root: &support::TestRoot) -> Option<usize> {
    FocusManager::get_focused_element(&root.content_root().xaml_root()).map(|e| addr(&e))
}

extern "C" fn on_process_keyboard_accelerators(
    ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let pka = args
        .payload_mut::<ProcessKeyboardAcceleratorEventArgs>()
        .expect("ProcessKeyboardAcceleratorEventArgs payload");
    PKA_LOG.with(|log| {
        log.borrow_mut()
            .push((addr(sender), pka.key(), pka.modifiers(), pka.handled()))
    });
    if !ctx.is_null() {
        pka.set_handled(true);
    }
}

extern "C" fn on_invoked_remove_self(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let invoked = args
        .payload::<KeyboardAcceleratorInvokedEventArgs>()
        .expect("KeyboardAcceleratorInvokedEventArgs payload");
    let element = invoked.element().expect("element").clone();
    let accelerator = invoked.keyboard_accelerator().expect("accelerator").clone();
    INVOKED.with(|log| {
        log.borrow_mut().push(InvokedRecord {
            accelerator: addr(&accelerator),
            element: addr(&element),
            handled_before: invoked.handled(),
        })
    });
    let collection = UIElement::keyboard_accelerators(&element);
    KeyboardAcceleratorCollection::remove(&collection, &accelerator);
}

extern "C" fn on_invoked_remove_self_and_add_elsewhere(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let invoked = args
        .payload::<KeyboardAcceleratorInvokedEventArgs>()
        .expect("KeyboardAcceleratorInvokedEventArgs payload");
    let element = invoked.element().expect("element").clone();
    let accelerator = invoked.keyboard_accelerator().expect("accelerator").clone();
    INVOKED.with(|log| {
        log.borrow_mut().push(InvokedRecord {
            accelerator: addr(&accelerator),
            element: addr(&element),
            handled_before: invoked.handled(),
        })
    });
    let collection = UIElement::keyboard_accelerators(&element);
    KeyboardAcceleratorCollection::remove(&collection, &accelerator);
    let target = EXTRA_TARGET.with(|slot| slot.borrow().clone());
    if let Some(target) = target {
        let added = add_accelerator(&target, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
        watch(&added, false);
    }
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

// ---- Task 2 behaviours ----

#[test]
fn route_accelerator_wins_over_a_global_accelerator_elsewhere() {
    let route_control = ContentControl::create();
    let other_control = ContentControl::create();
    let root = tree(&[&route_control, &other_control]);
    let route_accelerator = add_accelerator(&route_control, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    let other_accelerator = add_accelerator(&other_control, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&route_accelerator, true);
    watch(&other_accelerator, true);
    assert!(UIElement::focus(&route_control, FocusState::Programmatic));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(result.handled);
    let log = take_invoked();
    assert_eq!(
        log.len(),
        1,
        "the accelerator on the focused element's route wins over one elsewhere in the tree"
    );
    assert_eq!(log[0].element, addr(&route_control));
}

#[test]
fn accelerator_on_the_focused_element_is_invoked() {
    let control = ContentControl::create();
    let root = tree(&[&control]);
    let accelerator = add_accelerator(&control, VK_F5, 0);
    watch(&accelerator, true);
    assert!(UIElement::focus(&control, FocusState::Programmatic));

    let result = send(&root, &key_event(VK_F5, 0));

    assert!(result.handled);
    let log = take_invoked();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].element, addr(&control));
}

#[test]
fn scope_owner_limits_the_accelerator_to_focus_inside_the_owner() {
    let scope_panel = StackPanel::create();
    let inner = ContentControl::create();
    support::append_child(&scope_panel, &inner);
    let outside = ContentControl::create();
    let root = tree(&[&scope_panel, &outside]);
    let accelerator = add_accelerator(&inner, VK_Q, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::set_scope_owner(&accelerator, Some(&scope_panel)).expect("scope owner");
    watch(&accelerator, true);

    assert!(UIElement::focus(&inner, FocusState::Programmatic));
    let result = send(&root, &key_event(VK_Q, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(result.handled);
    let log = take_invoked();
    assert_eq!(log.len(), 1, "focus inside the scope owner invokes the accelerator");
    assert_eq!(log[0].element, addr(&inner));

    assert!(UIElement::focus(&outside, FocusState::Programmatic));
    let result = send(&root, &key_event(VK_Q, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(!result.handled);
    assert!(
        take_invoked().is_empty(),
        "focus outside the scope owner never invokes the accelerator"
    );
}

#[test]
fn disabled_accelerator_is_skipped_and_a_later_enabled_duplicate_wins() {
    let first = ContentControl::create();
    let second = ContentControl::create();
    let focused_control = ContentControl::create();
    let root = tree(&[&first, &second, &focused_control]);
    let disabled = add_accelerator(&first, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::set_is_enabled(&disabled, false).expect("IsEnabled");
    let enabled = add_accelerator(&second, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&disabled, true);
    watch(&enabled, true);
    assert!(UIElement::focus(&focused_control, FocusState::Programmatic));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(result.handled);
    let log = take_invoked();
    assert_eq!(log.len(), 1, "the disabled accelerator is skipped");
    assert_eq!(log[0].accelerator, addr(&enabled));
    assert_eq!(log[0].element, addr(&second));
}

#[test]
fn collapsed_owner_and_collapsed_ancestor_accelerators_are_not_invoked() {
    let collapsed_panel = StackPanel::create();
    let inside = ContentControl::create();
    support::append_child(&collapsed_panel, &inside);
    let focused_control = ContentControl::create();
    let root = tree(&[&collapsed_panel, &focused_control]);
    let accelerator = add_accelerator(&inside, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&accelerator, true);
    assert!(UIElement::focus(&focused_control, FocusState::Programmatic));

    support::set_visibility(&inside, false);
    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(!result.handled);
    assert!(take_invoked().is_empty(), "a collapsed owner never invokes");

    support::set_visibility(&inside, true);
    support::set_visibility(&collapsed_panel, false);
    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(!result.handled);
    assert!(
        take_invoked().is_empty(),
        "a collapsed ancestor hides the owner's accelerator"
    );

    support::set_visibility(&collapsed_panel, true);
    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(result.handled);
    assert_eq!(take_invoked().len(), 1, "once visible the accelerator invokes");
}

#[test]
fn disabled_owner_control_accelerator_is_not_invoked() {
    let disabled_control = ContentControl::create();
    disabled_control
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false))
        .expect("IsEnabled");
    let focused_control = ContentControl::create();
    let root = tree(&[&disabled_control, &focused_control]);
    let accelerator = add_accelerator(&disabled_control, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&accelerator, true);
    assert!(UIElement::focus(&focused_control, FocusState::Programmatic));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(!result.handled);
    assert!(
        take_invoked().is_empty(),
        "a disabled Control owner never invokes its accelerator"
    );
}

#[test]
fn removed_owner_accelerator_is_not_invoked() {
    let removed = ContentControl::create();
    let focused_control = ContentControl::create();
    let root = tree(&[&removed, &focused_control]);
    let accelerator = add_accelerator(&removed, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&accelerator, true);
    let grid = removed.parent().expect("grid parent");
    let children = Panel::children(&grid).expect("grid children");
    assert!(UIElementCollection::remove(
        &children,
        &Value::Object(removed.clone())
    ));
    assert!(UIElement::focus(&focused_control, FocusState::Programmatic));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(!result.handled);
    assert!(
        take_invoked().is_empty(),
        "an owner removed from the live tree never invokes"
    );
}

#[test]
fn modifiers_must_match_exactly() {
    let control = ContentControl::create();
    let root = tree(&[&control]);
    let accelerator = add_accelerator(
        &control,
        VK_S,
        VIRTUAL_KEY_MODIFIER_CONTROL | VIRTUAL_KEY_MODIFIER_SHIFT,
    );
    watch(&accelerator, true);
    assert!(UIElement::focus(&control, FocusState::Programmatic));

    for modifiers in [
        VIRTUAL_KEY_MODIFIER_CONTROL,
        VIRTUAL_KEY_MODIFIER_SHIFT,
        VIRTUAL_KEY_MODIFIER_CONTROL | VIRTUAL_KEY_MODIFIER_SHIFT | VIRTUAL_KEY_MODIFIER_MENU,
    ] {
        let result = send(&root, &key_event(VK_S, modifiers));
        assert!(
            !result.handled,
            "modifiers {modifiers:#x} must not match Control+Shift"
        );
        assert!(take_invoked().is_empty());
    }

    let result = send(
        &root,
        &key_event(
            VK_S,
            VIRTUAL_KEY_MODIFIER_CONTROL | VIRTUAL_KEY_MODIFIER_SHIFT,
        ),
    );
    assert!(result.handled);
    assert_eq!(take_invoked().len(), 1);
}

#[test]
fn unhandled_invoked_stops_the_collection_search_and_continues_to_process_keyboard_accelerators() {
    // ProcessAllLiveAccelerators: "We found an accelerator to try invoking - even if it wasn't
    // handled, we don't need to look any further" (KeyboardAcceleratorUtility.cpp).
    let owner = ContentControl::create();
    let focused_control = ContentControl::create();
    let root = tree(&[&owner, &focused_control]);
    let first = add_accelerator(&owner, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    let second = add_accelerator(&owner, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&first, false);
    watch(&second, false);
    assert!(UIElement::focus(&focused_control, FocusState::Programmatic));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(!result.handled);
    let log = take_invoked();
    assert_eq!(
        log.len(),
        1,
        "the search stops at the first matching accelerator even when it is not handled"
    );
    assert_eq!(log[0].accelerator, addr(&first));

    // ProcessKeyboardAccelerators: ProcessKeyboardAccelerators.cpp: "If any of these gets
    // handled, we don't need to do the rest". An unhandled Invoked continues to the element's
    // ProcessKeyboardAccelerators event.
    let control = ContentControl::create();
    let root = tree(&[&control]);
    let accelerator = add_accelerator(&control, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&accelerator, false);
    UIElement::add_handler(
        &control,
        PROCESS_KEYBOARD_ACCELERATORS,
        on_process_keyboard_accelerators,
        mark(),
        None,
        false,
    );
    assert!(UIElement::focus(&control, FocusState::Programmatic));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(result.handled, "the ProcessKeyboardAccelerators handler handled the key");
    assert_eq!(take_invoked().len(), 1);
    assert_eq!(take_pka_log().len(), 1);
}

#[test]
fn process_keyboard_accelerators_raised_on_each_element_on_the_route_with_key_and_modifiers() {
    let control = ContentControl::create();
    let root = tree(&[&control]);
    let grid = control.parent().expect("grid parent");
    UIElement::add_handler(
        &control,
        PROCESS_KEYBOARD_ACCELERATORS,
        on_process_keyboard_accelerators,
        std::ptr::null_mut(),
        None,
        false,
    );
    UIElement::add_handler(
        &grid,
        PROCESS_KEYBOARD_ACCELERATORS,
        on_process_keyboard_accelerators,
        std::ptr::null_mut(),
        None,
        false,
    );
    assert!(UIElement::focus(&control, FocusState::Programmatic));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(!result.handled);
    assert_eq!(
        take_pka_log(),
        vec![
            (addr(&control), VK_S, VIRTUAL_KEY_MODIFIER_CONTROL, false),
            (addr(&grid), VK_S, VIRTUAL_KEY_MODIFIER_CONTROL, false),
        ],
        "ProcessKeyboardAccelerators is raised on each element of the KeyDown route, target first"
    );
}

#[test]
fn process_keyboard_accelerators_handled_stops_accelerator_processing() {
    let control = ContentControl::create();
    let root = tree(&[&control]);
    let grid = control.parent().expect("grid parent");
    let accelerator = add_accelerator(&grid, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&accelerator, true);
    UIElement::add_handler(
        &control,
        PROCESS_KEYBOARD_ACCELERATORS,
        on_process_keyboard_accelerators,
        mark(),
        None,
        false,
    );
    assert!(UIElement::focus(&control, FocusState::Programmatic));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(result.handled);
    assert!(
        take_invoked().is_empty(),
        "marking ProcessKeyboardAccelerators handled stops the accelerator on an ancestor"
    );
    assert_eq!(take_pka_log().len(), 1);
}

#[test]
fn try_invoke_keyboard_accelerator_searches_the_subtree_and_sets_handled() {
    let subtree = StackPanel::create();
    let child = ContentControl::create();
    support::append_child(&subtree, &child);
    let sibling = ContentControl::create();
    let _root = tree(&[&subtree, &sibling]);
    let in_subtree = add_accelerator(&child, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    let outside = add_accelerator(&sibling, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&in_subtree, true);
    watch(&outside, true);
    assert!(UIElement::focus(&sibling, FocusState::Programmatic));

    let mut args = ProcessKeyboardAcceleratorEventArgs::new(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    UIElement::try_invoke_keyboard_accelerator(&subtree, &mut args);

    assert!(args.handled(), "a handled match sets args.handled");
    let log = take_invoked();
    assert_eq!(log.len(), 1, "only the subtree is searched");
    assert_eq!(log[0].element, addr(&child));
}

#[test]
fn try_invoke_keyboard_accelerator_skips_locally_scoped_accelerators() {
    let scoped_panel = StackPanel::create();
    let try_invoke_panel = StackPanel::create();
    let inner_panel = StackPanel::create();
    let button1 = ContentControl::create();
    let button2 = ContentControl::create();
    let focused_control = ContentControl::create();
    support::append_child(&inner_panel, &button1);
    support::append_child(&inner_panel, &button2);
    support::append_child(&try_invoke_panel, &inner_panel);
    support::append_child(&try_invoke_panel, &focused_control);
    let _root = tree(&[&scoped_panel, &try_invoke_panel]);

    let locally_scoped = add_accelerator(&button1, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::set_scope_owner(&locally_scoped, Some(&inner_panel))
        .expect("scope owner");
    let global = add_accelerator(&button1, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    let elsewhere_scoped = add_accelerator(&button2, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::set_scope_owner(&elsewhere_scoped, Some(&scoped_panel))
        .expect("scope owner");
    watch(&locally_scoped, true);
    watch(&global, true);
    watch(&elsewhere_scoped, true);
    assert!(UIElement::focus(&focused_control, FocusState::Programmatic));

    let mut args = ProcessKeyboardAcceleratorEventArgs::new(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    UIElement::try_invoke_keyboard_accelerator(&inner_panel, &mut args);

    assert!(args.handled());
    let log = take_invoked();
    assert_eq!(log.len(), 1, "only the global accelerator is invokable");
    assert_eq!(log[0].accelerator, addr(&global));
    assert_eq!(log[0].element, addr(&button1));
}

#[test]
fn repeat_key_down_invokes_again_and_key_up_does_not() {
    let control = ContentControl::create();
    let root = tree(&[&control]);
    let accelerator = add_accelerator(&control, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&accelerator, true);
    assert!(UIElement::focus(&control, FocusState::Programmatic));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(result.handled);
    assert_eq!(take_invoked().len(), 1);

    let result = send(
        &root,
        &key_event_with(
            InputKind::KeyDown,
            VK_S,
            VIRTUAL_KEY_MODIFIER_CONTROL,
            UNO_INPUT_FLAG_KEY_WAS_DOWN,
            2,
        ),
    );
    assert!(result.handled);
    assert_eq!(take_invoked().len(), 1, "a repeat KeyDown invokes again");

    let result = send(
        &root,
        &key_event_with(InputKind::KeyUp, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL, 0, 1),
    );
    assert!(!result.handled);
    assert!(take_invoked().is_empty(), "KeyUp never invokes an accelerator");
}

#[test]
fn invoked_handler_removing_the_accelerator_is_safe_and_visible_on_the_next_key() {
    let control = ContentControl::create();
    let root = tree(&[&control]);
    let accelerator = add_accelerator(&control, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::add_invoked_handler(
        &accelerator,
        on_invoked_remove_self,
        std::ptr::null_mut(),
        None,
    );
    assert!(UIElement::focus(&control, FocusState::Programmatic));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(!result.handled);
    assert_eq!(take_invoked().len(), 1);

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(!result.handled);
    assert!(
        take_invoked().is_empty(),
        "the accelerator removed by its Invoked handler is gone on the next key"
    );
}

#[test]
fn invoked_handler_adding_an_accelerator_is_safe_and_visible_on_the_next_key() {
    let source = ContentControl::create();
    let target = ContentControl::create();
    let focused_control = ContentControl::create();
    let root = tree(&[&source, &target, &focused_control]);
    let accelerator = add_accelerator(&source, VK_S, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::add_invoked_handler(
        &accelerator,
        on_invoked_remove_self_and_add_elsewhere,
        std::ptr::null_mut(),
        None,
    );
    EXTRA_TARGET.with(|slot| *slot.borrow_mut() = Some(target.clone()));
    assert!(UIElement::focus(&focused_control, FocusState::Programmatic));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(!result.handled);
    let log = take_invoked();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].element, addr(&source));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(!result.handled);
    let log = take_invoked();
    assert_eq!(log.len(), 1, "the added accelerator is visible on the next key");
    assert_eq!(log[0].element, addr(&target));
    EXTRA_TARGET.with(|slot| *slot.borrow_mut() = None);
}

#[test]
fn tab_with_no_accelerator_still_moves_focus() {
    let a = ContentControl::create();
    let b = ContentControl::create();
    let root = tree(&[&a, &b]);
    assert!(UIElement::focus(&a, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_TAB, 0));

    assert!(result.handled);
    assert_eq!(focused(&root), Some(addr(&b)));
}
