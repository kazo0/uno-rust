//! XY focus navigation tests (TREE-06): code-built trees driven through `window_input` and the
//! directional `FocusManager` API (D-17).
//!
//! Written from WinUI `XYFocus.cpp`, `XYFocusAlgorithms.cpp`, `ProximityStrategy.cpp`,
//! `TreeWalker.cpp`, `Bubbling.cpp` and Uno's `XYFocus*.cs`; the inherited Uno XY unit and
//! runtime test rows are ported at the end under their mapped names.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    ContentControl, EventIndex, FocusManager, FocusNavigationDirection, FocusState, Panel,
    RoutedEventArgs, StackPanel, UIElement, UIElementCollection, window_input,
};
use uno_host::input_event::{InputEvent, InputKind};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_UIELEMENT_NOFOCUSCANDIDATEFOUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_STACKPANEL_ORIENTATION,
    PROP_UIELEMENT_XYFOCUSKEYBOARDNAVIGATION,
};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const NO_FOCUS_CANDIDATE: EventIndex = EventIndex(EVENT_UIELEMENT_NOFOCUSCANDIDATEFOUND);
const TS: u64 = 1_000_000;
const VK_LEFT: u32 = 37;
const VK_RIGHT: u32 = 39;
const VK_DOWN: u32 = 40;
const ORIENTATION_HORIZONTAL: i64 = 1;
const XY_KEYBOARD_NAVIGATION_ENABLED: i64 = 1;

fn send_key(root: &support::TestRoot, key: u32, modifiers: u32) -> bool {
    let event = InputEvent::new(InputKind::KeyDown, TS)
        .with_key(key, 0x4D, 1)
        .with_modifiers(modifiers);
    window_input(&root.content_root(), &event)
        .expect("valid input event")
        .handled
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

fn new_root() -> support::TestRoot {
    support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 400.0,
        },
        1.0,
    )
}

/// A 50x30 focusable control at the top-left of its slot.
fn control() -> Strong<DependencyObject> {
    let control = ContentControl::create();
    set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    control
}

thread_local! {
    static NO_CANDIDATE_LOG: RefCell<Vec<(usize, FocusNavigationDirection)>> =
        const { RefCell::new(Vec::new()) };
}

extern "C" fn record_no_candidate(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let payload = args
        .payload::<uno_element::NoFocusCandidateFoundEventArgs>()
        .expect("NoFocusCandidateFoundEventArgs payload");
    NO_CANDIDATE_LOG.with(|log| log.borrow_mut().push((addr(sender), payload.direction())));
}

fn take_no_candidates() -> Vec<(usize, FocusNavigationDirection)> {
    NO_CANDIDATE_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// Horizontal StackPanel with `XYFocusKeyboardNavigation` set to `mode`, holding A, B, C.
fn horizontal_abc(
    mode: Option<i64>,
) -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let root = new_root();
    let panel = StackPanel::create();
    set_enum(&panel, PROP_STACKPANEL_ORIENTATION, ORIENTATION_HORIZONTAL);
    if let Some(mode) = mode {
        set_enum(&panel, PROP_UIELEMENT_XYFOCUSKEYBOARDNAVIGATION, mode);
    }
    let a = control();
    let b = control();
    let c = control();
    append(&panel, &a);
    append(&panel, &b);
    append(&panel, &c);
    root.set_content(&panel);
    root.layout().expect("layout");
    (root, panel, a, b, c)
}

// ---- Task 1 tracer ----

#[test]
fn tracer_right_arrow_moves_keyboard_focus_to_the_control_on_the_right() {
    let (root, _panel, a, b, c) = horizontal_abc(Some(XY_KEYBOARD_NAVIGATION_ENABLED));
    assert!(UIElement::focus(&a, FocusState::Keyboard));

    assert!(send_key(&root, VK_RIGHT, 0), "Right from A is handled");
    assert_eq!(focused(&root), Some(addr(&b)), "Right moves A -> B");
    assert_eq!(UIElement::focus_state(&b), FocusState::Keyboard);

    assert!(send_key(&root, VK_RIGHT, 0), "Right from B is handled");
    assert_eq!(focused(&root), Some(addr(&c)), "Right moves B -> C");

    assert!(send_key(&root, VK_LEFT, 0), "Left from C is handled");
    assert_eq!(focused(&root), Some(addr(&b)), "Left moves C -> B");

    // Back at C: there is no candidate to the right.
    assert!(send_key(&root, VK_RIGHT, 0), "Right from B is handled");
    assert_eq!(focused(&root), Some(addr(&c)));
    UIElement::add_handler(&c, NO_FOCUS_CANDIDATE, record_no_candidate, std::ptr::null_mut(), None, false);
    take_no_candidates();
    assert!(!send_key(&root, VK_RIGHT, 0), "Right from C finds no candidate");
    assert_eq!(focused(&root), Some(addr(&c)), "focus stays on C");
    assert_eq!(
        take_no_candidates(),
        vec![(addr(&c), FocusNavigationDirection::Right)],
        "NoFocusCandidateFound raised for Right"
    );
}

#[test]
fn tracer_arrow_keys_move_nothing_when_xy_keyboard_navigation_is_not_enabled() {
    let (root, _panel, a, _b, _c) = horizontal_abc(None);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    UIElement::add_handler(&a, NO_FOCUS_CANDIDATE, record_no_candidate, std::ptr::null_mut(), None, false);
    take_no_candidates();

    assert!(!send_key(&root, VK_RIGHT, 0), "Right is not handled");
    assert_eq!(focused(&root), Some(addr(&a)), "focus stays on A");
    assert!(!send_key(&root, VK_DOWN, 0), "Down is not handled");
    assert_eq!(focused(&root), Some(addr(&a)), "focus stays on A");
    assert!(take_no_candidates().is_empty(), "no NoFocusCandidateFound without XY navigation");
}
