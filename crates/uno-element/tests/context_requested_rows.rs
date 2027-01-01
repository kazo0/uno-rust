//! The upstream tests of `ContextRequested` and `ContextFlyout`, over code-built trees.
//!
//! Upstream calls the internal `ContextMenuProcessor` or `RaiseEvent`; these tests use the input
//! that leads there: a right click, a key or a touch hold.
//!
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.ContextRequested.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.ContextFlyoutParentChain.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.GamepadContextMenu.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_ContextRequested.cs
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/ContextMenuProcessor.cpp

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT;
use uno_element::scrolling::ScrollViewer;
use uno_element::selectors::list_view::ListView;
use uno_element::text_editing::TextBox;
use uno_element::{
    Border, Button, ContentControl, ContextRequestedEventArgs, Control, ControlTemplate,
    EventIndex, Flyout, FlyoutBase, FocusState, Grid, HandlerToken, HoldingRoutedEventArgs,
    HoldingState, ItemCollection, ItemsControl, MenuFlyout, MenuFlyoutItem, MenuFlyoutSeparator,
    MenuFlyoutSubItem, RoutedEventArgs, ScrollContentPresenter, StackPanel, TemplateContext,
    TemplateFactory, TextBlock, UIElement, VisualTreeHelper, is_live, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_UIELEMENT_CONTEXTCANCELED, EVENT_UIELEMENT_CONTEXTREQUESTED, EVENT_UIELEMENT_HOLDING,
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_STYLE,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND, PROP_UIELEMENT_CONTEXTFLYOUT, TYPE_BUTTON,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::{Setter, SetterBaseCollection, Style};
use uno_types::{Point, SizeF};

const MS: u64 = 1_000_000;
const VK_GAMEPAD_MENU: u32 = 207;
const VK_APPLICATION: u32 = 0x5D;
const VK_F10: u32 = 0x79;

type Element = Strong<DependencyObject>;
type Action = Rc<dyn Fn(&DependencyObject, &mut RoutedEventArgs)>;
/// What `TryGetPosition(element)` answered, or nothing when the handler did not run.
type Answer = Rc<Cell<Option<Option<Point>>>>;

thread_local! {
    static ACTIONS: RefCell<Vec<Action>> = const { RefCell::new(Vec::new()) };
    static CLOCK: Cell<u64> = const { Cell::new(0) };
}

extern "C" fn run_action(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let action = ACTIONS.with(|actions| actions.borrow()[ctx as usize].clone());
    action(sender, args);
}

fn register(action: impl Fn(&DependencyObject, &mut RoutedEventArgs) + 'static) -> *mut c_void {
    ACTIONS.with(|actions| {
        let mut actions = actions.borrow_mut();
        actions.push(Rc::new(action));
        (actions.len() - 1) as *mut c_void
    })
}

/// `element.<event> += action`.
fn on(
    element: &Element,
    event: u32,
    action: impl Fn(&DependencyObject, &mut RoutedEventArgs) + 'static,
) -> HandlerToken {
    let ctx = register(action);
    UIElement::add_handler(element, EventIndex(event), run_action, ctx, None, false)
}

/// Counts the `ContextRequested` events that `element` hears, and optionally handles them.
fn count_requests(element: &Element, handle: bool) -> Rc<Cell<u32>> {
    let count = Rc::new(Cell::new(0));
    let counted = count.clone();
    on(element, EVENT_UIELEMENT_CONTEXTREQUESTED, move |_, args| {
        counted.set(counted.get() + 1);
        if handle {
            args.set_handled(true);
        }
    });
    count
}

/// Handles the request on `element` and keeps the answer of `TryGetPosition(element)`.
fn ask_position(element: &Element) -> Answer {
    let answer = Answer::default();
    let kept = answer.clone();
    on(
        element,
        EVENT_UIELEMENT_CONTEXTREQUESTED,
        move |sender, args| {
            let sender = uno_base::Weak::from_ref(sender).upgrade();
            let request = args.payload::<ContextRequestedEventArgs>().expect("args");
            kept.set(Some(request.try_get_position(sender.as_ref())));
            args.set_handled(true);
        },
    );
    answer
}

/// `args.Handled` after the request has passed `root`, or nothing when none came.
fn handled_at(root: &Element) -> Rc<Cell<Option<bool>>> {
    let handled = Rc::new(Cell::new(None));
    let kept = handled.clone();
    let ctx = register(move |_, args| kept.set(Some(args.handled())));
    let event = EventIndex(EVENT_UIELEMENT_CONTEXTREQUESTED);
    UIElement::add_handler(root, event, run_action, ctx, None, true);
    handled
}

// ---- trees ----

fn set(element: &DependencyObject, property: u32, value: Value) {
    element
        .set_value(PropertyIndex(property), value)
        .expect("property");
}

fn sized(element: &DependencyObject, width: f64, height: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
}

fn border(width: f64, height: f64) -> Element {
    let border = Border::create();
    let brush = Value::Object(SolidColorBrush::create());
    set(&border, PROP_BORDER_BACKGROUND, brush);
    sized(&border, width, height);
    border
}

/// A 100x40 Button with a template that can be hit.
fn button() -> Element {
    fn recipe(_: &mut TemplateContext) -> Element {
        border(f64::NAN, f64::NAN)
    }
    let button = Button::create();
    let recipe = TemplateFactory::new(recipe);
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), recipe);
    Control::set_template(&button, Some(&template)).expect("Template");
    sized(&button, 100.0, 40.0);
    button
}

