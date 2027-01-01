---
phase: 14
slug: "text-keys-and-theme-animations"
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-30"
---

# Phase 14 — Validation Strategy

> From `14-RESEARCH.md`, "Validation Architecture", with one row for each task of the ten plans.

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test`, Rust 1.100.1; browser scenarios with `node tools/wasm/test.mjs` |
| **Config file** | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| **Quick run command** | `cargo test -p uno-anim -p uno-element` |
| **Full suite command** | `cargo test --workspace --no-fail-fast` |

## Sampling Rate

- **After every task commit:** the quick command of the task, and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **After every plan:** the full suite, `port-status` with the test log, `cargo xtask stub-gate`, `core-purity`, `skia-gate`, and then the pictures, in this order: 18 of the 84 pictures of `image-diff --all` are drawn by the tests of the workspace
- **After 14-01 and 14-08:** the browser pictures with `catalog --case pairs`. Never `--case references`; it rewrites tests/golden-browser
- **Size:** each plan has its own limit, 90 KB for the phase (a share to be agreed with phases 13 and 28) of the 169,062 bytes that phases 13, 14 and 28 share
- **Before `/gsd:verify-work`:** `cargo xtask image-diff --all`, `cargo xtask size`, the wasm build, CI green on all systems

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 14-01-01 | 01 | 1 | TREE-15 | T-14-01, T-14-02, T-14-03 | A PasswordBox sends no enabled state; no borrow is open in a handler | unit, integration | `cargo test -p uno-text --test layout_rules`; `cargo test -p uno-element --test text_input --test text_block --test text_events` | yes, cases new | green |
| 14-01-02 | 01 | 1 | TREE-15 | T-14-01 | The caret of a PasswordBox comes from the dots, not from the text | integration | `cargo test -p uno-element --test text_input --test text_scale --test context_requested_input`; `cargo test -p uno-theme-fluent --test text_input_fluent --test text_context_menu`; grep for the fixed height (plan) | yes, cases new | green |
| 14-01-03 | 01 | 1 | TREE-15 | T-14-04, T-14-27, T-14-SC | The input context is associated only when "enabled" changes; the record of a window goes with it; no package is added | unit, browser, workspace | `cargo test -p uno-host-win32 --lib ime`; `cargo test -p uno-host-wasm --test editing --test input`; clippy, all tests, `port-status`, the three gates; pictures, size; `cargo test -p catalog --test browser_metrics` with scenario `input-fonts`; scenario `catalog --case pairs` | yes, cases new | green |
| 14-02-01 | 02 | 1 | XAML-03 | T-14-07 | Content for another platform is left out | unit | `cargo test -p uno-xaml --test conditional --test parse --test loader`; count of tracker entries (plan) | yes, cases new | green |
| 14-02-02 | 02 | 1 | XAML-03 | T-14-05, T-14-07 | Folder names come from the enum; all variants are compared | integration | `cargo test -p uno-xamlc --test build_modes --test ir_equivalence --test diagnostics --test emit_pages --test events`; `cargo xtask xaml-gen` and `xaml-check` without a diff | yes, cases new | green |
| 14-02-03 | 02 | 1 | XAML-03 | T-14-06, T-14-SC | The public package has no diagnostic export | browser, workspace | scenario `catalog --case live`; `tools/wasm/build.ps1 -Mode Adapter`; clippy, all tests, `port-status`, the three gates, size | yes, checks new | green |
| 14-03-01 | 03 | 1 | ANIM-03 | T-14-08, T-14-09, T-14-10 | Values are clamped; the hidden name is unknown to XAML; the number is looked up for each layer | integration | `cargo xtask size`; `cargo test -p uno-element --test theme_animations --test transforms --test visual_sync` | yes, cases new | green |
| 14-03-02 | 03 | 1 | ANIM-03 | T-14-08 | The app's own transform and opacity stay | integration, check | `cargo test -p uno-element --test theme_animations --test layout_transitions --test item_transitions --test state_change --test virtualizing_panels --test items_repeater`; grep for the public transform (plan) | yes, cases new | green |
| 14-03-03 | 03 | 1 | ANIM-03 | T-14-11, T-14-SC | Drawing and hit test use the same clip | integration, workspace | `cargo test -p uno-element --test theme_animations --test hit_test --test panels_border --test transforms --test layout`; clippy, all tests, `port-status`, the three gates; pictures, size | yes, cases new | green |
| 14-04-01 | 04 | 2 | CTRL-02 | T-14-12, T-14-13 | A long paste is cut first, never inside a character | unit, integration | `cargo test -p uno-element --test text_input --test text_events --test lost_edits`; `cargo test -p uno-element --lib text_editing` | yes, cases new | green |
| 14-04-02 | 04 | 2 | CTRL-02 | T-14-SC | No package is added | integration, workspace | `cargo test -p uno-element --test text_input`; `cargo test -p catalog --test goldens_catalog`; clippy, all tests, `port-status`, the three gates, size | yes, cases new | green |
| 14-05-01 | 05 | 2 | ANIM-03 | T-14-14, T-14-16 | A generator that fails stops the storyboard cleanly; generated objects are freed | unit | `cargo test -p uno-anim`; clippy for uno-anim; `cargo xtask size`, `core-purity` | no, Task 1 makes it | green |
| 14-05-02 | 05 | 2 | ANIM-03 | T-14-14, T-14-SC | An unknown name costs one timeline, not the state | integration, workspace | `cargo test -p uno-element --test visual_state_manager --test theme_animations --test layout_transitions`; `cargo test -p uno-element --lib`; clippy, all tests, `port-status`, the three gates; pictures, size | yes, cases new | green |
| 14-10-01 | 10 | 3 | ANIM-03 | T-14-15 | An offset that is not finite counts as 0 | integration | `cargo test -p uno-element --test templates --test visual_state_manager --test theme_animations`; `cargo test -p uno-xaml --test templates --test deferred` | yes, cases new | green |
| 14-10-02 | 10 | 3 | ANIM-03 | T-14-28, T-14-SC | A tooltip closes in every case and not before its animation ends | integration, workspace | `cargo test -p uno-element --test tool_tip --test navigation_tooltips --test visual_state_manager`; `cargo test -p uno-theme-fluent` with both backends; clippy, all tests, `port-status`, the three gates; pictures, size | yes, cases new | green |
| 14-06-01 | 06 | 4 | ANIM-03 | T-14-17, T-14-18, T-14-19 | Loader and compiler change in one commit; a popup never waits for ever | integration, check | `cargo test -p uno-element --test theme_animations --test tool_tip --test navigation_tooltips --test visual_state_manager`; `cargo test -p uno-xaml --test loader --test templates`; `cargo test -p uno-xamlc`; `cargo xtask xaml-check` with the grep of the plan; `cargo xtask size` | yes, cases new | green |
| 14-06-02 | 06 | 4 | ANIM-03 | T-14-18 | A break of the tooltip turns the contract red | contract | `cargo xtask template-contract --check`; `cargo test -p uno-theme-fluent --test template_contract` with both backends; grep for the empty list (plan) | yes, cases new | green |
| 14-06-03 | 06 | 4 | ANIM-03 | T-14-17, T-14-SC | No picture and no budget changes | workspace, browser | `cargo test -p uno-theme-fluent` with both backends; `cargo test -p catalog`; wasm adapter build, scenario `surface`; clippy, all tests, `port-status`, the gates; pictures, size | yes | green |
| 14-07-01 | 07 | 3 | TREE-06 | T-14-20, T-14-22 | No accelerator of a disabled or hidden element runs; a handler may change the tree | integration, check | `cargo test -p uno-element --test text_input --test keyboard_accelerators --test text_events`; `cargo test -p uno-theme-fluent --test keyboard_accelerator_pages --test text_context_menu --test text_input_fluent`; grep for the old rule (plan) | yes, cases new | green |
| 14-07-02 | 07 | 3 | TREE-06 | T-14-21 | Letters for a PasswordBox do not reach accelerators | integration | `cargo test -p uno-element --test text_input --test keyboard_accelerators`; `cargo test -p uno-theme-fluent --test text_input_fluent` | yes, cases new | green |
| 14-07-03 | 07 | 3 | TREE-06 | T-14-20, T-14-22, T-14-SC | An access key does nothing on a disabled Button | integration, browser, workspace | `cargo test -p uno-element --test access_keys --test keyboard_accelerators`; `cargo test -p catalog --test goldens_catalog`; clippy, all tests, `port-status`, the gates, size; wasm adapter build, `cargo test -p catalog --test browser_metrics` with scenario `input-fonts` | yes, cases new | green |
| 14-08-01 | 08 | 5 | ANIM-03 | T-14-23 | All values stay finite | integration | `cargo test -p uno-theme-fluent --test theme_animations_fluent` with both backends; `cargo test -p uno-theme-fluent --test template_contract --test range_fluent --test tab_view_fluent --test lists_fluent --test scroll_indicators` | no, Task 1 makes it | green |
| 14-08-02 | 08 | 5 | ANIM-03 | T-14-23, T-14-24, T-14-29 | A list that is closed before it was placed never opens; a hidden part takes no click | integration | `cargo test -p uno-element --test dropdowns --test combo_box_editable --test lost_edits`; `cargo test -p uno-theme-fluent` for the animations (both backends), lists, popups and tabs | yes, cases new | green |
| 14-08-03 | 08 | 5 | ANIM-03 | T-14-SC | No package is added | integration, browser, workspace | `cargo test -p uno-element --test visual_state_manager --test templates`; clippy, all tests, `port-status`, the gates; pictures, size; wasm adapter build, scenarios `catalog --case live` and `--case pairs` | yes, cases new | green |
| 14-09-01 | 09 | 6 | TREE-15, ANIM-03 | T-14-25 | No folder of a user and no address in the list | check | grep on 14-OWNER-CHECKS.md (plan) | no, Task 1 makes it | pending |
| 14-09-02 | 09 | 6 | TREE-15, ANIM-03 | T-14-26 | Only the owner's own answer is recorded | person | none: `checkpoint:human-verify`, gate `blocking-human` | no, Task 1 makes the list | pending |

## Open Answers of the Owner

| Question | Written for | The one place that changes | Needed before |
|----------|-------------|----------------------------|---------------|
| Do the letters (Ctrl with A, C, X, V, Y, Z and Insert) also go to an accelerator of the app? | no | the list of keys in text_editing/mod.rs, 14-07 Task 1 | 14-07 starts. Answered 2026-12-31: no, they stay with the text box |
| Is the text of a ComboBox pale while its list is open? | 0.5 as in WinUI, if the owner agrees | the end value in `split_open_timelines`; 14-06 Task 1 and 14-08 Task 2 stop without the answer | 14-06 starts. Answered 2026-12-31: yes, 0.5 |

## Wave 0 Requirements

- [x] A client double that writes down each caret rectangle that a host gets (14-01, Task 1)
- [x] A fixture folder with a page for each platform prefix (14-02, Task 2)
- [x] A helper that reads opacity, place and clip of the visual of an element (14-03, Task 1)
- [x] A stub generator for timelines that make their own children (14-05, Task 1)
- [x] crates/uno-theme-fluent/tests/theme_animations_fluent.rs with both backends (14-08, Task 1)

Each one is made by the first task that needs it, before the code of this task.

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Japanese input on Windows, candidate window at the caret (check 3) | TREE-15 | A real input method has another order of events than the synthetic one | 14-09, Task 2, point 1 |
| Japanese input in the browser, with Escape, Backspace, Enter, Ctrl+Z and leaving the box (open since phase 10) | TREE-15 | The same | 14-09, Task 2, point 2 |
| A tooltip fades in and out | ANIM-03 | Needs eyes | 14-09, Task 2, point 3 |

**Approval:** automated part done 2026-12-31 on `49dc3797`, the last commit with code: 6232 tests passed, 0 failed, 1 ignored, 1 left out; clippy and the gates clean. The suites with `compiled` ran on `ecc75613` and the browser pictures (`pairs`) on `c8ec48ba`; later commits did not repeat them. CI has not run, so macOS and Linux are open. 17 rules of the kind "must not" have no test; 14-VERIFICATION.md gives the finding for each. The checks of the owner (14-09) are open.
