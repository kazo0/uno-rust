---
phase: 14
slug: "text-keys-and-theme-animations"
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-30"
---

# Phase 14 — Validation Strategy

> From `14-RESEARCH.md`, "Validation Architecture", with one row for each task of the nine plans.

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test`, Rust 1.100.1; browser scenarios with `node tools/wasm/test.mjs` |
| **Config file** | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| **Quick run command** | `cargo test -p uno-anim -p uno-element` |
| **Full suite command** | `cargo test --workspace --no-fail-fast` |

## Sampling Rate

- **After every task commit:** the quick command of the task, and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **After every plan:** the full suite, `port-status` with the test log, `cargo xtask stub-gate`, `core-purity`, `skia-gate`, and the pictures
- **Before `/gsd:verify-work`:** `cargo xtask image-diff --all`, `cargo xtask size`, the wasm build, CI green on all systems

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 14-01-01 | 01 | 1 | TREE-15 | T-14-01, T-14-02, T-14-03 | A PasswordBox sends no enabled state; no borrow is open in a handler | unit, integration | `cargo test -p uno-text --test layout_rules`; `cargo test -p uno-element --test text_input --test text_block --test text_events` | yes, cases new | pending |
| 14-01-02 | 01 | 1 | TREE-15 | T-14-01 | The caret of a PasswordBox comes from the dots, not from the text | integration | `cargo test -p uno-element --test text_input --test text_scale --test context_requested_input`; `cargo test -p uno-theme-fluent --test text_input_fluent --test text_context_menu`; grep for the fixed height (plan) | yes, cases new | pending |
| 14-01-03 | 01 | 1 | TREE-15 | T-14-04, T-14-SC | The input context is associated only when "enabled" changes; no package is added | unit, browser, workspace | `cargo test -p uno-host-win32 --lib ime`; `cargo test -p uno-host-wasm --test editing --test input`; scenario `input-fonts`; pictures; clippy, all tests, `port-status`, the three gates | yes, cases new | pending |
| 14-02-01 | 02 | 1 | XAML-03 | T-14-07 | Content for another platform is left out | unit | `cargo test -p uno-xaml --test conditional --test parse --test loader`; count of tracker entries (plan) | yes, cases new | pending |
| 14-02-02 | 02 | 1 | XAML-03 | T-14-05, T-14-07 | Folder names come from the enum; all variants are compared | integration | `cargo test -p uno-xamlc --test build_modes --test ir_equivalence --test diagnostics --test emit_pages --test events`; `cargo xtask xaml-gen` and `xaml-check` without a diff | yes, cases new | pending |
| 14-02-03 | 02 | 1 | XAML-03 | T-14-06, T-14-SC | The public package has no diagnostic export | browser, workspace | scenario `catalog --case live`; `tools/wasm/build.ps1 -Mode Adapter`; clippy, all tests, `port-status`, the three gates | yes, checks new | pending |
| 14-03-01 | 03 | 1 | ANIM-03 | T-14-08, T-14-09, T-14-10 | Values are clamped; the hidden name is unknown to XAML; the number is looked up for each layer | integration | `cargo xtask size`; `cargo test -p uno-element --test theme_animations --test transforms --test visual_sync` | yes, cases new | pending |
| 14-03-02 | 03 | 1 | ANIM-03 | T-14-08 | The app's own transform and opacity stay | integration, check | `cargo test -p uno-element --test theme_animations --test layout_transitions --test item_transitions --test state_change --test virtualizing_panels --test items_repeater`; grep for the public transform (plan) | yes, cases new | pending |
| 14-03-03 | 03 | 1 | ANIM-03 | T-14-11, T-14-SC | Drawing and hit test use the same clip | integration, workspace | `cargo test -p uno-element --test theme_animations --test hit_test --test panels_border --test transforms --test layout`; pictures, size; clippy, all tests, `port-status`, the three gates | yes, cases new | pending |
| 14-04-01 | 04 | 2 | CTRL-02 | T-14-12, T-14-13 | A long paste is cut first, never inside a character | unit, integration | `cargo test -p uno-element --test text_input --test text_events --test lost_edits`; `cargo test -p uno-element --lib text_editing` | yes, cases new | pending |
| 14-04-02 | 04 | 2 | CTRL-02 | T-14-SC | No package is added | integration, workspace | `cargo test -p uno-element --test text_input`; pictures; clippy, all tests, `port-status`, the three gates | yes, cases new | pending |
| 14-05-01 | 05 | 2 | ANIM-03 | T-14-14, T-14-16 | A generator that fails stops the storyboard cleanly; generated objects are freed | unit | `cargo test -p uno-anim`; clippy for uno-anim; `cargo xtask size`, `core-purity` | no, Task 1 makes it | pending |
| 14-05-02 | 05 | 2 | ANIM-03 | T-14-14 | An unknown name costs one timeline, not the state | integration | `cargo test -p uno-element --test visual_state_manager --test theme_animations --test layout_transitions`; `cargo test -p uno-element --lib` | yes, cases new | pending |
| 14-05-03 | 05 | 2 | ANIM-03 | T-14-14, T-14-15, T-14-SC | An offset that is not finite counts as 0; a tooltip always closes | integration, workspace | `cargo test -p uno-element --test templates --test tool_tip --test navigation_tooltips --test visual_state_manager`; `cargo test -p uno-xaml --test templates --test deferred`; `cargo test -p uno-theme-fluent` with both backends; pictures, size; clippy, all tests, `port-status`, the three gates | yes, cases new | pending |
| 14-06-01 | 06 | 3 | ANIM-03 | T-14-17, T-14-18, T-14-19 | Loader and compiler change in one commit; a popup never waits for ever | integration, check | `cargo test -p uno-element --test theme_animations --test tool_tip --test navigation_tooltips --test visual_state_manager`; `cargo test -p uno-xaml --test loader --test templates`; `cargo test -p uno-xamlc`; `cargo xtask xaml-check` with the grep of the plan; `cargo xtask size` | yes, cases new | pending |
| 14-06-02 | 06 | 3 | ANIM-03 | T-14-18 | A break of the tooltip turns the contract red | contract | `cargo xtask template-contract --check`; `cargo test -p uno-theme-fluent --test template_contract` with both backends; grep for the empty list (plan) | yes, cases new | pending |
| 14-06-03 | 06 | 3 | ANIM-03 | T-14-17, T-14-SC | No picture and no budget changes | workspace, browser | `cargo test -p uno-theme-fluent` with both backends; `cargo test -p catalog`; pictures, size; wasm adapter build, scenario `surface`; clippy, all tests, `port-status`, the gates | yes | pending |
| 14-07-01 | 07 | 3 | TREE-06 | T-14-20, T-14-22 | No accelerator of a disabled or hidden element runs; a handler may change the tree | integration, check | `cargo test -p uno-element --test text_input --test keyboard_accelerators --test text_events`; `cargo test -p uno-theme-fluent --test keyboard_accelerator_pages --test text_context_menu --test text_input_fluent`; grep for the old rule (plan) | yes, cases new | pending |
| 14-07-02 | 07 | 3 | TREE-06 | T-14-21 | Letters for a PasswordBox do not reach accelerators | integration | `cargo test -p uno-element --test text_input --test keyboard_accelerators`; `cargo test -p uno-theme-fluent --test text_input_fluent` | yes, cases new | pending |
| 14-07-03 | 07 | 3 | TREE-06 | T-14-20, T-14-22, T-14-SC | An access key does nothing on a disabled Button | integration, browser, workspace | `cargo test -p uno-element --test access_keys --test keyboard_accelerators`; pictures; wasm adapter build, scenario `input-fonts`; clippy, all tests, `port-status`, the gates, size | yes, cases new | pending |
| 14-08-01 | 08 | 4 | ANIM-03 | T-14-23, T-14-24 | All values stay finite; a hidden part of a list takes no click | integration | `cargo test -p uno-theme-fluent --test theme_animations_fluent` with both backends; `cargo test -p uno-theme-fluent --test template_contract --test range_fluent --test tab_view_fluent --test lists_fluent --test scroll_indicators` | no, Task 1 makes it | pending |
| 14-08-02 | 08 | 4 | ANIM-03 | T-14-SC | No package is added | integration, browser, workspace | `cargo test -p uno-element --test visual_state_manager --test templates`; pictures, size; wasm adapter build, scenario `catalog --case live`; clippy, all tests, `port-status`, the gates | yes, cases new | pending |
| 14-09-01 | 09 | 5 | TREE-15, ANIM-03 | T-14-25 | No folder of a user and no address in the list | check | grep on 14-OWNER-CHECKS.md (plan) | no, Task 1 makes it | pending |
| 14-09-02 | 09 | 5 | TREE-15, ANIM-03 | T-14-26 | Only the owner's own answer is recorded | person | none: `checkpoint:human-verify`, gate `blocking-human` | no, Task 1 makes the list | pending |

## Wave 0 Requirements

- [ ] A client double that writes down each caret rectangle that a host gets (14-01, Task 1)
- [ ] A fixture folder with a page for each platform prefix (14-02, Task 2)
- [ ] A helper that reads opacity, place and clip of the visual of an element (14-03, Task 1)
- [ ] A stub generator for timelines that make their own children (14-05, Task 1)
- [ ] crates/uno-theme-fluent/tests/theme_animations_fluent.rs with both backends (14-08, Task 1)

Each one is made by the first task that needs it, before the code of this task.

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Japanese input on Windows, candidate window at the caret (check 3) | TREE-15 | A real input method has another order of events than the synthetic one | 14-09, Task 2, point 1 |
| Japanese input in the browser, with Escape, Backspace, Enter, Ctrl+Z and leaving the box (open since phase 10) | TREE-15 | The same | 14-09, Task 2, point 2 |
| A tooltip fades in and out | ANIM-03 | Needs eyes | 14-09, Task 2, point 3 |

**Approval:** pending
