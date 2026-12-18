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

// ---- Task 2 behaviours: strategies, bubbling, overrides, options, degenerate rectangles ----

use uno_element::xy_focus::{
    XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE,
    XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION, XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE,
    XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_AUTO,
    XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_NAVIGATION_DIRECTION_DISTANCE,
    XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_PROJECTION,
    XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_RECTILINEAR_DISTANCE,
};
use uno_element::{Canvas, FindNextElementOptions};
use uno_meta::tables::{
    PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_CONTROL_ISENABLED, PROP_UIELEMENT_XYFOCUSRIGHT,
    PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY,
};
use uno_types::Rect;

fn root_visual(root: &support::TestRoot) -> Strong<DependencyObject> {
    root.content_root().root_visual().expect("root visual")
}

fn root_options(root: &support::TestRoot) -> FindNextElementOptions {
    FindNextElementOptions::with_search_root(root_visual(root))
}

fn find_next_with(
    direction: FocusNavigationDirection,
    options: &FindNextElementOptions,
) -> Option<usize> {
    FocusManager::find_next_element(direction, Some(options)).map(|element| addr(&element))
}

fn positioned(
    left: f64,
    top: f64,
    width: f64,
    height: f64,
) -> Strong<DependencyObject> {
    let control = ContentControl::create();
    set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, width);
    set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    set_f64(&control, PROP_CANVAS_LEFT, left);
    set_f64(&control, PROP_CANVAS_TOP, top);
    control
}

fn set_object(element: &DependencyObject, property: u32, target: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(property), Value::Object(target.clone()))
        .expect("object property");
}

fn set_bool(element: &DependencyObject, property: u32, value: bool) {
    element
        .set_value(PropertyIndex(property), Value::Bool(value))
        .expect("bool property");
}

fn rect(left: f64, top: f64, right: f64, bottom: f64) -> Rect {
    Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

/// A Canvas root of 600x700 holding `children`, laid out.
fn canvas_root(children: &[Strong<DependencyObject>]) -> (support::TestRoot, Strong<DependencyObject>) {
    let root = support::TestRoot::new(
        SizeF {
            width: 600.0,
            height: 700.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    for child in children {
        append(&canvas, child);
    }
    root.set_content(&canvas);
    root.layout().expect("layout");
    (root, canvas)
}

/// Layout where the projection, NavigationDirectionDistance and RectilinearDistance strategies
/// pick differently: A is focused, B is close and in the shadow, C is off-axis but closer on the
/// primary axis.
fn strategy_layout() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let a = positioned(0.0, 0.0, 100.0, 100.0);
    let b = positioned(300.0, 0.0, 100.0, 100.0);
    let c = positioned(110.0, 500.0, 90.0, 100.0);
    let (root, canvas) = canvas_root(&[a.clone(), b.clone(), c.clone()]);
    (root, canvas, a, b, c)
}

#[test]
fn proximity_strategies_rank_candidates_like_winui() {
    let (root, _canvas, a, b, c) = strategy_layout();
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    let options = root_options(&root);

    // Default strategy is Projection: B is in the vision cone, C is outside it.
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &options), Some(addr(&b)));

    set_enum(&a, PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY, XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &options), Some(addr(&c)));

    set_enum(&a, PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY, XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &options), Some(addr(&b)));
}

#[test]
fn strategy_on_ancestor_is_inherited_and_explicit_descendant_wins() {
    // Ancestor sets NavigationDirectionDistance; A inherits it.
    let a = positioned(0.0, 0.0, 100.0, 100.0);
    let sub = Canvas::create();
    append(&sub, &a);
    set_enum(&sub, PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY, XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE);
    let b = positioned(300.0, 0.0, 100.0, 100.0);
    let c = positioned(110.0, 500.0, 90.0, 100.0);
    let (root, _canvas) = canvas_root(&[sub.clone(), b.clone(), c.clone()]);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    let options = root_options(&root);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &options), Some(addr(&c)));

    // A's explicit strategy wins over the ancestor's.
    set_enum(&a, PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY, XY_FOCUS_NAVIGATION_STRATEGY_PROJECTION);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &options), Some(addr(&b)));

    // And an explicit descendant NavigationDirectionDistance wins over an ancestor Rectilinear.
    set_enum(&sub, PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY, XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE);
    set_enum(&a, PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY, XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &options), Some(addr(&c)));
}

