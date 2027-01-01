//! `ContextRequested`, `ContextCanceled` and `UIElement.ContextFlyout`: code-built trees driven
//! through `window_input` with pump time through `TestRoot::pump_at`.
//!
//! Written from WinUI `ContextMenuProcessor.cpp`, `KeyboardInputProcessor.cpp:159-187`,
//! `InputServices.cpp:2395-2490`, `PointerInputProcessor.cpp:466-512` and
//! `uielement.cpp:12516-12605`.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer};
use uno_element::keyboard::{VIRTUAL_KEY_MODIFIER_MENU, VIRTUAL_KEY_MODIFIER_SHIFT};
use uno_element::scrolling::ScrollViewer;
use uno_element::selectors::list_view::ListView;
use uno_element::text_editing::{PasswordBox, TextBox, TextCommandBarFlyout};
use uno_element::{
    Border, Button, ContentControl, ContextRequestedEventArgs, Control, ControlTemplate,
    EventIndex, Flyout, FlyoutBase, FocusState, ItemCollection, ItemsControl, ItemsPanelTemplate,
    PointerRoutedEventArgs, Popup, RoutedEventArgs, ScaleTransform, ScrollContentPresenter,
    StackPanel, TemplateContext, TemplateFactory, TextBlock, UIElement, is_live, prepare_frame,
    window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_BARREL, UNO_INPUT_FLAG_IN_CONTACT,
    UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_KEY_MENU, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_UIELEMENT_ACCESSKEYINVOKED, EVENT_UIELEMENT_CONTEXTCANCELED,
    EVENT_UIELEMENT_CONTEXTREQUESTED, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_POINTERPRESSED,
    EVENT_UIELEMENT_POINTERRELEASED, EVENT_UIELEMENT_PREVIEWKEYDOWN, EVENT_UIELEMENT_RIGHTTAPPED,
    EVENT_UIELEMENT_TAPPED, PROP_BORDER_BACKGROUND, PROP_CONTROL_ISENABLED, PROP_CONTROL_TEMPLATE,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_VERTICALSCROLLMODE, PROP_STACKPANEL_ORIENTATION,
    PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED, PROP_UIELEMENT_ACCESSKEY, PROP_UIELEMENT_CANDRAG,
    PROP_UIELEMENT_CONTEXTFLYOUT, PROP_UIELEMENT_ISHITTESTVISIBLE, PROP_UIELEMENT_RENDERTRANSFORM,
    TYPE_LISTVIEWITEM,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::{Setter, SetterBaseCollection, Style};
use uno_types::{Point, SizeF, Thickness};

const MS: u64 = 1_000_000;
const VK_GAMEPAD_MENU: u32 = 207;
const VK_APPLICATION: u32 = 0x5D;
const VK_F10: u32 = 0x79;

type Element = Strong<DependencyObject>;
type Action = Rc<dyn Fn(&DependencyObject, &mut RoutedEventArgs)>;

/// One recorded event: its name, the element it was heard on, its original source and, for a
/// context request, the position in the window and in the element that heard it.
#[derive(Clone, Debug, PartialEq)]
struct Heard {
    name: &'static str,
    on: usize,
    source: usize,
    window: Option<Point>,
    local: Option<Point>,
}

thread_local! {
    static LOG: RefCell<Vec<Heard>> = const { RefCell::new(Vec::new()) };
    static ACTIONS: RefCell<Vec<Action>> = const { RefCell::new(Vec::new()) };
}

const NAMES: [(&str, u32); 8] = [
    ("canceled", EVENT_UIELEMENT_CONTEXTCANCELED),
    ("context", EVENT_UIELEMENT_CONTEXTREQUESTED),
    ("right_tapped", EVENT_UIELEMENT_RIGHTTAPPED),
    ("released", EVENT_UIELEMENT_POINTERRELEASED),
    ("tapped", EVENT_UIELEMENT_TAPPED),
    ("preview_key", EVENT_UIELEMENT_PREVIEWKEYDOWN),
    ("key", EVENT_UIELEMENT_KEYDOWN),
    ("access_key", EVENT_UIELEMENT_ACCESSKEYINVOKED),
];

fn addr(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

extern "C" fn record(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let request = args.payload::<ContextRequestedEventArgs>().copied();
    let element = uno_base::Weak::from_ref(sender).upgrade();
    let heard = Heard {
        name: NAMES[ctx as usize].0,
        on: addr(sender),
        source: args.original_source().map(|s| addr(s)).unwrap_or(0),
        window: request.and_then(|request| request.try_get_position(None)),
        local: request.and_then(|request| request.try_get_position(element.as_ref())),
    };
    LOG.with(|log| log.borrow_mut().push(heard));
}

/// Records `name` on `element`, also when a handler before it handled the event.
fn watch(element: &Element, name: &str) {
    let index = NAMES
        .iter()
        .position(|(known, _)| *known == name)
        .expect("a known event");
    let event = EventIndex(NAMES[index].1);
    UIElement::add_handler(element, event, record, index as *mut c_void, None, true);
}

extern "C" fn run_action(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let action = ACTIONS.with(|actions| actions.borrow()[ctx as usize].clone());
    action(sender, args);
}

/// Runs `action` as an ordinary handler of `event` on `element`.
fn on(
    element: &Element,
    event: u32,
    action: impl Fn(&DependencyObject, &mut RoutedEventArgs) + 'static,
) {
    let index = ACTIONS.with(|actions| {
        let mut actions = actions.borrow_mut();
        actions.push(Rc::new(action));
        actions.len() - 1
    });
    let event = EventIndex(event);
    UIElement::add_handler(
        element,
        event,
        run_action,
        index as *mut c_void,
        None,
        false,
    );
}

fn take_log() -> Vec<Heard> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn names(log: &[Heard]) -> Vec<&'static str> {
    log.iter().map(|heard| heard.name).collect()
}

/// The recorded context requests.
fn requests() -> Vec<Heard> {
    take_log()
        .into_iter()
        .filter(|heard| heard.name == "context")
        .collect()
}

// ---- trees ----

fn set(element: &DependencyObject, property: u32, value: Value) {
    element
        .set_value(PropertyIndex(property), value)
        .expect("property");
}

fn border(width: f64, height: f64) -> Element {
    let border = Border::create();
    set(
        &border,
        PROP_BORDER_BACKGROUND,
        Value::Object(SolidColorBrush::create()),
    );
    sized(&border, width, height);
    border
}

/// Gives `control` the template `<Border Background="..."/>`, so that it can be hit.
fn templated(control: Element) -> Element {
    fn recipe(_: &mut TemplateContext) -> Element {
        let root = Border::create();
        let brush = Value::Object(SolidColorBrush::create());
        set(&root, PROP_BORDER_BACKGROUND, brush);
        root
    }
    let recipe = TemplateFactory::new(recipe);
    let template = ControlTemplate::create_for_target(control.type_index(), recipe);
    Control::set_template(&control, Some(&template)).expect("Template");
    control
}

fn sized(element: &DependencyObject, width: f64, height: f64) {
    support::set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
}

/// Puts `element` at `(x, y)` in its parent.
fn place(element: &DependencyObject, x: f64, y: f64) {
    support::set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    let margin = Thickness {
        left: x,
        top: y,
        right: 0.0,
        bottom: 0.0,
    };
    support::set_thickness(element, PROP_FRAMEWORKELEMENT_MARGIN, margin);
}

fn root_of(content: &Element) -> support::TestRoot {
    let _ = take_log();
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 400.0,
        },
        1.0,
    );
    root.set_content(content);
    root.layout().expect("layout");
    root
}

