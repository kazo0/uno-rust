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
    Button, ContentControl, EventIndex, FocusManager, FocusState, Grid, HandlerToken, KeyRoutedEventArgs,
    KeyboardAccelerator, KeyboardAcceleratorCollection, KeyboardAcceleratorInvokedEventArgs,
    Panel, ProcessKeyboardAcceleratorEventArgs, RoutedEventArgs, StackPanel, UIElement,
    UIElementCollection, UIElementOverrides, window_input,
};
use uno_host::input_event::{InputEvent, InputKind, UNO_INPUT_FLAG_KEY_WAS_DOWN};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_PROCESSKEYBOARDACCELERATORS,
    PROP_CONTROL_ISENABLED,
    PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED, TYPE_BUTTON,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::SizeF;

const TS: u64 = 1_000_000;
const VK_BACK: u32 = 8;
const VK_TAB: u32 = 9;
const VK_1: u32 = 49;
const VK_2: u32 = 50;
const VK_A: u32 = 65;
const VK_Q: u32 = 81;
const VK_S: u32 = 83;
const VK_F5: u32 = 116;
const VK_EQUAL: u32 = 187;
const PROCESS_KEYBOARD_ACCELERATORS: EventIndex =
    EventIndex(EVENT_UIELEMENT_PROCESSKEYBOARDACCELERATORS);
const KEY_DOWN: EventIndex = EventIndex(EVENT_UIELEMENT_KEYDOWN);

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
    static ORDER: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static TRY_INVOKE_TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static TRY_INVOKE_FIRED: RefCell<bool> = const { RefCell::new(false) };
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

// ---- Ported Uno KeyboardAcceleratorTests ----
// uno@2644c82a6f src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs
//
// Cases that need only accelerators, focus and key input are ported under their mapped names;
// templated `Button`s become code-built `ContentControl`s (D-17) and keys are sent through
// `window_input`. The rest are dispositioned in the inventory with the missing feature named.

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

fn record_order(entry: String) {
    ORDER.with(|order| order.borrow_mut().push(entry));
}

fn take_order() -> Vec<String> {
    ORDER.with(|order| std::mem::take(&mut *order.borrow_mut()))
}

fn name_of(label: usize) -> &'static str {
    match label {
        1 => "focused",
        2 => "root",
        _ => "other",
    }
}

extern "C" fn on_order_pka(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let pka = args
        .payload_mut::<ProcessKeyboardAcceleratorEventArgs>()
        .expect("ProcessKeyboardAcceleratorEventArgs payload");
    record_order(format!(
        "{}ProcessKeyboardAccelerators:{}",
        name_of(ctx as usize),
        pka.key()
    ));
    if ctx as usize == 2 {
        pka.set_handled(true);
    }
}

extern "C" fn on_order_keydown(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let key = args
        .payload::<KeyRoutedEventArgs>()
        .map(|a| a.key())
        .unwrap_or(0);
    record_order(format!(
        "{}KeyDown:{}{}",
        name_of(ctx as usize),
        key,
        if args.handled() { ":Handled" } else { "" }
    ));
}

extern "C" fn on_order_invoked(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let invoked = args
        .payload::<KeyboardAcceleratorInvokedEventArgs>()
        .expect("KeyboardAcceleratorInvokedEventArgs payload");
    let key = invoked
        .keyboard_accelerator()
        .map(|a| KeyboardAccelerator::key(a))
        .unwrap_or(0);
    let modifiers = invoked
        .keyboard_accelerator()
        .map(|a| KeyboardAccelerator::modifiers(a))
        .unwrap_or(0);
    record_order(format!("KeyboardAcceleratorInvoked:{key}:{modifiers}"));
}

extern "C" fn on_try_invoke_pka(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let pka = args
        .payload_mut::<ProcessKeyboardAcceleratorEventArgs>()
        .expect("ProcessKeyboardAcceleratorEventArgs payload");
    let target = TRY_INVOKE_TARGET.with(|slot| slot.borrow().clone());
    if let Some(target) = target {
        UIElement::try_invoke_keyboard_accelerator(&target, pka);
    }
    pka.set_handled(true);
    TRY_INVOKE_FIRED.with(|fired| *fired.borrow_mut() = true);
}

#[test]
fn validate_keyboard_accelerator_behavior_with_no_modifiers() {
    let control = ContentControl::create();
    let root = tree(&[&control]);
    let accelerator = add_accelerator(&control, VK_F5, 0);
    // Upstream's Button invokes its automation action when Invoked is not handled, which reports
    // the key handled; the ContentControl stand-in has no automation peer yet (08-01), so the
    // handler marks Handled to keep the single invocation the Button case sees.
    watch(&accelerator, true);
    assert!(UIElement::focus(&control, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_F5, 0));

    assert!(result.handled);
    let log = take_invoked();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].accelerator, addr(&accelerator));
    assert_eq!(log[0].element, addr(&control));
}

