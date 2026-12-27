---
phase: 11-popup-event-and-lost-edit-fixes
plan: 02
status: complete
subsystem: ui
tags: [context-menu, routed-events, gestures, touch, keyboard, flyout, listview]
requires: []
provides:
  - ContextRequested for right-click, pen barrel, touch hold, Shift+F10, menu key, GamepadMenu and the automation peer
  - ContextFlyout of any element, opened on the element or its nearest ancestor that has one
  - ContextCanceled, and the drag that closes a menu after a hold
  - ContextRequestedEventArgs with try_get_position
affects: [11-06, catalog, uno-capi]
actuals:
  tokens: 24189
  tasks: 3
  commits: 6
  plan_head_before: 9c615651031894620db5977c30dd0cd8d6eea689
  plan_head_after: 261fc1634b364362cf2ffc68474a1429a89502e5
tech-stack:
  added: []
  patterns: [class handler inside the bubbling loop of one event, one weakly held delayed request]
key-files:
  created:
    - crates/uno-element/src/context_menu_processor.rs
    - crates/uno-element/tests/context_requested.rs
  modified:
    - crates/uno-element/src/gesture_events.rs
    - crates/uno-element/src/gesture_input.rs
    - crates/uno-element/src/keyboard.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/direct_manipulation.rs
    - crates/uno-element/src/pointer_input.rs
    - crates/uno-element/src/selectors/selector_item.rs
    - crates/uno-element/src/automation/framework_element_automation_peer.rs
    - crates/uno-element/src/text_editing/text_box.rs
    - crates/uno-element/src/text_editing/password_box.rs
    - crates/uno-element/src/text_editing/text_selection.rs
    - tracking/deviations/07-01-automation-context-requested.md
key-decisions:
  - try_get_position returns None for a request without a point, instead of WinUI's (-1, -1).
  - With a menu open, a drag anywhere closes the menu and raises no ContextCanceled, as in WinUI; the plan's text described Uno.
  - A canceled hold (the finger moved out of tap range) ends the context request, where WinUI waits for a capture change.
  - Only a touch hold asks at the hold; a held pen asks once, at its release, as in Uno.
requirements-completed: [CTRL-01, CTRL-02]
duration: 40min
completed: 2026-12-27
---

# Phase 11 Plan 02: Context requests Summary

**Every WinUI trigger raises `ContextRequested` once and opens the `ContextFlyout` of the element or its nearest ancestor. The touch hold, its 500 ms wait and `ContextCanceled` are ported too.**

## What changed

- **Task 1, `3068fb0c`:** the mouse and the pen raise the request after `RightTapped`, also when that was handled. Shift+F10, the menu key and GamepadMenu raise it on the element that had the focus before the preview events.
- **Task 2, `7142ae43`:** each element on the route shows its flyout before its own handlers run. TextBox, PasswordBox and TextBlock lost their own `RightTapped` subscriptions and use this route. The automation peer raises the request after `RightTapped`. Deviation 07-01 is resolved.
- **Task 3, `977149f8`:** a touch hold raises the request at once, or 500 ms later where a ScrollViewer, a draggable ListView or `CanDrag` can take the finger. A ListViewItem or GridViewItem without a flyout opens the one of its list, with the item as target.

- **After Task 3, `261fc163`:** a finger that the host takes away (`WM_POINTERCAPTURECHANGED`) no longer holds.

No borrow is held while handlers or `show_at` run. The delayed request holds only weak references.

## Tests that failed first (D-04)

`tests/context_requested.rs` is new and has 42 tests.

| Task | Failed before the code | Reason |
| --- | --- | --- |
| 1 | 11 of 13 | No event: `left: []` or `["released", "right_tapped"]`. The other two assert that nothing is raised. |
| 2 | 7 of 12 new tests | No flyout opened, the point was `(0, 0)`, or the peer raised only `right_tapped`. The menu of the text controls was not red: the old subscriptions still opened it, so those tests guard the move. |
| 3, nothing ported | 7 of 13 | No request, no `ContextCanceled`, or the list was the flyout target instead of the item. An eighth, `a_hold_on_a_button_does_not_click_it`, failed on its own touch flags at that point, so it was never red for its reason. |
| 3, request raised but never stopped | `the_delayed_request_stops_when_the_hold_ends`, `a_press_that_stops_a_fling_...`, `an_element_removed_during_the_delay_...` | The request came anyway (`left: 1, right: 0`). |
| 3, capture lost | `a_finger_that_the_host_takes_away_does_not_hold` and one case of `the_delayed_request_stops_when_the_hold_ends` | The request came after the host took the finger (`left: 1, right: 0`). |
| 3, without `direct_manipulation.rs` | The pan, fling and "in a scroller" cases of 4 tests | A pan and a press that stops a fling never reached the gestures. |

