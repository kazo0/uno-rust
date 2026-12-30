---
phase: 12-drawing-faults-start-faults-and-mac-ci
plan: 01
subsystem: host-win32
tags: [render-thread, gl, softbuffer, winit, window-test, fault-injection]

requires: []
provides:
  - "RenderThread that starts without a target and outlives it: attach, detach, one event per job taken"
  - "HostConfig::gl_target (GlTargetHook): the injection point for faults of the GL surface"
  - "Fall back to software on the same window when GL fails before its first frame"
  - "surface_loss_win32: a test target that compares the pixels of a real window with the capture"
affects: [12-06, 12-09, phase-15, phase-16]

actuals:
  tokens: 11700
  tasks: 2
  commits: 4
  plan_head_before: d9234884531d8bf623e88c5d785edf1f420b852f
  plan_head_after: 67b3a83d1ea14076d7df69a8f6603e1d06744a72

tech-stack:
  added: []
  patterns:
    - "A window test has harness = false and starts itself once per scenario, because a process has one event loop"
    - "Code of a render target runs in one guard (guarded), which turns a panic into a message"

key-files:
  created:
    - apps/catalog/tests/surface_loss_win32.rs
  modified:
    - crates/uno-host-win32/src/render_thread.rs
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/lib.rs
    - crates/uno-host-win32/tests/render_thread.rs
    - crates/uno-host-win32/README.md
    - apps/hello/src/main.rs
    - apps/catalog/Cargo.toml
    - Cargo.lock

key-decisions:
  - "The message of a failed creation answers each job until the next attach, not only the first one"
  - "A panic in the drop of an old target is kept as the next Failed event only when no new target was made after it"

patterns-established:
  - "The host changes a surface by detach, then a new surface, then attach"

requirements-completed: []

coverage:
  - id: D1
    description: "The catalog window shows its page, drawn in software, when the GL surface cannot be made"
    requirement: APP-15
    verification:
      - kind: e2e
        ref: "cargo test -p catalog --test surface_loss_win32 (surface_loss::creation_fails)"
        status: pass
    human_judgment: false
  - id: D2
    description: "The render thread survives an error or a panic in the creation, a frame or the drop of a target, and each job gives one event"
    requirement: APP-15
    verification:
      - kind: unit
        ref: "cargo test -p uno-host-win32 --test render_thread"
        status: pass
    human_judgment: false
  - id: D3
    description: "Software drawing on a window that a hardware GL driver has used"
    requirement: APP-15
    verification: []
    human_judgment: true
    rationale: "This machine has GL 1.1 only. Plan 12-09 has the owner's check on a real GPU."

duration: 12min
completed: 2026-12-30
status: complete
---

# Phase 12 Plan 01: The surface fails, the page comes back in software Summary

**The render thread now outlives its target, and a catalog window whose GL surface cannot be made shows its page in software, proven on the pixels of the real window.**

## Performance

- **Duration:** about 12 min
- **Started:** 2026-12-30T00:00:22Z
- **Completed:** 2026-12-30T00:12:11Z
- **Tasks:** 2 of 2
- **Files:** 1 created, 8 modified

## Accomplishments

- `RenderThread::spawn` starts a thread without a target. `attach` hands over the function that makes one, `detach` returns once it is dropped on the render thread. A job without a target gives `Failed`.
- `on_failed` leads from a GL surface that has not presented to software on the same window. A bounded run goes on and ends with an error only when software fails too.
- `HostConfig::gl_target` puts a result in the place of the real GL creation. No flag, variable or file reaches it.
- `capture_at` counts presented frames, so a failed job does not shift the captured frame.
- The window test reads 100 grid points with `GetPixel` and compares them with the capture. It asks for at least 90 readable points, at least three colours, the fall back line on stderr, and the attempts that the hook saw.

## Task Commits

1. **Task 1, red:** `8c794225` test(12-01): add a window test for a GPU surface that cannot be made
2. **Task 1, green:** `630993ee` fix(12-01): show the page in software when the GPU surface cannot be made
3. **Task 2, red:** `ba5363e3` test(12-01): add tests for a render target that fails, panics or is lost
4. **Task 2, green:** `67b3a83d` fix(12-01): keep the render thread alive after a panic of its target

## Red and green

### Task 1

With the hook in place and `on_failed` and the thread unchanged (exit 1):

```
render failed: surface refused (injected)
surface_loss::creation_fails: surface refused (injected)
the scenario ended with exit code: 1
test surface_loss::creation_fails ... FAILED
```

This is the fault of the plan: the creation error ended the render thread and the run. After the fix (exit 0):

```
read 100 of 100 points, 9 colours, 0 differ
GL context unavailable (surface refused (injected)); falling back to the software context
test surface_loss::creation_fails ... ok
```