#[test]
fn validate_keyboard_accelerator_behavior_with_backspace() {
    let control = ContentControl::create();
    let root = tree(&[&control]);
    let accelerator = add_accelerator(&control, VK_BACK, 0);
    watch(&accelerator, true);
    assert!(UIElement::focus(&control, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_BACK, 0));

    assert!(result.handled);
    let log = take_invoked();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].accelerator, addr(&accelerator));
    assert_eq!(log[0].element, addr(&control));
}

#[test]
fn validate_keyboard_accelerator_behavior_with_multiple_modifiers() {
    let control = ContentControl::create();
    let root = tree(&[&control]);
    let accelerator = add_accelerator(
        &control,
        VK_S,
        VIRTUAL_KEY_MODIFIER_CONTROL | VIRTUAL_KEY_MODIFIER_SHIFT,
    );
    watch(&accelerator, true);
    assert!(UIElement::focus(&control, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(!result.handled);
    assert!(take_invoked().is_empty(), "Control alone does not match");

    let result = send(&root, &key_event(VK_S, VIRTUAL_KEY_MODIFIER_SHIFT));
    assert!(!result.handled);
    assert!(take_invoked().is_empty(), "Shift alone does not match");

    let result = send(
        &root,
        &key_event(
            VK_S,
            VIRTUAL_KEY_MODIFIER_CONTROL | VIRTUAL_KEY_MODIFIER_SHIFT,
        ),
    );
    assert!(result.handled);
    let log = take_invoked();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].accelerator, addr(&accelerator));
    assert_eq!(log[0].element, addr(&control));
}

#[test]
fn validate_keyboard_accelerator_event_invoked_for_ctrl_tab() {
    let control = ContentControl::create();
    let other = ContentControl::create();
    let root = tree(&[&control, &other]);
    let accelerator = add_accelerator(&control, VK_TAB, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&accelerator, true);
    assert!(UIElement::focus(&control, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_TAB, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(result.handled);
    let log = take_invoked();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].accelerator, addr(&accelerator));
    assert_eq!(log[0].element, addr(&control));
    assert_eq!(
        focused(&root),
        Some(addr(&control)),
        "Ctrl+Tab invokes the accelerator instead of moving tab focus"
    );
}

#[test]
fn validate_equals_key_can_be_akeyboard_accelerator() {
    let control = ContentControl::create();
    let root = tree(&[&control]);
    let accelerator = add_accelerator(&control, VK_EQUAL, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&accelerator, true);
    assert!(UIElement::focus(&control, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_EQUAL, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(result.handled);
    let log = take_invoked();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].accelerator, addr(&accelerator));
    assert_eq!(log[0].element, addr(&control));
    assert_eq!(KeyboardAccelerator::key(&accelerator), VK_EQUAL);
    assert_eq!(
        KeyboardAccelerator::modifiers(&accelerator),
        VIRTUAL_KEY_MODIFIER_CONTROL
    );
}

