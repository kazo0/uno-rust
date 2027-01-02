---
phase: 19-screen-reader-core-and-windows-bridge
plan: "02"
subsystem: accessibility
tags: [automation, selectors, command-bar, virtualization]
requires: []
provides:
  - PositionInSet, SizeOfSet and Level for six selector item peers
  - Dynamic primary and secondary command set properties
affects: [19-03, 19-05]
actuals:
  tokens: 10017
  tasks: 3
  commits: 3
tech-stack:
  added: []
  patterns: [shared peer overrides, live container index lookup]
key-files:
  created:
    - crates/uno-element/tests/automation_sets.rs
    - tracking/deviations/19-02-set-positions-in-the-peer-files.md
  modified:
    - crates/uno-element/src/selectors/selector_automation_peer.rs
    - crates/uno-element/src/selectors/list_view_automation_peer.rs
    - crates/uno-element/src/selectors/grid_view_automation_peer.rs
    - crates/uno-element/src/selectors/list_box_automation_peer.rs
    - crates/uno-element/src/selectors/flip_view_automation_peer.rs
    - crates/uno-element/src/dropdowns/combo_box_automation_peer.rs
    - crates/uno-element/src/tabs/tab_view_item_automation_peer.rs
    - crates/uno-element/src/commands/app_bar_button_automation_peer.rs
    - crates/uno-element/src/commands/app_bar_toggle_button_automation_peer.rs
key-decisions:
  - Use the current selector mapping and group cache for each query.
  - Use the existing overflow owner lookup and cached template button.
requirements: [A11Y-04]
requirements-completed: []
coverage:
  - id: D1
    description: List, grid, list box and grouped item counts under insertion, removal and virtualization
    requirement: A11Y-04
    verification:
      - kind: integration
        ref: cargo test --locked -p uno-element --test automation_sets --test selectors --test automation
        status: pass
    human_judgment: false
  - id: D2
    description: FlipView, ComboBox and TabView set properties
    requirement: A11Y-04
    verification:
      - kind: integration
        ref: cargo test --locked -p uno-element --test automation_sets --test tab_view --test dropdowns
        status: pass
    human_judgment: false
  - id: D3
    description: Dynamic command positions, overflow and idempotent More button updates
    requirement: A11Y-04
    verification:
      - kind: integration
        ref: cargo test --locked -p uno-element --test automation_sets --test commands
        status: pass
    human_judgment: false
tested_commit: 8dfc5a6ef5f954f5a0f0f80af764d33eb7410965
completed_tasks: 3
duration: 30min
completed: 2027-01-02
status: human_needed
---

# Plan 19-02 — Set positions for item and command peers

The six selector item peers now report their position, set size and level from the current container mapping. Both command button peers count visible buttons in their current set. A11Y-04 remains open for the accessibility tree and bridge work.

## Task commits and test evidence

| Commit | Change | Red before implementation | Passing suites at that step |
|---|---|---|---|
| `875622d3` | ListView, GridView and ListBox | 6 failed, 2 passed | 8 automation_sets, 74 selectors, 72 automation |
| `be043f3d` | FlipView, ComboBox and TabView | 3 failed, 8 passed | 11 automation_sets, 81 dropdowns, 27 tab_view |
| `8dfc5a6e` | AppBarButton and AppBarToggleButton | 4 failed, 12 passed | 16 automation_sets, 25 commands |

The first red run for `virtualized_rows_use_the_entire_source_without_realizing_more` reported `left: (-1, -1)` and `right: (1000, 1000)`. Scrolling to the last row now reports 1000 of 1000. Queries across the realized rows leave the panel's container count unchanged. The separate cost measurement belongs to 19-05.

The tests port the T067 and T068 peer and selection assertions in Uno `2644c82a6f` Given_AccessibleListView.cs and both primary automation set assertions in WinUI `14364e6c` CommandBarFlyoutTests.cs. The latter use a headless bar with More shown or hidden. No screen reader or real desktop input was used for these tests.

