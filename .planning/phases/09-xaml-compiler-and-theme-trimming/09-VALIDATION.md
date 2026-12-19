---
phase: "9"
slug: "xaml-compiler-and-theme-trimming"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-19"
---

# Phase 9 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo test (Rust workspace) |
| **Config file** | `Cargo.toml` (workspace) |
| **Quick run command** | `cargo test -p uno-xaml -p uno-xamlc` |
| **Full suite command** | `cargo test --workspace && cargo xtask xaml-check && cargo xtask stub-gate && cargo xtask core-purity` |
| **Estimated runtime** | ~300 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo test -p uno-xaml -p uno-xamlc`
- **After every plan wave:** Run `cargo test --workspace && cargo xtask xaml-check`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 300 seconds

---

## Per-Task Verification Map

Filled by the planner from each PLAN.md task's `<verify>` block; every task carries an `<automated>` command plus `<fails_when>`.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| TBD | TBD | TBD | XAML-05, XAML-06, BIND-03 | T-9-SC | See PLAN.md `<threat_model>` | unit/integration/golden | see PLAN.md | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/uno-xamlc` crate skeleton and IR-equality test harness (09-01)
- [ ] `cargo xtask xaml-gen` / `xaml-check` gate wired into CI

*Existing test infrastructure (cargo test, xtask gates, image-diff, template-contract) covers the rest.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| *(none)* | — | — | — |

*All phase behaviors have automated verification.*

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 300s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