/// `new Border { Child = child, Width = 200, Height = 100 }`.
fn border_around(child: &Element) -> Element {
    let parent = border(200.0, 100.0);
    Border::set_child(&parent, Some(child)).expect("Child");
    parent
}

/// `UITestHelper.Load`.
fn load(content: &Element) -> support::TestRoot {
    let size = SizeF {
        width: 400.0,
        height: 400.0,
    };
    let root = support::TestRoot::new(size, 1.0);
    root.set_content(content);
    settle(&root);
    assert!(is_live(content));
    root
}

fn settle(root: &support::TestRoot) {
    root.layout().expect("layout");
    support::drain_posted_work();
}

// ---- flyouts ----

fn menu_item(text: &str) -> Element {
    let item = MenuFlyoutItem::create();
    MenuFlyoutItem::set_text(&item, text).expect("Text");
    item
}

fn menu(texts: &[&str]) -> Element {
    let flyout = MenuFlyout::create();
    for text in texts {
        add_item(&MenuFlyout::items(&flyout), &menu_item(text));
    }
    flyout
}

fn add_item(items: &Element, item: &Element) {
    ItemCollection::append(items, Value::Object(item.clone()));
}

fn set_context_flyout(element: &Element, flyout: &Element) {
    let flyout = Value::Object(flyout.clone());
    set(element, PROP_UIELEMENT_CONTEXTFLYOUT, flyout);
}

fn context_flyout(element: &DependencyObject) -> Option<Element> {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)) {
        Value::Object(flyout) => Some(flyout),
        _ => None,
    }
}

fn is_same(actual: &Option<Element>, expected: &Element) -> bool {
    actual
        .as_ref()
        .is_some_and(|actual| actual.ptr_eq(expected))
}

fn count_opened(flyout: &Element) -> Rc<Cell<u32>> {
    let opened = Rc::new(Cell::new(0));
    let counted = opened.clone();
    let ctx = register(move |_, _| counted.set(counted.get() + 1));
    FlyoutBase::add_opened_handler(flyout, run_action, ctx, None);
    opened
}

fn open_popups(root: &support::TestRoot) -> usize {
    VisualTreeHelper::get_open_popups(&root.content_root()).len()
}

// ---- input ----

fn send(root: &support::TestRoot, event: &InputEvent<'_>) {
    window_input(&root.content_root(), event).expect("valid input event");
}

fn center(element: &Element) -> (f64, f64) {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    (
        matrix.offset_x + f64::from(size.width) / 2.0,
        matrix.offset_y + f64::from(size.height) / 2.0,
    )
}

/// A right click on the centre of `element`, a second after the previous one.
fn right_click(root: &support::TestRoot, element: &Element) {
    let (x, y) = center(element);
    let at = CLOCK.get() + 1000 * MS;
    CLOCK.set(at);
    let in_range = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    let pressed = in_range | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON;
    for (kind, flags) in [
        (InputKind::PointerDown, pressed),
        (InputKind::PointerUp, in_range),
    ] {
        let event = support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, at);
        send(root, &event.with_flags(flags));
    }
    settle(root);
}

