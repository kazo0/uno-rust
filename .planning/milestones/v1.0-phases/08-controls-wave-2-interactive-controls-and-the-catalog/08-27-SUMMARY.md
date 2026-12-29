---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 27
subsystem: input
tags: [focus, focus-manager, async-operation, try-move-focus-async, got-focus, lost-focus, a11y]

requires:
  - phase: 05
    provides: the focus manager (UpdateFocus, changing-focus events, focus lock), tab and XY navigation
  - phase: 08-25
    provides: serialized edits to crates/uno-element/src/lib.rs
provides:
  - FocusAsyncOperation (FocusAsyncOperation.h) with WinRT status, results and Completed shape
  - FocusManager::try_move_focus_async / try_move_focus_with_options_async; try_focus_async now returns the operation and completes synchronously
  - the root's pending async operation, completed from UpdateFocus cleanup with its correlation id
  - asynchronous LostFocus/GotFocus (element and FocusManager events) on the DispatcherQueue
  - support::drain_posted_work test helper (upstream WaitForIdle)
affects: [08-28, 08-29 (Frame/Page focus rows), catalog keyboard path, any test that observes LostFocus/GotFocus]

actuals:
  tokens: 25000
  tasks: 3
  commits: 3
plan_head_before: 58706e4eef62c657ad2bacd8c6c004a457e71efb
plan_head_after: 8fd93830a836ab5f7ff9d37676e471c840811447

tech-stack:
  added: []
  patterns:
    - "Focus async operations are held by the content root's focus state and completed exactly once from UpdateFocus cleanup; callers complete any operation the move never reached (no candidate)"
    - "LostFocus/GotFocus are posted to the DispatcherQueue with weak element references; tests drain the dispatcher (support::drain_posted_work) before asserting them"

key-files:
  created:
    - crates/uno-element/src/focus_async_operation.rs
    - crates/uno-element/tests/focus_async.rs
    - tracking/deviations/08-27-focus-async.md
  modified:
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/tests/focus.rs
    - crates/uno-element/tests/focus_tab.rs
    - crates/uno-element/tests/text_input.rs
    - crates/uno-element/tests/buttons.rs
    - crates/uno-element/tests/dropdowns.rs
    - crates/uno-element/tests/navigation_view.rs
    - crates/uno-element/tests/selectors.rs
    - crates/uno-element/tests/tool_tip.rs
    - crates/uno-element/tests/support/mod.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs.json

key-decisions:
  - "TryFocusAsync/TryMoveFocusAsync complete synchronously on the UI thread: WinUI creates the operation without a dispatcher and UpdateFocus completes it (FocusAsyncOperation.h, focusmgr.cpp:2160); the old queued-to-next-pump try_focus_async was replaced"
  - "TryMoveFocusAsync with no candidate completes with Succeeded=false (Uno FocusManager.mux.static.cs:289); WinUI would leave it pending"
  - "LostFocus/GotFocus are asynchronous as in WinUI (fRaiseSync == false) and Uno (CoreDispatcher.RunAsync); queued entries hold elements weakly so nothing is kept alive (T-05-29)"
  - "preventScroll is not a WinUI or Uno API: When_FocusChanged_PreventScroll asserts the existing rule that Programmatic focus never brings into view (focusmgr.cpp:2110-2135), so no option was added"
  - "FocusAsyncValidation's root panel is left-aligned, matching Uno's runner host (unitTestContentRoot HorizontalContentAlignment=Left, UnitTestsControl.xaml:749-753)"

patterns-established:
  - "Tests that observe LostFocus/GotFocus pump the dispatcher first (support::drain_posted_work or root.pump()), as upstream tests WaitForIdle"

requirements-completed: [A11Y-02]

