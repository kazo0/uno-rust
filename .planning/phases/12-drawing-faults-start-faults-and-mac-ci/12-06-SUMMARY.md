---
phase: 12-drawing-faults-start-faults-and-mac-ci
plan: 06
subsystem: host-win32
tags: [gl, glutin, softbuffer, winit, render-thread, window-test, fault-injection]

requires:
  - phase: 12-01
    provides: "RenderThread with attach and detach, HostConfig::gl_target, the window test surface_loss_win32"
provides:
  - "One walk over the surfaces (next_step) for the start and for each fault: GL, GL once more, software, pause or end"
  - "create_gl_parts and pick_config: GL parts for a window that winit has made already"
  - "retry_at_ns and retry_delay: a paced retry after an empty frame or a software fault"
  - "Close order: the target is dropped before the host lets go of the window"
  - "Scenarios driver and driver-again for the check on a real GPU"
affects: [12-07, 12-09, phase-15, phase-16]

actuals:
  tokens: 16000
  tasks: 3
  commits: 6
  plan_head_before: c32a4369c99925bac58783262be5bfa18ea7e80d
  plan_head_after: 3dccbc87ee041819e90dc21bfa26f94dc926b4e7

tech-stack:
  added: []
  removed: [glutin-winit]
  patterns:
    - "A rule of the host is a pure function with a unit test per row; one method carries it out"
    - "An injected target that must not count does not touch the window, so the pixels name the surface that drew them"

key-files:
  created:
    - tracking/deviations/12-06-lost-surface.md
  modified:
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/src/surfaces.rs
    - crates/uno-host-win32/Cargo.toml
    - crates/uno-host-win32/README.md
    - apps/catalog/tests/surface_loss_win32.rs
    - Cargo.toml
    - Cargo.lock

key-decisions:
  - "After a software fault other redraw requests do not shorten the pause; after an empty frame they do, because then something may have changed"
  - "Software that cannot be attached is a software fault like any other, also at the start"
  - "A redraw that waited for a frame in flight gives one retry after an empty frame, not an endless row"

patterns-established:
  - "Every change of the surface goes through Core::change_surface"

requirements-completed: []

coverage:
  - id: D1
    description: "A GPU surface that is lost after it has presented is made once more; if that fails, software draws the page"
    requirement: APP-15
    verification:
      - kind: e2e
        ref: "cargo test -p catalog --test surface_loss_win32 (lost_then_software, lost_then_again)"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-host-win32 --lib -- next_step"
        status: pass
    human_judgment: false
  - id: D2
    description: "No fitting GL configuration is an error that leads to software in the same window"
    requirement: APP-15
    verification:
      - kind: unit
        ref: "cargo test -p uno-host-win32 --lib pick_config"
        status: pass
    human_judgment: false
  - id: D3
    description: "The target is dropped before the host lets go of the window"
    requirement: APP-15
    verification:
      - kind: e2e
        ref: "cargo test -p catalog --test surface_loss_win32 (close_order)"
        status: pass
    human_judgment: false
  - id: D4
    description: "An empty frame does not stop a run that draws continuously, and the retry is paced"
    requirement: APP-15
    verification:
      - kind: e2e
        ref: "cargo test -p catalog --test surface_loss_win32 (empty_frames)"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-host-win32 --lib -- retry_delay"
        status: pass
    human_judgment: false
  - id: D5
    description: "Software, or GL once more, on a window that a hardware driver has used"
    requirement: APP-15
    verification: []
    human_judgment: true
    rationale: "This machine has GL 1.1 only. Plan 12-09 has the owner's check with the scenarios driver and driver-again."

duration: 32min
completed: 2026-12-30
status: complete
---

# Phase 12 Plan 06: Regain a lost surface, go on after an empty frame, close in order Summary

**The Win32 host walks GL, GL once more, software after each fault of the surface, tries again with a pause from 16 ms to 1 s, and ends the render thread before it lets go of the window.**

## Performance

- **Duration:** about 32 min
- **Started:** 2026-12-30T00:24:31Z
- **Tasks:** 3 of 3
- **Files:** 1 created, 7 modified

## Accomplishments