fn press_key(root: &support::TestRoot, element: &Element, key: u32, modifiers: u32) {
    assert!(UIElement::focus(element, FocusState::Programmatic), "focus");
    let event = InputEvent::new(InputKind::KeyDown, MS)
        .with_key(key, 0x1E, 1)
        .with_modifiers(modifiers);
    send(root, &event);
    settle(root);
}

/// Presses the finger `id` on the centre of `element`, `at` milliseconds after the start.
fn press_finger(root: &support::TestRoot, id: u32, element: &Element, at: u64) {
    pump_to(root, at);
    let (x, y) = center(element);
    // Only the first finger is the primary pointer.
    let primary = if id == 1 { UNO_INPUT_FLAG_PRIMARY } else { 0 };
    let flags = UNO_INPUT_FLAG_IN_RANGE
        | primary
        | UNO_INPUT_FLAG_IN_CONTACT
        | UNO_INPUT_FLAG_LEFT_BUTTON;
    let touch = PointerDeviceKind::Touch;
    let event = support::pointer_event(InputKind::PointerDown, id, touch, x, y, at * MS);
    send(root, &event.with_flags(flags).with_pressure(1.0));
}

/// Runs the timers and the work that are due at `at` milliseconds.
fn pump_to(root: &support::TestRoot, at: u64) {
    root.pump_at(at * MS);
    support::drain_posted_work();
}

// ---- Given_UIElement.ContextRequested.cs ----

#[test]
fn when_context_requested_event_is_raised() {
    let button = button();
    let received = Rc::new(Cell::new(None));
    let kept = received.clone();
    on(&button, EVENT_UIELEMENT_CONTEXTREQUESTED, move |_, args| {
        kept.set(args.payload::<ContextRequestedEventArgs>().copied());
    });
    let root = load(&button);
    right_click(&root, &button);
    assert!(received.get().is_some(), "raised, with its args");
}

#[test]
fn when_context_requested_try_get_position_returns_correct_position() {
    let button = button();
    let answer = ask_position(&button);
    let root = load(&button);
    right_click(&root, &button);
    assert_eq!(
        answer.get(),
        Some(Some(Point { x: 50.0, y: 20.0 })),
        "TryGetPosition should return true for a pointer"
    );
}

#[test]
fn when_context_requested_keyboard_invocation_try_get_position_returns_false() {
    let button = button();
    let answer = ask_position(&button);
    let root = load(&button);
    press_key(&root, &button, VK_F10, VIRTUAL_KEY_MODIFIER_SHIFT);
    assert_eq!(answer.get(), Some(None), "raised, without a position");
}

#[test]
fn when_context_requested_handled_context_flyout_still_shown() {
    let flyout = menu(&["Option 1"]);
    let button = button();
    set_context_flyout(&button, &flyout);
    count_requests(&button, true);
    let root = load(&button);
    right_click(&root, &button);
    assert!(
        FlyoutBase::is_open(&flyout),
        "the flyout is shown before the handlers of its own element"
    );
}

#[test]
fn when_context_requested_not_handled_context_flyout_shown() {
    let flyout = menu(&["Option 1"]);
    let button = button();
    set_context_flyout(&button, &flyout);
    let root = load(&button);
    right_click(&root, &button);
    assert!(FlyoutBase::is_open(&flyout));
    FlyoutBase::hide(&flyout);
}

#[test]
fn when_context_requested_bubbles_up_tree() {
    let inner = button();
    let outer = border_around(&inner);
    let requests = count_requests(&outer, false);
    let root = load(&outer);
    right_click(&root, &inner);
    assert_eq!(requests.get(), 1, "bubbles to the parent");
}

// ---- Given_UIElement.ContextFlyoutParentChain.cs ----

#[test]
fn when_child_has_no_context_flyout_parent_flyout_shows() {
    let flyout = menu(&["Test Item"]);
    let opened = count_opened(&flyout);
    let child = button();
    let parent = border_around(&child);
    set_context_flyout(&parent, &flyout);
    let handled = handled_at(&parent);
    let root = load(&parent);

    right_click(&root, &child);
    assert_eq!(handled.get(), Some(true), "handled by the parent's flyout");
    assert_eq!(opened.get(), 1, "the parent's flyout opens");
    FlyoutBase::hide(&flyout);
}