/// A 400x400 Border with a 100x100 Border at (20, 20).
fn parent_and_child() -> (support::TestRoot, Element, Element) {
    let parent = border(400.0, 400.0);
    let child = border(100.0, 100.0);
    place(&child, 20.0, 20.0);
    Border::set_child(&parent, Some(&child)).expect("child");
    (root_of(&parent), parent, child)
}

/// A StackPanel with two focusable 100x40 controls.
fn two_controls() -> (support::TestRoot, Element, Element, Element) {
    let panel = StackPanel::create();
    let first = ContentControl::create();
    let second = ContentControl::create();
    for control in [&first, &second] {
        sized(control, 100.0, 40.0);
        support::append_child(&panel, control);
    }
    let root = root_of(&panel);
    (root, panel, first, second)
}

// ---- input ----

fn send(root: &support::TestRoot, event: &InputEvent<'_>) -> bool {
    window_input(&root.content_root(), event)
        .expect("valid input event")
        .handled
}

fn mouse(kind: InputKind, x: f64, y: f64, button: u32, at: u64) -> InputEvent<'static> {
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    if kind == InputKind::PointerDown {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | button;
    }
    support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, at).with_flags(flags)
}

fn right_click_at(root: &support::TestRoot, x: f64, y: f64, at: u64) {
    let button = UNO_INPUT_FLAG_RIGHT_BUTTON;
    send(root, &mouse(InputKind::PointerDown, x, y, button, at));
    send(
        root,
        &mouse(InputKind::PointerUp, x, y, button, at + 50 * MS),
    );
}

fn right_click(root: &support::TestRoot, x: f64, y: f64) {
    right_click_at(root, x, y, 1000 * MS);
}

/// A left click long after the input before it, so that it is not a double click.
fn click(root: &support::TestRoot, x: f64, y: f64) {
    click_at(root, x, y, 9000 * MS);
}

fn click_at(root: &support::TestRoot, x: f64, y: f64, at: u64) {
    let button = UNO_INPUT_FLAG_LEFT_BUTTON;
    send(root, &mouse(InputKind::PointerDown, x, y, button, at));
    send(
        root,
        &mouse(InputKind::PointerUp, x, y, button, at + 50 * MS),
    );
}

fn key_with(root: &support::TestRoot, key: u32, modifiers: u32, flags: u32) -> bool {
    let event = InputEvent::new(InputKind::KeyDown, MS)
        .with_key(key, 0x1E, 1)
        .with_modifiers(modifiers)
        .with_flags(flags);
    send(root, &event)
}

const KEYS: [(u32, u32); 3] = [
    (VK_F10, VIRTUAL_KEY_MODIFIER_SHIFT),
    (VK_APPLICATION, 0),
    (VK_GAMEPAD_MENU, 0),
];

fn focus(element: &Element) {
    assert!(UIElement::focus(element, FocusState::Programmatic), "focus");
}

// ---- the mouse and the pen raise ContextRequested ----

/// `InputServices.cpp:2395-2490`: PointerReleased, RightTapped, then ContextRequested.
#[test]
fn right_click_raises_after_released_and_right_tapped() {
    let (root, parent, child) = parent_and_child();
    for name in ["released", "right_tapped", "context"] {
        watch(&parent, name);
    }
    right_click(&root, 30.0, 45.0);

    let log = take_log();
    assert_eq!(names(&log), ["released", "right_tapped", "context"]);
    assert_eq!(log[2].on, addr(&parent));
    assert_eq!(
        log[2].source,
        addr(&child),
        "the clicked Border is the original source"
    );
    assert_eq!(log[2].window, Some(Point { x: 30.0, y: 45.0 }));
}

#[test]
fn position_is_relative_to_a_transformed_element() {
    let (root, _parent, child) = parent_and_child();
    let scale = ScaleTransform::create();
    ScaleTransform::set_scale_x(&scale, 2.0).expect("ScaleX");
    ScaleTransform::set_scale_y(&scale, 2.0).expect("ScaleY");
    set(&child, PROP_UIELEMENT_RENDERTRANSFORM, Value::Object(scale));
    root.layout().expect("layout");
    watch(&child, "context");
    right_click(&root, 60.0, 80.0);

    let log = take_log();
    assert_eq!(names(&log), ["context"]);
    assert_eq!(log[0].window, Some(Point { x: 60.0, y: 80.0 }));
    assert_eq!(
        log[0].local,
        Some(Point { x: 20.0, y: 30.0 }),
        "(60 - 20) / 2, (80 - 20) / 2"
    );
}

/// `InputServices.cpp:2472-2490`: the request does not look at what happened to RightTapped.
#[test]
fn right_click_raises_when_right_tapped_is_handled() {
    let (root, _parent, child) = parent_and_child();
    on(&child, EVENT_UIELEMENT_RIGHTTAPPED, |_, args| {
        args.set_handled(true)
    });
    watch(&child, "context");
    right_click(&root, 60.0, 60.0);
    assert_eq!(names(&take_log()), ["context"]);
}

#[test]
fn pen_barrel_button_raises() {
    let (root, _parent, child) = parent_and_child();
    watch(&child, "context");
    let pen = |kind, flags, at| {
        support::pointer_event(kind, 7, PointerDeviceKind::Pen, 60.0, 60.0, at)
            .with_flags(flags | UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY)
    };
    let down = UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_BARREL;
    send(&root, &pen(InputKind::PointerDown, down, 1000 * MS));
    send(&root, &pen(InputKind::PointerUp, 0, 1050 * MS));

    let log = take_log();
    assert_eq!(names(&log), ["context"]);
    assert_eq!(log[0].window, Some(Point { x: 60.0, y: 60.0 }));
}

#[test]
fn left_click_raises_nothing() {
    let (root, parent, _child) = parent_and_child();
    watch(&parent, "context");
    click(&root, 60.0, 60.0);
    assert!(take_log().is_empty());
}

