---
phase: 05-input-focus-gestures-and-popups
plan: 05
subsystem: input
tags: [manipulation, inertia, gestures, uno-input, tree-05, d-12, fake-clock]

# Dependency graph
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: 05-03 GestureRecognizer, GestureEvent queue, PointerSample, GestureSettings, 30 ported gesture rows
  - phase: 03-layout-composition-text-and-first-pixels
    provides: DispatcherTimer/DispatcherQueue on the pump clock (uno-dispatch)
provides:
  - "Manipulation state machine: Starting/Started/Delta/InertiaStarting/Completed, drag events, start/delta thresholds, rails"
  - "ManipulationDelta, ManipulationVelocities, Thresholds and Uno's start/delta/inertia/velocity tables"
  - "InertiaProcessor: 30 Hz DispatcherTimer on the pump clock, 0.001/0.0001/0.001 defaults, desired-end overrides, validated decelerations"
  - "crates/uno-input/tests/manipulation.rs: 55 tests (14 behaviour + 41 ported Given_GestureRecognizer rows)"
  - "Given_GestureRecognizer.cs.json closed: 71/71 ported, 71/71 passing"
  - "tracking/deviations/05-05-manipulation-inertia-follows-uno.md (D-12 record for manipulation/inertia)"
affects: [05-07, 05-10, uno-element gesture routing, every scrolling control]

# Actuals (#2632) — pairs with the plan's `estimate` on the same scale (chars/4 over the realized diff)
actuals:
  tokens: 43158
  tasks: 3
  commits: 4
  plan_head_before: 06838969731cb7b511d19e554cd4c96da4d9a207
  plan_head_after: aab08c9c98f46b47e45e5562a58f8236150b28a1

tech-stack:
  added: []
  patterns:
    - "Uno's Windows.Foundation.Point f32 storage reproduced with point_f32 on every written point"
    - "RollingHistory (10 samples, 100 ms) velocity window; timestamps clamped with saturating_sub"
    - "Inertia timer registered in a thread-local owner map; borrow dropped before the notify hook (ADR 0003)"
    - "Inertia parameter setters validate and recompute configuration; non-finite/non-positive deceleration rejected"

key-files:
  created:
    - crates/uno-input/src/manipulation_types.rs
    - crates/uno-input/src/manipulation.rs
    - crates/uno-input/src/inertia_processor.rs
    - crates/uno-input/tests/manipulation.rs
    - tracking/deviations/05-05-manipulation-inertia-follows-uno.md
  modified:
    - crates/uno-input/src/lib.rs
    - crates/uno-input/src/gesture.rs
    - crates/uno-input/src/gesture_recognizer.rs
    - crates/uno-input/tests/gesture_recognizer.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs.json

key-decisions:
  - "Uno's Point stores f32 internally; the engine rounds every written point through f32 so cumulative/delta values match Uno's expected numbers within the upstream 1e-5 tolerance"
  - "Drag is carried by Uno's Manipulation (replacing 05-03's DragTracker); the internal ManipulationStarting event is therefore raised for drag manipulations too"
  - "Inertia runs on a 1/30 s DispatcherTimer; upstream inertia rows pump at the upstream 25 fps (40 ms) frame so the timer fires once per pump and the elapsed curves match RunInertiaSync exactly"
  - "Desired-end and deceleration setters validate on the active inertia run; NaN, zero, negative or non-finite deceleration is rejected and the default kept (T-05-11)"
  - "Uno's internal DragReady timer and ManipulationConfigured/ManipulationAborted events are not exposed by the GestureEvent queue (recorded in the D-12 deviation)"

patterns-established:
  - "ManipulationChangeSet/ManipulationCommit model: delta is computed from the sum of committed deltas so cumulative never drifts"
  - "InertiaProcessor keeps its last-tick state so Completed after inertia reports the final cumulative"
  - "Port harness UpstreamSut mirrors Uno's GestureRecognizerTestExtensions and ManipulationRecorder validators"

requirements-completed: [TREE-05]