- `create_gl_parts` makes the GL parts for a window that winit has made. No window is made twice, and an empty list of configurations gives `no GL configuration fits`, not a panic (CO-69). `glutin-winit` is gone.
- `next_step` holds the table of the plan. The start, a failed job and a failed copy to the window all go through `change_surface` (CO-68).
- `retry_at_ns` with `retry_delay` paces the retry after an empty frame and after a software fault. `Core::pump` asks for the redraw, so it also comes from the timer while Windows runs its own loop (CO-72).
- The event of the render thread waits in `Handler` while the core is borrowed.
- `run_with_input` drops the render thread first, also after an error of the event loop (CO-70). With winit 0.30.13 the old order had no visible effect: dropping the window only posts a message, and no loop runs after `run_app`.
- `GlSurface` calls `SkiaGlTarget::abandon` after an error in `replay` and `present`.
- `--scenario driver` and `--scenario driver-again` are ready for plan 12-09.

## Task Commits

1. **Task 1, red:** `b8c6b822` test(12-06): add tests for the choice of a GL configuration
2. **Task 1, green:** `695f2f2c` fix(12-06): draw in software when no GL configuration fits
3. **Task 2, red:** `33af8e03` test(12-06): add window tests for a lost surface and for empty frames
4. **Task 2, green:** `be910773` fix(12-06): make a lost surface again and go on after an empty frame
5. **Task 3, red:** `be510980` test(12-06): add a window test for the close order
6. **Task 3, green:** `3dccbc87` fix(12-06): drop the target before the host lets go of the window

## Red and green

| Test | How it failed before the fix |
|---|---|
| `pick_config_of_nothing_is_none` | the picker, moved into a function unchanged, panicked: `a GL config exists`. The other two `pick_config` tests were green at once |
| `lost_then_software`, `lost_then_again` | `render failed: frame 4 refused (injected)`, `the scenario ended with exit code: 1` |
| `empty_frames` | `no end after 120 s` |
| `close_order` | `window procedure at present 0x7ff7a1cd6360, at drop 0x7ffe6d0cbd40`, `the host let go of the window before the target was dropped` |

After the fixes:

```
read 100 of 100 points, 9 colours, 0 differ
GL surface lost (frame 4 refused (injected)); making it again
GL context unavailable (surface refused (injected)); falling back to the software context
test surface_loss::lost_then_software ... ok
read 100 of 100 points, 9 colours, 0 differ
GL surface lost (frame 4 refused (injected)); making it again
test surface_loss::lost_then_again ... ok
16339 us from call 20 to the next
32281 us from call 21 to the next
64104 us from call 22 to the next
test surface_loss::empty_frames ... ok
window procedure at present 0x7ff6e5161520, at drop 0x7ff6e5161520
test surface_loss::close_order ... ok
```

**The unit tests of `next_step`, `retry_delay` and the late event were written after the code, not before it.** The functions did not exist, so a red run would only have been a compile error. Instead they ran against a copy with the old rules put back (no second GL, a bounded run ends after any later fault, always 16 ms, no gate in `redraw`, an event that is lost while the core is borrowed): 9 of 14 failed, 5 passed because the old rule agrees with the new one there. With the real code all 14 pass. The copy was not committed.

### Trials that were not committed

- **`present_rgba` that fails 8 times, then works**, `scene` example without `--frames`: 8 lines `render failed: ...`, then the frames went on at t = 5.4 s. With `--frames 30` the run ended with the error and exit code 1. So a failed copy takes the path of a failed job in the real host too.
- **The scenarios for a person with a stand-in for the driver** (the raster target that paints into the window): both windows stayed open after the loss at frame 120, `WM_CLOSE` ended them, exit code 0. This shows that the scenarios work as commands. It says nothing about a GPU.

## Verify results

