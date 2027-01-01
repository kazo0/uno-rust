---
phase: 13-touch-and-scrolling
plan: 02
subsystem: controls
tags: [button, touch, pen, mouse, click, pointer-capture, repeat-button]

requires: []
provides:
  - "ButtonBase::OnPointerMoved: while a pointer holds a button, IsPressed is whether it is over the button"
  - "A table test over the six controls of the button base, and cases for four kinds of items"
affects: [13-09, 13-10, 14]

actuals:
  tokens: 9493
  tasks: 2
  commits: 4
  plan_head_before: 7ef8f25f42137de99e0cc8d299aacd9dc1e3340f
  plan_head_after: 698a354ff507852cd1ed9c073242088bb80e3322

tech-stack:
  added: []
  patterns:
    - "A test that lets go outside sends a move first and ends with a press that does click or choose, so it cannot pass on a dead fixture"

key-files:
  created: []
  modified:
    - crates/uno-element/src/button.rs
    - crates/uno-element/tests/button.rs
    - crates/uno-element/tests/buttons.rs
    - crates/uno-element/tests/scroll_primitives.rs
    - crates/uno-host-wasm/tests/input.rs
    - tools/wasm/scenarios/input-fonts.mjs
    - tracking/deviations/06-09-minimal-button.md

key-decisions:
  - "The handler stands only in the shared list of create_with_handlers; RepeatButton keeps its own list without it"
  - "A key up leaves IsPressed alone while the pointer is down, as in WinUI; the next move decides"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "A Button that is let go outside does not click, by mouse, finger and pen; back over it, it does"
    requirement: TREE-13
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/button.rs#let_go_outside_does_not_click"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/button.rs#a_press_that_comes_back_clicks_once"
        status: pass
      - kind: e2e
        ref: "tools/wasm/test.mjs input-fonts --case routing"
        status: pass
    human_judgment: false
  - id: D2
    description: "The six other controls of the base behave the same, without code of their own"
    requirement: TREE-13
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/buttons.rs#no_control_of_the_base_clicks_or_toggles_when_let_go_outside"
        status: pass
    human_judgment: false
  - id: D3
    description: "RepeatButton and the items of ListBox, ListView, ComboBox and MenuFlyout stay as they were"
    requirement: TREE-13
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_primitives.rs#a_held_repeat_button_repeats_again_when_the_pointer_comes_back"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/buttons.rs#a_list_box_item_let_go_outside_is_not_chosen"
        status: pass
    human_judgment: false
  - id: D4
    description: "A real finger and a real pen that slide off a button"
    verification: []
    human_judgment: true
    rationale: "All pointers here are made by tests; the browser run used a mouse from the test driver"

duration: 75min
completed: 2026-12-31
status: complete
---

# Phase 13 Plan 02: A click can be taken back Summary

**Press a button, slide off and let go: nothing happens, by mouse, finger and pen. The pressed look ends as soon as the pointer leaves, and comes back with it. It is one handler in the shared base, `ButtonBase::OnPointerMoved` of WinUI, so the six other controls of the base have it without code of their own. RepeatButton stays out, as in WinUI.**

## Commits

| Commit | What |
| --- | --- |
| `5b31a6ba` | Task 1, red |
| `0760a7f9` | Task 1, green |
| `72072476` | One more case: a press that lost its capture |
| `698a354f` | Task 2: the controls, the items, RepeatButton, the browser boundary, the deviation record |

## Red runs

On the sources of `7ef8f25f`, with only the tests added:

| Test | Message |
| --- | --- |
| `let_go_outside_does_not_click` | `Mouse: the pointer has left the button` |
| `let_go_outside_does_not_click_by_finger` | `Touch: the pointer has left the button` |
| `let_go_outside_does_not_click_by_pen` | `Pen: the pointer has left the button` |
| `a_press_that_comes_back_clicks_once` | `Touch` (still pressed outside) |
| `a_held_pointer_counts_as_inside_up_to_the_tolerance` | `left: 0.06 px outside` |
| `click_mode_press_clicks_once_wherever_it_is_let_go` | left true, right false (`IsPressed` outside) |
| `a_held_key_keeps_the_button_pressed_when_the_pointer_leaves` | `key 32: now the pointer decides` |
| `no_control_of_the_base_clicks_or_toggles_when_let_go_outside` | all six controls, all three devices, for example `ToggleButton by Mouse: pressed outside true, then ["checked", "click"]` |
| `capture_survives_an_outside_drag_and_releases_without_a_click` | `let go outside the button`, left 1, right 0 |
| browser, case `routing` | `FAIL routing.raster@1.natural.capture.outside_release_does_not_click 3 -> 4` |

