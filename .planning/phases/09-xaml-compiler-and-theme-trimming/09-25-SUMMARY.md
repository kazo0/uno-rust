---
phase: 09-xaml-compiler-and-theme-trimming
plan: "25"
subsystem: animation
tags: [storyboard, time-manager, frame, loaded, brush-transition]
requires:
  - phase: "09-24"
    provides: prepare_frame raises Loaded after layout, behind the frame's only animation tick
provides:
  - time_manager::tick_new_timelines, called by prepare_frame after the last layout pass
  - prepare_frame reports a brush transition that starts during the frame
affects: ["09-22"]
actuals:
  tokens: 8845
  tasks: 1
  commits: 2
  plan_head_before: 07eb263f152b474ce8f03df3c57b921adcd21a23
  plan_head_after: 676ad30c6b17236485ec901dd15b4eaeef941e21
tech-stack:
  added: []
  patterns: [a per-timeline flag stands in for WinUI's marker in the timeline list]
key-files:
  created: []
  modified:
    - crates/uno-anim/src/time_manager.rs
    - crates/uno-anim/src/timeline.rs
    - crates/uno-anim/tests/storyboard.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/simple_transitions.rs
    - crates/uno-element/tests/storyboard_frame.rs
    - crates/uno-host-wasm/src/lib.rs
    - apps/catalog/tests/goldens_catalog.rs
    - tracking/deviations/09-18-loaded-before-first-layout.md
key-decisions:
  - The second tick filters its snapshot by the new flag, so a running storyboard that is restarted during it is not ticked twice.
requirements-completed: []
coverage:
  - id: D1
    description: A storyboard that begins anywhere in the frame shows its From value in that frame
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/storyboard_frame.rs"
        status: pass
      - kind: integration
        ref: "crates/uno-host-wasm/src/lib.rs#a_storyboard_begun_by_a_loaded_handler_starts_in_that_frame"
        status: pass
      - kind: unit
        ref: "crates/uno-anim/tests/storyboard.rs"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/range_fluent.rs#fluent_indeterminate_progress_bar_storyboard_has_children"
        status: fail
    human_judgment: false
  - id: D2
    description: The captures keep the animation time of their references
    verification: []
    human_judgment: true
    rationale: Task 2 changes the capture's frame count, which only the owner may approve.
duration: 40 min
completed: 2026-12-25
status: partial
---

# Phase 9 Plan 25: First Tick After Layout Summary

**A fade that begins in Loaded, layout, Rendering or phased work now shows its From value in that same frame, so a fade-in no longer flashes. The plan is not finished: one existing test fails, and Task 2 needs the owner's decision.**

## Open: do not merge yet

**1. Task 2 was not done.** The indeterminate ProgressBar moved, so the captures need 29 frames after activation instead of 30. The owner has not approved that. According to the plan, the browser job in CI would fail until then, because the bar's edge leaves the masks. That job was not run here.

**2. One test in `uno-theme-fluent` fails because of this plan.** The plan says to report failures in that crate, not to edit it.

- **Test:** `range_fluent.rs#fluent_indeterminate_progress_bar_storyboard_has_children`, line 727
- **Failure:** `the capture is at the storyboard start`, left 166667 (16.67 ms), right 0
- **Cause:** `run_until_idle` renders two frames. The bar's storyboard begins during the first frame's layout. Its clock used to start in the second frame, and now starts in the first. This is WinUI's order (xcpcore.cpp:6247-6270).
- **Task 2 does not fix it:** the test settles its own host and does not use `run_case`.
- **Possible fix, not tried:** call `Storyboard::seek_aligned_to_last_tick(&storyboard, 0)` before the time and TranslateX assertions. Both assertions could then stay as they are.

## Effect on the images

Of the 84 candidates, 77 are byte-identical to those rendered before the change. The other 7 are the `catalog-rangeprogress-*` cases. In each, only the three pixel rows of the indeterminate bar changed, and its moving edge is 10 px further right. Nothing else on the page changed, ProgressRing included.

| Case | Bar edge (x) | Changed pixels | Differing from the golden, before | After |
|------|--------------|----------------|-----------------------------------|-------|
| dark-ts100 | 166 -> 176 | 34 | 26 | 51 |
| dark-ts100-pointerover | 342 -> 352 | 33 | 24 | 52 |
| highcontrast-ts100 | 166 -> 176 | 34 | 7 | 32 |
| highcontrast-ts100-pointerover | 343 -> 353 | 33 | 5 | 33 |
| light-ts100 | 166 -> 176 | 34 | 26 | 51 |
| light-ts100-pointerover | 342 -> 352 | 33 | 24 | 52 |
| light-ts150 | 166 -> 176 | 34 | 26 | 51 |

All seven stay under the limit of 73. No golden, browser reference, policy or budget was changed.

## Implementation

- `add_timeline` marks a timeline as new, and the first tick that reaches it clears the mark, also when that tick suspends it.
- `tick_new_timelines` uses the last tick's time, keeps the pending frame requests and does not raise Completed. The next `tick` raises it.
- `prepare_frame` calls it after the last layout pass, the key tips and the focus overlay, and before the visual sync. No layout follows.
- `prepare_frame` reads `has_active_brush_transitions` at the end of the frame. `tick_background_transitions` no longer returns a value.
- Difference (3) of the 09-18 deviation record now covers only brush transitions: one that starts after the frame's tick starts its clock in the next frame.

## Test-first record

| Test | Failure at the base sources |
|------|-----------------------------|
| `storyboard_frame.rs`: fade begun from Loaded, layout, Rendering, phased work (4 tests) | visual at 16 ms: 1, not 0.25 |
| Width animation begun from Loaded | Width 50, not 120 |
| fade asks for frames until it ends | opacity 0.925 at 1000 ms, not 1.0 |
| brush transition started from Loaded | `prepare_frame` returned false in the first frame |
| WASM: fade begun from Loaded | 1.0, not 0.25 |

- The idle-tree test passed already, as expected. So did the new RangeProgress case in `browser_host_case_matches_headless_capture`, which passes before and after the change.
- The five `uno-anim` tests call the new function. They were run against a temporary empty version of it, which was not committed. Four failed on their assertions. `the_second_tick_keeps_the_frame_requests_of_the_first` passed, because it checks that nothing changes.
- One existing test changed: the WASM test from 09-24, which pinned the late start. Its old expectation is wrong by xcpcore.cpp:6247-6270.

## Commits

1. `5a869e45` test: the failing element and WASM tests, and the RangeProgress case
2. `676ad30c` feat: the second tick, the `uno-anim` tests and the deviation record

## Deviations from Plan

**The X: drive ran out of space during the first render after the change.** The results of that run were discarded. This worktree's own `target/debug` was deleted and rebuilt with `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0`. Debug assertions stayed on. The image baseline was kept; it was rendered with the normal dev profile, and 77 images are byte-identical across the two builds. The `uno-anim`, `uno-element` and host suites ran before the rebuild, on the same sources.

## Verification

| Check | Result |
|-------|--------|
| `cargo test -p uno-anim --no-fail-fast` | exit 0, no failures |
| `cargo test -p uno-element --no-fail-fast` | exit 0: 3,003 passed, 1 ignored |
| `cargo test -p uno-host-headless -p uno-host-win32 -p uno-host-wasm -p uno-capi --no-fail-fast` | exit 0: 210 passed |
| `cargo test -p uno-theme-fluent -p uno-xaml -p uno-xamlc --no-fail-fast` | **exit 101: 664 passed, 1 failed** (see above) |
| headless and hello goldens, `cargo test -p catalog --no-fail-fast` | exit 0: 76 passed |
| `cargo test -p catalog --features compiled --test goldens_catalog --test compiled_theme_flip` | 14 passed, no failures |
| `cargo xtask image-diff --all` | exit 0: 84 goldens, 0 failed |
| `cargo xtask image-diff --compare-dirs ... --only=catalog-` | exit 0: 65 passed |
| byte comparison with the 84 baseline images | 7 changed, all `catalog-rangeprogress-*` |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask core-purity`, `cargo xtask stub-gate` | exit 0 |
| `git diff --stat` on Cargo.lock, goldens, browser references, policies, budget | empty |

**Not run:** the browser references, which run only in CI (`wasm-browser`).

No threat surface beyond the plan's model. No stubs.

## Self-Check: PASSED

The files and commits listed above exist. The failing test and Task 2 remain open.
