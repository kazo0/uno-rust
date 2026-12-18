//! Keyboard routing tests (TREE-06): code-built trees driven through `window_input` (D-02, D-17).
//!
//! Written from WinUI `KeyboardInputProcessor.cpp` (`ProcessXCPKeydown` :407, `ProcessXCPKeyup`
//! :298, `RaiseCharacterReceivedEvent` :647) and Uno `InputManager.Keyboard.cs` first; the
//! `Given_KeyboardStateTracker` cases are unit tests beside `key_state.rs`.

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_element::{
    ContentControl, EventIndex, FocusState, Grid, KeyRoutedEventArgs, RoutedEventArgs, UIElement,
    window_input,
};
use uno_host::input_event::{InputEvent, InputKind};
use uno_meta::tables::{
    EVENT_UIELEMENT_KEYDOWN, EVENT_UIELEMENT_KEYUP, EVENT_UIELEMENT_PREVIEWKEYDOWN,
    EVENT_UIELEMENT_PREVIEWKEYUP,
};
use uno_props::DependencyObject;
use uno_types::SizeF;

const PREVIEW_KEY_DOWN: EventIndex = EventIndex(EVENT_UIELEMENT_PREVIEWKEYDOWN);
const PREVIEW_KEY_UP: EventIndex = EventIndex(EVENT_UIELEMENT_PREVIEWKEYUP);
const KEY_DOWN: EventIndex = EventIndex(EVENT_UIELEMENT_KEYDOWN);
const KEY_UP: EventIndex = EventIndex(EVENT_UIELEMENT_KEYUP);

const TS: u64 = 1_000_000;
const VK_A: u32 = 65;

thread_local! {
    static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static KEY_ARGS: RefCell<Vec<KeyArgs>> = const { RefCell::new(Vec::new()) };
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

/// root Grid > child ContentControl, both watched for every key event. Labels: grid = 1,
/// control = 2.
fn watched_tree(focus_control: bool) -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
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
    UIElement::add_handler(&grid, PREVIEW_KEY_DOWN, record_preview, 1usize as *mut c_void, None, false);
    UIElement::add_handler(&control, PREVIEW_KEY_DOWN, record_preview, 2usize as *mut c_void, None, false);
    UIElement::add_handler(&grid, KEY_DOWN, record_keydown, 1usize as *mut c_void, None, false);
    UIElement::add_handler(&control, KEY_DOWN, record_keydown, 2usize as *mut c_void, None, false);
    UIElement::add_handler(&grid, PREVIEW_KEY_UP, record_preview_up, 1usize as *mut c_void, None, false);
    UIElement::add_handler(&control, PREVIEW_KEY_UP, record_preview_up, 2usize as *mut c_void, None, false);
    UIElement::add_handler(&grid, KEY_UP, record_keyup, 1usize as *mut c_void, None, false);
    UIElement::add_handler(&control, KEY_UP, record_keyup, 2usize as *mut c_void, None, false);
    if focus_control {
        assert!(UIElement::focus(&control, FocusState::Programmatic));
    }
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
