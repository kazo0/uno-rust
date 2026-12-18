---
phase: "7"
slug: "controls-wave-1-primitives-scrolling-and-items-machinery"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: true
wave_0_complete: false
created: "2026-12-18"
revised: "2026-12-18"
---

# Phase 7 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution. Regenerated 2026-12-18 from the revised 41-plan set (07-01..07-41, 14 waves, 110 tasks).

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in `#[test]` (integration tests in `crates/*/tests/*.rs`) |
| **Config file** | none. CI: `.github/workflows/ci.yml` |
| **Quick run command** | `cargo test -p uno-element --test <file>` (a cached single target ran in about 4 s: `manipulations`, 13 passed) |
| **Full suite command** | `cargo test --workspace --no-fail-fast 2>&1 \| tee target/test.log && cargo xtask port-status --check --test-log target/test.log` |
| **Estimated runtime** | ~120–300 seconds (full suite; single target ~4 s) |

---

## Sampling Rate

- **After every task commit:** the task's `<automated>` command (touched test target(s) + `cargo xtask stub-gate`, plus clippy/core-purity where listed)
- **After every plan wave:** full suite with `--test-log` + `port-status --check --test-log target/test.log` + `cargo run -p api-gen -- check` + `cargo xtask capi-header-check`
- **Before `/gsd:verify-work`:** Full suite must be green; `cargo xtask port-status --check --test-log target/test.log --closed-phase phase7` exits 0 (no Phase 7 queue rows left); stress record committed
- **Max feedback latency:** ~300 seconds

Per-plan `port-status --check --closed-phase 07-NN` steps run without `--test-log`: they prove each ported row has an asserting Rust test and that no row still names the closed plan; pass/fail of those rows comes from the `cargo test` commands in the same line and from CI's `--test-log` run.

