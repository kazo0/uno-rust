---
phase: 05-input-focus-gestures-and-popups
plan: 03
subsystem: input
tags: [gestures, gesture-recognizer, uno-input, tree-05, d-12, fake-clock]

# Dependency graph
requires:
  - phase: 03-layout-composition-text-and-first-pixels
    provides: DispatcherTimer/DispatcherQueue on the pump clock (uno-dispatch)
  - phase: 02-object-model-and-api-model
    provides: uno-types value structs (Point)
provides:
  - "crates/uno-input crate (uno-types and uno-dispatch only, no uno-element)"
  - "GestureRecognizer: Tapped/DoubleTapped (tap_count 2), RightTapped, Holding (pump-clock timer), Dragging start/continue/complete"
  - "PointerSample/DeviceType input record and GestureSettings flags carried verbatim from Uno"
  - "30 ported Given_GestureRecognizer gesture/drag tests; 41 manipulation rows queued for 05-05"
  - "tracking/deviations/05-03-gesture-recognition-follows-uno.md (D-12 record)"
affects: [05-05-manipulation, 05-07, 05-10, uno-element gesture routing]

# Actuals (#2632) — pairs with the plan's `estimate` on the same scale (chars/4 over the realized diff)
actuals:
  tokens: 22100
  tasks: 3
  commits: 3
  plan_head_before: 1807cfd5d622f9a03c6dd3e2ca207caa2124902c
  plan_head_after: 013f62fcd9c5aeaeb2d90a7eca4e546b7aca11c6

tech-stack:
  added: []
  patterns:
    - "Thread-local registry keyed by usize for timer callbacks (no raw-pointer dereference, forbid(unsafe_code))"
    - "DispatcherTimer on the pump clock for Holding; time otherwise comes from sample timestamps"
    - "Type-erased notify hook (extern \"C\" fn + ctx), invoked after the RefCell borrow is dropped (ADR 0003)"

key-files:
  created:
    - crates/uno-input/Cargo.toml
    - crates/uno-input/src/lib.rs
    - crates/uno-input/src/pointer_sample.rs
    - crates/uno-input/src/gesture_settings.rs
    - crates/uno-input/src/gesture.rs
    - crates/uno-input/src/gesture_recognizer.rs
    - crates/uno-input/tests/gesture_recognizer.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs.json
    - tracking/deviations/05-03-gesture-recognition-follows-uno.md
    - .planning/phases/05-input-focus-gestures-and-popups/deferred-items.md
  modified:
    - Cargo.toml
    - Cargo.lock

key-decisions:
  - "GestureRecognizer is internal and tree-independent: depends only on uno-types and uno-dispatch (D-14)"
  - "DoubleTapped is Tapped with tap_count 2, as in Uno's TappedEventArgs; no separate variant"
  - "Holding requires pressure >= 0.75 for touch/pen contacts (plan behaviour; mouse reports a fixed pressure)"
  - "Recogniser constants and GestureSettings flags are carried verbatim from Uno (D-12)"

patterns-established:
  - "Pump-driven holding timer: one DispatcherTimer per active gesture, removed on end/cancel/drop (T-05-07)"
  - "Per-pointer gesture map bounded by replacing on repeated down and removing on up/cancel/complete (T-05-06)"
  - "Upstream inventory generated with the capture schema when port-status --capture is blocked (see deviations)"

requirements-completed: [TREE-05]