#[test]
fn explicit_xy_focus_override_wins_when_focusable_and_is_ignored_when_not() {
    let a = positioned(0.0, 0.0, 50.0, 30.0);
    let b = positioned(60.0, 0.0, 50.0, 30.0);
    let c = positioned(300.0, 200.0, 50.0, 30.0);
    let d = positioned(400.0, 300.0, 50.0, 30.0);
    let e = positioned(500.0, 400.0, 50.0, 30.0);
    let (root, _canvas) = canvas_root(&[a.clone(), b.clone(), c.clone(), d.clone(), e.clone()]);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    let options = root_options(&root);

    // A focusable override wins regardless of geometry (C is outside the right cone).
    set_object(&a, PROP_UIELEMENT_XYFOCUSRIGHT, &c);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &options), Some(addr(&c)));

    // A collapsed override is ignored: the algorithm result (B) is used.
    set_object(&a, PROP_UIELEMENT_XYFOCUSRIGHT, &d);
    support::set_visibility(&d, false);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &options), Some(addr(&b)));

    // A disabled override is ignored too.
    set_object(&a, PROP_UIELEMENT_XYFOCUSRIGHT, &e);
    set_bool(&e, PROP_CONTROL_ISENABLED, false);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &options), Some(addr(&b)));
}

#[test]
fn xy_focus_override_on_ancestor_is_honoured_as_bubbling_specifies() {
    // Candidate B is outside the ancestor that sets the override: the override wins.
    let a = positioned(0.0, 0.0, 50.0, 30.0);
    let panel = Canvas::create();
    append(&panel, &a);
    let b = positioned(60.0, 0.0, 50.0, 30.0);
    let c = positioned(300.0, 200.0, 50.0, 30.0);
    set_object(&panel, PROP_UIELEMENT_XYFOCUSRIGHT, &c);
    let (root, _canvas) = canvas_root(&[panel.clone(), b.clone(), c.clone()]);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    let options = root_options(&root);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &options), Some(addr(&c)));

    // Candidate B is inside the ancestor that sets the override: the candidate stays.
    let a = positioned(0.0, 0.0, 50.0, 30.0);
    let b = positioned(60.0, 0.0, 50.0, 30.0);
    let panel = Canvas::create();
    append(&panel, &a);
    append(&panel, &b);
    let c = positioned(300.0, 200.0, 50.0, 30.0);
    set_object(&panel, PROP_UIELEMENT_XYFOCUSRIGHT, &c);
    let (root, _canvas) = canvas_root(&[panel.clone(), c.clone()]);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    let options = root_options(&root);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &options), Some(addr(&b)));
}

