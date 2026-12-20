//! `FocusManager.TryMoveFocusAsync` / `TryFocusAsync` and the `FocusAsyncValidation` event-order
//! harness (plan 08-27, gap G6).
//!
//! Ported tests:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs
//!     (GotLostFocus, When_FocusChanged_PreventScroll, When_Tapped_Empty_Space)
//!
//! The upstream trees are XAML strings; they are rebuilt in code (D-17). Buttons carry no
//! control template here (no theme is loaded in uno-element), so each Button gets the explicit
//! `Height` its Fluent template would give it, which XY navigation needs to rank it.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_element::buttons::ToggleSwitch;
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    AsyncStatus, Border, Button, ContentControl, Control, ControlTemplate, EventIndex, FindNextElementOptions, FocusManager,
    FocusManagerGotFocusEventArgs, FocusManagerLostFocusEventArgs, FocusMovementResult,
    FocusNavigationDirection, FocusState, GettingFocusEventArgs, HandlerToken,
    Grid, LosingFocusEventArgs, Panel, RoutedEventArgs, ScrollContentPresenter, StackPanel,
    TemplateContext, TemplateFactory, TextBlock, UIElement, UIElementCollection,
    window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_FOCUSMANAGER_GETTINGFOCUS, EVENT_FOCUSMANAGER_GOTFOCUS, EVENT_FOCUSMANAGER_LOSINGFOCUS,
    EVENT_FOCUSMANAGER_LOSTFOCUS, EVENT_UIELEMENT_GETTINGFOCUS, EVENT_UIELEMENT_GOTFOCUS,
    EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_LOSINGFOCUS, EVENT_UIELEMENT_LOSTFOCUS,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_STACKPANEL_SPACING, PROP_UIELEMENT_ISTABSTOP,
    PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, PROP_BORDER_PADDING, TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const LOST_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_LOSTFOCUS);
const GOT_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_GOTFOCUS);
const LOSING_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_LOSINGFOCUS);
const GETTING_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_GETTINGFOCUS);
const FM_LOST_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_LOSTFOCUS);
const FM_GOT_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_GOTFOCUS);
const FM_LOSING_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_LOSINGFOCUS);
const FM_GETTING_FOCUS: EventIndex = EventIndex(EVENT_FOCUSMANAGER_GETTINGFOCUS);
const KEY_DOWN: EventIndex = EventIndex(EVENT_UIELEMENT_KEYDOWN);
const HORIZONTAL_ALIGNMENT_LEFT: i64 = 0;
const VK_UP: u32 = 38;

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

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    element
        .set_value(PropertyIndex(property), Value::Enum(value))
        .expect("enum property");
}

fn set_bool(element: &DependencyObject, property: u32, value: bool) {
    element
        .set_value(PropertyIndex(property), Value::Bool(value))
        .expect("bool property");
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
    // `FocusMovement(xyFocusOptions, Next, nullptr)` requests Programmatic, displayed as Pointer before input.
    assert_eq!(UIElement::focus_state(&second), FocusState::Pointer);
}

// ---- FocusEventOrderingTester (FocusTests.cs helper) ----

thread_local! {
    static ORDER: RefCell<String> = const { RefCell::new(String::new()) };
    static ORDER_NAMES: RefCell<Vec<(usize, &'static str)>> = const { RefCell::new(Vec::new()) };
    static ORDER_CIDS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static ORDER_LAST_CID: Cell<u64> = const { Cell::new(0) };
}

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

fn reset_order() {
    ORDER.with(|order| order.borrow_mut().clear());
    ORDER_NAMES.with(|names| names.borrow_mut().clear());
    ORDER_CIDS.with(|cids| cids.borrow_mut().clear());
    ORDER_LAST_CID.with(|last| last.set(0));
}

fn name_for(id: usize) -> &'static str {
    ORDER_NAMES.with(|names| {
        names
            .borrow()
            .iter()
            .find(|(key, _)| *key == id)
            .map_or("?", |(_, name)| *name)
    })
}