Green before and after, as the plan says:

- **RepeatButton.** `a_held_repeat_button_repeats_again_when_the_pointer_comes_back` counts the same clicks before and after Task 1: 5 after 400 ms over the button, 5 after 600 ms outside, 9 after 400 ms back over it, 9 after the release outside. When the pointer comes back, the first repeat waits for `Delay` again. `repeat_button.rs` did not change.
- **Items.** Each of the four kinds was let go over nothing and over the item beside it, by mouse, finger and pen: 24 cases, and none chose anything before or after. In each case the next press on the same item did choose it.
- `ClickMode.Hover`, the disabled button, the unhandled move and the pan in a ScrollViewer.

## What the tests notice

One rule at a time was taken out of the handler:

- A test fails without the key guard, the capture guard, the tolerance or the mapping into the button, and when the event is marked as handled. The case for the capture was added because of this check.
- No test notices three guards: enabled, not Hover, left button down. A disabled button gets no moves, Hover does the same by enter and exit, and the button cannot be captured without a press. The guards stay, because WinUI has them.

## Checks

On `698a354f`:

| Check | Result |
| --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --no-fail-fast` | exit 0; 326 results, 6238 passed, 0 failed, 1 ignored (a documentation example), 1 skipped |
| `cargo test -p uno-theme-fluent --features compiled` | 506 passed, 0 failed |
| `cargo test -p catalog --features compiled` | 110 passed, 0 failed |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| `node tools/wasm/test.mjs input-fonts --case routing` | `INPUT-FONTS_OK assertions=183`; the click count is the same after the drag outside in all 8 layouts |
| `cargo xtask image-diff --all` | 83 goldens, 0 failed |
| Pictures byte for byte against those of `7ef8f25f` | 84 and 65 (compiled) files, all the same |
| Compiled catalog against the loader | pass |
| `stub-gate`, `core-purity`, `skia-gate`, `size-report --check` | exit 0 each |
| `cargo xtask size` | 6965760 of 7119974 bytes; before 6965248, so 512 bytes more |
| `cargo check -p uno-element --target wasm32-unknown-emscripten` | exit 0 |
| Goldens, size budget, `Cargo.lock`, the scrolling folder | no change |

Skipped: `synthetic_touch_and_pen_streams_arrive_as_input_events` in crates/uno-host-win32. It takes the focus of the desktop here and is fixed on another branch.

## Deviations from Plan

None in the code. No file outside the plan's list changed, and no expectation of an upstream test changed.

**"IsPressed stays true until Space is up" is not exact.** In WinUI the key up does not touch `IsPressed` while the pointer is down (ButtonBaseKeyProcess.h). So the button stays pressed until the next move of the pointer, and that move decides. The test expects that.

## Notes for the other plans

- **13-09:**
  - A check with an injected finger must send a move to the outside before the release. The release itself looks only at `IsPressed`, as in WinUI, so a press and a release outside without a move between them still clicks (read in the code, not tested).
  - In a ScrollViewer that can pan, slide sideways on a page that scrolls up and down. Otherwise the pan takes the finger, and the click is lost for that reason.
- **13-10, what the owner should see and feel:**
  - Press a button and slide off while holding: it looks as at rest at once. Let go: nothing happens. Slide back while holding: it looks pressed again, and letting go clicks once.
  - The same with CheckBox, RadioButton, ToggleButton and the buttons of a command bar.
  - The arrows of a scroll bar are RepeatButtons, with the mouse: held and slid off they stop, back over them they go on after a short wait. Their pressed look stays while the pointer is outside; that is WinUI's rule and no fault.
- **Phase 14:** run `cargo test -p uno-element --test button --test buttons` again after its merge, with its access key tests. The click path did not change.

## Not proven here

- A real finger, a real pen and a touch screen. The browser run used a mouse of the test driver in a headless browser.
- The Windows host with a real window; only the core behind it was tested.
- macOS, Linux and arm64: only CI can show it.
- The pending click of `GestureFollowing::RightTapped` is still not ported (`tracking/deviations/06-09-minimal-button.md`).

## Self-Check: PASSED

The commits are in the branch, the files are there, no stub is left in them, and every command of both tasks passed on `698a354f`. `port-status --check` passed again with this summary in place.