coverage:
  - id: D1
    description: "Manipulation state machine raises Starting, Started, Delta and Completed in order with Uno's touch/mouse start and delta thresholds; drag runs through the same engine"
    requirement: TREE-05
    verification:
      - kind: unit
        ref: "crates/uno-input/tests/manipulation.rs#manipulation_tracer_one_finger_drag_raises_started_delta_and_completed"
        status: pass
      - kind: unit
        ref: "crates/uno-input/tests/manipulation.rs#manipulation_mouse_starts_after_four_pixels"
        status: pass
      - kind: unit
        ref: "crates/uno-input/tests/gesture_recognizer.rs (15 drag tests through Manipulation)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Two-pointer scale, expansion and rotation about the centre; rails lock the dominant axis; velocity over the 10-sample/100 ms window with clamped spans"
    requirement: TREE-05
    verification:
      - kind: unit
        ref: "crates/uno-input/tests/manipulation.rs#manipulation_two_touches_scale_and_expansion"
        status: pass
      - kind: unit
        ref: "crates/uno-input/tests/manipulation.rs#manipulation_two_touches_rotation"
        status: pass
      - kind: unit
        ref: "crates/uno-input/tests/manipulation.rs#manipulation_rails_lock_dominant_axis"
        status: pass
      - kind: unit
        ref: "crates/uno-input/tests/manipulation.rs#manipulation_velocity_repeated_and_backwards_timestamps_stay_finite"
        status: pass
    human_judgment: false
  - id: D3
    description: "InertiaProcessor decelerates on the pump-driven 30 Hz DispatcherTimer, honours desired end and caller deceleration, rejects invalid decelerations and always reaches Completed"
    requirement: TREE-05
    verification:
      - kind: unit
        ref: "crates/uno-input/tests/manipulation.rs#manipulation_inertia_flick_decays_to_completed"
        status: pass
      - kind: unit
        ref: "crates/uno-input/tests/manipulation.rs#manipulation_inertia_desired_displacement_ends_at_displacement"
        status: pass
      - kind: unit
        ref: "crates/uno-input/tests/manipulation.rs#manipulation_inertia_caller_deceleration_stop_time"
        status: pass
      - kind: unit
        ref: "crates/uno-input/tests/manipulation.rs#manipulation_inertia_rejects_invalid_deceleration"
        status: pass
      - kind: unit
        ref: "crates/uno-input/tests/manipulation.rs#manipulation_inertia_complete_gesture_stops_timer"
        status: pass
      - kind: unit
        ref: "crates/uno-input/tests/manipulation.rs#manipulation_inertia_aborted_by_new_pointer_down"
        status: pass
    human_judgment: false
  - id: D4
    description: "All 71 rows of Given_GestureRecognizer.cs are ported or n/a; no row remains awaiting 05-05"
    requirement: TREE-05
    verification:
      - kind: integration
        ref: "cargo xtask port-status --check (crates/uno-input/src/manipulation.rs 71/71 ported, 71/71 passing)"
        status: pass
    human_judgment: false

duration: 9min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 5: Manipulation Engine and Inertia Processor Summary

**Uno's manipulation state machine and InertiaProcessor ported into `uno-input`: multi-pointer translation, scale, rotation and expansion with Uno's thresholds, a 10-sample/100 ms velocity window and pump-clock inertia, proven by 55 tests and a closed 71/71 Given_GestureRecognizer inventory.**

## Performance

- **Duration:** 9 min
- **Started:** 2026-12-18T03:33:28Z
- **Completed:** 2026-12-18T03:42:46Z
- **Tasks:** 3
- **Files modified:** 10 (5 created, 5 modified)

