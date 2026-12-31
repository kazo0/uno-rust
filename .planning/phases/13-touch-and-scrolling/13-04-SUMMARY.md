---
phase: 13-touch-and-scrolling
plan: 04
subsystem: input
tags: [touch, multi-touch, pinch, direct-manipulation, manipulation-mode, gesture-recognizer]

requires:
  - phase: 13-01
    provides: "scroll_by_pixels, which the pan of the tests goes through"
provides:
  - "A direct manipulation with up to two fingers: one centre, one pan, one scale"
  - "pointer_count, pointer_distance, previous_position in DmDeltaArgs; timestamp_us in DmCompletedArgs"
  - "GestureRecognizer::set_starts_at_once; scales of a pinch that are finite and above 0 while fingers are down"
  - "HeadlessHost::finger_with_id"
  - "WinUI's rule that an element without the System bit keeps its fingers"
affects: [13-06, 13-07, 13-08, 13-09, 13-10]

actuals:
  tokens: 33618
  tasks: 3
  commits: 8
  plan_head_before: b3aee3a8a6bb522adeb609018940dd3e46eada89
  plan_head_after: b56ffde971130bd8052d93a704c21f27ca78a896

tech-stack:
  added: []
  patterns:
    - "Each change of the number of fingers takes a new recogniser from the present places; no handler hears of it"

key-files:
  created: []
  modified:
    - crates/uno-input/src/manipulation.rs
    - crates/uno-input/src/gesture_recognizer.rs
    - crates/uno-input/src/inertia_processor.rs
    - crates/uno-input/tests/manipulation.rs
    - crates/uno-element/src/direct_manipulation.rs
    - crates/uno-element/src/direct_manipulation/direct_manipulation_collection.rs
    - crates/uno-element/tests/direct_manipulation.rs
    - crates/uno-element/tests/manipulations.rs
    - crates/uno-host-headless/src/input.rs
    - crates/uno-host-headless/tests/input_pointer.rs
    - tracking/deviations/05-05-manipulation-inertia-follows-uno.md
    - tracking/deviations/07-13-managed-direct-manipulation-follows-uno.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.Manipulations.cs.json
    - .planning/phases/13-touch-and-scrolling/deferred-items.md

key-decisions:
  - "Fingers that meet hold the last scale in the direct manipulation layer only; an element's recogniser still goes to 0, because the ported test manipulation_mixed asks for it"
  - "A finger that joins a running pan does not route its press; the element under it gets PointerCanceled only"
  - "No finger joins one for which the host reported PointerCaptureLost, until that one moves"
  - "A press that stops a coast and that no handler claims is swallowed until it lifts"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "Two fingers with the same innermost area are one manipulation with one scale, centre and pan"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/direct_manipulation.rs#two_fingers_are_one_manipulation"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/direct_manipulation.rs#a_second_finger_in_a_long_pan_makes_no_jump"
        status: pass
    human_judgment: false
  - id: D2
    description: "Overlapping taps click both buttons; no finger of a manipulation clicks"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/direct_manipulation.rs#overlapping_taps_click_both_buttons"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/direct_manipulation.rs#no_finger_of_a_manipulation_clicks"
        status: pass
    human_judgment: false
  - id: D3
    description: "An element without the System bit keeps its fingers; the upstream pinch test passes"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/manipulations.rs#when_pinch_on_scale_grid_inside_scroll_viewer_then_manipulation_does_not_complete_prematurely"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/manipulations.rs#an_element_without_system_mode_keeps_its_finger"
        status: pass
    human_judgment: false
  - id: D4
    description: "Two real fingers on a touch screen, and the order of the messages that Windows sends for them"
    verification: []
    human_judgment: true
    rationale: "All fingers here are made by tests; no real touch screen was used"

duration: 65min
completed: 2026-12-31
status: complete
---

# Phase 13 Plan 04: Two fingers are one gesture Summary

**Two fingers on a scroll area reach its handler as one manipulation with a centre, a pan and a scale. A second finger alone starts nothing, so two overlapping taps still click. When one finger lifts, the other pans on. An element without the System mode keeps its fingers, as in WinUI.**

## Commits

| Commit | What |
| --- | --- |
| `58ec8c4c` | Task 1, red |
| `c342bea2` | Task 1, green |
| `c7c72306` | Task 2, red |
| `2c366547` | Task 2, green, and the deviation record |
| `e7cfb739` | Task 3, red |
| `f8ae8fb9` | Task 3, green, and the disposition of the upstream test |
| `163a51dc` | First version of this summary |
| `b56ffde9` | Two more asserts in `two_fingers_are_one_manipulation`, and the scale rule in the record of the recogniser |