## Decisions and deviations

- The base peer reads each attached value first. The fallback uses the live index and the collection size, or the modern panel's group cache. The grouped test covers groups of two and three separated by an empty group. A legacy panel returns -1 for both group numbers. Detached and removed containers return -1. The tab row uses the same parent selector lookup.
- The planned ordering deviation is recorded in `tracking/deviations/19-02-set-positions-in-the-peer-files.md`. The peer reads both public command lists and uses the existing owner lookup across the popup. AppBar already caches the template's ExpandButton or MoreButton. Only a primary size query updates its two attached values, comparing each before writing. The test observed two changes on the first query and none on repeat.
- The first command test run after implementation tried to create peers after collapsing buttons. The framework rejects that request. The tests now retain the original peers across collapse and verify both properties return -1. Resizing moves two commands to the overflow and updates both sets.
- All code changes are confined to the nine named peer files and one integration test. The lockfile, shared controls, goldens, references, policies and budgets are unchanged.

## Verification

The three implementation tasks passed their focused checks. Workspace verification is **red** on the disconnected Windows desktop. The only failing target is `catalog --test surface_loss_win32`, also recorded in the phase 15 verification. A connected desktop check remains open. No manual checks were marked complete.

| Check | Result |
|---|---|
| Locked workspace build | Passed |
| Locked Clippy across all workspace targets with warnings denied | Passed without warnings |
| `cargo test --locked --workspace --no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` | Exit 101. Standard harnesses reported 6,707 passed, 0 failed, 1 ignored doctest in control_template.rs and 1 filtered real desktop pointer injection test. The custom desktop harness separately reported 4 passes and 11 failures. |
| Port status using the workspace test log and closed phases 1 through 9 | Passed |
| Stub gate, core purity, Skia gate, deviation fields and protected paths | Passed |
| Wasm Adapter with 1,800 second timeout | Passed all groups. Node ended with `ADAPTER_OK 5`. The module measured 12,405,574 bytes. |
| Plan gate against local main, body `Plan: 19-02` | Zero findings at the implementation commit. Main advanced to `d7ab2bc8` without overlapping these files. The implementation was based on `d0e03073`. |

Each failing desktop scenario reported zero of 100 points readable. The failures were `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`, `ten_starts`, `first_frame_fails`, `delayed_animation`, `idle` and `idle_minimised`. The four passes were `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`.

## Size and local evidence

On Windows x64, `cargo xtask size` measured **7,019,520 bytes** at `53901f6b9aa16a8bc538be1f0996b26c6543808f` before editing and **7,021,056 bytes** after implementation. Growth of **1,536 bytes** is within the 8,000-byte plan limit and leaves 98,918 bytes under the unchanged 7,119,974-byte maximum.

The ignored target directory holds the baseline in `base-19-02.txt`. Logs use the prefix `target/19-02-` with suffixes `red1.log` through `red3.log`, `green1.log` through `green3.log`, `build.log`, `clippy.log`, `test.log`, `port.log`, `stub.log`, `purity.log`, `skia.log`, `size-before.log`, `size-after.log`, `wasm.log`, `adapter.log`, `gate-current.log`, `scope.log` and `status.log`. The status log includes exit codes for the workspace checks and size. No publishing or CI operations ran.

## Integration with Phase 28

After merging main at `d7ab2bc8`, I verified that a grouped item in a legacy panel reports level 2 while its position and set size remain unknown. WinUI `14364e6c`, `ItemAutomationPeer_Partial.cpp` lines 927–957, determines the level from grouping independently of the panel. The existing legacy panel test now checks all three values.

All 298 focused tests passed, including 16 set tests and three listener checks. Strict Clippy passed for the set test target. See `target/19-02-after-legacy.log` and `target/19-02-after-legacy-clippy.log`. The full workspace, adapter and size results above predate the merge.

## Self-check

All three task commits and the planned files are present. The workspace failure remains open. Windows screen checks and physical screen reader verification remain open.