coverage:
  - id: D1
    description: "uno-input crate recognises a tap inside Uno's 10 px slop and raises no tap after leaving the slop"
    requirement: TREE-05
    verification:
      - kind: unit
        ref: "crates/uno-input/tests/gesture_recognizer.rs#gesture_tracer_tap_inside_slop_raises_one_tapped"
        status: pass
      - kind: unit
        ref: "crates/uno-input/tests/gesture_recognizer.rs#gesture_tracer_move_past_slop_raises_no_tapped"
        status: pass
    human_judgment: false
  - id: D2
    description: "DoubleTapped, RightTapped, Holding (800 ms pump clock, pressure 0.75) and touch/mouse/pen drag start with Uno's thresholds"
    requirement: TREE-05
    verification:
      - kind: unit
        ref: "crates/uno-input/tests/gesture_recognizer.rs (19 gesture_* behaviour tests)"
        status: pass
    human_judgment: false
  - id: D3
    description: "30 ported rows of Given_GestureRecognizer.cs pass; 41 manipulation/inertia rows queued for 05-05"
    requirement: TREE-05
    verification:
      - kind: unit
        ref: "cargo xtask port-status --check (uno-input gesture_recognizer.rs 30/71 tests, 30/30 passing)"
        status: pass
    human_judgment: false
  - id: D4
    description: "D-12 deviation record (recognition follows Uno; WinUI routes)"
    requirement: TREE-05
    verification: []
    human_judgment: true
    rationale: "Prose record of the owner decision; its fields are not machine-validated beyond the files: line used by port-status."

duration: 7min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 3: Gesture Recogniser Summary

**Uno's gesture recogniser ported into a tree-independent `uno-input` crate: Tapped, DoubleTapped, RightTapped, pump-clock Holding and drag start with Uno's constants, proven by 30 ported upstream tests and 19 behaviour tests.**

## Performance

- **Duration:** 7 min
- **Started:** 2026-12-18T03:14:15Z
- **Completed:** 2026-12-18T03:21:51Z
- **Tasks:** 3
- **Files modified:** 12 (10 created, 2 modified)

## Accomplishments
- New workspace crate `crates/uno-input` (`uno-types` + `uno-dispatch` only; `#![forbid(unsafe_code)]`; no `uno-element`).
- `GestureRecognizer` with `process_down_event`, `process_move_events`, `process_up_event`, `process_cancel`, `complete_gesture`, `drain_events`, `set_notify`, `can_be_double_tap`, `is_hold`/`is_long_press`, and the `GestureEvent` queue (manipulation variants reserved by name for 05-05).
- Uno constants verbatim: `TAP_MAX_X_DELTA`/`TAP_MAX_Y_DELTA` 10, `MULTI_TAP_MAX_DELAY_MICROSECONDS` 500_000, `HOLD_MIN_DELAY_MICROSECONDS` 800_000, `HOLD_MIN_PRESSURE` 0.75, `DRAG_WITH_TOUCH_MIN_DELAY_MICROSECONDS` 300_000.
- Holding runs on one `DispatcherTimer` per active gesture on the pump clock (800 ms), stopped and unregistered on end, cancel and recogniser drop; timer-driven events invoke the notify hook after the state borrow is dropped.
- 30 upstream rows ported under mapped snake_case names (all 30 pass); 41 manipulation/inertia rows marked `awaiting:05-05:manipulation`; D-12 deviation recorded.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer - the uno-input crate recognises one tap end to end on the fake clock** - `b1cff11` (feat)
2. **Task 2: DoubleTapped, RightTapped, Holding and drag start with Uno's thresholds** - `e17a0b4` (feat)
3. **Task 3: Port the gesture rows of Given_GestureRecognizer.cs, inventory the file, record the D-12 deviation** - `013f62f` (test)

**Plan metadata:** committed separately after this SUMMARY.

_Note: Task 2 was TDD-ordered (tests written first and run: 10 failed on assertions before implementation, 9 passed because they asserted absence); the plan's single `feat(input)` commit carries tests + implementation._