Written after the code, so never red on their own: `a_hold_opens_the_menu_of_a_text_control_once`, `a_pen_hold_asks_once` and `a_drag_of_a_captured_finger_raises_no_context_canceled`. The last one fails when the capture check is removed. `a_page_removed_during_the_delay_is_released_and_hears_nothing` passed from the first version, which already used weak references. Tests that only expect nothing passed at the start too, such as the plain left click, plain F10, and the drag without an answered hold.

No existing test was changed.

## Commands

| Command | Result |
| --- | --- |
| `cargo test -p uno-element` | 100 result lines, 3057 passed, 0 failed, 1 ignored |
| Task 1 verify set | access_keys 24, context_requested 13, gestures 25, keyboard 15, keyboard_accelerators 41, text_block 71, text_input 183 |
| Task 2 verify set | automation 72, context_requested 25, gestures 25, keyboard 15, text_block 71, text_input 183 |
| Task 3 verify set | context_requested 38 (42 at the end), direct_manipulation 7, gestures 25, manipulations 13, pointer 20, scroll_viewer 58, selectors 56 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | exit 0 each |
| `cargo test -p catalog --test compiled_popups --test catalog_pages --test catalog_focus --test catalog_a11y` | 44 passed |
| `cargo test -p uno-capi` | 66 passed |
| `cargo test -p uno-theme-fluent --test keyboard_accelerator_pages` | 4 passed |

Not run here: the full workspace suite, the catalog goldens and `port-status`. `Cargo.lock` did not change. The repo is not rustfmt-clean, so only the two new files were formatted.

## Deviations from Plan

**1. [Rule 3 - Blocking] `crates/uno-element/src/direct_manipulation.rs` changed (9 lines, not in the plan's files, in no other wave 1 plan).**
A pan takes the finger over without telling the gesture recognisers, so the hold and its request stayed alive during the pan. `steal_pointer` now cancels the gestures of that finger, as Uno does. A press that only stops a fling now stops the delayed request. Side effect: an element with a `ManipulationMode` inside a scroller now also gets the end of its manipulation when a pan starts. In `977149f8`.

**2. The plan's line "dragging the finger in the page raises ContextCanceled" does not hold while a menu is open.**
In WinUI an open menu puts its light-dismiss layer under the finger, so the drag closes the menu and raises nothing (`PointerInputProcessor.cpp:473-497`). `ContextCanceled` comes when the app answered the request itself. D-02 makes WinUI the source, so the port does that. Both cases have a test, and a popup of the page that is not light-dismiss stays open.

**3. [Rule 1 - Bug] `crates/uno-element/src/pointer_input.rs` changed (3 lines, not in the plan's files, in no other wave 1 plan).**
A capture loss reported by the host only released the capture. The hold went on and opened a flyout without a finger. It now cancels the gestures of that pointer, as WinUI ends the wait there (`PointerInputProcessor.cpp:430-438`). In `261fc163`.

**4. A finger that moves out of tap range ends the request.** WinUI waits for a canceled pointer or a capture change. The port uses the canceled hold for both effects: it stops the delayed request, and after an answered hold it closes the menu or raises `ContextCanceled`. Uno does the same for the second effect.

**5. One delayed request per thread, not per window.** Only fingers on two windows at the same time see the difference. Marked with a `ponytail:` comment.

## Left open

- **A flyout whose target is removed between `ShowAt` and `Opened` stays open.** `flyout_base.rs::on_element_leaving` only knows flyouts that raised `Opened`, which happens at the next layout. This was so before this plan, and the file belongs to 11-01, so it is not fixed. An app hits it by removing the element in its own `ContextRequested` handler. The next click dismisses the flyout, which a test covers.
- **A held pen without its button asks at its release, not at the hold.** WinUI's hold branch has no check for the device, and Uno limits it to touch. Its release already raises `RightTapped` and one request here, so asking at the hold too could ask twice. What WinUI does with a real pen was not checked.
- The upstream test trackers are for 11-06.
- STATE.md, ROADMAP.md and REQUIREMENTS.md are for the orchestrator.

## Self-Check: PASSED

The two created files exist, and `3068fb0c`, `7142ae43`, `977149f8` and `261fc163` are ancestors of HEAD.