fn order_append(text: &str) {
    ORDER.with(|order| order.borrow_mut().push_str(text));
}

fn order() -> String {
    ORDER.with(|order| order.borrow().clone())
}

/// `FocusEventOrderingTester.CorrelationIDToLoggedString`: a correlation id is numbered the first
/// time it is seen; a repeat of the immediately previous id logs nothing.
fn order_cid_suffix(cid: u64) -> String {
    ORDER_CIDS.with(|cids| {
        let mut cids = cids.borrow_mut();
        if let Some(index) = cids.iter().position(|existing| *existing == cid) {
            if ORDER_LAST_CID.with(Cell::get) == cid {
                return String::new();
            }
            ORDER_LAST_CID.with(|last| last.set(cid));
            format!(":{}", index + 1)
        } else {
            cids.push(cid);
            ORDER_LAST_CID.with(|last| last.set(cid));
            format!(":{}", cids.len())
        }
    })
}

fn canceled_suffix(cancel: bool) -> &'static str {
    if cancel { ":Canceled" } else { "" }
}

extern "C" fn order_losing(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let p = args.payload::<LosingFocusEventArgs>().expect("payload");
    order_append(&format!(
        "[{}LosingFocus{}{}]",
        name_for(ctx as usize),
        canceled_suffix(p.cancel()),
        order_cid_suffix(p.correlation_id())
    ));
}

extern "C" fn order_getting(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let p = args.payload::<GettingFocusEventArgs>().expect("payload");
    order_append(&format!(
        "[{}GettingFocus{}{}]",
        name_for(ctx as usize),
        canceled_suffix(p.cancel()),
        order_cid_suffix(p.correlation_id())
    ));
}

extern "C" fn order_lost(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    order_append(&format!("[{}LostFocus]", name_for(ctx as usize)));
}

extern "C" fn order_got(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    order_append(&format!("[{}GotFocus]", name_for(ctx as usize)));
}

extern "C" fn order_fm_losing(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let p = args.payload::<LosingFocusEventArgs>().expect("payload");
    order_append(&format!(
        "[FocusManagerLosingFocus{}{}]",
        canceled_suffix(p.cancel()),
        order_cid_suffix(p.correlation_id())
    ));
}

extern "C" fn order_fm_getting(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let p = args.payload::<GettingFocusEventArgs>().expect("payload");
    order_append(&format!(
        "[FocusManagerGettingFocus{}{}]",
        canceled_suffix(p.cancel()),
        order_cid_suffix(p.correlation_id())
    ));
}

extern "C" fn order_fm_lost(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let p = args.payload::<FocusManagerLostFocusEventArgs>().expect("payload");
    order_append(&format!("[FocusManagerLostFocus{}]", order_cid_suffix(p.correlation_id())));
}

extern "C" fn order_fm_got(_ctx: *mut c_void, args: &mut RoutedEventArgs) {
    let p = args.payload::<FocusManagerGotFocusEventArgs>().expect("payload");
    order_append(&format!("[FocusManagerGotFocus{}]", order_cid_suffix(p.correlation_id())));
}

/// `FocusEventOrderingTester` for one element: LosingFocus/GettingFocus with handledEventsToo,
/// LostFocus/GotFocus normal.
fn watch_order(element: &Strong<DependencyObject>, id: usize, name: &'static str) {
    ORDER_NAMES.with(|names| names.borrow_mut().push((id, name)));
    UIElement::add_handler(element, LOSING_FOCUS, order_losing, label(id), None, true);
    UIElement::add_handler(element, GETTING_FOCUS, order_getting, label(id), None, true);
    UIElement::add_handler(element, LOST_FOCUS, order_lost, label(id), None, false);
    UIElement::add_handler(element, GOT_FOCUS, order_got, label(id), None, false);
}