## Files Created/Modified
- `crates/uno-input/Cargo.toml` - crate manifest (`uno-types`, `uno-dispatch`)
- `crates/uno-input/src/lib.rs` - crate root, `#![forbid(unsafe_code)]`
- `crates/uno-input/src/pointer_sample.rs` - `DeviceType`, `PointerSample`, pointer identifiers
- `crates/uno-input/src/gesture_settings.rs` - `GestureSettings` flags with every upstream member/value
- `crates/uno-input/src/gesture.rs` - per-pointer `Gesture` state machine, holding timer, `DragTracker`, constants
- `crates/uno-input/src/gesture_recognizer.rs` - `GestureRecognizer`, `GestureEvent`, `HoldingState`, `DraggingState`, notify hook
- `crates/uno-input/tests/gesture_recognizer.rs` - 19 behaviour tests + 30 ported upstream tests (49 total)
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs.json` - 71-row inventory
- `tracking/deviations/05-03-gesture-recognition-follows-uno.md` - D-12 record
- `.planning/phases/05-input-focus-gestures-and-popups/deferred-items.md` - capture tooling issue
- `Cargo.toml`, `Cargo.lock` - workspace dependency and member entry

## Decisions Made
- Double tap is emitted as `GestureEvent::Tapped { tap_count: 2 }` (Uno's `TappedEventArgs` model); no separate `DoubleTapped` event variant.
- Holding pressure threshold applies to touch/pen contacts; mouse holding (with `HOLD_WITH_MOUSE`) is not pressure-gated because Windows mouse reports a fixed pressure.
- Drag start implements the single-pointer drag subset of Uno's `Manipulation` (the full manipulation engine belongs to plan 05-05).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `cargo xtask port-status --capture` cannot run repo-wide; inventory generated with the same schema**
- **Found during:** Task 3 (upstream test inventory)
- **Issue:** `--capture` validates every cited upstream path first and fails with exit 3 on the pre-existing `crates/uno-binding/src/property_path_listener.rs` citing `winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp`, which does not exist at that commit in `X:/src/microsoft-ui-xaml`. Replaying the xtask parser also showed it stops at `#if RUNTIME_NATIVE_AOT` guards and would miss 16 of the 71 rows.
- **Fix:** Generated `Given_GestureRecognizer.cs.json` with the capture schema (repo, sha, path, blob, sorted tests) from the pinned Uno blob, all 71 rows with dispositions; `cargo xtask port-status --check` passes against it (30/71 ported, 30/30 passing).
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs.json`, `.planning/phases/05-input-focus-gestures-and-popups/deferred-items.md`
- **Verification:** `cargo xtask port-status --check` exit 0; row `crates/uno-input/src/gesture_recognizer.rs | - | 30/71 | 30/30`.
- **Committed in:** `013f62f` (Task 3 commit)

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** None on scope; the inventory matches the capture format and is stricter (all 71 rows). The pre-existing citation/parser bugs are logged in `deferred-items.md` for a tracker-hygiene task.

## Issues Encountered
- The fresh worktree lacks the gitignored `.cache/nuget/.../libSkiaSharp.dll`; workspace tests were run with `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` (read-only against the main checkout's fetched library). Without it, pre-existing Skia-backed tests fail on library load, unrelated to this plan.

## Verification
- `cargo test -p uno-input` — 49 passed, 0 failed.
- `cargo xtask stub-gate` — exit 0.
- `cargo xtask core-purity` — exit 0 (includes `crates/uno-input`).
- `cargo xtask port-status --check` (with `UNO_SKIA_LIB` set) — exit 0; gesture_recognizer.rs 30/71 ported, 30/30 passing.
- `cargo clippy --workspace --all-targets -- -D warnings` — exit 0.
- `cargo test --workspace --no-fail-fast` (with `UNO_SKIA_LIB` set) — exit 0.
- Tracer feedback gate: Task 1 `<verify>` re-run and passed; expanded to Task 2.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- `uno-input` is ready for plan 05-05 to add the manipulation/inertia engine (variants reserved in `GestureEvent`) and for 05-10 to convert `window_input` into `PointerSample` and raise routed gesture events.
- Shared requirement TREE-05 is declared by 05-03, 05-05, 05-07 and 05-10; left for the orchestrator's post-wave requirements pass.

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

