---
phase: 14-text-keys-and-theme-animations
plan: 07
subsystem: text-input
tags: [textbox, passwordbox, keyboard-accelerators, access-keys, automation]

requires:
  - phase: 14-01
    provides: "super::caret_moved, the one step after a change of the text or the selection"
  - phase: 14-04
    provides: "one path for inserted text, and right selection properties inside the events of an edit"
provides:
  - "An accelerator of the app on Ctrl with a caret key, Back, Delete or Enter runs before a TextBox or a PasswordBox"
  - "text_input_has_priority_for_key, WinUI's rule for keys that belong to text input"
  - "keyboard::accelerator_ran, the mark on a key event that an accelerator used"
  - "An access key does the default action of its element: click, toggle, select, expand or collapse"
affects: [14-09]

actuals:
  tokens: 20857
  tasks: 3
  commits: 8
  plan_head_before: b1b3dd5af9597890f573a692b49b90963bbeff8f
  plan_head_after: 22a935c06a7064639e6e077bc19f95656586f6ce

tech-stack:
  added: []
  patterns:
    - "text_editing::gives_up_key is the only list of the keys that a text box gives up"
    - "A control that also listens to handled keys asks keyboard::accelerator_ran before it acts"

key-files:
  created:
    - tracking/deviations/14-07-accelerator-before-text-box.md
    - tracking/deviations/14-07-access-key-in-hidden-panel.md
  modified:
    - crates/uno-element/src/keyboard_accelerator_utility.rs
    - crates/uno-element/src/keyboard.rs
    - crates/uno-element/src/text_editing/mod.rs
    - crates/uno-element/src/text_editing/text_box.rs
    - crates/uno-element/src/text_editing/password_box.rs
    - crates/uno-element/src/text_editing/number_box.rs
    - crates/uno-element/src/dropdowns/auto_suggest_box.rs
    - crates/uno-element/src/dropdowns/combo_box.rs
    - crates/uno-element/src/access_keys/owner.rs
    - crates/uno-element/src/access_keys/mode_container.rs
    - crates/uno-element/tests/access_keys.rs
    - crates/uno-element/tests/text_input.rs
    - crates/uno-element/tests/flyouts.rs
    - crates/uno-element/tests/keyboard_accelerators.rs
    - crates/uno-theme-fluent/tests/text_input_fluent.rs
  deleted:
    - tracking/deviations/05-22-access-key-default-invoke.md

key-decisions:
  - "The search in front of the text box stops at an open ContentDialog, as the search on the key route does"
  - "A key up is never a hotkey; the core sets this, not each host"
  - "The default action of an access key needs visible ancestors, which is the rule of accelerators and stricter than WinUI"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "An accelerator on Ctrl with a caret key, Back, Delete or Enter runs once and in place of a TextBox, a PasswordBox and the controls with a TextBox"
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test text_input accelerator_first"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-theme-fluent --test text_input_fluent an_accelerator_runs"
        status: pass
    human_judgment: true
    rationale: "WinUI's order of these keys is an assumption; the owner tries it in a real window in 14-09"
  - id: D2
    description: "An access key clicks, toggles, selects or opens its element, once for each press"
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test access_keys"
        status: pass
    human_judgment: true
    rationale: "No test sends real Alt keys through a window"

duration: 70 min
completed: 2026-12-31
status: complete
---

# Phase 14 Plan 07: Accelerators before the text box, access keys that act Summary

**An accelerator of the app on Ctrl with a caret key, Back, Delete or Enter now runs in place of the text box, and an access key clicks, toggles, selects or opens its element.**

## Commits

| Commit | What |
| --- | --- |
| 6cf0f275 | test: an accelerator of the app runs before the text box (red) |
| 5a41b473 | feat: the TextBox lets it run |
| f534815a | test: PasswordBox and the controls with a TextBox give up the same keys (red) |
| 215e9064 | feat: they do, with the deviation |
| 299c086e | test: an access key does the default action of its element (red) |
| 547ebc61 | feat: it does; one Alt with a letter counts once; the deviation 05-22 is gone |
| 0fdfc270 | fix: no click on a Button in a hidden panel (red and green in one commit) |
| 22a935c0 | docs: two open points of the access keys |

## What changed

