//! The upstream tests of `ContextRequested` that inject pointer input, over code-built trees.
//!
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_ContextRequested.Injection.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_ContextRequested.Injection.Bubbling.cs
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/ContentRoot/ContextMenuProcessor.cpp

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_element::scrolling::ScrollViewer;
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::list_view_item::ListViewItem;
use uno_element::{
    Border, Button, CompositeTransform, ContentControl, ContextRequestedEventArgs, Control,
    ControlTemplate, EventIndex, FlyoutBase, Grid, HoldingRoutedEventArgs, HoldingState,
    ItemCollection, ItemsControl, ItemsPanelTemplate, MenuFlyout, MenuFlyoutItem, RoutedEventArgs,
    ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory, UIElement,
    VisualTreeHelper, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_CONTEXTREQUESTED, EVENT_UIELEMENT_HOLDING, PROP_BORDER_BACKGROUND,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND,
    PROP_UIELEMENT_CANDRAG, PROP_UIELEMENT_CONTEXTFLYOUT, PROP_UIELEMENT_RENDERTRANSFORM,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::{Point, SizeF};

const MS: u64 = 1_000_000;

type Element = Strong<DependencyObject>;
type Action = Rc<dyn Fn(&DependencyObject, &mut RoutedEventArgs)>;

thread_local! {
    static ACTIONS: RefCell<Vec<Action>> = const { RefCell::new(Vec::new()) };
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
) {
    let ctx = register(action);
    UIElement::add_handler(element, EventIndex(event), run_action, ctx, None, false);
}

/// Whether `element` heard `ContextRequested`; its handler marks the request handled or not.
fn hears_request(element: &Element, handle: bool) -> Rc<Cell<bool>> {
    let heard = Rc::new(Cell::new(false));
    let kept = heard.clone();
    on(element, EVENT_UIELEMENT_CONTEXTREQUESTED, move |_, args| {
        kept.set(true);
        if handle {
            args.set_handled(true);
        }
    });
    heard
}

/// Handles the request on `element` and keeps `TryGetPosition(element)`.
fn received_position(element: &Element) -> Rc<Cell<Option<Point>>> {
    let position = Rc::new(Cell::new(None));
    let kept = position.clone();
    on(
        element,
        EVENT_UIELEMENT_CONTEXTREQUESTED,
        move |sender, args| {
            let sender = uno_base::Weak::from_ref(sender).upgrade();
            let request = args.payload::<ContextRequestedEventArgs>().expect("args");
            kept.set(request.try_get_position(sender.as_ref()));
            args.set_handled(true);
        },
    );
    position
}

/// The original sources of the holds that started on `element`.
fn hold_sources(element: &Element) -> Rc<RefCell<Vec<Element>>> {
    let sources = Rc::new(RefCell::new(Vec::new()));
    let kept = sources.clone();
    on(element, EVENT_UIELEMENT_HOLDING, move |_, args| {
        let holding = args.payload::<HoldingRoutedEventArgs>().expect("args");
        if holding.holding_state() == HoldingState::Started {
            let source = args.original_source().expect("source");
            kept.borrow_mut().push(source.clone());
        }
    });
    sources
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

fn border_around(child: &Element, width: f64, height: f64) -> Element {
    let parent = border(width, height);
    Border::set_child(&parent, Some(child)).expect("Child");
    parent
}

/// Gives `control` the size and a template that can be hit.
fn templated(control: Element, width: f64, height: f64) -> Element {
    fn recipe(_: &mut TemplateContext) -> Element {
        border(f64::NAN, f64::NAN)
    }
    let recipe = TemplateFactory::new(recipe);
    let template = ControlTemplate::create_for_target(control.type_index(), recipe);
    Control::set_template(&control, Some(&template)).expect("Template");
    sized(&control, width, height);
    control
}

fn button(width: f64, height: f64) -> Element {
    templated(Button::create(), width, height)
}

fn panel(panel: Element, children: &[&Element]) -> Element {
    for child in children {
        support::append_child(&panel, child);
    }
    panel
}

fn scroller(content: &Element, width: f64, height: f64) -> Element {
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
    sized(&viewer, width, height);
    viewer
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
    root
}

fn settle(root: &support::TestRoot) {
    root.layout().expect("layout");
    support::drain_posted_work();
}

/// Gives `element` a `ContextFlyout` with one item, and counts how often it opens.
fn give_flyout(element: &Element, text: &str) -> (Element, Rc<Cell<u32>>) {
    let item = MenuFlyoutItem::create();
    MenuFlyoutItem::set_text(&item, text).expect("Text");
    let flyout = MenuFlyout::create();
    ItemCollection::append(&MenuFlyout::items(&flyout), Value::Object(item));
    let opened = Rc::new(Cell::new(0));
    let counted = opened.clone();
    let ctx = register(move |_, _| counted.set(counted.get() + 1));
    FlyoutBase::add_opened_handler(&flyout, run_action, ctx, None);
    let value = Value::Object(flyout.clone());
    set(element, PROP_UIELEMENT_CONTEXTFLYOUT, value);
    (flyout, opened)
}

// ---- input ----

/// `GetAbsoluteBounds().GetCenter()`.
fn center(element: &Element) -> (f64, f64) {
    let matrix = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    (
        matrix.offset_x + matrix.m11 * f64::from(size.width) / 2.0,
        matrix.offset_y + matrix.m22 * f64::from(size.height) / 2.0,
    )
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) {
    window_input(&root.content_root(), event).expect("valid input event");
}

fn right_click(root: &support::TestRoot, element: &Element) {
    let (x, y) = center(element);
    let in_range = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    let pressed = in_range | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON;
    for (kind, flags) in [
        (InputKind::PointerDown, pressed),
        (InputKind::PointerUp, in_range),
    ] {
        let event = support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, 1000 * MS);
        send(root, &event.with_flags(flags));
    }
    settle(root);
}

/// Sends a touch event of the finger `id`, `at` milliseconds after the start of the test.
fn finger(root: &support::TestRoot, kind: InputKind, id: u32, position: (f64, f64), at: u64) {
    finger_with_pressure(root, kind, id, position, at, 1.0);
}

/// `finger`, with the pressure that the device reports while the finger is down.
fn finger_with_pressure(
    root: &support::TestRoot,
    kind: InputKind,
    id: u32,
    (x, y): (f64, f64),
    at: u64,
    pressure: f32,
) {
    pump_to(root, at);
    // Only the first finger is the primary pointer.
    let primary = if ![2, 22].contains(&id) { UNO_INPUT_FLAG_PRIMARY } else { 0 };
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | primary;
    let contact = kind != InputKind::PointerUp;
    if contact {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    let event = support::pointer_event(kind, id, PointerDeviceKind::Touch, x, y, at * MS);
    let pressure = if contact { pressure } else { 0.0 };
    send(root, &event.with_flags(flags).with_pressure(pressure));
    support::drain_posted_work();
}

/// Runs the timers and the work that are due at `at` milliseconds.
fn pump_to(root: &support::TestRoot, at: u64) {
    root.pump_at(at * MS);
    support::drain_posted_work();
}

// ---- Given_ContextRequested.Injection.cs ----

#[test]
fn when_right_click_raises_context_requested() {
    let target = border(100.0, 100.0);
    let position = received_position(&target);
    let root = load(&target);
    right_click(&root, &target);
    assert!(position.get().is_some(), "raised, with a position");
}

#[test]
fn when_right_click_position_is_correct() {
    let target = border(200.0, 200.0);
    let position = received_position(&target);
    let root = load(&target);
    right_click(&root, &target);
    assert_eq!(position.get(), Some(Point { x: 100.0, y: 100.0 }));
}

#[test]
fn when_right_click_context_flyout_shows() {
    let target = button(100.0, 50.0);
    let (flyout, opened) = give_flyout(&target, "Test Item");
    let root = load(&target);
    right_click(&root, &target);
    assert_eq!(opened.get(), 1, "opens on a right click");
    FlyoutBase::hide(&flyout);
}

#[test]
fn when_right_click_child_without_context_flyout_parent_flyout_shows() {
    let child = button(80.0, 40.0);
    let parent = border_around(&child, 200.0, 100.0);
    let (flyout, opened) = give_flyout(&parent, "Parent Item");
    let root = load(&parent);
    right_click(&root, &child);
    assert_eq!(opened.get(), 1, "the parent's flyout opens");
    FlyoutBase::hide(&flyout);
}

#[test]
fn when_right_click_child_with_context_flyout_child_flyout_shows() {
    let child = button(80.0, 40.0);
    let (child_flyout, child_opened) = give_flyout(&child, "Child Item");
    let parent = border_around(&child, 200.0, 100.0);
    let (_, parent_opened) = give_flyout(&parent, "Parent Item");
    let root = load(&parent);
    right_click(&root, &child);
    assert_eq!(child_opened.get(), 1);
    assert_eq!(parent_opened.get(), 0, "not when the child has one");
    FlyoutBase::hide(&child_flyout);
}

#[test]
fn when_right_click_event_bubbles_to_parent() {
    let child = button(80.0, 40.0);
    let parent = border_around(&child, 200.0, 100.0);
    let child_heard = hears_request(&child, false);
    let parent_heard = hears_request(&parent, true);
    let root = load(&parent);
    right_click(&root, &child);
    assert!(child_heard.get());
    assert!(parent_heard.get(), "the child did not handle it");
}

#[test]
fn when_right_click_event_does_not_bubble_when_handled() {
    let child = button(80.0, 40.0);
    let parent = border_around(&child, 200.0, 100.0);
    let child_heard = hears_request(&child, true);
    let parent_heard = hears_request(&parent, false);
    let root = load(&parent);
    right_click(&root, &child);
    assert!(child_heard.get());
    assert!(!parent_heard.get(), "the child handled it");
}

#[test]
fn when_right_click_original_source_is_correct() {
    let inner = button(60.0, 30.0);
    let outer = border_around(&inner, 150.0, 80.0);
    let source = Rc::new(RefCell::new(None));
    let kept = source.clone();
    on(&outer, EVENT_UIELEMENT_CONTEXTREQUESTED, move |_, args| {
        kept.replace(args.original_source().cloned());
        args.set_handled(true);
    });
    let root = load(&outer);
    right_click(&root, &inner);

    let mut source = source.borrow().clone();
    assert!(source.is_some(), "OriginalSource is set");
    while let Some(element) = source.clone()
        && !element.ptr_eq(&inner)
    {
        source = VisualTreeHelper::get_parent(&element);
    }
    assert!(source.is_some(), "the inner Button or a part of it");
}

/// Upstream's row for this (`When_Touch_Hold_Starts_Drag_Delayed_ContextFlyout_Does_Not_Open`)
/// waits for `DragStarting`, which nothing raises yet. This keeps its last assertion.
#[test]
fn a_finger_that_moves_after_its_hold_on_a_draggable_element_opens_no_flyout() {
    let target = border(100.0, 100.0);
    set(&target, PROP_UIELEMENT_CANDRAG, Value::Bool(true));
    let (_, opened) = give_flyout(&target, "Item");
    let holds = hold_sources(&target);
    let page = panel(Grid::create(), &[&target]);
    let root = load(&page);
    let (x, y) = center(&target);

    finger(&root, InputKind::PointerDown, 1, (x, y), 1000);
    pump_to(&root, 1800);
    assert_eq!(holds.borrow().len(), 1);
    assert_eq!(opened.get(), 0, "delayed on a draggable element");
    for step in 1..=10_u32 {
        let to = (x + 10.0 * f64::from(step), y);
        let at = 1800 + 10 * u64::from(step);
        finger(&root, InputKind::PointerMove, 1, to, at);
    }
    pump_to(&root, 2300);
    pump_to(&root, 2700);
    assert_eq!(opened.get(), 0);
    finger(&root, InputKind::PointerUp, 1, (x + 100.0, y), 2800);
}

/// The page of the two tests with two fingers: `target` in a ScrollViewer, above `other`.
fn two_finger_page(target: &Element, other: &Element) -> support::TestRoot {
    let viewer = scroller(target, 200.0, 100.0);
    load(&panel(StackPanel::create(), &[&viewer, other]))
}

#[test]
fn when_touch_hold_then_second_finger_pressed_delayed_context_flyout_does_not_open() {
    let target = border(100.0, 50.0);
    let (_, opened) = give_flyout(&target, "Item");
    let holds = hold_sources(&target);
    let other = border(100.0, 50.0);
    let root = two_finger_page(&target, &other);

    finger(&root, InputKind::PointerDown, 11, center(&target), 1000);
    pump_to(&root, 1800);
    assert_eq!(holds.borrow().len(), 1, "the hold is recognised");
    assert_eq!(opened.get(), 0, "delayed on a pannable element");

    // The request was due at 2300 ms, and the hold of the second finger starts at 2700 ms.
    finger(&root, InputKind::PointerDown, 22, center(&other), 1900);
    pump_to(&root, 2300);
    pump_to(&root, 2500);
    assert_eq!(opened.get(), 0, "the second press drops the request");
    finger(&root, InputKind::PointerUp, 22, center(&other), 2510);
    finger(&root, InputKind::PointerUp, 11, center(&target), 2520);
}

/// The time is simulated here, so upstream's retries are not needed.
#[test]
fn when_two_fingers_held_second_hold_drops_first_delayed_context_flyout() {
    let target = border(100.0, 50.0);
    let (_, opened) = give_flyout(&target, "Item");
    let first_holds = hold_sources(&target);
    let other = border(100.0, 50.0);
    let second_holds = hold_sources(&other);
    let root = two_finger_page(&target, &other);
    let (first, second) = (center(&target), center(&other));

    finger(&root, InputKind::PointerDown, 11, first, 1000);
    finger(&root, InputKind::PointerDown, 22, second, 1250);
    let moved = (first.0 + 1.0, first.1);
    finger(&root, InputKind::PointerMove, 11, moved, 1260);
    pump_to(&root, 1800);
    assert_eq!(first_holds.borrow().len(), 1);
    assert!(first_holds.borrow()[0].ptr_eq(&target));
    let moved = (second.0 + 1.0, second.1);
    finger(&root, InputKind::PointerMove, 22, moved, 1810);
    assert_eq!(second_holds.borrow().len(), 0, "the first is pending");
    pump_to(&root, 2050);
    assert_eq!(second_holds.borrow().len(), 1);
    assert!(second_holds.borrow()[0].ptr_eq(&other));

    // The request of the first hold was due at 2300 ms.
    pump_to(&root, 2300);
    pump_to(&root, 2750);
    assert_eq!(opened.get(), 0, "the second hold drops the request");
    finger(&root, InputKind::PointerUp, 22, second, 2760);
    finger(&root, InputKind::PointerUp, 11, first, 2770);
}

#[test]
fn when_right_click_on_transformed_target_position_is_in_local_coordinates() {
    let transform = CompositeTransform::create();
    CompositeTransform::set_scale_x(&transform, 2.0).expect("ScaleX");
    CompositeTransform::set_scale_y(&transform, 2.0).expect("ScaleY");
    CompositeTransform::set_translate_x(&transform, 30.0).expect("TranslateX");
    CompositeTransform::set_translate_y(&transform, 20.0).expect("TranslateY");
    let target = border(100.0, 100.0);
    let transform = Value::Object(transform);
    set(&target, PROP_UIELEMENT_RENDERTRANSFORM, transform);
    support::set_enum(&target, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&target, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    let position = received_position(&target);
    let container = panel(Grid::create(), &[&target]);
    sized(&container, 400.0, 400.0);
    let root = load(&container);

    assert_eq!(center(&target), (130.0, 120.0), "the scaled bounds");
    right_click(&root, &target);
    assert_eq!(position.get(), Some(Point { x: 50.0, y: 50.0 }));
}

// ---- Given_ContextRequested.Injection.Bubbling.cs ----

#[test]
fn when_right_click_child_border_in_border_only_child_opens() {
    let child = border(80.0, 40.0);
    let parent = border_around(&child, 200.0, 100.0);
    let (parent_flyout, parent_count) = give_flyout(&parent, "Parent");
    let (child_flyout, child_count) = give_flyout(&child, "Child");
    let root = load(&parent);
    right_click(&root, &child);
    assert_eq!(child_count.get(), 1, "opens exactly once");
    assert_eq!(parent_count.get(), 0, "not when the child has one");
    FlyoutBase::hide(&child_flyout);
    FlyoutBase::hide(&parent_flyout);
}

#[test]
fn when_right_click_child_through_intermediate_panel_only_child_opens() {
    let child = border(80.0, 40.0);
    let intermediate = panel(StackPanel::create(), &[&child]);
    let parent = border_around(&intermediate, 200.0, 100.0);
    let (parent_flyout, parent_count) = give_flyout(&parent, "Parent");
    let (child_flyout, child_count) = give_flyout(&child, "Child");
    let root = load(&parent);
    right_click(&root, &child);
    assert_eq!(child_count.get(), 1, "opens exactly once");
    assert_eq!(parent_count.get(), 0, "not across the panel");
    FlyoutBase::hide(&child_flyout);
    FlyoutBase::hide(&parent_flyout);
}

#[test]
fn when_right_click_list_view_item_with_flyout_list_view_flyout_not_shown() {
    fn items_panel(_: &mut TemplateContext) -> Element {
        StackPanel::create()
    }
    let item = templated(ListViewItem::create(), 180.0, 40.0);
    let (item_flyout, item_count) = give_flyout(&item, "Item");
    let list = ListView::create();
    let items_panel = ItemsPanelTemplate::create(TemplateFactory::new(items_panel));
    ItemsControl::set_items_panel(&list, Some(&items_panel)).expect("ItemsPanel");
    sized(&list, 200.0, 200.0);
    let (list_flyout, list_count) = give_flyout(&list, "List");
    ItemCollection::append(&ItemsControl::items(&list), Value::Object(item.clone()));
    let root = load(&list);
    right_click(&root, &item);
    assert_eq!(item_count.get(), 1, "opens exactly once");
    assert_eq!(list_count.get(), 0, "not when the item has one");
    FlyoutBase::hide(&item_flyout);
    FlyoutBase::hide(&list_flyout);
}

#[test]
fn when_right_click_child_in_scroll_viewer_only_child_opens() {
    let child = border(120.0, 40.0);
    let (child_flyout, child_count) = give_flyout(&child, "Child");
    let parent = panel(Grid::create(), &[&scroller(&child, 150.0, 60.0)]);
    let brush = Value::Object(SolidColorBrush::create());
    set(&parent, PROP_PANEL_BACKGROUND, brush);
    sized(&parent, 200.0, 120.0);
    let (parent_flyout, parent_count) = give_flyout(&parent, "Parent");
    let root = load(&parent);
    right_click(&root, &child);
    assert_eq!(child_count.get(), 1, "opens exactly once");
    assert_eq!(parent_count.get(), 0, "not from inside a ScrollViewer");
    FlyoutBase::hide(&child_flyout);
    FlyoutBase::hide(&parent_flyout);
}

#[test]
fn when_touch_hold_child_in_parent_only_child_opens() {
    let child = border(80.0, 40.0);
    let parent = border_around(&child, 200.0, 100.0);
    let (parent_flyout, parent_count) = give_flyout(&parent, "Parent");
    let (child_flyout, child_count) = give_flyout(&child, "Child");
    let root = load(&parent);
    let at = center(&child);
    finger(&root, InputKind::PointerDown, 1, at, 1000);
    pump_to(&root, 1800);
    finger(&root, InputKind::PointerUp, 1, at, 2200);
    pump_to(&root, 2350);
    assert_eq!(child_count.get(), 1, "opens exactly once");
    assert_eq!(parent_count.get(), 0, "not when the child has one");
    FlyoutBase::hide(&child_flyout);
    FlyoutBase::hide(&parent_flyout);
}

// ---- The pressure of the finger ----

/// Uno starts a hold without a look at the pressure (GestureRecognizer.Gesture.cs:225-228). A browser
/// reports 0.5 for a finger, and many digitizers report nothing.
#[test]
fn a_touch_hold_opens_the_flyout_at_any_pressure() {
    for pressure in [0.0, 0.5] {
        let target = border(100.0, 100.0);
        let (flyout, opened) = give_flyout(&target, "Item");
        let root = load(&target);
        let at = center(&target);
        let send = |kind, time| finger_with_pressure(&root, kind, 1, at, time, pressure);

        send(InputKind::PointerDown, 1000);
        send(InputKind::PointerMove, 1400);
        pump_to(&root, 1799);
        assert_eq!(opened.get(), 0, "pressure {pressure}: before the hold");
        pump_to(&root, 1800);
        send(InputKind::PointerMove, 1900);
        send(InputKind::PointerUp, 2200);
        pump_to(&root, 3000);
        assert_eq!(opened.get(), 1, "pressure {pressure}: opens once");
        assert!(FlyoutBase::is_open(&flyout), "pressure {pressure}: stays open after the finger lifts");
        FlyoutBase::hide(&flyout);
    }
}

#[test]
fn a_finger_that_moves_or_lifts_early_opens_no_flyout_at_any_pressure() {
    for pressure in [0.0, 0.5, 1.0] {
        for moves in [false, true] {
            let target = border(100.0, 100.0);
            let (_, opened) = give_flyout(&target, "Item");
            let holds = hold_sources(&target);
            let root = load(&target);
            let (x, y) = center(&target);
            let send = |kind, at, time| finger_with_pressure(&root, kind, 1, at, time, pressure);

            send(InputKind::PointerDown, (x, y), 1000);
            if moves {
                // The tap range ends at 10 pixels.
                send(InputKind::PointerMove, (x + 11.0, y), 1100);
                pump_to(&root, 1800);
                send(InputKind::PointerUp, (x + 11.0, y), 2200);
            } else {
                send(InputKind::PointerUp, (x, y), 1700);
            }
            pump_to(&root, 3000);
            assert_eq!(holds.borrow().len(), 0, "pressure {pressure}, moves: {moves}");
            assert_eq!(opened.get(), 0, "pressure {pressure}, moves: {moves}");
        }
    }
}
