//! Tab navigation tests (TREE-06): code-built trees driven through `window_input` (D-02, D-17).
//!
//! Written from WinUI `focusmgr.cpp` (`GetNextTabStop`, `GetPreviousTabStop`,
//! `GetTabStopCandidateElement`, `ProcessTabStop`, `FindNextFocus`) and Uno
//! `FocusManager.mux.cs` first; the inherited Uno `FocusTests` rows that need only tab
//! navigation are ported at the end under their mapped names.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::focus_properties::{
    KEYBOARD_NAVIGATION_CYCLE, KEYBOARD_NAVIGATION_LOCAL, KEYBOARD_NAVIGATION_ONCE, tab_navigation,
};
use uno_element::keyboard::VIRTUAL_KEY_MODIFIER_SHIFT;
use uno_element::{
    ContentControl, EventIndex, FindNextElementOptions, FocusManager, FocusNavigationDirection,
    FocusState, NoFocusCandidateFoundEventArgs, Panel, RoutedEventArgs, StackPanel, UIElement,
    UIElementCollection, last_search_visit_count, window_input,
};
use uno_host::input_event::{InputEvent, InputKind};
use uno_meta::tables::{
    EVENT_UIELEMENT_GOTFOCUS, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_NOFOCUSCANDIDATEFOUND,
    PROP_CONTROL_ISENABLED, PROP_CONTROL_TABNAVIGATION, PROP_UIELEMENT_ISTABSTOP,
    PROP_UIELEMENT_TABFOCUSNAVIGATION, PROP_UIELEMENT_TABINDEX,
};
use uno_props::{BaseSource, DependencyObject, Value};
use uno_types::SizeF;

const KEY_DOWN: EventIndex = EventIndex(EVENT_UIELEMENT_KEYDOWN);
const TS: u64 = 1_000_000;
const VK_TAB: u32 = 9;

fn send_key(root: &support::TestRoot, key: u32, modifiers: u32) -> bool {
    let event = InputEvent::new(InputKind::KeyDown, TS)
        .with_key(key, 0x0F, 1)
        .with_modifiers(modifiers);
    let handled = window_input(&root.content_root(), &event)
        .expect("valid input event")
        .handled;
    // The upstream Simulate*Async helpers wait for idle: the queued GotFocus/LostFocus run.
    root.pump();
    handled
}

fn send_tab(root: &support::TestRoot) -> bool {
    send_key(root, VK_TAB, 0)
}

fn send_shift_tab(root: &support::TestRoot) -> bool {
    send_key(root, VK_TAB, VIRTUAL_KEY_MODIFIER_SHIFT)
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

/// Root StackPanel with three focusable `ContentControl`s A, B and C.
fn three_controls() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let panel = StackPanel::create();
    let a = ContentControl::create();
    let b = ContentControl::create();
    let c = ContentControl::create();
    append(&panel, &a);
    append(&panel, &b);
    append(&panel, &c);
    root.set_content(&panel);
    (root, a, b, c)
}

// ---- Task 1 tracer ----

#[test]
fn tracer_tab_and_shift_tab_move_keyboard_focus_through_three_controls() {
    let (root, a, b, c) = three_controls();
    assert!(UIElement::focus(&a, FocusState::Keyboard));

    assert!(send_tab(&root), "Tab from A is handled");
    assert_eq!(focused(&root), Some(addr(&b)), "Tab moves A -> B");
    assert_eq!(UIElement::focus_state(&b), FocusState::Keyboard);

    assert!(send_tab(&root), "Tab from B is handled");
    assert_eq!(focused(&root), Some(addr(&c)), "Tab moves B -> C");
    assert_eq!(UIElement::focus_state(&c), FocusState::Keyboard);

    assert!(send_tab(&root), "Tab from C wraps");
    assert_eq!(focused(&root), Some(addr(&a)), "Tab wraps C -> A");
    assert_eq!(UIElement::focus_state(&a), FocusState::Keyboard);

    assert!(send_shift_tab(&root), "Shift+Tab from A wraps backwards");
    assert_eq!(focused(&root), Some(addr(&c)), "Shift+Tab wraps A -> C");
    assert_eq!(UIElement::focus_state(&c), FocusState::Keyboard);
}