#[test]
fn a_handler_that_removes_the_element_leaves_the_mouse_usable() {
    let (root, parent, child) = parent_and_child();
    let owner = parent.downgrade();
    on(&child, EVENT_UIELEMENT_CONTEXTREQUESTED, move |_, _| {
        let parent = owner.upgrade().expect("parent");
        Border::set_child(&parent, None).expect("remove the child");
    });
    watch(&child, "context");
    watch(&parent, "tapped");
    right_click(&root, 60.0, 60.0);
    assert_eq!(names(&take_log()), ["context"]);
    assert!(!is_live(&child));

    click(&root, 60.0, 60.0);
    assert_eq!(names(&take_log()), ["tapped"], "the next click works");
}

// ---- the keyboard raises ContextRequested ----

/// `KeyboardInputProcessor.cpp:159-187`: KeyDown first, then the request without a position.
#[test]
fn context_menu_keys_raise_on_the_focused_element_after_key_down() {
    for (key, modifiers) in KEYS {
        let (root, panel, first, _second) = two_controls();
        focus(&first);
        watch(&panel, "key");
        watch(&panel, "context");
        let handled = key_with(&root, key, modifiers, 0);

        let log = take_log();
        assert_eq!(names(&log), ["key", "context"], "key {key}");
        assert_eq!(log[1].source, addr(&first), "key {key}");
        assert_eq!(
            (log[1].window, log[1].local),
            (None, None),
            "key {key} has no position"
        );
        assert!(
            !handled,
            "the request does not change what happens to the key"
        );
    }
}

#[test]
fn context_menu_keys_raise_when_key_down_is_handled() {
    for (key, modifiers) in KEYS {
        let (root, _panel, first, _second) = two_controls();
        focus(&first);
        on(&first, EVENT_UIELEMENT_KEYDOWN, |_, args| {
            args.set_handled(true)
        });
        watch(&first, "context");
        assert!(key_with(&root, key, modifiers, 0));
        assert_eq!(names(&take_log()), ["context"], "key {key}");
    }
}

/// `KeyboardInputProcessor.cpp:159-187, 505-527`: the source is taken once, before
/// PreviewKeyDown; KeyDown starts from the new focus.
#[test]
fn context_menu_key_raises_on_the_element_that_had_the_focus_before_the_preview() {
    let (root, panel, first, second) = two_controls();
    focus(&first);
    let next = second.clone();
    on(&first, EVENT_UIELEMENT_PREVIEWKEYDOWN, move |_, _| {
        focus(&next)
    });
    watch(&second, "key");
    watch(&panel, "context");
    key_with(&root, VK_APPLICATION, 0, 0);

    let log = take_log();
    assert_eq!(names(&log), ["key", "context"]);
    assert_eq!(log[1].source, addr(&first));
}

#[test]
fn plain_f10_raises_nothing() {
    let (root, panel, first, _second) = two_controls();
    focus(&first);
    watch(&panel, "key");
    watch(&panel, "context");
    key_with(&root, VK_F10, 0, 0);
    assert_eq!(names(&take_log()), ["key"]);
}

/// `KeyboardInputProcessor.cpp:146`: a key that an access key consumed is not routed. The menu
/// key is 0x5D, the character `]`.
#[test]
fn an_access_key_that_consumes_the_key_raises_nothing() {
    let (root, panel, first, second) = two_controls();
    focus(&first);
    watch(&panel, "context");
    watch(&second, "access_key");
    set(&second, PROP_UIELEMENT_ACCESSKEY, Value::Str("]".into()));
    assert!(key_with(
        &root,
        VK_APPLICATION,
        VIRTUAL_KEY_MODIFIER_MENU,
        UNO_INPUT_FLAG_KEY_MENU
    ));
    assert_eq!(names(&take_log()), ["access_key"]);

    set(&second, PROP_UIELEMENT_ACCESSKEY, Value::Str("".into()));
    key_with(
        &root,
        VK_APPLICATION,
        VIRTUAL_KEY_MODIFIER_MENU,
        UNO_INPUT_FLAG_KEY_MENU,
    );
    assert_eq!(
        names(&take_log()),
        ["context"],
        "without the access key the menu key works"
    );
}

/// `eventmgr.cpp:1363`: an element that cannot be hit is skipped, and the route goes on.
#[test]
fn an_element_that_cannot_be_hit_does_not_hear_the_request() {
    let (root, panel, first, _second) = two_controls();
    focus(&first);
    set(&first, PROP_UIELEMENT_ISHITTESTVISIBLE, Value::Bool(false));
    watch(&first, "context");
    watch(&panel, "context");
    key_with(&root, VK_APPLICATION, 0, 0);
    let heard: Vec<usize> = requests().iter().map(|request| request.on).collect();
    assert_eq!(heard, [addr(&panel)]);
}

#[test]
fn a_handler_that_removes_the_focused_element_leaves_the_keyboard_usable() {
    let (root, panel, first, second) = two_controls();
    focus(&first);
    let owner = panel.downgrade();
    on(&first, EVENT_UIELEMENT_CONTEXTREQUESTED, move |_, _| {
        let children = uno_element::Panel::children(&owner.upgrade().expect("panel")).unwrap();
        uno_element::UIElementCollection::remove_at(&children, 0).expect("remove");
    });
    key_with(&root, VK_APPLICATION, 0, 0);
    assert!(!is_live(&first));
    let _ = take_log();

    focus(&second);
    watch(&second, "context");
    key_with(&root, VK_APPLICATION, 0, 0);
    assert_eq!(names(&take_log()), ["context"]);
}

// ---- the request opens the ContextFlyout ----

thread_local! {
    static OPENED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn on_opened(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    OPENED.with(|opened| opened.borrow_mut().push(addr(sender)));
}

/// The flyouts that opened since the last call, in order.
fn take_opened() -> Vec<usize> {
    support::drain_posted_work();
    OPENED.with(|opened| std::mem::take(&mut *opened.borrow_mut()))
}

fn count_opened(flyout: &Element) {
    let _ = take_opened();
    FlyoutBase::add_opened_handler(flyout, on_opened, std::ptr::null_mut(), None);
}

/// Gives `element` a flyout with a 60x60 content.
fn give_flyout(element: &DependencyObject) -> Element {
    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(border(60.0, 60.0))).expect("content");
    count_opened(&flyout);
    set(
        element,
        PROP_UIELEMENT_CONTEXTFLYOUT,
        Value::Object(flyout.clone()),
    );
    flyout
}

fn assert_target(flyout: &Element, element: &Element) {
    assert!(FlyoutBase::is_open(flyout));
    let target = FlyoutBase::target(flyout).expect("the flyout has a target");
    assert!(
        target.ptr_eq(element),
        "the flyout is shown on the element that has it"
    );
}