## Open: the coast after two fingers has a wrong speed

**Plan 13-06 should fix this first.** The speed tracker of the presenter gets `position`. That is the centre with two fingers and the finger with one, so the change looks to it like a fast movement. The deltas are right; only the coast after the last finger is wrong. Measured on a ScrollViewer with inertia, both fingers going up 4 px every 8 ms, the second one lifted 32 ms before the first:

| Second finger | Coast |
| --- | --- |
| none | 85 px |
| 60 px below the first | 644 px |
| 60 px above the first | 44 px the other way |

The presenter was closed for this plan. Clearing the tracker in `dm_on_delta` when `pointer_count` changes should end it; that was not tried. The point is in `deferred-items.md`. The old code was not measured for comparison.

## One rule of the plan could not be built as written

The plan asks for scale 1 when either distance is below one pixel, and for every scale to be above 0. Two upstream sources ask for something else, and no upstream expectation was changed:

- **`manipulation_mixed`** (ported, Uno's `Manipulation_Mixed`) lets two fingers meet and expects the delta scale 0 and the cumulative scale 0.
- **The recording `tests/oracle/gesture/pinch-in.json`** has negative scales in the coast of a pinch, for example -3.398.

So the rule is:

| Case | Scale |
| --- | --- |
| The fingers began less than one pixel apart | 1, for every recogniser |
| They meet later, `reports_unquantized_deltas` on (the direct manipulation layer) | the last scale is held, and goes on when they part: no jump |
| They meet later, switch off (elements of an app) | 0 as in Uno; afterwards the deltas are 1 instead of infinity |
| A coast | as Uno; it can be 0 or negative |

**There is no helper `safe_scale`**, which the artifact list of the plan and T-13-09 name. The mitigation is one guard at each of the two divisions in `manipulation.rs`, because they need different conditions, and one in `inertia_processor.rs`. The truth "every scale is above 0" holds for the direct manipulation layer while fingers are down, not for the recogniser of an element.

## Acceptance criteria

| Criterion | Evidence |
| --- | --- |
| Task 1: the oracle tests did not change, only added lines | `git diff f510f5fe -- crates/uno-input/tests` has no removed line; 16 oracle, 49 recogniser and 61 manipulation tests pass, `manipulation_begin_multi_pointer` among them |
| Task 2: each case of the behaviour list is a test | 27 new tests in `tests/direct_manipulation.rs`. "A finger on a coasting list" is the existing `second_press_cancels_running_inertia` |
| Task 2: no test of today changed its expectation | the only removed lines in that file are imports |
| Task 3: the numbers are those of the upstream file | 300, 600, ids 101 and 102, ±20, 60 stages, 25, 3, 2 and 1 px, 5 steps, 0.1 |
| Task 3: `cancel_direct_manipulations` and `conflicts_with` did not change | not in the diff |
| No golden, budget, lock or scrolling file changed | `git diff --stat b3aee3a8 -- tests/golden size-budget.toml Cargo.lock crates/uno-element/src/scrolling crates/uno-element/src/input_manager.rs` is empty |

## Red runs

| Task | Test | Message |
| --- | --- | --- |
| 1 | `fingers_on_one_point_give_scale_one` | left `[(NaN, inf)]`, right `[(1.0, 1.0)]` |
| 1 | `fingers_that_meet_and_part_make_no_jump` | `100 px, 0 px, 100 px: delta 0, cumulative 0` |
| 2 | `two_fingers_are_one_manipulation` | `from 110 px apart to 220 px: moved and scaled by (55.0, 0.0, 1.0), expected (0.0, 0.0, 2.0)` |
| 2 | `a_slow_pinch_starts_by_the_distance_between_the_fingers` | `5 px each are 10 px of distance: both pointers are cancelled`, left 0, right 2 |
| 3 | the upstream pinch test | `ManipulationCompleted while both fingers are still pressed` |
| 3 | `an_element_without_system_mode_keeps_its_finger` | `mode Some(0), finger at (25.0, 45.0)`, left 30.0, right 0.0 |

A third red test of Task 1, `a_coasting_scale_never_reaches_zero`, was removed again: it contradicted the recording above. The other tests of Task 2 were written after the code. To see that they notice a fault, one rule at a time was taken out:

- A test failed for twelve of them: the control under the new finger, the dragged control of the first, the innermost handler, holding back, the lost finger, touch only, the rails, the third finger, the promotion of the held finger, the id pressed twice, the last movement of a release, and the swallowed first finger (after an assertion was added for it).
- No test noticed two. The clean-up of a cancelled manipulation only frees memory. The long press that a joining, unrouted finger stops has no test.

## Checks

All on `f8ae8fb9`. After it only two asserts of a test and a record changed (`b56ffde9`); there `cargo test -p uno-element --test direct_manipulation` (34 passed), clippy of uno-element and `port-status --check` ran again.

| Check | Result |
| --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --no-fail-fast` | exit 0; 325 results, 6153 passed, 0 failed, 1 ignored (6117 before) |
| `cargo test -p uno-theme-fluent --features compiled` | 496 passed, 0 failed |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| `cargo xtask image-diff --all` | 83 pictures, 0 failed |
| `stub-gate`, `core-purity`, `skia-gate` | exit 0 each |
| `cargo xtask size` | 6,951,424 bytes before, 6,955,520 after (+4,096); limit 7,119,974 |
| `cargo check -p uno-element --target wasm32-unknown-emscripten` | exit 0; compiled only, not run in a browser |

## Deviations from Plan

**1. [Rule 1 - Bug] The scale rule**, as described above. Commit `c342bea2`.

**2. One more file: `inertia_processor.rs`.** The coast of a scale divides by the first distance too. It now does so from one pixel on, not from any value above 0. Commit `c342bea2`.

**3. [Rule 1 - Bug] A manipulation that was cancelled before it started stayed in the list.** It then caught the next press with the same id. It ends now with its last finger. Commit `2c366547`.

**4. [Rule 2] A finger that the host lost.** After `PointerCaptureLost` no other finger joins it until it moves again. Without that, a finger whose release never comes would turn every later finger into a pinch. The manipulation is not ended, because on Windows our own release of a capture may give the same message. Commit `2c366547`.

**5. [Rule 1 - Bug] A press that stops a coast and that nobody claims** is swallowed until it lifts. Before, its moves and its release still went to the elements. A Slider on a coasting page is such a case since Task 3. Commit `2c366547`.

**6. The rails are off for two fingers too**, not only for the one that is left: the start with two has no direction either. Commit `2c366547`.

**7. A finger that joins a running pan** gets PointerCanceled on the element under it without a PointerPressed before. The plan asks for the cancel; the press is not routed, so that nothing reacts to it. Commit `2c366547`.

The knowing differences to Uno and WinUI are in the line `update-13-04:` of `tracking/deviations/07-13-managed-direct-manipulation-follows-uno.md` and of `05-05-manipulation-inertia-follows-uno.md`.

## Notes for the other plans

- **13-06:**
  - The wrong coast above.
  - `previous_position` is the centre before the movement and is the same for every handler. `position` and `previous_position` jump when `pointer_count` changes; the deltas do not.
  - The scale of a delta that is not inertial is finite and above 0. While the fingers are less than one pixel apart it is 1.
  - The old pinch branch of `dm_on_delta` is now reachable with two fingers and is wrong: a pan with two fingers drifts when ZoomMode is Enabled.
  - `ScrollViewer.ZoomMode` is Enabled by default, and only the style sets Disabled. A test without the style must set it.
  - `accepted_manipulation_modes` gives nothing when there is nothing to pan. So content that fits into the view cannot be pinched.
- **13-07:**
  - An inertial delta can have a scale of 0 or below (Uno's recording). Check it before it reaches a zoom.
  - A pinch whose fingers lift one after the other has no scale inertia: the last finger is alone in a new recogniser.
  - `DmCompletedArgs::timestamp_us` is the time of the last input, not of the last frame.
- **13-09:**
  - `host.finger_with_id(id)` beside `host.finger()`, which has the id 42.
  - A pinch needs the start distance first: 10 px by one finger on a claimed axis, or 10 px of distance. That part is not made up for.
- **13-10:**
  - To try with real fingers: two taps that overlap, a pinch where one finger rests, one finger that lifts first, and a second finger on a page that already pans.
  - The Windows host calls `ReleaseCapture` when a pan takes the finger from a control, and maps `WM_POINTERCAPTURECHANGED` to `PointerCaptureLost`. Whether Windows sends that message for a finger then is not known. If it does and the first finger rests, a second one does not join until the first moves.

## Not proven here

- No finger on a real touch screen, and no run in a browser.
- macOS, Linux and arm64: only CI can show it.
- The rule for elements without the System bit is not in the chaining of the release, which goes from ScrollViewer to ScrollViewer in the scrolling folder. The last movement of a release with inertia can still reach an outer area across such an element. This was read, not tested.

## Self-Check: PASSED

The commits are in the branch, the files are there, no stub is left in them, and every command of the three tasks passed on `f8ae8fb9` (what changed after it is named under Checks); the tests that the plan names were read out of the log of the whole run.