#[test]
fn options_search_root_exclusion_rect_and_hint_rect_are_honoured() {
    // SearchRoot confines the search to the subtree.
    let a = positioned(0.0, 0.0, 50.0, 30.0);
    let sub = Canvas::create();
    append(&sub, &a);
    let b = positioned(60.0, 0.0, 50.0, 30.0);
    let (root, _canvas) = canvas_root(&[sub.clone(), b.clone()]);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    let scoped = FindNextElementOptions::with_search_root(sub.clone());
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &scoped), None);
    assert_eq!(
        find_next_with(FocusNavigationDirection::Right, &root_options(&root)),
        Some(addr(&b))
    );

    // ExclusionRect excludes candidates that intersect or lie inside it.
    let a = positioned(0.0, 0.0, 50.0, 30.0);
    let b = positioned(60.0, 0.0, 50.0, 30.0);
    let c = positioned(120.0, 0.0, 50.0, 30.0);
    let (root, _canvas) = canvas_root(&[a.clone(), b.clone(), c.clone()]);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    assert_eq!(
        find_next_with(FocusNavigationDirection::Right, &root_options(&root)),
        Some(addr(&b))
    );
    let excluded = root_options(&root).with_exclusion_rect(rect(55.0, -10.0, 115.0, 50.0));
    assert_eq!(
        find_next_with(FocusNavigationDirection::Right, &excluded),
        Some(addr(&c))
    );

    // HintRect replaces the focused element's bounds as the search origin.
    let a = positioned(0.0, 0.0, 50.0, 30.0);
    let b = positioned(60.0, 0.0, 50.0, 30.0);
    let c = positioned(60.0, 100.0, 50.0, 30.0);
    let (root, _canvas) = canvas_root(&[a.clone(), b.clone(), c.clone()]);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    assert_eq!(
        find_next_with(FocusNavigationDirection::Right, &root_options(&root)),
        Some(addr(&b))
    );
    let hinted = root_options(&root).with_hint_rect(rect(0.0, 100.0, 50.0, 130.0));
    assert_eq!(
        find_next_with(FocusNavigationDirection::Right, &hinted),
        Some(addr(&c))
    );
}

#[test]
fn options_strategy_override_replaces_element_strategy_and_auto_uses_parent() {
    let (root, _canvas, a, b, c) = strategy_layout();
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    set_enum(&a, PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY, XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE);
    assert_eq!(
        find_next_with(FocusNavigationDirection::Right, &root_options(&root)),
        Some(addr(&c))
    );

    let projection = root_options(&root)
        .with_strategy_override(XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_PROJECTION);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &projection), Some(addr(&b)));

    let rectilinear = root_options(&root)
        .with_strategy_override(XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_RECTILINEAR_DISTANCE);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &rectilinear), Some(addr(&b)));

    let navigation_direction = root_options(&root)
        .with_strategy_override(XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_NAVIGATION_DIRECTION_DISTANCE);
    assert_eq!(
        find_next_with(FocusNavigationDirection::Right, &navigation_direction),
        Some(addr(&c))
    );

    // An Auto override skips the element and reads the parent's strategy.
    let a = positioned(0.0, 0.0, 100.0, 100.0);
    let sub = Canvas::create();
    append(&sub, &a);
    set_enum(&sub, PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY, XY_FOCUS_NAVIGATION_STRATEGY_RECTILINEAR_DISTANCE);
    let b = positioned(300.0, 0.0, 100.0, 100.0);
    let c = positioned(110.0, 500.0, 90.0, 100.0);
    let (root, _canvas) = canvas_root(&[sub.clone(), b.clone(), c.clone()]);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    set_enum(&a, PROP_UIELEMENT_XYFOCUSRIGHTNAVIGATIONSTRATEGY, XY_FOCUS_NAVIGATION_STRATEGY_NAVIGATION_DIRECTION_DISTANCE);
    let auto = root_options(&root).with_strategy_override(XY_FOCUS_NAVIGATION_STRATEGY_OVERRIDE_AUTO);
    assert_eq!(find_next_with(FocusNavigationDirection::Right, &auto), Some(addr(&b)));
}

