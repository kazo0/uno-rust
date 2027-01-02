---
phase: 28-app-faults-that-end-or-hang-the-app
plan: 08
subsystem: controls
tags: [events, loading, hit-testing, reentrancy, c-api]
requires:
  - phase: 28-03
    provides: "Handler guard and separate framework listeners"
  - phase: 28-04
    provides: "Open-borrow checks at handler entry"
  - phase: 28-05
    provides: "Layout depth and iteration limits"
  - phase: 28-06
    provides: "Property number validation"
  - phase: 28-07
    provides: "Loaded round and ancestor limits"
provides:
  - "Recovery tests for control events, nested loading and C callbacks"
  - "Iterative hit testing and inherited class data release"
affects: [28-09, 28-10]
actuals:
  tasks: 3
  commits: 4
  plan_head_before: eb9c1e012f19e596b9af7716dc6a91cd0208a553
  plan_head_after: 52916b781885b02c74e219f9ce8bfbcae0555128
tech-stack:
  added: []
key-files:
  created:
    - crates/uno-theme-fluent/tests/app_faults.rs
    - crates/uno-element/tests/nested_loaded.rs
    - crates/uno-capi/tests/app_faults.rs
  modified:
    - crates/uno-element/tests/app_faults.rs
    - crates/uno-element/tests/handler_loops.rs
    - crates/uno-element/src/hit_test.rs
    - crates/uno-props/src/dependency_object.rs
key-decisions:
  - "Test real Fluent templates in uno-theme-fluent and synchronous CommandBar events separately in uno-element."
  - "Keep traversal off the call stack and reuse the existing release worklist."
requirements: [OBJM-10]
requirements-completed: []
completed: 2027-01-02
status: complete
---

# Phase 28 plan 08 — Recovery after a handler loop

The work resumed on `eb9c1e012f19e596b9af7716dc6a91cd0208a553` with four test files already in progress. The runs below include the earlier executor's baseline and bounded negative controls.

| Task | Commit | Result |
| --- | --- | --- |
| 1 | 15cb7048 | Control events and recovery with and without Fluent templates |
| 2 | acc67d3d | Deep hit testing, release and 100 frames of Loading and Loaded |
| 3 | 60e0c85b | Reports, status codes and recovery through the C interface |
| 3 follow-up | 52916b78 | Classify and check the intentional depth report in the existing 300-element test |

## Event coverage

The shared nesting guard checks for repeated app handlers at 250 levels or 512 KiB. Hard limits add 50 levels or 128 KiB. Each new synchronous control case checks one report and then an ordinary round of events on a 1 MiB thread.

| CO-30 case | Test |
| --- | --- |
| ToolTip | `runaway_tool_tip_is_stopped_and_works_again` |
| AppBar | `runaway_app_bar_is_stopped_and_works_again`, `runaway_app_bar_with_its_states` |
| CommandBar | `runaway_command_bar_without_a_template`, `runaway_command_bar` |
| NavigationView | `runaway_navigation_view_pane` |
| SplitView | `runaway_split_view_with_its_states` |
| Flyout | `runaway_flyout_opening` checks one open popup and none after Hide |
| Sliders | `runaway_value_changed` |
| Property changes | `runaway_observers_write_each_other`, `runaway_metadata_callbacks_write_each_other`, `runaway_hooks_of_a_class_of_the_app_write_each_other` in uno-props |

The Fluent tests live in uno-theme-fluent to use its existing XAML loader. This adds one test file outside the original list. The Fluent CommandBar finishes transitions across frames. `a_command_bar_that_opens_and_closes_in_turn_does_not_nest` checks that Opened and Closed keep alternating without a stop. Opening and Closing nest synchronously with this template. Without the template, Opened and Closed also nest synchronously.

Phase 13 was present. `runaway_view_changed_scrolls_again`, `runaway_view_changing_scrolls_again` and `runaway_view_changing_and_view_changed` check the nesting guard, wheel scrolling, offset, content position, scrollbar and subsequent event order. `a_view_changed_handler_that_comes_to_rest_is_no_fault` checks a no-op and a single correction without a stop.

## Deep trees

Loading runs during measure. The layout depth limit alone stops it, so the app gets one report. Loaded reaches the round limit and the layout depth limit, giving two reports. The slow path leaves out entries with more than 250 ancestors. Both cases draw and sample a button for 100 frames, click it in frames 1, 50 and 100, remove the chain, check a fresh Loaded and verify the live object count returns to its starting value.

| Handler | Depth at frames 1, 20 and 100 (debug and release) | Debug bytes | Release bytes |
| --- | --- | --- | --- |
| Loaded | 251, 251, 251 | 7,344 | 4,472 |
| Loading | 249, 249, 249 | 241,792 | 255,240 |

The stack figures are the highest byte counts observed by `handler_nesting::deepest` at handler entry on Windows x64. They do not measure the entire thread's high-water mark.

Two more tests exercise 5,000 elements on a 1 MiB stack. `runaway_click_on_a_deep_tree` checks pointer input and both visibility modes of the public hit test. The walk uses explicit entry and exit records to preserve reverse render order and include each ancestor once. When layout reports excessive depth, it skips subtrees whose arrange slots were cleared. The first iterative version still ran for over a minute on the deep click test. That run was stopped and a concurrent relink failed with LNK1104 while its executable was open. After the executable closed, the fresh debug run passed all 26 hit tests and all four nested tests. Both visibility modes returned 249 hits in debug and release. The deep-tree suite took 72.85 s in debug under load and 4.57 s in release.

