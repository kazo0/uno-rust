---
phase: quick-261223-iv2
plan: 01
subsystem: animation
tags: [wasm, time-manager, storyboard, idle, frame-pump, c-abi]
status: complete
requires: []
provides:
  - Endless storyboards are suspended while none of their targets is on the live tree
  - next_tick_ns is the one answer to whether an animation needs a tick
  - The browser host waits on the page timer for a delayed animation
  - Browser frame counts on an animated page and on an idle page
affects: [uno_window_frame needs-frame value, C# milestone host loop, ProgressBar, visual states]
tech-stack:
  added: []
  patterns:
    - "A host asks for a frame only for a tick that is due; a later tick is a deadline"
key-files:
  created:
    - tracking/deviations/261223-iv2-off-tree-endless-storyboards.md
  modified:
    - crates/uno-anim/src/time_manager.rs
    - crates/uno-anim/src/timeline.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/tests/range.rs
    - crates/uno-element/tests/visual_state_manager.rs
    - crates/uno-host-wasm/src/lib.rs
    - crates/uno-host-wasm/src/input.rs
    - crates/uno-capi/src/host_contract.rs
    - crates/uno-capi/tests/host_contract.rs
    - tools/wasm/scenarios/catalog.mjs
key-decisions:
  - "An endless storyboard is suspended while no element target is on the live tree, never-loaded controls included (deviation approved by the owner)"
  - "Endless means no expiration time, the test CompleteInternal uses, not duration_with_properties"
  - "uno_window_frame keeps reporting 1 during a BeginTime delay, because uno_next_wake reports only the dispatcher"
requirements: [ANIM-01, APP-06, APP-04]
completed: 2026-12-23
actuals:
  tokens: 10841
  tasks: 3
  commits: 3
plan_head_before: 92878faaa67073a86428e2f7e50287363adde117
plan_head_after: ae78566c25c2bd318f731784e39f6f958aa2dd9e
---

# Quick task 261223-iv2: Stop the WebAssembly host redrawing when nothing moves Summary

The time manager suspends endless storyboards whose targets left the live tree, and the browser
host waits on the page timer for delayed animations. In real Chrome the Buttons page now presents
0 frames in two seconds after every page was visited.

## Commits

| Task | Commit | Change |
|---|---|---|
| 1 | b8c49a7d | Suspend endless storyboards off the tree; read `next_tick_ns`; deviation |
| 2 | 3738de30 | Wait for a delayed animation on the page timer; C ABI value |
| 3 | ae78566c | Browser frame counts in the live catalog case |

## Browser frame counts

Frames presented in 2 s. Animation-frame callbacks were equal to frames in every row.

| Backend | Package | RangeProgress (must be more than 10) | Buttons, after every page (must be 0) |
|---|---|---|---|
| raster | Diagnostic | 125 | 0 |
| raster | Release | 121 | 0 |
| WebGL | Diagnostic | 120 | 0 |
| WebGL | Release | 120 | 0 |

Measured while planning, on a Diagnostic package built on 2026-12-21 (an older revision, not this
branch's base commit), raster and WebGL alike:

| Page | Before RangeProgress was visited | After |
|---|---|---|
| Buttons | 0 | 117-121 |
| Toggles | 0 | 95-101 |
| Lists | not measured | 71-78 |

Toggles and Lists were not counted again on this branch.

The measured packages name revision 3738de30, with `catalog.mjs` as a working edit. ae78566c
committed only that file, so the Rust sources are the same. The next runner call rebuilds both.

These counts come from a second run. In the first run the Release package came from a warm-up
build that overlapped the Task 2 edits: its wasm was linked at 15:23:38 and its manifest got the
digest of the finished tree at 15:26:59, so the runner did not rebuild it. That run passed too
(114/119/136/126 and four zeros), but it is not used as evidence. The second run used `--rebuild`
for both packages, with no edits in between. The cause is in `tools/wasm/build.ps1`: it computes
the source digest when it stages the package, not when it starts to compile. Not changed here.

## RED and guard results

| Test | Before the change | After |
|---|---|---|
| range: `indeterminate_bar_that_leaves_the_tree_asks_for_no_frame_until_it_returns` | RED, failed at "a bar off the tree asks for no frame" | pass |
| range: `indeterminate_bar_in_a_popup_animates_only_while_the_popup_is_open` | RED, open part passed, failed at "a closed popup asks for no frame" | pass |
| host-wasm: `an_endless_storyboard_off_the_tree_leaves_the_host_idle_until_its_target_returns` | RED, failed at "nothing on the page moves" | pass |
| host-wasm: `a_paused_storyboard_asks_for_no_frame` | RED | pass |
| host-wasm: `a_running_storyboard_asks_for_every_frame_and_a_finished_one_holds_its_value_idle` | guard, pass | pass |
| host-wasm: `storyboards_that_end_complete_off_the_tree` (added, see below) | guard, pass | pass |
| uno-anim: `repeat_behavior_forever_never_completes_and_keeps_requesting_frames` | guard, pass | pass |
| visual_state_manager: `when_go_to_state_current_state_forever_storyboard`, control now loaded | pass | pass |
| host-wasm: `a_delayed_storyboard_waits_on_the_page_timer_and_starts_on_time` | RED, the first drain raised nothing | pass |
| host-wasm: `drain_returns_the_earlier_of_the_dispatcher_and_animation_deadlines` | RED, 800 instead of 500 | pass |
| host-wasm: `beginning_and_resuming_a_storyboard_between_frames_asks_for_a_frame` | RED | pass |
| host-wasm: `a_brush_transition_asks_for_frames_until_it_ends` | guard, pass | pass |
| capi: `window_frame_needs_a_frame_for_a_running_or_delayed_storyboard_only` | RED with Task 1's `prepare_frame` line reverted, failed at "paused" | pass |

A RED test stops at its first failing assertion, so the assertions after it were not seen failing.

No export begins or pauses a storyboard. The C ABI test does that in Rust on the element the
live-tree observer reports, and makes every window call through the exports. No export or
dependency was added.

## Changed meaning of the C ABI value

`uno_window_frame` keeps its signature and header. Its needs-frame value changed in exactly two
cases: it is now 0 for a paused storyboard and 0 for an endless storyboard whose element is off
the live tree. It was 1 in both. It is still 1 while an animation runs or waits for its BeginTime.

## Deviations from Plan

**1. [Rule 1 - Bug] A storyboard counts as endless when it has no expiration time.**
The plan said "its duration with properties is Forever". That also covers two storyboards that do
end: an empty one with `RepeatBehavior="Forever"`, and one whose RepeatBehavior is a duration
around an endless child. The plan's rule would have kept both from raising Completed off the tree,
against its own statement that finite storyboards are unaffected. The new `never_ends` uses the
expiration time, as `CompleteInternal` does. `storyboards_that_end_complete_off_the_tree` covers
it. Commit b8c49a7d.

**2. [Rule 1 - Bug] Two upstream line references were wrong at the pinned commit.**
At 14364e6c the endless case of `CompleteInternal` is `storyboard.cpp:797-813` (plan: 789-793) and
`CParallelTimeline::UpdateAnimation` is `ParallelTimeline.cpp:111-224` (plan: 97-130). The
deviation file has the corrected lines. Commit 3738de30.

## Verification

| Check | Result |
|---|---|
| `cargo test --workspace --no-fail-fast` (covers steps 1, 2 and the golden renders of step 4) | exit 0, 4853 passed, 0 failed, 1 ignored (an existing doc example in `control_template.rs`) |
| Catalog suites with `--locked` (step 3) | exit 0, 42 passed |
| `cargo xtask image-diff --all` | exit 0, 84 goldens, 0 failed |
| Compiled theme: goldens, compare with loader, theme flip | exit 0, all three |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask stub-gate`, `cargo xtask core-purity` | exit 0 |
| `cargo xtask port-status --check` with the CI arguments | exit 0 |
| Browser: catalog live, pump, surface, input-fonts, catalog reports, catalog artifacts | exit 0, all six |
| Bindings, page scripts, Cargo files, goldens, image policies, size budget, baseline against `main` | unchanged |
| Changed files | 11, exactly the plan's `files_modified` |

Drive C: was full from about 15:38 to 15:42. Of these checks only the workspace test run
(15:23-15:52) overlapped it, and it passed, so nothing was rerun for that reason.

Not run, because the plan does not list them: `cargo xtask size`, `size-report --check`, `api-gen check`, the
catalog `pairs` case, and Firefox or WebKit. Nothing has run on CI.

## Report, do not fix

1. **Browser host and other frame reasons.** Confirmed by reading: `needs_another_frame` covers
   layout, a due animation tick and brush transitions. It does not cover a throttled pointer
   replay, a Rendering subscriber or remaining phased work, which `prepare_frame` reports.
2. **Lists page panic in debug builds.** The unchecked multiplication is still at
   `crates/uno-element/src/virtualization/wrapping_layout_strategy_impl.rs:576`. I did not
   reproduce the panic at 800x500.
3. **Removed ProgressBar not released.** Not investigated. The plan's finding stands: a templated
   bar stays alive after its last outside reference is dropped, indeterminate or not.
4. **`SkipToFill` on leave.** Still not ported for finite state storyboards.
5. **C ABI host that went idle: true, found by reading the code; no test covers it.** Nothing tells it that a storyboard began or resumed.
   `uno-anim` does not depend on `uno-host`, so `begin` and `resume` only record the request that
   `next_tick_ns` reports. `HostServices.request_frame` is called only for input that dirtied
   layout, direct manipulation, gestures and window code. The `request_frame` callback given to
   `uno_init` is stored, but no production code calls it. `uno_next_wake` reports only the
   dispatcher. So a visual state that input starts and that animates only Opacity asks for
   nothing. Until this is fixed, a C# host must call `uno_window_frame` after input and after any
   call that can start an animation. The two new 0 cases make this matter more, because a host now
   also goes idle on a paused storyboard and has to be told about its resume.

## Self-Check: PASSED

- The deviation file and all modified files exist.
- b8c49a7d, 3738de30 and ae78566c are ancestors of HEAD.
- No stub, skipped test or new dependency was added.