/// `FocusEventOrderingTester.AddEventsToFocusManager`; returns the tokens so the tester's
/// `Dispose` can remove them.
fn watch_manager_order() -> Vec<HandlerToken> {
    vec![
        FocusManager::add_handler(FM_LOSING_FOCUS, order_fm_losing, std::ptr::null_mut(), None),
        FocusManager::add_handler(FM_GETTING_FOCUS, order_fm_getting, std::ptr::null_mut(), None),
        FocusManager::add_handler(FM_LOST_FOCUS, order_fm_lost, std::ptr::null_mut(), None),
        FocusManager::add_handler(FM_GOT_FOCUS, order_fm_got, std::ptr::null_mut(), None),
    ]
}

extern "C" fn set_cancel_on_getting(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let p = args.payload_mut::<GettingFocusEventArgs>().expect("payload");
    p.set_cancel(ctx as usize != 0);
}

// ---- FocusAsyncValidation ----

#[derive(Clone, Copy)]
enum FocusElementType {
    Button,
    StackPanel,
    TextBlock,
}

/// `FocusTests.FocusAsyncValidation(FocusAsyncMethod.TryMoveFocusAsync, elementType,
/// shouldCancel, expectedString)`:
///
/// ```xml
/// <StackPanel>
///   <Button Width='50' x:Name='element1' Content='Button 1'/>
///   <StackPanel x:Name='sp'>
///     element2: <Button Width='50'/> | <StackPanel HorizontalAlignment='Left' Width='50'
///       Height='20' IsTabStop='True'/> | <TextBlock HorizontalAlignment='Left' Width='50'
///       IsTabStop='True'/>
///     <Button Width='50' Content='Button 3'/>
///   </StackPanel>
///   <Button Width='50' Content='Button 4'/>
/// </StackPanel>
/// ```
///
/// Focus starts on element1; `TryMoveFocusAsync(Down, { SearchRoot = WindowContent })` runs with
/// a GettingFocus handler on element2 that sets `Cancel = shouldCancel`.
fn focus_async_validation(element_type: FocusElementType, should_cancel: bool, expected: &str) -> bool {
    // The TextBlock variant measures its text: element2 needs a real line height to be ranked.
    support::install_committed_fonts();
    let root = new_root();
    let root_panel = StackPanel::create();
    // Uno's runner hosts `WindowContent` in `unitTestContentRoot`, a ContentControl with
    // `HorizontalContentAlignment="Left"` (UnitTestsControl.xaml:749-753): the panel is only as
    // wide as its 50px children, so element2 lies straight below element1 for the Down move.
    set_enum(&root_panel, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, HORIZONTAL_ALIGNMENT_LEFT);
    let element1 = button();
    let sp = StackPanel::create();
    let element2 = match element_type {
        FocusElementType::Button => button(),
        FocusElementType::StackPanel => {
            let element = StackPanel::create();
            set_enum(&element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, HORIZONTAL_ALIGNMENT_LEFT);
            set_f64(&element, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
            set_f64(&element, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
            set_bool(&element, PROP_UIELEMENT_ISTABSTOP, true);
            set_bool(&element, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, true);
            element
        }
        FocusElementType::TextBlock => {
            let element = TextBlock::create();
            TextBlock::set_text(&element, Value::Str(std::rc::Rc::from("TextBlock"))).expect("Text");
            set_enum(&element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, HORIZONTAL_ALIGNMENT_LEFT);
            set_f64(&element, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
            set_bool(&element, PROP_UIELEMENT_ISTABSTOP, true);
            set_bool(&element, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, true);
            element
        }
    };
    append(&sp, &element2);
    append(&sp, &button());
    append(&root_panel, &element1);
    append(&root_panel, &sp);
    append(&root_panel, &button());
    root.set_content(&root_panel);
    root.layout().expect("layout");

    // FocusHelper.EnsureFocusAsync(element1, FocusState.Keyboard).
    assert!(UIElement::focus(&element1, FocusState::Keyboard));
    root.pump();

    reset_order();
    watch_order(&element1, 1, "element1");
    watch_order(&element2, 2, "element2");
    let manager_tokens = watch_manager_order();
    UIElement::add_handler(
        &element2,
        GETTING_FOCUS,
        set_cancel_on_getting,
        label(should_cancel as usize),
        None,
        false,
    );

    let options = FindNextElementOptions::with_search_root(root_panel.clone());
    let operation =
        FocusManager::try_move_focus_with_options_async(FocusNavigationDirection::Down, &options);
    let result = operation.get_results().expect("TryMoveFocusAsync completed");

    let target = if should_cancel { &element1 } else { &element2 };
    assert_eq!(result.succeeded, !should_cancel);
    assert!(is_focused(&root, target));

    root.pump();
    assert_eq!(order(), expected);
    for token in manager_tokens {
        FocusManager::remove_handler(token);
    }
    result.succeeded
}

const SUCCESS_ORDER: &str = "[element1LosingFocus:1][FocusManagerLosingFocus][element2GettingFocus][FocusManagerGettingFocus][element1LostFocus][FocusManagerLostFocus][element2GotFocus][FocusManagerGotFocus]";
const CANCEL_ORDER: &str =
    "[element1LosingFocus:1][FocusManagerLosingFocus][element2GettingFocus][FocusManagerGettingFocus:Canceled]";

/// FocusTests.VerifyTryMoveFocusAsync.
#[test]
fn verify_try_move_focus_async() {
    assert!(focus_async_validation(FocusElementType::Button, false, SUCCESS_ORDER));
}

/// FocusTests.VerifyTryMoveFocusAsyncForStackPanel.
#[test]
fn verify_try_move_focus_async_for_stack_panel() {
    assert!(focus_async_validation(FocusElementType::StackPanel, false, SUCCESS_ORDER));
}

/// FocusTests.VerifyTryMoveFocusAsyncForTextBlock.
#[test]
fn verify_try_move_focus_async_for_text_block() {
    assert!(focus_async_validation(FocusElementType::TextBlock, false, SUCCESS_ORDER));
}

/// FocusTests.VerifyTryMoveFocusAsyncUnsuccessful.
#[test]
fn verify_try_move_focus_async_unsuccessful() {
    assert!(!focus_async_validation(FocusElementType::Button, true, CANCEL_ORDER));
}

/// FocusTests.VerifyTryMoveFocusAsyncUnsuccessfulForStackPanel.
#[test]
fn verify_try_move_focus_async_unsuccessful_for_stack_panel() {
    assert!(!focus_async_validation(FocusElementType::StackPanel, true, CANCEL_ORDER));
}

/// FocusTests.VerifyTryMoveFocusAsyncUnsuccessfulForTextBlock.
#[test]
fn verify_try_move_focus_async_unsuccessful_for_text_block() {
    assert!(!focus_async_validation(FocusElementType::TextBlock, true, CANCEL_ORDER));
}

/// No candidate: `TryMoveFocusAsync` still completes, with `Succeeded == false` and no focus
/// events (Uno completes the operation with the `FindAndSetNextFocus` result).
#[test]
fn try_move_focus_async_without_candidate_completes_unsuccessful() {
    let root = new_root();
    let panel = StackPanel::create();
    let only = button();
    append(&panel, &only);
    root.set_content(&panel);
    root.layout().expect("layout");
    assert!(UIElement::focus(&only, FocusState::Keyboard));
    root.pump();

    reset_order();
    watch_order(&only, 1, "only");
    let tokens = watch_manager_order();
    let options = FindNextElementOptions::with_search_root(panel.clone());
    let operation =
        FocusManager::try_move_focus_with_options_async(FocusNavigationDirection::Down, &options);
    assert_eq!(operation.status(), AsyncStatus::Completed);
    assert!(!operation.get_results().expect("completed").succeeded);
    assert!(is_focused(&root, &only));
    root.pump();
    assert_eq!(order(), "");
    for token in tokens {
        FocusManager::remove_handler(token);
    }
}

// ---- VerifyAsyncTaskCompletesSynchronouslyOnSameThread ----

thread_local! {
    static SYNC_TARGET: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static ROOT_SAW_HANDLED: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn try_focus_async_in_key_down(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let target = SYNC_TARGET.with(|slot| slot.borrow().clone()).expect("button2");
    let operation = FocusManager::try_focus_async(&target, FocusState::Keyboard);
    // `args.Handled = result.Succeeded` right after the await, still inside the handler.
    let succeeded = operation.get_results().is_some_and(|result| result.succeeded);
    args.set_handled(succeeded);
}

extern "C" fn record_root_key_down(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    ROOT_SAW_HANDLED.with(|log| log.borrow_mut().push(args.handled()));
}

/// FocusTests.VerifyAsyncTaskCompletesSynchronouslyOnSameThread: a KeyDown handler awaits
/// `TryFocusAsync` and marks the key handled with the result; the root panel's handledEventsToo
/// KeyDown handler sees `Handled == true`, so the operation completed inside the handler.
#[test]
fn verify_async_task_completes_synchronously_on_same_thread() {
    let root = new_root();
    let root_panel = StackPanel::create();
    let button1 = button();
    let sp = StackPanel::create();
    let button2 = button();
    append(&sp, &button2);
    append(&sp, &button());
    append(&root_panel, &button1);
    append(&root_panel, &sp);
    append(&root_panel, &button());
    root.set_content(&root_panel);
    root.layout().expect("layout");
    assert!(UIElement::focus(&button1, FocusState::Keyboard));
    root.pump();

    SYNC_TARGET.with(|slot| *slot.borrow_mut() = Some(button2.clone()));
    ROOT_SAW_HANDLED.with(|log| log.borrow_mut().clear());
    UIElement::add_handler(&button1, KEY_DOWN, try_focus_async_in_key_down, label(0), None, false);
    UIElement::add_handler(&root_panel, KEY_DOWN, record_root_key_down, label(0), None, true);

    // SimulateUpAsync(rootPanel): the Up key goes to the focused button.
    let event = InputEvent::new(InputKind::KeyDown, 1_000_000).with_key(VK_UP, 0x48, 1);
    window_input(&root.content_root(), &event).expect("valid input event");

    assert!(is_focused(&root, &button2));
    assert_eq!(ROOT_SAW_HANDLED.with(|log| log.borrow().clone()), vec![true]);
    SYNC_TARGET.with(|slot| *slot.borrow_mut() = None);
}

// ---- Given_FocusManager (plan 08-27 Task 3) ----

thread_local! {
    static RECEIVED_GOT: RefCell<[bool; 4]> = const { RefCell::new([false; 4]) };
    static RECEIVED_LOST: RefCell<[bool; 4]> = const { RefCell::new([false; 4]) };
    static WAS_EVENT_RAISED: Cell<bool> = const { Cell::new(false) };
    static FOCUSED_WAS_NULL: Cell<bool> = const { Cell::new(false) };
    static WATCHED_ROOT: RefCell<Option<Rc<uno_element::ContentRoot>>> = const { RefCell::new(None) };
}

/// `FocusManager.GetFocusedElement(XamlRoot).Should().NotBeNull()` inside a handler.
fn check_focused_not_null() {
    let focused = WATCHED_ROOT.with(|slot| {
        slot.borrow()
            .as_ref()
            .and_then(|root| FocusManager::get_focused_element(&root.xaml_root()))
    });
    if focused.is_none() {
        FOCUSED_WAS_NULL.with(|flag| flag.set(true));
    }
    WAS_EVENT_RAISED.with(|flag| flag.set(true));
}

extern "C" fn on_button_got_focus(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    RECEIVED_GOT.with(|got| got.borrow_mut()[ctx as usize] = true);
    check_focused_not_null();
}

extern "C" fn on_button_lost_focus(ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    RECEIVED_LOST.with(|lost| lost.borrow_mut()[ctx as usize] = true);
    check_focused_not_null();
}

extern "C" fn on_focus_manager_focus(_ctx: *mut c_void, _args: &mut RoutedEventArgs) {
    check_focused_not_null();
}

/// Given_FocusManager.GotLostFocus: `LostFocus`/`GotFocus` (element and `FocusManager`) are
/// raised asynchronously, so three synchronous `Focus` calls raise nothing until the dispatcher
/// runs; then every queued event fires in order with a focused element present.
#[test]
fn got_lost_focus() {
    let root = new_root();
    let panel = StackPanel::create();
    let buttons: Vec<_> = (0..4)
        .map(|_| {
            let button = Button::create();
            append(&panel, &button);
            button
        })
        .collect();
    root.set_content(&panel);
    root.layout().expect("layout");
    root.pump();

    assert!(UIElement::focus(&buttons[0], FocusState::Programmatic), "initialSuccess");
    assert!(is_focused(&root, &buttons[0]));
    root.pump();
    assert!(is_focused(&root, &buttons[0]));

    RECEIVED_GOT.with(|got| *got.borrow_mut() = [false; 4]);
    RECEIVED_LOST.with(|lost| *lost.borrow_mut() = [false; 4]);
    WAS_EVENT_RAISED.with(|flag| flag.set(false));
    FOCUSED_WAS_NULL.with(|flag| flag.set(false));
    WATCHED_ROOT.with(|slot| *slot.borrow_mut() = Some(root.content_root()));
    let mut element_tokens = Vec::new();
    for (i, button) in buttons.iter().enumerate() {
        element_tokens.push((
            button.clone(),
            UIElement::add_handler(button, GOT_FOCUS, on_button_got_focus, label(i), None, false),
        ));
        element_tokens.push((
            button.clone(),
            UIElement::add_handler(button, LOST_FOCUS, on_button_lost_focus, label(i), None, false),
        ));
    }
    let manager_tokens = [
        FocusManager::add_handler(FM_GOT_FOCUS, on_focus_manager_focus, std::ptr::null_mut(), None),
        FocusManager::add_handler(FM_LOST_FOCUS, on_focus_manager_focus, std::ptr::null_mut(), None),
    ];

    UIElement::focus(&buttons[1], FocusState::Programmatic);
    UIElement::focus(&buttons[3], FocusState::Programmatic);
    UIElement::focus(&buttons[2], FocusState::Programmatic);

    assert!(is_focused(&root, &buttons[2]));
    assert!(!WAS_EVENT_RAISED.with(Cell::get), "No event raised");
    root.pump();
    assert!(is_focused(&root, &buttons[2]));
    assert!(WAS_EVENT_RAISED.with(Cell::get), "event raised");
    assert!(!FOCUSED_WAS_NULL.with(Cell::get), "GetFocusedElement is never null in a handler");

    assert_eq!(RECEIVED_GOT.with(|got| *got.borrow()), [false, true, true, true]);
    assert_eq!(RECEIVED_LOST.with(|lost| *lost.borrow()), [true, true, false, true]);

    for (button, token) in element_tokens {
        UIElement::remove_handler(&button, token);
    }
    for token in manager_tokens {
        FocusManager::remove_handler(token);
    }
    WATCHED_ROOT.with(|slot| *slot.borrow_mut() = None);
}

fn scroll_viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("Root", &root).expect("Root");
    let grid = Grid::create();
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    append(&grid, &presenter);
    Border::set_child(&root, Some(&grid)).expect("child");
    root
}

/// Given_FocusManager.When_FocusChanged_PreventScroll: a programmatic focus change does not
/// bring the newly focused element into view (`focusmgr.cpp:2110-2135` brings it into view only
/// for `FocusState::Keyboard` or `ForceBringIntoView`), in either direction.
#[test]
fn when_focus_changed_prevent_scroll() {
    let ts1 = ToggleSwitch::create();
    let ts2 = ToggleSwitch::create();
    let content = StackPanel::create();
    set_f64(&content, PROP_STACKPANEL_SPACING, 1200.0);
    append(&content, &ts1);
    append(&content, &ts2);
    let sut = ScrollViewer::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_SCROLLVIEWER),
        TemplateFactory::new(scroll_viewer_template),
    );
    Control::set_template(&sut, Some(&template)).expect("template");
    ContentControl::set_content(&sut, Value::Object(content.clone())).expect("content");

    // UITestHelper.Load(SUT).
    let root = new_root();
    root.set_content(&sut);
    root.layout().expect("layout");
    root.pump();

    assert_eq!(ScrollViewer::vertical_offset(&sut), 0.0);
    assert!(ScrollViewer::scrollable_height(&sut) > 0.0, "the 1200 px spacing overflows the viewport");

    assert!(UIElement::focus(&ts2, FocusState::Programmatic));
    root.pump();
    root.layout().expect("layout");
    assert_eq!(ScrollViewer::vertical_offset(&sut), 0.0);

    ScrollViewer::scroll_to_vertical_offset(&sut, 99999.0).expect("ScrollToVerticalOffset");
    root.layout().expect("layout");
    root.pump();

    assert!(UIElement::focus(&ts1, FocusState::Programmatic));
    root.pump();
    root.layout().expect("layout");
    assert_eq!(ScrollViewer::vertical_offset(&sut), ScrollViewer::scrollable_height(&sut));
}

thread_local! {
    static LOSING_FOCUS_RAISED: Cell<bool> = const { Cell::new(false) };
}

extern "C" fn on_losing_focus_flag(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    LOSING_FOCUS_RAISED.with(|flag| flag.set(true));
}

/// `TestServices.InputHelper.Tap(point)`: a left mouse press and release at `(x, y)`, with the
/// `PointerUpdateKind` a host reports for them (LeftButtonPressed = 1, LeftButtonReleased = 2).
fn tap(root: &support::TestRoot, x: f64, y: f64) {
    let down = support::pointer_event(InputKind::PointerDown, 1, PointerDeviceKind::Mouse, x, y, 1_000_000)
        .with_flags(UNO_INPUT_FLAG_LEFT_BUTTON | UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_IN_CONTACT)
        .with_update_kind(1);
    window_input(&root.content_root(), &down).expect("press");
    let up = support::pointer_event(InputKind::PointerUp, 1, PointerDeviceKind::Mouse, x, y, 2_000_000)
        .with_flags(UNO_INPUT_FLAG_PRIMARY)
        .with_update_kind(2);
    window_input(&root.content_root(), &up).expect("release");
}

/// Given_FocusManager.When_Tapped_Empty_Space: tapping outside the focused Button (inside the
/// Border's 100 px padding, where nothing handles the press) makes it lose focus (Uno
/// `PointerManager.CompletePointerUp`, InputManager.Pointers.cs:167-183).
#[test]
fn when_tapped_empty_space() {
    let button = button();
    let border = Border::create();
    support::set_thickness(
        &border,
        PROP_BORDER_PADDING,
        uno_types::Thickness { left: 100.0, top: 100.0, right: 100.0, bottom: 100.0 },
    );
    Border::set_child(&border, Some(&button)).expect("child");
    let root = new_root();
    root.set_content(&border);
    root.layout().expect("layout");
    root.pump();

    assert!(UIElement::focus(&button, FocusState::Programmatic));
    root.pump();
    assert!(is_focused(&root, &button));

    LOSING_FOCUS_RAISED.with(|flag| flag.set(false));
    let token = UIElement::add_handler(&button, LOSING_FOCUS, on_losing_focus_flag, std::ptr::null_mut(), None, false);

    // Tap outside of the button.
    tap(&root, 10.0, 10.0);
    root.pump();

    assert!(LOSING_FOCUS_RAISED.with(Cell::get), "Button should lose focus");
    assert!(!is_focused(&root, &button));
    UIElement::remove_handler(&button, token);
}