`nested_panels_of_an_app_are_dropped` verifies that a subclass without a drain hook uses the nearest one on the base chain. This passes the children to the existing iterative release loop. No new worklist or class slot was needed.

## C interface

`runaway_events_through_c`, `runaway_property_callbacks_through_c` and `runaway_property_hook_of_a_c_class` reach the handler nesting guard. The last test counts IsEnabledChanged events to check that the built-in Control hook still ran on every write. `runaway_size_changed_through_c` reaches the layout iteration limit. All four run with the report slot returning true and false, with a class without the slot, and without an Application. The tests check UTF-8 and the reported event, property or layout, calls back into the API from the report, statuses, reuse and zero remaining handles.

## Negative controls

- The earlier bounded runs without the guard reached the test caps, including `Flyout.Opening: 301 calls`, 301 calls for the two Fluent controls and 302 for the mixed scrolling case. The three nested C cases reached 601 calls. SizeChanged still stopped after 83 calls until its layout protection was disabled in a separate run, when it reached 601.
- With the guard bypassed in a local debug build, a 180-call cap and a larger test stack, the untemplated CommandBar failed with zero stops instead of one.
- Without the slow Loaded ancestor check the bounded run printed `depth in frame 1, 20 and 100: [253, 291, 453]` and failed with `left: 453`, `right: 291`. Both temporary mutations were restored.
- Before the fixes, the earlier runs of the deep click and panel release tests each ended with `0xc00000fd, STATUS_STACK_OVERFLOW`.

## Verification

Windows x64, two Cargo build jobs. The resumed runs used Windows job objects with per-process memory caps from 1.5 to 3 GiB. Tests that can create windows ran on a separate noninteractive desktop. The desktop injection test `synthetic_touch_and_pen_streams_arrive_as_input_events` was deliberately filtered out.

| Check | Result |
| --- | --- |
| uno-element app_faults | 25 passed in debug and 25 in release |
| Fluent app_faults | 3 passed in debug and 3 in release |
| uno-element nested_loaded | 4 passed in debug and 4 in release |
| uno-element hit_test | 26 passed in debug |
| uno-capi | 76 passed in debug, including all 4 app_faults tests. The 4 also passed in release |
| uno-element handler_loops | 24 passed in debug and 24 in release after the assertion change |
| Workspace before the test-only follow-up | 6,672 passed in the Rust harness, one ignored control_template doctest. The separate surface_loss_win32 target failed |
| Port status | Passed with this workspace log and closed phases 1 through 9 |
| Workspace tests with runaway cases excluded | 6,575 passed, 98 filtered including the injection test, zero guard messages. The same custom target failed. The Win32 host tests logged four missing symbol-font warnings |
| Compiled Fluent | 555 passed |
| Compiled catalog | 112 passed in the Rust harness. The same custom target failed |
| Windows workspace Clippy, all targets with warnings denied | Passed |
| Linux x86_64 workspace Clippy, all targets with warnings denied | Exit 0. Cargo warned about an unused uno-host-headless dependency in the unchanged uno-host-win32 manifest |
| stub-gate, core-purity, skia-gate | Passed |
| plan-gate against the base | Seven non-exempt files and four commits, zero findings |
| image-diff --all | 83 rendered goldens passed and the stored s01-scene spike also passed. All 84 PNGs in golden-candidates matched the saved base directory byte for byte |
| Windows x64 dist | 7,035,904 bytes before, 7,036,928 after (+1,024). The unchanged budget is 7,119,974 bytes, leaving 83,046 |

The first scan with `--nocapture --skip runaway_` found one layout warning in `three_hundred_nested_elements_all_get_loaded`. The test builds 300 levels by design. After the 28-05 and 28-07 merge this exceeds the layout limit, even though all 300 elements get Loaded exactly once. The follow-up in handler_loops.rs is outside the original file list. It keeps the count and uniqueness checks, requires exactly one layout report and gives the test the `runaway_` prefix for tests that force a stop. The full workspace and port-status ran before this test-only change. The entire handler_loops suite ran afterwards in both profiles, followed by the repeated workspace scan.

The custom `surface_loss_win32` executable ran eight scenarios. `creation_fails`, `lost_then_software`, `lost_then_again`, `empty_frames` and `close_order` each reported that only 0 of 100 window points were readable. `no_picture`, `nothing_changed` and `bad_capture` passed. These results are separate from the Rust harness totals and match the earlier baseline. A workspace command including this executable exits 101. Rerun this target with a readable window before declaring the workspace green.

No Linux or macOS runtime, arm64, browser, owner session or post-merge verification was run.

## Follow-up

T-15-18 is open on this base and assigned to 28-09, or 28-10 after phase 15 merges. There is no `ContentRoot::set_metrics` or `display_information.rs` here. The current `ContentRoot::set_rasterization_scale` calls `XamlRoot::raise_changed`, which invokes the snapshot directly without the guard. Existing tests count ordinary scale notifications. No test here recursively changes the scale. Check both XamlRoot.Changed and DisplayInformation.DpiChanged after integration and rerun these suites with 28-09.

Self-recursing app overrides such as go_to_state, measure or validate are outside D-01. Layout has its own depth limit. No control, host, ABI, header, dependency, golden, threshold, policy or size budget changed. No upstream expectation changed.

## Self-Check: PASSED

The four task commits are present on the worktree branch. The seven code and test files exist, the temporary mutations are gone and the protected paths have no changes. This checks the implementation and its records. The five baseline screen-read failures still prevent a green workspace run.