extern "C" fn handle_key_down(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    args.set_handled(true);
}

#[test]
fn handled_tab_key_down_moves_no_focus() {
    let (root, a, b, _c) = three_controls();
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    UIElement::add_handler(&a, KEY_DOWN, handle_key_down, std::ptr::null_mut(), None, false);

    let handled = send_tab(&root);

    assert!(handled, "the handler marked the key handled");
    assert_eq!(focused(&root), Some(addr(&a)), "a handled Tab moves nothing");
    assert_ne!(focused(&root), Some(addr(&b)));
}

// ---- Task 2 behaviours ----

const GOT_FOCUS: EventIndex = EventIndex(EVENT_UIELEMENT_GOTFOCUS);
const NO_FOCUS_CANDIDATE: EventIndex = EventIndex(EVENT_UIELEMENT_NOFOCUSCANDIDATEFOUND);

thread_local! {
    static GOT_FOCUS_LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static NAMES: RefCell<Vec<(usize, &'static str)>> = const { RefCell::new(Vec::new()) };
    static NO_CANDIDATE_LOG: RefCell<Vec<(usize, FocusNavigationDirection)>> =
        const { RefCell::new(Vec::new()) };
}

fn set_i32(element: &DependencyObject, property: u32, value: i32) {
    element
        .set_value(uno_meta::metadata_api::PropertyIndex(property), Value::I32(value))
        .expect("i32 property");
}

fn set_bool(element: &DependencyObject, property: u32, value: bool) {
    element
        .set_value(uno_meta::metadata_api::PropertyIndex(property), Value::Bool(value))
        .expect("bool property");
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    element
        .set_value(uno_meta::metadata_api::PropertyIndex(property), Value::Enum(value))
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

fn focus_keyboard(element: &Strong<DependencyObject>) {
    assert!(UIElement::focus(element, FocusState::Keyboard));
    // FocusHelper.EnsureFocusAsync waits for the queued GotFocus.
    support::drain_posted_work();
}

fn root_visual(root: &support::TestRoot) -> Strong<DependencyObject> {
    root.content_root().root_visual().expect("root visual")
}

fn find_next(root: &support::TestRoot, direction: FocusNavigationDirection) -> Option<usize> {
    let options = FindNextElementOptions::with_search_root(root_visual(root));
    FocusManager::find_next_element(direction, Some(&options)).map(|element| addr(&element))
}

fn simulate_direction(root: &support::TestRoot, direction: FocusNavigationDirection) {
    let options = FindNextElementOptions::with_search_root(root_visual(root));
    if let Some(next) = FocusManager::find_next_element(direction, Some(&options)) {
        UIElement::focus(&next, FocusState::Keyboard);
    }
    root.pump();
}

fn register_name(element: &DependencyObject, name: &'static str) {
    NAMES.with(|names| names.borrow_mut().push((addr(element), name)));
}

extern "C" fn record_got_focus(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    let name = NAMES.with(|names| {
        names
            .borrow()
            .iter()
            .find(|(address, _)| *address == addr(sender))
            .map(|(_, name)| *name)
            .unwrap_or("?")
    });
    GOT_FOCUS_LOG.with(|log| log.borrow_mut().push(name));
}

fn watch_got_focus(elements: &[(&Strong<DependencyObject>, &'static str)]) {
    for (element, name) in elements {
        register_name(element, name);
        UIElement::add_handler(element, GOT_FOCUS, record_got_focus, std::ptr::null_mut(), None, false);
    }
}

fn take_got_focus() -> Vec<&'static str> {
    GOT_FOCUS_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

extern "C" fn record_no_candidate(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let payload = args
        .payload::<NoFocusCandidateFoundEventArgs>()
        .expect("NoFocusCandidateFoundEventArgs payload");
    NO_CANDIDATE_LOG.with(|log| log.borrow_mut().push((addr(sender), payload.direction())));
}

fn take_no_candidates() -> Vec<(usize, FocusNavigationDirection)> {
    NO_CANDIDATE_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

#[test]
fn tab_index_orders_siblings_by_index() {
    let root = new_root();
    let panel = StackPanel::create();
    let a = ContentControl::create();
    let b = ContentControl::create();
    let c = ContentControl::create();
    set_i32(&a, PROP_UIELEMENT_TABINDEX, 2);
    set_i32(&b, PROP_UIELEMENT_TABINDEX, 1);
    set_i32(&c, PROP_UIELEMENT_TABINDEX, 3);
    append(&panel, &a);
    append(&panel, &b);
    append(&panel, &c);
    root.set_content(&panel);

    focus_keyboard(&a);
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&c)), "index 2 -> index 3");
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&b)), "wrap to the lowest index");
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&a)), "index 1 -> index 2");
}

