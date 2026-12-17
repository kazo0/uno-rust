---
phase: 03-layout-composition-text-and-first-pixels
plan: 28
subsystem: apps/hello
tags: [gif, animation, win32, headless, golden, gap-closure, G-03-2]

requires:
  - phase: 03-layout-composition-text-and-first-pixels
    provides: combined_scene golden scene (03-23) and Image frame timer (03-22)
provides:
  - live hello window shows the 33-frame animated.gif in the free bottom-left corner
  - scene::add_animated_gif kept out of combined_scene so goldens and recolor check are untouched
affects: [UAT test 2, G-03-2, hello app]

actuals:
  tokens: 1360
  tasks: 2
  commits: 2

tech-stack:
  added: []
  patterns:
    - "Live-only scene additions live in a separate helper (add_animated_gif), gated in run_window on a live run, so deterministic/golden paths stay byte-identical"

key-files:
  created: []
  modified:
    - apps/hello/src/scene.rs
    - apps/hello/src/main.rs
    - apps/hello/tests/combined.rs

key-decisions:
  - "Animated GIF is added only for the interactive run (no --frames/--capture/--recolor-at); combined_scene() and uno-overalls.gif are unchanged so goldens and the recolor check (exactly 2 re-recorded elements) stay valid"
  - "Placed in the free bottom-left 56x40 DIP corner, clear of the clipped panel (ends y=190), text and shared-brush owners"

patterns-established:
  - "Live-only scene decorations are appended after combined_scene() by the window host, never inside the golden scene builder"

requirements-completed: [APP-03, LAYT-09]

coverage:
  - id: D1
    description: "Interactive hello window shows animated.gif whose frames advance"
    requirement: APP-03
    verification:
      - kind: manual_procedural
        ref: "UAT test 2 re-run: cargo run -p hello (no flags), user confirmed the bottom-left GIF animates while dragging/resizing"
    human_judgment: true
    rationale: "Live window animation is visually confirmed by the user; the headless test proves frames decode and the timer keeps work pending, not that the compositor presents them"
  - id: D2
    description: "Golden scene, recolor check and Win32 --frames captures render identically to HEAD"
    requirement: LAYT-09
    verification:
      - kind: unit
        ref: "apps/hello/tests/combined.rs#golden_combined_basic"
        status: pass
      - kind: unit
        ref: "apps/hello/tests/combined.rs#recolor_no_rebuild"
        status: pass
      - kind: unit
        ref: "apps/hello/tests/combined.rs#animated_gif_animates_outside_the_golden_scene"
        status: pass
      - kind: integration
        ref: "cargo xtask image-diff --all (17 goldens, 0 failed)"
        status: pass
      - kind: integration
        ref: "cargo run -p hello -- --frames 3 --committed-fonts --capture target/w32-combined-100.png + image-diff vs tests/golden/combined-basic-100.png (PASS, 1/70236 differing)"
        status: pass
      - kind: integration
        ref: "cargo run -p hello -- --frames 4 --recolor-at 2 --committed-fonts ... (exit 0)"
        status: pass
    human_judgment: false

duration: 16 min
completed: 2026-12-17
status: complete
plan_head_before: 01c540944d120a504ca4ae5f36e9a3a6ec1bc515
plan_head_after: 6c139408581bbcf87b0eec519f4d8b5f7a923296
---

# Phase 03 Plan 28: Live animated GIF (G-03-2) Summary

**Live hello window now draws the 33-frame animated.gif in the free bottom-left corner, with goldens, Win32 captures and the recolor check pixel-identical to HEAD**

## Performance

- **Duration:** 16 min
- **Started:** 2026-12-17T14:24:42Z
- **Completed:** 2026-12-17T14:40:37Z
- **Tasks:** 2 (Task 1 code + test; Task 2 gate-only, no file changes)
- **Files modified:** 3

## Accomplishments
- `scene::add_animated_gif(root)` creates a 56x40 `Image` for `ms-appx:///Assets/Formats/animated.gif`, aligns it Left/Bottom, appends it to the root Grid (DIP (0,200)-(56,240)) and returns the image; `combined_scene()` and `uno-overalls.gif` untouched.
- `window::run_window` computes `live = frames.is_none() && capture.is_none() && recolor_at.is_none()` and calls `add_animated_gif` only for the interactive run.
- New headless test `animated_gif_animates_outside_the_golden_scene` proves: golden scene settles (`Ok`), GIF has >1 frame, looping GIF keeps work pending (`Err(HostError::NotIdle)`), every pixel outside x<56 && y>=200 is identical between scenes, and at least one pixel inside that corner differs.
- Human confirmed the live window GIF animates (tracer feedback gate approved).
- Size gate: 3,736,064 bytes vs max 3,801,088 (delta -65,024); `size-budget.toml` unchanged. Clippy (`-D warnings`) and `stub-gate` clean.

## Task Commits

1. **Task 1 RED: add failing test for animated GIF outside the golden scene** - `9e0b110` (test)
2. **Task 1 GREEN: add the animated GIF to the live hello window** - `6c13940` (feat)
3. **Task 2: Size budget and lint gates** - no commit (verification-only, no file changes)

**Plan metadata:** SUMMARY commit follows this file.

_Note: TDD task produced RED (`test(...)`) then GREEN (`feat(...)`) commits; no REFACTOR needed._

## Files Created/Modified
- `apps/hello/src/scene.rs` - `add_animated_gif` helper; module doc updated
- `apps/hello/src/main.rs` - live-run gating in `run_window`; window doc comment updated
- `apps/hello/tests/combined.rs` - `animated_gif_animates_outside_the_golden_scene` test

## Decisions Made
- Animated GIF lives outside `combined_scene()` and is gated to the interactive run so the Uno-oracle goldens and the recolor check (exactly 2 re-recorded elements) are unaffected.
- Placement uses existing `image(uri, stretch)` helper with HorizontalAlignment Left (0), VerticalAlignment Bottom (2).

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- Worktree has no `.cache/nuget` (gitignored), so Skia-dependent commands were run with `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` (read-only use of the main checkout's binary). No repository change.
- `cargo xtask image-diff --all` needs golden candidates rendered first on a fresh worktree (`cargo test -p uno-host-headless --tests -- golden`), matching the CI order.

## TDD Gate Compliance
- RED: `9e0b110` `test(03-28): ...` — `cargo test -p hello --test combined` failed to compile on missing `scene::add_animated_gif` (the planned missing-symbol RED; `workflow.tdd_mode` is off, so the evidence classifier was not invoked).
- GREEN: `6c13940` `feat(03-28): ...` — 3/3 combined tests pass.
- REFACTOR: not needed.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
G-03-2 closed pending the verifier re-running UAT test 2; all golden-backed paths unchanged and size budget untouched.

---
*Phase: 03-layout-composition-text-and-first-pixels*
*Completed: 2026-12-17*

## Self-Check: PASSED

- FOUND: apps/hello/src/scene.rs
- FOUND: apps/hello/src/main.rs
- FOUND: apps/hello/tests/combined.rs
- FOUND: 9e0b110 (RED test commit)
- FOUND: 6c13940 (GREEN feat commit)
- Gates: cargo xtask size (actual=3736064 max=3801088), cargo clippy -p hello --all-targets -- -D warnings (exit 0), cargo xtask stub-gate (exit 0), size-budget.toml unchanged