#[test]
fn when_child_has_context_flyout_child_flyout_shows() {
    let parent_flyout = menu(&["Parent Item"]);
    let child_flyout = menu(&["Child Item"]);
    let parent_opened = count_opened(&parent_flyout);
    let child_opened = count_opened(&child_flyout);
    let child = button();
    set_context_flyout(&child, &child_flyout);
    let parent = border_around(&child);
    set_context_flyout(&parent, &parent_flyout);
    let handled = handled_at(&parent);
    let root = load(&parent);

    right_click(&root, &child);
    assert_eq!(handled.get(), Some(true));
    assert_eq!(child_opened.get(), 1, "the child's own flyout opens");
    assert_eq!(parent_opened.get(), 0, "the parent's does not");
    FlyoutBase::hide(&child_flyout);
}

#[test]
fn when_no_context_flyout_in_tree_event_not_handled() {
    let child = button();
    let parent = border_around(&child);
    let handled = handled_at(&parent);
    let root = load(&parent);
    right_click(&root, &child);
    assert_eq!(handled.get(), Some(false), "raised, and not handled");
}

#[test]
fn when_grandparent_has_context_flyout_it_shows() {
    let flyout = menu(&["Grandparent Item"]);
    let opened = count_opened(&flyout);
    let child = button();
    let parent = Border::create();
    Border::set_child(&parent, Some(&child)).expect("Child");
    let grandparent = Grid::create();
    set_context_flyout(&grandparent, &flyout);
    sized(&grandparent, 300.0, 200.0);
    support::append_child(&grandparent, &parent);
    let handled = handled_at(&grandparent);
    let root = load(&grandparent);

    right_click(&root, &child);
    assert_eq!(handled.get(), Some(true));
    assert_eq!(opened.get(), 1, "the grandparent's flyout opens");
    FlyoutBase::hide(&flyout);
}

#[test]
fn when_handler_sets_handled_context_flyout_not_shown() {
    let flyout = menu(&["Test Item"]);
    let opened = count_opened(&flyout);
    let child = button();
    let parent = border_around(&child);
    set_context_flyout(&parent, &flyout);
    let root = load(&parent);
    count_requests(&child, true);
    let handled = handled_at(&parent);

    right_click(&root, &child);
    assert_eq!(handled.get(), Some(true), "handled by the handler");
    assert_eq!(opened.get(), 0);
    assert!(!FlyoutBase::is_open(&flyout));
}

// ---- Given_UIElement.GamepadContextMenu.cs ----

/// Presses `key` on a Button of the given size and returns what `TryGetPosition` answered.
fn position_of_key(key: u32, modifiers: u32, (width, height): (f64, f64)) -> Option<Option<Point>> {
    let button = button();
    sized(&button, width, height);
    let answer = ask_position(&button);
    let root = load(&button);
    press_key(&root, &button, key, modifiers);
    answer.get()
}

#[test]
fn when_gamepad_menu_position_not_available() {
    let answer = position_of_key(VK_GAMEPAD_MENU, 0, (200.0, 100.0));
    assert_eq!(answer, Some(None), "raised, without a position");
}

#[test]
fn when_shift_f10_position_is_keyboard_default() {
    let answer = position_of_key(VK_F10, VIRTUAL_KEY_MODIFIER_SHIFT, (200.0, 100.0));
    assert_eq!(answer, Some(None), "raised, without a position");
}

#[test]
fn when_application_key_position_is_keyboard_default() {
    let answer = position_of_key(VK_APPLICATION, 0, (200.0, 100.0));
    assert_eq!(answer, Some(None), "raised, without a position");
}

#[test]
fn when_gamepad_menu_on_zero_size_element_falls_back() {
    let answer = position_of_key(VK_GAMEPAD_MENU, 0, (0.0, 0.0));
    assert_eq!(answer, Some(None), "raised, without a position");
}

// ---- Input/Given_ContextRequested.cs ----

#[test]
fn when_context_requested_event_can_be_subscribed() {
    let target = border(100.0, 100.0);
    let requests = count_requests(&target, true);
    let _root = load(&target);
    assert_eq!(requests.get(), 0, "not raised without input");
}