#[test]
fn equal_tab_index_falls_back_to_tree_order() {
    let root = new_root();
    let panel = StackPanel::create();
    let a = ContentControl::create();
    let b = ContentControl::create();
    let c = ContentControl::create();
    for element in [&a, &b, &c] {
        set_i32(element, PROP_UIELEMENT_TABINDEX, 0);
    }
    append(&panel, &a);
    append(&panel, &b);
    append(&panel, &c);
    root.set_content(&panel);

    focus_keyboard(&a);
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&b)));
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&c)));
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&a)));
}

#[test]
fn cycle_navigation_mode_wraps_within_panel() {
    let root = new_root();
    let panel = StackPanel::create();
    let outside = ContentControl::create();
    let cycle_panel = StackPanel::create();
    let a = ContentControl::create();
    let b = ContentControl::create();
    let c = ContentControl::create();
    let after = ContentControl::create();
    set_enum(&cycle_panel, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_CYCLE);
    append(&cycle_panel, &a);
    append(&cycle_panel, &b);
    append(&cycle_panel, &c);
    append(&panel, &outside);
    append(&panel, &cycle_panel);
    append(&panel, &after);
    root.set_content(&panel);

    focus_keyboard(&c);
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&a)), "Cycle wraps the last child to the first, never leaving");
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&b)));
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&c)));

    focus_keyboard(&a);
    assert!(send_shift_tab(&root));
    assert_eq!(focused(&root), Some(addr(&c)), "Shift+Tab in a Cycle panel wraps to the last child");
}

#[test]
fn once_navigation_mode_enters_panel_once_and_leaves() {
    let root = new_root();
    let panel = StackPanel::create();
    let before = ContentControl::create();
    let once_panel = StackPanel::create();
    let a = ContentControl::create();
    let b = ContentControl::create();
    let c = ContentControl::create();
    let after = ContentControl::create();
    set_enum(&once_panel, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_ONCE);
    append(&once_panel, &a);
    append(&once_panel, &b);
    append(&once_panel, &c);
    append(&panel, &before);
    append(&panel, &once_panel);
    append(&panel, &after);
    root.set_content(&panel);

    focus_keyboard(&before);
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&a)), "Tab enters the Once panel");
    assert!(send_tab(&root));
    assert_eq!(
        focused(&root),
        Some(addr(&after)),
        "focus leaves the Once panel after the first stop and does not re-enter"
    );
    let _ = (&b, &c);
}

#[test]
fn local_navigation_mode_orders_children_by_tab_index() {
    let root = new_root();
    let panel = StackPanel::create();
    let local_panel = StackPanel::create();
    let a = ContentControl::create();
    let b = ContentControl::create();
    let c = ContentControl::create();
    let after = ContentControl::create();
    set_enum(&local_panel, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_LOCAL);
    set_i32(&a, PROP_UIELEMENT_TABINDEX, 2);
    set_i32(&b, PROP_UIELEMENT_TABINDEX, 1);
    set_i32(&c, PROP_UIELEMENT_TABINDEX, 3);
    append(&local_panel, &a);
    append(&local_panel, &b);
    append(&local_panel, &c);
    append(&panel, &local_panel);
    append(&panel, &after);
    root.set_content(&panel);

    focus_keyboard(&b);
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&a)), "Local orders children by their own TabIndex");
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&c)));
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&after)));
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&b)), "wrap to the lowest index");
}