/// `uielement.cpp:12527-12605`, and `eventmgr.cpp:1356` for the ancestor.
#[test]
fn right_click_opens_the_flyout_of_the_element_or_its_nearest_ancestor() {
    let (root, parent, child) = parent_and_child();
    let outer = give_flyout(&parent);
    right_click(&root, 60.0, 60.0);
    assert_eq!(take_opened(), [addr(&outer)], "the child has none");
    assert_target(&outer, &parent);
    FlyoutBase::hide(&outer);

    let inner = give_flyout(&child);
    right_click_at(&root, 60.0, 60.0, 3000 * MS);
    assert_eq!(take_opened(), [addr(&inner)], "only the nearest opens");
    assert_target(&inner, &child);
}

#[test]
fn context_menu_keys_open_the_flyout_of_the_element_or_its_nearest_ancestor() {
    for (key, modifiers) in KEYS {
        let (root, panel, first, _second) = two_controls();
        let outer = give_flyout(&panel);
        focus(&first);
        key_with(&root, key, modifiers, 0);
        assert_eq!(take_opened(), [addr(&outer)], "key {key}");
        assert_target(&outer, &panel);
        FlyoutBase::hide(&outer);

        focus(&first);
        let inner = give_flyout(&first);
        key_with(&root, key, modifiers, 0);
        assert_eq!(take_opened(), [addr(&inner)], "key {key}");
        assert_target(&inner, &first);
    }
}

/// `uielement.cpp:12572`: a request with a position opens the flyout there.
#[test]
fn right_click_opens_the_flyout_at_the_pointer() {
    let open_at = |x: f64, y: f64| {
        let (root, parent, _child) = parent_and_child();
        let flyout = give_flyout(&parent);
        right_click(&root, x, y);
        root.layout().expect("layout");
        let Value::Object(content) = Flyout::content(&flyout) else {
            panic!("content");
        };
        let matrix = UIElement::transform_to_visual(&content, None);
        (matrix.offset_x, matrix.offset_y)
    };
    let (x, y) = open_at(200.0, 250.0);
    assert_eq!(
        open_at(230.0, 290.0),
        (x + 30.0, y + 40.0),
        "the flyout follows the pointer"
    );
}

#[test]
fn handled_by_a_child_stops_the_flyout_of_the_ancestor() {
    let (root, parent, child) = parent_and_child();
    let flyout = give_flyout(&parent);
    on(&child, EVENT_UIELEMENT_CONTEXTREQUESTED, |_, args| {
        args.set_handled(true)
    });
    right_click(&root, 60.0, 60.0);
    assert!(take_opened().is_empty());
    assert!(!FlyoutBase::is_open(&flyout));
}

/// The class handler of an element runs before its instance handlers (Uno
/// `UIElement.RoutedEvents.cs:635`), so its own `Handled` is too late.
#[test]
fn handled_by_the_element_does_not_stop_its_own_flyout() {
    let (root, parent, child) = parent_and_child();
    let (outer, inner) = (give_flyout(&parent), give_flyout(&child));
    on(&child, EVENT_UIELEMENT_CONTEXTREQUESTED, |_, args| {
        args.set_handled(true)
    });
    right_click(&root, 60.0, 60.0);
    assert_eq!(take_opened(), [addr(&inner)]);
    assert!(!FlyoutBase::is_open(&outer));
}

#[test]
fn a_target_disabled_or_removed_by_right_tapped_opens_nothing() {
    for remove in [false, true] {
        let parent = border(400.0, 400.0);
        let control = templated(Button::create());
        sized(&control, 100.0, 100.0);
        Border::set_child(&parent, Some(&control)).expect("child");
        let root = root_of(&parent);
        let flyout = give_flyout(&control);
        let owner = parent.downgrade();
        on(&control, EVENT_UIELEMENT_RIGHTTAPPED, move |sender, _| {
            if remove {
                Border::set_child(&owner.upgrade().expect("parent"), None).expect("remove");
            } else {
                set(sender, PROP_CONTROL_ISENABLED, Value::Bool(false));
            }
        });
        watch(&control, "right_tapped");
        right_click(&root, 200.0, 200.0);
        assert_eq!(names(&take_log()), ["right_tapped"]);
        assert!(take_opened().is_empty(), "remove: {remove}");
        assert!(!FlyoutBase::is_open(&flyout));

        watch(&parent, "tapped");
        click(&root, 200.0, 200.0);
        assert_eq!(names(&take_log()), ["tapped"], "the next click works");
    }
}

#[test]
fn a_handler_that_clears_the_flyout_leaves_the_input_usable() {
    let (root, parent, child) = parent_and_child();
    let flyout = give_flyout(&parent);
    let owner = parent.downgrade();
    on(&child, EVENT_UIELEMENT_CONTEXTREQUESTED, move |_, _| {
        set(
            &owner.upgrade().expect("parent"),
            PROP_UIELEMENT_CONTEXTFLYOUT,
            Value::Null,
        );
    });
    right_click(&root, 60.0, 60.0);
    assert!(take_opened().is_empty());
    assert!(!FlyoutBase::is_open(&flyout));

    watch(&child, "tapped");
    click(&root, 60.0, 60.0);
    assert_eq!(names(&take_log()), ["tapped"], "the next click works");
}

#[test]
fn a_handler_that_removes_the_target_of_its_flyout_leaves_the_input_usable() {
    let (root, parent, child) = parent_and_child();
    let flyout = give_flyout(&child);
    let owner = parent.downgrade();
    on(&child, EVENT_UIELEMENT_CONTEXTREQUESTED, move |_, _| {
        Border::set_child(&owner.upgrade().expect("parent"), None).expect("remove");
    });
    right_click(&root, 60.0, 60.0);
    root.layout().expect("layout");

    // A click that dismisses the flyout does not reach the page.
    watch(&parent, "tapped");
    click(&root, 300.0, 300.0);
    click_at(&root, 300.0, 300.0, 12_000 * MS);
    assert!(!FlyoutBase::is_open(&flyout));
    assert_eq!(
        names(&take_log()).last(),
        Some(&"tapped"),
        "the page is usable"
    );
}

// ---- text controls ----

const VK_A: u32 = 65;
const VK_C: u32 = 67;
const VK_V: u32 = 86;
const VK_X: u32 = 88;

fn context_flyout(element: &DependencyObject) -> Element {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)) {
        Value::Object(flyout) => flyout,
        other => panic!("expected a flyout, got {other:?}"),
    }
}

