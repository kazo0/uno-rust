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
use uno_element::keyboard::{VIRTUAL_KEY_MODIFIER_MENU, VIRTUAL_KEY_MODIFIER_SHIFT};
use uno_element::{
    Border, ContentControl, ContextRequestedEventArgs, EventIndex, FocusState, RoutedEventArgs,
    ScaleTransform, StackPanel, UIElement, is_live, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_BARREL, UNO_INPUT_FLAG_IN_CONTACT,
    UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_KEY_MENU, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_ACCESSKEYINVOKED, EVENT_UIELEMENT_CONTEXTREQUESTED, EVENT_UIELEMENT_KEYDOWN,
    EVENT_UIELEMENT_POINTERRELEASED, EVENT_UIELEMENT_PREVIEWKEYDOWN, EVENT_UIELEMENT_RIGHTTAPPED,
    EVENT_UIELEMENT_TAPPED, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_UIELEMENT_ACCESSKEY,
    PROP_UIELEMENT_ISHITTESTVISIBLE, PROP_UIELEMENT_RENDERTRANSFORM,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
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

const NAMES: [(&str, u32); 7] = [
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
    let button = UNO_INPUT_FLAG_LEFT_BUTTON;
    send(
        root,
        &mouse(InputKind::PointerDown, x, y, button, 9000 * MS),
    );
    send(root, &mouse(InputKind::PointerUp, x, y, button, 9050 * MS));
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