#[test]
fn is_tab_stop_false_container_children_reachable_container_not() {
    let root = new_root();
    let panel = StackPanel::create();
    let container = StackPanel::create();
    let a = ContentControl::create();
    let b = ContentControl::create();
    let c = ContentControl::create();
    set_bool(&container, PROP_UIELEMENT_ISTABSTOP, false);
    append(&container, &a);
    append(&container, &b);
    append(&panel, &container);
    append(&panel, &c);
    root.set_content(&panel);

    assert_eq!(
        FocusManager::find_first_focusable_element_in(None).map(|e| addr(&e)),
        Some(addr(&a)),
        "the IsTabStop=false container is skipped, its first child is the first tab stop"
    );
    assert_eq!(
        FocusManager::find_last_focusable_element_in(None).map(|e| addr(&e)),
        Some(addr(&c))
    );

    focus_keyboard(&a);
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&b)), "both children are reachable");
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&c)));
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&a)));
    assert_ne!(focused(&root), Some(addr(&container)));
}

#[test]
fn collapsed_and_disabled_elements_are_skipped() {
    let root = new_root();
    let panel = StackPanel::create();
    let a = ContentControl::create();
    let collapsed = ContentControl::create();
    let disabled = ContentControl::create();
    let d = ContentControl::create();
    support::set_visibility(&collapsed, false);
    set_bool(&disabled, PROP_CONTROL_ISENABLED, false);
    append(&panel, &a);
    append(&panel, &collapsed);
    append(&panel, &disabled);
    append(&panel, &d);
    root.set_content(&panel);

    focus_keyboard(&a);
    assert!(send_tab(&root));
    assert_eq!(focused(&root), Some(addr(&d)), "collapsed and disabled elements are skipped");
}

#[test]
fn find_first_and_last_focusable_element_with_and_without_scope() {
    let root = new_root();
    let panel = StackPanel::create();
    let a = ContentControl::create();
    let scope = StackPanel::create();
    let b = ContentControl::create();
    let c = ContentControl::create();
    let d = ContentControl::create();
    append(&scope, &b);
    append(&scope, &c);
    append(&panel, &a);
    append(&panel, &scope);
    append(&panel, &d);
    root.set_content(&panel);

    assert_eq!(
        FocusManager::find_first_focusable_element_in(Some(&scope)).map(|e| addr(&e)),
        Some(addr(&b))
    );
    assert_eq!(
        FocusManager::find_last_focusable_element_in(Some(&scope)).map(|e| addr(&e)),
        Some(addr(&c))
    );
    assert_eq!(
        FocusManager::find_first_focusable_element_in(None).map(|e| addr(&e)),
        Some(addr(&a)),
        "no scope searches the root"
    );
    assert_eq!(
        FocusManager::find_last_focusable_element_in(None).map(|e| addr(&e)),
        Some(addr(&d))
    );
}

#[test]
fn find_next_element_returns_what_tab_would_focus_without_moving() {
    let root = new_root();
    let panel = StackPanel::create();
    let a = ContentControl::create();
    let b = ContentControl::create();
    let c = ContentControl::create();
    append(&panel, &a);
    append(&panel, &b);
    append(&panel, &c);
    root.set_content(&panel);

    focus_keyboard(&a);
    assert_eq!(find_next(&root, FocusNavigationDirection::Next), Some(addr(&b)));
    assert_eq!(focused(&root), Some(addr(&a)), "FindNextElement does not move focus");
    assert_eq!(
        find_next(&root, FocusNavigationDirection::Previous),
        Some(addr(&c)),
        "Previous wraps to the last tab stop"
    );
    assert_eq!(focused(&root), Some(addr(&a)));
}

