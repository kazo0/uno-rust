---
phase: 05-input-focus-gestures-and-popups
plan: 04
subsystem: input
tags: [pointer, window-input, hit-testing, routed-events, abi-05, tree-04, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "hit_test (05-01), InputEvent/HostServices/RoutedEventArgs payload (05-02)"
provides:
  - "uno_element::window_input(root, &InputEvent) -> Result<InputResult, InputError> with validation and a per-root nested-event queue"
  - "pointer state machine: over-chain diff, Entered/Exited leaf-first, Moved/Pressed/Released/WheelChanged/Canceled bubbling, touch exit after release"
  - "Pointer, PointerPoint, PointerPointProperties, PointerRoutedEventArgs with transform-mapped GetCurrentPoint"
  - "ContentRoot::{host_window, set_host_window, is_activated} and per-root input-state cell"
  - "Given_InputManager.cs inventory (28 rows, 3 ported) and 20-test pointer suite"
affects: [05-06 capture and cursor, 05-10 gestures, 05-13 keyboard, 05-14 text input, 05-08 C ABI window_input]

actuals:
  tokens: 21642
  tasks: 3
  commits: 3
  plan_head_before: 06838969731cb7b511d19e554cd4c96da4d9a207
  plan_head_after: 33ea95239e0572aa01374b58055a8f252a5b107a

tech-stack:
  added: []
  patterns:
    - "Per-root input state cell: pointer map + nested-event queue + activation, borrowed only in short scopes (ADR 0003)"
    - "Re-entrant window_input copies the event (owned text/clauses) into the queue and drains in order after the current dispatch"
    - "Over chain stored as Weak references, snapshotted and re-validated (is_live + hit-test gate on element and ancestors) before each raise"
    - "Entered/Exited raised directly per chain element (WinUI EventManager::Raise); Pressed/Moved/Released/Wheel/Canceled bubble via raise_routed_event"

key-files:
  created:
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/pointer_input.rs
    - crates/uno-element/src/pointer.rs
    - crates/uno-element/tests/pointer.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs.json
  modified:
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/hit_test.rs
    - crates/uno-element/tests/support/mod.rs

key-decisions:
  - "PointerEntered/PointerExited are raised directly on each element of the over chain leaf-first (WinUI ProcessPointerEnterLeave passes 3-4), so a shared ancestor receives neither; Pressed/Moved/Released/WheelChanged/Canceled bubble from the hit element"
  - "window_input queues a re-entrant event per root and dispatches it after the current event completes, returning handled=false for the queued call; the outer call returns the outer event's handled"
  - "A touch pointer raises PointerReleased on the hit element, then PointerExited on the old over chain leaf-first and drops its state; mouse and pen stay over after release"
  - "can_receive checks is_live plus the hit-test gate on the element and every ancestor, because WinUI IsEnabled/IsHitTestVisible inherit down the tree while the port evaluates them per element"
  - "get_intermediate_points returns the single delivered sample (the host contract delivers one point per event; edge-probe assumption)"

patterns-established:
  - "Pointer events carry PointerRoutedEventArgs in the RoutedEventArgs type-erased payload slot"
  - "Stateful input handlers: snapshot state out of the root cell, drop the borrow, raise, then re-validate elements before each raise"

requirements-completed: [TREE-04, ABI-05]

coverage:
  - id: D1
    description: "window_input validates events, rejects malformed ones without state change, queues nested events, and routes Resize/ScaleChanged/Activated/Deactivated to root state"
    requirement: ABI-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/pointer.rs#tracer_pointer_press_through_window_input_reaches_border_handler"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer.rs#resize_scale_activation_and_host_window_update_root_state"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer.rs#nested_window_input_runs_after_current_event_completes_in_order"
        status: pass
    human_judgment: false
  - id: D2
    description: "Full pointer state machine for mouse, touch and pen in WinUI order: enter/exit chain diff, move, press/release, wheel/hwheel, cancel, host leave, removed/collapsed/disabled elements"
    requirement: TREE-04
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/pointer.rs (16 behaviour tests: mouse_move_onto_child_raises_entered_leaf_then_ancestors_then_moved_bubbles, mouse_move_between_siblings_exits_a_enters_b_shared_parent_gets_neither, touch_down_up_raises_entered_pressed_released_exited_and_removes_state, pointer_wheel_and_hwheel_raise_wheel_changed_with_delta_and_horizontal_flag, pointer_cancel_raises_canceled_on_over_chain_and_removes_state, pen_eraser_barrel_pressure_and_tilt_reported_with_pen_device_type, collapsed_and_hit_test_invisible_elements_receive_nothing_behind_receives, disabled_control_and_its_subtree_receive_nothing, element_removed_while_over_receives_no_further_events, element_removed_mid_route_receives_no_further_events, handled_pressed_skips_ancestor_ordinary_handlers_and_returns_handled_true, two_touch_pointers_are_routed_independently_by_pointer_id, host_pointer_leave_exits_every_element_leaf_first_and_enter_reenters, mouse_press_then_release_enters_presses_releases_and_stays_over)"
        status: pass
    human_judgment: false
  - id: D3
    description: "PointerRoutedEventArgs exposes pointer id/device/contact/range, key modifiers, IsGenerated, GetCurrentPoint(relativeTo) mapped through the element transform, and intermediate points"
    requirement: TREE-04
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/pointer.rs#tracer_pointer_press_through_window_input_reaches_border_handler"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer.rs#pen_eraser_barrel_pressure_and_tilt_reported_with_pen_device_type"
        status: pass
    human_judgment: false
  - id: D4
    description: "Given_InputManager.cs inventoried with every row dispositioned and its pointer-routing rows ported and passing"
    requirement: TREE-04
    verification:
      - kind: integration
        ref: "cargo xtask port-status --check (exit 0, 0 violations; pointer_input.rs 3/28 ported, 3/3 passing)"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer.rs#when_visibility_changes_while_dispatching_then_recompute_original_source"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer.rs#when_release_on_sibling_then_get_leave"
        status: pass
    human_judgment: false
  - id: D5
    description: "WinUI InputServices.cpp raise order versus the ported Uno test expectations: no difference found, so no tracking/deviations file was written"
    requirement: TREE-04
    verification: []
    human_judgment: true
    rationale: "Comparison is a reading of InputServices.cpp / PointerInputProcessor.cpp against the two ported Uno tests; both agree on order and Handled, and the tests pass, but 'no other Uno test differs' is a judgment for verify-work to confirm."

duration: 7 min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 4: Pointer Input (TREE-04, ABI-05) Summary

**Single `window_input` entry with validation, nested-event queuing and the full mouse/touch/pen pointer state machine: over-chain Entered/Exited leaf-first, bubbling Pressed/Moved/Released/WheelChanged/Canceled, and touch exit on release**

## Performance

- **Duration:** 7 min
- **Started:** 2026-12-18T03:33:29Z
- **Completed:** 2026-12-18T03:41:16Z
- **Tasks:** 3
- **Files modified:** 9 (2223 insertions, 0 deletions)

## Accomplishments
- `window_input(root, &InputEvent)` validates with `InputEvent::validate` before touching state (T-05-08), dispatches pointer kinds to `pointer_input`, routes Resize/ScaleChanged/Activated/Deactivated to root state, and queues re-entrant calls per root with owned text/clauses, draining them in order (T-05-09).
- Full pointer state machine in WinUI order: over-chain diff raising PointerExited then PointerEntered leaf-first per element (direct raise, shared ancestor gets neither); PointerPressed/Moved/Released/WheelChanged/Canceled bubble from the hit element with `OriginalSource`; Handled stops ordinary ancestor handlers and `InputResult.handled` reports it.
- Device rules: touch raises Released then Exited and drops its state; mouse stays over after release; pen reports eraser/barrel/pressure/tilt; two touch pointers route independently by id.
- Safety: over chain held as weak references, every element list snapshotted and re-validated (`is_live` + hit-test gate on element and ancestors) before each raise; removed/collapsed/disabled elements receive nothing and mid-route removal does not panic.
- `Pointer`/`PointerPoint`/`PointerPointProperties`/`PointerRoutedEventArgs` travel in the `RoutedEventArgs` payload; `get_current_point(Some(element))` maps the window position through the inverse of `transform_to_visual` (tracer: (50,50) in a Border at (20,20) reads (30,30)).
- 20-test pointer suite (tracer + 16 behaviour tests + 3 ported Uno tests); `Given_InputManager.cs` inventoried 28 rows (3 ported, 25 grounded `awaiting:05-06`/`05-10`/`phase7`).

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — window_input entry and pointer press routing** - `e872a44` (feat)
2. **Task 2: Pointer enter/exit, move, release, wheel and cancel routing in WinUI order** - `eca357c` (feat)
3. **Task 3: Port Given_InputManager pointer tests** - `33ea952` (test)

**Plan metadata:** (this commit) (docs: complete 05-04 plan)

## TDD (Task 2)

- **RED:** the 16 Task 2 behaviour tests were written first and run against the Task 1 press-only implementation: 12 failed on planned assertions (e.g. `mouse_move_onto_child_raises_entered_leaf_then_ancestors_then_moved_bubbles`: left `[]`, right `[Entered 1, Entered 2, Entered 3, Moved 1, Moved 2, Moved 3]`), 5 passed (tracer, press-only paths, resize/scale), 0 build/load failures. Evidence recorded at `.gsd/tdd-evidence/05-04/red.json` (gitignored) with the raw cargo output in `red-output.txt`; `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (target_test_failed, exit 101). Cargo's libtest output has no supported report format, so the record carries a faithful TAP translation of the genuine `cargo test` run (command: `node <scratchpad>/tap-cargo.cjs -p uno-element --test pointer`); no results were fabricated.
- **GREEN:** the full `pointer_input.rs` state machine made 16/17 pass; the disabled-Control case exposed that `can_receive` must apply the hit-test gate to ancestors (WinUI inherits IsEnabled), fixed in place, then all 17 passed.
- **REFACTOR:** none needed; clippy findings (redundant closure, let-and-return in a test) fixed in place.
- **Commit shape:** one `feat(element)` commit per the plan (same as plan 05-03); the project config does not enable `workflow.tdd_mode`, so no separate `test(...)` RED commit exists — the RED record and this section are the durable evidence.

## Files Created/Modified
- `crates/uno-element/src/input_manager.rs` - `window_input`, `InputResult`, `RootInputState`, owned nested-event queue, InputKind dispatch
- `crates/uno-element/src/pointer_input.rs` - `PointerState`, over-chain diff, enter/exit/move/press/release/wheel/cancel/host-leave handlers, `can_receive`
- `crates/uno-element/src/pointer.rs` - `PointerDeviceType`, `Pointer`, `PointerPoint`, `PointerPointProperties`, `PointerRoutedEventArgs`, transform-mapped `get_current_point`/`get_intermediate_points`
- `crates/uno-element/src/content_root.rs` - `host_window`/`set_host_window`, `is_activated`, per-root input-state cell
- `crates/uno-element/src/hit_test.rs` - crate-internal `is_hit_test_visible` (reuses the walk's gate)
- `crates/uno-element/src/lib.rs` - module declarations and re-exports (appended)
- `crates/uno-element/tests/support/mod.rs` - `pointer_event` helper
- `crates/uno-element/tests/pointer.rs` - 20 tests (tracer, 16 behaviour, 3 ported Uno)
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs.json` - 28-row inventory

## Decisions Made
- Entered/Exited are direct per-element raises leaf-first (WinUI `EventManager::Raise` in ProcessPointerEnterLeave passes 3-4); bubbling events use `raise_routed_event` with `OriginalSource` = hit element.
- A queued nested `window_input` returns `InputResult { handled: false }`; the outer call returns the outer event's handled result.
- `can_receive` walks ancestors because WinUI's IsEnabled/IsHitTestVisible inherit down the tree; the port's hit-test gate is per element.
- `get_intermediate_points` returns the single delivered sample (host delivers one point per event; flagged edge-probe assumption).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Exposed the hit-test gate for enter/exit re-validation**
- **Found during:** Task 2 (`When_VisibilityChangesWhileDispatching` scenario)
- **Issue:** WinUI re-checks `IsHitTestVisible()` before raising each Entered/Exited; the port's gate lived private in `hit_test.rs` and a handler collapsing an element during the exit raise must suppress the following Entered.
- **Fix:** added crate-internal `hit_test::is_hit_test_visible` wrapping `is_enabled_and_visible_for_hit_test(element, false)` and used it in `pointer_input.rs`.
- **Files modified:** `crates/uno-element/src/hit_test.rs` (not in the plan's file list), `crates/uno-element/src/pointer_input.rs`
- **Verification:** `when_visibility_changes_while_dispatching_then_recompute_original_source` passes.
- **Committed in:** `eca357c` (Task 2 commit)

**2. [Rule 1 - Bug] Disabled Control subtree still received PointerExited on its child**
- **Found during:** Task 2 (`disabled_control_and_its_subtree_receive_nothing`)
- **Issue:** `can_receive` checked only the element's own gate; a disabled `ContentControl` ancestor dropped the subtree from hit testing but its child still received the exit event because WinUI inherits IsEnabled.
- **Fix:** `can_receive` now checks `is_live` and `is_hit_test_visible` on the element and every ancestor.
- **Files modified:** `crates/uno-element/src/pointer_input.rs`
- **Verification:** `disabled_control_and_its_subtree_receive_nothing` passes; hit_test suite unchanged (22 passed).
- **Committed in:** `eca357c` (Task 2 commit)

---

**Total deviations:** 2 auto-fixed (1 missing critical, 1 bug)
**Impact on plan:** None on scope. **Routing-order deviations:** none — the two ported Uno tests agree with WinUI `InputServices.cpp` order and Handled behaviour, so no `tracking/deviations/05-04-*.md` file was written.

## Issues Encountered
- `cargo xtask port-status --capture` remains blocked repo-wide by pre-existing bad citations (recorded in `deferred-items.md` by plan 05-03); the `Given_InputManager.cs.json` inventory was generated with the capture schema from the pinned Uno blob (`63418f05…`) instead. `cargo xtask port-status --check` exits 0 with 0 violations.
- Workspace tests need `UNO_SKIA_LIB` pointed at the main checkout's `libSkiaSharp.dll` in a fresh worktree (same environment gap as plans 05-01/05-03); the pointer and hit-test suites do not load Skia.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- `window_input` and the pointer state machine are ready for plan 05-06 to add pointer capture and cursor resolution, 05-10 to feed the gesture recognizer from pointer samples, and 05-08 to export the C ABI wrapper.
- Shared requirement ABI-05 is declared by several plans; the orchestrator's post-wave requirements pass settles it.
- Deferred rows: 25 `Given_InputManager` tests await capture/cursor (05-06), direct manipulation/inertia (05-10) and control-pass visual states (phase7).

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: input_manager.rs, pointer_input.rs, pointer.rs, tests/pointer.rs, Given_InputManager.cs.json, SUMMARY.md
- Commits verified in history: e872a44, eca357c, 33ea952
- Gates: `cargo test -p uno-element --test pointer` (20 passed), `--test hit_test` (22 passed), `--test routed` (13 passed), `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo clippy --workspace --all-targets -- -D warnings` (clean), `cargo xtask port-status --check` (exit 0, 0 violations)
