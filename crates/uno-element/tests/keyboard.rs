//! Keyboard routing tests (TREE-06): code-built trees driven through `window_input` (D-02, D-17).
//!
//! Written from WinUI `KeyboardInputProcessor.cpp` (`ProcessXCPKeydown` :407, `ProcessXCPKeyup`
//! :298, `RaiseCharacterReceivedEvent` :647) and Uno `InputManager.Keyboard.cs` first; the
//! `Given_KeyboardStateTracker` cases are unit tests beside `key_state.rs`.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::keyboard::{
    VIRTUAL_KEY_MODIFIER_MENU, VIRTUAL_KEY_MODIFIER_SHIFT,
};
use uno_element::{
    CharacterReceivedRoutedEventArgs, ContentControl, CorePhysicalKeyStatus, EventIndex,
    FocusState, Grid, KeyRoutedEventArgs, KeyState, Panel, RoutedEventArgs, UIElement,
    UIElementCollection, window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, UNO_INPUT_FLAG_KEY_EXTENDED, UNO_INPUT_FLAG_KEY_MENU,
    UNO_INPUT_FLAG_KEY_WAS_DOWN,
};
use uno_meta::tables::{
    EVENT_UIELEMENT_CHARACTERRECEIVED, EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_KEYUP,
    EVENT_UIELEMENT_PREVIEWKEYDOWN, EVENT_UIELEMENT_PREVIEWKEYUP,
};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

const PREVIEW_KEY_DOWN: EventIndex = EventIndex(EVENT_UIELEMENT_PREVIEWKEYDOWN);
const PREVIEW_KEY_UP: EventIndex = EventIndex(EVENT_UIELEMENT_PREVIEWKEYUP);
const KEY_DOWN: EventIndex = EventIndex(EVENT_UIELEMENT_KEYDOWN);
const KEY_UP: EventIndex = EventIndex(EVENT_UIELEMENT_KEYUP);
const CHARACTER_RECEIVED: EventIndex = EventIndex(EVENT_UIELEMENT_CHARACTERRECEIVED);

const TS: u64 = 1_000_000;
const VK_A: u32 = 65;
const VK_CAPITAL_LOCK: u32 = 20;
const VK_SHIFT: u32 = 16;
const VK_LEFT_SHIFT: u32 = 160;

thread_local! {
    static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static KEY_ARGS: RefCell<Vec<KeyArgs>> = const { RefCell::new(Vec::new()) };
    static CHAR_LOG: RefCell<Vec<(usize, u16, CorePhysicalKeyStatus)>> =
        const { RefCell::new(Vec::new()) };
}

fn take_char_log() -> Vec<(usize, u16, CorePhysicalKeyStatus)> {
    CHAR_LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyArgs {
    key: u32,
    original_key: u32,
    repeat_count: u32,
    scan_code: u32,
    is_extended_key: bool,
    is_menu_key_down: bool,
    was_key_down: bool,
    is_key_released: bool,
    ctrl: bool,
    shift: bool,
    device_id_empty: bool,
}

fn label(n: usize) -> *mut c_void {
    n as *mut c_void
}

fn take_log() -> Vec<&'static str> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn take_key_args() -> Vec<KeyArgs> {
    KEY_ARGS.with(|args| std::mem::take(&mut *args.borrow_mut()))
}

fn label_name(kind: &str, label: usize) -> &'static str {
    match (kind, label) {
        ("preview", 1) => "preview:grid",
        ("preview", 2) => "preview:control",
        ("keydown", 1) => "keydown:grid",
        ("keydown", 2) => "keydown:control",
        ("preview-up", 1) => "preview-up:grid",
        ("preview-up", 2) => "preview-up:control",
        ("keyup", 1) => "keyup:grid",
        ("keyup", 2) => "keyup:control",
        _ => panic!("unknown handler label {label} for {kind}"),
    }
}