Every runnable `<automated>` command in the plans carries `[VALIDATED: bash -n exit 0]` (shell-layer parse check, run 2026-12-18; no command embeds a second-language payload).

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------|-------------------|-------------|--------|
| 07-01-T1 | 07-01 | 2 | A11Y-01 | T-07-01, T-07-02 | tracer (end-to-end integration) | `cargo test -p uno-element --test automation && cargo test -p uno-props && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-01-T2 | 07-01 | 2 | A11Y-01 | T-07-01, T-07-02 | integration | `cargo test -p uno-element --test automation && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-01-T3 | 07-01 | 2 | A11Y-01 | T-07-01, T-07-02 | integration | `cargo test -p uno-element --test automation && cargo xtask port-status --check && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-02-T1 | 07-02 | 1 | CTRL-04 | T-07-03 | tracer (end-to-end integration) | `cargo test -p uno-theme-fluent --test template_contract && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-02-T2 | 07-02 | 1 | CTRL-04 | T-07-03 | integration (TDD) | `cargo test -p xtask template_contract && cargo xtask template-contract --check && cargo clippy -p xtask --all-targets -- -D warnings` | n/a | ⬜ pending |
| 07-02-T3 | 07-02 | 1 | CTRL-04 | T-07-03 | integration | `cargo xtask template-contract --check && cargo test -p uno-theme-fluent --test template_contract` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-03-T1 | 07-03 | 3 | CTRL-01, CTRL-04 | T-07-04 | tracer (end-to-end integration) | `cargo test -p uno-element --test content_controls && cargo test -p uno-theme-fluent --test template_contract && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-03-T2 | 07-03 | 3 | CTRL-01, CTRL-04 | T-07-04 | integration | `cargo test -p uno-element --test content_controls && cargo test -p uno-element --test panels_border && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-03-T3 | 07-03 | 3 | CTRL-01, CTRL-04 | T-07-04 | integration | `cargo test -p uno-element --test content_controls && cargo test -p uno-element --test focus_visuals && cargo xtask port-status --check --closed-phase 07-03 && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-04-T1 | 07-04 | 3 | CTRL-01, CTRL-04, A11Y-01 | T-07-05 | tracer (end-to-end integration) | `cargo test -p uno-element --test image && cargo xtask stub-gate && cargo xtask core-purity` | ✅ | ⬜ pending |
| 07-04-T2 | 07-04 | 3 | CTRL-01, CTRL-04, A11Y-01 | T-07-05 | integration | `cargo test -p uno-element --test image && cargo test -p uno-imaging && cargo clippy -p uno-imaging -p uno-element --all-targets -- -D warnings` | ✅ | ⬜ pending |
| 07-04-T3 | 07-04 | 3 | CTRL-01, CTRL-04, A11Y-01 | T-07-05 | integration | `cargo test -p uno-element --test shapes && cargo test -p uno-element --test image && cargo xtask port-status --check --closed-phase 07-04 && cargo xtask stub-gate` | ✅ | ⬜ pending |
| 07-05-T1 | 07-05 | 3 | APP-02, CTRL-01, CTRL-04 | T-07-06, T-07-07 | tracer (end-to-end integration) | `cargo test -p uno-element --test frame_navigation && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-05-T2 | 07-05 | 3 | APP-02, CTRL-01, CTRL-04 | T-07-06, T-07-07 | integration | `cargo test -p uno-element --test frame_navigation && cargo test -p uno-theme-fluent --test template_contract && cargo xtask template-contract --check && cargo clippy -p uno-element --all-targets -- -D warnings` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-05-T3 | 07-05 | 3 | APP-02, CTRL-01, CTRL-04 | T-07-06, T-07-07 | integration | `cargo test -p uno-element --test frame_navigation && cargo xtask port-status --check --closed-phase 07-05 && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-06-T1 | 07-06 | 6 | LAYT-05, CTRL-01, CTRL-04 | T-07-09 | tracer (end-to-end integration) | `cargo test -p uno-element --test scroll_viewer && cargo test -p uno-element --test panels_presenters && cargo test -p uno-theme-fluent --test template_contract && cargo xtask stub-gate && cargo xtask core-purity` | partial (plan creates the rest) | ⬜ pending |
| 07-06-T2 | 07-06 | 6 | LAYT-05, CTRL-01, CTRL-04 | T-07-09 | integration | `cargo test -p uno-element --test scroll_viewer && cargo test -p uno-element --test flyout && cargo xtask port-status --check --closed-phase 07-06 && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-07-T1 | 07-07 | 2 | LAYT-03 | T-07-10 | tracer (end-to-end integration) | `cargo test -p uno-element --test item_container_generator && cargo test -p uno-element --test panels_presenters && cargo xtask stub-gate && cargo xtask core-purity` | partial (plan creates the rest) | ⬜ pending |
| 07-07-T2 | 07-07 | 2 | LAYT-03 | T-07-10 | integration | `cargo test -p uno-element --test item_container_generator && cargo test -p uno-element --test collections && cargo clippy -p uno-element --all-targets -- -D warnings` | partial (plan creates the rest) | ⬜ pending |
| 07-07-T3 | 07-07 | 2 | LAYT-03 | T-07-10 | integration | `cargo test -p uno-element --test item_container_generator && cargo test -p uno-element --test panels_presenters && cargo test -p uno-element --test data_templates && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-08-T1 | 07-08 | 2 | LAYT-04 | T-07-11 | tracer (end-to-end integration) | `cargo test -p uno-element --test items_repeater && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-08-T2 | 07-08 | 2 | LAYT-04 | T-07-11 | integration | `cargo test -p uno-element --test items_repeater && cargo test -p uno-element --test activation && cargo xtask port-status --check --closed-phase 07-08 && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-09-T1 | 07-09 | 4 | CTRL-01, CTRL-04, A11Y-01 | T-07-13 | tracer (end-to-end integration) | `cargo test -p uno-element --test popup && cargo xtask stub-gate && cargo xtask core-purity` | ✅ | ⬜ pending |
| 07-09-T2 | 07-09 | 4 | CTRL-01, CTRL-04, A11Y-01 | T-07-13 | integration | `cargo test -p uno-element --test tool_tip && cargo test -p uno-theme-fluent --test template_contract && cargo clippy -p uno-element --all-targets -- -D warnings` | partial (plan creates the rest) | ⬜ pending |
| 07-09-T3 | 07-09 | 4 | CTRL-01, CTRL-04, A11Y-01 | T-07-13 | integration | `cargo test -p uno-element --test popup && cargo test -p uno-element --test tool_tip && cargo test -p uno-element --test flyout && cargo xtask port-status --check --closed-phase 07-09 && cargo xtask stub-gate` | ✅ | ⬜ pending |
| 07-10-T1 | 07-10 | 1 | A11Y-01, LAYT-04, CTRL-01 | T-07-14, T-07-15 | tracer (end-to-end integration) | `cargo run -p api-gen -- check && cargo test -p uno-meta && cargo xtask capi-header-check` | n/a | ⬜ pending |
| 07-10-T2 | 07-10 | 1 | A11Y-01, LAYT-04, CTRL-01 | T-07-14, T-07-15 | integration | `cargo run -p api-gen -- check && cargo test -p uno-meta && cargo xtask capi-header-check && cargo xtask capi-harness` | n/a | ⬜ pending |
| 07-10-T3 | 07-10 | 1 | A11Y-01, LAYT-04, CTRL-01 | T-07-14, T-07-15 | integration | `cargo test -p uno-element --test activation && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate && cargo xtask core-purity` | ✅ | ⬜ pending |
| 07-11-T1 | 07-11 | 1 | LAYT-05, LAYT-04 | T-07-16 | tracer (end-to-end integration) | `cargo test -p uno-element --test rendering && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-11-T2 | 07-11 | 1 | LAYT-05, LAYT-04 | T-07-16 | integration (TDD) | `cargo test -p uno-element --test rendering && cargo test -p uno-element --test storyboard_frame && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-12-T1 | 07-12 | 1 | CTRL-04, CTRL-01 | T-07-17 | tracer (end-to-end integration) (TDD) | `cargo test -p xtask port_status && cargo clippy -p xtask --all-targets -- -D warnings` | n/a | ⬜ pending |
| 07-12-T2 | 07-12 | 1 | CTRL-04, CTRL-01 | T-07-17 | integration | `cargo xtask port-status --check --closed-phase phase7` | n/a | ⬜ pending |
| 07-13-T1 | 07-13 | 3 | LAYT-05 | T-07-18 | tracer (end-to-end integration) | `cargo test -p uno-element --test direct_manipulation && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-13-T2 | 07-13 | 3 | LAYT-05 | T-07-18 | integration | `cargo test -p uno-element --test direct_manipulation && cargo test -p uno-element --test manipulations && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-13-T3 | 07-13 | 3 | LAYT-05 | T-07-18 | integration | `cargo test -p uno-element --test direct_manipulation && cargo test -p uno-element --test pointer_capture && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-14-T1 | 07-14 | 1 | LAYT-05 | T-07-19, T-07-20 | tracer (end-to-end integration) | `cargo test -p uno-element --test effective_viewport && cargo test -p uno-element --test layout_manager && cargo xtask stub-gate && cargo xtask core-purity` | partial (plan creates the rest) | ⬜ pending |
| 07-14-T2 | 07-14 | 1 | LAYT-05 | T-07-19, T-07-20 | integration | `cargo test -p uno-element --test effective_viewport && cargo test -p uno-props && cargo clippy -p uno-props -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-14-T3 | 07-14 | 1 | LAYT-05 | T-07-19, T-07-20 | integration | `cargo test -p uno-element --test bring_into_view && cargo test -p uno-element --test routed && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate && cargo xtask core-purity` | partial (plan creates the rest) | ⬜ pending |
| 07-15-T1 | 07-15 | 3 | A11Y-01 | T-07-21 | tracer (end-to-end integration) | `cargo test -p uno-element --test automation && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-15-T2 | 07-15 | 3 | A11Y-01 | T-07-21 | integration | `cargo test -p uno-element --test automation && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-15-T3 | 07-15 | 3 | A11Y-01 | T-07-21 | integration | `cargo test -p uno-element --test automation && cargo xtask port-status --check --closed-phase 07-15 && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-16-T1 | 07-16 | 4 | CTRL-01, CTRL-04, LAYT-05 | T-07-22 | tracer (end-to-end integration) | `cargo test -p uno-element --test scroll_primitives && cargo test -p uno-theme-fluent --test template_contract && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-16-T2 | 07-16 | 4 | CTRL-01, CTRL-04, LAYT-05 | T-07-22 | integration | `cargo test -p uno-element --test scroll_primitives && cargo test -p uno-element --test button && cargo test -p uno-theme-fluent --test template_contract && cargo clippy -p uno-element --all-targets -- -D warnings` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-16-T3 | 07-16 | 4 | CTRL-01, CTRL-04, LAYT-05 | T-07-22 | integration | `cargo test -p uno-element --test scroll_primitives && cargo test -p uno-element --test automation && cargo xtask port-status --check --closed-phase 07-16 && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-17-T1 | 07-17 | 5 | CTRL-01, CTRL-04, LAYT-05 | T-07-23 | tracer (end-to-end integration) | `cargo test -p uno-element --test scroll_bar && cargo test -p uno-theme-fluent --test template_contract && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-17-T2 | 07-17 | 5 | CTRL-01, CTRL-04, LAYT-05 | T-07-23 | integration | `cargo test -p uno-element --test scroll_bar && cargo clippy -p uno-element --all-targets -- -D warnings` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-17-T3 | 07-17 | 5 | CTRL-01, CTRL-04, LAYT-05 | T-07-23 | integration | `cargo test -p uno-element --test scroll_bar && cargo xtask port-status --check --closed-phase 07-17 && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-18-T1 | 07-18 | 8 | LAYT-05, A11Y-01, CTRL-04 | T-07-24 | tracer (end-to-end integration) | `cargo test -p uno-element --test scroll_viewer_viewport && cargo test -p uno-element --test effective_viewport && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-18-T2 | 07-18 | 8 | LAYT-05, A11Y-01, CTRL-04 | T-07-24 | integration | `cargo test -p uno-element --test scroll_viewer_viewport && cargo test -p uno-element --test bring_into_view && cargo test -p uno-element --test focus_xy && cargo clippy -p uno-element --all-targets -- -D warnings` | partial (plan creates the rest) | ⬜ pending |
| 07-18-T3 | 07-18 | 8 | LAYT-05, A11Y-01, CTRL-04 | T-07-24 | integration | `cargo test -p uno-element --test scroll_viewer_viewport && cargo test -p uno-element --test automation && cargo xtask port-status --check --closed-phase 07-18 && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-19-T1 | 07-19 | 10 | LAYT-05 | T-07-25 | tracer (end-to-end integration) | `cargo test -p uno-element --test scroll_viewer_snap_zoom && cargo test -p uno-element --test panels_stack && cargo xtask stub-gate && cargo xtask core-purity` | partial (plan creates the rest) | ⬜ pending |
| 07-19-T2 | 07-19 | 10 | LAYT-05 | T-07-25 | integration | `cargo test -p uno-element --test scroll_viewer_snap_zoom && cargo test -p uno-element --test panels_presenters && cargo clippy -p uno-element --all-targets -- -D warnings` | partial (plan creates the rest) | ⬜ pending |
| 07-19-T3 | 07-19 | 10 | LAYT-05 | T-07-25 | integration | `cargo test -p uno-element --test scroll_viewer_snap_zoom && cargo test -p uno-element --test scroll_viewer && cargo xtask port-status --check --closed-phase 07-19 && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-20-T1 | 07-20 | 2 | CTRL-01, CTRL-04 | T-07-26 | tracer (end-to-end integration) | `cargo test -p uno-element --test panels_composition && cargo test -p uno-element --test visual_sync && cargo xtask stub-gate && cargo xtask core-purity` | partial (plan creates the rest) | ⬜ pending |
| 07-20-T2 | 07-20 | 2 | CTRL-01, CTRL-04 | T-07-26 | integration | `cargo test -p uno-element --test panels_composition && cargo test -p uno-element --test panels_grid && cargo test -p uno-element --test panels_canvas && cargo test -p uno-element --test hit_test && cargo clippy -p uno-element --all-targets -- -D warnings` | partial (plan creates the rest) | ⬜ pending |
| 07-20-T3 | 07-20 | 2 | CTRL-01, CTRL-04 | T-07-26 | integration | `cargo test -p uno-element --test panels_composition && cargo test -p uno-element --test focus_visuals && cargo xtask port-status --check --closed-phase 07-20 && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-21-T1 | 07-21 | 3 | CTRL-01, CTRL-04 | T-07-27 | tracer (end-to-end integration) | `cargo test -p uno-element --test icons && cargo test -p uno-element --test activation && cargo xtask stub-gate && cargo xtask core-purity` | partial (plan creates the rest) | ⬜ pending |
| 07-21-T2 | 07-21 | 3 | CTRL-01, CTRL-04 | T-07-27 | integration | `cargo test -p uno-element --test icons && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-21-T3 | 07-21 | 3 | CTRL-01, CTRL-04 | T-07-27 | integration | `cargo test -p uno-element --test icons && cargo xtask port-status --check --closed-phase 07-21 && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-22-T1 | 07-22 | 4 | A11Y-01, CTRL-01, CTRL-04 | T-07-28 | tracer (end-to-end integration) | `cargo test -p uno-element --test text_block_automation && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-22-T2 | 07-22 | 4 | A11Y-01, CTRL-01, CTRL-04 | T-07-28 | integration | `cargo test -p uno-element --test text_block_automation && cargo clippy -p uno-element --all-targets -- -D warnings` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-22-T3 | 07-22 | 4 | A11Y-01, CTRL-01, CTRL-04 | T-07-28 | integration | `cargo test -p uno-element --test text_block_automation && cargo test -p uno-element --test text_block && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-23-T1 | 07-23 | 4 | CTRL-01 | T-07-29 | tracer (end-to-end integration) | `cargo test -p uno-element --test image_release && cargo test -p uno-imaging && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-23-T2 | 07-23 | 4 | CTRL-01 | T-07-29 | integration | `cargo test -p uno-element --test image_release && cargo test -p uno-element --test image && cargo clippy -p uno-element -p uno-imaging --all-targets -- -D warnings` | partial (plan creates the rest) | ⬜ pending |
| 07-23-T3 | 07-23 | 4 | CTRL-01 | T-07-29 | integration | `cargo test -p uno-element --test image_release && cargo xtask port-status --check --closed-phase 07-23 && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-24-T1 | 07-24 | 2 | CTRL-01 | T-07-30 | tracer (end-to-end integration) | `cargo test -p uno-element --test text_block && cargo test -p uno-text && cargo xtask stub-gate && cargo xtask core-purity` | ✅ | ⬜ pending |
| 07-24-T2 | 07-24 | 2 | CTRL-01 | T-07-30 | integration | `cargo test -p uno-element --test text_block && cargo test -p uno-text && cargo clippy -p uno-text -p uno-element --all-targets -- -D warnings` | ✅ | ⬜ pending |
| 07-24-T3 | 07-24 | 2 | CTRL-01 | T-07-30 | integration | `cargo test -p uno-element --test text_block && cargo xtask port-status --check --closed-phase 07-24 && cargo xtask stub-gate` | ✅ | ⬜ pending |
| 07-25-T1 | 07-25 | 9 | LAYT-05 | T-07-31 | tracer (end-to-end integration) | `cargo test -p uno-element --test scroll_viewer_anchoring && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-25-T2 | 07-25 | 9 | LAYT-05 | T-07-31 | integration | `cargo test -p uno-element --test scroll_viewer_anchoring && cargo test -p uno-element --test scroll_viewer && cargo clippy -p uno-element --all-targets -- -D warnings` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-25-T3 | 07-25 | 9 | LAYT-05 | T-07-31 | integration | `cargo test -p uno-element --test scroll_viewer_anchoring && cargo xtask port-status --check --closed-phase 07-25 && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-26-T1 | 07-26 | 9 | LAYT-03 | T-07-32 | tracer (end-to-end integration) | `cargo test -p uno-element --test virtualizing_panels && cargo test -p uno-element --test item_container_generator && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-26-T2 | 07-26 | 9 | LAYT-03 | T-07-32 | integration | `cargo test -p uno-element --test virtualizing_panels && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-27-T1 | 07-27 | 11 | LAYT-03 | T-07-33 | tracer (end-to-end integration) | `cargo test -p uno-element --test virtualizing_panels && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-27-T2 | 07-27 | 11 | LAYT-03 | T-07-33 | integration | `cargo test -p uno-element --test virtualizing_panels && cargo test -p uno-element --test item_container_generator && cargo clippy -p uno-element --all-targets -- -D warnings` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-27-T3 | 07-27 | 11 | LAYT-03 | T-07-33 | integration | `cargo test -p uno-element --test virtualizing_panels && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-28-T1 | 07-28 | 12 | LAYT-03 | T-07-34 | tracer (end-to-end integration) | `cargo test -p uno-element --test items_wrap_grid && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-28-T2 | 07-28 | 12 | LAYT-03 | T-07-34 | integration | `cargo test -p uno-element --test items_wrap_grid && cargo test -p uno-element --test virtualizing_panels && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-29-T1 | 07-29 | 13 | LAYT-03 | T-07-35 | tracer (end-to-end integration) | `cargo test -p uno-element --test virtualizing_stack_panel && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-29-T2 | 07-29 | 13 | LAYT-03 | T-07-35 | integration | `cargo test -p uno-element --test virtualizing_stack_panel && cargo test -p uno-element --test scroll_viewer && cargo clippy -p uno-element --all-targets -- -D warnings` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-29-T3 | 07-29 | 13 | LAYT-03 | T-07-35 | integration | `cargo test -p uno-element --test virtualizing_stack_panel && cargo test -p uno-element --test virtualizing_panels && cargo test -p uno-element --test items_wrap_grid && cargo test -p uno-element --test item_container_generator && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-30-T1 | 07-30 | 11 | LAYT-04, A11Y-01, CTRL-04 | T-07-36 | tracer (end-to-end integration) | `cargo test -p uno-element --test items_repeater_scroll && cargo test -p uno-element --test repeater_layouts && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-30-T2 | 07-30 | 11 | LAYT-04, A11Y-01, CTRL-04 | T-07-36 | integration | `cargo test -p uno-element --test items_repeater_scroll && cargo test -p uno-element --test focus_tab && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask core-purity` | partial (plan creates the rest) | ⬜ pending |
| 07-30-T3 | 07-30 | 11 | LAYT-04, A11Y-01, CTRL-04 | T-07-36 | integration | `cargo test -p uno-element --test items_repeater_scroll && cargo test -p uno-element --test items_repeater && cargo xtask port-status --check --closed-phase 07-30 && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-31-T1 | 07-31 | 5 | LAYT-04 | T-07-37 | tracer (end-to-end integration) | `cargo test -p uno-element --test repeater_layouts && cargo test -p uno-element --test items_repeater && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-31-T2 | 07-31 | 5 | LAYT-04 | T-07-37 | integration | `cargo test -p uno-element --test repeater_layouts && cargo clippy -p uno-element --all-targets -- -D warnings` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-31-T3 | 07-31 | 5 | LAYT-04 | T-07-37 | integration | `cargo test -p uno-element --test repeater_layouts && cargo xtask port-status --check --closed-phase 07-31 && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-32-T1 | 07-32 | 14 | LAYT-03, LAYT-04, CTRL-04 | T-07-38, T-07-39 | tracer (end-to-end integration) | `cargo test -p uno-host-headless --test stress_small && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-32-T2 | 07-32 | 14 | LAYT-03, LAYT-04, CTRL-04 | T-07-38, T-07-39 | integration | `cargo test -p uno-host-headless --test stress_small && cargo run -p uno-host-headless --release --bin stress -- --record baseline/stress-07.json && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-32-T3 | 07-32 | 14 | LAYT-03, LAYT-04, CTRL-04 | T-07-38, T-07-39 | integration | `cargo build -p uno-host-win32 --example stress_page && cargo xtask template-contract --check && cargo xtask port-status --check --closed-phase phase7 && cargo run -p api-gen -- check && cargo xtask stub-gate && cargo xtask core-purity` | n/a | ⬜ pending |
| 07-33-T1 | 07-33 | 3 | LAYT-04 | T-07-40, T-07-41 | tracer (end-to-end integration) | `cargo test -p uno-element --test items_repeater && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-33-T2 | 07-33 | 3 | LAYT-04 | T-07-40, T-07-41 | integration | `cargo test -p uno-element --test items_repeater && cargo xtask port-status --check --closed-phase 07-33 && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-34-T1 | 07-34 | 4 | LAYT-04 | T-07-12, T-07-42 | tracer (end-to-end integration) | `cargo test -p uno-element --test items_repeater && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-34-T2 | 07-34 | 4 | LAYT-04 | T-07-12, T-07-42 | integration | `cargo test -p uno-element --test items_repeater && cargo test -p uno-element --test data_templates && cargo xtask port-status --check --closed-phase 07-34 && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-35-T1 | 07-35 | 6 | LAYT-04 | T-07-45, T-07-46 | tracer (end-to-end integration) | `cargo test -p uno-element --test selection_model && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-35-T2 | 07-35 | 6 | LAYT-04 | T-07-45, T-07-46 | integration | `cargo test -p uno-element --test selection_model && cargo test -p uno-element --test activation && cargo xtask port-status --check --closed-phase 07-35 && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-36-T1 | 07-36 | 7 | LAYT-04 | T-07-47 | tracer (end-to-end integration) | `cargo test -p uno-element --test lined_flow_layout && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-36-T2 | 07-36 | 7 | LAYT-04 | T-07-47 | integration | `cargo test -p uno-element --test lined_flow_layout && cargo xtask port-status --check --closed-phase 07-36 && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-37-T1 | 07-37 | 8 | LAYT-04 | T-07-48, T-07-49 | tracer (end-to-end integration) | `cargo test -p uno-element --test lined_flow_layout && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-37-T2 | 07-37 | 8 | LAYT-04 | T-07-48, T-07-49 | integration | `cargo test -p uno-element --test lined_flow_layout && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-38-T1 | 07-38 | 9 | LAYT-04 | T-07-50, T-07-51 | tracer (end-to-end integration) | `cargo test -p uno-element --test lined_flow_layout && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-38-T2 | 07-38 | 9 | LAYT-04 | T-07-50, T-07-51 | integration | `cargo test -p uno-element --test lined_flow_layout && cargo xtask port-status --check --closed-phase 07-38 && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-39-T1 | 07-39 | 10 | LAYT-04 | T-07-52, T-07-53 | tracer (end-to-end integration) | `cargo test -p uno-element --test item_transitions && cargo test -p uno-element --test items_repeater && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-39-T2 | 07-39 | 10 | LAYT-04 | T-07-52, T-07-53 | decision checkpoint | — (owner decision; no code) | n/a | ⬜ pending |
| 07-39-T3 | 07-39 | 10 | LAYT-04 | T-07-52, T-07-53 | integration | `cargo test -p uno-element --test item_transitions && cargo test -p uno-element --test lined_flow_layout && cargo xtask port-status --check --closed-phase 07-39 && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-40-T1 | 07-40 | 7 | LAYT-05, CTRL-01 | T-07-08, T-07-43 | tracer (end-to-end integration) | `cargo test -p uno-element --test scroll_viewer && cargo test -p uno-element --test direct_manipulation && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-40-T2 | 07-40 | 7 | LAYT-05, CTRL-01 | T-07-08, T-07-43 | integration | `cargo test -p uno-element --test scroll_viewer && cargo test -p uno-element --test keyboard && cargo clippy -p uno-element --all-targets -- -D warnings` | partial (plan creates the rest) | ⬜ pending |
| 07-40-T3 | 07-40 | 7 | LAYT-05, CTRL-01 | T-07-08, T-07-43 | integration | `cargo test -p uno-element --test scroll_viewer && cargo test -p uno-element --test flyout && cargo xtask port-status --check --closed-phase 07-40 && cargo xtask stub-gate` | partial (plan creates the rest) | ⬜ pending |
| 07-41-T1 | 07-41 | 10 | LAYT-03 | T-07-44 | tracer (end-to-end integration) | `cargo test -p uno-element --test virtualizing_panels && cargo xtask stub-gate && cargo xtask core-purity` | ❌ created by the plan (or Phase 6) | ⬜ pending |
| 07-41-T2 | 07-41 | 10 | LAYT-03 | T-07-44 | integration | `cargo test -p uno-element --test virtualizing_panels && cargo clippy -p uno-element --all-targets -- -D warnings && cargo xtask stub-gate` | ❌ created by the plan (or Phase 6) | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

Secure behaviour per threat ref is the Mitigation Plan column of that plan's `<threat_model>`. SC3 stress: gated small-count correctness is `07-32-T1`/`07-32-T2` (`cargo test -p uno-host-headless --test stress_small`); the 100k record (`cargo run -p uno-host-headless --release --bin stress -- --record baseline/stress-07.json`) is informational, not gated (D-12).

---

## Wave 0 Requirements

Phase 7 has no separate Wave 0 plan: each prerequisite is a Wave 1/2 plan, and every test target is created by the tracer task of the plan that first uses it (the "File Exists" column marks those).

- [ ] API-model batch (full Repeater family per D-08a, `ImageIcon`, `RepeaterAutomationPeer`, AutomationPeer `*Core` overridables via the extractor per D-20) + single regeneration — 07-10 (wave 1)
- [ ] Seven family vtable registries — 07-10 (wave 1)
- [ ] `CompositionTarget.Rendering` + phased-work hook in `prepare_frame` — 07-11 (wave 1)
- [ ] EffectiveViewport walk and BringIntoView on the base types — 07-14 (wave 1)
- [ ] Test-queue triage and `port-status --closed-phase` — 07-12 (wave 1)
- [ ] `on_create_automation_peer` ClassVTable slot and the `window_root_children` window-root entry — 07-01 (wave 2)
- [ ] Uno managed direct-manipulation seam in the input manager — 07-13 (wave 3)
- [ ] Phase 6 outputs (`crates/uno-theme-fluent`, `template_contract.rs`, `page.rs`, `button.rs`) — Phase 6; tasks that need them state a `<precondition>`

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Stress page visual look in Win32 host | LAYT-03/04 (D-10) | Visual check only; correctness and numbers are automated headlessly | `cargo run -p uno-host-win32 --example stress_page -- --layout repeater-flow` (07-32 T3; compile is gated by `cargo build -p uno-host-win32 --example stress_page`), then scroll through the 100k-item page; repeat for `items-stack-panel`, `repeater-stack`, `repeater-uniform-grid` |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies (109 of 110 tasks have an automated command; the remaining one, 07-39-T2, is an owner decision checkpoint that produces no code)
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references (no `MISSING — Wave 0` sentinel in any plan; test targets are created by each plan's tracer task)
- [x] No watch-mode flags
- [x] Feedback latency < 300s for every per-task command (single test targets); the 07-32-T2 release stress record run is a measurement step, not a feedback sample
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** pending execution (status stays `draft` until validate-phase)
