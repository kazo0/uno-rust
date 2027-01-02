---
phase: 19-screen-reader-core-and-windows-bridge
plan: "03"
subsystem: accessibility
tags: [accesskit, automation, windows, tree-validation]
requires:
  - phase: 19-01
    provides: Peer lookup and lifetime management
  - phase: 19-02
    provides: Selector and command position properties
  - phase: 19-10
    provides: On-demand listener guards
provides:
  - Full single-window updates, weak owner identities and Invoke dispatch
  - Role mapping, modal ordering, current-tree relations and privacy checks
  - Pre-handoff validation and Windows adapter test helper
affects: [19-04, 19-05, 19-06, 19-07, 19-11]
actuals:
  tokens: 19801
  tasks: 3
  commits: 7
plan_head_before: abcc776e9384ea2c8737727c71aca0f57db39b5c
plan_head_after: aaf56c19cde06e3f870ada780b45ca76de4ebfa5
tech-stack:
  added: [accesskit 0.25.2, accesskit_windows 0.35.3]
  patterns: [iterative peer traversal, weak identity keys, checked full updates]
key-files:
  created:
    - crates/uno-accessibility/Cargo.toml
    - crates/uno-accessibility/src/lib.rs
    - crates/uno-accessibility/src/ids.rs
    - crates/uno-accessibility/src/actions.rs
    - crates/uno-accessibility/src/roles.rs
    - crates/uno-accessibility/src/check.rs
    - crates/uno-accessibility/tests/support/mod.rs
    - crates/uno-accessibility/tests/tree.rs
    - crates/uno-accessibility/tests/roles.rs
    - crates/uno-accessibility/tests/check.rs
    - tracking/deviations/19-03-what-accesskit-leaves-out.md
  modified: [Cargo.toml, Cargo.lock]
key-decisions:
  - Resolve forward references after the walk and commit targets only after validation.
  - Retain weak owner identities across peer recreation. Reserve node 1 for the window.
  - Use the Windows locale conversion API for explicit LCIDs and fall back to the element language.
requirements: [A11Y-04]
requirements-completed: []
coverage:
  - id: D1
    description: Tree order, focus, stable identities, Invoke and Windows adapter
    requirement: A11Y-04
    verification:
      - kind: integration
        ref: cargo test --locked -p uno-accessibility --test tree
        status: pass
    human_judgment: false
  - id: D2
    description: Roles, patterns, privacy, descriptions, current relations and control states
    requirement: A11Y-04
    verification:
      - kind: integration
        ref: cargo test --locked -p uno-accessibility --test roles
        status: pass
    human_judgment: false
  - id: D3
    description: Reject malformed updates, bound traversal and retain the last valid action map
    requirement: A11Y-04
    verification:
      - kind: integration
        ref: cargo test --locked -p uno-accessibility --test check
        status: pass
    human_judgment: false
tested_commit: aaf56c19cde06e3f870ada780b45ca76de4ebfa5
completed_tasks: 3
duration: 48min
completed: 2027-01-02
status: human_needed
---

# Plan 19-03 — Checked AccessKit updates from automation peers

The new crate builds a window tree on demand. A real Windows adapter accepted the initial tree and a changed tree using a null HWND, without a reader, window, LRESULT conversion or raised events. A Click for a live button raised its routed event once. **Workspace verification remains red** on the disconnected desktop.

## Task commits and test evidence

| Task | Tests | Implementation | Initial failure |
|---|---|---|---|
| Page tree and Invoke | `1b486871` | `889fa6a1` | `error[E0432]: unresolved import uno_accessibility` before the crate had a library |
| Roles and popups | `356c62df` | `369b1bc7` | Six role tests failed, including `left: Unknown`, `right: PasswordInput`. The popup test also lacked `behind_dialog`. |
| Invalid trees | `831ca633` | `a5541896`, additional coverage in `aaf56c19` | A nonfinite scale returned a successful update. The test expected `Err(TreeFault { rule: Rule::Numbers, .. })`. |

The deliberate duplicate in the Windows negative control produced `TreeUpdate includes duplicate child #2` at accesskit_consumer 0.39.3 tree.rs line 236. This is the only intentional bypass of the checker. Disabling both Once checks for one run made the checker test fail with `left: TreeFault { rule: Whole, node: 1, count: 4 }` and `right: TreeFault { rule: Once, node: 2, count: 4 }`. Restoring the file produced an empty diff. The checker rejects grafts, bad roots, missing focus, repeated IDs, disconnected cycles, missing relations and nonfinite numbers. Fault Display and Debug contain only the rule and numbers. Invalid scales and overflow in client pixel conversion preserve the previous action targets.

A chain of 100,000 nodes passed the checker. An endless stream of new ownerless peers stopped at 100,001 and the same tree then built an empty window successfully. Repeated owners and a self-reference from a custom peer were skipped. The tests also exercise weak owner identity after collapse, replacement and peer recreation, wrong window and tree, disabled and detached targets, nearest exposed focus, two popups in order and dialog restrictions. Invoke is the only dispatch implemented in this plan.

## Mapping decisions