/// A TextBox, a PasswordBox or a selectable TextBlock with `secret` in it, fully selected.
fn text_control(kind: &str) -> (support::TestRoot, Element) {
    support::install_committed_fonts();
    let element = match kind {
        "TextBox" => templated(TextBox::create()),
        "PasswordBox" => templated(PasswordBox::create()),
        _ => TextBlock::create(),
    };
    match kind {
        "TextBox" => TextBox::set_text(&element, "secret").expect("Text"),
        "PasswordBox" => PasswordBox::set_password(&element, "secret").expect("Password"),
        _ => {
            TextBlock::set_text(&element, Value::Str("secret".into())).expect("Text");
            let selectable = Value::Bool(true);
            set(&element, PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED, selectable);
        }
    }
    sized(&element, 200.0, 40.0);
    place(&element, 0.0, 0.0);
    let panel = StackPanel::create();
    support::append_child(&panel, &element);
    let root = root_of(&panel);
    (root, element)
}

/// The commands of an open text menu: select all, cut, copy, paste.
fn commands(flyout: &DependencyObject) -> [bool; 4] {
    [VK_A, VK_X, VK_C, VK_V].map(|key| TextCommandBarFlyout::has_command(flyout, key))
}

fn open_with(root: &support::TestRoot, element: &Element, trigger: &str) {
    match trigger {
        "right click" => right_click(root, 100.0, 20.0),
        "hold" => {
            hold(root, 100.0, 20.0);
            pump_to(root, 2300);
            touch(root, InputKind::PointerUp, 1, (100.0, 20.0), 2400);
        }
        _ => {
            focus(element);
            key_with(root, VK_F10, VIRTUAL_KEY_MODIFIER_SHIFT, 0);
        }
    }
}

/// The menu a text control opened before the request existed: `ShowAt(element)`.
fn text_menus_open_once(trigger: &str) {
    for kind in ["TextBox", "PasswordBox", "TextBlock"] {
        let reference = {
            let (_root, element) = text_control(kind);
            focus(&element);
            let flyout = context_flyout(&element);
            FlyoutBase::show_at(&flyout, &element).expect("ShowAt");
            commands(&flyout)
        };
        let (root, element) = text_control(kind);
        let flyout = context_flyout(&element);
        count_opened(&flyout);
        open_with(&root, &element, trigger);
        assert_eq!(
            take_opened(),
            [addr(&flyout)],
            "{kind}, {trigger}: opens once"
        );
        assert_target(&flyout, &element);
        assert_eq!(
            commands(&flyout),
            reference,
            "{kind}, {trigger}: same commands"
        );
        if kind == "PasswordBox" {
            let [_, cut, copy, _] = commands(&flyout);
            assert!(!cut && !copy, "{trigger}: a password cannot be copied");
        }
    }
}

#[test]
fn right_click_opens_the_menu_of_a_text_control_once() {
    text_menus_open_once("right click");
}

#[test]
fn shift_f10_opens_the_menu_of_a_text_control_once() {
    text_menus_open_once("Shift+F10");
}

/// The host took the finger away before the hold started (`WM_POINTERCAPTURECHANGED`).
#[test]
fn a_finger_that_the_host_takes_away_does_not_hold() {
    let (root, _, child) = parent_and_child();
    watch(&child, "context");
    let at = (60.0, 60.0);
    touch(&root, InputKind::PointerDown, 1, at, 1000);
    touch(&root, InputKind::PointerCaptureLost, 1, at, 1400);
    pump_to(&root, 2000);
    assert_eq!(requests().len(), 0);
}

/// A pen that is held without its button asks once, with the RightTapped of its release.
#[test]
fn a_pen_hold_asks_once() {
    let (root, _, child) = parent_and_child();
    let flyout = give_flyout(&child);
    watch(&child, "context");
    let pen = |kind, flags, at| {
        support::pointer_event(kind, 7, PointerDeviceKind::Pen, 60.0, 60.0, at * MS)
            .with_flags(flags | UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY)
            .with_pressure(1.0)
    };
    pump_to(&root, 1000);
    send(
        &root,
        &pen(InputKind::PointerDown, UNO_INPUT_FLAG_IN_CONTACT, 1000),
    );
    pump_to(&root, 1900);
    send(&root, &pen(InputKind::PointerUp, 0, 1900));
    assert_eq!(requests().len(), 1);
    assert_eq!(take_opened(), [addr(&flyout)]);
    assert_target(&flyout, &child);
}

#[test]
fn a_hold_opens_the_menu_of_a_text_control_once() {
    text_menus_open_once("hold");
}

/// `uielement.cpp:12564-12569`: a TextBlock without text selection does not show its default
/// menu, so the request goes on to the element around it.
#[test]
fn right_click_on_a_label_opens_the_flyout_around_it() {
    support::install_committed_fonts();
    let parent = border(400.0, 400.0);
    let label = TextBlock::create();
    TextBlock::set_text(&label, Value::Str("label".into())).expect("Text");
    Border::set_child(&parent, Some(&label)).expect("child");
    let root = root_of(&parent);
    let outer = give_flyout(&parent);
    watch(&label, "context");
    right_click(&root, 5.0, 5.0);
    assert_eq!(
        names(&take_log()),
        ["context"],
        "the label is what was clicked"
    );
    assert_eq!(take_opened(), [addr(&outer)]);
    assert_target(&outer, &parent);
    FlyoutBase::hide(&outer);

    let own = give_flyout(&label);
    right_click_at(&root, 5.0, 5.0, 3000 * MS);
    assert_eq!(take_opened(), [addr(&own)], "a flyout of the app is shown");
}

// ---- the automation peer ----

/// `FrameworkElementAutomationPeer.cpp:285-304`.
#[test]
fn show_context_menu_raises_right_tapped_and_the_request_and_opens_the_flyout() {
    let (_root, _parent, child) = parent_and_child();
    let flyout = give_flyout(&child);
    watch(&child, "right_tapped");
    watch(&child, "context");
    let peer = FrameworkElementAutomationPeer::create(&child);
    AutomationPeer::show_context_menu(&peer).expect("ShowContextMenu");

    let log = take_log();
    assert_eq!(names(&log), ["right_tapped", "context"]);
    assert_eq!(
        log[1].window, None,
        "a request of an automation client has no position"
    );
    assert_eq!(take_opened(), [addr(&flyout)]);
}

// ---- the touch hold ----

const HOLD: u64 = 800;

fn finger(kind: InputKind, id: u32, x: f64, y: f64, at: u64) -> InputEvent<'static> {
    // Only the first finger is the primary pointer.
    let primary = if id == 1 { UNO_INPUT_FLAG_PRIMARY } else { 0 };
    let mut flags = UNO_INPUT_FLAG_IN_RANGE | primary;
    let contact = matches!(kind, InputKind::PointerDown | InputKind::PointerMove);
    if contact {
        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    }
    support::pointer_event(kind, id, PointerDeviceKind::Touch, x, y, at * MS)
        .with_flags(flags)
        .with_pressure(if contact { 1.0 } else { 0.0 })
}

/// Sends a touch event of the finger `id`, `at` milliseconds after the start of the test.
fn touch(root: &support::TestRoot, kind: InputKind, id: u32, (x, y): (f64, f64), at: u64) {
    pump_to(root, at);
    send(root, &finger(kind, id, x, y, at));
    support::drain_posted_work();
}

