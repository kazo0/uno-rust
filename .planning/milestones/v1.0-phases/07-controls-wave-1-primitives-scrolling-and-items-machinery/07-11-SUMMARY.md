---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 11
subsystem: uno-element frame pipeline
tags: [composition-target, rendering, phased-work, frame-pipeline]
status: complete
requires: []
provides:
  - composition_target::add_rendering_handler / remove_rendering_handler / RenderingToken / has_rendering_handlers
  - composition_target::register_phased_work / unregister_phased_work / PhasedWorkToken
affects: [fling/wheel inertia (D-01), ViewportManagerWithPlatformFeatures (D-07), ItemsRepeater BuildTreeScheduler (07-30)]
tech-stack:
  added: []
  patterns: [fn-pointer + usize ctx registries with never-reused ids, snapshot-before-raise (ADR 0003)]
key-files:
  created:
    - crates/uno-element/tests/rendering.rs
  modified:
    - crates/uno-element/src/composition_target.rs
key-decisions:
  - "RenderingTime is the now_ns passed to time_manager::tick in the same frame (identical to GetLastTickTime); no new uno-anim getter was added"
  - "Phased-work callbacks stay registered until unregistered and are called every frame; returning true only requests another frame"
  - "Extra layout passes run only when a Rendering handler or phased-work callback actually ran, so idle trees do not raise LayoutUpdated twice"
requirements-completed: [LAYT-05, LAYT-04]
duration: 15 min
completed: 2026-12-19
actuals:
  tokens: 3600
  tasks: 2
  commits: 2
plan_head_before: 603332a57fecdcda7d12c6fc314da31c7c8de3c0
plan_head_after: cd672a133c922d9e662f29c52e362918f21c82bf
coverage:
  - deliverable: "CompositionTarget.Rendering raised between two layout passes with pump time"
    human_judgment: false
    verification:
      - kind: test
        ref: crates/uno-element/tests/rendering.rs#rendering_handler_runs_between_layout_passes
        status: pass
  - deliverable: "Rendering subscriber keeps prepare_frame requesting frames"
    human_judgment: false
    verification:
      - kind: test
        ref: crates/uno-element/tests/rendering.rs#rendering_subscriber_keeps_frames_flowing
        status: pass
  - deliverable: "Subscribe/unsubscribe inside a handler applies next frame without panic"
    human_judgment: false
    verification:
      - kind: test
        ref: crates/uno-element/tests/rendering.rs#subscription_changes_during_rendering_apply_next_frame
        status: pass
  - deliverable: "Phased-work hook after the second layout pass with 40 ms pump-time budget"
    human_judgment: false
    verification:
      - kind: test
        ref: crates/uno-element/tests/rendering.rs#phased_work_runs_after_second_layout_with_budget
        status: pass
---

# Phase 07 Plan 11: CompositionTarget.Rendering and Phased-Work Hook Summary

`prepare_frame` now raises `CompositionTarget.Rendering` after the first layout pass (WinUI `CallPerFrameCallback` placement, xcpcore.cpp), lays out again when a handler ran, then runs phased-work callbacks with BuildTreeScheduler's 40 ms budget and lays out again. Both registries hold function pointers plus a `usize` context, and both feed the needs-frame result. The core reads no clock.

## Accomplishments
- Rendering registry (`add_rendering_handler`, `remove_rendering_handler`, `has_rendering_handlers`, `RenderingToken`); RenderingTime is the frame's tick time.
- Phased-work registry (`register_phased_work`, `unregister_phased_work`, `PhasedWorkToken`); budget `40_000_000` ns measured against pump time.
- Needs-frame fold: a Rendering subscriber or a callback that reports remaining work keeps frames coming.
- Both registries copy their entries before raising, so add/remove from inside a callback takes effect on the next frame (ADR 0003).
- Module header gains `winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp`.

## Task Commits
| Task | Commit | Message |
|------|--------|---------|
| 1 (tracer) | 7d635a1 | feat(element): CompositionTarget.Rendering in prepare_frame (LAYT-05) |
| 2 (tdd) | cd672a1 | feat(element): phased-work hook and re-entrant Rendering subscriptions (LAYT-04) |

## Verification
- `cargo test -p uno-element --test rendering`: 4 passed
- `cargo test -p uno-element --test storyboard_frame`: 1 passed
- `cargo test -p uno-element` (all 60 test binaries): 0 failures
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0
- Acceptance greps: `add_rendering_handler` ≥1, `src/dxaml/xcp/core/dll/xcpcore.cpp` 1, `CallPerFrameCallback` ≥1, `register_phased_work` 2, `40_000_000` 1, `--list` shows 4 tests

## TDD Gate Compliance
Task 2's tests were written first and failed to compile because `register_phased_work` and `unregister_phased_work` did not exist yet (RED). The implementation then made all 4 pass (GREEN). The RED and GREEN steps went into one commit, as the plan asked for one task-level commit message.

## Deviations from Plan

**1. [Rule 3 - Blocking] Copied `.cache/` (libSkiaSharp) into the worktree**
- Found during: Task 2 verify. `storyboard_frame` could not load libSkiaSharp in the fresh worktree.
- Fix: copied `X:/src/uno-rust/.cache` into the worktree, as the environment note directs. The directory is gitignored and was not committed.

**2. Snapshot-before-raise landed in Task 1**
- Task 1 already copies the handler list before raising, because the raise would hold a borrow across callouts without it. Task 2 added the re-entrancy test.

**3. RenderingTime source**
- RenderingTime is the `now_ns` that `prepare_frame` passed to `time_manager::tick`. That is the same value as WinUI's `GetLastTickTime`, so `uno-anim` needed no new getter.

**Total deviations:** 1 auto-fixed (environment), 2 notes. **Impact:** none on scope.

## Known Stubs
None.

## Next
07-30 ports BuildTreeScheduler on top of `register_phased_work`. That plan records the deviation that QPCTimer becomes pump time.

## Self-Check: PASSED
- FOUND: crates/uno-element/tests/rendering.rs, crates/uno-element/src/composition_target.rs
- FOUND: 7d635a1, cd672a1 (ancestors of HEAD)
