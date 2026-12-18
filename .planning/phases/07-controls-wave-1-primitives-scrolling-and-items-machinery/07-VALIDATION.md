---
phase: "7"
slug: "controls-wave-1-primitives-scrolling-and-items-machinery"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-18"
---

# Phase 7 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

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

- **After every task commit:** the touched test target(s) + `cargo xtask stub-gate` + `cargo clippy -p uno-element --all-targets -- -D warnings`
- **After every plan wave:** full suite + `port-status --check` + `cargo run -p api-gen -- check` + `cargo xtask capi-header-check`
- **Before `/gsd:verify-work`:** Full suite must be green; no `awaiting:phase7` rows left (`grep -rc 'awaiting:phase7' tracking/upstream-tests` returns all zeros); stress record committed
- **Max feedback latency:** ~300 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 07-01-* | 07-01 | 1 | A11Y-01 | — | N/A | integration | `cargo test -p uno-element --test automation` | ❌ W0 | ⬜ pending |
| 07-02-* | 07-02 | 1 | CTRL-04 | — | N/A | integration (data-driven) | `cargo test -p uno-theme-fluent --test template_contract` | ❌ (06-09 creates the base) | ⬜ pending |
| 07-03-* | 07-03 | 2 | CTRL-01 | — | N/A | integration | `cargo test -p uno-element --test content_controls` | ❌ W0 | ⬜ pending |
| 07-04-* | 07-04 | 2 | CTRL-01 | — | N/A | integration | `cargo test -p uno-element --test shapes` / `--test image` | partial | ⬜ pending |
| 07-05-* | 07-05 | 2 | APP-02 | — | N/A | integration | `cargo test -p uno-element --test frame_navigation` | ❌ W0 | ⬜ pending |
| 07-06-* | 07-06 | 2 | LAYT-05, CTRL-01 | — | N/A | integration via `window_input` + `prepare_frame(now_ns)` | `cargo test -p uno-element --test scroll_viewer` / `--test effective_viewport` | ❌ W0 | ⬜ pending |
| 07-07-* | 07-07 | 3 | LAYT-03 | — | N/A | integration | `cargo test -p uno-element --test virtualizing_panels` | ❌ W0 | ⬜ pending |
| 07-08-* | 07-08 | 3 | LAYT-04 | — | N/A | integration | `cargo test -p uno-element --test items_repeater` | ❌ W0 | ⬜ pending |
| 07-09-* | 07-09 | 2 | CTRL-01 | — | N/A | integration | `cargo test -p uno-element --test popup` / `--test tool_tip` | partial | ⬜ pending |
| 07-06/07-08 stress | 07-06, 07-08 | 3 | LAYT-03/04 SC3 | — | N/A | tool run (record, not gated, D-12) + small-count test (gated) | `cargo run -p uno-host-headless --release --bin stress -- --record baseline/stress-07.json` | ❌ | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] API-model batch (Repeater family, `ImageIcon`, `PopupAutomationPeer`, AutomationPeer `*Core` overridables) + regeneration
- [ ] `on_create_automation_peer` ClassVTable slot
- [ ] `CompositionTarget.Rendering` + phased-work hook in `prepare_frame`
- [ ] EffectiveViewport walk in `layout_manager.rs`
- [ ] Uno managed direct-manipulation seam in the input manager
- [ ] Test files listed above; stress page builder shared module
- [ ] Phase-gate check for leftover `awaiting:phase7` rows

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Stress page visual look in Win32 host | LAYT-03/04 | Visual check only; correctness and numbers are automated headlessly | Mount the shared stress page builder in the Win32 host and scroll through the 100k-item page |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 300s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