/// Runs the timers and the work that are due at `at` milliseconds.
fn pump_to(root: &support::TestRoot, at: u64) {
    root.pump_at(at * MS);
    support::drain_posted_work();
}

/// Presses the first finger at 1000 ms and holds it: the hold starts at 1800 ms.
fn hold(root: &support::TestRoot, x: f64, y: f64) {
    touch(root, InputKind::PointerDown, 1, (x, y), 1000);
    pump_to(root, 1000 + HOLD);
}

/// Drags the finger `id` 60 px down in small steps.
fn drag(root: &support::TestRoot, id: u32, (x, y): (f64, f64), at: u64) {
    for step in 1..=6_u32 {
        let to = (x, y + f64::from(step) * 10.0);
        let at = at + u64::from(step);
        touch(root, InputKind::PointerMove, id, to, at);
    }
}

/// A ScrollViewer of the given size with a content that is taller.
fn scroller(content: &Element, width: f64, height: f64) -> Element {
    fn recipe(cx: &mut TemplateContext) -> Element {
        let root = Border::create();
        let presenter = ScrollContentPresenter::create();
        cx.register_name("ScrollContentPresenter", &presenter)
            .expect("name");
        Border::set_child(&root, Some(&presenter)).expect("child");
        root
    }
    let viewer = ScrollViewer::create();
    let recipe = TemplateFactory::new(recipe);
    let template = ControlTemplate::create_for_target(viewer.type_index(), recipe);
    Control::set_template(&viewer, Some(&template)).expect("Template");
    ContentControl::set_content(&viewer, Value::Object(content.clone())).expect("content");
    sized(&viewer, width, height);
    place(&viewer, 0.0, 0.0);
    viewer
}

/// A 400x400 page with a scroller that fills it, and the tall content of the scroller.
fn scrolling_page() -> (support::TestRoot, Element, Element) {
    let content = border(400.0, 2000.0);
    let viewer = scroller(&content, 400.0, 400.0);
    let page = border(400.0, 400.0);
    Border::set_child(&page, Some(&viewer)).expect("child");
    (root_of(&page), viewer, content)
}

/// `InputServices.cpp:2453-2459`, `ContextMenuProcessor.cpp:101-107`.
#[test]
fn a_hold_opens_the_flyout_at_once_at_the_touch_point() {
    let (root, _, child) = parent_and_child();
    let flyout = give_flyout(&child);
    watch(&child, "context");
    touch(&root, InputKind::PointerDown, 1, (60.0, 70.0), 1000);
    pump_to(&root, 1000 + HOLD - 1);
    assert!(requests().is_empty(), "the hold did not start yet");
    pump_to(&root, 1000 + HOLD);
    let heard = requests();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(heard[0].window, Some(Point { x: 60.0, y: 70.0 }));
    assert_eq!(heard[0].local, Some(Point { x: 40.0, y: 50.0 }));
    assert_eq!(heard[0].source, addr(&child));
    assert_eq!(take_opened(), [addr(&flyout)]);
    assert_target(&flyout, &child);

    touch(&root, InputKind::PointerUp, 1, (60.0, 70.0), 1900);
    pump_to(&root, 3000);
    assert!(requests().is_empty(), "RightTapped of a touch asks nothing");
    assert!(FlyoutBase::is_open(&flyout), "the release keeps the menu");
}

/// The release after a hold that opened a menu is not a click.
#[test]
fn a_hold_on_a_button_does_not_click_it() {
    let button = templated(Button::create());
    sized(&button, 100.0, 100.0);
    place(&button, 0.0, 0.0);
    let flyout = give_flyout(&button);
    let clicks = Rc::new(RefCell::new(0));
    let counted = clicks.clone();
    on(&button, EVENT_BUTTONBASE_CLICK, move |_, _| {
        *counted.borrow_mut() += 1;
    });
    let root = root_of(&button);
    touch(&root, InputKind::PointerDown, 1, (50.0, 50.0), 100);
    touch(&root, InputKind::PointerUp, 1, (50.0, 50.0), 150);
    assert_eq!(*clicks.borrow(), 1, "a tap clicks");

    hold(&root, 50.0, 50.0);
    assert_eq!(take_opened(), [addr(&flyout)]);
    touch(&root, InputKind::PointerUp, 1, (50.0, 50.0), 1900);
    assert_eq!(*clicks.borrow(), 1, "the release after the hold does not");
    assert!(FlyoutBase::is_open(&flyout));
}

/// `ContextMenuProcessor.cpp:84-100`.
#[test]
fn a_hold_in_a_scroller_asks_500_ms_later() {
    let (root, _, content) = scrolling_page();
    let flyout = give_flyout(&content);
    watch(&content, "context");
    hold(&root, 60.0, 70.0);
    pump_to(&root, 2299);
    assert!(requests().is_empty(), "the finger can still start a pan");
    pump_to(&root, 2300);
    let heard = requests();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(heard[0].window, Some(Point { x: 60.0, y: 70.0 }));
    assert_eq!(heard[0].source, addr(&content));
    assert_eq!(take_opened(), [addr(&flyout)]);
    pump_to(&root, 5000);
    assert!(requests().is_empty(), "once");
}

/// `ScrollViewer_Partial.cpp:16109-16137`, `ListViewBase_Partial.cpp:2829-2843`,
/// `UIElement_Partial.h:325`: what makes the hold wait.
#[test]
fn a_hold_waits_only_where_a_drag_or_a_pan_can_start() {
    let asked_at_once = |change: &dyn Fn(&Element, &Element)| {
        let (root, viewer, content) = scrolling_page();
        change(&viewer, &content);
        root.layout().expect("layout");
        watch(&content, "context");
        hold(&root, 60.0, 70.0);
        let at_once = requests().len();
        pump_to(&root, 2300);
        assert_eq!(at_once + requests().len(), 1);
        at_once == 1
    };
    let disable = |viewer: &Element, properties: [u32; 2]| {
        for property in properties {
            support::set_enum(viewer, property, 0);
        }
    };
    let vertical_mode = PROP_SCROLLVIEWER_VERTICALSCROLLMODE;
    let vertical_bar = PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY;
    let horizontal_mode = PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE;
    let horizontal_bar = PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY;
    assert!(!asked_at_once(&|_, _| {}));
    assert!(asked_at_once(&|viewer, _| disable(
        viewer,
        [vertical_mode, horizontal_mode]
    )));
    assert!(asked_at_once(&|viewer, _| disable(
        viewer,
        [vertical_bar, horizontal_bar]
    )));
    assert!(!asked_at_once(&|viewer, content| {
        disable(viewer, [vertical_bar, horizontal_bar]);
        set(content, PROP_UIELEMENT_CANDRAG, Value::Bool(true));
    }));
}