#[test]
fn when_context_canceled_event_can_be_subscribed() {
    let target = border(100.0, 100.0);
    let canceled = Rc::new(Cell::new(false));
    let kept = canceled.clone();
    on(&target, EVENT_UIELEMENT_CONTEXTCANCELED, move |_, _| {
        kept.set(true);
    });
    let _root = load(&target);
    assert!(!canceled.get(), "not raised without input");
}

#[test]
fn when_context_flyout_is_set_property_returns_value() {
    let flyout = menu(&["Test Item"]);
    let target = button();
    set_context_flyout(&target, &flyout);
    let _root = load(&target);
    assert!(is_same(&context_flyout(&target), &flyout));
}

#[test]
fn when_context_flyout_is_null_by_default() {
    let target = button();
    let _root = load(&target);
    assert!(context_flyout(&target).is_none());
}

#[test]
fn when_context_flyout_can_be_changed() {
    let flyout1 = menu(&["Item 1"]);
    let flyout2 = menu(&["Item 2"]);
    let target = button();
    set_context_flyout(&target, &flyout1);
    let _root = load(&target);
    assert!(is_same(&context_flyout(&target), &flyout1));

    set_context_flyout(&target, &flyout2);
    assert!(is_same(&context_flyout(&target), &flyout2));

    set(&target, PROP_UIELEMENT_CONTEXTFLYOUT, Value::Null);
    assert!(context_flyout(&target).is_none());
}

#[test]
fn when_context_requested_handler_can_set_handled() {
    let target = button();
    let seen = Rc::new(Cell::new(None));
    let kept = seen.clone();
    on(&target, EVENT_UIELEMENT_CONTEXTREQUESTED, move |_, args| {
        let before = args.handled();
        args.set_handled(true);
        kept.set(Some((before, args.handled())));
    });
    let root = load(&target);
    right_click(&root, &target);
    assert_eq!(
        seen.get(),
        Some((false, true)),
        "Handled is false initially and true after it was set"
    );
}

#[test]
fn when_context_flyout_context_request_is_not_raised() {
    let flyout = menu(&["Test Item"]);
    let target = button();
    set_context_flyout(&target, &flyout);
    let requests = count_requests(&target, false);
    let root = load(&target);
    let before = open_popups(&root);

    right_click(&root, &target);
    assert_eq!(open_popups(&root), before + 1, "a popup for the flyout");
    assert_eq!(requests.get(), 0, "the shown flyout handled the request");
}

#[test]
fn when_context_requested_handler_can_access_original_source() {
    let child = border(50.0, 50.0);
    let parent = border_around(&child);
    let source = Rc::new(RefCell::new(None));
    let kept = source.clone();
    on(&parent, EVENT_UIELEMENT_CONTEXTREQUESTED, move |_, args| {
        kept.replace(args.original_source().cloned());
        args.set_handled(true);
    });
    let root = load(&parent);
    assert!(source.borrow().is_none());

    right_click(&root, &child);
    assert!(
        is_same(&source.borrow(), &child),
        "the child on which the event was raised"
    );
}

#[test]
fn when_context_flyout_on_nested_elements() {
    let child_flyout = menu(&["Child Item"]);
    let parent_flyout = menu(&["Parent Item"]);
    let child = button();
    set_context_flyout(&child, &child_flyout);
    let parent = border_around(&child);
    set_context_flyout(&parent, &parent_flyout);
    let _root = load(&parent);
    assert!(is_same(&context_flyout(&child), &child_flyout));
    assert!(is_same(&context_flyout(&parent), &parent_flyout));
}

#[test]
fn when_child_without_context_flyout_parent_has_one() {
    let child = button();
    let parent = border_around(&child);
    set_context_flyout(&parent, &menu(&["Parent Item"]));
    let _root = load(&parent);
    assert!(context_flyout(&child).is_none());
    assert!(context_flyout(&parent).is_some());
}

#[test]
fn when_multiple_context_requested_handlers() {
    let target = button();
    let handler1 = count_requests(&target, false);
    let handler2 = count_requests(&target, true);
    let root = load(&target);
    assert_eq!((handler1.get(), handler2.get()), (0, 0));

    right_click(&root, &target);
    assert_eq!((handler1.get(), handler2.get()), (1, 1));
    right_click(&root, &target);
    assert_eq!((handler1.get(), handler2.get()), (2, 2));
}