coverage:
  - id: D1
    description: "FocusManager.TryMoveFocusAsync moves focus and its operation is Completed with Succeeded=true when the call returns"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/focus_async.rs#try_move_focus_async_next_succeeds"
        status: pass
    human_judgment: false
  - id: D2
    description: "FocusAsyncValidation event order, GettingFocus cancellation and Succeeded for TryMoveFocusAsync(Down) over Button, StackPanel and TextBlock targets; no candidate completes with Succeeded=false"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "cargo test -p uno-element --test focus_async (11 passed)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check"
        status: pass
    human_judgment: false
  - id: D3
    description: "TryFocusAsync completes synchronously inside a KeyDown handler (VerifyAsyncTaskCompletesSynchronouslyOnSameThread)"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/focus_async.rs#verify_async_task_completes_synchronously_on_same_thread"
        status: pass
    human_judgment: false
  - id: D4
    description: "LostFocus/GotFocus are raised asynchronously in order (GotLostFocus); Programmatic focus never scrolls (When_FocusChanged_PreventScroll)"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/focus_async.rs#got_lost_focus"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/focus_async.rs#when_focus_changed_prevent_scroll"
        status: pass
      - kind: unit
        ref: "cargo test --workspace --no-fail-fast (all crates pass)"
        status: pass
    human_judgment: false

duration: 55min
completed: 2026-12-20
status: complete
---

# Phase 8 Plan 27: FocusManager TryMoveFocusAsync and Asynchronous Focus Events Summary

**`FocusManager.TryMoveFocusAsync`/`TryFocusAsync` now return a ported `FocusAsyncOperation` that the focus change completes synchronously, with WinUI's event order, cancellation and correlation id. `LostFocus`/`GotFocus` are now raised asynchronously on the dispatcher, as in WinUI and Uno. Nine upstream rows are ported: seven `FocusTests` rows plus `GotLostFocus` and `When_FocusChanged_PreventScroll`.**

## Performance

- **Duration:** 55 min
- **Started:** 2026-12-20T07:22:43Z
- **Completed:** 2026-12-20T08:18:07Z
- **Tasks:** 3
- **Files modified:** 16

## Accomplishments

- `focus_async_operation.rs` ports `FocusAsyncOperation.h`. It provides `status`, `get_results` and `set_completed`, the last firing at once on an already-completed operation. Each operation completes exactly once (T-08-35).
- `FocusRootState` holds `m_asyncOperation`, set through `TrySetAsyncOperation`. `UpdateFocus` rejects an unrelated change while an operation is pending (`E_FOCUS_ASYNCOP_INPROGRESS`), reports the operation's correlation id, and completes the operation from its cleanup (`CancelCurrentAsyncOperation`).
- `try_move_focus_async` and `try_move_focus_with_options_async` use the static API's focus state: Keyboard for XY directions, Programmatic for Next/Previous. `try_focus_async` now completes synchronously and returns the operation.
- `LostFocus`/`GotFocus` (element events, the `FocusManager` events, and window activation) are posted to the `DispatcherQueue` at Normal priority and hold their elements weakly. GotFocus/LostFocus handlers therefore run outside the focus lock, as in WinUI.
- Rows ported: VerifyTryMoveFocusAsync{,ForStackPanel,ForTextBlock}, the three Unsuccessful variants, VerifyAsyncTaskCompletesSynchronouslyOnSameThread, GotLostFocus and When_FocusChanged_PreventScroll.

## Task Commits

1. **Task 1: Tracer — TryMoveFocusAsync(Next) moves focus and completes** - `d64c96e` (feat)
2. **Task 2: FocusAsyncValidation event order, cancellation and the 7 FocusTests rows** - `7f23141` (test)
3. **Task 3: preventScroll and GotFocus/LostFocus ordering rows** - `8fd9383` (feat)

## Verification (exact results)

- Task 1: `cargo test -p uno-element --test focus_async --test focus --test focus_tab`: 1 + 41 + 23 passed. `cargo xtask stub-gate` and `core-purity`: exit 0.
- Task 2: `cargo test -p uno-element --test focus_async --test focus`: 9 + 41 passed. A full `cargo test --workspace --no-fail-fast` had no failures, and `cargo xtask port-status --check --test-log <that log>` exited 0 with 0 violations.
- Task 3: `cargo test --workspace --exclude uno-element --no-fail-fast` had no failures. `cargo test -p uno-element --no-fail-fast` had no failures: focus_async 11, focus 41, focus_tab 23, text_input 153 and bring_into_view 5 passed. `cargo xtask port-status --check --test-log <combined log>` exited 0, and `stub-gate`/`core-purity` exited 0. `cargo clippy -p uno-element --all-targets` was clean.
- Acceptance: `grep -c 'fn try_move_focus_async' focus_manager.rs` = 1. The options overload is `try_move_focus_with_options_async`. `focus_async_operation.rs` is present. `grep -c 'not ported at the Phase 8 close'` is 0 in FocusTests.cs.json and 6 in Given_FocusManager.cs.json.

