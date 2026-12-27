---
phase: 11-popup-event-and-lost-edit-fixes
plan: 10
status: complete
subsystem: ui
tags: [events, text-box, password-box, ime, composition, win32]

requires:
  - phase: 11-popup-event-and-lost-edit-fixes
    provides: "11-05: the editable ComboBox. 11-07: the payload pattern for event arguments"
provides:
  - PasswordBox.PasswordChanging comes right before every PasswordChanged
  - TextBox.TextCompositionStarted, TextCompositionChanged and TextCompositionEnded, with UTF-16 indexes
  - A read-only TextBox takes neither a composition nor a commit from the IME
  - The Win32 host reports the keys that the IME uses as VK_PROCESSKEY
affects: [11-13, text-box, password-box, combo-box, win32-host]

actuals:
  tokens: 18162
  tasks: 2
  commits: 5
  plan_head_before: 4ae208fcd60f59ba2377fb27a20239dfc9eabe61
  plan_head_after: c472374bf665a145724ef01e02f8d556b909db48

tech-stack:
  added: []
  patterns:
    - "TextEditModel::composition_range is the one record of an open composition; whoever takes it raises TextCompositionEnded, so it is raised once"

key-files:
  created:
    - crates/uno-element/src/text_editing/text_event_args.rs
    - crates/uno-element/tests/text_events.rs
    - tracking/deviations/11-10-text-composition-events.md
  modified:
    - crates/uno-element/src/text_editing/mod.rs
    - crates/uno-element/src/text_editing/password_box.rs
    - crates/uno-element/src/text_editing/text_box.rs
    - crates/uno-element/src/text_input.rs
    - crates/uno-element/tests/text_input.rs
    - crates/uno-element/tests/combo_box_editable.rs
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/key_map.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json

key-decisions:
  - "A commit without a composition raises Started and Ended, as Uno's hosts do, not Ended alone"
  - "Ended has length 0 when nothing was committed, because the port never wrote the composition to Text"
  - "A composition replaces the range it started at, also when the selection has moved since"
  - "Markup Password raises both password events; WinUI's ParserOwnsParent gate needs a flag that the port does not have"

requirements-completed: [CTRL-01, CTRL-02]

duration: 17min
completed: 2026-12-27
---

# Phase 11 Plan 10: PasswordChanging and the TextComposition events Summary

**PasswordBox raises PasswordChanging before each PasswordChanged, and TextBox raises Started, Changed and Ended for an IME composition with UTF-16 indexes, exactly one Ended for each Started.**

## Commits

| Commit | What |
|--------|------|
| f78de9f6 | test: 25 tests and the four argument types |
| fb526ad4 | feat: PasswordChanging (task 1) |
| decf6255 | fix: VK_PROCESSKEY on Win32 (extra) |
| 39e6f7c1 | feat: the composition events, inventory rows, deviation record (task 2) |
| c472374b | docs: what each host does when the core ends a composition; three stale inventory reasons |

## For 11-13

All four are direct events. The arguments are the payload of `RoutedEventArgs`: `args.payload_mut::<T>()`. The type names equal the names in the model, the types are in `uno_element::text_editing::text_event_args`, and all members are read-only getters. There is no re-export in `lib.rs`, which this plan did not touch.

| Event | Constant | Argument type | Members |
|-------|----------|---------------|---------|
| PasswordBox.PasswordChanging | `EVENT_PASSWORDBOX_PASSWORDCHANGING` (1707) | `PasswordBoxPasswordChangingEventArgs` | `is_content_changing() -> bool`, always true |
| TextBox.TextCompositionStarted | `EVENT_TEXTBOX_TEXTCOMPOSITIONSTARTED` (2655) | `TextCompositionStartedEventArgs` | `start_index() -> i32`, `length() -> i32` |
| TextBox.TextCompositionChanged | `EVENT_TEXTBOX_TEXTCOMPOSITIONCHANGED` (2653) | `TextCompositionChangedEventArgs` | the same |
| TextBox.TextCompositionEnded | `EVENT_TEXTBOX_TEXTCOMPOSITIONENDED` (2654) | `TextCompositionEndedEventArgs` | the same |

Not raised by anything: the composition events of RichEditBox (2159 to 2161) and `EVENT_UIELEMENT_TEXTCOMPOSITION` (4344).

Order for one composition: Started, Changed for each update, TextChanged, Ended. During the composition `Text` has the old text. A `Focus()` call in an Ended handler that a focus change caused is refused, as every focus request inside a focus change is (focusmgr.cpp:1867).

## Red tests

The measured red run had 24 of 25 tests of `text_events` failing. One of the 24, `an_unchanged_password_raises_nothing`, failed because of a mistake in the test (Delete at the start of the text deletes a character), which was corrected before the commit. The number 23 in the message of f78de9f6 follows from that; the corrected file was not run red. `a_password_box_raises_no_composition_event` passed from the start and is a guard.

- Password: typing, Backspace, paste, a set from code, a set before the load, a handler that sets the password again, empties it, removes the box or moves the focus.
- Composition: the six rows of the plan, five more rows of Uno's direct-commit and external-change tests (four of them red), UTF-16 indexes with a replaced selection, a moved selection, a refused or replaced commit, paste and cut, loss of focus, removal, disabling, a box that becomes read-only, and handlers that change the text, the focus or the tree in each of the three events.
- Win32: `a_press_that_the_ime_uses_is_the_process_key` ran red (13 instead of 229). It is in the same commit as its fix.