#[test]
fn when_handler_removed_after_adding() {
    let target = button();
    let calls = Rc::new(Cell::new(0));
    let counted = calls.clone();
    let token = on(&target, EVENT_UIELEMENT_CONTEXTREQUESTED, move |_, _| {
        counted.set(counted.get() + 1);
    });
    assert!(UIElement::remove_handler(&target, token));
    let still_there = count_requests(&target, false);
    let root = load(&target);
    assert_eq!(calls.get(), 0);

    right_click(&root, &target);
    assert_eq!(still_there.get(), 1, "the event is raised");
    assert_eq!(calls.get(), 0, "a removed handler is not called");
}

#[test]
fn when_context_flyout_is_menu_flyout() {
    let target = TextBox::create();
    TextBox::set_text(&target, "Test text").expect("Text");
    set_context_flyout(&target, &menu(&["Cut", "Copy", "Paste"]));
    let _root = load(&target);
    let flyout = context_flyout(&target).expect("ContextFlyout");
    assert!(MenuFlyout::is_menu_flyout(&flyout));
    assert_eq!(ItemCollection::size(&MenuFlyout::items(&flyout)), 3);
}

#[test]
fn when_context_flyout_is_flyout() {
    support::install_committed_fonts();
    let content = TextBlock::create();
    TextBlock::set_text(&content, Value::Str("Custom flyout content".into())).expect("Text");
    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(content)).expect("Content");
    let target = button();
    set_context_flyout(&target, &flyout);
    let _root = load(&target);
    let actual = context_flyout(&target).expect("ContextFlyout");
    assert_eq!(actual.type_index(), Flyout::create().type_index());
}

#[test]
fn when_context_flyout_on_button() {
    let target = button();
    set_context_flyout(&target, &menu(&["Action"]));
    let _root = load(&target);
    assert!(context_flyout(&target).is_some());
}

#[test]
fn when_context_flyout_on_text_box() {
    let target = TextBox::create();
    TextBox::set_text(&target, "Sample text").expect("Text");
    let flyout = menu(&["Cut", "Copy"]);
    set_context_flyout(&target, &flyout);
    let _root = load(&target);
    assert!(
        is_same(&context_flyout(&target), &flyout),
        "not the TextBox's own menu"
    );
}

#[test]
fn when_context_flyout_on_list_view() {
    let target = ListView::create();
    set_context_flyout(&target, &menu(&["Delete", "Edit"]));
    let source = ItemCollection::create();
    for item in ["Item 1", "Item 2", "Item 3"] {
        ItemCollection::append(&source, Value::Str(item.into()));
    }
    ItemsControl::set_items_source(&target, Value::Object(source)).expect("ItemsSource");
    let _root = load(&target);
    assert!(context_flyout(&target).is_some());
}

#[test]
fn when_context_flyout_on_grid() {
    let target = Grid::create();
    sized(&target, 200.0, 200.0);
    let brush = Value::Object(SolidColorBrush::create());
    set(&target, PROP_PANEL_BACKGROUND, brush);
    set_context_flyout(&target, &menu(&["Refresh"]));
    let _root = load(&target);
    assert!(context_flyout(&target).is_some());
}

#[test]
fn when_context_flyout_on_border() {
    let target = border(100.0, 100.0);
    set_context_flyout(&target, &menu(&["Option"]));
    let _root = load(&target);
    assert!(context_flyout(&target).is_some());
}

/// `Handled` lives on the shared `RoutedEventArgs`, which carries the args of the event.
#[test]
fn when_context_requested_event_args_created() {
    let mut args = RoutedEventArgs::new();
    args.set_payload(ContextRequestedEventArgs::default());
    assert!(!args.handled(), "false by default");
    args.set_handled(true);
    assert!(args.handled(), "settable");
}

#[test]
fn when_menu_flyout_has_items() {
    let flyout = menu(&["Cut", "Copy", "Paste"]);
    let items = MenuFlyout::items(&flyout);
    add_item(&items, &MenuFlyoutSeparator::create());
    add_item(&items, &menu_item("Delete"));
    let target = button();
    set_context_flyout(&target, &flyout);
    let _root = load(&target);
    let flyout = context_flyout(&target).expect("ContextFlyout");
    assert_eq!(ItemCollection::size(&MenuFlyout::items(&flyout)), 5);
}