/// `PointerInputProcessor.cpp:430-438, 540-548, 618-626`; Uno `InputManager.Pointers.Managed.cs`
/// 444, 511, 733, 748.
#[test]
fn the_delayed_request_stops_when_the_hold_ends() {
    for case in [
        "release",
        "cancel",
        "capture lost",
        "second finger",
        "second finger elsewhere",
        "pan",
    ] {
        let (root, viewer, content) = scrolling_page();
        watch(&content, "context");
        hold(&root, 60.0, 70.0);
        pump_to(&root, 1900);
        let at = (60.0, 70.0);
        match case {
            "release" => touch(&root, InputKind::PointerUp, 1, at, 1900),
            "cancel" => touch(&root, InputKind::PointerCancel, 1, at, 1900),
            "capture lost" => touch(&root, InputKind::PointerCaptureLost, 1, at, 1900),
            "second finger" => touch(&root, InputKind::PointerDown, 2, (61.0, 70.0), 1900),
            "second finger elsewhere" => {
                touch(&root, InputKind::PointerDown, 2, (300.0, 300.0), 1900);
            }
            _ => {
                drag(&root, 1, (60.0, 200.0), 1900);
                drag(&root, 1, (60.0, 100.0), 1910);
                drag(&root, 1, (60.0, 10.0), 1920);
                assert!(ScrollViewer::vertical_offset(&viewer) > 0.0, "it pans");
            }
        }
        pump_to(&root, 2400);
        assert_eq!(requests().len(), 0, "{case}");
    }
}

/// A press that only stops a coasting scroller does not reach the elements, but it is a press.
#[test]
fn a_press_that_stops_a_fling_stops_the_delayed_request() {
    let held = border(200.0, 2000.0);
    let flung = border(200.0, 60000.0);
    let panel = StackPanel::create();
    support::set_enum(&panel, PROP_STACKPANEL_ORIENTATION, 1);
    let still = scroller(&held, 200.0, 400.0);
    let coasting = scroller(&flung, 200.0, 400.0);
    support::append_child(&panel, &still);
    support::append_child(&panel, &coasting);
    let root = root_of(&panel);
    watch(&held, "context");
    for step in 0..5_u32 {
        let kind = match step {
            0 => InputKind::PointerDown,
            4 => InputKind::PointerUp,
            _ => InputKind::PointerMove,
        };
        let y = 390.0 - 80.0 * f64::from(step.min(3));
        touch(&root, kind, 2, (300.0, y), 900 + 10 * u64::from(step));
    }
    let frame = |at: u64| {
        prepare_frame(&root.content_root(), at * MS).expect("frame");
        pump_to(&root, at);
    };
    touch(&root, InputKind::PointerDown, 1, (100.0, 100.0), 1000);
    for at in (1000..=1900).step_by(16) {
        frame(at);
    }
    assert!(ScrollViewer::is_fling_running(&coasting), "still coasting");
    touch(&root, InputKind::PointerDown, 3, (300.0, 200.0), 1910);
    frame(1920);
    assert!(!ScrollViewer::is_fling_running(&coasting), "stopped");
    pump_to(&root, 2500);
    assert_eq!(requests().len(), 0);
}

/// Uno `ContextMenuProcessor.cs:113-118`.
#[test]
fn a_second_hold_replaces_the_delayed_request_of_the_first() {
    let (root, _, content) = scrolling_page();
    watch(&content, "context");
    touch(&root, InputKind::PointerDown, 1, (60.0, 70.0), 1000);
    touch(&root, InputKind::PointerDown, 2, (200.0, 210.0), 1300);
    pump_to(&root, 1800);
    pump_to(&root, 2100);
    pump_to(&root, 2300);
    assert_eq!(requests().len(), 0, "the first hold was replaced");
    pump_to(&root, 2600);
    let heard = requests();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(heard[0].window, Some(Point { x: 200.0, y: 210.0 }));
}

/// The wait must not keep the page alive, nor ask on it when it is gone.
#[test]
fn a_page_removed_during_the_delay_is_released_and_hears_nothing() {
    let (root, viewer, content) = scrolling_page();
    watch(&content, "context");
    let (weak_viewer, weak_content) = (viewer.downgrade(), content.downgrade());
    hold(&root, 60.0, 70.0);
    root.set_content(&border(400.0, 400.0));
    root.layout().expect("layout");
    drop((viewer, content));
    support::drain_posted_work();
    assert!(weak_content.upgrade().is_none(), "the content is released");
    assert!(weak_viewer.upgrade().is_none(), "the scroller is released");
    pump_to(&root, 2400);
    assert_eq!(requests().len(), 0);
}

/// The element is still alive here, only its page is gone.
#[test]
fn an_element_removed_during_the_delay_hears_nothing_also_when_it_comes_back() {
    let (root, viewer, content) = scrolling_page();
    watch(&content, "context");
    hold(&root, 60.0, 70.0);
    let page = viewer.parent().expect("page");
    Border::set_child(&page, None).expect("remove");
    Border::set_child(&page, Some(&viewer)).expect("add");
    root.layout().expect("layout");
    pump_to(&root, 2400);
    assert_eq!(requests().len(), 0);
}

/// `PointerInputProcessor.cpp:491-508`: the app answered the request itself, so it hears that the
/// finger moved on.
#[test]
fn a_drag_after_the_app_answered_the_hold_raises_context_canceled_once() {
    for in_scroller in [false, true] {
        let (root, element, at) = if in_scroller {
            let (root, _, content) = scrolling_page();
            (root, content, 2300)
        } else {
            let (root, _, child) = parent_and_child();
            (root, child, 1800)
        };
        watch(&element, "canceled");
        on(&element, EVENT_UIELEMENT_CONTEXTREQUESTED, |_, args| {
            args.set_handled(true);
        });
        let popup = Popup::create();
        Popup::set_child(&popup, Some(&border(20.0, 20.0))).expect("child");
        Popup::set_horizontal_offset(&popup, 300.0).expect("offset");
        Popup::set_is_open(&popup, true).expect("open");

        hold(&root, 60.0, 30.0);
        pump_to(&root, at);
        assert_eq!(names(&take_log()).len(), 0, "the finger rests");
        drag(&root, 1, (60.0, 30.0), at + 10);
        let log = take_log();
        assert_eq!(names(&log), ["canceled"], "in a scroller: {in_scroller}");
        assert_eq!(log[0].source, addr(&element));
        drag(&root, 1, (60.0, 40.0), at + 20);
        touch(&root, InputKind::PointerUp, 1, (60.0, 90.0), at + 100);
        assert!(take_log().is_empty(), "once");
        assert!(Popup::is_open(&popup), "nothing in the page closes");

        touch(&root, InputKind::PointerDown, 1, (60.0, 30.0), at + 500);
        drag(&root, 1, (60.0, 30.0), at + 510);
        assert!(take_log().is_empty(), "a drag without a hold");
    }
}