Written after the code and never seen red: `when_ime_direct_commit_without_focused_text_box`, `text_box_set_text_during_a_composition_restarts_the_ime`, `a_composition_does_not_submit_half_a_word`.

No expectation of an existing test changed.

## Checks

| Command | Result |
|---------|--------|
| `cargo test -p uno-element` | 3283 passed, 0 failed, 1 ignored (107 result lines; includes text_events 26, text_input, binding 15, combo_box_editable) |
| `cargo test -p uno-theme-fluent --test text_input_fluent` | 10 passed |
| `cargo test -p uno-host-win32` | 63 passed |
| `cargo test -p uno-host-wasm -p uno-host-headless` | 82 passed, on the PC, not in a browser |
| `cargo clippy -p uno-element -p uno-host-win32 --all-targets -- -D warnings` | clean (run one crate at a time) |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | exit 0 |
| `port-status --check --test-log` with the log of uno-element only | fails, because the tests of the other crates are not in that log. text_box.rs has 75 of 77 ported rows passing; the other two (`When_TwoWay_Text_Binding`, `When_XBind_TwoWay_PropertyChanged_ViewModel_Nulled`) are not rows of this plan |

Not run: the workspace clippy and the workspace suite (the orchestrator does), a real IME, a browser.

## Upstream rows (`Given_TextBox.skia.cs.json`)

Ported, 11: the six of the plan (`Composition_Events_Fired`, `Composition_StartIndex_Correct`, `Composition_Committed`, `Composition_Cancelled`, `ReadOnly_TextBox_Ignores_Composition`, `Composition_In_Middle_Of_Text`), and `Direct_Commit_ReadOnly`, `Direct_Commit_Without_Composition`, `Direct_Commit_Without_Focused_TextBox`, `External_Text_Change_Cancels_Composition`, `External_Text_Change_From_Binding_Cancels_Composition`.

Not ported, 11, each with its own reason now:

- The composition would have to be in `Text`: `Composition_Caret_Follows_CursorPosition`, `Partial_Result_Preserves_Committed_Prefix`, `Partial_Result_Then_Cancel_Keeps_Only_Committed_Prefix`, `SelectionStart_Change_During_Composition`, `Composition_Internal_Text_Change_Does_Not_Cancel`.
- They assert calls of Uno's ImeSessionCoordinator: `Focused_Input_Options_Change_Update_Session`, `Text_Selection_And_Layout_Changes_Update_Session`.
- They assert text that Uno's Android host applies: `Echo_After_Platform_Applied_Update_Then_External_Text_Cancels_Composition`, `Echoes_Backward_Selection_Then_Direction_Kept`, `Platform_Applied_Composition_Is_Edited_By_TextChanging`.
- The hosts keep the keys away, not the TextBox: `Keyboard_Input_Suppressed_During_Composition`.

Three `When_CharacterReceived_On_Key*` rows had the same old reason; it is corrected too.

## Deviations from Plan

### Auto-fixed issues

**1. [Rule 1 - Bug] A commit from the IME went into a read-only TextBox.** Fixed in 39e6f7c1.

**2. [Rule 1 - Bug] A composition moved with the selection.** After a tap elsewhere it replaced text there. It keeps its start now. Fixed in 39e6f7c1.

**3. [Rule 1 - Bug] The Win32 host sent the keys of the IME as real keys.** Backspace deleted committed text, and Enter made an editable ComboBox submit what was there. Files outside the plan: `crates/uno-host-win32/src/host.rs`, `key_map.rs`. Commit decf6255.

### Other differences from the plan

- `tests/text_input.rs` and `tests/combo_box_editable.rs` got one test each; the plan lists neither.
- A commit without a composition raises Started before Ended (primary source: X11ImeTextBoxExtension.cs:127-138).
- A test about a handler that takes the focus back was dropped: the focus lock refuses that, as in WinUI.

### Differences from upstream

`tracking/deviations/11-10-text-composition-events.md` has all of them. The two that an app may notice: `Password` in markup raises both password events (a scratch load gave two events; WinUI raises neither, PasswordBox.cpp:403), and `Text` does not have the composition before the commit.

## The editable ComboBox (11-05)

A composition submits nothing before its commit, also when the focus leaves in the middle. An Enter that the IME uses no longer reaches the ComboBox on Win32, and the browser host never sent it. `combo_box.rs` did not change.

## Open points

- When code sets `Text` during a composition, the hosts do not force the IME to drop its own composition: Uno calls `ImmNotifyIME(CPS_COMPLETE)` on Win32, the port only associates the context again, and the browser host does nothing. A later commit then arrives as a new composition at the caret. This needs a real IME to judge.
- The VK_PROCESSKEY fix relies on winit 0.30.13 reporting `NamedKey::Process` (keyboard_layout.rs:946) and was not tried with a real IME.

## Known Stubs

None.

## Threat model

No password is in the arguments, a log or an assertion message; no borrow is held while a handler runs. No new surface.

## Self-Check: PASSED