#[test]
fn degenerate_rectangles_are_deterministic() {
    // Zero-size focused element.
    let a = positioned(0.0, 0.0, 0.0, 0.0);
    let b = positioned(60.0, 0.0, 50.0, 30.0);
    let (root, _canvas) = canvas_root(&[a.clone(), b.clone()]);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    let options = root_options(&root);
    let first = find_next_with(FocusNavigationDirection::Right, &options);
    let second = find_next_with(FocusNavigationDirection::Right, &options);
    assert_eq!(first, second, "zero-size focused element is deterministic");

    // Candidates with identical bounds tie deterministically.
    let a = positioned(0.0, 0.0, 50.0, 30.0);
    let b = positioned(60.0, 0.0, 50.0, 30.0);
    let c = positioned(60.0, 0.0, 50.0, 30.0);
    let (root, _canvas) = canvas_root(&[a.clone(), b.clone(), c.clone()]);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    let options = root_options(&root);
    let first = find_next_with(FocusNavigationDirection::Right, &options);
    let second = find_next_with(FocusNavigationDirection::Right, &options);
    assert_eq!(first, second, "identical candidate bounds tie deterministically");
    assert!(first.is_some());

    // A zero-size candidate is ignored by the projection strategy.
    let a = positioned(0.0, 0.0, 50.0, 30.0);
    let b = positioned(60.0, 0.0, 0.0, 0.0);
    let c = positioned(120.0, 0.0, 50.0, 30.0);
    let (root, _canvas) = canvas_root(&[a.clone(), b.clone(), c.clone()]);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    let options = root_options(&root);
    assert_eq!(
        find_next_with(FocusNavigationDirection::Right, &options),
        Some(addr(&c))
    );
}

#[test]
fn no_candidate_returns_none_and_try_move_focus_raises_event() {
    let a = positioned(0.0, 0.0, 50.0, 30.0);
    let (root, _canvas) = canvas_root(std::slice::from_ref(&a));
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    UIElement::add_handler(&a, NO_FOCUS_CANDIDATE, record_no_candidate, std::ptr::null_mut(), None, false);
    take_no_candidates();
    let options = root_options(&root);

    assert!(find_next_with(FocusNavigationDirection::Right, &options).is_none());
    assert!(!FocusManager::try_move_focus_with_options(
        FocusNavigationDirection::Right,
        FocusState::Programmatic,
        &options,
    ));
    assert_eq!(focused(&root), Some(addr(&a)), "focus stays on A");
    assert_eq!(
        take_no_candidates(),
        vec![(addr(&a), FocusNavigationDirection::Right)]
    );
}

// ---- Task 3: ported Uno runtime tests ----

use uno_element::xy_focus::bubbling::{get_direction_override, try_xy_focus_bubble};
use uno_element::xy_focus::tree_walker::find_elements;
use uno_element::Grid;
use uno_meta::tables::{
    PROP_UIELEMENT_XYFOCUSDOWN, PROP_UIELEMENT_XYFOCUSLEFT, PROP_UIELEMENT_XYFOCUSUP,
};

fn elements_of(list: &[uno_element::xy_focus::XyFocusParams]) -> Vec<usize> {
    list.iter().map(|params| addr(&params.element)).collect()
}

// ---- Given_XYFocusTreeWalker (5 ported; 3 ScrollViewer rows await phase 7) ----

#[test]
fn verify_find_element() {
    let root_panel = StackPanel::create();
    let current = ContentControl::create();
    let candidate = ContentControl::create();
    append(&root_panel, &candidate);
    let root = new_root();
    root.set_content(&root_panel);

    let candidate_list = find_elements(&root_panel, Some(&current), false);
    assert_eq!(candidate_list.len(), 1);
    assert!(candidate_list[0].element.ptr_eq(&candidate));
}

#[test]
fn verify_find_element_ignores_non_focusable_children() {
    let root_panel = StackPanel::create();
    let current = ContentControl::create();
    let candidate = ContentControl::create();
    let non_focusable_candidate = StackPanel::create();
    append(&root_panel, &candidate);
    append(&root_panel, &non_focusable_candidate);
    let root = new_root();
    root.set_content(&root_panel);

    let candidate_list = find_elements(&root_panel, Some(&current), false);
    assert_eq!(candidate_list.len(), 1);
    assert!(candidate_list[0].element.ptr_eq(&candidate));
}