fn record(kind: &str, ctx: *mut c_void, args: &RoutedEventArgs) {
    LOG.with(|log| log.borrow_mut().push(label_name(kind, ctx as usize)));
    if let Some(key_args) = args.payload::<KeyRoutedEventArgs>() {
        let status = key_args.key_status();
        KEY_ARGS.with(|log| {
            log.borrow_mut().push(KeyArgs {
                key: key_args.key(),
                original_key: key_args.original_key(),
                repeat_count: status.repeat_count,
                scan_code: status.scan_code,
                is_extended_key: status.is_extended_key,
                is_menu_key_down: status.is_menu_key_down,
                was_key_down: status.was_key_down,
                is_key_released: status.is_key_released,
                ctrl: key_args.ctrl(),
                shift: key_args.shift(),
                device_id_empty: key_args.device_id().is_empty(),
            })
        });
    }
}

extern "C" fn record_preview(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("preview", ctx, args);
}

extern "C" fn record_preview_up(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    record("preview-up", ctx, args);
}

extern "C" fn record_keydown(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("keydown", ctx, args);
}

extern "C" fn record_keyup(ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
    record("keyup", ctx, args);
}

extern "C" fn handle_preview_at_root(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    record("preview", ctx, args);
    args.set_handled(true);
}

extern "C" fn handle_keydown_at_target(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    record("keydown", ctx, args);
    args.set_handled(true);
}

extern "C" fn record_keydown_handled_too(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    LOG.with(|log| log.borrow_mut().push("keydown:grid-too"));
}

extern "C" fn record_character(
    ctx: *mut c_void,
    _sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    let character_args = args
        .payload::<CharacterReceivedRoutedEventArgs>()
        .expect("CharacterReceivedRoutedEventArgs payload");
    CHAR_LOG.with(|log| {
        log.borrow_mut().push((
            ctx as usize,
            character_args.character(),
            character_args.key_status(),
        ))
    });
}

extern "C" fn handle_character(
    ctx: *mut c_void,
    sender: &DependencyObject,
    args: &mut RoutedEventArgs,
) {
    record_character(ctx, sender, args);
    args.set_handled(true);
}

/// root Grid > child ContentControl with no handlers yet. Labels: grid = 1, control = 2.
fn plain_tree(focus_control: bool) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let grid = Grid::create();
    let control = ContentControl::create();
    support::append_child(&grid, &control);
    root.set_content(&grid);
    if focus_control {
        assert!(UIElement::focus(&control, FocusState::Programmatic));
    }
    (root, grid, control)
}

/// root Grid > child ContentControl, both watched for every key event.
fn watched_tree(focus_control: bool) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    let (root, grid, control) = plain_tree(focus_control);
    UIElement::add_handler(&grid, PREVIEW_KEY_DOWN, record_preview, label(1), None, false);
    UIElement::add_handler(&control, PREVIEW_KEY_DOWN, record_preview, label(2), None, false);
    UIElement::add_handler(&grid, KEY_DOWN, record_keydown, label(1), None, false);
    UIElement::add_handler(&control, KEY_DOWN, record_keydown, label(2), None, false);
    UIElement::add_handler(&grid, PREVIEW_KEY_UP, record_preview_up, label(1), None, false);
    UIElement::add_handler(&control, PREVIEW_KEY_UP, record_preview_up, label(2), None, false);
    UIElement::add_handler(&grid, KEY_UP, record_keyup, label(1), None, false);
    UIElement::add_handler(&control, KEY_UP, record_keyup, label(2), None, false);
    (root, grid, control)
}

fn watched_character_tree(
    focus_control: bool,
) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
    let (root, grid, control) = watched_tree(focus_control);
    UIElement::add_handler(&grid, CHARACTER_RECEIVED, record_character, label(1), None, false);
    UIElement::add_handler(&control, CHARACTER_RECEIVED, record_character, label(2), None, false);
    (root, grid, control)
}

