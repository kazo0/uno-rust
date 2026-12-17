---
phase: "6"
slug: "xaml-loader-fluent-theme-and-readiness-gate"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-17"
---

# Phase 6 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust `cargo test` (workspace); C harness compiled by `cargo xtask capi-harness` (plain `check(name, ok)` exit-code harness) |
| **Config file** | `Cargo.toml` (`[workspace]`), `crates/uno-capi/cbindgen.toml`, `tools/xtask/src/*.rs` |
| **Quick run command** | `cargo test -p <affected-crate>` (e.g. `uno-xaml`, `uno-styling`, `uno-element`, `uno-capi`) + `cargo xtask stub-gate` |
| **Full suite command** | `cargo test --workspace --no-fail-fast` |
| **Estimated runtime** | ~120–300 seconds (workspace build dominates) |

---

## Sampling Rate

- **After every task commit:** Run the affected crate's `cargo test -p <crate>` and `cargo xtask stub-gate`; add `cargo clippy -p <crate> --all-targets -- -D warnings` where the plan calls for it.
- **After every plan wave:** Run `cargo test --workspace --no-fail-fast`; `cargo xtask port-status --check`; `cargo run -p api-gen -- check` when the model changes; `cargo xtask capi-header-check` + `cargo xtask capi-harness` when `uno-capi` changes; `cargo xtask corpus-unknowns --check` once the gate exists.
- **Before `/gsd-verify-work`:** Full suite green; `cargo xtask size` within budget; `cargo xtask image-diff --all` unchanged; strict-XAML-diagnostics check green; C readiness gate green.
- **Max feedback latency:** 300 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| (filled per plan) | 06-01..06-10 | — | XAML-01/02/03/04/07, RES-06/07, TMPL-06, APP-01/05, ABI-02/04 | T-6-* | see RESEARCH.md Security Domain | unit / integration / xtask / C harness | per-task `<automated>` in PLAN.md | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/uno-xaml/` crate scaffold + first parser tests (XAML-01/02/03)
- [ ] `crates/uno-theme-fluent/` (or corpus dir + `build.rs`) and the vendored corpus README/provenance
- [ ] `tools/xtask/src/corpus_unknowns.rs` + `tracking/xaml-unknowns-baseline.txt` (D-04)
- [ ] strict-XAML-diagnostics test/xtask check (XAML-07)
- [ ] `tests/c/readiness_gate.c` + xtask subcommand + `ci.yml` `capi` job step (ABI-02/04)
- [ ] `tests/c/capi_harness.c` Button `not_activatable` assertion update (Pitfall 1)
- [ ] `crates/uno-appmodel/` (or module) for APP-05 + its test module
- [ ] `api/sources/overrides.json` additions for APP-05 types and `Application` methods/events/overridables + `api-gen generate`

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| (none expected) | — | — | — |

*If none: "All phase behaviors have automated verification."*

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 300s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