#[test]
fn verify_recursive_search_of_elements() {
    let root_panel = StackPanel::create();
    let sub_root = StackPanel::create();
    let current = ContentControl::create();
    let candidate = ContentControl::create();
    let candidate_b = ContentControl::create();
    let candidate_c = ContentControl::create();

    append(&root_panel, &candidate);
    append(&root_panel, &sub_root);
    append(&sub_root, &candidate_b);
    ContentControl::set_content(&candidate_b, Value::Object(candidate_c.clone())).expect("content");
    let root = new_root();
    root.set_content(&root_panel);

    let candidate_list = find_elements(&root_panel, Some(&current), false);
    assert_eq!(
        elements_of(&candidate_list),
        vec![addr(&candidate), addr(&candidate_b), addr(&candidate_c)]
    );
}

#[test]
fn verify_only_elements_within_root_selected() {
    let root_panel = StackPanel::create();
    let sub_root = StackPanel::create();
    let current = ContentControl::create();
    let candidate = ContentControl::create();
    let candidate_b = ContentControl::create();
    let candidate_c = ContentControl::create();

    append(&root_panel, &candidate);
    append(&root_panel, &sub_root);
    append(&sub_root, &candidate_b);
    ContentControl::set_content(&candidate_b, Value::Object(candidate_c.clone())).expect("content");
    let root = new_root();
    root.set_content(&root_panel);

    let candidate_list = find_elements(&sub_root, Some(&current), false);
    assert_eq!(
        elements_of(&candidate_list),
        vec![addr(&candidate_b), addr(&candidate_c)]
    );
}

#[test]
fn verify_current_element_not_included_in_list() {
    let root_panel = StackPanel::create();
    let current = ContentControl::create();
    append(&root_panel, &current);
    let root = new_root();
    root.set_content(&root_panel);

    let candidate_list = find_elements(&root_panel, Some(&current), false);
    assert!(candidate_list.is_empty());
}

// ---- Given_XYFocusBubbling (8) ----

#[test]
fn verify_xyfocus_property_retrieval() {
    let element = ContentControl::create();
    let element_left = ContentControl::create();
    let element_right = ContentControl::create();
    let element_up = ContentControl::create();
    let element_down = ContentControl::create();

    set_object(&element, PROP_UIELEMENT_XYFOCUSLEFT, &element_left);
    set_object(&element, PROP_UIELEMENT_XYFOCUSRIGHT, &element_right);
    set_object(&element, PROP_UIELEMENT_XYFOCUSDOWN, &element_down);
    set_object(&element, PROP_UIELEMENT_XYFOCUSUP, &element_up);

    let root_panel = StackPanel::create();
    for child in [&element, &element_left, &element_right, &element_up, &element_down] {
        append(&root_panel, child);
    }
    let root = new_root();
    root.set_content(&root_panel);

    let left = get_direction_override(&element, None, FocusNavigationDirection::Left, false);
    assert!(left.is_some_and(|found| found.ptr_eq(&element_left)));
    let right = get_direction_override(&element, None, FocusNavigationDirection::Right, false);
    assert!(right.is_some_and(|found| found.ptr_eq(&element_right)));
    let up = get_direction_override(&element, None, FocusNavigationDirection::Up, false);
    assert!(up.is_some_and(|found| found.ptr_eq(&element_up)));
    let down = get_direction_override(&element, None, FocusNavigationDirection::Down, false);
    assert!(down.is_some_and(|found| found.ptr_eq(&element_down)));
}

#[test]
fn verify_null_when_xyfocus_property_retrieval_failed() {
    let element = ContentControl::create();
    assert!(get_direction_override(&element, None, FocusNavigationDirection::Left, false).is_none());
}

