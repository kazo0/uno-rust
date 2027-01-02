---
phase: 19-screen-reader-core-and-windows-bridge
plan: "11"
subsystem: accessibility
tags: [accesskit, catalog, windows, automation]
requires:
  - phase: 19-03
    provides: Checked full tree updates and headless Windows adapter helper
provides:
  - Initial and repeated trees for every registered catalog page
  - One reader across navigation and back with stable shell item ids
  - Named popup content and adapter acceptance checks
  - AccessKit notices and the package approval record
affects: [19-05, 19-06, 19-07, 19-08]
actuals:
  tokens: 4205
  tasks: 2
  commits: 2
plan_head_before: e1c64c26f6292a05187e9a31a2cfdecc01b22372
plan_head_after: 5a84cd52aec2b356ae9dd65c279a8dcd4449692f
tech-stack:
  added: []
  patterns: [headless shell startup, full updates through the Windows adapter]
key-files:
  created: [apps/catalog/tests/accessibility_tree.rs]
  modified: [apps/catalog/Cargo.toml, Cargo.lock, NOTICE, TOOLCHAIN.md]
key-decisions:
  - Require a named control from the page because the shell alone can exceed 20 nodes.
  - Check popup names on newly exposed nodes to distinguish repeated labels in the shell.
requirements: [A11Y-04]
requirements-completed: []
coverage:
  - id: D1
    description: Page startup, repeat reads, shell item ids across navigation and named popups
    requirement: A11Y-04
    verification:
      - kind: integration
        ref: cargo test --locked -p catalog --test accessibility_tree -- --nocapture
        status: pass
    human_judgment: false
  - id: D2
    description: Approved package use, exact upstream notices and unchanged hello size
    requirement: A11Y-04
    verification:
      - kind: other
        ref: target/19-11-notices.log, target/19-11-lock.log, target/19-11-size-after.log
        status: pass
    human_judgment: false
tested_commit: 5a84cd52aec2b356ae9dd65c279a8dcd4449692f
completed_tasks: 2
duration: 27min
completed: 2027-01-02
status: human_needed
---

# Plan 19-11 — Catalog trees and AccessKit notices

All 11 default pages and their popups passed the checker and the Windows adapter. The workspace suite still fails on 11 disconnected desktop checks.

## Task 1 — Catalog trees

Commit `26466085` adds the catalog integration tests and their three dev-dependency edges. The initial locked test run failed with E0432 and E0433 for the missing imports. Offline metadata then updated only the catalog entry in the lockfile. The catalog uses the direct path to `uno-accessibility` and both existing workspace pins, with `accesskit_windows` under `cfg(windows)`. No package or root manifest change was needed.

Each initial tree comes from a fresh headless shell. The second pass navigates a single shell through every page and back to Buttons with one AccessTree and one Windows adapter. The tests compare all ids in traversal order on repeat reads and track each shell navigation item by role and name across page changes. The shared build helper checks the tree before each handoff. The adapter uses a null HWND with no window, OS input, event raising or LRESULT conversion.

| Page | Initial nodes |
|---|---:|
| Buttons | 56 |
| Toggles | 80 |
| RangeProgress | 54 |
| TextInput | 62 |
| Lists | 84 |
| Dropdowns | 44 |
| FlyoutsDialogs | 46 |
| CommandsLayout | 81 |
| NavigationView | 66 |
| TabView | 53 |
| Settings | 51 |

The compiled build gave the same counts. The optional Touch build added two nodes to each of these trees and had 119 on Touch. Popup checks cover the flyout, menu alone and with its submenu, dialog, both enabled combo boxes, all three suggestion controls, command and navigation overflow, text and password context menus, and tooltips for the slider, InfoBar, AppBarButton and NavigationView. The Touch build also exercises both hold menus. All input stays in the headless host. Failure diagnostics use page names, indices and ids without dumping control text or trees.

No page or popup required a checker, role or peer fix. Two temporary negative controls verified the assertions. Clearing Buttons content failed the page namescope check even with at least 20 nodes. Replacing the shell on navigation failed the id comparison on Toggles. The original test source was restored and compared before the workspace run. The first empty-page probe used the wrong content property and returned `NotOnType`. The successful probe used `PROP_USERCONTROL_CONTENT`. An early popup build encountered LNK1104 while the previous test executable was running. It succeeded after that process finished.

## Task 2 — Notices and approval

Commit `5a84cd52` records the owner-approved STACK set and the exact direct and transitive packages from the 19-03 lockfile change. The AccessKit copyright and Chromium derivation are from the [pinned library header](https://github.com/AccessKit/accesskit/blob/accesskit-v0.25.2/accesskit/src/lib.rs#L1-L9). The MIT text and Chromium notice in NOTICE matched the upstream Git blobs for [LICENSE-MIT](https://github.com/AccessKit/accesskit/blob/accesskit-v0.25.2/LICENSE-MIT) and [LICENSE.chromium](https://github.com/AccessKit/accesskit/blob/accesskit-v0.25.2/LICENSE.chromium). The header credits Chromium in 2018 and the notice retains its own 2015 date.

## Verification on Windows x64

| Check | Result |
|---|---|
| Locked catalog integration tests | Default 15 passed, compiled 15 passed, touch-page 16 passed. Each includes one settings test. None failed, ignored or filtered. |
| Locked uno-accessibility | 28 passed, including the adapter duplicate-child negative control and password reveal protection. None failed, ignored or filtered. |
| Locked workspace build and strict all-targets Clippy | Passed without warnings |
| Locked workspace tests with no fail-fast | Exit 101. Standard harnesses reported 7,000 passed and 0 failed. One doctest in `control_template.rs` line 13 was ignored. Only `synthetic_touch_and_pen_streams_arrive_as_input_events` was filtered to avoid desktop input. The separate screen harness failed as detailed below. No new failures. |
| Port status with the workspace log and closed phases 1 through 9 | Passed |
| Stub gate, core purity, Skia gate, manifest, protected paths and diff checks | Passed |
| Plan gate against local main at `d7ab2bc8` | Zero findings at `5a84cd52` for 19-01, 19-02, 19-10, 19-03 and 19-11 |
| Locked hello normal Windows dependency graph | No AccessKit or uno-accessibility |
| Windows hello size before and after | 7,054,848 bytes both times, delta 0. Budget 7,119,974, margin 65,126. |

The separate `surface_loss_win32` harness matched 19-03. Each failed case reported zero of 100 window points readable. The failures were `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`, `ten_starts`, `first_frame_fails`, `delayed_animation`, `idle` and `idle_minimised`. The passes were `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`.

## Evidence and remaining checks

Ignored logs under `target/19-11-*.log` include `base`, `tested`, `size-before`, `size-after`, `red-startup`, `startup`, `popups`, `expanded`, `negative`, `negative-final`, `green`, `compiled`, `touch`, `accessibility`, `build`, `clippy`, `test`, `tally`, `port`, `stub-gate`, `core-purity`, `skia-gate`, `gate`, `hello`, `notices`, `lock`, `manifest`, `protected` and `scope`. The D-drive workspace target and the original size target junction were preserved.

A readable Windows desktop is still needed to rerun the screen checks. No live reader, real pointer injection, other platform, CI or publication checks ran. A11Y-04 remains open for phase verification. The work changed no Phase 28 guard, core code, protected image, policy, sidecar, threshold or budget.
