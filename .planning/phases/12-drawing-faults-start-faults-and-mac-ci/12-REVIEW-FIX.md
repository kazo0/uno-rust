---
phase: 12-drawing-faults-start-faults-and-mac-ci
fixed_at: 2026-12-30T01:58:58Z
review_path: .planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-REVIEW.md
iteration: 1
findings_in_scope: 7
fixed: 7
skipped: 0
status: all_fixed
---

# Phase 12: Code Review Fix Report

**Source review:** 12-REVIEW.md
**Summary:** 7 findings in scope, 7 fixed, 0 skipped. No golden, reference, tolerance, policy or size budget changed. No new dependency.

## Fixed Issues

### WR-01: A new surface stays blank when the frame callback says "nothing changed"

**Commit:** 03c8326e
**Files:** `crates/uno-host-win32/src/host.rs`, `src/render_thread.rs`, `tests/render_thread.rs`, `README.md`, `apps/catalog/tests/surface_loss_win32.rs`, `tracking/deviations/12-06-lost-surface.md`
**Fix:** The host keeps the last snapshot and submits it again when the callback gives `None` and the surface has presented nothing yet. The embedder has nothing to do.
**Cost:** A clone of a `FrameSnapshot` copies its item list and its clip paths, but not the pictures (`Arc`). To avoid that copy in each frame, `RenderJob::snapshot` is now an `Arc<FrameSnapshot>`. Only a repeated picture is cloned.
**Changed window size:** The repeated snapshot gets the size and scale that the window has now. The layout stays the old one, and an area by which the window has grown shows the background until the app draws.
**Test:** Window scenario `nothing_changed`. Before the fix: `no end after 120 s`. Unit test `a_repeated_picture_has_the_size_of_the_window`.

### WR-02: A run with `max_frames` never ends when the frame callback always fails

**Commit:** d04b3887
**Files:** `crates/uno-host-win32/src/host.rs`, `README.md`, `apps/hello/src/main.rs`, `apps/catalog/tests/surface_loss_win32.rs`, `tracking/deviations/12-06-lost-surface.md`
**Fix:** 20 empty frames in a row end a run with `max_frames` with an error. With the pauses that is 14 s; `empty_frames` has 3 in a row. A frame that another request makes during a pause does not count, or a moving mouse would use up the tries in a moment. hello shows the error that its callback stored, also when the run itself failed.
**Test:** Window scenario `no_picture` (before the fix no end after 60 s, where a time limit stopped it), unit tests `empty_frames_in_a_row_end_only_a_bounded_run` and `a_presented_frame_starts_the_count_of_empty_frames_again`, in hello `an_error_of_the_frame_callback_is_shown_also_when_the_run_failed`.
**Trial, not committed:** hello with a callback that always fails and `--frames 3` ended after 17 s with exit code 1 and `hello: the app gave no picture, 20 times in a row: layout does not settle (trial)`.

### WR-03: A capture file that cannot be written is taken for a lost surface

**Commit:** a55f8356
**Files:** `crates/uno-host-win32/src/render_thread.rs`, `src/host.rs`, `tests/render_thread.rs`, `README.md`, `apps/catalog/tests/surface_loss_win32.rs`
**Fix:** The frame is presented all the same, and the render thread reports `PresentedWithoutCapture`. The host takes no surface step and prints the error once, not for each frame. A run with `max_frames` ends at that frame with the error. An error while the PNG is encoded counts as a capture error too; if the surface is really lost, the present that follows fails.
**Test:** Window scenario `bad_capture` (before the fix the host went to software), `a_capture_that_fails_does_not_stop_the_present` and `a_capture_that_fails_is_no_fault_of_the_surface`.

### WR-04: After a failed job, `hello --capture-before` captures the frame after the colour change

**Commit:** 37bc033e
**Files:** `crates/uno-host-win32/src/host.rs`, `tests/element_host.rs`, `README.md`, `apps/hello/src/main.rs`, `apps/catalog/tests/surface_loss_win32.rs`
**Fix:** `FrameInfo::frame` is the number that the frame gets when it is presented, and `capture_at` uses the same number. hello no longer counts calls. It changes the colour once, because a recolour frame that is lost comes with the same number again.
**Test:** hello `the_colour_changes_with_the_frame_and_not_with_the_call`, with a failed job at frame 1 and at frame 2 (red with the old count); the frame numbers 1, 2, 3, 4, 4 in the window scenario `lost_then_again`.