#[test]
fn try_move_focus_with_search_root_ignores_candidates_outside() {
    let root = new_root();
    let panel = StackPanel::create();
    let outside1 = ContentControl::create();
    let scope = StackPanel::create();
    let inside1 = ContentControl::create();
    let inside2 = ContentControl::create();
    let outside2 = ContentControl::create();
    append(&scope, &inside1);
    append(&scope, &inside2);
    append(&panel, &outside1);
    append(&panel, &scope);
    append(&panel, &outside2);
    root.set_content(&panel);

    let options = FindNextElementOptions::with_search_root(scope.clone());
    focus_keyboard(&outside1);
    assert!(FocusManager::try_move_focus_with_options(
        FocusNavigationDirection::Next,
        FocusState::Keyboard,
        &options
    ));
    assert_eq!(focused(&root), Some(addr(&inside1)), "search starts in the SearchRoot");

    focus_keyboard(&inside2);
    assert!(FocusManager::try_move_focus_with_options(
        FocusNavigationDirection::Next,
        FocusState::Keyboard,
        &options
    ));
    assert_eq!(
        focused(&root),
        Some(addr(&inside1)),
        "SearchRoot wraps within itself; outside2 is not considered"
    );
    assert_eq_not_outside(&root, &outside2);
}

fn assert_eq_not_outside(root: &support::TestRoot, outside: &Strong<DependencyObject>) {
    assert_ne!(focused(root), Some(addr(outside)));
}

#[test]
fn single_focusable_element_keeps_focus_on_tab() {
    let root = new_root();
    let panel = StackPanel::create();
    let only = ContentControl::create();
    append(&panel, &only);
    root.set_content(&panel);

    focus_keyboard(&only);
    assert!(send_tab(&root), "Tab from the only tab stop is handled");
    assert_eq!(focused(&root), Some(addr(&only)), "focus stays on the only focusable element");
    assert_eq!(UIElement::focus_state(&only), FocusState::Keyboard);
}

#[test]
fn no_focusable_and_nothing_focused_try_move_focus_returns_false() {
    let root = new_root();
    let panel = StackPanel::create();
    root.set_content(&panel);

    assert!(!FocusManager::try_move_focus(
        FocusNavigationDirection::Next,
        FocusState::Keyboard
    ));
    assert_eq!(find_next(&root, FocusNavigationDirection::Next), None);
}

#[test]
fn no_focus_candidate_found_raised_and_focus_unchanged() {
    let root = new_root();
    let panel = StackPanel::create();
    let only = ContentControl::create();
    append(&panel, &only);
    root.set_content(&panel);

    focus_keyboard(&only);
    // Make the focused element unfocusable so the root has no candidate left.
    set_bool(&only, PROP_UIELEMENT_ISTABSTOP, false);
    UIElement::add_handler(
        &only,
        NO_FOCUS_CANDIDATE,
        record_no_candidate,
        std::ptr::null_mut(),
        None,
        false,
    );

    assert!(!FocusManager::try_move_focus(
        FocusNavigationDirection::Next,
        FocusState::Keyboard
    ));
    assert_eq!(
        take_no_candidates(),
        vec![(addr(&only), FocusNavigationDirection::Next)],
        "NoFocusCandidateFound is raised from the focused element with the direction"
    );
    assert_eq!(focused(&root), Some(addr(&only)), "focus stays where it was");
}

