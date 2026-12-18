---
phase: 05-input-focus-gestures-and-popups
plan: 12
subsystem: input
tags: [focus, focus-manager, focus-state, getting-focus, losing-focus, got-focus, lost-focus, tree-06, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-02 routed events + payload slot, 05-04 hit testing/live tree, 05-06 input_manager/pointer_input, 05-10 gesture routing"
  - phase: 03-layout-composition-text-and-first-pixels
    provides: "ContentRoot/XamlRoot, DispatcherQueue on the pump clock"
provides:
  - "focus_properties.rs: is_visible, are_all_ancestors_visible, is_focusable, is_potential_tab_stop, has_focusable_child, can_have_focusable_children, first/last_focusable_element"
  - "focus_events.rs: FocusState, FocusNavigationDirection, FocusInputDeviceKind, GettingFocusEventArgs, LosingFocusEventArgs, FocusManagerGotFocusEventArgs, FocusManagerLostFocusEventArgs, FocusMovementResult"
  - "focus_manager.rs: per-root FocusRootState, FocusMovement, update_focus, get_focused_element, try_focus_async, FocusManager static events, focus lock, leave/collapse/disable release, window activation"
  - "UIElement::focus(FocusState) and UIElement::focus_state; RootInputState::keyboard_target"
  - "tests/focus.rs (41 tests, 22 ported Uno tests) and three Uno focus inventories"
affects: [05-13 keyboard routing, 05-15 tab/focus visuals, 05-17 XY focus, 05-19/05-26 popups, 07/08 control pass]

actuals:
  tokens: 33413
  tasks: 3
  commits: 3
  plan_head_before: 98269a0c89d9c1d393c6e3c4cb77e17174f9c57a
  plan_head_after: c0281669b5c3a46f5ba2740eeaa3bb4f0d6d306b

tech-stack:
  added: []
  patterns:
    - "Per-root focus state in a dedicated RefCell on ContentRootState (focused held weakly, real focus state, focus lock, ignore-lock, cancellable flag); no borrow held across focus handlers (ADR 0003)"
    - "FocusManager static events as thread-local handler lists (fn pointer + ctx + optional release), raised with a snapshot; event-specific args carried in RoutedEventArgs payloads like pointer events"
    - "Focus lock held across the whole update_focus operation: any focus request from a Losing/Getting/Lost/Got handler returns false and changes nothing (T-05-28); window activation bypasses it with ignore_focus_lock"
    - "Focused-element loss hooks: live_tree::leave (after IN_LIVE_TREE clears), ui_element_property_changed (Visibility collapsed / Control.IsEnabled false), set_root_visual (clear before unregister)"
    - "Async focus completion through a thread-local pending map keyed by a never-reused id passed as the dispatcher callback ctx (no raw-pointer deref, forbid(unsafe_code))"
    - "Control IsTabStop default true / UserControl false applied in focus_properties when BaseSource::Default (control.rs is owned by Phase 4 plans)"

key-files:
  created:
    - crates/uno-element/src/focus_events.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/focus_properties.rs
    - crates/uno-element/tests/focus.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager_DetachedElements.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs.json
  modified:
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/xaml_root.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/input_manager.rs

key-decisions:
  - "focus() returns FocusMovementResult.succeeded (was_moved && !was_canceled): a change cancelled by a LosingFocus/GettingFocus handler reports false, per the plan's behaviour list"
  - "The focus lock covers the entire update_focus (through LostFocus/GotFocus), not only the changing-focus pair as focusmgr.cpp does, so any re-entrant focus request from a focus handler is rejected and handler ping-pong terminates (T-05-28)"
  - "try_set_new_focused_element validates focusability and returns false for a non-focusable element (plan behaviour); a direct NewFocusedElement redirect still falls back to the first/last focusable child or cancels as focusmgr.cpp does"
  - "CoerceFocusState is identity in this plan: no last-input-device tracking exists until 05-13, and the plan requires the requested FocusState on the new element"
  - "No generic pointer-driven focus rule in pointer_input.rs: WinUI focuses only the XAML island in PointerInputProcessor.cpp:746 and controls call Focus(FocusState::Pointer) themselves (ButtonBase.mux.cs:575, SelectorItem.cs:505); the generic part is ShouldUpdateFocus honouring AllowFocusOnInteraction (FocusSelection.h:18)"
  - "try_focus_async follows TryFocusAsyncImpl (FocusManager.cpp:387): checks is_focusable directly (a non-focusable container with focusable children fails rather than falling back as focus() does) and completes on a later pump through a dispatcher work item"
  - "Control's IsTabStop=true / UserControl's false defaults are read in focus_properties when the property is at its metadata default, avoiding edits to control.rs/framework_element.rs (Phase 4 parallel work)"
  - "A focused element that leaves the tree is no longer live when focus moves on, so no LosingFocus/LostFocus is raised on it (plan truth T-05-29); the FocusManager static events still fire"

patterns-established:
  - "Focus args travel in the RoutedEventArgs payload slot; FocusManager static handlers receive a RoutedEventArgs carrying the same payload type"
  - "Thread-local static handler lists snapshot (fn pointer, ctx) before invoking (ADR 0003)"
  - "Dispatcher callback ctx carries a registry id, never a pointer, under forbid(unsafe_code)"

requirements-completed: [TREE-06]

coverage:
  - id: D1
    description: "Programmatic focus (UIElement::focus/focus_state), FocusState, focusability rules (live, visible, ancestors visible, enabled/AllowFocusWhenDisabled, IsTabStop with Control defaults) and first/last focusable element search"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/focus.rs (41 tests: tracer, not_focusable_cases_refuse_focus, disabled_control_with_allow_focus_when_disabled_accepts_focus, focusing_focused_element_with_different_state_updates_state, verify_find_* focusable tests)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test focus (41 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Cancellable GettingFocus/LosingFocus pair with correlation ids and redirect, GotFocus/LostFocus order, FocusManager static events, re-entrancy lock, release on remove/collapse/disable, window activation, try_focus_async, AllowFocusOnInteraction"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/focus.rs (focus_change_event_order_and_correlation_id, losing_focus_cancel_*, getting_focus_redirect_*, focused_element_removed/collapsed/disabled_*, reentrant_*, focus_manager_static_events_observe_every_change, window_deactivation_and_activation_remember_focus, try_focus_async_*, pointer_focus_honours_allow_focus_on_interaction)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test focus && --test pointer && --test routed; cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false
  - id: D3
    description: "22 ported Uno core focus tests under mapped names and three inventories with every remaining row dispositioned"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "cargo xtask port-status --check (exit 0; focus_manager.rs 22/60 ported, 22/22 passing)"
        status: pass
    human_judgment: false

duration: 12min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 12: FocusManager Core Summary

**WinUI's core FocusManager ported to `uno-element`: programmatic focus with `FocusState`, focusability rules, the cancellable GettingFocus/LosingFocus pair, GotFocus/LostFocus and the FocusManager static surface, verified by 41 focus tests including 22 ported Uno tests.**

## Performance

- **Duration:** 12 min
- **Started:** 2026-12-18T04:15:00Z
- **Completed:** 2026-12-18T04:27:31Z
- **Tasks:** 3
- **Files modified:** 13 (7 created, 6 modified)

## Accomplishments
- `focus_properties.rs`: `is_visible`, `are_all_ancestors_visible`, `is_focusable` (live, visible, enabled or `AllowFocusWhenDisabled`, `IsTabStop` with `Control`/`UserControl` defaults, ancestors visible), `is_potential_tab_stop`, `has_focusable_child`/`can_have_focusable_children`, and `TabIndex`-aware `first_focusable_element`/`last_focusable_element`.
- `focus_events.rs`: `FocusState`, `FocusNavigationDirection`, `FocusInputDeviceKind`, `GettingFocusEventArgs`/`LosingFocusEventArgs` (`try_cancel`, `try_set_new_focused_element`, correlation id), `FocusManagerGotFocusEventArgs`/`FocusManagerLostFocusEventArgs` and `FocusMovementResult`.
- `focus_manager.rs`: per-root weak focused element, `update_focus` in WinUI order (LosingFocus → GettingFocus → LostFocus → GotFocus, element then FocusManager static), cancel/redirect with redirect validation and re-raise, focus lock for re-entrancy (T-05-28), release on leave-tree/collapse/disable to the next focusable element, window activation/deactivation, `try_focus_async` through the dispatcher, and keyboard-target publication to `RootInputState`.
- `UIElement::focus`/`focus_state`; `FocusManager::{get_focused_element, find_first_focusable_element, find_last_focusable_element, try_focus_async, add_handler, remove_handler}`.
- `tests/focus.rs`: 19 behaviour/tracer tests plus 22 ported Uno tests (`Given_FocusManager` 1, `Given_FocusManager_DetachedElements` 7, `FocusTests` 14); three inventories written with every non-ported row naming a missing feature and owning plan/phase.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer - focus() moves focus between two controls with FocusState and GotFocus/LostFocus** - `dc48311` (feat)
2. **Task 2: GettingFocus/LosingFocus with cancel and redirect, focusability rules, loss of the focused element, static events** - `f2bf6af` (feat)
3. **Task 3: Port Uno's core focus tests and inventory the focus test files** - `c028166` (test)

**Plan metadata:** (this commit) (docs: complete 05-12 plan)

## TDD (Task 2)

- **Task 2 (tdd="true"):** The 17 behaviour tests were written first and failed to compile against the Task 1 API (missing `FocusManager::add_handler`/`try_focus_async`), then the port of the changing-focus pair, static events, lock, release hooks, activation and async made all 19 suite tests pass. Three test expectations were corrected to match upstream (the tracer's first focus raises GettingFocus before GotFocus; plain LostFocus/GotFocus args carry no correlation id; redirect re-raises the changing-focus pair for the final target).
- **Task 3:** The 22 ported tests passed on first run against the completed implementation; three Rust test names were corrected to the tracker's CamelCase→snake_case mapping (`uielement`, `text_block`) and the six `VerifyTryFocusAsync*` wrappers gained direct assertions on the helper's result.

## Files Created/Modified
- `crates/uno-element/src/focus_properties.rs` - focusability queries and first/last focusable search
- `crates/uno-element/src/focus_events.rs` - FocusState, focus args structs, FocusMovementResult
- `crates/uno-element/src/focus_manager.rs` - per-root FocusManager state, update_focus, static events, async, activation
- `crates/uno-element/src/ui_element.rs` - `focus`/`focus_state`; collapse/disable focus-release hook in property change
- `crates/uno-element/src/content_root.rs` - per-root focus state; clear focus when the root visual is replaced
- `crates/uno-element/src/xaml_root.rs` - `state()` accessor for `get_focused_element`
- `crates/uno-element/src/live_tree.rs` - `is_live_object`; focus release on leave
- `crates/uno-element/src/input_manager.rs` - `keyboard_target`; Activated/Deactivated call `set_window_focus`
- `crates/uno-element/src/lib.rs` - focus modules and re-exports
- `crates/uno-element/tests/focus.rs` - 41 tests (19 behaviours + 22 ported Uno tests)
- `tracking/upstream-tests/uno/.../Given_FocusManager.cs.json`, `Given_FocusManager_DetachedElements.cs.json`, `MUX/Input/Focus/FocusTests.cs.json` - inventories

## Decisions Made
- `focus()` returns `FocusMovementResult.succeeded` (`was_moved && !was_canceled`), so a handler-cancelled change returns false while the core result still records `was_moved`/`was_canceled` (WinUI's public `FocusMovementResult.Succeeded`).
- The focus lock covers the whole `update_focus` operation (including the LostFocus/GotFocus raise), rejecting any re-entrant focus request from a focus handler; this is the T-05-28 termination guarantee (focusmgr.cpp locks only during the changing-focus pair).
- `try_set_new_focused_element` refuses a non-focusable element (returns false, original target keeps focus) per the plan behaviour; a direct `set_new_focused_element` redirect is still validated by the manager (first/last focusable child, else cancel) as in focusmgr.cpp.
- `CoerceFocusState` is identity until plan 05-13 tracks the last input device.
- No generic pointer-driven focus in `pointer_input.rs`: upstream only focuses the island in `PointerInputProcessor.cpp:746`; controls focus themselves (`ButtonBase.mux.cs:575`, `SelectorItem.cs:505`). The generic rule is `ShouldUpdateFocus` honouring `AllowFocusOnInteraction`.
- `try_focus_async` checks `is_focusable` directly per `TryFocusAsyncImpl` (FocusManager.cpp:387) and completes on the next pump; a non-focusable container with focusable children fails (unlike `focus()`'s fallback).
- Control/UserControl `IsTabStop` defaults are applied in `focus_properties` when the property is at its metadata default, without editing `control.rs`/`framework_element.rs`.
- A leaving focused element is no longer live when focus moves on, so no LosingFocus/LostFocus is raised on it (T-05-29); FocusManager static events still fire.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] `FocusState` is a read-only dependency property**
- **Found during:** Task 1 (tracer test read `Unfocused` after focus)
- **Issue:** `PROP_UIELEMENT_FOCUSSTATE` carries `PROP_FLAG_READ_ONLY`, so `set_value` returned `PropertyError::ReadOnly` and the state never changed.
- **Fix:** `set_focus_state` writes through `set_value_internal` (the internal write for read-only DPs, as WinUI's `UpdateFocusState` does).
- **Files modified:** `crates/uno-element/src/focus_manager.rs`
- **Verification:** tracer test and all 41 focus tests pass.
- **Committed in:** `dc48311` (Task 1)

**2. [Rule 1 - Bug] Focus lock scope for re-entrant requests (T-05-28)**
- **Found during:** Task 2 design of the re-entrant GotFocus test
- **Issue:** focusmgr.cpp locks only during RaiseChangingFocusEvent; a GotFocus handler that refocuses another element could recurse unboundedly (stack overflow).
- **Fix:** `update_focus` holds the lock from entry to exit (restoring the previous value), so a focus request from any focus handler returns false and changes nothing; `ignore_focus_lock` is used for window activation (`m_ignoreFocusLock`).
- **Files modified:** `crates/uno-element/src/focus_manager.rs`
- **Verification:** `reentrant_focus_from_losing_focus_handler_is_rejected`, `reentrant_focus_from_got_focus_handler_terminates` (bounded call count), all other focus tests.
- **Committed in:** `f2bf6af` (Task 2)

**3. [Rule 2 - Missing Critical] Focus release on root-visual replacement**
- **Found during:** Task 2 review of `ContentRoot::set_root_visual`
- **Issue:** the old root is unregistered before `live_tree::leave`, so `on_element_leaving` could not resolve the root and a stale focused element could remain.
- **Fix:** `on_root_visual_leaving` clears focus while the old root is still registered (before `unregister_root`).
- **Files modified:** `crates/uno-element/src/content_root.rs`, `crates/uno-element/src/focus_manager.rs`
- **Verification:** focus suite passes; no regressions in routed/pointer suites.
- **Committed in:** `f2bf6af` (Task 2)

**4. [Rule 2 - Missing Critical] Ported detached-element test adapted to the plan truth**
- **Found during:** Task 3
- **Issue:** `When_Focused_Element_Is_Removed_LosingFocus_Cannot_Cancel_Or_Redirect` asserts Uno-only mechanics (a non-cancellable LosingFocus raised on the leaving element); the plan truth T-05-29 requires nothing raised on a dead element.
- **Fix:** the ported Rust test asserts the parity outcome (focus leaves the removed element, a stale `focus()` fails, and the removed element's own LosingFocus handler is not called), with a comment citing the upstream note.
- **Files modified:** `crates/uno-element/tests/focus.rs`
- **Verification:** test passes; `port-status --check` exit 0.
- **Committed in:** `c028166` (Task 3)

---
**Total deviations:** 4 auto-fixed (2 bugs, 2 missing critical)
**Impact on plan:** No scope creep; all fixes are required for correctness and the T-05-28/T-05-29 threat mitigations.

## Issues Encountered
- `cargo xtask port-status --capture` fails repo-wide (pre-existing: `crates/uno-binding/src/property_path_listener.rs` cites a WinUI path absent at the pinned commit, as recorded in 05-03/05-10). The three inventories were generated from the pinned Uno blobs (`git -C X:/src/uno rev-parse 2644c82a6f:<path>`) in the capture schema with dispositions set; `port-status --check` passes (exit 0).
- `cargo xtask port-status --check` and Skia-backed tests need `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` in a fresh worktree.
- `pointer_input.rs` was listed in the plan's files but left unchanged: upstream has no generic pointer-focus rule (see Decisions Made).

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface introduced |

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Focus core (TREE-06) is in place for keyboard routing (05-13 reads `RootInputState::keyboard_target` / `FocusManager::get_focused_element`), tab navigation and focus visuals (05-15), XY focus (05-17) and popups (05-19/05-26).
- TREE-06 is shared with 05-11, 05-13, 05-15, 05-17, 05-18, 05-22 and 05-23; left for the orchestrator's post-wave requirements pass (STATE.md/ROADMAP.md untouched by this worktree executor).
- Open for verify-work: the focus-lock extension across LostFocus/GotFocus (may need relaxing once controls focus children from GotFocus handlers), the `try_set_new_focused_element` focusability check vs WinUI's cancel-on-non-focusable rule, and the edge-probe assumptions on where focus moves when the focused element is removed/collapsed (taken from focusmgr.cpp's next-focusable rule).

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: crates/uno-element/src/focus_events.rs, focus_manager.rs, focus_properties.rs, tests/focus.rs, tracking/upstream-tests/.../Given_FocusManager.cs.json, Given_FocusManager_DetachedElements.cs.json, MUX/Input/Focus/FocusTests.cs.json, SUMMARY.md.
- Commits verified as ancestors of HEAD: dc48311, f2bf6af, c028166.
- Gates: focus (41 passed), pointer (20 passed), routed (13 passed), stub-gate, core-purity, port-status --check (exit 0), clippy workspace (clean).