## Accomplishments
- `manipulation_types.rs`: `ManipulationDelta` (`EMPTY`, `is_empty`, `Add`, `is_significant`), `ManipulationVelocities`, `Thresholds` and Uno's start/delta/inertia/velocity tables carried verbatim.
- `manipulation.rs`: `Manipulation` state machine (Starting, Started, Inertia, Completed) with pointer set, centre/angle/distance maths, rotation quadrant normalisation, rails, drag events, the 10-sample/100 ms `RollingHistory` velocity window and the commit/delta/cumulative model. `GestureRecognizer` routes down/move/up/cancel and `complete_gesture` into it.
- `inertia_processor.rs`: `DEFAULT_FRAME_PER_SECONDS = 30` on a pump-driven `DispatcherTimer`, defaults 0.001 / 0.0001 / 0.001, desired-end and caller deceleration overrides, non-finite/non-positive deceleration rejection (T-05-11) and per-axis completion; spans are clamped non-negative (T-05-12).
- `tests/manipulation.rs`: 55 tests — the tracer, 13 behaviour tests on the fake clock, and all 41 ported rows of `Given_GestureRecognizer.cs` with Uno's `ManipulationRecorder` validators and expected values.
- `Given_GestureRecognizer.cs.json`: all 71 rows `ported`; `cargo xtask port-status --check` reports 71/71 ported, 71/71 passing.
- D-12 deviation record for the manipulation and inertia files added beside 05-03's gesture record.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer - a one-finger drag yields Starting, Started, Delta and Completed with cumulative translation** - `a9744ec` (feat)
2. **Task 2: Multi-pointer scale and rotation, device thresholds, velocities and the inertia processor** - `ab3d4d3` (feat)
3. **Task 3: Port the remaining Given_GestureRecognizer rows and close the inventory** - `a5c9eb7` (test)
4. **D-12 deviation record for manipulation/inertia** - `aab08c9` (docs)

**Plan metadata:** committed separately after this SUMMARY.

_Note: Task 2 was TDD-ordered. The 13 behaviour tests were added first and run: the test binary failed to compile because `uno_input::inertia_processor` and the inertia configuration setters did not exist yet (8 errors); the engine extensions were then written and all 14 manipulation tests passed. The plan's single `feat(input)` commit carries tests + implementation, as in 05-03._

