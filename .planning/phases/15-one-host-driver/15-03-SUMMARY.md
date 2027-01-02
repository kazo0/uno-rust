---
phase: 15-one-host-driver
plan: 03
subsystem: hosting
tags: [host, win32, opengl, robustness, driver-reset, focus]

requires: []
provides:
  - "RenderTarget::reset_status: the render thread asks before and after each frame; any value but 0 is a lost surface"
  - "A robust GL context on Windows, or the plain one where the driver refuses that"
  - "take_display_changed: WM_DISPLAYCHANGE asks for one frame"
  - "HostConfig::activate: a window that leaves the focus alone"
  - "The scenario reset_reported of the loss test"
affects: [15-07, 15-08, 15-09]

actuals:
  tokens: 7626
  tasks: 2
  commits: 5
  plan_head_before: 1bf1e0dc4405cf9e74e70024045d7b0b94107be1
  plan_head_after: 580e08bcca7d8b6b0914219164fe20f8f233c99a

tech-stack:
  added: []
  patterns:
    - "A loss without an error: the target answers a question, and run_job turns the answer into the error that the host knows"
    - "A flag of the window procedure is thread-local, so two tests in one process cannot take it from each other"
    - "An automatic run opens its window with activate: false"

key-files:
  created:
    - tracking/deviations/15-03-asks-for-a-reset.md
  modified:
    - crates/uno-host-win32/src/render_thread.rs
    - crates/uno-host-win32/src/surfaces.rs
    - crates/uno-host-win32/src/wndproc_hook.rs
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-win32/README.md
    - crates/uno-host-win32/tests/render_thread.rs
    - apps/catalog/tests/surface_loss_win32.rs
    - apps/catalog/src/main.rs

key-decisions:
  - "A plain context is not asked at all: it always answers no reset, and a pointer that the context does not support stays uncalled"
  - "The addresses 1, 2, 3 and -1 count as not found, because glutin hands them on from wglGetProcAddress"
  - "catalog with --max-frames does not take the focus"

requirements-completed: []

duration: 65 min
completed: 2026-12-31
status: complete
---

# Phase 15 Plan 03: The Windows host asks for a GL reset, Summary

**The render thread asks the target for the reset status of the GL context before and after each frame, and a status other than 0 brings the page back on a new surface although drawing and present gave no error. A status that a test puts in proves it. No real graphics driver has answered yet: this session has OpenGL 1.1 only.**

BASE is `1bf1e0dc4405cf9e74e70024045d7b0b94107be1`.

## Commits

| Commit | What |
| --- | --- |
| e69faf0c | test: the field `activate`; the windows of automatic runs leave the focus alone |
| 26f91203 | feat: the question, the robust context, the scenario `reset_reported` (Task 1) |
| 1294d3d0 | fix: a context that glutin makes without the options is not asked |
| 76b51289 | feat: `WM_DISPLAYCHANGE` asks for one frame; the deviation (Task 2) |
| 580e08bc | style: a lint in a test |

## Red runs

| Test | Without | Message |
| --- | --- | --- |
| scenario `reset_reported` | the question in `run_job` | `surface_loss::reset_reported: attempts [1], expected [1, 2]` |
| `a_reset_before_the_frame_draws_nothing` | the same | `expected Failed with "status 0x1", got Presented { frame_id: 2 }` |
| `a_reset_after_the_frame_is_a_failure` | the same | `expected Failed with "status 0x8253", got Presented { frame_id: 1 }` |
| `no_name_of_the_reset_question_is_no_answer` | only null counts as not found | `1`, left `Some(1)`, right `None` |
| `the_first_name_that_is_found_is_used` | the same | `1`, left `Some(1)`, right `Some(8192)` |
| `a_display_change_asks_for_one_frame` | the flag in `hook_proc` | `assertion failed: take_display_changed()` |

`a_driver_that_refuses_a_robust_context_gives_a_plain_one` was not seen red.

## Checks

| Check | Result |
| --- | --- |
| Size of apps/hello | 6,965,760 bytes at BASE, 6,968,320 after: 2,560 more; limit of this plan 3,000, `max_bytes` 7,119,974 |
| `cargo test --workspace --no-fail-fast`, **one test left out** (deviation 1) | 6204 passed, 0 failed, 1 ignored (the doc example of control_template.rs), 1 filtered out |
| `cargo test -p catalog --test surface_loss_win32` | 9 of 9 scenarios, `reset_reported` with them; window equal to the capture at 100 of 100 points |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| stub-gate, core-purity, skia-gate | exit 0 |
| `image-diff --all` | 83 pictures of this run, 0 failed, and the one that is committed |
| The candidate pictures against those of BASE | 84 of 84 byte for byte the same |
| `git diff --stat BASE` over the three golden folders, Cargo.lock, size-budget.toml | empty |
| Focus | the window in front was read about every 5 ms during the workspace run (208,889 times): never one of a program of this worktree. The mouse was not watched, and BASE was not measured |

All tests ran on Windows only.

## What the graphics driver answered

Nothing. In this session `GL_VERSION` is `1.1.0`, the software driver of Windows. `catalog --gl --max-frames 120` ran without the focus, and printed `GL context unavailable (OpenGL version '1.1.0' is below the 2.0 the renderer requires); falling back to the software context`, drew in software and ended with exit code 0. No process was left. So these are **not checked**:

- whether a real driver gives the robust context, and which of the four names it has;
- `abandon()` after a status on a real Skia context;
- the picture and the speed of a robust context;
- a real reset.

