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
| 09-01-T1 | 09-01 | 1 | XAML-06 | T-9-01 | parse limits kept | integration | `cargo test -p uno-xamlc --test ir_equivalence` | ❌ W0 | ⬜ pending |
| 09-01-T2 | 09-01 | 1 | XAML-06 | T-9-03 | narrow public surface | integration | `cargo test -p uno-xamlc --test ir_equivalence && cargo test -p uno-theme-fluent` | ❌ W0 | ⬜ pending |
| 09-01-T3 | 09-01 | 1 | XAML-06 | T-9-02 | — | unit | `cargo test -p uno-xaml --test parse && cargo xtask port-status --check` | ✅ | ⬜ pending |
| 09-08-T1..T3 | 09-08 | 1 | XAML-06 | T-9-04 | recorded dispositions | integration | `cargo test -p uno-xaml --test repeater_templates && cargo xtask port-status --check` | ❌ W0 | ⬜ pending |
| 09-02-T1 | 09-02 | 2 | XAML-05 | T-9-07, T-9-09 | drift gate, init hook | integration | `cargo test -p uno-xamlc --test emit_pages && cargo xtask xaml-check` | ❌ W0 | ⬜ pending |
| 09-02-T2 | 09-02 | 2 | XAML-05 | T-9-06, T-9-08 | identifier/literal escaping | integration | `cargo test -p uno-xamlc && cargo xtask xaml-check` | ❌ W0 | ⬜ pending |
| 09-02-T3 | 09-02 | 2 | XAML-05 | T-9-07 | — | integration | `cargo test -p uno-xamlc --test ported_pages` | ❌ W0 | ⬜ pending |
| 09-03-T1 | 09-03 | 3 | XAML-05 | T-9-12 | live ThemeResource | integration | `cargo test -p uno-xamlc --test templates` | ❌ W0 | ⬜ pending |
| 09-03-T2 | 09-03 | 3 | XAML-05 | T-9-10, T-9-11 | corpus parity | integration | `cargo test -p uno-theme-fluent --features compiled --test compiled_theme` | ❌ W0 | ⬜ pending |
| 09-03-T3 | 09-03 | 3 | XAML-05 | T-9-12 | — | integration/pixel | `cargo test -p uno-theme-fluent --features compiled && cargo xtask template-contract --check` | ✅ | ⬜ pending |
| 09-09-T1..T3 | 09-09 | 4 | XAML-05 | T-9-13, T-9-14 | — | integration | `cargo test -p uno-xamlc --test ported_resources && cargo xtask port-status --check` | ❌ W0 | ⬜ pending |
| 09-04-T1 | 09-04 | 5 | XAML-05 | T-9-15 | no pointer deref in trampolines | integration | `cargo test -p uno-xamlc --test events` | ❌ W0 | ⬜ pending |
| 09-04-T2 | 09-04 | 5 | XAML-05 | T-9-16, T-9-18 | no silent fallback | unit/integration | `cargo test -p uno-xamlc --test markup && cargo test -p uno-xamlc --test diagnostics` | ❌ W0 | ⬜ pending |
| 09-04-T3 | 09-04 | 5 | XAML-05 | T-9-17 | — | integration | `cargo test -p uno-xamlc --test ported_events && cargo test -p uno-styling` | ❌ W0 | ⬜ pending |
| 09-05-T1 | 09-05 | 6 | BIND-03 | T-9-19 | typed path emission | unit/integration | `cargo test -p uno-xamlc --test xbind && cargo test -p uno-xamlc --test xbind_parser` | ❌ W0 | ⬜ pending |
| 09-05-T2 | 09-05 | 6 | BIND-03 | T-9-20, T-9-22 | no borrow across callbacks | integration | `cargo test -p uno-xamlc --test xbind` | ❌ W0 | ⬜ pending |
| 09-05-T3 | 09-05 | 6 | BIND-03 | T-9-21 | — | integration | `cargo test -p uno-xamlc --test xbind && cargo test -p uno-xamlc --test ported_xbind` | ❌ W0 | ⬜ pending |
| 09-06-T1..T2 | 09-06 | 7 | XAML-05 | T-9-23 | missing unit = build error | integration/pixel | `cargo test -p uno-xamlc --test theme_units` | ❌ W0 | ⬜ pending |
| 09-06-T3 | 09-06 | 7 | XAML-05 | T-9-24, T-9-25 | no published claim | integration/size | `cargo test -p catalog --features compiled --test compiled_reachability && cargo xtask size-report --check` | ❌ W0 | ⬜ pending |
| 09-07-T1..T2 | 09-07 | 8 | XAML-05, XAML-06 | T-9-26, T-9-27 | frozen tolerance | golden | `cargo xtask image-diff --compare-dirs target/golden-candidates-compiled target/golden-candidates --prefix catalog-` | ❌ W0 | ⬜ pending |
| 09-07-T3 | 09-07 | 8 | XAML-05, XAML-06, BIND-03 | T-9-28 | CI gates | gate | `cargo xtask port-status --check --test-log target/test.log --closed-phase phase9` | ✅ | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/uno-xamlc` crate skeleton and IR-equality test harness (09-01 Task 1)
- [ ] `cargo xtask xaml-gen` / `xaml-check` gate wired into CI (09-02 Task 1)
- [ ] Each later test file is created by the tracer task of the plan that owns it (see map above)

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
