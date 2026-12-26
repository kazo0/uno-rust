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
  tokens: 9788
  tasks: 2
  commits: 5
  plan_head_before: 07eb263f152b474ce8f03df3c57b921adcd21a23
  plan_head_after: 8314b51609ce0807476c505bc881598335a5b51a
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
    - crates/uno-theme-fluent/tests/range_fluent.rs
    - apps/catalog/src/capture.rs
    - apps/catalog/tests/goldens_catalog.rs
    - tracking/deviations/08-57-catalog-oracle-alignment.md
    - tracking/deviations/09-18-loaded-before-first-layout.md
key-decisions:
  - The second tick filters its snapshot by the new flag, so a running storyboard that is restarted during it is not ticked twice.
  - run_case pumps 29 frames after activation instead of 30 (owner, D-23).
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
        status: pass
    human_judgment: false
  - id: D2
    description: The captures keep the animation time of their references
    verification:
      - kind: integration
        ref: "apps/catalog/tests/goldens_catalog.rs, byte comparison of all 84 candidates with those before the plan"
        status: pass
    human_judgment: false
duration: 55 min
completed: 2026-12-26
status: complete
---

# Phase 9 Plan 25: First Tick After Layout Summary

**A fade that begins in Loaded, layout, Rendering or phased work now shows its From value in that same frame, so a fade-in no longer flashes. Every image is byte-identical to the one before this plan.**

## Open

The browser references were not run here. They run only in CI (`wasm-browser`), and that result decides. The local evidence is the 84 byte-identical headless candidates and the RangeProgress case in `browser_host_case_matches_headless_capture`. Only CI covers the WebGL backend.

BIND-03 stays out of `requirements-completed`, because 09-22 still has to move x:Bind to Loading.

## Effect on the images

**Task 2:** `run_case` now pumps 29 frames after activation instead of 30. The owner approved this as D-23 (recorded 2026-12-26). All 84 candidates are byte-identical to those rendered before the plan.

**After Task 1 alone:** of the 84 candidates, 77 are byte-identical to those rendered before the change. The other 7 are the `catalog-rangeprogress-*` cases. In each, only the three pixel rows of the indeterminate bar changed, and its moving edge is 10 px further right. Nothing else on the page changed, ProgressRing included.

| Case | Bar edge (x) | Changed pixels | Differing from the golden, before | After |
|------|--------------|----------------|-----------------------------------|-------|
| dark-ts100 | 166 -> 176 | 34 | 26 | 51 |
| dark-ts100-pointerover | 342 -> 352 | 33 | 24 | 52 |
| highcontrast-ts100 | 166 -> 176 | 34 | 7 | 32 |
| highcontrast-ts100-pointerover | 343 -> 353 | 33 | 5 | 33 |
| light-ts100 | 166 -> 176 | 34 | 26 | 51 |
| light-ts100-pointerover | 342 -> 352 | 33 | 24 | 52 |
| light-ts150 | 166 -> 176 | 34 | 26 | 51 |

All seven stayed under the limit of 73. No golden, browser reference, policy or budget was changed.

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

## Existing tests changed

xcpcore.cpp:6247-6270 makes both old expectations wrong.

- **`uno-host-wasm`, the storyboard test from 09-24:** it pinned the late start. It now expects 0.25 in the first frame and 0.262 in the second, and its name says so.
- **`range_fluent.rs#fluent_indeterminate_progress_bar_storyboard_has_children`:** it expected the bar at time 0 after settling, but settling renders two frames and the bar now starts in the first. The test seeks back to 0 before its time and position assertions, which are unchanged. The orchestrator allowed this edit. Each of these temporary changes to ProgressBar.xaml still made it fail:

| Temporary change | Failure |
|------------------|---------|
| binding path of the KeyTime=0 frame broken | TranslateX 0, not -160 |
| KeyTime=0 frame set to 0 | TranslateX 0, not -160 |
| KeyTime=0 frame removed | 2 key frames, not 3 |

## Commits

1. `5a869e45` test: the failing element and WASM tests, and the RangeProgress case
2. `676ad30c` feat: the second tick, the `uno-anim` tests and the deviation record (Task 1)
3. `0f1594a0` docs: the first version of this summary
4. `c23f76ee` test: the ProgressBar test seeks to the start
5. `8314b516` fix: 29 frames in `run_case`, and the 08-57 record (Task 2)

## Deviations from Plan

**One file outside the plan's list was edited:** `range_fluent.rs`, as described above.

**The X: drive ran out of space during the first render after the change.** The results of that run were discarded. This worktree's own `target/debug` was deleted and rebuilt with `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0`. Debug assertions stayed on. The image baseline was kept; it was rendered with the normal dev profile, and all 84 final images are byte-identical to it. The `uno-anim`, `uno-element` and host suites ran before the rebuild, on the same sources.

## Verification

The first three suites ran after Task 1. Task 2 does not touch those crates. Everything else ran on the final sources.

| Check | Result |
|-------|--------|
| `cargo test -p uno-anim --no-fail-fast` | exit 0: 95 passed |
| `cargo test -p uno-element --no-fail-fast` | exit 0: 3,003 passed, 1 ignored |
| `cargo test -p uno-host-headless -p uno-host-win32 -p uno-host-wasm -p uno-capi --no-fail-fast` | exit 0: 210 passed |
| `cargo test -p uno-theme-fluent -p uno-xaml -p uno-xamlc --no-fail-fast` | exit 0: 665 passed |
| headless and hello goldens, `cargo test -p catalog --no-fail-fast` | exit 0: 76 passed |
| `cargo test -p catalog --features compiled --test goldens_catalog --test compiled_theme_flip` | exit 0: 14 passed |
| `cargo xtask image-diff --all` | exit 0: 84 goldens, 0 failed |
| `cargo xtask image-diff --compare-dirs ... --only=catalog-` | exit 0: 65 passed |
| byte comparison with the 84 baseline images | 0 changed |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask core-purity`, `cargo xtask stub-gate` | exit 0 |
| `git diff --stat` on Cargo.lock, goldens, browser references, policies, budget | empty |

**Not run:** the browser references (see Open), `cargo xtask port-status`, which needs a full test log, and the suites of crates outside the plan's list.

No threat surface beyond the plan's model. No stubs.

## Self-Check: PASSED

The files and commits listed above exist.