## Files Created/Modified
- `crates/uno-input/src/manipulation_types.rs` - `ManipulationDelta`, `ManipulationVelocities`, `Thresholds`, threshold tables, `point_f32`
- `crates/uno-input/src/manipulation.rs` - `Manipulation` state machine, drag handling, velocity window, inertia start decision
- `crates/uno-input/src/inertia_processor.rs` - `InertiaProcessor`, 30 Hz pump timer, deceleration/desired-end configuration and validation
- `crates/uno-input/src/lib.rs` - exports the three new modules
- `crates/uno-input/src/gesture.rs` - drag tracker removed (drag is carried by `Manipulation` as upstream)
- `crates/uno-input/src/gesture_recognizer.rs` - manipulation event payloads, routing, coasting/abort flags and inertia setters
- `crates/uno-input/tests/manipulation.rs` - tracer, behaviour tests, ported rows and the upstream-style validators/harness
- `crates/uno-input/tests/gesture_recognizer.rs` - drag tests drain the internal `ManipulationStarting` event
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Input/Given_GestureRecognizer.cs.json` - 41 rows flipped to `ported`
- `tracking/deviations/05-05-manipulation-inertia-follows-uno.md` - D-12 record for the manipulation and inertia files

## Decisions Made
- Reproduced Uno's `Windows.Foundation.Point` f32 storage with `point_f32` on every point written into manipulation state; this makes the ported inertia cumulative values (1092.40002441406, -110.240005f) match within the upstream 1e-5 tolerance.
- Upstream inertia rows pump the 30 Hz timer at the upstream 25 fps frame (40 ms), where the timer fires once per pump, so the elapsed-time curves and tick counts match `RunInertiaSync` exactly; the Task 2 behaviour test pumps at exact 1/30 s steps.
- Drag events now come from `Manipulation` (Uno's structure); the 05-03 `DragTracker` was removed.
- Inertia configuration setters act on the active inertia run; they validate, reject invalid values and recompute the derived deceleration, and the engine defensively falls back to the defaults if a non-positive/non-finite deceleration ever reaches it.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Existing drag tests updated for the manipulation event stream**
- **Found during:** Task 1 (tracer)
- **Issue:** Replacing 05-03's `DragTracker` with Uno's `Manipulation` made drag manipulations also raise the internal `ManipulationStarting` event, so the 12 existing drag tests in `tests/gesture_recognizer.rs` failed on exact event-list assertions.
- **Fix:** Added a `drain_dragging` helper that filters `ManipulationStarting`; the drag tests continue to assert the `Dragging` stream.
- **Files modified:** crates/uno-input/tests/gesture_recognizer.rs
- **Verification:** all 49 tests in `gesture_recognizer.rs` pass.
- **Committed in:** `a9744ec` (Task 1 commit)

**2. [Rule 2 - Missing Critical] D-12 deviation record for the manipulation and inertia files**
- **Found during:** Task 3 (closing the inventory)
- **Issue:** The 05-03 deviation record lists only the gesture files, while the plan's inertia constants and threshold tables live in `manipulation.rs`, `manipulation_types.rs` and `inertia_processor.rs` (D-12 applies to them too).
- **Fix:** Added `tracking/deviations/05-05-manipulation-inertia-follows-uno.md` with the upstream citations and the two internal Uno events this engine does not expose (`DragReady`, `ManipulationConfigured`/`ManipulationAborted`).
- **Files modified:** tracking/deviations/05-05-manipulation-inertia-follows-uno.md
- **Verification:** `cargo xtask port-status --check` exit 0.
- **Committed in:** `aab08c9`

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 missing critical)
**Impact on plan:** None on scope; both are record-keeping/event-stream adjustments required by the port structure.

## Issues Encountered
- The fresh worktree lacks the gitignored `.cache/nuget/.../libSkiaSharp.dll`; workspace tests and `cargo xtask port-status --check` were run with `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` (read-only against the main checkout's fetched library). Without it, pre-existing Skia-backed tests fail on library load, unrelated to this plan.
- The tracer test's velocity expectation was updated in Task 2 from the simple delta/elapsed value to Uno's 100 ms history-window value (40 px over 24 ms), which is the upstream rule the engine now implements.

## Verification
- `cargo test -p uno-input` — 104 passed (49 gesture_recognizer + 55 manipulation), 0 failed.
- `cargo xtask stub-gate` — exit 0.
- `cargo xtask core-purity` — exit 0 (no clock/thread/sleep in `crates/uno-input`).
- `cargo xtask port-status --check` (with `UNO_SKIA_LIB` set) — exit 0; `manipulation.rs` 71/71 ported, 71/71 passing.
- `cargo clippy --workspace --all-targets -- -D warnings` — exit 0.
- `cargo test --workspace --no-fail-fast` (with `UNO_SKIA_LIB` set) — exit 0.
- Tracer feedback gate: Task 1 `<verify>` re-run and passed in auto mode; expanded to Task 2.
- Threat register: T-05-11 (non-finite/zero/negative deceleration, unreachable desired end) — validated and rejected, default kept, bounded pump loops with Completed asserted; T-05-12 (zero/negative time spans) — clamped with `saturating_sub`, zero span yields zero velocity, two dedicated tests.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- `uno-input` exposes the full manipulation and inertia engine for 05-07 (oracle replay), 05-10 (`window_input` → routed manipulation events) and every scrolling control.
- Shared requirement TREE-05 is declared by 05-03, 05-05, 05-07 and 05-10; left for the orchestrator's post-wave requirements pass.
- Note for the oracle (05-07): the inertia timer fires once per pump, so a host pumping at 60 Hz sees ticks every second frame (30 Hz) while a 25 Hz pump sees the upstream `RunInertiaSync` cadence.

---

*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED
- Created files exist: crates/uno-input/src/manipulation.rs, crates/uno-input/src/manipulation_types.rs, crates/uno-input/src/inertia_processor.rs, crates/uno-input/tests/manipulation.rs, tracking/deviations/05-05-manipulation-inertia-follows-uno.md.
- Commits exist and are ancestors of HEAD: a9744ec, ab3d4d3, a5c9eb7, aab08c9.