#[test]
fn verify_correct_override_chosen_when_target_element_has_override() {
    let element = ContentControl::create();
    let candidate = ContentControl::create();
    let parent = Grid::create();
    let direction_override_of_parent = ContentControl::create();
    let override_element = ContentControl::create();

    append(&parent, &element);
    set_object(&parent, PROP_UIELEMENT_XYFOCUSRIGHT, &direction_override_of_parent);
    set_object(&element, PROP_UIELEMENT_XYFOCUSRIGHT, &override_element);

    let root_panel = StackPanel::create();
    for child in [&parent, &override_element, &direction_override_of_parent] {
        append(&root_panel, child);
    }
    let root = new_root();
    root.set_content(&root_panel);

    let retrieved = try_xy_focus_bubble(
        Some(&element),
        Some(candidate),
        None,
        FocusNavigationDirection::Right,
    );
    assert!(retrieved.is_some_and(|found| found.ptr_eq(&override_element)));
}

#[test]
fn verify_correct_override_chosen_when_bubbling() {
    let element = ContentControl::create();
    let candidate = ContentControl::create();
    let parent = Grid::create();
    let direction_override_of_parent = ContentControl::create();

    append(&parent, &element);
    set_object(&parent, PROP_UIELEMENT_XYFOCUSRIGHT, &direction_override_of_parent);

    let root_panel = StackPanel::create();
    append(&root_panel, &parent);
    append(&root_panel, &direction_override_of_parent);
    let root = new_root();
    root.set_content(&root_panel);

    let retrieved = try_xy_focus_bubble(
        Some(&element),
        Some(candidate),
        None,
        FocusNavigationDirection::Right,
    );
    assert!(retrieved.is_some_and(|found| found.ptr_eq(&direction_override_of_parent)));
}

#[test]
fn verify_candidate_chosen_when_descendant() {
    let element = ContentControl::create();
    let candidate = ContentControl::create();
    let parent = Grid::create();
    let direction_override_of_parent = ContentControl::create();

    append(&parent, &element);
    append(&parent, &candidate);
    set_object(&parent, PROP_UIELEMENT_XYFOCUSRIGHT, &direction_override_of_parent);

    let retrieved = try_xy_focus_bubble(
        Some(&element),
        Some(candidate.clone()),
        None,
        FocusNavigationDirection::Right,
    );
    assert!(retrieved.is_some_and(|found| found.ptr_eq(&candidate)));
}

#[test]
fn verify_null_when_candidate_null() {
    let element = ContentControl::create();
    assert!(try_xy_focus_bubble(
        Some(&element),
        None,
        None,
        FocusNavigationDirection::Right
    )
    .is_none());
}

#[test]
fn verify_override_ancestor_of_search_root() {
    let element = ContentControl::create();
    let candidate = ContentControl::create();
    let parent = Grid::create();
    let direction_override_of_parent = ContentControl::create();
    let override_element = ContentControl::create();
    let search_root = ContentControl::create();

    append(&parent, &element);
    set_object(&parent, PROP_UIELEMENT_XYFOCUSRIGHT, &direction_override_of_parent);
    set_object(&element, PROP_UIELEMENT_XYFOCUSRIGHT, &override_element);

    let retrieved = try_xy_focus_bubble(
        Some(&element),
        Some(candidate.clone()),
        Some(&search_root),
        FocusNavigationDirection::Right,
    );
    assert!(retrieved.is_some_and(|found| found.ptr_eq(&candidate)));
}

#[test]
fn verify_non_focusable_direction_override_chosen() {
    let element = ContentControl::create();
    let element_left = ContentControl::create();
    set_object(&element, PROP_UIELEMENT_XYFOCUSLEFT, &element_left);

    let retrieved = get_direction_override(&element, None, FocusNavigationDirection::Left, true);
    assert!(retrieved.is_some_and(|found| found.ptr_eq(&element_left)));
}

// ---- Given_FocusManagerDirection_UITest (6) ----