#[test]
fn bounded_search_on_nested_cycle_scopes_terminates() {
    let root = new_root();
    let outer = StackPanel::create();
    let p1 = StackPanel::create();
    let p2 = StackPanel::create();
    let p3 = StackPanel::create();
    set_enum(&outer, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_CYCLE);
    set_enum(&p1, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_CYCLE);
    set_enum(&p2, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_CYCLE);
    set_enum(&p3, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_CYCLE);
    let mut leaves = Vec::new();
    for _ in 0..200 {
        let leaf = ContentControl::create();
        append(&p3, &leaf);
        leaves.push(leaf);
    }
    append(&p2, &p3);
    append(&p1, &p2);
    append(&outer, &p1);
    root.set_content(&outer);

    let element_count = 1 + 1 + 1 + 1 + 200;
    let bound = element_count * 8 + 64;
    for leaf in &leaves {
        focus_keyboard(leaf);
        assert!(
            find_next(&root, FocusNavigationDirection::Next).is_some(),
            "Next inside nested Cycle scopes always finds a candidate"
        );
        let visits = last_search_visit_count();
        assert!(visits > 0, "the search visits elements");
        assert!(
            visits <= bound,
            "Next search visited {visits} elements, bound is {bound}"
        );
        assert!(
            find_next(&root, FocusNavigationDirection::Previous).is_some(),
            "Previous inside nested Cycle scopes always finds a candidate"
        );
        let visits = last_search_visit_count();
        assert!(visits <= bound, "Previous search visited {visits} elements, bound is {bound}");
    }
}

// ---- Ported Uno FocusTests rows (D-17: XAML trees translated to code-built trees) ----

/// Uno `FocusTests.FocusMovesToNextCorrectElementWhenFocusCandidateElementCollapsed`.
#[test]
fn focus_moves_to_next_correct_element_when_focus_candidate_element_collapsed() {
    let root = new_root();
    let root_panel = StackPanel::create();
    let inner_panel = StackPanel::create();
    let container = StackPanel::create();
    let inner_btn1 = ContentControl::create();
    let inner_btn2 = ContentControl::create();
    let outer_btn = ContentControl::create();
    set_bool(&container, PROP_UIELEMENT_ISTABSTOP, false);
    append(&container, &inner_btn1);
    append(&container, &inner_btn2);
    append(&inner_panel, &container);
    append(&inner_panel, &outer_btn);
    append(&root_panel, &inner_panel);
    root.set_content(&root_panel);

    focus_keyboard(&outer_btn);
    watch_got_focus(&[(&inner_btn2, "innerBtn2")]);
    simulate_direction(&root, FocusNavigationDirection::Previous);

    assert_eq!(take_got_focus(), vec!["innerBtn2"]);
    assert_eq!(focused(&root), Some(addr(&inner_btn2)));
}

/// Uno `FocusTests.VerifyClearValueWorksWithTabFocusNavigation`.
#[test]
fn verify_clear_value_works_with_tab_focus_navigation() {
    let root = new_root();
    let panel = StackPanel::create();
    let button = ContentControl::create();
    append(&panel, &button);
    root.set_content(&panel);

    let property = uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_TABFOCUSNAVIGATION);
    assert_eq!(button.base_value_source(property), BaseSource::Default);
    assert_eq!(tab_navigation(&button), KEYBOARD_NAVIGATION_LOCAL);

    set_enum(&button, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_CYCLE);
    assert_ne!(button.base_value_source(property), BaseSource::Default);
    assert_eq!(tab_navigation(&button), KEYBOARD_NAVIGATION_CYCLE);

    button.clear_value(property).expect("ClearValue");
    assert_eq!(button.base_value_source(property), BaseSource::Default);
    assert_eq!(tab_navigation(&button), KEYBOARD_NAVIGATION_LOCAL);
}