Check of the test itself: with the software present replaced by a resize only (a trial, not committed) the window stayed blank and the test failed: `read 100 of 100 points, 1 colours, 100 differ`.

### Task 2

Red after Task 1 (12 passed, 3 failed):

| Case | How it failed |
|---|---|
| `creation_panic_fails_the_next_job_and_a_new_target_recovers` | `no event for frame 1: timed out` |
| `detach_returns_when_the_drop_panics` | `detach returns: Timeout` |
| `attach_drops_a_target_that_panics_and_makes_the_next_one` | `no event for frame 2: timed out` |

The six other new cases were green at once, because Task 1 had covered them: creation error, failed present, job without a target, `detach` after the drop, old pixels, ten jobs. All 15 are green after the fix.

### Is the page at rest when the test reads it?

A trial run (not committed) read the grid in every frame callback. The last change was the first picture itself, at frame 3 (1.0 s); nothing changed from there to frame 61 (16.2 s). So the first presented frame equals the last one on the grid, and the reading from frame 50 on does not depend on the pace. This machine presents one frame in about 260 ms, with the code before this plan as well (measured with the `scene` example); a runner is faster.

## Verify results

Both verify commands of Task 1 passed on the content of `630993ee` before Task 2 began (the tracer gate): clippy's fix of two casts in the test file came after the run of the `uno-host-win32` tests and does not touch that crate.

| Command | Result |
|---|---|
| `cargo test -p catalog --test surface_loss_win32` | exit 0, `test surface_loss::creation_fails ... ok` |
| `cargo test -p uno-host-win32 --no-fail-fast` | exit 0: 54, 3, 1 and 15 passed, 0 failed |
| `cargo test -p uno-host-win32 --test render_thread` | exit 0, `15 passed; 0 failed` |
| `cargo clippy -p uno-host-win32 -p catalog -p hello --all-targets -- -D warnings` | exit 0, no warning |
| `cargo build -p hello -p catalog` | exit 0 |
| `cargo test -p hello --test combined` | exit 0, `3 passed; 0 failed` |
| Cargo.lock | one new line, ` "windows-sys 0.101.0",` under `catalog`; no new package |

Run in addition:

- `cargo test -p catalog --test catalog_live_win32`: 4 passed.
- `cargo clippy --target x86_64-unknown-linux-gnu -p catalog --test surface_loss_win32 -- -D warnings`: exit 0, so the empty `main` holds off Windows.
- `hello --frames 3 --committed-fonts --capture` against `tests/golden/combined-basic-100.png`: PASS, 1 of 70,236 pixels, the number in the README. The `--capture-before` picture, which uses `capture_at`, gives the same.
- The `scene` example with `--gl` and no hook: it prints the fall back line with the real reason (`OpenGL version '1.1.0' ...`) and presents 5 frames.

## Decisions Made

- The message of a failed creation stays the answer to every job until the next `attach`. The plan asks for the next job; keeping it gives later jobs the real reason instead of a general one.
- When `attach` replaces a target whose drop panics and the new target works, the panic is not reported as a `Failed` event, because it would throw away a good target. The panic itself is on stderr. After `detach` it is the message of the next job.

## Deviations from Plan

**1. [Rule 3 - Blocking] `unused_imports` allowed on the included settings.rs**
- **Found during:** Task 1
- **Issue:** without a test harness the `#[test]` functions of the included `settings.rs` are gone, and its test imports give a warning, which clippy treats as an error.
- **Fix:** `#[allow(dead_code, unused_imports)]` on the module line in the new test, with the reason beside it.
- **Commit:** `8c794225`

**2. One more export:** `CreateTarget`, a type alias for the function that `attach` takes. Internal to the host crate and its tests.

**3. Two commits per task** (red, then green), because both tasks have `tdd="true"`. The red evidence is above and was judged by reading. `gsd_run check tdd-red-evidence` was not run: the formats that its reference lists do not include the output of `cargo test`.

No file outside the plan was changed. STATE.md and ROADMAP.md are left to the orchestrator.

## Issues Encountered

None.

## Known Stubs

None.

## Open points for later plans

- Not covered here, as planned: a surface that is lost after it has presented, a missing GL configuration, an empty frame and the close order (12-06). APP-15 stays open.
- Software after GL on the same window is proven only for a window that never had a hardware GL surface, because this machine has GL 1.1 only (12-09).
- A driver call that never returns still blocks the thread, and `detach` then waits with it (the flagged assumption of the plan).

## Next Phase Readiness

Plan 12-06 can build on `attach`, `detach`, the `Scenario` table of the window test and the attempt number of the hook, which is always 1 today.

## Self-Check: PASSED

The files of `key-files` exist, and the four commits are ancestors of HEAD (checked with `git merge-base --is-ancestor`).