/// 3x3 grid of controls (index = row * 3 + col), laid out.
fn setup_grid() -> (support::TestRoot, Vec<Strong<DependencyObject>>) {
    let root = support::TestRoot::new(
        SizeF {
            width: 400.0,
            height: 400.0,
        },
        1.0,
    );
    let stack = StackPanel::create();
    let mut boxes = Vec::new();
    for _row in 0..3 {
        let row_panel = StackPanel::create();
        set_enum(&row_panel, PROP_STACKPANEL_ORIENTATION, ORIENTATION_HORIZONTAL);
        for _col in 0..3 {
            let cell = ContentControl::create();
            set_f64(&cell, PROP_FRAMEWORKELEMENT_WIDTH, 75.0);
            set_f64(&cell, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
            set_enum(&cell, uno_meta::tables::PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
            set_enum(&cell, uno_meta::tables::PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
            boxes.push(cell.clone());
            append(&row_panel, &cell);
        }
        append(&stack, &row_panel);
    }
    root.set_content(&stack);
    root.layout().expect("layout");
    (root, boxes)
}

fn try_move_focus_in_grid(
    root: &support::TestRoot,
    direction: FocusNavigationDirection,
) -> bool {
    let options = root_options(root);
    FocusManager::try_move_focus_with_options(direction, FocusState::Programmatic, &options)
}

#[test]
fn when_focus_direction_next() {
    let (root, boxes) = setup_grid();
    assert!(UIElement::focus(&boxes[0], FocusState::Programmatic));

    assert!(try_move_focus_in_grid(&root, FocusNavigationDirection::Next));
    assert_eq!(focused(&root), Some(addr(&boxes[1])));

    assert!(try_move_focus_in_grid(&root, FocusNavigationDirection::Next));
    assert_eq!(focused(&root), Some(addr(&boxes[2])));
}

#[test]
fn when_focus_direction_previous() {
    let (root, boxes) = setup_grid();
    assert!(UIElement::focus(&boxes[5], FocusState::Programmatic));

    assert!(try_move_focus_in_grid(&root, FocusNavigationDirection::Previous));
    assert_eq!(focused(&root), Some(addr(&boxes[4])));

    assert!(try_move_focus_in_grid(&root, FocusNavigationDirection::Previous));
    assert_eq!(focused(&root), Some(addr(&boxes[3])));
}

#[test]
fn when_focus_direction_up() {
    let (root, boxes) = setup_grid();
    assert!(UIElement::focus(&boxes[7], FocusState::Programmatic));

    assert!(try_move_focus_in_grid(&root, FocusNavigationDirection::Up));
    assert_eq!(focused(&root), Some(addr(&boxes[4])));

    assert!(try_move_focus_in_grid(&root, FocusNavigationDirection::Up));
    assert_eq!(focused(&root), Some(addr(&boxes[1])));
}

#[test]
fn when_focus_direction_down() {
    let (root, boxes) = setup_grid();
    assert!(UIElement::focus(&boxes[1], FocusState::Programmatic));

    assert!(try_move_focus_in_grid(&root, FocusNavigationDirection::Down));
    assert_eq!(focused(&root), Some(addr(&boxes[4])));

    assert!(try_move_focus_in_grid(&root, FocusNavigationDirection::Down));
    assert_eq!(focused(&root), Some(addr(&boxes[7])));
}

#[test]
fn when_focus_direction_left() {
    let (root, boxes) = setup_grid();
    assert!(UIElement::focus(&boxes[5], FocusState::Programmatic));

    assert!(try_move_focus_in_grid(&root, FocusNavigationDirection::Left));
    assert_eq!(focused(&root), Some(addr(&boxes[4])));

    assert!(try_move_focus_in_grid(&root, FocusNavigationDirection::Left));
    assert_eq!(focused(&root), Some(addr(&boxes[3])));
}

#[test]
fn when_focus_direction_right() {
    let (root, boxes) = setup_grid();
    assert!(UIElement::focus(&boxes[0], FocusState::Programmatic));

    assert!(try_move_focus_in_grid(&root, FocusNavigationDirection::Right));
    assert_eq!(focused(&root), Some(addr(&boxes[1])));

    assert!(try_move_focus_in_grid(&root, FocusNavigationDirection::Right));
    assert_eq!(focused(&root), Some(addr(&boxes[2])));
}