- **The text box** asks `run_accelerator_before_text_input` before it acts on Ctrl with Back, Enter, End, Home, an arrow or Delete. The search goes from the box up, then to the scoped and the global accelerators. What it finds runs once, and the box does nothing, whatever the handler says.
- **Ctrl with A, C, X, V, Y, Z and Insert** stays with the text box, as the owner answered.
- **PasswordBox** follows the same rule. Digits and letters typed into it run no accelerator.
- **NumberBox, AutoSuggestBox and the editable ComboBox** listen to handled keys too, so they also acted beside the accelerator. They now check the mark on the event.
- **`AccessKeyOwner::invoke`** ends with the default action when no handler handled `AccessKeyInvoked`. The focus moves only when there is no such action.

## Acceptance criteria

| Criterion | Evidence |
| --- | --- |
| The tests of Tasks 1 and 2 were red | Tables below |
| `fn text_input_has_priority` is gone from text_box.rs | `grep -c` says 0 |
| No test of the module `edit_keys` changed | The diff of text_input.rs does not touch it |
| `git grep -l 05-22-access-key-default-invoke -- crates tracking` | Empty |
| No golden, browser picture or Cargo.lock changed | `git diff --stat 967c93ac -- tests/golden tests/golden-browser tests/golden-browser-linux Cargo.lock` is empty |

## Red runs

Task 1, before the change: 6 of text_input and 1 of flyouts.

| Test | Before (`left`) | Wanted (`right`) |
| --- | --- | --- |
| `an_accelerator_of_the_app_runs_in_place_of_the_box`, Ctrl+Left | `(false, 0)` | `(true, 1)` |
| `an_accelerator_of_the_box_runs_once`, caret | 4 | 5 |
| `a_handler_can_change_the_tree_the_focus_or_the_collection` | `(true, 0)` | `(true, 1)` |
| `a_scroll_viewer_around_the_box_does_not_take_the_key`, Ctrl+Home | `(true, 0)` | `(true, 1)` |
| `keys_without_ctrl_keep_their_order`, key 34 | 1 | 0 |
| `ctrl_enter_adds_a_line_only_without_an_accelerator` | `(true, 0)` | `(true, 1)` |
| `a_text_box_in_a_content_dialog_runs_only_accelerators_of_the_dialog` | `[]` | `["dialog accelerator"]` |

Two variants were tried and taken back. When the box only leaves the key alone, a ScrollViewer takes it (`(true, 0)`, wanted `(true, 1)`). Without the stop at the dialog, accelerators behind a modal dialog run.

Task 2, before the change: 7 of text_input and the test with Fluent templates.

| Test | Before (`left`) | Wanted (`right`) |
| --- | --- | --- |
| `letters_and_digits_of_a_password_run_no_accelerator`, key 48 | `(false, 1)` | `(false, 0)` |
| The tests of Task 1 with a PasswordBox, Ctrl+Left | `(false, 1)` | `(true, 1)` |
| `an_accelerator_runs_in_place_of_a_control_with_a_text_box`, NumberBox, Ctrl+Up | `"8"` | `"1 23"` |
| The same without the check in AutoSuggestBox, Ctrl+Enter | `(4, 7.0, 1, 1)` | `(4, 7.0, 0, 1)` |
| The same without the check in ComboBox, Ctrl+Enter | `(4, 7.0, 0, -1)` | `(4, 7.0, 0, 1)` |

Task 3.

| Test | Before (`left`) | Wanted (`right`) |
| --- | --- | --- |
| `an_access_key_clicks_a_button_and_leaves_the_focus`: events, clicks | 2 events, 0 clicks | 1 event, 1 click |
| `a_handled_access_key_does_not_click`: events | 2 | 1 |
| `an_access_key_toggles_selects_and_opens`: CheckBox | `Some(false)` | `Some(true)` |
| The click handler test: clicks | 0 | 1 |
| With the default action, without the change for key up: clicks | 2 | 1 |
| `an_access_key_does_not_click_a_button_that_nobody_can_press`: parent hidden in display mode | 1 | 0 |

The other cases of the last test (disabled, hidden, removed, in a disabled control) were green at once: the scope of the access keys already leaves these elements out.

## Size

`cargo xtask size`: 6,959,104 bytes before and after, so 0 more against the limit of 6 KB. `max_bytes` is 7,119,974, 160,870 are left. The binary was built again for this. The number says little: the measured app `hello` contains no text box, and each section of the file is rounded up to 512 bytes.

## Checks

All on 22a935c0.

- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo test --workspace --no-fail-fast`: 325 test binaries, 6120 passed, 0 failed, 1 ignored. Of these: access_keys 30, flyouts 43, keyboard_accelerators 42, text_input 281, text_input_fluent 13.
- `cargo xtask port-status` with this log, for phases 1 to 9: exit 0. `stub-gate`, `core-purity`, `skia-gate`: exit 0.
- `cargo xtask image-diff --all`: 83 references, 0 failed, 1 more not rendered in this run, as before. The eight TextInput cases differ in 1, 39, 1, 0, 39, 1, 39 and 1 pixels, the same as after 14-04.
- Browser, last and with nothing changed in between: the Adapter build exit 0, `browser_metrics` 3 passed, `INPUT-FONTS_OK assertions=300`. The scenario presses no access key and no accelerator in a text box.

## Deviations from Plan

### Where the plan and the code did not agree

**1. The search stops at a ContentDialog.** The plan does not name this case. Accelerators behind a modal dialog do not run on the key route (a ported upstream test), so they do not run from a text box in the dialog either.

**2. A mark on the event.** The plan's box asks for an accelerator itself. One on the box has already run by then, so `KeyRoutedEventArgs` carries a private flag. NumberBox, AutoSuggestBox and ComboBox needed it as well.

**3. The element without an action.** The plan says that the test `unhandled_invoked_focuses_focusable_element_without_peer` uses an element that has an action now. It uses a ContentControl, which has none. Only its name and message changed, not its expectation.

**4. "Closes its window"** is tested by taking the content of the window away, not with `Window::close`.

### Auto-fixed issues

**1. [Rule 1 - Bug] One Alt with a letter counted twice**
- **Issue:** The Win32 and the browser host send a key up without the was-down flag. When the letter came up before Alt, this was a second hotkey. Until now it raised `AccessKeyInvoked` a second time; with this plan it would click twice, and a CheckBox would end as it began.
- **Fix:** The access keys treat a key up as was-down, as WinUI does (KeyboardInputProcessor.cpp:245-253). One line in `mode_container.rs`, which is not in the file list of the task. Apps now get `AccessKeyInvoked` once.
- **Commit:** 547ebc61

**2. [Rule 2 - T-14-20] A Button in a hidden panel was clicked**
- **Issue:** A panel that is hidden while the access keys are shown leaves its Buttons in the scope.
- **Fix:** The default action needs visible ancestors. By its code WinUI has no such check; `tracking/deviations/14-07-access-key-in-hidden-panel.md` says so.
- **Commit:** 0fdfc270

## Known limits

- That WinUI runs an accelerator before the text box is an assumption. It is written down as one in `tracking/deviations/14-07-accelerator-before-text-box.md`, with what an app sees of it.
- `ProcessKeyboardAccelerators` handlers and `KeyDown` handlers between the text box and the owner of the accelerator are not asked first.
- Up and Down of an editable ComboBox go to its list before the accelerator.
- An accelerator on the box itself that also has the box as its scope, and whose handler leaves the key unhandled, still runs twice, as before the plan. This was read in the code, not measured.
- In `deferred-items.md`: `WasKeyDown` that an app reads on a key up; the access key of a Hyperlink, which does nothing; the access key of a Button behind an open ContentDialog, which clicks it, as WinUI's code reads.

## Prohibitions

- Letters of a password reach no accelerator (T-14-21): `letters_and_digits_of_a_password_run_no_accelerator`.
- A disabled, hidden or removed control is not run by a key (T-14-20): tests in access_keys.rs and `an_accelerator_that_does_not_apply_leaves_the_key_to_the_box`.
- A handler may remove the box or the Button (T-14-22): `a_handler_can_change_the_tree_the_focus_or_the_collection`, `a_click_handler_can_change_the_tree_or_the_focus`.
- No package was added (T-14-SC): Cargo.lock is unchanged.

## For the owner's check in 14-09

- An app accelerator on Ctrl+Left, Ctrl+Home, Ctrl+Back, Ctrl+Delete and Ctrl+Enter, with the focus in a TextBox and in a PasswordBox: it runs once and the text and the caret stay. Without one, the keys edit as before.
- Ctrl+A, C, X, V, Y and Z still edit, also when the app has an accelerator on them.
- Alt with the key of a Button, a CheckBox and a ComboBox, once with the letter released first and once held down for a while: one click, one toggle, and the list opens and stays open.
- Alt alone and then the letter: the same.
- A question to answer: should the access key of a Button behind an open ContentDialog click it?

## Self-Check: PASSED

All files of the list exist, the old deviation is gone, and the eight commits are in the branch.