fn key_event(kind: InputKind, key: u32, modifiers: u32, flags: u32, repeat_count: u32) -> InputEvent<'static> {
    InputEvent::new(kind, TS)
        .with_key(key, 0x1E, repeat_count)
        .with_modifiers(modifiers)
        .with_flags(flags)
}

fn send(root: &support::TestRoot, event: &InputEvent<'_>) -> uno_element::InputResult {
    window_input(&root.content_root(), event).expect("valid input event")
}

// ---- Task 1 tracer ----

#[test]
fn tracer_key_down_reaches_focused_element_and_bubbles_to_root() {
    let (root, _grid, control) = watched_tree(true);
    let result = send(&root, &key_event(InputKind::KeyDown, VK_A, 0, 0, 1));

    assert_eq!(
        take_log(),
        vec![
            "preview:grid",
            "preview:control",
            "keydown:control",
            "keydown:grid"
        ],
        "PreviewKeyDown tunnels root -> target, then KeyDown bubbles target -> root"
    );
    let args = take_key_args();
    assert!(!args.is_empty());
    let key_args = args[0];
    assert_eq!(key_args.key, VK_A);
    assert_eq!(key_args.original_key, VK_A);
    assert_eq!(key_args.repeat_count, 1);
    assert!(!key_args.is_key_released);
    assert!(key_args.device_id_empty);
    assert!(!result.handled);
    assert!(UIElement::focus_state(&control) == FocusState::Programmatic);
}

#[test]
fn key_down_with_nothing_focused_routes_to_the_root_visual() {
    let (root, _grid, _control) = watched_tree(false);
    send(&root, &key_event(InputKind::KeyDown, VK_A, 0, 0, 1));
    assert_eq!(take_log(), vec!["preview:grid", "keydown:grid"]);
}


// ---- Task 2 behaviours ----

#[test]
fn key_up_tunnels_preview_then_bubbles() {
    let (root, _grid, _control) = watched_tree(true);
    let result = send(&root, &key_event(InputKind::KeyUp, VK_A, 0, 0, 1));
    assert_eq!(
        take_log(),
        vec![
            "preview-up:grid",
            "preview-up:control",
            "keyup:control",
            "keyup:grid"
        ],
        "PreviewKeyUp tunnels root -> target, then KeyUp bubbles target -> root"
    );
    let args = take_key_args();
    assert!(!args.is_empty());
    assert!(args[0].is_key_released, "KeyUp args report IsKeyReleased");
    assert_eq!(args[0].key, VK_A);
    assert!(!result.handled);
}

/// WinUI `KeyboardInputProcessor.cpp:507-515` raises `PreviewKeyDown` tunnelling; `:532-540`
/// then raises `KeyDown` bubbling with the same `CKeyEventArgs`, whose `m_bHandled` stays set,
/// so ordinary `KeyDown` handlers are skipped and only `HandledEventsToo` handlers run
/// (`eventmgr.cpp:1309-1395`; edge-probe assumption recorded in the plan).
#[test]
fn preview_key_down_handled_at_root_suppresses_key_down() {
    let (root, grid, control) = plain_tree(true);
    UIElement::add_handler(&grid, PREVIEW_KEY_DOWN, handle_preview_at_root, label(1), None, false);
    UIElement::add_handler(&control, PREVIEW_KEY_DOWN, record_preview, label(2), None, false);
    UIElement::add_handler(&control, KEY_DOWN, record_keydown, label(2), None, false);
    UIElement::add_handler(&grid, KEY_DOWN, record_keydown, label(1), None, false);
    UIElement::add_handler(&grid, KEY_DOWN, record_keydown_handled_too, label(1), None, true);

    let result = send(&root, &key_event(InputKind::KeyDown, VK_A, 0, 0, 1));

    assert!(result.handled, "window_input reports the handled preview");
    assert_eq!(
        take_log(),
        vec!["preview:grid", "keydown:grid-too"],
        "a handled PreviewKeyDown skips ordinary handlers on the rest of the route"
    );
    take_key_args();
}