| Command | Result |
|---|---|
| `cargo test -p uno-host-win32 --lib pick_config` | exit 0, 3 passed |
| `cargo test -p catalog --test surface_loss_win32 --test catalog_live_win32` | exit 0: 4 passed, and all 5 scenarios ok |
| `cargo test -p uno-host-win32 --no-fail-fast` | 71, 3, 1 and 15 passed, 0 failed |
| `cargo test -p uno-host-win32 --lib -- next_step retry_delay` | 13 passed (at least 9 asked for) |
| `cargo clippy -p uno-host-win32 -p catalog -p hello --all-targets -- -D warnings` | no warning |
| `cargo xtask size` | exit 0, `actual=6940160 max=7119974 delta=-179814`; budget not changed |
| `cargo test -p hello --test combined` | 3 passed |
| `hello --frames 3 --committed-fonts --capture target/w32-combined-100.png` and `cargo xtask image-diff` | exit 0 both, `differing=1/70236 ... RESULT=PASS`, as in the README |
| `cargo test ... --test surface_loss_win32 -- --scenario driver` and `driver-again` | exit 1 both, as intended: `There is no GPU here (OpenGL version '1.1.0' is below the 2.0 the renderer requires). This run proves nothing.` |
| `cargo clippy --target x86_64-unknown-linux-gnu -p catalog --test surface_loss_win32 -- -D warnings` | exit 0 (in addition) |

`Cargo.lock`: only removed lines, the package `glutin-winit` 0.5.0 and its entry under `uno-host-win32`.

### The window test target, repeated

All five scenarios passed in each run. The pauses after the calls 20, 21 and 22, in microseconds:

| Run | Exit | Pauses |
|---|---|---|
| 1 | 0 | 16651, 32209, 64524 |
| 2 | 0 | 16240, 32517, 64723 |
| 3 | 0 | 16542, 32314, 64360 |
| 4 | 0 | 16069, 32418, 64120 |
| 5 | 0 | 16066, 32363, 64151 |
| 6, 7, 8, during the `dist` build of `cargo xtask size` | 0 | 16171, 32075, 64377; 16445, 32085, 64222; 16210, 32157, 64320 |

The test only asks for a lower bound of 15 ms, so a slow machine cannot break it. An input event in a pause makes the host draw at once; such a pause is not judged.

## Decisions Made

- **Pause and other redraw requests.** After a software fault a request from the app does not shorten the pause, or a mouse that moves would undo the limit. After an empty frame it does: the pause can be 1 s by then, and the app may have something to show.
- **`redraw_pending`** stays set until the next frame callback takes it. A run that does not draw continuously thus gives one retry after an empty frame, and goes to rest if that one is empty too.
- **The first injected target does not paint into the window.** Otherwise its old pixels would pass the comparison although nothing drew after the loss.
- **All lines on stderr that begin with `GL ` must match**, not only one, so an unexpected step fails the test.

## Deviations from Plan

**1. Unit tests of Task 2 after the code.** See "Red and green".

**2. The path in Task 2 for the Uno sources** (`src/Uno.UI.Runtime.Skia.Win32`) does not exist at the pinned commit. The record cites `src/Uno.UI.Runtime.Win32`.

**3. One test more than planned:** `an_event_of_the_render_thread_waits_while_the_core_is_borrowed`, because nothing else covers the lost event.

**4. Two commits per task** (red, then green), as in plan 12-01.

**5. The key link from `host.rs` to `surfaces.rs`** goes through `create_gl_parts`, which calls `pick_config`. A search for `pick_config` in `host.rs` finds nothing.

No file outside the plan was changed. STATE.md and ROADMAP.md are left to the orchestrator.

## Issues Encountered

None.

## Known Stubs

None.

## Not covered by a test

- `SkiaGlTarget::abandon` in the error paths of `GlSurface`: it needs a GL 2.0 context.
- The kept configuration for the second GL surface: here each real GL creation fails at the version check, so there is nothing to keep.
- `no GL configuration fits` in a real window: only the unit test of `pick_config` reaches the empty list.
- The single retry after an empty frame in a run that is not continuous.
- The retry while Windows runs its own loop for a resize: read in the code, not run.

## Open points

- A redraw that the app asks for shortens the pause after an empty frame. So an app that asks for a redraw in each frame that gives no picture is not paced.
- The scenarios `driver` and `driver-again` still read 100 points of the window in each frame callback from the 50th on, and do not use them. If the window is slow on a GPU in plan 12-09, look there first.
- `.claude/CLAUDE.md` still lists `glutin-winit` in its table of the stack.

## Next Phase Readiness

- **12-09:** the owner's commands are in the README of the host, "A lost surface on a real GPU". If software does not show after a hardware driver, a new window is the follow-up.
- APP-15 stays open until that check.

## Self-Check: PASSED

The files of `key-files` are tracked, and the six commits are ancestors of HEAD (checked with `git merge-base --is-ancestor`). No golden, policy or budget file changed.