/// Uno `FocusTests.VerifyCyclingWhenTabFocusNavigationSet` (the cycling panel's inner
/// StackPanel keeps the tree order).
#[test]
fn verify_cycling_when_tab_focus_navigation_set() {
    let root = new_root();
    let root_panel = StackPanel::create();
    let btn = ContentControl::create();
    let cycle_panel = StackPanel::create();
    let inner_panel = StackPanel::create();
    let btn_a = ContentControl::create();
    let btn_b = ContentControl::create();
    let btn_c = ContentControl::create();
    let btn_d = ContentControl::create();
    set_enum(&cycle_panel, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_CYCLE);
    append(&inner_panel, &btn_a);
    append(&inner_panel, &btn_b);
    append(&inner_panel, &btn_c);
    append(&cycle_panel, &inner_panel);
    append(&cycle_panel, &btn_d);
    append(&root_panel, &btn);
    append(&root_panel, &cycle_panel);
    root.set_content(&root_panel);

    focus_keyboard(&btn);
    watch_got_focus(&[
        (&btn_a, "btnA"),
        (&btn_b, "btnB"),
        (&btn_c, "btnC"),
        (&btn_d, "btnD"),
    ]);

    for _ in 0..5 {
        simulate_direction(&root, FocusNavigationDirection::Next);
    }
    for _ in 0..5 {
        simulate_direction(&root, FocusNavigationDirection::Previous);
    }

    assert_eq!(
        take_got_focus(),
        vec!["btnA", "btnB", "btnC", "btnD", "btnA", "btnD", "btnC", "btnB", "btnA", "btnD"]
    );
}

/// Uno `FocusTests.VerifyCyclingWithTabIndexWhenTabFocusNavigationSet`.
#[test]
fn verify_cycling_with_tab_index_when_tab_focus_navigation_set() {
    let root = new_root();
    let root_panel = StackPanel::create();
    let btn = ContentControl::create();
    let cycle_panel = StackPanel::create();
    let inner_panel = StackPanel::create();
    let btn_a = ContentControl::create();
    let btn_b = ContentControl::create();
    let btn_c = ContentControl::create();
    let btn_d = ContentControl::create();
    set_i32(&btn, PROP_UIELEMENT_TABINDEX, 0);
    set_enum(&cycle_panel, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_CYCLE);
    set_i32(&btn_a, PROP_UIELEMENT_TABINDEX, 2);
    set_i32(&btn_b, PROP_UIELEMENT_TABINDEX, 4);
    set_i32(&btn_c, PROP_UIELEMENT_TABINDEX, 3);
    set_i32(&btn_d, PROP_UIELEMENT_TABINDEX, 1);
    append(&inner_panel, &btn_a);
    append(&inner_panel, &btn_b);
    append(&inner_panel, &btn_c);
    append(&cycle_panel, &inner_panel);
    append(&cycle_panel, &btn_d);
    append(&root_panel, &btn);
    append(&root_panel, &cycle_panel);
    root.set_content(&root_panel);

    focus_keyboard(&btn);
    watch_got_focus(&[
        (&btn_a, "btnA"),
        (&btn_b, "btnB"),
        (&btn_c, "btnC"),
        (&btn_d, "btnD"),
    ]);

    for _ in 0..5 {
        simulate_direction(&root, FocusNavigationDirection::Next);
    }
    for _ in 0..5 {
        simulate_direction(&root, FocusNavigationDirection::Previous);
    }

    assert_eq_strings(
        &take_got_focus(),
        &["btnD", "btnA", "btnC", "btnB", "btnD", "btnB", "btnC", "btnA", "btnD", "btnB"],
    );
}

fn assert_eq_strings(actual: &[&'static str], expected: &[&'static str]) {
    assert_eq!(actual, expected);
}