#[test]
fn when_menu_flyout_has_sub_menus() {
    let sub_item = MenuFlyoutSubItem::create();
    MenuFlyoutSubItem::set_text(&sub_item, "More Options").expect("Text");
    for text in ["Option A", "Option B"] {
        add_item(&MenuFlyoutSubItem::items(&sub_item), &menu_item(text));
    }
    let flyout = menu(&["Simple Item"]);
    add_item(&MenuFlyout::items(&flyout), &sub_item);
    let target = button();
    set_context_flyout(&target, &flyout);
    let _root = load(&target);

    let items = MenuFlyout::items(&context_flyout(&target).expect("ContextFlyout"));
    assert_eq!(ItemCollection::size(&items), 2);
    let Ok(Value::Object(sub_menu)) = ItemCollection::get_at(&items, 1) else {
        panic!("the second item");
    };
    assert!(MenuFlyoutSubItem::is_menu_flyout_sub_item(&sub_menu));
    let sub_items = MenuFlyoutSubItem::items(&sub_menu);
    assert_eq!(ItemCollection::size(&sub_items), 2);
}

#[test]
fn when_context_flyout_set_via_style() {
    let flyout = menu(&["Styled Item"]);
    let style = Style::create_for_target(TypeIndex(TYPE_BUTTON));
    let property = PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT);
    let setter = Setter::create_with(property, Value::Object(flyout.clone()));
    SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
    let button = button();
    set(&button, PROP_FRAMEWORKELEMENT_STYLE, Value::Object(style));
    let root = load(&button);
    assert!(is_same(&context_flyout(&button), &flyout));

    right_click(&root, &button);
    assert!(FlyoutBase::is_open(&flyout), "the styled flyout opens");
}

/// A 200x100 ScrollViewer around `content`.
fn scroller(content: &Element) -> Element {
    fn recipe(cx: &mut TemplateContext) -> Element {
        let presenter = ScrollContentPresenter::create();
        cx.register_name("ScrollContentPresenter", &presenter)
            .expect("name");
        let root = Border::create();
        Border::set_child(&root, Some(&presenter)).expect("child");
        root
    }
    let viewer = ScrollViewer::create();
    let recipe = TemplateFactory::new(recipe);
    let template = ControlTemplate::create_for_target(viewer.type_index(), recipe);
    Control::set_template(&viewer, Some(&template)).expect("Template");
    ContentControl::set_content(&viewer, Value::Object(content.clone())).expect("Content");
    sized(&viewer, 200.0, 100.0);
    viewer
}

fn count_holds(element: &Element) -> Rc<Cell<u32>> {
    let holds = Rc::new(Cell::new(0));
    let counted = holds.clone();
    on(element, EVENT_UIELEMENT_HOLDING, move |_, args| {
        let holding = args.payload::<HoldingRoutedEventArgs>().expect("args");
        if holding.holding_state() == HoldingState::Started {
            counted.set(counted.get() + 1);
        }
    });
    holds
}

/// A hold starts 800 ms after the press, and the request of `pannable` waits 500 ms more. The
/// second finger is pressed before the first hold starts, because a press also ends the wait.
#[test]
fn when_touch_hold_on_non_pannable_then_pending_delayed_request_is_dropped() {
    let pannable = border(100.0, 50.0);
    let pannable_requests = count_requests(&pannable, true);
    let pannable_holds = count_holds(&pannable);
    let other = border(100.0, 50.0);
    let other_requests = count_requests(&other, true);
    let page = StackPanel::create();
    support::append_child(&page, &scroller(&pannable));
    support::append_child(&page, &other);
    let root = load(&page);

    press_finger(&root, 1, &pannable, 1000);
    press_finger(&root, 2, &other, 1300);
    pump_to(&root, 1800);
    assert_eq!(pannable_holds.get(), 1, "the first hold started");
    assert_eq!(pannable_requests.get(), 0, "its request is delayed");

    pump_to(&root, 2100);
    assert_eq!(other_requests.get(), 1, "raised right away");

    // The delayed request was due at 2300 ms.
    pump_to(&root, 2300);
    pump_to(&root, 2900);
    assert_eq!(pannable_requests.get(), 0, "the new hold dropped it");
    assert_eq!(other_requests.get(), 1);
}
