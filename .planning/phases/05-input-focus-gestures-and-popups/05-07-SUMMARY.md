---
phase: 05-input-focus-gestures-and-popups
plan: 07
subsystem: input
tags: [oracle, gesture, inertia, manipulation, uno-input, d-13, tree-05]

# Dependency graph
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: 05-03 GestureRecognizer and gesture events; 05-05 Manipulation + InertiaProcessor on the pump clock
  - phase: 03-layout-composition-text-and-first-pixels
    provides: layout-oracle pattern (C# oracle against the pinned Uno checkout)
provides:
  - "tools/oracles/gesture-oracle: C# runner over Uno's GestureRecognizer at 2644c82a6f, JSON writer, run.ps1"
  - "tests/oracle/gesture/<script>.json for 15 scripts and tests/oracle/gesture/README.md (schema, tolerance, ceiling, measured error)"
  - "crates/uno-input/tests/gesture_oracle.rs: one replay test per script plus tolerance_within_ceiling"
  - "serde/serde_json dev-dependencies on uno-input"
affects: [05-10, 05-20, uno-element gesture routing, scrolling controls]

# Actuals (#2632) — pairs with the plan's `estimate` on the same scale (chars/4 over the realized diff)
actuals:
  tokens: 109072
  tasks: 2
  commits: 2
  plan_head_before: d92e62cb469b8d49e970d11983f34329d94134b1
  plan_head_after: 3afe157e9e49c31744a7e064cc5ca4917fc2e5aa

tech-stack:
  added: []
  patterns:
    - "Oracle runs Uno's GestureRecognizer inside the headless host so DispatcherQueue.GetForCurrentThread works; scripts run synchronously so no wall-clock timer fires"
    - "Internal Uno seams (PointerPoint ctor, PointerPointProperties setters, InertiaProcessor.Process/IsRunning, IsInertial, PointerId) reached via reflection"
    - "Inertia stepped 40 ms per tick (Uno RunInertiaSync, 25 fps); Rust replay pumps its 30 Hz pump timer at 40 ms steps, one fire per pump"
    - "Event time stamped externally from the driving clock (sample timestamp or tick index), so oracle and Rust agree on µs timestamps"

key-files:
  created:
    - tools/oracles/gesture-oracle/GestureOracle.csproj
    - tools/oracles/gesture-oracle/Program.cs
    - tools/oracles/gesture-oracle/run.ps1
    - tests/oracle/gesture/README.md
    - tests/oracle/gesture/flick-right-touch.json
    - tests/oracle/gesture/flick-diagonal-touch.json
    - tests/oracle/gesture/slow-drag-no-inertia-touch.json
    - tests/oracle/gesture/mouse-drag.json
    - tests/oracle/gesture/pen-drag.json
    - tests/oracle/gesture/pinch-out.json
    - tests/oracle/gesture/pinch-in.json
    - tests/oracle/gesture/rotate-90.json
    - tests/oracle/gesture/pinch-and-rotate.json
    - tests/oracle/gesture/flick-then-touch-down.json
    - tests/oracle/gesture/flick-translate-x-only.json
    - tests/oracle/gesture/tap.json
    - tests/oracle/gesture/double-tap.json
    - tests/oracle/gesture/right-tap-mouse.json
    - tests/oracle/gesture/hold-touch.json
    - crates/uno-input/tests/gesture_oracle.rs
  modified:
    - crates/uno-input/Cargo.toml
    - Cargo.lock

key-decisions:
  - "Uno's PointerPoint ctor, PointerPointProperties setters, RunInertiaSync/InertiaProcessor.Process and the IsInertial/PointerId members are internal; the oracle reads them by reflection (Uno's own unit tests use InternalsVisibleTo)"
  - "Uno's ManipulationStarting is internal and never reaches its public event stream; the Rust replay filters its own ManipulationStarting events before comparing, so the comparison covers the public event sequence"
  - "The oracle sets UseCompositionTimer=false on ManipulationInertiaStarting so inertia ticks are stepped synchronously with no concurrent frame tick; the timer selection does not change the numbers"
  - "Starting tolerance kept unchanged (0.01 px translation/expansion/position, 0.01 deg rotation, 0.0001 scale, 0.001 relative velocity): measured maximum error across all 15 scripts is f64 rounding noise (<=1.2e-13)"
  - "Event times are exact (µs): the oracle stamps each event from the sample timestamp or the 40 ms inertia tick index, the Rust replay stamps from its pump time"

requirements-completed: [TREE-05]

coverage:
  - id: D1
    description: "A C# oracle under tools/oracles/gesture-oracle runs Uno's GestureRecognizer at 2644c82a6f on scripted input and writes per-event time, kind, delta, cumulative and velocities as JSON"
    requirement: TREE-05
    verification:
      - kind: command
        ref: "pwsh -NoProfile -File tools/oracles/gesture-oracle/run.ps1 -Script flick-right-touch (deterministic; regenerated files byte-identical)"
        status: pass
    human_judgment: false
  - id: D2
    description: "The Rust engine replays every oracle script on the fake clock and matches the event sequence exactly and the numbers within the stated tolerance; wrong-commit files are refused"
    requirement: TREE-05
    verification:
      - kind: integration
        ref: "crates/uno-input/tests/gesture_oracle.rs (15 replay tests, all pass)"
        status: pass
      - kind: unit
        ref: "crates/uno-input/tests/gesture_oracle.rs#tolerance_within_ceiling"
        status: pass
    human_judgment: false
  - id: D3
    description: "tests/oracle/gesture/README.md records the script list, schema, regeneration command, tolerance, ceiling and measured maximum error"
    requirement: TREE-05
    verification:
      - kind: command
        ref: "tests/oracle/gesture/README.md committed with 15 scripts; measured error table matches the run"
        status: pass
    human_judgment: false

duration: 9min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 7: Gesture Oracle and Replay Summary

**Uno's GestureRecognizer run at the pin over 15 scripted flicks, drags, pinches, rotations and taps, its event streams committed as JSON, and the Rust engine replayed against every trace to exact event sequence and f64-rounding agreement.**

## Performance

- **Duration:** 9 min
- **Started:** 2026-12-18T03:44:00Z
- **Completed:** 2026-12-18T03:53:16Z
- **Tasks:** 2
- **Files modified:** 22 (20 created, 2 modified)

## Accomplishments
- `tools/oracles/gesture-oracle`: `GestureOracle.csproj` mirrors layout-oracle's `UnoSrc` project-reference setup; `Program.cs` holds the script table, drives Uno's `GestureRecognizer` on the headless host, and writes sorted-key JSON with `uno_commit`, `script`, `device`, `settings`, `samples` and `events`; `run.ps1` regenerates one script or all.
- 15 committed traces in `tests/oracle/gesture`: `flick-right-touch`, `flick-diagonal-touch`, `slow-drag-no-inertia-touch`, `mouse-drag`, `pen-drag`, `pinch-out`, `pinch-in`, `rotate-90`, `pinch-and-rotate`, `flick-then-touch-down`, `flick-translate-x-only`, `tap`, `double-tap`, `right-tap-mouse`, `hold-touch`.
- `crates/uno-input/tests/gesture_oracle.rs`: replay harness on the fake pump clock, one test per script (named after it) and `tolerance_within_ceiling`; refuses any file whose `uno_commit` is not `2644c82a6f5ab02a9693c756fb7183c38c9b3217`; prints the first differing event and both values on mismatch.
- `tests/oracle/gesture/README.md`: script table, JSON schema, regeneration command, tolerance in force, binding ceiling, and the measured maximum error per quantity (f64 rounding noise, ≤1.2e-13).
- `serde`/`serde_json` added as dev-dependencies of `uno-input` (workspace entries, already in `Cargo.lock`).

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer - one flick script generated by the C# oracle and replayed by the Rust engine** - `b0b890a` (test)
2. **Task 2: The remaining oracle scripts, the recorded tolerance and deviation handling** - `3afe157` (test)

**Plan metadata:** committed separately after this SUMMARY.

## Files Created/Modified
- `tools/oracles/gesture-oracle/GestureOracle.csproj` - oracle project against the pinned Uno checkout
- `tools/oracles/gesture-oracle/Program.cs` - script table, reflection over Uno's internal recogniser seams, JSON writer
- `tools/oracles/gesture-oracle/run.ps1` - regeneration script (`-Script <name>` or all)
- `tests/oracle/gesture/*.json` - 15 committed traces generated from Uno at `2644c82a6f`
- `tests/oracle/gesture/README.md` - scripts, schema, tolerance, ceiling, measured error
- `crates/uno-input/tests/gesture_oracle.rs` - replay harness, 15 script tests, `tolerance_within_ceiling`
- `crates/uno-input/Cargo.toml`, `Cargo.lock` - `serde`/`serde_json` dev-dependencies

## Decisions Made
- Reached Uno's internal seams by reflection (PointerPoint ctor, PointerPointProperties setters, `InertiaProcessor.Process`/`IsRunning`, `IsInertial`, `PointerId`): the oracle is an external assembly and Uno has no public constructor for PointerPoint or public `RunInertiaSync`.
- Excluded Uno's internal `ManipulationStarting` event from the comparison; the Rust engine queues it for its owner and it is covered by the ported unit tests.
- Stepped inertia at 40 ms per tick (Uno's `RunInertiaSync` at 25 fps), matching the 05-05 upstream-row cadence; `UseCompositionTimer=false` keeps ticks synchronous.
- Kept the starting tolerance unchanged — measured error is rounding noise far below it.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- Observed (not exercised by any script, pre-existing, not changed here): Uno's `Gesture.HasExceedMinHoldPressure` is set but never read at this pin, while the Rust port's `meets_hold_pressure` gates Holding on the 0.75 pressure threshold. `hold-touch` uses pressure 0.9 so both agree; the divergence should be checked when the gesture port is next touched.
- The oracle's first regeneration revealed two driver bugs that were fixed before committing: the inertia tick index was not reset when a second inertia run started (`flick-then-touch-down`), and the Rust replay treated the last drained event as new on every sample. After the fixes all 15 scripts matched.

## Verification
- `cargo test -p uno-input --test gesture_oracle` — 16 passed (15 scripts + `tolerance_within_ceiling`).
- `cargo test -p uno-input` — 120 passed (16 oracle + 49 gesture_recognizer + 55 manipulation).
- `cargo xtask core-purity` — exit 0.
- `cargo xtask stub-gate` — exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings` — exit 0.
- `pwsh -NoProfile -File tools/oracles/gesture-oracle/run.ps1` re-run left all 15 JSON files byte-identical (deterministic).
- Tracer feedback gate: Task 1 `<verify>` re-run and passed in auto mode; expanded to Task 2.
- Threat register: T-05-15 — every file carries `uno_commit` and the test asserts the pin; README records the regeneration command and measured error; `tolerance_within_ceiling` asserts the constants stay under the ceiling. T-05-SC — no package installs; `serde`/`serde_json` were already locked.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- `uno-input` has a committed reference corpus for gesture recognition, manipulation and inertia trajectories; 05-10 and later control work can extend the script table without new infrastructure.
- Shared requirement TREE-05 is declared by 05-03, 05-05, 05-07 and 05-10; left for the orchestrator's post-wave requirements pass.

---

*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED
- Created files exist: tools/oracles/gesture-oracle/{GestureOracle.csproj,Program.cs,run.ps1}, tests/oracle/gesture/README.md, 15 tests/oracle/gesture/*.json, crates/uno-input/tests/gesture_oracle.rs.
- Commits exist and are ancestors of HEAD: b0b890a, 3afe157.
