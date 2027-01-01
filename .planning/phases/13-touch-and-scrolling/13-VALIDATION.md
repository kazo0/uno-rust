---
phase: "13"
slug: "touch-and-scrolling"
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-30"
---

# Phase 13 — Validation Strategy

> From `13-RESEARCH.md`, "Validation Architecture", and the eleven plans. The state is that of the runs of plan 13-11, 2027-01-01. The exact commands with their visible failure signs are in the plans.

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test`, Rust 1.100.1; Node 24 for the browser |
| **Config file** | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| **Quick run command** | `cargo test -p uno-element --test scroll_viewer --test virtualizing_stack_panel --test direct_manipulation --test button` |
| **Full suite command** | `cargo test --workspace --no-fail-fast` |

## Sampling Rate

- **After every task commit:** the commands of the task, and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **After every plan:** clippy and all tests of the workspace, `port-status` with the test log, `cargo xtask stub-gate`, `core-purity`, `skia-gate`
- **Before `/gsd:verify-work`:** `cargo xtask image-diff --all` with fresh candidates, `cargo xtask size`, `size-report --check`, the wasm build, CI green on all systems

`cargo test` ends with 0 when a filter finds no test. So the key tests are run once more alone with `--exact`, and the command looks for "1 passed".

"Workspace checks" below means the lines of "After every plan".

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 13-01-01 | 01 | 1 | LAYT-05, CTRL-01 | T-13-03 | The offset stays in its range, and the last request counts, between two layouts | integration | `cargo test -p uno-element --test virtualizing_stack_panel`; `--test scroll_viewer --test scroll_viewer_snap_zoom --test selectors --test direct_manipulation` | yes, cases new | green |
| 13-01-02 | 01 | 1 | LAYT-05, CTRL-01 | T-13-01, T-13-02, T-13-SC | Infinite, NaN and huge distances end; items of height zero end; mixed heights reach the true end; the room is never below zero | integration, workspace | `cargo test -p uno-element --no-run`, then `timeout 120 cargo test -p uno-element --test virtualizing_stack_panel --test scroll_viewer --test scroll_viewer_anchoring --test scroll_bar --test selectors`; the record; workspace checks | yes, cases new | green |
| 13-02-01 | 02 | 1 | TREE-13 | T-13-04, T-13-05 | No Click after a release outside, for three devices | integration | `cargo test -p uno-element --test button`; `grep` for the one registration (plan) | yes, cases new | green |
| 13-02-02 | 02 | 1 | TREE-13 | T-13-04, T-13-SC | The same for each control of the base; the browser too | integration, browser, workspace | `cargo test -p uno-element --test buttons --test button --test scroll_primitives --test scroll_bar --test selectors`; `cargo test -p uno-host-wasm --test input`; `node tools/wasm/test.mjs input-fonts --case routing --timeout-ms 600000`; workspace checks; `image-diff --all` | yes, cases new | green |
| 13-03-01 | 03 | 2 | LAYT-05 | T-13-06, T-13-07 | A fling always ends; a speed that is not finite starts none | integration, unit | `cargo test -p uno-element --test virtualizing_stack_panel --test scroll_viewer --test scroll_viewer_snap_zoom --test selectors`; `cargo test -p uno-element --lib scroll_velocity_tracker` | yes, cases new; tracker file new | green |
| 13-03-02 | 03 | 2 | CTRL-01 | T-13-07 | Arrow and track stop at both ends | integration | `cargo test -p uno-element --test virtualizing_stack_panel --test scroll_viewer --test scroll_bar` | yes, cases new | green |
| 13-03-03 | 03 | 2 | LAYT-05 | T-13-08, T-13-SC | No distance is used twice | integration, workspace | `cargo test -p uno-element --test scroll_viewer_anchoring --test virtualizing_stack_panel --test scroll_viewer --test direct_manipulation`; workspace checks; `image-diff --all` | yes, cases new | green |
| 13-04-01 | 04 | 2 | TREE-14 | T-13-09 | Two fingers on one point give scale 1; the oracle tests stay | unit | `cargo test -p uno-input`; `cargo test -p uno-host-headless --test input_pointer` | yes, cases new | green |
| 13-04-02 | 04 | 2 | TREE-14 | T-13-10, T-13-11, T-13-12, T-13-13 | No finger stays in the list; none of a gesture clicks; two taps both click; no finger takes an area or a control from another; no jump when a finger comes or goes; handlers may change the tree | integration | the exact tests for the held finger, the slow pinch, the jump, two lists, the drag and the taps (plan); `cargo test -p uno-element --test direct_manipulation --test manipulations --test button --test scroll_viewer --test context_requested_input` | yes, cases new | green |
| 13-04-03 | 04 | 2 | TREE-14 | T-13-SC | An element without the System bit keeps its finger | upstream test, workspace | the exact test `an_element_without_system_mode_keeps_its_finger`; `cargo test -p uno-element --test manipulations --test direct_manipulation`; workspace checks | yes, case new | green |
| 13-05-01 | 05 | 3 | LAYT-05 | T-13-15 | none new; it shows the state of today | integration | `cargo test -p uno-theme-fluent --test lists_fluent -- --list` with the name of the test (plan); `cargo test -p uno-element --test selectors` | yes, cases new; tracker file new | green |
| 13-05-02 | 05 | 3 | LAYT-05 | T-13-14, T-13-15, T-13-SC | A tiny snap interval ends at once | integration, workspace | `cargo test -p uno-theme-fluent --test lists_fluent`, also with `--features compiled`; `cargo test -p uno-element --no-run`, then `timeout 120 cargo test -p uno-element --test selectors --test scroll_viewer_snap_zoom --test scroll_viewer --test virtualizing_stack_panel`; workspace checks; `image-diff --all` | yes, cases new | green |
| 13-06-01 | 06 | 3 | TREE-14 | T-13-16, T-13-17 | A tap hits what is drawn there, also in a scrolled list with a stored zoom; a zoom that is not finite is refused | integration, pictures | `cargo test -p uno-element --test hit_test --test transforms --test pinch_zoom --test scroll_viewer_snap_zoom --test scroll_viewer --test scroll_viewer_viewport --test virtualizing_stack_panel`; the exact test `a_scrolled_list_with_a_stored_zoom_stands_at_its_rows`; `cargo test -p uno-element --lib set_refuses_a_zoom_that_is_not_finite`; fresh candidates and `image-diff --all` | yes, cases new | green |
| 13-06-02 | 06 | 3 | TREE-14 | T-13-18, T-13-19 | A pinch clicks nothing; the smallest zoom divides safely | integration | `cargo test -p uno-element --test pinch_zoom`; the neighbours (plan) | no, Task 1 makes it | green |
| 13-06-03 | 06 | 3 | TREE-14 | T-13-SC | No package is added | upstream tests, workspace | `cargo test -p uno-element --test items_repeater_scroll`; the record; workspace checks; `image-diff --all` | yes, cases new | green |
| 13-07-01 | 07 | 4 | CTRL-01, TREE-14 | T-13-20, T-13-21 | A handler may scroll or remove the ScrollViewer | integration | `cargo test -p uno-element --test scroll_viewer --test scroll_viewer_snap_zoom --test scroll_viewer_anchoring --test scroll_viewer_viewport --test selectors --test virtualizing_stack_panel --test pinch_zoom --test event_inventory` | yes, cases new | green |
| 13-07-02 | 07 | 4 | CTRL-01, TREE-14 | T-13-SC | One end per gesture, also before a layout and with a snap | integration, workspace, size | the exact tests `a_release_before_the_layout_ends_once`, `a_snap_that_glides_ends_once`, `one_swipe_changes_the_selection_once` (plan); `cargo test -p uno-theme-fluent --test lists_fluent`, also with `--features compiled`; workspace checks; `image-diff --all`; `size`; `size-report --check`; `tools/wasm/build.ps1 -Mode Adapter` | yes, cases new | green |
| 13-08-01 | 08 | 5 | TREE-14 | T-13-23 | Snap points that are not finite do not count | integration | `cargo test -p uno-element --test scroll_viewer_snap_zoom zoom`; `cargo test -p uno-element --test pinch_zoom`; `cargo test -p uno-xaml` | yes, cases new | green |
| 13-08-02 | 08 | 5 | TREE-14 | T-13-22, T-13-SC | No frame callback after the end or an unload | integration, workspace, size | `cargo test -p uno-element --test scroll_viewer_snap_zoom --test pinch_zoom --test scroll_viewer --test direct_manipulation`; workspace checks; `image-diff --all`; `size`; `size-report --check`; `tools/wasm/build.ps1 -Mode Adapter` | yes, cases new | green |
| 13-09-01 | 09 | 5 | LAYT-05, CTRL-01, TREE-13, TREE-14 | T-13-26 | The normal build does not list or load the page Touch | integration | `cargo test -p catalog --test touch_page`, also with `--features touch-page` | no, Task 1 makes it | green |
| 13-09-02 | 09 | 5 | LAYT-05, CTRL-01, TREE-13, TREE-14 | T-13-26, T-13-SC | The page is not in the normal file | integration, size, pictures, workspace | the exact test `every_check_of_the_owner_works_headless` with the feature; the line in ci.yml; size and marker of the release file, both ways (plan); `image-diff --all`; `xaml-check`; `size`; `size-report --check`; workspace checks | yes, after Task 1 | green, except the size against before the page: measured by 13-09, not repeated |
| 13-10-01 | 10 | 6 | TREE-14 | T-13-24, T-13-25, T-13-29, T-13-30 | The server refuses public addresses, gives out only the package, without paths of the PC or the name of the user folder, and ends by itself | tool | `pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Touch`; `node tools/wasm/serve-lan.mjs --package target/wasm/touch --check`; marker in both packages (plan) | no, Task 1 makes server and mode | green |
| 13-10-02 | 10 | 6 | TREE-14 | T-13-28, T-13-SC | No address of a network in a file | host, browser, workspace | `cargo test -p uno-host-win32 --test pointer_injection`; `cargo test -p uno-host-wasm --test input`; `node tools/wasm/test.mjs input-fonts --case routing --timeout-ms 600000`; workspace checks | yes, cases new | green, except the injection test on Windows: SKIPPED |
| 13-10-03 | 10 | 6 | LAYT-05, CTRL-01, TREE-13, TREE-14 | T-13-27 | Only the owner's own answer is recorded | person | none: `checkpoint:human-verify`, gate `blocking-human` | no, Task 2 makes the list | pending |
| 13-11-01 | 11 | 7 | TREE-14 | none new | The movement of a release stops at an element that keeps its fingers; with the default mode the outer area still gets it | integration | `cargo test -p uno-element --test manipulations --test direct_manipulation --test scroll_viewer` with `a_release_stops_at_an_element_without_system_mode` and `a_movement_of_a_descendant_goes_past_an_element_without_system_mode` | yes, cases new | green |
| 13-11-02 | 11 | 7 | TREE-14, LAYT-05 | none new | The nine active upstream tests `When_DirectManipulation...` | upstream tests | `cargo test -p uno-element --test input_rows when_direct_manipulation`; `port-status` with the test log | yes, cases new | green |
| 13-11-03 | 11 | 7 | CTRL-01, LAYT-05 | none new | none; known differences get a record | integration, check | `cargo test -p uno-element --test scroll_viewer --test scroll_viewer_snap_zoom` with `a_release_without_a_coast_leaves_its_own_movement_out` and `regular_far_snap_points_count_from_the_near_edge`; the five fields of the three records | yes, cases new | green |
| 13-11-04 | 11 | 7 | LAYT-05, CTRL-01, TREE-14 | T-13-SC | Nothing of the owner is filled in | check, workspace, browser | `grep` for "by a row" and TO FILL in 13-OWNER-CHECKS.md; workspace checks; `image-diff --all`; `size`; Linux clippy; `tools/wasm/build.ps1 -Mode Adapter`; `node tools/wasm/test.mjs input-fonts` with `routing`, `editing`, `page` | yes | green |

## Wave 0 Requirements

No separate wave: each task writes its tests first.

- [x] A finger with an own id in the headless host (13-04, Task 1)
- [x] `crates/uno-element/tests/pinch_zoom.rs` (13-06, Task 1)
- [x] Swipe tests with the real style of FlipView (13-05, Task 1)
- [x] Tracker files for the speed tracker and for FlipView with a StackPanel (13-03, 13-05)
- [x] The size of the release catalog before the page Touch (13-09, Task 1, before its first change)

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| A long press opens a menu that stays open, and the item runs (check 2) | TREE-14 | Needs a finger on a real screen | 13-10, Task 3, point 1 |
| List, FlipView, button and zoom under real fingers | LAYT-05, CTRL-01, TREE-13, TREE-14 | How it feels, and what real hardware sends | 13-10, Task 3, points 2 to 5 |

**Approval:** automated part done 2027-01-01 on `e46f5213`, the last commit with code: 6480 tests passed, 0 failed, 1 ignored, 1 left out (the injection test on Windows, see below); clippy for Windows and Linux, `port-status` and the gates clean; all 83 pictures of `image-diff` pass, and all 84 drawn files are byte for byte those of `6271a6dd`. The suites with `compiled` and `size` ran on `635194c1`; after it only the names and asserts of five tests changed. Also run here: the page Touch with its feature, `input-fonts` with `routing`, `editing` and `page`, the packages Touch, Release and Adapter, and `serve-lan.mjs --check` on 127.0.0.1. Not repeated: the size of the release catalog before the page Touch, which only 13-09 could measure. **Open:** the injection test ran and printed SKIPPED, because Windows refuses injected input in a disconnected session, so two fingers through the host of Windows are not proven. CI has not run, so nothing has been tested on macOS, and for Linux there is only clippy. 27 rules of the kind "must not" have no test that the plans name; 13-VERIFICATION.md gives the finding for each. The checks and decisions of the owner (13-10, Task 3, and 13-OWNER-CHECKS.md) are open.