- Control type numbers covered in the role suite are 0, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 22, 25, 26, 27, 32, 33, 40 and 41. Tests use real controls with Fluent resources. The internal SplitView light-dismiss peer is exposed through a test panel using its public constructor and the real template part. Its name is “Light dismiss”. PopupRoot uses “Close”.
- Uno Given_AccessibleListView.cs T067, T068 and semantic ListBox, Given_AccessibleHeading.cs levels 1 through 9, Given_AccessibleGeometry.cs visibility and the PasswordBox reveal test informed the headless cases. The popup classification follows WinUI PopupAutomationPeer_Partial.cpp lines 22–50. A Fluent flyout has a ScrollViewer between its pane and button. An ungrouped list peer returns level -1, so its level is omitted. Explicit level 2 becomes 1. The size comes from the first child reporting a positive size.
- SelectionMode None removes SelectionItem. The current peer supplies no Invoke in that mode, so the builder does not invent ItemClick. ComboBox supplies Value only when editable. For ordinary string items the selected string is read-only. RangeBase reports disabled sliders as read-only, so their actions are retained for Windows to refuse. A read-only TextBox and progress indicators keep their read-only state.
- A revealed password remained visible in `PasswordBox::display_text` while the Debug output of the update lacked the marker. The only value came from the masked peer. Description order is FullDescription, HelpText, then DescribedBy peer names. The deviation record lists adapter gaps and the language fallback outside Windows.

## Dependency and size checks

Cargo added exactly six lock entries. The workspace crate is uno-accessibility 0.0.0. The exact direct pins are accesskit 0.25.2 and the Windows-only dev dependency accesskit_windows 0.35.3. The three new transitive entries are accesskit_consumer 0.39.3, static_assertions 1.1.0 and uuid 1.30.1. Existing windows, windows-core and hashbrown entries were reused. The manifest guard passed. Cargo warned about an unused workspace dependency alias before the first dependent crate exists. To keep builds warning-free, the workspace lists the crate path explicitly as a member. The first consumer can use a direct path or introduce the shared alias then.

Windows x64 `cargo xtask size` measured **7,054,848 bytes before and after**, a delta of **0 bytes**. The unchanged maximum of 7,119,974 leaves 65,126 bytes. The locked normal dependency graph of hello contains neither uno-accessibility nor AccessKit.

## Verification

| Check | Outcome |
|---|---|
| Locked focused suite | 28 passed across 8 tree, 11 roles and 9 checker tests. No failures, ignored or filtered tests. |
| Locked workspace build and strict workspace Clippy on all targets | Passed without warnings |
| WebAssembly Adapter, 1,800-second timeout | Passed draw, glyphs, PNG, JPEG and invalid input. Final Node line `ADAPTER_OK 5`. Module size 12,438,297 bytes. |
| Stub gate, core purity, Skia, deviation fields, protected paths and diff checks | Passed |
| Plan gate against local main at `d7ab2bc8` with 19-01, 19-02, 19-10 and 19-03 | Zero findings at `aaf56c19` |
| Locked workspace tests with no fail-fast | Exit 101. Standard harnesses reported 6,985 passed, 0 failed, 1 ignored doctest in control_template.rs line 13 and 1 filtered pointer injection test, `synthetic_touch_and_pen_streams_arrive_as_input_events`. The separate surface_loss_win32 harness reported 4 passed and 11 failed. No other target failed. |
| Port-status with the complete workspace log and closed phases 1 through 9 | Passed |

The 11 failures matched the disconnected Windows baseline. Each reported zero of 100 window points readable. The failed scenarios were `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`, `ten_starts`, `first_frame_fails`, `delayed_animation`, `idle` and `idle_minimised`. The four passes were `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`.

## Local evidence and checkpoints

The original target remains a junction. The first workspace test compilation was stopped before executing tests when free space fell below 4 GB. Port-status on that incomplete log failed. The full test command was restarted using the dedicated D-drive target. Size and xtask checks ran with the original target. No caches were removed. About 1 GB remained on C at the end, so use the dedicated D target for further large builds.

Evidence in the ignored target directory uses the prefix `19-03-`. Baseline and implementation IDs are in `base.log` and `tested.log`. Focused logs include `red1`, `green1`, `red2`, `red2-popup`, `red2-extra`, `red2-range`, `green2-final`, `red3`, `red3-once`, `green3` and `expanded`. Workspace and gate logs include `build`, `clippy`, `test-c-stopped`, `port-c-incomplete`, `test`, `tally`, `port`, `stub`, `purity`, `skia`, `wasm`, `adapter`, `size-before`, `size-after`, `gate`, `gate-final`, `manifest`, `hello-tree`, `scope`, `protected`, `lock`, `metrics` and `status`.

All seven task commits and all 13 planned code, test and deviation files are present. No changes to uno-element, Phase 28 guards, policies, budgets, sidecars or goldens. No real pointer input, browser reference work, physical reader or device checks, CI or publishing ran. The connected Windows desktop rerun remains open. Catalog traversal, notices and package approval documentation belong to 19-11. Text runs and text-position validation belong to 19-06. A11Y-04 stays open for phase verification.
