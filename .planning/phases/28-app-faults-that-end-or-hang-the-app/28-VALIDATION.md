---
phase: "28"
slug: "app-faults-that-end-or-hang-the-app"
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-30"
---

# Phase 28 — Validation Strategy

> From `28-RESEARCH.md`, "Validation Architecture", with one row for each task of the seven plans.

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
- **After the merge of wave 2:** the full suite once more in debug, because the check for open borrows of 28-03 then sees the code of all three plans; and the check that no honest test meets the guard
- **Before `/gsd:verify-work`:** `cargo xtask image-diff --all`, `cargo xtask size`, the wasm build, CI green on all systems

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 28-01-01 | 01 | 1 | OBJM-10 | T-28-01, T-28-04, T-28-05 | An endless ToolTip pair is stopped on a stack of 1 MiB with one report without app data, and the ToolTip works again | integration, measurement | `cargo test -p uno-element --test app_faults --test tool_tip`; `cargo test -p uno-styling --test application`; `cargo run --release -p uno-props --example handler_cost` | no, Task 1 makes it | pending |
| 28-01-02 | 01 | 1 | OBJM-10 | T-28-01, T-28-02, T-28-03 | Pairs of property callbacks end fast; bindings keep target and source equal; the report cannot start the fault again; 250 levels are allowed | unit, integration | `cargo test -p uno-props`; `cargo test -p uno-element --test app_faults`, also with `--release`; `cargo test -p uno-binding`, `-p uno-styling`, `-p uno-anim` | no, Task 2 makes it | pending |
| 28-01-03 | 01 | 1 | OBJM-10 | T-28-06, T-28-SC | No honest test meets the guard, in debug and in release; no package is added | measurement, workspace | the suite without `runaway_` tests and a count of the report line (plan); all tests, `port-status` with the test log, clippy, the three gates; `cargo xtask size`; the wasm adapter build | yes | pending |
| 28-02-01 | 02 | 1 | OBJM-10 | T-28-07, T-28-08 | Tiny, huge and not finite dashes end; ordinary dashes are the same | unit, golden | `cargo test -p uno-gfx-skia --test dashes --test draw_ops --test record_replay`; `cargo test -p uno-host-headless --tests -- golden` | no, Task 1 makes it | pending |
| 28-02-02 | 02 | 1 | OBJM-10 | T-28-09 | The numbers of an effect have the size that Skia reports, or there is no filter | unit | `cargo test -p uno-gfx-skia --test effects`; clippy for the crate | yes, cases new | pending |
| 28-02-03 | 02 | 1 | OBJM-10 | T-28-10, T-28-11, T-28-SC | The list of a shared brush is as long as its living users; no element is unregistered too early | unit, workspace | `cargo test -p uno-composition`; all tests, `port-status` with the test log, clippy, the three gates; `cargo xtask image-diff --all`; `cargo xtask size`; the wasm adapter build | no, Task 3 makes it | pending |
| 28-03-01 | 03 | 2 | OBJM-10 | T-28-12, T-28-13 | A repeater keeps changes from its own handlers and applies them after the pass; an endless change does not stop the drawing | integration, ported | `cargo test -p uno-element --test items_repeater --test items_repeater_scroll --test handler_borrows --test lost_edits` | yes, handler_borrows new | pending |
| 28-03-02 | 03 | 2 | OBJM-10 | T-28-12, T-28-15, T-28-16 | No borrow is open while a handler runs; the index is read again after a handler | unit, integration, workspace | `cargo test -p uno-props`; `cargo test -p uno-element --test handler_borrows --test items_repeater --test items_repeater_scroll --test lined_flow_layout`; all tests with the check; `git grep` for `RefMut<.*ElementManager` (plan) | no, Task 2 makes the check | pending |
| 28-03-03 | 03 | 2 | OBJM-10 | T-28-14, T-28-SC | A payload that is gone has a default in five places; the focus change is not cancelled | integration, workspace | `cargo test -p uno-element --test handler_borrows`; all tests, `port-status` with the test log, clippy, the three gates; `cargo xtask size`; the wasm adapter build | yes, cases new | pending |
| 28-04-01 | 04 | 2 | OBJM-10 | T-28-17, T-28-20 | Numbers are refused where WinUI refuses them, also from an animation, and nowhere else | unit, integration | `cargo test -p uno-props`, `-p uno-anim`, `-p uno-binding`, `-p uno-styling`; `cargo test -p uno-element -p uno-xaml -p uno-theme-fluent -p catalog --no-fail-fast` | no, Task 1 makes the table | pending |
| 28-04-02 | 04 | 2 | OBJM-10 | T-28-19 | A size that is not finite counts as 0, and the second frame measures nothing | integration | `cargo test -p uno-element --test layout`; `cargo test -p uno-props --test diagnostics` | yes, cases new | pending |
| 28-04-03 | 04 | 2 | OBJM-10 | T-28-18, T-28-SC | The map of a wrap grid has at most 2^22 cells; ordinary grids are the same | integration, workspace | `cargo test -p uno-element --test panels_vswg --test layout`; all tests, `port-status` with the test log, clippy, the three gates; `cargo xtask image-diff --all`; `cargo xtask size`; the wasm adapter build | yes, cases new | pending |
| 28-05-01 | 05 | 2 | OBJM-10 | T-28-21, T-28-24 | Endless Loaded: 250 rounds, then one for each pass; input comes in between; no event is lost | integration | `cargo test -p uno-element --test handler_loops --test loaded_order`; `cargo test -p uno-element --no-fail-fast` | no, Task 1 makes it | pending |
| 28-05-02 | 05 | 2 | OBJM-10 | T-28-22, T-28-23 | Selection and collections end in a state where properties and picture agree | integration | `cargo test -p uno-element --test handler_loops --test lost_edits`; `cargo test -p uno-element --no-fail-fast` | no, cases new | pending |
| 28-05-03 | 05 | 2 | OBJM-10 | T-28-22, T-28-SC | An x:Bind that feeds itself ends with the last value | integration, workspace | `cargo xtask xaml-check`; `cargo test -p uno-xamlc --test xbind --test xbind_templates --test ported_xbind`; all tests, `port-status` with the test log, clippy, `xaml-strict`, the three gates; `cargo xtask size`; the wasm adapter build | yes, cases new | pending |
| 28-06-01 | 06 | 3 | OBJM-10 | T-28-27 | Each pair of the research is stopped once, and one normal round works afterwards | integration | `cargo test -p uno-element --test app_faults`, also with `--release` | yes, cases new | pending |
| 28-06-02 | 06 | 3 | OBJM-10 | T-28-16, T-28-26, T-28-29 | Handlers that are called directly do not go around the guard; no borrow is open while a handler runs, over the merged code | integration | `cargo test -p uno-element --test direct_handlers`; `cargo test -p uno-props -p uno-binding -p uno-imaging -p uno-appmodel -p uno-element --no-fail-fast`; a search for the panic of the borrow check (plan); a search for `handler_nesting::enter` in 15 files (plan) | no, Task 2 makes it | pending |
| 28-06-03 | 06 | 3 | OBJM-10 | T-28-25, T-28-28, T-28-SC | Nothing unwinds across the C interface; each call returns its status; the slot gets valid UTF-8 without app data | integration, workspace | `cargo test -p uno-capi`; all tests, `port-status` with the test log; the suite without `runaway_` tests; clippy, the three gates | no, Task 3 makes it | pending |
| 28-07-01 | 07 | 4 | OBJM-10 | T-28-30, T-28-31 | The guard stops in Chrome with half of the engine's stack used up; the public package has no diagnostic export | browser | `node tools/wasm/test.mjs measure --case nesting --timeout-ms 300000`; `node tools/wasm/test.mjs link --timeout-ms 600000`; the wasm adapter build | no, Task 1 makes the case | pending |
| 28-07-02 | 07 | 4 | OBJM-10 | T-28-33, T-28-SC | The example survives each fault; no name of a person or a PC in the notes | integration, workspace | the example with `--press 1` to `--press 9` (plan); clippy, all tests, `port-status` with the test log; `cargo xtask image-diff --all`, `size`, `xaml-check`, the three gates; the scenarios `surface`, `input-fonts`, `pump` | no, Task 2 makes it | pending |
| 28-07-03 | 07 | 4 | OBJM-10 | T-28-32 | Only the owner's own answer is recorded | person | none: `checkpoint:human-verify`, gate `blocking-human` | no, Task 2 makes the list | pending |

## Wave 0 Requirements

- [ ] `crates/uno-props/examples/handler_cost.rs`, committed and run before the guard exists (28-01)
- [ ] `crates/uno-props/tests/handler_nesting.rs` and `crates/uno-element/tests/app_faults.rs`, on a thread with a stack of 1 MiB (28-01)
- [ ] `stops()` and `deepest()`, which tests and the measurement read (28-01)
- [ ] `crates/uno-gfx-skia/tests/dashes.rs`, with a time limit for the red run (28-02)
- [ ] The count of open accessors in debug builds (28-03)
- [ ] Every test that forces a stop begins with `runaway_`; no test has it today

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| The app can be used after each fault | OBJM-10 | Needs a person at the program (D-08, D-93) | 28-07, Task 3, with 28-OWNER-CHECKS.md |

**Approval:** pending