/// `InputServices.cpp:2433-2436`: a hold that ended with a release has nothing to cancel, and
/// one that nobody answered neither.
#[test]
fn a_drag_without_an_answered_hold_raises_no_context_canceled() {
    let (root, _, child) = parent_and_child();
    watch(&child, "canceled");
    hold(&root, 60.0, 30.0);
    drag(&root, 1, (60.0, 30.0), 1810);
    touch(&root, InputKind::PointerUp, 1, (60.0, 90.0), 1900);
    assert!(take_log().is_empty(), "nobody answered the request");

    on(&child, EVENT_UIELEMENT_CONTEXTREQUESTED, |_, args| {
        args.set_handled(true);
    });
    touch(&root, InputKind::PointerDown, 1, (60.0, 30.0), 3000);
    pump_to(&root, 3800);
    touch(&root, InputKind::PointerUp, 1, (60.0, 30.0), 3900);
    touch(&root, InputKind::PointerDown, 1, (60.0, 30.0), 5000);
    drag(&root, 1, (60.0, 30.0), 5010);
    assert!(take_log().is_empty(), "the hold was completed");
}

/// `PointerInputProcessor.cpp:511-514`: the element that captured the finger follows the drag
/// itself.
#[test]
fn a_drag_of_a_captured_finger_raises_no_context_canceled() {
    let (root, _, child) = parent_and_child();
    watch(&child, "canceled");
    on(&child, EVENT_UIELEMENT_CONTEXTREQUESTED, |_, args| {
        args.set_handled(true);
    });
    let owner = child.downgrade();
    on(&child, EVENT_UIELEMENT_POINTERPRESSED, move |_, args| {
        let args = args.payload::<PointerRoutedEventArgs>().expect("pointer");
        let owner = owner.upgrade().expect("alive");
        assert!(UIElement::capture_pointer(&owner, &args.pointer()));
    });
    hold(&root, 60.0, 30.0);
    drag(&root, 1, (60.0, 30.0), 1810);
    touch(&root, InputKind::PointerUp, 1, (60.0, 90.0), 1900);
    assert!(take_log().is_empty());
}

/// `PointerInputProcessor.cpp:473-497`: with a menu open the finger is on the popup layer, both
/// over the page and over the menu itself, and a drag closes the menu.
#[test]
fn a_drag_after_the_hold_opened_a_menu_closes_the_menu() {
    for (case, down, to) in [
        ("over the page", (30.0, 30.0), (30.0, 300.0)),
        ("over the menu", (30.0, 30.0), (40.0, 45.0)),
        ("in a scroller", (30.0, 300.0), (30.0, 200.0)),
    ] {
        let (root, element, at) = if case == "in a scroller" {
            let (root, _, content) = scrolling_page();
            (root, content, 2300)
        } else {
            let (root, _, child) = parent_and_child();
            (root, child, 1800)
        };
        let flyout = give_flyout(&element);
        watch(&element, "canceled");
        hold(&root, down.0, down.1);
        pump_to(&root, at);
        assert_eq!(take_opened(), [addr(&flyout)], "{case}");
        root.layout().expect("layout");
        for step in 1..=10_u32 {
            let part = f64::from(step) / 10.0;
            let x = down.0 + (to.0 - down.0) * part;
            let y = down.1 + (to.1 - down.1) * part;
            let at = at + 10 + u64::from(step);
            touch(&root, InputKind::PointerMove, 1, (x, y), at);
        }
        assert!(!FlyoutBase::is_open(&flyout), "{case}");
        touch(&root, InputKind::PointerUp, 1, to, at + 100);
        assert!(take_log().is_empty(), "{case}: the menu closed instead");
        right_click_at(&root, 60.0, 60.0, 9000 * MS);
        assert_eq!(take_opened(), [addr(&flyout)], "{case}: the page is usable");
    }
}

// ---- list items ----

/// A ListView with two 200x30 items, and its items.
fn list_view() -> (support::TestRoot, Element, [Element; 2]) {
    fn panel(_: &mut TemplateContext) -> Element {
        StackPanel::create()
    }
    fn item(_: &mut TemplateContext) -> Element {
        border(200.0, 30.0)
    }
    let list = ListView::create();
    let items = ItemsControl::items(&list);
    for name in ["one", "two"] {
        ItemCollection::append(&items, Value::Str(Rc::from(name)));
    }
    let panel = ItemsPanelTemplate::create(TemplateFactory::new(panel));
    ItemsControl::set_items_panel(&list, Some(&panel)).expect("ItemsPanel");
    let item_type = TypeIndex(TYPE_LISTVIEWITEM);
    let template = ControlTemplate::create_for_target(item_type, TemplateFactory::new(item));
    let style = Style::create_for_target(item_type);
    let template = Value::Object(template);
    let setter = Setter::create_with(PropertyIndex(PROP_CONTROL_TEMPLATE), template);
    SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
    ItemsControl::set_item_container_style(&list, Some(&style)).expect("style");
    sized(&list, 200.0, 200.0);
    place(&list, 0.0, 0.0);
    let root = root_of(&list);
    let item = |index| ItemsControl::container_from_index(&list, index).expect("container");
    let items = [item(0), item(1)];
    (root, list, items)
}

/// `ListViewBaseItem_Partial.cpp:1252-1271`.
#[test]
fn a_list_item_opens_its_own_flyout_or_the_one_of_the_list_on_itself() {
    for trigger in ["right click", "hold", "Shift+F10"] {
        let (root, list, [first, second]) = list_view();
        let of_list = give_flyout(&list);
        let ask = |item: &Element, y: f64, at: u64| {
            match trigger {
                "right click" => right_click_at(&root, 50.0, y, at * MS),
                "hold" => {
                    touch(&root, InputKind::PointerDown, 1, (50.0, y), at);
                    pump_to(&root, at + HOLD);
                    pump_to(&root, at + HOLD + 500);
                    touch(&root, InputKind::PointerUp, 1, (50.0, y), at + 1400);
                }
                _ => {
                    focus(item);
                    key_with(&root, VK_F10, VIRTUAL_KEY_MODIFIER_SHIFT, 0);
                }
            }
            support::drain_posted_work();
        };
        ask(&second, 45.0, 1000);
        assert_eq!(take_opened(), [addr(&of_list)], "{trigger}");
        assert_target(&of_list, &second);
        FlyoutBase::hide(&of_list);

        let of_item = give_flyout(&first);
        ask(&first, 15.0, 6000);
        assert_eq!(take_opened(), [addr(&of_item)], "{trigger}");
        assert_target(&of_item, &first);
    }
}