/// Uno `FocusTests.VerifyFocusBehaviorWithTabOnFocusDisabledUIElement`.
#[test]
fn verify_focus_behavior_with_tab_on_focus_disabled_uielement() {
    let root = new_root();
    let root_panel = StackPanel::create();
    let inner_sp1 = StackPanel::create();
    let inner_sp2 = StackPanel::create();
    let inner_sp3 = StackPanel::create();
    set_enum(&root_panel, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_CYCLE);
    set_bool(&inner_sp1, PROP_UIELEMENT_ISTABSTOP, true);
    set_bool(&inner_sp2, PROP_UIELEMENT_ISTABSTOP, false);
    set_bool(&inner_sp3, PROP_UIELEMENT_ISTABSTOP, true);
    append(&root_panel, &inner_sp1);
    append(&root_panel, &inner_sp2);
    append(&root_panel, &inner_sp3);
    root.set_content(&root_panel);

    focus_keyboard(&inner_sp1);
    simulate_direction(&root, FocusNavigationDirection::Next);
    assert_eq!(focused(&root), Some(addr(&inner_sp3)), "non-focusable innerSP2 is skipped");

    set_bool(&inner_sp2, PROP_UIELEMENT_ISTABSTOP, true);
    simulate_direction(&root, FocusNavigationDirection::Previous);
    assert_eq!(focused(&root), Some(addr(&inner_sp2)), "Shift+Tab reaches innerSP2 now");

    set_bool(&inner_sp3, PROP_UIELEMENT_ISTABSTOP, false);
    simulate_direction(&root, FocusNavigationDirection::Next);
    assert_eq!(focused(&root), Some(addr(&inner_sp1)), "Tab wraps to innerSP1");
}

/// Uno `FocusTests.VerifyShiftTabWhenOnceTabFocusNavigationSet`.
#[test]
fn verify_shift_tab_when_once_tab_focus_navigation_set() {
    let root = new_root();
    let root_panel = StackPanel::create();
    let btn = ContentControl::create();
    let once_panel = StackPanel::create();
    let inner_panel = StackPanel::create();
    let btn_a = ContentControl::create();
    let btn_b = ContentControl::create();
    let btn_c = ContentControl::create();
    let btn_d = ContentControl::create();
    set_enum(&root_panel, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_CYCLE);
    set_enum(&once_panel, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_ONCE);
    append(&inner_panel, &btn_a);
    append(&inner_panel, &btn_b);
    append(&inner_panel, &btn_c);
    append(&once_panel, &inner_panel);
    append(&once_panel, &btn_d);
    append(&root_panel, &btn);
    append(&root_panel, &once_panel);
    root.set_content(&root_panel);

    // Move focus deliberately so the root gets focus first, as the Uno test does.
    focus_keyboard(&btn_c);
    watch_got_focus(&[
        (&btn, "btn"),
        (&btn_a, "btnA"),
        (&btn_b, "btnB"),
        (&btn_c, "btnC"),
        (&btn_d, "btnD"),
    ]);
    focus_keyboard(&btn);

    for _ in 0..5 {
        simulate_direction(&root, FocusNavigationDirection::Previous);
    }

    assert_eq!(take_got_focus(), vec!["btn", "btnD", "btn", "btnD", "btn", "btnD"]);
}

/// Uno `FocusTests.VerifyTabNavigationAndTabFocusNavigationIdentical`. Uno aliases
/// `Control.TabNavigationProperty` to `UIElement.TabFocusNavigationProperty`
/// (Control.cs:751-759); this port keeps the two model DPs and reads them as one setting.
#[test]
fn verify_tab_navigation_and_tab_focus_navigation_identical() {
    let root = new_root();
    let panel = StackPanel::create();
    let button = ContentControl::create();
    append(&panel, &button);
    root.set_content(&panel);

    assert_eq!(tab_navigation(&button), KEYBOARD_NAVIGATION_LOCAL);

    set_enum(&button, PROP_CONTROL_TABNAVIGATION, KEYBOARD_NAVIGATION_CYCLE);
    assert_eq!(tab_navigation(&button), KEYBOARD_NAVIGATION_CYCLE, "TabNavigation cycles");

    set_enum(&button, PROP_UIELEMENT_TABFOCUSNAVIGATION, KEYBOARD_NAVIGATION_ONCE);
    assert_eq!(tab_navigation(&button), KEYBOARD_NAVIGATION_ONCE, "TabFocusNavigation is the same setting");

    let property = uno_meta::metadata_api::PropertyIndex(PROP_UIELEMENT_TABFOCUSNAVIGATION);
    button.clear_value(property).expect("ClearValue");
    assert_eq!(tab_navigation(&button), KEYBOARD_NAVIGATION_CYCLE, "falls back to TabNavigation");
}