#[test]
fn key_down_handled_at_target_skips_ancestor_handlers() {
    let (root, grid, control) = plain_tree(true);
    UIElement::add_handler(&grid, PREVIEW_KEY_DOWN, record_preview, label(1), None, false);
    UIElement::add_handler(&control, PREVIEW_KEY_DOWN, record_preview, label(2), None, false);
    UIElement::add_handler(&control, KEY_DOWN, handle_keydown_at_target, label(2), None, false);
    UIElement::add_handler(&grid, KEY_DOWN, record_keydown, label(1), None, false);
    UIElement::add_handler(&grid, KEY_DOWN, record_keydown_handled_too, label(1), None, true);

    let result = send(&root, &key_event(InputKind::KeyDown, VK_A, 0, 0, 1));

    assert!(result.handled);
    assert_eq!(
        take_log(),
        vec!["preview:grid", "preview:control", "keydown:control", "keydown:grid-too"],
        "the ordinary ancestor KeyDown handler is skipped"
    );
    take_key_args();
}

#[test]
fn repeat_press_reports_was_key_down_and_repeat_count() {
    let (root, _grid, _control) = watched_tree(true);
    send(
        &root,
        &key_event(InputKind::KeyDown, VK_A, 0, UNO_INPUT_FLAG_KEY_WAS_DOWN, 3),
    );
    let args = take_key_args();
    assert!(args[0].was_key_down, "the repeat press sets WasKeyDown");
    assert_eq!(args[0].repeat_count, 3);
    assert!(!args[0].is_key_released);
}

#[test]
fn alt_held_sets_menu_key_down_and_extended_flag_carried() {
    let (root, _grid, _control) = watched_tree(true);
    send(
        &root,
        &key_event(
            InputKind::KeyDown,
            VK_A,
            VIRTUAL_KEY_MODIFIER_MENU,
            UNO_INPUT_FLAG_KEY_MENU | UNO_INPUT_FLAG_KEY_EXTENDED,
            1,
        ),
    );
    let args = take_key_args();
    assert!(args[0].is_menu_key_down);
    assert!(args[0].is_extended_key);
    assert!(!args[0].was_key_down);
    assert!(!args[0].ctrl);
    assert!(!args[0].shift);
}

#[test]
fn character_event_raises_character_received_on_focused_element_bubbling() {
    let (root, _grid, _control) = watched_character_tree(true);
    let result = send(&root, &InputEvent::new(InputKind::Character, TS).with_text("a"));

    assert_eq!(
        take_char_log(),
        vec![
            (2, 0x61, CorePhysicalKeyStatus::default()),
            (1, 0x61, CorePhysicalKeyStatus::default())
        ],
        "CharacterReceived bubbles from the focused element to the root"
    );
    assert!(!result.handled);
}

#[test]
fn supplementary_plane_character_raises_two_character_received_surrogates() {
    let (root, _grid, _control) = watched_character_tree(true);
    send(&root, &InputEvent::new(InputKind::Character, TS).with_text("\u{1F600}"));

    let log = take_char_log();
    let chars: Vec<u16> = log.iter().map(|(_, ch, _)| *ch).collect();
    assert_eq!(
        chars,
        vec![0xD83D, 0xD83D, 0xDE00, 0xDE00],
        "one event per UTF-16 code unit: the high surrogate then the low surrogate"
    );
    let labels: Vec<usize> = log.iter().map(|(label, _, _)| *label).collect();
    assert_eq!(labels, vec![2, 1, 2, 1], "each unit bubbles target -> root");
}

#[test]
fn character_event_with_empty_text_raises_nothing() {
    let (root, _grid, _control) = watched_character_tree(true);
    let result = send(&root, &InputEvent::new(InputKind::Character, TS).with_text(""));
    assert!(take_char_log().is_empty());
    assert!(!result.handled);
}