### WR-05: `image-diff --all` passes when a reference picture is missing

**Commit:** 4471b16c
**Files:** `tools/xtask/src/image_diff.rs`
**Fix:** The list of references comes from the pictures and the sidecars. A sidecar without its picture is a FAIL line, and the run goes on.
**Test:** `image_diff_all_fails_for_a_sidecar_without_its_picture` (exit 0 before the fix).

### IN-01: The comparison of `s01-scene` does not test the current code

**Commit:** 35021805
**Files:** `tools/xtask/src/image_diff.rs`
**Fix:** A compared candidate outside `target/` gets `(not rendered in this run)` at the end of its line and is counted apart: `83 golden(s), 81 failed; 1 more not rendered in this run, 0 failed` (here, where most candidates were not rendered). It still fails when the pictures differ. The tool decides by the directory; it does not ask git. The scene itself is still not rendered by any step.
**Who reads the last line:** Only a test in the same file. CI and `tools/wasm/scenarios/catalog.mjs` use the exit code of `--all`. Without such a candidate the line is as before.
**Test:** `image_diff_all_counts_a_picture_that_the_run_did_not_render_apart`.

### IN-02: `fetch-skia.ps1` keeps a library for the wrong processor

**Commit:** aa2af84a
**Files:** `tools/fetch-skia.ps1`
**Fix:** The script compares the SHA-256 of the file with that of the entry in the checked package and extracts it when they differ. An equal file is not written, because Windows locks a library that is in use. `Windows Arm64` takes the x64 library. The pinned checks are unchanged.
**Test by hand, in a scratch copy:** a fresh start, an equal file (not written), a wrong file of the same length (replaced), a file in use, PowerShell 7 and Windows PowerShell 5. With the system name replaced in a copy of the script: `Linux X64`, then `Linux Arm64`, then `Linux X64` gave an x86-64, an aarch64 and an x86-64 library; `Windows Arm64` gave the x64 library. Not run on a real arm64 machine.

## Verification

All checks ran in the worktree `.claude/worktrees/agent-a88a8cfacba6b51f7` on the final code. After them only text in the README of the host and in the deviation record changed.

| Command | Result |
|---|---|
| `cargo test -p uno-host-win32 --all-targets` | exit 0: 75, 3, 1 and 16 passed |
| `cargo test -p catalog --test surface_loss_win32`, 5 runs | exit 0 each, 8 of 8 scenarios ok |
| `cargo test -p catalog --test catalog_live_win32` | exit 0: 4 passed (in addition) |
| `cargo test -p xtask` | exit 0: 124 passed |
| `cargo test -p hello` | exit 0: 2 and 3 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo clippy --target x86_64-unknown-linux-gnu -p hello -p catalog --all-targets -- -D warnings` | exit 0 (in addition) |
| `cargo xtask size` | exit 0: `actual=6944256 max=7119974 delta=-175718` |
| The two window captures of hello in CI, then `image-diff` | exit 0; `differing=1/70236`, PASS, for the combined scene and for `--capture-before` |

Not run: the whole workspace test suite, and anything on a real GPU (this machine has OpenGL 1.1).

## Open points

- A run with `max_frames` that is not `continuous` rests after an empty frame, so it can still wait without end. There `None` means "nothing changed", and nothing in the repository runs that way with a callback that fails.
- An empty frame inside a running pause no longer makes the pause longer. This changes the pacing of plan 12-06 also for runs without `max_frames`: with other redraw requests the next try comes a little earlier than before.
- One failed write ends a run with `max_frames`, also when the file was only locked for a moment.
- `nothing_changed` proves that the frame is presented and captured, not the pixels in the window; `creation_fails` compares those for the same change of the surface. `bad_capture` proves that no surface step was taken by the missing `GL ` lines on stderr.
- `fetch-skia.ps1` was not run on Linux, macOS or a machine with an Arm64 processor.
- `no_picture` adds 14 s to the window test.
- `FrameInfo` has a new public field, `RenderEvent` a new variant, and `RenderJob::snapshot` a new type. All users in the repository are changed.

---

_Fixer: Claude (gsd-code-fixer)_
_Iteration: 1_