One thing did come out of it. The robust context was *not refused*: glutin takes its old way when `WGL_ARB_create_context` is missing, ignores the options and gives no error. The host therefore also looks at `DisplayFeatures::CONTEXT_ROBUSTNESS` before it asks (1294d3d0). In that case no `no robust GL context` line is printed.

## The function pointer

- glutin's `get_proc_address` replaces only null (by the export of opengl32.dll). 1, 2, 3 and -1 come through, so `first_address` leaves them out and tries the next name.
- The type is `unsafe extern "system" fn() -> u32`. It is looked up in `GlSurface::new` with the context current, kept in the target next to that context, and called on the same thread. A new surface looks it up again.
- It is called only on a context that was made robust.

## Deviations from Plan

**1. The input injection test was not run.** `synthetic_touch_and_pen_streams_arrive_as_input_events` (tests/pointer_injection.rs) calls `SetForegroundWindow`, puts its window on top and injects touch and pen into the system. The PC was in use, so the workspace run had `-- --skip` for this one test, and `cargo test -p uno-host-win32` was run as `--lib` and `--test render_thread` plus the workspace run. The test uses `wndproc_hook::install`, and this plan adds one `if` for another message to that hook. CI or the owner should run it.

**2. [Rule 3] `apps/catalog/src/main.rs` changed, which the plan does not list.** `catalog_live_win32` starts the catalog, whose window asked for the focus. A run with `--max-frames` now has `activate: false`. The key test in host.rs has it too. Both are green without the focus.

**3. [Rule 1] A plain context is not asked.** The plan asks wherever a name is found. Such a context answers 0 by definition, and a driver may hand out an address that the context does not support.

**4. The flag for `WM_DISPLAYCHANGE` is thread-local**, not a static like that of the settings. A second test in the same process pumps a real window and would take a static one. That the flag of the settings is still set has no new test for the same reason; its lines are unchanged.

**5. `with_robustness` is in the source once.** A closure makes the context, first with `RobustLoseContextOnReset`, then with `NotRobust`, which is glutin's default and so the call of before.

**6. The README of the host** has two short entries, for the reset and for `activate`.

## Threat model

- T-15-06: `a_driver_that_refuses_a_robust_context_gives_a_plain_one`; the version check and the way to software are unchanged.
- T-15-07: `no_name_of_the_reset_question_is_no_answer`, `the_first_name_that_is_found_is_used`.
- T-15-08: `next_step` is unchanged; a second GL surface that fails before 60 frames goes to software (`next_step_*` in host.rs).
- T-15-SC: Cargo.lock is unchanged.

## For later plans

**15-07**

- After a `WM_DISPLAYCHANGE` a frame has to *reach the render thread*, also when nothing changed. Today it does, because `ElementHost::frame` always gives a snapshot. If the driver of 15-01 answers "nothing to draw", the question is not put: call `owe_frame()` where `take_display_changed()` is taken.
- The flag is taken in `Handler::pump`. winit wakes for a sent message (`QS_ALLINPUT`) and then calls `about_to_wait`, so this should also hold without the timer of one second. From reading only.
- Keep the order in `run_job`: resize, question, replay, capture, present, question, pixels.
- `activate: false` for each new window test. The field goes to `with_active`; with it winit shows the window by `SW_SHOWNOACTIVATE`.

**15-08**

- Lines on stderr that begin with `GL ` are compared by the loss test. The line about the refused context begins with `no robust` for that reason.
- `FailAt` has the field `reset`: 0 makes the present fail, another value is what the driver answers from that present on.

**15-09, the one try of the owner**

1. At the PC itself, not over remote desktop: there the driver has OpenGL 1.1 only and the try proves nothing.
2. `cargo run -p catalog -- --gl`. At the start stderr must have neither `GL context unavailable` nor `no robust GL context`. If one of them is there, write it down; the try then proves nothing about a reset. No line does not prove that the host asks: a robust context without any of the four names prints nothing. So **before the try**, 15-07 or 15-09 should print one line with the name that was found, or "none", not beginning with `GL `. This plan did not add it: the size goes up in steps of 512 bytes, and the next step is 3,072 more than BASE, over the limit of 3,000.
3. The GL picture first, because a robust context could move a pixel: the two commands for `hello --gl` in 12-OWNER-CHECKS.md, with `image-diff-policy-gl.toml` and the Windows text size at 100 %. A red result stops for the owner.
4. With the page visible, press Win+Ctrl+Shift+B once. The screen goes dark for a moment.
5. Good: the page is there again and reacts, with `GL surface lost (the graphics driver reports a reset, status 0x....); making it again` on stderr. Also good: after that a line that falls back to software.
6. No line and the page is there: the driver reported nothing, or the host had no function to ask with (step 2). When a function was found, D-08 applies: it is written down and the criterion counts as met by the test.
7. **The window hangs and does not close:** not expected, but possible. Skia calls `glGetError` in a loop until it answers "no error" (GrGLGpu.cpp, `clearErrorsAndCheckForOOM`). A driver that answers `GL_CONTEXT_LOST` for good after a reset in the middle of a frame would keep the render thread in there. Whether a driver does that is not known. If it happens, the cure is a `glGetError` of our own in `gl_proc` that turns 0x0507 into 0.

`driver` and `driver-again` hand the question on to the real target too, so they can be used for the same try.

## Known Stubs

None.

## Self-Check: PASSED

The files of this summary exist, and the five commits are in the branch.
