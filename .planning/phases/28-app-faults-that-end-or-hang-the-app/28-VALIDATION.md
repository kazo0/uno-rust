---
phase: "28"
slug: "app-faults-that-end-or-hang-the-app"
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-30"
---

# Phase 28 — Validation Strategy

> From `28-RESEARCH.md`, "Validation Architecture", with one row for each task of the ten plans.

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test`, Rust 1.100.1 |
| **Config file** | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| **Quick run command** | `cargo test -p uno-props --test handler_nesting` and `cargo test -p uno-element --test app_faults` |
| **Full suite command** | `cargo test --workspace --no-fail-fast` |

## Sampling Rate

- **After every task commit:** the quick command of the task, and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **After every plan:** the full suite, `port-status` with the test log, `cargo xtask stub-gate`, `core-purity`, `skia-gate`
- **After the merge of wave 3:** the full suite once more in debug, because the check for open borrows of 28-04 then sees the code of all four plans; and the check that no honest test meets the guard
- **After the merge of phase 13 or 14:** `cargo test -p uno-element --test listener_doors` (28-03), and what it names is changed or gets a row; the cases for ViewChanging of 28-08; `cargo xtask xaml-check`
- **Before `/gsd:verify-work`:** `cargo xtask image-diff --all`, `cargo xtask size`, the wasm build, CI green on all systems

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 28-01-01 | 01 | 1 | OBJM-10 | T-28-01, T-28-04, T-28-05 | An endless ToolTip pair is stopped on a stack of 1 MiB with one report without app data, and the ToolTip works again | integration, measurement | `cargo test -p uno-element --test app_faults --test tool_tip`; `cargo test -p uno-styling --test application`; `cargo run --release -p uno-props --example handler_cost` | no, Task 1 makes it | pending |
| 28-01-02 | 01 | 1 | OBJM-10 | T-28-01, T-28-02, T-28-03, T-28-06, T-28-SC | Pairs of property callbacks end fast, also from inside a deep measure; bindings keep target and source equal; the report cannot start the fault again; 250 levels are allowed | unit, integration, workspace | `cargo test -p uno-props`; `cargo test -p uno-element --test app_faults`, also with `--release`; all tests, `port-status` with the test log, clippy, the three gates | no, Task 2 makes it | pending |
| 28-02-01 | 02 | 1 | OBJM-10 | T-28-07, T-28-08 | Tiny, huge and not finite dashes end; ordinary dashes are the same | unit, golden | `cargo test -p uno-gfx-skia --test dashes --test draw_ops --test record_replay`; `cargo test -p uno-host-headless --tests -- golden` | no, Task 1 makes it | pending |
| 28-02-02 | 02 | 1 | OBJM-10 | T-28-09 | The numbers of an effect have the size that Skia reports, or there is no filter | unit | `cargo test -p uno-gfx-skia --test effects`; clippy for the crate | yes, cases new | pending |
| 28-02-03 | 02 | 1 | OBJM-10 | T-28-10, T-28-11, T-28-SC | The list of a shared brush is as long as its living users; no element is unregistered too early | unit, workspace | `cargo test -p uno-composition`; all tests, `port-status` with the test log, clippy, the three gates; `cargo xtask image-diff --all`; `cargo xtask size`; the wasm adapter build | no, Task 3 makes it | pending |
| 28-03-01 | 03 | 2 | OBJM-10 | T-28-34 | AppBar and SplitView with their state group, and the theme, work again after a stop | integration | `cargo test -p uno-props --test handler_nesting`; `cargo test -p uno-element --test app_faults --test layout_controls --test visual_state_manager --test theme_flip`; `app_faults` also with `--release` | yes, cases new | pending |
| 28-03-02 | 03 | 2 | OBJM-10 | T-28-34, T-28-35 | Every listener of the port has its own door, every public function stays the door of the app, and a later listener on the wrong door makes a test red | source check, integration | `cargo test -p uno-element --test listener_doors`; `cargo test -p uno-element --no-fail-fast`, `-p uno-binding`, `-p uno-styling`, `-p uno-capi`; clippy | no, listener_doors new | pending |
| 28-03-03 | 03 | 2 | OBJM-10 | T-28-36, T-28-SC | No honest test meets the guard, in debug and in release; the cost is at most 10 percent | measurement, workspace | all tests, `port-status` with the test log; the suite without `runaway_` tests in both builds and a count of the report line, and the `runaway_` tests with the line (plan); `cargo run --release -p uno-props --example handler_cost`; clippy, the three gates; `cargo xtask size`; the wasm adapter build | yes | pending |
| 28-04-01 | 04 | 3 | OBJM-10 | T-28-12, T-28-13 | A repeater keeps changes from its own handlers and applies them after the pass; an endless change neither stops the drawing nor leaves the repeater empty, also after 40 measures | integration, ported | `cargo test -p uno-element --test items_repeater --test items_repeater_scroll --test handler_borrows --test lost_edits --test repeater_layouts`; the ported test by name (plan) | yes, handler_borrows new | pending |
| 28-04-02 | 04 | 3 | OBJM-10 | T-28-12, T-28-15, T-28-16 | No borrow is open while a handler runs; the index is read again after a handler | unit, integration, workspace | `cargo test -p uno-props`, also with `--release`; `cargo test -p uno-element --test handler_borrows --test items_repeater --test items_repeater_scroll --test lined_flow_layout`; all tests with the check; `git grep` for `RefMut<.*ElementManager` (plan) | no, Task 2 makes the check | pending |
| 28-04-03 | 04 | 3 | OBJM-10 | T-28-14, T-28-SC | A payload that is gone has a default in five places; the focus change is not cancelled | integration, workspace | `cargo test -p uno-element --test handler_borrows`; all tests, `port-status` with the test log, clippy, the three gates; `cargo xtask size`; the wasm adapter build | yes, cases new | pending |
| 28-05-01 | 05 | 3 | OBJM-10 | T-28-37, T-28-38, T-28-40, T-28-45 | A layout that never comes to rest, from the three layout events, from ActualWidth or from a panel: one report, a drawn frame, a click that works; listeners of the port miss nothing; the calls do not multiply with the depth | integration | `cargo test -p uno-element --test layout_limits --test layout_manager --test effective_viewport --test items_repeater_scroll`; `cargo test -p uno-element --no-fail-fast`; `cargo test -p uno-host-headless` | no, Task 1 makes it | pending |
| 28-05-02 | 05 | 3 | OBJM-10 | T-28-39 | 1,000 nested elements on a stack of 1 MiB: one report, the rest is drawn; 200 are laid out in full in release, at least 100 in debug | integration | `cargo test -p uno-element --test layout_limits`, also with `--release`; `cargo test -p uno-element --no-fail-fast`, `-p uno-theme-fluent`, `-p catalog` | no, cases new | pending |
| 28-05-03 | 05 | 3 | OBJM-10 | T-28-41, T-28-SC | A size that is not finite counts as 0, and the second frame measures nothing | integration, workspace | `cargo test -p uno-element --test layout`; `cargo test -p uno-props --test diagnostics`; all tests, `port-status` with the test log, clippy, the three gates; `cargo xtask image-diff --all`; `cargo xtask size`; the wasm adapter build | yes, cases new | pending |
| 28-06-01 | 06 | 3 | OBJM-10 | T-28-17, T-28-19, T-28-20 | Numbers are refused where WinUI refuses them, also from an animation, and nowhere else; the other animations run on | unit, integration | `cargo test -p uno-props`, `-p uno-anim`, `-p uno-binding`, `-p uno-styling`; `cargo test -p uno-element -p uno-xaml -p uno-theme-fluent -p catalog --no-fail-fast` | no, Task 1 makes the table | pending |
| 28-06-02 | 06 | 3 | OBJM-10 | T-28-18, T-28-SC | The map of a wrap grid has at most 2^22 cells in one flat list; ordinary grids are the same | integration, workspace | `cargo test -p uno-element --test panels_vswg`, also with `--release`; all tests, `port-status` with the test log, clippy, the three gates; `cargo xtask image-diff --all`; `cargo xtask size`; the wasm adapter build | yes, cases new | pending |
| 28-07-01 | 07 | 3 | OBJM-10 | T-28-21, T-28-24 | Endless Loaded: 250 rounds, then one for each pass, beside each other and nested; input comes in between; no event is lost up to 250 ancestors, and an element that was left out gets its event when it is moved up (needs the owner's answer to D-06) | integration | `cargo test -p uno-element --test handler_loops --test loaded_order`; `cargo test -p uno-element --no-fail-fast` | no, Task 1 makes it | pending |
| 28-07-02 | 07 | 3 | OBJM-10 | T-28-22, T-28-23 | Selection and collections end in a state where properties and picture agree; a removed item is not selected | integration | `cargo test -p uno-element --test handler_loops --test lost_edits`; `cargo test -p uno-element --no-fail-fast` | no, cases new | pending |
| 28-07-03 | 07 | 3 | OBJM-10 | T-28-22, T-28-SC | An x:Bind that feeds itself ends with the last value; its listeners are not left out | integration, workspace | `cargo xtask xaml-check`; `cargo test -p uno-xamlc --test xbind --test xbind_templates --test ported_xbind`; all tests, `port-status` with the test log, clippy, `xaml-strict`, the three gates; `cargo xtask size`; the wasm adapter build | yes, cases new | pending |
| 28-08-01 | 08 | 4 | OBJM-10 | T-28-27 | Each pair of the research is stopped once, and one normal round works afterwards | integration | `cargo test -p uno-element --test app_faults`, also with `--release` | yes | passed in debug and release |
| 28-08-02 | 08 | 4 | OBJM-10 | T-28-26 | Loading and Loaded handlers that nest deeper: drawn and usable over 100 frames on a stack of 1 MiB | integration | `cargo test -p uno-element --test nested_loaded`, also with `--release` | no, Task 2 makes it | pending |
| 28-08-03 | 08 | 4 | OBJM-10 | T-28-25, T-28-28, T-28-29, T-28-SC | Nothing unwinds across the C interface; each call returns its status; the slot gets valid UTF-8 without app data | integration, workspace | `cargo test -p uno-capi`; all tests, `port-status` with the test log; the suite without `runaway_` tests, red if one test is red (plan); clippy, the three gates | no, Task 3 makes it | pending |
| 28-09-01 | 09 | 4 | OBJM-10 | T-28-42, T-28-43 | Handlers of repeaters and lists do not go around the guard; the lists show their items after a stop | integration | `cargo test -p uno-element --test direct_handlers`; `cargo test -p uno-element --no-fail-fast`; a search for `handler_nesting::enter` in 5 files (plan) | no, Task 1 makes it | pending |
| 28-09-02 | 09 | 4 | OBJM-10 | T-28-42, T-28-43 | The same for commands, focus, dialogs, the theme, pictures and services | integration | `cargo test -p uno-element --test direct_handlers`; `cargo test -p uno-props -p uno-binding -p uno-imaging -p uno-appmodel -p uno-element --no-fail-fast`; the search in 11 files (plan) | no, cases new | pending |
| 28-09-03 | 09 | 4 | OBJM-10 | T-28-16, T-28-44, T-28-SC | An open borrow is a panic in every debug test, over the merged code | unit, workspace | a search for the `should_panic` test (plan); `cargo test -p uno-props`, also with `--release`; all tests, `port-status` with the test log, clippy, the three gates; `cargo xtask size`; the wasm adapter build | yes, made in 28-04 | pending |
| 28-10-01 | 10 | 5 | OBJM-10 | T-28-30, T-28-31 | The guard stops in Chrome with half of the engine's stack used up; the public package has no diagnostic export | browser | `pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Diagnostic -TimeoutSec 3600`; `node tools/wasm/test.mjs measure --case nesting --timeout-ms 300000`; `node tools/wasm/test.mjs link --timeout-ms 600000`; the wasm adapter build | yes | passed |
| 28-10-02 | 10 | 5 | OBJM-10 | T-28-33, T-28-SC | Hosts retry broken constraints and recover from layout loops. The example survives each fault; no honest test meets the guard over the code of the whole phase; no name of a person or a PC in the notes | integration, workspace | the example with `--press 1` to `--press 10` (plan); the suite without `runaway_` tests in both builds (plan); clippy, all tests, `port-status` with the test log; `cargo xtask image-diff --all`, `size`, `xaml-check`, the three gates; the scenarios `surface`, `input-fonts`, `pump` | yes | automated example passed, 11 Windows screen reads await CI |
| 28-10-03 | 10 | 5 | OBJM-10 | T-28-32 | Only the owner's own answer is recorded | person | none: `checkpoint:human-verify`, gate `blocking-human` | yes | pending owner |

## Wave 0 Requirements

- [ ] `crates/uno-props/examples/handler_cost.rs`, committed and run before the guard exists (28-01)
- [ ] `crates/uno-props/tests/handler_nesting.rs` and `crates/uno-element/tests/app_faults.rs`, on a thread with a stack of 1 MiB (28-01)
- [ ] `stops()` and `deepest()`, which tests and the measurement read (28-01)
- [ ] `crates/uno-gfx-skia/tests/dashes.rs`, with a time limit for the red run (28-02)
- [ ] `crates/uno-element/tests/listener_doors.rs`, red before the listeners change their door (28-03)
- [ ] `crates/uno-element/tests/layout_limits.rs`, with a limit of calls for the cases that hang today (28-05)
- [x] The owner's answer to D-06 in 28-CONTEXT.md, with the words "250 ancestors", before wave 3 (28-07, Task 1)
- [ ] The count of open accessors in debug builds (28-04)
- [ ] Every test that forces a stop begins with `runaway_`; no test has it today

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| The app can be used after each fault | OBJM-10 | Needs a person at the program (D-08, D-93) | 28-10, Task 3, with 28-OWNER-CHECKS.md |

**Approval:** pending