#[test]
fn character_received_handled_reports_handled() {
    let (root, grid, control) = plain_tree(true);
    UIElement::add_handler(&control, CHARACTER_RECEIVED, handle_character, label(2), None, false);
    UIElement::add_handler(&grid, CHARACTER_RECEIVED, record_character, label(1), None, false);
    let result = send(&root, &InputEvent::new(InputKind::Character, TS).with_text("a"));
    assert!(result.handled);
    assert_eq!(take_char_log().len(), 1, "the ordinary ancestor handler is skipped");
}

#[test]
fn key_state_tracks_shift_and_a_down_until_released() {
    let (root, _grid, _control) = plain_tree(false);
    let content = root.content_root();
    send(&root, &key_event(InputKind::KeyDown, VK_LEFT_SHIFT, 0, 0, 1));
    send(
        &root,
        &key_event(InputKind::KeyDown, VK_A, VIRTUAL_KEY_MODIFIER_SHIFT, 0, 1),
    );

    assert!(content.get_key_state(VK_LEFT_SHIFT).is_down());
    assert!(content.get_key_state(VK_SHIFT).is_down());
    assert!(content.get_key_state(VK_A).is_down());
    assert_eq!(content.keyboard_modifiers(), VIRTUAL_KEY_MODIFIER_SHIFT);

    send(&root, &key_event(InputKind::KeyUp, VK_LEFT_SHIFT, 0, 0, 1));
    assert!(!content.get_key_state(VK_LEFT_SHIFT).is_down());
    assert!(!content.get_key_state(VK_SHIFT).is_down());
    assert_eq!(content.keyboard_modifiers(), 0);
    assert!(content.get_key_state(VK_A).is_down(), "A is still held");
}

#[test]
fn caps_lock_toggles_locked_state() {
    let (root, _grid, _control) = plain_tree(false);
    let content = root.content_root();
    send(&root, &key_event(InputKind::KeyDown, VK_CAPITAL_LOCK, 0, 0, 1));
    send(&root, &key_event(InputKind::KeyUp, VK_CAPITAL_LOCK, 0, 0, 1));
    assert!(content.get_key_state(VK_CAPITAL_LOCK).is_locked());
    assert!(!content.get_key_state(VK_CAPITAL_LOCK).is_down());

    send(&root, &key_event(InputKind::KeyDown, VK_CAPITAL_LOCK, 0, 0, 1));
    send(&root, &key_event(InputKind::KeyUp, VK_CAPITAL_LOCK, 0, 0, 1));
    assert!(!content.get_key_state(VK_CAPITAL_LOCK).is_locked());
}

#[test]
fn deactivation_clears_key_state() {
    let (root, _grid, _control) = plain_tree(false);
    let content = root.content_root();
    send(&root, &key_event(InputKind::KeyDown, VK_LEFT_SHIFT, 0, 0, 1));
    send(&root, &key_event(InputKind::KeyDown, VK_A, 0, 0, 1));
    assert!(content.get_key_state(VK_A).is_down());

    send(&root, &InputEvent::new(InputKind::Deactivated, TS));

    assert_eq!(content.get_key_state(VK_A), KeyState::NONE);
    assert_eq!(content.get_key_state(VK_SHIFT), KeyState::NONE);
    assert_eq!(content.get_key_state(VK_LEFT_SHIFT), KeyState::NONE);
    assert_eq!(content.keyboard_modifiers(), 0);
}

#[test]
fn removed_focused_element_falls_back_to_root() {
    let (root, grid, control) = watched_tree(true);
    let children = Panel::children(&grid).expect("grid children");
    assert!(UIElementCollection::remove(
        &children,
        &Value::Object(control.clone())
    ));

    let result = send(&root, &key_event(InputKind::KeyDown, VK_A, 0, 0, 1));

    assert!(!result.handled);
    assert_eq!(
        take_log(),
        vec!["preview:grid", "keydown:grid"],
        "a focused element that has left the tree never receives a key event"
    );
}