## Decisions Made

- **Synchronous completion.** WinUI's operation has no dispatcher and is completed from `UpdateFocus`, so the operation is complete before the call returns. The old queue-to-next-pump `try_focus_async` was a divergence and is replaced; its test was renamed `try_focus_async_completes_synchronously`.
- **No candidate.** The operation completes with `Succeeded=false`, as in Uno. WinUI would leave it pending.
- **Asynchronous LostFocus/GotFocus.** Upstream `GotLostFocus` requires this, and it was the recorded reason that row was awaiting. WinUI and Uno both do it.
- **preventScroll.** Neither WinUI nor Uno has such an API. The row asserts the existing rule that Programmatic focus does not bring the element into view, so no option was added.
- **Test host.** The FocusAsyncValidation root is left-aligned, which reproduces Uno's runner host. Buttons get a 32px Height because no Fluent template is loaded. The TextBlock variant installs the committed fonts.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] LostFocus/GotFocus were synchronous**
- **Found during:** Task 3 (GotLostFocus)
- **Issue:** The port raised LostFocus/GotFocus inside `UpdateFocus`. WinUI and Uno raise them asynchronously, and the GotLostFocus row asserts that.
- **Fix:** The events are queued on the DispatcherQueue with weak element refs. 40 uno-element tests asserted the old synchronous timing; they now drain the dispatcher first, as upstream tests `WaitForIdle`. `reentrant_focus_from_got_focus_handler_terminates` now asserts WinUI's one-hop-per-pass behaviour. No other crate needed changes.
- **Files modified:** focus_manager.rs and 10 uno-element test files
- **Verification:** the full workspace test run passes
- **Committed in:** 8fd9383

**2. [Plan wording] The "preventScroll option"**
- **Issue:** No such API exists upstream. See Decisions; this is recorded in tracking/deviations/08-27-focus-async.md.

**3. [Plan file list] focus_events.rs needed no change**
- The event order and cancellation were already correct. The rows passed once the harness existed.

---

**Total deviations:** 1 auto-fixed (Rule 1), 2 documentation-level.
**Impact on plan:** The change to asynchronous focus events goes beyond the plan's wording but is what the GotLostFocus truth requires. All must-have truths are met.

## Issues Encountered

- The worktree has no Skia cache, so tests ran with `UNO_SKIA_LIB` pointing at the main checkout's `libSkiaSharp.dll`. Without it, `port-status --check` reports about 600 Skia-test violations.
- A full workspace run takes about 25 minutes. Task 3 split it into a run that excluded uno-element plus a uno-element run, and passed the combined log to `port-status --test-log`.

## Known Stubs

None.

## Threat Flags

None. T-08-34: re-entrant redirects in GettingFocus still run under the focus lock, and a GotFocus ping-pong advances one hop per dispatcher pass. T-08-35: the operation completes once, and no `RefCell` borrow is held while the completed handler runs. T-08-SC: no packages were added.

## User Setup Required

None.

## Next Phase Readiness

- 08-28/08-29 (Frame/Page focus and When_Tapped_Empty_Space) can use `try_move_focus_async` and should pump before asserting GotFocus.
- The 5 When_Page_Navigates_* rows and When_Tapped_Empty_Space stay awaiting, as the plan requires.

## Self-Check: PASSED

- Files: crates/uno-element/src/focus_async_operation.rs, crates/uno-element/tests/focus_async.rs and tracking/deviations/08-27-focus-async.md exist.
- Commits: d64c96e, 7f23141 and 8fd9383 are ancestors of HEAD.

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-20*