#[test]
fn validate_keyboard_accelerator_event_not_invoked_when_collapsed() {
    let inner_panel = StackPanel::create();
    let button = ContentControl::create();
    support::append_child(&inner_panel, &button);
    let button2 = ContentControl::create();
    let root = tree(&[&inner_panel, &button2]);
    let accelerator = add_accelerator(&button, VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&accelerator, false);
    assert!(UIElement::focus(&button2, FocusState::Keyboard));

    support::set_visibility(&inner_panel, false);
    let result = send(&root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(!result.handled);
    assert!(
        take_invoked().is_empty(),
        "the accelerator is not invoked while its ancestor is collapsed"
    );

    support::set_visibility(&inner_panel, true);
    let result = send(&root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(!result.handled);
    let log = take_invoked();
    assert_eq!(log.len(), 1, "once visible the accelerator is invoked");
    assert_eq!(log[0].element, addr(&button));
}

#[test]
fn validate_disabled_keyboard_accelerator_never_invoked() {
    let control = ContentControl::create();
    let root = tree(&[&control]);
    let accelerator = add_accelerator(&control, VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::set_is_enabled(&accelerator, false).expect("IsEnabled");
    watch(&accelerator, false);
    assert!(UIElement::focus(&control, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(!result.handled);
    assert!(
        take_invoked().is_empty(),
        "a disabled accelerator is never invoked"
    );
}

#[test]
fn validate_disabled_element_keyboard_accelerator_never_invoked() {
    let button1 = ContentControl::create();
    button1
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false))
        .expect("IsEnabled");
    let button2 = ContentControl::create();
    let root = tree(&[&button1, &button2]);
    let accelerator = add_accelerator(&button1, VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&accelerator, false);
    assert!(UIElement::focus(&button2, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(!result.handled);
    assert!(
        take_invoked().is_empty(),
        "an accelerator on a disabled element is never invoked"
    );
}

#[test]
fn validate_keyboard_accelerators_are_global_by_default() {
    let panel1 = StackPanel::create();
    let button1 = ContentControl::create();
    support::append_child(&panel1, &button1);
    let panel2 = StackPanel::create();
    let button2 = ContentControl::create();
    support::append_child(&panel2, &button2);
    let root = tree(&[&panel1, &panel2]);
    let accelerator = add_accelerator(&button1, VK_Q, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&accelerator, false);
    assert!(UIElement::focus(&button2, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_Q, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(!result.handled);
    let log = take_invoked();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].element, addr(&button1));
}

#[test]
fn validate_keyboard_accelerators_can_be_scoped() {
    let parent_panel = StackPanel::create();
    let button1 = ContentControl::create();
    support::append_child(&parent_panel, &button1);
    let button2 = ContentControl::create();
    let root = tree(&[&parent_panel, &button2]);
    let accelerator = add_accelerator(&button1, VK_Q, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::set_scope_owner(&accelerator, Some(&parent_panel)).expect("scope owner");
    watch(&accelerator, false);
    assert!(UIElement::focus(&button2, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_Q, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(!result.handled);
    assert!(
        take_invoked().is_empty(),
        "an accelerator scoped to a panel is not invoked from outside it"
    );
}

#[test]
fn validate_process_keyboard_accelerators_event_behavior() {
    let parent_panel = StackPanel::create();
    let button1 = ContentControl::create();
    support::append_child(&parent_panel, &button1);
    let root = tree(&[&parent_panel]);
    let accelerator = add_accelerator(&parent_panel, VK_Q, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::set_scope_owner(&accelerator, Some(&parent_panel)).expect("scope owner");
    watch(&accelerator, true);
    UIElement::add_handler(
        &parent_panel,
        PROCESS_KEYBOARD_ACCELERATORS,
        on_process_keyboard_accelerators,
        std::ptr::null_mut(),
        None,
        false,
    );
    assert!(UIElement::focus(&button1, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_Q, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(result.handled);
    assert_eq!(take_invoked().len(), 1);
    assert!(
        take_pka_log().is_empty(),
        "a handled owned accelerator stops the ProcessKeyboardAccelerators event"
    );
}

#[test]
fn validate_process_keyboard_accelerators_event_behavior_for_controls() {
    let parent_panel = StackPanel::create();
    let button1 = ContentControl::create();
    support::append_child(&parent_panel, &button1);
    let root = tree(&[&parent_panel]);
    let accelerator = add_accelerator(&button1, VK_Q, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::set_scope_owner(&accelerator, Some(&parent_panel)).expect("scope owner");
    watch(&accelerator, true);
    UIElement::add_handler(
        &button1,
        PROCESS_KEYBOARD_ACCELERATORS,
        on_process_keyboard_accelerators,
        std::ptr::null_mut(),
        None,
        false,
    );
    assert!(UIElement::focus(&button1, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_Q, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(result.handled);
    assert_eq!(take_invoked().len(), 1);
    assert!(
        take_pka_log().is_empty(),
        "a handled accelerator on the focused Control stops its ProcessKeyboardAccelerators event"
    );
}

#[test]
fn verify_parent_of_disabled_control_can_be_invoked() {
    let parent_panel = StackPanel::create();
    let button = ContentControl::create();
    button
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false))
        .expect("IsEnabled");
    button
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_ALLOWFOCUSWHENDISABLED),
            Value::Bool(true),
        )
        .expect("AllowFocusWhenDisabled");
    support::append_child(&parent_panel, &button);
    let root = tree(&[&parent_panel]);
    let accelerator1 = add_accelerator(&parent_panel, VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    let accelerator2 = add_accelerator(&button, VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    watch(&accelerator1, false);
    watch(&accelerator2, false);
    assert!(UIElement::focus(&button, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(!result.handled);
    let log = take_invoked();
    assert!(!log.is_empty(), "the parent panel's accelerator is invoked");
    assert!(
        log.iter()
            .all(|entry| entry.accelerator == addr(&accelerator1)
                && entry.element == addr(&parent_panel)),
        "only the enabled parent's accelerator is invoked, never the disabled control's"
    );
}

#[test]
fn verify_try_invoke_keyboard_accelerator_behavior() {
    let inner_panel = StackPanel::create();
    let button_with_accelerator = ContentControl::create();
    support::append_child(&inner_panel, &button_with_accelerator);
    let focused_button = ContentControl::create();
    let root_panel = Grid::create();
    support::append_child(&root_panel, &inner_panel);
    support::append_child(&root_panel, &focused_button);
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&root_panel);
    let accelerator = add_accelerator(&button_with_accelerator, VK_1, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::set_scope_owner(&accelerator, Some(&root_panel)).expect("scope owner");
    watch(&accelerator, false);
    UIElement::add_handler(
        &root_panel,
        PROCESS_KEYBOARD_ACCELERATORS,
        on_try_invoke_pka,
        std::ptr::null_mut(),
        None,
        false,
    );
    TRY_INVOKE_TARGET.with(|slot| *slot.borrow_mut() = Some(inner_panel.clone()));
    TRY_INVOKE_FIRED.with(|fired| *fired.borrow_mut() = false);
    assert!(UIElement::focus(&focused_button, FocusState::Keyboard));

    // Ctrl+2 matches nothing in the subtree; the override fires and marks the key handled.
    let result = send(&root, &key_event(VK_2, VIRTUAL_KEY_MODIFIER_CONTROL));
    assert!(result.handled);
    assert!(TRY_INVOKE_FIRED.with(|fired| *fired.borrow()));
    assert!(take_invoked().is_empty());
    TRY_INVOKE_TARGET.with(|slot| *slot.borrow_mut() = None);
}

#[test]
fn verify_try_invoke_keyboard_accelerator_behavior_for_locally_scoped_accelerator() {
    let scoped_panel = StackPanel::create();
    let inner_panel = StackPanel::create();
    let button1 = ContentControl::create();
    let button2 = ContentControl::create();
    support::append_child(&inner_panel, &button1);
    support::append_child(&inner_panel, &button2);
    let try_invoke_panel = StackPanel::create();
    let focused_button = ContentControl::create();
    support::append_child(&try_invoke_panel, &inner_panel);
    support::append_child(&try_invoke_panel, &focused_button);
    let root_panel = Grid::create();
    support::append_child(&root_panel, &scoped_panel);
    support::append_child(&root_panel, &try_invoke_panel);
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&root_panel);

    let locally_scoped = add_accelerator(&button1, VK_1, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::set_scope_owner(&locally_scoped, Some(&inner_panel))
        .expect("scope owner");
    let global = add_accelerator(&button1, VK_1, VIRTUAL_KEY_MODIFIER_CONTROL);
    let elsewhere_scoped = add_accelerator(&button2, VK_1, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::set_scope_owner(&elsewhere_scoped, Some(&scoped_panel))
        .expect("scope owner");
    watch(&locally_scoped, false);
    watch(&global, false);
    watch(&elsewhere_scoped, false);
    UIElement::add_handler(
        &root_panel,
        PROCESS_KEYBOARD_ACCELERATORS,
        on_try_invoke_pka,
        std::ptr::null_mut(),
        None,
        false,
    );
    TRY_INVOKE_TARGET.with(|slot| *slot.borrow_mut() = Some(inner_panel.clone()));
    TRY_INVOKE_FIRED.with(|fired| *fired.borrow_mut() = false);
    assert!(UIElement::focus(&focused_button, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_1, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(result.handled);
    assert!(TRY_INVOKE_FIRED.with(|fired| *fired.borrow()));
    let log = take_invoked();
    assert_eq!(log.len(), 1, "only the global accelerator is invoked");
    assert_eq!(log[0].accelerator, addr(&global));
    assert_eq!(log[0].element, addr(&button1));
    TRY_INVOKE_TARGET.with(|slot| *slot.borrow_mut() = None);
}

#[test]
fn validate_keyboard_accelerator_event_ordering_on_uielement() {
    let root_panel = Grid::create();
    let focused_control = ContentControl::create();
    support::append_child(&root_panel, &focused_control);
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&root_panel);
    let accelerator = add_accelerator(&root_panel, VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::add_invoked_handler(
        &accelerator,
        on_order_invoked,
        std::ptr::null_mut(),
        None,
    );
    UIElement::add_handler(
        &focused_control,
        PROCESS_KEYBOARD_ACCELERATORS,
        on_order_pka,
        label(1),
        None,
        false,
    );
    UIElement::add_handler(&focused_control, KEY_DOWN, on_order_keydown, label(1), None, true);
    UIElement::add_handler(
        &root_panel,
        PROCESS_KEYBOARD_ACCELERATORS,
        on_order_pka,
        label(2),
        None,
        false,
    );
    UIElement::add_handler(&root_panel, KEY_DOWN, on_order_keydown, label(2), None, true);
    assert!(UIElement::focus(&focused_control, FocusState::Keyboard));

    let result = send(&root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(result.handled);
    assert_eq!(
        take_order(),
        vec![
            "focusedProcessKeyboardAccelerators:65",
            "focusedKeyDown:65",
            "KeyboardAcceleratorInvoked:65:1",
            "rootProcessKeyboardAccelerators:65",
            "rootKeyDown:65:Handled",
        ],
        "ProcessKeyboardAccelerators runs before KeyDown on each route element; the root's \
         accelerator Invoked runs in its class step, then the root's ProcessKeyboardAccelerators \
         handler marks the key handled"
    );
}

// ---- OnProcessKeyboardAccelerators overridable and accelerator ordering (08-37) ----
//
// `ButtonWithEventOrdering` (a Button subclass overriding `OnProcessKeyboardAccelerators`) and
// `KeyboardAcceleratorEventOrderingTester` (KeyDown with handledEventsToo and
// ProcessKeyboardAccelerators on each listed element) record into one event-order string.
// `PressKeySequence("$d$_ctrlscan#$d$_a#$u$_ctrlscan#$u$_a")` is the Control key down, the A key
// down with Control held, then both key ups.

const VK_CONTROL: u32 = 17;

thread_local! {
    static EVENT_ORDER: RefCell<String> = const { RefCell::new(String::new()) };
    static SHOULD_SET_HANDLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn take_event_order() -> String {
    EVENT_ORDER.with(|order| std::mem::take(&mut *order.borrow_mut()))
}

fn append_event_order(entry: String) {
    EVENT_ORDER.with(|order| order.borrow_mut().push_str(&entry));
}

/// `VirtualKey.ToString()` for the keys these rows press.
fn key_name(key: u32) -> String {
    match key {
        VK_CONTROL => "Control".to_owned(),
        VK_A => "A".to_owned(),
        other => other.to_string(),
    }
}

/// `VirtualKeyModifiers.ToString()`.
fn modifiers_name(modifiers: u32) -> &'static str {
    match modifiers {
        0 => "None",
        VIRTUAL_KEY_MODIFIER_CONTROL => "Control",
        VIRTUAL_KEY_MODIFIER_MENU => "Menu",
        VIRTUAL_KEY_MODIFIER_SHIFT => "Shift",
        _ => "Other",
    }
}

/// `FrameworkElement.Name` of the tester's elements, carried in the handler context.
fn tester_name(ctx: *mut c_void) -> &'static str {
    match ctx as usize {
        1 => "button",
        2 => "rootPanel",
        3 => "ownedButton",
        _ => "other",
    }
}

fn handled_suffix(handled: bool) -> &'static str {
    if handled { ":Handled" } else { "" }
}

/// `ButtonWithEventOrdering.OnProcessKeyboardAccelerators`.
fn button_with_event_ordering_on_process_keyboard_accelerators(
    _button: &Strong<DependencyObject>,
    args: &mut ProcessKeyboardAcceleratorEventArgs,
) {
    let should_set_handled = SHOULD_SET_HANDLED.with(|flag| flag.get());
    args.set_handled(should_set_handled);
    append_event_order(format!(
        "[buttonOnProcessKeyboardAccelerators:{}:{}{}]",
        key_name(args.key()),
        modifiers_name(args.modifiers()),
        handled_suffix(should_set_handled)
    ));
}

static BUTTON_WITH_EVENT_ORDERING_OVERRIDES: UIElementOverrides = UIElementOverrides {
    on_process_keyboard_accelerators: Some(button_with_event_ordering_on_process_keyboard_accelerators),
};

/// `KeyboardAcceleratorTests.ButtonWithEventOrdering : Button`.
static BUTTON_WITH_EVENT_ORDERING: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BUTTON),
    base: Some(Button::class_vtable()),
    validate_set: Button::class_vtable().validate_set,
    for_each_child: Button::class_vtable().for_each_child,
    overrides: Some(&BUTTON_WITH_EVENT_ORDERING_OVERRIDES),
    ..ClassVTable::EMPTY
};

extern "C" fn tester_key_down(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let key = args.payload::<KeyRoutedEventArgs>().map(|a| a.key()).unwrap_or(0);
    append_event_order(format!(
        "[{}KeyDown:{}{}]",
        tester_name(ctx),
        key_name(key),
        handled_suffix(args.handled())
    ));
}

extern "C" fn tester_process_keyboard_accelerators(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let pka = args
        .payload::<ProcessKeyboardAcceleratorEventArgs>()
        .copied()
        .expect("ProcessKeyboardAcceleratorEventArgs payload");
    append_event_order(format!(
        "[{}ProcessKeyboardAccelerators:{}:{}{}]",
        tester_name(ctx),
        key_name(pka.key()),
        modifiers_name(pka.modifiers()),
        handled_suffix(pka.handled())
    ));
}

/// `KeyboardAcceleratorEventOrderingTester.CreateAsync(elements, eventOrder)`.
fn add_ordering_tester(elements: &[(&Strong<DependencyObject>, usize)]) {
    for (element, name) in elements {
        UIElement::add_handler(element, KEY_DOWN, tester_key_down, label(*name), None, true);
        UIElement::add_handler(
            element,
            PROCESS_KEYBOARD_ACCELERATORS,
            tester_process_keyboard_accelerators,
            label(*name),
            None,
            false,
        );
    }
}

/// `PressKeySequence("$d$_ctrlscan#$d$_a#$u$_ctrlscan#$u$_a")`.
fn press_ctrl_a(root: &support::TestRoot) {
    send(root, &key_event(VK_CONTROL, VIRTUAL_KEY_MODIFIER_CONTROL));
    send(root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_CONTROL));
    send(root, &key_event_with(InputKind::KeyUp, VK_CONTROL, 0, 0, 1));
    send(root, &key_event_with(InputKind::KeyUp, VK_A, 0, 0, 1));
}

/// The rows' page: `rootPanel` (a StackPanel) holding a `ButtonWithEventOrdering` named
/// `button`, which is focused.
fn event_ordering_page() -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    let root_panel = StackPanel::create();
    let button = Button::create_derived(&BUTTON_WITH_EVENT_ORDERING);
    support::append_child(&root_panel, &button);
    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    );
    root.set_content(&root_panel);
    (root, root_panel, button)
}

fn ordering_row(should_set_handled: bool) -> String {
    let (root, root_panel, button) = event_ordering_page();
    // Menu is the modifier for the Alt key: Ctrl+A does not match it.
    add_accelerator(&button, VK_A, VIRTUAL_KEY_MODIFIER_MENU);
    SHOULD_SET_HANDLED.with(|flag| flag.set(should_set_handled));
    take_event_order();
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    add_ordering_tester(&[(&button, 1), (&root_panel, 2)]);

    press_ctrl_a(&root);
    take_event_order()
}

#[test]
fn validate_on_process_keyboard_accelerators_event_ordering() {
    assert_eq!(
        ordering_row(false),
        "[buttonKeyDown:Control][rootPanelKeyDown:Control]\
         [buttonOnProcessKeyboardAccelerators:A:Control][buttonProcessKeyboardAccelerators:A:Control]\
         [buttonKeyDown:A][rootPanelProcessKeyboardAccelerators:A:Control][rootPanelKeyDown:A]"
    );
}

#[test]
fn validate_on_process_keyboard_accelerators_event_ordering_when_handling_args() {
    assert_eq!(
        ordering_row(true),
        "[buttonKeyDown:Control][rootPanelKeyDown:Control]\
         [buttonOnProcessKeyboardAccelerators:A:Control:Handled]\
         [buttonKeyDown:A:Handled][rootPanelKeyDown:A:Handled]"
    );
}

/// The Invoked handlers of `ValidateOrderOfAcceleratorOperations`: verify the args, then mark
/// them handled. `ctx` is the expected `Element`.
extern "C" fn on_invoked_verify_and_handle(
    ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let invoked = args
        .payload_mut::<KeyboardAcceleratorInvokedEventArgs>()
        .expect("KeyboardAcceleratorInvokedEventArgs payload");
    assert_eq!(KeyboardAccelerator::key(sender), VK_A);
    assert_eq!(KeyboardAccelerator::modifiers(sender), VIRTUAL_KEY_MODIFIER_CONTROL);
    assert!(!invoked.handled());
    assert_eq!(invoked.element().map(|e| addr(e)), Some(ctx as usize));
    INVOKED.with(|log| {
        log.borrow_mut().push(InvokedRecord {
            accelerator: addr(sender),
            element: ctx as usize,
            handled_before: false,
        })
    });
    invoked.set_handled(true);
}

#[test]
fn validate_order_of_accelerator_operations() {
    let root_panel = StackPanel::create();
    let owned_button = Button::create();
    support::append_child(&root_panel, &owned_button);
    let owned_ctrl_a = add_accelerator(&owned_button, VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    );
    root.set_content(&root_panel);
    let button = Button::create_derived(&BUTTON_WITH_EVENT_ORDERING);
    support::append_child(&root_panel, &button);
    let ctrl_a = add_accelerator(&button, VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    KeyboardAccelerator::set_scope_owner(&owned_ctrl_a, Some(&button)).expect("ScopeOwner");
    SHOULD_SET_HANDLED.with(|flag| flag.set(false));
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    add_ordering_tester(&[(&button, 1), (&root_panel, 2), (&owned_button, 3)]);
    take_event_order();
    take_invoked();

    // Try to process local accelerators defined on this element.
    let ctrl_a_token = KeyboardAccelerator::add_invoked_handler(
        &ctrl_a,
        on_invoked_verify_and_handle,
        addr(&button) as *mut c_void,
        None,
    );
    press_ctrl_a(&root);
    let log = take_invoked();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].accelerator, addr(&ctrl_a));
    assert_eq!(
        take_event_order(),
        "[buttonKeyDown:Control][rootPanelKeyDown:Control][buttonKeyDown:A:Handled][rootPanelKeyDown:A:Handled]"
    );
    KeyboardAccelerator::remove_handler(&ctrl_a, ctrl_a_token);

    // Try to process accelerators that are 'owned' by this element. Removing accelerator from
    // button.
    watch(&ctrl_a, false);
    let owned_token = KeyboardAccelerator::add_invoked_handler(
        &owned_ctrl_a,
        on_invoked_verify_and_handle,
        addr(&owned_button) as *mut c_void,
        None,
    );
    KeyboardAcceleratorCollection::remove(&UIElement::keyboard_accelerators(&button), &ctrl_a);
    press_ctrl_a(&root);
    let log = take_invoked();
    assert_eq!(log.len(), 1, "only the owned accelerator is invoked");
    assert_eq!(log[0].accelerator, addr(&owned_ctrl_a));
    assert_eq!(
        take_event_order(),
        "[buttonKeyDown:Control][rootPanelKeyDown:Control][buttonKeyDown:A:Handled][rootPanelKeyDown:A:Handled]"
    );

    // Give the element a chance to handle its own accelerators by calling the
    // OnProcessKeyboardAccelerators protected virtual.
    KeyboardAcceleratorCollection::remove(
        &UIElement::keyboard_accelerators(&owned_button),
        &owned_ctrl_a,
    );
    SHOULD_SET_HANDLED.with(|flag| flag.set(true));
    press_ctrl_a(&root);
    assert!(take_invoked().is_empty());
    assert_eq!(
        take_event_order(),
        "[buttonKeyDown:Control][rootPanelKeyDown:Control]\
         [buttonOnProcessKeyboardAccelerators:A:Control:Handled]\
         [buttonKeyDown:A:Handled][rootPanelKeyDown:A:Handled]"
    );

    // If the element does not handle its own accelerators in OnProcessKeyboardAccelerators
    // protected virtual, raise the public ProcessKeyboardAccelerators event.
    SHOULD_SET_HANDLED.with(|flag| flag.set(false));
    press_ctrl_a(&root);
    assert!(take_invoked().is_empty());
    assert_eq!(
        take_event_order(),
        "[buttonKeyDown:Control][rootPanelKeyDown:Control]\
         [buttonOnProcessKeyboardAccelerators:A:Control][buttonProcessKeyboardAccelerators:A:Control]\
         [buttonKeyDown:A][rootPanelProcessKeyboardAccelerators:A:Control][rootPanelKeyDown:A]"
    );
    KeyboardAccelerator::remove_handler(&owned_ctrl_a, owned_token);
}

// ---- Accelerator -> owner automation action (KeyboardAutomationInvoker, 08-37) ----

thread_local! {
    static CLICKS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    static OVERRIDE_FIRED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

extern "C" fn on_click(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    CLICKS.with(|clicks| clicks.borrow_mut().push(addr(sender)));
}

fn take_clicks() -> Vec<usize> {
    CLICKS.with(|clicks| std::mem::take(&mut *clicks.borrow_mut()))
}

fn watch_click(button: &Strong<DependencyObject>) {
    UIElement::add_handler(
        button,
        EventIndex(EVENT_BUTTONBASE_CLICK),
        on_click,
        std::ptr::null_mut(),
        None,
        false,
    );
}

/// `MyButton.OnProcessKeyboardAccelerators`: marks the args handled.
fn my_button_on_process_keyboard_accelerators(
    _button: &Strong<DependencyObject>,
    args: &mut ProcessKeyboardAcceleratorEventArgs,
) {
    args.set_handled(true);
    OVERRIDE_FIRED.with(|fired| fired.set(true));
}

static MY_BUTTON_OVERRIDES: UIElementOverrides = UIElementOverrides {
    on_process_keyboard_accelerators: Some(my_button_on_process_keyboard_accelerators),
};

/// `KeyboardAcceleratorTests.MyButton : Button`.
static MY_BUTTON: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BUTTON),
    base: Some(Button::class_vtable()),
    validate_set: Button::class_vtable().validate_set,
    for_each_child: Button::class_vtable().for_each_child,
    overrides: Some(&MY_BUTTON_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// A StackPanel holding `button`, mounted and with `button` focused.
fn button_page(button: &Strong<DependencyObject>) -> support::TestRoot {
    let root_panel = StackPanel::create();
    support::append_child(&root_panel, button);
    let root = support::TestRoot::new(
        SizeF {
            width: 300.0,
            height: 300.0,
        },
        1.0,
    );
    root.set_content(&root_panel);
    assert!(UIElement::focus(button, FocusState::Keyboard));
    root
}

#[test]
fn validate_keyboard_accelerators_can_invoke_control_automation_action() {
    let button = Button::create_derived(&MY_BUTTON);
    let alt_a = add_accelerator(&button, VK_A, VIRTUAL_KEY_MODIFIER_MENU);
    let root = button_page(&button);
    watch(&alt_a, false);
    watch_click(&button);
    OVERRIDE_FIRED.with(|fired| fired.set(false));
    take_clicks();

    // `PressKeySequence("$d$_alt#$d$_a#$u$_a#$u$_alt")`.
    let result = send(&root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_MENU));

    assert!(result.handled, "the automation action handles the key");
    assert_eq!(take_invoked().len(), 1);
    assert_eq!(
        take_clicks(),
        vec![addr(&button)],
        "the unhandled Invoked runs the Button's Invoke pattern: Click"
    );
    // WinUI's order: the local accelerator (and its automation action) handles the key before
    // the OnProcessKeyboardAccelerators virtual would run.
    assert!(!OVERRIDE_FIRED.with(|fired| fired.get()));
}

#[test]
fn validate_handling_keyboard_accelerators_can_prevent_automation_action() {
    let button = Button::create();
    let ctrl_a = add_accelerator(&button, VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    let root = button_page(&button);
    KeyboardAccelerator::add_invoked_handler(
        &ctrl_a,
        on_invoked_verify_and_handle,
        addr(&button) as *mut c_void,
        None,
    );
    watch_click(&button);
    take_invoked();
    take_clicks();

    let result = send(&root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(result.handled);
    assert_eq!(take_invoked().len(), 1, "Invoked is raised");
    assert!(take_clicks().is_empty(), "Handled = true prevents the Button click");
}

/// `VerifyKeyboardAcceleratorInvokedEventArgs(..., button, handled: false)`, leaving the args
/// unhandled.
extern "C" fn on_invoked_verify(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let invoked = args
        .payload::<KeyboardAcceleratorInvokedEventArgs>()
        .expect("KeyboardAcceleratorInvokedEventArgs payload");
    assert_eq!(KeyboardAccelerator::key(sender), VK_A);
    assert_eq!(KeyboardAccelerator::modifiers(sender), VIRTUAL_KEY_MODIFIER_CONTROL);
    assert!(!invoked.handled());
    assert_eq!(invoked.element().map(|e| addr(e)), Some(ctx as usize));
    INVOKED.with(|log| {
        log.borrow_mut().push(InvokedRecord {
            accelerator: addr(sender),
            element: ctx as usize,
            handled_before: false,
        })
    });
}

#[test]
fn validate_keyboard_accelerator_event_invoked() {
    let button = Button::create();
    let ctrl_a = add_accelerator(&button, VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    let root = button_page(&button);
    KeyboardAccelerator::add_invoked_handler(
        &ctrl_a,
        on_invoked_verify,
        addr(&button) as *mut c_void,
        None,
    );
    watch_click(&button);
    take_invoked();
    take_clicks();

    // Key up order should not affect accelerators: Ctrl down, A down, Ctrl up, A up.
    send(&root, &key_event(VK_CONTROL, VIRTUAL_KEY_MODIFIER_CONTROL));
    let result = send(&root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_CONTROL));
    send(&root, &key_event_with(InputKind::KeyUp, VK_CONTROL, 0, 0, 1));
    send(&root, &key_event_with(InputKind::KeyUp, VK_A, 0, 0, 1));

    assert!(result.handled);
    assert_eq!(take_invoked().len(), 1, "Invoked is raised once");
    assert_eq!(
        take_clicks(),
        vec![addr(&button)],
        "Validating button automation action invoked"
    );
}

/// The automation action of a toggle-pattern owner is `Toggle` (`KeyboardAutomationInvoker`'s
/// second attempt): an unhandled accelerator on a ToggleButton toggles it.
#[test]
fn unhandled_accelerator_on_a_toggle_button_toggles_it() {
    let toggle = uno_element::buttons::ToggleButton::create();
    let ctrl_a = add_accelerator(&toggle, VK_A, VIRTUAL_KEY_MODIFIER_CONTROL);
    let root = button_page(&toggle);
    watch(&ctrl_a, false);
    assert_eq!(uno_element::buttons::ToggleButton::is_checked(&toggle), Some(false));

    let result = send(&root, &key_event(VK_A, VIRTUAL_KEY_MODIFIER_CONTROL));

    assert!(result.handled);
    assert_eq!(take_invoked().len(), 1);
    assert_eq!(uno_element::buttons::ToggleButton::is_checked(&toggle), Some(true));
}

/// `TextInputHasPriorityForKey` (KeyboardAcceleratorUtility.cpp:357-375).
#[test]
fn text_input_has_priority_without_ctrl_and_alt_except_for_function_keys() {
    use uno_element::keyboard_accelerator_utility::text_input_has_priority_for_key;
    const ESCAPE: u32 = 27;
    const SNAPSHOT: u32 = 44;
    for key in 1..=255 {
        let no_text = (112..=135).contains(&key) || key == ESCAPE || key == SNAPSHOT;
        assert_eq!(text_input_has_priority_for_key(key, false, false), !no_text, "{key}");
        for (ctrl, alt) in [(true, false), (false, true), (true, true)] {
            assert!(!text_input_has_priority_for_key(key, ctrl, alt), "{key}");
        }
    }
}
